//! A hunter's save (`trophy0N.sav`) and trophy collection (`trophy0N.trm`)
//! kept together.
//!
//! The `.sav` is the truth for the active room, the score and the options:
//! hunts, the 3D trophy room, a session with the option off and older builds
//! write only it. The `.trm` is the truth for the other rooms, the Archive
//! and the waiting trophies; its copy of the active room only finishes a
//! change that was cut short.
//!
//! A change to both files ([`commit`]) writes:
//!
//! 1. the `.trm`, with the new `.sav` staged inside it;
//! 2. the `.sav`;
//! 3. the `.trm` without the staged save.
//!
//! [`settle`] finishes or drops what it finds staged, so no trophy is in
//! neither file whatever step fails.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

use c2_formats::sav::{self, Save};

use super::damaged::is_damaged;
use super::{failed, read, recover, replace, trophy_collection_path, Disk};
use crate::trophy_collection::{
    CollectionFile, Fingerprint, PendingTrophy, Place, StagedSave, Trophy, TrophyCollection,
    TrophyError, TrophyPlatform, TrophyRoom,
};

/// One of a hunter's two files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HunterFile {
    /// `trophy0N.sav`.
    Save,
    /// `trophy0N.trm`.
    Collection,
}

/// A hunter's two files as the platform reads and writes them. Errors are
/// the line a screen shows.
pub trait HunterFiles {
    /// The file's bytes; `Ok(None)`: there is no such file.
    fn read(&mut self, which: HunterFile) -> Result<Option<Vec<u8>>, String>;
    /// Writes the file whole or not at all. The collection's is on the disk
    /// before a later write of the save is.
    fn write(&mut self, which: HunterFile, bytes: &[u8]) -> Result<(), String>;
    /// Keeps `bytes`, a collection of the format's first version, beside the
    /// file (`trophy0N.trm.v1`), unless one is kept there already.
    fn keep_first_version(&mut self, bytes: &[u8]) -> Result<(), String>;
}

/// The files of the save `sav` on a console's card.
pub struct CardFiles<'a> {
    disk: &'a mut dyn Disk,
    sav: &'a str,
}

impl<'a> CardFiles<'a> {
    pub fn new(disk: &'a mut dyn Disk, sav: &'a str) -> Self {
        CardFiles { disk, sav }
    }

    fn path(&self, which: HunterFile) -> String {
        match which {
            HunterFile::Save => self.sav.to_string(),
            HunterFile::Collection => trophy_collection_path(self.sav),
        }
    }
}

impl HunterFiles for CardFiles<'_> {
    fn read(&mut self, which: HunterFile) -> Result<Option<Vec<u8>>, String> {
        let path = self.path(which);
        read(self.disk, &path)
    }

    fn write(&mut self, which: HunterFile, bytes: &[u8]) -> Result<(), String> {
        let path = self.path(which);
        // Something under the save's name that is not a save is left alone.
        if which == HunterFile::Save
            && is_damaged(self.disk, &path).map_err(|e| failed(&path, &e))?
        {
            let why = crate::text::tr(crate::text::Key::NoticesItIsThereButIs);
            return Err(failed(&path, why));
        }
        replace(self.disk, &path, bytes).map_err(|e| failed(&path, &e))
    }

    fn keep_first_version(&mut self, bytes: &[u8]) -> Result<(), String> {
        let path = alloc::format!("{}.v1", self.path(HunterFile::Collection));
        let keep = |disk: &mut dyn Disk| {
            recover(disk, &path)?;
            if disk.exists(&path)? {
                return Ok(());
            }
            replace(disk, &path, bytes)
        };
        keep(self.disk).map_err(|e| failed(&path, &e))
    }
}

/// A hunter's files, read and brought together.
#[derive(Debug, Clone, PartialEq)]
pub struct Hunter {
    pub save: Save,
    pub collection: TrophyCollection,
}

/// What [`settle`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Settled {
    pub hunter: Hunter,
    /// A staged save could not be finished yet: the next try's to do.
    pub waits: Option<String>,
}

/// A change that did not happen: nothing is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The rules of the collection.
    Rule(TrophyError),
    /// The collection or the save can't be read. Neither is replaced.
    Closed(String),
    /// The write failed.
    Write(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use crate::text::{trf, Key};
        match self {
            Refusal::Rule(e) => e.fmt(f),
            Refusal::Closed(why) => f.write_str(&trf(Key::TrophyArchiveArchiveClosed, &[why])),
            Refusal::Write(why) => f.write_str(&trf(Key::TrophyArchiveNotSavedReverted, &[why])),
        }
    }
}

