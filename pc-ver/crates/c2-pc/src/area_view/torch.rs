//! Where the flashlight's shadows are cast from (`render::torch_map`).

use super::AreaView;
use crate::render::torch_map::{held_at, Beam};
use c2_core::area::Area;
use glam::Vec3;

/// The shares of the way to the held torch tried in turn, longest first.
const SHARES: [f32; 5] = [1.0, 0.8, 0.6, 0.4, 0.2];

/// Room kept beyond the torch, world units.
const CLEARANCE: f32 = 12.0;

/// Where the torch is for an eye at `eye` looking along `forward` (unit): held
/// at the side, drawn in toward the eye where the ground or an object is in
/// the way, so that it is never inside a trunk or a slope.
fn torch_at(area: &Area, eye: Vec3, forward: Vec3) -> Vec3 {
    let held = held_at(forward);
    let room = held.normalize_or_zero() * CLEARANCE;
    let ends = SHARES.map(|k| (eye + held * k + room).to_array());
    let blocked = c2_core::trace::sight_blocked(area, eye.to_array(), &ends);
    let share = SHARES.iter().zip(blocked).find(|(_, hit)| !hit);
    eye + held * share.map_or(0.0, |(k, _)| *k)
}

impl AreaView {
    /// The flashlight's beam and its map's size, when it casts this frame:
    /// Overhauled graphics' look and the flashlight on, a tier that has the
    /// map, and not under water, where no light casts (`rt_light`) and the
    /// fog hides what the beam would reach.
    pub(super) fn torch_beam(&self) -> Option<(Beam, u32)> {
        if !self.look().on || !self.flashlight || self.underwater_fog.is_some() {
            return None;
        }
        let size = self.rt_tier.torch_map()?;
        let forward = self.cam.forward();
        let beam = Beam {
            pos: torch_at(&self.area, self.cam.pos, forward),
            forward,
            narrow: self.narrow_flashlight,
        };
        Some((beam, size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use c2_formats::map::MAP_SIZE;

    #[test]
    fn the_torch_is_held_out_in_the_open_and_drawn_in_beside_a_slope() {
        let mut area = Area::flat(10);
        let eye = Vec3::new(500.0 * 256.0 + 250.0, 750.0, 500.0 * 256.0 + 128.0);
        let open = torch_at(&area, eye, Vec3::NEG_Z);
        assert_eq!(open, eye + held_at(Vec3::NEG_Z));
        // Steep ground right beside the eye, on the torch's side.
        for y in 498..504 {
            for x in 501..504 {
                area.map.height[y * MAP_SIZE + x] = if x == 501 { 11 } else { 60 };
            }
        }
        let tight = torch_at(&area, eye, Vec3::NEG_Z);
        assert!((tight - eye).length() < (open - eye).length(), "{tight:?}");
        let ground = area.land_height(tight.x, tight.z);
        assert!(tight.y > ground, "{tight:?} under {ground}");
    }
}
