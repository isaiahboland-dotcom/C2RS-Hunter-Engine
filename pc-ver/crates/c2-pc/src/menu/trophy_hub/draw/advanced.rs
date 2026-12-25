//! The Advanced DHC OS carousels and their side panels.

use super::*;

impl Menu {
    pub(super) fn draw_advanced_archive_carousel(&self, out: &mut Vec<Sprite>, theme: &HubTheme) {
        self.term_panel(out, ADV_CAROUSEL_PANEL);
        self.term_panel(out, ADV_INFO_PANEL);
        self.term_box(out, ADV_CAROUSEL_PANEL, [0.0; 4], theme.border_lo);
        self.term_box(out, ADV_INFO_PANEL, [0.0; 4], theme.border_lo);

        let Some(col) = self.trophy_hub.collection.as_ref() else {
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + 24.0,
                ADV_CAROUSEL_PANEL.1 + 32.0,
                14.0,
                theme.err_txt,
                tr(Key::TrophyArchiveNoData),
            );
            return;
        };

        // Right panel header + capacity bar (always visible even when empty).
        let cap_hdr = archive_header_text(col.archive.len(), col.archive.cap());
        self.text(
            out,
            ADV_INFO_PANEL.0 + 14.0,
            ADV_INFO_PANEL.1 + 14.0,
            15.0,
            theme.heading,
            &cap_hdr,
        );
        self.draw_capacity_bar(
            out,
            theme,
            (ADV_INFO_PANEL.0 + 14.0, ADV_INFO_PANEL.1 + 40.0, 250.0, 8.0),
            col.archive.len(),
            col.archive.cap(),
        );

