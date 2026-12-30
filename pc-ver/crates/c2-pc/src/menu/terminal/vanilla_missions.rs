//! Vanilla (DHC OS OFF) Missions List, Mission Briefing, and Unlock Dialog.
//!
//! When a player opens Missions from the classic main menu with DHC OS OFF
//! (`Menu::is_vanilla_missions()`), these screens render using the original
//! `OPT_ON.TGA` and `TROPHY_G.TGA` art via `crate::menu::vanilla_assets`,
//! with no DHC OS chrome or CRT overlay.

use c2_core::dhc::briefing::{Briefing, Tranq};
use c2_core::dhc::missions::Entry;
use c2_core::dhc::terminal::{unlock_warning, MissionRow, Terminal, UnlockAsk};
use c2_core::dhc::Tab;
use c2_core::text::{tr, trf, Key};

use super::brief::{pages, MapPictures};
use super::draw::{PX, SMALL};
use super::missions::status;
use super::vanilla_assets::{OPT_BACK_BTN, OPT_RIGHT_TALL, OPT_UPPER_LEFT};
use super::*;

// ---------------------------------------------------------------------------
// Vanilla colour palette (warm bronze / parchment matching OPT_ON.TGA)
// ---------------------------------------------------------------------------
const SCRIM: [f32; 4] = [0.04, 0.03, 0.02, 0.72];
const HDR_GOLD: [f32; 4] = [0.95, 0.81, 0.56, 1.0];
const TXT_CREAM: [f32; 4] = [0.96, 0.90, 0.76, 1.0];
const TXT_DIM: [f32; 4] = [0.66, 0.58, 0.44, 1.0];
const TXT_AMBER: [f32; 4] = [0.95, 0.69, 0.28, 1.0];
const ROW_BG: [f32; 4] = [0.11, 0.09, 0.06, 0.88];
const ROW_FOCUS_BG: [f32; 4] = [0.24, 0.18, 0.11, 0.94];
const ROW_BORDER: [f32; 4] = [0.46, 0.36, 0.22, 0.85];
const ROW_FOCUS_BORDER: [f32; 4] = [0.92, 0.76, 0.46, 0.95];
const BAR_TRACK: [f32; 4] = [0.05, 0.04, 0.03, 0.90];
const SCROLL_TRACK: [f32; 4] = [0.07, 0.05, 0.04, 0.88];
const SCROLL_THUMB: [f32; 4] = [0.64, 0.50, 0.30, 0.92];
const RULE_DIV: [f32; 4] = [0.48, 0.38, 0.24, 0.65];
const MAP_EXIT: [f32; 4] = [0.25, 0.65, 1.0, 1.0];
const MAP_START: [f32; 4] = [1.0, 0.86, 0.22, 1.0];
const CELLS: f32 = c2_formats::map::MAP_SIZE as f32;
const CIRCLE_MIN: f32 = 4.0;
const GUN_PICTURES: usize = 6;
const UNLOCK_WRAP: usize = 46;

// ---------------------------------------------------------------------------
// Shared layout constants — Missions List (inside centered TROPHY_G frame)
// ---------------------------------------------------------------------------
pub(super) const LIST_FRAME: Rect = (60.0, 28.0, 680.0, 544.0);
pub(super) const LIST_TAB_EASY: Rect = (84.0, 76.0, 150.0, 30.0);
pub(super) const LIST_TAB_HARD: Rect = (244.0, 76.0, 150.0, 30.0);
pub(super) const LIST_ROWS_X: f32 = 84.0;
pub(super) const LIST_ROWS_TOP: f32 = 118.0;
pub(super) const LIST_ROWS_W: f32 = 616.0;
pub(super) const LIST_ROW_PITCH: f32 = 66.0;
pub(super) const LIST_ROW_GAP: f32 = 6.0;
pub(super) const LIST_ROWS_VISIBLE: usize = 6;
pub(super) const LIST_SCROLL_TRACK: Rect = (710.0, 118.0, 8.0, 390.0);
pub(super) const LIST_BACK_BTN: Rect = (84.0, 522.0, 130.0, 36.0);

pub(super) fn list_row_rect(i: usize) -> Rect {
    (
        LIST_ROWS_X,
        LIST_ROWS_TOP + i as f32 * LIST_ROW_PITCH,
        LIST_ROWS_W,
        LIST_ROW_PITCH - LIST_ROW_GAP,
    )
}

pub(super) fn list_area() -> Rect {
    (
        LIST_ROWS_X,
        LIST_ROWS_TOP,
        LIST_ROWS_W,
        LIST_ROWS_VISIBLE as f32 * LIST_ROW_PITCH,
    )
}

// ---------------------------------------------------------------------------
// Shared layout constants — Briefing (inside OPT_ON.TGA's three boxes)
// ---------------------------------------------------------------------------
/// Upper-left box (`OPT_UPPER_LEFT` = 44, 74, 332, 192): weapon pics + text.
pub(super) const BRIEF_GUN_PICS: Rect = (52.0, 82.0, 316.0, 66.0);
pub(super) const BRIEF_GUN_TEXT_TOP: f32 = 152.0;
pub(super) const BRIEF_GUN_TEXT_BOTTOM: f32 = 262.0;
pub(super) const BRIEF_GUNS_MORE: Rect = (52.0, 242.0, 316.0, 20.0);