/// What came of a change.
#[must_use]
#[derive(Debug, Clone, PartialEq)]
pub enum Commit<T> {
    /// Both files hold it.
    Done(T, Hunter),
    /// It is safe in the collection's file and will be finished, but a later
    /// write failed.
    KeptWillRetry(T, Hunter, Unfinished),
    /// Nothing changed.
    Refused(Refusal),
}

/// A change that is not finished yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfinished {
    pub why: String,
    /// The `.sav` is still the old one (else only the staged copy is left
    /// over).
    pub save_waits: bool,
    /// The collection's file as it was, for a hunt the player gives up
    /// ([`withdraw`]).
    pub undo: Vec<u8>,
}

/// The files as read, with what a write has to know.
struct Loaded {
    hunter: Hunter,
    /// The `.sav` there now.
    disk_save: Option<Vec<u8>>,
    /// The collection's file there now.
    disk_collection: Option<Vec<u8>>,
    first_version: bool,
    adopt: bool,
    staged: Option<StagedSave>,
    /// The staged save has still to be written.
    save_waits: bool,
}

impl Loaded {
    fn base(&self) -> Option<Fingerprint> {
        self.disk_save.as_deref().map(Fingerprint::of)
    }
}

/// The active room's stands become the save's.
fn sync_room(collection: &mut TrophyCollection, save: &Save) {
    let id = collection.active_room_id;
    if let Some(room) = collection.room_mut(id) {
        room.trophies = TrophyRoom::from_legacy_bodies(id, "", &save.bodies).trophies;
    }
}

/// The save's stands become the active room's, if they are not already.
fn sync_save(collection: &TrophyCollection, save: &mut Save) {
    let there = TrophyRoom::from_legacy_bodies(0, "", &save.bodies).trophies;
    if collection
        .active_room()
        .is_some_and(|room| room.trophies != there)
    {
        collection.sync_to_legacy_save(save);
    }
}

/// Whether two records are the same trophy: the registry may renumber the
/// animal, and the lock can change.
fn same(a: &Trophy, b: &Trophy) -> bool {
    (a.date, a.time, a.score, a.weapon) == (b.date, b.time, b.score, b.weapon)
        && (a.scale.to_bits(), a.range.to_bits()) == (b.scale.to_bits(), b.range.to_bits())
}

/// The trophies of the staged room that are in neither the save nor the rest
/// of the collection go to the waiting list. Two trophies that look the same
/// are counted, not merged.
fn keep_missing(collection: &mut TrophyCollection, staged: &Save, save: &Save) {
    let active = collection.active_room_id;
    let mut there: Vec<Trophy> = save
        .bodies
        .iter()
        .filter(|b| b.ctype != 0)
        .copied()
        .collect();
    there.extend(
        collection
            .rooms
            .iter()
            .filter(|room| room.id != active)
            .flat_map(|room| room.trophies.iter().flatten()),
    );
    there.extend(&collection.archive.trophies);
    there.extend(collection.pending_overflow.iter().map(|p| p.trophy));
    for trophy in staged.bodies.iter().filter(|b| b.ctype != 0) {
        match there.iter().position(|t| same(t, trophy)) {
            Some(i) => {
                there.swap_remove(i);
            }
            None => collection
                .pending_overflow
                .push(PendingTrophy { trophy: *trophy }),
        }
    }
}

/// Reads the save and the collection and brings them together in memory.
/// `newer`: the save to go by if none is on the disk yet. `Ok(None)`: there
/// is no collection, or no save it could belong to.
fn load(
    files: &mut dyn HunterFiles,
    platform: TrophyPlatform,
    newer: Option<&Save>,
) -> Result<Option<Loaded>, String> {
    let Some(bytes) = files.read(HunterFile::Collection)? else {
        return Ok(None);
    };
    let file = CollectionFile::decode(&bytes, platform)?;
    let (disk_save, on_disk) = read_save(files)?;
    let mut collection = file.collection;
    let staged = file.staged.as_ref().and_then(|s| sav::parse(&s.save).ok());
    let save_waits = file
        .staged
        .as_ref()
        .is_some_and(|s| s.base == disk_save.as_deref().map(Fingerprint::of));
    let save = match staged {
        Some(staged) if save_waits => staged,
        staged => {
            let Some(save) = on_disk.or_else(|| newer.cloned()) else {
                return Ok(None);
            };
            if let Some(staged) = staged {
                keep_missing(&mut collection, &staged, &save);
            }
            save
        }
    };
    sync_room(&mut collection, &save);
    Ok(Some(Loaded {
        hunter: Hunter { save, collection },
        disk_save,
        disk_collection: Some(bytes),
        first_version: file.first_version,
        adopt: file.adopt,
        staged: file.staged,
        save_waits,
    }))
}

