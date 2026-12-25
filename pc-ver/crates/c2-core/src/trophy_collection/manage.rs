//! A console's Archive screen without its drawing: the Archive and the room
//! as two lists, moving, swapping and deleting between them, and the choice
//! for a trophy that waits for space. A console keeps one room.
//!
//! The screen feeds [`Manager::press`] and writes the [`Change`] it answers
//! with through `save_file::trophies::commit`, then says what came of it
//! ([`Manager::wrote`], [`Manager::refused`]).

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{Trophy, TrophyCollection, TrophyError, TrophySource, ROOM_SLOTS};
use crate::save_file::trophies::Refusal;
use crate::text::{tr, trf, Key};

/// The characters of a notice that fit the 3DS's bottom screen.
pub const SHORT_LINE: usize = 38;

/// The two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Archive,
    Room,
}

impl Tab {
    pub const ALL: [Tab; 2] = [Tab::Archive, Tab::Room];

    pub fn other(self) -> Tab {
        match self {
            Tab::Archive => Tab::Room,
            Tab::Room => Tab::Archive,
        }
    }
}

/// Where a listed trophy is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Archive(usize),
    Stand(usize),
}

impl Spot {
    fn tab(self) -> Tab {
        match self {
            Spot::Archive(_) => Tab::Archive,
            Spot::Stand(_) => Tab::Room,
        }
    }
}

/// An answer for a waiting trophy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    PutOnStand,
    ToArchive,
    MakeSpace,
    Replace,
    Discard,
    Later,
}

impl Choice {
    pub fn text(self) -> &'static str {
        tr(match self {
            Choice::PutOnStand => Key::TrophyArchiveWaitingPutOnStand,
            Choice::ToArchive => Key::TrophyArchiveMoveToArchive,
            Choice::MakeSpace => Key::TrophyArchiveWaitingMakeSpace,
            Choice::Replace => Key::TrophyArchiveWaitingReplace,
            Choice::Discard => Key::TrophyArchiveWaitingDiscard,
            Choice::Later => Key::TrophyArchiveWaitingLater,
        })
    }
}

/// A question before a trophy is deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Delete(Spot),
    /// Delete the trophy there for the waiting one.
    Replace(Spot),
    /// Delete the waiting one.
    Discard,
}

/// What the screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// The choice for the first waiting trophy ([`Manager::choices`]).
    Waiting {
        focus: usize,
    },
    /// One of the two lists.
    Browse,
    /// The other list, to pick what `from` trades places with.
    Swap {
        from: Spot,
    },
    /// Either list, to pick what the waiting trophy replaces.
    Replace,
    Ask {
        ask: Ask,
        yes: bool,
    },
}

/// What the player did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    PageUp,
    PageDown,
    Tab(Tab),
    /// D-pad left or right: the other list, or a question's other answer.
    Sideways,
    /// A tap on a row of the list, or of the choices, counted from the top.
    Row(usize),
    Move,
    Swap,
    Delete,
    /// The button under the focus.
    Act,
    /// A question's or a pick's own buttons.
    Yes,
    Back,
}

/// A change to the collection, for the console to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    ToStand { archive: usize },
    ToArchive { stand: usize },
    Swap { archive: usize, stand: usize },
    Delete(Spot),
    PlaceWaiting,
    ArchiveWaiting,
    ReplaceWaiting(Spot),
    DiscardWaiting,
}

/// What a [`Change`] did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Done {
    /// On this stand now.
    OnStand(usize),
    InArchive,
    /// Traded with this stand's trophy.
    Swapped(usize),
    Deleted(Trophy),
}

impl Change {
    /// Makes the change, in the active room.
    pub fn apply(self, col: &mut TrophyCollection) -> Result<Done, TrophyError> {
        let room = col.active_room_id;
        Ok(match self {
            Change::ToStand { archive } => {
                let stand = col
                    .active_room()
                    .and_then(super::TrophyRoom::first_empty_slot)
                    .ok_or(TrophyError::SlotOccupied {
                        room_id: room,
                        slot: ROOM_SLOTS - 1,
                    })?;
                col.move_archive_to_room(archive, room, stand)?;
                Done::OnStand(stand)
            }
            Change::ToArchive { stand } => {
                col.move_room_to_archive(room, stand)?;
                Done::InArchive
            }
            Change::Swap { archive, stand } => {
                col.swap_with(TrophySource::Archive { index: archive }, room, stand)?;
                Done::Swapped(stand)
            }
            Change::Delete(Spot::Archive(i)) => Done::Deleted(col.delete_from_archive(i)?),
            Change::Delete(Spot::Stand(i)) => Done::Deleted(col.delete_from_room(room, i)?),
            Change::PlaceWaiting => Done::OnStand(col.resolve_overflow_to_room(0, room)?),
            Change::ArchiveWaiting => {
                col.resolve_overflow_to_archive(0)?;
                Done::InArchive
            }
            Change::ReplaceWaiting(Spot::Archive(i)) => {
                Done::Deleted(col.resolve_overflow_swap_archive(0, i)?)
            }
            Change::ReplaceWaiting(Spot::Stand(i)) => {
                Done::Deleted(col.resolve_overflow_swap_room(0, room, i)?)
            }
            Change::DiscardWaiting => Done::Deleted(col.resolve_overflow_discard(0)?),
        })
    }
}

