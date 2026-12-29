//! Mission loadout and placement: each weapon's rounds and tranquilizer
//! setting, the roster and ambients, and the dinosaurs pinned to exact cells.
//! The fixture is `setup`'s: animal 0 "Rex" (none on the map), and animal 1
//! "Stego", the one wild animal, 2000 units from the hunter.

use super::ammo_kinds::fire;
use super::support::setup;
use crate::area::Area;
use crate::game::mission::ALIVE_MAX;
use crate::game::{GameEvent, Hunt, HuntInput, HuntKill, MissionPlan, TrophyFate};
use crate::CELL;
#[cfg(not(feature = "std"))]
use alloc::{string::String, vec, vec::Vec};
use c2_formats::car::Car;
use c2_formats::mission::{DinoPin, Kill, RosterFilter, WeaponLimit};

fn pin(x: i32, z: i32, species: &str) -> DinoPin {
    DinoPin {
        cell: [x, z],
        species: species.into(),
    }
}

/// `plan` started on the test map; `ambient` makes the wild Stego an
/// ambient animal (AI below 10).
fn start_with(plan: MissionPlan, ambient: bool) -> (Area, Hunt) {
    let (area, mut h, _) = setup(false);
    h.herd.species[0].info.name = "Rex".into();
    h.herd.species[1].info.name = "Stego".into();
    if ambient {
        h.herd.species[1].info.ai = 2;
    }
    h.start_mission(&area, plan, ALIVE_MAX);
    (area, h)
}

fn start(plan: MissionPlan) -> (Area, Hunt) {
    start_with(plan, false)
}

/// Animals of species `ctype` in the herd.
fn count(h: &Hunt, ctype: usize) -> usize {
    h.herd.chars.iter().filter(|c| c.ctype == ctype).count()
}

fn ticks(h: &mut Hunt, area: &Area, ms: i32) {
    let mut ev: Vec<GameEvent> = Vec::new();
    for _ in 0..ms / 10 {
        h.tick(area, &[], &HuntInput::default(), 10, &mut ev);
    }
}

fn kill(ctype: usize) -> HuntKill {
    HuntKill {
        ctype,
        score: 10,
        range: 20.0,
        weapon: 0,
        scale: 1.0,
        tranq: false,
        off_target: false,
        trophy: TrophyFate::Unkept,
    }
}

#[test]
fn a_pinned_dino_stands_at_the_centre_of_its_cell() {
    let (_, h) = start(MissionPlan {
        pins: vec![pin(500, 300, "Rex")],
        ..MissionPlan::default()
    });
    let c = h
        .herd
        .chars
        .iter()
        .find(|c| c.ctype == 0)
        .expect("the pinned Rex");
    assert_eq!(c.wave, 0, "a pin is wildlife, not a wave animal");
    assert!((c.pos[0] - 500.5 * CELL).abs() < 0.01, "{:?}", c.pos);
    assert!((c.pos[2] - 300.5 * CELL).abs() < 0.01, "{:?}", c.pos);
}

#[test]
fn a_pinned_dino_survives_the_first_ticks() {
    let (area, mut h) = start(MissionPlan {
        pins: vec![pin(500, 300, "Rex")],
        ..MissionPlan::default()
    });
    ticks(&mut h, &area, 3_000);
    assert_eq!(count(&h, 0), 1, "the pin is not removed by the mission");
}

#[test]
fn a_blocked_pin_is_left_out_and_the_mission_still_starts() {
    // Cell 0 is off the walkable map, so no animal can stand there.
    let (_, h) = start(MissionPlan {
        id: "m".into(),
        pins: vec![pin(0, 0, "Rex")],
        ..MissionPlan::default()
    });
    assert_eq!(count(&h, 0), 0);
    assert!(h.mission().is_some());
}

#[test]
fn a_pin_of_an_animal_the_game_lacks_is_left_out() {
    let (_, h) = start(MissionPlan {
        pins: vec![pin(500, 300, "Dodo")],
        ..MissionPlan::default()
    });
    assert_eq!(count(&h, 0) + count(&h, 1), 1);
}

#[test]
fn a_mission_without_pins_draws_no_random_numbers() {
    let (area, mut h, _) = setup(false);
    let mut before = h.rng.clone();
    h.start_mission(&area, MissionPlan::default(), ALIVE_MAX);
    assert_eq!(h.rng.r_rand(10_000), before.r_rand(10_000));
}

