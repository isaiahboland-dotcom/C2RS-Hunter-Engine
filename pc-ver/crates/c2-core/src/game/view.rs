//! Camera, map overview, binoculars and scope queries.

#[cfg(not(feature = "std"))]
#[allow(unused_imports)]
use crate::portable_math::FloatMath;
#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};

use super::{Hunt, HuntInput, WeaponState};
use crate::area::Area;
use crate::dino::{Character, Species};
use crate::trace::trace_look;

/// Minimum forward depth (1.0 m) for binocular identification.
const BINOC_NEAR: f32 = 64.0;

/// World-space AABB `(min, max)` of a character from its species' model bounds
/// rotated by yaw and scaled, or a fallback box around `c.pos` when the model
/// has no bounds.
fn character_aabb(c: &Character, sp: Option<&Species>) -> ([f32; 3], [f32; 3]) {
    if let Some((bmin, bmax)) = sp.and_then(|s| s.bounds) {
        let (sin_a, cos_a) = c.alpha.sin_cos();
        let corners = [
            (bmin[0], bmin[2]),
            (bmax[0], bmin[2]),
            (bmin[0], bmax[2]),
            (bmax[0], bmax[2]),
        ];
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_z = f32::INFINITY;
        let mut max_z = f32::NEG_INFINITY;
        for (mx, mz) in corners {
            let wx = (mx * sin_a + mz * cos_a) * c.scale + c.pos[0];
            let wz = (mz * sin_a - mx * cos_a) * c.scale + c.pos[2];
            min_x = min_x.min(wx);
            max_x = max_x.max(wx);
            min_z = min_z.min(wz);
            max_z = max_z.max(wz);
        }
        let min_y = bmin[1] * c.scale + c.pos[1];
        let max_y = bmax[1] * c.scale + c.pos[1];
        ([min_x, min_y, min_z], [max_x, max_y, max_z])
    } else {
        let r = sp.map_or(128.0, |s| s.info.radius.max(64.0)) * c.scale;
        (
            [c.pos[0] - r, c.pos[1], c.pos[2] - r],
            [c.pos[0] + r, c.pos[1] + 440.0 * c.scale, c.pos[2] + r],
        )
    }
}

/// Ray-AABB slab test returning `(t_min, t_max)` when `t_max >= t_min` and
/// `t_max >= 0.0`.
fn ray_aabb(origin: [f32; 3], dir: [f32; 3], bmin: [f32; 3], bmax: [f32; 3]) -> Option<(f32, f32)> {
    let mut t_min = f32::NEG_INFINITY;
    let mut t_max = f32::INFINITY;
    for k in 0..3 {
        if dir[k] == 0.0 {
            if origin[k] < bmin[k] || origin[k] > bmax[k] {
                return None;
            }
        } else {
            let inv = 1.0 / dir[k];
            let mut t0 = (bmin[k] - origin[k]) * inv;
            let mut t1 = (bmax[k] - origin[k]) * inv;
            if t0 > t1 {
                core::mem::swap(&mut t0, &mut t1);
            }
            t_min = t_min.max(t0);
            t_max = t_max.min(t1);
            if t_max < t_min {
                return None;
            }
        }
    }
    (t_max >= 0.0).then_some((t_min, t_max))
}

/// What the binoculars show about the animal in the cross-hairs.
#[derive(Debug, Clone, PartialEq)]
pub struct LifeInfo {
    pub index: usize,
    pub name: String,
    /// Tonnes (`Mass * scale^2`).
    pub weight: f32,
    /// World units.
    pub distance: f32,
}

impl Hunt {
    /// Camera position and angles for rendering.
    pub fn camera(&self) -> ([f32; 3], f32, f32) {
        match &self.death {
            Some(d) => {
                // The orbit position eases toward its circle. Its orbit
                // angle is not the actual direction to the watched body.
                let alpha = self
                    .herd
                    .demo_index
                    .and_then(|i| self.herd.chars.get(i))
                    .map_or(d.alpha, |c| {
                        (c.pos[0] - d.pos[0]).atan2(d.pos[2] - c.pos[2])
                    });
                (d.pos, alpha, d.beta)
            }
            None => {
                let (a, b) = self.player.camera_angles();
                (self.player.eye(), a, b)
            }
        }
    }

