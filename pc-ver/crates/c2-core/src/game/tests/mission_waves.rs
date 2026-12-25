//! Horde and defend missions: the wave schedule, what each wave brings, the
//! finish of each kind, the boss, the refills, and where the waves start and
//! how they move.

use super::support::setup;
use crate::area::Area;
use crate::game::mission::ALIVE_MAX;
use crate::game::{Fail, GameEvent, Hunt, HuntInput, MissionPlan, MissionResult, Outcome};
use crate::CELL;
#[cfg(not(feature = "std"))]
use alloc::{string::String, vec, vec::Vec};
use c2_formats::mission::{BossDino, BossHealth, DefendArea, HordeFinish, MissionKind, PoolEntry};

/// A wave every 30 seconds; the pool is a Rex from wave 1 and a Stegosaurus
/// from wave 2.
const WAVE_S: u32 = 30;

fn pool() -> Vec<PoolEntry> {
    vec![
        PoolEntry {
            from_wave: 1,
            species: "Rex".into(),
        },
        PoolEntry {
            from_wave: 2,
            species: "Stego".into(),
        },
    ]
}

fn horde(finish: HordeFinish) -> MissionKind {
    MissionKind::Horde {
        wave_s: WAVE_S,
        pool: pool(),
        resupply_s: 0,
        finish,
        boss: None,
    }
}

fn defend(guard: DefendArea, spawn: Option<DefendArea>) -> MissionKind {
    MissionKind::Defend {
        wave_s: WAVE_S,
        pool: pool(),
        resupply_s: 0,
        area: Some(guard),
        spawn,
    }
}

fn circle(x: i32, z: i32, radius: u32) -> DefendArea {
    DefendArea::Circle {
        cell: [x, z],
        radius,
    }
}

/// A hunt on the flat map, the hunter at cell (500, 500), with the mission
/// `kind` of `limit_s` seconds started. The hunter cannot die; the one
/// ambient animal is far off.
fn start(kind: MissionKind, limit_s: u32) -> (Area, Hunt) {
    start_capped(kind, limit_s, ALIVE_MAX)
}

/// [`start`] with `cap` wave animals alive at once.
fn start_capped(kind: MissionKind, limit_s: u32, cap: usize) -> (Area, Hunt) {
    let (area, mut h, _) = setup(true);
    h.herd.species[0].info.name = "Rex".into();
    h.herd.species[1].info.name = "Stego".into();
    h.herd.chars[0].pos = [900.0 * CELL, 0.0, 900.0 * CELL];
    h.invincible = true;
    let plan = MissionPlan {
        id: "waves".into(),
        limit_s,
        kind,
        ..MissionPlan::default()
    };
    h.start_mission(&area, plan, cap);
    (area, h)
}

/// Ticks of 10 ms for `ms`, returning the events.
fn ticks(h: &mut Hunt, area: &Area, ms: i32) -> Vec<GameEvent> {
    let mut ev = Vec::new();
    for _ in 0..ms / 10 {
        h.tick(area, &[], &HuntInput::default(), 10, &mut ev);
    }
    ev
}

fn result(h: &Hunt) -> Option<MissionResult> {
    h.mission().and_then(|m| m.result)
}

/// The animals that came in a wave (not the ambient ones).
fn wave_animals(h: &Hunt) -> Vec<usize> {
    (0..h.herd.chars.len())
        .filter(|&i| h.herd.chars[i].wave > 0)
        .collect()
}

/// The cell an animal stands on.
fn cell_of(h: &Hunt, i: usize) -> (i64, i64) {
    let p = h.herd.chars[i].pos;
    ((p[0] / CELL) as i64, (p[2] / CELL) as i64)
}

