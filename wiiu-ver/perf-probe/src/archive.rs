//! Dual-screen Trophy Room choice and Archive UI for Wii U (`#![no_std]` + `alloc`).
//!
//! Activated only when `Menu::multi_trophy_room` is enabled. Multi-trophy room
//! creation is gated off on Wii U (`TrophyPlatform::WiiU`, cap 100): players
//! choose between entering the single Trophy Room or opening the Archive.
//!
//! - GamePad (`Surface::GamePad`): scrollable list (Name + Score) and action
//!   buttons ("Move to Trophy Room", "Swap With", "Delete"). When the Trophy
//!   Room is full, "Move to Trophy Room" is greyed out/disabled while
//!   "Swap With" stays enabled.
//! - TV (`Surface::Tv`): menu picture and full stats of the highlighted trophy.

use alloc::{
    boxed::Box,
    format,
    string::{String, ToString},
    vec::Vec,
};

use c2_core::area::TimeOfDay;
use c2_core::dino::DinoInfo;
use c2_core::text::{tr, trf, Key};
use c2_core::trophy_collection::{
    Trophy, TrophyCollection, TrophyError, TrophyPlatform, TrophySource, ARCHIVE_CAP_WIIU,
    ROOM_SLOTS,
};
use c2_formats::bits::Bits;

use super::{button, Id, Menu, Page, Surface, BACK, PAD_ROW, STRIP};
use crate::install::Pick;
use crate::ui::{measure, rect, Canvas, Rect, Rgba, WIDTH};

/// GamePad archive list layout (logical 1280x720).
const LIST: Rect = rect(40.0, 96.0, 1200.0, 480.0);
const ROWS: usize = 10;
const NOTICE_Y: f32 = 602.0;

/// Bottom action row on GamePad (logical 1280x720).
const BTN_BACK: Rect = rect(32.0, 648.0, 180.0, 60.0);
const BTN_MOVE: Rect = rect(232.0, 648.0, 380.0, 60.0);
const BTN_SWAP: Rect = rect(632.0, 648.0, 260.0, 60.0);
const BTN_DELETE: Rect = rect(912.0, 648.0, 220.0, 60.0);

/// Modal buttons for SwapPick / ConfirmDelete (GamePad).
const MODAL_YES: Rect = rect(340.0, 520.0, 260.0, 64.0);
const MODAL_NO: Rect = rect(680.0, 520.0, 260.0, 64.0);

/// TV viewer panels (logical 1280x720).
const TV_PIC: Rect = rect(48.0, 108.0, 480.0, 320.0);
const TV_STATS: Rect = rect(560.0, 108.0, 672.0, 540.0);

const DISABLED_BG: Rgba = [42, 42, 46, 255];
const DISABLED_FG: Rgba = [120, 120, 128, 255];
const WARN_RED: Rgba = [150, 52, 44, 255];
const AMBER: Rgba = [240, 190, 80, 255];

const _: () = assert!(ROWS as f32 * PAD_ROW <= LIST.h);

/// Per-species metadata indexed by `_RES.TXT` character `ctype`.
#[derive(Debug, Clone, Default)]
pub(super) struct SpeciesMeta {
    pub name: String,
    pub mass: f32,
    pub length: f32,
    /// Index into `Menu::pics` if the species has a menu picture.
    pub pic_slot: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Mode {
    Browse,
    SwapPick {
        room_slots: Vec<usize>,
        focus: usize,
        scroll: usize,
    },
    ConfirmDelete {
        focus_yes: bool,
    },
}

pub(super) struct ArchiveView {
    pub selected: usize,
    pub scroll: usize,
    pub mode: Mode,
    pub notice: Option<String>,
    pub species: Vec<SpeciesMeta>,
}

impl ArchiveView {
    pub(super) fn new(species: Vec<SpeciesMeta>) -> Self {
        Self {
            selected: 0,
            scroll: 0,
            mode: Mode::Browse,
            notice: None,
            species,
        }
    }

    pub(super) fn clamp(&mut self, len: usize) {
        if len == 0 {
            self.selected = 0;
            self.scroll = 0;
            return;
        }
        if self.selected >= len {
            self.selected = len - 1;
        }
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + ROWS {
            self.scroll = self.selected + 1 - ROWS;
        }
    }

    fn species_of(&self, ctype: i32) -> Option<&SpeciesMeta> {
        usize::try_from(ctype)
            .ok()
            .and_then(|idx| self.species.get(idx))
    }

