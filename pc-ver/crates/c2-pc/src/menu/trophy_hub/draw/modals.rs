//! The hub's modals, in every look.

use super::*;
use c2_formats::ui_theme::Slot;

impl Menu {
    pub(in crate::menu::trophy_hub) fn draw_trophy_hub_modal(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        modal: &HubModal,
    ) {
        self.ui_scrim(out, (0.0, 0.0, CW, CH), 0.64);
        match modal {
            HubModal::RoomChoice { room_id } => {
                let r = room_choice_rect();
                self.hub_skin(out, theme, Slot::Modal, r, theme.panel_bg, false);
                let (name, occ, can_delete) = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .map(|c| {
                        let rm = c.room(*room_id);
                        (
                            rm.map(|x| x.name.clone()).unwrap_or_default(),
                            rm.map_or(0, |x| x.occupied_count()),
                            c.rooms.len() > 1,
                        )
                    })
                    .unwrap_or_default();
                self.text(
                    out,
                    r.0 + 28.0,
                    r.1 + 22.0,
                    16.0,
                    theme.heading,
                    &truncate_label(&name, 26),
                );
                self.text(
                    out,
                    r.0 + 28.0,
                    r.1 + 46.0,
                    12.0,
                    theme.dim,
                    &trf(
                        Key::TrophyArchiveCountPlaced,
                        &[&room_slot_text(occ, ROOM_SLOTS)],
                    ),
                );
                for (br, button, danger) in room_choice_buttons(can_delete) {
                    self.hub_button(out, theme, br, button.text(), false, danger);
                }
            }
            HubModal::RenameRoom { draft, .. } => {
                let r = rename_modal_rect();
                self.hub_skin(out, theme, Slot::Modal, r, theme.panel_bg, false);
                self.text(
                    out,
                    r.0 + 32.0,
                    r.1 + 24.0,
                    16.0,
                    theme.heading,
                    tr(Key::TrophyArchiveRenameTitle),
                );
                let inp = rename_input_rect();
                self.hub_skin(out, theme, Slot::FieldFocus, inp, theme.well_bg, true);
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
                    theme.hover_txt,
                    &format!("{draft}{caret}"),
                );
                let (save_r, cancel_r) = rename_buttons();
                self.hub_button(out, theme, save_r, tr(Key::TrophyArchiveSave), true, false);
                self.hub_button(out, theme, cancel_r, tr(Key::CommonCancel2), false, false);
            }
            HubModal::CreateRoom { draft } => {
                if self.is_vanilla_trophy_hub() {
                    self.draw_vanilla_create_room_modal(out, draft);
                } else {
                    let r = rename_modal_rect();
                    self.hub_skin(out, theme, Slot::Modal, r, theme.panel_bg, false);
                    self.text(
                        out,
                        r.0 + 32.0,
                        r.1 + 24.0,
                        16.0,
                        theme.heading,
                        "Create New Room",
                    );
                    let inp = rename_input_rect();
                    self.hub_skin(out, theme, Slot::FieldFocus, inp, theme.well_bg, true);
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
                        theme.hover_txt,
                        &format!("{draft}{caret}"),
                    );
                    let (save_r, cancel_r) = rename_buttons();
                    self.hub_button(out, theme, save_r, tr(Key::TrophyArchiveSave), true, false);
                    self.hub_button(out, theme, cancel_r, tr(Key::CommonCancel2), false, false);
                }
            }
            HubModal::ConfirmDeleteRoom { room_id, count } => {
                let r = confirm_modal_rect();
                self.hub_skin(out, theme, Slot::Modal, r, theme.panel_bg, false);
                let name = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .and_then(|c| c.room(*room_id))
                    .map(|rm| rm.name.clone())
                    .unwrap_or_default();
                self.text(
                    out,
                    r.0 + 26.0,
                    r.1 + 22.0,
                    16.0,
                    theme.err_txt,
                    tr(Key::TrophyArchiveDeleteRoomAsk),
                );
                self.text(
                    out,
                    r.0 + 26.0,
                    r.1 + 58.0,
                    13.0,
                    theme.heading,
                    &truncate_label(&name, 34),
                );
                let line = if *count > 0 {
                    trf(Key::TrophyArchiveDeleteRoomContents, &[&count])
                } else {
                    tr(Key::TrophyArchiveDeleteRoomEmpty).to_owned()
                };
                self.text(out, r.0 + 26.0, r.1 + 88.0, 12.0, theme.dim, &line);
                let (confirm_r, cancel_r) = confirm_buttons();
                let confirm_lbl = if *count > 0 {
                    tr(Key::TrophyArchiveMoveAndDelete)
                } else {
                    tr(Key::TrophyArchiveDeleteRoom)
                };
                self.hub_button(out, theme, confirm_r, confirm_lbl, false, true);
                self.hub_button(out, theme, cancel_r, tr(Key::CommonCancel2), false, false);
            }
            HubModal::ArchiveDetail { archive_index } => {
                let trophy = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .and_then(|c| c.archive.trophies.get(*archive_index))
                    .copied();
                if let Some(t) = trophy {
                    self.draw_trophy_detail_modal(
                        out,
                        theme,
                        tr(Key::TrophyArchiveArchivedCaps),
                        &t,
                        None,
                    );
                    for (br, button, danger) in archive_detail_buttons() {
                        self.hub_button(out, theme, br, button.text(), false, danger);
                    }
                }
            }
            HubModal::RoomTrophyActions { room_id, slot } => {
                let trophy = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .and_then(|c| c.room(*room_id))
                    .and_then(|rm| rm.trophies.get(*slot).copied().flatten());
                if let Some(t) = trophy {
                    let heading = trf(
                        Key::TrophyArchivePedestal,
                        &[&format_args!("{:02}", slot + 1)],
                    );
                    self.draw_trophy_detail_modal(out, theme, &heading, &t, Some(*room_id));
                    for (br, button, danger) in room_trophy_buttons() {
                        self.hub_button(out, theme, br, button.text(), false, danger);
                    }
                }
            }
            HubModal::PickRoom { source, scroll } => {
                if self.is_vanilla_trophy_hub() {
                    self.draw_vanilla_pick_room_modal(out, *source, *scroll);
                } else {
                    self.draw_pick_room_modal(out, theme, *source, *scroll);
                }
            }
            HubModal::PickSwapTarget {
                source,
                selected_room,
                scroll,
            } => {
                self.draw_pick_swap_modal(out, theme, *source, *selected_room, *scroll);
            }
            HubModal::ConfirmDeleteTrophy { target } => self.draw_confirm_trophy(
                out,
                theme,
                (
                    tr(Key::TrophyArchiveDeleteTrophyAsk),
                    tr(Key::TrophyArchiveDelete),
                ),
                self.trophy_at(*target),
                tr(Key::NoticesThisCannotBeUndone).to_owned(),
            ),
            HubModal::Waiting => self.draw_waiting_modal(out, theme),
            HubModal::ConfirmReplace { target } => {
                let trophy = self.trophy_at(*target);
                self.draw_confirm_trophy(
                    out,
                    theme,
                    (
                        tr(Key::TrophyArchiveWaitingReplace),
                        tr(Key::TrophyArchiveDelete),
                    ),
                    trophy,
                    trf(
                        Key::TrophyArchiveWaitingReplaceAsk,
                        &[&self.confirm_name(trophy)],
                    ),
                );
            }
            HubModal::ConfirmDiscard => {
                let trophy = self.waiting_trophy();
                self.draw_confirm_trophy(
                    out,
                    theme,
                    (
                        tr(Key::TrophyArchiveWaitingTitle),
                        tr(Key::TrophyArchiveWaitingDiscard),
                    ),
                    trophy,
                    trf(
                        Key::TrophyArchiveWaitingDiscardAsk,
                        &[&self.confirm_name(trophy)],
                    ),
                );
            }
        }
    }

    fn confirm_name(&self, trophy: Option<Trophy>) -> String {
        let name = trophy.map_or_else(
            || tr(Key::TrophyArchiveTrophy).to_owned(),
            |t| self.trophy_meta(&t).0,
        );
        truncate_label(&name, 24)
    }

    /// The question before a trophy is deleted: its `(title, yes)`, the
    /// trophy and what is said under it.
    fn draw_confirm_trophy(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        (title, yes): (&str, &str),
        trophy: Option<Trophy>,
        line: String,
    ) {
        let r = confirm_modal_rect();
        self.hub_skin(out, theme, Slot::Modal, r, theme.panel_bg, false);
        self.text(out, r.0 + 26.0, r.1 + 22.0, 16.0, theme.err_txt, title);
        let name = self.confirm_name(trophy);
        self.text(out, r.0 + 26.0, r.1 + 58.0, 13.0, theme.heading, &name);
        self.text(out, r.0 + 26.0, r.1 + 88.0, 12.0, theme.dim, &line);
        let (confirm_r, cancel_r) = confirm_buttons();
        self.hub_button(out, theme, confirm_r, yes, false, true);
        self.hub_button(out, theme, cancel_r, tr(Key::CommonCancel2), false, false);
    }

    /// What becomes of the first waiting trophy.
    fn draw_waiting_modal(&self, out: &mut Vec<Sprite>, theme: &HubTheme) {
        let Some(trophy) = self.waiting_trophy() else {
            return;
        };
        let r = waiting_modal_rect();
        let title = tr(Key::TrophyArchiveWaitingTitle);
        self.draw_trophy_detail(out, theme, r, title, &trophy, None);
        let count = trf(
            Key::TrophyArchiveWaitingCount,
            &[&self.trophy_hub.waiting()],
        );
        let w = self.text_width(12.0, &count);
        self.text(
            out,
            r.0 + r.2 - 24.0 - w,
            r.1 + 20.0,
            12.0,
            theme.score_txt,
            &count,
        );
        for (br, button, danger) in waiting_buttons(self.waiting_archive_has_space()) {
            self.hub_button(out, theme, br, button.text(), false, danger);
        }
    }

    pub(super) fn draw_trophy_detail_modal(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        heading: &str,
        t: &Trophy,
        room_id: Option<RoomId>,
    ) {
        self.draw_trophy_detail(out, theme, detail_modal_rect(), heading, t, room_id);
    }

    /// A trophy's picture and stats in the box `r`.
    fn draw_trophy_detail(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        r: Rect,
        heading: &str,
        t: &Trophy,
        room_id: Option<RoomId>,
    ) {
        self.hub_skin(out, theme, Slot::Modal, r, theme.panel_bg, false);
        self.fill(out, (r.0 + 2.0, r.1 + 2.0, r.2 - 4.0, 3.0), theme.accent);
        self.text(out, r.0 + 24.0, r.1 + 18.0, 14.0, theme.body, heading);
        if let Some(id) = room_id {
            if let Some(rm) = self.trophy_hub.collection.as_ref().and_then(|c| c.room(id)) {
                let rn = truncate_label(&rm.name, 26);
                let rw = self.text_width(12.0, &rn);
                self.text(out, r.0 + r.2 - 24.0 - rw, r.1 + 20.0, 12.0, theme.dim, &rn);
            }
        }

        // Larger framed menu picture.
        let pic_r = (r.0 + 24.0, r.1 + 50.0, 204.0, 152.0);
        self.hub_skin(out, theme, Slot::Panel, pic_r, theme.well_bg, true);
        if let Some(id) = self.trophy_species_pic(t) {
            self.image(
                out,
                Some(id),
                (pic_r.0 + 3.0, pic_r.1 + 3.0, pic_r.2 - 6.0, pic_r.3 - 6.0),
            );
        } else {
            let q = tr(Key::TrophyArchiveNoPreview);
            let qw = self.text_width(12.0, q);
            self.text(
                out,
                pic_r.0 + (pic_r.2 - qw) / 2.0,
                pic_r.1 + 68.0,
                12.0,
                theme.dim,
                q,
            );
        }

        // Full stats table on the right.
        let rows = self.trophy_detail_rows(t);
        let sx = r.0 + 250.0;
        let mut sy = r.1 + 52.0;
        for (k, v) in rows {
            self.text(out, sx, sy, 12.0, theme.dim, hub_label(k));
            let val_col = if k == "Score" {
                theme.score_txt
            } else if k == "Species" {
                theme.heading
            } else {
                theme.body
            };
            self.text(out, sx + 96.0, sy, 13.0, val_col, &truncate_label(&v, 24));
            self.ui_rule(out, (sx, sy + 20.0, 300.0, 1.0), theme.border_lo);
            sy += 24.0;
        }
    }

    pub(super) fn draw_pick_room_modal(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        source: MoveSource,
        scroll: usize,
    ) {
        let r = picker_modal_rect();
        self.hub_skin(out, theme, Slot::Modal, r, theme.panel_bg, false);
        self.text(
            out,
            r.0 + 26.0,
            r.1 + 20.0,
            16.0,
            theme.heading,
            tr(Key::TrophyArchiveSelectRoom),
        );
        self.text(
            out,
            r.0 + 26.0,
            r.1 + 44.0,
            12.0,
            theme.dim,
            tr(Key::TrophyArchiveSelectRoomHint),
        );
        let rooms: Vec<(String, usize)> = self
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
                    .map(|rm| (rm.name.clone(), rm.occupied_count()))
                    .collect()
            })
            .unwrap_or_default();
        if rooms.is_empty() {
            self.text(
                out,
                164.0,
                194.0,
                13.0,
                theme.dim,
                tr(Key::TrophyArchiveNoOtherRooms),
            );
        } else {
            let max_s = rooms.len().saturating_sub(PICKER_VISIBLE_ROWS);
            let first = scroll.min(max_s);
            for (row, (name, occ)) in rooms
                .iter()
                .skip(first)
                .take(PICKER_VISIBLE_ROWS)
                .enumerate()
            {
                let rr = picker_row_rect(row);
                let hovered = inside(self.cursor, rr);
                let (slot, bg) = if hovered {
                    (Slot::RowHover, theme.row_hover)
                } else {
                    (Slot::Row, theme.card_bg)
                };
                self.hub_skin(out, theme, slot, rr, bg, false);
                let label = format!("{} ({}/{})", truncate_label(name, 30), occ, ROOM_SLOTS);
                let text_col = if hovered && theme.is_dhc {
                    theme.inv_txt
                } else if *occ >= ROOM_SLOTS {
                    theme.dim
                } else if hovered {
                    theme.hover_txt
                } else {
                    theme.heading
                };
                self.text(out, rr.0 + 12.0, rr.1 + 10.0, 13.0, text_col, &label);
                if *occ >= ROOM_SLOTS {
                    self.text(
                        out,
                        rr.0 + rr.2 - 52.0,
                        rr.1 + 10.0,
                        11.0,
                        theme.err_txt,
                        tr(Key::TrophyArchiveFullCaps),
                    );
                }
            }
            if max_s > 0 {
                let (up_r, dn_r) = picker_scroll_buttons();
                self.hub_button(out, theme, up_r, "^", false, false);
                self.hub_button(out, theme, dn_r, "v", false, false);
            }
        }
        self.hub_button(
            out,
            theme,
            picker_create_rect(),
            tr(Key::TrophyArchiveCreateRoomPlus),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            picker_cancel_rect(),
            tr(Key::CommonCancel2),
            false,
            false,
        );
    }

    pub(super) fn draw_pick_swap_modal(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        source: SwapFor,
        selected_room: Option<RoomId>,
        scroll: usize,
    ) {
        let r = picker_modal_rect();
        self.hub_skin(out, theme, Slot::Modal, r, theme.panel_bg, false);
        self.text(
            out,
            r.0 + 26.0,
            r.1 + 18.0,
            16.0,
            theme.heading,
            match source {
                // The Advanced hub's Archive calls this Replace.
                SwapFor::Trophy(TrophySource::Archive { .. }) if self.advanced_ui() => {
                    tr(Key::TrophyArchiveReplace)
                }
                SwapFor::Trophy(_) => tr(Key::TrophyArchiveSwapWith),
                SwapFor::Waiting => tr(Key::TrophyArchiveWaitingReplace),
            },
        );

        let tabs = self.swap_tab_options(source);
        for (i, tab_opt) in tabs.iter().take(5).enumerate() {
            let lbl = match tab_opt {
                Some(id) => self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .and_then(|c| c.room(*id))
                    .map(|rm| truncate_label(&rm.name, 10))
                    .unwrap_or_else(|| trf(Key::TrophyArchiveRoomNumber, &[&id])),
                None => tr(Key::TrophyArchiveArchive).to_owned(),
            };
            self.hub_button(
                out,
                theme,
                swap_tab_rect(i),
                &lbl,
                *tab_opt == selected_room,
                false,
            );
        }

        let candidates = self.swap_candidates(source, selected_room);
        if candidates.is_empty() {
            self.text(
                out,
                164.0,
                194.0,
                13.0,
                theme.dim,
                tr(Key::TrophyArchiveNoSwapTargets),
            );
        } else {
            let max_s = candidates.len().saturating_sub(PICKER_VISIBLE_ROWS);
            let first = scroll.min(max_s);
            for (row, &cand) in candidates
                .iter()
                .skip(first)
                .take(PICKER_VISIBLE_ROWS)
                .enumerate()
            {
                let rr = picker_row_rect(row);
                let hovered = inside(self.cursor, rr);
                let (slot, bg) = if hovered {
                    (Slot::RowHover, theme.row_hover)
                } else {
                    (Slot::Row, theme.card_bg)
                };
                self.hub_skin(out, theme, slot, rr, bg, false);
                let trophy = self.trophy_at(cand);
                if let Some(t) = trophy {
                    let prefix = match cand {
                        TrophySource::Room { slot, .. } => format!("#{:02}  ", slot + 1),
                        TrophySource::Archive { index } => format!("A{:02}  ", index + 1),
                    };
                    let (name, ..) = self.trophy_meta(&t);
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
                    self.text(
                        out,
                        rr.0 + 12.0,
                        rr.1 + 10.0,
                        13.0,
                        name_col,
                        &format!("{prefix}{}", truncate_label(&name, 26)),
                    );
                    self.text(
                        out,
                        rr.0 + rr.2 - 74.0,
                        rr.1 + 10.0,
                        12.0,
                        score_col,
                        &t.score.to_string(),
                    );
                }
            }
            if max_s > 0 {
                let (up_r, dn_r) = picker_scroll_buttons();
                self.hub_button(out, theme, up_r, "^", false, false);
                self.hub_button(out, theme, dn_r, "v", false, false);
            }
        }
        self.hub_button(
            out,
            theme,
            picker_cancel_rect(),
            tr(Key::CommonCancel2),
            false,
            false,
        );
    }

    // -----------------------------------------------------------------------
    // Theme-aware primitives (beveled Classic / crisp 1px DHC OS)
    // -----------------------------------------------------------------------
}
