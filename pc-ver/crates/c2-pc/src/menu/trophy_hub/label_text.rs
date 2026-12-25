//! The words shown for the hub's modal buttons and trophy stat labels.
//!
//! The English names identify them (clicks and row colours compare them), so
//! they stay as they are; only what is drawn is looked up in the active
//! language, as `menu/option_text.rs` does for the options.

use c2_core::text::{tr, Key};

/// What to draw for the button or stat named `name`. A name with no entry is
/// returned as it is.
pub(super) fn hub_label(name: &'static str) -> &'static str {
    label_key(name).map_or(name, tr)
}

/// The text of the button or stat named `name`.
fn label_key(name: &str) -> Option<Key> {
    Some(match name {
        "View" => Key::TrophyArchiveView,
        "Edit" => Key::TrophyArchiveEdit,
        "Rename" => Key::TrophyArchiveRename,
        "Delete Room" => Key::TrophyArchiveDeleteRoom,
        "Move to Trophy Room" => Key::TrophyArchiveMoveToTrophyRoom,
        "Move to Archive" => Key::TrophyArchiveMoveToArchive,
        "Move to Room" => Key::TrophyArchiveMoveToRoom,
        "Swap With" => Key::TrophyArchiveSwapWith,
        "Delete" => Key::TrophyArchiveDelete,
        "Close" => Key::TrophyArchiveClose,
        "Cancel" => Key::CommonCancel2,
        "Species" => Key::TrophyArchiveLabelSpecies,
        "Score" => Key::TrophyArchiveLabelScore,
        "Weight" => Key::TrophyArchiveLabelWeight,
        "Length" => Key::TrophyArchiveLabelLength,
        "Weapon" => Key::TrophyArchiveLabelWeapon,
        "Range" => Key::TrophyArchiveLabelRange,
        "Area" => Key::TrophyArchiveLabelArea,
        "Date" => Key::TrophyArchiveLabelDate,
        "Time" => Key::TrophyArchiveLabelTime,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{archive_detail_buttons, room_choice_buttons, room_trophy_buttons};
    use super::*;

    /// Every modal button has a key, and its English text is the button's name.
    #[test]
    fn every_modal_button_is_in_the_text_table() {
        let mut names: Vec<&'static str> = Vec::new();
        names.extend(room_choice_buttons(true).iter().map(|b| b.1));
        names.extend(archive_detail_buttons().iter().map(|b| b.1));
        names.extend(room_trophy_buttons().iter().map(|b| b.1));
        for name in names {
            assert!(label_key(name).is_some(), "{name} has no key");
            assert_eq!(hub_label(name), name);
        }
    }
}
