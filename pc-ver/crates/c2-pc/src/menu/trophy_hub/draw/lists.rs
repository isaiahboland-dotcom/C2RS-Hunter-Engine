//! The room cards, the room's list and the Archive list (classic and standard
//! DHC OS).

use super::*;
use c2_formats::ui_theme::Slot;

impl Menu {
    pub(super) fn draw_rooms_grid(&self, out: &mut Vec<Sprite>, theme: &HubTheme) {
        let Some(col) = self.trophy_hub.collection.as_ref() else {
            self.text(
                out,
                46.0,
                130.0,
                14.0,
                theme.err_txt,
                tr(Key::TrophyArchiveNoData),
            );
            return;
        };
        self.text(
            out,
            46.0,
            118.0,
            15.0,
            theme.heading,
            tr(Key::TrophyArchiveYourRooms),
        );
        let rooms_key = if col.rooms.len() == 1 {
            Key::TrophyArchiveRoomsSummaryOne
        } else {
            Key::TrophyArchiveRoomsSummary
        };
        let sub = trf(rooms_key, &[&col.rooms.len(), &ROOM_SLOTS]);
        self.text(out, 46.0, 138.0, 12.0, theme.dim, &sub);

        let total_cards = col.rooms.len() + 1;
        let first = self.trophy_hub.rooms_scroll * CARD_COLS;
        for i in 0..(CARD_COLS * CARD_VISIBLE_ROWS) {
            let idx = first + i;
            if idx >= total_cards {
                break;
            }
            let r = room_card_rect(i);
            let hovered = self.trophy_hub.modal.is_none() && inside(self.cursor, r);
            if let Some(room) = col.rooms.get(idx) {
                let is_active = room.id == col.active_room_id;
                let bg = if hovered {
                    theme.card_hover
                } else {
                    theme.card_bg
                };
                let slot = if hovered { Slot::CardHover } else { Slot::Card };
                self.hub_skin(out, theme, slot, r, bg, false);
                if is_active {
                    self.fill(out, (r.0 + 2.0, r.1 + 2.0, r.2 - 4.0, 3.0), theme.accent);
                }
                let name = truncate_label(&room.name, 22);
                self.text(
                    out,
                    r.0 + 14.0,
                    r.1 + 18.0,
                    14.0,
                    if hovered {
                        theme.hover_txt
                    } else {
                        theme.heading
                    },
                    &name,
                );
                if is_active {
                    self.text(
                        out,
                        r.0 + 14.0,
                        r.1 + 38.0,
                        11.0,
                        theme.ok_txt,
                        tr(Key::TrophyArchiveActiveRoom),
                    );
                } else {
                    self.text(
                        out,
                        r.0 + 14.0,
                        r.1 + 38.0,
                        11.0,
                        theme.dim,
                        tr(Key::TrophyArchiveSavedRoom),
                    );
                }
                let occ = room.occupied_count();
                let count_txt = room_slot_text(occ, ROOM_SLOTS);
                self.text(
                    out,
                    r.0 + 14.0,
                    r.1 + 74.0,
                    20.0,
                    theme.score_txt,
                    &count_txt,
                );
                self.text(
                    out,
                    r.0 + 14.0,
                    r.1 + 98.0,
                    11.0,
                    theme.dim,
                    tr(Key::TrophyArchiveTrophiesPlaced),
                );

                self.draw_capacity_bar(
                    out,
                    theme,
                    (r.0 + 14.0, r.1 + 118.0, r.2 - 28.0, 8.0),
                    occ,
                    ROOM_SLOTS,
                );
                let hint = if hovered {
                    tr(Key::TrophyArchiveClickToOpen)
                } else {
                    tr(Key::TrophyArchiveViewEdit)
                };
                self.text(
                    out,
                    r.0 + 14.0,
                    r.1 + 132.0,
                    11.0,
                    if hovered { theme.body } else { theme.dim },
                    hint,
                );
            } else {
                // "+" Create New Room card.
                let bg = if hovered {
                    theme.card_hover
                } else {
                    theme.tab_idle
                };
                let slot = if hovered { Slot::CardHover } else { Slot::Card };
                self.hub_skin(out, theme, slot, r, bg, false);
                let plus = "+";
                let pw = self.text_width(36.0, plus);
                self.text(
                    out,
                    r.0 + (r.2 - pw) / 2.0,
                    r.1 + 40.0,
                    36.0,
                    if hovered { theme.hover_txt } else { theme.body },
                    plus,
                );
                let lbl = tr(Key::TrophyArchiveCreateRoom);
                let lw = self.text_width(13.0, lbl);
                self.text(
                    out,
                    r.0 + (r.2 - lw) / 2.0,
                    r.1 + 98.0,
                    13.0,
                    if hovered {
                        theme.hover_txt
                    } else {
                        theme.heading
                    },
                    lbl,
                );
            }
        }

        let total_rows = total_cards.div_ceil(CARD_COLS);
        let max_s = total_rows.saturating_sub(CARD_VISIBLE_ROWS);
        if max_s > 0 {
            self.hub_button(out, theme, ROOMS_UP_BTN, "^", false, false);
            self.hub_button(out, theme, ROOMS_DOWN_BTN, "v", false, false);
        }
    }