    fn trophy_name(&self, t: &Trophy) -> String {
        self.species_of(t.ctype)
            .map(|s| s.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| trf(Key::TrophyArchiveSpeciesNumber, &[&t.ctype]))
    }
}

/// Pure helpers shared by the UI and unit tests.
pub(super) fn can_move_to_room(col: &TrophyCollection) -> bool {
    !col.archive.is_empty() && col.active_room().is_some_and(|r| !r.is_full())
}

pub(super) fn can_swap_with(col: &TrophyCollection) -> bool {
    !col.archive.is_empty() && col.active_room().is_some_and(|r| !r.is_empty())
}

pub(super) fn can_delete(col: &TrophyCollection) -> bool {
    !col.archive.is_empty()
}

pub(super) fn archive_button_label(col: &TrophyCollection) -> String {
    trf(
        Key::TrophyArchiveLabel,
        &[&col.archive.len(), &ARCHIVE_CAP_WIIU],
    )
}

fn occupied_room_slots(col: &TrophyCollection) -> Vec<usize> {
    col.active_room()
        .map(|r| {
            r.trophies
                .iter()
                .enumerate()
                .filter_map(|(i, s)| s.is_some().then_some(i))
                .collect()
        })
        .unwrap_or_default()
}

fn move_selected_to_room(col: &mut TrophyCollection, index: usize) -> Result<usize, String> {
    if col.archive.is_empty() {
        return Err(String::from(tr(Key::TrophyArchiveEmpty)));
    }
    let active_id = col.active_room_id;
    let slot = col
        .active_room()
        .and_then(|r| r.first_empty_slot())
        .ok_or_else(|| String::from(tr(Key::TrophyArchiveRoomFull)))?;
    let idx = index.min(col.archive.len() - 1);
    col.move_archive_to_room(idx, active_id, slot)
        .map_err(|e| e.to_string())?;
    Ok(slot)
}

fn swap_selected_with_slot(
    col: &mut TrophyCollection,
    index: usize,
    slot: usize,
) -> Result<(), String> {
    if col.archive.is_empty() {
        return Err(String::from(tr(Key::TrophyArchiveEmpty)));
    }
    let idx = index.min(col.archive.len() - 1);
    let active_id = col.active_room_id;
    col.swap_with(TrophySource::Archive { index: idx }, active_id, slot)
        .map_err(|e| e.to_string())
}

fn delete_selected(col: &mut TrophyCollection, index: usize) -> Result<Trophy, String> {
    if col.archive.is_empty() {
        return Err(String::from(tr(Key::TrophyArchiveEmpty)));
    }
    let idx = index.min(col.archive.len() - 1);
    match col.delete_from_archive(idx) {
        Ok(removed) => Ok(removed),
        Err(TrophyError::TrophyLocked) => Err(String::from(tr(Key::TrophyArchiveLocked))),
        Err(e) => Err(e.to_string()),
    }
}

fn row_rect(row: usize) -> Rect {
    rect(
        LIST.x,
        LIST.y + row as f32 * PAD_ROW,
        LIST.w - STRIP,
        PAD_ROW - 6.0,
    )
}

impl Menu {
    fn ensure_collection(&mut self) {
        if self.collection.is_none() {
            self.collection = Some(TrophyCollection::migrate_from_legacy(
                &self.room,
                TrophyPlatform::WiiU,
            ));
        } else {
            self.sync_active_room_from_save();
        }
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
        self.ensure_collection();
        self.page = Page::TrophyChoice;
        self.focus = Id::EnterTrophyRoom;
        self.full = true;
    }

    pub(super) fn open_archive(&mut self) {
        self.ensure_collection();
        let species = self.build_archive_species();
        self.archive = Some(Box::new(ArchiveView::new(species)));
        self.page = Page::Archive;
        self.focus = Id::OpenArchive;
        self.full = true;
    }

    pub(super) fn close_archive(&mut self) {
        self.archive = None;
        self.page = Page::TrophyChoice;
        self.focus = Id::OpenArchive;
        self.full = true;
    }

    fn archive_label(&self) -> String {
        self.collection.as_ref().map_or_else(
            || trf(Key::TrophyArchiveLabel, &[&0, &ARCHIVE_CAP_WIIU]),
            archive_button_label,
        )
    }

    fn room_occupied(&self) -> usize {
        self.collection
            .as_ref()
            .and_then(|c| c.active_room())
            .map_or_else(|| self.trophies(), |r| r.occupied_count())
    }