/// Lower-left box (`OPT_LOWER_LEFT` = 44, 344, 332, 200): minimap + legend.
pub(super) const BRIEF_MAP_SQUARE: Rect = (127.0, 350.0, 166.0, 166.0);
pub(super) const BRIEF_MAP_LEGEND: Rect = (54.0, 520.0, 312.0, 18.0);

/// Tall right box (`OPT_RIGHT_TALL` = 424, 74, 336, 470): target + rules + buttons.
pub(super) const BRIEF_TITLE_POS: (f32, f32, f32) = (434.0, 82.0, 316.0);
pub(super) const BRIEF_TARGET_CARD: Rect = (434.0, 106.0, 316.0, 156.0);
pub(super) const BRIEF_TARGET_PIC: Rect = (468.0, 112.0, 248.0, 104.0);
pub(super) const BRIEF_PREV_BTN: Rect = (438.0, 147.0, 26.0, 34.0);
pub(super) const BRIEF_NEXT_BTN: Rect = (720.0, 147.0, 26.0, 34.0);
pub(super) const BRIEF_DIVIDER_Y: f32 = 268.0;
pub(super) const BRIEF_RULES_RECT: Rect = (434.0, 274.0, 316.0, 198.0);
pub(super) const BRIEF_RULES_MORE: Rect = (434.0, 452.0, 316.0, 20.0);
pub(super) const BRIEF_NOTICE_Y: f32 = 476.0;
pub(super) const BRIEF_START_BTN: Rect = (436.0, 496.0, 152.0, 38.0);
pub(super) const BRIEF_CANCEL_BTN: Rect = (596.0, 496.0, 152.0, 38.0);

/// Unlock dialog centered `TROPHY_G.TGA` frame and targets.
pub(super) const UNLOCK_PANEL: Rect = (160.0, 180.0, 480.0, 240.0);
pub(super) const UNLOCK_PAY_BTN: Rect = (186.0, 366.0, 204.0, 38.0);
pub(super) const UNLOCK_CANCEL_BTN: Rect = (410.0, 366.0, 204.0, 38.0);
pub(super) const UNLOCK_HIDE_BOX: Rect = (186.0, 322.0, 340.0, 26.0);

/// Splits `r` into up to `GUN_PICTURES` cells for weapon 2D pictures.
pub(super) fn gun_grid(r: Rect, n: usize) -> Vec<Rect> {
    let n = n.min(GUN_PICTURES);
    let cols = match n {
        0 => return Vec::new(),
        1 => 1,
        2..=4 => 2,
        _ => 3,
    };
    let rows = n.div_ceil(cols);
    let (w, h) = (r.2 / cols as f32, r.3 / rows as f32);
    (0..n)
        .map(|i| {
            let (x, y) = ((i % cols) as f32 * w, (i / cols) as f32 * h);
            (r.0 + x + 2.0, r.1 + y + 2.0, w - 4.0, h - 4.0)
        })
        .collect()
}

/// `0xRRGGBB` as RGBA.
fn rgb(c: u32) -> [f32; 4] {
    [
        ((c >> 16) & 0xff) as f32 / 255.0,
        ((c >> 8) & 0xff) as f32 / 255.0,
        (c & 0xff) as f32 / 255.0,
        1.0,
    ]
}

fn gear_line(e: &Entry) -> String {
    let m = &e.mission;
    let mut parts = m.weapons.clone();
    parts.extend(m.equipment.iter().cloned());
    if parts.is_empty() {
        tr(Key::MissionsNoGear).into()
    } else {
        parts.join(", ")
    }
}

fn wrap_unlock(text: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match out.last_mut() {
            Some(l) if l.len() + 1 + word.len() <= width => {
                l.push(' ');
                l.push_str(word);
            }
            _ => out.push(word.to_string()),
        }
    }
    out
}

/// Pagination info for the vanilla briefing's upper-left guns and right rules.
pub(super) struct VanillaBriefText {
    pub guns_per: usize,
    pub gun_pages: usize,
    pub rules: Vec<(String, bool)>,
    pub rules_per: usize,
    pub rule_pages: usize,
}

/// Pure hit-test list builder for the vanilla Missions List.
pub(super) fn list_hits(first: usize, total_rows: usize) -> Vec<(Rect, Hit)> {
    let mut out = vec![
        (LIST_BACK_BTN, Hit::Back),
        (LIST_TAB_EASY, Hit::MissionTab(false)),
        (LIST_TAB_HARD, Hit::MissionTab(true)),
    ];
    let end = total_rows.min(first + LIST_ROWS_VISIBLE);
    out.extend((first..end).map(|i| (list_row_rect(i - first), Hit::Row(i))));
    out
}

