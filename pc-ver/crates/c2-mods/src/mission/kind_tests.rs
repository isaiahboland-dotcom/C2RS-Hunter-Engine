use c2_formats::mission as fmt;
use c2_formats::world::World as FmtWorld;

use crate::mission::{check, Mission};
use crate::recipe::Recipe;
use crate::world::World;

/// Two areas, as `World::to_format` maps them.
fn maps() -> Vec<(String, String)> {
    vec![
        ("Vengar".to_string(), "area1".to_string()),
        ("Ravan".to_string(), "area2".to_string()),
    ]
}

/// Points of each kind on area `Vengar`.
const BASE: &str = r#"
    [settings.world]
    enabled = true
    [[settings.world.spawns]]
    id = "beach"
    area = "Vengar"
    at = [100.0, 200.0]
    [[settings.world.extractions]]
    id = "pad"
    area = "Vengar"
    at = [300.0, 400.0]
"#;

/// The `[settings.world]` of a recipe with these missions.
fn world(missions: &str) -> World {
    let text = format!("[recipe]\nschema = 4\n{BASE}\n{missions}");
    Recipe::parse(&text)
        .unwrap_or_else(|e| panic!("{e}"))
        .settings
        .world
        .unwrap_or_else(|| panic!("no world section"))
}

fn warnings(w: &World) -> Vec<(String, String)> {
    let mut out = Vec::new();
    check(w, None, &mut |k, m| out.push((k, m)));
    out
}

fn has(w: &World, key_end: &str) -> bool {
    warnings(w).iter().any(|(k, _)| k.ends_with(key_end))
}

fn file(w: &World) -> FmtWorld {
    w.to_format(&maps())
}

fn mission_fmt(f: &FmtWorld, id: &str) -> fmt::Mission {
    f.mission(id)
        .unwrap_or_else(|| panic!("no mission {id}"))
        .1
        .clone()
}

const HORDE: &str = r#"
    [[settings.world.missions]]
    id = "night-horde"
    type = "horde"
    area = "Vengar"
    animals = ["Velociraptor", "Tyrannosaurus Rex"]
    weapons = ["Shotgun"]
    start_at = [120, 80]
    ambients = false
    weapon_limits = [{ name = "Shotgun", ammo = 10, tranq = false }]
    dinos = [{ at = [140, 90], species = "Tyrannosaurus Rex" }]

    [settings.world.missions.horde]
    wave_every = 45
    resupply = 120
    finish = "kills"
    kill_count = 10
    pool = [
        { from_wave = 1, species = "Velociraptor" },
        { from_wave = 4, species = "Tyrannosaurus Rex" },
    ]

    [settings.world.missions.horde.boss]
    species = "Tyrannosaurus Rex"
    at = [300, 400]
    speed = 150
    health = "one-shot"
"#;

#[test]
fn a_horde_is_written_with_its_settings_and_survives_the_file() {
    let w = world(HORDE);
    assert!(warnings(&w).is_empty(), "{:?}", warnings(&w));
    let f = file(&w);
    let m = mission_fmt(&f, "night-horde");
    assert_eq!(
        m.kind,
        fmt::MissionKind::Horde {
            wave_s: 45,
            pool: vec![
                fmt::PoolEntry {
                    from_wave: 1,
                    species: "Velociraptor".into()
                },
                fmt::PoolEntry {
                    from_wave: 4,
                    species: "Tyrannosaurus Rex".into()
                },
            ],
            resupply_s: 120,
            finish: fmt::HordeFinish::KillCount(10),
            boss: Some(fmt::BossDino {
                species: "Tyrannosaurus Rex".into(),
                cell: Some([300, 400]),
                speed_pct: 150,
                health: fmt::BossHealth::OneShot,
            }),
        }
    );
    assert_eq!(m.spawn_pin, Some([120, 80]));
    assert_eq!(m.ambients, Some(false));
    assert_eq!(
        m.pins,
        vec![fmt::DinoPin {
            cell: [140, 90],
            species: "Tyrannosaurus Rex".into()
        }]
    );
    assert_eq!(
        m.weapon_limits,
        vec![fmt::WeaponLimit {
            name: "Shotgun".into(),
            ammo: Some(10),
            tranq: Some(false)
        }]
    );
    assert!(m.kills.is_empty(), "a horde's kills are its finish");
    // Neither an entry nor an exit is needed for a horde.
    assert!(m.entries.is_empty() && m.exits.is_empty());
    let back = FmtWorld::parse(f.to_text().as_bytes());
    assert_eq!(back, f);
}

