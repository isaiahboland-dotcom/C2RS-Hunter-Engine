//! The choice for a trophy that found no space: the room and the Archive were
//! full when its hunt was saved.

use super::label_text::HubButton;
use super::*;

impl Menu {
    /// The first waiting trophy.
    pub(super) fn waiting_trophy(&self) -> Option<Trophy> {
        let col = self.trophy_hub.collection.as_ref()?;
        col.pending_overflow.first().map(|p| p.trophy)
    }

    /// The trophy `source` stands for.
    pub(super) fn trophy_at(&self, source: TrophySource) -> Option<Trophy> {
        let col = self.trophy_hub.collection.as_ref()?;
        match source {
            TrophySource::Archive { index } => col.archive.trophies.get(index).copied(),
            TrophySource::Room { room_id, slot } => {
                col.room(room_id)?.trophies.get(slot).copied().flatten()
            }
        }
    }

    /// Offers the choice while something waits.
    pub(super) fn offer_waiting(&mut self) {
        self.trophy_hub.making_space = false;
        let offer = self.trophy_hub.waiting() > 0 && !self.trophy_hub.view_only;
        self.trophy_hub.modal = offer.then_some(HubModal::Waiting);
    }

    /// The choice comes back once the player has made space for it.
    pub(super) fn back_to_waiting(&mut self) {
        let space = self.trophy_hub.collection.as_ref().is_some_and(|c| {
            !c.archive.is_full() || c.rooms.iter().any(|r| r.first_empty_slot().is_some())
        });
        if self.trophy_hub.making_space && space {
            self.trophy_hub.room_edit = None;
            self.offer_waiting();
        }
    }

    pub(super) fn waiting_archive_has_space(&self) -> bool {
        let col = self.trophy_hub.collection.as_ref();
        col.is_some_and(|c| !c.archive.is_full())
    }

    pub(super) fn click_waiting(&mut self, input: &Input) {
        if !input.clicked {
            return;
        }
        let buttons = waiting_buttons(self.waiting_archive_has_space());
        let Some((_, button, _)) = buttons.into_iter().find(|(r, ..)| inside(self.cursor, *r))
        else {
            return;
        };
        self.press_waiting(button);
    }

    pub(super) fn press_waiting(&mut self, button: HubButton) {
        match button {
            HubButton::MoveToRoom => {
                self.trophy_hub.modal = Some(HubModal::PickRoom {
                    source: MoveSource::Waiting,
                    scroll: 0,
                });
            }
            HubButton::MoveToArchive => {
                if self
                    .change_trophies(|col| col.resolve_overflow_to_archive(0))
                    .is_some()
                {
                    let (len, cap) = self
                        .trophy_hub
                        .collection
                        .as_ref()
                        .map_or((0, 0), |c| (c.archive.len(), c.archive.cap()));
                    self.trophy_hub
                        .set_info(trf(Key::TrophyArchiveMovedToArchive, &[&len, &cap]));
                }
                self.offer_waiting();
            }
            HubButton::ReplaceAnother => {
                self.trophy_hub.modal = Some(HubModal::PickSwapTarget {
                    source: SwapFor::Waiting,
                    selected_room: self
                        .trophy_hub
                        .collection
                        .as_ref()
                        .map(|c| c.active_room_id),
                    scroll: 0,
                });
            }
            HubButton::MakeSpace => {
                self.trophy_hub.modal = None;
                self.trophy_hub.room_edit = None;
                self.trophy_hub.tab = HubTab::Archive;
                self.trophy_hub.making_space = true;
            }
            HubButton::Discard => self.trophy_hub.modal = Some(HubModal::ConfirmDiscard),
            _ => self.trophy_hub.modal = None,
        }
    }

    /// Asks before `target` is deleted for the waiting trophy; a locked one
    /// can't be picked.
    pub(super) fn ask_replace(&mut self, target: TrophySource) {
        if self.trophy_at(target).is_some_and(|t| t.locked()) {
            self.trophy_hub
                .set_err(TrophyError::TrophyLocked.to_string());
            return;
        }
        self.trophy_hub.notice = None;
        self.trophy_hub.modal = Some(HubModal::ConfirmReplace { target });
    }

    /// Keeps the waiting trophy in the place of `target`, which is deleted.
    pub(super) fn action_replace(&mut self, target: TrophySource) {
        let done = self.change_trophies(|col| match target {
            TrophySource::Archive { index } => col.resolve_overflow_swap_archive(0, index),
            TrophySource::Room { room_id, slot } => {
                col.resolve_overflow_swap_room(0, room_id, slot)
            }
        });
        if done.is_some() {
            self.trophy_hub
                .set_info(tr(Key::TrophyArchiveTrophyDeleted));
        }
        self.offer_waiting();
    }