/// What the console does after a press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    Nothing,
    Redraw,
    Write(Change),
    /// The screen closes.
    Close,
}

/// A list's place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Place {
    selected: usize,
    scroll: usize,
}

/// The Archive screen's state.
#[derive(Debug, Clone)]
pub struct Manager {
    pub collection: TrophyCollection,
    pub page: Page,
    /// The list shown while browsing or replacing.
    pub tab: Tab,
    /// The line under the list.
    pub notice: Option<String>,
    /// The system's reason behind [`notice`](Self::notice), where the line
    /// has no room for it.
    pub reason: Option<String>,
    /// A hunt still waits to be written: nothing can be changed.
    view_only: bool,
    /// The player went to make space for a waiting trophy.
    making_space: bool,
    /// Rows a list shows.
    rows: usize,
    /// Notices fit [`SHORT_LINE`] (the 3DS).
    short: bool,
    places: [Place; 2],
}

/// `key`'s text with `value` in it, cut to `width` characters: the value is
/// shortened, never the sentence around it.
pub fn fit(key: Key, value: &str, width: usize) -> String {
    let long = trf(key, &[&value]).chars().count();
    let keep = value
        .chars()
        .count()
        .saturating_sub(long.saturating_sub(width));
    let value: String = value.chars().take(keep).collect();
    trf(key, &[&value.trim_end()])
}

impl Manager {
    /// `rows`: how many a list shows. `short`: notices fit the 3DS's line.
    pub fn new(collection: TrophyCollection, rows: usize, short: bool, view_only: bool) -> Self {
        let mut m = Manager {
            collection,
            page: Page::Browse,
            tab: Tab::Archive,
            notice: view_only.then(|| tr(Key::TrophyArchiveHuntNotSavedYet).to_string()),
            reason: None,
            view_only,
            making_space: false,
            rows: rows.max(1),
            short,
            places: [Place::default(); 2],
        };
        m.offer_waiting();
        m
    }

    /// Trophies that wait for the player's choice.
    pub fn waiting(&self) -> usize {
        self.collection.pending_overflow.len()
    }

    /// Rooms of a PC's file, which a console keeps but can't show.
    pub fn other_rooms(&self) -> usize {
        self.collection.rooms.len().saturating_sub(1)
    }

    /// The choice comes first while something waits.
    fn offer_waiting(&mut self) {
        self.making_space = false;
        self.page = if self.waiting() > 0 && !self.view_only {
            Page::Waiting { focus: 0 }
        } else {
            Page::Browse
        };
    }

    // ---- The lists ---------------------------------------------------------

    /// The list the page shows (`None`: it shows none).
    pub fn list(&self) -> Option<Tab> {
        match self.page {
            Page::Browse | Page::Replace => Some(self.tab),
            Page::Swap { from } => Some(from.tab().other()),
            Page::Waiting { .. } | Page::Ask { .. } => None,
        }
    }

