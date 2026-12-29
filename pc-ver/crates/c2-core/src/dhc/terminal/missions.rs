//! The terminal's Missions screen: two tabs (easy and hard) of rows, each
//! a mission with its lock, price and the hunter's record. Offered only
//! when the platform gives the terminal the pack's missions
//! ([`Terminal::offer_missions`]). Choosing a row opens the mission's
//! briefing (`briefing.rs`), which starts it.

use alloc::vec::Vec;

use super::{Action, Screen, Terminal};
use crate::dhc::missions::{Lock, Missions, State};
use crate::game::mission_hud::kind_label;

/// What the platform draws for one row.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Index into [`Missions::list`].
    pub index: usize,
    /// The mission's kind label (`Horde`, `Defend`; none for the others).
    pub kind: Option<&'static str>,
    pub lock: Option<Lock>,
    /// Points still to pay to unlock it (0: free, or unlocked already).
    pub cost: i32,
    pub done: bool,
    /// Tried and failed (and not yet completed): the glowing row.
    pub failed: bool,
    /// The hunter's three records: fastest time (seconds, 0: none),
    /// highest score and largest animal size (0: none).
    pub best: u32,
    pub score: i32,
    pub size: f32,
}

impl Terminal {
    /// Offers the Missions entry, with the pack's `missions` and what the
    /// hunter has `done` on them.
    pub fn offer_missions(&mut self, missions: Missions, done: State) {
        self.missions = (!missions.is_empty()).then_some(missions);
        self.mission_state = done;
    }

    /// The hunter's records changed (a mission just ended).
    pub fn set_mission_state(&mut self, done: State) {
        self.mission_state = done;
    }

    pub fn missions(&self) -> Option<&Missions> {
        self.missions.as_ref()
    }

    /// The tab shown: false easy, true hard.
    pub fn mission_hard(&self) -> bool {
        self.mission_hard
    }

    /// The shown tab's rows, in order.
    pub fn mission_rows(&self) -> Vec<Row> {
        let Some(m) = &self.missions else {
            return Vec::new();
        };
        m.tier(self.mission_hard)
            .into_iter()
            .map(|index| {
                let rec = m
                    .list
                    .get(index)
                    .and_then(|e| self.mission_state.record(&e.mission.id));
                Row {
                    index,
                    kind: m.list.get(index).and_then(|e| kind_label(&e.mission.kind)),
                    lock: m.lock(index, &self.mission_state),
                    cost: m.to_pay(index, &self.cat, &self.mission_state),
                    done: rec.is_some_and(|r| r.done),
                    failed: rec.is_some_and(|r| r.failed && !r.done),
                    best: rec.map_or(0, |r| r.best),
                    score: rec.map_or(0, |r| r.score),
                    size: rec.map_or(0.0, |r| r.size),
                }
            })
            .collect()
    }

    /// The focused row of the shown tab.
    pub fn mission_row(&self) -> usize {
        self.mission_row
    }

    pub(super) fn open_missions(&mut self) {
        self.mission_hard = false;
        self.mission_row = 0;
        self.go(Screen::Missions);
    }

    pub(super) fn act_missions(&mut self, a: Action) {
        let rows = self.mission_rows();
        let n = rows.len();
        match a {
            Action::Up => self.mission_row = self.mission_row.saturating_sub(1),
            Action::Down => self.mission_row = (self.mission_row + 1).min(n.saturating_sub(1)),
            Action::Left | Action::Right => {
                let hard = a == Action::Right;
                if hard != self.mission_hard {
                    self.mission_hard = hard;
                    self.mission_row = 0;
                }
            }
            Action::Focus(i) if i < n => self.mission_row = i,
            Action::Pick(i) if i < n => {
                self.mission_row = i;
                self.open_briefing(rows[i].index);
            }
            Action::Confirm | Action::Deploy if n > 0 => {
                self.open_briefing(rows[self.mission_row.min(n - 1)].index);
            }
            Action::Back => self.go(Screen::Main),
            _ => {}
        }
    }
}
