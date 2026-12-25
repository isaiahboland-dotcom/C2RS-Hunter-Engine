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

mod draw;
mod label_text;
pub(in crate::menu) mod previews;

use std::path::PathBuf;

use c2_core::trophy_collection::{
    DeleteRoomPolicy, RoomId, Trophy, TrophyCollection, TrophyError, TrophySource, ROOM_SLOTS,
};

use self::previews::{TrophyPreviewKey, TrophyPreviews};
use super::*;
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
// Shared layout constants (800x600 canvas) — used by both hit-testing & draw.
// ---------------------------------------------------------------------------

const HUB_BACK_BTN_CLASSIC: Rect = (696.0, 20.0, 80.0, 32.0);
const HUB_BACK_BTN_DHC: Rect = (696.0, 62.0, 80.0, 32.0);
const TAB_ROOMS_RECT: Rect = (24.0, 62.0, 200.0, 36.0);
const TAB_ARCHIVE_RECT: Rect = (228.0, 62.0, 200.0, 36.0);
const WELL_RECT: Rect = (24.0, 98.0, 752.0, 444.0);
const STATUS_RECT: Rect = (24.0, 550.0, 752.0, 32.0);

pub(super) fn hub_back_btn(is_dhc: bool) -> Rect {
    if is_dhc {
        HUB_BACK_BTN_DHC
    } else {
        HUB_BACK_BTN_CLASSIC
    }
}

// Rooms card grid (3 columns x 2 visible rows inside WELL_RECT).
const CARD_COLS: usize = 3;
const CARD_VISIBLE_ROWS: usize = 2;
const CARD_W: f32 = 224.0;
const CARD_H: f32 = 152.0;
const CARD_GAP_X: f32 = 16.0;
const CARD_GAP_Y: f32 = 18.0;
const CARD_ORIGIN_X: f32 = 46.0;
const CARD_ORIGIN_Y: f32 = 162.0;
const ROOMS_UP_BTN: Rect = (726.0, 114.0, 34.0, 26.0);
const ROOMS_DOWN_BTN: Rect = (726.0, 504.0, 34.0, 26.0);

// Scrollable trophy list (Archive tab & Room Edit view).
const LIST_X: f32 = 38.0;
const LIST_W: f32 = 696.0;
const LIST_Y: f32 = 180.0;
const LIST_ROW_H: f32 = 44.0;
const LIST_VISIBLE_ROWS: usize = 8;
const LIST_UP_BTN: Rect = (740.0, 180.0, 26.0, 32.0);
const LIST_DOWN_BTN: Rect = (
    740.0,
    180.0 + LIST_ROW_H * (LIST_VISIBLE_ROWS as f32) - 32.0,
    26.0,
    32.0,
);

// Room edit header action buttons.
const EDIT_BACK_BTN: Rect = (38.0, 114.0, 128.0, 28.0);
const EDIT_RENAME_BTN: Rect = (552.0, 114.0, 96.0, 28.0);
const EDIT_VIEW_BTN: Rect = (656.0, 114.0, 108.0, 28.0);

// Advanced DHC OS 3D carousel layout (fits inside WELL_RECT).
const ADV_CAROUSEL_PANEL: Rect = (24.0, 98.0, 466.0, 444.0);
const ADV_INFO_PANEL: Rect = (498.0, 98.0, 278.0, 444.0);
const ADV_CENTRE_BOX: Rect = (102.0, 148.0, 310.0, 244.0);
const ADV_PREV_BTN: Rect = (30.0, 244.0, 32.0, 52.0);
const ADV_NEXT_BTN: Rect = (452.0, 244.0, 32.0, 52.0);
const ADV_NEW_ROOM_BTN: Rect = (368.0, 108.0, 112.0, 28.0);
const ADV_SIDE_SCALE: f32 = 0.56;
const ADV_SIDE_PEEK: f32 = 0.32;

// Advanced DHC OS Archive right-hand panel action buttons.
const ADV_ARCH_MOVE_BTN: Rect = (512.0, 424.0, 250.0, 30.0);
const ADV_ARCH_SWAP_BTN: Rect = (512.0, 460.0, 250.0, 30.0);
const ADV_ARCH_DELETE_BTN: Rect = (512.0, 496.0, 250.0, 30.0);

// Advanced DHC OS Rooms right-hand panel dino list & action buttons.
const ADV_DINO_LIST_X: f32 = 512.0;
const ADV_DINO_LIST_Y: f32 = 204.0;
const ADV_DINO_LIST_W: f32 = 228.0;
const ADV_DINO_ROW_H: f32 = 34.0;
const ADV_DINO_VISIBLE_ROWS: usize = 6;
const ADV_DINO_UP_BTN: Rect = (744.0, 204.0, 22.0, 26.0);
const ADV_DINO_DOWN_BTN: Rect = (
    744.0,
    204.0 + ADV_DINO_ROW_H * (ADV_DINO_VISIBLE_ROWS as f32) - 26.0,
    22.0,
    26.0,
);
const ADV_ROOM_VIEW_BTN: Rect = (512.0, 456.0, 121.0, 32.0);
const ADV_ROOM_EDIT_BTN: Rect = (641.0, 456.0, 121.0, 32.0);
const ADV_ROOM_RENAME_BTN: Rect = (512.0, 496.0, 121.0, 32.0);
const ADV_ROOM_DELETE_BTN: Rect = (641.0, 496.0, 121.0, 32.0);

