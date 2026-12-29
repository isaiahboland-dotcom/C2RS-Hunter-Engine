use super::*;
use crate::world::World;
use alloc::vec;

fn sample() -> Mission {
    Mission {
        id: "rex-run".into(),
        title: "Rex run".into(),
        time: 2,
        entries: vec!["beach".into(), "cove".into()],
        exits: vec!["pad".into()],
        animals: vec!["Tyrannosaurus Rex".into(), "Velociraptor".into()],
        weapons: vec!["Shotgun".into()],
        equipment: vec!["Radar".into()],
        kills: vec![
            Kill {
                name: "Tyrannosaurus Rex".into(),
                count: 1,
            },
            Kill {
                name: String::new(),
                count: 3,
            },
        ],
        time_limit: 600,
        requires: vec!["first".into()],
        hard: true,
        trophies: true,
        escape: Some(Escape::Normal),
        ..Mission::default()
    }
}

/// A world holding `missions` on one area.
fn world_with(missions: Vec<Mission>) -> World {
    let mut w = World::default();
    w.area_mut("area1").missions = missions;
    w
}

fn parsed(text: &str) -> Mission {
    let w = World::parse(text.as_bytes());
    w.areas[0].missions[0].clone()
}

#[test]
fn missions_round_trip_inside_their_area() {
    let mut w = World::default();
    w.area_mut("area1").missions.push(sample());
    w.area_mut("area1").missions.push(Mission::new("first"));
    w.area_mut("area2").missions.push(Mission::new("other"));
    let text = w.to_text();
    assert_eq!(World::parse(text.as_bytes()), w);
    assert_eq!(w.mission("REX-RUN").map(|(m, _)| m), Some("area1"));
    assert_eq!(sample().kills_of("tyrannosaurus rex"), 1);
    assert_eq!(Mission::new("x").label(), "x");
}

#[test]
fn rules_round_trip_and_defaults_write_nothing() {
    let mut w = World::default();
    w.area_mut("area1").missions.push(sample());
    assert!(!w.to_text().contains("mission_rule"));
    w.mission_rules.hard_open = true;
    w.mission_rules.hard_cost = 350;
    w.mission_rules.trophies = false;
    w.mission_rules.hard_after_easy = false;
    let back = World::parse(w.to_text().as_bytes());
    assert_eq!(back.mission_rules, w.mission_rules);
    let m = back.mission("rex-run").unwrap().1;
    assert!(m.hard && m.trophies);
    let r = World::parse(b"mission_rule hard_cost lots\nmission_rule easy_cost 9999999\n");
    assert_eq!(r.mission_rules.hard_cost, HARD_COST);
    assert_eq!(r.mission_rules.easy_cost, COST_MAX);
}

#[test]
fn escape_key_round_trips_in_world_txt() {
    let mut w = World::default();
    w.area_mut("area1").missions.push(sample());
    let mut other = Mission::new("other");
    other.escape = Some(Escape::Fail);
    w.area_mut("area1").missions.push(other);
    w.area_mut("area1").missions.push(Mission::new("plain"));
    assert!(!w.to_text().contains("mission_rule escape"));
    w.mission_rules.escape = Escape::Normal;
    let text = w.to_text();
    assert!(text.contains("mission_rule escape normal\n"));
    let back = World::parse(text.as_bytes());
    assert_eq!(back, w);
    assert_eq!(
        back.mission("rex-run").unwrap().1.escape,
        Some(Escape::Normal)
    );
    assert_eq!(back.mission("other").unwrap().1.escape, Some(Escape::Fail));
    assert_eq!(back.mission("plain").unwrap().1.escape, None);
}

#[test]
fn an_unknown_escape_value_falls_back_to_fail() {
    let w = World::parse(b"mission_rule escape sometimes\n");
    assert_eq!(w.mission_rules.escape, Escape::Fail);
    let w = World::parse(b"area area1\nmission a\nescape nope\n");
    assert_eq!(w.areas[0].missions[0].escape, Some(Escape::Fail));
}

#[test]
fn bad_lines_are_skipped_and_values_clamped() {
    let text = "mission early\n\
                area area1\n\
                mission a\n\
                time dusk\n\
                kill 0 Moa\n\
                kill 500 Moa\n\
                kill many Moa\n\
                limit 5\n\
                entry two words\n\
                entry beach\n\
                entry BEACH\n\
                future thing\n\
                exit pad\n\
                mission a\n\
                title Second of the name\n\
                mission not an id\n\
                title Lost\n\
                spawn beach 1 2\n\
                title After a point\n";
    let w = World::parse(text.as_bytes());
    let a = &w.areas[0];
    assert_eq!(a.missions.len(), 1, "{:?}", a.missions);
    let m = &a.missions[0];
    // A repeated or unusable `mission` line takes its own lines with it.
    assert_eq!(m.title, "");
    assert_eq!(m.time, DEFAULT_TIME);
    assert_eq!(
        m.kills,
        vec![Kill {
            name: "Moa".into(),
            count: KILL_RANGE.1
        }]
    );
    assert_eq!(m.time_limit, LIMIT_RANGE.0);
    assert_eq!(m.entries, vec![String::from("beach")]);
    // An unknown line does not end the mission.
    assert_eq!(m.exits, vec![String::from("pad")]);
    assert_eq!(a.spawns.len(), 1);
}

