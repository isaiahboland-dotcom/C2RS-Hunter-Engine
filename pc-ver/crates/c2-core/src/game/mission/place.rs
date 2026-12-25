//! Where a wave animal starts. A drawn spawn zone is used as drawn. Without
//! one, a horde's and a defend's animals start on clear ground at survival's
//! standoff from the hunter, never against a defended area. When that ring
//! has no clear ground, any clear ground that is not against the defended
//! area will do.

#[cfg(not(feature = "std"))]
#[allow(unused_imports)]
use crate::portable_math::FloatMath;

use c2_formats::mission::DefendArea;

use crate::area::Area;
use crate::dino::eco::Spawn;
use crate::game::Hunt;
use crate::rng::MsRand;
use crate::CELL;

/// The standoff of a wave's spot from the hunter, cells: survival's spawn
/// distance (its found arena's 48 to 80 cells).
const STANDOFF: (f32, f32) = (48.0, 80.0);
/// Spots tried in each part of the search.
const TRIES: usize = 33;
/// The cells a wave may start in: the placement check refuses the outer
/// ones (`check_place_collision_survival`).
const MAP_CELLS: (i64, i64) = (4, 1020);

/// A cell `(x, z)` picked uniformly from the inclusive range `lo..=hi`.
fn uniform(rng: &mut MsRand, lo: i64, hi: i64) -> i64 {
    lo + i64::from(rng.r_rand((hi - lo) as i32))
}

/// A cell at a random distance in `min..=max` cells from `centre` (cells).
fn ring_cell(rng: &mut MsRand, centre: (f32, f32), (min, max): (f32, f32)) -> (i64, i64) {
    let angle = rng.r_rand(3599) as f32 * (core::f32::consts::TAU / 3600.0);
    let dist = min + rng.r_rand(1000) as f32 / 1000.0 * (max - min);
    let x = centre.0 + dist * libm::cosf(angle);
    let z = centre.1 + dist * libm::sinf(angle);
    (libm::roundf(x) as i64, libm::roundf(z) as i64)
}

impl Hunt {
    /// A spot (world units, on the ground) where a wave animal of `ctype`
    /// starts. Inside `zone` when one is drawn, else on the standoff ring
    /// round the hunter, else on any clear ground. `guard` is the defended
    /// area, which a spot never touches.
    pub(super) fn wave_spot(
        &mut self,
        area: &Area,
        ctype: usize,
        guard: Option<&DefendArea>,
        zone: Option<&DefendArea>,
    ) -> Option<(f32, f32)> {
        if let Some(z) = zone {
            let (x0, z0, x1, z1) = z.bounds();
            let (x0, z0) = (x0.max(MAP_CELLS.0), z0.max(MAP_CELLS.0));
            let (x1, z1) = (x1.min(MAP_CELLS.1), z1.min(MAP_CELLS.1));
            if x0 > x1 || z0 > z1 {
                return None;
            }
            return self.spot_where(area, ctype, guard, Some(z), TRIES * 4, |rng| {
                (uniform(rng, x0, x1), uniform(rng, z0, z1))
            });
        }
        let centre = (self.player.x / CELL, self.player.z / CELL);
        if let Some(s) = self.spot_where(area, ctype, guard, None, TRIES, |rng| {
            ring_cell(rng, centre, STANDOFF)
        }) {
            return Some(s);
        }
        self.spot_where(area, ctype, guard, None, TRIES * 4, |rng| {
            (
                uniform(rng, MAP_CELLS.0, MAP_CELLS.1),
                uniform(rng, MAP_CELLS.0, MAP_CELLS.1),
            )
        })
    }

    /// The first of `tries` cells from `pick` that is clear ground, not
    /// against `guard`, inside `zone` when one is given, and far enough from
    /// the hunter for `ctype`.
    fn spot_where(
        &mut self,
        area: &Area,
        ctype: usize,
        guard: Option<&DefendArea>,
        zone: Option<&DefendArea>,
        tries: usize,
        mut pick: impl FnMut(&mut MsRand) -> (i64, i64),
    ) -> Option<(f32, f32)> {
        let hunter = (self.player.x, self.player.z);
        for _ in 0..tries {
            let (cx, cz) = pick(&mut self.rng);
            let on_map = (MAP_CELLS.0..=MAP_CELLS.1).contains(&cx)
                && (MAP_CELLS.0..=MAP_CELLS.1).contains(&cz);
            if !on_map
                || guard.is_some_and(|g| g.reaches(cx, cz))
                || zone.is_some_and(|z| !z.covers(cx, cz))
            {
                continue;
            }
            let mut p = [(cx as f32 + 0.5) * CELL, 0.0, (cz as f32 + 0.5) * CELL];
            // The survival placement check: true when the spot is refused.
            if crate::dino::check_place_collision_survival(area, &mut p) {
                continue;
            }
            if self
                .herd
                .hunter_clear(Spawn::Extra, Some(ctype), &p, hunter)
            {
                return Some((p[0], p[2]));
            }
        }
        None
    }
}
