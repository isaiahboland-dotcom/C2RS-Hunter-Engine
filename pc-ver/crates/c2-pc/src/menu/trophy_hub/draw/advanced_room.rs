//! The Advanced hub's room panel (name, count and dinosaur list), and the
//! Edit mode that acts on one of its dinosaurs.

use c2_core::trophy_collection::TrophyRoom;

use super::super::super::terminal::palette::DINO;
use super::*;
use c2_formats::ui_theme::Slot;

impl Menu {
    /// The room's name, `status` and how full it is.
    pub(super) fn draw_room_panel_head(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        ag: AdvGeom,
        room: &TrophyRoom,
        (status, colour): (&str, [f32; 4]),
    ) {
        let info = ag.info;
        let name = self.fit_label(&truncate_label(&room.name, 24), 15.0, info.2 - 28.0);
        self.text(
            out,
            info.0 + 14.0,
            info.1 + 14.0,
            15.0,
            theme.heading,
            &name,
        );
        self.text(out, info.0 + 14.0, info.1 + 36.0, 11.0, colour, status);
        let occ = room.occupied_count();
        let slot_txt = room_slot_text(occ, ROOM_SLOTS);
        let sw = self.text_width(13.0, &slot_txt);
        let x = info.0 + info.2 - 14.0 - sw;
        // Large text: the count would run into the status, so it goes down
        // beside a shorter bar.
        let fits = self.text_width(11.0, status) + 8.0 + sw <= info.2 - 28.0;
        let (y, bar_w) = if fits {
            (35.0, 250.0)
        } else {
            (53.0, 250.0 - sw - 8.0)
        };
        self.text(out, x, info.1 + y, 13.0, theme.score_txt, &slot_txt);
        let bar = (info.0 + 14.0, info.1 + 56.0, bar_w, 8.0);
        self.draw_capacity_bar(out, theme, bar, occ, ROOM_SLOTS);
    }

    /// The room's dinosaurs by name and score, the one on `selected` lit.
    pub(super) fn draw_room_dino_list(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        ag: AdvGeom,
        room: &TrophyRoom,
        selected: Option<usize>,
    ) {
        let info = ag.info;
        let list = ag.dino_row(0);
        self.text(
            out,
            list.0,
            info.1 + 82.0,
            11.0,
            theme.dim,
            tr(Key::TrophyArchiveColumnSpecies),
        );
        let pts_hdr = tr(Key::TrophyArchiveColumnScore);
        let pw = self.text_width(11.0, pts_hdr);
        self.text(
            out,
            list.0 + list.2 - pw,
            info.1 + 82.0,
            11.0,
            theme.dim,
            pts_hdr,
        );
        self.fill(out, (list.0, info.1 + 98.0, list.2, 1.0), theme.border_hi);

        let occupied = self.room_occupied_slots(room);
        if occupied.is_empty() {
            self.text(
                out,
                list.0,
                list.1 + 18.0,
                12.0,
                theme.dim,
                tr(Key::TrophyArchiveNonePlaced),
            );
            return;
        }
        let max_s = occupied.len().saturating_sub(ADV_DINO_VISIBLE_ROWS);
        let first = self.trophy_hub.room_dino_scroll.min(max_s);
        for (row, &(slot, trophy)) in occupied
            .iter()
            .skip(first)
            .take(ADV_DINO_VISIBLE_ROWS)
            .enumerate()
        {
            let rr = ag.dino_row(row);
            let lit = selected == Some(slot);
            let hovered = self.trophy_hub.modal.is_none() && inside(self.cursor, rr);
            let bg = if lit || hovered {
                theme.row_hover
            } else if row.is_multiple_of(2) {
                theme.row_even
            } else {
                theme.row_odd
            };
            let line = if lit { theme.accent } else { theme.border_lo };
            let slot = match (lit, hovered, row.is_multiple_of(2)) {
                (true, ..) => Slot::RowFocus,
                (_, true, _) => Slot::RowHover,
                (_, _, true) => Slot::Row,
                _ => Slot::RowAlt,
            };
            self.ui_box(out, slot, rr, bg, line);
            let (name, ..) = self.trophy_meta(&trophy);
            let (name_col, score_col) = if lit || hovered {
                (theme.inv_txt, theme.inv_txt)
            } else {
                (theme.heading, theme.score_txt)
            };
            let score = trophy.score.to_string();
            let score_w = self.text_width(12.0, &score);
            // The name gives way to the score.
            let name = truncate_label(&name, 19);
            let name = self.fit_label(&name, 12.0, rr.2 - 24.0 - score_w);
            self.text(out, rr.0 + 8.0, rr.1 + 9.0, 12.0, name_col, &name);
            let x = rr.0 + rr.2 - 8.0 - score_w;
            self.text(out, x, rr.1 + 9.0, 12.0, score_col, &score);
        }
        if max_s > 0 {
            self.hub_button(out, theme, ag.dino_up(), "^", false, false);
            self.hub_button(out, theme, ag.dino_down(), "v", false, false);
        }
    }

