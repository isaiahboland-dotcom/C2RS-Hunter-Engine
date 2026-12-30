//! Vanilla (`!terminal_style()`) Multi-Trophy Room & Trophy Archive screens.
//!
//! Uses the blurred `OPT_ON.TGA` backdrop and scaled `TROPHY_G.TGA` plaque
//! frames from [`crate::menu::vanilla_assets`]. Never alters DHC OS Standard
//! or Advanced views, and falls back to the classic Trophy Hub whenever
//! `OPT_ON.TGA` is unavailable.
//!
//! All mutations go exclusively through [`Menu::change_trophies`].

use super::super::vanilla_assets::{OPT_ARCHIVE_BTN, OPT_BACK_BTN, OPT_RIGHT_TALL, OPT_UPPER_LEFT};
use super::draw::HubTheme;
use super::*;

// ---------------------------------------------------------------------------
// Layout constants (800x600 canvas, strictly inside shared OPT_* bounds)
// ---------------------------------------------------------------------------

// Rooms screen: upper-left room selector.
pub(super) const ROOM_PREV_BTN: Rect = (56.0, 88.0, 34.0, 34.0);
pub(super) const ROOM_NEXT_BTN: Rect = (330.0, 88.0, 34.0, 34.0);
pub(super) const ROOM_BAR_RECT: Rect = (64.0, 194.0, 292.0, 16.0);
pub(super) const ROOM_UPPER_CREATE_BTN: Rect = (78.0, 182.0, 264.0, 40.0);

// Rooms screen: lower-left actions.
pub(super) const ROOM_ACT_VIEW: Rect = (60.0, 364.0, 144.0, 38.0);
pub(super) const ROOM_ACT_EDIT: Rect = (216.0, 364.0, 144.0, 38.0);
pub(super) const ROOM_ACT_RENAME: Rect = (60.0, 414.0, 144.0, 38.0);
pub(super) const ROOM_ACT_SET_ACTIVE: Rect = (216.0, 414.0, 144.0, 38.0);
pub(super) const ROOM_ACT_DELETE: Rect = (118.0, 468.0, 184.0, 38.0);
pub(super) const ROOM_CREATE_BTN: Rect = (68.0, 420.0, 284.0, 48.0);

// Rooms screen: right tall occupied trophy list.
pub(super) const ROOM_LIST_VISIBLE_ROWS: usize = 6;
pub(super) const ROOM_LIST_ROW_H: f32 = 66.0;
pub(super) const ROOM_LIST_UP_BTN: Rect = (722.0, 82.0, 26.0, 24.0);
pub(super) const ROOM_LIST_DOWN_BTN: Rect = (722.0, 510.0, 26.0, 24.0);

pub(super) fn vanilla_room_dino_row(row: usize) -> Rect {
    (
        436.0,
        112.0 + row as f32 * ROOM_LIST_ROW_H,
        312.0,
        ROOM_LIST_ROW_H - 4.0,
    )
}

// Bottom margin waiting badge & notice strip.
pub(super) const VANILLA_WAITING_BTN: Rect = (240.0, 556.0, 220.0, 32.0);
pub(super) const VANILLA_NOTICE_RECT: Rect = (140.0, 556.0, 480.0, 32.0);

// Archive screen: upper-left scrollable list.
pub(super) const ARCH_LIST_VISIBLE_ROWS: usize = 5;
pub(super) const ARCH_LIST_ROW_H: f32 = 26.0;
pub(super) const ARCH_LIST_UP_BTN: Rect = (338.0, 78.0, 26.0, 24.0);
pub(super) const ARCH_LIST_DOWN_BTN: Rect = (338.0, 238.0, 26.0, 24.0);

pub(super) fn vanilla_arch_row(row: usize) -> Rect {
    (
        56.0,
        106.0 + row as f32 * ARCH_LIST_ROW_H,
        308.0,
        ARCH_LIST_ROW_H - 2.0,
    )
}

// Archive screen: lower-left actions.
pub(super) const ARCH_ACT_MOVE: Rect = (68.0, 368.0, 284.0, 42.0);
pub(super) const ARCH_ACT_SWAP: Rect = (68.0, 422.0, 284.0, 42.0);
pub(super) const ARCH_ACT_DELETE: Rect = (68.0, 476.0, 284.0, 42.0);

// Archive screen: right tall portrait.
pub(super) const ARCH_PIC_RECT: Rect = (444.0, 92.0, 296.0, 184.0);

// Warm vanilla colors matching `OPT_ON.TGA`.
const ROW_EVEN: [f32; 4] = [0.10, 0.08, 0.05, 0.78];
const ROW_ODD: [f32; 4] = [0.14, 0.11, 0.07, 0.80];
const ROW_HOVER: [f32; 4] = [0.28, 0.21, 0.12, 0.92];
const ROW_SELECTED: [f32; 4] = [0.38, 0.28, 0.14, 0.96];
const BEVEL_HI: [f32; 4] = [0.62, 0.49, 0.32, 0.85];
const BEVEL_LO: [f32; 4] = [0.06, 0.04, 0.02, 0.92];
const BAR_TRACK: [f32; 4] = [0.05, 0.04, 0.03, 0.90];
const BAR_FILL: [f32; 4] = [0.56, 0.72, 0.38, 0.95];
const BAR_FULL: [f32; 4] = [0.88, 0.60, 0.24, 0.95];
const ACTIVE_GOLD: [f32; 4] = [0.95, 0.80, 0.44, 1.0];
const SCORE_GOLD: [f32; 4] = [0.94, 0.78, 0.42, 1.0];
const ERR_RED: [f32; 4] = [0.96, 0.56, 0.46, 1.0];
const NOTICE_BG: [f32; 4] = [0.08, 0.06, 0.04, 0.88];

