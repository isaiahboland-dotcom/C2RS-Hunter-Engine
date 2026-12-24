//! The path checks stop early ([`Character::look_for_a_way_by`]'s limit) and
//! the fish's depth test takes one pass. [`old`] keeps the full counts they
//! replaced, and both kinds of [`PathChecks`] must choose the same headings
//! and reach the same places as it.

use alloc::{vec, vec::Vec};

use c2_formats::mee::Region;
use c2_formats::model::StaticModel;
use c2_formats::rsc::{Object, ObjectInfo, Water};

use super::mee::{mee_ai, MeeInfo};
use super::*;
use crate::area::{cell_flags, idx, Area};

/// The checks as they were: all 20 samples of all 25 headings, both depth
/// limits over all 9 points, heights taken on dry ground too.
mod old {
    use super::*;

    pub fn look_for_a_way_by(c: &mut Character, path: impl Fn(&Character) -> i32) {
        let alpha = c.tgalpha;
        let mut dalpha = 15.0f32;
        let mut afound = alpha;
        let mut maxp = 16;
        if c.direct_wave || path(c) == 0 {
            c.no_way_cnt = 0;
            return;
        }
        c.no_way_cnt += 1;
        for i in 0..12 {
            for sign in [1.0, -1.0] {
                c.tgalpha = alpha + sign * dalpha * PI / 180.0;
                let curp = path(c) + (i >> 1);
                if curp == 0 {
                    return;
                }
                if curp < maxp {
                    maxp = curp;
                    afound = c.tgalpha;
                }
            }
            dalpha += 15.0;
        }
        c.tgalpha = afound;
    }

    fn depth(area: &Area, x: f32, z: f32) -> f32 {
        area.land_up_h(x, z) - area.land_height(x, z)
    }

    fn all_around(x: f32, z: f32, f: impl Fn(f32, f32) -> bool) -> bool {
        [-256.0, 0.0, 256.0]
            .iter()
            .all(|&dx| [-256.0, 0.0, 256.0].iter().all(|&dz| f(x + dx, z + dz)))
    }

    pub fn deep_around(area: &Area, x: f32, z: f32, limit: f32) -> bool {
        !all_around(x, z, |x, z| depth(area, x, z) <= limit)
    }

    fn off_or_avoided(v: &[f32; 3], avoid: &[Region]) -> bool {
        let (cx, cz) = ((v[0] as i32) / 256, (v[2] as i32) / 256);
        let walk = crate::collide::WALK_CELLS;
        !walk.contains(&cx)
            || !walk.contains(&cz)
            || avoid
                .iter()
                .any(|r| cx > r.xmin && cx < r.xmax && cz > r.ymin && cz < r.ymax)
    }

    pub fn fish(area: &Area, v: &[f32; 3], (lo, hi): (f32, f32), avoid: &[Region]) -> bool {
        off_or_avoided(v, avoid)
            || deep_around(area, v[0], v[2], hi)
            || !all_around(v[0], v[2], |x, z| depth(area, x, z) >= lo)
    }

    /// The brachiosaurs' ground test: `CheckPlaceCollision` without its
    /// water and avoided-region parts.
    fn ground(area: &Area, v: &mut [f32; 3]) -> bool {
        let h = area.land_height(v[0], v[2]);
        if (h - v[1]).abs() > 64.0 {
            return true;
        }
        // Then the slope and the objects, as the common check has them.
        v[1] = h;
        check_place_collision(area, v, false, true)
    }

    pub fn brahi(area: &Area, v: &mut [f32; 3], avoid: &[Region]) -> bool {
        off_or_avoided(v, avoid) || deep_around(area, v[0], v[2], 550.0) || ground(area, v)
    }

    /// A swimmer's (`wc` off); the other kind never asks the depth.
    pub fn land_brahi(area: &Area, v: &mut [f32; 3], avoid: &[Region], level: f32) -> bool {
        off_or_avoided(v, avoid) || deep_around(area, v[0], v[2], level) || ground(area, v)
    }

    /// `n` samples along `tgalpha`, `step` apart, counted in full.
    pub fn count(c: &Character, step: f32, mut blocked: impl FnMut(&mut [f32; 3]) -> bool) -> i32 {
        let (lx, lz) = (c.tgalpha.cos(), c.tgalpha.sin());
        let mut p = c.pos;
        let mut n = 0;
        for _ in 0..20 {
            p[0] += lx * step;
            p[2] += lz * step;
            n += i32::from(blocked(&mut p));
        }
        n
    }

