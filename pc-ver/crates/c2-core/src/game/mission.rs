//! A mission hunt (ADV-WORLD phase 9, not in the original): a hunt on a
//! fixed start with a locked loadout, kills to make, an optional time limit
//! and an exit to reach. It runs the same on every platform; the frontend
//! only starts it ([`Hunt::start_mission`]) and reads how it ended
//! ([`Hunt::mission_end`]).
//!
//! * Kills count against the mission's `{name, count}` requirements. A
//!   named requirement counts that animal alone; an unnamed one counts any
//!   of the mission's animals. Tranquilized animals do not count.
//! * Once the kills are met, walking into an exit's radius completes the
//!   mission. A mission with no exit in its area completes when the kills
//!   are met; one with no kills completes at the exit. (Extraction by the
//!   hardcore ship is not used: it needs the hardcore ruleset's zone and
//!   rules state, and a mission must not depend on the recipe's hardcore
//!   switch.)
//! * The limit runs with the game: nothing counts while it is paused.
//! * Death, the limit running out, or leaving early fails it, unless the
//!   mission allows the normal escape (`escape normal`): then leaving at any
//!   point is no failed try and keeps and spends nothing. Retrying is free.
//! * The trophy room is saved only when the mission's trophies are on
//!   ([`Hunt::saves_room`]).
//! * A horde or a defend sends waves on a timer ([`waves`]). Its finish
//!   replaces the kill and exit rules above: a timer horde and a defend win
//!   when the clock runs out, a kill-count horde on its kills, an extract
//!   horde at its extraction. Refills come every `resupply` seconds.
//! * Extraction ([`Hunt::extracted`]): a mission's zone, when it has one,
//!   is held for its hold time; with no zone, an exit completes it. An
//!   extract wins by extraction alone. A trophy's `on_kill` finish ignores
//!   exits; its `kill_and_extract` (and the unset rule) also need the
//!   extraction. A mission with no zone or exit has no extraction.

#[cfg(not(feature = "std"))]
#[allow(unused_imports)]
use crate::portable_math::FloatMath;
#[cfg(not(feature = "std"))]
use alloc::{boxed::Box, string::String, vec::Vec};

use c2_formats::mission::{DinoPin, Kill, MissionKind, RosterFilter, TrophyFinish, WeaponLimit};

mod loadout;
pub(crate) use loadout::roster_allows;
mod place;
#[cfg(any(feature = "std", feature = "portable-load"))]
pub mod strays;
mod target;
mod waves;

pub use waves::{WaveState, ALIVE_MAX};

use super::{GameEvent, Hunt, MissionEnd};
use crate::area::Area;
use crate::CELL;

/// The size of an exit point with none of its own, cells.
pub const EXIT_RADIUS_CELLS: u32 = 16;

/// How near an exit's centre the hunter must be, world units. It is also the
/// radius the map draws for the exit, so the circle is where reaching the
/// exit counts.
pub const EXIT_RADIUS: f32 = EXIT_RADIUS_CELLS as f32 * CELL;

/// A mission's extraction zone as the hunt plays it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MissionZone {
    /// The centre, cells (as the exits are).
    pub cell: [f32; 2],
    /// Cells.
    pub radius: f32,
    /// Seconds the hunter must stay inside without a break.
    pub hold_s: u32,
}

/// A mission as the hunt plays it: names resolved, places in world units.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MissionPlan {
    pub id: String,
    /// The name shown on the mission HUD (empty: the id).
    pub title: String,
    pub kills: Vec<Kill>,
    /// The mission's animals (an unnamed kill counts these; empty: any).
    pub animals: Vec<String>,
    /// The locked weapons.
    pub weapons: Vec<String>,
    /// The locked equipment (shown on the HUD).
    pub equipment: Vec<String>,
    /// Seconds; 0: no limit.
    pub limit_s: u32,
    /// Where the hunter may start, cells (a `spawn_pin` is the only entry).
    pub entries: Vec<[f32; 2]>,
    /// Where the hunter may leave, cells.
    pub exits: Vec<[f32; 2]>,
    /// The extraction zone; none: the exits are the extraction.
    pub zone: Option<MissionZone>,
    /// Whether the kills' trophies and points are kept.
    pub trophies: bool,
    /// Leaving early is the ordinary way out, not a failed try.
    pub escape_normal: bool,
    /// What wins the mission and, for a horde or a defend, its waves.
    pub kind: MissionKind,
    /// Dinosaurs placed at exact cells when the mission starts.
    pub pins: Vec<DinoPin>,
    /// Which species the wildlife may be; none: all of them.
    pub roster: Option<RosterFilter>,
    /// Whether ambient animals are on, overriding the roster; none: as the
    /// roster says.
    pub ambients: Option<bool>,
    /// The rounds and tranquilizer setting of each weapon; a weapon not
    /// listed keeps the game's own.
    pub weapon_limits: Vec<WeaponLimit>,
}