#[test]
fn a_horde_with_no_clock_runs_three_hundred_seconds() {
    let w = world("[[settings.world.missions]]\nid = \"h\"\ntype = \"horde\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n");
    assert!(warnings(&w).is_empty(), "{:?}", warnings(&w));
    assert_eq!(mission_fmt(&file(&w), "h").time_limit, 300);
}

#[test]
fn a_horde_clock_of_zero_becomes_three_hundred_and_is_warned_about() {
    let w = world(
        "[[settings.world.missions]]\nid = \"h\"\ntype = \"horde\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\ntime_limit = 0\n",
    );
    assert!(has(&w, "missions[0].time_limit"), "{:?}", warnings(&w));
    assert_eq!(mission_fmt(&file(&w), "h").time_limit, 300);
}

#[test]
fn a_defend_with_no_clock_runs_the_horde_clock_and_is_warned_about() {
    // A defend is won by its clock, so it runs the same default as a horde.
    let w = world(
        "[[settings.world.missions]]\nid = \"d\"\ntype = \"defend\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\ntime_limit = 0\n\
         [settings.world.missions.defend.guard]\nshape = \"circle\"\nat = [50, 60]\nradius = 4\n",
    );
    assert!(has(&w, "missions[0].time_limit"), "{:?}", warnings(&w));
    assert_eq!(mission_fmt(&file(&w), "d").time_limit, 300);
}

#[test]
fn a_horde_extract_with_a_zone_wins_there_without_an_exit() {
    let w = world(
        "[[settings.world.missions]]\nid = \"h\"\ntype = \"horde\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n\
         [settings.world.missions.horde]\nfinish = \"extract\"\n\
         [settings.world.missions.zone]\nat = [30, 40]\nradius = 8\nhold = 0\n",
    );
    assert!(!has(&w, "missions[0].horde.finish"), "{:?}", warnings(&w));
    assert_eq!(
        mission_fmt(&file(&w), "h").kind,
        fmt::MissionKind::Horde {
            wave_s: 30,
            pool: Vec::new(),
            resupply_s: 0,
            finish: fmt::HordeFinish::Extract,
            boss: None,
        }
    );
}

#[test]
fn a_horde_extract_without_an_exit_lets_the_clock_win() {
    let w = world(
        "[[settings.world.missions]]\nid = \"h\"\ntype = \"horde\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n\
         [settings.world.missions.horde]\nfinish = \"extract\"\n",
    );
    assert!(has(&w, "missions[0].horde.finish"), "{:?}", warnings(&w));
    assert_eq!(
        mission_fmt(&file(&w), "h").kind,
        fmt::MissionKind::Horde {
            wave_s: 30,
            pool: Vec::new(),
            resupply_s: 0,
            finish: fmt::HordeFinish::Timer,
            boss: None,
        }
    );
}

#[test]
fn a_trophy_keeps_zero_as_no_clock() {
    let w = world(
        "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\nentries = [\"beach\"]\nexits = [\"pad\"]\n\
         animals = [\"Moa\"]\nweapons = [\"Shotgun\"]\nkills = [{ count = 1 }]\ntime_limit = 0\n",
    );
    assert_eq!(mission_fmt(&file(&w), "t").time_limit, 0);
}

