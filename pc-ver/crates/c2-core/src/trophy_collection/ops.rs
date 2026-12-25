//! Core operations on [`TrophyCollection`]: auto-overflow, move, atomic swap,
//! and PC/Android room CRUD.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::mem;

use super::{
    DeleteRoomPolicy, OverflowOutcome, PendingTrophy, RoomId, Trophy, TrophyCollection,
    TrophyError, TrophyRoom, TrophySource, ROOM_SLOTS,
};

fn validate_slot(slot: usize) -> Result<(), TrophyError> {
    if slot >= ROOM_SLOTS {
        return Err(TrophyError::SlotOutOfBounds { slot });
    }
    Ok(())
}

impl TrophyCollection {
    /// Routes a trophy earned during a hunt.
    ///
    /// - If the active room has an empty pedestal (`preferred_slot` if valid
    ///   and empty, otherwise the first empty slot), places it there.
    /// - If the active room is full and the archive is under cap, appends it to
    ///   the archive and emits the UI notification string.
    /// - If both the active room and archive are full, queues it in
    ///   `self.pending_overflow` and returns [`OverflowOutcome::SwapOrDiscard`]
    ///   so a trophy is never silently dropped.
    pub fn place_hunt_trophy(
        &mut self,
        trophy: Trophy,
        preferred_slot: Option<usize>,
    ) -> Result<OverflowOutcome, TrophyError> {
        if trophy.ctype == 0 {
            return Err(TrophyError::EmptyTrophy);
        }
        let active_id = self.active_room_id;
        let room_idx = self.room_pos(active_id)?;
        let room = &mut self.rooms[room_idx];
        let target_slot = preferred_slot
            .filter(|&s| s < ROOM_SLOTS && room.trophies[s].is_none())
            .or_else(|| room.first_empty_slot());

        if let Some(slot) = target_slot {
            room.trophies[slot] = Some(trophy);
            return Ok(OverflowOutcome::PlacedInRoom {
                room_id: active_id,
                slot,
            });
        }

        if !self.archive.is_full() {
            let archive_index = self.archive.push(trophy)?;
            let archive_count = self.archive.len();
            let archive_cap = self.archive.cap();
            let notification = crate::text::trf(
                crate::text::Key::TrophyArchiveOverflowNotice,
                &[&archive_count, &archive_cap],
            );
            return Ok(OverflowOutcome::SentToArchive {
                archive_index,
                archive_count,
                archive_cap,
                notification,
            });
        }

        let pending = PendingTrophy { trophy };
        self.pending_overflow.push(pending.clone());
        Ok(OverflowOutcome::SwapOrDiscard(pending))
    }

    /// Commits the active room's post-hunt pedestal state and routes any
    /// overflow trophies earned while the active room was full.
    pub fn commit_hunt_room(
        &mut self,
        updated_bodies: &[Trophy; ROOM_SLOTS],
        overflow: impl IntoIterator<Item = Trophy>,
    ) -> Vec<OverflowOutcome> {
        if let Some(room) = self.room_mut(self.active_room_id) {
            room.trophies = updated_bodies
                .iter()
                .map(|b| (b.ctype != 0).then_some(*b))
                .collect();
        }
        let mut outcomes = Vec::new();
        for trophy in overflow {
            if trophy.ctype == 0 {
                continue;
            }
            if let Ok(outcome) = self.place_hunt_trophy(trophy, None) {
                outcomes.push(outcome);
            }
        }
        outcomes
    }

    /// Resolves a pending overflow trophy by swapping it into an occupied
    /// (unlocked) room slot. Returns the displaced trophy.
    pub fn resolve_overflow_swap_room(
        &mut self,
        pending_index: usize,
        room_id: RoomId,
        slot: usize,
    ) -> Result<Trophy, TrophyError> {
        validate_slot(slot)?;
        if pending_index >= self.pending_overflow.len() {
            return Err(TrophyError::PendingIndexOutOfBounds {
                index: pending_index,
            });
        }
        let room_idx = self.room_pos(room_id)?;
        let Some(existing) = self.rooms[room_idx].trophies[slot] else {
            return Err(TrophyError::SlotEmpty { room_id, slot });
        };
        if existing.locked() {
            return Err(TrophyError::TrophyLocked);
        }
        let pending = self.pending_overflow.remove(pending_index);
        self.rooms[room_idx].trophies[slot] = Some(pending.trophy);
        Ok(existing)
    }

    /// Resolves a pending overflow trophy by swapping it into an occupied
    /// (unlocked) archive entry. Returns the displaced trophy.
    pub fn resolve_overflow_swap_archive(
        &mut self,
        pending_index: usize,
        archive_index: usize,
    ) -> Result<Trophy, TrophyError> {
        if pending_index >= self.pending_overflow.len() {
            return Err(TrophyError::PendingIndexOutOfBounds {
                index: pending_index,
            });
        }
        let Some(existing) = self.archive.trophies.get(archive_index).copied() else {
            return Err(TrophyError::ArchiveIndexOutOfBounds {
                index: archive_index,
            });
        };
        if existing.locked() {
            return Err(TrophyError::TrophyLocked);
        }
        let pending = self.pending_overflow.remove(pending_index);
        let displaced = mem::replace(&mut self.archive.trophies[archive_index], pending.trophy);
        Ok(displaced)
    }

