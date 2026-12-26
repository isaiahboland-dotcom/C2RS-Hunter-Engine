//! The Advanced DHC OS carousels and their side panels.

use super::super::super::terminal::palette::{DINO, HI, LO, MD};
use super::*;

impl Menu {
    pub(super) fn draw_advanced_archive_carousel(&self, out: &mut Vec<Sprite>, theme: &HubTheme) {
        let ag = self.adv_geom();
        let (car, info) = (ag.carousel, ag.info);
        self.draw_adv_panels(out, ag);

        let Some(col) = self.trophy_hub.collection.as_ref() else {
            self.text(
                out,
                car.0 + 24.0,
                car.1 + 32.0,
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
            info.0 + 14.0,
            info.1 + 14.0,
            15.0,
            theme.heading,
            &cap_hdr,
        );
        self.draw_capacity_bar(
            out,
            theme,
            (info.0 + 14.0, info.1 + 40.0, 250.0, 8.0),
            col.archive.len(),
            col.archive.cap(),
        );

        if col.archive.is_empty() {
            let msg = tr(Key::TrophyArchiveEmptyCaps);
            self.text_centred(out, car, car.1 + 206.0, 14.0, theme.dim, msg);
            self.text(
                out,
                info.0 + 14.0,
                info.1 + 72.0,
                12.0,
                theme.dim,
                tr(Key::TrophyArchiveEmptyNote1),
            );
            self.text(
                out,
                info.0 + 14.0,
                info.1 + 90.0,
                12.0,
                theme.dim,
                tr(Key::TrophyArchiveEmptyNote2),
            );
            return;
        }

        let len = col.archive.len();
        let cur = self.trophy_hub.archive_cursor.min(len - 1);
        let item_hdr = trf(Key::TrophyArchiveSpecimen, &[&(cur + 1), &len]);
        self.text_centred(out, car, car.1 + 12.0, 12.0, LO(), &item_hdr);

        // Neighbours first, then the centred specimen.
        let clip = (car.0 + 1.0, car.0 + car.2 - 1.0);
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
            let Some((box_r, lit)) = ag.item(offset) else {
                continue;
            };
            let key = TrophyPreviewKey::Archive(idx);
            self.draw_carousel_slot(out, theme, key, trophy, box_r, clip, delta == 0, lit);
        }
        self.draw_chevrons(out, ag, cur > 0, cur + 1 < len);

        // Under the specimen: its name and score.
        let active_trophy = &col.archive.trophies[cur];
        let (name, ..) = self.trophy_meta(active_trophy);
        let score_s = trf(Key::TrophyArchiveScoreCaps, &[&active_trophy.score]);
        self.draw_carousel_caption(out, ag, &name, DINO(), &score_s);

        // Full stats table in right-hand panel.
        let mut sy = info.1 + 60.0;
        for (k, v) in self.trophy_detail_rows(active_trophy) {
            self.text(out, info.0 + 14.0, sy, 12.0, theme.dim, hub_label(k));
            let vc = if k == "Score" {
                theme.score_txt
            } else if k == "Species" {
                theme.heading
            } else {
                theme.body
            };
            self.text(out, info.0 + 90.0, sy, 12.0, vc, &truncate_label(&v, 22));
            self.fill(out, (info.0 + 14.0, sy + 20.0, 250.0, 1.0), theme.border_lo);
            sy += 27.0;
        }

        // Action controls.
        self.hub_button(
            out,
            theme,
            ag.arch_move(),
            tr(Key::TrophyArchiveMoveToTrophyRoom),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            ag.arch_swap(),
            tr(Key::TrophyArchiveSwapWith),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            ag.arch_delete(),
            tr(Key::TrophyArchiveDelete),
            false,
            true,
        );
    }