impl Menu {
    /// Whether the Trophy Hub is using the vanilla (DHC OS OFF) mode.
    pub(super) fn is_vanilla_trophy_hub(&self) -> bool {
        !self.terminal_style()
    }

    /// Whether the vanilla `OPT_ON.TGA` Trophy Hub UI is active right now.
    pub(super) fn vanilla_hub_active(&self) -> bool {
        self.is_vanilla_trophy_hub() && self.vanilla.opt_blurred.is_some()
    }

    // -----------------------------------------------------------------------
    // Input
    // -----------------------------------------------------------------------

    pub(super) fn update_vanilla_trophy_hub(&mut self, input: &Input, drag_rows: isize) {
        if input.pressed(KeyCode::Escape) {
            self.vanilla_handle_back();
            return;
        }

        if drag_rows != 0 {
            self.vanilla_scroll(drag_rows);
        }

        match self.trophy_hub.tab {
            HubTab::Rooms => self.update_vanilla_rooms_input(input),
            HubTab::Archive => self.update_vanilla_archive_input(input),
        }
    }

    /// Back from Archive returns to Rooms (preserving `rooms_cursor`);
    /// Back from Rooms returns to Main Menu.
    pub(super) fn vanilla_handle_back(&mut self) {
        if !self.trophy_hub.vanilla_back_from_archive() {
            self.leave_trophy_hub();
        }
    }

    fn vanilla_scroll(&mut self, delta: isize) {
        let Some(col) = self.trophy_hub.collection.as_ref() else {
            return;
        };
        match self.trophy_hub.tab {
            HubTab::Rooms => {
                let count = col
                    .rooms
                    .get(self.trophy_hub.rooms_cursor)
                    .map_or(0, |r| r.occupied_count());
                let max_s = count.saturating_sub(ROOM_LIST_VISIBLE_ROWS);
                let cur = self.trophy_hub.room_dino_scroll;
                self.trophy_hub.room_dino_scroll =
                    (cur as isize + delta).clamp(0, max_s as isize) as usize;
            }
            HubTab::Archive => {
                let max_s = col.archive.len().saturating_sub(ARCH_LIST_VISIBLE_ROWS);
                let cur = self.trophy_hub.archive_scroll;
                self.trophy_hub.archive_scroll =
                    (cur as isize + delta).clamp(0, max_s as isize) as usize;
            }
        }
    }

    fn vanilla_step_room(&mut self, delta: isize) {
        let Some(len) = self.trophy_hub.collection.as_ref().map(|c| c.rooms.len()) else {
            return;
        };
        let next = (self.trophy_hub.rooms_cursor as isize + delta).clamp(0, len as isize) as usize;
        if next != self.trophy_hub.rooms_cursor {
            self.trophy_hub.rooms_cursor = next;
            self.trophy_hub.room_dino_scroll = 0;
        }
    }