/// Pure hit-test list builder for the vanilla Mission Briefing.
pub(super) fn brief_hits_pure(
    shows_len: usize,
    gun_pages: usize,
    rule_pages: usize,
) -> Vec<(Rect, Hit)> {
    let mut out = vec![
        (OPT_BACK_BTN, Hit::Back),
        (BRIEF_CANCEL_BTN, Hit::Back),
        (BRIEF_START_BTN, Hit::Deploy),
    ];
    if shows_len > 1 {
        out.push((BRIEF_PREV_BTN, Hit::BriefPrev));
        out.push((BRIEF_NEXT_BTN, Hit::BriefNext));
    }
    if gun_pages > 1 {
        out.push((BRIEF_GUNS_MORE, Hit::BriefMore));
    }
    if rule_pages > 1 {
        out.push((BRIEF_RULES_MORE, Hit::BriefMore));
    }
    out
}

impl Menu {
    /// True when the classic main menu's Missions flow is active with DHC OS OFF.
    pub(super) fn is_vanilla_missions(&self) -> bool {
        self.missions_from_classic && !self.terminal_style()
    }

    pub(super) fn vanilla_brief_text(&self, b: &Briefing) -> VanillaBriefText {
        let pitch = 15.0;
        let gun_room = BRIEF_GUN_TEXT_BOTTOM - BRIEF_GUN_TEXT_TOP;
        let (guns_per, gun_pages) = pages(b.guns.len(), gun_room, 2.0 * pitch + 4.0, 20.0);
        let mut rules = Vec::new();
        for r in &b.rules {
            let lines = wrap(
                &self.hud,
                SMALL,
                BRIEF_RULES_RECT.2 - 18.0,
                std::slice::from_ref(r),
            );
            rules.extend(lines.into_iter().enumerate().map(|(i, l)| (l, i == 0)));
        }
        let (rules_per, rule_pages) = pages(rules.len(), BRIEF_RULES_RECT.3 - 8.0, pitch, 20.0);
        VanillaBriefText {
            guns_per,
            gun_pages,
            rules,
            rules_per,
            rule_pages,
        }
    }

    pub(super) fn vanilla_brief_hits(&self) -> Vec<(Rect, Hit)> {
        let Some(b) = self.briefing() else {
            return brief_hits_pure(0, 1, 1);
        };
        let text = self.vanilla_brief_text(&b);
        brief_hits_pure(b.shows.len(), text.gun_pages, text.rule_pages)
    }

    pub(super) fn vanilla_brief_page_count(&self, b: &Briefing) -> usize {
        let text = self.vanilla_brief_text(b);
        text.gun_pages.max(text.rule_pages)
    }

    /// The menu picture ids of mission `e`'s animals (at most 3).
    fn vanilla_mission_pics(&self, v: &TermView, e: &Entry) -> Vec<usize> {
        let t = &v.term;
        let mut ids = Vec::new();
        for name in &e.mission.animals {
            let found = t
                .cat
                .animals
                .iter()
                .position(|a| a.name.trim().eq_ignore_ascii_case(name.trim()));
            let pic = found
                .and_then(|k| v.map[1].get(k))
                .and_then(|&ci| self.columns[1].pics.get(ci).copied().flatten())
                .filter(|&id| self.hud.image(id).is_some());
            if let Some(id) = pic {
                ids.push(id);
            }
        }
        ids.truncate(3);
        ids
    }