fn messages(ev: &[GameEvent]) -> Vec<String> {
    ev.iter()
        .filter_map(|e| match e {
            GameEvent::Message(m) => Some(m.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_first_wave_comes_after_one_interval() {
    let (area, mut h) = start(horde(HordeFinish::Timer), 0);
    let ev = ticks(&mut h, &area, 29_000);
    assert_eq!(h.mission().unwrap().waves.sent, 0);
    assert!(wave_animals(&h).is_empty(), "no wave before 30 s");
    assert!(messages(&ev).iter().all(|m| !m.starts_with("Wave")));
    let ev = ticks(&mut h, &area, 2_000);
    assert_eq!(h.mission().unwrap().waves.sent, 1);
    assert_eq!(wave_animals(&h).len(), 1, "one Rex from wave 1");
    assert_eq!(h.herd.chars[wave_animals(&h)[0]].ctype, 0);
    assert!(messages(&ev).contains(&String::from("Wave 1")));
}

#[test]
fn the_pool_joins_by_wave() {
    let (area, mut h) = start(horde(HordeFinish::Timer), 0);
    ticks(&mut h, &area, 61_000);
    assert_eq!(h.mission().unwrap().waves.sent, 2);
    let w1: Vec<usize> = wave_animals(&h)
        .into_iter()
        .filter(|&i| h.herd.chars[i].wave == 1)
        .collect();
    let w2: Vec<usize> = wave_animals(&h)
        .into_iter()
        .filter(|&i| h.herd.chars[i].wave == 2)
        .collect();
    assert!(
        w1.iter().all(|&i| h.herd.chars[i].ctype == 0),
        "wave 1: Rex"
    );
    let mut species: Vec<usize> = w2.iter().map(|&i| h.herd.chars[i].ctype).collect();
    species.sort_unstable();
    assert_eq!(species, vec![0, 1], "wave 2: the Rex and the Stegosaurus");
}

#[test]
fn live_wave_animals_stay_under_the_cap() {
    let (area, mut h) = start(horde(HordeFinish::Timer), 0);
    // Twenty waves, no kills: the count stops at the cap.
    ticks(&mut h, &area, 20 * 30_000 + 1_000);
    assert!(h.mission().unwrap().waves.sent >= 20);
    let alive = wave_animals(&h).len();
    assert_eq!(alive, ALIVE_MAX, "the cap is reached");
}

#[test]
fn a_timer_horde_is_won_when_the_clock_runs_out() {
    let (area, mut h) = start(horde(HordeFinish::Timer), 60);
    ticks(&mut h, &area, 59_000);
    assert_eq!(result(&h), None);
    ticks(&mut h, &area, 2_000);
    assert_eq!(result(&h), Some(MissionResult::Complete(60)));
    assert_ne!(h.outcome(), Some(Outcome::Died), "a win is not a death");
    assert_eq!(h.mission_end().unwrap().seconds, Some(60));
}

#[test]
fn a_kill_count_horde_wins_on_its_wave_kills_only() {
    let (area, mut h) = start(horde(HordeFinish::KillCount(2)), 300);
    let mut ev = Vec::new();
    ticks(&mut h, &area, 61_000);
    let wave = wave_animals(&h);
    assert_eq!(wave.len(), 3);
    // The ambient animal (not a wave one) does not count.
    h.apply_remote_hit(&area, 0, 0, true, false, &mut ev);
    assert_eq!(h.mission().unwrap().waves.kills, 0);
    h.apply_remote_hit(&area, 0, wave[0], true, false, &mut ev);
    ticks(&mut h, &area, 10);
    assert_eq!(result(&h), None, "one of two");
    h.apply_remote_hit(&area, 0, wave[1], true, false, &mut ev);
    ticks(&mut h, &area, 10);
    assert!(matches!(result(&h), Some(MissionResult::Complete(_))));
}

#[test]
fn an_extract_horde_wins_at_its_exit_and_fails_at_the_clock() {
    let kind = horde(HordeFinish::Extract);
    let (area, mut h) = start(kind.clone(), 30);
    h.mission.as_deref_mut().unwrap().plan.exits = vec![[900.0, 900.0]];
    ticks(&mut h, &area, 1_000);
    assert_eq!(result(&h), None, "the exit is far off");
    h.player.x = 900.0 * CELL;
    h.player.z = 900.0 * CELL;
    ticks(&mut h, &area, 10);
    assert!(matches!(result(&h), Some(MissionResult::Complete(_))));

    let (area, mut h) = start(kind, 30);
    h.mission.as_deref_mut().unwrap().plan.exits = vec![[900.0, 900.0]];
    ticks(&mut h, &area, 31_000);
    assert_eq!(
        result(&h),
        Some(MissionResult::Failed(Fail::TimeUp)),
        "the clock fails an extract horde"
    );
    assert_eq!(h.outcome(), Some(Outcome::Died));
}

#[test]
fn an_extract_horde_wins_by_holding_its_zone() {
    let (area, mut h) = start(horde(HordeFinish::Extract), 30);
    h.mission.as_deref_mut().unwrap().plan.zone = Some(crate::game::mission::MissionZone {
        cell: [900.0, 900.0],
        radius: 2.0,
        hold_s: 1,
    });
    h.player.x = 900.0 * CELL;
    h.player.z = 900.0 * CELL;
    ticks(&mut h, &area, 900);
    assert_eq!(result(&h), None, "the hold is not yet done");
    ticks(&mut h, &area, 100);
    assert!(matches!(result(&h), Some(MissionResult::Complete(_))));
}

#[test]
fn a_refill_comes_every_resupply_interval() {
    let kind = MissionKind::Horde {
        wave_s: WAVE_S,
        pool: pool(),
        resupply_s: 20,
        finish: HordeFinish::Timer,
        boss: None,
    };
    let (area, mut h) = start(kind, 0);
    h.weapons.shots_left[0] = 0;
    let mut ev = ticks(&mut h, &area, 19_000);
    assert_eq!(h.mission().unwrap().waves.refills, 0);
    assert_eq!(h.weapons.shots_left[0], 0);
    ev.extend(ticks(&mut h, &area, 2_000));
    assert_eq!(h.mission().unwrap().waves.refills, 1);
    assert!(h.weapons.shots_left[0] > 0, "the rifle is topped up");
    assert!(messages(&ev).contains(&String::from("Supplies refilled")));
}

#[test]
fn a_defend_is_won_by_its_clock() {
    let (area, mut h) = start(defend(circle(500, 500, 3), None), 60);
    ticks(&mut h, &area, 59_000);
    assert_eq!(result(&h), None);
    ticks(&mut h, &area, 2_000);
    assert_eq!(result(&h), Some(MissionResult::Complete(60)));
}

#[test]
fn a_defend_with_its_hunter_dead_is_failed() {
    let (area, mut h) = start(defend(circle(500, 500, 3), None), 60);
    h.death = Some(crate::game::DeathCam {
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
fn defend_waves_path_round_the_ground_and_horde_waves_come_straight() {
    let (area, mut h) = start(defend(circle(500, 500, 3), None), 300);
    ticks(&mut h, &area, 31_000);
    assert!(!wave_animals(&h).is_empty());
    assert!(
        wave_animals(&h)
            .iter()
            .all(|&i| !h.herd.chars[i].direct_wave),
        "defend waves path round buildings"
    );
    let (area, mut h) = start(horde(HordeFinish::Timer), 300);
    ticks(&mut h, &area, 31_000);
    assert!(wave_animals(&h)
        .iter()
        .all(|&i| h.herd.chars[i].direct_wave));
}

#[test]
fn defend_waves_start_outside_the_guard_on_the_standoff_ring() {
    let guard = circle(500, 500, 3);
    let (area, mut h) = start(defend(guard.clone(), None), 300);
    ticks(&mut h, &area, 61_000);
    let wave = wave_animals(&h);
    assert!(wave.len() >= 2);
    for i in wave {
        let (x, z) = cell_of(&h, i);
        assert!(!guard.reaches(x, z), "{x},{z} touches the guard");
        let d = (((x - 500).pow(2) + (z - 500).pow(2)) as f32).sqrt();
        assert!((47.0..=81.0).contains(&d), "{x},{z} is {d} cells off");
    }
}

#[test]
fn a_drawn_spawn_zone_holds_the_waves() {
    let guard = circle(500, 500, 3);
    let zone = circle(700, 500, 4);
    let (area, mut h) = start(defend(guard, Some(zone.clone())), 300);
    ticks(&mut h, &area, 61_000);
    let wave = wave_animals(&h);
    assert!(!wave.is_empty());
    for i in wave {
        let (x, z) = cell_of(&h, i);
        assert!(zone.covers(x, z), "{x},{z} is outside the zone");
    }
}

#[test]
fn a_boss_is_placed_at_its_cell_with_its_speed_and_health() {
    let kind = MissionKind::Horde {
        wave_s: WAVE_S,
        pool: pool(),
        resupply_s: 0,
        finish: HordeFinish::Timer,
        boss: Some(BossDino {
            species: "Rex".into(),
            cell: Some([700, 620]),
            speed_pct: 150,
            health: BossHealth::OneShot,
        }),
    };
    let (area, mut h) = start(kind, 0);
    ticks(&mut h, &area, 31_000);
    let boss = wave_animals(&h)
        .into_iter()
        .find(|&i| h.herd.chars[i].pace.is_some())
        .expect("the boss came with the first wave");
    assert_eq!(cell_of(&h, boss), (700, 620));
    assert_eq!(h.herd.chars[boss].pace, Some(1.5));
    assert_eq!(h.herd.chars[boss].health, 1);
    assert!(h.mission().unwrap().waves.boss_placed);
}

#[test]
fn an_invincible_boss_takes_no_damage() {
    let kind = MissionKind::Horde {
        wave_s: WAVE_S,
        pool: pool(),
        resupply_s: 0,
        finish: HordeFinish::Timer,
        boss: Some(BossDino {
            species: "Rex".into(),
            cell: None,
            speed_pct: 100,
            health: BossHealth::Invincible,
        }),
    };
    let (area, mut h) = start(kind, 0);
    ticks(&mut h, &area, 31_000);
    let boss = wave_animals(&h)
        .into_iter()
        .find(|&i| h.herd.chars[i].invulnerable)
        .expect("an invincible boss");
    let before = h.herd.chars[boss].health;
    let mut ev = Vec::new();
    h.apply_remote_hit(&area, 0, boss, true, false, &mut ev);
    assert_eq!(h.herd.chars[boss].health, before);
    assert!(!ev.iter().any(|e| matches!(e, GameEvent::Killed { .. })));
}

#[test]
fn a_horde_clock_pauses_with_the_game() {
    let (area, mut h) = start(horde(HordeFinish::Timer), 60);
    h.paused = true;
    ticks(&mut h, &area, 61_000);
    let m = h.mission().unwrap();
    assert_eq!((m.elapsed_ms, m.waves.sent), (0, 0));
    assert_eq!(result(&h), None);
}

#[test]
fn leaving_a_horde_early_is_a_failed_try() {
    let (area, mut h) = start(horde(HordeFinish::Timer), 300);
    ticks(&mut h, &area, 5_000);
    h.exit_prompt = true;
    h.confirm_exit();
    ticks(&mut h, &area, 5_000);
    assert_eq!(h.outcome(), Some(Outcome::Died));
    assert_eq!(
        h.mission_end().and_then(|e| e.seconds),
        None,
        "no time for a failed try"
    );
}

#[test]
fn a_percent_boss_has_that_share_of_its_health() {
    let boss_health = |health: BossHealth| {
        let kind = MissionKind::Horde {
            wave_s: WAVE_S,
            pool: pool(),
            resupply_s: 0,
            finish: HordeFinish::Timer,
            boss: Some(BossDino {
                species: "Rex".into(),
                cell: None,
                speed_pct: 100,
                health,
            }),
        };
        let (area, mut h) = start(kind, 0);
        ticks(&mut h, &area, 31_000);
        let boss = wave_animals(&h)
            .into_iter()
            .find(|&i| h.herd.chars[i].pace.is_some())
            .expect("the boss");
        h.herd.chars[boss].health
    };
    let full = boss_health(BossHealth::ScalePct(100));
    assert!(full > 1, "a full-health boss has more than one point");
    assert_eq!(boss_health(BossHealth::ScalePct(50)), (full / 2).max(1));
}

#[test]
fn trophy_missions_keep_their_rules() {
    // A trophy mission has no waves, no refills and no boss.
    let (area, mut h) = start(MissionKind::Trophy { finish: None }, 0);
    ticks(&mut h, &area, 61_000);
    let m = h.mission().unwrap();
    assert_eq!((m.waves.sent, m.waves.refills), (0, 0));
    assert!(wave_animals(&h).is_empty());
}

#[test]
fn the_status_counts_down_to_the_next_wave_and_resupply() {
    let kind = MissionKind::Horde {
        wave_s: WAVE_S,
        pool: pool(),
        resupply_s: 70,
        finish: HordeFinish::Timer,
        boss: None,
    };
    let (area, mut h) = start(kind, 0);
    ticks(&mut h, &area, 10_000);
    let w = h.mission_status().and_then(|s| s.waves).unwrap();
    assert_eq!(w.next_wave, Some((1, 20)), "wave 1 in 20 s");
    assert_eq!(w.refill_in, Some(60), "the first resupply at 70 s");
    assert_eq!(w.wave_kills, None, "a timer horde has no wave kill goal");
}

#[test]
fn a_kill_count_horde_shows_its_wave_kills() {
    let (_area, h) = start(horde(HordeFinish::KillCount(10)), 0);
    let w = h.mission_status().and_then(|s| s.waves).unwrap();
    assert_eq!(w.wave_kills, Some((0, 10)));
    assert_eq!(w.refill_in, None, "no resupply, no refill line");
}

#[test]
fn a_platform_cap_below_twelve_holds_the_waves_to_it() {
    let (area, mut h) = start_capped(horde(HordeFinish::Timer), 0, 6);
    ticks(&mut h, &area, 20 * 30_000 + 1_000);
    assert_eq!(wave_animals(&h).len(), 6, "the 3DS cap of six");
}

#[test]
fn a_fallen_wave_animal_is_removed_once_its_body_sinks() {
    let (area, mut h) = start(horde(HordeFinish::Timer), 0);
    ticks(&mut h, &area, 3 * 30_000 + 1_000);
    let before = h.herd.chars.len();
    let i = wave_animals(&h)[0];
    h.herd.chars[i].health = 0;
    h.herd.chars[i].dead_ms = crate::dino::SUNK_MS;
    ticks(&mut h, &area, 10);
    assert_eq!(h.herd.chars.len(), before - 1, "the sunk body is gone");
    assert!(
        h.herd.chars.iter().all(|c| c.wave == 0 || c.health > 0),
        "no fallen wave animal is kept"
    );
}
