//! Input of the hub's modals.

use super::*;

impl Menu {
    pub(super) fn update_trophy_hub_modal(
        &mut self,
        modal: HubModal,
        input: &Input,
        drag_rows: isize,
    ) {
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
}