    /// Draws the vanilla Missions List inside a large centered `TROPHY_G.TGA` frame.
    pub(super) fn draw_vanilla_missions_list(&self, out: &mut Vec<Sprite>, v: &TermView) {
        let t = &v.term;
        // Dimmed original main menu board + dark scrim + trophy frame.
        self.board(out, &self.main, &[]);
        self.fill(out, (0.0, 0.0, CW, CH), SCRIM);
        self.draw_vanilla_trophy_frame(out, LIST_FRAME);

        // Header.
        self.text(out, LIST_ROWS_X, 42.0, 18.0, HDR_GOLD, "MISSIONS");
        self.fill(out, (LIST_ROWS_X, 68.0, 634.0, 1.0), RULE_DIV);

        // Easy / Hard tabs.
        for (hard, rect, label) in [
            (false, LIST_TAB_EASY, tr(Key::MissionsEasy)),
            (true, LIST_TAB_HARD, tr(Key::MissionsHard)),
        ] {
            let active = t.mission_hard() == hard;
            self.draw_vanilla_button(out, rect, label, active, false, false);
        }

        let Some(m) = t.missions() else {
            self.draw_vanilla_button(out, LIST_BACK_BTN, tr(Key::DhcOsBack), false, false, false);
            return;
        };
        let rows = t.mission_rows();
        let first = v.missions_scroll.first;

        // Scrollbar when overflowing.
        if rows.len() > LIST_ROWS_VISIBLE {
            self.fill(out, LIST_SCROLL_TRACK, SCROLL_TRACK);
            let h = (LIST_SCROLL_TRACK.3 * LIST_ROWS_VISIBLE as f32 / rows.len() as f32).max(24.0);
            let max_first = rows.len() - LIST_ROWS_VISIBLE;
            let y =
                LIST_SCROLL_TRACK.1 + (LIST_SCROLL_TRACK.3 - h) * first as f32 / max_first as f32;
            self.fill(
                out,
                (LIST_SCROLL_TRACK.0, y, LIST_SCROLL_TRACK.2, h),
                SCROLL_THUMB,
            );
        }

        for (n, row) in rows.iter().enumerate().skip(first).take(LIST_ROWS_VISIBLE) {
            let Some(e) = m.list.get(row.index) else {
                continue;
            };
            let r = list_row_rect(n - first);
            let focus = n == t.mission_row() || inside(self.cursor, r);
            let (full, bar_color) = if row.done {
                (true, rgb(m.rules.done_color))
            } else if row.failed {
                (false, rgb(m.rules.failed_color))
            } else {
                (false, BAR_TRACK)
            };

            let bg = if focus { ROW_FOCUS_BG } else { ROW_BG };
            let border = if row.failed {
                bar_color
            } else if focus {
                ROW_FOCUS_BORDER
            } else {
                ROW_BORDER
            };
            self.fill(out, r, bg);
            self.fill(out, (r.0, r.1, r.2, 1.0), border);
            self.fill(out, (r.0, r.1 + r.3 - 1.0, r.2, 1.0), border);
            self.fill(out, (r.0, r.1, 1.0, r.3), border);
            self.fill(out, (r.0 + r.2 - 1.0, r.1, 1.0, r.3), border);

            // 2D dino PICS on the left of the row.
            let pics = self.vanilla_mission_pics(v, e);
            for (k, &id) in pics.iter().enumerate() {
                let at = (r.0 + 8.0 + k as f32 * 58.0, r.1 + 5.0, 54.0, 40.0);
                self.draw_pic_fitted(out, Some(id), at);
                if row.done {
                    self.fill(out, at, [0.08, 0.08, 0.08, 0.55]);
                }
            }
            let mut tx = r.0 + 10.0 + pics.len() as f32 * 58.0;
            if let Some(kind) = row.kind {
                self.text(out, tx, r.1 + 6.0, SMALL, TXT_AMBER, kind);
                tx += self.text_width(SMALL, kind) + 10.0;
            }
            let st = status(row);
            let st_w = self.text_width(SMALL, &st);
            let st_x = r.0 + r.2 - 10.0 - st_w;
            let name_color = if row.done || row.lock.is_some() {
                TXT_DIM
            } else if focus {
                HDR_GOLD
            } else {
                TXT_CREAM
            };
            let st_color = if row.lock.is_some() {
                TXT_AMBER
            } else if row.done {
                rgb(m.rules.done_color)
            } else {
                TXT_DIM
            };
            self.term_text(
                out,
                tx,
                r.1 + 5.0,
                PX,
                name_color,
                e.mission.label(),
                (st_x - tx - 10.0).max(20.0),
            );
            self.text(out, st_x, r.1 + 6.0, SMALL, st_color, &st);

            self.term_text(
                out,
                tx,
                r.1 + 27.0,
                SMALL,
                TXT_DIM,
                &gear_line(e),
                (r.0 + r.2 - 10.0 - tx).max(20.0),
            );

            // Progress/status bar at bottom of the row.
            let bar_r = (r.0 + 8.0, r.1 + r.3 - 8.0, r.2 - 16.0, 4.0);
            self.fill(out, bar_r, BAR_TRACK);
            if full {
                self.fill(out, bar_r, bar_color);
            } else if row.failed {
                self.fill(out, (bar_r.0, bar_r.1, bar_r.2 * 0.25, bar_r.3), bar_color);
            }
        }

        // Bottom-left BACK button inside the frame.
        self.draw_vanilla_button(out, LIST_BACK_BTN, tr(Key::DhcOsBack), false, false, false);
    }

    /// Draws the vanilla Mission Briefing over `OPT_ON.TGA`. Falls back to the
    /// plain briefing layout if `OPT_ON.TGA` is unavailable.
    pub(super) fn draw_vanilla_briefing(&self, out: &mut Vec<Sprite>, v: &TermView) {
        if !self.draw_vanilla_opt_backdrop(out, "WEAPONS", "MAP", "MISSION") {
            self.fill(out, (0.0, 0.0, CW, CH), [0.06, 0.05, 0.04, 1.0]);
            self.draw_brief(out, v);
            return;
        }
        let t = &v.term;
        let (Some(b), Some(row)) = (self.briefing(), t.briefed()) else {
            return;
        };
        let text = self.vanilla_brief_text(&b);

        self.draw_vanilla_brief_weapons(out, v, &b, &text);
        self.draw_vanilla_brief_map(out, v, &b, &v.maps, row.index);
        self.draw_vanilla_brief_mission(out, v, &b, &row, &text);
    }

