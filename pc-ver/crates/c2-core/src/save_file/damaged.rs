//! A hunter's save that is there but cannot be read. [`store_save`] never
//! replaces it, so the console backends tell the player before the menu
//! opens: delete it (after a confirmation) or exit and copy it off the card.
//! Nothing here writes a new save over it.
//!
//! [`store_save`]: super::store_save

#[cfg(not(feature = "std"))]
use alloc::{format, string::String, vec, vec::Vec};

use c2_formats::sav;

use super::trophies::mark_adopted;
use super::{read, Disk};
use crate::trophy_collection::TrophyPlatform;

/// Whether a file is under `path` that is not a readable save. A file that
/// can't be read at all is an error, not a verdict.
pub fn is_damaged(disk: &mut dyn Disk, path: &str) -> Result<bool, String> {
    Ok(read(disk, path)?.is_some_and(|bytes| sav::parse(&bytes).is_err()))
}

/// Deletes the damaged save at `path`. A save that reads, or no file, is
/// left as it is. The hunter's trophy collection stays: it may be all that
/// survived, and the slot's next hunter takes it over. Only the 3DS deletes a
/// save here.
pub fn discard(disk: &mut dyn Disk, path: &str) -> Result<(), String> {
    if !is_damaged(disk, path)? {
        return Err(crate::text::tr(crate::text::Key::NoticesTheSaveIsNotDamaged).into());
    }
    // Failing this, the new hunter's slot sets the collection aside
    // (`clear_slot`): it is not lost.
    let _ = mark_adopted(disk, path, TrophyPlatform::N3ds);
    disk.remove(path)?;
    // A write of the last session cut short leaves its copies beside it.
    for beside in [format!("{path}.new"), format!("{path}.old")] {
        if disk.exists(&beside)? {
            disk.remove(&beside)?;
        }
    }
    Ok(())
}

/// What the player pressed: accept (A) or back out (B).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Accept,
    Back,
}

/// What the screen does next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Still asking.
    Open,
    /// The file is deleted: go on with a new hunter.
    Deleted,
    /// Close the game with the file untouched.
    Exit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Stage {
    Warn,
    Confirm,
    Failed(String),
}

/// The warning for one damaged save, step by step. A first A only asks
/// again; the file goes on the second.
#[derive(Clone, Debug)]
pub struct Prompt {
    name: String,
    stage: Stage,
}

impl Prompt {
    /// For the save at `path`, shown by its file name.
    pub fn new(path: &str) -> Self {
        Prompt {
            name: path.rsplit('/').next().unwrap_or(path).into(),
            stage: Stage::Warn,
        }
    }

    /// Applies a press; the delete happens on `disk` at the confirmation.
    pub fn press(&mut self, input: Input, disk: &mut dyn Disk, path: &str) -> Outcome {
        match (&self.stage, input) {
            (Stage::Warn, Input::Accept) => self.stage = Stage::Confirm,
            (Stage::Warn | Stage::Failed(_), Input::Back) => return Outcome::Exit,
            (Stage::Failed(_), Input::Accept) => {}
            (Stage::Confirm, Input::Back) => self.stage = Stage::Warn,
            (Stage::Confirm, Input::Accept) => match discard(disk, path) {
                Ok(()) => return Outcome::Deleted,
                Err(why) => self.stage = Stage::Failed(why),
            },
        }
        Outcome::Open
    }

    /// The heading and body lines.
    pub fn lines(&self) -> (&'static str, Vec<String>) {
        let name = &self.name;
        match &self.stage {
            Stage::Warn => (
                crate::text::tr(crate::text::Key::NoticesSaveFileDamaged),
                vec![
                    crate::text::trf(crate::text::Key::NoticesCannotBeRead, &[&name]),
                    crate::text::tr(crate::text::Key::NoticesNothingWillBeSavedOver).into(),
                    crate::text::tr(crate::text::Key::NoticesDeleteItToStartA).into(),
                    crate::text::tr(crate::text::Key::NoticesOrExitAndBackIt).into(),
                ],
            ),
            Stage::Confirm => (
                crate::text::tr(crate::text::Key::NoticesDeleteTheDamagedSave),
                vec![
                    crate::text::trf(crate::text::Key::NoticesWillBeErased, &[&name]),
                    crate::text::tr(crate::text::Key::NoticesThisCannotBeUndone).into(),
                ],
            ),
            Stage::Failed(why) => (
                crate::text::tr(crate::text::Key::NoticesCouldNotDeleteTheSave),
                vec![crate::text::trf(
                    crate::text::Key::NoticesText,
                    &[&name, &why],
                )],
            ),
        }
    }

    /// The button hints: (A, B).
    pub fn hints(&self) -> (&'static str, &'static str) {
        match self.stage {
            Stage::Warn => (
                crate::text::tr(crate::text::Key::NoticesADelete),
                crate::text::tr(crate::text::Key::NoticesBExit),
            ),
            Stage::Confirm => (
                crate::text::tr(crate::text::Key::NoticesAYesDelete),
                crate::text::tr(crate::text::Key::NoticesBKeepIt),
            ),
            Stage::Failed(_) => ("", crate::text::tr(crate::text::Key::NoticesBExit)),
        }
    }
}