// ---------------------------------------------------------------------------
// State types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum HubTab {
    #[default]
    Rooms,
    Archive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RoomEditState {
    pub room_id: RoomId,
    pub scroll: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MoveSource {
    Archive { index: usize },
    Room { room_id: RoomId, slot: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DeleteTarget {
    Archive { index: usize },
    Room { room_id: RoomId, slot: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum HubModal {
    /// Clicked a room card: View (3D), Edit, Rename, Delete, Cancel.
    RoomChoice { room_id: RoomId },
    /// Text prompt to rename a room.
    RenameRoom { room_id: RoomId, draft: String },
    /// Confirm deleting a room (if non-empty, moves contents to Archive first).
    ConfirmDeleteRoom { room_id: RoomId, count: usize },
    /// Framed popup for an occupied trophy inside Room Edit.
    RoomTrophyActions { room_id: RoomId, slot: usize },
    /// Framed popup for an entry in the Archive list.
    ArchiveDetail { archive_index: usize },
    /// Picker to move a trophy into a room (with slot counts + "+ Create New Room").
    PickRoom { source: MoveSource, scroll: usize },
    /// Picker to swap a trophy with an occupied slot in a room (or Archive when from a room).
    PickSwapTarget {
        source: TrophySource,
        /// `Some(id)` shows that room's occupied slots; `None` shows the Archive.
        selected_room: Option<RoomId>,
        scroll: usize,
    },
    /// Confirm permanently deleting a single trophy.
    ConfirmDeleteTrophy { target: DeleteTarget },
}

#[derive(Debug, Default)]
pub(super) struct TrophyHubState {
    pub collection: Option<TrophyCollection>,
    pub tab: HubTab,
    pub rooms_scroll: usize,
    pub archive_scroll: usize,
    /// Selected item in the Advanced DHC OS Archive 3D carousel.
    pub archive_cursor: usize,
    /// Selected room in the Advanced DHC OS Trophy Rooms 3D carousel.
    pub rooms_cursor: usize,
    /// Focused occupied pedestal slot in the currently viewed carousel room.
    pub room_preview_slot: Option<usize>,
    /// Scroll offset for the right-hand dinosaur list in Rooms carousel mode.
    pub room_dino_scroll: usize,
    /// Smooth horizontal carousel slide offset (decays toward 0.0).
    pub carousel_slide: f32,
    /// Async 3D model preview cache for Advanced DHC OS carousels.
    pub previews: TrophyPreviews,
    pub room_edit: Option<RoomEditState>,
    pub modal: Option<HubModal>,
    /// Bottom status strip message: `(text, is_error)`.
    pub notice: Option<(String, bool)>,
    /// Accumulated vertical finger drag distance in canvas pixels.
    touch_last_y: Option<f32>,
    touch_accum: f32,
}

impl TrophyHubState {
    /// Whether the hub currently wants text input (PC keyboard or Android IME).
    pub(super) fn wants_text(&self) -> bool {
        matches!(self.modal, Some(HubModal::RenameRoom { .. }))
    }

    fn set_info(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), false));
    }

    fn set_err(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), true));
    }

    fn clamp_cursors(&mut self) {
        if let Some(col) = self.collection.as_ref() {
            if col.archive.is_empty() {
                self.archive_cursor = 0;
            } else {
                self.archive_cursor = self.archive_cursor.min(col.archive.len() - 1);
            }
            if col.rooms.is_empty() {
                self.rooms_cursor = 0;
            } else {
                self.rooms_cursor = self.rooms_cursor.min(col.rooms.len() - 1);
            }
        } else {
            self.archive_cursor = 0;
            self.rooms_cursor = 0;
        }
    }
}

// ---------------------------------------------------------------------------
// Geometry helpers shared between input and draw
// ---------------------------------------------------------------------------

/// Computes the box and brightness `[0.0, 1.0]` for an item at `offset` steps
/// from the center of the Advanced DHC OS 3D carousel (`None` when off-stage).
pub(super) fn adv_carousel_item_rect(offset: f32) -> Option<(Rect, f32)> {
    let a = offset.abs();
    if a >= 2.0 {
        return None;
    }
    let mid = ADV_CENTRE_BOX;
    let c = ADV_CAROUSEL_PANEL;
    let near = a.min(1.0);
    let scale = 1.0 - (1.0 - ADV_SIDE_SCALE) * near;
    let (w, h) = (mid.2 * scale, mid.3 * scale);
    let side_w = mid.2 * ADV_SIDE_SCALE;
    let reach = c.2 / 2.0 + side_w * (0.5 - ADV_SIDE_PEEK);
    let x = c.0 + c.2 / 2.0 + offset * reach - w / 2.0;
    let y = mid.1 + (mid.3 - h) / 2.0;
    let lit = if a <= 1.0 {
        1.0 - 0.65 * a
    } else {
        0.35 * (2.0 - a)
    };
    Some(((x, y, w, h), lit))
}

pub(super) fn adv_dino_row_rect(index_on_page: usize) -> Rect {
    (
        ADV_DINO_LIST_X,
        ADV_DINO_LIST_Y + index_on_page as f32 * ADV_DINO_ROW_H,
        ADV_DINO_LIST_W,
        ADV_DINO_ROW_H - 3.0,
    )
}

pub(super) fn room_card_rect(index_on_page: usize) -> Rect {
    let col = index_on_page % CARD_COLS;
    let row = index_on_page / CARD_COLS;
    (
        CARD_ORIGIN_X + col as f32 * (CARD_W + CARD_GAP_X),
        CARD_ORIGIN_Y + row as f32 * (CARD_H + CARD_GAP_Y),
        CARD_W,
        CARD_H,
    )
}

pub(super) fn list_row_rect(index_on_page: usize) -> Rect {
    (
        LIST_X,
        LIST_Y + index_on_page as f32 * LIST_ROW_H,
        LIST_W,
        LIST_ROW_H - 4.0,
    )
}

pub(super) fn room_choice_rect() -> Rect {
    (220.0, 146.0, 360.0, 308.0)
}

pub(super) fn room_choice_buttons(can_delete: bool) -> Vec<(Rect, &'static str, bool)> {
    let (bx, bw, bh, gap) = (256.0, 288.0, 34.0, 10.0);
    let y0 = 224.0;
    let mut btns = vec![
        ((bx, y0, bw, bh), "View", false),
        ((bx, y0 + (bh + gap), bw, bh), "Edit", false),
        ((bx, y0 + 2.0 * (bh + gap), bw, bh), "Rename", false),
    ];
    if can_delete {
        btns.push(((bx, y0 + 3.0 * (bh + gap), bw, bh), "Delete Room", true));
        btns.push(((bx, y0 + 4.0 * (bh + gap), bw, bh), "Cancel", false));
    } else {
        btns.push(((bx, y0 + 3.0 * (bh + gap), bw, bh), "Cancel", false));
    }
    btns
}

pub(super) fn rename_modal_rect() -> Rect {
    (200.0, 200.0, 400.0, 194.0)
}

pub(super) fn rename_input_rect() -> Rect {
    (232.0, 266.0, 336.0, 34.0)
}

pub(super) fn rename_buttons() -> (Rect, Rect) {
    ((232.0, 326.0, 158.0, 34.0), (410.0, 326.0, 158.0, 34.0))
}

pub(super) fn confirm_modal_rect() -> Rect {
    (190.0, 196.0, 420.0, 208.0)
}

pub(super) fn confirm_buttons() -> (Rect, Rect) {
    ((224.0, 342.0, 196.0, 34.0), (434.0, 342.0, 142.0, 34.0))
}

pub(super) fn detail_modal_rect() -> Rect {
    (112.0, 126.0, 576.0, 348.0)
}

