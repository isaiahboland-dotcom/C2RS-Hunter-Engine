//! The hub's changes to the collection. This is the only module here that
//! saves: every change goes through [`Menu::change_trophies`].

use c2_core::save_file::trophies::Commit;

use super::*;

impl Menu {
    /// Makes `change` to the hunter's collection and writes it, with the save
    /// when it changes the active room. `None`: nothing is changed, and the
    /// status line says why.
    pub(super) fn change_trophies<T>(
        &mut self,
        change: impl FnOnce(&mut TrophyCollection) -> Result<T, TrophyError>,
    ) -> Option<T> {
        let me = self.me().cloned()?;
        self.trophy_hub.collection.as_ref()?;
        if self.trophy_hub.view_only {
            self.trophy_hub
                .set_err(tr(Key::TrophyArchiveHuntNotSavedYet));
            return None;
        }
        // One that waits is written later; the notice says so.
        let (value, hunter) = match save::collection::change(&me, change) {
            Commit::Done(value, hunter) | Commit::KeptWillRetry(value, hunter, _) => {
                (value, hunter)
            }
            Commit::Refused(why) => {
                self.trophy_hub.set_err(why.to_string());
                return None;
            }
        };
        if let Some(me) = self.me_mut() {
            *me = hunter.save;
        }
        self.trophy_hub.collection = Some(hunter.collection);
        self.trophy_hub.room_preview_slot = None;
        self.trophy_hub.previews.clear();
        self.trophy_hub.clamp_cursors();
        self.back_to_waiting();
        Some(value)
    }

    fn room_name(&self, room_id: RoomId) -> String {
        self.trophy_hub
            .collection
            .as_ref()
            .and_then(|c| c.room(room_id))
            .map(|r| r.name.clone())
            .unwrap_or_default()
    }

    /// Sets `room_id` active and enters the 3D trophy room (`TROPHY.MAP`).
    pub(super) fn enter_trophy_room_3d(&mut self, room_id: RoomId) {
        let active = self
            .trophy_hub
            .collection
            .as_ref()
            .map(|c| c.active_room_id);
        if active != Some(room_id)
            && self
                .change_trophies(|col| col.set_active_room(room_id))
                .is_none()
        {
            return;
        }
        self.trophy_hub.previews.clear();
        if let Some(trophy) =
            find_file(&self.huntdat, "AREAS").and_then(|a| find_file(&a, "TROPHY.MAP"))
        {
            self.start(trophy, TimeOfDay::Day, Bits::NONE, Bits::NONE, false, false);
        } else {
            self.trophy_hub.set_err(tr(Key::TrophyArchiveErrNoMap));
        }
    }

    /// Makes a new room: whether there is one.
    pub(super) fn action_create_room(&mut self) -> bool {
        let Some(id) = self.change_trophies(|col| col.create_room(None)) else {
            return false;
        };
        let name = self.room_name(id);
        self.trophy_hub
            .set_info(trf(Key::TrophyArchiveCreatedRoom, &[&name]));
        true
    }

    /// Makes a new room with an optional user-supplied name: whether there is one.
    pub(super) fn action_create_named_room(&mut self, name: String) -> bool {
        let trimmed = name.trim();
        let trimmed_non_empty = (!trimmed.is_empty()).then_some(trimmed.to_owned());
        let Some(id) = self.change_trophies(|col| col.create_room(trimmed_non_empty)) else {
            return false;
        };
        if let Some(col) = self.trophy_hub.collection.as_ref() {
            self.trophy_hub.rooms_cursor = col.rooms.len().saturating_sub(1);
        }
        self.trophy_hub.room_dino_scroll = 0;
        self.trophy_hub.modal = None;
        let created_name = self.room_name(id);
        self.trophy_hub
            .set_info(trf(Key::TrophyArchiveCreatedRoom, &[&created_name]));
        true
    }

    pub(super) fn action_rename_room(&mut self, room_id: RoomId, new_name: String) {
        // A refused name stays in the box to be corrected.
        if self
            .change_trophies(|col| col.rename_room(room_id, new_name))
            .is_none()
        {
            return;
        }
        if matches!(self.trophy_hub.modal, Some(HubModal::RenameRoom { .. })) {
            self.trophy_hub.modal = None;
        }
        let name = self.room_name(room_id);
        self.trophy_hub
            .set_info(trf(Key::TrophyArchiveRenamedRoom, &[&name]));
    }

