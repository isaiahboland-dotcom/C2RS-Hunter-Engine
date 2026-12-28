//! RT MODE's god rays: where the sun is on the screen and how strongly it
//! shines through (`render::rt_composite`).

use super::AreaView;
use crate::camera::projection;
use crate::render::shadow_map::Light;
use crate::render::{RtFrame, RtLook, RtShading};
use crate::scene::Scene;
use glam::{Vec3, Vec4};

/// God ray strength with the sun high, in front of the camera, on screen.
pub const RAY_STRENGTH: f32 = 1.5;

/// How far past the screen's edge the sun still lights rays, as a share of
/// the screen (they fade to nothing over it).
const EDGE_FADE: f32 = 0.5;

/// The sun's height (`sun_dir().y`) over which the rays come in: none with it
/// at or below the horizon, so none at night (docs/DECISIONS.md, Overhauled graphics 4).
const RISE: f32 = 0.12;

/// How dark a full shadow is under the sun, and under the moon (faint).
const SUN_SHADOW: f32 = 0.35;
const MOON_SHADOW: f32 = 0.16;

/// Contact shadows are this much stronger than the cascades' own, since they
/// only cover a few steps of ground and the cascades leave them unshaded.
const CONTACT_K: f32 = 1.15;

/// A body's shadows come in over its height (`dir.y`) from `lo` to `hi`. The
/// moon's come in from 0.03 to 0.25, faintly, so that low light does not
/// stretch them across the map. The sun's come in from the horizon to 0.06
/// (about 3.4 degrees), so they show at dawn and dusk, when they are longest.
const MOON_RISE: (f32, f32) = (0.03, 0.25);
const SUN_RISE: (f32, f32) = (0.0, 0.06);

/// The grid the shadow light's direction is rounded to (per component of the
/// unit vector: about 0.014 degrees, 2^-12). Unrounded, the day cycle turns it
/// every tick and the shadow maps are resampled every frame. A component steps
/// no more often than every 0.14 s. With the body 30 degrees up, a step moves
/// the shadow of a caster 1000 units high by about a unit, under a near texel.
const SHADOW_DIR_STEP: f32 = 1.0 / 4096.0;

/// Below this height the shadows are stretched by 1 / `dir.y`, so the same
/// rounding moves them about four times further. There the grid is finer.
const LOW_SUN: f32 = 0.10;
const SHADOW_DIR_STEP_LOW_SUN: f32 = 1.0 / 16384.0;

/// `dir` (unit) held to its grid, so it stays bit for bit the same until the
/// body has moved that far.
fn shadow_dir(dir: Vec3) -> Vec3 {
    let step = if dir.y < LOW_SUN {
        SHADOW_DIR_STEP_LOW_SUN
    } else {
        SHADOW_DIR_STEP
    };
    ((dir / step).round() * step).normalize_or_zero()
}

/// How dark a body's shadows are at height `y`: `top` once it has risen past
/// the ramp `(lo, hi)`, smoothstepped in between.
fn shadow_strength(y: f32, top: f32, (lo, hi): (f32, f32)) -> f32 {
    let rise = ((y - lo) / (hi - lo)).clamp(0.0, 1.0);
    top * rise * rise * (3.0 - 2.0 * rise)
}

/// The yaw a billboard casts its shadow with: turned to the light, as
/// `FlyCam::forward` would for a camera looking down the light's rays. It does
/// not depend on the player's view.
pub(super) fn caster_yaw(to_light: Vec3) -> f32 {
    if to_light.x == 0.0 && to_light.z == 0.0 {
        return 0.0;
    }
    to_light.x.atan2(to_light.z)
}

impl AreaView {
    /// What lights the shadow maps: the sun by day, the moon (faintly) by
    /// night, whichever is higher; none below the horizon, or under water
    /// (docs/DECISIONS.md, Overhauled graphics 2 and 4).
    pub(crate) fn rt_light(&self) -> Option<Light> {
        let c = self.rt_arc().filter(|_| self.underwater_fog.is_none())?;
        let (sun, moon) = (c.sun_dir(), c.moon_dir());
        let (dir, top, ramp) = if sun[1] >= moon[1] {
            (sun, SUN_SHADOW, SUN_RISE)
        } else {
            (moon, MOON_SHADOW, MOON_RISE)
        };
        let strength = shadow_strength(dir[1], top, ramp);
        (strength > 0.004).then(|| Light {
            to_light: shadow_dir(Vec3::from(dir).normalize_or_zero()),
            strength,
            pcss: self.rt_tier.pcss(),
        })
    }

