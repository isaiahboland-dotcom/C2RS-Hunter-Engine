//! Multi-Trophy Room & Archive hub for PC & Android.
//!
//! Supports three visual modes:
//! - Classic menu (`!terminal_style()`): charcoal/olive-slate beveled panels.
//! - Standard DHC OS (`terminal_style() && !advanced_ui()`): active `recipe.toml`
//!   theme tokens, tinting, 1px terminal borders, and CRT pass.
//! - Advanced DHC OS (`advanced_ui()`): 3D carousel viewers with exact trophy
//!   skin models for both the Archive tab and Trophy Rooms tab.
//!
//! Only opened when `PcSettings::multi_trophy_room != 0`. Single-room behavior
//! remains completely untouched when the opt-in flag is off.

mod actions;
mod adv_geom;
mod carousel;
mod draw;
mod header;
mod label_text;
mod layout;
mod modals;
pub(in crate::menu) mod previews;
mod state;
mod vanilla;
mod waiting;

use std::path::PathBuf;

use c2_core::trophy_collection::{
    DeleteRoomPolicy, RoomId, Trophy, TrophyCollection, TrophyError, TrophySource, ROOM_SLOTS,
};

use self::adv_geom::*;
use self::layout::*;
use self::previews::{TrophyPreviewKey, TrophyPreviews};
pub(super) use self::state::TrophyHubState;
use self::state::*;
use super::*;
use crate::save::collection::{Opened, Readiness};
use c2_core::text::{tr, trf, Key};

/// One 3D preview to draw: its key and model path, its box in window pixels,
/// the horizontal clip range and the brightness.
pub(in crate::menu) type HubPreviewRect = (
    TrophyPreviewKey,
    PathBuf,
    (f32, f32, f32, f32),
    (f32, f32),
    f32,
);

/// Maximum room name length accepted in the rename dialog.
const MAX_ROOM_NAME_LEN: usize = 28;

/// Horizontal finger drag distance (canvas units) to swipe the 3D carousel.
const CAROUSEL_SWIPE_PX: f32 = 40.0;

// ---------------------------------------------------------------------------
// Formatting helpers (pure & unit-testable)
// ---------------------------------------------------------------------------

pub(super) fn archive_header_text(count: usize, cap: usize) -> String {
    trf(Key::TrophyArchiveHeaderCount, &[&count, &cap])
}

pub(super) fn room_slot_text(occupied: usize, cap: usize) -> String {
    format!("{occupied} / {cap}")
}

pub(super) fn format_weight_length(
    mass: f32,
    length: f32,
    scale: f32,
    us: bool,
) -> (String, String) {
    if us {
        (
            trf(
                Key::TrophyArchiveUnitTonsUs,
                &[&format_args!("{:.2}", mass * scale * scale / 0.907)],
            ),
            trf(
                Key::TrophyArchiveUnitFeet,
                &[&format_args!("{:.2}", length * scale / 0.3)],
            ),
        )
    } else {
        (
            trf(
                Key::TrophyArchiveUnitTonnes,
                &[&format_args!("{:.2}", mass * scale * scale)],
            ),
            trf(
                Key::TrophyArchiveUnitMetres,
                &[&format_args!("{:.2}", length * scale)],
            ),
        )
    }
}

pub(super) fn format_date_time(date: i32, time: i32, us: bool) -> (String, String) {
    let (d, m, y) = (date & 255, (date >> 10) & 255, date >> 20);
    let date_s = if us {
        format!("{m}.{d}.{y}")
    } else {
        format!("{d}.{m}.{y}")
    };
    let time_s = format!("{}:{:02}", (time >> 10) & 255, time & 255);
    (date_s, time_s)
}

pub(super) fn trophy_species_name(species: &[TrophySpeciesInfo], t: &Trophy) -> String {
    let idx = t.ctype.max(0) as usize;
    let base = species
        .get(idx)
        .map(|s| s.name.as_str())
        .filter(|n| !n.trim().is_empty())
        .map_or_else(
            || trf(Key::TrophyArchiveSpeciesNumber, &[&idx]),
            str::to_owned,
        );
    if t.locked() {
        trf(Key::TrophyArchiveNameLocked, &[&base])
    } else {
        base
    }
}

pub(super) fn truncate_label(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        let trimmed: String = head.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{trimmed}\u{2026}")
    } else {
        head
    }
}

// ---------------------------------------------------------------------------
// Menu integration
// ---------------------------------------------------------------------------

