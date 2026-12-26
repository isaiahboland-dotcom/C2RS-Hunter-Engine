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
                // One past the rooms is the "+ New Room" slot.
                let cur = self.trophy_hub.rooms_cursor.min(col.rooms.len());
                // Edit mode shows only its own room.
                let deltas: &[isize] = if self.trophy_hub.room_edit.is_some() {
                    &[0]
                } else {
                    &[-1, 0, 1]
                };
                for &delta in deltas {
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
        {
            return Vec::new();
        }
        let (s, ox, oy) = self.canvas();
        let ag = self.adv_geom();
        let c = ag.carousel;
        let clip = (ox + (c.0 + 1.0) * s, ox + (c.0 + c.2 - 1.0) * s);
        let mut entries = self.adv_carousel_entries();
        entries.sort_by(|a, b| b.2.abs().total_cmp(&a.2.abs()));
        let mut out = Vec::new();
        for (key, path, offset) in entries {
            if self.trophy_hub.previews.state(key, &path) != previews::PreviewState::Ready {
                continue;
            }
            let Some((r, lit)) = ag.item(offset) else {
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
        if !self.advanced_ui() {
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
            // Edit mode stays on its room.
            HubTab::Rooms if self.trophy_hub.room_edit.is_some() => {}
            HubTab::Rooms => {
                // The last step is the "+ New Room" slot.
                let next = (self.trophy_hub.rooms_cursor as isize + delta)
                    .clamp(0, col.rooms.len() as isize) as usize;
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
        let ag = self.adv_geom();
        let canvas_pt = |p: (f32, f32)| ((p.0 - ox) / s, (p.1 - oy) / s);

        // Horizontal finger swipe on the 3D carousel (Android).
        for f in &input.lifted {
            let start = canvas_pt(f.start);
            if !inside(Some(start), ag.carousel) {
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
        if input.scroll.abs() > 0.5 && inside(self.cursor, ag.carousel) {
            self.step_carousel(if input.scroll > 0.0 { -1 } else { 1 });
        } else if drag_rows != 0
            && self.trophy_hub.tab == HubTab::Rooms
            && inside(self.cursor, ag.info)
        {
            self.scroll_adv_room_dino_list(drag_rows);
        }

        if (input.pressed(KeyCode::Enter) || input.pressed(KeyCode::Space)) && self.on_new_room() {
            self.create_room_in_carousel();
            return;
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
            self.trophy_hub.carousel_slide = 0.0;
            return;
        }
        if inside(self.cursor, self.hub_tab_hits()[1]) {
            self.trophy_hub.tab = HubTab::Archive;
            self.trophy_hub.room_edit = None;
            self.trophy_hub.carousel_slide = 0.0;
            return;
        }

        if inside(self.cursor, ag.prev()) {
            self.step_carousel(-1);
            return;
        }
        if inside(self.cursor, ag.next()) {
            self.step_carousel(1);
            return;
        }
        // Clicking a peeking neighbor cycles the carousel.
        for (offset, step) in [(-1.0, -1), (1.0, 1)] {
            if let Some((r, _)) = ag.item(offset) {
                if inside(self.cursor, r) && inside(self.cursor, ag.carousel) {
                    self.step_carousel(step);
                    return;
                }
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
        let ag = self.adv_geom();
        if inside(self.cursor, ag.arch_move()) {
            self.trophy_hub.modal = Some(HubModal::PickRoom {
                source: MoveSource::Archive { index: idx },
                scroll: 0,
            });
        } else if inside(self.cursor, ag.arch_swap()) {
            let first_room = col.rooms.first().map(|rm| rm.id);
            self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                source: SwapFor::Trophy(TrophySource::Archive { index: idx }),
                selected_room: first_room,
                scroll: 0,
            });
        } else if inside(self.cursor, ag.arch_delete()) {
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

    /// Whether the Rooms carousel is on its "+ New Room" slot.
    pub(super) fn on_new_room(&self) -> bool {
        self.trophy_hub.tab == HubTab::Rooms
            && self
                .trophy_hub
                .collection
                .as_ref()
                .is_some_and(|c| self.trophy_hub.rooms_cursor >= c.rooms.len())
    }

    /// Makes a room and leaves the carousel on it.
    fn create_room_in_carousel(&mut self) {
        if !self.action_create_room() {
            return;
        }
        if let Some(col) = self.trophy_hub.collection.as_ref() {
            self.trophy_hub.rooms_cursor = col.rooms.len().saturating_sub(1);
            self.trophy_hub.room_preview_slot = None;
            self.trophy_hub.room_dino_scroll = 0;
        }
    }

    pub(super) fn click_advanced_rooms(&mut self) {
        let ag = self.adv_geom();
        if self.on_new_room() {
            if inside(self.cursor, ag.centre()) {
                self.create_room_in_carousel();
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

        if self.trophy_hub.room_edit.is_some() {
            if !self.click_adv_dino_actions(room_id, &occ_slots) {
                self.click_adv_dino_list(&occ_slots);
            }
            return;
        }
        if inside(self.cursor, ag.view_btn(can_delete)) {
            self.enter_trophy_room_3d(room_id);
            return;
        }
        if inside(self.cursor, ag.edit_btn(can_delete)) {
            // Nothing is selected until the player picks a dinosaur.
            self.trophy_hub.room_preview_slot = None;
            self.trophy_hub.room_edit = Some(RoomEditState { room_id, scroll: 0 });
            return;
        }
        if inside(self.cursor, ag.rename_btn(can_delete)) {
            self.trophy_hub.modal = Some(HubModal::RenameRoom {
                room_id,
                draft: room_name,
            });
            return;
        }
        if can_delete && inside(self.cursor, ag.delete_btn()) {
            self.trophy_hub.modal = Some(HubModal::ConfirmDeleteRoom {
                room_id,
                count: occ_slots.len(),
            });
            return;
        }
        self.click_adv_dino_list(&occ_slots);
    }

    /// A press on one of Edit mode's choices for the selected dinosaur:
    /// whether it was one.
    fn click_adv_dino_actions(&mut self, room_id: RoomId, occupied: &[(usize, Trophy)]) -> bool {
        let Some(slot) = self
            .trophy_hub
            .room_preview_slot
            .filter(|&slot| occupied.iter().any(|&(s, _)| s == slot))
        else {
            return false;
        };
        let ag = self.adv_geom();
        if inside(self.cursor, ag.dino_move()) {
            self.trophy_hub.modal = Some(HubModal::PickRoom {
                source: MoveSource::Room { room_id, slot },
                scroll: 0,
            });
        } else if inside(self.cursor, ag.dino_archive()) {
            self.action_move_room_to_archive(room_id, slot);
        } else if inside(self.cursor, ag.dino_delete()) {
            self.trophy_hub.modal = Some(HubModal::ConfirmDeleteTrophy {
                target: TrophySource::Room { room_id, slot },
            });
        } else {
            return false;
        }
        true
    }

    /// A press on the panel's dinosaur list or its scroll buttons.
    fn click_adv_dino_list(&mut self, occupied: &[(usize, Trophy)]) {
        let ag = self.adv_geom();
        let max_s = occupied.len().saturating_sub(ADV_DINO_VISIBLE_ROWS);
        if max_s > 0 {
            if inside(self.cursor, ag.dino_up()) {
                self.trophy_hub.room_dino_scroll =
                    self.trophy_hub.room_dino_scroll.saturating_sub(1);
                return;
            }
            if inside(self.cursor, ag.dino_down()) {
                self.trophy_hub.room_dino_scroll =
                    (self.trophy_hub.room_dino_scroll + 1).min(max_s);
                return;
            }
        }
        let first = self.trophy_hub.room_dino_scroll.min(max_s);
        for (row, &(slot, _)) in occupied
            .iter()
            .skip(first)
            .take(ADV_DINO_VISIBLE_ROWS)
            .enumerate()
        {
            if inside(self.cursor, ag.dino_row(row)) {
                self.trophy_hub.room_preview_slot = Some(slot);
                return;
            }
        }
    }
}