/// The files of a hunter who has no collection yet.
fn start(
    files: &mut dyn HunterFiles,
    platform: TrophyPlatform,
    newer: Option<&Save>,
) -> Result<Loaded, String> {
    let (disk_save, on_disk) = read_save(files)?;
    let save = on_disk
        .or_else(|| newer.cloned())
        .ok_or(crate::text::tr(crate::text::Key::NoticesItIsNotAReadable))?;
    Ok(Loaded {
        hunter: Hunter {
            collection: TrophyCollection::migrate_from_legacy(&save, platform),
            save,
        },
        disk_save,
        disk_collection: None,
        first_version: false,
        adopt: false,
        staged: None,
        save_waits: false,
    })
}

/// The `.sav` there: its bytes and what they say. One that is there but is
/// not a save is an error.
fn read_save(files: &mut dyn HunterFiles) -> Result<(Option<Vec<u8>>, Option<Save>), String> {
    let bytes = files.read(HunterFile::Save)?;
    let save = match &bytes {
        Some(bytes) => Some(
            sav::parse(bytes)
                .map_err(|_| crate::text::tr(crate::text::Key::NoticesItIsNotAReadable))?,
        ),
        None => None,
    };
    Ok((bytes, save))
}

/// The collection's file, after keeping a first-version one beside it.
fn write_collection(
    files: &mut dyn HunterFiles,
    loaded: &Loaded,
    collection: &TrophyCollection,
    staged: Option<&StagedSave>,
) -> Result<(), String> {
    if let (true, Some(old)) = (loaded.first_version, &loaded.disk_collection) {
        files.keep_first_version(old)?;
    }
    files.write(
        HunterFile::Collection,
        &CollectionFile::encode(collection, staged),
    )
}

/// Reads a hunter's files, finishing a change that was cut short, and brings
/// the active room up to the save. `Ok(None)`: the hunter has no collection,
/// and nothing is touched. An error: the collection or the save can't be
/// read; both are left alone.
pub fn settle(
    files: &mut dyn HunterFiles,
    platform: TrophyPlatform,
) -> Result<Option<Settled>, String> {
    settle_with(files, platform, None)
}

fn settle_with(
    files: &mut dyn HunterFiles,
    platform: TrophyPlatform,
    newer: Option<&Save>,
) -> Result<Option<Settled>, String> {
    let Some(loaded) = load(files, platform, newer)? else {
        return Ok(None);
    };
    let mut finish = || {
        let Some(staged) = &loaded.staged else {
            return Ok(());
        };
        if loaded.save_waits {
            files.write(HunterFile::Save, &staged.save)?;
        }
        write_collection(files, &loaded, &loaded.hunter.collection, None)
    };
    let waits = finish().err();
    Ok(Some(Settled {
        hunter: loaded.hunter,
        waits,
    }))
}

/// [`settle`], or a new collection around `save` for a hunter who has none.
/// It is first written when something needs it.
pub fn open(
    files: &mut dyn HunterFiles,
    platform: TrophyPlatform,
    save: &Save,
) -> Result<Settled, String> {
    Ok(
        settle_with(files, platform, Some(save))?.unwrap_or_else(|| Settled {
            hunter: Hunter {
                save: save.clone(),
                collection: TrophyCollection::migrate_from_legacy(save, platform),
            },
            waits: None,
        }),
    )
}

/// What only the collection's file holds: all of it but the active room's
/// stands.
fn beyond_save(collection: &TrophyCollection) -> Vec<u8> {
    let mut rest = collection.clone();
    let id = rest.active_room_id;
    if let Some(room) = rest.room_mut(id) {
        room.trophies.fill(None);
    }
    CollectionFile::encode(&rest, None)
}

