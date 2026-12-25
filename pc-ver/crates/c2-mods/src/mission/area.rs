//! The drawn shapes of a defend mission, in cells: which cells a circle or a
//! polygon covers, and whether a spawn zone keeps its one cell of clear
//! ground from the guarded area.

use c2_formats::mission::DefendArea;

/// Whether cell `(x, z)` is in `shape`. A circle takes its cells' centres;
/// a polygon is tested by ray casting at the cell's centre.
pub fn covers(shape: &DefendArea, x: i64, z: i64) -> bool {
    match shape {
        DefendArea::Circle {
            cell: [cx, cz],
            radius,
        } => {
            let (dx, dz) = (x - i64::from(*cx), z - i64::from(*cz));
            let r = i64::from(*radius);
            dx * dx + dz * dz <= r * r
        }
        DefendArea::Polygon(points) => inside(points, x, z),
    }
}

/// Even-odd ray casting from the centre of cell `(x, z)`.
fn inside(points: &[[i32; 2]], x: i64, z: i64) -> bool {
    let (px, pz) = (x as f64 + 0.5, z as f64 + 0.5);
    let mut inside = false;
    let n = points.len();
    for i in 0..n {
        let [x1, z1] = points[i].map(f64::from);
        let [x2, z2] = points[(i + 1) % n].map(f64::from);
        if (z1 > pz) != (z2 > pz) && px < (x2 - x1) * (pz - z1) / (z2 - z1) + x1 {
            inside = !inside;
        }
    }
    inside
}

/// The cells `(min_x, min_z, max_x, max_z)` that hold a shape, inclusive.
fn bounds(shape: &DefendArea) -> (i64, i64, i64, i64) {
    match shape {
        DefendArea::Circle {
            cell: [cx, cz],
            radius,
        } => {
            let (cx, cz, r) = (i64::from(*cx), i64::from(*cz), i64::from(*radius));
            (cx - r, cz - r, cx + r, cz + r)
        }
        DefendArea::Polygon(points) => points.iter().fold(
            (i64::MAX, i64::MAX, i64::MIN, i64::MIN),
            |(a, b, c, d), [x, z]| {
                let (x, z) = (i64::from(*x), i64::from(*z));
                (a.min(x), b.min(z), c.max(x), d.max(z))
            },
        ),
    }
}

/// Whether a cell of `spawn` is the guarded area's own cell or next to one:
/// the spawn zone must keep one cell of clear ground from the guard.
pub fn too_close(guard: &DefendArea, spawn: &DefendArea) -> bool {
    let (g0, g1, g2, g3) = bounds(guard);
    let (s0, s1, s2, s3) = bounds(spawn);
    // A spawn cell can only be too close inside the guard's box grown by one
    // cell, and inside the spawn's own box.
    let (x0, x1) = ((g0 - 1).max(s0), (g2 + 1).min(s2));
    let (z0, z1) = ((g1 - 1).max(s1), (g3 + 1).min(s3));
    if x0 > x1 || z0 > z1 {
        return false;
    }
    (z0..=z1).any(|z| {
        (x0..=x1).any(|x| {
            covers(spawn, x, z)
                && (-1..=1).any(|dz| (-1..=1).any(|dx| covers(guard, x + dx, z + dz)))
        })
    })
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
        assert!(covers(&c, 10, 10) && covers(&c, 12, 10) && covers(&c, 11, 11));
        assert!(!covers(&c, 13, 10) && !covers(&c, 12, 12));
    }

    #[test]
    fn a_polygon_covers_its_inside_only() {
        let square = DefendArea::Polygon(vec![[0, 0], [4, 0], [4, 4], [0, 4]]);
        assert!(covers(&square, 1, 1) && covers(&square, 3, 3));
        assert!(!covers(&square, 5, 1) && !covers(&square, -1, 2));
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