#[test]
fn an_unknown_type_is_skipped_and_named() {
    let w = world("[[settings.world.missions]]\nid = \"x\"\ntype = \"hord\"\narea = \"Vengar\"\n");
    assert!(has(&w, "missions[0].type"), "{:?}", warnings(&w));
    assert!(file(&w).mission("x").is_none());
}

#[test]
fn a_defend_needs_a_guarded_area() {
    let w =
        world("[[settings.world.missions]]\nid = \"d\"\ntype = \"defend\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n");
    assert!(has(&w, "missions[0].defend.guard"), "{:?}", warnings(&w));
    assert!(file(&w).mission("d").is_none());
}

#[test]
fn a_defend_keeps_its_guard_and_spawn_zone() {
    let text = "[[settings.world.missions]]\nid = \"d\"\ntype = \"defend\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n\
        [settings.world.missions.defend]\nwave_every = 20\n\
        [settings.world.missions.defend.guard]\nshape = \"circle\"\nat = [50, 60]\nradius = 12\n\
        [settings.world.missions.defend.spawn]\nshape = \"polygon\"\npoints = [[90, 60], [100, 60], [100, 70]]\n";
    let w = world(text);
    assert!(warnings(&w).is_empty(), "{:?}", warnings(&w));
    let m = mission_fmt(&file(&w), "d");
    assert_eq!(
        m.kind,
        fmt::MissionKind::Defend {
            wave_s: 20,
            pool: Vec::new(),
            resupply_s: 0,
            area: Some(fmt::DefendArea::Circle {
                cell: [50, 60],
                radius: 12
            }),
            spawn: Some(fmt::DefendArea::Polygon(vec![
                [90, 60],
                [100, 60],
                [100, 70]
            ])),
        }
    );
}

#[test]
fn a_spawn_zone_touching_the_guard_is_warned_about() {
    let text = "[[settings.world.missions]]\nid = \"d\"\ntype = \"defend\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n\
        [settings.world.missions.defend.guard]\nshape = \"circle\"\nat = [50, 60]\nradius = 12\n\
        [settings.world.missions.defend.spawn]\nshape = \"circle\"\nat = [63, 60]\nradius = 2\n";
    let w = world(text);
    assert!(has(&w, "missions[0].defend.spawn"), "{:?}", warnings(&w));
}

#[test]
fn an_extract_needs_a_zone_or_an_exit() {
    let bare =
        world("[[settings.world.missions]]\nid = \"e\"\ntype = \"extract\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n");
    assert!(has(&bare, "missions[0].extract"));
    assert!(file(&bare).mission("e").is_none());
    let zoned = world(
        "[[settings.world.missions]]\nid = \"e\"\ntype = \"extract\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n\
         [settings.world.missions.zone]\nat = [30, 40]\nradius = 8\nhold = 15\n",
    );
    assert!(warnings(&zoned).is_empty(), "{:?}", warnings(&zoned));
    assert_eq!(
        mission_fmt(&file(&zoned), "e").extract_zone,
        Some(fmt::ExtractZone {
            cell: [30, 40],
            radius: 8,
            hold_s: 15
        })
    );
}

#[test]
fn a_trophy_still_needs_its_entry_and_exit() {
    let w = world(
        "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\n\
         weapons = [\"Shotgun\"]\nkills = [{ count = 1 }]\n",
    );
    assert!(file(&w).mission("t").is_none());
}

#[test]
fn an_on_kill_trophy_needs_no_exit() {
    let w = world(
        "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\nentries = [\"beach\"]\n\
         animals = [\"Moa\"]\nweapons = [\"Shotgun\"]\nkills = [{ count = 1 }]\n\
         [settings.world.missions.trophy]\nfinish = \"on_kill\"\n",
    );
    let m = mission_fmt(&file(&w), "t");
    assert!(m.exits.is_empty());
    assert!(matches!(
        m.kind,
        fmt::MissionKind::Trophy {
            finish: Some(fmt::TrophyFinish::OnKill)
        }
    ));
}