    fn draw_vanilla_brief_weapons(
        &self,
        out: &mut Vec<Sprite>,
        v: &TermView,
        b: &Briefing,
        text: &VanillaBriefText,
    ) {
        let column = &self.columns[Tab::Arms.index()].pics;
        for (cell, gun) in gun_grid(BRIEF_GUN_PICS, b.guns.len())
            .into_iter()
            .zip(&b.guns)
        {
            let pic = v.map[Tab::Arms.index()]
                .get(gun.item)
                .and_then(|&ci| column.get(ci).copied().flatten());
            self.draw_pic_fitted(out, pic, cell);
        }

        let x = OPT_UPPER_LEFT.0 + 10.0;
        let w = OPT_UPPER_LEFT.2 - 20.0;
        let mut y = BRIEF_GUN_TEXT_TOP;
        let pitch = 15.0;
        let page = v.term.brief_page() % text.gun_pages;
        for gun in b.guns.iter().skip(page * text.guns_per).take(text.guns_per) {
            self.term_text(out, x, y, SMALL, TXT_CREAM, &gun.name, w);
            let tranq = gun.tranq_label();
            let tw = self.text_width(SMALL, tranq);
            let tc = if gun.tranq == Tranq::Off {
                TXT_DIM
            } else {
                TXT_AMBER
            };
            self.text(out, x + w - tw, y + pitch, SMALL, tc, tranq);
            let room = (w - tw - 12.0).max(20.0);
            let ammo = match gun.rounds {
                Some(n) if self.text_width(SMALL, &gun.ammo()) > room => n.to_string(),
                _ => gun.ammo(),
            };
            self.term_text(out, x + 8.0, y + pitch, SMALL, TXT_DIM, &ammo, room);
            y += 2.0 * pitch + 4.0;
        }
        if text.gun_pages > 1 {
            let on = inside(self.cursor, BRIEF_GUNS_MORE);
            self.fill(
                out,
                (BRIEF_GUNS_MORE.0, BRIEF_GUNS_MORE.1, BRIEF_GUNS_MORE.2, 1.0),
                RULE_DIV,
            );
            let s = trf(Key::MissionsBriefMore, &[&(page + 1), &text.gun_pages]);
            let sx = BRIEF_GUNS_MORE.0 + (BRIEF_GUNS_MORE.2 - self.text_width(SMALL, &s)) * 0.5;
            self.text(
                out,
                sx,
                BRIEF_GUNS_MORE.1 + 3.0,
                SMALL,
                if on { HDR_GOLD } else { TXT_DIM },
                &s,
            );
        }
    }

    fn draw_vanilla_brief_map(
        &self,
        out: &mut Vec<Sprite>,
        v: &TermView,
        b: &Briefing,
        maps: &MapPictures,
        index: usize,
    ) {
        let r = BRIEF_MAP_SQUARE;
        let area = v
            .term
            .mission_loadout(index)
            .and_then(|l| v.map[Tab::Area.index()].get(l.area).copied());
        let pic = area.and_then(|ci| maps.get(ci));
        match pic {
            Some(Some(id)) => self.draw_pic_fitted(out, Some(id), r),
            Some(None) => {
                let menu_pic = area.and_then(|ci| self.columns[0].pics.get(ci).copied().flatten());
                self.draw_pic_fitted(out, menu_pic, r);
            }
            None => self.draw_pic_fitted(out, None, r),
        }

        let k = r.2 / CELLS;
        let point = |c: [f32; 2]| (r.0 + c[0] * k, r.1 + c[1] * k);
        let dot = |out: &mut Vec<Sprite>, (x, y): (f32, f32), side: f32, c| {
            let d = (x - side * 0.5, y - side * 0.5, side, side);
            if d.0 >= r.0 && d.1 >= r.1 && d.0 + side <= r.0 + r.2 && d.1 + side <= r.1 + r.3 {
                self.fill(out, d, c);
            }
        };
        let shade = [0.0, 0.0, 0.0, 0.8];
        for e in &b.exits {
            let (cx, cy) = point(e.cell);
            let rad = (e.radius * k).max(CIRCLE_MIN);
            for (side, c) in [(3.0, shade), (1.5, MAP_EXIT)] {
                for i in 0..48 {
                    let a = i as f32 / 48.0 * std::f32::consts::TAU;
                    dot(out, (cx + a.cos() * rad, cy + a.sin() * rad), side, c);
                }
                dot(out, (cx, cy), side + 1.0, c);
            }
        }
        for &s in &b.starts {
            let p = point(s);
            dot(out, p, 8.0, shade);
            dot(out, p, 6.0, MAP_START);
        }

        // Clean legend strip underneath the map square.
        let mut lx = BRIEF_MAP_LEGEND.0 + 4.0;
        let ly = BRIEF_MAP_LEGEND.1;
        for (none, key, c) in [
            (b.starts.is_empty(), Key::MissionsBriefStartPoint, MAP_START),
            (b.exits.is_empty(), Key::MissionsBriefExitPoint, MAP_EXIT),
        ] {
            if none {
                continue;
            }
            self.fill(out, (lx, ly + 4.0, 7.0, 7.0), c);
            let lbl = tr(key);
            self.text(out, lx + 11.0, ly + 1.0, SMALL, c, lbl);
            lx += 24.0 + self.text_width(SMALL, lbl);
        }
    }