        if col.archive.is_empty() {
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + 140.0,
                ADV_CAROUSEL_PANEL.1 + 206.0,
                14.0,
                theme.dim,
                tr(Key::TrophyArchiveEmptyCaps),
            );
            self.text(
                out,
                ADV_INFO_PANEL.0 + 14.0,
                ADV_INFO_PANEL.1 + 72.0,
                12.0,
                theme.dim,
                tr(Key::TrophyArchiveEmptyNote1),
            );
            self.text(
                out,
                ADV_INFO_PANEL.0 + 14.0,
                ADV_INFO_PANEL.1 + 90.0,
                12.0,
                theme.dim,
                tr(Key::TrophyArchiveEmptyNote2),
            );
            return;
        }

        let len = col.archive.len();
        let cur = self.trophy_hub.archive_cursor.min(len - 1);
        let item_hdr = trf(Key::TrophyArchiveSpecimen, &[&(cur + 1), &len]);
        self.text(
            out,
            ADV_CAROUSEL_PANEL.0 + 16.0,
            ADV_CAROUSEL_PANEL.1 + 14.0,
            13.0,
            theme.dim,
            &item_hdr,
        );

        // Draw neighbor + center frames in carousel.
        let clip_x0 = ADV_CAROUSEL_PANEL.0 + 1.0;
        let clip_x1 = ADV_CAROUSEL_PANEL.0 + ADV_CAROUSEL_PANEL.2 - 1.0;
        for delta in [-1isize, 1, 0] {
            let idx_i = cur as isize + delta;
            if idx_i < 0 || idx_i >= len as isize {
                continue;
            }
            let idx = idx_i as usize;
            let Some(trophy) = col.archive.trophies.get(idx) else {
                continue;
            };
            let offset = delta as f32 + self.trophy_hub.carousel_slide;
            let Some((box_r, lit)) = adv_carousel_item_rect(offset) else {
                continue;
            };
            self.draw_carousel_slot_frame(
                out,
                theme,
                TrophyPreviewKey::Archive(idx),
                trophy,
                box_r,
                (clip_x0, clip_x1),
                delta == 0,
                lit,
            );
        }

        // Chevrons.
        if cur > 0 {
            self.hub_button(out, theme, ADV_PREV_BTN, "<", false, false);
        }
        if cur + 1 < len {
            self.hub_button(out, theme, ADV_NEXT_BTN, ">", false, false);
        }

        // Centered specimen caption underneath the 3D viewer box.
        let active_trophy = &col.archive.trophies[cur];
        let (name, ..) = self.trophy_meta(active_trophy);
        let name_s = truncate_label(&name, 30);
        let nw = self.text_width(16.0, &name_s);
        self.text(
            out,
            ADV_CAROUSEL_PANEL.0 + (ADV_CAROUSEL_PANEL.2 - nw) / 2.0,
            ADV_CENTRE_BOX.1 + ADV_CENTRE_BOX.3 + 18.0,
            16.0,
            theme.heading,
            &name_s,
        );
        let score_s = trf(Key::TrophyArchiveScoreCaps, &[&active_trophy.score]);
        let sw = self.text_width(13.0, &score_s);
        self.text(
            out,
            ADV_CAROUSEL_PANEL.0 + (ADV_CAROUSEL_PANEL.2 - sw) / 2.0,
            ADV_CENTRE_BOX.1 + ADV_CENTRE_BOX.3 + 42.0,
            13.0,
            theme.score_txt,
            &score_s,
        );

        // Full stats table in right-hand panel.
        let mut sy = ADV_INFO_PANEL.1 + 60.0;
        for (k, v) in self.trophy_detail_rows(active_trophy) {
            self.text(
                out,
                ADV_INFO_PANEL.0 + 14.0,
                sy,
                12.0,
                theme.dim,
                hub_label(k),
            );
            let vc = if k == "Score" {
                theme.score_txt
            } else if k == "Species" {
                theme.heading
            } else {
                theme.body
            };
            self.text(
                out,
                ADV_INFO_PANEL.0 + 90.0,
                sy,
                12.0,
                vc,
                &truncate_label(&v, 22),
            );
            self.fill(
                out,
                (ADV_INFO_PANEL.0 + 14.0, sy + 20.0, 250.0, 1.0),
                theme.border_lo,
            );
            sy += 27.0;
        }

        // Action controls.
        self.hub_button(
            out,
            theme,
            ADV_ARCH_MOVE_BTN,
            tr(Key::TrophyArchiveMoveToTrophyRoom),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            ADV_ARCH_SWAP_BTN,
            tr(Key::TrophyArchiveSwapWith),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            ADV_ARCH_DELETE_BTN,
            tr(Key::TrophyArchiveDelete),
            false,
            true,
        );
    }

    pub(super) fn draw_advanced_rooms_carousel(&self, out: &mut Vec<Sprite>, theme: &HubTheme) {
        self.term_panel(out, ADV_CAROUSEL_PANEL);
        self.term_panel(out, ADV_INFO_PANEL);
        self.term_box(out, ADV_CAROUSEL_PANEL, [0.0; 4], theme.border_lo);
        self.term_box(out, ADV_INFO_PANEL, [0.0; 4], theme.border_lo);

        let Some(col) = self.trophy_hub.collection.as_ref() else {
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + 24.0,
                ADV_CAROUSEL_PANEL.1 + 32.0,
                14.0,
                theme.err_txt,
                tr(Key::TrophyArchiveNoData),
            );
            return;
        };
        if col.rooms.is_empty() {
            self.hub_button(
                out,
                theme,
                ADV_NEW_ROOM_BTN,
                tr(Key::TrophyArchiveNewRoom),
                false,
                false,
            );
            return;
        }

        let len = col.rooms.len();
        let cur = self.trophy_hub.rooms_cursor.min(len - 1);
        let active_room = &col.rooms[cur];
        let room_hdr = trf(Key::TrophyArchiveRoomPosition, &[&(cur + 1), &len]);
        self.text(
            out,
            ADV_CAROUSEL_PANEL.0 + 16.0,
            ADV_CAROUSEL_PANEL.1 + 14.0,
            13.0,
            theme.dim,
            &room_hdr,
        );
        self.hub_button(
            out,
            theme,
            ADV_NEW_ROOM_BTN,
            tr(Key::TrophyArchiveNewRoom),
            false,
            false,
        );

        // 3D carousel preview for the selected room (and peeking neighbor rooms).
        let clip_x0 = ADV_CAROUSEL_PANEL.0 + 1.0;
        let clip_x1 = ADV_CAROUSEL_PANEL.0 + ADV_CAROUSEL_PANEL.2 - 1.0;
        for delta in [-1isize, 1, 0] {
            let idx_i = cur as isize + delta;
            if idx_i < 0 || idx_i >= len as isize {
                continue;
            }
            let idx = idx_i as usize;
            let room = &col.rooms[idx];
            let offset = delta as f32 + self.trophy_hub.carousel_slide;
            let Some((box_r, lit)) = adv_carousel_item_rect(offset) else {
                continue;
            };
            if let Some((slot, trophy)) = self.room_featured_trophy(room, delta == 0) {
                self.draw_carousel_slot_frame(
                    out,
                    theme,
                    TrophyPreviewKey::Room(room.id, slot),
                    &trophy,
                    box_r,
                    (clip_x0, clip_x1),
                    delta == 0,
                    lit,
                );
            } else {
                let x0 = box_r.0.max(clip_x0);
                let x1 = (box_r.0 + box_r.2).min(clip_x1);
                if x1 > x0 {
                    let cr = (x0, box_r.1, x1 - x0, box_r.3);
                    self.term_box(
                        out,
                        cr,
                        theme.well_bg,
                        if delta == 0 {
                            theme.border_hi
                        } else {
                            theme.border_lo
                        },
                    );
                    if delta == 0 {
                        let msg = tr(Key::TrophyArchiveEmptyRoomCaps);
                        let mw = self.text_width(13.0, msg);
                        self.text(
                            out,
                            cr.0 + (cr.2 - mw) / 2.0,
                            cr.1 + cr.3 / 2.0 - 8.0,
                            13.0,
                            theme.dim,
                            msg,
                        );
                    }
                }
            }
        }

        // Chevrons.
        if cur > 0 {
            self.hub_button(out, theme, ADV_PREV_BTN, "<", false, false);
        }
        if cur + 1 < len {
            self.hub_button(out, theme, ADV_NEXT_BTN, ">", false, false);
        }

        // Caption below the 3D viewer box.
        let featured = self.room_featured_trophy(active_room, true);
        if let Some((slot, trophy)) = featured {
            let (name, ..) = self.trophy_meta(&trophy);
            let cap = truncate_label(&name, 28);
            let cw = self.text_width(15.0, &cap);
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + (ADV_CAROUSEL_PANEL.2 - cw) / 2.0,
                ADV_CENTRE_BOX.1 + ADV_CENTRE_BOX.3 + 18.0,
                15.0,
                theme.heading,
                &cap,
            );
            let sub = trf(
                Key::TrophyArchivePedestalPoints,
                &[&format_args!("{:02}", slot + 1), &trophy.score],
            );
            let sw = self.text_width(12.0, &sub);
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + (ADV_CAROUSEL_PANEL.2 - sw) / 2.0,
                ADV_CENTRE_BOX.1 + ADV_CENTRE_BOX.3 + 42.0,
                12.0,
                theme.score_txt,
                &sub,
            );
        } else {
            let cap = truncate_label(&active_room.name, 28);
            let cw = self.text_width(15.0, &cap);
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + (ADV_CAROUSEL_PANEL.2 - cw) / 2.0,
                ADV_CENTRE_BOX.1 + ADV_CENTRE_BOX.3 + 22.0,
                15.0,
                theme.dim,
                &cap,
            );
        }

        // Right-hand panel: Room name, status, slot count + dino list + actions.
        self.text(
            out,
            ADV_INFO_PANEL.0 + 14.0,
            ADV_INFO_PANEL.1 + 14.0,
            15.0,
            theme.heading,
            &truncate_label(&active_room.name, 24),
        );
        let is_active = active_room.id == col.active_room_id;
        self.text(
            out,
            ADV_INFO_PANEL.0 + 14.0,
            ADV_INFO_PANEL.1 + 36.0,
            11.0,
            if is_active { theme.ok_txt } else { theme.dim },
            if is_active {
                tr(Key::TrophyArchiveActiveRoom)
            } else {
                tr(Key::TrophyArchiveSavedRoom)
            },
        );
        let occ = active_room.occupied_count();
        let slot_txt = room_slot_text(occ, ROOM_SLOTS);
        let sw = self.text_width(13.0, &slot_txt);
        self.text(
            out,
            ADV_INFO_PANEL.0 + ADV_INFO_PANEL.2 - 14.0 - sw,
            ADV_INFO_PANEL.1 + 35.0,
            13.0,
            theme.score_txt,
            &slot_txt,
        );
        self.draw_capacity_bar(
            out,
            theme,
            (ADV_INFO_PANEL.0 + 14.0, ADV_INFO_PANEL.1 + 56.0, 250.0, 8.0),
            occ,
            ROOM_SLOTS,
        );

        // List header.
        self.text(
            out,
            ADV_DINO_LIST_X,
            ADV_INFO_PANEL.1 + 82.0,
            11.0,
            theme.dim,
            tr(Key::TrophyArchiveColumnSpecies),
        );
        let pts_hdr = tr(Key::TrophyArchiveColumnScore);
        let pw = self.text_width(11.0, pts_hdr);
        self.text(
            out,
            ADV_DINO_LIST_X + ADV_DINO_LIST_W - pw,
            ADV_INFO_PANEL.1 + 82.0,
            11.0,
            theme.dim,
            pts_hdr,
        );
        self.fill(
            out,
            (
                ADV_DINO_LIST_X,
                ADV_INFO_PANEL.1 + 98.0,
                ADV_DINO_LIST_W,
                1.0,
            ),
            theme.border_hi,
        );

        let occupied = self.room_occupied_slots(active_room);
        let active_slot = featured.map(|(s, _)| s);
        if occupied.is_empty() {
            self.text(
                out,
                ADV_DINO_LIST_X,
                ADV_DINO_LIST_Y + 18.0,
                12.0,
                theme.dim,
                tr(Key::TrophyArchiveNonePlaced),
            );
        } else {
            let max_s = occupied.len().saturating_sub(ADV_DINO_VISIBLE_ROWS);
            let first = self.trophy_hub.room_dino_scroll.min(max_s);
            for (row, &(slot, trophy)) in occupied
                .iter()
                .skip(first)
                .take(ADV_DINO_VISIBLE_ROWS)
                .enumerate()
            {
                let rr = adv_dino_row_rect(row);
                let selected = active_slot == Some(slot);
                let hovered = self.trophy_hub.modal.is_none() && inside(self.cursor, rr);
                let bg = if selected || hovered {
                    theme.row_hover
                } else if row.is_multiple_of(2) {
                    theme.row_even
                } else {
                    theme.row_odd
                };
                self.term_box(
                    out,
                    rr,
                    bg,
                    if selected {
                        theme.accent
                    } else {
                        theme.border_lo
                    },
                );
                let (name, ..) = self.trophy_meta(&trophy);
                let name_col = if selected || hovered {
                    theme.inv_txt
                } else {
                    theme.heading
                };
                let score_col = if selected || hovered {
                    theme.inv_txt
                } else {
                    theme.score_txt
                };
                self.text(
                    out,
                    rr.0 + 8.0,
                    rr.1 + 9.0,
                    12.0,
                    name_col,
                    &truncate_label(&name, 19),
                );
                let st = trophy.score.to_string();
                let stw = self.text_width(12.0, &st);
                self.text(
                    out,
                    rr.0 + rr.2 - 8.0 - stw,
                    rr.1 + 9.0,
                    12.0,
                    score_col,
                    &st,
                );
            }
            if max_s > 0 {
                self.hub_button(out, theme, ADV_DINO_UP_BTN, "^", false, false);
                self.hub_button(out, theme, ADV_DINO_DOWN_BTN, "v", false, false);
            }
        }

        // Bottom controls.
        let can_delete = col.rooms.len() > 1;
        self.hub_button(
            out,
            theme,
            ADV_ROOM_VIEW_BTN,
            tr(Key::TrophyArchiveView),
            true,
            false,
        );
        self.hub_button(
            out,
            theme,
            ADV_ROOM_EDIT_BTN,
            tr(Key::TrophyArchiveEdit),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            ADV_ROOM_RENAME_BTN,
            tr(Key::TrophyArchiveRename),
            false,
            false,
        );
        if can_delete {
            self.hub_button(
                out,
                theme,
                ADV_ROOM_DELETE_BTN,
                tr(Key::TrophyArchiveDelete),
                false,
                true,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_carousel_slot_frame(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        key: TrophyPreviewKey,
        trophy: &Trophy,
        box_r: Rect,
        clip_x: (f32, f32),
        is_center: bool,
        lit: f32,
    ) {
        let x0 = box_r.0.max(clip_x.0);
        let x1 = (box_r.0 + box_r.2).min(clip_x.1);
        if x1 <= x0 {
            return;
        }
        let cr = (x0, box_r.1, x1 - x0, box_r.3);
        let border = if is_center {
            theme.accent
        } else {
            theme.border_lo
        };
        self.term_box(out, cr, palette::alpha(theme.well_bg, 0.92), border);

        let state = self
            .trophy_model_path(trophy)
            .map(|p| self.trophy_hub.previews.state(key, &p))
            .unwrap_or(PreviewState::Failed);

        match state {
            // The actual 3D model is drawn in `Scene::draw` right after HUD sprites.
            PreviewState::Ready => {}
            PreviewState::Pending => {
                if is_center {
                    let msg = tr(Key::TrophyArchiveLoadingSpecimen);
                    let mw = self.text_width(12.0, msg);
                    self.text(
                        out,
                        cr.0 + (cr.2 - mw) / 2.0,
                        cr.1 + cr.3 / 2.0 - 6.0,
                        12.0,
                        theme.dim,
                        msg,
                    );
                }
            }
            PreviewState::Failed => {
                if let Some(id) = self.trophy_species_pic(trophy) {
                    let (s, ox, oy) = self.canvas();
                    let pad = 6.0;
                    let ir = (
                        (box_r.0 + pad).max(clip_x.0),
                        box_r.1 + pad,
                        ((box_r.0 + box_r.2 - pad).min(clip_x.1) - (box_r.0 + pad).max(clip_x.0))
                            .max(0.0),
                        (box_r.3 - 2.0 * pad).max(0.0),
                    );
                    if ir.2 > 2.0 && ir.3 > 2.0 {
                        out.push(Sprite {
                            size: Some([ir.2 * s, ir.3 * s]),
                            color: [lit, lit, lit, 1.0],
                            ..Sprite::new(id, ox + ir.0 * s, oy + ir.1 * s, 1.0)
                        });
                    }
                } else if is_center {
                    let msg = tr(Key::TrophyArchiveNo3dPreview);
                    let mw = self.text_width(12.0, msg);
                    self.text(
                        out,
                        cr.0 + (cr.2 - mw) / 2.0,
                        cr.1 + cr.3 / 2.0 - 6.0,
                        12.0,
                        theme.dim,
                        msg,
                    );
                }
            }
        }
    }

    pub(super) fn draw_capacity_bar(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        bar_r: Rect,
        count: usize,
        cap: usize,
    ) {
        self.hub_panel(out, theme, bar_r, theme.bar_track, true);
        let frac = if cap > 0 {
            (count as f32 / cap as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if frac > 0.0 {
            let fill_col = if count >= cap {
                theme.bar_full
            } else {
                theme.bar_fill
            };
            self.fill(
                out,
                (
                    bar_r.0 + 1.0,
                    bar_r.1 + 1.0,
                    (bar_r.2 - 2.0) * frac,
                    (bar_r.3 - 2.0).max(1.0),
                ),
                fill_col,
            );
        }
    }

    // -----------------------------------------------------------------------
    // Classic & Standard DHC OS Grid / List Views
    // -----------------------------------------------------------------------
}
