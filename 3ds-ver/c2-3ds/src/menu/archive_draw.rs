//! The Trophy Room choice and the Archive (`archive`) on the 3DS's screens.

use c2_core::text::{tr, trf, Key};
use c2_core::trophy_collection::manage::{fit, Ask, Manager, Page, Spot, Tab, SHORT_LINE};
use c2_core::trophy_collection::{Trophy, ARCHIVE_CAP_N3DS, ROOM_SLOTS};

use super::archive::{
    answer_rect, row_rect, tab_rect, ArchiveScreen, ACT_DELETE, ACT_MOVE, ACT_SWAP, CHOICE_ARCHIVE,
    CHOICE_ENTER, LIST_ROWS, NEXT_BTN, NO, NOTICE_Y, PREV_BTN, YES,
};
use super::settings_ui::wrap;
use super::{terminal_look, Look, Menu, Step, BACK, CLASSIC_LOOK};
use crate::draw2d::{Canvas, Rgba};
use crate::gpu::{Gpu, TOP_W};

/// Top screen trophy picture frame (400x240).
const PIC_RECT: [f32; 4] = [10.0, 24.0, 152.0, 104.0];
/// The question's panel.
const PANEL: [f32; 4] = [20.0, 40.0, 280.0, 124.0];

const DISABLED_BG: Rgba = [42, 42, 42, 255];
const DISABLED_FG: Rgba = [110, 110, 110, 255];
const WARN_RED: Rgba = [160, 56, 44, 255];
const AMBER: Rgba = [240, 190, 80, 255];

/// Characters of a line on the top screen.
const TOP_CHARS: usize = 48;

fn cut(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

fn draw_box(c: &mut Canvas, r: [f32; 4], fill: Rgba, edge: Rgba, framed: bool) {
    if framed {
        crate::dhc_look::frame(c, r, fill, edge);
    } else {
        c.rect([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], edge);
        c.rect(r, fill);
    }
}

/// The look the screens are drawn in.
struct Style {
    look: Look,
    edge: Rgba,
    framed: bool,
}

/// A button: its place, words, colour, and whether it does something now.
struct Btn<'a>([f32; 4], &'a str, Rgba, bool);

impl Style {
    fn boxed(&self, c: &mut Canvas, r: [f32; 4], fill: Rgba, lit: bool) {
        let edge = if lit { self.look.title } else { self.edge };
        draw_box(c, r, fill, edge, self.framed);
    }

    /// Buttons, their boxes first: the texts go over what is flushed.
    fn buttons(&self, c: &mut Canvas, gpu: &mut Gpu, buttons: &[Btn]) {
        for &Btn(r, _, fill, on) in buttons {
            let (fill, edge) = if on {
                (fill, self.edge)
            } else {
                (DISABLED_BG, DISABLED_FG)
            };
            draw_box(c, r, fill, edge, self.framed);
        }
        c.flush(gpu);
        for &Btn(r, text, _, on) in buttons {
            let col = if on { self.look.value } else { DISABLED_FG };
            let text = cut(text, (r[2] / 8.0) as usize);
            let y = r[1] + (r[3] - 8.0) / 2.0;
            c.text_c(gpu, r[0] + r[2] / 2.0, y, 1.0, col, &text);
        }
    }

    /// A line across the bottom screen.
    fn line(&self, c: &mut Canvas, gpu: &mut Gpu, y: f32, col: Rgba, text: &str) {
        c.text_c(gpu, 160.0, y, 1.0, col, &cut(text, SHORT_LINE));
    }
}

impl Menu {
    pub(super) fn draw_trophy_archive(&mut self, gpu: &mut Gpu) {
        let framed = self.settings.dhc_terminal;
        let style = Style {
            look: if framed {
                terminal_look()
            } else {
                CLASSIC_LOOK
            },
            edge: if framed {
                crate::dhc_look::LINE()
            } else {
                super::GOLD
            },
            framed,
        };
        let bg = style.look.bg;
        let mut c = std::mem::replace(&mut self.c, Canvas::new(None));
        let scr = self.archive_screen.as_deref();
        let manager = scr.and_then(|scr| scr.manager.as_ref().ok());
        gpu.begin_2d(None);
        c.rect([0.0, 0.0, TOP_W as f32, 240.0], bg);
        match (scr, manager) {
            (Some(scr), _) if self.step == Step::TrophyChoice => {
                self.draw_choice_top(scr, &mut c, gpu, &style);
            }
            (Some(scr), Some(m)) => self.draw_archive_top(scr, m, &mut c, gpu, &style),
            _ => {}
        }
        c.flush(gpu);

        gpu.begin_2d(Some([bg[0], bg[1], bg[2]]));
        c.rect([0.0, 0.0, 320.0, 240.0], bg);
        match (scr, manager) {
            (Some(scr), _) if self.step == Step::TrophyChoice => {
                draw_choice_bottom(scr, &mut c, gpu, &style);
            }
            (Some(scr), Some(m)) => draw_archive_bottom(scr, m, &mut c, gpu, &style),
            _ => {}
        }
        c.flush(gpu);
        self.c = c;
    }

