//! The mission HUD's figures, lines and views.

use crate::game::mission_hud::{clock, HudView, MissionStatus, WaveStatus};
use crate::game::MissionPlan;
use alloc::{string::String, vec, vec::Vec};
use c2_formats::mission::Kill;

fn status() -> MissionStatus {
    let plan = MissionPlan {
        id: "m1".into(),
        title: "First Blood".into(),
        kills: vec![
            Kill {
                name: "Rex".into(),
                count: 2,
            },
            Kill {
                name: "".into(),
                count: 3,
            },
        ],
        limit_s: 300,
        entries: vec![[1.0, 1.0], [2.0, 2.0]],
        exits: vec![[3.0, 3.0]],
        weapons: vec!["Rifle".into()],
        equipment: vec!["Camo".into()],
        ..MissionPlan::default()
    };
    MissionStatus {
        title: plan.title.clone(),
        kills: plan
            .kills
            .iter()
            .zip([2, 1])
            .map(|(k, done)| crate::game::mission_hud::KillLine {
                name: k.name.clone(),
                done,
                need: k.count,
            })
            .collect(),
        time_left: Some(125),
        limit_s: plan.limit_s,
        entries: plan.entries.len(),
        exits: plan.exits.len(),
        weapons: plan.weapons.clone(),
        equipment: plan.equipment.clone(),
        exit_open: false,
        kind: None,
        waves: None,
        zone: false,
        exit_wins: true,
        zone_hold_s: None,
    }
}

#[test]
fn lines_show_kills_time_gear_and_exit() {
    let l: Vec<String> = status().lines().into_iter().map(|l| l.text).collect();
    assert_eq!(l[0], "First Blood");
    assert_eq!(l[1], "Kill Rex: 2/2");
    assert_eq!(l[2], "Kill any of its animals: 1/3");
    assert_eq!(l[3], "Time: 2:05 of 5:00");
    assert_eq!(l[4], "Entries 2  Exits 1");
    assert_eq!(l[5], "Guns: Rifle");
    assert_eq!(l[6], "Gear: Camo");
    assert_eq!(l[7], "Exit: shut until the kills are met");
}

#[test]
fn an_on_kill_trophy_says_the_kills_end_it_whatever_its_exits() {
    let mut s = status();
    s.exit_wins = false;
    assert!(s.shows_exit() && !s.has_exits());
    let text: Vec<String> = s.lines().into_iter().map(|l| l.text).collect();
    assert!(text.contains(&String::from("No exit: the trophies end it")));
    assert!(!text.iter().any(|t| t.starts_with("Exit:")));
}

#[test]
fn a_zone_has_no_exit_line_even_with_exits() {
    let mut s = status();
    s.zone = true;
    assert!(!s.shows_exit());
    assert!(!s
        .lines()
        .iter()
        .any(|l| l.text.starts_with("Exit") || l.text.starts_with("No exit")));
}

#[test]
fn kill_lines_are_met_only_when_done() {
    let m: Vec<_> = status().lines().into_iter().map(|l| l.met).collect();
    assert_eq!(m[1], Some(true));
    assert_eq!(m[2], Some(false));
    assert_eq!(m[7], Some(false));
}

#[test]
fn no_limit_no_kills_and_open_exit() {
    let mut s = status();
    s.time_left = None;
    s.limit_s = 0;
    s.kills.clear();
    s.weapons.clear();
    s.exit_open = true;
    let l: Vec<String> = s.lines().into_iter().map(|l| l.text).collect();
    assert_eq!(l[1], "Kills: none needed");
    assert_eq!(l[2], "Time: no limit");
    assert_eq!(l[4], "Guns: any");
    assert_eq!(l[6], "Exit: open");
}

#[test]
fn the_clock_pads_seconds() {
    assert_eq!(clock(0), "0:00");
    assert_eq!(clock(61), "1:01");
}

#[test]
fn views_switch_and_never_stay_without_a_mission() {
    let v = HudView::Normal;
    assert_eq!(v.pressed(true), HudView::Status);
    assert_eq!(v.pressed(false), HudView::Normal);
    assert_eq!(HudView::Status.back(), HudView::Normal);
    assert_eq!(HudView::Status.now(true), HudView::Status);
    assert_eq!(HudView::Status.now(false), HudView::Normal);
}

#[test]
fn wave_lines_show_the_next_wave_resupply_and_wave_kills() {
    let mut s = status();
    s.kind = Some("Horde");
    s.kills.clear();
    s.exits = 0;
    s.waves = Some(WaveStatus {
        next_wave: Some((3, 40)),
        refill_in: Some(70),
        wave_kills: Some((4, 10)),
    });
    let l: Vec<String> = s.lines().into_iter().map(|l| l.text).collect();
    assert_eq!(l[1], "Horde");
    assert_eq!(l[2], "Wave 3 in 0:40");
    assert_eq!(l[3], "Resupply in 1:10");
    assert_eq!(l[4], "Wave kills 4/10");
    assert_eq!(l[5], "Time: 2:05 of 5:00");
    assert!(!l
        .iter()
        .any(|t| t.starts_with("Exit") || t.starts_with("Kills")));
}

#[test]
fn a_wave_kill_goal_is_met_when_its_count_is() {
    let mut s = status();
    s.waves = Some(WaveStatus {
        next_wave: None,
        refill_in: None,
        wave_kills: Some((10, 10)),
    });
    let l = s.lines();
    let at = l.iter().position(|x| x.text == "Wave kills 10/10");
    assert_eq!(at.map(|i| l[i].met), Some(Some(true)));
}
