//! Horde and defend waves: the schedule, what each wave brings, the boss,
//! the refills, and how the two kinds end.
//!
//! A wave comes every `wave_s` seconds of mission time, the first at
//! `wave_s`, so the schedule does not wait on the kills. Wave `n` brings one
//! animal of each pool species that joins by wave `n`, while fewer than
//! the mission's wave cap ([`MissionPlay::wave_cap`]) of wave animals are
//! alive. A horde's waves come straight for the hunter; a defend's path
//! round the ground ([`Character::direct_wave`]). A wave animal whose body
//! has sunk away is removed, so the herd does not grow over a long mission.

#[cfg(not(feature = "std"))]
use alloc::{format, vec::Vec};

use c2_formats::mission::{BossDino, BossHealth, HordeFinish, MissionKind};

use super::{Fail, MissionResult};
use crate::area::Area;
use crate::dino::index_named;
use crate::game::{GameEvent, Hunt};
use crate::CELL;

/// Most wave animals alive at once on PC, Android and Wii U. A cap keeps the
/// hunt playable; it is not a recipe setting. A platform with less memory
/// passes its own cap to [`Hunt::start_mission`].
pub const ALIVE_MAX: usize = 12;

/// What a mission's waves have done so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WaveState {
    /// Waves sent so far; the next is `sent + 1`.
    pub sent: u32,
    /// Refills so far.
    pub refills: u32,
    /// Wave animals the hunter has killed.
    pub kills: u32,
    /// Whether the boss has been sent.
    pub boss_placed: bool,
}

/// Whether a kind sends waves (horde and defend).
pub(super) fn has_waves(kind: &MissionKind) -> bool {
    matches!(kind, MissionKind::Horde { .. } | MissionKind::Defend { .. })
}

/// Seconds of mission time for a record: whole, rounded up, at least 1.
fn secs(elapsed_ms: i32) -> u32 {
    ((elapsed_ms + 999) / 1000).max(1) as u32
}

impl Hunt {
    fn waves_mut(&mut self) -> Option<&mut WaveState> {
        self.mission.as_deref_mut().map(|m| &mut m.waves)
    }

    /// A wave animal of the hunter's was killed.
    pub(crate) fn count_wave_kill(&mut self) {
        if let Some(w) = self.waves_mut() {
            w.kills += 1;
        }
    }

    /// Sends the waves and refills that are due by mission time `now` (ms).
    pub(super) fn mission_waves(&mut self, area: &Area, now: i32, out: &mut Vec<GameEvent>) {
        let (wave_ms, refill_ms) = match self.mission.as_deref().map(|m| &m.plan.kind) {
            Some(
                MissionKind::Horde {
                    wave_s, resupply_s, ..
                }
                | MissionKind::Defend {
                    wave_s, resupply_s, ..
                },
            ) => (*wave_s as i32 * 1000, *resupply_s as i32 * 1000),
            _ => return,
        };
        while refill_ms > 0
            && self
                .mission
                .as_deref()
                .is_some_and(|m| now >= (m.waves.refills as i32 + 1) * refill_ms)
        {
            self.weapons.resupply();
            if let Some(w) = self.waves_mut() {
                w.refills += 1;
            }
            out.push(GameEvent::Message("Supplies refilled".into()));
        }
        while wave_ms > 0
            && self
                .mission
                .as_deref()
                .is_some_and(|m| now >= (m.waves.sent as i32 + 1) * wave_ms)
        {
            if let Some(w) = self.waves_mut() {
                w.sent += 1;
            }
            self.send_wave(area, out);
        }
    }

    /// Wave `sent` of the mission: the boss with the first wave, then one
    /// animal of each pool species that has joined by now.
    fn send_wave(&mut self, area: &Area, out: &mut Vec<GameEvent>) {
        let Some(m) = self.mission.as_deref() else {
            return;
        };
        let n = m.waves.sent;
        let boss_sent = m.waves.boss_placed;
        let cap = m.wave_cap;
        let (pool, boss, guard, zone, direct) = match &m.plan.kind {
            MissionKind::Horde { pool, boss, .. } => (pool.clone(), boss.clone(), None, None, true),
            MissionKind::Defend {
                pool,
                area: Some(guard),
                spawn,
                ..
            } => (
                pool.clone(),
                None,
                Some(guard.clone()),
                spawn.clone(),
                false,
            ),
            _ => return,
        };
        if let Some(b) = boss.filter(|_| !boss_sent) {
            self.place_boss(area, n, &b, true);
            if let Some(w) = self.waves_mut() {
                w.boss_placed = true;
            }
        }
        for entry in pool.iter().filter(|e| u32::from(e.from_wave) <= n) {
            if self.wave_animals() >= cap {
                break;
            }
            let Some(ct) = self.species_index(&entry.species) else {
                continue;
            };
            if let Some(spot) = self.wave_spot(area, ct, guard.as_ref(), zone.as_ref()) {
                self.add_wave_animal(area, ct, n, spot, direct);
            }
        }
        out.push(GameEvent::Message(format!("Wave {n}")));
    }

