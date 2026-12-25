//! The hunter's trophy collection (`trophy00.trm`) on the SD card, kept with
//! the save through `c2_core::save_file::trophies`.
//!
//! The menu holds the save for the whole run, so its copy is the truth for
//! the room; the collection's file is read again after every write of the two.
use super::profile::FILES;
use super::{Menu, PROFILE_SAVE};
use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use c2_core::game::Hunt;
use c2_core::save_file::trophies::{
    self, keep_all, store_hunt, would_store, CardFiles, Commit, HuntSaved, HuntUnsaved, HunterFile,
    HunterFiles, Refusal,
};
use c2_core::save_file::Disk;
use c2_core::trophy_collection::{
    CollectionFile, Trophy, TrophyCollection, TrophyError, TrophyPlatform,
};

const PLATFORM: TrophyPlatform = TrophyPlatform::WiiU;
const SAV: &str = FILES[PROFILE_SAVE as usize];

/// What the menu knows of the collection's file.
#[derive(Default)]
pub(super) struct Collected {
    /// There but can't be read (the reason): the Archive is closed, and
    /// hunts use the original rules.
    pub closed: Option<String>,
    /// The player was told so before a hunt.
    pub told: bool,
    /// Trophies that found no stand, of hunts whose save still waits.
    pub overflow: Vec<Trophy>,
}

impl Menu {
    /// As the app starts, before the save is read: finishes a change to both
    /// files that was cut short. With no save there is no hunter, and a
    /// collection left there is set aside.
    pub(super) fn settle_collection(&mut self, disk: &mut dyn Disk) {
        match trophies::settle(&mut CardFiles::new(disk, SAV), PLATFORM) {
            Ok(Some(settled)) => {
                if settled.waits.is_some() {
                    self.room = settled.hunter.save;
                    self.save_waits();
                }
            }
            Ok(None) => {
                if disk.exists(SAV) == Ok(false) {
                    if let Err(why) = trophies::clear_slot(disk, SAV) {
                        self.log_save(why);
                    }
                }
            }
            // `reload_collection` closes the Archive.
            Err(why) => self.log_save(why),
        }
    }

    /// Reads the collection's file again. One that can't be read closes the
    /// Archive; none is an empty one, first written when something needs it.
    pub(super) fn reload_collection(&mut self, disk: &mut dyn Disk) {
        self.collected.closed = None;
        self.collection = None;
        let file = CardFiles::new(disk, SAV)
            .read(HunterFile::Collection)
            .and_then(|bytes| {
                bytes
                    .map(|bytes| CollectionFile::decode(&bytes, PLATFORM))
                    .transpose()
            });
        match file {
            Ok(Some(file)) => {
                self.collection = Some(file.collection);
                self.sync_active_room_from_save();
            }
            Ok(None) => {}
            Err(why) => {
                self.log_save(why.clone());
                self.collected.closed = Some(why);
            }
        }
    }

    /// Keeps the active room of the collection the same as the save's.
    pub(super) fn sync_active_room_from_save(&mut self) {
        let Some(col) = self.collection.as_mut() else {
            return;
        };
        let active_id = col.active_room_id;
        if let Some(room) = col.rooms.iter_mut().find(|r| r.id == active_id) {
            room.trophies = self
                .room
                .bodies
                .iter()
                .map(|b| (b.ctype != 0).then_some(*b))
                .collect();
        }
    }

    /// Whether `hunt` keeps the trophies its room has no stand for: the
    /// option is on, the hunt keeps trophies and the collection can be read.
    pub fn keeps_overflow(&self, hunt: &Hunt) -> bool {
        self.multi_trophy_room
            && self.collected.closed.is_none()
            && !hunt.opts.trophy
            && !hunt.opts.observer
            && hunt.survival.is_none()
    }

    /// Writes the save as the menu holds it, with the overflow that waits
    /// for it.
    pub(super) fn write_room(&mut self, disk: &mut dyn Disk) -> Result<(), String> {
        let overflow = core::mem::take(&mut self.collected.overflow);
        let files = &mut CardFiles::new(disk, SAV);
        let done = store_hunt(files, PLATFORM, Some(&self.room), &overflow);
        if let Err(HuntUnsaved { kept: None, .. }) = &done {
            self.collected.overflow = overflow;
        } else {
            self.reload_collection(disk);
        }
        done.map(drop).map_err(|e| e.why)
    }

    /// A hunt's end with the DHC OS screens: writes its save and `overflow`,
    /// after a save that waits. The menu's copy changes only once it is
    /// written.
    pub fn store_hunt(
        &mut self,
        disk: &mut dyn Disk,
        room: &c2_formats::sav::Save,
        overflow: &[Trophy],
    ) -> Result<HuntSaved, HuntUnsaved> {
        let plain = |why| HuntUnsaved { why, kept: None };
        if !self.collected.overflow.is_empty() {
            self.write_profile(disk, PROFILE_SAVE).map_err(plain)?;
        }
        self.readable(PROFILE_SAVE).map_err(plain)?;
        let files = &mut CardFiles::new(disk, SAV);
        let done = store_hunt(files, PLATFORM, Some(room), overflow);
        if done.is_ok() {
            self.room = room.clone();
            self.written(PROFILE_SAVE);
        }
        if !matches!(done, Err(HuntUnsaved { kept: None, .. })) {
            self.reload_collection(disk);
        }
        done
    }

    /// Takes a hunt the player gave up back out of the collection's file.
    pub fn withdraw_hunt(&mut self, disk: &mut dyn Disk, undo: &[u8]) -> Result<(), String> {
        trophies::withdraw(&mut CardFiles::new(disk, SAV), undo)?;
        self.reload_collection(disk);
        Ok(())
    }

    /// Makes `change` to the collection and writes it with the save. Refused:
    /// nothing changed.
    pub(super) fn change_collection<T>(
        &mut self,
        disk: &mut dyn Disk,
        change: impl FnOnce(&mut TrophyCollection) -> Result<T, TrophyError>,
    ) -> Result<T, Refusal> {
        self.readable(PROFILE_SAVE).map_err(Refusal::Closed)?;
        let overflow = self.collected.overflow.clone();
        let files = &mut CardFiles::new(disk, SAV);
        let done = trophies::commit(files, PLATFORM, Some(&self.room), |col| {
            let value = change(col)?;
            keep_all(col, &overflow)?;
            Ok(value)
        });
        let (value, hunter, left) = match done {
            Commit::Done(value, hunter) => (value, hunter, None),
            Commit::KeptWillRetry(value, hunter, left) => (value, hunter, Some(left)),
            Commit::Refused(refusal) => {
                self.log_save(refusal.to_string());
                self.reload_collection(disk);
                return Err(refusal);
            }
        };
        self.collected.overflow.clear();
        self.room = hunter.save;
        self.collection = Some(hunter.collection);
        match left {
            Some(left) if left.save_waits => {
                self.changed(PROFILE_SAVE);
                self.save_failed(PROFILE_SAVE, left.why);
            }
            // Only the staged copy is left over: the next write clears it.
            _ => self.written(PROFILE_SAVE),
        }
        Ok(value)
    }

    /// The collection's file as it would have been written, for a recovery
    /// copy.
    pub(super) fn collection_to_rescue(&self, disk: &mut dyn Disk) -> Option<Vec<u8>> {
        let files = &mut CardFiles::new(disk, SAV);
        would_store(files, PLATFORM, Some(&self.room), &self.collected.overflow).0
    }
}
