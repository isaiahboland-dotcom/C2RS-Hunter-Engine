//! The mission HUD of the 3DS and the Wii U: a touch button in the hunt's
//! controls that swaps the bottom screen (3DS) or the GamePad (Wii U) for a
//! mission status screen, and a Back button that swaps it back. The hunt
//! runs on meanwhile. This is the platform-neutral part: the figures, the
//! text lines, and when the button shows and which view is up. The
//! frontends only draw them and place the buttons.

#[cfg(not(feature = "std"))]
use alloc::{format, string::String, vec::Vec};

use c2_formats::mission::{HordeFinish, MissionKind, TrophyFinish};

use super::{Hunt, MissionPlay};

/// The label of a mission's kind on its row and its status screen. None for
/// a trophy (its rows carry no label, as before the kinds).
pub fn kind_label(kind: &MissionKind) -> Option<&'static str> {
    match kind {
        MissionKind::Horde { .. } => Some(crate::text::tr(crate::text::Key::MissionsKindHorde)),
        MissionKind::Defend { .. } => Some(crate::text::tr(crate::text::Key::MissionsKindDefend)),
        MissionKind::Extract { .. } => Some(crate::text::tr(crate::text::Key::MissionsKindExtract)),
        MissionKind::Trophy { .. } => None,
    }
}

/// The wave figures of a horde or a defend, as the status screen shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveStatus {
    /// The next wave's number and whole seconds until it comes (none: the
    /// mission sends no waves).
    pub next_wave: Option<(u32, u32)>,
    /// Whole seconds until the next resupply (none: no resupply).
    pub refill_in: Option<u32>,
    /// A kill-count horde: its wave kills so far and asked.
    pub wave_kills: Option<(u32, u32)>,
}

/// One kill requirement's progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KillLine {
    /// The animal; empty: any of the mission's animals.
    pub name: String,
    pub done: u32,
    pub need: u32,
}

/// What the status screen shows, read from the running hunt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissionStatus {
    pub title: String,
    pub kills: Vec<KillLine>,
    /// Whole seconds left (none: no limit).
    pub time_left: Option<u32>,
    pub limit_s: u32,
    pub entries: usize,
    pub exits: usize,
    pub weapons: Vec<String>,
    pub equipment: Vec<String>,
    /// The kill requirements are met, so an exit completes the mission.
    pub exit_open: bool,
    /// The kind's label (see [`kind_label`]).
    pub kind: Option<&'static str>,
    /// The wave figures of a horde or a defend.
    pub waves: Option<WaveStatus>,
    /// The mission has its own extraction zone.
    pub zone: bool,
    /// The exits finish the mission: false under a zone, and for a trophy
    /// that finishes on its kills.
    pub exit_wins: bool,
    /// Whole seconds the hunter must still hold the zone, while he stands in
    /// it (none: not in the zone, or no hold to wait out).
    pub zone_hold_s: Option<u32>,
}

impl Hunt {
    /// The status of the mission under way (none: not a mission hunt).
    pub fn mission_status(&self) -> Option<MissionStatus> {
        let m = self.mission()?;
        let p = &m.plan;
        let title = if p.title.trim().is_empty() {
            &p.id
        } else {
            &p.title
        };
        Some(MissionStatus {
            title: title.clone(),
            kills: p
                .kills
                .iter()
                .map(|k| KillLine {
                    name: k.name.trim().into(),
                    done: self.kills_toward(k, &p.animals).min(k.count),
                    need: k.count,
                })
                .collect(),
            time_left: m.seconds_left(),
            limit_s: p.limit_s,
            entries: p.entries.len(),
            exits: p.exit_points().len(),
            weapons: p.weapons.clone(),
            equipment: p.equipment.clone(),
            exit_open: self.mission_kills_met(),
            kind: kind_label(&p.kind),
            waves: wave_status(m),
            zone: p.zone.is_some(),
            exit_wins: p.zone.is_none()
                && !matches!(
                    p.kind,
                    MissionKind::Trophy {
                        finish: Some(TrophyFinish::OnKill)
                    }
                ),
            zone_hold_s: self.zone_hold_left(m),
        })
    }

    /// Whole seconds of the zone's hold still to wait out, while the hunter
    /// stands in the zone (none otherwise).
    fn zone_hold_left(&self, m: &MissionPlay) -> Option<u32> {
        let zone = m.plan.zone?;
        if !self.in_zone(&zone) {
            return None;
        }
        let left_ms = zone.hold_s as i32 * 1000 - m.hold_ms;
        (left_ms > 0).then_some(((left_ms + 999) / 1000) as u32)
    }

    /// Whether the HUD button shows: in a mission hunt that is still going
    /// (not over, the hunter not dead).
    pub fn mission_hud_shown(&self) -> bool {
        self.mission().is_some_and(|m| m.result.is_none()) && self.death.is_none()
    }
}

/// The wave figures of `m` (none for a kind without waves).
fn wave_status(m: &MissionPlay) -> Option<WaveStatus> {
    let (wave_s, resupply_s, goal) = match &m.plan.kind {
        MissionKind::Horde {
            wave_s,
            resupply_s,
            finish,
            ..
        } => (
            *wave_s,
            *resupply_s,
            match finish {
                HordeFinish::KillCount(n) => Some(*n),
                HordeFinish::Timer | HordeFinish::Extract => None,
            },
        ),
        MissionKind::Defend {
            wave_s, resupply_s, ..
        } => (*wave_s, *resupply_s, None),
        MissionKind::Trophy { .. } | MissionKind::Extract { .. } => return None,
    };
    // Whole seconds (rounded up) from now until mission time `due_ms`, at least 0.
    let until = |due_ms: i32| ((due_ms - m.elapsed_ms + 999) / 1000).max(0) as u32;
    let next_wave = (wave_s > 0).then(|| {
        let n = m.waves.sent + 1;
        (n, until(n as i32 * wave_s as i32 * 1000))
    });
    let refill_in =
        (resupply_s > 0).then(|| until((m.waves.refills as i32 + 1) * resupply_s as i32 * 1000));
    Some(WaveStatus {
        next_wave,
        refill_in,
        wave_kills: goal.map(|n| (m.waves.kills.min(n), n)),
    })
}

