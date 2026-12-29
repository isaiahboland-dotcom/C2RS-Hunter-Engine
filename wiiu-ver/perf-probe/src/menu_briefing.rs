//! A mission's briefing, between the Missions page and its hunt: the guns
//! with their pictures, ammunition and tranquilizers on the left, one of the
//! mission's dinosaurs in the middle, the map with the start and exit points
//! over the rules on the right, "Go back" and "Start mission" at the foot.
//! The TV and the GamePad show the same; the GamePad's touch screen presses
//! the buttons. What it says is `c2_core::dhc::briefing`, where it is in the
//! terminal `c2_core::dhc::terminal`.

use super::super::{Menu, BACK};
use super::{clock, mission_choice, Board, Hit, Lock};
use crate::install::Pick;
use crate::ui::{measure, rect, wrap, Canvas, Font, Image, Rect, Rgba, WIDTH};
use alloc::{format, string::String, vec::Vec};
use c2_core::dhc::briefing::{Briefing, Extra, GunFacts, Show};
use c2_core::dhc::terminal::{MissionRow as Row, Screen};
use c2_core::text::{tr, trf, Key};
use c2_formats::overview;

const LEFT: Rect = rect(32.0, 92.0, 360.0, 528.0);
const MIDDLE: Rect = rect(404.0, 92.0, 472.0, 528.0);
const RIGHT: Rect = rect(888.0, 92.0, 360.0, 528.0);
const GUN_PICS: Rect = rect(42.0, 102.0, 340.0, 170.0);
const GUN_LIST_Y: f32 = 312.0;
const GUN_PITCH: f32 = 58.0;
/// Guns listed at once, and pictured at once.
const GUNS: usize = 5;
const GUN_PICTURES: usize = 6;
const PICTURE: Rect = rect(476.0, 140.0, 328.0, 340.0);
const PREV: Rect = rect(410.0, 250.0, 60.0, 110.0);
const NEXT: Rect = rect(810.0, 250.0, 60.0, 110.0);
const MAP: Rect = rect(950.0, 100.0, 236.0, 236.0);
const LEGEND_Y: f32 = 340.0;
const RULES_Y: f32 = 372.0;
const RULE_X: f32 = 900.0;
const RULE_INDENT: f32 = 16.0;
const RULE_W: f32 = 336.0 - RULE_INDENT;
const RULE_SIZE: f32 = 20.0;
const RULE_PITCH: f32 = 24.0;
const MORE: Rect = rect(888.0, 572.0, 360.0, 48.0);
/// Rule lines with and without the "More" button under them.
const LINES_PAGED: usize = 8;
const LINES: usize = 10;
const START: Rect = rect(948.0, 648.0, 300.0, 60.0);
/// The page's one red button, in both looks.
const START_FILL: Rgba = [158, 32, 34, 255];
const START_EDGE: Rgba = [255, 95, 95, 255];
/// The points on the map, as the hunt's own map has them.
const START_INK: Rgba = [255, 217, 64, 255];
const EXIT_INK: Rgba = [64, 166, 255, 255];
const CELLS: f32 = c2_formats::map::MAP_SIZE as f32;
/// The smallest exit circle.
const CIRCLE_MIN: f32 = 6.0;
/// The map pictures' names in the tile cache, clear of the menu's pictures.
const MAP_TILE: u32 = 0x4000_0000;
/// Frames the page is up before its map is read from the card, so starting
/// a mission at once does not wait for it.
const SETTLE: u32 = 20;

/// The areas' overview pictures read so far (`None`: could not be read), by
/// the area's place in the install's list.
#[derive(Default)]
pub struct Maps {
    read: Vec<(usize, Option<Image>)>,
    frames: u32,
}

/// Where the points of a cell lie on the map picture.
fn on_map(cell: [f32; 2]) -> (f32, f32) {
    let k = MAP.w / CELLS;
    (
        MAP.x + (cell[0] * k).clamp(0.0, MAP.w),
        MAP.y + (cell[1] * k).clamp(0.0, MAP.h),
    )
}

