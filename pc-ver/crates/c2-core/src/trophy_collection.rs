//! Opt-in Multi-Trophy Room & Archive backend data model.
//!
//! When the opt-in flag (`multi_trophy_room`) is off, legacy single-room
//! behavior in `trophy0N.sav` is completely untouched. When enabled, a hunter's
//! trophies live in one or more [`TrophyRoom`]s (each with 24 pedestal slots,
//! preserving exact slot positions) plus a platform-capped [`TrophyArchive`].

mod format;
mod ops;

#[cfg(test)]
mod tests;

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use c2_formats::sav::{Save, TrophyItem};

/// One trophy record (same layout as the legacy `trophy0N.sav` entry).
pub type Trophy = TrophyItem;

/// Stable room identifier within a [`TrophyCollection`].
pub type RoomId = u32;

/// Name given to the initial room (and the wrapped legacy room on migration).
pub const DEFAULT_ROOM_NAME: &str = "Trophy Room #1";

/// Fixed number of pedestal/stand slots per trophy room.
pub const ROOM_SLOTS: usize = 24;

/// Archive hard cap on PC and Android.
pub const ARCHIVE_CAP_PC_ANDROID: usize = 200;
/// Archive hard cap on Wii U.
pub const ARCHIVE_CAP_WIIU: usize = 100;
/// Archive hard cap on Nintendo 3DS.
pub const ARCHIVE_CAP_N3DS: usize = 50;

/// Target platform policy for archive capacity and multi-room support.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrophyPlatform {
    Pc,
    Android,
    WiiU,
    N3ds,
}

impl TrophyPlatform {
    /// Hard cap on the number of trophies stored in the archive.
    pub const fn archive_cap(self) -> usize {
        match self {
            TrophyPlatform::Pc | TrophyPlatform::Android => ARCHIVE_CAP_PC_ANDROID,
            TrophyPlatform::WiiU => ARCHIVE_CAP_WIIU,
            TrophyPlatform::N3ds => ARCHIVE_CAP_N3DS,
        }
    }

    /// Whether creating, renaming, deleting, and moving between multiple rooms
    /// is supported on this platform.
    pub const fn supports_multi_room(self) -> bool {
        matches!(self, TrophyPlatform::Pc | TrophyPlatform::Android)
    }

    /// The platform this binary is compiled for. The Wii U target has no
    /// `target_os` of its own, so its code names `TrophyPlatform::WiiU`.
    pub const fn current() -> Self {
        #[cfg(target_os = "android")]
        {
            TrophyPlatform::Android
        }
        #[cfg(target_os = "horizon")]
        {
            TrophyPlatform::N3ds
        }
        #[cfg(not(any(target_os = "android", target_os = "horizon")))]
        {
            TrophyPlatform::Pc
        }
    }
}

/// A single trophy room with fixed pedestal/slot positions.
#[derive(Debug, Clone, PartialEq)]
pub struct TrophyRoom {
    pub id: RoomId,
    pub name: String,
    /// Fixed-length (`ROOM_SLOTS`) slot list; `None` represents an empty stand.
    pub trophies: Vec<Option<Trophy>>,
}

impl TrophyRoom {
    /// Creates an empty room with [`ROOM_SLOTS`] empty pedestal slots.
    pub fn new(id: RoomId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            trophies: vec![None; ROOM_SLOTS],
        }
    }

    /// Creates the default room (`id = 1`, name [`DEFAULT_ROOM_NAME`]).
    pub fn default_room() -> Self {
        Self::new(1, DEFAULT_ROOM_NAME)
    }

    /// Wraps legacy `trophy0N.sav` bodies into a room, preserving exact slot
    /// positions (`ctype == 0` becomes `None`).
    pub fn from_legacy_bodies(
        id: RoomId,
        name: impl Into<String>,
        bodies: &[Trophy; ROOM_SLOTS],
    ) -> Self {
        let trophies = bodies
            .iter()
            .map(|b| (b.ctype != 0).then_some(*b))
            .collect();
        Self {
            id,
            name: name.into(),
            trophies,
        }
    }

    /// Exports this room's slots back into the legacy 24-slot array.
    pub fn to_legacy_bodies(&self) -> [Trophy; ROOM_SLOTS] {
        let mut out = [Trophy::default(); ROOM_SLOTS];
        for (slot, dst) in self.trophies.iter().zip(out.iter_mut()) {
            if let Some(t) = slot {
                *dst = *t;
            }
        }
        out
    }

    /// Number of occupied pedestals in this room.
    pub fn occupied_count(&self) -> usize {
        self.trophies.iter().filter(|s| s.is_some()).count()
    }

    /// Whether every pedestal in this room is empty.
    pub fn is_empty(&self) -> bool {
        self.occupied_count() == 0
    }

    /// Whether every pedestal in this room is occupied.
    pub fn is_full(&self) -> bool {
        self.trophies.iter().all(|s| s.is_some())
    }

    /// Index of the first empty pedestal, if any.
    pub fn first_empty_slot(&self) -> Option<usize> {
        self.trophies.iter().position(|s| s.is_none())
    }
}

