//! A console's waiting writes (the 3DS): the shared queue over the SD card
//! ([`Disk`]), its retry clock and what to log. The Wii U's menu holds the
//! hunter's whole files itself and keeps them there instead.

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use c2_formats::sav::{self, Save};

use super::{Queue, Rescuer, RetryClock, Writer};
use crate::game::HuntRecord;
use crate::record::Record;
use crate::save_file::trophies::{
    self, store_hunt, would_store, CardFiles, Commit, HuntSaved, HuntUnsaved, Hunter, HunterFile,
    HunterFiles,
};
use crate::save_file::{self, Disk};
use crate::trophy_collection::{
    CollectionFile, Trophy, TrophyCollection, TrophyError, TrophyPlatform,
};

/// The console whose writes wait here.
const PLATFORM: TrophyPlatform = TrophyPlatform::N3ds;

/// The SD card as the queue writes it: beside each file and renamed into
/// place (`save_file`).
struct Card<'a>(&'a mut dyn Disk);

impl Writer<String> for Card<'_> {
    type Error = String;

    fn save(
        &mut self,
        path: &String,
        room: Option<&Save>,
        overflow: &[Trophy],
    ) -> Result<HuntSaved, HuntUnsaved> {
        store_hunt(&mut CardFiles::new(self.0, path), PLATFORM, room, overflow)
    }

    fn withdraw(&mut self, path: &String, undo: &[u8]) -> Result<(), String> {
        trophies::withdraw(&mut CardFiles::new(self.0, path), undo)
    }

    fn add_record(&mut self, path: &String, lines: &HuntRecord) -> Result<(), String> {
        save_file::add_record(self.0, path, lines).map(drop)
    }
}

impl Rescuer<String> for Card<'_> {
    fn name(&self, path: &String) -> String {
        path.clone()
    }

    fn save_now(&mut self, path: &String) -> Result<Option<Save>, String> {
        let Some(bytes) = save_file::read(self.0, path)? else {
            return Ok(None);
        };
        let save = sav::parse(&bytes)
            .map_err(|_| crate::text::tr(crate::text::Key::NoticesItIsNotAReadable))?;
        Ok(Some(save))
    }

    fn record_now(&mut self, path: &String) -> Result<Record, String> {
        save_file::current(self.0, path)
    }

    fn collection_as_written(
        &mut self,
        path: &String,
        room: Option<&Save>,
        overflow: &[Trophy],
    ) -> (Option<Vec<u8>>, Option<String>) {
        would_store(&mut CardFiles::new(self.0, path), PLATFORM, room, overflow)
    }

    fn disk(&mut self) -> &mut dyn Disk {
        self.0
    }
}

/// A hunter's collection as the Archive screen opens it.
#[derive(Debug)]
pub enum Opened {
    Open(Hunter),
    /// A hunt of this hunter's still waits to be written: to look at only.
    ViewOnly(Hunter),
    /// It can't be read: the reason. The file is left as it is.
    Closed(String),
}

/// What waits to be written, for the whole run of the app.
#[derive(Debug, Default)]
pub struct Saves {
    queue: Queue<String>,
    clock: RetryClock,
    /// The failure last logged.
    reported: Option<String>,
    log: Vec<String>,
}

impl Saves {
    pub const fn new() -> Self {
        Saves {
            queue: Queue::new(),
            clock: RetryClock(0),
            reported: None,
            log: Vec::new(),
        }
    }

    /// Queues a finished hunt's save (of one left alive) with the trophies
    /// that found no stand, and its record lines,
    /// and tries to write them. Whether they are written.
    pub fn hunt(
        &mut self,
        disk: &mut dyn Disk,
        sav: &str,
        rec: &str,
        room: (Option<Save>, Vec<Trophy>),
        lines: Option<HuntRecord>,
    ) -> bool {
        let id = self
            .queue
            .push((sav.to_string(), rec.to_string()), room, lines, false);
        // A failure is logged, and shown by the notice.
        let _ = self.flush(disk);
        !self.queue.waiting(&[id])
    }

    /// A menu's change to the save of `sav` (as it reads here): written, or
    /// kept in place of the save that waits. Whether it is written.
    pub fn save(&mut self, disk: &mut dyn Disk, sav: &str, rec: &str, save: &Save) -> bool {
        let path = sav.to_string();
        if self.queue.room(&path).is_some() {
            self.queue.newer_save(&path, save, false);
        } else {
            let files = (path.clone(), rec.to_string());
            self.queue
                .push(files, (Some(save.clone()), Vec::new()), None, false);
        }
        let _ = self.flush(disk);
        self.queue.room(&path).is_none()
    }

    /// Takes over a finished hunt's writes that nothing else will try again
    /// (a DHC OS screen's, as the app closes).
    pub fn keep(
        &mut self,
        sav: &str,
        rec: &str,
        room: (Option<Save>, Vec<Trophy>),
        lines: Option<HuntRecord>,
    ) {
        self.queue
            .push((sav.to_string(), rec.to_string()), room, lines, false);
    }