#[test]
fn a_pinned_animal_counts_toward_its_kill() {
    let (_, mut h) = start(MissionPlan {
        kills: vec![Kill {
            name: "Rex".into(),
            count: 1,
        }],
        pins: vec![pin(500, 300, "Rex")],
        ..MissionPlan::default()
    });
    assert_eq!(h.mission_progress(), vec![(0, 1)]);
    h.kills.push(kill(0));
    assert_eq!(h.mission_progress(), vec![(1, 1)]);
}

#[test]
fn a_roster_whitelist_removes_the_wildlife_it_leaves_out() {
    let (_, h) = start(MissionPlan {
        roster: Some(RosterFilter::Whitelist(vec!["Rex".into()])),
        ..MissionPlan::default()
    });
    assert_eq!(count(&h, 1), 0, "Stego is not on the roster");
}

#[test]
fn a_roster_blacklist_removes_only_the_listed_species() {
    let (_, h) = start(MissionPlan {
        roster: Some(RosterFilter::Blacklist(vec!["Stego".into()])),
        ..MissionPlan::default()
    });
    assert_eq!(count(&h, 1), 0);
    let (_, h) = start(MissionPlan {
        roster: Some(RosterFilter::Blacklist(vec!["Rex".into()])),
        ..MissionPlan::default()
    });
    assert_eq!(count(&h, 1), 1);
}

#[test]
fn a_roster_does_not_remove_a_pinned_animal() {
    let (_, h) = start(MissionPlan {
        roster: Some(RosterFilter::Whitelist(vec!["Stego".into()])),
        pins: vec![pin(500, 300, "Rex")],
        ..MissionPlan::default()
    });
    assert_eq!(count(&h, 0), 1, "pins are placed after the roster");
    assert_eq!(count(&h, 1), 1, "Stego is on the roster");
}

#[test]
fn ambients_on_keep_a_land_ambient_whatever_the_roster() {
    let (_, h) = start_with(
        MissionPlan {
            roster: Some(RosterFilter::Whitelist(vec!["Rex".into()])),
            ambients: Some(true),
            ..MissionPlan::default()
        },
        true,
    );
    assert_eq!(count(&h, 1), 1);
}

#[test]
fn ambients_off_remove_a_land_ambient_with_no_roster() {
    let (_, h) = start_with(
        MissionPlan {
            ambients: Some(false),
            ..MissionPlan::default()
        },
        true,
    );
    assert_eq!(count(&h, 1), 0);
}

#[test]
fn ambients_leave_hunted_animals_to_the_roster() {
    let (_, h) = start(MissionPlan {
        roster: Some(RosterFilter::Whitelist(vec!["Rex".into()])),
        ambients: Some(true),
        ..MissionPlan::default()
    });
    assert_eq!(count(&h, 1), 0, "Stego is hunted, so the roster rules");
}

#[test]
fn a_weapon_limit_sets_its_rounds_and_tranquilizer_setting() {
    let (_, h) = start(MissionPlan {
        weapon_limits: vec![WeaponLimit {
            name: "Rifle".into(),
            ammo: Some(7),
            tranq: Some(false),
        }],
        ..MissionPlan::default()
    });
    assert_eq!(h.weapons.rounds(0), 7);
    assert!(!h.weapons.info[0].allow_tranq);
}

#[test]
fn a_weapon_limit_on_a_gun_the_hunter_lacks_is_skipped() {
    let (_, base, _) = setup(false);
    let (_, h) = start(MissionPlan {
        weapon_limits: vec![WeaponLimit {
            name: "Cannon".into(),
            ammo: Some(3),
            tranq: Some(false),
        }],
        ..MissionPlan::default()
    });
    assert_eq!(h.weapons.rounds(0), base.weapons.rounds(0));
    assert!(!h.weapons.info[0].allow_tranq, "unset is no");
}

#[test]
fn an_ammo_limit_of_one_round_leaves_one_round() {
    let (_, h) = start(MissionPlan {
        weapon_limits: vec![WeaponLimit {
            name: "Rifle".into(),
            ammo: Some(1),
            tranq: None,
        }],
        ..MissionPlan::default()
    });
    assert_eq!(h.weapons.rounds(0), 1);
}

/// Empties the magazine, the chamber and the spare rounds of weapon 0.
fn drain(h: &mut Hunt) {
    h.weapons.shots_left[0] = 0;
    h.weapons.ammo_mag[0] = 0;
    h.weapons.mag_shots[0] = 0;
    h.weapons.chambered[0] = 0;
}

