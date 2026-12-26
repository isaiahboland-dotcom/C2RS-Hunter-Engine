//! The hunter's save (`trophy00.sav`) and record (`trophy00.rec`) on the SD
//! card, through `c2_core::save_file`: written beside the file and renamed
//! into place, and a file that is there but couldn't be read is left as it
//! is.
//!
//! The menu holds both files for the whole run. What the original screens
//! can't write stays there: it is tried again, the notice says so, and the
//! title does not call it saved. Before the SD card is released with a write
//! still waiting, it goes into a recovery copy.
use super::archive::name_of;
use super::{Menu, PROFILE_RECORD, PROFILE_SAVE};
use crate::ui::{rect, Canvas, Rect, Rgba, WIDTH};
use alloc::{format, string::String, vec::Vec};
use c2_core::dhc::hunt_end::console::Unsaved;
use c2_core::game::{Hunt, HuntEnd};
use c2_core::save_file::{self, Disk};
use c2_core::save_queue::recovery::{self, RecordCopy};
use c2_core::save_queue::{notice, RetryClock};
use core::cell::{Cell, RefCell};

/// The files in the app's folder, by `PROFILE_*`.
pub const FILES: [&str; 2] = ["trophy00.sav", "trophy00.rec"];

/// The notice's place in the menus: the top right corner, clear of the page
/// headings and the buttons under them.
const NOTICE_BOX: Rect = rect(WIDTH - 308.0, 4.0, 300.0, 28.0);
const NOTICE_INK: Rgba = [255, 184, 102, 255];

/// The folders to make for `dir` (ending in `/`), outermost first: the card
/// makes one at a time (`sd_disk.rs`).
pub fn folders(dir: &str) -> impl Iterator<Item = &str> {
    dir.match_indices('/')
        .map(move |(at, _)| &dir[..at])
        .filter(|f| !f.is_empty())
}

/// How the hunter's files stand against the card.
#[derive(Default)]
pub struct Standing {
    /// There but couldn't be read at start: not written over.
    unreadable: [bool; 2],
    /// The menu holds changes the card doesn't.
    waiting: [bool; 2],
    /// A write the original screens made failed, and is waiting.
    failing: bool,
    clock: RetryClock,
    /// The failure last logged of each file.
    reported: [Option<String>; 2],
    log: Vec<String>,
    /// Save diagnostics (`take_diag_log`): kept apart from `log`, which the
    /// tests and the title read.
    diag: RefCell<Vec<String>>,
    /// Where the notice has been drawn since it appeared (`Place`).
    drawn: Cell<u8>,
    /// The title's line after a hunt, and what it says while unsaved.
    said: Option<(String, String)>,
    /// What came of keeping what waits in a recovery copy.
    copy: Option<Copied>,
}

/// A recovery copy's outcome, as the title says it.
struct Copied {
    written: bool,
    title: String,
}

/// Where the notice is drawn, for the diagnostics' once-per-place line.
#[derive(Clone, Copy)]
pub enum Place {
    Tv = 1,
    GamePad = 2,
    HuntOverlay = 4,
}

/// The diagnostics kept between two drains: the log is read every frame of a
/// hunt, so this only bounds a runaway.
const DIAG_KEPT: usize = 64;

impl Menu {
    fn diag(&self, line: String) {
        let mut kept = self.standing.diag.borrow_mut();
        if kept.len() < DIAG_KEPT {
            kept.push(format!("save-diag: {line}"));
        }
    }

    /// The diagnostics to log since the last call.
    pub fn take_diag_log(&mut self) -> Vec<String> {
        core::mem::take(self.standing.diag.get_mut())
    }

    /// The notice is being drawn: logged once per place until it goes.
    pub fn notice_drawn(&self, place: Place) {
        let seen = self.standing.drawn.get();
        if seen & place as u8 == 0 {
            self.standing.drawn.set(seen | place as u8);
            let at = match place {
                Place::Tv => "TV menu",
                Place::GamePad => "GamePad menu",
                Place::HuntOverlay => "hunt overlay",
            };
            self.diag(format!("notice first drawn on the {at}"));
        }
    }