#[test]
fn a_zone_trophy_needs_no_exit() {
    let w = world(
        "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\nentries = [\"beach\"]\n\
         animals = [\"Moa\"]\nweapons = [\"Shotgun\"]\nkills = [{ count = 1 }]\n\
         [settings.world.missions.zone]\nat = [30, 40]\nradius = 8\nhold = 15\n",
    );
    let m = mission_fmt(&file(&w), "t");
    assert!(m.exits.is_empty() && m.extract_zone.is_some());
}

#[test]
fn a_roster_that_removes_a_kill_species_is_flagged() {
    let w = world(
        "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\nentries = [\"beach\"]\n\
         animals = [\"Moa\", \"Rex\"]\nweapons = [\"Shotgun\"]\nkills = [{ name = \"Moa\", count = 1 }]\n\
         exits = [\"pad\"]\n[settings.world.missions.roster]\nblacklist = [\"moa\"]\n",
    );
    let w = warnings(&w);
    assert!(
        w.iter()
            .any(|(k, m)| k.ends_with("kills[0].name") && m.contains("cannot be made")),
        "{w:?}"
    );
}

#[test]
fn a_whitelist_without_the_kill_species_is_flagged_and_a_pin_clears_it() {
    let base = "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\nentries = [\"beach\"]\n\
         animals = [\"Moa\", \"Rex\"]\nweapons = [\"Shotgun\"]\nkills = [{ name = \"Moa\", count = 1 }]\n\
         exits = [\"pad\"]\n[settings.world.missions.roster]\nwhitelist = [\"Rex\"]\n";
    let flagged = warnings(&world(base));
    assert!(flagged.iter().any(|(k, _)| k.ends_with("kills[0].name")));
    let pinned =
        format!("{base}[[settings.world.missions.dinos]]\nat = [50, 60]\nspecies = \"Moa\"\n");
    let clear = warnings(&world(&pinned));
    assert!(
        !clear.iter().any(|(k, _)| k.ends_with("kills[0].name")),
        "{clear:?}"
    );
}

#[test]
fn a_roster_that_keeps_the_kill_species_is_not_flagged() {
    let w = world(
        "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\nentries = [\"beach\"]\n\
         animals = [\"Moa\", \"Rex\"]\nweapons = [\"Shotgun\"]\nkills = [{ name = \"Moa\", count = 1 }]\n\
         exits = [\"pad\"]\n[settings.world.missions.roster]\nwhitelist = [\"MOA\"]\n",
    );
    assert!(!warnings(&w)
        .iter()
        .any(|(k, _)| k.ends_with("kills[0].name")));
}

#[test]
fn a_kill_and_extract_trophy_without_a_zone_needs_its_exit() {
    let w = world(
        "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\nentries = [\"beach\"]\n\
         animals = [\"Moa\"]\nweapons = [\"Shotgun\"]\nkills = [{ count = 1 }]\n\
         [settings.world.missions.trophy]\nfinish = \"kill_and_extract\"\n",
    );
    assert!(file(&w).mission("t").is_none());
}

#[test]
fn a_trophy_with_no_zone_and_no_exit_still_needs_an_exit() {
    let w = world(
        "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\nentries = [\"beach\"]\n\
         animals = [\"Moa\"]\nweapons = [\"Shotgun\"]\nkills = [{ count = 1 }]\n",
    );
    assert!(file(&w).mission("t").is_none());
}

#[test]
fn an_on_kill_trophy_still_needs_an_entry() {
    let w = world(
        "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\n\
         animals = [\"Moa\"]\nweapons = [\"Shotgun\"]\nkills = [{ count = 1 }]\n\
         [settings.world.missions.trophy]\nfinish = \"on_kill\"\n",
    );
    assert!(file(&w).mission("t").is_none());
}

