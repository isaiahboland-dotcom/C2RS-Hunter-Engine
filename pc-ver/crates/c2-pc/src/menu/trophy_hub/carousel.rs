//! The Advanced DHC OS 3D carousels: their entries, previews and input.

use super::*;

impl Menu {
    /// Returns the `(slot, Trophy)` currently featured in the Rooms 3D carousel.
    pub(super) fn room_featured_trophy(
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
    pub(super) fn adv_carousel_entries(&self) -> Vec<(TrophyPreviewKey, PathBuf, f32)> {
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

    /// Updates the Advanced DHC OS 3D preview worker cache for the visible carousel items.
    pub(super) fn update_trophy_hub_previews(&mut self, gpu: &Gpu, dt: f32) {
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

    pub(super) fn step_carousel(&mut self, delta: isize) {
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

    pub(super) fn update_advanced_carousel_input(&mut self, input: &Input, drag_rows: isize) {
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
        if self.click_waiting_badge() {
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

    pub(super) fn click_advanced_archive(&mut self) {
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
                source: SwapFor::Trophy(TrophySource::Archive { index: idx }),
                selected_room: first_room,
                scroll: 0,
            });
        } else if inside(self.cursor, ADV_ARCH_DELETE_BTN) {
            self.trophy_hub.modal = Some(HubModal::ConfirmDeleteTrophy {
                target: TrophySource::Archive { index: idx },
            });
        }
    }

    pub(super) fn scroll_adv_room_dino_list(&mut self, delta: isize) {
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

    pub(super) fn click_advanced_rooms(&mut self) {
        if inside(self.cursor, ADV_NEW_ROOM_BTN) {
            if !self.action_create_room() {
                return;
            }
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
}