    /// Reads both files as the app starts (a missing one leaves a new
    /// hunter). One that is there but can't be read is not written over
    /// while the app runs: returns which, by `PROFILE_*`.
    pub fn read_profiles(&mut self, disk: &mut dyn Disk) -> [bool; 2] {
        self.settle_collection(disk);
        for which in [PROFILE_SAVE, PROFILE_RECORD] {
            let i = which as usize;
            // A finished change whose save could not be written yet.
            if self.standing.waiting[i] {
                continue;
            }
            match save_file::read(disk, FILES[i]) {
                Ok(Some(bytes)) => self.load_profile(which, &bytes),
                Ok(None) => {}
                Err(_) => self.standing.unreadable[i] = true,
            }
        }
        self.reload_collection(disk);
        self.standing.unreadable
    }

    /// Writes the save or the record as the menu holds it. The error is the
    /// line the screen shows.
    pub fn write_profile(&mut self, disk: &mut dyn Disk, which: u32) -> Result<(), String> {
        self.readable(which)?;
        let i = usize::from(which != PROFILE_SAVE);
        let stored = if which == PROFILE_SAVE {
            self.write_room(disk)
        } else {
            save_file::store_record(disk, FILES[i], &self.record)
        };
        self.diag(format!(
            "write {} (waiting {}): {}",
            FILES[i],
            self.standing.waiting[i],
            stored
                .as_ref()
                .map_or_else(|e| format!("ERR {e}"), |()| String::from("ok"))
        ));
        stored?;
        self.written(which);
        Ok(())
    }

    /// An error for a file that could not be read at start: it is not written
    /// over.
    pub(super) fn readable(&self, which: u32) -> Result<(), String> {
        let i = usize::from(which != PROFILE_SAVE);
        if self.standing.unreadable[i] {
            return Err(format!(
                "Could not write {}: it could not be read at start",
                FILES[i]
            ));
        }
        Ok(())
    }

    /// The card holds this file as the menu does.
    pub(super) fn written(&mut self, which: u32) {
        self.standing.waiting[usize::from(which != PROFILE_SAVE)] = false;
        if self.standing.waiting == [false; 2] {
            self.standing.copy = None;
        }
        if self.standing.failing && self.standing.waiting == [false; 2] {
            self.standing.failing = false;
            self.standing.drawn.set(0);
            self.diag(String::from("nothing waits any more: notice cleared"));
            self.full = true;
            if core::mem::take(&mut self.standing.reported) != [None, None] {
                self.standing
                    .log
                    .push(String::from("the unsaved hunt has been saved"));
            }
        }
    }

    /// The save the menu holds waits from the start of the run.
    pub(super) fn save_waits(&mut self) {
        self.changed(PROFILE_SAVE);
        self.standing.failing = true;
    }

    pub(super) fn log_save(&mut self, line: String) {
        self.standing.log.push(format!("error: {line}"));
    }

    /// A hunt is over (`left`: the hunter left; otherwise died or
    /// restarted) with the original screens: it goes into the record as on
    /// the PC (`Hunt::take_record`: kills, the deploy, rounds and binocular
    /// scans), and on leaving its trophies and score into the save. A
    /// survival keeps no trophies, nor does a mission left early or with
    /// trophies off; the trophy room keeps its moves and
    /// removals. `weapons`: `_RES.TXT` numbers of the carried ones.
    /// [`save_profiles`](Self::save_profiles) writes the files.
    pub fn keep_hunt(&mut self, hunt: &mut Hunt, weapons: &[usize], left: bool) {
        let kills = hunt.kills.len();
        let wave = hunt.wave();
        let area = String::from(self.area_numbered(hunt.area_no));
        let map = format!("AREA{}", hunt.area_no);
        let names: Vec<String> = weapons
            .iter()
            .map(|&w| String::from(self.weapon_name(w)))
            .collect();
        let weapon = |k: usize| names.get(k).cloned().unwrap_or_default();
        self.diag(format!(
            "keep_hunt left={left} survival={} kills={kills}",
            hunt.survival.is_some()
        ));
        let mission = hunt.mission_end();
        let end = HuntEnd {
            completed: left,
            map: &map,
            area: &area,
            weapon: &weapon,
            best_score: 0,
        };
        if let Some(lines) = hunt.take_record(&end) {
            lines.apply(&mut self.record);
            self.changed(PROFILE_RECORD);
        }
        self.set_wave(wave);
        let (room, overflow) = hunt.take_trophies(left && hunt.survival.is_none());
        if let Some(room) = room {
            self.room = room;
            self.collected.overflow.extend(overflow);
            self.sync_active_room_from_save();
            self.changed(PROFILE_SAVE);
            let said = |saved: &str| {
                if hunt.opts.trophy {
                    c2_core::text::trf(c2_core::text::Key::NoticesTrophyRoomSavedFmt, &[&saved])
                } else {
                    c2_core::text::trf(
                        c2_core::text::Key::NoticesHuntSavedFmt,
                        &[
                            &saved,
                            &kills,
                            &(if kills == 1 { "" } else { "s" }),
                            &hunt.room.score,
                        ],
                    )
                }
            };
            let (done, not) = (
                said(c2_core::text::tr(c2_core::text::Key::NoticesWordSaved)),
                said(c2_core::text::tr(
                    c2_core::text::Key::NoticesWordNotSavedYet,
                )),
            );
            self.notice = Some(done.clone());
            self.standing.said = Some((done, not));
        } else if left && hunt.survival.is_some() {
            self.notice = Some(c2_core::text::trf(
                c2_core::text::Key::SurvivalEndedNotice,
                &[&wave, &kills, &(if kills == 1 { "" } else { "s" })],
            ));
        }
        // A mission says how it went, not how many points it made.
        if let Some(end) = mission {
            self.notice = Some(match end.seconds {
                Some(s) => c2_core::text::trf(
                    c2_core::text::Key::MissionsComplete,
                    &[&super::missions::clock(s)],
                ),
                None => String::from(c2_core::text::tr(c2_core::text::Key::MissionsFailedNotice)),
            });
        }
    }

