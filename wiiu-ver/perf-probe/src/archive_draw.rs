//! The Trophy Room choice and the Archive (`archive`) on the TV and GamePad.

use alloc::{format, string::String};

use c2_core::text::{tr, trf, Key};
use c2_core::trophy_collection::manage::{Ask, Manager, Page as List, Spot, Tab};
use c2_core::trophy_collection::{Trophy, ARCHIVE_CAP_WIIU, ROOM_SLOTS};

use super::archive::{
    answer_rect, row_rect, strip_rect, tab_rect, yes_no, ArchiveView, BTN_BACK, BTN_DELETE,
    BTN_MOVE, BTN_SWAP, LIST,
};
use super::{Id, Menu, Surface};
use crate::ui::{measure, rect, wrap, Canvas, Rect, Rgba, WIDTH};

/// The line under the list.
const NOTICE: Rect = rect(40.0, 594.0, WIDTH - 80.0, 32.0);

/// TV viewer panels (logical 1280x720).
const TV_PIC: Rect = rect(48.0, 108.0, 480.0, 320.0);
const TV_STATS: Rect = rect(560.0, 108.0, 672.0, 540.0);

const DISABLED_BG: Rgba = [42, 42, 46, 255];
const DISABLED_FG: Rgba = [120, 120, 128, 255];
const WARN_RED: Rgba = [150, 52, 44, 255];
const AMBER: Rgba = [240, 190, 80, 255];

impl Menu {
    pub(super) fn draw_trophy_choice(&self, c: &mut Canvas) {
        let t = self.theme();
        self.header(c, tr(Key::TrophyArchiveTitle));
        let mut line = |y: f32, size: f32, color: Rgba, text: &str| {
            c.text_centered(&self.font, rect(0.0, y, WIDTH, 32.0), size, color, text);
        };
        let stands = trf(
            Key::TrophyArchiveStandsUsed,
            &[&self.trophies(), &ROOM_SLOTS],
        );
        line(120.0, 28.0, t.white, &stands);
        if self.trophies() >= ROOM_SLOTS {
            line(162.0, 22.0, AMBER, tr(Key::TrophyArchiveRoomFullHintLong));
        }
        let waiting = self.waiting_trophies();
        if waiting > 0 {
            let waiting = trf(Key::TrophyArchiveWaitingCount, &[&waiting]);
            line(200.0, 22.0, AMBER, &waiting);
        }
        if let Some(why) = &self.collected.closed {
            let why = trf(Key::TrophyArchiveArchiveClosed, &[why]);
            for (i, part) in wrap(&self.font, 22.0, WIDTH - 160.0, &why)
                .iter()
                .take(2)
                .enumerate()
            {
                line(470.0 + 30.0 * i as f32, 22.0, AMBER, part);
            }
            line(540.0, 22.0, t.white, tr(Key::TrophyArchiveClosedRules));
        }
        let rooms = self.collection.as_ref().map_or(0, |c| c.rooms.len());
        if rooms > 1 {
            let more = trf(Key::TrophyArchiveOtherRooms, &[&(rooms - 1)]);
            line(470.0, 22.0, t.text, &more);
        }
        let label = match &self.collection {
            Some(col) => trf(
                Key::TrophyArchiveLabel,
                &[&col.archive.len(), &ARCHIVE_CAP_WIIU],
            ),
            None => trf(Key::TrophyArchiveLabel, &[&"?", &ARCHIVE_CAP_WIIU]),
        };
        for (id, r) in self.items() {
            let label = match id {
                Id::EnterTrophyRoom => tr(Key::TrophyArchiveEnterRoom),
                Id::OpenArchive => label.as_str(),
                Id::Back => tr(Key::CommonBack2),
                _ => continue,
            };
            self.button(c, r, label, self.focus == id, self.enabled(id));
        }
    }

    pub(super) fn draw_archive(&self, c: &mut Canvas, surface: Surface) {
        let Some(view) = self.archive.as_deref() else {
            return;
        };
        match surface {
            Surface::GamePad => self.draw_archive_gamepad(c, view),
            Surface::Tv => self.draw_archive_tv(c, view),
        }
    }

    fn draw_action_btn(
        &self,
        c: &mut Canvas,
        r: Rect,
        label: &str,
        enabled: bool,
        fill_override: Option<Rgba>,
    ) {
        let t = self.theme();
        let bg = if !enabled {
            DISABLED_BG
        } else {
            fill_override.unwrap_or(t.panel)
        };
        let edge = if enabled { t.white } else { DISABLED_FG };
        let fg = if enabled { t.white } else { DISABLED_FG };
        c.fill(r, bg);
        c.frame(r, if enabled { 2.5 } else { 1.5 }, edge);
        c.text_centered(&self.font, r, 22.0, fg, label);
    }

