//! What the briefing says a mission's hunt may bring, against what the hunt
//! places.

use super::*;
use crate::gpu::Gpu;
use crate::hunt_view::HuntSetup;
use crate::test_support::{original_game, Scratch};
use c2_formats::bits::Bits;
use c2_formats::mission::AMBIENT_AI;

/// Any game folder does (`C2_ORIGINAL_DIR`): each of its first maps, with
/// each of three picks and seeds.
#[test]
#[ignore = "needs a graphics adapter and C2_ORIGINAL_DIR"]
fn a_hunt_places_nothing_the_briefing_leaves_out() {
    let Some(game) = original_game("a_hunt_places_nothing_the_briefing_leaves_out") else {
        return;
    };
    let scratch = Scratch::new("briefing-strays");
    crate::save::isolate_thread(scratch.path().to_path_buf());
    let (gpu, _) = Gpu::offscreen((64, 64)).expect("a graphics adapter");
    let areas = find_file(&game, "HUNTDAT")
        .and_then(|h| find_file(&h, "AREAS"))
        .expect("areas");
    let mut listed = std::collections::BTreeSet::new();
    let mut placed = std::collections::BTreeSet::new();
    for n in 1..=5 {
        let Some(map) = find_file(&areas, &format!("AREA{n}.MAP")) else {
            continue;
        };
        for pick in [10, 13, 16] {
            let targets = Bits::bit(pick);
            let plan = MissionPlan::default();
            let time = TimeOfDay::Day;
            let told = strays(&map, time, targets, true, &plan).expect("readable");
            listed.extend(told.iter().map(|s| s.name.clone()));
            for seed in 1..=3 {
                let setup = HuntSetup {
                    game_dir: game.clone(),
                    map: map.clone(),
                    time,
                    seed: Some(seed),
                    targets,
                    weapons: Bits::bit(0),
                    double_ammo: false,
                    night_vision: false,
                    flashlight: false,
                    advanced_binoculars: false,
                    scuba: false,
                    observer: false,
                    survival: None,
                    survival_budget: 0,
                    mission: Some(plan.clone()),
                    hardcore: false,
                    reg: 0,
                    from_menu: false,
                    pc: crate::settings::PcSettings {
                        secret_dinos: 255,
                        ..Default::default()
                    },
                };
                let v = HuntView::load(&gpu, setup).expect("the hunt loads");
                let species = &v.hunt.herd.species;
                for c in &v.hunt.herd.chars {
                    let s = &species[c.ctype];
                    let owner = s.variant.as_ref().map_or(c.ctype, |v| v.owner);
                    let ai = s.info.ai;
                    let hunted = species[owner].call().or(s.call());
                    let known = ai < AMBIENT_AI
                        || matches!(ai, 31 | 32)
                        || hunted.is_some_and(|b| targets.has(b as usize))
                        || told.iter().any(|t| t.char == owner);
                    assert!(known, "AREA{n}, pick {pick}: {} (AI {ai})", s.info.name);
                    if told.iter().any(|t| t.char == owner) {
                        placed.insert(species[owner].info.name.trim().to_string());
                    }
                }
            }
        }
    }
    eprintln!("listed {listed:?}\nplaced {placed:?}");
}