/// Makes `change` to the hunter's collection and writes what it changed.
/// `newer`: the save as the caller holds it, in place of the one on the disk
/// (a hunt's end, a menu's options).
pub fn commit<T>(
    files: &mut dyn HunterFiles,
    platform: TrophyPlatform,
    newer: Option<&Save>,
    change: impl FnOnce(&mut TrophyCollection) -> Result<T, TrophyError>,
) -> Commit<T> {
    let loaded = match load(files, platform, newer) {
        Ok(Some(loaded)) => loaded,
        Ok(None) => match start(files, platform, newer) {
            Ok(loaded) => loaded,
            Err(why) => return Commit::Refused(Refusal::Closed(why)),
        },
        Err(why) => return Commit::Refused(Refusal::Closed(why)),
    };
    let mut hunter = loaded.hunter.clone();
    let before = beyond_save(&hunter.collection);
    if let Some(save) = newer {
        hunter.save = save.clone();
        sync_room(&mut hunter.collection, save);
    }
    let value = match change(&mut hunter.collection) {
        Ok(value) => value,
        Err(e) => return Commit::Refused(Refusal::Rule(e)),
    };
    sync_save(&hunter.collection, &mut hunter.save);

    let new_save = sav::write(&hunter.save);
    let save_changed = loaded
        .disk_save
        .as_deref()
        .and_then(|bytes| sav::parse(bytes).ok())
        .is_none_or(|there| sav::write(&there) != new_save);
    let collection_changed =
        loaded.staged.is_some() || loaded.adopt || beyond_save(&hunter.collection) != before;

    let staged = (save_changed && collection_changed).then(|| StagedSave {
        save: new_save.clone(),
        base: loaded.base(),
    });
    if collection_changed {
        let written = write_collection(files, &loaded, &hunter.collection, staged.as_ref());
        if let Err(why) = written {
            return Commit::Refused(Refusal::Write(why));
        }
    }
    let undo = || {
        loaded
            .disk_collection
            .clone()
            .unwrap_or_else(|| CollectionFile::encode(&loaded.hunter.collection, None))
    };
    if save_changed {
        if let Err(why) = files.write(HunterFile::Save, &new_save) {
            if staged.is_none() {
                return Commit::Refused(Refusal::Write(why));
            }
            let unfinished = Unfinished {
                why,
                save_waits: true,
                undo: undo(),
            };
            return Commit::KeptWillRetry(value, hunter, unfinished);
        }
    }
    if staged.is_some() {
        let bytes = CollectionFile::encode(&hunter.collection, None);
        if let Err(why) = files.write(HunterFile::Collection, &bytes) {
            let unfinished = Unfinished {
                why,
                save_waits: false,
                undo: undo(),
            };
            return Commit::KeptWillRetry(value, hunter, unfinished);
        }
    }
    Commit::Done(value, hunter)
}

/// A hunt's save written, and where its overflow went.
pub type HuntSaved = Vec<Place>;

/// A hunt's save that is not written (yet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HuntUnsaved<E = String> {
    pub why: E,
    /// The collection already holds the hunt, so its overflow must not be
    /// added again: only the `.sav` waits.
    pub kept: Option<Kept>,
}

/// A hunt the collection's file holds, whose `.sav` is still the old one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub places: Vec<Place>,
    /// For [`withdraw`].
    pub undo: Vec<u8>,
}

/// Keeps a hunt's overflow in the collection.
pub fn keep_all(
    collection: &mut TrophyCollection,
    overflow: &[Trophy],
) -> Result<Vec<Place>, TrophyError> {
    overflow
        .iter()
        .map(|trophy| collection.keep_overflow(*trophy))
        .collect()
}

/// Writes a hunter's save (`room`; none: the one there stays) with the
/// `overflow` of its hunt. A hunter with no collection and no overflow has
/// only the save written, as the original game does; so has one whose
/// collection can't be read.
pub fn store_hunt(
    files: &mut dyn HunterFiles,
    platform: TrophyPlatform,
    room: Option<&Save>,
    overflow: &[Trophy],
) -> Result<HuntSaved, HuntUnsaved> {
    let plain = |why: String| HuntUnsaved { why, kept: None };
    if overflow.is_empty() {
        let Some(save) = room else {
            return Ok(Vec::new());
        };
        if !matches!(load(files, platform, room), Ok(Some(_))) {
            return files
                .write(HunterFile::Save, &sav::write(save))
                .map(|()| Vec::new())
                .map_err(plain);
        }
    }
    match commit(files, platform, room, |c| keep_all(c, overflow)) {
        Commit::Done(places, _) => Ok(places),
        // Only the staged copy is left over: the next write clears it.
        Commit::KeptWillRetry(places, _, left) if !left.save_waits => Ok(places),
        Commit::KeptWillRetry(places, _, left) => Err(HuntUnsaved {
            why: left.why,
            kept: Some(Kept {
                places,
                undo: left.undo,
            }),
        }),
        Commit::Refused(Refusal::Write(why)) => Err(plain(why)),
        Commit::Refused(refusal) => Err(plain(refusal.to_string())),
    }
}