    /// Resolves a pending overflow trophy by explicitly discarding it.
    pub fn resolve_overflow_discard(
        &mut self,
        pending_index: usize,
    ) -> Result<Trophy, TrophyError> {
        if pending_index >= self.pending_overflow.len() {
            return Err(TrophyError::PendingIndexOutOfBounds {
                index: pending_index,
            });
        }
        Ok(self.pending_overflow.remove(pending_index).trophy)
    }

    /// Moves a trophy from the archive into an empty room pedestal.
    pub fn move_archive_to_room(
        &mut self,
        archive_index: usize,
        room_id: RoomId,
        slot: usize,
    ) -> Result<(), TrophyError> {
        validate_slot(slot)?;
        if archive_index >= self.archive.trophies.len() {
            return Err(TrophyError::ArchiveIndexOutOfBounds {
                index: archive_index,
            });
        }
        let room_idx = self.room_pos(room_id)?;
        if self.rooms[room_idx].trophies[slot].is_some() {
            return Err(TrophyError::SlotOccupied { room_id, slot });
        }
        let trophy = self.archive.trophies.remove(archive_index);
        self.rooms[room_idx].trophies[slot] = Some(trophy);
        Ok(())
    }

    /// Moves a trophy from a room pedestal into the archive.
    /// Fails atomically if the archive is full, leaving the room untouched.
    pub fn move_room_to_archive(
        &mut self,
        room_id: RoomId,
        slot: usize,
    ) -> Result<usize, TrophyError> {
        validate_slot(slot)?;
        let room_idx = self.room_pos(room_id)?;
        let Some(trophy) = self.rooms[room_idx].trophies[slot] else {
            return Err(TrophyError::SlotEmpty { room_id, slot });
        };
        if self.archive.is_full() {
            return Err(TrophyError::ArchiveFull {
                cap: self.archive.cap(),
            });
        }
        let archive_index = self.archive.push(trophy)?;
        self.rooms[room_idx].trophies[slot] = None;
        Ok(archive_index)
    }

    /// Moves a trophy from one room pedestal to another empty pedestal.
    /// Cross-room moves are restricted to PC and Android.
    pub fn move_room_to_room(
        &mut self,
        from_room_id: RoomId,
        from_slot: usize,
        to_room_id: RoomId,
        to_slot: usize,
    ) -> Result<(), TrophyError> {
        validate_slot(from_slot)?;
        validate_slot(to_slot)?;
        if from_room_id != to_room_id && !self.platform.supports_multi_room() {
            return Err(TrophyError::UnsupportedOnPlatform);
        }
        let from_idx = self.room_pos(from_room_id)?;
        let to_idx = self.room_pos(to_room_id)?;
        if self.rooms[from_idx].trophies[from_slot].is_none() {
            return Err(TrophyError::SlotEmpty {
                room_id: from_room_id,
                slot: from_slot,
            });
        }
        if from_idx == to_idx && from_slot == to_slot {
            return Ok(());
        }
        if self.rooms[to_idx].trophies[to_slot].is_some() {
            return Err(TrophyError::SlotOccupied {
                room_id: to_room_id,
                slot: to_slot,
            });
        }
        let trophy = self.rooms[from_idx].trophies[from_slot].take();
        self.rooms[to_idx].trophies[to_slot] = trophy;
        Ok(())
    }

    /// Atomically trades a trophy in `source` (archive or another room) with
    /// an occupied slot in `target_room_id`.
    ///
    /// Archive <-> Room swaps work on ALL platforms, including when the archive
    /// is at 100% cap. Cross-room swaps require PC or Android.
    pub fn swap_with(
        &mut self,
        source: TrophySource,
        target_room_id: RoomId,
        target_slot: usize,
    ) -> Result<(), TrophyError> {
        validate_slot(target_slot)?;
        match source {
            TrophySource::Archive { index } => {
                if index >= self.archive.trophies.len() {
                    return Err(TrophyError::ArchiveIndexOutOfBounds { index });
                }
                let target_idx = self.room_pos(target_room_id)?;
                if self.rooms[target_idx].trophies[target_slot].is_none() {
                    return Err(TrophyError::SlotEmpty {
                        room_id: target_room_id,
                        slot: target_slot,
                    });
                }
                if let Some(slot_trophy) = self.rooms[target_idx].trophies[target_slot].as_mut() {
                    mem::swap(&mut self.archive.trophies[index], slot_trophy);
                }
                Ok(())
            }
            TrophySource::Room { room_id, slot } => {
                validate_slot(slot)?;
                if room_id != target_room_id && !self.platform.supports_multi_room() {
                    return Err(TrophyError::UnsupportedOnPlatform);
                }
                let src_idx = self.room_pos(room_id)?;
                let dst_idx = self.room_pos(target_room_id)?;
                if self.rooms[src_idx].trophies[slot].is_none() {
                    return Err(TrophyError::SlotEmpty { room_id, slot });
                }
                if self.rooms[dst_idx].trophies[target_slot].is_none() {
                    return Err(TrophyError::SlotEmpty {
                        room_id: target_room_id,
                        slot: target_slot,
                    });
                }
                if src_idx == dst_idx {
                    if slot != target_slot {
                        self.rooms[src_idx].trophies.swap(slot, target_slot);
                    }
                    return Ok(());
                }
                if src_idx < dst_idx {
                    let (left, right) = self.rooms.split_at_mut(dst_idx);
                    mem::swap(
                        &mut left[src_idx].trophies[slot],
                        &mut right[0].trophies[target_slot],
                    );
                } else {
                    let (left, right) = self.rooms.split_at_mut(src_idx);
                    mem::swap(
                        &mut right[0].trophies[slot],
                        &mut left[dst_idx].trophies[target_slot],
                    );
                }
                Ok(())
            }
        }
    }