    fn draw_notice(&self, c: &mut Canvas, m: &Manager, hint: Option<&str>) {
        if let Some(msg) = m.notice.as_deref().or(hint) {
            // A system's reason can be long: smaller, then cut.
            let mut size = 22.0;
            while size > 14.0 && measure(&self.font, size, msg) > NOTICE.w {
                size -= 2.0;
            }
            c.text_centered(&self.font, NOTICE, size, AMBER, msg);
        }
    }

    fn draw_archive_gamepad(&self, c: &mut Canvas, view: &ArchiveView) {
        match view.manager.page {
            List::Waiting { focus } => self.draw_waiting(c, view, focus),
            List::Ask { ask, yes } => self.draw_ask(c, view, ask, yes),
            _ => self.draw_list(c, view),
        }
    }

    /// The choice for a waiting trophy.
    fn draw_waiting(&self, c: &mut Canvas, view: &ArchiveView, focus: usize) {
        let t = self.theme();
        let m = &view.manager;
        self.header(c, tr(Key::TrophyArchiveWaitingTitle));
        let count = trf(Key::TrophyArchiveWaitingCount, &[&m.waiting()]);
        let w = measure(&self.font, 26.0, &count);
        c.text(&self.font, WIDTH - 40.0 - w, 26.0, 26.0, AMBER, &count);
        if let Some(trophy) = m.highlighted() {
            let line = trf(
                Key::TrophyArchiveNamePointsWide,
                &[&view.trophy_name(trophy), &trophy.score],
            );
            let r = rect(0.0, 100.0, WIDTH, 40.0);
            c.text_centered(&self.font, r, 28.0, t.white, &line);
        }
        for (i, choice) in m.choices().into_iter().enumerate() {
            self.button(c, answer_rect(i), choice.text(), i == focus, true);
        }
        self.draw_notice(c, m, None);
    }

    /// A question before a trophy is deleted.
    fn draw_ask(&self, c: &mut Canvas, view: &ArchiveView, ask: Ask, yes: bool) {
        let t = self.theme();
        let f = &self.font;
        let panel = rect(240.0, 180.0, 800.0, 440.0);
        c.fill(panel, t.panel);
        c.frame(panel, 3.0, t.gold);
        c.text_centered(
            f,
            rect(panel.x, 210.0, panel.w, 50.0),
            38.0,
            t.gold,
            tr(Key::TrophyArchiveDeleteTrophyAsk),
        );
        if let Some(trophy) = view.manager.highlighted() {
            let name = view.trophy_name(trophy);
            let line = trf(Key::TrophyArchiveNamePointsWide, &[&name, &trophy.score]);
            let warning = match ask {
                Ask::Delete(_) => String::new(),
                Ask::Replace(_) => trf(Key::TrophyArchiveWaitingReplaceAsk, &[&name]),
                Ask::Discard => trf(Key::TrophyArchiveWaitingDiscardAsk, &[&name]),
            };
            c.text_centered(f, rect(panel.x, 280.0, panel.w, 40.0), 28.0, t.white, &line);
            let lines = wrap(f, 24.0, panel.w - 60.0, &warning);
            for (i, part) in lines.iter().take(2).enumerate() {
                let r = rect(panel.x, 332.0 + 34.0 * i as f32, panel.w, 32.0);
                c.text_centered(f, r, 24.0, AMBER, part);
            }
        }
        c.text_centered(
            f,
            rect(panel.x, 420.0, panel.w, 32.0),
            22.0,
            t.text,
            tr(Key::NoticesThisCannotBeUndone),
        );
        let (yes_btn, no_btn) = yes_no(view.manager.page);
        let red = if yes { WARN_RED } else { t.panel };
        let safe = if yes { t.panel } else { t.focus };
        self.draw_action_btn(c, yes_btn, tr(Key::TrophyArchiveDelete), true, Some(red));
        self.draw_action_btn(c, no_btn, tr(Key::CommonCancel2), true, Some(safe));
    }