impl MissionPlan {
    /// The start cell for `seed`, among the listed entries (none: the
    /// caller's own start).
    pub fn entry(&self, seed: u32) -> Option<[f32; 2]> {
        (!self.entries.is_empty()).then(|| self.entries[seed as usize % self.entries.len()])
    }

    /// The hunter's start cell on `area`: the chosen entry, moved to dry
    /// ground near it.
    pub fn start_cell(&self, area: &Area, seed: u32) -> Option<(u16, u16)> {
        let [x, z] = self.entry(seed)?;
        let (x, z) = super::teleport::landing(area, x * CELL, z * CELL)?;
        Some(((x / CELL) as u16, (z / CELL) as u16))
    }
}

/// How a mission failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fail {
    Died,
    TimeUp,
    /// The hunter left before finishing.
    Left,
}

/// How a mission ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissionResult {
    /// In this many seconds.
    Complete(u32),
    Failed(Fail),
}

/// A mission under way.
#[derive(Debug, Clone)]
pub struct MissionPlay {
    pub plan: MissionPlan,
    /// Game time spent, ms (paused time is not counted).
    pub elapsed_ms: i32,
    pub result: Option<MissionResult>,
    /// The waves and refills so far (a horde or a defend).
    pub waves: WaveState,
    /// Most wave animals alive at once (the platform's; see [`ALIVE_MAX`]).
    pub wave_cap: usize,
    /// Time the hunter has stood in the zone without a break, ms.
    pub hold_ms: i32,
    /// Whether the confirmed leave was from a marked place (none: no leave
    /// confirmed).
    pub left_from_target: Option<bool>,
}