    /// The menu holds something new of this file: no copy has it yet.
    pub(super) fn changed(&mut self, which: u32) {
        self.diag(format!("{} marked waiting", FILES[which as usize]));
        self.standing.waiting[which as usize] = true;
        self.standing.copy = None;
    }

    /// Takes over what a DHC OS screen could not write, as it closes: kept
    /// and tried again like the rest.
    pub fn hold_unsaved(&mut self, unsaved: Unsaved) {
        // A survival writes no save here.
        if let Some((room, false)) = unsaved.room {
            self.room = *room;
            self.collected.overflow.extend(unsaved.overflow);
            self.sync_active_room_from_save();
            self.changed(PROFILE_SAVE);
        }
        if let Some(lines) = unsaved.record {
            lines.apply(&mut self.record);
            self.changed(PROFILE_RECORD);
        }
        if self.standing.waiting != [false; 2] {
            self.standing.failing = true;
            self.full = true;
        }
    }

    /// The SD card is about to be released, and the app may be closing: what
    /// waits is tried once more, and what still can't be written goes into a
    /// recovery copy (`c2_core::save_queue::recovery`), once for the same
    /// data. `app`: the app's folder under `wiiu/apps/`.
    pub fn close_profiles(&mut self, disk: &mut dyn Disk, app: &str) {
        self.diag(format!(
            "close_profiles: waiting {:?}",
            self.standing.waiting
        ));
        for which in [PROFILE_SAVE, PROFILE_RECORD] {
            if self.standing.waiting[which as usize] {
                if let Err(why) = self.write_profile(disk, which) {
                    self.save_failed(which, why);
                }
            }
        }
        let [save, record] = self.standing.waiting;
        if !(save || record) || self.standing.copy.as_ref().is_some_and(|c| c.written) {
            return;
        }
        let [sav, rec] = FILES.map(|f| format!("wiiu/apps/{app}/{f}"));
        let unreadable = self.standing.unreadable;
        let held = if unreadable[PROFILE_RECORD as usize] {
            RecordCopy::LinesOnly(&self.record)
        } else {
            RecordCopy::Whole(&self.record)
        };
        let note = unreadable[PROFILE_SAVE as usize]
            .then_some(c2_core::text::tr(c2_core::text::Key::NoticesSaveUnreadable));
        let collection = save.then(|| self.collection_to_rescue(disk)).flatten();
        let unsaved = recovery::Unsaved {
            sav: &sav,
            rec: &rec,
            room: save.then_some(&self.room),
            collection: collection.as_deref(),
            record: record.then_some(held),
            hunter: Some(&self.room),
            note,
        };
        let places = recovery::card_places("card:", "", app);
        let (written, line, title) = match recovery::keep(disk, &places, &unsaved) {
            Ok(at) => {
                let at = match at.strip_prefix("card:") {
                    Some(path) => {
                        c2_core::text::trf(c2_core::text::Key::NoticesSdCardPlace, &[&path])
                    }
                    None => format!("wiiu/apps/{app}/{at}"),
                };
                (
                    true,
                    format!("error: the hunt is not saved; a recovery copy is at {at}"),
                    c2_core::text::trf(c2_core::text::Key::NoticesRecoveryCopy, &[&at]),
                )
            }
            Err(why) => (
                false,
                format!("error: no recovery copy of the unsaved hunt could be written: {why}"),
                String::from(c2_core::text::tr(c2_core::text::Key::NoticesRecoveryFailed)),
            ),
        };
        self.standing.log.push(line);
        self.standing.copy = Some(Copied { written, title });
        self.full = true;
    }