/// Takes a hunt that [`store_hunt`] kept back out of the collection's file:
/// the player gave it up.
pub fn withdraw(files: &mut dyn HunterFiles, undo: &[u8]) -> Result<(), String> {
    files.write(HunterFile::Collection, undo)
}

/// The collection's file as [`store_hunt`] would have written it, for a
/// recovery copy (`None`: it has nothing to write there), and why the one
/// there could not be used.
pub fn would_store(
    files: &mut dyn HunterFiles,
    platform: TrophyPlatform,
    room: Option<&Save>,
    overflow: &[Trophy],
) -> (Option<Vec<u8>>, Option<String>) {
    let (mut collection, unread) = match load(files, platform, room) {
        Ok(Some(loaded)) => (loaded.hunter.collection, None),
        Ok(None) if overflow.is_empty() => return (None, None),
        other => {
            let save = room.cloned().or_else(|| {
                let bytes = files.read(HunterFile::Save).ok().flatten()?;
                sav::parse(&bytes).ok()
            });
            let collection = save.map_or_else(
                || TrophyCollection::new(platform),
                |save| TrophyCollection::migrate_from_legacy(&save, platform),
            );
            (collection, other.err())
        }
    };
    if unread.is_some() && overflow.is_empty() {
        return (None, unread);
    }
    if let Some(save) = room {
        sync_room(&mut collection, save);
    }
    // Only an empty trophy is refused, and a hunt makes none.
    let _ = keep_all(&mut collection, overflow);
    (Some(CollectionFile::encode(&collection, None)), unread)
}

/// Before a new hunter takes the slot of the save `sav`: a collection left
/// there is renamed to a free name (`trophy0N.trm.1`...), unless it is the
/// one of a save deleted as damaged ([`mark_adopted`]), which the new hunter
/// keeps.
pub fn clear_slot(disk: &mut dyn Disk, sav: &str) -> Result<(), String> {
    let path = trophy_collection_path(sav);
    let Some(bytes) = read(disk, &path)? else {
        return Ok(());
    };
    // What the platform is does not matter for the flag.
    if CollectionFile::decode(&bytes, TrophyPlatform::Pc).is_ok_and(|file| file.adopt) {
        return Ok(());
    }
    for n in 1..100 {
        let aside = alloc::format!("{path}.{n}");
        if !disk.exists(&aside)? {
            return disk.rename(&path, &aside).map_err(|e| failed(&path, &e));
        }
    }
    Err(failed(
        &path,
        crate::text::tr(crate::text::Key::NoticesNoFreeNumber),
    ))
}

/// The save `sav` is deleted as damaged: its collection may be all that
/// survived, so the slot's next hunter takes it over. The new save's room is
/// empty, so the trophies of the old room's copy go to the Archive, and to
/// the waiting list once it is full.
pub fn mark_adopted(
    disk: &mut dyn Disk,
    sav: &str,
    platform: TrophyPlatform,
) -> Result<(), String> {
    let path = trophy_collection_path(sav);
    let Some(bytes) = read(disk, &path)? else {
        return Ok(());
    };
    // One that can't be read is left to `clear_slot`.
    let Ok(file) = CollectionFile::decode(&bytes, platform) else {
        return Ok(());
    };
    if file.adopt {
        return Ok(());
    }
    if file.first_version {
        CardFiles::new(disk, sav).keep_first_version(&bytes)?;
    }
    let mut collection = file.collection;
    let id = collection.active_room_id;
    if let Some(room) = collection.room_mut(id) {
        let trophies = core::mem::replace(&mut room.trophies, TrophyRoom::new(id, "").trophies);
        for trophy in trophies.into_iter().flatten() {
            if collection.archive.push(trophy).is_err() {
                collection.pending_overflow.push(PendingTrophy { trophy });
            }
        }
    }
    let bytes = CollectionFile::encode_flagged(&collection, None, true);
    replace(disk, &path, &bytes).map_err(|e| failed(&path, &e))
}
