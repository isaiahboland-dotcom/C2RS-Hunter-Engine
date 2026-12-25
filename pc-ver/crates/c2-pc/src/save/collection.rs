//! A hunter's save and trophy collection (`trophy0N.trm`) as the PC and
//! Android read and write them. The rules that keep the two together are
//! shared (`c2_core::save_file::trophies`).

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use anyhow::Result;
use c2_core::save_file::trophies::{
    self, settle, store_hunt, Commit, HuntSaved, HuntUnsaved, HunterFile, HunterFiles,
};
use c2_core::trophy_collection::{
    CollectionFile, Trophy, TrophyCollection, TrophyError, TrophyPlatform,
};
use c2_formats::sav::Save;

use super::pending::{self, Failed};
use super::write_whole;

/// The collection beside the save `sav`.
pub fn path_of(sav: &Path) -> PathBuf {
    sav.with_extension("trm")
}

/// The two files of the save `sav`.
pub(super) struct SlotFiles {
    sav: PathBuf,
    /// The last failure in full; the trait's errors are screen lines.
    failure: Option<Failed>,
}

impl SlotFiles {
    pub fn new(sav: &Path) -> Self {
        SlotFiles {
            sav: sav.to_path_buf(),
            failure: None,
        }
    }

    fn path(&self, which: HunterFile) -> PathBuf {
        match which {
            HunterFile::Save => self.sav.clone(),
            HunterFile::Collection => path_of(&self.sav),
        }
    }

    fn failed(&mut self, failure: Failed) -> String {
        let shown = failure.shown.clone();
        self.failure = Some(failure);
        shown
    }

    /// The failure behind the screen line `shown`.
    pub fn failure(&mut self, shown: String) -> Failed {
        match self.failure.take() {
            Some(failure) if shown.contains(&failure.shown) => Failed { shown, ..failure },
            _ => Failed {
                error: anyhow::anyhow!("{}: {shown}", self.sav.display()),
                shown,
            },
        }
    }
}

impl HunterFiles for SlotFiles {
    fn read(&mut self, which: HunterFile) -> Result<Option<Vec<u8>>, String> {
        let path = self.path(which);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => {
                let error = anyhow::Error::new(e).context(format!("reading {}", path.display()));
                Err(self.failed(Failed::reading(&path, error)))
            }
        }
    }

    fn write(&mut self, which: HunterFile, bytes: &[u8]) -> Result<(), String> {
        let path = self.path(which);
        let mut written = write_whole(&path, bytes);
        if written.is_ok() && which == HunterFile::Collection {
            // The two renames must not reach the disk in the wrong order.
            written = sync_folder(&path);
        }
        written.map_err(|e| self.failed(Failed::new(&path, e)))
    }

    fn keep_first_version(&mut self, bytes: &[u8]) -> Result<(), String> {
        let path = self.sav.with_extension("trm.v1");
        if path.exists() {
            return Ok(());
        }
        write_whole(&path, bytes).map_err(|e| self.failed(Failed::new(&path, e)))
    }
}