    /// Edit mode: the room alone in the carousel, its list, and the choices
    /// for the dinosaur picked from it.
    pub(super) fn draw_advanced_room_edit(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        ag: AdvGeom,
        room_id: RoomId,
    ) {
        let Some(room) = self
            .trophy_hub
            .collection
            .as_ref()
            .and_then(|c| c.room(room_id))
        else {
            return;
        };
        let car = ag.carousel;
        let featured = self.room_featured_trophy(room, true);
        if let Some((slot, trophy)) = featured {
            if let Some((box_r, lit)) = ag.item(0.0) {
                let key = TrophyPreviewKey::Room(room.id, slot);
                let clip = (car.0 + 1.0, car.0 + car.2 - 1.0);
                self.draw_carousel_slot(out, theme, key, &trophy, box_r, clip, true, lit);
            }
            let (name, ..) = self.trophy_meta(&trophy);
            let sub = trf(
                Key::TrophyArchivePedestalPoints,
                &[&format_args!("{:02}", slot + 1), &trophy.score],
            );
            self.draw_carousel_caption(out, ag, &name, DINO(), &sub);
        } else {
            let msg = tr(Key::TrophyArchiveEmptyRoomCaps);
            self.text_centred(out, car, car.1 + 206.0, 14.0, theme.dim, msg);
        }

        let status = (tr(Key::TrophyArchiveEditingRoom), theme.ok_txt);
        self.draw_room_panel_head(out, theme, ag, room, status);
        let selected = self
            .trophy_hub
            .room_preview_slot
            .filter(|&slot| room.trophies.get(slot).is_some_and(Option::is_some));
        self.draw_room_dino_list(out, theme, ag, room, selected);

        if selected.is_none() {
            if featured.is_some() {
                let msg = tr(Key::TrophyArchivePickDino);
                let r = ag.pick_hint();
                self.text_centred(out, r, r.1 + 9.0, 12.0, theme.dim, msg);
            }
            return;
        }
        for (r, key, danger) in [
            (ag.dino_move(), Key::TrophyArchiveMoveToRoom, false),
            (ag.dino_archive(), Key::TrophyArchiveMoveToArchive, false),
            (ag.dino_delete(), Key::TrophyArchiveDelete, true),
        ] {
            self.hub_button(out, theme, r, tr(key), false, danger);
        }
    }

    /// `text`, cut until it is no wider than `width` as drawn at `px`.
    pub(super) fn fit_label(&self, text: &str, px: f32, width: f32) -> String {
        let mut chars = text.chars().count();
        let mut out = text.to_owned();
        while chars > 1 && self.text_width(px, &out) > width {
            chars -= 1;
            out = truncate_label(text, chars);
        }
        out
    }
}