    /// Removes and returns an unlocked trophy from a room pedestal.
    pub fn delete_from_room(
        &mut self,
        room_id: RoomId,
        slot: usize,
    ) -> Result<Trophy, TrophyError> {
        validate_slot(slot)?;
        let room_idx = self.room_pos(room_id)?;
        let Some(existing) = self.rooms[room_idx].trophies[slot] else {
            return Err(TrophyError::SlotEmpty { room_id, slot });
        };
        if existing.locked() {
            return Err(TrophyError::TrophyLocked);
        }
        self.rooms[room_idx].trophies[slot] = None;
        Ok(existing)
    }

    /// Removes and returns an unlocked trophy from the archive.
    pub fn delete_from_archive(&mut self, archive_index: usize) -> Result<Trophy, TrophyError> {
        let Some(existing) = self.archive.trophies.get(archive_index).copied() else {
            return Err(TrophyError::ArchiveIndexOutOfBounds {
                index: archive_index,
            });
        };
        if existing.locked() {
            return Err(TrophyError::TrophyLocked);
        }
        Ok(self.archive.trophies.remove(archive_index))
    }

    /// Creates a new empty trophy room (PC/Android only).
    /// Uses `"Trophy Room #<id>"` when `name` is `None` or blank.
    pub fn create_room(&mut self, name: Option<String>) -> Result<RoomId, TrophyError> {
        if !self.platform.supports_multi_room() {
            return Err(TrophyError::UnsupportedOnPlatform);
        }
        let id = self.next_room_id;
        let room_name = match name {
            Some(n) if !n.trim().is_empty() => n.trim().into(),
            _ => format!("Trophy Room #{id}"),
        };
        self.next_room_id = self.next_room_id.saturating_add(1);
        self.rooms.push(TrophyRoom::new(id, room_name));
        Ok(id)
    }

    /// Renames an existing trophy room (PC/Android only).
    pub fn rename_room(&mut self, room_id: RoomId, new_name: String) -> Result<(), TrophyError> {
        if !self.platform.supports_multi_room() {
            return Err(TrophyError::UnsupportedOnPlatform);
        }
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(TrophyError::EmptyRoomName);
        }
        let idx = self.room_pos(room_id)?;
        self.rooms[idx].name = trimmed.into();
        Ok(())
    }

    /// Deletes a trophy room (PC/Android only). Returns how many trophies were
    /// moved to the archive.
    ///
    /// Never deletes the last remaining room. If the room is non-empty,
    /// `policy` decides whether to fail with [`TrophyError::RoomNotEmpty`] or
    /// atomically move all trophies into the archive first.
    pub fn delete_room(
        &mut self,
        room_id: RoomId,
        policy: DeleteRoomPolicy,
    ) -> Result<usize, TrophyError> {
        if !self.platform.supports_multi_room() {
            return Err(TrophyError::UnsupportedOnPlatform);
        }
        if self.rooms.len() <= 1 {
            return Err(TrophyError::CannotDeleteLastRoom);
        }
        let idx = self.room_pos(room_id)?;
        let count = self.rooms[idx].occupied_count();
        if count > 0 {
            match policy {
                DeleteRoomPolicy::RequireEmpty => {
                    return Err(TrophyError::RoomNotEmpty { room_id, count });
                }
                DeleteRoomPolicy::MoveContentsToArchive => {
                    let available = self.archive.remaining();
                    if available < count {
                        return Err(TrophyError::ArchiveInsufficientSpace {
                            needed: count,
                            available,
                        });
                    }
                    let room = self.rooms.remove(idx);
                    for trophy in room.trophies.into_iter().flatten() {
                        self.archive.trophies.push(trophy);
                    }
                    if self.active_room_id == room_id {
                        self.active_room_id = self.rooms[0].id;
                    }
                    return Ok(count);
                }
            }
        }
        self.rooms.remove(idx);
        if self.active_room_id == room_id {
            self.active_room_id = self.rooms[0].id;
        }
        Ok(0)
    }
}