/// Off-display trophy storage bounded by a platform-enforced hard cap.
#[derive(Debug, Clone, PartialEq)]
pub struct TrophyArchive {
    pub trophies: Vec<Trophy>,
    cap: usize,
}

impl TrophyArchive {
    /// Creates an empty archive capped for `platform`.
    pub fn new(platform: TrophyPlatform) -> Self {
        Self::with_cap(platform.archive_cap())
    }

    /// Creates an empty archive with an explicit hard cap.
    pub fn with_cap(cap: usize) -> Self {
        Self {
            trophies: Vec::new(),
            cap,
        }
    }

    pub const fn cap(&self) -> usize {
        self.cap
    }

    pub fn len(&self) -> usize {
        self.trophies.len()
    }

    pub fn is_empty(&self) -> bool {
        self.trophies.is_empty()
    }

    pub fn is_full(&self) -> bool {
        self.trophies.len() >= self.cap
    }

    pub fn remaining(&self) -> usize {
        self.cap.saturating_sub(self.trophies.len())
    }

    /// Appends `trophy` if non-empty and under the archive cap, returning its
    /// archive index.
    pub fn push(&mut self, trophy: Trophy) -> Result<usize, TrophyError> {
        if trophy.ctype == 0 {
            return Err(TrophyError::EmptyTrophy);
        }
        if self.is_full() {
            return Err(TrophyError::ArchiveFull { cap: self.cap });
        }
        let idx = self.trophies.len();
        self.trophies.push(trophy);
        Ok(idx)
    }
}

/// A trophy that could not fit in the active room or a full archive and is
/// awaiting an explicit user Swap or Discard decision.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingTrophy {
    pub trophy: Trophy,
}

/// Result of routing a trophy earned during a hunt.
#[derive(Debug, Clone, PartialEq)]
pub enum OverflowOutcome {
    /// Placed directly onto an empty stand in the active room.
    PlacedInRoom { room_id: RoomId, slot: usize },
    /// Active room was full; trophy was routed to the archive.
    SentToArchive {
        archive_index: usize,
        archive_count: usize,
        archive_cap: usize,
        notification: String,
    },
    /// Active room and archive were both full; user must swap or discard.
    SwapOrDiscard(PendingTrophy),
}

/// Where a trophy moved or swapped into a room slot comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrophySource {
    Archive { index: usize },
    Room { room_id: RoomId, slot: usize },
}

/// How to handle trophies inside a room when deleting it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteRoomPolicy {
    /// Refuse deletion if the room contains any trophies.
    RequireEmpty,
    /// Atomically move all occupied trophies into the archive before deleting.
    MoveContentsToArchive,
}

/// Errors returned by [`TrophyCollection`] operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrophyError {
    EmptyTrophy,
    RoomNotFound(RoomId),
    SlotOutOfBounds { slot: usize },
    SlotEmpty { room_id: RoomId, slot: usize },
    SlotOccupied { room_id: RoomId, slot: usize },
    TrophyLocked,
    ArchiveIndexOutOfBounds { index: usize },
    ArchiveFull { cap: usize },
    ArchiveInsufficientSpace { needed: usize, available: usize },
    PendingIndexOutOfBounds { index: usize },
    UnsupportedOnPlatform,
    EmptyRoomName,
    CannotDeleteLastRoom,
    RoomNotEmpty { room_id: RoomId, count: usize },
}