    /// What the composite needs this frame: `None` without RT MODE's sky.
    pub(crate) fn rt_frame(&self, aspect: f32) -> Option<RtFrame> {
        let cycle = self.rt_arc()?;
        let sun = self.sun_pos();
        let view = self.cam.view();
        let eye = view.transform_vector3(Vec3::from(sun));
        let clip = projection(aspect, 1000.0, self.zoom) * Vec4::new(eye.x, eye.y, eye.z, 1.0);
        let (strength, sun_uv) = if clip.w > 1.0 {
            let ndc = (clip.x / clip.w, clip.y / clip.w);
            let uv = [ndc.0 * 0.5 + 0.5, 0.5 - ndc.1 * 0.5];
            let off = |v: f32| (-v).max(v - 1.0).max(0.0);
            let fade = (1.0 - off(uv[0]).max(off(uv[1])) / EDGE_FADE).clamp(0.0, 1.0);
            (fade, uv)
        } else {
            (0.0, [0.5, 0.5])
        };
        let height = (cycle.sun_dir()[1] / RISE).clamp(0.0, 1.0);
        // Underwater, the rays would shine through the water's tint.
        let dry = if self.underwater_fog.is_some() {
            0.0
        } else {
            1.0
        };
        // Under water the tint is the fog: none of the weather's.
        let weather = if self.underwater_fog.is_some() {
            (0.0, 0.0, 0.0)
        } else {
            let (fog, rain, dust) = self.rt_weather;
            (
                crate::render::rt_look::composite_fog(fog, self.fog_zones),
                rain,
                dust,
            )
        };
        let far = self.radius as f32 * crate::area_view::CELL;
        let proj = projection(aspect, far * 1.5, self.zoom);
        let shading = RtShading::new(
            self.rt_tier,
            proj * view,
            (
                Vec3::from(cycle.sun_dir()).normalize_or_zero(),
                height * dry,
            ),
            self.rt_light()
                .map(|l| (l.to_light, l.strength * CONTACT_K)),
            self.cam.pos.y,
            far,
        );
        Some(RtFrame {
            shading,
            sun_uv,
            strength: RAY_STRENGTH * strength * height * dry,
            look: RtLook::new(
                weather,
                self.render_time().as_secs_f32(),
                self.cam.pos,
                far,
                self.clear_color().map(|c| c as f32),
                proj * view,
            ),
        })
    }
}

#[cfg(test)]
mod caster_tests {
    use super::{
        caster_yaw, shadow_dir, shadow_strength, MOON_RISE, MOON_SHADOW, SHADOW_DIR_STEP,
        SHADOW_DIR_STEP_LOW_SUN, SUN_RISE, SUN_SHADOW,
    };
    use crate::camera::FlyCam;
    use glam::Vec3;

    #[test]
    fn caster_yaw_looks_down_the_lights_rays() {
        for to_light in [Vec3::new(0.3, 0.6, 0.7), Vec3::new(-0.8, 0.2, -0.1)] {
            let cam = FlyCam {
                yaw: caster_yaw(to_light),
                pitch: 0.0,
                pos: Vec3::ZERO,
                speed: 0.0,
            };
            let f = cam.forward();
            let want = (-to_light * Vec3::new(1.0, 0.0, 1.0)).normalize();
            assert!((f - want).length() < 1e-5, "{f:?} vs {want:?}");
        }
        assert_eq!(caster_yaw(Vec3::Y), 0.0);
    }

    #[test]
    fn the_shadow_light_holds_between_steps_and_stays_close() {
        let base = shadow_dir(Vec3::new(0.3, 0.8, 0.2).normalize());
        assert!((base.length() - 1.0).abs() < 1e-6);
        // One 60 Hz tick of the hour-long cycle leaves it as it was.
        let tick = std::f32::consts::TAU / (60.0 * 60.0 * 60.0);
        assert_eq!(shadow_dir(glam::Quat::from_rotation_z(tick) * base), base);
        for i in 0..1000 {
            let dir = glam::Quat::from_rotation_z(i as f32 * tick) * base;
            assert!((shadow_dir(dir) - dir).length() < SHADOW_DIR_STEP);
        }
    }

    #[test]
    fn the_low_sun_light_holds_to_the_finer_grid() {
        // Turned about the vertical, the height stays 0.05 (below `LOW_SUN`).
        let low = Vec3::new(0.97, 0.05, 0.2).normalize();
        for i in 0..1000 {
            let dir = glam::Quat::from_rotation_y(i as f32 * 0.001) * low;
            assert!((shadow_dir(dir) - dir).length() < SHADOW_DIR_STEP_LOW_SUN);
        }
    }

    #[test]
    fn the_sun_casts_full_shadows_from_dawn_and_the_moon_stays_faint() {
        // The sun 5.7 degrees up, as early as the dawn's first minute.
        let y = 5.7_f32.to_radians().sin();
        assert!((shadow_strength(y, SUN_SHADOW, SUN_RISE) - SUN_SHADOW).abs() < 1e-6);
        assert_eq!(shadow_strength(0.0, SUN_SHADOW, SUN_RISE), 0.0);
        assert_eq!(shadow_strength(0.02, MOON_SHADOW, MOON_RISE), 0.0);
        assert!((shadow_strength(0.3, MOON_SHADOW, MOON_RISE) - MOON_SHADOW).abs() < 1e-6);
    }
}
