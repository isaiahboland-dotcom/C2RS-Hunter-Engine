//! Dual-screen Trophy Room choice and Archive UI for Wii U (`#![no_std]` + `alloc`).
//!
//! Activated only when `Menu::multi_trophy_room` is enabled. Multi-trophy room
//! creation is gated off on Wii U (`TrophyPlatform::WiiU`, cap 100): players
//! choose between entering the single Trophy Room or opening the Archive.
//!
//! What the screen does is shared (`c2_core::trophy_collection::manage`); here
//! are its places on the GamePad and the buttons. The writing is
//! `menu_profile` (`write_archive`), the drawing `archive_draw`.

use alloc::{boxed::Box, string::String, vec::Vec};

use c2_core::area::TimeOfDay;
use c2_core::dino::DinoInfo;
use c2_core::text::{tr, trf, Key};
use c2_core::trophy_collection::manage::{Change, Manager, Page as List, Press, Pressed, Tab};
use c2_core::trophy_collection::{Trophy, TrophyCollection, TrophyPlatform};
use c2_formats::bits::Bits;

use super::{button, Id, Menu, Page, PAD_ROW, STRIP};
use crate::install::Pick;
use crate::ui::{rect, Rect};

/// GamePad archive list layout (logical 1280x720).
pub(super) const LIST: Rect = rect(40.0, 96.0, 1200.0, 480.0);
pub(super) const ROWS: usize = 10;

/// Bottom action row on GamePad.
pub(super) const BTN_BACK: Rect = rect(32.0, 648.0, 180.0, 60.0);
pub(super) const BTN_MOVE: Rect = rect(232.0, 648.0, 380.0, 60.0);
pub(super) const BTN_SWAP: Rect = rect(632.0, 648.0, 260.0, 60.0);
pub(super) const BTN_DELETE: Rect = rect(912.0, 648.0, 220.0, 60.0);

const _: () = assert!(ROWS as f32 * PAD_ROW <= LIST.h);

/// The two lists' tabs, over the list.
pub(super) fn tab_rect(tab: Tab) -> Rect {
    let x = match tab {
        Tab::Archive => 40.0,
        Tab::Room => 440.0,
    };
    rect(x, 24.0, 380.0, 56.0)
}

pub(super) fn row_rect(row: usize) -> Rect {
    rect(
        LIST.x,
        LIST.y + row as f32 * PAD_ROW,
        LIST.w - STRIP,
        PAD_ROW - 6.0,
    )
}

/// The scroll strip's upper and lower half.
pub(super) fn strip_rect(lower: bool) -> Rect {
    let h = LIST.h * 0.5;
    let y = if lower { LIST.y + h } else { LIST.y };
    rect(LIST.x + LIST.w - STRIP, y, STRIP, h)
}

/// The answers for a waiting trophy: up to six.
pub(super) fn answer_rect(i: usize) -> Rect {
    rect(340.0, 160.0 + i as f32 * 72.0, 600.0, 60.0)
}

/// Yes and No: under a question, or in the action row for a pick.
pub(super) fn yes_no(list: List) -> (Rect, Rect) {
    let y = match list {
        List::Ask { .. } => 520.0,
        _ => 646.0,
    };
    (rect(340.0, y, 260.0, 64.0), rect(680.0, y, 260.0, 64.0))
}

/// Per-species metadata indexed by `_RES.TXT` character `ctype`.
#[derive(Debug, Clone, Default)]
pub(super) struct SpeciesMeta {
    pub name: String,
    pub mass: f32,
    pub length: f32,
    /// Index into `Menu::pics` if the species has a menu picture.
    pub pic_slot: Option<usize>,
}

pub(super) struct ArchiveView {
    pub manager: Manager,
    pub species: Vec<SpeciesMeta>,
    /// Where Back goes.
    from: Page,
    /// Asked for, and written as soon as the card is at hand.
    pub change: Option<Change>,
}

impl ArchiveView {
    pub(super) fn species_of(&self, ctype: i32) -> Option<&SpeciesMeta> {
        usize::try_from(ctype)
            .ok()
            .and_then(|idx| self.species.get(idx))
    }

    pub(super) fn trophy_name(&self, t: &Trophy) -> String {
        name_of(&self.species, t)
    }
}

pub(super) fn name_of(species: &[SpeciesMeta], t: &Trophy) -> String {
    usize::try_from(t.ctype)
        .ok()
        .and_then(|i| species.get(i))
        .map(|s| s.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| trf(Key::TrophyArchiveSpeciesNumber, &[&t.ctype]))
}

impl Menu {
    /// The collection as the save and its file have it (`None`: it can't be
    /// read).
    fn collection_now(&mut self) -> Option<TrophyCollection> {
        if self.collected.closed.is_some() {
            return None;
        }
        self.sync_active_room_from_save();
        if self.collection.is_none() {
            self.collection = Some(TrophyCollection::migrate_from_legacy(
                &self.room,
                TrophyPlatform::WiiU,
            ));
        }
        self.collection.clone()
    }

    fn build_archive_species(&self) -> Vec<SpeciesMeta> {
        let Some(install) = self.install.as_ref() else {
            return Vec::new();
        };
        let first = install.areas.first().map_or("AREA1", |a| a.file.as_str());
        let neutral = install.rules.hunt(first, TimeOfDay::Day, Bits::ALL);
        neutral
            .res
            .characters
            .iter()
            .enumerate()
            .map(|(char_idx, def)| {
                let info = DinoInfo::from_def(def);
                let pic_slot = neutral.roles.get(char_idx).and_then(|role| {
                    let crate::install::Role::Slot(k) = role else {
                        return None;
                    };
                    let animal_pos = install
                        .animals
                        .iter()
                        .position(|a| matches!(a.pick, Pick::Slot(s) if s == *k))?;
                    let slot = self.bases.pic_dino + animal_pos;
                    self.pic(slot).map(|_| slot)
                });
                SpeciesMeta {
                    name: info.name,
                    mass: info.mass,
                    length: info.length,
                    pic_slot,
                }
            })
            .collect()
    }

