//! Putting a loaded hunt on the map: the hunter, the herd, the options and
//! what the instance and the area add.

use c2_core::area::Area;
use c2_core::dino::{Herd, PlaceOptions};
use c2_core::game::{Hunt, HuntOptions, SurvivalOptions, Weapons};
use c2_core::load;
use c2_core::player::Player;
use c2_core::rng::MsRand;
use c2_formats::bits::Bits;
use c2_formats::rules::Rules as InstRules;
use c2_formats::sav::{Options, Save};
use c2_vfs::Vfs;

use super::{Setup, MOBILE_VIEW_R, SNOW_MAX, SPRAY_CAP, SURVIVAL_MAX};
use crate::budget::Plan;
use crate::pack_info::PackInfo;
use crate::rules::{HuntRules, Role, Rules};

pub(super) fn next_seed(s: u32) -> u32 {
    s.wrapping_mul(1_103_515_245).wrapping_add(12345)
}

#[allow(clippy::too_many_arguments)]
/// `ReInitGame`: the hunter at a random landing spot (or the trophy room's
/// door) and the herd placed (or the trophies), as `c2-pc`'s `new_hunt`.
pub(super) fn new_hunt(
    area: &Area,
    setup: &Setup,
    plan: &Plan,
    species: &[c2_core::dino::Species],
    tables: Option<&c2_formats::mee::Tables>,
    weapon_info: &[(c2_core::game::WeaponInfo, c2_core::game::WeaponAnims)],
    ship_ms: i32,
    seed: u32,
    room: Save,
    portrait_stands: bool,
) -> Hunt {
    let o = room.options;
    let trophy = setup.trophy();
    let mut rng = MsRand::new(seed);
    let player = hunter_start(area, setup, tables, seed);
    let herd = place_herd(
        area,
        setup,
        plan,
        species,
        tables,
        &player,
        &mut rng,
        &room,
        o,
        portrait_stands,
    );
    let carried = if trophy || setup.observer {
        Bits::NONE
    } else {
        setup.weapons
    };
    let (infos, anims): (Vec<_>, Vec<_>) = weapon_info.iter().cloned().unzip();
    let weapons = Weapons::new(infos, anims, carried, setup.double_ammo);
    let mut opts = hunt_options(setup, o, trophy);
    // The instance's locks on blood and the death animation, in every mode.
    opts.apply_content_locks(&crate::instance_rules::get());
    let mut hunt = Hunt::new(area, player, herd, weapons, rng, opts, room);
    hunt.ship_anim_ms = ship_ms;
    // A collection that can't be read: the original rules.
    hunt.multi_trophy_room = setup.keeps_overflow && crate::save::takes_overflow();
    if let Some(plan) = &setup.mission {
        hunt.start_mission(area, plan.clone(), crate::budget::WAVE_ALIVE_MAX);
    }
    // The area's snow (Ice Age), thinner than on PC.
    hunt.effects.snow = tables
        .and_then(|t| t.snow)
        .filter(|_| !setup.trophy())
        .map(|s| c2_core::effects::Snowfall::new(s, SNOW_MAX));
    hunt.effects.spray_cap = SPRAY_CAP;
    // Survival: the waves the menu prices buy, in Mount Ravan's ravine.
    if let Some(kind) = setup.survival {
        hunt.start_survival(area, SurvivalOptions::pick(&hunt, kind, SURVIVAL_MAX));
    }
    hunt
}

/// Where the hunter starts: a landing spot, or the trophy room's door.
fn hunter_start(
    area: &Area,
    setup: &Setup,
    tables: Option<&c2_formats::mee::Tables>,
    seed: u32,
) -> Player {
    if setup.trophy() {
        Player::new(
            area,
            tables
                .and_then(|t| t.trophy_start)
                .or(area.trophy_start)
                .unwrap_or((76, 70)),
        )
    } else {
        // A mission starts at one of its entries, else anywhere.
        let own = setup
            .mission
            .as_ref()
            .and_then(|m| m.start_cell(area, seed));
        let cell = own.unwrap_or_else(|| {
            area.landings
                .get(seed as usize % area.landings.len().max(1))
                .copied()
                .unwrap_or((512, 512))
        });
        Player::new(area, cell)
    }
}

