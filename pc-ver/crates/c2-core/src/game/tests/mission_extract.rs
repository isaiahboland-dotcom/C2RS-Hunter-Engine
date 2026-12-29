//! Extraction and trophy finishes: an extract held in its zone or at its
//! exit, the clock and death, the trophy finishes (`on_kill`,
//! `kill_and_extract` and the unset rule), the boss an extract sends, and
//! the zone's radar marks and status.

use super::support::setup;
use crate::area::Area;
use crate::game::mission::{MissionZone, ALIVE_MAX, EXIT_RADIUS};
use crate::game::radar::MissionMark;
use crate::game::{
    DeathCam, Fail, GameEvent, Hunt, HuntInput, HuntKill, MissionPlan, MissionResult, Outcome,
    TrophyFate,
};
use crate::CELL;
#[cfg(not(feature = "std"))]
use alloc::{string::String, vec, vec::Vec};
use c2_formats::mission::{BossDino, HordeFinish, Kill, MissionKind, TrophyFinish};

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

/// A hunt with animal 0 "Rex" far from the hunter, the mission started.
fn hunt_with(plan: MissionPlan) -> (Area, Hunt) {
    let (area, mut h, _) = setup(false);
    h.herd.species[0].info.name = "Rex".into();
    h.herd.species[1].info.name = "Stego".into();
    h.herd.chars[0].pos = [900.0 * CELL, 0.0, 900.0 * CELL];
    h.start_mission(&area, plan, ALIVE_MAX);
    (area, h)
}

/// Puts the hunter on cell (x, z).
fn stand_at(h: &mut Hunt, x: f32, z: f32) {
    h.player.x = x * CELL;
    h.player.z = z * CELL;
}

fn zone(x: f32, z: f32, radius: f32, hold_s: u32) -> MissionZone {
    MissionZone {
        cell: [x, z],
        radius,
        hold_s,
    }
}

fn extract(zone: Option<MissionZone>, exits: Vec<[f32; 2]>, limit_s: u32) -> MissionPlan {
    MissionPlan {
        id: "x".into(),
        kind: MissionKind::Extract { boss: None },
        zone,
        exits,
        limit_s,
        ..MissionPlan::default()
    }
}

fn trophy(
    finish: Option<TrophyFinish>,
    exits: Vec<[f32; 2]>,
    zone: Option<MissionZone>,
) -> MissionPlan {
    MissionPlan {
        id: "t".into(),
        kills: vec![Kill {
            name: "Rex".into(),
            count: 1,
        }],
        kind: MissionKind::Trophy { finish },
        exits,
        zone,
        ..MissionPlan::default()
    }
}

fn result(h: &Hunt) -> Option<MissionResult> {
    h.mission().and_then(|m| m.result)
}

#[test]
fn an_extract_completes_once_its_zone_is_held() {
    let (area, mut h) = hunt_with(extract(Some(zone(100.0, 100.0, 3.0, 2)), vec![], 0));
    stand_at(&mut h, 100.0, 100.0);
    ticks(&mut h, &area, 1_990);
    assert_eq!(result(&h), None, "not held long enough yet");
    ticks(&mut h, &area, 10);
    assert_eq!(result(&h), Some(MissionResult::Complete(2)));
    assert_eq!(h.outcome(), Some(Outcome::Exited));
}

#[test]
fn leaving_the_zone_starts_the_hold_again() {
    let (area, mut h) = hunt_with(extract(Some(zone(100.0, 100.0, 3.0, 2)), vec![], 0));
    stand_at(&mut h, 100.0, 100.0);
    ticks(&mut h, &area, 1_500);
    stand_at(&mut h, 200.0, 200.0);
    ticks(&mut h, &area, 100);
    stand_at(&mut h, 100.0, 100.0);
    ticks(&mut h, &area, 1_500);
    assert_eq!(result(&h), None, "the hold began again on re-entry");
    ticks(&mut h, &area, 500);
    assert!(matches!(result(&h), Some(MissionResult::Complete(_))));
}