    pub fn path_danger(c: &Character, area: &Area, step: f32, avoid: &[Region]) -> i32 {
        let (lx, lz) = (c.tgalpha.cos(), c.tgalpha.sin());
        let mut p = c.pos;
        let mut n = 0;
        for _ in 0..20 {
            p[0] += lx * step;
            p[2] += lz * step;
            n += i32::from(brahi(area, &mut p, avoid));
            p[0] += lx * 64.0;
            p[2] += lz * 64.0;
            n += i32::from(check_place_collision_avoid(area, &mut p, true, true, avoid));
        }
        n
    }

    /// `MoveCharacterFish`.
    pub fn move_fish(c: &mut Character, dx: f32, dz: f32, blocked: impl Fn(&[f32; 3]) -> bool) {
        let at = |k: f32| [c.pos[0] + dx * k, c.pos[1], c.pos[2] + dz * k];
        if blocked(&c.pos) {
            c.pos = at(0.5);
        } else if !blocked(&at(1.0)) {
            c.pos = at(1.0);
        } else {
            if !blocked(&at(0.5)) {
                c.pos = at(0.5);
            }
            c.pos[0] += dx / 4.0;
            c.pos[2] += dz / 4.0;
        }
    }
}

const SEEDS: core::ops::Range<u32> = 0..12;
/// The PC's checks and the consoles'.
const KINDS: [PathChecks; 2] = [PathChecks::Full, PathChecks::Quick];
/// Cells the scenes keep to, in the middle of the map.
const MID: usize = 480;
const SPAN: usize = 48;

/// Rolling ground with lakes and pools of several depths, big objects and
/// some water cells whose bed rises above the surface.
fn wild_area(seed: u32) -> Area {
    let mut rng = MsRand::new(seed * 77 + 5);
    let mut area = Area::flat(40);
    area.rsc.waters = [30, 42, 60]
        .iter()
        .map(|&level| Water {
            texture_index: 0,
            level,
            transp: 0.5,
            fog_rgb: 0,
        })
        .collect();
    area.rsc.objects = vec![Object {
        info: ObjectInfo {
            radius: 60,
            y_lo: 0,
            y_hi: 500,
            line_length: 0,
            line_intensity: 0,
            circle_radius: 0,
            circle_intensity: 0,
            flags: 0,
            grass_radius: 0,
            default_light: 0,
            last_ani_time: 0,
            bound_r: 0.0,
            reserved: [0; 16],
        },
        model: StaticModel::default(),
        sprite: vec![],
        animation: None,
    }];
    for y in MID - SPAN..MID + SPAN {
        for x in MID - SPAN..MID + SPAN {
            area.map.height[idx(x, y)] = 38 + rng.r_rand(4) as u8;
            if rng.r_rand(60) == 0 {
                area.map.objects[idx(x, y)] = 0;
            }
        }
    }
    for lake in 0..14 {
        let at = |rng: &mut MsRand| MID as i32 + rng.si_rand(SPAN as i32 - 14);
        let (cx, cy, r) = (at(&mut rng), at(&mut rng), 4 + rng.r_rand(8));
        let bed = [10, 25, 34, 45][lake % 4];
        let water = (lake % 3) as u8;
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                if (x - cx).pow(2) + (y - cy).pow(2) > r * r {
                    continue;
                }
                let i = idx(x as usize, y as usize);
                area.map.height[i] = (bed + rng.r_rand(3)) as u8;
                area.map.flags[i] |= cell_flags::WATER;
                area.map.water[i] = water;
                area.map.objects[i] = crate::area::NO_OBJECT;
            }
        }
    }
    area
}

fn regions() -> [Region; 2] {
    let r = |x: i32, y: i32| Region {
        xmin: MID as i32 + x,
        xmax: MID as i32 + x + 14,
        ymin: MID as i32 + y,
        ymax: MID as i32 + y + 14,
    };
    [r(-30, -20), r(8, 4)]
}

fn random_spot(area: &Area, rng: &mut MsRand) -> [f32; 3] {
    let at = |rng: &mut MsRand| (MID * 256) as f32 + rng.si_rand((SPAN as i32 - 8) * 256) as f32;
    let (x, z) = (at(rng), at(rng));
    [x, area.land_height(x, z), z]
}