    /// Finishes a change to the hunter `sav` that a cut-short session left
    /// half written. A save that can't be written yet waits here, where it
    /// reads as written. With no save there is no hunter, and a collection
    /// left in the slot is set aside.
    pub fn settle(&mut self, disk: &mut dyn Disk, sav: &str, rec: &str) {
        if self.touches(sav) {
            return;
        }
        match trophies::settle(&mut CardFiles::new(disk, sav), PLATFORM) {
            Ok(Some(settled)) if settled.waits.is_some() => {
                self.save(disk, sav, rec, &settled.hunter.save);
            }
            Ok(Some(_)) => {}
            Ok(None) => {
                if disk.exists(sav) == Ok(false) {
                    if let Err(why) = trophies::clear_slot(disk, sav) {
                        self.log.push(why);
                    }
                }
            }
            // The Archive screen says so when it opens.
            Err(why) => self.log.push(why),
        }
    }

    /// The collection of the hunter `save`, after writing what waits.
    pub fn open(&mut self, disk: &mut dyn Disk, sav: &str, save: &Save) -> Opened {
        // A failure is logged, and shown by the notice.
        let waits = self.before(disk, sav).is_err();
        match trophies::open(&mut CardFiles::new(disk, sav), PLATFORM, save) {
            Ok(settled) if waits || settled.waits.is_some() => Opened::ViewOnly(settled.hunter),
            Ok(settled) => Opened::Open(settled.hunter),
            Err(why) => {
                self.log.push(why.clone());
                Opened::Closed(why)
            }
        }
    }

    /// Makes `change` to the collection of the hunter `save` and writes it.
    /// A save that can't be written yet waits here: the notice shows and it
    /// is tried again.
    pub fn change<T>(
        &mut self,
        disk: &mut dyn Disk,
        sav: &str,
        rec: &str,
        save: &Save,
        change: impl FnOnce(&mut TrophyCollection) -> Result<T, TrophyError>,
    ) -> Commit<T> {
        let done = trophies::commit(&mut CardFiles::new(disk, sav), PLATFORM, Some(save), change);
        match &done {
            Commit::Done(..) => {}
            Commit::KeptWillRetry(_, hunter, _) => {
                self.save(disk, sav, rec, &hunter.save);
            }
            Commit::Refused(why) => self.log.push(why.to_string()),
        }
        done
    }

    /// Whether a hunt of the hunter `sav` keeps the trophies its room has no
    /// stand for: the collection can be read, or there is none yet.
    pub fn takes_overflow(&self, disk: &mut dyn Disk, sav: &str) -> bool {
        match CardFiles::new(disk, sav).read(HunterFile::Collection) {
            Ok(None) => true,
            Ok(Some(bytes)) => CollectionFile::decode(&bytes, PLATFORM).is_ok(),
            Err(_) => false,
        }
    }

    /// The app is closing: one more try, and for what still can't be written
    /// a recovery copy in the first of `dirs` that takes it. The lines to
    /// show and log (none: everything is written).
    pub fn close(&mut self, disk: &mut dyn Disk, dirs: &[String]) -> Vec<String> {
        let _ = self.flush(disk);
        if self.queue.is_empty() {
            return Vec::new();
        }
        let mut said = vec![
            crate::text::tr(crate::text::Key::NoticesClosingWithSomethingNotSaved).to_string(),
        ];
        let rescued = self.queue.rescue(&mut Card(disk), dirs);
        said.extend(rescued.iter().map(super::Rescued::line));
        self.log.extend(said.iter().cloned());
        said
    }

    /// Before anything writes `path` by other means: what waits for it goes
    /// first. An error, for the screen, while it can't.
    pub fn before(&mut self, disk: &mut dyn Disk, path: &str) -> Result<(), String> {
        let path = path.to_string();
        if !self.queue.touches(&path) {
            return Ok(());
        }
        let done = self.flush(disk);
        if !self.queue.touches(&path) {
            return Ok(());
        }
        Err(done.err().unwrap_or_else(|| {
            crate::text::tr(crate::text::Key::NoticesAnEarlierWriteIsStill).to_string()
        }))
    }

    /// `ms` pass: now and then what waits is tried again.
    pub fn tick(&mut self, disk: &mut dyn Disk, ms: u32) {
        if self.clock.due(ms) && !self.queue.is_empty() {
            let _ = self.flush(disk);
        }
    }

    /// Whether the notice shows: a write has failed and is waiting.
    pub fn failing(&self) -> bool {
        self.queue.failing()
    }

    /// Whether anything still waits for `path`.
    pub fn touches(&self, path: &str) -> bool {
        self.queue.touches(&path.to_string())
    }

    /// The save waiting for `sav`: it reads as written.
    pub fn room(&self, sav: &str) -> Option<&Save> {
        self.queue.room(&sav.to_string())
    }

    /// Adds the lines waiting for the record `rec` to `r`.
    pub fn apply_records(&self, rec: &str, r: &mut Record) {
        self.queue.apply_records(&rec.to_string(), r);
    }

    /// The lines to log since the last call: each new failure once, with the
    /// file and the system's reason, and a later success.
    pub fn take_log(&mut self) -> Vec<String> {
        core::mem::take(&mut self.log)
    }

    fn flush(&mut self, disk: &mut dyn Disk) -> Result<(), String> {
        let done = self.queue.flush(false, &mut Card(disk));
        match &done {
            Err(why) => {
                if self.reported.as_ref() != Some(why) {
                    self.log.push(crate::text::trf(
                        crate::text::Key::NoticesErrorCouldNotSaveThe,
                        &[&why],
                    ));
                    self.reported = Some(why.clone());
                }
            }
            Ok(()) => {
                if self.queue.is_empty() && self.reported.take().is_some() {
                    self.log.push(
                        crate::text::tr(crate::text::Key::NoticesTheUnsavedHuntHasBeen).to_string(),
                    );
                }
            }
        }
        done
    }
}
