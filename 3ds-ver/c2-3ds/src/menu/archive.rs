//! Dual-screen Trophy Room choice and Archive UI for Nintendo 3DS.
//!
//! Activated only when `Settings::multi_trophy_room` is enabled. Multi-trophy
//! room creation is gated off on 3DS (`TrophyPlatform::N3ds`, cap 50): players
//! choose between entering the single Trophy Room or opening the Archive.
//!
//! What the screen does is shared (`c2_core::trophy_collection::manage`); here
//! are its places on the bottom screen, the buttons and the writing. The
//! drawing is `archive_draw`.

use c2_core::area::TimeOfDay;
use c2_core::dino::DinoInfo;
use c2_core::save_file::trophies::Commit;
use c2_core::save_queue::console::Opened;
use c2_core::text::{tr, trf, Key};
use c2_core::trophy_collection::manage::{Change, Manager, Page, Press, Pressed, Tab};
use c2_core::trophy_collection::{Trophy, TrophyCollection};
use c2_formats::bits::Bits;
use c2_vfs::Vfs;

use super::{Keys, Menu, Step, BACK, BAR_Y};
use crate::draw2d::inside;
use crate::gpu::Texture;
use crate::hunt::Setup;
use crate::rules::Role;
use crate::ui::load;

/// Two-option Trophy Room entry buttons (bottom screen 320x240).
pub(super) const CHOICE_ENTER: [f32; 4] = [32.0, 54.0, 256.0, 44.0];
pub(super) const CHOICE_ARCHIVE: [f32; 4] = [32.0, 114.0, 256.0, 44.0];

/// Archive list layout (bottom screen 320x240): the tabs, the rows and the
/// notice line under them.
const LIST_Y: f32 = 24.0;
const ROW_H: f32 = 18.0;
pub(super) const LIST_ROWS: usize = 7;
const LIST_W: f32 = 312.0;
pub(super) const NOTICE_Y: f32 = 158.0;

/// Archive action buttons row (above Back bar at y=212).
pub(super) const ACT_Y: f32 = 178.0;
const ACT_H: f32 = 24.0;
pub(super) const ACT_MOVE: [f32; 4] = [4.0, ACT_Y, 162.0, ACT_H];
pub(super) const ACT_SWAP: [f32; 4] = [170.0, ACT_Y, 82.0, ACT_H];
pub(super) const ACT_DELETE: [f32; 4] = [256.0, ACT_Y, 60.0, ACT_H];

/// Paging arrows in the bottom bar.
pub(super) const PREV_BTN: [f32; 4] = [220.0, BAR_Y, 44.0, 24.0];
pub(super) const NEXT_BTN: [f32; 4] = [272.0, BAR_Y, 44.0, 24.0];

/// A pick's and a question's buttons, in the action row's place.
pub(super) const YES: [f32; 4] = [28.0, ACT_Y, 120.0, ACT_H];
pub(super) const NO: [f32; 4] = [172.0, ACT_Y, 120.0, ACT_H];

/// The two lists' tabs.
pub(super) fn tab_rect(tab: Tab) -> [f32; 4] {
    let x = match tab {
        Tab::Archive => 4.0,
        Tab::Room => 162.0,
    };
    [x, 2.0, 154.0, 18.0]
}

pub(super) fn row_rect(i: usize) -> [f32; 4] {
    [4.0, LIST_Y + i as f32 * ROW_H, LIST_W, ROW_H - 2.0]
}

/// The answers for a waiting trophy: up to six.
pub(super) fn answer_rect(i: usize) -> [f32; 4] {
    [32.0, 36.0 + i as f32 * 29.0, 256.0, 24.0]
}

/// Per-species metadata indexed by `_RES.TXT` character `ctype`.
#[derive(Debug, Clone, Default)]
pub(super) struct SpeciesMeta {
    pub name: String,
    pub mass: f32,
    pub length: f32,
    pub pic_paths: Vec<String>,
}

pub(super) struct ArchiveScreen {
    /// `Err`: the collection can't be read (the reason), so the Archive is
    /// closed.
    pub manager: Result<Manager, String>,
    pub species: Vec<SpeciesMeta>,
    pub choice_focus: usize,
    /// Where the Archive goes back to.
    from: Step,
    pic_key: Option<i32>,
    pub pic: Option<Texture>,
}

impl ArchiveScreen {
    pub(super) fn species_of(&self, ctype: i32) -> Option<&SpeciesMeta> {
        usize::try_from(ctype)
            .ok()
            .and_then(|idx| self.species.get(idx))
    }

    pub(super) fn trophy_name(&self, t: &Trophy) -> String {
        name_of(&self.species, t)
    }
}