    fn update_vanilla_rooms_input(&mut self, input: &Input) {
        if input.pressed(KeyCode::ArrowLeft) {
            self.vanilla_step_room(-1);
            return;
        }
        if input.pressed(KeyCode::ArrowRight) {
            self.vanilla_step_room(1);
            return;
        }
        if !input.clicked {
            return;
        }

        // Bottom margin buttons.
        if inside(self.cursor, OPT_BACK_BTN) {
            self.vanilla_handle_back();
            return;
        }
        if self.trophy_hub.waiting() > 0 && inside(self.cursor, VANILLA_WAITING_BTN) {
            self.offer_waiting();
            return;
        }
        if inside(self.cursor, OPT_ARCHIVE_BTN) {
            self.trophy_hub.tab = HubTab::Archive;
            self.trophy_hub.room_edit = None;
            return;
        }

        // Upper-left room cycle arrows.
        if inside(self.cursor, ROOM_PREV_BTN) {
            self.vanilla_step_room(-1);
            return;
        }
        if inside(self.cursor, ROOM_NEXT_BTN) {
            self.vanilla_step_room(1);
            return;
        }

        let Some((room_id, room_name, occ, is_active, rooms_len, occupied_slots)) =
            self.trophy_hub.collection.as_ref().map(|c| {
                let len = c.rooms.len();
                match c.rooms.get(self.trophy_hub.rooms_cursor) {
                    Some(rm) => {
                        let slots: Vec<usize> = rm
                            .trophies
                            .iter()
                            .enumerate()
                            .filter_map(|(s, t)| t.is_some().then_some(s))
                            .collect();
                        (
                            Some(rm.id),
                            rm.name.clone(),
                            rm.occupied_count(),
                            rm.id == c.active_room_id,
                            len,
                            slots,
                        )
                    }
                    None => (None, String::new(), 0, false, len, Vec::new()),
                }
            })
        else {
            return;
        };

        // Blank "next" room slot.
        let Some(room_id) = room_id else {
            if inside(self.cursor, ROOM_CREATE_BTN) || inside(self.cursor, ROOM_UPPER_CREATE_BTN) {
                self.trophy_hub.modal = Some(HubModal::CreateRoom {
                    draft: String::new(),
                });
            }
            return;
        };

        // Lower-left room action buttons.
        if inside(self.cursor, ROOM_ACT_VIEW) {
            self.enter_trophy_room_3d(room_id);
            return;
        }
        if inside(self.cursor, ROOM_ACT_EDIT) {
            self.trophy_hub.room_edit = Some(RoomEditState { room_id, scroll: 0 });
            if let Some(&first_slot) = occupied_slots.first() {
                self.trophy_hub.modal = Some(HubModal::RoomTrophyActions {
                    room_id,
                    slot: first_slot,
                });
            } else {
                self.trophy_hub.set_info(tr(Key::TrophyArchiveRoomEmpty));
            }
            return;
        }
        if inside(self.cursor, ROOM_ACT_RENAME) {
            self.trophy_hub.modal = Some(HubModal::RenameRoom {
                room_id,
                draft: room_name,
            });
            return;
        }
        if !is_active && inside(self.cursor, ROOM_ACT_SET_ACTIVE) {
            if self
                .change_trophies(|col| col.set_active_room(room_id))
                .is_some()
            {
                let name = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .and_then(|c| c.room(room_id))
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
                self.trophy_hub.set_info(format!("Active room: {name}"));
            }
            return;
        }
        if rooms_len > 1 && inside(self.cursor, ROOM_ACT_DELETE) {
            self.trophy_hub.modal = Some(HubModal::ConfirmDeleteRoom {
                room_id,
                count: occ,
            });
            return;
        }

        // Right tall occupied trophy list.
        let max_s = occupied_slots.len().saturating_sub(ROOM_LIST_VISIBLE_ROWS);
        if max_s > 0 {
            if inside(self.cursor, ROOM_LIST_UP_BTN) {
                self.trophy_hub.room_dino_scroll =
                    self.trophy_hub.room_dino_scroll.saturating_sub(1);
                return;
            }
            if inside(self.cursor, ROOM_LIST_DOWN_BTN) {
                self.trophy_hub.room_dino_scroll =
                    (self.trophy_hub.room_dino_scroll + 1).min(max_s);
                return;
            }
        }
        let first = self.trophy_hub.room_dino_scroll.min(max_s);
        for (row, &slot) in occupied_slots
            .iter()
            .skip(first)
            .take(ROOM_LIST_VISIBLE_ROWS)
            .enumerate()
        {
            if inside(self.cursor, vanilla_room_dino_row(row)) {
                self.trophy_hub.modal = Some(HubModal::RoomTrophyActions { room_id, slot });
                return;
            }
        }
    }

