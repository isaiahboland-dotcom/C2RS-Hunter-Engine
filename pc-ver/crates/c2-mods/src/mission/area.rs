//! The drawn shapes of a defend mission, in cells: whether a spawn zone
//! keeps its one cell of clear ground from the guarded area. The shapes
//! themselves answer their cell tests in `c2_formats::mission::DefendArea`.

use c2_formats::mission::DefendArea;

/// Whether a cell of `spawn` is the guarded area's own cell or next to one:
/// the spawn zone must keep one cell of clear ground from the guard.
pub fn too_close(guard: &DefendArea, spawn: &DefendArea) -> bool {
    let (g0, g1, g2, g3) = guard.bounds();
    let (s0, s1, s2, s3) = spawn.bounds();
    // A spawn cell can only be too close inside the guard's box grown by one
    // cell, and inside the spawn's own box.
    let (x0, x1) = ((g0 - 1).max(s0), (g2 + 1).min(s2));
    let (z0, z1) = ((g1 - 1).max(s1), (g3 + 1).min(s3));
    if x0 > x1 || z0 > z1 {
        return false;
    }
    (z0..=z1).any(|z| (x0..=x1).any(|x| spawn.covers(x, z) && guard.reaches(x, z)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle(x: i32, z: i32, r: u32) -> DefendArea {
        DefendArea::Circle {
            cell: [x, z],
            radius: r,
        }
    }

    #[test]
    fn a_circle_covers_its_cells_within_the_radius() {
        let c = circle(10, 10, 2);
        assert!(c.covers(10, 10) && c.covers(12, 10) && c.covers(11, 11));
        assert!(!c.covers(13, 10) && !c.covers(12, 12));
    }

    #[test]
    fn a_polygon_covers_its_inside_only() {
        let square = DefendArea::Polygon(vec![[0, 0], [4, 0], [4, 4], [0, 4]]);
        assert!(square.covers(1, 1) && square.covers(3, 3));
        assert!(!square.covers(5, 1) && !square.covers(-1, 2));
    }

    #[test]
    fn a_spawn_zone_needs_one_cell_of_clear_ground() {
        // The guard covers x = -3..=3 on z = 0. Cell x = 4 is clear ground;
        // a spawn at x = 4 would touch the guard, one from x = 5 does not.
        let guard = circle(0, 0, 3);
        assert!(too_close(&guard, &circle(5, 0, 1)), "touching at x = 4");
        assert!(!too_close(&guard, &circle(6, 0, 1)), "one clear cell");
        assert!(too_close(&guard, &circle(1, 0, 1)), "overlap");
        assert!(!too_close(&guard, &circle(40, 40, 3)), "far away");
    }
}