    /// `GenerateMapImage`: the 256x256 overview (1 pixel per 4 cells) made
    /// from each cell's texture ([`c2_formats::overview`]).
    pub fn map_image(area: &Area) -> Vec<u16> {
        c2_formats::overview::image(&area.map, &area.rsc)
    }

    /// `ToggleBinocular` and the +/- power keys.
    pub(super) fn binoculars(&mut self, input: &HuntInput, dt: i32) {
        #[cfg(feature = "hunt-diagnostics")]
        self.prof.mark(0);
        #[cfg(feature = "hunt-diagnostics")]
        if let Some(log) = self.prof.diagnostic_state {
            log(
                input.toggle_binoculars as u32,
                (self.weapons.state == WeaponState::Hidden) as u32,
                self.player.underwater as u32,
                self.health,
                self.bin_mode as u32,
            );
        }
        // With binoculars already off and no toggle, there is nothing to update.
        if !input.toggle_binoculars && !self.bin_mode {
            return;
        }
        if input.toggle_binoculars
            && self.weapons.state == WeaponState::Hidden
            && !self.player.underwater
            && self.health > 0
        {
            self.bin_mode = !self.bin_mode;
        }
        #[cfg(feature = "hunt-diagnostics")]
        self.prof.mark(0);
        if self.player.underwater {
            self.bin_mode = false;
        }
        #[cfg(feature = "hunt-diagnostics")]
        self.prof.mark(0);
        if self.bin_mode {
            let k = self.bin_power * dt as f32 / 4000.0;
            if input.zoom_in {
                self.bin_power += k;
            }
            if input.zoom_out {
                self.bin_power -= k;
            }
            self.bin_power = self.bin_power.clamp(1.5, 3.0);
        }
        #[cfg(feature = "hunt-diagnostics")]
        self.prof.mark(0);
    }

    /// Field-of-view magnification: binoculars, or the sniper scope while a
    /// scoped weapon is out.
    pub fn zoom(&self) -> f32 {
        if self.bin_mode {
            self.bin_power
        } else if self.scoped() {
            match self
                .weapons
                .info
                .get(self.weapons.current)
                .and_then(|i| i.mee.as_ref())
            {
                Some(m) => m.zoom.max(0.1),
                None => 3.0,
            }
        } else {
            1.0
        }
    }

    /// Looking through the current weapon's scope (zoomed): optic mode,
    /// the weapon out, and (an `unzoom` dialect weapon) ready.
    fn scoped(&self) -> bool {
        let w = &self.weapons;
        let unzoomed = w
            .info
            .get(w.current)
            .and_then(|i| i.mee.as_ref())
            .is_some_and(|m| m.unzoom && w.state != WeaponState::Ready);
        w.optic_mode && w.state != WeaponState::Hidden && self.death.is_none() && !unzoomed
    }

    /// Cross-hairs on the view model's aim point (`DrawOpticCross`): the
    /// original's when scoped; a dialect weapon's only with `cross` (scoped,
    /// or out without a scope), not while it `unzoom`s.
    pub fn scope_cross(&self) -> bool {
        let w = &self.weapons;
        if self.bin_mode || self.death.is_some() || w.state == WeaponState::Hidden {
            return false;
        }
        match w.info.get(w.current).map(|i| (i, i.mee.as_ref())) {
            Some((i, Some(m))) => {
                m.cross
                    && (!i.optic || w.optic_mode)
                    && (!m.unzoom || w.state == WeaponState::Ready)
            }
            Some((_, None)) => self.scoped(),
            None => false,
        }
    }

    /// The cross-hairs' colour (RGBA): a dialect weapon's own, solid
    /// (the Modder's Edition's `Render_Cross`); the original's is 0x000010
    /// at half strength (`DrawOpticCross`).
    pub fn scope_cross_rgba(&self) -> [u8; 4] {
        let w = &self.weapons;
        match w.info.get(w.current).and_then(|i| i.mee.as_ref()) {
            Some(m) => {
                let [r, g, b] = m.cross_colour;
                [r, g, b, 255]
            }
            None => [0, 0, 16, 128],
        }
    }