#[test]
fn a_legacy_mission_has_no_kind_and_writes_no_new_lines() {
    let m = parsed("area area1\nmission a\ntitle A\nkill 1 Moa\nexit pad\n");
    assert_eq!(m.kind, MissionKind::Trophy { finish: None });
    assert_eq!(m.spawn_pin, None);
    assert_eq!(m.extract_zone, None);
    assert!(m.pins.is_empty() && m.roster.is_none() && m.weapon_limits.is_empty());
    let mut w = World::default();
    w.area_mut("area1").missions.push(m);
    let text = w.to_text();
    for word in [
        "kind",
        "dino",
        "roster",
        "ammo",
        "tranq",
        "spawn_pin",
        "extract_zone",
    ] {
        assert!(!text.contains(word), "{word} written for a legacy mission");
    }
}

#[test]
fn the_trophy_win_can_be_named() {
    let on_kill = Mission {
        id: "a".into(),
        kind: MissionKind::Trophy {
            finish: Some(TrophyFinish::OnKill),
        },
        ..Mission::default()
    };
    let extract = Mission {
        id: "b".into(),
        kind: MissionKind::Trophy {
            finish: Some(TrophyFinish::KillAndExtract),
        },
        ..Mission::default()
    };
    let w = world_with(vec![on_kill, extract]);
    let text = w.to_text();
    assert!(text.contains("kind trophy on_kill\n"));
    assert!(text.contains("kind trophy kill_and_extract\n"));
    assert_eq!(World::parse(text.as_bytes()), w);
}

fn horde(id: &str, finish: HordeFinish, boss: Option<BossDino>) -> Mission {
    Mission {
        id: id.into(),
        kind: MissionKind::Horde {
            wave_s: 45,
            pool: vec![
                PoolEntry {
                    from_wave: 1,
                    species: "Velociraptor".into(),
                },
                PoolEntry {
                    from_wave: 4,
                    species: "Tyrannosaurus Rex".into(),
                },
            ],
            resupply_s: 120,
            finish,
            boss,
        },
        ..Mission::default()
    }
}

#[test]
fn every_kind_round_trips() {
    let boss = |health, cell, speed_pct| BossDino {
        species: "Tyrannosaurus Rex".into(),
        cell,
        speed_pct,
        health,
    };
    let mut missions = vec![
        horde(
            "h-timer",
            HordeFinish::Timer,
            Some(boss(BossHealth::OneShot, Some([300, 400]), 150)),
        ),
        horde(
            "h-kills",
            HordeFinish::KillCount(10),
            Some(boss(BossHealth::ScalePct(250), None, BOSS_SPEED_DEFAULT)),
        ),
        horde(
            "h-extract",
            HordeFinish::Extract,
            Some(boss(BossHealth::Invincible, None, 300)),
        ),
        Mission {
            id: "extract".into(),
            kind: MissionKind::Extract { boss: None },
            spawn_pin: Some([10, 20]),
            extract_zone: Some(ExtractZone {
                cell: [30, 40],
                radius: 8,
                hold_s: 15,
            }),
            pins: vec![DinoPin {
                cell: [5, -6],
                species: "Tyrannosaurus Rex".into(),
            }],
            roster: Some(RosterFilter::Whitelist(vec!["Velociraptor".into()])),
            ambients: Some(false),
            weapon_limits: vec![WeaponLimit {
                name: "Shotgun".into(),
                ammo: Some(10),
                tranq: Some(false),
            }],
            hidden: Hidden {
                all: true,
                species: vec!["Tyrannosaurus Rex".into(), "Moa".into()],
            },
            ..Mission::default()
        },
        Mission {
            id: "defend-circle".into(),
            kind: MissionKind::Defend {
                wave_s: WAVE_DEFAULT,
                pool: Vec::new(),
                resupply_s: 0,
                area: Some(DefendArea::Circle {
                    cell: [50, 60],
                    radius: 12,
                }),
                spawn: Some(DefendArea::Polygon(vec![[70, 60], [80, 60], [80, 70]])),
            },
            roster: Some(RosterFilter::Blacklist(vec!["Moa".into(), "Dodo".into()])),
            ..Mission::default()
        },
        Mission {
            id: "defend-poly".into(),
            kind: MissionKind::Defend {
                wave_s: 20,
                pool: vec![PoolEntry {
                    from_wave: 2,
                    species: "Velociraptor".into(),
                }],
                resupply_s: 60,
                area: Some(DefendArea::Polygon(vec![[1, 2], [3, 4], [5, 6]])),
                spawn: None,
            },
            ..Mission::default()
        },
    ];
    missions.push(Mission {
        id: "empty-roster".into(),
        roster: Some(RosterFilter::Whitelist(Vec::new())),
        ..Mission::default()
    });
    let w = world_with(missions);
    let text = w.to_text();
    assert!(text.contains("kind horde kills 10\n"));
    assert!(text.contains("boss_health 250\n"));
    assert!(text.contains("boss_health invincible\n"));
    assert!(text.contains("guard polygon 1 2 3 4 5 6\n"));
    assert!(text.contains("spawn_zone polygon 70 60 80 60 80 70\n"));
    assert!(text.contains("roster whitelist\n"));
    assert_eq!(World::parse(text.as_bytes()), w);
}

