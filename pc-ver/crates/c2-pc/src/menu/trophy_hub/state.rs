//! What the hub holds: the open tab, list positions, the open modal.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum HubTab {
    #[default]
    Rooms,
    Archive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RoomEditState {
    pub room_id: RoomId,
    pub scroll: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MoveSource {
    Archive {
        index: usize,
    },
    Room {
        room_id: RoomId,
        slot: usize,
    },
    /// The first waiting trophy.
    Waiting,
}

/// What the swap picker looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SwapFor {
    /// A trophy to change places with this one.
    Trophy(TrophySource),
    /// One to delete for the first waiting trophy.
    Waiting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum HubModal {
    /// Clicked a room card: View (3D), Edit, Rename, Delete, Cancel.
    RoomChoice { room_id: RoomId },
    /// Text prompt to rename a room.
    RenameRoom { room_id: RoomId, draft: String },
    /// Text prompt to create a new named room.
    CreateRoom { draft: String },
    /// Confirm deleting a room (if non-empty, moves contents to Archive first).
    ConfirmDeleteRoom { room_id: RoomId, count: usize },
    /// Framed popup for an occupied trophy inside Room Edit.
    RoomTrophyActions { room_id: RoomId, slot: usize },
    /// Framed popup for an entry in the Archive list.
    ArchiveDetail { archive_index: usize },
    /// Picker to move a trophy into a room (with slot counts + "+ Create New Room").
    PickRoom { source: MoveSource, scroll: usize },
    /// Picker to swap a trophy with an occupied slot in a room (or Archive when from a room).
    PickSwapTarget {
        source: SwapFor,
        /// `Some(id)` shows that room's occupied slots; `None` shows the Archive.
        selected_room: Option<RoomId>,
        scroll: usize,
    },
    /// Confirm permanently deleting a single trophy.
    ConfirmDeleteTrophy { target: TrophySource },
    /// The first waiting trophy: what becomes of it.
    Waiting,
    /// Confirm deleting `target` for the waiting trophy.
    ConfirmReplace { target: TrophySource },
    /// Confirm deleting the waiting trophy.
    ConfirmDiscard,
}

#[derive(Debug, Default)]
pub(in crate::menu) struct TrophyHubState {
    pub collection: Option<TrophyCollection>,
    /// Why there is none: its file can't be read.
    pub(super) closed: Option<String>,
    /// A hunt is not written yet: nothing can be changed until it is.
    pub(super) view_only: bool,
    /// The player went to make space for a waiting trophy: the choice comes
    /// back once there is some.
    pub(super) making_space: bool,
    pub(super) tab: HubTab,
    pub rooms_scroll: usize,
    pub archive_scroll: usize,
    /// Selected item in the Advanced DHC OS Archive 3D carousel.
    pub archive_cursor: usize,
    /// Selected room in the Advanced DHC OS Trophy Rooms 3D carousel.
    pub rooms_cursor: usize,
    /// Focused occupied pedestal slot in the currently viewed carousel room.
    pub room_preview_slot: Option<usize>,
    /// Scroll offset for the right-hand dinosaur list in Rooms carousel mode.
    pub room_dino_scroll: usize,
    /// Smooth horizontal carousel slide offset (decays toward 0.0).
    pub carousel_slide: f32,
    /// Seconds the hub has run: the hologram stands' clock.
    pub clock: f32,
    /// Async 3D model preview cache for Advanced DHC OS carousels.
    pub previews: TrophyPreviews,
    pub(super) room_edit: Option<RoomEditState>,
    pub(super) modal: Option<HubModal>,
    /// Bottom status strip message: `(text, is_error)`.
    pub notice: Option<(String, bool)>,
    /// Accumulated vertical finger drag distance in canvas pixels.
    pub(super) touch_last_y: Option<f32>,
    pub(super) touch_accum: f32,
}

impl TrophyHubState {
    /// Whether the hub currently wants text input (PC keyboard or Android IME).
    pub(in crate::menu) fn wants_text(&self) -> bool {
        matches!(
            self.modal,
            Some(HubModal::RenameRoom { .. } | HubModal::CreateRoom { .. })
        )
    }

    /// The trophies that wait for the player's choice.
    pub(super) fn waiting(&self) -> usize {
        self.collection
            .as_ref()
            .map_or(0, |c| c.pending_overflow.len())
    }

    pub(super) fn set_info(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), false));
    }

    pub(super) fn set_err(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), true));
    }

    pub(super) fn clamp_cursors(&mut self) {
        if let Some(col) = self.collection.as_ref() {
            if col.archive.is_empty() {
                self.archive_cursor = 0;
            } else {
                self.archive_cursor = self.archive_cursor.min(col.archive.len() - 1);
            }
            self.rooms_cursor = self.rooms_cursor.min(col.rooms.len());
        } else {
            self.archive_cursor = 0;
            self.rooms_cursor = 0;
        }
    }
}