    fn draw_vanilla_brief_mission(
        &self,
        out: &mut Vec<Sprite>,
        v: &TermView,
        b: &Briefing,
        row: &MissionRow,
        text: &VanillaBriefText,
    ) {
        // Title line inside OPT_RIGHT_TALL.
        let (tx, ty, tw) = BRIEF_TITLE_POS;
        let mut at = tx;
        if let Some(kind) = b.kind {
            let k = kind.to_uppercase();
            self.text(out, at, ty, PX, TXT_AMBER, &k);
            at += self.text_width(PX, &k) + 8.0;
        }
        let title = b.title.to_uppercase();
        self.term_text(out, at, ty, PX, HDR_GOLD, &title, (tx + tw - at).max(20.0));

        // Target dinosaur section.
        self.fill(out, BRIEF_TARGET_CARD, [0.06, 0.05, 0.04, 0.75]);
        let mid = BRIEF_TARGET_CARD.0 + BRIEF_TARGET_CARD.2 * 0.5;
        let show_idx = v.term.brief_show();
        if let Some(show) = b.shows.get(show_idx) {
            let ci = self.brief_item(v, show);
            let pic = ci
                .and_then(|ci| self.columns[Tab::Targets.index()].pics.get(ci).copied())
                .flatten();
            self.draw_pic_fitted(out, pic, BRIEF_TARGET_PIC);

            let name = show.name.to_uppercase();
            let nw = self.text_width(PX, &name).min(BRIEF_TARGET_CARD.2 - 12.0);
            self.term_text(
                out,
                mid - nw * 0.5,
                220.0,
                PX,
                TXT_CREAM,
                &name,
                BRIEF_TARGET_CARD.2 - 12.0,
            );
            let role = if b.shows.len() > 1 {
                format!("{}   {}/{}", show.role.label(), show_idx + 1, b.shows.len())
            } else {
                show.role.label()
            };
            let rw = self
                .text_width(SMALL, &role)
                .min(BRIEF_TARGET_CARD.2 - 12.0);
            self.term_text(
                out,
                mid - rw * 0.5,
                240.0,
                SMALL,
                TXT_AMBER,
                &role,
                BRIEF_TARGET_CARD.2 - 12.0,
            );
        } else {
            let s = tr(Key::MissionsBriefNoneShown);
            let sw = self.text_width(PX, s).min(BRIEF_TARGET_CARD.2 - 12.0);
            self.term_text(
                out,
                mid - sw * 0.5,
                172.0,
                PX,
                TXT_DIM,
                s,
                BRIEF_TARGET_CARD.2 - 12.0,
            );
        }

        if b.shows.len() > 1 {
            self.draw_vanilla_button(out, BRIEF_PREV_BTN, "<", false, false, false);
            self.draw_vanilla_button(out, BRIEF_NEXT_BTN, ">", false, false, false);
        }

        // Divider between target and rules.
        self.fill(
            out,
            (
                OPT_RIGHT_TALL.0 + 10.0,
                BRIEF_DIVIDER_Y,
                OPT_RIGHT_TALL.2 - 20.0,
                1.0,
            ),
            RULE_DIV,
        );

        // Wrapped rules/objectives section.
        let pitch = 15.0;
        let page = v.term.brief_page() % text.rule_pages;
        for (n, (i, (line, first))) in text
            .rules
            .iter()
            .enumerate()
            .skip(page * text.rules_per)
            .take(text.rules_per)
            .enumerate()
        {
            let y = BRIEF_RULES_RECT.1 + 4.0 + n as f32 * pitch;
            let c = if i == 0 { HDR_GOLD } else { TXT_CREAM };
            if *first {
                self.text(out, BRIEF_RULES_RECT.0 + 2.0, y, SMALL, TXT_AMBER, "-");
            }
            self.text(out, BRIEF_RULES_RECT.0 + 14.0, y, SMALL, c, line);
        }
        if text.rule_pages > 1 {
            let on = inside(self.cursor, BRIEF_RULES_MORE);
            self.fill(
                out,
                (
                    BRIEF_RULES_MORE.0,
                    BRIEF_RULES_MORE.1,
                    BRIEF_RULES_MORE.2,
                    1.0,
                ),
                RULE_DIV,
            );
            let s = trf(Key::MissionsBriefMore, &[&(page + 1), &text.rule_pages]);
            let sx = BRIEF_RULES_MORE.0 + (BRIEF_RULES_MORE.2 - self.text_width(SMALL, &s)) * 0.5;
            self.text(
                out,
                sx,
                BRIEF_RULES_MORE.1 + 3.0,
                SMALL,
                if on { HDR_GOLD } else { TXT_DIM },
                &s,
            );
        }

        // Optional refusal / notice.
        if let Some(n) = v.term.notice {
            self.term_text(
                out,
                OPT_RIGHT_TALL.0 + 12.0,
                BRIEF_NOTICE_Y,
                SMALL,
                TXT_AMBER,
                &format!("! {}", n.text()),
                OPT_RIGHT_TALL.2 - 24.0,
            );
        }

        // START / UNLOCK / LOCKED and CANCEL side by side at the bottom of OPT_RIGHT_TALL.
        let locked = row.lock.is_some();
        let start_label = if locked {
            tr(Key::MissionsLocked).to_string()
        } else if row.cost > 0 {
            trf(Key::MissionsUnlockPts, &[&row.cost])
        } else {
            tr(Key::MissionsBriefStart).to_string()
        };
        let danger = !locked && row.cost == 0;
        self.draw_vanilla_button(out, BRIEF_START_BTN, &start_label, false, danger, locked);
        self.draw_vanilla_button(
            out,
            BRIEF_CANCEL_BTN,
            tr(Key::MissionsCancel),
            false,
            false,
            false,
        );
    }