    /// Removes the wave animals whose bodies have sunk away (the herd keeps
    /// no more than the living and the recently fallen).
    pub(super) fn remove_sunk_waves(&mut self) {
        while let Some(i) = self
            .herd
            .chars
            .iter()
            .position(|c| c.wave > 0 && c.health == 0 && c.dead_ms >= crate::dino::SUNK_MS)
        {
            self.remove_character(i);
        }
    }

    /// An extract's boss, sent once, with the mission's start. It paths
    /// round terrain, as a defend's wave does.
    pub(super) fn extract_boss(&mut self, area: &Area) {
        let Some(m) = self.mission.as_deref() else {
            return;
        };
        let MissionKind::Extract { boss: Some(b) } = &m.plan.kind else {
            return;
        };
        if m.waves.boss_placed {
            return;
        }
        let b = b.clone();
        self.place_boss(area, 1, &b, false);
        if let Some(w) = self.waves_mut() {
            w.boss_placed = true;
        }
    }

    /// The boss, set to its speed and health. Placed at its cell when one is
    /// given, else with the wave. `direct`: it walks straight at the hunter
    /// (a horde's boss); else it paths round the ground (an extract's).
    fn place_boss(&mut self, area: &Area, n: u32, b: &BossDino, direct: bool) {
        let Some(ct) = self.species_index(&b.species) else {
            return;
        };
        let spot = match b.cell {
            Some([x, z]) => Some(((x as f32 + 0.5) * CELL, (z as f32 + 0.5) * CELL)),
            None => self.wave_spot(area, ct, None, None),
        };
        let Some(spot) = spot else {
            return;
        };
        let Some(i) = self.add_wave_animal(area, ct, n, spot, direct) else {
            return;
        };
        let c = &mut self.herd.chars[i];
        c.pace = Some(f32::from(b.speed_pct) / 100.0);
        match b.health {
            BossHealth::OneShot => c.health = 1,
            BossHealth::ScalePct(p) => c.health = ((c.health * i32::from(p)) / 100).max(1),
            BossHealth::Invincible => c.invulnerable = true,
        }
    }

    /// The index of the species called `name` in this game.
    fn species_index(&self, name: &str) -> Option<usize> {
        index_named(self.herd.species.iter().map(|s| s.info.name.as_str()), name)
    }

    /// Wave animals still alive.
    fn wave_animals(&self) -> usize {
        self.herd
            .chars
            .iter()
            .filter(|c| c.wave > 0 && c.health > 0)
            .count()
    }

    /// How a horde or defend ends at mission time `elapsed` (ms): none yet,
    /// failed, or complete. A timer horde and a defend win when the clock
    /// runs out; the other horde finishes fail then.
    pub(super) fn wave_result(&self, elapsed: i32) -> Option<MissionResult> {
        let m = self.mission()?;
        if self.death.is_some() {
            return Some(MissionResult::Failed(Fail::Died));
        }
        let limit = m.plan.limit_s as i32 * 1000;
        let clock_up = limit > 0 && elapsed >= limit;
        let alive = self.health > 0;
        let won = match &m.plan.kind {
            MissionKind::Horde {
                finish: HordeFinish::KillCount(n),
                ..
            } => m.waves.kills >= *n,
            MissionKind::Horde {
                finish: HordeFinish::Extract,
                ..
            } => self.extracted(),
            _ => false,
        };
        if won && alive {
            return Some(MissionResult::Complete(secs(elapsed)));
        }
        let clock_wins = matches!(
            m.plan.kind,
            MissionKind::Defend { .. }
                | MissionKind::Horde {
                    finish: HordeFinish::Timer,
                    ..
                }
        );
        if clock_up && clock_wins {
            return Some(if alive {
                MissionResult::Complete(m.plan.limit_s)
            } else {
                MissionResult::Failed(Fail::Died)
            });
        }
        clock_up.then_some(MissionResult::Failed(Fail::TimeUp))
    }
}