#[test]
fn a_refill_tops_a_limited_weapon_up_to_its_limit() {
    let (_, mut h) = start(MissionPlan {
        weapon_limits: vec![WeaponLimit {
            name: "Rifle".into(),
            ammo: Some(7),
            tranq: None,
        }],
        ..MissionPlan::default()
    });
    drain(&mut h);
    h.weapons.resupply();
    assert_eq!(h.weapons.rounds(0), 7);
}

#[test]
fn a_refill_of_an_unlimited_weapon_is_its_full_load() {
    let (_, mut h, _) = setup(false);
    let full = h.weapons.rounds(0);
    drain(&mut h);
    h.weapons.resupply();
    assert_eq!(h.weapons.rounds(0), full);
    assert!(full > 7, "the limit test needs a full load above 7");
}

/// The mission's own tranquilizer answer for the Rifle.
fn tranq(on: Option<bool>, ammo: Option<u32>) -> MissionPlan {
    MissionPlan {
        weapon_limits: vec![WeaponLimit {
            name: "Rifle".into(),
            ammo,
            tranq: on,
        }],
        ..MissionPlan::default()
    }
}

/// `plan` started by a hunter with these options, as `Hunt::new` leaves
/// him: a Half tranq hunt already has its loads split. The target dies of
/// one hit.
fn start_as(plan: MissionPlan, own: bool, option: bool, half: bool) -> (Area, Hunt, Car) {
    let (area, mut h, car) = setup(true);
    h.weapons.info[0].allow_tranq = own;
    h.opts.tranq = option && !half;
    h.opts.half_tranq = half;
    if half {
        h.weapons.split_tranq();
    }
    h.start_mission(&area, plan, ALIVE_MAX);
    (area, h, car)
}

#[test]
fn the_missions_answer_decides_the_darts_whatever_the_hunters_option() {
    // (mission's answer, the weapon's own, darts).
    let cases = [
        (Some(true), true, true),
        (Some(true), false, true),
        (Some(false), true, false),
        // Unset is no.
        (None, true, false),
        (None, false, false),
    ];
    for (answer, own, darts) in cases {
        for option in [false, true] {
            let case = (answer, own, option);
            let (area, mut h, car) = start_as(tranq(answer, None), own, option, false);
            assert_eq!(h.weapons.fires_darts(0), darts, "{case:?}");
            assert!(!h.weapons.multi_ammo(), "{case:?}: nothing to swap");
            let ev = fire(&mut h, &area, &car);
            assert!(
                ev.iter()
                    .any(|e| matches!(e, GameEvent::Scored { tranq, .. } if *tranq == darts)),
                "{case:?}: {ev:?}"
            );
        }
    }
}

#[test]
fn half_tranq_splits_only_what_the_mission_lets_fire_darts() {
    let kinds = |answer, own, ammo| {
        let (_, h, _) = start_as(tranq(answer, ammo), own, true, true);
        (h.weapons.kinds(0), h.weapons.multi_ammo())
    };
    assert_eq!(kinds(Some(true), true, None), ((7, 7), true));
    assert_eq!(kinds(Some(true), false, None), ((7, 7), true));
    // The whole load is lethal, with nothing put aside.
    assert_eq!(kinds(Some(false), true, None), ((14, 0), false));
    assert_eq!(kinds(None, false, None), ((14, 0), false));
    // The mission's rounds are the total of both kinds.
    assert_eq!(kinds(Some(true), true, Some(10)), ((5, 5), true));
    assert_eq!(kinds(Some(false), true, Some(10)), ((10, 0), false));
}

#[test]
fn a_refill_keeps_the_missions_kinds() {
    let (_, mut h, _) = start_as(tranq(Some(true), Some(10)), true, false, false);
    drain(&mut h);
    h.weapons.resupply();
    assert_eq!(h.weapons.kinds(0), (0, 10));
    let (_, mut h, _) = start_as(tranq(Some(true), Some(10)), true, true, true);
    drain(&mut h);
    h.weapons.resupply();
    assert_eq!(h.weapons.kinds(0), (5, 5));
}

#[test]
fn a_mission_leaves_the_hunters_saved_option_alone() {
    let (area, mut h, _) = setup(false);
    h.room.options.tranq = 1;
    h.opts.tranq = true;
    h.start_mission(&area, tranq(Some(false), None), ALIVE_MAX);
    assert_eq!(h.room.options.tranq, 1);
}