    // ---- Input -------------------------------------------------------------

    pub(super) fn archive_input(&mut self, buttons: u32) -> bool {
        use button::*;
        self.ensure_collection();
        let Some(col) = self.collection.as_mut() else {
            return false;
        };
        let Some(view) = self.archive.as_mut() else {
            return false;
        };
        let mut dirty = false;
        let mut close = false;
        let mut changed = false;

        match view.mode.clone() {
            Mode::Browse => {
                let len = col.archive.len();
                if buttons & B != 0 {
                    close = true;
                    changed = true;
                } else {
                    if buttons & UP != 0 && view.selected > 0 {
                        view.selected -= 1;
                        view.clamp(len);
                        view.notice = None;
                        changed = true;
                    }
                    if buttons & DOWN != 0 && view.selected + 1 < len {
                        view.selected += 1;
                        view.clamp(len);
                        view.notice = None;
                        changed = true;
                    }
                    if buttons & L != 0 && view.scroll > 0 {
                        view.scroll = view.scroll.saturating_sub(ROWS);
                        view.selected = view.scroll;
                        changed = true;
                    }
                    if buttons & R != 0 && view.scroll + ROWS < len {
                        view.scroll = (view.scroll + ROWS).min(len.saturating_sub(1));
                        view.selected = view.scroll;
                        changed = true;
                    }
                    if buttons & X != 0 {
                        changed = true;
                        if can_move_to_room(col) {
                            match move_selected_to_room(col, view.selected) {
                                Ok(slot) => {
                                    view.clamp(col.archive.len());
                                    view.notice =
                                        Some(trf(Key::TrophyArchiveMovedToStand, &[&(slot + 1)]));
                                    dirty = true;
                                }
                                Err(e) => view.notice = Some(e),
                            }
                        } else if col.active_room().is_some_and(|r| r.is_full()) {
                            view.notice = Some(String::from(tr(Key::TrophyArchiveRoomFull)));
                        }
                    }
                    if buttons & (A | Y) != 0 {
                        changed = true;
                        if can_swap_with(col) {
                            view.mode = Mode::SwapPick {
                                room_slots: occupied_room_slots(col),
                                focus: 0,
                                scroll: 0,
                            };
                            view.notice = None;
                        } else if !col.archive.is_empty() {
                            view.notice = Some(String::from(tr(Key::TrophyArchiveRoomEmpty)));
                        }
                    }
                }
            }
            Mode::SwapPick {
                room_slots,
                mut focus,
                mut scroll,
            } => {
                changed = true;
                if buttons & B != 0 {
                    view.mode = Mode::Browse;
                    view.notice = None;
                } else {
                    let len = room_slots.len();
                    if buttons & UP != 0 && focus > 0 {
                        focus -= 1;
                    }
                    if buttons & DOWN != 0 && focus + 1 < len {
                        focus += 1;
                    }
                    if focus < scroll {
                        scroll = focus;
                    } else if focus >= scroll + ROWS {
                        scroll = focus + 1 - ROWS;
                    }
                    if buttons & A != 0 {
                        if let Some(&slot) = room_slots.get(focus) {
                            match swap_selected_with_slot(col, view.selected, slot) {
                                Ok(()) => {
                                    view.notice = Some(trf(
                                        Key::TrophyArchiveSwappedWithStand,
                                        &[&(slot + 1)],
                                    ));
                                    dirty = true;
                                }
                                Err(e) => view.notice = Some(e),
                            }
                        }
                        view.mode = Mode::Browse;
                    } else {
                        view.mode = Mode::SwapPick {
                            room_slots,
                            focus,
                            scroll,
                        };
                    }
                }
            }
            Mode::ConfirmDelete { mut focus_yes } => {
                changed = true;
                if buttons & B != 0 {
                    view.mode = Mode::Browse;
                } else if buttons & (LEFT | RIGHT) != 0 {
                    focus_yes = !focus_yes;
                    view.mode = Mode::ConfirmDelete { focus_yes };
                } else if buttons & A != 0 {
                    if focus_yes {
                        match delete_selected(col, view.selected) {
                            Ok(removed) => {
                                let name = view.trophy_name(&removed);
                                view.clamp(col.archive.len());
                                view.notice = Some(trf(Key::TrophyArchiveDeleted, &[&name]));
                                dirty = true;
                            }
                            Err(e) => view.notice = Some(e),
                        }
                    }
                    view.mode = Mode::Browse;
                }
            }
        }

        if dirty {
            self.archive_dirty = true;
        }
        if changed {
            self.full = true;
        }
        if close {
            self.close_archive();
        }
        changed
    }