#[test]
fn a_zone_with_no_hold_completes_on_entry() {
    let (area, mut h) = hunt_with(extract(Some(zone(100.0, 100.0, 2.0, 0)), vec![], 0));
    stand_at(&mut h, 100.0, 100.0);
    ticks(&mut h, &area, 10);
    assert_eq!(result(&h), Some(MissionResult::Complete(1)));
}

#[test]
fn a_zone_ignores_the_exits() {
    let (area, mut h) = hunt_with(extract(
        Some(zone(100.0, 100.0, 2.0, 0)),
        vec![[300.0, 300.0]],
        0,
    ));
    stand_at(&mut h, 300.0, 300.0);
    ticks(&mut h, &area, 100);
    assert_eq!(
        result(&h),
        None,
        "an exit is not the extraction with a zone"
    );
}

#[test]
fn an_extract_without_a_zone_completes_at_its_exit() {
    let (area, mut h) = hunt_with(extract(None, vec![[100.0, 100.0]], 0));
    stand_at(&mut h, 100.0, 100.0);
    ticks(&mut h, &area, 10);
    assert_eq!(result(&h), Some(MissionResult::Complete(1)));
}

#[test]
fn an_extract_with_no_zone_or_exit_never_completes() {
    let (area, mut h) = hunt_with(extract(None, vec![], 0));
    ticks(&mut h, &area, 5_000);
    assert_eq!(result(&h), None);
}

#[test]
fn the_clock_fails_an_extract() {
    let (area, mut h) = hunt_with(extract(Some(zone(100.0, 100.0, 2.0, 60)), vec![], 1));
    ticks(&mut h, &area, 1_000);
    assert_eq!(result(&h), Some(MissionResult::Failed(Fail::TimeUp)));
    assert_eq!(h.outcome(), Some(Outcome::Died));
}

#[test]
fn death_fails_an_extract_even_inside_its_zone() {
    let (area, mut h) = hunt_with(extract(Some(zone(100.0, 100.0, 2.0, 0)), vec![], 0));
    stand_at(&mut h, 100.0, 100.0);
    h.death = Some(DeathCam {
        body: 0,
        killer: None,
        time: 1,
        pos: [0.0; 3],
        alpha: 0.0,
        beta: 0.0,
        base: 824.0,
        lift: 256.0,
        kind: 0,
    });
    h.health = 0;
    ticks(&mut h, &area, 20);
    assert_eq!(result(&h), Some(MissionResult::Failed(Fail::Died)));
}

#[test]
fn an_extract_boss_is_sent_once_with_the_start() {
    let mut p = extract(Some(zone(100.0, 100.0, 2.0, 60)), vec![], 0);
    p.kind = MissionKind::Extract {
        boss: Some(BossDino::new("Rex")),
    };
    let (area, mut h) = hunt_with(p);
    let sent = |h: &Hunt| h.herd.chars.iter().filter(|c| c.wave > 0).count();
    ticks(&mut h, &area, 10);
    assert_eq!(sent(&h), 1, "the boss comes at the start");
    ticks(&mut h, &area, 1_000);
    assert_eq!(sent(&h), 1, "and only once");
    assert!(h.mission().unwrap().waves.boss_placed);
    assert!(
        h.herd
            .chars
            .iter()
            .filter(|c| c.wave > 0)
            .all(|c| !c.direct_wave),
        "the boss paths round the ground, not straight at the hunter"
    );
}

#[test]
fn on_kill_ignores_the_exit() {
    let (area, mut h) = hunt_with(trophy(
        Some(TrophyFinish::OnKill),
        vec![[300.0, 300.0]],
        None,
    ));
    stand_at(&mut h, 100.0, 100.0);
    h.kills.push(kill(0));
    ticks(&mut h, &area, 10);
    assert!(matches!(result(&h), Some(MissionResult::Complete(_))));
}