#[test]
fn a_kind_line_comes_first_and_its_settings_follow() {
    let m =
        parsed("area area1\nmission a\nkind horde kills 5\nwave_every 20\npool 3 Velociraptor\n");
    let MissionKind::Horde {
        wave_s,
        pool,
        finish,
        ..
    } = m.kind
    else {
        panic!("not a horde: {:?}", m.kind);
    };
    assert_eq!(wave_s, 20);
    assert_eq!(finish, HordeFinish::KillCount(5));
    assert_eq!(
        pool,
        vec![PoolEntry {
            from_wave: 3,
            species: "Velociraptor".into()
        }]
    );
}

#[test]
fn settings_of_another_kind_are_read_and_dropped() {
    let m = parsed(
        "area area1\nmission a\nkind trophy\nwave_every 10\npool 1 Raptor\nboss Raptor\nguard circle 1 2 3\n",
    );
    assert_eq!(m.kind, MissionKind::Trophy { finish: None });
    assert_eq!(m.spawn_pin, None);
}

#[test]
fn a_bad_kind_line_keeps_the_kind_before_it() {
    let m = parsed("area area1\nmission a\nkind extract\nkind horde nonsense\n");
    assert_eq!(m.kind, MissionKind::Extract { boss: None });
    let m = parsed("area area1\nmission a\nkind horde kills nope\n");
    assert_eq!(m.kind, MissionKind::default());
    let m = parsed("area area1\nmission a\nkind shooting\n");
    assert_eq!(m.kind, MissionKind::default());
}

#[test]
fn boss_values_are_clamped_and_read() {
    let m = parsed(
        "area area1\nmission a\nkind horde\nboss Raptor\nboss_cell 7 -8\nboss_speed 9999\nboss_health 0\n",
    );
    let MissionKind::Horde { boss, .. } = m.kind else {
        panic!("not a horde");
    };
    assert_eq!(
        boss,
        Some(BossDino {
            species: "Raptor".into(),
            cell: Some([7, -8]),
            speed_pct: BOSS_SPEED_RANGE.1,
            health: BossHealth::ScalePct(BOSS_HEALTH_RANGE.0),
        })
    );
    let m = parsed("area area1\nmission a\nkind extract\nboss Raptor\nboss_health one_shot\n");
    let MissionKind::Extract { boss: Some(b) } = m.kind else {
        panic!("no boss");
    };
    assert_eq!(b.health, BossHealth::OneShot);
    assert_eq!(b.speed_pct, BOSS_SPEED_DEFAULT);
}

#[test]
fn defend_circle_radius_is_clamped() {
    let m = parsed("area area1\nmission a\nkind defend\nguard circle 4 5 0\n");
    assert_eq!(
        m.kind,
        MissionKind::Defend {
            wave_s: WAVE_DEFAULT,
            pool: Vec::new(),
            resupply_s: 0,
            area: Some(DefendArea::Circle {
                cell: [4, 5],
                radius: DEFEND_RADIUS_RANGE.0
            }),
            spawn: None,
        }
    );
    let m = parsed("area area1\nmission a\nkind defend\nguard polygon 1 2 3 4\n");
    let MissionKind::Defend { area, .. } = m.kind else {
        panic!("not a defend");
    };
    assert_eq!(area, None, "a polygon needs three corners");
}

#[test]
fn extract_zone_defaults_and_clamps() {
    let m = parsed("area area1\nmission a\nextract_zone 3 4\n");
    assert_eq!(
        m.extract_zone,
        Some(ExtractZone {
            cell: [3, 4],
            radius: ZONE_RADIUS_DEFAULT,
            hold_s: 0
        })
    );
    let m = parsed("area area1\nmission a\nextract_zone 3 4 500 9999\n");
    assert_eq!(
        m.extract_zone,
        Some(ExtractZone {
            cell: [3, 4],
            radius: ZONE_RADIUS_RANGE.1 as u8,
            hold_s: HOLD_MAX
        })
    );
}