#[test]
fn a_pin_or_zone_off_the_map_is_warned_and_left_out() {
    let w = world(
        "[[settings.world.missions]]\nid = \"e\"\ntype = \"extract\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n\
         start_at = [-1, 5]\nexits = [\"pad\"]\n\
         dinos = [{ at = [5, 5], species = \"Moa\" }, { species = \"Moa\" }]\n\
         [settings.world.missions.zone]\nat = [2000, 5]\n",
    );
    assert!(has(&w, "missions[0].start_at"), "{:?}", warnings(&w));
    assert!(has(&w, "missions[0].zone.at"), "{:?}", warnings(&w));
    assert!(has(&w, "missions[0].dinos[1]"), "{:?}", warnings(&w));
    let m = mission_fmt(&file(&w), "e");
    assert_eq!(m.spawn_pin, None);
    assert_eq!(m.extract_zone, None);
    assert_eq!(m.pins.len(), 1);
}

#[test]
fn a_horde_species_outside_the_mission_animals_is_warned_about() {
    let w = world(
        "[[settings.world.missions]]\nid = \"h\"\ntype = \"horde\"\narea = \"Vengar\"\nweapons = [\"Shotgun\"]\n\
         animals = [\"Velociraptor\"]\n[settings.world.missions.horde]\n\
         pool = [{ from_wave = 1, species = \"Moa\" }]\n",
    );
    assert!(has(&w, "missions[0].horde.pool[0]"), "{:?}", warnings(&w));
}

#[test]
fn bad_values_are_warned_about_and_clamped() {
    let w = world(
        "[[settings.world.missions]]\nid = \"h\"\ntype = \"horde\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n\
         [settings.world.missions.horde]\nwave_every = 1\nfinish = \"sometimes\"\n\
         [settings.world.missions.horde.boss]\nspecies = \"Raptor\"\nhealth = \"strong\"\nhealth_pct = 0\n",
    );
    assert!(
        has(&w, "missions[0].horde.wave_every"),
        "{:?}",
        warnings(&w)
    );
    assert!(has(&w, "missions[0].horde.finish"), "{:?}", warnings(&w));
    assert!(
        has(&w, "missions[0].horde.boss.health"),
        "{:?}",
        warnings(&w)
    );
    assert!(
        has(&w, "missions[0].horde.boss.health_pct"),
        "{:?}",
        warnings(&w)
    );
    let m = mission_fmt(&file(&w), "h");
    let fmt::MissionKind::Horde {
        wave_s,
        finish,
        boss,
        ..
    } = m.kind
    else {
        panic!("not a horde");
    };
    assert_eq!(wave_s, fmt::WAVE_RANGE.0);
    assert_eq!(finish, fmt::HordeFinish::Timer);
    assert_eq!(
        boss.map(|b| b.health),
        Some(fmt::BossHealth::ScalePct(fmt::BOSS_HEALTH_RANGE.0))
    );
}

#[test]
fn a_table_of_another_kind_is_warned_about_and_ignored() {
    let w = world(
        "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\nentries = [\"beach\"]\nexits = [\"pad\"]\n\
         animals = [\"Moa\"]\nweapons = [\"Shotgun\"]\nkills = [{ count = 1 }]\n\
         [settings.world.missions.horde]\nwave_every = 10\n",
    );
    assert!(has(&w, "missions[0].horde"), "{:?}", warnings(&w));
    assert_eq!(
        mission_fmt(&file(&w), "t").kind,
        fmt::MissionKind::default()
    );
}

#[test]
fn a_two_sided_roster_is_warned_about_and_the_whitelist_is_kept() {
    let w = world(
        "[[settings.world.missions]]\nid = \"t\"\ntype = \"horde\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n\
         [settings.world.missions.roster]\nwhitelist = [\"Moa\"]\nblacklist = [\"Dodo\"]\n",
    );
    assert!(has(&w, "missions[0].roster"), "{:?}", warnings(&w));
    assert_eq!(
        mission_fmt(&file(&w), "t").roster,
        Some(fmt::RosterFilter::Whitelist(vec!["Moa".into()]))
    );
}