    /// Writes the change the Archive screen asked for, with the save; whether
    /// there was one. One that can't be written is said, and nothing changed.
    pub fn write_archive(&mut self, disk: &mut dyn Disk) -> bool {
        let Some(change) = self.archive.as_mut().and_then(|view| view.change.take()) else {
            return false;
        };
        let done = self.change_collection(disk, |col| change.apply(col));
        self.full = true;
        let (Some(view), Some(now)) = (self.archive.as_deref_mut(), self.collection.as_ref())
        else {
            // It can't be read any more: the choice page says why.
            self.open_trophy_choice();
            return true;
        };
        match done {
            Ok(done) => {
                let species = &view.species;
                let name = |t: &c2_core::trophy_collection::Trophy| name_of(species, t);
                view.manager.wrote(now.clone(), done, name);
            }
            Err(why) => view.manager.refused(&why),
        }
        true
    }

    /// Writes both files, as a hunt's end does with the original screens.
    /// Returns a bit per file that couldn't be written (`PROFILE_*`); what
    /// it holds waits.
    pub fn save_profiles(&mut self, disk: &mut dyn Disk) -> u32 {
        let mut failed = 0;
        self.diag(format!(
            "save_profiles: waiting {:?}",
            self.standing.waiting
        ));
        for which in [PROFILE_SAVE, PROFILE_RECORD] {
            if let Err(why) = self.write_profile(disk, which) {
                failed |= 1 << which;
                if self.standing.waiting[which as usize] {
                    self.save_failed(which, why);
                }
            }
        }
        self.diag(format!(
            "save_profiles: failed mask {failed:#04b}, notice showing {}",
            self.standing.failing
        ));
        failed
    }

    pub(super) fn save_failed(&mut self, which: u32, why: String) {
        self.diag(format!("save_failed {}: {why}", FILES[which as usize]));
        self.full |= !self.standing.failing;
        self.standing.failing = true;
        let reported = &mut self.standing.reported[which as usize];
        if reported.as_ref() != Some(&why) {
            self.standing.log.push(format!(
                "error: could not save the hunt: {why}; it is kept and will be tried again"
            ));
            *reported = Some(why);
        }
    }

    /// `ms` pass: now and then what failed is tried again. Whether the
    /// notice changed, so the screen is to be drawn again.
    pub fn retry_profiles(&mut self, disk: &mut dyn Disk, ms: u32) -> bool {
        if !self.standing.failing || !self.standing.clock.due(ms) {
            return false;
        }
        self.diag(format!("retry due: waiting {:?}", self.standing.waiting));
        for which in [PROFILE_SAVE, PROFILE_RECORD] {
            if self.standing.waiting[which as usize] {
                if let Err(why) = self.write_profile(disk, which) {
                    self.save_failed(which, why);
                }
            }
        }
        self.diag(format!(
            "retry done: notice showing {}",
            self.standing.failing
        ));
        !self.standing.failing
    }

    /// Whether the notice shows: a write has failed and is waiting.
    pub fn save_failing(&self) -> bool {
        self.standing.failing
    }

    /// The title's line.
    pub fn title_notice(&self) -> Option<&str> {
        if let Some(copy) = self.standing.copy.as_ref().filter(|_| self.save_failing()) {
            return Some(&copy.title);
        }
        let notice = self.notice.as_deref()?;
        match &self.standing.said {
            Some((done, not)) if self.save_failing() && done == notice => Some(not),
            _ => Some(notice),
        }
    }

    /// The lines to log since the last call.
    pub fn take_save_log(&mut self) -> Vec<String> {
        core::mem::take(&mut self.standing.log)
    }

    /// The notice over a menu page, while a write waits.
    pub(super) fn draw_save_notice(&self, c: &mut Canvas, place: Place) {
        if !self.save_failing() {
            return;
        }
        self.notice_drawn(place);
        c.fill(NOTICE_BOX, [0, 0, 0, 190]);
        c.text_centered(self.font(), NOTICE_BOX, 18.0, NOTICE_INK, notice());
    }
}