#[test]
fn kill_and_extract_waits_for_the_exit() {
    let (area, mut h) = hunt_with(trophy(
        Some(TrophyFinish::KillAndExtract),
        vec![[100.0, 100.0]],
        None,
    ));
    stand_at(&mut h, 300.0, 300.0);
    h.kills.push(kill(0));
    ticks(&mut h, &area, 100);
    assert_eq!(result(&h), None, "the kills alone do not end it");
    stand_at(&mut h, 100.0, 100.0);
    ticks(&mut h, &area, 10);
    assert!(matches!(result(&h), Some(MissionResult::Complete(_))));
}

#[test]
fn kill_and_extract_with_no_extraction_is_won_by_the_kills() {
    let (area, mut h) = hunt_with(trophy(Some(TrophyFinish::KillAndExtract), vec![], None));
    h.kills.push(kill(0));
    ticks(&mut h, &area, 10);
    assert!(matches!(result(&h), Some(MissionResult::Complete(_))));
}

#[test]
fn kill_and_extract_holds_its_zone() {
    let (area, mut h) = hunt_with(trophy(
        Some(TrophyFinish::KillAndExtract),
        vec![],
        Some(zone(100.0, 100.0, 2.0, 1)),
    ));
    stand_at(&mut h, 100.0, 100.0);
    h.kills.push(kill(0));
    ticks(&mut h, &area, 900);
    assert_eq!(result(&h), None, "the hold is not yet done");
    ticks(&mut h, &area, 100);
    assert!(matches!(result(&h), Some(MissionResult::Complete(_))));
}

#[test]
fn the_unset_trophy_rule_still_needs_the_exit() {
    let (area, mut h) = hunt_with(trophy(None, vec![[100.0, 100.0]], None));
    stand_at(&mut h, 300.0, 300.0);
    h.kills.push(kill(0));
    ticks(&mut h, &area, 100);
    assert_eq!(result(&h), None);
    stand_at(&mut h, 100.0, 100.0);
    ticks(&mut h, &area, 10);
    assert!(matches!(result(&h), Some(MissionResult::Complete(_))));
}

#[test]
fn an_extract_marks_its_zone_or_else_its_exits() {
    let (_, h) = hunt_with(extract(
        Some(zone(100.0, 100.0, 3.0, 0)),
        vec![[5.0, 6.0]],
        0,
    ));
    assert_eq!(
        h.mission_marks(),
        vec![MissionMark {
            x: 100.0 * CELL,
            z: 100.0 * CELL,
            radius: 3.0 * CELL,
        }]
    );
    let (_, h) = hunt_with(extract(None, vec![[5.0, 6.0]], 0));
    assert_eq!(
        h.mission_marks(),
        vec![MissionMark {
            x: 5.0 * CELL,
            z: 6.0 * CELL,
            radius: EXIT_RADIUS,
        }]
    );
}

/// A trophy mission that ends at an exit marks it, radar or not; one that
/// finishes on its kills has nowhere to send the hunter.
#[test]
fn a_trophy_marks_the_exits_it_ends_at_with_or_without_radar() {
    for finish in [None, Some(TrophyFinish::KillAndExtract)] {
        let (_, mut h) = hunt_with(trophy(finish, vec![[5.0, 6.0]], None));
        for radar in [false, true] {
            h.opts.radar = radar;
            assert_eq!(h.mission_marks().len(), 1, "{finish:?} radar {radar}");
        }
    }
    let (_, h) = hunt_with(trophy(Some(TrophyFinish::OnKill), vec![[5.0, 6.0]], None));
    assert!(h.mission_marks().is_empty());
}

#[test]
fn the_waypoint_is_the_nearest_mark_and_prompts_inside_it() {
    let (_, mut h) = hunt_with(trophy(None, vec![[100.0, 100.0], [400.0, 400.0]], None));
    // Outside the 16-cell zone: about 28 cells from the far exit.
    stand_at(&mut h, 380.0, 380.0);
    assert_eq!(h.mission_waypoint().map(|m| m.x), Some(400.0 * CELL));
    assert!(!h.in_mission_target() && !h.mission_escape_offered());
    stand_at(&mut h, 101.0, 100.0);
    assert_eq!(h.mission_waypoint().map(|m| m.x), Some(100.0 * CELL));
    assert!(h.mission_escape_offered());
    h.press_escape();
    assert!(
        h.show_exit() && !h.mission_escape_offered(),
        "asked already"
    );
    h.health = 0;
    assert_eq!(h.mission_waypoint(), None);
}