/// The herd placed (or the trophies), within the memory plan's limits.
#[allow(clippy::too_many_arguments)]
fn place_herd(
    area: &Area,
    setup: &Setup,
    plan: &Plan,
    species: &[c2_core::dino::Species],
    tables: Option<&c2_formats::mee::Tables>,
    player: &Player,
    rng: &mut MsRand,
    room: &Save,
    o: Options,
    portrait_stands: bool,
) -> Herd {
    let mut herd = Herd {
        species: species.to_vec(),
        chars: Vec::new(),
        demo_index: None,
        // Registry skin draws: from the hunt's seed, apart from the main
        // sequence (docs/SPECIES-VARIANTS.md D44).
        skin_rng: Some(rng.fork(c2_core::dino::variants::SKIN_STREAM)),
        ..Default::default()
    };
    // Dialect games: the trophy room's spots (where trophies stand, and
    // which a kill takes).
    if let Some(t) = tables {
        herd.trophy_spots = t.trophies.clone();
    }
    herd.portrait_stands = portrait_stands;
    // The memory plan's limits: no more of a species than was planned
    // for, at placement or later.
    herd.caps = plan.caps();
    herd.cap_pools.clone_from(&plan.pools);
    if setup.trophy() {
        herd.place_trophies(area, room, rng);
    } else if let Some(t) = tables {
        herd.place_mee(area, (player.x, player.z), rng, t, o.dens);
    } else {
        herd.place(
            area,
            (player.x, player.z),
            rng,
            PlaceOptions {
                density: o.dens,
                opt_agres: o.agres,
                targets: setup.targets,
                // The plan's: the setting, or fewer when memory is short.
                max_ambient: Some(i32::try_from(plan.ambients_max).unwrap_or(0)),
            },
        );
    }
    herd
}

/// The hunt's options from the setup and the record's.
fn hunt_options(setup: &Setup, o: Options, trophy: bool) -> HuntOptions {
    HuntOptions {
        targets: setup.targets,
        radar: o.radar != 0,
        secret_radar: setup.secret_radar,
        all_trophies: false,
        opt_agres: o.agres,
        opt_sens: o.sens,
        // ctViewR: the phone's fixed 76 cells; "3DS friendly", the PC's
        // lowest view-range option (42 cells); 60 in the trophy room.
        view_r: if trophy {
            60
        } else if setup.friendly {
            42
        } else {
            MOBILE_VIEW_R
        },
        render_r: 0,
        camo: o.camo != 0,
        scent: o.scent != 0,
        tranq: o.tranq != 0 && !setup.half_tranq,
        half_tranq: setup.half_tranq && (o.tranq != 0 || setup.mission.is_some()),
        // The PC's "Map puts the gun away" setting; the 3DS map is on the
        // bottom screen.
        map_holsters: false,
        free_observer: setup.observer && setup.free_observer,
        observer: setup.observer,
        trophy,
        score_factor: setup.score_factor,
        dino_run_k: setup.dino_run_k,
        blood: setup.blood,
        death_anim: setup.death_anim,
        afraid_every: 2,
        notice_k: if setup.friendly {
            crate::settings::FRIENDLY_NOTICE
        } else {
            1.0
        },
        stealth: setup.stealth,
        teleport: setup.teleport,
        // No buttons left for the dialect's reload and rack: on their own.
        auto_chamber: true,
        // No rifle sway: the 3DS controls cannot steady the aim.
        rifle_sway: false,
        dynamic_night: None,
        night_vision_active: false,
        advanced_binoculars: false,
        scuba: false,
        distant_every: crate::settings::distant_every(),
        path_checks: c2_core::dino::PathChecks::Quick,
        no_call_bonus: setup.roamers.iter().map(|r| r.target).collect(),
        session: false,
    }
}

