//! A mission's waypoint on PC and Android: the beacon of light standing on
//! the marked place (part of the world, so scenery hides it), the "X" drawn
//! over everything at the same spot, the prompt for the escape key inside it
//! and the map's blue circle. Which place, and when to prompt, is
//! `c2_core::game::mission`'s to say.

use super::*;
use crate::render::{Streak, StreakRenderer};
use c2_core::game::radar::MissionMark;
use c2_core::CELL;
use c2_pad::Action as Pad;
use glam::{Mat4, Vec4};

/// The beacon, the marker and the map's circle share this blue.
const BLUE: [f32; 4] = [0.25, 0.65, 1.0, 1.0];
/// A far beacon stands this share of the view range away, inside the far
/// plane, in the direction of its place.
const REACH: f32 = 0.9;
/// The beam's colour: brighter than the blue of the marker and the map, so
/// it reads against a daylight sky.
const BEAM: [f32; 4] = [0.6, 0.85, 1.0, 1.0];
/// The beam's width at its foot and top (two units are the frame's height).
const WIDTHS: (f32, f32) = (0.18, 0.1);
/// The marker sits this high above the ground at the place.
const MARKER_LIFT: f32 = 256.0;
/// The smallest circle on the map, in map pixels.
const CIRCLE_MIN: f32 = 4.0;

/// What the waypoint draws this frame. The open map keeps the escape prompt,
/// which says how to leave the zone, but hides the marker, which belongs to
/// the world's view. A pause, the exit prompt or a dialog hides both.
#[derive(Debug, PartialEq, Eq)]
struct Layers {
    prompt: bool,
    marker: bool,
}

fn waypoint_layers(blocked: bool, prompt_offered: bool, map_open: bool) -> Layers {
    if blocked {
        return Layers {
            prompt: false,
            marker: false,
        };
    }
    Layers {
        prompt: prompt_offered,
        marker: !map_open,
    }
}

/// Where the beacon stands on the ground plane: on its place, or when that
/// is farther than `range` from the eye, `range` away towards it.
fn beacon_spot(eye: (f32, f32), to: (f32, f32), range: f32) -> (f32, f32) {
    let (dx, dz) = (to.0 - eye.0, to.1 - eye.1);
    let d = (dx * dx + dz * dz).sqrt();
    if d <= range {
        return to;
    }
    (eye.0 + dx / d * range, eye.1 + dz / d * range)
}

/// The screen position of the marker for `at`, held `margin` inside the
/// frame: a place out of view or behind the eye is shown at the edge on its
/// side.
fn marker_at(view: Mat4, proj: Mat4, at: [f32; 3], screen: (f32, f32), margin: f32) -> (f32, f32) {
    let v = view * Vec4::new(at[0], at[1], at[2], 1.0);
    let clip = proj * v;
    let (cx, cy) = (screen.0 / 2.0, screen.1 / 2.0);
    let (hx, hy) = ((cx - margin).max(1.0), (cy - margin).max(1.0));
    // From the centre, in pixels, y down.
    let (mut x, mut y) = if clip.w > 1.0 {
        (clip.x / clip.w * cx, -clip.y / clip.w * cy)
    } else {
        // Behind: push it past the edge on the side to turn to (straight
        // behind: below).
        let (x, y) = (v.x, -v.y);
        let len = (x * x + y * y).sqrt();
        let far = screen.0 + screen.1;
        if len < 1.0 {
            (0.0, far)
        } else {
            (x / len * far, y / len * far)
        }
    };
    let over = (x.abs() / hx).max(y.abs() / hy);
    if over > 1.0 {
        (x, y) = (x / over, y / over);
    }
    (cx + x, cy + y)
}

impl HuntView {
    /// The beacon, drawn in the world's pass after the scenery, depth-tested
    /// against it.
    pub(super) fn draw_mission_beacon(&mut self, gpu: &Gpu, pass: &mut wgpu::RenderPass<'_>) {
        let Some(mark) = self.hunt.mission_waypoint() else {
            return;
        };
        let range = self.view.radius as f32 * CELL * REACH;
        let eye = self.view.cam.pos;
        let (x, z) = beacon_spot((eye.x, eye.z), (mark.x, mark.z), range);
        let foot = self.view.area().land_up_h(x, z);
        let beam = Streak {
            a: [x, foot, z],
            wa: WIDTHS.0,
            b: [x, foot + range, z],
            wb: WIDTHS.1,
            colour: BEAM,
        };
        let globals = self.view.globals();
        self.beacon
            .get_or_insert_with(|| StreakRenderer::new(gpu, globals))
            .draw(gpu, pass, globals, &[], &[beam]);
    }