    pub(super) fn draw_room_edit(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        edit: RoomEditState,
    ) {
        let Some(room) = self
            .trophy_hub
            .collection
            .as_ref()
            .and_then(|c| c.room(edit.room_id))
        else {
            self.text(
                out,
                46.0,
                140.0,
                14.0,
                theme.err_txt,
                tr(Key::TrophyArchiveRoomNotFound),
            );
            return;
        };

        self.hub_button(
            out,
            theme,
            EDIT_BACK_BTN,
            tr(Key::TrophyArchiveAllRooms),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            EDIT_RENAME_BTN,
            tr(Key::TrophyArchiveRename),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            EDIT_VIEW_BTN,
            tr(Key::TrophyArchiveView3d),
            false,
            false,
        );

        let title = format!(
            "{}  \u{2014}  {}",
            truncate_label(&room.name, 26),
            room_slot_text(room.occupied_count(), ROOM_SLOTS)
        );
        self.text(out, 180.0, 121.0, 15.0, theme.heading, &title);

        self.draw_list_column_header(out, theme, true);

        let occupied = self.room_occupied_slots(room);
        if occupied.is_empty() {
            self.text(
                out,
                LIST_X + 16.0,
                LIST_Y + 24.0,
                14.0,
                theme.dim,
                tr(Key::TrophyArchiveRoomEmptyNote),
            );
            return;
        }
        let max_s = occupied.len().saturating_sub(LIST_VISIBLE_ROWS);
        let first = edit.scroll.min(max_s);
        for (row, &(slot, trophy)) in occupied
            .iter()
            .skip(first)
            .take(LIST_VISIBLE_ROWS)
            .enumerate()
        {
            self.draw_trophy_row(out, theme, row, Some(slot), &trophy);
        }
        self.draw_list_scroll_bar(out, theme, occupied.len(), first, max_s);
    }

    pub(super) fn draw_archive_list(&self, out: &mut Vec<Sprite>, theme: &HubTheme) {
        let Some(col) = self.trophy_hub.collection.as_ref() else {
            self.text(
                out,
                46.0,
                140.0,
                14.0,
                theme.err_txt,
                tr(Key::TrophyArchiveNoData),
            );
            return;
        };
        let header = archive_header_text(col.archive.len(), col.archive.cap());
        self.text(out, 38.0, 118.0, 17.0, theme.heading, &header);
        self.text(
            out,
            38.0,
            138.0,
            12.0,
            theme.dim,
            tr(Key::TrophyArchiveListHint),
        );

        self.draw_list_column_header(out, theme, false);

        if col.archive.is_empty() {
            self.text(
                out,
                LIST_X + 16.0,
                LIST_Y + 24.0,
                14.0,
                theme.dim,
                tr(Key::TrophyArchiveArchiveEmptyNote),
            );
            return;
        }
        let len = col.archive.len();
        let max_s = len.saturating_sub(LIST_VISIBLE_ROWS);
        let first = self.trophy_hub.archive_scroll.min(max_s);
        for (row, trophy) in col
            .archive
            .trophies
            .iter()
            .skip(first)
            .take(LIST_VISIBLE_ROWS)
            .enumerate()
        {
            self.draw_trophy_row(out, theme, row, None, trophy);
        }
        self.draw_list_scroll_bar(out, theme, len, first, max_s);
    }

    pub(super) fn draw_list_column_header(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        with_slot: bool,
    ) {
        let hr = (LIST_X, LIST_Y - 24.0, LIST_W, 20.0);
        self.fill(out, hr, theme.panel_bg);
        self.ui_rule(out, (hr.0, hr.1 + hr.3 - 1.0, hr.2, 1.0), theme.border_hi);
        let name_x = if with_slot {
            LIST_X + 114.0
        } else {
            LIST_X + 68.0
        };
        if with_slot {
            self.text(
                out,
                LIST_X + 10.0,
                hr.1 + 4.0,
                11.0,
                theme.dim,
                tr(Key::TrophyArchiveColumnSlot),
            );
        }
        self.text(
            out,
            name_x,
            hr.1 + 4.0,
            11.0,
            theme.dim,
            tr(Key::TrophyArchiveColumnSpecies),
        );
        self.text(
            out,
            LIST_X + 372.0,
            hr.1 + 4.0,
            11.0,
            theme.dim,
            tr(Key::TrophyArchiveColumnScore),
        );
        self.text(
            out,
            LIST_X + 480.0,
            hr.1 + 4.0,
            11.0,
            theme.dim,
            tr(Key::TrophyArchiveColumnSize),
        );
    }