    fn stands(&self) -> impl Iterator<Item = usize> + '_ {
        let stands = self.collection.active_room().map(|r| r.trophies.iter());
        let stands = stands.into_iter().flatten().enumerate();
        stands.filter_map(|(i, t)| t.is_some().then_some(i))
    }

    pub fn len(&self, tab: Tab) -> usize {
        match tab {
            Tab::Archive => self.collection.archive.len(),
            Tab::Room => self.stands().count(),
        }
    }

    pub fn is_empty(&self, tab: Tab) -> bool {
        self.len(tab) == 0
    }

    /// How many trophies the list can hold.
    pub fn cap(&self, tab: Tab) -> usize {
        match tab {
            Tab::Archive => self.collection.archive.cap(),
            Tab::Room => ROOM_SLOTS,
        }
    }

    pub fn is_full(&self, tab: Tab) -> bool {
        match tab {
            Tab::Archive => self.collection.archive.is_full(),
            Tab::Room => self
                .collection
                .active_room()
                .is_none_or(super::TrophyRoom::is_full),
        }
    }

    /// The tab's words: `Archive 12/50`.
    pub fn tab_text(&self, tab: Tab) -> String {
        let key = match tab {
            Tab::Archive => Key::TrophyArchiveTabArchiveShort,
            Tab::Room => Key::TrophyArchiveTabRoomShort,
        };
        trf(key, &[&self.len(tab), &self.cap(tab)])
    }

    fn spot(&self, tab: Tab, index: usize) -> Option<Spot> {
        match tab {
            Tab::Archive => (index < self.len(tab)).then_some(Spot::Archive(index)),
            Tab::Room => self.stands().nth(index).map(Spot::Stand),
        }
    }

    pub fn trophy(&self, spot: Spot) -> Option<&Trophy> {
        match spot {
            Spot::Archive(i) => self.collection.archive.trophies.get(i),
            Spot::Stand(i) => self.collection.active_room()?.trophies.get(i)?.as_ref(),
        }
    }

    /// The rows on the screen: each trophy's place, and whether it is the
    /// selected one.
    pub fn shown(&self) -> Vec<(Spot, bool)> {
        let Some(tab) = self.list() else {
            return Vec::new();
        };
        let place = self.places[tab as usize];
        (place.scroll..place.scroll + self.rows)
            .filter_map(|i| Some((self.spot(tab, i)?, i == place.selected)))
            .collect()
    }

    /// Whether the list has more than the screen shows.
    pub fn scrolls(&self) -> bool {
        self.list().is_some_and(|tab| self.len(tab) > self.rows)
    }

    /// The selected row of the list shown.
    fn picked(&self) -> Option<Spot> {
        let tab = self.list()?;
        self.spot(tab, self.places[tab as usize].selected)
    }

    /// The first waiting trophy.
    fn first_waiting(&self) -> Option<&Trophy> {
        self.collection.pending_overflow.first().map(|p| &p.trophy)
    }

    /// The trophy whose picture and details show.
    pub fn highlighted(&self) -> Option<&Trophy> {
        match self.page {
            Page::Waiting { .. }
            | Page::Ask {
                ask: Ask::Discard, ..
            } => self.first_waiting(),
            Page::Ask {
                ask: Ask::Delete(spot) | Ask::Replace(spot),
                ..
            } => self.trophy(spot),
            _ => self.trophy(self.picked()?),
        }
    }

    /// The trophy the highlighted one would make way for.
    pub fn compared(&self) -> Option<&Trophy> {
        match self.page {
            Page::Swap { from } => self.trophy(from),
            Page::Replace
            | Page::Ask {
                ask: Ask::Replace(_),
                ..
            } => self.first_waiting(),
            _ => None,
        }
    }

    // ---- What can be done --------------------------------------------------

    pub fn can_move(&self) -> bool {
        !self.view_only && !self.is_empty(self.tab) && !self.is_full(self.tab.other())
    }

    pub fn can_swap(&self) -> bool {
        !self.view_only && Tab::ALL.iter().all(|&tab| !self.is_empty(tab))
    }

    pub fn can_delete(&self) -> bool {
        !self.view_only && !self.is_empty(self.tab)
    }

    /// The answers for the waiting trophy.
    pub fn choices(&self) -> Vec<Choice> {
        let mut choices = Vec::new();
        if !self.is_full(Tab::Room) {
            choices.push(Choice::PutOnStand);
        }
        if !self.is_full(Tab::Archive) {
            choices.push(Choice::ToArchive);
        }
        choices.extend([
            Choice::MakeSpace,
            Choice::Replace,
            Choice::Discard,
            Choice::Later,
        ]);
        choices
    }

    // ---- Input -------------------------------------------------------------

    pub fn press(&mut self, press: Press) -> Pressed {
        let before = (self.page, self.tab, self.places, self.notice.clone());
        let answer = match self.page {
            Page::Waiting { focus } => self.press_waiting(press, focus),
            Page::Ask { ask, yes } => self.press_ask(press, ask, yes),
            Page::Browse => self.press_browse(press),
            Page::Swap { from } => self.press_swap(press, from),
            Page::Replace => self.press_replace(press),
        };
        if answer == Pressed::Nothing
            && before != (self.page, self.tab, self.places, self.notice.clone())
        {
            return Pressed::Redraw;
        }
        answer
    }

    fn say(&mut self, notice: Option<String>) {
        self.notice = notice;
        self.reason = None;
    }

    /// Moves in the list shown; whether `press` was for it.
    fn scroll(&mut self, press: Press) -> bool {
        let Some(tab) = self.list() else {
            return false;
        };
        let len = self.len(tab);
        let place = &mut self.places[tab as usize];
        let old = place.selected;
        match press {
            Press::Up => place.selected = old.saturating_sub(1),
            Press::Down => place.selected = old + 1,
            Press::PageUp => {
                place.scroll = place.scroll.saturating_sub(self.rows);
                place.selected = old.saturating_sub(self.rows);
            }
            Press::PageDown => {
                if place.scroll + self.rows < len {
                    place.scroll += self.rows;
                }
                place.selected = old + self.rows;
            }
            Press::Row(row) if row < self.rows && place.scroll + row < len => {
                place.selected = place.scroll + row;
            }
            Press::Row(_) => return true,
            _ => return false,
        }
        self.keep_in_view(tab);
        if self.places[tab as usize].selected != old {
            self.say(None);
        }
        true
    }

    fn keep_in_view(&mut self, tab: Tab) {
        let len = self.len(tab);
        let place = &mut self.places[tab as usize];
        place.selected = place.selected.min(len.saturating_sub(1));
        place.scroll = place
            .scroll
            .min(len.saturating_sub(self.rows))
            .min(place.selected)
            .max((place.selected + 1).saturating_sub(self.rows));
    }

    fn switch(&mut self, tab: Tab) {
        if tab != self.tab {
            self.tab = tab;
            self.say(None);
        }
    }

    fn press_browse(&mut self, press: Press) -> Pressed {
        if self.scroll(press) {
            return Pressed::Nothing;
        }
        match press {
            Press::Tab(tab) => self.switch(tab),
            Press::Sideways => self.switch(self.tab.other()),
            Press::Back if self.making_space => self.offer_waiting(),
            Press::Back => return Pressed::Close,
            _ if self.view_only => self.say(Some(tr(Key::TrophyArchiveHuntNotSavedYet).into())),
            Press::Move => match self.picked() {
                Some(_) if self.is_full(self.tab.other()) => self.say_full(self.tab.other()),
                Some(Spot::Archive(archive)) => {
                    return Pressed::Write(Change::ToStand { archive });
                }
                Some(Spot::Stand(stand)) => return Pressed::Write(Change::ToArchive { stand }),
                None => self.say_empty(self.tab),
            },
            Press::Swap | Press::Act => match self.picked() {
                Some(_) if self.is_empty(self.tab.other()) => self.say_empty(self.tab.other()),
                Some(from) => {
                    self.say(None);
                    self.page = Page::Swap { from };
                }
                None => self.say_empty(self.tab),
            },
            Press::Delete => match self.picked() {
                Some(spot) if self.locked(spot) => {}
                Some(spot) => self.ask(Ask::Delete(spot)),
                None => self.say_empty(self.tab),
            },
            _ => {}
        }
        Pressed::Nothing
    }

    fn ask(&mut self, ask: Ask) {
        self.say(None);
        self.page = Page::Ask { ask, yes: false };
    }

    /// Whether the trophy there is locked, and says so.
    fn locked(&mut self, spot: Spot) -> bool {
        let locked = self.trophy(spot).is_some_and(Trophy::locked);
        if locked {
            self.say(Some(tr(Key::TrophyArchiveLocked).into()));
        }
        locked
    }

    fn say_empty(&mut self, tab: Tab) {
        self.say(Some(
            tr(match tab {
                Tab::Archive => Key::TrophyArchiveEmpty,
                Tab::Room => Key::TrophyArchiveRoomEmpty,
            })
            .into(),
        ));
    }

    fn say_full(&mut self, tab: Tab) {
        let counts: [&dyn core::fmt::Display; 2] = [&self.len(tab), &self.cap(tab)];
        let line = match tab {
            Tab::Room => tr(Key::TrophyArchiveRoomFull).into(),
            Tab::Archive if self.short => trf(Key::TrophyArchiveArchiveFullShort, &counts),
            Tab::Archive => trf(Key::TrophyArchiveArchiveFull, &counts),
        };
        self.say(Some(line));
    }

    fn press_swap(&mut self, press: Press, from: Spot) -> Pressed {
        if self.scroll(press) {
            return Pressed::Nothing;
        }
        match press {
            Press::Back => {
                self.say(None);
                self.page = Page::Browse;
            }
            Press::Act | Press::Yes => match (from, self.picked()) {
                (Spot::Archive(archive), Some(Spot::Stand(stand)))
                | (Spot::Stand(stand), Some(Spot::Archive(archive))) => {
                    return Pressed::Write(Change::Swap { archive, stand });
                }
                _ => {}
            },
            _ => {}
        }
        Pressed::Nothing
    }

    fn press_replace(&mut self, press: Press) -> Pressed {
        if self.scroll(press) {
            return Pressed::Nothing;
        }
        match press {
            Press::Tab(tab) => self.switch(tab),
            Press::Sideways => self.switch(self.tab.other()),
            Press::Back => {
                self.say(None);
                self.offer_waiting();
            }
            Press::Act | Press::Yes => match self.picked() {
                Some(spot) if self.locked(spot) => {}
                Some(spot) => self.ask(Ask::Replace(spot)),
                None => self.say_empty(self.tab),
            },
            _ => {}
        }
        Pressed::Nothing
    }

    fn press_ask(&mut self, press: Press, ask: Ask, yes: bool) -> Pressed {
        match press {
            Press::Sideways => self.page = Page::Ask { ask, yes: !yes },
            Press::Yes => {
                return Pressed::Write(match ask {
                    Ask::Delete(spot) => Change::Delete(spot),
                    Ask::Replace(spot) => Change::ReplaceWaiting(spot),
                    Ask::Discard => Change::DiscardWaiting,
                });
            }
            Press::Act if yes => return self.press_ask(Press::Yes, ask, yes),
            Press::Act | Press::Back => {
                self.page = match ask {
                    Ask::Delete(_) => Page::Browse,
                    Ask::Replace(_) => Page::Replace,
                    Ask::Discard => Page::Waiting { focus: 0 },
                }
            }
            _ => {}
        }
        Pressed::Nothing
    }

    fn press_waiting(&mut self, press: Press, focus: usize) -> Pressed {
        let choices = self.choices();
        let choice = match press {
            Press::Up | Press::Down => {
                let step = if press == Press::Up {
                    choices.len() - 1
                } else {
                    1
                };
                let focus = (focus + step) % choices.len();
                self.page = Page::Waiting { focus };
                return Pressed::Nothing;
            }
            Press::Row(row) => choices.get(row).copied(),
            Press::Act => choices.get(focus).copied(),
            Press::Back => Some(Choice::Later),
            _ => None,
        };
        let Some(choice) = choice else {
            return Pressed::Nothing;
        };
        self.say(None);
        match choice {
            Choice::PutOnStand => return Pressed::Write(Change::PlaceWaiting),
            Choice::ToArchive => return Pressed::Write(Change::ArchiveWaiting),
            Choice::MakeSpace => {
                self.making_space = true;
                self.page = Page::Browse;
            }
            Choice::Replace => self.page = Page::Replace,
            Choice::Discard => self.ask(Ask::Discard),
            Choice::Later => return Pressed::Close,
        }
        Pressed::Nothing
    }

    // ---- What came of a change ---------------------------------------------

    /// A change is written, and the collection is `now`. `name`: a trophy's
    /// animal.
    pub fn wrote(
        &mut self,
        now: TrophyCollection,
        done: Done,
        name: impl FnOnce(&Trophy) -> String,
    ) {
        self.collection = now;
        for tab in Tab::ALL {
            self.keep_in_view(tab);
        }
        let line = match done {
            Done::OnStand(stand) => trf(Key::TrophyArchiveMovedToStand, &[&(stand + 1)]),
            Done::InArchive => trf(
                Key::TrophyArchiveMovedToArchive,
                &[&self.len(Tab::Archive), &self.cap(Tab::Archive)],
            ),
            Done::Swapped(stand) => trf(Key::TrophyArchiveSwappedWithStand, &[&(stand + 1)]),
            Done::Deleted(trophy) => {
                let width = if self.short { SHORT_LINE } else { usize::MAX };
                fit(Key::TrophyArchiveDeleted, &name(&trophy), width)
            }
        };
        self.say(Some(line));
        let space = Tab::ALL.iter().any(|&tab| !self.is_full(tab));
        if !self.making_space || space {
            self.offer_waiting();
        } else {
            self.page = Page::Browse;
        }
    }

    /// A change is not written, and nothing changed.
    pub fn refused(&mut self, why: &Refusal) {
        self.page = match self.page {
            Page::Waiting { .. } | Page::Replace => self.page,
            Page::Ask {
                ask: Ask::Replace(_) | Ask::Discard,
                ..
            } => Page::Waiting { focus: 0 },
            _ => Page::Browse,
        };
        match why {
            Refusal::Write(reason) | Refusal::Closed(reason) if self.short => {
                self.say(Some(tr(Key::TrophyArchiveNotSavedRevertedShort).into()));
                self.reason = Some(reason.clone());
            }
            _ => self.say(Some(why.to_string())),
        }
    }
}

#[cfg(test)]
mod tests;