    pub(super) fn open_trophy_choice(&mut self) {
        self.collection_now();
        self.archive = None;
        self.page = Page::TrophyChoice;
        self.focus = Id::EnterTrophyRoom;
        self.full = true;
    }

    /// Opens the Archive, or first the choice for a trophy that waits. Back
    /// returns to this page.
    pub(super) fn open_archive(&mut self) {
        let Some(collection) = self.collection_now() else {
            return;
        };
        self.archive = Some(Box::new(ArchiveView {
            manager: Manager::new(collection, ROWS, false, false),
            species: self.build_archive_species(),
            from: self.page,
            change: None,
        }));
        self.page = Page::Archive;
        self.focus = Id::OpenArchive;
        self.full = true;
    }

    fn close_archive(&mut self) {
        let from = self.archive.take().map(|view| view.from);
        match from {
            Some(from @ (Page::Title | Page::Area | Page::Animals | Page::Gear)) => self.go(from),
            Some(Page::Missions) => {
                self.page = Page::Missions;
                self.focus = Id::Back;
            }
            _ => {
                self.page = Page::TrophyChoice;
                self.focus = Id::OpenArchive;
            }
        }
        self.full = true;
    }

    /// Trophies that wait for the player's choice.
    pub(super) fn waiting_trophies(&self) -> usize {
        let waiting = self.collection.as_ref().map(|c| c.pending_overflow.len());
        waiting.unwrap_or(0)
    }

    /// The title is open again: trophies a hunt left waiting come first.
    pub(super) fn offer_waiting(&mut self) {
        if self.multi_trophy_room && self.waiting_trophies() > 0 {
            self.open_archive();
        }
    }

    /// Before a hunt: whether it can start. Waiting trophies are settled
    /// first, and a collection that can't be read is said once.
    pub(super) fn trophies_ready(&mut self) -> bool {
        if !self.multi_trophy_room || self.survival() || self.choice.observer != 0 {
            return true;
        }
        if self.collected.closed.is_some() {
            if core::mem::replace(&mut self.collected.told, true) {
                return true;
            }
            self.missions = None;
            self.open_trophy_choice();
            return false;
        }
        if self.waiting_trophies() == 0 {
            return true;
        }
        self.open_archive();
        if let Some(view) = self.archive.as_mut() {
            view.manager.notice = Some(tr(Key::TrophyArchiveWaitingBeforeHunt).into());
        }
        false
    }

    // ---- Input -------------------------------------------------------------

    pub(super) fn archive_input(&mut self, buttons: u32) -> bool {
        use button::*;
        let press = [
            (B, Press::Back),
            (A, Press::Act),
            (UP, Press::Up),
            (DOWN, Press::Down),
            (LEFT | RIGHT, Press::Sideways),
            (L, Press::PageUp),
            (R, Press::PageDown),
            (X, Press::Move),
            (Y, Press::Swap),
            (PLUS, Press::Delete),
        ]
        .into_iter()
        .find_map(|(bit, press)| (buttons & bit != 0).then_some(press));
        press.is_some_and(|press| self.archive_press(press))
    }

    pub(super) fn archive_touch(&mut self, x: f32, y: f32) -> bool {
        let Some(view) = self.archive.as_deref() else {
            return false;
        };
        touched(&view.manager, x, y).is_some_and(|press| self.archive_press(press))
    }

    /// Whether the press changed anything on the screen.
    fn archive_press(&mut self, press: Press) -> bool {
        let Some(view) = self.archive.as_mut() else {
            return false;
        };
        match view.manager.press(press) {
            Pressed::Nothing => return false,
            Pressed::Redraw => {}
            Pressed::Write(change) => view.change = Some(change),
            Pressed::Close => self.close_archive(),
        }
        self.full = true;
        true
    }
}

/// What a touch presses.
fn touched(m: &Manager, x: f32, y: f32) -> Option<Press> {
    let on = |r: Rect| r.contains(x, y);
    if matches!(m.page, List::Waiting { .. }) {
        let hit = (0..m.choices().len()).find(|&i| on(answer_rect(i)));
        return hit.map(Press::Row);
    }
    if m.list().is_some() {
        if let Some(row) = (0..ROWS).find(|&row| on(row_rect(row))) {
            return Some(Press::Row(row));
        }
        if m.scrolls() {
            for (lower, press) in [(false, Press::PageUp), (true, Press::PageDown)] {
                if on(strip_rect(lower)) {
                    return Some(press);
                }
            }
        }
    }
    if matches!(m.page, List::Browse | List::Replace) {
        if let Some(tab) = Tab::ALL.into_iter().find(|&tab| on(tab_rect(tab))) {
            return Some(Press::Tab(tab));
        }
    }
    let (yes, no) = yes_no(m.page);
    let buttons: &[(Rect, Press)] = if m.page == List::Browse {
        &[
            (BTN_BACK, Press::Back),
            (BTN_MOVE, Press::Move),
            (BTN_SWAP, Press::Swap),
            (BTN_DELETE, Press::Delete),
        ]
    } else {
        &[(yes, Press::Yes), (no, Press::Back)]
    };
    let hit = buttons.iter().find(|(r, _)| on(*r));
    hit.map(|&(_, press)| press)
}