impl Menu {
    /// Opens the Trophy Hub for the signed-in hunter (opt-in enabled).
    pub(super) fn open_trophy_hub(&mut self) {
        let Some(p) = self.me().cloned() else {
            return;
        };
        let mut hub = TrophyHubState::default();
        let opened = match save::collection::open(&p) {
            Opened::Open(hunter) => Some(hunter),
            Opened::ViewOnly(hunter) => {
                hub.view_only = true;
                hub.set_err(tr(Key::TrophyArchiveHuntNotSavedYet));
                Some(hunter)
            }
            Opened::Closed(why) => {
                hub.closed = Some(trf(Key::TrophyArchiveArchiveClosed, &[&why]));
                None
            }
        };
        if let Some(hunter) = opened {
            let col = hunter.collection;
            hub.rooms_cursor = col
                .rooms
                .iter()
                .position(|r| r.id == col.active_room_id)
                .unwrap_or(0);
            hub.collection = Some(col);
        }
        self.trophy_hub = hub;
        self.more = false;
        self.stats = false;
        self.screen = Screen::TrophyHub;
        self.offer_waiting();
    }

    /// A press on the waiting trophies' button: whether it was one.
    fn click_waiting_badge(&mut self) -> bool {
        let pressed = self.trophy_hub.waiting() > 0 && inside(self.cursor, self.hub_waiting_rect());
        if pressed {
            self.offer_waiting();
        }
        pressed
    }

    /// Leaves the Trophy Hub, releasing any cached 3D preview resources.
    fn leave_trophy_hub(&mut self) {
        self.trophy_hub.previews.clear();
        self.go_home();
    }

    fn trophy_uses_us_units(&self) -> bool {
        self.me().is_some_and(|s| s.options.sys != 0)
    }

    fn trophy_weapon_name(&self, weapon: i32) -> String {
        let idx = weapon.max(0) as usize;
        self.columns
            .get(2)
            .and_then(|c| c.names.get(idx))
            .cloned()
            .unwrap_or_else(|| "-".to_owned())
    }

    fn resolve_trophy_species_idx(&self, t: &Trophy) -> Option<usize> {
        self.trophy_skin_tokens.resolve_ctype(t)
    }

    fn trophy_species_pic(&self, t: &Trophy) -> Option<usize> {
        let idx = self
            .resolve_trophy_species_idx(t)
            .unwrap_or_else(|| t.ctype.max(0) as usize);
        self.trophy_species.get(idx).and_then(|s| s.pic)
    }

    /// Resolves the exact `.CAR` model file path for `t`'s skin/variant.
    fn trophy_model_path(&self, t: &Trophy) -> Option<PathBuf> {
        let idx = self.resolve_trophy_species_idx(t)?;
        let file = self.trophy_species.get(idx)?.file.as_deref()?;
        if file.trim().is_empty() {
            return None;
        }
        find_file(&self.huntdat, file)
    }

    /// Returns `(species_name, mass, length)` for `t`.
    fn trophy_meta(&self, t: &Trophy) -> (String, f32, f32) {
        let idx = self
            .resolve_trophy_species_idx(t)
            .unwrap_or_else(|| t.ctype.max(0) as usize);
        let (mass, length) = self
            .trophy_species
            .get(idx)
            .map_or((0.0, 0.0), |s| (s.mass, s.length));
        let mut resolved = *t;
        resolved.ctype = idx as i32;
        (
            trophy_species_name(&self.trophy_species, &resolved),
            mass,
            length,
        )
    }

    /// Returns the occupied `(slot, Trophy)` pairs for a room, in pedestal order.
    fn room_occupied_slots(
        &self,
        room: &c2_core::trophy_collection::TrophyRoom,
    ) -> Vec<(usize, Trophy)> {
        room.trophies
            .iter()
            .enumerate()
            .filter_map(|(slot, t)| t.map(|tr| (slot, tr)))
            .collect()
    }

    /// Builds the full stat lines `(label, value)` shown in detail popups and the Advanced Archive panel.
    pub(super) fn trophy_detail_rows(&self, t: &Trophy) -> Vec<(&'static str, String)> {
        let us = self.trophy_uses_us_units();
        let (name, mass, length) = self.trophy_meta(t);
        let (weight, len) = format_weight_length(mass, length, t.scale, us);
        let range = if us {
            trf(
                Key::TrophyArchiveUnitFeet,
                &[&format_args!("{:.1}", t.range / 0.3)],
            )
        } else {
            trf(
                Key::TrophyArchiveUnitMetres,
                &[&format_args!("{:.1}", t.range)],
            )
        };
        let (date, time) = format_date_time(t.date, t.time, us);
        let weapon = self.trophy_weapon_name(t.weapon);
        let area = save::area_title(&self.game_dir, t.area());
        vec![
            ("Species", name),
            ("Score", t.score.to_string()),
            ("Weight", weight),
            ("Length", len),
            ("Weapon", weapon),
            ("Range", range),
            ("Area", area),
            ("Date", date),
            ("Time", time),
        ]
    }

