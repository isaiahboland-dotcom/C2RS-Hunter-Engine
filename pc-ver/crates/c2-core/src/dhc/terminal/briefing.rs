//! The terminal's mission briefing: opened by choosing a mission, closed by
//! Back to the list. The hunter can look at each of the mission's
//! dinosaurs, page through text that does not fit, and start the mission.
//! A mission with a price is unlocked from here once, for good
//! ([`Outcome::MissionUnlock`], after the warning unless the hunter hid
//! it); an open one ends with [`Outcome::Mission`], and the platform starts
//! the hunt with the mission's locked loadout
//! ([`Terminal::mission_loadout`]). A locked one can be read but not
//! started. Playing, replaying and failing cost nothing. What the screen
//! says is `dhc::briefing`.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

use super::missions::Row;
use super::{Action, Notice, Outcome, Screen, Terminal};
use crate::dhc::briefing::{self, Briefing, Extra, GunFacts};

/// The briefing's place: whose, the dinosaur looked at and the text page.
#[derive(Debug, Clone, Default)]
pub(super) struct Brief {
    /// Index into [`crate::dhc::missions::Missions::list`].
    index: usize,
    show: usize,
    page: usize,
    /// Pages the platform's layout needs ([`Terminal::set_brief_pages`]).
    pages: usize,
    /// The animals the hunt may bring that the mission does not list; none:
    /// the platform has not told them yet ([`Terminal::set_brief_extra`]).
    extra: Option<Vec<Extra>>,
}

impl Terminal {
    pub(super) fn open_briefing(&mut self, index: usize) {
        self.brief = Brief {
            index,
            ..Brief::default()
        };
        self.go(Screen::Briefing);
    }

    /// The row of the mission whose briefing is open.
    pub fn briefed(&self) -> Option<Row> {
        if self.screen != Screen::Briefing {
            return None;
        }
        self.mission_rows()
            .into_iter()
            .find(|r| r.index == self.brief.index)
    }

    /// What the open briefing says ([`Briefing::new`]).
    pub fn briefing(&self, half: bool, facts: &dyn Fn(usize) -> GunFacts) -> Option<Briefing> {
        let row = self.briefed()?;
        let extra = self.brief_extra();
        Briefing::new(self.missions()?, row.index, &self.cat, extra, half, facts)
    }

    fn brief_extra(&self) -> &[Extra] {
        self.brief.extra.as_deref().unwrap_or_default()
    }

    /// The mission whose briefing is open and does not know yet which other
    /// animals its hunt may bring: the platform answers with
    /// [`Terminal::set_brief_extra`], once per opening.
    pub fn brief_wants_extra(&self) -> Option<usize> {
        let open = self.screen == Screen::Briefing && self.brief.extra.is_none();
        open.then_some(self.brief.index)
    }

    /// The animals the open briefing's hunt may bring besides the ones its
    /// mission lists ([`crate::game::mission::strays`]).
    pub fn set_brief_extra(&mut self, extra: Vec<Extra>) {
        self.brief.extra = Some(extra);
    }

    /// The dinosaur looked at, a place in [`Briefing::shows`].
    pub fn brief_show(&self) -> usize {
        self.brief.show
    }

    /// The page of the text that does not fit at once.
    pub fn brief_page(&self) -> usize {
        self.brief.page
    }

    /// The platform's layout splits the longest text into `n` pages.
    pub fn set_brief_pages(&mut self, n: usize) {
        self.brief.pages = n;
        self.brief.page = self.brief.page.min(n.saturating_sub(1));
    }

    /// Left and Right look at the mission's other dinosaurs, `Focus(i)` at
    /// dinosaur `i`; Up and Down turn the text's pages.
    pub(super) fn act_briefing(&mut self, a: Action) {
        if self.unlock_ask.is_some() {
            return self.act_unlock_ask(a);
        }
        let shows = self
            .missions()
            .map_or(0, |m| {
                briefing::shows(m, self.brief.index, &self.cat, self.brief_extra()).len()
            })
            .max(1);
        let pages = self.brief.pages.max(1);
        let b = &mut self.brief;
        match a {
            Action::Left => b.show = (b.show + shows - 1) % shows,
            Action::Right => b.show = (b.show + 1) % shows,
            Action::Focus(i) if i < shows => b.show = i,
            Action::Up => b.page = (b.page + pages - 1) % pages,
            Action::Down => b.page = (b.page + 1) % pages,
            Action::Confirm | Action::Deploy => {
                if let Some(row) = self.briefed() {
                    self.start_mission(&row);
                }
            }
            Action::Back => self.go(Screen::Missions),
            _ => {}
        }
    }

    fn start_mission(&mut self, row: &Row) {
        if row.lock.is_some() {
            self.refuse(Notice::MissionLocked);
        } else if row.cost > 0 {
            self.ask_unlock(row);
        } else {
            self.outcome = Some(Outcome::Mission { index: row.index });
        }
    }
}