    fn draw_choice_top(&self, scr: &ArchiveScreen, c: &mut Canvas, gpu: &mut Gpu, s: &Style) {
        let look = &s.look;
        c.rect([0.0, 18.0, TOP_W as f32, 1.0], s.edge);
        c.flush(gpu);
        let mut line = |y: f32, col: Rgba, text: &str| {
            c.text_c(gpu, 200.0, y, 1.0, col, &cut(text, TOP_CHARS));
        };
        line(5.0, look.title, tr(Key::TrophyArchiveTitleCaps));
        let used = self.save.bodies.iter().filter(|b| b.ctype != 0).count();
        line(
            74.0,
            look.value,
            &trf(Key::TrophyArchiveStandsUsed, &[&used, &ROOM_SLOTS]),
        );
        match &scr.manager {
            Ok(m) => {
                let stored = [&m.len(Tab::Archive) as _, &m.cap(Tab::Archive) as _];
                line(96.0, look.value, &trf(Key::TrophyArchiveStored, &stored));
                if m.waiting() > 0 {
                    let n = m.waiting();
                    line(112.0, AMBER, &trf(Key::TrophyArchiveWaitingCount, &[&n]));
                }
                if m.is_full(Tab::Room) {
                    line(130.0, AMBER, tr(Key::TrophyArchiveRoomFullHint));
                }
                if m.other_rooms() > 0 {
                    let n = m.other_rooms();
                    line(166.0, look.label, &trf(Key::TrophyArchiveOtherRooms, &[&n]));
                }
            }
            Err(why) => {
                let why = trf(Key::TrophyArchiveArchiveClosed, &[why]);
                for (i, part) in wrap(&why, TOP_CHARS).iter().take(3).enumerate() {
                    line(100.0 + 14.0 * i as f32, AMBER, part);
                }
                line(150.0, look.value, tr(Key::TrophyArchiveClosedRules));
            }
        }
        line(
            188.0,
            look.label,
            &trf(Key::TrophyArchiveSingleRoomNote, &[&ARCHIVE_CAP_N3DS]),
        );
    }

    fn draw_archive_top(
        &self,
        scr: &ArchiveScreen,
        m: &Manager,
        c: &mut Canvas,
        gpu: &mut Gpu,
        s: &Style,
    ) {
        let look = &s.look;
        c.rect([0.0, 17.0, TOP_W as f32, 1.0], s.edge);
        c.flush(gpu);
        let header = tr(match m.page {
            Page::Swap {
                from: Spot::Archive(_),
            } => Key::TrophyArchiveSwapHeaderCaps,
            Page::Swap { .. } => Key::TrophyArchiveSwapHeaderArchiveCaps,
            _ => Key::TrophyArchiveDetailsHeaderCaps,
        });
        c.text(gpu, 8.0, 4.0, 1.0, look.title, header);
        if m.waiting() > 0 {
            let n = trf(Key::TrophyArchiveWaitingCount, &[&m.waiting()]);
            let x = TOP_W as f32 - 8.0 - n.chars().count() as f32 * 8.0;
            c.text(gpu, x, 4.0, 1.0, AMBER, &n);
        }
        if let Some(why) = &m.reason {
            for (i, part) in wrap(why, TOP_CHARS).iter().take(2).enumerate() {
                c.text(gpu, 10.0, 206.0 + 12.0 * i as f32, 1.0, AMBER, part);
            }
        }
        match m.highlighted() {
            Some(trophy) => self.draw_trophy_details(scr, trophy, c, gpu, s),
            None => c.text_c(
                gpu,
                200.0,
                112.0,
                1.0,
                look.label,
                tr(match m.list() {
                    Some(Tab::Room) => Key::TrophyArchiveRoomEmpty,
                    _ => Key::TrophyArchiveEmpty,
                }),
            ),
        }
        if let Some(other) = m.compared() {
            let line = trf(
                Key::TrophyArchiveComparedWith,
                &[&scr.trophy_name(other), &other.score],
            );
            c.text(gpu, 10.0, 188.0, 1.0, AMBER, &cut(&line, TOP_CHARS - 1));
        }
    }