impl MissionPlay {
    /// Whole seconds left of the limit (none: no limit).
    pub fn seconds_left(&self) -> Option<u32> {
        (self.plan.limit_s > 0).then(|| {
            let left = self.plan.limit_s as i32 * 1000 - self.elapsed_ms;
            ((left + 999) / 1000).max(0) as u32
        })
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

impl Hunt {
    /// Starts the mission `plan` on `area` (this hunt's map): the weapons
    /// locked to the mission's, with the mission's rounds and tranquilizer
    /// setting (the hunter's own option does not apply), its roster, and its pinned dinosaurs placed. Not in a
    /// survival, the trophy room or an observer's hunt. `wave_cap` is the
    /// most wave animals alive at once (a horde's or a defend's);
    /// [`ALIVE_MAX`] on PC, Android and Wii U.
    ///
    /// Ammunition and supplies come back between missions, not during one:
    /// every mission starts with its full loadout (a new hunt does), and a
    /// mission gets no ammunition drops from the hardcore rules.
    pub fn start_mission(&mut self, area: &Area, plan: MissionPlan, wave_cap: usize) {
        if self.survival.is_some() || self.opts.trophy || self.opts.observer {
            return;
        }
        if !plan.weapons.is_empty() {
            self.weapons.keep_named(&plan.weapons);
        }
        if let Some(hc) = self.hardcore.as_deref_mut() {
            hc.rules.ammo_drops = 0;
            hc.drops.clear();
        }
        self.apply_loadout(area, &plan);
        self.mission = Some(Box::new(MissionPlay {
            plan,
            elapsed_ms: 0,
            result: None,
            waves: WaveState::default(),
            wave_cap,
            hold_ms: 0,
            left_from_target: None,
        }));
    }

    pub fn mission(&self) -> Option<&MissionPlay> {
        self.mission.as_deref()
    }

    /// How many kills count toward requirement `k` of the plan.
    pub(super) fn kills_toward(&self, k: &Kill, animals: &[String]) -> u32 {
        self.kills
            .iter()
            .filter(|h| !h.tranq)
            .filter(|h| {
                let name = self.record_name(h.ctype).0;
                let own = self
                    .herd
                    .species
                    .get(h.ctype)
                    .map_or("", |s| s.info.name.as_str());
                if k.name.trim().is_empty() {
                    animals.is_empty() || animals.iter().any(|a| same(a, &name) || same(a, own))
                } else {
                    same(&k.name, &name) || same(&k.name, own)
                }
            })
            .count() as u32
    }

    /// Whether every kill requirement is met (true with none).
    pub fn mission_kills_met(&self) -> bool {
        self.mission().is_none_or(|m| {
            m.plan
                .kills
                .iter()
                .all(|k| self.kills_toward(k, &m.plan.animals) >= k.count)
        })
    }

    /// Each requirement's kills so far and asked, in order.
    pub fn mission_progress(&self) -> Vec<(u32, u32)> {
        self.mission()
            .map(|m| {
                m.plan
                    .kills
                    .iter()
                    .map(|k| (self.kills_toward(k, &m.plan.animals).min(k.count), k.count))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Whether the hunter stands at one of the mission's exits.
    fn at_mission_exit(&self) -> bool {
        self.mission().is_some_and(|m| {
            m.plan.exits.iter().any(|e| {
                let (x, z) = (e[0] * CELL, e[1] * CELL);
                (self.player.x - x).powi(2) + (self.player.z - z).powi(2)
                    <= EXIT_RADIUS * EXIT_RADIUS
            })
        })
    }

    /// Whether the hunter stands inside `zone`.
    pub(super) fn in_zone(&self, zone: &MissionZone) -> bool {
        let (x, z) = (zone.cell[0] * CELL, zone.cell[1] * CELL);
        let r = zone.radius * CELL;
        (self.player.x - x).powi(2) + (self.player.z - z).powi(2) <= r * r
    }

    /// Whether the mission has an extraction: a zone, or else exits.
    pub(super) fn has_extraction(&self) -> bool {
        self.mission()
            .is_some_and(|m| m.plan.zone.is_some() || !m.plan.exits.is_empty())
    }

    /// Whether the hunter has extracted: his zone held for its hold time,
    /// or, with no zone, him at an exit. False with no extraction.
    pub fn extracted(&self) -> bool {
        let Some(m) = self.mission() else {
            return false;
        };
        match m.plan.zone {
            Some(zone) => self.in_zone(&zone) && m.hold_ms >= zone.hold_s as i32 * 1000,
            None => !m.plan.exits.is_empty() && self.at_mission_exit(),
        }
    }

    /// Counts the time spent in the zone without a break, once a tick.
    fn track_zone(&mut self, dt: i32) {
        let zone = self.mission().and_then(|m| m.plan.zone);
        let inside = zone.is_some_and(|z| self.in_zone(&z));
        if let Some(m) = self.mission.as_deref_mut() {
            m.hold_ms = if inside { m.hold_ms + dt } else { 0 };
        }
    }

    /// Once a tick, with the game running.
    pub(super) fn mission_step(&mut self, area: &Area, dt: i32, out: &mut Vec<GameEvent>) {
        let Some(m) = self.mission.as_deref() else {
            return;
        };
        if m.result.is_some() {
            return;
        }
        let elapsed = m.elapsed_ms + dt;
        let waves = waves::has_waves(&m.plan.kind);
        let extract = matches!(m.plan.kind, MissionKind::Extract { .. });
        self.track_zone(dt);
        let result = if waves {
            self.mission_waves(area, elapsed, out);
            self.remove_sunk_waves();
            self.wave_result(elapsed)
        } else if extract {
            self.extract_boss(area);
            self.extract_result(elapsed)
        } else {
            self.plain_result(elapsed)
        };
        if let Some(m) = self.mission.as_deref_mut() {
            m.elapsed_ms = elapsed;
            m.result = result;
        }
        match result {
            Some(MissionResult::Complete(_)) => {
                out.push(GameEvent::Message(
                    crate::text::tr(crate::text::Key::MissionsMissionComplete).into(),
                ));
                self.leave_alive();
            }
            Some(MissionResult::Failed(Fail::TimeUp)) => {
                out.push(GameEvent::Message(
                    crate::text::tr(crate::text::Key::MissionsTimeIsUp).into(),
                ));
                self.outcome = Some(super::Outcome::Died);
            }
            _ => {}
        }
    }

    /// Why the mission has failed at mission time `elapsed` (ms), if it has:
    /// death first, then the clock.
    fn failure(&self, elapsed: i32) -> Option<Fail> {
        let m = self.mission()?;
        let limit = m.plan.limit_s as i32 * 1000;
        if self.death.is_some() {
            Some(Fail::Died)
        } else if limit > 0 && elapsed >= limit {
            Some(Fail::TimeUp)
        } else {
            None
        }
    }

    /// Mission time `elapsed` (ms) as a completed run's whole seconds.
    fn complete_at(elapsed: i32) -> MissionResult {
        MissionResult::Complete(((elapsed + 999) / 1000).max(1) as u32)
    }

    /// How a trophy mission ends at mission time `elapsed` (ms): none yet,
    /// failed, or complete. Its finish: `on_kill` ends it on the kills;
    /// the unset rule and `kill_and_extract` also need the extraction, when
    /// the mission has one, and need some kill or extraction to be asked.
    fn plain_result(&self, elapsed: i32) -> Option<MissionResult> {
        let m = self.mission()?;
        if let Some(f) = self.failure(elapsed) {
            return Some(MissionResult::Failed(f));
        }
        let met = self.mission_kills_met();
        let alive = self.health > 0;
        let no_kills = m.plan.kills.is_empty();
        let complete = match m.plan.kind {
            MissionKind::Trophy {
                finish: Some(TrophyFinish::OnKill),
            } => alive && !no_kills && met,
            _ => {
                let has_extraction = self.has_extraction();
                let done = !no_kills || has_extraction;
                alive && done && met && (!has_extraction || self.extracted())
            }
        };
        complete.then(|| Self::complete_at(elapsed))
    }

    /// How an extract ends at mission time `elapsed` (ms): none yet, failed,
    /// or complete at its extraction. The clock and death fail it.
    fn extract_result(&self, elapsed: i32) -> Option<MissionResult> {
        if let Some(f) = self.failure(elapsed) {
            return Some(MissionResult::Failed(f));
        }
        (self.health > 0 && self.extracted()).then(|| Self::complete_at(elapsed))
    }

    /// Leaving by the exit prompt before the mission is done fails it,
    /// unless the mission allows the normal escape or the hunter leaves from
    /// a marked place.
    pub(super) fn mission_forfeits(&self) -> bool {
        self.mission().is_some_and(|m| {
            !m.plan.escape_normal && !matches!(m.result, Some(MissionResult::Complete(_)))
        })
    }

    /// Whether the hunter left the mission by the normal escape, before it
    /// was done. Leaving from a marked place is not this: it keeps the
    /// trophies.
    fn mission_left_early(&self) -> bool {
        !self.leaving_from_target()
            && self
                .mission()
                .is_some_and(|m| m.plan.escape_normal && m.result.is_none())
    }

    /// Whether the trophy room is saved when the hunt is left alive:
    /// always, except in a mission whose trophies are off or that was left
    /// early.
    pub fn saves_room(&self) -> bool {
        self.mission_unbanked().is_none()
    }

    /// Why a mission left alive keeps nothing (none: it keeps its kills, or
    /// this is no mission).
    pub(super) fn mission_unbanked(&self) -> Option<super::Unbanked> {
        let m = self.mission()?;
        if self.mission_left_early() {
            Some(super::Unbanked::Left)
        } else if !m.plan.trophies {
            Some(super::Unbanked::TrophiesOff)
        } else {
            None
        }
    }

    /// Whether a kill's trophy is kept (the ship collects it).
    pub(super) fn keeps_trophies(&self) -> bool {
        self.mission().is_none_or(|m| m.plan.trophies)
    }

    /// How the mission ended, for the record: none when this is no mission.
    pub fn mission_end(&self) -> Option<MissionEnd> {
        let m = self.mission()?;
        // An unfinished mission left from a marked place is no failed try.
        let unfinished = self.mission().is_some_and(|m| m.result.is_none());
        if self.mission_left_early() || (unfinished && self.leaving_from_target()) {
            return None;
        }
        let seconds = match m.result {
            Some(MissionResult::Complete(s)) => Some(s),
            _ => None,
        };
        // The score and size records need the points banked: a completed
        // run with trophies on (`mission_unbanked`).
        let (score, size) = if seconds.is_some() && self.mission_unbanked().is_none() {
            self.run_totals()
        } else {
            (0, 0.0)
        };
        Some(MissionEnd {
            id: m.plan.id.clone(),
            seconds,
            score,
            size,
        })
    }

    /// The points of the kills so far, and the longest animal killed in
    /// metres (the species' length at scale 1, times the animal's scale; the
    /// tranquilized do not count as kills).
    fn run_totals(&self) -> (i32, f32) {
        self.kills
            .iter()
            .filter(|k| !k.tranq)
            .fold((0i32, 0.0f32), |(score, size), k| {
                let length = self
                    .herd
                    .species
                    .get(k.ctype)
                    .map_or(0.0, |s| s.info.length)
                    * k.scale;
                (score.saturating_add(k.score), size.max(length))
            })
    }
}