    pub(super) fn archive_touch(&mut self, x: f32, y: f32) -> bool {
        self.ensure_collection();
        let Some(col) = self.collection.as_mut() else {
            return false;
        };
        let Some(view) = self.archive.as_mut() else {
            return false;
        };
        let mut dirty = false;
        let mut close = false;
        let mut hit = false;

        match view.mode.clone() {
            Mode::Browse => {
                let len = col.archive.len();
                if BTN_BACK.contains(x, y) {
                    close = true;
                    hit = true;
                } else if rect(LIST.x + LIST.w - STRIP, LIST.y, STRIP, LIST.h).contains(x, y) {
                    hit = true;
                    let page = ROWS.saturating_sub(1);
                    if y < LIST.y + LIST.h * 0.5 {
                        view.scroll = view.scroll.saturating_sub(page);
                    } else if view.scroll + ROWS < len {
                        view.scroll = (view.scroll + page).min(len.saturating_sub(ROWS));
                    }
                } else if BTN_MOVE.contains(x, y) {
                    hit = true;
                    if can_move_to_room(col) {
                        match move_selected_to_room(col, view.selected) {
                            Ok(slot) => {
                                view.clamp(col.archive.len());
                                view.notice =
                                    Some(trf(Key::TrophyArchiveMovedToStand, &[&(slot + 1)]));
                                dirty = true;
                            }
                            Err(e) => view.notice = Some(e),
                        }
                    } else if col.active_room().is_some_and(|r| r.is_full()) {
                        view.notice = Some(String::from(tr(Key::TrophyArchiveRoomFull)));
                    }
                } else if BTN_SWAP.contains(x, y) {
                    hit = true;
                    if can_swap_with(col) {
                        view.mode = Mode::SwapPick {
                            room_slots: occupied_room_slots(col),
                            focus: 0,
                            scroll: 0,
                        };
                        view.notice = None;
                    } else if !col.archive.is_empty() {
                        view.notice = Some(String::from(tr(Key::TrophyArchiveRoomEmpty)));
                    }
                } else if BTN_DELETE.contains(x, y) && can_delete(col) {
                    hit = true;
                    if col
                        .archive
                        .trophies
                        .get(view.selected)
                        .is_some_and(|t| t.locked())
                    {
                        view.notice = Some(String::from(tr(Key::TrophyArchiveLocked)));
                    } else {
                        view.mode = Mode::ConfirmDelete { focus_yes: false };
                        view.notice = None;
                    }
                } else {
                    for row in 0..ROWS {
                        let idx = view.scroll + row;
                        if idx < len && row_rect(row).contains(x, y) {
                            view.selected = idx;
                            view.notice = None;
                            hit = true;
                            break;
                        }
                    }
                }
            }
            Mode::SwapPick {
                room_slots,
                mut focus,
                scroll,
            } => {
                if MODAL_NO.contains(x, y) {
                    view.mode = Mode::Browse;
                    hit = true;
                } else if MODAL_YES.contains(x, y) {
                    hit = true;
                    if let Some(&slot) = room_slots.get(focus) {
                        match swap_selected_with_slot(col, view.selected, slot) {
                            Ok(()) => {
                                view.notice =
                                    Some(trf(Key::TrophyArchiveSwappedWithStand, &[&(slot + 1)]));
                                dirty = true;
                            }
                            Err(e) => view.notice = Some(e),
                        }
                    }
                    view.mode = Mode::Browse;
                } else {
                    for row in 0..ROWS {
                        let idx = scroll + row;
                        if idx < room_slots.len() && row_rect(row).contains(x, y) {
                            focus = idx;
                            view.mode = Mode::SwapPick {
                                room_slots,
                                focus,
                                scroll,
                            };
                            hit = true;
                            break;
                        }
                    }
                }
            }
            Mode::ConfirmDelete { .. } => {
                if MODAL_NO.contains(x, y) {
                    view.mode = Mode::Browse;
                    hit = true;
                } else if MODAL_YES.contains(x, y) {
                    hit = true;
                    match delete_selected(col, view.selected) {
                        Ok(removed) => {
                            let name = view.trophy_name(&removed);
                            view.clamp(col.archive.len());
                            view.notice = Some(trf(Key::TrophyArchiveDeleted, &[&name]));
                            dirty = true;
                        }
                        Err(e) => view.notice = Some(e),
                    }
                    view.mode = Mode::Browse;
                }
            }
        }

        if dirty {
            self.archive_dirty = true;
        }
        if hit {
            self.full = true;
        }
        if close {
            self.close_archive();
        }
        hit
    }