/// Which screen the bottom screen / GamePad shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HudView {
    #[default]
    Normal,
    Status,
}

impl HudView {
    /// The view after the HUD button is pressed (ignored when the button
    /// is not shown).
    pub fn pressed(self, shown: bool) -> Self {
        if shown {
            Self::Status
        } else {
            Self::Normal
        }
    }

    /// The view after Back.
    pub fn back(self) -> Self {
        Self::Normal
    }

    /// What is up now: the status screen only while the mission goes on.
    pub fn now(self, shown: bool) -> Self {
        if shown {
            self
        } else {
            Self::Normal
        }
    }
}

/// `m:ss`.
pub fn clock(s: u32) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

fn list(v: &[String], none: &str) -> String {
    let v: Vec<&str> = v
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if v.is_empty() {
        none.into()
    } else {
        v.join(", ")
    }
}

/// One line of the status screen; `met` colours it (none: plain).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub met: Option<bool>,
}

fn line(text: String, met: Option<bool>) -> Line {
    Line { text, met }
}

impl MissionStatus {
    /// Whether the status has an exit line. A mission with its own zone is
    /// extracted there, so it has none; a defend has no exits, so none
    /// either. Otherwise the line names the exits, or says the trophies end it.
    pub fn shows_exit(&self) -> bool {
        !self.zone && (self.waves.is_none() || self.exits > 0)
    }

    /// Whether the mission's exits finish it (the exit line names them).
    pub fn has_exits(&self) -> bool {
        self.exit_wins && self.exits > 0
    }

    /// The status as text lines, top to bottom (the title first).
    pub fn lines(&self) -> Vec<Line> {
        let mut out = Vec::new();
        out.push(line(self.title.clone(), None));
        if let Some(kind) = self.kind {
            out.push(line(kind.into(), None));
        }
        if self.kills.is_empty() && self.waves.is_none() {
            out.push(line(
                crate::text::tr(crate::text::Key::MissionsKillsNoneNeeded).into(),
                None,
            ));
        }
        for k in &self.kills {
            let who = if k.name.is_empty() {
                crate::text::tr(crate::text::Key::MissionsAnyOfItsAnimals)
            } else {
                &k.name
            };
            out.push(line(
                crate::text::trf(crate::text::Key::MissionsKillWho, &[&who, &k.done, &k.need]),
                Some(k.done >= k.need),
            ));
        }
        if let Some(w) = &self.waves {
            if let Some((n, in_s)) = w.next_wave {
                out.push(line(
                    crate::text::trf(crate::text::Key::MissionsWaveIn, &[&n, &clock(in_s)]),
                    None,
                ));
            }
            if let Some(in_s) = w.refill_in {
                out.push(line(
                    crate::text::trf(crate::text::Key::MissionsResupplyIn, &[&clock(in_s)]),
                    None,
                ));
            }
            if let Some((done, need)) = w.wave_kills {
                out.push(line(
                    crate::text::trf(crate::text::Key::MissionsWaveKills, &[&done, &need]),
                    Some(done >= need),
                ));
            }
        }
        if let Some(s) = self.zone_hold_s {
            out.push(line(
                crate::text::trf(crate::text::Key::MissionsExtractIn, &[&clock(s)]),
                None,
            ));
        }
        out.push(line(
            match self.time_left {
                Some(left) => crate::text::trf(
                    crate::text::Key::MissionsTimeOf2,
                    &[&clock(left), &clock(self.limit_s)],
                ),
                None => crate::text::tr(crate::text::Key::MissionsTimeNoLimit).into(),
            },
            None,
        ));
        out.push(line(
            crate::text::trf(
                crate::text::Key::MissionsEntriesExits,
                &[&self.entries, &self.exits],
            ),
            None,
        ));
        out.push(line(
            crate::text::trf(
                crate::text::Key::MissionsGuns,
                &[&list(
                    &self.weapons,
                    crate::text::tr(crate::text::Key::MissionsAny),
                )],
            ),
            None,
        ));
        out.push(line(
            crate::text::trf(
                crate::text::Key::MissionsGear,
                &[&list(
                    &self.equipment,
                    crate::text::tr(crate::text::Key::MissionsAny),
                )],
            ),
            None,
        ));
        // A wave mission's exit is its extraction point (a horde's finish);
        // a defend has none, and a zone is the extraction, so no line.
        if self.shows_exit() {
            if self.has_exits() {
                out.push(line(
                    if self.exit_open {
                        crate::text::tr(crate::text::Key::MissionsExitOpen).into()
                    } else {
                        crate::text::tr(crate::text::Key::MissionsExitShutUntilTheKills).into()
                    },
                    Some(self.exit_open),
                ));
            } else {
                out.push(line(
                    crate::text::tr(crate::text::Key::MissionsNoExitTheTrophiesEndIt).into(),
                    None,
                ));
            }
        }
        out
    }
}