impl fmt::Display for TrophyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use crate::text::{tr, trf, Key};
        match self {
            TrophyError::EmptyTrophy => f.write_str(tr(Key::TrophyArchiveErrorEmptyTrophy)),
            TrophyError::RoomNotFound(id) => {
                f.write_str(&trf(Key::TrophyArchiveErrorRoomNotFound, &[id]))
            }
            TrophyError::SlotOutOfBounds { slot } => {
                f.write_str(&trf(Key::TrophyArchiveErrorSlotRange, &[slot, &ROOM_SLOTS]))
            }
            TrophyError::SlotEmpty { room_id, slot } => {
                f.write_str(&trf(Key::TrophyArchiveErrorSlotEmpty, &[room_id, slot]))
            }
            TrophyError::SlotOccupied { room_id, slot } => {
                f.write_str(&trf(Key::TrophyArchiveErrorSlotOccupied, &[room_id, slot]))
            }
            TrophyError::TrophyLocked => f.write_str(tr(Key::TrophyArchiveErrorLocked)),
            TrophyError::ArchiveIndexOutOfBounds { index } => {
                f.write_str(&trf(Key::TrophyArchiveErrorArchiveRange, &[index]))
            }
            TrophyError::ArchiveFull { cap } => {
                f.write_str(&trf(Key::TrophyArchiveErrorArchiveFull, &[cap]))
            }
            TrophyError::ArchiveInsufficientSpace { needed, available } => f.write_str(&trf(
                Key::TrophyArchiveErrorArchiveSpace,
                &[needed, available],
            )),
            TrophyError::PendingIndexOutOfBounds { index } => {
                f.write_str(&trf(Key::TrophyArchiveErrorPendingRange, &[index]))
            }
            TrophyError::UnsupportedOnPlatform => {
                f.write_str(tr(Key::TrophyArchiveErrorUnsupported))
            }
            TrophyError::EmptyRoomName => f.write_str(tr(Key::TrophyArchiveErrorEmptyName)),
            TrophyError::CannotDeleteLastRoom => f.write_str(tr(Key::TrophyArchiveErrorLastRoom)),
            TrophyError::RoomNotEmpty { room_id, count } => {
                f.write_str(&trf(Key::TrophyArchiveErrorRoomNotEmpty, &[room_id, count]))
            }
        }
    }
}

/// Complete multi-room + archive state for a hunter with the opt-in enabled.
#[derive(Debug, Clone, PartialEq)]
pub struct TrophyCollection {
    pub platform: TrophyPlatform,
    pub rooms: Vec<TrophyRoom>,
    pub active_room_id: RoomId,
    pub next_room_id: RoomId,
    pub archive: TrophyArchive,
    /// Trophies awaiting Swap or Discard when both active room and archive were full.
    pub pending_overflow: Vec<PendingTrophy>,
}

impl TrophyCollection {
    /// Creates a fresh collection with one empty default room (`"Trophy Room #1"`).
    pub fn new(platform: TrophyPlatform) -> Self {
        Self {
            platform,
            rooms: vec![TrophyRoom::default_room()],
            active_room_id: 1,
            next_room_id: 2,
            archive: TrophyArchive::new(platform),
            pending_overflow: Vec::new(),
        }
    }

    /// Migrates a legacy single-room `Save` into `"Trophy Room #1"`, preserving
    /// exact pedestal slot positions, and initializes an empty [`TrophyArchive`].
    pub fn migrate_from_legacy(save: &Save, platform: TrophyPlatform) -> Self {
        let room = TrophyRoom::from_legacy_bodies(1, DEFAULT_ROOM_NAME, &save.bodies);
        Self {
            platform,
            rooms: vec![room],
            active_room_id: 1,
            next_room_id: 2,
            archive: TrophyArchive::new(platform),
            pending_overflow: Vec::new(),
        }
    }

    /// Writes the active room's 24 slots back into a legacy `Save`.
    pub fn sync_to_legacy_save(&self, save: &mut Save) {
        if let Some(room) = self.active_room() {
            save.bodies = room.to_legacy_bodies();
        }
    }

    pub fn room(&self, id: RoomId) -> Option<&TrophyRoom> {
        self.rooms.iter().find(|r| r.id == id)
    }

    pub(crate) fn room_mut(&mut self, id: RoomId) -> Option<&mut TrophyRoom> {
        self.rooms.iter_mut().find(|r| r.id == id)
    }

    pub(crate) fn room_pos(&self, id: RoomId) -> Result<usize, TrophyError> {
        self.rooms
            .iter()
            .position(|r| r.id == id)
            .ok_or(TrophyError::RoomNotFound(id))
    }

    pub fn active_room(&self) -> Option<&TrophyRoom> {
        self.room(self.active_room_id)
    }

    pub fn set_active_room(&mut self, room_id: RoomId) -> Result<(), TrophyError> {
        let _ = self.room_pos(room_id)?;
        self.active_room_id = room_id;
        Ok(())
    }
}