    fn draw_trophy_details(
        &self,
        scr: &ArchiveScreen,
        trophy: &Trophy,
        c: &mut Canvas,
        gpu: &mut Gpu,
        s: &Style,
    ) {
        let look = &s.look;
        s.boxed(c, PIC_RECT, look.panel, false);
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
            c.text_c(
                gpu,
                PIC_RECT[0] + PIC_RECT[2] / 2.0,
                PIC_RECT[1] + PIC_RECT[3] / 2.0 - 4.0,
                1.0,
                look.label,
                &cut(&scr.trophy_name(trophy), 16),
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
    }
}

fn draw_choice_bottom(scr: &ArchiveScreen, c: &mut Canvas, gpu: &mut Gpu, s: &Style) {
    let look = &s.look;
    let fill = |i| {
        if scr.choice_focus == i {
            look.on
        } else {
            look.panel
        }
    };
    let archive = scr.manager.as_ref().map_or_else(
        |_| trf(Key::TrophyArchiveLabel, &[&"?", &ARCHIVE_CAP_N3DS]),
        |m| {
            let counts = [&m.len(Tab::Archive) as _, &m.cap(Tab::Archive) as _];
            trf(Key::TrophyArchiveLabel, &counts)
        },
    );
    s.buttons(
        c,
        gpu,
        &[
            Btn(CHOICE_ENTER, tr(Key::TrophyArchiveEnterRoom), fill(0), true),
            Btn(CHOICE_ARCHIVE, &archive, fill(1), scr.manager.is_ok()),
            Btn(BACK, tr(Key::CommonBack2), look.panel, true),
        ],
    );
    s.line(c, gpu, 18.0, look.title, tr(Key::TrophyArchiveSelectOption));
}

fn draw_archive_bottom(scr: &ArchiveScreen, m: &Manager, c: &mut Canvas, gpu: &mut Gpu, s: &Style) {
    match m.page {
        Page::Waiting { focus } => draw_waiting(m, focus, c, gpu, s),
        Page::Ask { ask, .. } => draw_ask(scr, m, ask, c, gpu, s),
        _ => draw_list(scr, m, c, gpu, s),
    }
}

/// The choice for a waiting trophy.
fn draw_waiting(m: &Manager, focus: usize, c: &mut Canvas, gpu: &mut Gpu, s: &Style) {
    let look = &s.look;
    let choices = m.choices();
    let buttons: Vec<Btn> = choices
        .iter()
        .enumerate()
        .map(|(i, choice)| {
            let fill = if i == focus { look.on } else { look.panel };
            Btn(answer_rect(i), choice.text(), fill, true)
        })
        .collect();
    s.buttons(c, gpu, &buttons);
    s.line(c, gpu, 6.0, look.title, tr(Key::TrophyArchiveWaitingTitle));
    let count = trf(Key::TrophyArchiveWaitingCount, &[&m.waiting()]);
    s.line(c, gpu, 20.0, look.label, &count);
    if let Some(msg) = m.notice.as_deref() {
        s.line(c, gpu, 218.0, AMBER, msg);
    }
}

/// A question before a trophy is deleted.
fn draw_ask(scr: &ArchiveScreen, m: &Manager, ask: Ask, c: &mut Canvas, gpu: &mut Gpu, s: &Style) {
    let look = &s.look;
    s.boxed(c, PANEL, look.panel, false);
    s.buttons(
        c,
        gpu,
        &[
            Btn(YES, tr(Key::NoticesADelete), WARN_RED, true),
            Btn(NO, tr(Key::TrophyArchiveBCancel), look.panel, true),
        ],
    );
    s.line(
        c,
        gpu,
        54.0,
        look.title,
        tr(Key::TrophyArchiveDeleteTrophyAsk),
    );
    let Some(trophy) = m.highlighted() else {
        return;
    };
    let name = scr.trophy_name(trophy);
    // Two lines of the panel's 34 characters; a long name is cut.
    let (body, col) = match ask {
        Ask::Delete(_) => (
            trf(Key::TrophyArchiveNamePoints, &[&name, &trophy.score]),
            look.value,
        ),
        Ask::Replace(_) => (fit(Key::TrophyArchiveWaitingReplaceAsk, &name, 60), AMBER),
        Ask::Discard => (fit(Key::TrophyArchiveWaitingDiscardAsk, &name, 60), AMBER),
    };
    for (i, part) in wrap(&body, 34).iter().take(3).enumerate() {
        s.line(c, gpu, 80.0 + 14.0 * i as f32, col, &cut(part, 34));
    }
    let undone = tr(Key::NoticesThisCannotBeUndone);
    s.line(c, gpu, 136.0, look.label, undone);
}

/// One of the two lists: to manage, or to pick from.
fn draw_list(scr: &ArchiveScreen, m: &Manager, c: &mut Canvas, gpu: &mut Gpu, s: &Style) {
    let look = &s.look;
    c.rect([0.0, 21.0, 320.0, 1.0], s.edge);
    let shown = m.shown();
    for (row, &(_, lit)) in shown.iter().enumerate().take(LIST_ROWS) {
        let fill = if lit { look.on } else { look.panel };
        s.boxed(c, row_rect(row), fill, lit);
    }
    let picking = m.page != Page::Browse;
    let tabs = Tab::ALL.map(|tab| m.tab_text(tab));
    let mut buttons = Vec::new();
    if !matches!(m.page, Page::Swap { .. }) {
        for (tab, text) in Tab::ALL.into_iter().zip(&tabs) {
            let fill = if tab == m.tab { look.on } else { look.panel };
            buttons.push(Btn(tab_rect(tab), text, fill, true));
        }
    }
    if picking {
        let pick = if m.page == Page::Replace {
            Key::TrophyArchiveAPick
        } else {
            Key::TrophyArchiveASwap
        };
        buttons.push(Btn(YES, tr(pick), look.on, !shown.is_empty()));
        buttons.push(Btn(NO, tr(Key::TrophyArchiveBCancel), look.panel, true));
    } else {
        let to = match m.tab {
            Tab::Archive => Key::TrophyArchiveMoveToTrophyRoom,
            Tab::Room => Key::TrophyArchiveMoveToArchive,
        };
        let swap = tr(Key::TrophyArchiveSwapWith);
        buttons.push(Btn(ACT_MOVE, tr(to), look.on, m.can_move()));
        buttons.push(Btn(ACT_SWAP, swap, look.panel, m.can_swap()));
        let delete = tr(Key::TrophyArchiveDelete);
        buttons.push(Btn(ACT_DELETE, delete, WARN_RED, m.can_delete()));
        buttons.push(Btn(BACK, tr(Key::CommonBack2), look.panel, true));
    }
    if m.scrolls() {
        buttons.push(Btn(PREV_BTN, "<", look.panel, true));
        buttons.push(Btn(NEXT_BTN, ">", look.panel, true));
    }
    s.buttons(c, gpu, &buttons);

    if let Page::Swap { from } = m.page {
        let pick = match from {
            Spot::Archive(_) => Key::TrophyArchivePickSwapCaps,
            Spot::Stand(_) => Key::TrophyArchivePickSwapArchiveCaps,
        };
        s.line(c, gpu, 7.0, look.title, tr(pick));
    }
    if shown.is_empty() {
        let none = match m.list() {
            Some(Tab::Room) => Key::TrophyArchiveRoomEmpty,
            _ => Key::TrophyArchiveNoneArchived,
        };
        s.line(c, gpu, 84.0, look.label, tr(none));
    }
    for (row, &(spot, lit)) in shown.iter().enumerate() {
        let Some(t) = m.trophy(spot) else {
            continue;
        };
        let r = row_rect(row);
        let col = if lit { look.title } else { look.value };
        let score = t.score.to_string();
        let mut name = scr.trophy_name(t);
        if let Spot::Stand(stand) = spot {
            name = format!("#{:02} {name}", stand + 1);
        }
        if t.locked() {
            name = trf(Key::TrophyArchiveNameLockedTag, &[&name]);
        }
        let name = cut(&name, 36usize.saturating_sub(score.len()));
        c.text(gpu, r[0] + 4.0, r[1] + 4.0, 1.0, col, &name);
        let x = r[0] + r[2] - 4.0 - score.len() as f32 * 8.0;
        c.text(gpu, x, r[1] + 4.0, 1.0, col, &score);
    }
    let hint = (m.page == Page::Replace).then(|| tr(Key::TrophyArchiveWaitingReplace));
    if let Some(msg) = m.notice.as_deref().or(hint) {
        s.line(c, gpu, NOTICE_Y, AMBER, msg);
    }
}
