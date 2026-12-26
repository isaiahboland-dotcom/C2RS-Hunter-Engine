//! The phases of [`Game::load`](super::Game::load), in the order it runs
//! them: the order of reads and allocations matters on the console.

use std::rc::Rc;

use c2_core::game::trophy_room;
use c2_core::load;
use c2_formats::bits::Bits;
use c2_formats::car::Car;
use c2_formats::rules::Rules as InstRules;
use c2_formats::sav::Save;
use c2_vfs::Vfs;

use super::{pick, Setup};
use crate::bodies;
use crate::budget::Plan;
use crate::pack_info::{PackInfo, WeaponModel};
use crate::rules::{HuntRules, Role, Rules};
use crate::skin_cost;

/// Target calls the pack has no sound for.
pub(super) fn silent_calls(vfs: &Vfs, setup: &Setup) -> Vec<i32> {
    (10..Bits::LEN as i32)
        .filter(|&ai| setup.targets.has(ai as usize))
        .filter(|ai| vfs.resolve(&format!("C2RS/SND/K{ai}_0.PCM")).is_none())
        .collect()
}

/// The trophy room's species to load and its memory plan (nothing outside
/// it).
pub(super) fn trophy_models(
    vfs: &Vfs,
    info: &PackInfo,
    setup: &Setup,
    rules: &HuntRules,
    room: &Save,
) -> (Vec<usize>, Option<trophy_room::RoomPlan>) {
    // The trophy room needs only the species on display (every one a
    // pack with add-ons has won't fit in an Old 3DS). When their models
    // don't all fit in memory (by the cooker's figures, whatever the
    // number of species), none is loaded and the room shows portraits.
    let mut trophies: Vec<usize> = Vec::new();
    let mut trophy_plan = None;
    if setup.trophy() {
        let hunters = (0..rules.roles.len()).filter(|&i| rules.roles[i] == Role::Hunter);
        let shown = trophy_room::displayed_species(&room.bodies, rules.roles.len());
        let (hunter_kb, costs) = skin_cost::room(info, &rules.keys, hunters, &shown);
        let budget = trophy_room::Budget {
            linear_kb: info.linear_kb,
            heap_kb: info.heap_kb,
            base_linear_kb: info.cost("hunt") + info.cost(&setup.area) + hunter_kb,
            base_heap_kb: info.heap(&setup.area),
        };
        let cost = |i: usize| {
            let kb = costs.iter().find(|c| c.0 == i)?.1?;
            Some(trophy_room::ModelCost {
                linear_kb: kb.linear,
                heap_kb: kb.heap,
            })
        };
        let has_portrait = |i: usize| {
            rules
                .keys
                .get(i)
                .is_some_and(|k| vfs.resolve(&format!("C2RS/MENU/R/{k}.TX")).is_some())
        };
        let p = trophy_room::plan(
            &room.bodies,
            rules.roles.len(),
            budget,
            &cost,
            &has_portrait,
        );
        trophies = p.load.clone();
        trophy_plan = Some(p);
    }
    (trophies, trophy_plan)
}

/// Random ambients: 4 ambient species this hunt (modded games add
/// many; the rest aren't loaded, so they don't spawn).
pub(super) fn random_ambients(setup: &Setup, rules: &HuntRules, seed: u32) -> Option<Vec<usize>> {
    setup.random_ambients.then(|| {
        let all: Vec<usize> = (0..rules.roles.len())
            .filter(|&i| rules.roles[i] == Role::Ambient)
            .collect();
        pick(&all, 4, seed)
    })
}

/// The models and species the plan loads, tuned and priced; the instance's
/// secrets become the planned ones.
#[allow(clippy::too_many_arguments)]
pub(super) fn animals(
    vfs: &Vfs,
    info: &PackInfo,
    setup: &Setup,
    rules: &HuntRules,
    menu_rules: &Rules,
    registry: Option<&c2_formats::species_reg::Registry>,
    trophies: &[usize],
    plan: &Plan,
    inst: &mut InstRules,
) -> (Vec<c2_core::dino::Species>, Vec<Option<Rc<Car>>>) {
    let (mut species, cars) = bodies::species(vfs, &rules.res, info, &rules.keys, &|i| {
        if setup.trophy() {
            return trophies.contains(&i) || rules.roles.get(i) == Some(&Role::Hunter);
        }
        plan.loads(i)
    });
    // The secrets as planned: memory can allow fewer than the rules ask.
    if plan.planned {
        let asked = setup.rule_secrets(rules, inst);
        inst.secrets = plan
            .rule_secrets
            .iter()
            .filter_map(|&(c, count)| {
                let name = asked.iter().find(|a| a.0 == c)?.2.clone();
                Some(c2_formats::rules::Secret {
                    name,
                    count: u32::try_from(count).unwrap_or(u32::MAX),
                    areas: Vec::new(),
                })
            })
            .collect();
    }
    if let Some(t) = &rules.tables {
        c2_core::mee::tune(&mut species, t);
    }
    // The record's names, trophy identity and skin groups; a draw
    // never picks a character the plan left unloaded.
    if let Some(reg) = registry {
        c2_core::dino::registry::apply(&mut species, reg, c2_formats::mee::area_of(&setup.area));
        c2_core::dino::registry::keep_loaded(&mut species, |i| {
            cars.get(i).is_some_and(Option::is_some)
        });
    }
    c2_core::game::price_species(&mut species, &menu_rules.menu);
    (species, cars)
}

type WeaponInfo = (c2_core::game::WeaponInfo, c2_core::game::WeaponAnims);

/// The carried weapons: their pack models, their `.CAR`s and their figures.
#[allow(clippy::type_complexity)]
pub(super) fn weapons(
    vfs: &Vfs,
    info: &PackInfo,
    res: &c2_formats::res_txt::ResData,
    carried: &[usize],
) -> (Vec<Option<WeaponModel>>, Vec<Option<Car>>, Vec<WeaponInfo>) {
    // `res` is resolved for this hunt: a weapon's model can depend on
    // the area, the time of day and the picks (Modder's Edition rules).
    let weapon_models: Vec<Option<WeaponModel>> = res
        .weapons
        .iter()
        .enumerate()
        .map(|(i, d)| info.weapon_model(i, d.file.as_deref().unwrap_or_default()))
        .collect();
    let weapons = load::weapons_from(vfs, res, &|i, _| {
        let model = weapon_models.get(i)?.as_ref()?;
        carried.contains(&i).then(|| model.car.clone())
    });
    let mut weapon_cars = Vec::new();
    let mut weapon_info = Vec::new();
    for w in weapons {
        weapon_info.push((w.info, w.anims));
        weapon_cars.push(w.car);
    }
    (weapon_models, weapon_cars, weapon_info)
}