fn name_of(species: &[SpeciesMeta], t: &Trophy) -> String {
    usize::try_from(t.ctype)
        .ok()
        .and_then(|i| species.get(i))
        .map(|s| s.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| trf(Key::TrophyArchiveSpeciesNumber, &[&t.ctype]))
}

impl Menu {
    /// Builds the species catalog indexed by `_RES.TXT` character `ctype`.
    fn build_archive_species(&self) -> Vec<SpeciesMeta> {
        let first = self
            .areas
            .first()
            .map(|(s, _)| s.as_str())
            .unwrap_or("AREA1");
        let neutral = self.rules.hunt(first, TimeOfDay::Day, Bits::ALL);
        neutral
            .res
            .characters
            .iter()
            .enumerate()
            .map(|(idx, def)| {
                let info = DinoInfo::from_def(def);
                let mut pic_paths = Vec::new();
                if let Some(Role::Slot(k)) = neutral.roles.get(idx).copied() {
                    pic_paths.push(format!("C2RS/MENU/DINO{}.TX", k + 1));
                }
                if let Some(key) = neutral.keys.get(idx) {
                    pic_paths.push(format!("C2RS/MENU/S/{key}.TX"));
                    pic_paths.push(format!("C2RS/MENU/R/{key}.TX"));
                }
                SpeciesMeta {
                    name: info.name,
                    mass: info.mass,
                    length: info.length,
                    pic_paths,
                }
            })
            .collect()
    }

    fn read_archive(&mut self, from: Step) -> Box<ArchiveScreen> {
        let manage = |c: TrophyCollection, view_only| Manager::new(c, LIST_ROWS, true, view_only);
        let manager = match crate::save::open_collection(&self.save) {
            Opened::Open(hunter) => {
                // A change that was cut short may have been finished.
                self.save.bodies = hunter.save.bodies;
                Ok(manage(hunter.collection, false))
            }
            Opened::ViewOnly(hunter) => Ok(manage(hunter.collection, true)),
            Opened::Closed(why) => Err(why),
        };
        Box::new(ArchiveScreen {
            manager,
            species: self.build_archive_species(),
            choice_focus: 0,
            from,
            pic_key: None,
            pic: None,
        })
    }

    pub(super) fn open_trophy_choice(&mut self) {
        self.archive_screen = Some(self.read_archive(Step::TrophyChoice));
        self.step = Step::TrophyChoice;
    }

    /// Before the hunt `setup`: whether it can start. Waiting trophies are
    /// settled first, and a collection that can't be read is said once.
    pub fn trophies_ready(&mut self, setup: &Setup) -> bool {
        if !setup.keeps_overflow {
            return true;
        }
        let mut screen = self.read_archive(self.step);
        match &mut screen.manager {
            Ok(m) if matches!(m.page, Page::Waiting { .. }) => {
                m.notice = Some(tr(Key::TrophyArchiveWaitingBeforeHunt).into());
                self.archive_screen = Some(screen);
                self.step = Step::Archive;
                false
            }
            Ok(_) => true,
            Err(_) => {
                use std::sync::atomic::{AtomicU32, Ordering};
                /// A bit for each hunter who was told in this run.
                static TOLD: AtomicU32 = AtomicU32::new(0);
                let bit = 1 << crate::save::hunter();
                if TOLD.fetch_or(bit, Ordering::Relaxed) & bit != 0 {
                    return true;
                }
                self.archive_screen = Some(screen);
                self.step = Step::TrophyChoice;
                false
            }
        }
    }

    /// The menu opens: trophies a hunt left waiting come first.
    pub fn offer_waiting(&mut self) {
        if !self.settings.multi_trophy_room {
            return;
        }
        let screen = self.read_archive(self.step);
        let waits = |m: &Manager| matches!(m.page, Page::Waiting { .. });
        if screen.manager.as_ref().is_ok_and(waits) {
            self.archive_screen = Some(screen);
            self.step = Step::Archive;
        }
    }

    pub fn trophy_archive_active(&self) -> bool {
        matches!(self.step, Step::TrophyChoice | Step::Archive)
    }

    pub(super) fn sync_archive_pic(&mut self, vfs: &Vfs) {
        if self.step != Step::Archive {
            return;
        }
        let Some(scr) = self.archive_screen.as_mut() else {
            return;
        };
        let shown = scr.manager.as_ref().ok().and_then(Manager::highlighted);
        let want = shown.map(|t| t.ctype);
        if scr.pic_key == want {
            return;
        }
        scr.pic_key = want;
        scr.pic = want.and_then(|ctype| {
            let paths = &scr.species_of(ctype)?.pic_paths;
            paths.iter().find_map(|path| load(vfs, path))
        });
    }

    pub fn trophy_archive_input(&mut self, k: Keys, tap: Option<(f32, f32)>) -> Option<Setup> {
        match self.step {
            Step::TrophyChoice => self.trophy_choice_input(k, tap),
            Step::Archive => {
                self.archive_input(k, tap);
                None
            }
            _ => None,
        }
    }

