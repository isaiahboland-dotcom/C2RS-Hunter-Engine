//! The terminal's Missions screen on PC and Android: an Easy and a Hard
//! tab, then one row per mission. A row's top line is the mission's name
//! (the dinosaur pictures, from the built game's menu pictures, go to its
//! left; a mission with none shows the name alone), under it
//! the guns and equipment locked to it, and a bar: empty until the mission
//! is completed, then the recipe's green; a mission tried and failed glows
//! in the recipe's red. A completed mission's text is dimmed; it can be
//! replayed. The rows scroll (wheel, drag, or following the focus) with a
//! bar at their right; compact, the tabs and rows are finger sized.

use c2_core::dhc::missions::{Entry, Lock};
use c2_core::dhc::terminal::MissionRow;
use c2_formats::mission::MissionRules;

use super::super::skin::tab_slot;
use super::draw::PX;
use super::geom::TOUCH;
use super::palette::{FAINT, HI, INV, LINE, LO, MD, PANEL};
use super::*;
use c2_formats::ui_theme::Slot;

/// A row's height and the gap under it; compact, the least height.
const ROW_H: f32 = 64.0;
const COMPACT_ROW_H: f32 = 72.0;
const ROW_GAP: f32 = 6.0;
const TOP: f32 = 110.0;
const COMPACT_TOP: f32 = 100.0;

/// `0xRRGGBB` as a colour.
fn rgb(c: u32) -> [f32; 4] {
    [
        ((c >> 16) & 0xff) as f32 / 255.0,
        ((c >> 8) & 0xff) as f32 / 255.0,
        (c & 0xff) as f32 / 255.0,
        1.0,
    ]
}

/// The bar colour and whether it is full, for a row.
fn bar(rules: &MissionRules, row: &MissionRow) -> (bool, [f32; 4]) {
    if row.done {
        (true, rgb(rules.done_color))
    } else if row.failed {
        (false, rgb(rules.failed_color))
    } else {
        (false, LINE())
    }
}

/// The line of locked guns and equipment.
fn gear_line(e: &Entry) -> String {
    let m = &e.mission;
    let mut parts = m.weapons.clone();
    parts.extend(m.equipment.iter().cloned());
    if parts.is_empty() {
        c2_core::text::tr(c2_core::text::Key::MissionsNoGear).into()
    } else {
        parts.join(", ")
    }
}

pub(super) fn status(row: &MissionRow) -> String {
    match &row.lock {
        Some(Lock::EasyFirst) => {
            c2_core::text::tr(c2_core::text::Key::MissionsLockedClearEveryEasyMission).into()
        }
        Some(Lock::Requires(id)) => c2_core::text::trf(
            c2_core::text::Key::MissionsLockedCompleteFirst,
            &[&id.to_uppercase()],
        ),
        None if row.done => records(row),
        None if row.cost > 0 => {
            c2_core::text::trf(c2_core::text::Key::MissionsUnlockPts, &[&row.cost])
        }
        None => c2_core::text::tr(c2_core::text::Key::MissionsFree).into(),
    }
}

/// A completed mission's three records: the best time, the highest score
/// and the longest animal (each only once it has a value).
fn records(row: &MissionRow) -> String {
    let mut parts = Vec::new();
    if row.best > 0 {
        parts.push(c2_core::text::trf(
            c2_core::text::Key::MissionsBest,
            &[&(row.best / 60), &format_args!("{:02}", row.best % 60)],
        ));
    }
    if row.score > 0 {
        parts.push(c2_core::text::trf(
            c2_core::text::Key::MissionsPts,
            &[&row.score],
        ));
    }
    if row.size > 0.0 {
        parts.push(c2_core::text::trf(
            c2_core::text::Key::MissionsM,
            &[&format_args!("{:.1}", row.size)],
        ));
    }
    if parts.is_empty() {
        c2_core::text::tr(c2_core::text::Key::MissionsDone).into()
    } else {
        parts.join("  ")
    }
}

impl Menu {
    /// The tab headers' rectangles: easy, then hard.
    pub(in crate::menu) fn mission_tab(&self, hard: bool) -> Rect {
        if self.is_vanilla_missions() {
            return if hard {
                vanilla_missions::LIST_TAB_HARD
            } else {
                vanilla_missions::LIST_TAB_EASY
            };
        }
        let g = self.geom();
        let at = f32::from(u8::from(hard));
        if g.compact {
            (g.l + at * 246.0, 38.0, 240.0, TOUCH)
        } else {
            (g.main_x() + at * 170.0, 70.0, 160.0, 28.0)
        }
    }