    // ---- Drawing -----------------------------------------------------------

    pub(super) fn draw_trophy_choice(&self, c: &mut Canvas) {
        let t = self.theme();
        self.header(c, tr(Key::TrophyArchiveTitle));
        let room_line = trf(
            Key::TrophyArchiveStandsUsed,
            &[&self.room_occupied(), &ROOM_SLOTS],
        );
        c.text_centered(
            &self.font,
            rect(0.0, 150.0, WIDTH, 40.0),
            28.0,
            t.white,
            &room_line,
        );
        if self
            .collection
            .as_ref()
            .and_then(|col| col.active_room())
            .is_some_and(|r| r.is_full())
        {
            c.text_centered(
                &self.font,
                rect(0.0, 194.0, WIDTH, 32.0),
                22.0,
                AMBER,
                tr(Key::TrophyArchiveRoomFullHintLong),
            );
        }
        let arch_label = self.archive_label();
        for (id, r) in self.items() {
            let label = match id {
                Id::EnterTrophyRoom => tr(Key::TrophyArchiveEnterRoom),
                Id::OpenArchive => arch_label.as_str(),
                Id::Back => tr(Key::CommonBack2),
                _ => continue,
            };
            self.button(c, r, label, self.focus == id, true);
        }
        let _ = BACK;
    }

    pub(super) fn draw_archive(&self, c: &mut Canvas, surface: Surface) {
        let Some(col) = self.collection.as_ref() else {
            return;
        };
        let Some(view) = self.archive.as_deref() else {
            return;
        };
        match surface {
            Surface::GamePad => self.draw_archive_gamepad(c, col, view),
            Surface::Tv => self.draw_archive_tv(c, col, view),
        }
    }

    fn draw_action_btn(
        &self,
        c: &mut Canvas,
        r: Rect,
        label: &str,
        enabled: bool,
        fill_override: Option<Rgba>,
    ) {
        let t = self.theme();
        let bg = if !enabled {
            DISABLED_BG
        } else {
            fill_override.unwrap_or(t.panel)
        };
        let edge = if enabled { t.white } else { DISABLED_FG };
        let fg = if enabled { t.white } else { DISABLED_FG };
        c.fill(r, bg);
        c.frame(r, if enabled { 2.5 } else { 1.5 }, edge);
        c.text_centered(&self.font, r, 22.0, fg, label);
    }