    /// One of the two lists: to manage, or to pick from.
    fn draw_list(&self, c: &mut Canvas, view: &ArchiveView) {
        let t = self.theme();
        let f = &self.font;
        let m = &view.manager;
        if let List::Swap { from } = m.page {
            let pick = match from {
                Spot::Archive(_) => Key::TrophyArchivePickSwap,
                Spot::Stand(_) => Key::TrophyArchivePickSwapArchive,
            };
            c.text(f, 40.0, 40.0, 26.0, AMBER, tr(pick));
        } else {
            for tab in Tab::ALL {
                let fill = if tab == m.tab { t.focus } else { t.panel };
                self.draw_action_btn(c, tab_rect(tab), &m.tab_text(tab), true, Some(fill));
            }
        }
        let shown = m.shown();
        if shown.is_empty() {
            let none = match m.list() {
                Some(Tab::Room) => Key::TrophyArchiveRoomEmpty,
                _ => Key::TrophyArchiveNoTrophies,
            };
            c.text_centered(f, LIST, 28.0, t.dim, tr(none));
        }
        for (row, &(spot, lit)) in shown.iter().enumerate() {
            let Some(trophy) = m.trophy(spot) else {
                continue;
            };
            let r = row_rect(row);
            c.fill(r, if lit { t.focus } else { t.panel });
            let edge = if lit { t.white } else { t.edge };
            c.frame(r, if lit { 3.0 } else { 1.5 }, edge);
            let mut name = view.trophy_name(trophy);
            if let Spot::Stand(stand) = spot {
                let stand = format!("{:02}", stand + 1);
                name = trf(Key::TrophyArchiveStandRow, &[&stand, &name]);
            }
            if trophy.locked() {
                name = trf(Key::TrophyArchiveNameLockedTag, &[&name]);
            }
            let score = trf(Key::TrophyArchivePoints, &[&trophy.score]);
            let y = r.y + (r.h - 24.0) * 0.5;
            c.text(f, r.x + 18.0, y, 24.0, t.white, &name);
            let w = measure(f, 24.0, &score);
            c.text(f, r.x + r.w - 18.0 - w, y, 24.0, t.gold, &score);
        }
        if m.scrolls() {
            for (lower, arrow) in [(false, "^"), (true, "v")] {
                let r = strip_rect(lower);
                c.fill(r, t.well);
                c.frame(r, 1.5, t.edge);
                c.text_centered(f, r, 22.0, t.text, arrow);
            }
        }
        let hint = (m.page == List::Replace).then(|| tr(Key::TrophyArchiveWaitingReplace));
        self.draw_notice(c, m, hint);

        if m.page != List::Browse {
            let (yes, no) = yes_no(m.page);
            let pick = match m.page {
                List::Replace => Key::TrophyArchivePick,
                _ => Key::TrophyArchiveSwap,
            };
            self.draw_action_btn(c, yes, tr(pick), !shown.is_empty(), Some(t.focus));
            self.draw_action_btn(c, no, tr(Key::CommonCancel2), true, None);
            return;
        }
        let to = match m.tab {
            Tab::Archive => Key::TrophyArchiveMoveToTrophyRoom,
            Tab::Room => Key::TrophyArchiveMoveToArchive,
        };
        let swap = tr(Key::TrophyArchiveSwapWith);
        let delete = tr(Key::TrophyArchiveDelete);
        self.button(c, BTN_BACK, tr(Key::CommonBack2), false, true);
        self.draw_action_btn(c, BTN_MOVE, tr(to), m.can_move(), Some(t.focus));
        self.draw_action_btn(c, BTN_SWAP, swap, m.can_swap(), None);
        self.draw_action_btn(c, BTN_DELETE, delete, m.can_delete(), Some(WARN_RED));
    }

    fn draw_archive_tv(&self, c: &mut Canvas, view: &ArchiveView) {
        let t = self.theme();
        let f = &self.font;
        let m = &view.manager;
        let header = match m.page {
            List::Waiting { .. } | List::Replace => Key::TrophyArchiveWaitingTitle,
            List::Swap {
                from: Spot::Archive(_),
            } => Key::TrophyArchiveSwapHeader,
            List::Swap { .. } => Key::TrophyArchiveSwapHeaderArchive,
            _ => Key::TrophyArchiveHeader,
        };
        c.text(f, 48.0, 34.0, 34.0, t.gold, tr(header));
        let count = m.tab_text(m.list().unwrap_or(m.tab));
        let w = measure(f, 28.0, &count);
        c.text(f, WIDTH - 48.0 - w, 38.0, 28.0, t.text, &count);
        c.fill(rect(48.0, 84.0, WIDTH - 96.0, 2.0), t.edge);
        match m.highlighted() {
            Some(trophy) => self.draw_trophy_details(c, view, trophy),
            None => {
                let none = match m.list() {
                    Some(Tab::Room) => Key::TrophyArchiveRoomEmpty,
                    _ => Key::TrophyArchiveEmpty,
                };
                let r = rect(0.0, 120.0, WIDTH, 500.0);
                c.text_centered(f, r, 32.0, t.dim, tr(none));
            }
        }
        if let Some(other) = m.compared() {
            let line = trf(
                Key::TrophyArchiveComparedWith,
                &[&view.trophy_name(other), &other.score],
            );
            c.paragraph(f, 48.0, 466.0, 480.0, 640.0, 24.0, AMBER, &line);
        }
    }