    pub(super) fn action_delete_room(&mut self, room_id: RoomId, count: usize) {
        let policy = if count > 0 {
            DeleteRoomPolicy::MoveContentsToArchive
        } else {
            DeleteRoomPolicy::RequireEmpty
        };
        self.trophy_hub.modal = None;
        let Some(moved) = self.change_trophies(|col| col.delete_room(room_id, policy)) else {
            return;
        };
        if self
            .trophy_hub
            .room_edit
            .is_some_and(|e| e.room_id == room_id)
        {
            self.trophy_hub.room_edit = None;
        }
        if moved > 0 {
            self.trophy_hub
                .set_info(trf(Key::TrophyArchiveDeletedRoomMoved, &[&moved]));
        } else {
            self.trophy_hub.set_info(tr(Key::TrophyArchiveDeletedRoom));
        }
    }

    pub(super) fn action_move_room_to_archive(&mut self, room_id: RoomId, slot: usize) {
        self.trophy_hub.modal = None;
        if let Some(msg) = self.archive_full() {
            self.trophy_hub.set_err(msg);
            return;
        }
        let moved = self.change_trophies(|col| {
            col.move_room_to_archive(room_id, slot)?;
            Ok((col.archive.len(), col.archive.cap()))
        });
        if let Some((len, cap)) = moved {
            self.trophy_hub
                .set_info(trf(Key::TrophyArchiveMovedToArchive, &[&len, &cap]));
        }
    }

    /// The line for an Archive that takes nothing more.
    pub(super) fn archive_full(&self) -> Option<String> {
        let archive = &self.trophy_hub.collection.as_ref()?.archive;
        archive.is_full().then(|| {
            trf(
                Key::TrophyArchiveArchiveFull,
                &[&archive.len(), &archive.cap()],
            )
        })
    }

    /// Moves `source` to an empty stand of `target` (none: of a new room).
    pub(super) fn action_move_to_room(&mut self, source: MoveSource, target: Option<RoomId>) {
        self.trophy_hub.modal = None;
        let full = target.is_some_and(|id| {
            let col = self.trophy_hub.collection.as_ref();
            col.and_then(|c| c.room(id))
                .is_some_and(|r| r.first_empty_slot().is_none())
        });
        if full {
            self.trophy_hub.set_err(tr(Key::TrophyArchiveThatRoomFull));
            if source == MoveSource::Waiting {
                self.offer_waiting();
            }
            return;
        }
        let moved = self.change_trophies(|col| {
            let id = match target {
                Some(id) => id,
                None => col.create_room(None)?,
            };
            let slot = col
                .room(id)
                .ok_or(TrophyError::RoomNotFound(id))?
                .first_empty_slot()
                .ok_or(TrophyError::SlotOccupied {
                    room_id: id,
                    slot: ROOM_SLOTS - 1,
                })?;
            match source {
                MoveSource::Archive { index } => col.move_archive_to_room(index, id, slot),
                MoveSource::Room {
                    room_id,
                    slot: from,
                } => col.move_room_to_room(room_id, from, id, slot),
                MoveSource::Waiting => col.resolve_overflow_to_room(0, id).map(drop),
            }?;
            Ok(id)
        });
        if let Some(id) = moved {
            let name = self.room_name(id);
            self.trophy_hub
                .set_info(trf(Key::TrophyArchiveMovedToRoom, &[&name]));
        }
        if source == MoveSource::Waiting {
            self.offer_waiting();
        }
    }

    pub(super) fn action_swap(&mut self, source: TrophySource, target: TrophySource) {
        self.trophy_hub.modal = None;
        let swapped = self.change_trophies(|col| match (source, target) {
            (src, TrophySource::Room { room_id, slot }) => col.swap_with(src, room_id, slot),
            (TrophySource::Room { room_id, slot }, arch @ TrophySource::Archive { .. }) => {
                col.swap_with(arch, room_id, slot)
            }
            (TrophySource::Archive { .. }, TrophySource::Archive { .. }) => {
                Err(TrophyError::UnsupportedOnPlatform)
            }
        });
        if swapped.is_some() {
            self.trophy_hub.set_info(tr(Key::TrophyArchiveSwapped));
        }
    }

    pub(super) fn action_delete_trophy(&mut self, target: TrophySource) {
        self.trophy_hub.modal = None;
        let deleted = self.change_trophies(|col| match target {
            TrophySource::Archive { index } => col.delete_from_archive(index),
            TrophySource::Room { room_id, slot } => col.delete_from_room(room_id, slot),
        });
        if deleted.is_some() {
            self.trophy_hub
                .set_info(tr(Key::TrophyArchiveTrophyDeleted));
        }
    }
}