/// Leaving from the marked place keeps the trophies though the kills are not
/// met; leaving anywhere else still forfeits.
#[test]
fn escape_at_the_mark_leaves_alive_and_keeps_the_trophies() {
    for escape_normal in [false, true] {
        let plan = MissionPlan {
            kills: vec![Kill {
                name: "Rex".into(),
                count: 2,
            }],
            trophies: true,
            escape_normal,
            ..trophy(None, vec![[100.0, 100.0]], None)
        };
        let (area, mut h) = hunt_with(plan);
        h.kills.push(kill(0));
        stand_at(&mut h, 100.0, 100.0);
        ticks(&mut h, &area, 10);
        assert!(!h.exit_forfeits());
        h.press_escape();
        h.confirm_exit();
        // Walking on during the countdown changes nothing.
        stand_at(&mut h, 300.0, 300.0);
        assert!(!h.exit_forfeits());
        ticks(&mut h, &area, 6_000);
        assert_eq!(h.outcome(), Some(Outcome::Exited));
        assert!(h.saves_room(), "escape_normal {escape_normal}");
        assert!(h.mission_end().is_none(), "not a failed try");
    }
}

#[test]
fn escape_away_from_the_mark_still_forfeits() {
    let (area, mut h) = hunt_with(trophy(None, vec![[100.0, 100.0]], None));
    stand_at(&mut h, 300.0, 300.0);
    assert!(h.exit_forfeits());
    h.press_escape();
    h.confirm_exit();
    stand_at(&mut h, 100.0, 100.0);
    assert!(h.exit_forfeits(), "decided where it was confirmed");
    h.cancel_exit();
    assert!(!h.exit_forfeits(), "called off: as he stands now");
    stand_at(&mut h, 300.0, 300.0);
    h.press_escape();
    h.confirm_exit();
    ticks(&mut h, &area, 6_000);
    assert_eq!(h.outcome(), Some(Outcome::Died));
}

#[test]
fn the_status_shows_the_zone_hold_only_inside_the_zone() {
    let (area, mut h) = hunt_with(extract(Some(zone(100.0, 100.0, 3.0, 2)), vec![], 0));
    let lines = |h: &Hunt| -> Vec<String> {
        h.mission_status()
            .unwrap()
            .lines()
            .into_iter()
            .map(|l| l.text)
            .collect()
    };
    let status = h.mission_status().unwrap();
    assert_eq!(status.kind, Some("Extract"));
    assert!(status.zone);
    stand_at(&mut h, 100.0, 100.0);
    ticks(&mut h, &area, 500);
    assert_eq!(h.mission_status().unwrap().zone_hold_s, Some(2));
    assert!(lines(&h).contains(&String::from("Extract in 0:02")));
    stand_at(&mut h, 300.0, 300.0);
    ticks(&mut h, &area, 10);
    assert_eq!(h.mission_status().unwrap().zone_hold_s, None);
    assert!(!lines(&h).iter().any(|l| l.starts_with("Extract in")));
}

#[test]
fn a_plan_names_its_exit_points_before_the_hunt() {
    let zone = MissionZone {
        cell: [10.0, 20.0],
        radius: 6.0,
        hold_s: 5,
    };
    assert_eq!(
        extract(Some(zone), vec![[1.0, 2.0]], 0).exit_points(),
        [zone]
    );
    let points = extract(None, vec![[1.0, 2.0]], 0).exit_points();
    assert_eq!(
        (points.len(), points[0].radius, points[0].hold_s),
        (1, EXIT_RADIUS / CELL, 0)
    );
    let mut timer = extract(None, vec![[1.0, 2.0]], 0);
    timer.kind = MissionKind::Horde {
        wave_s: 30,
        pool: Vec::new(),
        resupply_s: 0,
        finish: HordeFinish::Timer,
        boss: None,
    };
    assert!(timer.exit_points().is_empty(), "the clock wins: no exit");
}
