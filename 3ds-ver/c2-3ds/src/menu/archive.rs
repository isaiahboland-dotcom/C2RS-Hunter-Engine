//! Dual-screen Trophy Room choice and Archive UI for Nintendo 3DS.
//!
//! Activated only when `Settings::multi_trophy_room` is enabled. Multi-trophy
//! room creation is gated off on 3DS (`TrophyPlatform::N3ds`, cap 50): players
//! choose between entering the single Trophy Room or opening the Archive.

use c2_core::area::TimeOfDay;
use c2_core::dino::DinoInfo;
use c2_core::save_file::trophies::Commit;
use c2_core::save_queue::console::Opened;
use c2_core::text::{tr, trf, Key};
use c2_core::trophy_collection::{
    Trophy, TrophyCollection, TrophyError, TrophySource, ARCHIVE_CAP_N3DS, ROOM_SLOTS,
};
use c2_formats::bits::Bits;
use c2_vfs::Vfs;

use super::{terminal_look, Keys, Look, Menu, Step, BACK, BAR_Y, CLASSIC_LOOK};
use crate::draw2d::{inside, Canvas, Rgba};
use crate::gpu::{Gpu, Texture, TOP_W};
use crate::hunt::Setup;
use crate::rules::Role;
use crate::ui::load;

/// Two-option Trophy Room entry buttons (bottom screen 320x240).
const CHOICE_ENTER: [f32; 4] = [32.0, 54.0, 256.0, 44.0];
const CHOICE_ARCHIVE: [f32; 4] = [32.0, 114.0, 256.0, 44.0];

/// Archive list layout (bottom screen 320x240).
const LIST_Y: f32 = 24.0;
const ROW_H: f32 = 18.0;
const LIST_ROWS: usize = 8;
const LIST_W: f32 = 312.0;

/// Archive action buttons row (above Back bar at y=212).
const ACT_Y: f32 = 178.0;
const ACT_H: f32 = 24.0;
const ACT_MOVE: [f32; 4] = [4.0, ACT_Y, 162.0, ACT_H];
const ACT_SWAP: [f32; 4] = [170.0, ACT_Y, 82.0, ACT_H];
const ACT_DELETE: [f32; 4] = [256.0, ACT_Y, 60.0, ACT_H];

/// Paging arrows in the bottom bar.
const PREV_BTN: [f32; 4] = [220.0, BAR_Y, 44.0, 24.0];
const NEXT_BTN: [f32; 4] = [272.0, BAR_Y, 44.0, 24.0];

/// Modal buttons for SwapPick / ConfirmDelete (bottom screen).
const MODAL_YES: [f32; 4] = [28.0, 152.0, 120.0, 28.0];
const MODAL_NO: [f32; 4] = [172.0, 152.0, 120.0, 28.0];

/// Top screen trophy picture frame (400x240).
const PIC_RECT: [f32; 4] = [10.0, 24.0, 152.0, 104.0];

const DISABLED_BG: Rgba = [42, 42, 42, 255];
const DISABLED_FG: Rgba = [110, 110, 110, 255];
const WARN_RED: Rgba = [160, 56, 44, 255];
const AMBER: Rgba = [240, 190, 80, 255];

/// Per-species metadata indexed by `_RES.TXT` character `ctype`.
#[derive(Debug, Clone, Default)]
pub(super) struct SpeciesMeta {
    pub name: String,
    pub mass: f32,
    pub length: f32,
    pub pic_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ArchiveMode {
    Browse,
    SwapPick {
        room_slots: Vec<usize>,
        focus: usize,
        scroll: usize,
    },
    ConfirmDelete,
}

pub(super) struct ArchiveScreen {
    pub collection: TrophyCollection,
    pub species: Vec<SpeciesMeta>,
    pub choice_focus: usize,
    pub selected: usize,
    pub scroll: usize,
    pub mode: ArchiveMode,
    pub pic_key: Option<i32>,
    pub pic: Option<Texture>,
    pub notice: Option<String>,
}

impl ArchiveScreen {
    pub(super) fn new(collection: TrophyCollection, species: Vec<SpeciesMeta>) -> Self {
        Self {
            collection,
            species,
            choice_focus: 0,
            selected: 0,
            scroll: 0,
            mode: ArchiveMode::Browse,
            pic_key: None,
            pic: None,
            notice: None,
        }
    }

    pub(super) fn room_occupied(&self) -> usize {
        self.collection
            .active_room()
            .map_or(0, |r| r.occupied_count())
    }

    pub(super) fn room_is_full(&self) -> bool {
        self.collection.active_room().is_some_and(|r| r.is_full())
    }

    pub(super) fn room_is_empty(&self) -> bool {
        self.collection.active_room().is_none_or(|r| r.is_empty())
    }

    pub(super) fn archive_label(&self) -> String {
        trf(
            Key::TrophyArchiveLabel,
            &[&self.collection.archive.len(), &ARCHIVE_CAP_N3DS],
        )
    }

    pub(super) fn can_move_to_room(&self) -> bool {
        !self.collection.archive.is_empty() && !self.room_is_full()
    }