    pub(super) fn draw_advanced_rooms_carousel(&self, out: &mut Vec<Sprite>, theme: &HubTheme) {
        let ag = self.adv_geom();
        let (car, info) = (ag.carousel, ag.info);
        self.draw_adv_panels(out, ag);

        let Some(col) = self.trophy_hub.collection.as_ref() else {
            self.text(
                out,
                car.0 + 24.0,
                car.1 + 32.0,
                14.0,
                theme.err_txt,
                tr(Key::TrophyArchiveNoData),
            );
            return;
        };
        let len = col.rooms.len();
        // One past the rooms is the "+ New Room" slot.
        let cur = self.trophy_hub.rooms_cursor.min(len);
        if cur < len {
            let room_hdr = trf(Key::TrophyArchiveRoomPosition, &[&(cur + 1), &len]);
            self.text_centred(out, car, car.1 + 12.0, 12.0, LO(), &room_hdr);
        }

        // The selected room's preview between its peeking neighbours.
        let clip = (car.0 + 1.0, car.0 + car.2 - 1.0);
        for delta in [-1isize, 1, 0] {
            let idx_i = cur as isize + delta;
            if idx_i < 0 || idx_i > len as isize {
                continue;
            }
            let idx = idx_i as usize;
            let offset = delta as f32 + self.trophy_hub.carousel_slide;
            let Some((box_r, lit)) = ag.item(offset) else {
                continue;
            };
            let Some(room) = col.rooms.get(idx) else {
                self.draw_new_room_slot(out, theme, car, box_r, delta == 0);
                continue;
            };
            if let Some((slot, trophy)) = self.room_featured_trophy(room, delta == 0) {
                let key = TrophyPreviewKey::Room(room.id, slot);
                self.draw_carousel_slot(out, theme, key, &trophy, box_r, clip, delta == 0, lit);
            } else {
                let on = if delta == 0 { 1.0 } else { 0.0 };
                self.prep_stand(out, box_r, clip, lit, on, self.trophy_hub.clock);
                if delta == 0 {
                    let msg = tr(Key::TrophyArchiveEmptyRoomCaps);
                    let y = box_r.1 + box_r.3 / 2.0 - 8.0;
                    self.text_centred(out, box_r, y, 13.0, theme.dim, msg);
                }
            }
        }
        self.draw_chevrons(out, ag, cur > 0, cur < len);
        // The new room's slot has no caption and nothing to say on the right.
        let Some(active_room) = col.rooms.get(cur) else {
            return;
        };

        let featured = self.room_featured_trophy(active_room, true);
        if let Some((slot, trophy)) = featured {
            let (name, ..) = self.trophy_meta(&trophy);
            let sub = trf(
                Key::TrophyArchivePedestalPoints,
                &[&format_args!("{:02}", slot + 1), &trophy.score],
            );
            self.draw_carousel_caption(out, ag, &name, DINO(), &sub);
        } else {
            self.draw_carousel_caption(out, ag, &active_room.name, theme.dim, "");
        }

        // Right-hand panel: Room name, status, slot count + dino list + actions.
        self.text(
            out,
            info.0 + 14.0,
            info.1 + 14.0,
            15.0,
            theme.heading,
            &truncate_label(&active_room.name, 24),
        );
        let is_active = active_room.id == col.active_room_id;
        self.text(
            out,
            info.0 + 14.0,
            info.1 + 36.0,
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
            info.0 + info.2 - 14.0 - sw,
            info.1 + 35.0,
            13.0,
            theme.score_txt,
            &slot_txt,
        );
        self.draw_capacity_bar(
            out,
            theme,
            (info.0 + 14.0, info.1 + 56.0, 250.0, 8.0),
            occ,
            ROOM_SLOTS,
        );

        // List header.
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

        let occupied = self.room_occupied_slots(active_room);
        let active_slot = featured.map(|(s, _)| s);
        if occupied.is_empty() {
            self.text(
                out,
                list.0,
                list.1 + 18.0,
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
                let rr = ag.dino_row(row);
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
                self.hub_button(out, theme, ag.dino_up(), "^", false, false);
                self.hub_button(out, theme, ag.dino_down(), "v", false, false);
            }
        }

        // Bottom controls.
        let can_delete = col.rooms.len() > 1;
        self.hub_button(
            out,
            theme,
            ag.view_btn(),
            tr(Key::TrophyArchiveView),
            true,
            false,
        );
        self.hub_button(
            out,
            theme,
            ag.edit_btn(),
            tr(Key::TrophyArchiveEdit),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            ag.rename_btn(),
            tr(Key::TrophyArchiveRename),
            false,
            false,
        );
        if can_delete {
            self.hub_button(
                out,
                theme,
                ag.delete_btn(),
                tr(Key::TrophyArchiveDelete),
                false,
                true,
            );
        }
    }