    pub(super) fn action_discard(&mut self) {
        if self
            .change_trophies(|col| col.resolve_overflow_discard(0))
            .is_some()
        {
            self.trophy_hub
                .set_info(tr(Key::TrophyArchiveTrophyDeleted));
        }
        self.offer_waiting();
    }

    /// Before a hunt that keeps trophies: whether it can start. Waiting
    /// trophies are settled first, and a collection that can't be read is
    /// said once.
    pub(in crate::menu) fn trophies_ready(&mut self) -> bool {
        if self.pc.multi_trophy_room == 0 {
            return true;
        }
        let Some(me) = self.me() else {
            return true;
        };
        match save::collection::readiness(me) {
            Readiness::Ready => true,
            Readiness::Waiting(_) => {
                self.open_trophy_hub();
                self.trophy_hub
                    .set_err(tr(Key::TrophyArchiveWaitingBeforeHunt));
                false
            }
            Readiness::Closed(_) => {
                if !save::collection::first_warning(me) {
                    return true;
                }
                self.open_trophy_hub();
                false
            }
        }
    }

    /// Back from a hunt that left trophies waiting: the choice comes first.
    pub(in crate::menu) fn offer_waiting_after_hunt(&mut self) {
        let waiting = self.pc.multi_trophy_room != 0
            && self
                .me()
                .is_some_and(|me| matches!(save::collection::readiness(me), Readiness::Waiting(_)));
        if waiting {
            self.open_trophy_hub();
        }
    }
}

/// Seams for the menu tests, which press what the player would.
#[cfg(test)]
impl Menu {
    /// Where the choice's button with these words is.
    pub(in crate::menu) fn waiting_button(&self, words: &str) -> Option<Rect> {
        self.trophy_hub.modal.as_ref()?;
        waiting_buttons(self.waiting_archive_has_space())
            .into_iter()
            .find(|(_, button, _)| button.text() == words)
            .map(|(r, ..)| r)
    }

    fn press_at(&mut self, r: Rect) {
        let mut input = Input::default();
        input.clicked = true;
        self.cursor = Some((r.0 + r.2 / 2.0, r.1 + r.3 / 2.0));
        if let Some(modal) = self.trophy_hub.modal.clone() {
            self.update_trophy_hub_modal(modal, &input, 0);
        }
    }

    /// Where the Advanced hub's tab `i` is pressed.
    pub(in crate::menu) fn hub_tab_rect(&self, i: usize) -> Rect {
        self.hub_tab_hits()[i]
    }

    /// The box of the Advanced hub's centred carousel item.
    pub(in crate::menu) fn hub_slot_rect(&self) -> Rect {
        self.adv_geom().centre()
    }

    /// Whether one of the hub's modals is up.
    pub(in crate::menu) fn hub_asking(&self) -> bool {
        self.trophy_hub.modal.is_some()
    }

    /// Where the Advanced hub's list row `i` is.
    pub(in crate::menu) fn hub_dino_row(&self, i: usize) -> Rect {
        self.adv_geom().dino_row(i)
    }

    /// Where the Advanced hub's View, Edit, Rename and Delete buttons are.
    pub(in crate::menu) fn hub_room_buttons(&self, can_delete: bool) -> [Rect; 4] {
        let ag = self.adv_geom();
        [
            ag.view_btn(can_delete),
            ag.edit_btn(can_delete),
            ag.rename_btn(can_delete),
            ag.delete_btn(),
        ]
    }

    /// Where Edit mode's move, archive and delete buttons are.
    pub(in crate::menu) fn hub_dino_buttons(&self) -> [Rect; 3] {
        let ag = self.adv_geom();
        [ag.dino_move(), ag.dino_archive(), ag.dino_delete()]
    }

    /// Where the Advanced Archive's move, replace and delete buttons are.
    pub(in crate::menu) fn hub_archive_buttons(&self) -> [Rect; 3] {
        let ag = self.adv_geom();
        [ag.arch_move(), ag.arch_swap(), ag.arch_delete()]
    }

    pub(in crate::menu) fn answer_confirm(&mut self, yes: bool) {
        let (confirm, cancel) = confirm_buttons();
        self.press_at(if yes { confirm } else { cancel });
    }

    pub(in crate::menu) fn pick_swap_row(&mut self, row: usize) {
        self.press_at(picker_row_rect(row));
    }

    pub(in crate::menu) fn delete_archived(&mut self, index: usize) {
        self.action_delete_trophy(TrophySource::Archive { index });
    }
}
