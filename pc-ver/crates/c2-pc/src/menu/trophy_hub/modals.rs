//! Input of the hub's modals.

use super::label_text::HubButton;
use super::*;

impl Menu {
    pub(super) fn update_trophy_hub_modal(
        &mut self,
        modal: HubModal,
        input: &Input,
        drag_rows: isize,
    ) {
        if input.pressed(KeyCode::Escape) || (self.is_vanilla_trophy_hub() && input.right_clicked) {
            let of_waiting = matches!(
                modal,
                HubModal::ConfirmReplace { .. }
                    | HubModal::ConfirmDiscard
                    | HubModal::PickRoom {
                        source: MoveSource::Waiting,
                        ..
                    }
                    | HubModal::PickSwapTarget {
                        source: SwapFor::Waiting,
                        ..
                    }
            );
            self.trophy_hub.modal = of_waiting.then_some(HubModal::Waiting);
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
                for (r, button, _) in room_choice_buttons(can_delete) {
                    if inside(self.cursor, r) {
                        match button {
                            HubButton::View => {
                                self.trophy_hub.modal = None;
                                self.enter_trophy_room_3d(room_id);
                            }
                            HubButton::Edit => {
                                self.trophy_hub.modal = None;
                                self.trophy_hub.room_edit =
                                    Some(RoomEditState { room_id, scroll: 0 });
                            }
                            HubButton::Rename => {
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
                            HubButton::DeleteRoom => {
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
            HubModal::CreateRoom { mut draft } => {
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
                    self.action_create_named_room(draft);
                    return;
                }
                if input.clicked && inside(self.cursor, cancel_r) {
                    self.trophy_hub.modal = None;
                    return;
                }
                if changed || input.clicked {
                    self.trophy_hub.modal = Some(HubModal::CreateRoom { draft });
                }
            }
            HubModal::ConfirmDeleteRoom { room_id, count } => match self.confirm_answer(input) {
                Some(true) => self.action_delete_room(room_id, count),
                Some(false) => self.trophy_hub.modal = None,
                None => {}
            },
            HubModal::ArchiveDetail { archive_index } => {
                if !input.clicked {
                    return;
                }
                for (r, button, _) in archive_detail_buttons() {
                    if inside(self.cursor, r) {
                        match button {
                            HubButton::MoveToTrophyRoom => {
                                self.trophy_hub.modal = Some(HubModal::PickRoom {
                                    source: MoveSource::Archive {
                                        index: archive_index,
                                    },
                                    scroll: 0,
                                });
                            }
                            HubButton::SwapWith => {
                                let first_room = self
                                    .trophy_hub
                                    .collection
                                    .as_ref()
                                    .and_then(|c| c.rooms.first().map(|rm| rm.id));
                                self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                                    source: SwapFor::Trophy(TrophySource::Archive {
                                        index: archive_index,
                                    }),
                                    selected_room: first_room,
                                    scroll: 0,
                                });
                            }
                            HubButton::Delete => {
                                self.trophy_hub.modal = Some(HubModal::ConfirmDeleteTrophy {
                                    target: TrophySource::Archive {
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
                for (r, button, _) in room_trophy_buttons() {
                    if inside(self.cursor, r) {
                        match button {
                            HubButton::MoveToArchive => {
                                self.action_move_room_to_archive(room_id, slot)
                            }
                            HubButton::MoveToRoom => {
                                self.trophy_hub.modal = Some(HubModal::PickRoom {
                                    source: MoveSource::Room { room_id, slot },
                                    scroll: 0,
                                });
                            }
                            HubButton::SwapWith => {
                                let other_room =
                                    self.trophy_hub.collection.as_ref().and_then(|c| {
                                        c.rooms
                                            .iter()
                                            .find(|rm| rm.id != room_id)
                                            .or_else(|| c.rooms.first())
                                            .map(|rm| rm.id)
                                    });
                                self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                                    source: SwapFor::Trophy(TrophySource::Room { room_id, slot }),
                                    selected_room: other_room,
                                    scroll: 0,
                                });
                            }
                            HubButton::Delete => {
                                self.trophy_hub.modal = Some(HubModal::ConfirmDeleteTrophy {
                                    target: TrophySource::Room { room_id, slot },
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
                let rooms: Vec<(RoomId, String, bool)> = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .map(|c| {
                        c.rooms
                            .iter()
                            .filter(|r| match source {
                                MoveSource::Archive { .. } | MoveSource::Waiting => true,
                                MoveSource::Room { room_id, .. } => r.id != room_id,
                            })
                            .map(|r| (r.id, r.name.clone(), r.first_empty_slot().is_none()))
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
                    self.trophy_hub.modal =
                        (source == MoveSource::Waiting).then_some(HubModal::Waiting);
                    return;
                }
                if inside(self.cursor, picker_create_rect()) {
                    self.action_move_to_room(source, None);
                    return;
                }
                for (row, &(target_room_id, _, is_full)) in rooms
                    .iter()
                    .skip(scroll.min(max_s))
                    .take(PICKER_VISIBLE_ROWS)
                    .enumerate()
                {
                    if inside(self.cursor, picker_row_rect(row)) {
                        if self.is_vanilla_trophy_hub() && is_full {
                            return;
                        }
                        self.action_move_to_room(source, Some(target_room_id));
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
                    self.trophy_hub.modal =
                        (source == SwapFor::Waiting).then_some(HubModal::Waiting);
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
                        match source {
                            SwapFor::Trophy(source) => self.action_swap(source, candidate),
                            SwapFor::Waiting => self.ask_replace(candidate),
                        }
                        return;
                    }
                }
                if !inside(self.cursor, picker_modal_rect()) {
                    self.trophy_hub.modal = None;
                }
            }
            HubModal::Waiting => self.click_waiting(input),
            HubModal::ConfirmReplace { target } => {
                if let Some(yes) = self.confirm_answer(input) {
                    if yes {
                        self.action_replace(target);
                    } else {
                        self.trophy_hub.modal = Some(HubModal::Waiting);
                    }
                }
            }
            HubModal::ConfirmDiscard => {
                if let Some(yes) = self.confirm_answer(input) {
                    if yes {
                        self.action_discard();
                    } else {
                        self.trophy_hub.modal = Some(HubModal::Waiting);
                    }
                }
            }
            HubModal::ConfirmDeleteTrophy { target } => match self.confirm_answer(input) {
                Some(true) => self.action_delete_trophy(target),
                Some(false) => self.trophy_hub.modal = None,
                None => {}
            },
        }
    }

    /// The answer given to a confirmation: yes, no (or a press beside it), or
    /// none yet.
    fn confirm_answer(&self, input: &Input) -> Option<bool> {
        if !input.clicked {
            return None;
        }
        let (confirm_r, cancel_r) = confirm_buttons();
        if inside(self.cursor, confirm_r) {
            return Some(true);
        }
        let no = inside(self.cursor, cancel_r) || !inside(self.cursor, confirm_modal_rect());
        no.then_some(false)
    }

    /// Tabs shown at top of the Swap picker.
    pub(super) fn swap_tab_options(&self, source: SwapFor) -> Vec<Option<RoomId>> {
        let mut out: Vec<Option<RoomId>> = self
            .trophy_hub
            .collection
            .as_ref()
            .map(|c| c.rooms.iter().map(|r| Some(r.id)).collect())
            .unwrap_or_default();
        // Archive entries don't change places with each other.
        if !matches!(source, SwapFor::Trophy(TrophySource::Archive { .. })) {
            out.push(None);
        }
        out
    }

    /// Occupied swap targets under `selected_room` (`None` = Archive).
    pub(super) fn swap_candidates(
        &self,
        source: SwapFor,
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
                            (t.is_some() && SwapFor::Trophy(cand) != source).then_some(cand)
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
