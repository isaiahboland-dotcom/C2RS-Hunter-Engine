//! The hub's changes to the collection. This is the only module here that
//! saves.

use super::*;

impl Menu {
    /// Persists the hub's collection and syncs the active room to `trophy0N.sav`.
    pub(super) fn save_trophy_hub(&mut self) {
        let Some(reg) = self.me().map(|s| s.reg_number) else {
            return;
        };
        let Some(col) = self.trophy_hub.collection.clone() else {
            return;
        };
        if let Some(me) = self.me_mut() {
            col.sync_to_legacy_save(me);
        }
        self.store_me();
        if let Err(e) = save::store_trophy_collection(reg, &col) {
            tracing::error!("saving trophy collection: {e:#}");
            self.trophy_hub
                .set_err(trf(Key::TrophyArchiveErrSave, &[&e]));
        }
    }

    /// Sets `room_id` active, persists, and enters the 3D trophy room (`TROPHY.MAP`).
    pub(super) fn enter_trophy_room_3d(&mut self, room_id: RoomId) {
        if let Some(col) = self.trophy_hub.collection.as_mut() {
            if let Err(e) = col.set_active_room(room_id) {
                self.trophy_hub.set_err(e.to_string());
                return;
            }
        }
        self.trophy_hub.previews.clear();
        self.save_trophy_hub();
        if let Some(trophy) =
            find_file(&self.huntdat, "AREAS").and_then(|a| find_file(&a, "TROPHY.MAP"))
        {
            self.start(trophy, TimeOfDay::Day, Bits::NONE, Bits::NONE, false, false);
        } else {
            self.trophy_hub.set_err(tr(Key::TrophyArchiveErrNoMap));
        }
    }

    pub(super) fn action_create_room(&mut self) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        match col.create_room(None) {
            Ok(id) => {
                let name = col
                    .room(id)
                    .map(|r| r.name.clone())
                    .unwrap_or_else(|| format!("Trophy Room #{id}"));
                self.trophy_hub
                    .set_info(trf(Key::TrophyArchiveCreatedRoom, &[&name]));
                self.trophy_hub.clamp_cursors();
                self.save_trophy_hub();
            }
            Err(e) => self.trophy_hub.set_err(e.to_string()),
        }
    }

    pub(super) fn action_rename_room(&mut self, room_id: RoomId, new_name: String) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        match col.rename_room(room_id, new_name) {
            Ok(()) => {
                let name = col
                    .room(room_id)
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
                self.trophy_hub.modal = None;
                self.trophy_hub
                    .set_info(trf(Key::TrophyArchiveRenamedRoom, &[&name]));
                self.save_trophy_hub();
            }
            Err(e) => self.trophy_hub.set_err(e.to_string()),
        }
    }

    pub(super) fn action_delete_room(&mut self, room_id: RoomId, count: usize) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        let policy = if count > 0 {
            DeleteRoomPolicy::MoveContentsToArchive
        } else {
            DeleteRoomPolicy::RequireEmpty
        };
        match col.delete_room(room_id, policy) {
            Ok(moved) => {
                self.trophy_hub.modal = None;
                if self
                    .trophy_hub
                    .room_edit
                    .is_some_and(|e| e.room_id == room_id)
                {
                    self.trophy_hub.room_edit = None;
                }
                self.trophy_hub.room_preview_slot = None;
                self.trophy_hub.previews.clear();
                self.trophy_hub.clamp_cursors();
                if moved > 0 {
                    self.trophy_hub
                        .set_info(trf(Key::TrophyArchiveDeletedRoomMoved, &[&moved]));
                } else {
                    self.trophy_hub.set_info(tr(Key::TrophyArchiveDeletedRoom));
                }
                self.save_trophy_hub();
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }

    pub(super) fn action_move_room_to_archive(&mut self, room_id: RoomId, slot: usize) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        match col.move_room_to_archive(room_id, slot) {
            Ok(_) => {
                let msg = trf(
                    Key::TrophyArchiveMovedToArchive,
                    &[&col.archive.len(), &col.archive.cap()],
                );
                self.trophy_hub.modal = None;
                self.trophy_hub.room_preview_slot = None;
                self.trophy_hub.previews.clear();
                self.trophy_hub.clamp_cursors();
                self.trophy_hub.set_info(msg);
                self.save_trophy_hub();
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }

    pub(super) fn action_move_to_room(&mut self, source: MoveSource, target_room_id: RoomId) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        let Some(slot) = col.room(target_room_id).and_then(|r| r.first_empty_slot()) else {
            self.trophy_hub.set_err(tr(Key::TrophyArchiveThatRoomFull));
            self.trophy_hub.modal = None;
            return;
        };
        let res = match source {
            MoveSource::Archive { index } => col.move_archive_to_room(index, target_room_id, slot),
            MoveSource::Room {
                room_id,
                slot: from_slot,
            } => col.move_room_to_room(room_id, from_slot, target_room_id, slot),
        };
        match res {
            Ok(()) => {
                let name = col
                    .room(target_room_id)
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
                self.trophy_hub.modal = None;
                self.trophy_hub.room_preview_slot = None;
                self.trophy_hub.previews.clear();
                self.trophy_hub.clamp_cursors();
                self.trophy_hub
                    .set_info(trf(Key::TrophyArchiveMovedToRoom, &[&name]));
                self.save_trophy_hub();
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }

    pub(super) fn action_create_room_and_move(&mut self, source: MoveSource) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        match col.create_room(None) {
            Ok(new_id) => {
                self.action_move_to_room(source, new_id);
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }

    pub(super) fn action_swap(&mut self, source: TrophySource, target: TrophySource) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        let res = match (source, target) {
            (src, TrophySource::Room { room_id, slot }) => col.swap_with(src, room_id, slot),
            (TrophySource::Room { room_id, slot }, arch @ TrophySource::Archive { .. }) => {
                col.swap_with(arch, room_id, slot)
            }
            (TrophySource::Archive { .. }, TrophySource::Archive { .. }) => {
                Err(TrophyError::UnsupportedOnPlatform)
            }
        };
        match res {
            Ok(()) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.previews.clear();
                self.trophy_hub.clamp_cursors();
                self.trophy_hub.set_info(tr(Key::TrophyArchiveSwapped));
                self.save_trophy_hub();
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }

    pub(super) fn action_delete_trophy(&mut self, target: DeleteTarget) {
        let Some(col) = self.trophy_hub.collection.as_mut() else {
            return;
        };
        let res = match target {
            DeleteTarget::Archive { index } => col.delete_from_archive(index).map(|_| ()),
            DeleteTarget::Room { room_id, slot } => col.delete_from_room(room_id, slot).map(|_| ()),
        };
        match res {
            Ok(()) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.room_preview_slot = None;
                self.trophy_hub.previews.clear();
                self.trophy_hub.clamp_cursors();
                self.trophy_hub
                    .set_info(tr(Key::TrophyArchiveTrophyDeleted));
                self.save_trophy_hub();
            }
            Err(e) => {
                self.trophy_hub.modal = None;
                self.trophy_hub.set_err(e.to_string());
            }
        }
    }
}