    /// The "X" over the waypoint with its distance, and inside the marked
    /// place the prompt for the escape key.
    pub(super) fn draw_mission_waypoint(
        &self,
        screen: (u32, u32),
        scale: f32,
        out: &mut Vec<Sprite>,
    ) {
        let h = &self.hunt;
        let Some(mark) = h.mission_waypoint() else {
            return;
        };
        let layers = waypoint_layers(
            h.paused || h.show_exit() || self.dialog_open(),
            h.mission_escape_offered(),
            h.map_mode,
        );
        let (sw, sh) = (screen.0 as f32, screen.1 as f32);
        let scale = scale.max(1.0);
        let px = 8.0 * scale;
        if layers.prompt {
            let t = self.escape_prompt();
            let w = self.hud.label_width(px * 1.5, &t);
            let (x, y, pad) = ((sw - w) / 2.0, sh * 0.2, 4.0 * scale);
            // A dark backing: the beam and the foliage run behind the line.
            out.extend(self.hud.rect(
                x - pad,
                y - pad,
                w + 2.0 * pad,
                px * 1.5 + 2.0 * pad,
                [0.0, 0.0, 0.0, 0.65],
            ));
            out.extend(self.hud.label(x, y, px * 1.5, BLUE, &t));
        }
        if !layers.marker {
            return;
        }
        let far = self.view.radius as f32 * CELL * 1.5;
        let proj = crate::camera::projection(sw / sh.max(1.0), far, self.view.zoom);
        let at = [
            mark.x,
            self.view.area().land_up_h(mark.x, mark.z) + MARKER_LIFT,
            mark.z,
        ];
        let (x, y) = marker_at(self.view.cam.view(), proj, at, (sw, sh), 24.0 * scale);
        self.draw_x(x, y, scale, out);
        let d = ((mark.x - h.player.x).powi(2) + (mark.z - h.player.z).powi(2)).sqrt();
        let metres = (d / 64.0) as i32;
        let t = if h.room.options.sys != 0 {
            c2_core::text::trf(c2_core::text::Key::InHuntDistanceFt, &[&(metres * 3)])
        } else {
            c2_core::text::trf(c2_core::text::Key::InHuntDistanceM, &[&metres])
        };
        let w = self.hud.label_width(px, &t);
        out.extend(self.hud.label(x - w / 2.0, y + 9.0 * scale, px, BLUE, &t));
    }

    /// The prompt, naming the control that opens the leave prompt.
    fn escape_prompt(&self) -> String {
        if self.touch_user() {
            return c2_core::text::tr(c2_core::text::Key::InHuntTapMenuToEscape).into();
        }
        let key = if self.pad_last {
            self.setup.pc.pad_map.button_of(Pad::Exit).name()
        } else {
            "Esc"
        };
        c2_core::text::trf(c2_core::text::Key::InHuntPressKeyToEscape, &[&key])
    }

    /// An "X" of small squares, dark-rimmed, centred on (`x`, `y`).
    fn draw_x(&self, x: f32, y: f32, scale: f32, out: &mut Vec<Sprite>) {
        const ARM: i32 = 6;
        let dot = scale;
        for (grow, colour) in [(scale, [0.0, 0.0, 0.0, 0.8]), (0.0, BLUE)] {
            for i in -ARM..=ARM {
                for side in [-1.0, 1.0] {
                    let (dx, dy) = (i as f32 * dot, i as f32 * dot * side);
                    let s = 2.0 * dot + 2.0 * grow;
                    out.extend(
                        self.hud
                            .rect(x + dx - s / 2.0, y + dy - s / 2.0, s, s, colour),
                    );
                }
            }
        }
    }

    /// The mission's places on the open map, in map pixels from its corner
    /// `origin`: a blue circle round each, with a dot at its centre.
    pub(super) fn mission_map(
        &self,
        origin: (f32, f32),
        scale: f32,
        marks: &[MissionMark],
    ) -> Vec<Sprite> {
        let mut out = Vec::new();
        let mut dot = |x: f32, y: f32, side: f32, c: [f32; 4]| {
            out.extend(self.hud.rect(
                origin.0 + (x - side / 2.0 + 1.0) * scale,
                origin.1 + (y - side / 2.0 + 1.0) * scale,
                side * scale,
                side * scale,
                c,
            ));
        };
        for mark in marks {
            let (cx, cy) = (mark.x / 1024.0, mark.z / 1024.0);
            let r = (mark.radius / 1024.0).max(CIRCLE_MIN);
            for (side, colour) in [(3.0, [0.0, 0.0, 0.0, 0.8]), (1.5, BLUE)] {
                for i in 0..48 {
                    let a = i as f32 / 48.0 * std::f32::consts::TAU;
                    dot(cx + a.cos() * r, cy + a.sin() * r, side, colour);
                }
                dot(cx, cy, side + 1.0, colour);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_far_beacon_stands_in_the_places_direction_within_range() {
        assert_eq!(beacon_spot((0.0, 0.0), (30.0, 40.0), 100.0), (30.0, 40.0));
        let (x, z) = beacon_spot((0.0, 0.0), (300.0, 400.0), 100.0);
        assert!((x - 60.0).abs() < 0.001 && (z - 80.0).abs() < 0.001);
    }

    #[test]
    fn the_open_map_keeps_the_escape_prompt_and_hides_the_marker() {
        let shown = |prompt, marker| Layers { prompt, marker };
        assert_eq!(waypoint_layers(false, true, true), shown(true, false));
        assert_eq!(waypoint_layers(false, true, false), shown(true, true));
        assert_eq!(waypoint_layers(false, false, false), shown(false, true));
        assert_eq!(waypoint_layers(true, true, true), shown(false, false));
        assert_eq!(waypoint_layers(true, true, false), shown(false, false));
    }

    #[test]
    fn the_marker_stays_on_screen_and_on_the_places_side() {
        let view = Mat4::IDENTITY; // Looking toward -z.
        let proj = crate::camera::projection(2.0, 100_000.0, 1.0);
        let at = |p| marker_at(view, proj, p, (800.0, 400.0), 20.0);
        let (x, y) = at([0.0, 0.0, -1000.0]);
        assert!((x - 400.0).abs() < 0.5 && (y - 200.0).abs() < 0.5, "ahead");
        assert_eq!(at([100_000.0, 0.0, -1000.0]).0, 780.0, "off to the right");
        assert!(
            (at([-500.0, 0.0, 1000.0]).0 - 20.0).abs() < 0.5,
            "behind, left"
        );
        assert!(
            (at([0.0, 0.0, 1000.0]).1 - 380.0).abs() < 0.5,
            "straight behind"
        );
    }
}