    pub(super) fn draw_trophy_row(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        row: usize,
        slot: Option<usize>,
        t: &Trophy,
    ) {
        let r = list_row_rect(row);
        let hovered = self.trophy_hub.modal.is_none() && inside(self.cursor, r);
        let bg = if hovered {
            theme.row_hover
        } else if row.is_multiple_of(2) {
            theme.row_even
        } else {
            theme.row_odd
        };
        let art = match (hovered, row.is_multiple_of(2)) {
            (true, _) => Slot::RowHover,
            (false, true) => Slot::Row,
            (false, false) => Slot::RowAlt,
        };
        self.hub_skin(out, theme, art, r, bg, false);
        if hovered && !theme.is_dhc {
            self.fill(out, (r.0 + 1.0, r.1 + 1.0, 3.0, r.3 - 2.0), theme.accent);
        }

        let us = self.trophy_uses_us_units();
        let (name, mass, length) = self.trophy_meta(t);
        let (weight, len) = format_weight_length(mass, length, t.scale, us);
        let size_weight = format!("{weight}  /  {len}");

        let slot_col = if hovered && theme.is_dhc {
            theme.inv_txt
        } else {
            theme.dim
        };
        let name_col = if hovered && theme.is_dhc {
            theme.inv_txt
        } else if hovered {
            theme.hover_txt
        } else {
            theme.heading
        };
        let score_col = if hovered && theme.is_dhc {
            theme.inv_txt
        } else {
            theme.score_txt
        };
        let size_col = if hovered && theme.is_dhc {
            theme.inv_txt
        } else {
            theme.body
        };

        let pic_x = if let Some(s) = slot {
            self.text(
                out,
                r.0 + 10.0,
                r.1 + 13.0,
                12.0,
                slot_col,
                &format!("#{:02}", s + 1),
            );
            r.0 + 54.0
        } else {
            r.0 + 8.0
        };

        // Small framed dino menu picture.
        let thumb = (pic_x, r.1 + 4.0, 48.0, r.3 - 8.0);
        self.hub_skin(out, theme, Slot::Panel, thumb, theme.bar_track, true);
        if let Some(id) = self.trophy_species_pic(t) {
            self.image(
                out,
                Some(id),
                (thumb.0 + 1.0, thumb.1 + 1.0, thumb.2 - 2.0, thumb.3 - 2.0),
            );
        } else {
            self.text(out, thumb.0 + 18.0, thumb.1 + 10.0, 11.0, theme.dim, "?");
        }

        let name_x = pic_x + 60.0;
        self.text(
            out,
            name_x,
            r.1 + 13.0,
            13.0,
            name_col,
            &truncate_label(&name, 26),
        );
        self.text(
            out,
            LIST_X + 372.0,
            r.1 + 13.0,
            13.0,
            score_col,
            &t.score.to_string(),
        );
        self.text(
            out,
            LIST_X + 480.0,
            r.1 + 13.0,
            12.0,
            size_col,
            &size_weight,
        );
    }

    pub(super) fn draw_list_scroll_bar(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        total: usize,
        first: usize,
        max_s: usize,
    ) {
        if max_s == 0 {
            return;
        }
        self.hub_button(out, theme, LIST_UP_BTN, "^", false, false);
        self.hub_button(out, theme, LIST_DOWN_BTN, "v", false, false);
        let track_y = LIST_UP_BTN.1 + LIST_UP_BTN.3 + 4.0;
        let track_h = (LIST_DOWN_BTN.1 - 4.0 - track_y).max(20.0);
        let track_r = (LIST_UP_BTN.0 + 8.0, track_y, 10.0, track_h);
        self.hub_skin(
            out,
            theme,
            Slot::ScrollTrack,
            track_r,
            theme.bar_track,
            true,
        );
        let frac = (LIST_VISIBLE_ROWS as f32 / total.max(1) as f32).clamp(0.12, 1.0);
        let thumb_h = track_h * frac;
        let thumb_y = track_y + (track_h - thumb_h) * (first as f32 / max_s as f32);
        self.ui_fill(
            out,
            Slot::ScrollThumb,
            (
                track_r.0 + 2.0,
                thumb_y + 1.0,
                6.0,
                (thumb_h - 2.0).max(8.0),
            ),
            theme.accent,
        );
    }

    // -----------------------------------------------------------------------
    // Modals / Popups
    // -----------------------------------------------------------------------
}
