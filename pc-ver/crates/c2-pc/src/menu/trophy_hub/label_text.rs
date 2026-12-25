//! The hub's modal buttons and trophy stat labels, and their words.

use c2_core::text::{tr, Key};

/// A button of the hub's modals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HubButton {
    View,
    Edit,
    Rename,
    DeleteRoom,
    MoveToTrophyRoom,
    MoveToArchive,
    MoveToRoom,
    SwapWith,
    Delete,
    Close,
    Cancel,
    ReplaceAnother,
    MakeSpace,
    Discard,
    Later,
}

impl HubButton {
    pub fn text(self) -> &'static str {
        tr(match self {
            HubButton::View => Key::TrophyArchiveView,
            HubButton::Edit => Key::TrophyArchiveEdit,
            HubButton::Rename => Key::TrophyArchiveRename,
            HubButton::DeleteRoom => Key::TrophyArchiveDeleteRoom,
            HubButton::MoveToTrophyRoom => Key::TrophyArchiveMoveToTrophyRoom,
            HubButton::MoveToArchive => Key::TrophyArchiveMoveToArchive,
            HubButton::MoveToRoom => Key::TrophyArchiveMoveToRoom,
            HubButton::SwapWith => Key::TrophyArchiveSwapWith,
            HubButton::Delete => Key::TrophyArchiveDelete,
            HubButton::Close => Key::TrophyArchiveClose,
            HubButton::Cancel => Key::CommonCancel2,
            HubButton::ReplaceAnother => Key::TrophyArchiveWaitingReplace,
            HubButton::MakeSpace => Key::TrophyArchiveWaitingMakeSpace,
            HubButton::Discard => Key::TrophyArchiveWaitingDiscard,
            HubButton::Later => Key::TrophyArchiveWaitingLater,
        })
    }
}

/// What to draw for the stat named `name`: the English names identify them
/// (row colours compare them). A name with no entry is returned as it is.
pub(super) fn hub_label(name: &'static str) -> &'static str {
    let key = match name {
        "Species" => Key::TrophyArchiveLabelSpecies,
        "Score" => Key::TrophyArchiveLabelScore,
        "Weight" => Key::TrophyArchiveLabelWeight,
        "Length" => Key::TrophyArchiveLabelLength,
        "Weapon" => Key::TrophyArchiveLabelWeapon,
        "Range" => Key::TrophyArchiveLabelRange,
        "Area" => Key::TrophyArchiveLabelArea,
        "Date" => Key::TrophyArchiveLabelDate,
        "Time" => Key::TrophyArchiveLabelTime,
        _ => return name,
    };
    tr(key)
}