    fn trophy_choice_input(&mut self, k: Keys, tap: Option<(f32, f32)>) -> Option<Setup> {
        if k.b || tap.is_some_and(|(x, y)| inside(BACK, x, y)) {
            self.archive_screen = None;
            self.step = Step::Title;
            return None;
        }
        let scr = self.archive_screen.as_mut()?;
        if k.up || k.down {
            scr.choice_focus = 1 - scr.choice_focus;
        }
        let action = match tap {
            Some((x, y)) if inside(CHOICE_ENTER, x, y) => 0,
            Some((x, y)) if inside(CHOICE_ARCHIVE, x, y) => 1,
            None if k.a => scr.choice_focus,
            _ => return None,
        };
        if action == 0 {
            self.archive_screen = None;
            self.step = Step::Title;
            return Some(self.trophy_setup());
        }
        // Closed: the top screen says why.
        if scr.manager.is_ok() {
            scr.from = Step::TrophyChoice;
            self.step = Step::Archive;
        }
        None
    }

    fn archive_input(&mut self, k: Keys, tap: Option<(f32, f32)>) {
        let Some(scr) = self.archive_screen.as_mut() else {
            return;
        };
        let Ok(manager) = scr.manager.as_mut() else {
            return;
        };
        let press = match tap {
            Some((x, y)) => touched(manager, x, y),
            None => pressed(manager, &k),
        };
        let Some(press) = press else {
            return;
        };
        match manager.press(press) {
            Pressed::Write(change) => self.write_archive(change),
            Pressed::Close => {
                self.step = scr.from;
                if self.step == Step::TrophyChoice {
                    // The choice for a waiting trophy comes up again.
                    self.open_trophy_choice();
                } else {
                    self.archive_screen = None;
                }
            }
            Pressed::Nothing | Pressed::Redraw => {}
        }
    }

    /// Writes a change; one that can't be is said, and nothing changed.
    fn write_archive(&mut self, change: Change) {
        let Some(scr) = self.archive_screen.as_mut() else {
            return;
        };
        let Ok(manager) = scr.manager.as_mut() else {
            return;
        };
        match crate::save::change_collection(&self.save, |c| change.apply(c)) {
            // What still has to be written shows the notice and is retried.
            Commit::Done(done, hunter) | Commit::KeptWillRetry(done, hunter, _) => {
                self.save = hunter.save;
                manager.wrote(hunter.collection, done, |t| name_of(&scr.species, t));
            }
            Commit::Refused(why) => manager.refused(&why),
        }
    }
}

/// What the buttons press.
fn pressed(m: &Manager, k: &Keys) -> Option<Press> {
    let asks = matches!(m.page, Page::Ask { .. });
    [
        (k.b, Press::Back),
        // The question's buttons are named for A and B.
        (k.a && asks, Press::Yes),
        (k.a, Press::Act),
        (k.up, Press::Up),
        (k.down, Press::Down),
        ((k.left || k.right) && !asks, Press::Sideways),
        (k.l, Press::PageUp),
        (k.r, Press::PageDown),
        (k.x, Press::Move),
        (k.y, Press::Swap),
    ]
    .into_iter()
    .find_map(|(on, press)| on.then_some(press))
}

/// What a tap presses.
fn touched(m: &Manager, x: f32, y: f32) -> Option<Press> {
    let on = |r: [f32; 4]| inside(r, x, y);
    if matches!(m.page, Page::Waiting { .. }) {
        let answers = 0..m.choices().len();
        return answers
            .into_iter()
            .find(|&i| on(answer_rect(i)))
            .map(Press::Row);
    }
    if m.list().is_some() {
        if let Some(row) = (0..LIST_ROWS).find(|&i| on(row_rect(i))) {
            return Some(Press::Row(row));
        }
        if m.scrolls() && on(PREV_BTN) {
            return Some(Press::PageUp);
        }
        if m.scrolls() && on(NEXT_BTN) {
            return Some(Press::PageDown);
        }
    }
    if matches!(m.page, Page::Browse | Page::Replace) {
        if let Some(tab) = Tab::ALL.into_iter().find(|&tab| on(tab_rect(tab))) {
            return Some(Press::Tab(tab));
        }
    }
    if m.page == Page::Browse {
        return [
            (BACK, Press::Back),
            (ACT_MOVE, Press::Move),
            (ACT_SWAP, Press::Swap),
            (ACT_DELETE, Press::Delete),
        ]
        .into_iter()
        .find_map(|(r, press)| on(r).then_some(press));
    }
    if on(YES) {
        Some(Press::Yes)
    } else {
        on(NO).then_some(Press::Back)
    }
}