/// The rules as wrapped lines; whether each one starts a rule.
fn rule_lines(font: &Font, b: &Briefing) -> Vec<(bool, String)> {
    b.rules
        .iter()
        .flat_map(|r| {
            wrap(font, RULE_SIZE, RULE_W, r)
                .into_iter()
                .enumerate()
                .map(|(i, l)| (i == 0, l))
        })
        .collect()
}

/// The pages the longer of the rules and the gun list needs.
fn pages(lines: usize, guns: usize) -> usize {
    if lines <= LINES && guns <= GUNS {
        return 1;
    }
    lines.div_ceil(LINES_PAGED).max(guns.div_ceil(GUNS))
}

/// `s` cut to fit `w`, with an ellipsis.
fn fit(font: &Font, size: f32, w: f32, s: &str) -> String {
    if measure(font, size, s) <= w {
        return s.into();
    }
    let mut t = String::from(s);
    while !t.is_empty() && measure(font, size, &format!("{t}...")) > w {
        t.pop();
    }
    format!("{}...", t.trim_end())
}

/// What a touch hits, with `shows` dinosaurs and `pages` of text.
pub fn hit(x: f32, y: f32, shows: usize, pages: usize) -> Option<Hit> {
    [
        (BACK, Hit::Back, true),
        (START, Hit::Start, true),
        (PREV, Hit::Show(false), shows > 1),
        (NEXT, Hit::Show(true), shows > 1),
        (MORE, Hit::More, pages > 1),
    ]
    .into_iter()
    .find(|(r, _, live)| *live && r.contains(x, y))
    .map(|(_, h, _)| h)
}

impl Menu {
    /// The open briefing's texts.
    pub(super) fn mission_briefing(&self, b: &Board) -> Option<Briefing> {
        let facts = |k: usize| {
            self.install
                .as_ref()
                .map_or(GunFacts::default(), |n| n.rules.gun_facts(k))
        };
        b.term.briefing(self.choice.splits_ammo(), &facts)
    }

    fn briefing_pages(&self, b: &Briefing) -> usize {
        pages(rule_lines(&self.font, b).len(), b.guns.len())
    }

    /// The animals mission `index`'s hunt may bring that it does not list, by
    /// the names the menu has for them.
    fn briefing_extra(&self, index: usize) -> Vec<Extra> {
        let (Some(n), Some(b)) = (self.install.as_ref(), self.missions.as_deref()) else {
            return Vec::new();
        };
        let (Some(l), Some(plan)) = (
            b.term.mission_loadout(index),
            b.term.missions().and_then(|m| m.plan(index)),
        ) else {
            return Vec::new();
        };
        let choice = mission_choice(self.mission_start.prev.unwrap_or(self.choice), &l);
        crate::hunt_setup::strays(n, &choice, &plan)
            .into_iter()
            .map(|s| {
                let call = s.call.and_then(|b| usize::try_from(b).ok());
                let listed = n.animals.iter().find(|a| match a.pick {
                    Pick::Slot(k) => call == Some(10 + k),
                    Pick::Roamer(r) => r.char == s.char,
                });
                Extra {
                    name: listed.map_or(&s.name, |a| &a.name).clone(),
                    own: s.name,
                }
            })
            .collect()
    }

    /// The place of a dinosaur shown among the install's animals. One the
    /// hunt menu does not offer is found by its name.
    fn briefing_animal(&self, s: &Show) -> Option<usize> {
        s.item.or_else(|| {
            let animals = &self.install.as_ref()?.animals;
            let named = |n: &str| n.trim().eq_ignore_ascii_case(s.name.trim());
            animals.iter().position(|a| named(&a.name))
        })
    }

    /// After an action: the terminal learns which other animals the hunt may
    /// bring, and how many pages the text takes.
    pub(super) fn lay_out_briefing(&mut self) {
        let wants = self.missions.as_deref();
        if let Some(index) = wants.and_then(|b| b.term.brief_wants_extra()) {
            let extra = self.briefing_extra(index);
            if let Some(b) = self.missions.as_mut() {
                b.term.set_brief_extra(extra);
            }
        }
        let n = self
            .missions
            .as_deref()
            .and_then(|b| self.mission_briefing(b))
            .map(|b| self.briefing_pages(&b));
        if let (Some(n), Some(b)) = (n, self.missions.as_mut()) {
            b.term.set_brief_pages(n);
        }
    }