    /// From one row's top to the next's.
    pub(in crate::menu) fn mission_pitch(&self) -> f32 {
        if self.is_vanilla_missions() {
            return vanilla_missions::LIST_ROW_PITCH;
        }
        let g = self.geom();
        if g.compact {
            COMPACT_ROW_H.max(g.touch + ROW_GAP)
        } else {
            ROW_H
        }
    }

    /// The rows that show at once.
    pub(in crate::menu) fn mission_shown(&self) -> usize {
        if self.is_vanilla_missions() {
            return vanilla_missions::LIST_ROWS_VISIBLE;
        }
        let g = self.geom();
        let top = if g.compact { COMPACT_TOP } else { TOP };
        ((g.status_y() - top + ROW_GAP) / self.mission_pitch()) as usize
    }

    /// The rows' area, which a drag scrolls.
    pub(in crate::menu) fn mission_list(&self) -> Rect {
        if self.is_vanilla_missions() {
            return vanilla_missions::list_area();
        }
        let first = self.mission_row_rect(0);
        let h = self.mission_shown() as f32 * self.mission_pitch();
        (first.0, first.1, first.2, h)
    }

    /// The rectangle of the `i`th row shown.
    pub(in crate::menu) fn mission_row_rect(&self, i: usize) -> Rect {
        if self.is_vanilla_missions() {
            return vanilla_missions::list_row_rect(i);
        }
        let g = self.geom();
        let pitch = self.mission_pitch();
        let (x, top, w) = if g.compact {
            (g.l, COMPACT_TOP, g.w - 20.0)
        } else {
            (g.main_x() - 24.0, TOP, 520.0)
        };
        (x, top + i as f32 * pitch, w, pitch - ROW_GAP)
    }

    /// The bar at the rows' right while they don't all show: the track, and
    /// the part of it that is in view.
    pub(in crate::menu) fn mission_scrollbar(
        &self,
        first: usize,
        rows: usize,
    ) -> Option<(Rect, Rect)> {
        let shown = self.mission_shown();
        if rows <= shown {
            return None;
        }
        let list = self.mission_list();
        let w = self.sized(5.0, 10.0);
        let track = (list.0 + list.2 + 8.0, list.1, w, list.3 - ROW_GAP);
        let h = (track.3 * shown as f32 / rows as f32).max(24.0);
        let y = track.1 + (track.3 - h) * first as f32 / (rows - shown) as f32;
        Some((track, (track.0, y, w, h)))
    }