    fn draw_archive_gamepad(&self, c: &mut Canvas, col: &TrophyCollection, view: &ArchiveView) {
        let t = self.theme();
        let f = &self.font;
        let head_left = archive_button_label(col);
        let room_occ = col.active_room().map_or(0, |r| r.occupied_count());
        let room_full = col.active_room().is_some_and(|r| r.is_full());
        let head_right = trf(Key::TrophyArchiveRoomUsed, &[&room_occ, &ROOM_SLOTS]);
        c.text(f, 40.0, 28.0, 30.0, t.gold, &head_left);
        let rw = measure(f, 24.0, &head_right);
        c.text(
            f,
            WIDTH - 40.0 - rw,
            32.0,
            24.0,
            if room_full { AMBER } else { t.text },
            &head_right,
        );

        match &view.mode {
            Mode::Browse => {
                let len = col.archive.len();
                if len == 0 {
                    c.text_centered(f, LIST, 28.0, t.dim, tr(Key::TrophyArchiveNoTrophies));
                }
                for row in 0..ROWS {
                    let idx = view.scroll + row;
                    let Some(trophy) = col.archive.trophies.get(idx) else {
                        break;
                    };
                    let r = row_rect(row);
                    let focused = idx == view.selected;
                    c.fill(r, if focused { t.focus } else { t.panel });
                    c.frame(
                        r,
                        if focused { 3.0 } else { 1.5 },
                        if focused { t.white } else { t.edge },
                    );
                    let mut name = view.trophy_name(trophy);
                    if trophy.locked() {
                        name = trf(Key::TrophyArchiveNameLockedTag, &[&name]);
                    }
                    let score = trf(Key::TrophyArchivePoints, &[&trophy.score]);
                    let y = r.y + (r.h - 24.0) * 0.5;
                    c.text(f, r.x + 18.0, y, 24.0, t.white, &name);
                    let sw = measure(f, 24.0, &score);
                    c.text(f, r.x + r.w - 18.0 - sw, y, 24.0, t.gold, &score);
                }

                // Scroll strip indicator.
                if len > ROWS {
                    let strip = rect(LIST.x + LIST.w - STRIP, LIST.y, STRIP, LIST.h);
                    c.fill(strip, t.well);
                    c.frame(strip, 1.5, t.edge);
                    c.text_centered(f, rect(strip.x, strip.y, strip.w, 40.0), 22.0, t.text, "^");
                    c.text_centered(
                        f,
                        rect(strip.x, strip.y + strip.h - 40.0, strip.w, 40.0),
                        22.0,
                        t.text,
                        "v",
                    );
                }

                if let Some(msg) = view.notice.as_deref() {
                    c.text_centered(
                        f,
                        rect(40.0, NOTICE_Y, WIDTH - 80.0, 32.0),
                        22.0,
                        AMBER,
                        msg,
                    );
                }

                let move_on = can_move_to_room(col);
                let swap_on = can_swap_with(col);
                let del_on = can_delete(col);
                self.button(c, BTN_BACK, tr(Key::CommonBack2), false, true);
                self.draw_action_btn(
                    c,
                    BTN_MOVE,
                    tr(Key::TrophyArchiveMoveToTrophyRoom),
                    move_on,
                    Some(t.focus),
                );
                self.draw_action_btn(c, BTN_SWAP, tr(Key::TrophyArchiveSwapWith), swap_on, None);
                self.draw_action_btn(
                    c,
                    BTN_DELETE,
                    tr(Key::TrophyArchiveDelete),
                    del_on,
                    Some(WARN_RED),
                );
            }
            Mode::SwapPick {
                room_slots,
                focus,
                scroll,
            } => {
                c.text(f, 40.0, 68.0, 22.0, AMBER, tr(Key::TrophyArchivePickSwap));
                for row in 0..ROWS {
                    let idx = scroll + row;
                    let Some(&slot) = room_slots.get(idx) else {
                        break;
                    };
                    let Some(trophy) = col
                        .active_room()
                        .and_then(|r| r.trophies.get(slot))
                        .and_then(|s| s.as_ref())
                    else {
                        continue;
                    };
                    let r = row_rect(row);
                    let lit = idx == *focus;
                    c.fill(r, if lit { t.focus } else { t.panel });
                    c.frame(
                        r,
                        if lit { 3.0 } else { 1.5 },
                        if lit { t.white } else { t.edge },
                    );
                    let left = trf(
                        Key::TrophyArchiveStandRow,
                        &[&format_args!("{:02}", slot + 1), &view.trophy_name(trophy)],
                    );
                    let right = trf(Key::TrophyArchivePoints, &[&trophy.score]);
                    let y = r.y + (r.h - 24.0) * 0.5;
                    c.text(f, r.x + 18.0, y, 24.0, t.white, &left);
                    let sw = measure(f, 24.0, &right);
                    c.text(f, r.x + r.w - 18.0 - sw, y, 24.0, t.gold, &right);
                }
                self.draw_action_btn(
                    c,
                    MODAL_YES,
                    tr(Key::TrophyArchiveSwap),
                    true,
                    Some(t.focus),
                );
                self.draw_action_btn(c, MODAL_NO, tr(Key::CommonCancel2), true, None);
            }
            Mode::ConfirmDelete { focus_yes } => {
                let panel = rect(240.0, 180.0, 800.0, 440.0);
                c.fill(panel, t.panel);
                c.frame(panel, 3.0, t.gold);
                c.text_centered(
                    f,
                    rect(panel.x, 220.0, panel.w, 50.0),
                    38.0,
                    t.gold,
                    tr(Key::TrophyArchiveDeleteTrophyAsk),
                );
                if let Some(tr) = col.archive.trophies.get(view.selected) {
                    let line = trf(
                        Key::TrophyArchiveNamePointsWide,
                        &[&view.trophy_name(tr), &tr.score],
                    );
                    c.text_centered(f, rect(panel.x, 300.0, panel.w, 40.0), 28.0, t.white, &line);
                }
                c.text_centered(
                    f,
                    rect(panel.x, 360.0, panel.w, 32.0),
                    22.0,
                    t.dim,
                    tr(Key::NoticesThisCannotBeUndone),
                );
                self.draw_action_btn(
                    c,
                    MODAL_YES,
                    tr(Key::TrophyArchiveDelete),
                    true,
                    Some(if *focus_yes { WARN_RED } else { t.panel }),
                );
                self.draw_action_btn(
                    c,
                    MODAL_NO,
                    tr(Key::CommonCancel2),
                    true,
                    Some(if !*focus_yes { t.focus } else { t.panel }),
                );
            }
        }
    }