#[test]
fn roster_lines_replace_the_other_mode() {
    let m = parsed("area area1\nmission a\nroster whitelist Raptor\nroster blacklist Moa\n");
    assert_eq!(m.roster, Some(RosterFilter::Blacklist(vec!["Moa".into()])));
    let m = parsed("area area1\nmission a\nroster sometimes Moa\n");
    assert_eq!(m.roster, None);
}

#[test]
fn weapon_limits_merge_by_name_and_clamp_rounds() {
    let m = parsed("area area1\nmission a\nammo 10 Shotgun\ntranq off shotgun\nammo 0 Rifle\n");
    assert_eq!(
        m.weapon_limits,
        vec![
            WeaponLimit {
                name: "Shotgun".into(),
                ammo: Some(10),
                tranq: Some(false)
            },
            WeaponLimit {
                name: "Rifle".into(),
                ammo: Some(AMMO_RANGE.0),
                tranq: None
            },
        ]
    );
}

#[test]
fn ambients_and_pins_read_with_spaces_in_species() {
    let m = parsed("area area1\nmission a\ndino 140 90 Tyrannosaurus Rex\nambients off\n");
    assert_eq!(
        m.pins,
        vec![DinoPin {
            cell: [140, 90],
            species: "Tyrannosaurus Rex".into()
        }]
    );
    assert_eq!(m.ambients, Some(false));
}

#[test]
fn a_spawn_zone_is_read_as_its_own_shape() {
    let m = parsed(
        "area area1\nmission a\nkind defend\nguard circle 4 5 9\nspawn_zone circle 30 30 4\n",
    );
    let MissionKind::Defend { area, spawn, .. } = m.kind else {
        panic!("not a defend");
    };
    assert_eq!(
        area,
        Some(DefendArea::Circle {
            cell: [4, 5],
            radius: 9
        })
    );
    assert_eq!(
        spawn,
        Some(DefendArea::Circle {
            cell: [30, 30],
            radius: 4
        })
    );
    // A spawn zone on another kind is read and dropped.
    let m = parsed("area area1\nmission a\nkind horde\nspawn_zone circle 1 1 1\n");
    assert_eq!(
        m.kind,
        MissionKind::Horde {
            wave_s: WAVE_DEFAULT,
            pool: Vec::new(),
            resupply_s: 0,
            finish: HordeFinish::Timer,
            boss: None
        }
    );
}

#[test]
fn a_mission_names_every_species_it_plays() {
    use crate::mission::{BossDino, DinoPin, HordeFinish, Kill, MissionKind, PoolEntry};
    let mut m = Mission::new("plays");
    m.animals = vec!["Rex".into()];
    m.kills = vec![
        Kill {
            name: "Moa".into(),
            count: 1,
        },
        Kill {
            name: "  ".into(),
            count: 2,
        },
    ];
    m.kind = MissionKind::Horde {
        wave_s: 30,
        pool: vec![PoolEntry {
            from_wave: 1,
            species: "Allo".into(),
        }],
        resupply_s: 0,
        finish: HordeFinish::Timer,
        boss: Some(BossDino::new("Trex")),
    };
    m.pins = vec![DinoPin {
        cell: [3, 4],
        species: "Pin".into(),
    }];
    assert_eq!(m.species(), ["Rex", "Moa", "Allo", "Trex", "Pin"]);
    assert_eq!(m.wave_species(), ["Allo", "Trex"]);
    m.kind = MissionKind::Extract {
        boss: Some(BossDino::new("Trex")),
    };
    assert_eq!(m.species(), ["Rex", "Moa", "Trex", "Pin"]);
    m.kind = MissionKind::default();
    assert!(m.wave_species().is_empty());
}

#[test]
fn a_hidden_dinosaur_is_shown_when_the_kills_ask_for_it() {
    let m = parsed(
        "area area1\nmission a\nanimal Rex\nanimal Moa\nkill 1 Rex\nbrief_hide REX\nbrief_hide Moa\n\
         brief_hide\n",
    );
    assert_eq!(m.hidden.species.len(), 2);
    assert!(m.must_know(" rex") && !m.hides("Rex"));
    assert!(m.hides("moa") && !m.hides("Raptor"));
    // Any of its animals: each of them counts, and no other does.
    let m = parsed("area area1\nmission a\nanimal Rex\nkill 2\nbrief_hide_all on\n");
    assert!(!m.hides("Rex") && m.hides("Moa"));
    // Only a trophy mission asks for kills.
    let m =
        parsed("area area1\nmission a\nkind extract\nanimal Rex\nkill 1 Rex\nbrief_hide_all on\n");
    assert!(m.hides("Rex"));
}