    pub(super) fn briefing_hit(&self, x: f32, y: f32) -> Option<Hit> {
        let b = self.mission_briefing(self.missions.as_deref()?)?;
        hit(x, y, b.shows.len(), self.briefing_pages(&b))
    }

    /// The area of the open briefing, a place in the install's list.
    fn briefing_area(&self) -> Option<usize> {
        let b = self.missions.as_deref()?;
        Some(b.term.mission_loadout(b.term.briefed()?.index)?.area)
    }

    /// One frame: reads the open briefing's map once the page has been up
    /// for a moment. Whether the screen changed.
    pub(in super::super) fn tick_briefing(&mut self) -> bool {
        let area = if self.loading {
            None
        } else {
            self.briefing_area()
        };
        let maps = &mut self.mission_maps;
        let Some(area) = area.filter(|a| maps.read.iter().all(|(k, _)| k != a)) else {
            maps.frames = 0;
            return false;
        };
        maps.frames += 1;
        if maps.frames < SETTLE {
            return false;
        }
        let picture = self.install.as_ref().and_then(|n| {
            let px = c2_core::load::overview(&n.vfs, &n.areas.get(area)?.file).ok()?;
            Some(Image {
                w: overview::SIZE,
                h: overview::SIZE,
                px: px
                    .into_iter()
                    .map(|p| c2_core::color::rgb555_to_rgba8(p, 255))
                    .collect(),
            })
        });
        maps.read.push((area, picture));
        self.full = true;
        true
    }

    pub(super) fn draw_briefing(&self, c: &mut Canvas, board: &Board) {
        let term = &board.term;
        let (Some(row), Some(b)) = (term.briefed(), self.mission_briefing(board)) else {
            return;
        };
        debug_assert_eq!(term.screen, Screen::Briefing);
        let t = self.theme();
        let (status, ink) = self.briefing_status(&row);
        let w = measure(&self.font, 24.0, &status);
        let title = match b.kind {
            Some(k) => format!("{k}: {}", b.title),
            None => b.title.clone(),
        };
        self.header(c, &fit(&self.font, 34.0, WIDTH - 100.0 - w, &title));
        c.text(&self.font, WIDTH - 32.0 - w, 28.0, 24.0, ink, &status);
        for r in [LEFT, MIDDLE, RIGHT] {
            c.fill(r, t.well);
            c.frame(r, 2.0, t.edge);
        }
        let page = term.brief_page();
        self.draw_brief_guns(c, &b, page);
        self.draw_brief_show(c, &b, term.brief_show());
        self.draw_brief_map(c, &b);
        self.draw_brief_rules(c, &b, page);
        self.draw_brief_foot(c, board, &row);
    }

    /// The header's right end: what the mission waits for, or its record.
    fn briefing_status(&self, row: &Row) -> (String, Rgba) {
        let t = self.theme();
        match &row.lock {
            Some(Lock::EasyFirst) => (tr(Key::MissionsLockEasyFirst2).into(), t.red),
            Some(Lock::Requires(id)) => (trf(Key::MissionsLockRequires2, &[&id]), t.red),
            None if row.cost > 0 => (trf(Key::MissionsUnlockCost, &[&row.cost]), t.gold),
            None if row.done && row.best > 0 => {
                (trf(Key::MissionsDoneTime2, &[&clock(row.best)]), t.text)
            }
            None if row.done => (tr(Key::MissionsDone).into(), t.text),
            None if row.failed => (tr(Key::MissionsFailed).into(), t.red),
            None => (tr(Key::MissionsOpen).into(), t.text),
        }
    }

    fn draw_brief_picture(&self, c: &mut Canvas, slot: usize, r: Rect) -> bool {
        let Some(img) = self.pic(slot) else {
            return false;
        };
        c.image_fit(&mut self.tiles.borrow_mut(), slot as u32, img, r, 1.0);
        true
    }