/// Puts a rename beside `path` on the disk. Windows can't open a folder for
/// it, and some file systems refuse to; neither says the file is not written.
fn sync_folder(path: &Path) -> Result<()> {
    #[cfg(unix)]
    if let Some(folder) = path.parent().and_then(|dir| std::fs::File::open(dir).ok()) {
        if let Err(e) = folder.sync_all() {
            tracing::debug!("syncing the folder of {}: {e}", path.display());
        }
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Writes a hunter's save (`room`; none: the one there stays) with the
/// `overflow` of its hunt.
pub(super) fn store_with(
    sav: &Path,
    room: Option<&Save>,
    overflow: &[Trophy],
) -> Result<HuntSaved, HuntUnsaved<Failed>> {
    let mut files = SlotFiles::new(sav);
    let done = store_hunt(&mut files, TrophyPlatform::current(), room, overflow);
    done.map_err(|e| HuntUnsaved {
        why: files.failure(e.why),
        kept: e.kept,
    })
}

/// Takes a hunt back out of the collection beside `sav`.
pub(super) fn withdraw(sav: &Path, undo: &[u8]) -> Result<(), Failed> {
    let mut files = SlotFiles::new(sav);
    trophies::withdraw(&mut files, undo).map_err(|why| files.failure(why))
}

/// Finishes the change to the hunter `sav` that a killed game left half
/// written. A save that can't be written yet waits in the queue, where it
/// reads as written.
pub(super) fn settle_slot(sav: &Path) {
    if !path_of(sav).exists() || pending::lock(pending::queue()).touches(sav) {
        return;
    }
    match settle(&mut SlotFiles::new(sav), TrophyPlatform::current()) {
        Ok(Some(settled)) => {
            if let Some(why) = settled.waits {
                tracing::error!("finishing a change to {}: {why}", sav.display());
                pending::lock(pending::queue()).newer_save(sav, &settled.hunter.save, false);
            }
        }
        Ok(None) => {}
        // The hub says so when it opens.
        Err(why) => tracing::warn!("{}: {why}", path_of(sav).display()),
    }
}

/// What the hub opens with.
#[derive(Debug)]
pub enum Opened {
    /// The hunter's save and collection, as the files have them.
    Open(Box<trophies::Hunter>),
    /// A hunt of this hunter's still waits to be written: the collection as
    /// it is, to look at only.
    ViewOnly(Box<trophies::Hunter>),
    /// The collection can't be read. The file's name and the reason.
    Closed(String),
}

/// Reads the collection of the hunter `save` for the hub, after writing what
/// waits.
pub fn open(save: &Save) -> Opened {
    let sav = super::slot_path(save.reg_number);
    let waits = {
        let mut queue = pending::lock(pending::queue());
        // A failure is reported by the queue and shown by the notice.
        let _ = queue.flush(false);
        queue.touches(&sav)
    };
    let platform = TrophyPlatform::current();
    let mut files = SlotFiles::new(&sav);
    match trophies::open(&mut files, platform, save) {
        Ok(settled) if waits || settled.waits.is_some() => {
            Opened::ViewOnly(Box::new(settled.hunter))
        }
        Ok(settled) => Opened::Open(Box::new(settled.hunter)),
        Err(why) => {
            let name = path_of(&sav);
            let name = name.file_name().unwrap_or_default().to_string_lossy();
            tracing::error!("{}: {why}", path_of(&sav).display());
            // A read that failed names its file already.
            Opened::Closed(if why.contains(&*name) {
                why
            } else {
                format!("{name}: {why}")
            })
        }
    }
}

/// Makes `change` to the collection of the hunter `save` and writes it. A
/// save that can't be written yet goes into the queue: the notice shows and
/// it is tried again.
pub fn change<T>(
    save: &Save,
    change: impl FnOnce(&mut TrophyCollection) -> Result<T, TrophyError>,
) -> Commit<T> {
    let sav = super::slot_path(save.reg_number);
    let mut files = SlotFiles::new(&sav);
    let done = trophies::commit(&mut files, TrophyPlatform::current(), Some(save), change);
    let mut queue = pending::lock(pending::queue());
    match &done {
        Commit::Done(_, hunter) => queue.newer_save(&sav, &hunter.save, true),
        Commit::KeptWillRetry(_, hunter, left) => {
            tracing::error!("saving {}: {}", sav.display(), left.why);
            queue.newer_save(&sav, &hunter.save, false);
            let _ = queue.flush(false);
        }
        Commit::Refused(why) => tracing::error!("changing {}: {why}", path_of(&sav).display()),
    }
    done
}

/// What a hunt has to know of the hunter's collection before it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readiness {
    Ready,
    /// This many trophies wait for the player's choice.
    Waiting(usize),
    /// It can't be read: hunts use the original rules.
    Closed(String),
}

/// Whether the hunter `save` can hunt with an Archive.
pub fn readiness(save: &Save) -> Readiness {
    match open(save) {
        Opened::Open(hunter) => match hunter.collection.pending_overflow.len() {
            0 => Readiness::Ready,
            n => Readiness::Waiting(n),
        },
        // Nothing can be settled until the hunt before is written.
        Opened::ViewOnly(_) => Readiness::Ready,
        Opened::Closed(why) => Readiness::Closed(why),
    }
}

/// Whether this is the first time in this run that the hunter `save` is told
/// about a collection that can't be read.
pub fn first_warning(save: &Save) -> bool {
    static TOLD: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
    let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
    told.insert(super::slot_path(save.reg_number))
}

/// Whether a hunt of hunter `reg` keeps the trophies its room has no stand
/// for: the collection is there to read, or there is none yet.
pub fn takes_overflow(reg: i32) -> bool {
    let mut files = SlotFiles::new(&super::slot_path(reg));
    match files.read(HunterFile::Collection) {
        Ok(None) => true,
        Ok(Some(bytes)) => CollectionFile::decode(&bytes, TrophyPlatform::current()).is_ok(),
        Err(_) => false,
    }
}

/// Before a new hunter takes the slot `reg`: a collection left there is set
/// aside.
pub fn clear_slot(reg: i32) {
    let sav = super::slot_path(reg);
    let mut disk = c2_core::save_file::StdDisk;
    if let Err(e) = trophies::clear_slot(&mut disk, &sav.to_string_lossy()) {
        tracing::error!("an old collection is still in slot {reg}: {e}");
    }
}

#[cfg(test)]
mod tests;