pub(super) fn archive_detail_buttons() -> [(Rect, &'static str, bool); 4] {
    [
        ((136.0, 416.0, 166.0, 34.0), "Move to Trophy Room", false),
        ((312.0, 416.0, 126.0, 34.0), "Swap With", false),
        ((448.0, 416.0, 108.0, 34.0), "Delete", true),
        ((566.0, 416.0, 98.0, 34.0), "Close", false),
    ]
}

pub(super) fn room_trophy_buttons() -> [(Rect, &'static str, bool); 5] {
    [
        ((132.0, 416.0, 134.0, 34.0), "Move to Archive", false),
        ((274.0, 416.0, 162.0, 34.0), "Move to Room", false),
        ((444.0, 416.0, 96.0, 34.0), "Swap With", false),
        ((548.0, 416.0, 68.0, 34.0), "Delete", true),
        ((624.0, 416.0, 46.0, 34.0), "Close", false),
    ]
}

pub(super) fn picker_modal_rect() -> Rect {
    (138.0, 106.0, 524.0, 388.0)
}

const PICKER_VISIBLE_ROWS: usize = 6;
const PICKER_ROW_H: f32 = 38.0;

pub(super) fn picker_row_rect(index_on_page: usize) -> Rect {
    (
        164.0,
        176.0 + index_on_page as f32 * PICKER_ROW_H,
        444.0,
        PICKER_ROW_H - 4.0,
    )
}

pub(super) fn picker_scroll_buttons() -> (Rect, Rect) {
    ((616.0, 176.0, 26.0, 30.0), (616.0, 370.0, 26.0, 30.0))
}

pub(super) fn picker_cancel_rect() -> Rect {
    (496.0, 436.0, 146.0, 34.0)
}

pub(super) fn picker_create_rect() -> Rect {
    (164.0, 436.0, 224.0, 34.0)
}

pub(super) fn swap_tab_rect(idx: usize) -> Rect {
    (164.0 + idx as f32 * 96.0, 146.0, 90.0, 24.0)
}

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
        match save::load_trophy_collection(p.reg_number, &p, true) {
            Ok(Some(col)) => {
                hub.rooms_cursor = col
                    .rooms
                    .iter()
                    .position(|r| r.id == col.active_room_id)
                    .unwrap_or(0);
                hub.collection = Some(col);
            }
            Ok(None) => {
                hub.set_err(tr(Key::TrophyArchiveErrDisabled));
            }
            Err(e) => {
                tracing::error!("loading trophy collection: {e:#}");
                hub.set_err(trf(Key::TrophyArchiveErrLoad, &[&e]));
            }
        }
        self.trophy_hub = hub;
        self.more = false;
        self.stats = false;
        self.screen = Screen::TrophyHub;
    }

    /// Leaves the Trophy Hub, releasing any cached 3D preview resources.
    fn leave_trophy_hub(&mut self) {
        self.trophy_hub.previews.clear();
        self.go_home();
    }

    /// Persists the hub's collection and syncs the active room to `trophy0N.sav`.
    fn save_trophy_hub(&mut self) {
        let Some(reg) = self.me().map(|s| s.reg_number) else {
            return;
        };
        let Some(col) = self.trophy_hub.collection.clone() else {
            return;
        };
        if let Some(me) = self.me_mut() {
            col.sync_to_legacy_save(me);
        }
        self.store_me();
        if let Err(e) = save::store_trophy_collection(reg, &col) {
            tracing::error!("saving trophy collection: {e:#}");
            self.trophy_hub
                .set_err(trf(Key::TrophyArchiveErrSave, &[&e]));
        }
    }

    /// Sets `room_id` active, persists, and enters the 3D trophy room (`TROPHY.MAP`).
    fn enter_trophy_room_3d(&mut self, room_id: RoomId) {
        if let Some(col) = self.trophy_hub.collection.as_mut() {
            if let Err(e) = col.set_active_room(room_id) {
                self.trophy_hub.set_err(e.to_string());
                return;
            }
        }
        self.trophy_hub.previews.clear();
        self.save_trophy_hub();
        if let Some(trophy) =
            find_file(&self.huntdat, "AREAS").and_then(|a| find_file(&a, "TROPHY.MAP"))
        {
            self.start(trophy, TimeOfDay::Day, Bits::NONE, Bits::NONE, false, false);
        } else {
            self.trophy_hub.set_err(tr(Key::TrophyArchiveErrNoMap));
        }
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

    /// Returns the `(slot, Trophy)` currently featured in the Rooms 3D carousel.
    fn room_featured_trophy(
        &self,
        room: &c2_core::trophy_collection::TrophyRoom,
        is_active_cursor: bool,
    ) -> Option<(usize, Trophy)> {
        let occupied = self.room_occupied_slots(room);
        if occupied.is_empty() {
            return None;
        }
        if is_active_cursor {
            if let Some(slot) = self.trophy_hub.room_preview_slot {
                if let Some(&pair) = occupied.iter().find(|&&(s, _)| s == slot) {
                    return Some(pair);
                }
            }
        }
        occupied.first().copied()
    }

    /// Returns the visible 3D carousel preview entries `(key, path, offset)`
    /// for the current Advanced DHC OS tab.
    fn adv_carousel_entries(&self) -> Vec<(TrophyPreviewKey, PathBuf, f32)> {
        let Some(col) = self.trophy_hub.collection.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        match self.trophy_hub.tab {
            HubTab::Archive => {
                if col.archive.is_empty() {
                    return out;
                }
                let cur = self.trophy_hub.archive_cursor.min(col.archive.len() - 1);
                for delta in [-1isize, 0, 1] {
                    let idx_i = cur as isize + delta;
                    if idx_i < 0 || idx_i >= col.archive.len() as isize {
                        continue;
                    }
                    let idx = idx_i as usize;
                    if let Some(t) = col.archive.trophies.get(idx) {
                        if let Some(path) = self.trophy_model_path(t) {
                            out.push((
                                TrophyPreviewKey::Archive(idx),
                                path,
                                delta as f32 + self.trophy_hub.carousel_slide,
                            ));
                        }
                    }
                }
            }
            HubTab::Rooms => {
                if col.rooms.is_empty() {
                    return out;
                }
                let cur = self.trophy_hub.rooms_cursor.min(col.rooms.len() - 1);
                for delta in [-1isize, 0, 1] {
                    let idx_i = cur as isize + delta;
                    if idx_i < 0 || idx_i >= col.rooms.len() as isize {
                        continue;
                    }
                    let idx = idx_i as usize;
                    let room = &col.rooms[idx];
                    if let Some((slot, t)) = self.room_featured_trophy(room, delta == 0) {
                        if let Some(path) = self.trophy_model_path(&t) {
                            out.push((
                                TrophyPreviewKey::Room(room.id, slot),
                                path,
                                delta as f32 + self.trophy_hub.carousel_slide,
                            ));
                        }
                    }
                }
            }
        }
        out
    }

    /// 3D preview draw list consumed by `Scene::draw` for the Advanced DHC OS Trophy Hub.
    pub(in crate::menu) fn trophy_hub_view_rects(&self) -> Vec<HubPreviewRect> {
        if self.screen != Screen::TrophyHub
            || !self.advanced_ui()
            || self.trophy_hub.modal.is_some()
            || self.trophy_hub.room_edit.is_some()
        {
            return Vec::new();
        }
        let (s, ox, oy) = self.canvas();
        let clip = (
            ox + (ADV_CAROUSEL_PANEL.0 + 1.0) * s,
            ox + (ADV_CAROUSEL_PANEL.0 + ADV_CAROUSEL_PANEL.2 - 1.0) * s,
        );
        let mut entries = self.adv_carousel_entries();
        entries.sort_by(|a, b| b.2.abs().total_cmp(&a.2.abs()));
        let mut out = Vec::new();
        for (key, path, offset) in entries {
            if self.trophy_hub.previews.state(key, &path) != previews::PreviewState::Ready {
                continue;
            }
            let Some((r, lit)) = adv_carousel_item_rect(offset) else {
                continue;
            };
            out.push((
                key,
                path,
                (ox + r.0 * s, oy + r.1 * s, r.2 * s, r.3 * s),
                clip,
                lit,
            ));
        }
        out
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

    /// Updates the Advanced DHC OS 3D preview worker cache for the visible carousel items.
    fn update_trophy_hub_previews(&mut self, gpu: &Gpu, dt: f32) {
        if !self.advanced_ui() || self.trophy_hub.room_edit.is_some() {
            return;
        }
        let entries = self.adv_carousel_entries();
        let mut want = Vec::with_capacity(entries.len());
        let mut live = None;
        // Queue the centered item first so it loads before neighbors.
        let mut ordered = entries;
        ordered.sort_by(|a, b| a.2.abs().total_cmp(&b.2.abs()));
        for (i, (key, path, _)) in ordered.into_iter().enumerate() {
            if i == 0 {
                live = Some(key);
            }
            want.push((key, path));
        }
        self.trophy_hub.previews.update(gpu, dt, &want, live);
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

        let is_dhc = self.terminal_style();
        let advanced = self.advanced_ui() && self.trophy_hub.room_edit.is_none();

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

        if inside(self.cursor, hub_back_btn(is_dhc)) {
            self.leave_trophy_hub();
            return;
        }
        if inside(self.cursor, TAB_ROOMS_RECT) {
            self.trophy_hub.tab = HubTab::Rooms;
            self.trophy_hub.room_edit = None;
            return;
        }
        if inside(self.cursor, TAB_ARCHIVE_RECT) {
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

    fn step_carousel(&mut self, delta: isize) {
        let Some(col) = self.trophy_hub.collection.as_ref() else {
            return;
        };
        match self.trophy_hub.tab {
            HubTab::Archive => {
                if col.archive.is_empty() {
                    return;
                }
                let next = (self.trophy_hub.archive_cursor as isize + delta)
                    .clamp(0, col.archive.len() as isize - 1) as usize;
                if next != self.trophy_hub.archive_cursor {
                    self.trophy_hub.archive_cursor = next;
                    self.trophy_hub.carousel_slide = delta.signum() as f32 * 0.45;
                }
            }
            HubTab::Rooms => {
                if col.rooms.is_empty() {
                    return;
                }
                let next = (self.trophy_hub.rooms_cursor as isize + delta)
                    .clamp(0, col.rooms.len() as isize - 1) as usize;
                if next != self.trophy_hub.rooms_cursor {
                    self.trophy_hub.rooms_cursor = next;
                    self.trophy_hub.room_preview_slot = None;
                    self.trophy_hub.room_dino_scroll = 0;
                    self.trophy_hub.carousel_slide = delta.signum() as f32 * 0.45;
                }
            }
        }
    }

    fn update_advanced_carousel_input(&mut self, input: &Input, drag_rows: isize) {
        let (s, ox, oy) = self.canvas();
        let canvas_pt = |p: (f32, f32)| ((p.0 - ox) / s, (p.1 - oy) / s);

        // Horizontal finger swipe on the 3D carousel (Android).
        for f in &input.lifted {
            let start = canvas_pt(f.start);
            if !inside(Some(start), ADV_CAROUSEL_PANEL) {
                continue;
            }
            let dx = f.at.0 - f.start.0;
            let dy = f.at.1 - f.start.1;
            if dx.abs() > CAROUSEL_SWIPE_PX * s && dx.abs() >= dy.abs() * 1.4 {
                self.step_carousel(if dx < 0.0 { 1 } else { -1 });
                return;
            }
        }

        if input.pressed(KeyCode::ArrowLeft) {
            self.step_carousel(-1);
        } else if input.pressed(KeyCode::ArrowRight) {
            self.step_carousel(1);
        }

        // Scroll wheel over the carousel cycles items; over the right panel scrolls dino list.
        if input.scroll.abs() > 0.5 && inside(self.cursor, ADV_CAROUSEL_PANEL) {
            self.step_carousel(if input.scroll > 0.0 { -1 } else { 1 });
        } else if drag_rows != 0
            && self.trophy_hub.tab == HubTab::Rooms
            && inside(self.cursor, ADV_INFO_PANEL)
        {
            self.scroll_adv_room_dino_list(drag_rows);
        }

        if !input.clicked {
            return;
        }

        if inside(self.cursor, hub_back_btn(true)) {
            self.leave_trophy_hub();
            return;
        }
        if inside(self.cursor, TAB_ROOMS_RECT) {
            self.trophy_hub.tab = HubTab::Rooms;
            self.trophy_hub.room_edit = None;
            self.trophy_hub.carousel_slide = 0.0;
            return;
        }
        if inside(self.cursor, TAB_ARCHIVE_RECT) {
            self.trophy_hub.tab = HubTab::Archive;
            self.trophy_hub.room_edit = None;
            self.trophy_hub.carousel_slide = 0.0;
            return;
        }

        if inside(self.cursor, ADV_PREV_BTN) {
            self.step_carousel(-1);
            return;
        }
        if inside(self.cursor, ADV_NEXT_BTN) {
            self.step_carousel(1);
            return;
        }
        // Clicking peeking left/right neighbor boxes cycles the carousel.
        if let Some((left_r, _)) = adv_carousel_item_rect(-1.0) {
            if inside(self.cursor, left_r) && inside(self.cursor, ADV_CAROUSEL_PANEL) {
                self.step_carousel(-1);
                return;
            }
        }
        if let Some((right_r, _)) = adv_carousel_item_rect(1.0) {
            if inside(self.cursor, right_r) && inside(self.cursor, ADV_CAROUSEL_PANEL) {
                self.step_carousel(1);
                return;
            }
        }

        match self.trophy_hub.tab {
            HubTab::Archive => self.click_advanced_archive(),
            HubTab::Rooms => self.click_advanced_rooms(),
        }
    }

    fn click_advanced_archive(&mut self) {
        let Some(col) = self.trophy_hub.collection.as_ref() else {
            return;
        };
        if col.archive.is_empty() {
            return;
        }
        let idx = self.trophy_hub.archive_cursor.min(col.archive.len() - 1);
        if inside(self.cursor, ADV_ARCH_MOVE_BTN) {
            self.trophy_hub.modal = Some(HubModal::PickRoom {
                source: MoveSource::Archive { index: idx },
                scroll: 0,
            });
        } else if inside(self.cursor, ADV_ARCH_SWAP_BTN) {
            let first_room = col.rooms.first().map(|rm| rm.id);
            self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                source: TrophySource::Archive { index: idx },
                selected_room: first_room,
                scroll: 0,
            });
        } else if inside(self.cursor, ADV_ARCH_DELETE_BTN) {
            self.trophy_hub.modal = Some(HubModal::ConfirmDeleteTrophy {
                target: DeleteTarget::Archive { index: idx },
            });
        }
    }

    fn scroll_adv_room_dino_list(&mut self, delta: isize) {
        let count = self
            .trophy_hub
            .collection
            .as_ref()
            .and_then(|c| c.rooms.get(self.trophy_hub.rooms_cursor))
            .map_or(0, |r| r.occupied_count());
        let max_s = count.saturating_sub(ADV_DINO_VISIBLE_ROWS);
        let cur = self.trophy_hub.room_dino_scroll;
        self.trophy_hub.room_dino_scroll = (cur as isize + delta).clamp(0, max_s as isize) as usize;
    }

    fn click_advanced_rooms(&mut self) {
        if inside(self.cursor, ADV_NEW_ROOM_BTN) {
            self.action_create_room();
            if let Some(col) = self.trophy_hub.collection.as_ref() {
                if !col.rooms.is_empty() {
                    self.trophy_hub.rooms_cursor = col.rooms.len() - 1;
                    self.trophy_hub.room_preview_slot = None;
                    self.trophy_hub.room_dino_scroll = 0;
                }
            }
            return;
        }
        let Some((room_id, room_name, occ_slots, can_delete)) =
            self.trophy_hub.collection.as_ref().and_then(|c| {
                let rm = c.rooms.get(self.trophy_hub.rooms_cursor)?;
                let slots = self.room_occupied_slots(rm);
                Some((rm.id, rm.name.clone(), slots, c.rooms.len() > 1))
            })
        else {
            return;
        };

        if inside(self.cursor, ADV_ROOM_VIEW_BTN) {
            self.enter_trophy_room_3d(room_id);
            return;
        }
        if inside(self.cursor, ADV_ROOM_EDIT_BTN) {
            self.trophy_hub.room_edit = Some(RoomEditState { room_id, scroll: 0 });
            return;
        }
        if inside(self.cursor, ADV_ROOM_RENAME_BTN) {
            self.trophy_hub.modal = Some(HubModal::RenameRoom {
                room_id,
                draft: room_name,
            });
            return;
        }
        if can_delete && inside(self.cursor, ADV_ROOM_DELETE_BTN) {
            self.trophy_hub.modal = Some(HubModal::ConfirmDeleteRoom {
                room_id,
                count: occ_slots.len(),
            });
            return;
        }

        let max_s = occ_slots.len().saturating_sub(ADV_DINO_VISIBLE_ROWS);
        if max_s > 0 {
            if inside(self.cursor, ADV_DINO_UP_BTN) {
                self.trophy_hub.room_dino_scroll =
                    self.trophy_hub.room_dino_scroll.saturating_sub(1);
                return;
            }
            if inside(self.cursor, ADV_DINO_DOWN_BTN) {
                self.trophy_hub.room_dino_scroll =
                    (self.trophy_hub.room_dino_scroll + 1).min(max_s);
                return;
            }
        }
        let first = self.trophy_hub.room_dino_scroll.min(max_s);
        for (row, &(slot, _)) in occ_slots
            .iter()
            .skip(first)
            .take(ADV_DINO_VISIBLE_ROWS)
            .enumerate()
        {
            if inside(self.cursor, adv_dino_row_rect(row)) {
                self.trophy_hub.room_preview_slot = Some(slot);
                return;
            }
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

    fn update_trophy_hub_modal(&mut self, modal: HubModal, input: &Input, drag_rows: isize) {
        if input.pressed(KeyCode::Escape) {
            self.trophy_hub.modal = None;
            return;
        }
        match modal {
            HubModal::RoomChoice { room_id } => {
                if !input.clicked {
                    return;
                }
                let can_delete = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .is_some_and(|c| c.rooms.len() > 1);
                for (r, label, _) in room_choice_buttons(can_delete) {
                    if inside(self.cursor, r) {
                        match label {
                            "View" => {
                                self.trophy_hub.modal = None;
                                self.enter_trophy_room_3d(room_id);
                            }
                            "Edit" => {
                                self.trophy_hub.modal = None;
                                self.trophy_hub.room_edit =
                                    Some(RoomEditState { room_id, scroll: 0 });
                            }
                            "Rename" => {
                                let draft = self
                                    .trophy_hub
                                    .collection
                                    .as_ref()
                                    .and_then(|c| c.room(room_id))
                                    .map(|rm| rm.name.clone())
                                    .unwrap_or_default();
                                self.trophy_hub.modal =
                                    Some(HubModal::RenameRoom { room_id, draft });
                            }
                            "Delete Room" => {
                                let count = self
                                    .trophy_hub
                                    .collection
                                    .as_ref()
                                    .and_then(|c| c.room(room_id))
                                    .map_or(0, |rm| rm.occupied_count());
                                self.trophy_hub.modal =
                                    Some(HubModal::ConfirmDeleteRoom { room_id, count });
                            }
                            _ => self.trophy_hub.modal = None,
                        }
                        return;
                    }
                }
                if !inside(self.cursor, room_choice_rect()) {
                    self.trophy_hub.modal = None;
                }
            }
            HubModal::RenameRoom { room_id, mut draft } => {
                let mut changed = false;
                for ch in input.typed.chars() {
                    if draft.chars().count() < MAX_ROOM_NAME_LEN
                        && (ch.is_ascii_graphic() || ch == ' ')
                    {
                        draft.push(ch);
                        changed = true;
                    }
                }
                if input.pressed(KeyCode::Backspace) && draft.pop().is_some() {
                    changed = true;
                }
                let (save_r, cancel_r) = rename_buttons();
                if input.pressed(KeyCode::Enter) || (input.clicked && inside(self.cursor, save_r)) {
                    self.action_rename_room(room_id, draft);
                    return;
                }
                if input.clicked && inside(self.cursor, cancel_r) {
                    self.trophy_hub.modal = None;
                    return;
                }
                if changed || input.clicked {
                    self.trophy_hub.modal = Some(HubModal::RenameRoom { room_id, draft });
                }
            }
            HubModal::ConfirmDeleteRoom { room_id, count } => {
                if !input.clicked {
                    return;
                }
                let (confirm_r, cancel_r) = confirm_buttons();
                if inside(self.cursor, confirm_r) {
                    self.action_delete_room(room_id, count);
                } else if inside(self.cursor, cancel_r)
                    || !inside(self.cursor, confirm_modal_rect())
                {
                    self.trophy_hub.modal = None;
                }
            }
            HubModal::ArchiveDetail { archive_index } => {
                if !input.clicked {
                    return;
                }
                for (r, label, _) in archive_detail_buttons() {
                    if inside(self.cursor, r) {
                        match label {
                            "Move to Trophy Room" => {
                                self.trophy_hub.modal = Some(HubModal::PickRoom {
                                    source: MoveSource::Archive {
                                        index: archive_index,
                                    },
                                    scroll: 0,
                                });
                            }
                            "Swap With" => {
                                let first_room = self
                                    .trophy_hub
                                    .collection
                                    .as_ref()
                                    .and_then(|c| c.rooms.first().map(|rm| rm.id));
                                self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                                    source: TrophySource::Archive {
                                        index: archive_index,
                                    },
                                    selected_room: first_room,
                                    scroll: 0,
                                });
                            }
                            "Delete" => {
                                self.trophy_hub.modal = Some(HubModal::ConfirmDeleteTrophy {
                                    target: DeleteTarget::Archive {
                                        index: archive_index,
                                    },
                                });
                            }
                            _ => self.trophy_hub.modal = None,
                        }
                        return;
                    }
                }
                if !inside(self.cursor, detail_modal_rect()) {
                    self.trophy_hub.modal = None;
                }
            }
            HubModal::RoomTrophyActions { room_id, slot } => {
                if !input.clicked {
                    return;
                }
                for (r, label, _) in room_trophy_buttons() {
                    if inside(self.cursor, r) {
                        match label {
                            "Move to Archive" => self.action_move_room_to_archive(room_id, slot),
                            "Move to Room" => {
                                self.trophy_hub.modal = Some(HubModal::PickRoom {
                                    source: MoveSource::Room { room_id, slot },
                                    scroll: 0,
                                });
                            }
                            "Swap With" => {
                                let other_room =
                                    self.trophy_hub.collection.as_ref().and_then(|c| {
                                        c.rooms
                                            .iter()
                                            .find(|rm| rm.id != room_id)
                                            .or_else(|| c.rooms.first())
                                            .map(|rm| rm.id)
                                    });
                                self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                                    source: TrophySource::Room { room_id, slot },
                                    selected_room: other_room,
                                    scroll: 0,
                                });
                            }
                            "Delete" => {
                                self.trophy_hub.modal = Some(HubModal::ConfirmDeleteTrophy {
                                    target: DeleteTarget::Room { room_id, slot },
                                });
                            }
                            _ => self.trophy_hub.modal = None,
                        }
                        return;
                    }
                }
                if !inside(self.cursor, detail_modal_rect()) {
                    self.trophy_hub.modal = None;
                }
            }
            HubModal::PickRoom { source, mut scroll } => {
                let rooms: Vec<(RoomId, String)> = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .map(|c| {
                        c.rooms
                            .iter()
                            .filter(|r| match source {
                                MoveSource::Archive { .. } => true,
                                MoveSource::Room { room_id, .. } => r.id != room_id,
                            })
                            .map(|r| (r.id, r.name.clone()))
                            .collect()
                    })
                    .unwrap_or_default();
                let max_s = rooms.len().saturating_sub(PICKER_VISIBLE_ROWS);
                if drag_rows != 0 {
                    scroll = (scroll as isize + drag_rows).clamp(0, max_s as isize) as usize;
                    self.trophy_hub.modal = Some(HubModal::PickRoom { source, scroll });
                }
                if !input.clicked {
                    return;
                }
                let (up_r, dn_r) = picker_scroll_buttons();
                if max_s > 0 && inside(self.cursor, up_r) {
                    self.trophy_hub.modal = Some(HubModal::PickRoom {
                        source,
                        scroll: scroll.saturating_sub(1),
                    });
                    return;
                }
                if max_s > 0 && inside(self.cursor, dn_r) {
                    self.trophy_hub.modal = Some(HubModal::PickRoom {
                        source,
                        scroll: (scroll + 1).min(max_s),
                    });
                    return;
                }
                if inside(self.cursor, picker_cancel_rect()) {
                    self.trophy_hub.modal = None;
                    return;
                }
                if inside(self.cursor, picker_create_rect()) {
                    self.action_create_room_and_move(source);
                    return;
                }
                for (row, &(target_room_id, _)) in rooms
                    .iter()
                    .skip(scroll.min(max_s))
                    .take(PICKER_VISIBLE_ROWS)
                    .enumerate()
                {
                    if inside(self.cursor, picker_row_rect(row)) {
                        self.action_move_to_room(source, target_room_id);
                        return;
                    }
                }
                if !inside(self.cursor, picker_modal_rect()) {
                    self.trophy_hub.modal = None;
                }
            }
            HubModal::PickSwapTarget {
                source,
                selected_room,
                mut scroll,
            } => {
                let targets = self.swap_candidates(source, selected_room);
                let max_s = targets.len().saturating_sub(PICKER_VISIBLE_ROWS);
                if drag_rows != 0 {
                    scroll = (scroll as isize + drag_rows).clamp(0, max_s as isize) as usize;
                    self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                        source,
                        selected_room,
                        scroll,
                    });
                }
                if !input.clicked {
                    return;
                }
                let (up_r, dn_r) = picker_scroll_buttons();
                if max_s > 0 && inside(self.cursor, up_r) {
                    self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                        source,
                        selected_room,
                        scroll: scroll.saturating_sub(1),
                    });
                    return;
                }
                if max_s > 0 && inside(self.cursor, dn_r) {
                    self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                        source,
                        selected_room,
                        scroll: (scroll + 1).min(max_s),
                    });
                    return;
                }
                if inside(self.cursor, picker_cancel_rect()) {
                    self.trophy_hub.modal = None;
                    return;
                }
                // Tab pills along top of swap picker (rooms + Archive when swapping from a room).
                let tabs = self.swap_tab_options(source);
                for (i, tab_opt) in tabs.iter().take(5).enumerate() {
                    if inside(self.cursor, swap_tab_rect(i)) {
                        self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                            source,
                            selected_room: *tab_opt,
                            scroll: 0,
                        });
                        return;
                    }
                }
                for (row, &candidate) in targets
                    .iter()
                    .skip(scroll.min(max_s))
                    .take(PICKER_VISIBLE_ROWS)
                    .enumerate()
                {
                    if inside(self.cursor, picker_row_rect(row)) {
                        self.action_swap(source, candidate);
                        return;
                    }
                }
                if !inside(self.cursor, picker_modal_rect()) {
                    self.trophy_hub.modal = None;
                }
            }
            HubModal::ConfirmDeleteTrophy { target } => {
                if !input.clicked {
                    return;
                }
                let (confirm_r, cancel_r) = confirm_buttons();
                if inside(self.cursor, confirm_r) {
                    self.action_delete_trophy(target);
                } else if inside(self.cursor, cancel_r)
                    || !inside(self.cursor, confirm_modal_rect())
                {
                    self.trophy_hub.modal = None;
                }
            }
        }
    }

    /// Tabs shown at top of the Swap picker.
    pub(super) fn swap_tab_options(&self, source: TrophySource) -> Vec<Option<RoomId>> {
        let mut out: Vec<Option<RoomId>> = self
            .trophy_hub
            .collection
            .as_ref()
            .map(|c| c.rooms.iter().map(|r| Some(r.id)).collect())
            .unwrap_or_default();
        if matches!(source, TrophySource::Room { .. }) {
            out.push(None);
        }
        out
    }

    /// Occupied swap targets under `selected_room` (`None` = Archive).
    pub(super) fn swap_candidates(
        &self,
        source: TrophySource,
        selected_room: Option<RoomId>,
    ) -> Vec<TrophySource> {
        let Some(col) = self.trophy_hub.collection.as_ref() else {
            return Vec::new();
        };
        match selected_room {
            Some(room_id) => col
                .room(room_id)
                .map(|r| {
                    r.trophies
                        .iter()
                        .enumerate()
                        .filter_map(|(slot, t)| {
                            let cand = TrophySource::Room { room_id, slot };
                            (t.is_some() && cand != source).then_some(cand)
                        })
                        .collect()
                })
                .unwrap_or_default(),
            None => (0..col.archive.len())
                .map(|index| TrophySource::Archive { index })
                .collect(),
        }
    }

    // -----------------------------------------------------------------------
    // Collection actions (mutating + persisting)
    // -----------------------------------------------------------------------

    fn action_create_room(&mut self) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        match col.create_room(None) {
            Ok(id) => {
                let name = col
                    .room(id)
                    .map(|r| r.name.clone())
                    .unwrap_or_else(|| format!("Trophy Room #{id}"));
                self.trophy_hub
                    .set_info(trf(Key::TrophyArchiveCreatedRoom, &[&name]));
                self.trophy_hub.clamp_cursors();
                self.save_trophy_hub();
            }
            Err(e) => self.trophy_hub.set_err(e.to_string()),
        }
    }

    fn action_rename_room(&mut self, room_id: RoomId, new_name: String) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        match col.rename_room(room_id, new_name) {
            Ok(()) => {
                let name = col
                    .room(room_id)
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
                self.trophy_hub.modal = None;
                self.trophy_hub
                    .set_info(trf(Key::TrophyArchiveRenamedRoom, &[&name]));
                self.save_trophy_hub();
            }
            Err(e) => self.trophy_hub.set_err(e.to_string()),
        }
    }

    fn action_delete_room(&mut self, room_id: RoomId, count: usize) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        let policy = if count > 0 {
            DeleteRoomPolicy::MoveContentsToArchive
        } else {
            DeleteRoomPolicy::RequireEmpty
        };
        match col.delete_room(room_id, policy) {
            Ok(moved) => {
                self.trophy_hub.modal = None;
                if self
                    .trophy_hub
                    .room_edit
                    .is_some_and(|e| e.room_id == room_id)
                {
                    self.trophy_hub.room_edit = None;
                }
                self.trophy_hub.room_preview_slot = None;
                self.trophy_hub.previews.clear();
                self.trophy_hub.clamp_cursors();
                if moved > 0 {
                    self.trophy_hub
                        .set_info(trf(Key::TrophyArchiveDeletedRoomMoved, &[&moved]));
                } else {
                    self.trophy_hub.set_info(tr(Key::TrophyArchiveDeletedRoom));
                }
                self.save_trophy_hub();
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }

    fn action_move_room_to_archive(&mut self, room_id: RoomId, slot: usize) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        match col.move_room_to_archive(room_id, slot) {
            Ok(_) => {
                let msg = trf(
                    Key::TrophyArchiveMovedToArchive,
                    &[&col.archive.len(), &col.archive.cap()],
                );
                self.trophy_hub.modal = None;
                self.trophy_hub.room_preview_slot = None;
                self.trophy_hub.previews.clear();
                self.trophy_hub.clamp_cursors();
                self.trophy_hub.set_info(msg);
                self.save_trophy_hub();
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }

    fn action_move_to_room(&mut self, source: MoveSource, target_room_id: RoomId) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        let Some(slot) = col.room(target_room_id).and_then(|r| r.first_empty_slot()) else {
            self.trophy_hub.set_err(tr(Key::TrophyArchiveThatRoomFull));
            self.trophy_hub.modal = None;
            return;
        };
        let res = match source {
            MoveSource::Archive { index } => col.move_archive_to_room(index, target_room_id, slot),
            MoveSource::Room {
                room_id,
                slot: from_slot,
            } => col.move_room_to_room(room_id, from_slot, target_room_id, slot),
        };
        match res {
            Ok(()) => {
                let name = col
                    .room(target_room_id)
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
                self.trophy_hub.modal = None;
                self.trophy_hub.room_preview_slot = None;
                self.trophy_hub.previews.clear();
                self.trophy_hub.clamp_cursors();
                self.trophy_hub
                    .set_info(trf(Key::TrophyArchiveMovedToRoom, &[&name]));
                self.save_trophy_hub();
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }

    fn action_create_room_and_move(&mut self, source: MoveSource) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        match col.create_room(None) {
            Ok(new_id) => {
                self.action_move_to_room(source, new_id);
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }

    fn action_swap(&mut self, source: TrophySource, target: TrophySource) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        let res = match (source, target) {
            (src, TrophySource::Room { room_id, slot }) => col.swap_with(src, room_id, slot),
            (TrophySource::Room { room_id, slot }, arch @ TrophySource::Archive { .. }) => {
                col.swap_with(arch, room_id, slot)
            }
            (TrophySource::Archive { .. }, TrophySource::Archive { .. }) => {
                Err(TrophyError::UnsupportedOnPlatform)
            }
        };
        match res {
            Ok(()) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.previews.clear();
                self.trophy_hub.clamp_cursors();
                self.trophy_hub.set_info(tr(Key::TrophyArchiveSwapped));
                self.save_trophy_hub();
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }

    fn action_delete_trophy(&mut self, target: DeleteTarget) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        let res = match target {
            DeleteTarget::Archive { index } => col.delete_from_archive(index).map(|_| ()),
            DeleteTarget::Room { room_id, slot } => col.delete_from_room(room_id, slot).map(|_| ()),
        };
        match res {
            Ok(()) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.room_preview_slot = None;
                self.trophy_hub.previews.clear();
                self.trophy_hub.clamp_cursors();
                self.trophy_hub
                    .set_info(tr(Key::TrophyArchiveTrophyDeleted));
                self.save_trophy_hub();
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use c2_core::trophy_collection::{TrophyPlatform, ARCHIVE_CAP_PC_ANDROID};

    fn sample_trophy(ctype: i32, score: i32) -> Trophy {
        Trophy {
            ctype,
            weapon: 1,
            phase: 0,
            height: 200,
            weight: 1000,
            score,
            date: (2026 << 20) | (12 << 10) | 25,
            time: (14 << 10) | 30,
            scale: 1.0,
            range: 42.5,
            reserved: [0; 4],
        }
    }

    #[test]
    fn header_and_unit_formatting_match_classic_style() {
        assert_eq!(
            archive_header_text(42, ARCHIVE_CAP_PC_ANDROID),
            "Archive - 42 / 200"
        );
        assert_eq!(room_slot_text(12, ROOM_SLOTS), "12 / 24");

        let (wm, lm) = format_weight_length(2.5, 8.0, 1.0, false);
        assert_eq!(wm, "2.50 T");
        assert_eq!(lm, "8.00 m");

        let (wu, lu) = format_weight_length(0.907, 0.3, 1.0, true);
        assert_eq!(wu, "1.00 t");
        assert_eq!(lu, "1.00 ft");

        let (dm, tm) = format_date_time((2026 << 20) | (12 << 10) | 5, (9 << 10) | 7, false);
        assert_eq!(dm, "5.12.2026");
        assert_eq!(tm, "9:07");

        let (du, _) = format_date_time((2026 << 20) | (12 << 10) | 5, (9 << 10) | 7, true);
        assert_eq!(du, "12.5.2026");
    }

    #[test]
    fn collection_hub_flows_create_rename_move_swap_and_delete() {
        let mut col = TrophyCollection::new(TrophyPlatform::Pc);
        let t1 = sample_trophy(1, 100);
        let t2 = sample_trophy(2, 250);
        assert!(col.archive.push(t1).is_ok());
        assert!(col.archive.push(t2).is_ok());

        // Move archive trophy into a newly created room.
        let r2 = match col.create_room(None) {
            Ok(id) => id,
            Err(e) => panic!("create_room failed: {e}"),
        };
        assert_eq!(col.rename_room(r2, "North Hall".to_owned()), Ok(()));
        assert_eq!(col.move_archive_to_room(0, r2, 0), Ok(()));
        assert_eq!(col.room(r2).and_then(|r| r.trophies[0]), Some(t1));
        assert_eq!(col.archive.trophies, vec![t2]);

        // Atomic swap archive <-> room.
        assert_eq!(
            col.swap_with(TrophySource::Archive { index: 0 }, r2, 0),
            Ok(())
        );
        assert_eq!(col.room(r2).and_then(|r| r.trophies[0]), Some(t2));
        assert_eq!(col.archive.trophies, vec![t1]);

        // Delete from archive.
        assert_eq!(col.delete_from_archive(0), Ok(t1));
        assert!(col.archive.is_empty());

        // Delete non-empty room moving contents to archive.
        assert_eq!(
            col.delete_room(r2, DeleteRoomPolicy::MoveContentsToArchive),
            Ok(1)
        );
        assert_eq!(col.archive.trophies, vec![t2]);
        assert!(col.room(r2).is_none());
    }

    #[test]
    fn wants_text_only_when_renaming_room() {
        let mut st = TrophyHubState::default();
        assert!(!st.wants_text());
        st.modal = Some(HubModal::RoomChoice { room_id: 1 });
        assert!(!st.wants_text());
        st.modal = Some(HubModal::RenameRoom {
            room_id: 1,
            draft: "Trophy Room #1".to_owned(),
        });
        assert!(st.wants_text());
    }

    #[test]
    fn skin_tokens_resolve_registry_alias_variant_and_fallback() {
        let tokens = TrophySkinTokens {
            registry: vec![(0xAA11, 7), (0xBB22, 9)],
            variants: vec![(0xCC33, 12)],
        };

        // Registry token takes precedence.
        let mut reg = sample_trophy(2, 100);
        reg.set_registry_token(0xAA11);
        assert_eq!(tokens.resolve_ctype(&reg), Some(7));

        // Registry alias resolves to owning character index.
        let mut alias = sample_trophy(2, 100);
        alias.set_registry_token(0xBB22);
        assert_eq!(tokens.resolve_ctype(&alias), Some(9));

        // Legacy VARIANTS.TOML token resolves to member character index.
        let mut var = sample_trophy(2, 100);
        var.set_variant_token(0xCC33);
        assert_eq!(tokens.resolve_ctype(&var), Some(12));

        // No token falls back to raw ctype.
        let plain = sample_trophy(5, 100);
        assert_eq!(tokens.resolve_ctype(&plain), Some(5));

        // Empty / invalid ctype returns None.
        let empty = sample_trophy(0, 0);
        assert_eq!(tokens.resolve_ctype(&empty), None);
    }

    #[test]
    fn dhc_theme_respects_recipe_overrides_and_theme_rotation() {
        use c2_formats::dhc_theme::{self as slots, Theme};
        let classic = draw::HubTheme::classic();

        palette::set_overrides(Theme::default());
        palette::set_theme(0);
        let green = draw::HubTheme::dhc();

        let mut custom = Theme::default();
        if let Some(i) = slots::find("hi") {
            custom.set(i, Some([255, 64, 32]));
        }
        if let Some(i) = slots::find("panel") {
            custom.set(i, Some([10, 20, 40]));
        }
        palette::set_overrides(custom);
        let overridden = draw::HubTheme::dhc();
        assert_ne!(overridden.heading, green.heading);
        assert!((overridden.heading[0] - 1.0).abs() < 0.01);
        assert!((overridden.panel_bg[2] - 40.0 / 255.0).abs() < 0.01);

        // Classic palette is never affected by DHC overrides.
        assert_eq!(draw::HubTheme::classic().heading, classic.heading);

        // Reset global palette state.
        palette::set_overrides(Theme::default());
        palette::set_theme(0);
    }

    #[test]
    fn advanced_carousel_geometry_clips_neighbors_and_centers_active() {
        let Some((center, c_lit)) = adv_carousel_item_rect(0.0) else {
            panic!("center item missing");
        };
        assert_eq!(center, ADV_CENTRE_BOX);
        assert!((c_lit - 1.0).abs() < 1e-4);

        let Some((left, l_lit)) = adv_carousel_item_rect(-1.0) else {
            panic!("left neighbor missing");
        };
        let Some((right, r_lit)) = adv_carousel_item_rect(1.0) else {
            panic!("right neighbor missing");
        };
        assert!(left.0 < center.0);
        assert!(right.0 > center.0);
        assert!(left.2 < center.2 && right.2 < center.2);
        assert!((l_lit - 0.35).abs() < 1e-4);
        assert!((r_lit - 0.35).abs() < 1e-4);

        assert!(adv_carousel_item_rect(-2.0).is_none());
        assert!(adv_carousel_item_rect(2.0).is_none());
    }
}