    fn draw_brief_guns(&self, c: &mut Canvas, b: &Briefing, page: usize) {
        let t = self.theme();
        let n = b.guns.len().min(GUN_PICTURES);
        let rows = if n > 3 { 2 } else { 1 };
        let cols = n.div_ceil(rows).max(1);
        let (w, h) = (GUN_PICS.w / cols as f32, GUN_PICS.h / rows as f32);
        for (i, g) in b.guns.iter().take(n).enumerate() {
            let at = rect(
                GUN_PICS.x + (i % cols) as f32 * w,
                GUN_PICS.y + (i / cols) as f32 * h,
                w,
                h,
            );
            self.draw_brief_picture(c, self.bases.pic_weapon + g.item, at.inset(3.0));
        }
        let (x, w) = (LEFT.x + 14.0, LEFT.w - 28.0);
        c.text(
            &self.font,
            x,
            282.0,
            22.0,
            t.dim,
            tr(Key::MissionsBriefGuns),
        );
        let page = page.min(b.guns.len().div_ceil(GUNS).saturating_sub(1));
        for (i, g) in b.guns.iter().skip(page * GUNS).take(GUNS).enumerate() {
            let y = GUN_LIST_Y + i as f32 * GUN_PITCH;
            let name = fit(&self.font, 26.0, w, &g.name);
            c.text(&self.font, x, y, 26.0, t.white, &name);
            c.text(&self.font, x + 12.0, y + 27.0, 21.0, t.text, &g.ammo());
            let label = g.tranq_label();
            let tw = measure(&self.font, 21.0, label);
            c.text(&self.font, x + w - tw, y + 27.0, 21.0, t.dim, label);
        }
    }

    fn draw_brief_show(&self, c: &mut Canvas, b: &Briefing, at: usize) {
        let t = self.theme();
        let Some(s) = b.shows.get(at) else {
            c.frame(PICTURE, 1.0, t.edge);
            c.text_centered(&self.font, PICTURE, 60.0, t.dim, "?");
            let none = fit(
                &self.font,
                25.0,
                MIDDLE.w - 24.0,
                tr(Key::MissionsBriefNoneShown),
            );
            let line = rect(MIDDLE.x, 496.0, MIDDLE.w, 40.0);
            c.text_centered(&self.font, line, 25.0, t.dim, &none);
            return;
        };
        let name = fit(&self.font, 36.0, MIDDLE.w - 24.0, &s.name);
        let pictured = self
            .briefing_animal(s)
            .is_some_and(|i| self.draw_brief_picture(c, self.bases.pic_dino + i, PICTURE));
        if !pictured {
            c.frame(PICTURE, 1.0, t.edge);
            c.text_centered(&self.font, PICTURE, 60.0, t.dim, "?");
        }
        let line = |y: f32, h: f32| rect(MIDDLE.x, y, MIDDLE.w, h);
        c.text_centered(&self.font, line(496.0, 40.0), 36.0, t.white, &name);
        let role = fit(&self.font, 25.0, MIDDLE.w - 24.0, &s.role.label());
        c.text_centered(&self.font, line(544.0, 30.0), 25.0, t.gold, &role);
        if b.shows.len() > 1 {
            let count = format!("{}/{}", at + 1, b.shows.len());
            c.text_centered(&self.font, line(104.0, 26.0), 24.0, t.dim, &count);
            self.button(c, PREV, "<", false, true);
            self.button(c, NEXT, ">", false, true);
        }
    }