#[test]
fn a_horde_recipe_needs_schema_four_and_a_legacy_one_does_not() {
    let legacy = Recipe::parse(
        "[recipe]\nschema = 1\n[settings.world]\nenabled = true\n\
         [[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(legacy.needed_schema(), 1);
    let horde = Recipe::parse(
        "[recipe]\nschema = 1\n[settings.world]\nenabled = true\n\
         [[settings.world.missions]]\nid = \"h\"\ntype = \"horde\"\narea = \"Vengar\"\nanimals = [\"Moa\"]\nweapons = [\"Shotgun\"]\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(horde.needed_schema(), 4);
    assert!(horde.to_toml().contains("schema = 4"));
}

#[test]
fn the_horde_example_parses_without_warnings_and_only_kinds_need_schema_four() {
    let w = world(HORDE);
    assert!(warnings(&w).is_empty());
    assert_eq!(w.missions.len(), 1);
    assert_eq!(w.missions[0].kind, "horde");
    assert!(w.missions[0].uses_kinds());
    let plain: Mission =
        toml::from_str("id = \"p\"\narea = \"Vengar\"\n").unwrap_or_else(|e| panic!("{e}"));
    assert!(!plain.uses_kinds());
}

#[test]
fn a_kind_recipe_survives_a_toml_round_trip() {
    let w = world(HORDE);
    let text = Recipe {
        settings: crate::recipe::Settings {
            world: Some(w.clone()),
            ..Default::default()
        },
        ..Default::default()
    }
    .to_toml();
    let back = Recipe::parse(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(back.settings.world, Some(w), "{text}");
}

#[test]
fn a_pinned_dinosaur_on_water_is_warned_about() {
    use crate::mission_map::{AreaFacts, Terrain};
    use crate::validate::Names;
    let mut terrain = Terrain::flat(10);
    terrain.set_wet(140, 90);
    let names = Names {
        areas: vec!["Vengar".into()],
        animals: vec!["Tyrannosaurus Rex".into()],
        weapons: vec!["Shotgun".into()],
        maps: vec![AreaFacts {
            area: "Vengar".into(),
            terrain: Some(terrain),
            spawning: None,
        }],
        ..Names::default()
    };
    let w = world(
        "[[settings.world.missions]]\nid = \"e\"\ntype = \"extract\"\narea = \"Vengar\"\n\
         animals = [\"Tyrannosaurus Rex\"]\nweapons = [\"Shotgun\"]\nexits = [\"pad\"]\n\
         dinos = [{ at = [140, 90], species = \"Tyrannosaurus Rex\" }, { at = [5, 5], species = \"Tyrannosaurus Rex\" }]\n",
    );
    let mut out = Vec::new();
    check(&w, Some(&names), &mut |k, m| out.push((k, m)));
    assert!(
        out.iter()
            .any(|(k, _)| k.ends_with("missions[0].dinos[0].at")),
        "{out:?}"
    );
    assert!(
        !out.iter().any(|(k, _)| k.ends_with("dinos[1].at")),
        "{out:?}"
    );
}

/// The built game's facts for `animals`, each `(name, ai)`, for the kill check.
fn names_of(animals: &[(&str, Option<i32>)]) -> crate::validate::Names {
    crate::validate::Names {
        animals: animals.iter().map(|a| a.0.into()).collect(),
        animal_facts: animals.iter().map(|a| (a.1, 0)).collect(),
        ..crate::validate::Names::default()
    }
}

/// The kill-species warnings of a trophy on `Vengar` with `extra` settings.
fn kill_warnings(extra: &str, names: Option<&crate::validate::Names>) -> Vec<(String, String)> {
    let w = world(&format!(
        "[[settings.world.missions]]\nid = \"t\"\narea = \"Vengar\"\nentries = [\"beach\"]\n\
         animals = [\"Moa\", \"Rex\"]\nweapons = [\"Shotgun\"]\nkills = [{{ name = \"Moa\", count = 1 }}]\n\
         exits = [\"pad\"]\n{extra}"
    ));
    let mut out = Vec::new();
    check(&w, names, &mut |k, m| out.push((k, m)));
    out.into_iter()
        .filter(|(k, _)| k.ends_with("kills[0].name"))
        .collect()
}

#[test]
fn ambients_off_removes_an_ambient_kill_species_and_a_pin_clears_it() {
    let names = names_of(&[("Moa", Some(5)), ("Rex", Some(20))]);
    let flagged = kill_warnings("ambients = false\n", Some(&names));
    assert!(
        flagged
            .iter()
            .any(|(_, m)| m.starts_with("ambients = false removes")),
        "{flagged:?}"
    );
    let pinned = kill_warnings(
        "ambients = false\n[[settings.world.missions.dinos]]\nat = [50, 60]\nspecies = \"Moa\"\n",
        Some(&names),
    );
    assert!(pinned.is_empty(), "{pinned:?}");
}

#[test]
fn ambients_on_keeps_an_ambient_kill_species_whatever_the_roster() {
    let names = names_of(&[("Moa", Some(5)), ("Rex", Some(20))]);
    let w = kill_warnings(
        "ambients = true\n[settings.world.missions.roster]\nblacklist = [\"Moa\"]\n",
        Some(&names),
    );
    assert!(w.is_empty(), "the ambients setting decides it: {w:?}");
}

#[test]
fn ambients_off_leaves_a_hunted_animal_to_the_roster() {
    let names = names_of(&[("Moa", Some(20)), ("Rex", Some(20))]);
    let w = kill_warnings("ambients = false\n", Some(&names));
    assert!(w.is_empty(), "a non-ambient kill is not ambients': {w:?}");
    let roster = kill_warnings(
        "ambients = false\n[settings.world.missions.roster]\nblacklist = [\"Moa\"]\n",
        Some(&names),
    );
    assert!(
        roster
            .iter()
            .any(|(_, m)| m.starts_with("the roster removes")),
        "{roster:?}"
    );
}

#[test]
fn an_unknown_ambient_is_not_flagged_while_ambients_is_set() {
    let w = kill_warnings("ambients = false\n", None);
    assert!(w.is_empty(), "no facts, no claim: {w:?}");
}

#[test]
fn hidden_dinosaurs_reach_the_file_and_need_schema_4() {
    let w = world(
        "[[settings.world.missions]]\nid = \"m\"\narea = \"Vengar\"\nanimals = [\"Moa\", \"Rex\"]\n\
         weapons = [\"Shotgun\"]\nentries = [\"beach\"]\nexits = [\"pad\"]\n\
         hidden_dinos = [\"Moa\", \" moa\", \"Rex\"]\nkills = [{ name = \"Rex\", count = 1 }]\n",
    );
    let m = &w.missions[0];
    assert!(m.uses_kinds());
    assert!(m.must_know("rex") && !m.must_know("Moa"));
    let hidden = crate::mission::kind::convert(m).unwrap().hidden;
    assert!(!hidden.all);
    assert_eq!(hidden.species, ["Moa", "Rex"]);
    let mut found = Vec::new();
    crate::mission::check(&w, None, &mut |key, text| {
        found.push(format!("{key}: {text}"))
    });
    let about: Vec<_> = found
        .iter()
        .filter(|f| f.contains("hidden_dinos"))
        .collect();
    assert_eq!(about.len(), 1, "{found:?}");
    assert!(about[0].contains("Rex"));
    let all = Mission {
        hide_all_dinos: true,
        ..Mission::default()
    };
    assert!(all.uses_kinds());
}