/// How the compared headings came out, so a scene that never blocks (or
/// never clears) cannot pass for a comparison.
#[derive(Default, Debug)]
struct Seen {
    clear: u32,
    turned: u32,
    stuck: u32,
}

impl Seen {
    fn note(&mut self, before: f32, c: &Character) {
        if c.no_way_cnt == 0 {
            self.clear += 1;
        } else if c.tgalpha == before {
            self.stuck += 1;
        } else {
            self.turned += 1;
        }
    }

    fn check(&self, name: &str) {
        assert!(
            self.clear > 20 && self.turned > 20,
            "{name}: too few cases: {self:?}"
        );
    }
}

/// Walks an animal per route twice, once with `kind` and once with [`old`],
/// comparing the heading and the place bit for bit at every step.
fn walk_both(
    name: &str,
    new: impl Fn(&mut Character, &Area, &[Region]),
    old: impl Fn(&mut Character, &Area, &[Region]),
    step: impl Fn(&mut Character, &Area, &[Region], f32, f32, bool),
) {
    let avoided = regions();
    let mut seen = Seen::default();
    for seed in SEEDS {
        let area = wild_area(seed);
        let mut rng = MsRand::new(seed);
        for route in 0..24 {
            let avoid = if route % 2 == 0 { &avoided[..] } else { &[] };
            let start = Character {
                pos: random_spot(&area, &mut rng),
                ..Default::default()
            };
            let (mut a, mut b) = (start.clone(), start);
            for t in 0..40 {
                if t % 8 == 0 {
                    a.tgalpha = rng.r_rand(6283) as f32 / 1000.0;
                    b.tgalpha = a.tgalpha;
                }
                let before = a.tgalpha;
                new(&mut a, &area, avoid);
                old(&mut b, &area, avoid);
                seen.note(before, &a);
                assert_eq!(
                    (a.tgalpha.to_bits(), a.no_way_cnt),
                    (b.tgalpha.to_bits(), b.no_way_cnt),
                    "{name}: seed {seed} route {route} step {t} at {:?}",
                    a.pos
                );
                for (c, is_new) in [(&mut a, true), (&mut b, false)] {
                    let (dx, dz) = (c.tgalpha.cos() * 90.0, c.tgalpha.sin() * 90.0);
                    step(c, &area, avoid, dx, dz, is_new);
                }
                assert_eq!(
                    a.pos.map(f32::to_bits),
                    b.pos.map(f32::to_bits),
                    "{name}: seed {seed} route {route} step {t}"
                );
            }
        }
    }
    seen.check(name);
}

#[test]
fn land_animals_choose_the_same_headings() {
    for checks in KINDS {
        for (wc, mc) in [(true, true), (false, true), (false, false)] {
            walk_both(
                &alloc::format!("{checks:?} land wc {wc} mc {mc}"),
                |c, area, avoid| c.look_for_a_way_avoid(area, wc, mc, avoid, checks),
                |c, area, avoid| {
                    old::look_for_a_way_by(c, |c| {
                        old::count(c, 64.0, |p| {
                            check_place_collision_avoid(area, p, wc, mc, avoid)
                        })
                    });
                },
                |c, area, avoid, dx, dz, _| c.move_character_avoid(area, dx, dz, wc, avoid),
            );
        }
    }
}

/// Depth bands: a usual one, a deep one, and those a dry spot can be in.
const BANDS: [(i32, i32); 4] = [(200, 8000), (900, 1600), (0, 700), (-50, 8000)];

#[test]
fn fish_choose_the_same_headings_and_swim_the_same_way() {
    for checks in KINDS {
        for (lo, hi) in BANDS {
            let mut m = MeeInfo::new(mee_ai::FISH);
            (m.min_depth, m.max_depth) = (lo, hi);
            let band = (lo as f32, hi as f32);
            walk_both(
                &alloc::format!("{checks:?} fish {lo}..{hi}"),
                |c, area, avoid| {
                    c.look_for_a_way_by(checks, |c, limit| {
                        mee_fish::path(c, area, &m, avoid, limit, checks)
                    });
                },
                |c, area, avoid| {
                    old::look_for_a_way_by(c, |c| {
                        old::count(c, 64.0, |p| old::fish(area, p, band, avoid))
                    });
                },
                |c, area, avoid, dx, dz, is_new| {
                    if is_new {
                        c.move_fish(area, &m, dx, dz, avoid, checks);
                    } else {
                        old::move_fish(c, dx, dz, |p| old::fish(area, p, band, avoid));
                    }
                },
            );
        }
    }
}

