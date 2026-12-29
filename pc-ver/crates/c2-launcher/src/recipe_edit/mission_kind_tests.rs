use super::*;
use c2_mods::mission::kind::{
    Boss, Defend, Extract, Horde, Pool, Roster, Trophy, WeaponLimit, Zone,
};
use c2_mods::world::Marker;
use eframe::egui;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_kind_keeps_its_own_table_and_drops_the_others() {
    let mut m = Mission::default();
    set_kind(&mut m, Kind::Horde);
    assert_eq!((m.kind.as_str(), kind_of(&m)), ("horde", Kind::Horde));
    assert!(m.horde.is_some() && m.trophy.is_none());
    m.horde.as_mut().unwrap().wave_every = Some(45);
    set_kind(&mut m, Kind::Defend);
    assert!(m.horde.is_none() && m.defend.is_some());
    set_kind(&mut m, Kind::Horde);
    assert_eq!(
        m.horde.as_ref().unwrap().wave_every,
        None,
        "the defend's table went with the switch"
    );
    set_kind(&mut m, Kind::Trophy);
    assert_eq!((m.kind.as_str(), kind_of(&m)), ("", Kind::Trophy));
    assert!(m.trophy.is_none() && m.horde.is_none() && m.extract.is_none());
}

#[test]
fn an_extract_starts_with_an_empty_table() {
    let mut m = Mission::default();
    set_kind(&mut m, Kind::Extract);
    assert_eq!(m.extract, Some(Extract::default()));
}

#[test]
fn the_roster_modes_read_back_as_they_were_set() {
    let animals = names(&["Rex", "Moa"]);
    let mut m = Mission::default();
    assert_eq!(roster_mode(&m), RosterMode::Full);
    set_roster_mode(&mut m, RosterMode::Only, &animals);
    assert_eq!(roster_mode(&m), RosterMode::Only);
    assert_eq!(m.roster.as_ref().unwrap().whitelist, names(&["Rex"]));
    set_roster_mode(&mut m, RosterMode::Except, &animals);
    // An empty blacklist still reads as "all but these" until a name is picked.
    assert_eq!(roster_mode(&m), RosterMode::Except);
    roster_names(&mut m, RosterMode::Except)
        .unwrap()
        .push("Moa".into());
    assert_eq!(m.roster.as_ref().unwrap().blacklist, names(&["Moa"]));
    set_roster_mode(&mut m, RosterMode::Full, &animals);
    assert!(m.roster.is_none());
}

#[test]
fn switching_the_roster_keeps_no_names_of_the_other_list() {
    let animals = names(&["Rex"]);
    let mut m = Mission {
        roster: Some(Roster {
            whitelist: names(&["Rex"]),
            blacklist: Vec::new(),
        }),
        ..Mission::default()
    };
    set_roster_mode(&mut m, RosterMode::Except, &animals);
    assert_eq!(m.roster, Some(Roster::default()));
}

#[test]
fn a_weapon_limit_of_a_gun_the_mission_drops_is_pruned() {
    let mut m = Mission {
        weapons: names(&["Rifle"]),
        weapon_limits: vec![
            WeaponLimit {
                name: "rifle".into(),
                ammo: Some(4),
                tranq: None,
            },
            WeaponLimit {
                name: "Cannon".into(),
                ammo: Some(2),
                tranq: None,
            },
        ],
        ..Mission::default()
    };
    prune_limits(&mut m);
    assert_eq!(m.weapon_limits.len(), 1);
    assert_eq!(m.weapon_limits[0].name, "rifle");
}

#[test]
fn health_modes_round_trip() {
    let mut b = Boss::default();
    assert_eq!(health_of(&b), Health::Normal);
    set_health(&mut b, Health::OneShot);
    assert_eq!(
        (health_of(&b), b.health.as_deref()),
        (Health::OneShot, Some("one-shot"))
    );
    set_health(&mut b, Health::Invincible);
    assert_eq!(health_of(&b), Health::Invincible);
    set_health(&mut b, Health::Percent);
    assert_eq!((health_of(&b), b.health_pct), (Health::Percent, Some(100)));
    b.health_pct = Some(250);
    set_health(&mut b, Health::Percent);
    assert_eq!(b.health_pct, Some(250), "a percent keeps its value");
    set_health(&mut b, Health::Normal);
    assert_eq!((b.health.clone(), b.health_pct), (None, None));
}