    fn draw_brief_map(&self, c: &mut Canvas, b: &Briefing) {
        let t = self.theme();
        let area = self.briefing_area();
        let picture = area.and_then(|a| self.mission_maps.read.iter().find(|(k, _)| *k == a));
        match picture {
            Some((k, Some(img))) => {
                let id = MAP_TILE + *k as u32;
                c.image_fit(&mut self.tiles.borrow_mut(), id, img, MAP, 1.0);
            }
            Some(_) => {}
            None => c.text_centered(&self.font, MAP, 24.0, t.dim, "..."),
        }
        c.frame(MAP, 1.0, t.edge);
        for e in &b.exits {
            let (x, y) = on_map(e.cell);
            let radius = (e.radius * MAP.w / CELLS).max(CIRCLE_MIN);
            c.disc(x, y, radius, [EXIT_INK[0], EXIT_INK[1], EXIT_INK[2], 70]);
            // The rim, a dot every couple of units.
            let dots = (radius * core::f32::consts::TAU / 1.5) as usize;
            for i in 0..dots {
                let a = i as f32 / dots as f32 * core::f32::consts::TAU;
                let (px, py) = (x + libm::cosf(a) * radius, y + libm::sinf(a) * radius);
                if MAP.contains(px, py) {
                    c.fill(rect(px - 1.0, py - 1.0, 2.0, 2.0), EXIT_INK);
                }
            }
            c.fill(rect(x - 1.5, y - 1.5, 3.0, 3.0), EXIT_INK);
        }
        for &s in &b.starts {
            let (x, y) = on_map(s);
            c.fill(rect(x - 6.0, y - 6.0, 12.0, 12.0), [0, 0, 0, 255]);
            c.fill(rect(x - 4.0, y - 4.0, 8.0, 8.0), START_INK);
        }
        let mut x = MAP.x;
        for (shown, key, ink) in [
            (
                !b.starts.is_empty(),
                Key::MissionsBriefStartPoint,
                START_INK,
            ),
            (!b.exits.is_empty(), Key::MissionsBriefExitPoint, EXIT_INK),
        ] {
            if shown {
                c.fill(rect(x, LEGEND_Y + 7.0, 9.0, 9.0), ink);
                x += 15.0 + c.text(&self.font, x + 15.0, LEGEND_Y, 22.0, ink, tr(key)) + 18.0;
            }
        }
    }

    fn draw_brief_rules(&self, c: &mut Canvas, b: &Briefing, page: usize) {
        let t = self.theme();
        let lines = rule_lines(&self.font, b);
        let n = pages(lines.len(), b.guns.len());
        let per = if n > 1 { LINES_PAGED } else { LINES };
        let at = page.min(lines.len().div_ceil(per).saturating_sub(1)) * per;
        // The goal, the first rule, stands out.
        let goal = lines
            .iter()
            .skip(1)
            .position(|l| l.0)
            .unwrap_or(lines.len());
        for (i, (first, l)) in lines.iter().enumerate().skip(at).take(per) {
            let y = RULES_Y + (i - at) as f32 * RULE_PITCH;
            if *first {
                c.text(&self.font, RULE_X, y, RULE_SIZE, t.dim, "-");
            }
            let ink = if i <= goal { t.white } else { t.text };
            c.text(&self.font, RULE_X + RULE_INDENT, y, RULE_SIZE, ink, l);
        }
        if n > 1 {
            let label = trf(Key::MissionsBriefMore, &[&(page + 1), &n]);
            self.button(c, MORE, &label, false, true);
        }
    }

    fn draw_brief_foot(&self, c: &mut Canvas, board: &Board, row: &Row) {
        let t = self.theme();
        c.fill(rect(0.0, 632.0, WIDTH, 2.0), t.edge);
        self.button(c, BACK, tr(Key::MissionsBriefGoBack), false, true);
        if row.lock.is_some() {
            self.button(c, START, tr(Key::MissionsLocked), false, false);
        } else {
            let label = if row.cost > 0 {
                trf(Key::MissionsUnlockPts, &[&row.cost])
            } else {
                tr(Key::MissionsBriefStart).into()
            };
            c.fill(START, START_FILL);
            c.frame(START, 3.0, START_EDGE);
            let label = fit(&self.font, 28.0, START.w - 16.0, &label);
            c.text_centered(&self.font, START, 28.0, [255; 4], &label);
        }
        let (hint, ink) = match board.term.notice {
            Some(n) => (n.text(), t.gold),
            None => (tr(Key::MissionsBriefHintConsole).into(), t.dim),
        };
        let room = rect(244.0, 660.0, 692.0, 26.0);
        let hint = fit(&self.font, 20.0, room.w, &hint);
        c.text_centered(&self.font, room, 20.0, ink, &hint);
    }
}