    fn draw_trophy_details(&self, c: &mut Canvas, view: &ArchiveView, trophy: &Trophy) {
        let t = self.theme();
        let f = &self.font;
        // Left: framed menu picture.
        c.fill(TV_PIC, t.well);
        c.frame(TV_PIC, 2.0, t.edge);
        let meta = view.species_of(trophy.ctype);
        if let Some(slot) = meta.and_then(|m| m.pic_slot) {
            if let Some(img) = self.pic(slot) {
                c.image_fit(
                    &mut self.tiles.borrow_mut(),
                    slot as u32,
                    img,
                    rect(
                        TV_PIC.x + 12.0,
                        TV_PIC.y + 12.0,
                        TV_PIC.w - 24.0,
                        TV_PIC.h - 24.0,
                    ),
                    1.0,
                );
            }
        } else {
            let name = view.trophy_name(trophy);
            c.text_centered(f, TV_PIC, 28.0, t.dim, &name);
        }

        // Right: full stats panel.
        c.fill(TV_STATS, t.panel);
        c.frame(TV_STATS, 2.0, t.edge);
        let mut name = view.trophy_name(trophy);
        if trophy.locked() {
            name = trf(Key::TrophyArchiveNameLockedWide, &[&name]);
        }
        let mass = meta.map_or(0.0, |m| m.mass);
        let length = meta.map_or(0.0, |m| m.length);
        let sc = trophy.scale;
        let us = self.choice.units_us != 0;
        let (weight, len, range) = if us {
            (
                trf(
                    Key::TrophyArchiveUnitTonsUs,
                    &[&format_args!("{:.2}", mass * sc * sc / 0.907)],
                ),
                trf(
                    Key::TrophyArchiveUnitFeet,
                    &[&format_args!("{:.2}", length * sc / 0.3)],
                ),
                trf(
                    Key::TrophyArchiveUnitFeet,
                    &[&format_args!("{:.1}", trophy.range / 0.3)],
                ),
            )
        } else {
            (
                trf(
                    Key::TrophyArchiveUnitTonnes,
                    &[&format_args!("{:.2}", mass * sc * sc)],
                ),
                trf(
                    Key::TrophyArchiveUnitMetres,
                    &[&format_args!("{:.2}", length * sc)],
                ),
                trf(
                    Key::TrophyArchiveUnitMetres,
                    &[&format_args!("{:.1}", trophy.range)],
                ),
            )
        };
        let weapon = usize::try_from(trophy.weapon)
            .ok()
            .map_or(tr(Key::TrophyArchiveUnknownWeapon), |w| self.weapon_name(w));
        let area = self.area_numbered(trophy.area());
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

        let rows = [
            (
                tr(Key::TrophyArchiveLabelScore),
                trf(Key::TrophyArchivePoints, &[&trophy.score]),
            ),
            (tr(Key::TrophyArchiveLabelWeight), weight),
            (tr(Key::TrophyArchiveLabelLength), len),
            (tr(Key::TrophyArchiveLabelWeapon), String::from(weapon)),
            (tr(Key::TrophyArchiveLabelRange), range),
            (tr(Key::TrophyArchiveLabelArea), String::from(area)),
            (tr(Key::TrophyArchiveLabelDate), date),
            (tr(Key::TrophyArchiveLabelTime), time),
        ];

        c.text(f, TV_STATS.x + 28.0, TV_STATS.y + 24.0, 34.0, t.gold, &name);
        for (i, (label, val)) in rows.iter().enumerate() {
            let y = TV_STATS.y + 92.0 + i as f32 * 52.0;
            c.text(f, TV_STATS.x + 28.0, y, 24.0, t.text, label);
            c.text(f, TV_STATS.x + 220.0, y, 24.0, t.white, val);
            c.fill(
                rect(TV_STATS.x + 28.0, y + 36.0, TV_STATS.w - 56.0, 1.0),
                t.edge,
            );
        }
    }
}