    /// The panels, as the hunt menu draws its survey: borderless.
    fn draw_adv_panels(&self, out: &mut Vec<Sprite>, ag: AdvGeom) {
        self.term_panel(out, ag.carousel);
        self.fill(out, ag.info, palette::BG());
        self.term_panel(out, ag.info);
    }

    /// `t` centred on `r`'s width at `y`, cut to it.
    fn text_centred(&self, out: &mut Vec<Sprite>, r: Rect, y: f32, px: f32, c: [f32; 4], t: &str) {
        let x = r.0 + (r.2 - self.text_width(px, t)).max(0.0) / 2.0;
        self.text(out, x, y, px, c, t);
    }

    /// The name in capitals under the centred item, and the line under it.
    fn draw_carousel_caption(
        &self,
        out: &mut Vec<Sprite>,
        ag: AdvGeom,
        name: &str,
        colour: [f32; 4],
        sub: &str,
    ) {
        let mid = ag.centre();
        let y = mid.1 + mid.3 + 12.0;
        let name = truncate_label(&name.to_uppercase(), 30);
        self.text_centred(out, ag.carousel, y, 14.0, colour, &name);
        if !sub.is_empty() {
            self.text_centred(out, ag.carousel, y + 22.0, 12.0, MD(), sub);
        }
    }

    /// The hunt menu's bare chevrons.
    fn draw_chevrons(&self, out: &mut Vec<Sprite>, ag: AdvGeom, prev: bool, next: bool) {
        for (r, label, shown) in [(ag.prev(), "<", prev), (ag.next(), ">", next)] {
            if !shown {
                continue;
            }
            let c = if inside(self.cursor, r) { HI() } else { MD() };
            let x = r.0 + (r.2 - self.text_width(14.0, label)) / 2.0;
            self.text(out, x, r.1 + (r.3 - 16.0) / 2.0, 14.0, c, label);
        }
    }

    /// The extra slot after the rooms: words with no box or model. As a
    /// neighbour it is kept inside the carousel, clear of the chevrons.
    fn draw_new_room_slot(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        car: Rect,
        box_r: Rect,
        is_center: bool,
    ) {
        let label = tr(Key::TrophyArchiveNewRoom);
        let tw = self.text_width(14.0, label);
        let edge = car.0 + 30.0;
        let x = (box_r.0 + (box_r.2 - tw) / 2.0).clamp(edge, car.0 + car.2 - 30.0 - tw);
        let col = if is_center && inside(self.cursor, box_r) {
            theme.hover_txt
        } else if is_center {
            theme.heading
        } else {
            theme.dim
        };
        // A neighbour sits high, clear of the centred item's words.
        let y = if is_center {
            box_r.1 + box_r.3 / 2.0 - 8.0
        } else {
            box_r.1 + 8.0
        };
        self.text(out, x, y, 14.0, col, label);
    }

    /// One carousel item: its hologram stand and, until or unless its model
    /// shows, a word or the species picture.
    #[allow(clippy::too_many_arguments)]
    fn draw_carousel_slot(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        key: TrophyPreviewKey,
        trophy: &Trophy,
        box_r: Rect,
        clip: (f32, f32),
        is_center: bool,
        lit: f32,
    ) {
        let state = self
            .trophy_model_path(trophy)
            .map(|p| self.trophy_hub.previews.state(key, &p))
            .unwrap_or(PreviewState::Failed);
        let y = box_r.1 + box_r.3 / 2.0 - 6.0;

        match state {
            // The actual 3D model is drawn in `Scene::draw` right after HUD sprites.
            PreviewState::Ready | PreviewState::Pending => {
                let on = if is_center { 1.0 } else { 0.0 };
                self.prep_stand(out, box_r, clip, lit, on, self.trophy_hub.clock);
                if is_center && state == PreviewState::Pending {
                    let msg = tr(Key::TrophyArchiveLoadingSpecimen);
                    self.text_centred(out, box_r, y, 12.0, theme.dim, msg);
                }
            }
            PreviewState::Failed => {
                if let Some(id) = self.trophy_species_pic(trophy) {
                    self.prep_picture(out, Some(id), box_r, clip, lit);
                } else if is_center {
                    let msg = tr(Key::TrophyArchiveNo3dPreview);
                    self.text_centred(out, box_r, y, 12.0, theme.dim, msg);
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