fn full_mission() -> Mission {
    let mut m = Mission {
        id: "night".into(),
        area: "Ravan".into(),
        animals: names(&["Rex", "Moa"]),
        weapons: names(&["Rifle"]),
        entries: names(&["beach"]),
        exits: names(&["pad"]),
        roster: Some(Roster {
            whitelist: names(&["Rex"]),
            blacklist: Vec::new(),
        }),
        ambients: Some(false),
        weapon_limits: vec![WeaponLimit {
            name: "Rifle".into(),
            ammo: Some(9),
            tranq: Some(false),
        }],
        dinos: vec![Dino {
            at: Some([10, 20]),
            species: "Moa".into(),
        }],
        start_at: None,
        zone: Some(Zone {
            at: Some([30, 40]),
            radius: Some(8),
            hold: Some(15),
        }),
        trophy: Some(Trophy {
            finish: Some("kill_and_extract".into()),
        }),
        kills: vec![c2_mods::mission::Kill {
            name: "Rex".into(),
            count: 1,
        }],
        ..Mission::default()
    };
    set_kind(&mut m, Kind::Trophy);
    m.trophy = Some(Trophy {
        finish: Some("kill_and_extract".into()),
    });
    m
}

fn lists() -> (Vec<String>, Vec<String>, Vec<String>, Vec<Marker>) {
    (
        names(&["Rex", "Moa"]),
        names(&["Rifle", "Shotgun"]),
        names(&["beach"]),
        vec![Marker {
            id: "pad".into(),
            area: "Ravan".into(),
            at: Some([700.0, 100.0]),
        }],
    )
}

/// Draws every block of a mission for `kind` in a headless frame.
fn draw_all(m: &mut Mission, kind: Kind) -> Mission {
    set_kind(m, kind);
    let (animals, weapons, entries, exits) = lists();
    let lists = Lists {
        animals: &animals,
        weapons: &weapons,
        starts: &entries,
        exits: &exits,
        restrictions: &[],
    };
    let before = m.clone();
    let mut pick = |_: &mut egui::Ui, _: String, _: &mut Vec<String>, _: &[String], _: &str| false;
    let mut kills = |_: &mut egui::Ui, _: &mut Mission| {};
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        type_ui(ui, m);
        start_ui(ui, 0, m, &lists, &mut pick);
        dinos_ui(ui, 0, m, &lists, &mut pick);
        roster_ui(ui, 0, m, &lists, &mut pick);
        ambients_ui(ui, m);
        weapons_ui(ui, 0, m, &lists, &mut pick);
        win_ui(ui, 0, m, &lists, &mut pick, &mut kills);
    });
    out.textures_delta.clear();
    before
}

#[test]
fn every_kind_is_laid_out_and_drawing_changes_nothing() {
    for kind in [Kind::Trophy, Kind::Horde, Kind::Extract, Kind::Defend] {
        let mut m = full_mission();
        let before = draw_all(&mut m, kind);
        assert_eq!(m, before, "{kind:?}");
    }
}

#[test]
fn a_defend_mission_shows_its_warning_text_and_keeps_its_guard() {
    let mut m = full_mission();
    set_kind(&mut m, Kind::Defend);
    m.defend = Some(Defend {
        guard: Some(Shape {
            shape: "circle".into(),
            at: Some([100, 100]),
            radius: Some(12),
            points: Vec::new(),
        }),
        ..Defend::default()
    });
    let guard = m.defend.as_ref().unwrap().guard.clone();
    draw_all(&mut m, Kind::Defend);
    assert_eq!(m.defend.as_ref().unwrap().guard, guard);
    assert!(DEFEND_WARNING.contains("defending trees") && DEFEND_WARNING.contains("\u{2014}"));
}

#[test]
fn a_horde_boss_keeps_its_species_and_pool() {
    let mut m = Mission::default();
    set_kind(&mut m, Kind::Horde);
    let h = m.horde.as_mut().unwrap();
    h.pool = vec![Pool {
        from_wave: 2,
        species: "Moa".into(),
    }];
    h.boss = Some(Boss {
        species: "Rex".into(),
        ..Boss::default()
    });
    let before = m.clone();
    draw_all(&mut m, Kind::Horde);
    assert_eq!(m.horde, before.horde);
}

#[test]
fn a_new_horde_draws_its_defaults_without_being_written_until_changed() {
    let mut m = Mission::default();
    set_kind(&mut m, Kind::Horde);
    let table = m.horde.clone();
    draw_all(&mut m, Kind::Horde);
    assert_eq!(m.horde, table);
    assert_eq!(m.horde, Some(Horde::default()));
}

#[test]
fn a_tranquilizer_answer_that_is_the_weapons_own_is_not_stored() {
    assert_eq!(tranq_value(true, true), None);
    assert_eq!(tranq_value(false, true), Some(false));
    assert_eq!(tranq_value(false, false), None);
    assert_eq!(tranq_value(true, false), Some(true));
}