    /// Draws the mission unlock confirmation modal in a centered `TROPHY_G.TGA` frame.
    pub(super) fn draw_vanilla_unlock_dialog(
        &self,
        out: &mut Vec<Sprite>,
        t: &Terminal,
        ask: UnlockAsk,
    ) {
        self.fill(out, (0.0, 0.0, CW, CH), [0.02, 0.02, 0.01, 0.68]);
        self.draw_vanilla_trophy_frame(out, UNLOCK_PANEL);

        for (i, l) in wrap_unlock(unlock_warning(), UNLOCK_WRAP)
            .iter()
            .enumerate()
        {
            self.text(
                out,
                UNLOCK_PANEL.0 + 24.0,
                UNLOCK_PANEL.1 + 22.0 + i as f32 * 22.0,
                PX,
                TXT_CREAM,
                l,
            );
        }
        let price = trf(Key::MissionsUnlockForPtsAccount, &[&ask.cost, &t.score]);
        self.text(
            out,
            UNLOCK_PANEL.0 + 24.0,
            UNLOCK_PANEL.1 + 102.0,
            PX,
            HDR_GOLD,
            &price,
        );
        let mark = if ask.hide { "[X]" } else { "[ ]" };
        self.fill(out, UNLOCK_HIDE_BOX, ROW_BG);
        self.fill(
            out,
            (UNLOCK_HIDE_BOX.0, UNLOCK_HIDE_BOX.1, UNLOCK_HIDE_BOX.2, 1.0),
            ROW_BORDER,
        );
        self.fill(
            out,
            (
                UNLOCK_HIDE_BOX.0,
                UNLOCK_HIDE_BOX.1 + UNLOCK_HIDE_BOX.3 - 1.0,
                UNLOCK_HIDE_BOX.2,
                1.0,
            ),
            ROW_BORDER,
        );
        self.text(
            out,
            UNLOCK_HIDE_BOX.0 + 8.0,
            UNLOCK_HIDE_BOX.1 + 5.0,
            SMALL,
            TXT_CREAM,
            &trf(Key::MissionsHideNextTime, &[&mark]),
        );
        self.draw_vanilla_button(
            out,
            UNLOCK_PAY_BTN,
            tr(Key::MissionsUnlock),
            false,
            true,
            false,
        );
        self.draw_vanilla_button(
            out,
            UNLOCK_CANCEL_BTN,
            tr(Key::MissionsCancel),
            false,
            false,
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::vanilla_assets::OPT_LOWER_LEFT;
    use super::*;

    fn apart(a: Rect, b: Rect) -> bool {
        a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1
    }

    fn contains(outer: Rect, inner: Rect) -> bool {
        inner.0 >= outer.0
            && inner.1 >= outer.1
            && inner.0 + inner.2 <= outer.0 + outer.2
            && inner.1 + inner.3 <= outer.1 + outer.3
    }

    #[test]
    fn vanilla_list_layout_rects_fit_frame_and_do_not_overlap() {
        assert!(contains((0.0, 0.0, CW, CH), LIST_FRAME));
        let mut rects = vec![
            LIST_TAB_EASY,
            LIST_TAB_HARD,
            LIST_SCROLL_TRACK,
            LIST_BACK_BTN,
        ];
        for i in 0..LIST_ROWS_VISIBLE {
            rects.push(list_row_rect(i));
        }
        for (i, &a) in rects.iter().enumerate() {
            assert!(contains(LIST_FRAME, a), "out of frame: {a:?}");
            for &b in &rects[i + 1..] {
                assert!(apart(a, b), "overlap: {a:?} vs {b:?}");
            }
        }
        // Row list area covers all visible rows.
        let area = list_area();
        for i in 0..LIST_ROWS_VISIBLE {
            assert!(contains(area, list_row_rect(i)));
        }
    }

    #[test]
    fn vanilla_briefing_layout_rects_fit_opt_boxes_and_do_not_overlap() {
        // Upper-left box: weapon pictures and text/more footer.
        assert!(contains(OPT_UPPER_LEFT, BRIEF_GUN_PICS));
        assert!(contains(OPT_UPPER_LEFT, BRIEF_GUNS_MORE));
        assert!(BRIEF_GUN_PICS.1 + BRIEF_GUN_PICS.3 < BRIEF_GUN_TEXT_TOP);
        assert!(BRIEF_GUN_TEXT_BOTTOM <= OPT_UPPER_LEFT.1 + OPT_UPPER_LEFT.3);

        // Lower-left box: minimap square and legend strip.
        assert!(contains(OPT_LOWER_LEFT, BRIEF_MAP_SQUARE));
        assert!(contains(OPT_LOWER_LEFT, BRIEF_MAP_LEGEND));
        assert!(apart(BRIEF_MAP_SQUARE, BRIEF_MAP_LEGEND));
        assert!((BRIEF_MAP_SQUARE.2 - BRIEF_MAP_SQUARE.3).abs() < 0.01);

        // Tall right box: target card, prev/next, rules, start/cancel.
        let right_parts = [
            BRIEF_TARGET_CARD,
            BRIEF_RULES_RECT,
            BRIEF_START_BTN,
            BRIEF_CANCEL_BTN,
        ];
        for (i, &a) in right_parts.iter().enumerate() {
            assert!(contains(OPT_RIGHT_TALL, a), "out of right box: {a:?}");
            for &b in &right_parts[i + 1..] {
                assert!(apart(a, b), "overlap in right box: {a:?} vs {b:?}");
            }
        }
        assert!(contains(BRIEF_TARGET_CARD, BRIEF_TARGET_PIC));
        assert!(contains(BRIEF_TARGET_CARD, BRIEF_PREV_BTN));
        assert!(contains(BRIEF_TARGET_CARD, BRIEF_NEXT_BTN));
        assert!(apart(BRIEF_PREV_BTN, BRIEF_TARGET_PIC));
        assert!(apart(BRIEF_NEXT_BTN, BRIEF_TARGET_PIC));
        assert!(contains(BRIEF_RULES_RECT, BRIEF_RULES_MORE));
        assert!(apart(OPT_BACK_BTN, OPT_RIGHT_TALL));
    }

    #[test]
    fn vanilla_unlock_dialog_rects_fit_panel_and_do_not_overlap() {
        assert!(contains((0.0, 0.0, CW, CH), UNLOCK_PANEL));
        let parts = [UNLOCK_HIDE_BOX, UNLOCK_PAY_BTN, UNLOCK_CANCEL_BTN];
        for (i, &a) in parts.iter().enumerate() {
            assert!(contains(UNLOCK_PANEL, a), "out of unlock panel: {a:?}");
            for &b in &parts[i + 1..] {
                assert!(apart(a, b), "overlap in unlock panel: {a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn list_hits_include_tabs_rows_and_back() {
        let hits = list_hits(2, 10);
        assert!(hits
            .iter()
            .any(|&(r, h)| r == LIST_BACK_BTN && matches!(h, Hit::Back)));
        assert!(hits
            .iter()
            .any(|&(r, h)| r == LIST_TAB_EASY && matches!(h, Hit::MissionTab(false))));
        assert!(hits
            .iter()
            .any(|&(r, h)| r == LIST_TAB_HARD && matches!(h, Hit::MissionTab(true))));
        let rows: Vec<_> = hits
            .iter()
            .filter_map(|&(_, h)| match h {
                Hit::Row(i) => Some(i),
                _ => None,
            })
            .collect();
        assert_eq!(rows, vec![2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn brief_hits_cover_baked_back_cancel_start_and_pagination() {
        // Single target, single page: no prev/next/more.
        let single = brief_hits_pure(1, 1, 1);
        assert!(single
            .iter()
            .any(|&(r, h)| r == OPT_BACK_BTN && matches!(h, Hit::Back)));
        assert!(single
            .iter()
            .any(|&(r, h)| r == BRIEF_CANCEL_BTN && matches!(h, Hit::Back)));
        assert!(single
            .iter()
            .any(|&(r, h)| r == BRIEF_START_BTN && matches!(h, Hit::Deploy)));
        assert!(!single
            .iter()
            .any(|&(_, h)| matches!(h, Hit::BriefPrev | Hit::BriefNext)));
        assert!(!single.iter().any(|&(_, h)| matches!(h, Hit::BriefMore)));

        // Multiple targets and paginated weapons/rules.
        let multi = brief_hits_pure(3, 2, 2);
        assert!(multi
            .iter()
            .any(|&(r, h)| r == BRIEF_PREV_BTN && matches!(h, Hit::BriefPrev)));
        assert!(multi
            .iter()
            .any(|&(r, h)| r == BRIEF_NEXT_BTN && matches!(h, Hit::BriefNext)));
        let mores: Vec<_> = multi
            .iter()
            .filter_map(|&(r, h)| matches!(h, Hit::BriefMore).then_some(r))
            .collect();
        assert_eq!(mores, vec![BRIEF_GUNS_MORE, BRIEF_RULES_MORE]);
    }

    #[test]
    fn gun_grid_stays_within_bounds() {
        assert!(gun_grid(BRIEF_GUN_PICS, 0).is_empty());
        assert_eq!(gun_grid(BRIEF_GUN_PICS, 1).len(), 1);
        for n in 2..=8 {
            let cells = gun_grid(BRIEF_GUN_PICS, n);
            assert_eq!(cells.len(), n.min(GUN_PICTURES));
            for c in cells {
                assert!(contains(BRIEF_GUN_PICS, c), "cell out of bounds: {c:?}");
            }
        }
    }
}