    /// The menu picture ids of mission `e`'s animals, at most three.
    fn mission_pictures(&self, v: &TermView, e: &Entry) -> Vec<usize> {
        let t = &v.term;
        let mut ids = Vec::new();
        for name in e.mission.animals.iter() {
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

    pub(in crate::menu) fn draw_term_missions(&self, out: &mut Vec<Sprite>, v: &TermView) {
        let t = &v.term;
        let Some(m) = t.missions() else { return };
        for (hard, label) in [
            (false, c2_core::text::tr(c2_core::text::Key::MissionsEasy)),
            (true, c2_core::text::tr(c2_core::text::Key::MissionsHard)),
        ] {
            let r = self.mission_tab(hard);
            let on = t.mission_hard() == hard;
            let slot = tab_slot(on, false);
            self.ui_box(out, slot, r, if on { MD() } else { PANEL() }, LINE());
            self.text(
                out,
                r.0 + 12.0,
                self.row_text_y(r, PX, 6.0),
                PX,
                if on { INV() } else { MD() },
                label,
            );
        }
        let rows = t.mission_rows();
        let first = v.missions_scroll.first;
        if let Some((track, thumb)) = self.mission_scrollbar(first, rows.len()) {
            self.ui_scrollbar(out, (track, LINE()), (thumb, MD()));
        }
        let shown = rows.iter().enumerate().skip(first);
        for (n, row) in shown.take(self.mission_shown()) {
            let Some(e) = m.list.get(row.index) else {
                continue;
            };
            let r = self.mission_row_rect(n - first);
            let (name_y, gear_y) = (self.sized(4.0, 6.0), self.sized(24.0, 30.0));
            let focus = n == t.mission_row();
            let (full, colour) = bar(&m.rules, row);
            // The glow of a mission tried and failed: a red frame.
            let frame = if row.failed { colour } else { LINE() };
            let slot = if focus {
                Slot::MissionRowFocus
            } else {
                Slot::MissionRow
            };
            let fill = if focus { FAINT() } else { PANEL() };
            let skinned = self.ui_has(slot);
            self.ui_box(out, slot, r, fill, frame);
            // The failed mission's red frame stays over a skinned row.
            if skinned && row.failed {
                self.term_box(out, r, [0.0; 4], colour);
            }
            // On a skinned focused row everything is in `text_active`'s ink.
            let lit = focus && skinned;
            let dim = if lit {
                INV()
            } else if row.done || row.lock.is_some() {
                LO()
            } else {
                MD()
            };
            let name = match (focus, lit) {
                (true, false) => HI(),
                _ => dim,
            };
            let note = if lit { INV() } else { LO() };
            // The dinosaurs' pictures, greyed once the mission is done.
            let pics = self.mission_pictures(v, e);
            for (k, &id) in pics.iter().enumerate() {
                let at = (r.0 + 8.0 + k as f32 * 54.0, r.1 + 4.0, 50.0, 30.0);
                self.term_picture(out, Some(id), at);
                if row.done {
                    self.fill(out, at, [0.12, 0.12, 0.12, 0.6]);
                }
            }
            let mut tx = r.0 + 10.0 + pics.len() as f32 * 54.0;
            // A horde or a defend: its kind before the name.
            if let Some(kind) = row.kind {
                self.text(out, tx, r.1 + name_y, PX, note, kind);
                tx += self.text_width(PX, kind) + 12.0;
            }
            let st = status(row);
            let st_x = r.0 + r.2 - 12.0 - self.text_width(PX, &st);
            let room = st_x - tx - 12.0;
            self.term_text(out, tx, r.1 + name_y, PX, name, e.mission.label(), room);
            self.text(out, st_x, r.1 + name_y, PX, dim, &st);
            self.term_text(
                out,
                r.0 + 10.0,
                r.1 + gear_y,
                self.text_size(super::draw::SMALL),
                note,
                &gear_line(e),
                r.2 - 20.0,
            );
            let track = (r.0 + 10.0, r.1 + r.3 - 10.0, r.2 - 20.0, 6.0);
            self.ui_fill(out, Slot::BarTrack, track, LINE());
            // Its colour says done or failed, so the fill is not skinned.
            if full {
                self.fill(out, track, colour);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use c2_formats::mission::{DONE_COLOR, FAILED_COLOR};

    fn row(done: bool, failed: bool) -> MissionRow {
        MissionRow {
            index: 0,
            kind: None,
            lock: None,
            cost: 0,
            done,
            failed,
            best: 0,
            score: 0,
            size: 0.0,
        }
    }

    #[test]
    fn a_completed_row_shows_its_three_records_once_they_exist() {
        let mut r = row(true, false);
        assert_eq!(status(&r), "DONE");
        r.best = 75;
        r.score = 3150;
        r.size = 6.25;
        assert_eq!(status(&r), "BEST 1:15  3150 PTS  6.2 M");
        let old = MissionRow {
            score: 0,
            size: 0.0,
            ..r
        };
        assert_eq!(status(&old), "BEST 1:15");
    }

    #[test]
    fn the_bar_is_empty_until_completed_and_failure_glows_red() {
        let rules = MissionRules::default();
        assert!(!bar(&rules, &row(false, false)).0);
        let (full, c) = bar(&rules, &row(true, false));
        assert!(full);
        assert_eq!(c, rgb(DONE_COLOR));
        let (full, c) = bar(&rules, &row(false, true));
        assert!(!full);
        assert_eq!(c, rgb(FAILED_COLOR));
    }

    #[test]
    fn colours_come_from_the_recipe_rules() {
        let rules = MissionRules {
            done_color: 0x00ff80,
            ..MissionRules::default()
        };
        assert_eq!(bar(&rules, &row(true, false)).1, rgb(0x00ff80));
        assert_eq!(rgb(0xff0000), [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_locked_row_names_what_it_waits_for() {
        let mut r = row(false, false);
        r.lock = Some(Lock::Requires("first".into()));
        assert!(status(&r).contains("FIRST"));
        r.lock = None;
        r.cost = 250;
        assert_eq!(status(&r), "UNLOCK 250 PTS");
    }
}