    pub(super) fn can_swap_with(&self) -> bool {
        !self.collection.archive.is_empty() && !self.room_is_empty()
    }

    pub(super) fn can_delete(&self) -> bool {
        !self.collection.archive.is_empty()
    }

    pub(super) fn occupied_room_slots(&self) -> Vec<usize> {
        self.collection
            .active_room()
            .map(|r| {
                r.trophies
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| s.is_some().then_some(i))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn clamp_selected(&mut self) {
        let len = self.collection.archive.len();
        if len == 0 {
            self.selected = 0;
            self.scroll = 0;
            return;
        }
        if self.selected >= len {
            self.selected = len - 1;
        }
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + LIST_ROWS {
            self.scroll = self.selected + 1 - LIST_ROWS;
        }
    }

    pub(super) fn move_selected_to_room(&mut self) -> Result<usize, String> {
        if self.collection.archive.is_empty() {
            return Err(tr(Key::TrophyArchiveEmpty).into());
        }
        let active_id = self.collection.active_room_id;
        let slot = self
            .collection
            .active_room()
            .and_then(|r| r.first_empty_slot())
            .ok_or_else(|| tr(Key::TrophyArchiveRoomFull).to_string())?;
        let idx = self.selected.min(self.collection.archive.len() - 1);
        self.collection
            .move_archive_to_room(idx, active_id, slot)
            .map_err(|e| e.to_string())?;
        self.pic_key = None;
        self.pic = None;
        self.clamp_selected();
        Ok(slot)
    }

    pub(super) fn swap_selected_with_slot(&mut self, slot: usize) -> Result<(), String> {
        if self.collection.archive.is_empty() {
            return Err(tr(Key::TrophyArchiveEmpty).into());
        }
        let idx = self.selected.min(self.collection.archive.len() - 1);
        let active_id = self.collection.active_room_id;
        self.collection
            .swap_with(TrophySource::Archive { index: idx }, active_id, slot)
            .map_err(|e| e.to_string())?;
        self.pic_key = None;
        self.pic = None;
        Ok(())
    }

    pub(super) fn delete_selected(&mut self) -> Result<Trophy, String> {
        if self.collection.archive.is_empty() {
            return Err(tr(Key::TrophyArchiveEmpty).into());
        }
        let idx = self.selected.min(self.collection.archive.len() - 1);
        match self.collection.delete_from_archive(idx) {
            Ok(removed) => {
                self.pic_key = None;
                self.pic = None;
                self.clamp_selected();
                Ok(removed)
            }
            Err(TrophyError::TrophyLocked) => Err(tr(Key::TrophyArchiveLocked).into()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn selected_archive_trophy(&self) -> Option<&Trophy> {
        self.collection.archive.trophies.get(self.selected)
    }

    fn selected_room_slot(&self) -> Option<usize> {
        match &self.mode {
            ArchiveMode::SwapPick {
                room_slots, focus, ..
            } => room_slots.get(*focus).copied(),
            _ => None,
        }
    }

    fn displayed_trophy(&self) -> Option<(&Trophy, bool)> {
        if let Some(slot) = self.selected_room_slot() {
            if let Some(t) = self
                .collection
                .active_room()
                .and_then(|r| r.trophies.get(slot))
                .and_then(|s| s.as_ref())
            {
                return Some((t, true));
            }
        }
        self.selected_archive_trophy().map(|t| (t, false))
    }

    fn species_of(&self, ctype: i32) -> Option<&SpeciesMeta> {
        usize::try_from(ctype)
            .ok()
            .and_then(|idx| self.species.get(idx))
    }

    fn trophy_name(&self, t: &Trophy) -> String {
        self.species_of(t.ctype)
            .map(|s| s.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| trf(Key::TrophyArchiveSpeciesNumber, &[&t.ctype]))
    }
}

fn cut(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

fn row_rect(i: usize) -> [f32; 4] {
    [4.0, LIST_Y + i as f32 * ROW_H, LIST_W, ROW_H - 2.0]
}

fn draw_box(c: &mut Canvas, r: [f32; 4], fill: Rgba, edge: Rgba, framed: bool) {
    if framed {
        crate::dhc_look::frame(c, r, fill, edge);
    } else {
        c.rect([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], edge);
        c.rect(r, fill);
    }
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

    pub(super) fn open_trophy_choice(&mut self) {
        let collection = match crate::save::open_collection(&self.save) {
            Opened::Open(hunter) => hunter.collection,
            Opened::ViewOnly(_) => {
                self.message = Some(tr(Key::TrophyArchiveHuntNotSavedYet).into());
                return;
            }
            Opened::Closed(why) => {
                self.message = Some(trf(Key::TrophyArchiveArchiveClosed, &[&why]));
                return;
            }
        };
        let species = self.build_archive_species();
        self.archive_screen = Some(Box::new(ArchiveScreen::new(collection, species)));
        self.step = Step::TrophyChoice;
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
        let want = scr.displayed_trophy().map(|(t, _)| t.ctype);
        if scr.pic_key == want {
            return;
        }
        scr.pic_key = want;
        scr.pic = None;
        if let Some(ctype) = want {
            if let Some(meta) = scr.species_of(ctype) {
                for path in &meta.pic_paths {
                    if let Some(tex) = load(vfs, path) {
                        scr.pic = Some(tex);
                        break;
                    }
                }
            }
        }
    }

    /// Writes the change the screen made; one that can't be is taken back.
    fn persist_archive(&mut self) {
        let Some(scr) = self.archive_screen.as_mut() else {
            return;
        };
        let changed = scr.collection.clone();
        match crate::save::change_collection(&self.save, |c| {
            *c = changed;
            Ok(())
        }) {
            Commit::Done((), hunter) | Commit::KeptWillRetry((), hunter, _) => {
                self.save = hunter.save;
            }
            Commit::Refused(_) => {
                if let Opened::Open(hunter) | Opened::ViewOnly(hunter) =
                    crate::save::open_collection(&self.save)
                {
                    scr.collection = hunter.collection;
                }
                scr.notice = Some(tr(Key::TrophyArchiveNotSavedRevertedShort).into());
            }
        }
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
        if k.up || k.down {
            if let Some(scr) = self.archive_screen.as_mut() {
                scr.choice_focus = 1 - scr.choice_focus;
            }
        }
        let mut action = None;
        if let Some((x, y)) = tap {
            if inside(CHOICE_ENTER, x, y) {
                action = Some(0);
            } else if inside(CHOICE_ARCHIVE, x, y) {
                action = Some(1);
            }
        } else if k.a {
            action = self.archive_screen.as_ref().map(|s| s.choice_focus);
        }
        match action {
            Some(0) => {
                self.archive_screen = None;
                self.step = Step::Title;
                Some(self.trophy_setup())
            }
            Some(1) => {
                if let Some(scr) = self.archive_screen.as_mut() {
                    scr.mode = ArchiveMode::Browse;
                    scr.notice = None;
                }
                self.step = Step::Archive;
                None
            }
            _ => None,
        }
    }

    fn archive_input(&mut self, k: Keys, tap: Option<(f32, f32)>) {
        let mut persist = false;
        let mut back_to_choice = false;
        if let Some(scr) = self.archive_screen.as_mut() {
            match scr.mode.clone() {
                ArchiveMode::Browse => {
                    if k.b || tap.is_some_and(|(x, y)| inside(BACK, x, y)) {
                        back_to_choice = true;
                    } else {
                        let len = scr.collection.archive.len();
                        if k.up && scr.selected > 0 {
                            scr.selected -= 1;
                            scr.clamp_selected();
                            scr.notice = None;
                        } else if k.down && scr.selected + 1 < len {
                            scr.selected += 1;
                            scr.clamp_selected();
                            scr.notice = None;
                        } else if (k.l || tap.is_some_and(|(x, y)| inside(PREV_BTN, x, y)))
                            && scr.scroll > 0
                        {
                            scr.scroll = scr.scroll.saturating_sub(LIST_ROWS);
                            scr.selected = scr.scroll;
                        } else if (k.r || tap.is_some_and(|(x, y)| inside(NEXT_BTN, x, y)))
                            && scr.scroll + LIST_ROWS < len
                        {
                            scr.scroll = (scr.scroll + LIST_ROWS).min(len.saturating_sub(1));
                            scr.selected = scr.scroll;
                        }

                        if let Some((x, y)) = tap {
                            for row in 0..LIST_ROWS {
                                let idx = scr.scroll + row;
                                if idx < len && inside(row_rect(row), x, y) {
                                    scr.selected = idx;
                                    scr.notice = None;
                                    break;
                                }
                            }
                        }

                        let hit_move = k.x || tap.is_some_and(|(x, y)| inside(ACT_MOVE, x, y));
                        let hit_swap =
                            k.a || k.y || tap.is_some_and(|(x, y)| inside(ACT_SWAP, x, y));
                        let hit_delete = tap.is_some_and(|(x, y)| inside(ACT_DELETE, x, y));

                        if hit_move {
                            if scr.room_is_full() {
                                scr.notice = Some(tr(Key::TrophyArchiveRoomFull).into());
                            } else if scr.can_move_to_room() {
                                match scr.move_selected_to_room() {
                                    Ok(slot) => {
                                        scr.notice = Some(trf(
                                            Key::TrophyArchiveMovedToStand,
                                            &[&(slot + 1)],
                                        ));
                                        persist = true;
                                    }
                                    Err(e) => scr.notice = Some(e),
                                }
                            }
                        } else if hit_swap {
                            if scr.can_swap_with() {
                                let slots = scr.occupied_room_slots();
                                scr.mode = ArchiveMode::SwapPick {
                                    room_slots: slots,
                                    focus: 0,
                                    scroll: 0,
                                };
                                scr.notice = None;
                            } else if !scr.collection.archive.is_empty() {
                                scr.notice = Some(tr(Key::TrophyArchiveRoomEmpty).into());
                            }
                        } else if hit_delete && scr.can_delete() {
                            if scr.selected_archive_trophy().is_some_and(|t| t.locked()) {
                                scr.notice = Some(tr(Key::TrophyArchiveLocked).into());
                            } else {
                                scr.mode = ArchiveMode::ConfirmDelete;
                                scr.notice = None;
                            }
                        }
                    }
                }
                ArchiveMode::SwapPick {
                    room_slots,
                    mut focus,
                    mut scroll,
                } => {
                    if k.b || tap.is_some_and(|(x, y)| inside(MODAL_NO, x, y)) {
                        scr.mode = ArchiveMode::Browse;
                        scr.notice = None;
                    } else {
                        let len = room_slots.len();
                        if k.up && focus > 0 {
                            focus -= 1;
                        } else if k.down && focus + 1 < len {
                            focus += 1;
                        }
                        if focus < scroll {
                            scroll = focus;
                        } else if focus >= scroll + 6 {
                            scroll = focus + 1 - 6;
                        }
                        if let Some((x, y)) = tap {
                            for row in 0..6 {
                                let idx = scroll + row;
                                if idx < len
                                    && inside([8.0, 28.0 + row as f32 * 19.0, 304.0, 17.0], x, y)
                                {
                                    focus = idx;
                                    break;
                                }
                            }
                        }
                        let confirm = k.a || tap.is_some_and(|(x, y)| inside(MODAL_YES, x, y));
                        if confirm {
                            if let Some(&slot) = room_slots.get(focus) {
                                match scr.swap_selected_with_slot(slot) {
                                    Ok(()) => {
                                        scr.notice = Some(trf(
                                            Key::TrophyArchiveSwappedWithStand,
                                            &[&(slot + 1)],
                                        ));
                                        persist = true;
                                    }
                                    Err(e) => scr.notice = Some(e),
                                }
                            }
                            scr.mode = ArchiveMode::Browse;
                        } else {
                            scr.mode = ArchiveMode::SwapPick {
                                room_slots,
                                focus,
                                scroll,
                            };
                        }
                    }
                }
                ArchiveMode::ConfirmDelete => {
                    if k.b || tap.is_some_and(|(x, y)| inside(MODAL_NO, x, y)) {
                        scr.mode = ArchiveMode::Browse;
                    } else if k.a || tap.is_some_and(|(x, y)| inside(MODAL_YES, x, y)) {
                        match scr.delete_selected() {
                            Ok(removed) => {
                                let name = scr.trophy_name(&removed);
                                scr.notice =
                                    Some(trf(Key::TrophyArchiveDeleted, &[&cut(&name, 16)]));
                                persist = true;
                            }
                            Err(e) => scr.notice = Some(e),
                        }
                        scr.mode = ArchiveMode::Browse;
                    }
                }
            }
        }
        if persist {
            self.persist_archive();
        }
        if back_to_choice {
            if let Some(scr) = self.archive_screen.as_mut() {
                scr.mode = ArchiveMode::Browse;
                scr.notice = None;
            }
            self.step = Step::TrophyChoice;
        }
    }

    pub(super) fn draw_trophy_archive(&mut self, gpu: &mut Gpu) {
        let framed = self.settings.dhc_terminal;
        let look = if framed {
            terminal_look()
        } else {
            CLASSIC_LOOK
        };
        let edge = if framed {
            crate::dhc_look::LINE()
        } else {
            super::GOLD
        };
        let mut c = std::mem::replace(&mut self.c, Canvas::new(None));
        gpu.begin_2d(None);
        c.rect([0.0, 0.0, TOP_W as f32, 240.0], look.bg);
        if let Some(scr) = self.archive_screen.as_deref() {
            match self.step {
                Step::TrophyChoice => self.draw_choice_top(scr, &mut c, gpu, &look, edge),
                _ => self.draw_archive_top(scr, &mut c, gpu, &look, edge, framed),
            }
        }
        c.flush(gpu);

        gpu.begin_2d(Some([look.bg[0], look.bg[1], look.bg[2]]));
        c.rect([0.0, 0.0, 320.0, 240.0], look.bg);
        if let Some(scr) = self.archive_screen.as_deref() {
            match self.step {
                Step::TrophyChoice => {
                    self.draw_choice_bottom(scr, &mut c, gpu, &look, edge, framed)
                }
                _ => self.draw_archive_bottom(scr, &mut c, gpu, &look, edge, framed),
            }
        }
        c.flush(gpu);
        self.c = c;
    }

    fn draw_choice_top(
        &self,
        scr: &ArchiveScreen,
        c: &mut Canvas,
        gpu: &mut Gpu,
        look: &Look,
        edge: Rgba,
    ) {
        c.rect([0.0, 18.0, TOP_W as f32, 1.0], edge);
        c.flush(gpu);
        c.text_c(
            gpu,
            200.0,
            5.0,
            1.0,
            look.title,
            tr(Key::TrophyArchiveTitleCaps),
        );
        let room_line = trf(
            Key::TrophyArchiveStandsUsed,
            &[&scr.room_occupied(), &ROOM_SLOTS],
        );
        let arch_line = trf(
            Key::TrophyArchiveStored,
            &[&scr.collection.archive.len(), &ARCHIVE_CAP_N3DS],
        );
        c.text_c(gpu, 200.0, 74.0, 1.0, look.value, &room_line);
        c.text_c(gpu, 200.0, 96.0, 1.0, look.value, &arch_line);
        if scr.room_is_full() {
            c.text_c(
                gpu,
                200.0,
                130.0,
                1.0,
                AMBER,
                tr(Key::TrophyArchiveRoomFullHint),
            );
        }
        c.text_c(
            gpu,
            200.0,
            188.0,
            1.0,
            look.label,
            &trf(Key::TrophyArchiveSingleRoomNote, &[&ARCHIVE_CAP_N3DS]),
        );
    }

    fn draw_choice_bottom(
        &self,
        scr: &ArchiveScreen,
        c: &mut Canvas,
        gpu: &mut Gpu,
        look: &Look,
        edge: Rgba,
        framed: bool,
    ) {
        let enter_lit = scr.choice_focus == 0;
        let arch_lit = scr.choice_focus == 1;
        draw_box(
            c,
            CHOICE_ENTER,
            if enter_lit { look.on } else { look.panel },
            if enter_lit { look.title } else { edge },
            framed,
        );
        draw_box(
            c,
            CHOICE_ARCHIVE,
            if arch_lit { look.on } else { look.panel },
            if arch_lit { look.title } else { edge },
            framed,
        );
        draw_box(c, BACK, look.panel, edge, framed);
        c.flush(gpu);

        c.text_c(
            gpu,
            160.0,
            18.0,
            1.0,
            look.title,
            tr(Key::TrophyArchiveSelectOption),
        );
        c.text_c(
            gpu,
            CHOICE_ENTER[0] + CHOICE_ENTER[2] / 2.0,
            CHOICE_ENTER[1] + 18.0,
            1.0,
            look.value,
            tr(Key::TrophyArchiveEnterRoom),
        );
        c.text_c(
            gpu,
            CHOICE_ARCHIVE[0] + CHOICE_ARCHIVE[2] / 2.0,
            CHOICE_ARCHIVE[1] + 18.0,
            1.0,
            look.value,
            &scr.archive_label(),
        );
        c.text_c(
            gpu,
            BACK[0] + BACK[2] / 2.0,
            BAR_Y + 8.0,
            1.0,
            look.value,
            tr(Key::CommonBack2),
        );
    }

    fn draw_archive_top(
        &self,
        scr: &ArchiveScreen,
        c: &mut Canvas,
        gpu: &mut Gpu,
        look: &Look,
        edge: Rgba,
        framed: bool,
    ) {
        c.rect([0.0, 17.0, TOP_W as f32, 1.0], edge);
        let swapping = matches!(scr.mode, ArchiveMode::SwapPick { .. });
        let header = if swapping {
            tr(Key::TrophyArchiveSwapHeaderCaps)
        } else {
            tr(Key::TrophyArchiveDetailsHeaderCaps)
        };
        let cap_text = format!("{} / {}", scr.collection.archive.len(), ARCHIVE_CAP_N3DS);
        c.flush(gpu);
        c.text(gpu, 8.0, 4.0, 1.0, look.title, header);
        c.text(
            gpu,
            TOP_W as f32 - 8.0 - cap_text.len() as f32 * 8.0,
            4.0,
            1.0,
            look.label,
            &cap_text,
        );

        let Some((trophy, is_room)) = scr.displayed_trophy() else {
            c.text_c(
                gpu,
                200.0,
                112.0,
                1.0,
                look.label,
                tr(Key::TrophyArchiveEmpty),
            );
            return;
        };

        draw_box(c, PIC_RECT, look.panel, edge, framed);
        c.flush(gpu);
        if let Some(tex) = scr.pic.as_ref() {
            c.image(
                gpu,
                tex,
                PIC_RECT,
                [0.0, 0.0, 1.0, 0.62],
                [255, 255, 255, 255],
            );
        } else {
            let short = cut(&scr.trophy_name(trophy), 16);
            c.text_c(
                gpu,
                PIC_RECT[0] + PIC_RECT[2] / 2.0,
                PIC_RECT[1] + PIC_RECT[3] / 2.0 - 4.0,
                1.0,
                look.label,
                &short,
            );
        }

        let name = scr.trophy_name(trophy);
        let meta = scr.species_of(trophy.ctype);
        let mass = meta.map_or(0.0, |m| m.mass);
        let length = meta.map_or(0.0, |m| m.length);
        let sc = trophy.scale;
        let us = self.save.options.sys != 0;
        let (weight, len, range) = if us {
            (
                trf(
                    Key::TrophyRoomUnitTUs,
                    &[&format_args!("{:.2}", mass * sc * sc / 0.907)],
                ),
                trf(
                    Key::TrophyRoomN2Ft,
                    &[&format_args!("{:.2}", length * sc / 0.3)],
                ),
                trf(
                    Key::TrophyRoomN1Ft,
                    &[&format_args!("{:.1}", trophy.range / 0.3)],
                ),
            )
        } else {
            (
                trf(
                    Key::TrophyRoomUnitTMetric,
                    &[&format_args!("{:.2}", mass * sc * sc)],
                ),
                trf(
                    Key::TrophyRoomUnitMLen,
                    &[&format_args!("{:.2}", length * sc)],
                ),
                trf(
                    Key::TrophyRoomUnitMRange,
                    &[&format_args!("{:.1}", trophy.range)],
                ),
            )
        };
        let weapon = usize::try_from(trophy.weapon)
            .ok()
            .and_then(|w| self.weapons.get(w))
            .map_or(tr(Key::TrophyArchiveUnknownWeapon), |w| w.name.as_str());
        let (d, m, y) = (
            trophy.date & 255,
            (trophy.date >> 10) & 255,
            trophy.date >> 20,
        );
        let date = if us {
            format!("{m}.{d}.{y}")
        } else {
            format!("{d}.{m}.{y}")
        };
        let time = format!("{}:{:02}", (trophy.time >> 10) & 255, trophy.time & 255);
        let area_idx = trophy.area() as usize;
        let area_name = self.areas.get(area_idx.saturating_sub(1)).map_or_else(
            || trf(Key::TrophyRoomArea2, &[&trophy.area()]),
            |a| a.1.name.clone(),
        );
        let title = if trophy.locked() {
            trf(Key::TrophyArchiveNameLockedTag, &[&name])
        } else {
            name
        };

        let x = 172.0;
        c.text(gpu, x, 26.0, 1.0, look.title, &cut(&title, 27));
        c.text(
            gpu,
            x,
            44.0,
            1.0,
            look.value,
            &trf(Key::TrophyArchiveStatScore, &[&trophy.score]),
        );
        c.text(
            gpu,
            x,
            60.0,
            1.0,
            look.value,
            &trf(Key::TrophyArchiveStatWeight, &[&weight]),
        );
        c.text(
            gpu,
            x,
            76.0,
            1.0,
            look.value,
            &trf(Key::TrophyArchiveStatLength, &[&len]),
        );
        c.text(
            gpu,
            x,
            92.0,
            1.0,
            look.value,
            &cut(&trf(Key::TrophyArchiveStatWeapon, &[&weapon]), 27),
        );
        c.text(
            gpu,
            x,
            108.0,
            1.0,
            look.value,
            &trf(Key::TrophyArchiveStatRange, &[&range]),
        );

        c.text(
            gpu,
            10.0,
            142.0,
            1.0,
            look.label,
            &cut(&trf(Key::TrophyArchiveStatArea, &[&area_name]), 44),
        );
        c.text(
            gpu,
            10.0,
            158.0,
            1.0,
            look.label,
            &trf(Key::TrophyArchiveStatDateTime, &[&date, &time]),
        );
        if is_room {
            if let Some(arch) = scr.selected_archive_trophy() {
                c.text(
                    gpu,
                    10.0,
                    188.0,
                    1.0,
                    AMBER,
                    &cut(
                        &trf(
                            Key::TrophyArchiveArchivedTrophy,
                            &[&scr.trophy_name(arch), &arch.score],
                        ),
                        46,
                    ),
                );
            }
        }
    }

    fn draw_archive_bottom(
        &self,
        scr: &ArchiveScreen,
        c: &mut Canvas,
        gpu: &mut Gpu,
        look: &Look,
        edge: Rgba,
        framed: bool,
    ) {
        c.rect([0.0, 18.0, 320.0, 1.0], edge);
        let head_left = scr.archive_label();
        let head_right = trf(
            Key::TrophyArchiveRoomCount,
            &[&scr.room_occupied(), &ROOM_SLOTS],
        );
        match &scr.mode {
            ArchiveMode::Browse => {
                let len = scr.collection.archive.len();
                for row in 0..LIST_ROWS {
                    let idx = scr.scroll + row;
                    if idx >= len {
                        break;
                    }
                    let r = row_rect(row);
                    let lit = idx == scr.selected;
                    draw_box(
                        c,
                        r,
                        if lit { look.on } else { look.panel },
                        if lit { look.title } else { edge },
                        framed,
                    );
                }
                let move_on = scr.can_move_to_room();
                let swap_on = scr.can_swap_with();
                let del_on = scr.can_delete();
                draw_box(
                    c,
                    ACT_MOVE,
                    if move_on { look.on } else { DISABLED_BG },
                    if move_on { look.title } else { DISABLED_FG },
                    framed,
                );
                draw_box(
                    c,
                    ACT_SWAP,
                    if swap_on { look.panel } else { DISABLED_BG },
                    if swap_on { look.title } else { DISABLED_FG },
                    framed,
                );
                draw_box(
                    c,
                    ACT_DELETE,
                    if del_on { WARN_RED } else { DISABLED_BG },
                    if del_on { look.title } else { DISABLED_FG },
                    framed,
                );
                draw_box(c, BACK, look.panel, edge, framed);
                if len > LIST_ROWS {
                    draw_box(c, PREV_BTN, look.panel, edge, framed);
                    draw_box(c, NEXT_BTN, look.panel, edge, framed);
                }
                c.flush(gpu);

                c.text(gpu, 6.0, 4.0, 1.0, look.title, &head_left);
                c.text(
                    gpu,
                    314.0 - head_right.chars().count() as f32 * 8.0,
                    4.0,
                    1.0,
                    if scr.room_is_full() {
                        AMBER
                    } else {
                        look.label
                    },
                    &head_right,
                );
                if len == 0 {
                    c.text_c(
                        gpu,
                        160.0,
                        92.0,
                        1.0,
                        look.label,
                        tr(Key::TrophyArchiveNoneArchived),
                    );
                }
                for row in 0..LIST_ROWS {
                    let idx = scr.scroll + row;
                    let Some(t) = scr.collection.archive.trophies.get(idx) else {
                        break;
                    };
                    let r = row_rect(row);
                    let score = format!("{}", t.score);
                    let max_name = 36usize.saturating_sub(score.len());
                    let name = cut(&scr.trophy_name(t), max_name);
                    let col = if idx == scr.selected {
                        look.title
                    } else {
                        look.value
                    };
                    c.text(gpu, r[0] + 4.0, r[1] + 4.0, 1.0, col, &name);
                    c.text(
                        gpu,
                        r[0] + r[2] - 4.0 - score.len() as f32 * 8.0,
                        r[1] + 4.0,
                        1.0,
                        col,
                        &score,
                    );
                }

                c.text_c(
                    gpu,
                    ACT_MOVE[0] + ACT_MOVE[2] / 2.0,
                    ACT_Y + 8.0,
                    1.0,
                    if move_on { look.value } else { DISABLED_FG },
                    tr(Key::TrophyArchiveMoveToTrophyRoom),
                );
                c.text_c(
                    gpu,
                    ACT_SWAP[0] + ACT_SWAP[2] / 2.0,
                    ACT_Y + 8.0,
                    1.0,
                    if swap_on { look.value } else { DISABLED_FG },
                    tr(Key::TrophyArchiveSwapWith),
                );
                c.text_c(
                    gpu,
                    ACT_DELETE[0] + ACT_DELETE[2] / 2.0,
                    ACT_Y + 8.0,
                    1.0,
                    if del_on { look.value } else { DISABLED_FG },
                    tr(Key::TrophyArchiveDelete),
                );
                c.text_c(
                    gpu,
                    BACK[0] + BACK[2] / 2.0,
                    BAR_Y + 8.0,
                    1.0,
                    look.value,
                    tr(Key::CommonBack2),
                );
                if len > LIST_ROWS {
                    c.text_c(
                        gpu,
                        PREV_BTN[0] + PREV_BTN[2] / 2.0,
                        BAR_Y + 8.0,
                        1.0,
                        look.value,
                        "<",
                    );
                    c.text_c(
                        gpu,
                        NEXT_BTN[0] + NEXT_BTN[2] / 2.0,
                        BAR_Y + 8.0,
                        1.0,
                        look.value,
                        ">",
                    );
                }
                if let Some(msg) = scr.notice.as_deref() {
                    c.text_c(gpu, 150.0, BAR_Y + 8.0, 1.0, AMBER, &cut(msg, 17));
                }
            }
            ArchiveMode::SwapPick {
                room_slots,
                focus,
                scroll,
            } => {
                for row in 0..6 {
                    let idx = scroll + row;
                    if idx >= room_slots.len() {
                        break;
                    }
                    let lit = idx == *focus;
                    let r = [8.0, 28.0 + row as f32 * 19.0, 304.0, 17.0];
                    draw_box(
                        c,
                        r,
                        if lit { look.on } else { look.panel },
                        if lit { look.title } else { edge },
                        framed,
                    );
                }
                draw_box(c, MODAL_YES, look.on, look.title, framed);
                draw_box(c, MODAL_NO, look.panel, edge, framed);
                c.flush(gpu);

                c.text_c(
                    gpu,
                    160.0,
                    4.0,
                    1.0,
                    look.title,
                    tr(Key::TrophyArchivePickSwapCaps),
                );
                for row in 0..6 {
                    let idx = scroll + row;
                    let Some(&slot) = room_slots.get(idx) else {
                        break;
                    };
                    let Some(t) = scr
                        .collection
                        .active_room()
                        .and_then(|r| r.trophies.get(slot))
                        .and_then(|s| s.as_ref())
                    else {
                        continue;
                    };
                    let r = [8.0, 28.0 + row as f32 * 19.0, 304.0, 17.0];
                    let left = format!("#{:02} {}", slot + 1, cut(&scr.trophy_name(t), 20));
                    let right = format!("{}", t.score);
                    c.text(gpu, r[0] + 4.0, r[1] + 4.0, 1.0, look.value, &left);
                    c.text(
                        gpu,
                        r[0] + r[2] - 4.0 - right.len() as f32 * 8.0,
                        r[1] + 4.0,
                        1.0,
                        look.value,
                        &right,
                    );
                }
                c.text_c(
                    gpu,
                    MODAL_YES[0] + MODAL_YES[2] / 2.0,
                    MODAL_YES[1] + 10.0,
                    1.0,
                    look.value,
                    tr(Key::TrophyArchiveASwap),
                );
                c.text_c(
                    gpu,
                    MODAL_NO[0] + MODAL_NO[2] / 2.0,
                    MODAL_NO[1] + 10.0,
                    1.0,
                    look.value,
                    tr(Key::TrophyArchiveBCancel),
                );
            }
            ArchiveMode::ConfirmDelete => {
                let panel = [20.0, 56.0, 280.0, 134.0];
                draw_box(c, panel, look.panel, edge, framed);
                draw_box(c, MODAL_YES, WARN_RED, look.title, framed);
                draw_box(c, MODAL_NO, look.panel, edge, framed);
                c.flush(gpu);

                c.text_c(
                    gpu,
                    160.0,
                    74.0,
                    1.0,
                    look.title,
                    tr(Key::TrophyArchiveDeleteTrophyAsk),
                );
                if let Some(t) = scr.selected_archive_trophy() {
                    let line = cut(
                        &trf(
                            Key::TrophyArchiveNamePoints,
                            &[&scr.trophy_name(t), &t.score],
                        ),
                        32,
                    );
                    c.text_c(gpu, 160.0, 102.0, 1.0, look.value, &line);
                }
                c.text_c(
                    gpu,
                    160.0,
                    122.0,
                    1.0,
                    look.label,
                    tr(Key::NoticesThisCannotBeUndone),
                );
                c.text_c(
                    gpu,
                    MODAL_YES[0] + MODAL_YES[2] / 2.0,
                    MODAL_YES[1] + 10.0,
                    1.0,
                    look.value,
                    tr(Key::NoticesADelete),
                );
                c.text_c(
                    gpu,
                    MODAL_NO[0] + MODAL_NO[2] / 2.0,
                    MODAL_NO[1] + 10.0,
                    1.0,
                    look.value,
                    tr(Key::TrophyArchiveBCancel),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use c2_core::trophy_collection::TrophyPlatform;

    fn trophy(ctype: i32, score: i32, locked: bool) -> Trophy {
        let mut t = Trophy {
            ctype,
            score,
            ..Trophy::default()
        };
        t.set_locked(locked);
        t
    }

    fn full_room_screen(archive_count: usize) -> ArchiveScreen {
        let mut col = TrophyCollection::new(TrophyPlatform::N3ds);
        for slot in 0..ROOM_SLOTS {
            col.rooms[0].trophies[slot] = Some(trophy(1, 100 + slot as i32, false));
        }
        for i in 0..archive_count {
            let _ = col.archive.push(trophy(2, 500 + i as i32, false));
        }
        ArchiveScreen::new(col, Vec::new())
    }

    #[test]
    fn n3ds_gates_multi_room_creation_and_uses_50_cap_label() {
        let mut scr = full_room_screen(12);
        assert_eq!(scr.collection.platform, TrophyPlatform::N3ds);
        assert_eq!(scr.archive_label(), "Archive (12 / 50)");
        assert_eq!(
            scr.collection.create_room(Some("Second".into())),
            Err(TrophyError::UnsupportedOnPlatform)
        );
    }

    #[test]
    fn full_room_disables_move_but_keeps_swap_enabled_at_full_cap() {
        let mut scr = full_room_screen(ARCHIVE_CAP_N3DS);
        assert!(scr.room_is_full());
        assert!(scr.collection.archive.is_full());
        assert!(!scr.can_move_to_room());
        assert!(scr.can_swap_with());
        assert!(scr.can_delete());

        let old_room_score = scr.collection.rooms[0].trophies[0].map(|t| t.score);
        let old_arch_score = scr.collection.archive.trophies[0].score;
        assert!(scr.move_selected_to_room().is_err());
        assert!(scr.swap_selected_with_slot(0).is_ok());
        assert_eq!(
            scr.collection.rooms[0].trophies[0].map(|t| t.score),
            Some(old_arch_score)
        );
        assert_eq!(
            Some(scr.collection.archive.trophies[0].score),
            old_room_score
        );
        assert_eq!(scr.collection.archive.len(), ARCHIVE_CAP_N3DS);
    }

    #[test]
    fn empty_states_and_locked_delete_protection() {
        let col = TrophyCollection::new(TrophyPlatform::N3ds);
        let mut scr = ArchiveScreen::new(col, Vec::new());
        assert!(!scr.can_move_to_room());
        assert!(!scr.can_swap_with());
        assert!(!scr.can_delete());

        let _ = scr.collection.archive.push(trophy(3, 999, true));
        assert!(scr.can_move_to_room());
        assert!(!scr.can_swap_with());
        assert!(scr.can_delete());
        assert_eq!(scr.delete_selected(), Err("Trophy is locked".into()));
    }
}