/// What the instance's settings and rules, and the memory plan, add to a
/// placed hunt.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_rules(
    vfs: &Vfs,
    setup: &Setup,
    area: &Area,
    rules: &HuntRules,
    menu_rules: &Rules,
    plan: &Plan,
    inst: &InstRules,
    hunting: bool,
    hunt: &mut Hunt,
) {
    if let Some(s) = &mut hunt.survival {
        s.opts.starting_budget =
            crate::instance_rules::survival_budget(menu_rules.menu.survival_budget);
    }
    // Predation (an instance setting, experimental here): the pack's
    // `_PREDATION.TXT`, when its recipe turns it on.
    if !setup.trophy() && setup.survival.is_none() {
        hunt.herd.predation = load::predation(vfs, &hunt.herd.species);
    }
    if setup.bounded_flee {
        // A fixed lockout after each flight: no hunter movement to track.
        let mut table = load::flee(vfs, &hunt.herd.species);
        table.lockout = c2_core::dino::flee::Lockout::Hard {
            ms: c2_core::dino::flee::HARD_LOCK_MS,
        };
        hunt.herd.flee = Some(table);
    }
    // A dialect game's tables can place a dozen ambients or more:
    // the plan's cap (the setting's, or fewer), as the original's
    // placement has.
    if rules.tables.is_some() && !setup.trophy() {
        hunt.herd.cap_placed(plan.ambients_max, |ct| {
            rules.roles.get(ct) == Some(&Role::Ambient)
        });
    }
    // Aquatic animals the plan has room for: in the closest water,
    // and kept near the hunter (`c2_core::game::AquaticRoam`).
    if hunting && !plan.aquatic.is_empty() {
        hunt.roam_aquatics(area, &plan.aquatic);
    }
    // The instance's spawn rules, after the caps: its extra animals
    // always come.
    if hunting && !inst.is_empty() {
        hunt.apply_spawn_rules(area, inst, &setup.area);
    }
}

/// View range, clock, snow and the first call.
pub(super) fn finish_hunt(info: &PackInfo, setup: &Setup, area: &Area, hunt: &mut Hunt) {
    // Shots carry and animals out of sight are re-placed past what is
    // drawn, which can be farther than `view_r`.
    hunt.opts.render_r = info.view as i32;
    hunt.area_no = c2_formats::mee::area_of(&setup.area).map_or(0, |n| n as i32);
    hunt.clock = clock();
    // Snow of the area's own (the phone's Ice Age areas).
    if let (None, Some(s)) = (&hunt.effects.snow, area.snow) {
        hunt.effects.snow = Some(c2_core::effects::Snowfall::new(s, SNOW_MAX));
    }
    // Snow by the area's `.c2map` (Ice Age's areas beside C2's).
    if hunt.effects.snow.is_none()
        && info
            .snow
            .iter()
            .any(|a| a.eq_ignore_ascii_case(&setup.area))
    {
        let s = c2_formats::mee::Snow::ICE_AGE;
        hunt.effects.snow = Some(c2_core::effects::Snowfall::new(s, SNOW_MAX));
    }
    // Start on a call that sounds.
    if !setup.callable(hunt.target_call) {
        if let Some(a) =
            (10..Bits::LEN as i32).find(|&a| setup.targets.has(a as usize) && setup.callable(a))
        {
            hunt.target_call = a;
        }
    }
}

/// The date and time (`Hunt::clock`: year, month, day, hour, minute) from
/// the console's clock (local time).
fn clock() -> (i32, i32, i32, i32, i32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970 to a civil date (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (
        y as i32,
        m as i32,
        d as i32,
        (rem / 3600) as i32,
        (rem / 60 % 60) as i32,
    )
}