    /// Consumes vertical scroll wheel + Android finger drag as integer row steps.
    fn scroll_delta_rows(&mut self, input: &Input, step_px: f32) -> isize {
        let mut rows = 0isize;
        if input.scroll.abs() > 0.0 {
            rows -= input.scroll.signum() as isize;
        }
        if let Some(f) = input.fingers.first() {
            let y = {
                let (s, _, oy) = self.canvas();
                if s > 0.0 {
                    (f.at.1 - oy) / s
                } else {
                    f.at.1
                }
            };
            if let Some(last_y) = self.trophy_hub.touch_last_y {
                self.trophy_hub.touch_accum += last_y - y;
                while self.trophy_hub.touch_accum >= step_px {
                    self.trophy_hub.touch_accum -= step_px;
                    rows += 1;
                }
                while self.trophy_hub.touch_accum <= -step_px {
                    self.trophy_hub.touch_accum += step_px;
                    rows -= 1;
                }
            }
            self.trophy_hub.touch_last_y = Some(y);
        } else {
            self.trophy_hub.touch_last_y = None;
            self.trophy_hub.touch_accum = 0.0;
        }
        rows
    }

    /// Top-level input handler for `Screen::TrophyHub`.
    pub(super) fn update_trophy_hub(&mut self, gpu: &Gpu, dt: f32, input: &Input) {
        // Decay carousel slide offset smoothly toward rest.
        if self.trophy_hub.carousel_slide.abs() > 0.001 {
            let decay = (10.0 * dt).clamp(0.0, 1.0);
            self.trophy_hub.carousel_slide *= 1.0 - decay;
        } else {
            self.trophy_hub.carousel_slide = 0.0;
        }

        let drag_rows = self.scroll_delta_rows(input, LIST_ROW_H);

        // If a modal is open, it owns all input.
        if let Some(modal) = self.trophy_hub.modal.clone() {
            self.update_trophy_hub_modal(modal, input, drag_rows);
            return;
        }

        self.trophy_hub.clock += dt;
        if self.vanilla_hub_active() {
            self.update_vanilla_trophy_hub(input, drag_rows);
            return;
        }
        let advanced = self.advanced_ui();

        if input.pressed(KeyCode::Escape) {
            if self.trophy_hub.room_edit.is_some() {
                self.trophy_hub.room_edit = None;
            } else {
                self.leave_trophy_hub();
            }
            return;
        }

        if advanced {
            self.update_advanced_carousel_input(input, drag_rows);
            self.update_trophy_hub_previews(gpu, dt);
            return;
        }

        // Scroll active list / card grid.
        if drag_rows != 0 {
            self.scroll_active_hub_view(drag_rows);
        }

        if !input.clicked {
            return;
        }

        if self.click_hub_exit() {
            return;
        }
        if self.click_waiting_badge() {
            return;
        }
        if inside(self.cursor, self.hub_tab_hits()[0]) {
            self.trophy_hub.tab = HubTab::Rooms;
            self.trophy_hub.room_edit = None;
            return;
        }
        if inside(self.cursor, self.hub_tab_hits()[1]) {
            self.trophy_hub.tab = HubTab::Archive;
            self.trophy_hub.room_edit = None;
            return;
        }

        match self.trophy_hub.tab {
            HubTab::Rooms => {
                if let Some(edit) = self.trophy_hub.room_edit {
                    self.click_room_edit(edit);
                } else {
                    self.click_rooms_grid();
                }
            }
            HubTab::Archive => self.click_archive_list(),
        }
    }

    fn scroll_active_hub_view(&mut self, delta: isize) {
        let Some(col) = self.trophy_hub.collection.as_ref() else {
            return;
        };
        match (self.trophy_hub.tab, self.trophy_hub.room_edit.as_mut()) {
            (HubTab::Rooms, Some(edit)) => {
                let count = col.room(edit.room_id).map_or(0, |r| r.occupied_count());
                let max_s = count.saturating_sub(LIST_VISIBLE_ROWS);
                edit.scroll = (edit.scroll as isize + delta).clamp(0, max_s as isize) as usize;
            }
            (HubTab::Rooms, None) => {
                let total_cards = col.rooms.len() + 1;
                let total_rows = total_cards.div_ceil(CARD_COLS);
                let max_s = total_rows.saturating_sub(CARD_VISIBLE_ROWS);
                let cur = self.trophy_hub.rooms_scroll;
                self.trophy_hub.rooms_scroll =
                    (cur as isize + delta).clamp(0, max_s as isize) as usize;
            }
            (HubTab::Archive, _) => {
                let max_s = col.archive.len().saturating_sub(LIST_VISIBLE_ROWS);
                let cur = self.trophy_hub.archive_scroll;
                self.trophy_hub.archive_scroll =
                    (cur as isize + delta).clamp(0, max_s as isize) as usize;
            }
        }
    }