    /// Crouching or holding the breath steadies both the view model and the
    /// shot direction; with `rifle_sway` off there is none.
    pub fn weapon_sway(&self) -> (f32, f32) {
        if !self.opts.rifle_sway
            || self.breath.holding
            || self.player.head_y < crate::player::HEAD_STAND
        {
            (0.0, 0.0)
        } else if self.classic_hunter() {
            // Classic survival: the sway held at its least.
            self.weapons
                .sway_with(super::survival::tuning::SWAY, self.real_time)
        } else {
            self.weapons.sway(self.real_time)
        }
    }

    pub fn life_info(&self, area: &Area) -> Option<LifeInfo> {
        self.life_info_with_range(area, self.opts.render_r.max(self.opts.view_r))
    }

    /// Binocular identification within the renderer's active radius, in cells,
    /// capped at 1,000 metres.
    /// Backends drawing beyond the simulation's range can supply that radius
    /// without extending AI activation or animal replacement distances.
    pub fn life_info_with_range(&self, area: &Area, render_cells: i32) -> Option<LifeInfo> {
        if !self.bin_mode {
            return None;
        }
        let (cam, alpha, beta) = self.camera();
        let (sa, ca) = alpha.sin_cos();
        let (sb, cb) = beta.sin_cos();
        // Forward unit vector matching the -rz axis of the RotateVector transform below.
        let dir = [cb * sa, -sb, -cb * ca];
        // Hunt2.cpp::ScanLifeForms uses ctViewR, the original draw radius.
        // Extended views must use their actual draw radius here as well.
        let view_r = (render_cells.max(0) as f32 * crate::CELL).min(1000.0 * 64.0);
        let mut best_hit: Option<(usize, f32)> = None;
        let mut best_cone: Option<(usize, f32)> = None;
        for (i, c) in self.herd.chars.iter().enumerate() {
            // `HideBinoc` animals are passed over (Modder's Edition
            // Hunt.cpp::ScanLifeForms), so one behind them can be named.
            let sp = self.herd.species.get(c.ctype);
            let hidden = sp.is_some_and(|s| s.tuning.hide_binoc);
            if c.health == 0 || hidden {
                continue;
            }
            let (bmin, bmax) = character_aabb(c, sp);
            let center = [
                0.5 * (bmin[0] + bmax[0]),
                0.5 * (bmin[1] + bmax[1]),
                0.5 * (bmin[2] + bmax[2]),
            ];
            // RotateVector: into camera space.
            let (x, y, z) = (center[0] - cam[0], center[1] - cam[1], center[2] - cam[2]);
            let rx = x * ca + z * sa;
            let vz = z * ca - x * sa;
            let ry = y * cb - vz * sb;
            let rz = vz * cb + y * sb;
            let d = (rx * rx + ry * ry + rz * rz).sqrt();
            if rz > -BINOC_NEAR || d > view_r {
                continue;
            }
            // Stage 1: direct forward-ray intersection with the world-space AABB.
            if let Some((t_min, t_max)) = ray_aabb(cam, dir, bmin, bmax) {
                if t_max >= BINOC_NEAR {
                    let t_hit = t_min.max(0.0);
                    if best_hit.is_none_or(|(_, bd)| t_hit < bd) {
                        let hit_pt = [
                            cam[0] + dir[0] * t_hit,
                            cam[1] + dir[1] * t_hit,
                            cam[2] + dir[2] * t_hit,
                        ];
                        if !trace_look(area, hit_pt, cam).0 {
                            best_hit = Some((i, t_hit));
                        }
                    }
                    continue;
                }
            }
            // Stage 2: tight angular cone fallback aimed at the AABB center.
            // Zooming in requires finer aim; the old 0.15 cone could select
            // animals ~150 m off-axis at 1 km.
            if best_hit.is_none()
                && (rx.abs() + ry.abs()) * self.bin_power / -rz <= 0.05
                && best_cone.is_none_or(|(_, bd)| d < bd)
                && !trace_look(area, center, cam).0
            {
                best_cone = Some((i, d));
            }
        }
        let (i, _) = best_hit.or(best_cone)?;
        let c = &self.herd.chars[i];
        let info = &self.herd.species.get(c.ctype)?.info;
        let p = &self.player;
        let distance =
            ((c.pos[0] - p.x).powi(2) + (c.pos[1] - p.y).powi(2) + (c.pos[2] - p.z).powi(2)).sqrt();
        Some(LifeInfo {
            index: i,
            name: info.name.clone(),
            weight: info.mass * c.scale * c.scale,
            distance,
        })
    }
}