    fn draw_archive_tv(&self, c: &mut Canvas, col: &TrophyCollection, view: &ArchiveView) {
        let t = self.theme();
        let f = &self.font;
        let cap = format!("{} / {}", col.archive.len(), ARCHIVE_CAP_WIIU);
        let swapping = matches!(view.mode, Mode::SwapPick { .. });
        let header = if swapping {
            tr(Key::TrophyArchiveSwapHeader)
        } else {
            tr(Key::TrophyArchiveHeader)
        };
        c.text(f, 48.0, 34.0, 34.0, t.gold, header);
        let cw = measure(f, 28.0, &cap);
        c.text(f, WIDTH - 48.0 - cw, 38.0, 28.0, t.text, &cap);
        c.fill(rect(48.0, 84.0, WIDTH - 96.0, 2.0), t.edge);

        let displayed = match &view.mode {
            Mode::SwapPick {
                room_slots, focus, ..
            } => room_slots
                .get(*focus)
                .and_then(|&slot| col.active_room()?.trophies.get(slot)?.as_ref())
                .map(|tr| (tr, true)),
            _ => col
                .archive
                .trophies
                .get(view.selected)
                .map(|tr| (tr, false)),
        };

        let Some((trophy, is_room)) = displayed else {
            c.text_centered(
                f,
                rect(0.0, 120.0, WIDTH, 500.0),
                32.0,
                t.dim,
                tr(Key::TrophyArchiveEmpty),
            );
            return;
        };

        // Left: framed menu picture.
        c.fill(TV_PIC, t.well);
        c.frame(TV_PIC, 2.0, t.edge);
        let meta = view.species_of(trophy.ctype);
        if let Some(slot) = meta.and_then(|m| m.pic_slot) {
            if let Some(img) = self.pic(slot) {
                c.image_fit(
                    &mut self.tiles.borrow_mut(),
                    slot as u32,
                    img,
                    rect(
                        TV_PIC.x + 12.0,
                        TV_PIC.y + 12.0,
                        TV_PIC.w - 24.0,
                        TV_PIC.h - 24.0,
                    ),
                    1.0,
                );
            }
        } else {
            let name = view.trophy_name(trophy);
            c.text_centered(f, TV_PIC, 28.0, t.dim, &name);
        }

        // Right: full stats panel.
        c.fill(TV_STATS, t.panel);
        c.frame(TV_STATS, 2.0, t.edge);
        let mut name = view.trophy_name(trophy);
        if trophy.locked() {
            name = trf(Key::TrophyArchiveNameLockedWide, &[&name]);
        }
        let mass = meta.map_or(0.0, |m| m.mass);
        let length = meta.map_or(0.0, |m| m.length);
        let sc = trophy.scale;
        let us = self.choice.units_us != 0;
        let (weight, len, range) = if us {
            (
                trf(
                    Key::TrophyArchiveUnitTonsUs,
                    &[&format_args!("{:.2}", mass * sc * sc / 0.907)],
                ),
                trf(
                    Key::TrophyArchiveUnitFeet,
                    &[&format_args!("{:.2}", length * sc / 0.3)],
                ),
                trf(
                    Key::TrophyArchiveUnitFeet,
                    &[&format_args!("{:.1}", trophy.range / 0.3)],
                ),
            )
        } else {
            (
                trf(
                    Key::TrophyArchiveUnitTonnes,
                    &[&format_args!("{:.2}", mass * sc * sc)],
                ),
                trf(
                    Key::TrophyArchiveUnitMetres,
                    &[&format_args!("{:.2}", length * sc)],
                ),
                trf(
                    Key::TrophyArchiveUnitMetres,
                    &[&format_args!("{:.1}", trophy.range)],
                ),
            )
        };
        let weapon = usize::try_from(trophy.weapon)
            .ok()
            .map_or(tr(Key::TrophyArchiveUnknownWeapon), |w| self.weapon_name(w));
        let area = self.area_numbered(trophy.area());
        let (d, m, y) = (
            trophy.date & 255,
            (trophy.date >> 10) & 255,
            trophy.date >> 20,
        );
        let date = if us {
            format!("{m}.{d}.{y}")
        } else {
            format!("{d}.{m}.{y}")
        };
        let time = format!("{}:{:02}", (trophy.time >> 10) & 255, trophy.time & 255);

        let rows = [
            (
                tr(Key::TrophyArchiveLabelScore),
                trf(Key::TrophyArchivePoints, &[&trophy.score]),
            ),
            (tr(Key::TrophyArchiveLabelWeight), weight),
            (tr(Key::TrophyArchiveLabelLength), len),
            (tr(Key::TrophyArchiveLabelWeapon), String::from(weapon)),
            (tr(Key::TrophyArchiveLabelRange), range),
            (tr(Key::TrophyArchiveLabelArea), String::from(area)),
            (tr(Key::TrophyArchiveLabelDate), date),
            (tr(Key::TrophyArchiveLabelTime), time),
        ];

        c.text(f, TV_STATS.x + 28.0, TV_STATS.y + 24.0, 34.0, t.gold, &name);
        for (i, (label, val)) in rows.iter().enumerate() {
            let y = TV_STATS.y + 92.0 + i as f32 * 52.0;
            c.text(f, TV_STATS.x + 28.0, y, 24.0, t.text, label);
            c.text(f, TV_STATS.x + 220.0, y, 24.0, t.white, val);
            c.fill(
                rect(TV_STATS.x + 28.0, y + 36.0, TV_STATS.w - 56.0, 1.0),
                t.edge,
            );
        }

        if is_room {
            if let Some(arch) = col.archive.trophies.get(view.selected) {
                let banner = trf(
                    Key::TrophyArchiveSwappingWith,
                    &[&view.trophy_name(arch), &arch.score],
                );
                c.text(f, 48.0, 466.0, 24.0, AMBER, &banner);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trophy(ctype: i32, score: i32, locked: bool) -> Trophy {
        let mut t = Trophy {
            ctype,
            score,
            ..Trophy::default()
        };
        t.set_locked(locked);
        t
    }

    fn full_room_col(archive_count: usize) -> TrophyCollection {
        let mut col = TrophyCollection::new(TrophyPlatform::WiiU);
        for slot in 0..ROOM_SLOTS {
            col.rooms[0].trophies[slot] = Some(trophy(1, 200 + slot as i32, false));
        }
        for i in 0..archive_count {
            let _ = col.archive.push(trophy(2, 600 + i as i32, false));
        }
        col
    }

    #[test]
    fn wiiu_gates_multi_room_creation_and_uses_100_cap_label() {
        let mut col = full_room_col(42);
        assert_eq!(col.platform, TrophyPlatform::WiiU);
        assert_eq!(archive_button_label(&col), "Archive (42 / 100)");
        assert_eq!(
            col.create_room(Some(String::from("Second"))),
            Err(TrophyError::UnsupportedOnPlatform)
        );
    }

    #[test]
    fn full_room_disables_move_but_keeps_swap_enabled_at_full_cap() {
        let mut col = full_room_col(ARCHIVE_CAP_WIIU);
        assert!(!can_move_to_room(&col));
        assert!(can_swap_with(&col));
        assert!(can_delete(&col));

        let old_room_score = col.rooms[0].trophies[0].map(|t| t.score);
        let old_arch_score = col.archive.trophies[0].score;
        assert!(move_selected_to_room(&mut col, 0).is_err());
        assert!(swap_selected_with_slot(&mut col, 0, 0).is_ok());
        assert_eq!(
            col.rooms[0].trophies[0].map(|t| t.score),
            Some(old_arch_score)
        );
        assert_eq!(Some(col.archive.trophies[0].score), old_room_score);
        assert_eq!(col.archive.len(), ARCHIVE_CAP_WIIU);
    }

    #[test]
    fn empty_states_and_locked_delete_protection() {
        let mut col = TrophyCollection::new(TrophyPlatform::WiiU);
        assert!(!can_move_to_room(&col));
        assert!(!can_swap_with(&col));
        assert!(!can_delete(&col));

        let _ = col.archive.push(trophy(3, 888, true));
        assert!(can_move_to_room(&col));
        assert!(!can_swap_with(&col));
        assert!(can_delete(&col));
        assert_eq!(
            delete_selected(&mut col, 0),
            Err(String::from("Trophy is locked"))
        );
    }
}