    fn click_rooms_grid(&mut self) {
        let Some((total_cards, room_ids)) = self.trophy_hub.collection.as_ref().map(|c| {
            (
                c.rooms.len() + 1,
                c.rooms.iter().map(|r| r.id).collect::<Vec<_>>(),
            )
        }) else {
            return;
        };
        let total_rows = total_cards.div_ceil(CARD_COLS);
        let max_s = total_rows.saturating_sub(CARD_VISIBLE_ROWS);
        if max_s > 0 {
            if inside(self.cursor, ROOMS_UP_BTN) {
                self.trophy_hub.rooms_scroll = self.trophy_hub.rooms_scroll.saturating_sub(1);
                return;
            }
            if inside(self.cursor, ROOMS_DOWN_BTN) {
                self.trophy_hub.rooms_scroll = (self.trophy_hub.rooms_scroll + 1).min(max_s);
                return;
            }
        }
        let first = self.trophy_hub.rooms_scroll * CARD_COLS;
        for i in 0..(CARD_COLS * CARD_VISIBLE_ROWS) {
            let idx = first + i;
            if idx >= total_cards {
                break;
            }
            if inside(self.cursor, room_card_rect(i)) {
                if let Some(&room_id) = room_ids.get(idx) {
                    self.trophy_hub.modal = Some(HubModal::RoomChoice { room_id });
                } else {
                    self.action_create_room();
                }
                return;
            }
        }
    }

    fn click_room_edit(&mut self, edit: RoomEditState) {
        if inside(self.cursor, EDIT_BACK_BTN) {
            self.trophy_hub.room_edit = None;
            return;
        }
        if inside(self.cursor, EDIT_VIEW_BTN) {
            self.enter_trophy_room_3d(edit.room_id);
            return;
        }
        if inside(self.cursor, EDIT_RENAME_BTN) {
            if let Some(name) = self
                .trophy_hub
                .collection
                .as_ref()
                .and_then(|c| c.room(edit.room_id))
                .map(|r| r.name.clone())
            {
                self.trophy_hub.modal = Some(HubModal::RenameRoom {
                    room_id: edit.room_id,
                    draft: name,
                });
            }
            return;
        }
        let occupied: Vec<usize> = self
            .trophy_hub
            .collection
            .as_ref()
            .and_then(|c| c.room(edit.room_id))
            .map(|r| {
                r.trophies
                    .iter()
                    .enumerate()
                    .filter_map(|(slot, t)| t.is_some().then_some(slot))
                    .collect()
            })
            .unwrap_or_default();
        let max_s = occupied.len().saturating_sub(LIST_VISIBLE_ROWS);
        if max_s > 0 {
            if inside(self.cursor, LIST_UP_BTN) {
                if let Some(st) = self.trophy_hub.room_edit.as_mut() {
                    st.scroll = st.scroll.saturating_sub(1);
                }
                return;
            }
            if inside(self.cursor, LIST_DOWN_BTN) {
                if let Some(st) = self.trophy_hub.room_edit.as_mut() {
                    st.scroll = (st.scroll + 1).min(max_s);
                }
                return;
            }
        }
        let first = edit.scroll.min(max_s);
        for (row, &slot) in occupied
            .iter()
            .skip(first)
            .take(LIST_VISIBLE_ROWS)
            .enumerate()
        {
            if inside(self.cursor, list_row_rect(row)) {
                self.trophy_hub.modal = Some(HubModal::RoomTrophyActions {
                    room_id: edit.room_id,
                    slot,
                });
                return;
            }
        }
    }

    fn click_archive_list(&mut self) {
        let len = self
            .trophy_hub
            .collection
            .as_ref()
            .map_or(0, |c| c.archive.len());
        let max_s = len.saturating_sub(LIST_VISIBLE_ROWS);
        if max_s > 0 {
            if inside(self.cursor, LIST_UP_BTN) {
                self.trophy_hub.archive_scroll = self.trophy_hub.archive_scroll.saturating_sub(1);
                return;
            }
            if inside(self.cursor, LIST_DOWN_BTN) {
                self.trophy_hub.archive_scroll = (self.trophy_hub.archive_scroll + 1).min(max_s);
                return;
            }
        }
        let first = self.trophy_hub.archive_scroll.min(max_s);
        for row in 0..LIST_VISIBLE_ROWS {
            let idx = first + row;
            if idx >= len {
                break;
            }
            if inside(self.cursor, list_row_rect(row)) {
                self.trophy_hub.modal = Some(HubModal::ArchiveDetail { archive_index: idx });
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