    fn update_vanilla_archive_input(&mut self, input: &Input) {
        if !input.clicked {
            return;
        }

        if inside(self.cursor, OPT_BACK_BTN) {
            self.vanilla_handle_back();
            return;
        }

        let Some(arch_len) = self.trophy_hub.collection.as_ref().map(|c| c.archive.len()) else {
            return;
        };
        if arch_len == 0 {
            return;
        }

        let max_s = arch_len.saturating_sub(ARCH_LIST_VISIBLE_ROWS);
        if max_s > 0 {
            if inside(self.cursor, ARCH_LIST_UP_BTN) {
                self.trophy_hub.archive_scroll = self.trophy_hub.archive_scroll.saturating_sub(1);
                return;
            }
            if inside(self.cursor, ARCH_LIST_DOWN_BTN) {
                self.trophy_hub.archive_scroll = (self.trophy_hub.archive_scroll + 1).min(max_s);
                return;
            }
        }

        let first = self.trophy_hub.archive_scroll.min(max_s);
        for row in 0..ARCH_LIST_VISIBLE_ROWS {
            let idx = first + row;
            if idx >= arch_len {
                break;
            }
            if inside(self.cursor, vanilla_arch_row(row)) {
                self.trophy_hub.archive_cursor = idx;
                return;
            }
        }

        let idx = self.trophy_hub.archive_cursor.min(arch_len - 1);
        if inside(self.cursor, ARCH_ACT_MOVE) {
            self.trophy_hub.modal = Some(HubModal::PickRoom {
                source: MoveSource::Archive { index: idx },
                scroll: 0,
            });
            return;
        }
        if inside(self.cursor, ARCH_ACT_SWAP) {
            let first_room = self
                .trophy_hub
                .collection
                .as_ref()
                .and_then(|c| c.rooms.first().map(|r| r.id));
            self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                source: SwapFor::Trophy(TrophySource::Archive { index: idx }),
                selected_room: first_room,
                scroll: 0,
            });
            return;
        }
        if inside(self.cursor, ARCH_ACT_DELETE) {
            self.trophy_hub.modal = Some(HubModal::ConfirmDeleteTrophy {
                target: TrophySource::Archive { index: idx },
            });
        }
    }

    // -----------------------------------------------------------------------
    // Drawing
    // -----------------------------------------------------------------------

    pub(super) fn draw_vanilla_trophy_hub(&self, out: &mut Vec<Sprite>) {
        match self.trophy_hub.tab {
            HubTab::Rooms => self.draw_vanilla_rooms(out),
            HubTab::Archive => self.draw_vanilla_archive(out),
        }

        // Notice strip when a message is present and not covered by a modal.
        if self.trophy_hub.modal.is_none() {
            if let Some((text, is_err)) = &self.trophy_hub.notice {
                let waiting = self.trophy_hub.waiting() > 0;
                if !waiting {
                    self.fill(out, VANILLA_NOTICE_RECT, NOTICE_BG);
                    let col = if *is_err { ERR_RED } else { SAND };
                    self.text(
                        out,
                        VANILLA_NOTICE_RECT.0 + 10.0,
                        VANILLA_NOTICE_RECT.1 + 9.0,
                        12.0,
                        col,
                        &truncate_label(text, 62),
                    );
                }
            }
        }

        // Active modal overlay.
        if let Some(modal) = &self.trophy_hub.modal {
            let theme = HubTheme::classic();
            self.draw_trophy_hub_modal(out, &theme, modal);
            if let Some((why, true)) = &self.trophy_hub.notice {
                self.fill(out, VANILLA_NOTICE_RECT, NOTICE_BG);
                self.text(
                    out,
                    VANILLA_NOTICE_RECT.0 + 10.0,
                    VANILLA_NOTICE_RECT.1 + 9.0,
                    12.0,
                    ERR_RED,
                    &truncate_label(why, 62),
                );
            }
        }
    }

    fn draw_vanilla_rooms(&self, out: &mut Vec<Sprite>) {
        self.draw_vanilla_opt_backdrop(out, "TROPHY ROOM", "ACTIONS", "TROPHIES");

        // Bottom-right ARCHIVE margin button.
        self.draw_vanilla_margin_button(out, OPT_ARCHIVE_BTN, "ARCHIVE");

        // Optional waiting overflow badge in bottom margin center.
        let waiting = self.trophy_hub.waiting();
        if waiting > 0 {
            let label = trf(Key::TrophyArchiveWaitingCount, &[&waiting]);
            self.draw_vanilla_button(out, VANILLA_WAITING_BTN, &label, true, false, false);
        }

        let Some(col) = self.trophy_hub.collection.as_ref() else {
            if let Some(why) = &self.trophy_hub.closed {
                self.text(
                    out,
                    OPT_UPPER_LEFT.0 + 14.0,
                    OPT_UPPER_LEFT.1 + 24.0,
                    13.0,
                    ERR_RED,
                    &truncate_label(why, 38),
                );
            }
            return;
        };

        let rooms_len = col.rooms.len();
        let cursor = self.trophy_hub.rooms_cursor.min(rooms_len);

        // Upper-left: room cycle header.
        self.draw_vanilla_button(out, ROOM_PREV_BTN, "<", false, false, cursor == 0);
        self.draw_vanilla_button(out, ROOM_NEXT_BTN, ">", false, false, cursor >= rooms_len);

        if let Some(room) = col.rooms.get(cursor) {
            let is_active = room.id == col.active_room_id;
            let occ = room.occupied_count();
            let title = truncate_label(&room.name, 20);
            let tw = self.text_width(16.0, &title);
            self.text(out, 210.0 - tw * 0.5, 96.0, 16.0, SAND, &title);

            if is_active {
                let badge = "ACTIVE ROOM";
                let bw = self.text_width(12.0, badge);
                self.text(out, 210.0 - bw * 0.5, 134.0, 12.0, ACTIVE_GOLD, badge);
            }

            let count_txt = room_slot_text(occ, ROOM_SLOTS);
            let cw = self.text_width(15.0, &count_txt);
            self.text(out, 210.0 - cw * 0.5, 162.0, 15.0, TEXT, &count_txt);

            // Occupancy bar.
            self.fill(out, ROOM_BAR_RECT, BAR_TRACK);
            let ratio = (occ as f32 / ROOM_SLOTS as f32).clamp(0.0, 1.0);
            let fill_w = (ROOM_BAR_RECT.2 - 2.0) * ratio;
            if fill_w > 0.0 {
                let bar_col = if occ >= ROOM_SLOTS {
                    BAR_FULL
                } else {
                    BAR_FILL
                };
                self.fill(
                    out,
                    (
                        ROOM_BAR_RECT.0 + 1.0,
                        ROOM_BAR_RECT.1 + 1.0,
                        fill_w,
                        ROOM_BAR_RECT.3 - 2.0,
                    ),
                    bar_col,
                );
            }
            self.fill(
                out,
                (ROOM_BAR_RECT.0, ROOM_BAR_RECT.1, ROOM_BAR_RECT.2, 1.0),
                BEVEL_LO,
            );
            self.fill(
                out,
                (
                    ROOM_BAR_RECT.0,
                    ROOM_BAR_RECT.1 + ROOM_BAR_RECT.3 - 1.0,
                    ROOM_BAR_RECT.2,
                    1.0,
                ),
                BEVEL_HI,
            );

            let page = format!("Room {} of {}", cursor + 1, rooms_len);
            let pw = self.text_width(12.0, &page);
            self.text(out, 210.0 - pw * 0.5, 224.0, 12.0, DIM, &page);

            // Lower-left: room action buttons.
            self.draw_vanilla_button(out, ROOM_ACT_VIEW, "View", false, false, false);
            self.draw_vanilla_button(out, ROOM_ACT_EDIT, "Edit", false, false, false);
            self.draw_vanilla_button(out, ROOM_ACT_RENAME, "Rename", false, false, false);
            self.draw_vanilla_button(
                out,
                ROOM_ACT_SET_ACTIVE,
                if is_active { "Active" } else { "Set Active" },
                is_active,
                false,
                is_active,
            );
            if rooms_len > 1 {
                self.draw_vanilla_button(out, ROOM_ACT_DELETE, "Delete", false, true, false);
            }

            // Right tall: occupied trophy list.
            let occupied = self.room_occupied_slots(room);
            if occupied.is_empty() {
                let empty = tr(Key::TrophyArchiveRoomEmpty);
                let ew = self.text_width(13.0, empty);
                let cx = OPT_RIGHT_TALL.0 + (OPT_RIGHT_TALL.2 - ew) * 0.5;
                self.text(out, cx, OPT_RIGHT_TALL.1 + 190.0, 13.0, DIM, empty);
            } else {
                let hdr = format!("{} placed", room_slot_text(occupied.len(), ROOM_SLOTS));
                self.text(out, 438.0, 86.0, 12.0, DIM, &hdr);

                let max_s = occupied.len().saturating_sub(ROOM_LIST_VISIBLE_ROWS);
                let first = self.trophy_hub.room_dino_scroll.min(max_s);
                if max_s > 0 {
                    self.draw_vanilla_button(out, ROOM_LIST_UP_BTN, "^", false, false, first == 0);
                    self.draw_vanilla_button(
                        out,
                        ROOM_LIST_DOWN_BTN,
                        "v",
                        false,
                        false,
                        first >= max_s,
                    );
                }

                for (row, (slot, trophy)) in occupied
                    .iter()
                    .skip(first)
                    .take(ROOM_LIST_VISIBLE_ROWS)
                    .enumerate()
                {
                    let rr = vanilla_room_dino_row(row);
                    let hovered = self.trophy_hub.modal.is_none() && inside(self.cursor, rr);
                    let bg = if hovered {
                        ROW_HOVER
                    } else if row % 2 == 0 {
                        ROW_EVEN
                    } else {
                        ROW_ODD
                    };
                    self.fill(out, rr, bg);
                    self.fill(out, (rr.0, rr.1, rr.2, 1.0), BEVEL_HI);
                    self.fill(out, (rr.0, rr.1 + rr.3 - 1.0, rr.2, 1.0), BEVEL_LO);

                    let pic_r = (rr.0 + 6.0, rr.1 + 5.0, 68.0, rr.3 - 10.0);
                    self.draw_pic_fitted(out, self.trophy_species_pic(trophy), pic_r);

                    let (name, ..) = self.trophy_meta(trophy);
                    self.text(
                        out,
                        rr.0 + 84.0,
                        rr.1 + 12.0,
                        13.0,
                        if hovered { HOVER } else { SAND },
                        &truncate_label(&name, 22),
                    );
                    self.text(
                        out,
                        rr.0 + 84.0,
                        rr.1 + 36.0,
                        12.0,
                        SCORE_GOLD,
                        &format!("Score: {}", trophy.score),
                    );
                    let ped = format!("#{:02}", slot + 1);
                    let pw = self.text_width(12.0, &ped);
                    self.text(out, rr.0 + rr.2 - pw - 10.0, rr.1 + 36.0, 12.0, DIM, &ped);
                }
            }
        } else {
            // Blank "next" room slot: prompt in left boxes, nothing in right box.
            let heading = "New Trophy Room";
            let hw = self.text_width(16.0, heading);
            self.text(out, 210.0 - hw * 0.5, 96.0, 16.0, SAND, heading);

            let prompt = "Slot ready for a new room";
            let pw = self.text_width(12.0, prompt);
            self.text(out, 210.0 - pw * 0.5, 144.0, 12.0, DIM, prompt);

            self.draw_vanilla_button(
                out,
                ROOM_UPPER_CREATE_BTN,
                "Create a new one",
                true,
                false,
                false,
            );
            self.draw_vanilla_button(out, ROOM_CREATE_BTN, "Create a new one", true, false, false);
            // Right tall box intentionally left completely empty.
        }
    }

    fn draw_vanilla_archive(&self, out: &mut Vec<Sprite>) {
        self.draw_vanilla_opt_backdrop(out, "ARCHIVE", "ACTIONS", "TROPHY");

        let Some(col) = self.trophy_hub.collection.as_ref() else {
            return;
        };

        let arch_len = col.archive.len();
        let hdr = archive_header_text(arch_len, col.archive.cap());
        self.text(out, 56.0, 82.0, 12.0, DIM, &hdr);

        if arch_len == 0 {
            let empty = tr(Key::TrophyArchiveEmpty);
            let ew = self.text_width(13.0, empty);
            let cx = OPT_UPPER_LEFT.0 + (OPT_UPPER_LEFT.2 - ew) * 0.5;
            self.text(out, cx, OPT_UPPER_LEFT.1 + 88.0, 13.0, DIM, empty);

            // Disabled actions in lower-left box.
            self.draw_vanilla_button(out, ARCH_ACT_MOVE, "Move to Room", false, false, true);
            self.draw_vanilla_button(out, ARCH_ACT_SWAP, "Swap With", false, false, true);
            self.draw_vanilla_button(out, ARCH_ACT_DELETE, "Delete", false, true, true);
            // Right tall box left empty when archive is empty.
            return;
        }

        let sel = self.trophy_hub.archive_cursor.min(arch_len - 1);
        let max_s = arch_len.saturating_sub(ARCH_LIST_VISIBLE_ROWS);
        let first = self.trophy_hub.archive_scroll.min(max_s);
        if max_s > 0 {
            self.draw_vanilla_button(out, ARCH_LIST_UP_BTN, "^", false, false, first == 0);
            self.draw_vanilla_button(out, ARCH_LIST_DOWN_BTN, "v", false, false, first >= max_s);
        }

        for row in 0..ARCH_LIST_VISIBLE_ROWS {
            let idx = first + row;
            let Some(trophy) = col.archive.trophies.get(idx) else {
                break;
            };
            let rr = vanilla_arch_row(row);
            let selected = idx == sel;
            let hovered = self.trophy_hub.modal.is_none() && inside(self.cursor, rr);
            let bg = if selected {
                ROW_SELECTED
            } else if hovered {
                ROW_HOVER
            } else if row % 2 == 0 {
                ROW_EVEN
            } else {
                ROW_ODD
            };
            self.fill(out, rr, bg);
            if selected {
                self.fill(out, (rr.0, rr.1, 3.0, rr.3), ACTIVE_GOLD);
            }
            let (name, ..) = self.trophy_meta(trophy);
            self.text(
                out,
                rr.0 + 8.0,
                rr.1 + 5.0,
                12.0,
                if selected || hovered { HOVER } else { TEXT },
                &truncate_label(&name, 22),
            );
            let sc = trophy.score.to_string();
            let sw = self.text_width(12.0, &sc);
            self.text(
                out,
                rr.0 + rr.2 - sw - 8.0,
                rr.1 + 5.0,
                12.0,
                SCORE_GOLD,
                &sc,
            );
        }

        // Lower-left actions for selected archived trophy.
        self.draw_vanilla_button(out, ARCH_ACT_MOVE, "Move to Room", false, false, false);
        self.draw_vanilla_button(out, ARCH_ACT_SWAP, "Swap With", false, false, false);
        self.draw_vanilla_button(out, ARCH_ACT_DELETE, "Delete", false, true, false);

        // Right tall portrait & stats for selected archived trophy.
        if let Some(trophy) = col.archive.trophies.get(sel) {
            self.draw_pic_fitted(out, self.trophy_species_pic(trophy), ARCH_PIC_RECT);

            let us = self.trophy_uses_us_units();
            let (name, mass, length) = self.trophy_meta(trophy);
            let (weight, len) = format_weight_length(mass, length, trophy.scale, us);
            let (date, time) = format_date_time(trophy.date, trophy.time, us);
            let weapon = self.trophy_weapon_name(trophy.weapon);
            let status = if trophy.locked() {
                "Locked"
            } else {
                "Unlocked"
            };

            let rows = [
                ("Species", name),
                ("Score", trophy.score.to_string()),
                ("Weight", weight),
                ("Length", len),
                ("Weapon", weapon),
                ("Date", format!("{date}  {time}")),
                ("Status", status.to_owned()),
            ];

            let sx = 444.0;
            let mut sy = 294.0;
            for (k, v) in rows {
                self.text(out, sx, sy, 12.0, DIM, k);
                let col = match k {
                    "Score" => SCORE_GOLD,
                    "Species" => SAND,
                    _ => TEXT,
                };
                self.text(out, sx + 88.0, sy, 13.0, col, &truncate_label(&v, 22));
                self.fill(out, (sx, sy + 20.0, 296.0, 1.0), BEVEL_LO);
                sy += 28.0;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Vanilla modal helpers (`TROPHY_G.TGA` frame)
    // -----------------------------------------------------------------------

    pub(super) fn draw_vanilla_create_room_modal(&self, out: &mut Vec<Sprite>, draft: &str) {
        let r = rename_modal_rect();
        self.draw_vanilla_trophy_frame(out, r);
        self.text(out, r.0 + 32.0, r.1 + 24.0, 16.0, SAND, "Create New Room");
        let inp = rename_input_rect();
        self.fill(out, inp, BAR_TRACK);
        self.fill(out, (inp.0, inp.1, inp.2, 1.0), BEVEL_LO);
        self.fill(out, (inp.0, inp.1, 1.0, inp.3), BEVEL_LO);
        self.fill(out, (inp.0, inp.1 + inp.3 - 1.0, inp.2, 1.0), BEVEL_HI);
        self.fill(out, (inp.0 + inp.2 - 1.0, inp.1, 1.0, inp.3), BEVEL_HI);
        let caret = if (self.frame_time() * 2.0) as i32 % 2 == 0 {
            "_"
        } else {
            ""
        };
        self.text(
            out,
            inp.0 + 10.0,
            inp.1 + 9.0,
            14.0,
            HOVER,
            &format!("{draft}{caret}"),
        );
        let (save_r, cancel_r) = rename_buttons();
        self.draw_vanilla_button(out, save_r, tr(Key::TrophyArchiveSave), true, false, false);
        self.draw_vanilla_button(out, cancel_r, tr(Key::CommonCancel2), false, false, false);
    }

    pub(super) fn draw_vanilla_pick_room_modal(
        &self,
        out: &mut Vec<Sprite>,
        source: MoveSource,
        scroll: usize,
    ) {
        let r = picker_modal_rect();
        self.draw_vanilla_trophy_frame(out, r);
        self.text(
            out,
            r.0 + 26.0,
            r.1 + 20.0,
            16.0,
            SAND,
            tr(Key::TrophyArchiveSelectRoom),
        );
        self.text(
            out,
            r.0 + 26.0,
            r.1 + 44.0,
            12.0,
            DIM,
            tr(Key::TrophyArchiveSelectRoomHint),
        );
        let rooms: Vec<(String, usize, bool)> = self
            .trophy_hub
            .collection
            .as_ref()
            .map(|c| {
                c.rooms
                    .iter()
                    .filter(|rm| match source {
                        MoveSource::Archive { .. } | MoveSource::Waiting => true,
                        MoveSource::Room { room_id, .. } => rm.id != room_id,
                    })
                    .map(|rm| {
                        (
                            rm.name.clone(),
                            rm.occupied_count(),
                            rm.first_empty_slot().is_none(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();

        if rooms.is_empty() {
            self.text(
                out,
                164.0,
                194.0,
                13.0,
                DIM,
                tr(Key::TrophyArchiveNoOtherRooms),
            );
        } else {
            let max_s = rooms.len().saturating_sub(PICKER_VISIBLE_ROWS);
            let first = scroll.min(max_s);
            for (row, (name, occ, is_full)) in rooms
                .iter()
                .skip(first)
                .take(PICKER_VISIBLE_ROWS)
                .enumerate()
            {
                let rr = picker_row_rect(row);
                let hovered = !*is_full && inside(self.cursor, rr);
                let bg = if *is_full {
                    [0.10, 0.08, 0.06, 0.72]
                } else if hovered {
                    ROW_HOVER
                } else {
                    ROW_EVEN
                };
                self.fill(out, rr, bg);
                self.fill(out, (rr.0, rr.1, rr.2, 1.0), BEVEL_HI);
                self.fill(out, (rr.0, rr.1 + rr.3 - 1.0, rr.2, 1.0), BEVEL_LO);

                let label = format!("{} ({} / {})", truncate_label(name, 28), occ, ROOM_SLOTS);
                let text_col = if *is_full {
                    DIM
                } else if hovered {
                    HOVER
                } else {
                    SAND
                };
                self.text(out, rr.0 + 12.0, rr.1 + 10.0, 13.0, text_col, &label);
                if *is_full {
                    self.text(
                        out,
                        rr.0 + rr.2 - 52.0,
                        rr.1 + 10.0,
                        11.0,
                        ERR_RED,
                        tr(Key::TrophyArchiveFullCaps),
                    );
                }
            }
            if max_s > 0 {
                let (up_r, dn_r) = picker_scroll_buttons();
                self.draw_vanilla_button(out, up_r, "^", false, false, first == 0);
                self.draw_vanilla_button(out, dn_r, "v", false, false, first >= max_s);
            }
        }
        self.draw_vanilla_button(
            out,
            picker_create_rect(),
            tr(Key::TrophyArchiveCreateRoomPlus),
            false,
            false,
            false,
        );
        self.draw_vanilla_button(
            out,
            picker_cancel_rect(),
            tr(Key::CommonCancel2),
            false,
            false,
            false,
        );
    }
}

impl TrophyHubState {
    /// Returns from Archive to Rooms while preserving `rooms_cursor`.
    /// Returns `true` when it consumed the Back action.
    pub(super) fn vanilla_back_from_archive(&mut self) -> bool {
        if self.tab == HubTab::Archive {
            self.tab = HubTab::Rooms;
            self.room_edit = None;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::vanilla_assets::OPT_LOWER_LEFT;
    use super::*;
    use c2_core::trophy_collection::TrophyPlatform;

    fn inside_bounds(inner: Rect, outer: Rect) -> bool {
        inner.0 >= outer.0
            && inner.1 >= outer.1
            && inner.0 + inner.2 <= outer.0 + outer.2
            && inner.1 + inner.3 <= outer.1 + outer.3
    }

    fn apart(a: Rect, b: Rect) -> bool {
        a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1
    }

    #[test]
    fn vanilla_rooms_layout_stays_in_opt_bounds_and_does_not_overlap() {
        // Upper-left controls inside OPT_UPPER_LEFT.
        for r in [
            ROOM_PREV_BTN,
            ROOM_NEXT_BTN,
            ROOM_BAR_RECT,
            ROOM_UPPER_CREATE_BTN,
        ] {
            assert!(
                inside_bounds(r, OPT_UPPER_LEFT),
                "upper-left out of bounds: {r:?}"
            );
        }
        assert!(apart(ROOM_PREV_BTN, ROOM_NEXT_BTN));
        assert!(apart(ROOM_PREV_BTN, ROOM_UPPER_CREATE_BTN));
        assert!(apart(ROOM_NEXT_BTN, ROOM_UPPER_CREATE_BTN));

        // Lower-left buttons inside OPT_LOWER_LEFT and pairwise disjoint.
        let actions = [
            ROOM_ACT_VIEW,
            ROOM_ACT_EDIT,
            ROOM_ACT_RENAME,
            ROOM_ACT_SET_ACTIVE,
            ROOM_ACT_DELETE,
        ];
        for (i, &a) in actions.iter().enumerate() {
            assert!(
                inside_bounds(a, OPT_LOWER_LEFT),
                "lower-left out of bounds: {a:?}"
            );
            for &b in &actions[i + 1..] {
                assert!(apart(a, b), "room action overlap: {a:?} vs {b:?}");
            }
        }
        assert!(inside_bounds(ROOM_CREATE_BTN, OPT_LOWER_LEFT));

        // Right-tall occupied rows & scroll buttons inside OPT_RIGHT_TALL.
        assert!(inside_bounds(ROOM_LIST_UP_BTN, OPT_RIGHT_TALL));
        assert!(inside_bounds(ROOM_LIST_DOWN_BTN, OPT_RIGHT_TALL));
        for row in 0..ROOM_LIST_VISIBLE_ROWS {
            let rr = vanilla_room_dino_row(row);
            assert!(
                inside_bounds(rr, OPT_RIGHT_TALL),
                "room dino row {row} out of bounds: {rr:?}"
            );
            assert!(apart(rr, ROOM_LIST_UP_BTN));
            assert!(apart(rr, ROOM_LIST_DOWN_BTN));
        }

        // Bottom-margin waiting badge clears BACK and ARCHIVE.
        assert!(apart(VANILLA_WAITING_BTN, OPT_BACK_BTN));
        assert!(apart(VANILLA_WAITING_BTN, OPT_ARCHIVE_BTN));
        assert!(apart(OPT_BACK_BTN, OPT_ARCHIVE_BTN));
    }

    #[test]
    fn vanilla_archive_layout_stays_in_opt_bounds_and_does_not_overlap() {
        assert!(inside_bounds(ARCH_LIST_UP_BTN, OPT_UPPER_LEFT));
        assert!(inside_bounds(ARCH_LIST_DOWN_BTN, OPT_UPPER_LEFT));
        for row in 0..ARCH_LIST_VISIBLE_ROWS {
            let rr = vanilla_arch_row(row);
            assert!(
                inside_bounds(rr, OPT_UPPER_LEFT),
                "arch row {row} out of bounds: {rr:?}"
            );
            assert!(apart(rr, ARCH_LIST_UP_BTN));
            assert!(apart(rr, ARCH_LIST_DOWN_BTN));
        }

        let actions = [ARCH_ACT_MOVE, ARCH_ACT_SWAP, ARCH_ACT_DELETE];
        for (i, &a) in actions.iter().enumerate() {
            assert!(
                inside_bounds(a, OPT_LOWER_LEFT),
                "arch action out of bounds: {a:?}"
            );
            for &b in &actions[i + 1..] {
                assert!(apart(a, b), "arch action overlap: {a:?} vs {b:?}");
            }
        }

        assert!(inside_bounds(ARCH_PIC_RECT, OPT_RIGHT_TALL));
    }

    #[test]
    fn blank_slot_cursor_clamps_to_rooms_len() {
        let mut col = TrophyCollection::new(TrophyPlatform::Pc);
        assert!(col.create_room(Some("Second Room".to_owned())).is_ok());
        let len = col.rooms.len();
        assert_eq!(len, 2);

        let mut st = TrophyHubState {
            collection: Some(col),
            rooms_cursor: len, // blank "next" room slot
            ..Default::default()
        };
        st.clamp_cursors();
        assert_eq!(st.rooms_cursor, len);

        st.rooms_cursor = len + 5; // past blank slot
        st.clamp_cursors();
        assert_eq!(st.rooms_cursor, len);
    }

    #[test]
    fn archive_back_returns_to_rooms_preserving_cursor() {
        let mut st = TrophyHubState {
            rooms_cursor: 2,
            tab: HubTab::Archive,
            room_edit: Some(RoomEditState {
                room_id: 7,
                scroll: 1,
            }),
            ..Default::default()
        };
        assert!(st.vanilla_back_from_archive());
        assert_eq!(st.tab, HubTab::Rooms);
        assert_eq!(st.rooms_cursor, 2);
        assert!(st.room_edit.is_none());

        // From Rooms, Back is not consumed (caller leaves to Main Menu).
        assert!(!st.vanilla_back_from_archive());
        assert_eq!(st.tab, HubTab::Rooms);
    }

    #[test]
    fn create_room_modal_wants_text_and_geometry_fits_canvas() {
        let st = TrophyHubState {
            modal: Some(HubModal::CreateRoom {
                draft: String::new(),
            }),
            ..Default::default()
        };
        assert!(st.wants_text());

        let r = rename_modal_rect();
        assert!(r.0 >= 0.0 && r.1 >= 0.0 && r.0 + r.2 <= CW && r.1 + r.3 <= CH);
        assert!(inside_bounds(rename_input_rect(), r));
        let (save_r, cancel_r) = rename_buttons();
        assert!(inside_bounds(save_r, r));
        assert!(inside_bounds(cancel_r, r));
        assert!(apart(save_r, cancel_r));

        let pr = picker_modal_rect();
        assert!(pr.0 >= 0.0 && pr.1 >= 0.0 && pr.0 + pr.2 <= CW && pr.1 + pr.3 <= CH);
        assert!(inside_bounds(picker_create_rect(), pr));
        assert!(inside_bounds(picker_cancel_rect(), pr));
        assert!(apart(picker_create_rect(), picker_cancel_rect()));
    }
}