#[test]
fn brachiosaurs_choose_the_same_headings() {
    for checks in KINDS {
        let mut m = MeeInfo::new(mee_ai::LANDBRACH);
        (m.collision_dist, m.can_swim) = (128, true);
        for level in [300, 900] {
            m.water_level = level;
            walk_both(
                &alloc::format!("{checks:?} land brachiosaur {level}"),
                |c, area, avoid| {
                    c.look_for_a_way_by(checks, |c, limit| {
                        mee_brachi::path_land(c, area, &m, avoid, limit, checks)
                    });
                },
                |c, area, avoid| {
                    old::look_for_a_way_by(c, |c| {
                        old::count(c, 128.0, |p| old::land_brahi(area, p, avoid, level as f32))
                    });
                },
                |c, area, avoid, dx, dz, _| c.move_character_avoid(area, dx, dz, false, avoid),
            );
        }
        walk_both(
            &alloc::format!("{checks:?} dangerous brachiosaur"),
            |c, area, avoid| {
                c.look_for_a_way_by(checks, |c, limit| {
                    mee_brachi::path_danger(c, area, &m, avoid, limit, checks)
                });
            },
            |c, area, avoid| {
                old::look_for_a_way_by(c, |c| old::path_danger(c, area, 128.0, avoid));
            },
            |c, area, avoid, dx, dz, _| c.move_character_avoid(area, dx, dz, true, avoid),
        );
    }
}

/// The spot tests alone, at places no route may reach (the map's edges).
#[test]
fn spots_are_refused_as_before() {
    let avoid = regions();
    let (mut free, mut refused) = (0, 0);
    for seed in SEEDS {
        let area = wild_area(seed);
        let mut rng = MsRand::new(seed + 1000);
        let mut spots: Vec<[f32; 3]> = (0..4000).map(|_| random_spot(&area, &mut rng)).collect();
        for edge in [-10.0, 0.0, 9215.0, 9216.0, 251_135.0, 251_136.0, 262_200.0] {
            spots.push([edge, 0.0, 512.0 * 256.0]);
            spots.push([512.0 * 256.0, 0.0, edge]);
        }
        for p in spots {
            for (lo, hi) in BANDS {
                let (l, h) = (lo as f32, hi as f32);
                for avoid in [&avoid[..], &[]] {
                    let old = old::fish(&area, &p, (l, h), avoid);
                    for checks in KINDS {
                        let new = check_place_collision_fish(&area, &p, l, h, avoid, checks);
                        assert_eq!(new, old, "{checks:?} seed {seed} {p:?} {lo}..{hi}");
                    }
                    if old {
                        refused += 1;
                    } else {
                        free += 1;
                    }
                }
            }
            // Below 0 every place is too deep, dry ground included.
            for level in [-1.0, 0.0, 300.0] {
                let mut b = p;
                let old = old::land_brahi(&area, &mut b, &avoid, level);
                for checks in KINDS {
                    let mut a = p;
                    let new = check_place_collision_land_brahi(
                        &area, &mut a, false, true, &avoid, level, checks,
                    );
                    assert_eq!(new, old, "{checks:?} seed {seed} {p:?} level {level}");
                    assert_eq!(a, b);
                }
            }
        }
    }
    assert!(
        free > 1000 && refused > 1000,
        "{free} free, {refused} refused"
    );
}

/// The point of the limit: a walled-in animal no longer takes every sample.
/// The PC still does.
#[test]
fn a_hopeless_heading_stops_at_the_limit() {
    // 1 ahead, then 16 less the turn's own cost to each side.
    let quick = 1 + 4 * (16 + 15 + 14 + 13 + 12 + 11);
    for (checks, expected) in [(PathChecks::Full, 25 * 20), (PathChecks::Quick, quick)] {
        let samples = core::cell::Cell::new(0);
        let mut c = Character::default();
        c.look_for_a_way_by(checks, |_, limit| {
            let mut n = 0;
            for _ in 0..20 {
                samples.set(samples.get() + 1);
                n += 1;
                if n >= limit {
                    break;
                }
            }
            n
        });
        assert_eq!(c.no_way_cnt, 1);
        assert_eq!(samples.get(), expected, "{checks:?}");
    }
}
