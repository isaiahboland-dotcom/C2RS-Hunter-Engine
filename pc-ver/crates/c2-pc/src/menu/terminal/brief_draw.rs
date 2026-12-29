//! Drawing the mission briefing (`brief.rs` has its layout): the advanced
//! look's borderless panels, stand and 3D model, or the plain terminal's
//! framed panels and pictures.

use c2_core::dhc::briefing::{Briefing, Tranq};
use c2_core::dhc::terminal::MissionRow;
use c2_core::dhc::Tab;
use c2_core::text::{tr, trf, Key};

use super::super::skin::{hot, Button};
use super::brief::{BriefGeom, BriefText};
use super::draw::{PX, SMALL};
use super::geom::COMPACT_TEXT;
use super::missions::status;
use super::palette::*;
use super::previews::State;
use super::*;
use c2_formats::ui_theme::Slot;

/// The exit points' blue, as the hunt's own map draws them.
const EXIT: [f32; 4] = [0.25, 0.65, 1.0, 1.0];
/// Map cells across.
const CELLS: f32 = c2_formats::map::MAP_SIZE as f32;
/// The smallest exit circle, canvas units.
const CIRCLE_MIN: f32 = 4.0;
/// Most gun pictures at once.
const GUN_PICTURES: usize = 6;

/// The panels' text size and line pitch.
pub(super) fn text_pitch(compact: bool) -> (f32, f32) {
    if compact {
        (COMPACT_TEXT, 23.0)
    } else {
        (SMALL, 16.0)
    }
}

/// Where a rule's text starts, after its dash.
pub(super) fn rule_indent(compact: bool) -> f32 {
    if compact {
        28.0
    } else {
        22.0
    }
}

/// `n` picture boxes over `r`: one fills it, more share it in rows.
fn grid(r: Rect, n: usize) -> Vec<Rect> {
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

impl Menu {
    pub(super) fn draw_brief(&self, out: &mut Vec<Sprite>, v: &TermView) {
        let t = &v.term;
        let (Some(b), Some(row)) = (self.briefing(), t.briefed()) else {
            return;
        };
        let bg = self.brief_geom();
        let advanced = self.advanced_ui();
        let text = self.brief_text(&b, &bg);
        self.brief_title(out, &b, &bg, &row);
        let rules = if advanced {
            Slot::PanelPlain
        } else {
            Slot::Panel
        };
        for (r, slot) in [
            (bg.show, Slot::SpecimenCard),
            (bg.guns, Slot::WeaponCard),
            (bg.map, Slot::MinimapCard),
            (bg.rules, rules),
        ] {
            if self.ui_sprite(out, slot, r, 1.0) {
                continue;
            }
            if advanced {
                self.term_panel(out, r);
            } else {
                self.term_box(out, r, PANEL(), LINE());
            }
        }
        self.brief_dinosaur(out, v, &b, &bg);
        self.brief_guns(out, v, &b, &bg, &text);
        self.brief_map(out, v, &b, &bg, row.index);
        self.brief_rules(out, v, &bg, &text);
        self.brief_buttons(out, v, &bg, &row);
    }

    /// The mission's name (its kind before it), and its state at the right.
    fn brief_title(&self, out: &mut Vec<Sprite>, b: &Briefing, bg: &BriefGeom, row: &MissionRow) {
        let (x, y, w) = bg.title;
        let state = status(row);
        let sw = self.text_width(SMALL, &state);
        let c = if row.lock.is_some() { AMBER() } else { LO() };
        self.text(out, x + w - sw, y + 4.0, SMALL, c, &state);
        let mut at = x;
        if let Some(kind) = b.kind {
            let kind = kind.to_uppercase();
            self.text(out, at, y + 2.0, PX, AMBER(), &kind);
            at += self.text_width(PX, &kind) + 12.0;
        }
        let name = b.title.to_uppercase();
        let room = x + w - sw - 16.0 - at;
        self.term_text(out, at, y + 2.0, PX, HI(), &name, room);
    }

    /// The dinosaur looked at: its model on the stand (drawn after the
    /// sprites, `scene.rs`) or its picture, its name and why it is here.
    fn brief_dinosaur(&self, out: &mut Vec<Sprite>, v: &TermView, b: &Briefing, bg: &BriefGeom) {
        let at = v.term.brief_show();
        let Some(show) = b.shows.get(at) else {
            return self.brief_nothing(out, v, bg);
        };
        let ci = self.brief_item(v, show);
        let pic = ci.and_then(|ci| self.columns[Tab::Targets.index()].pics.get(ci).copied());
        let (r, p) = (bg.model, bg.show);
        let clip = (p.0, p.0 + p.2);
        let state = ci.map_or(State::Failed, |ci| v.previews.state(Tab::Targets, ci));
        if self.advanced_ui() && state != State::Failed {
            self.prep_stand(out, r, clip, 1.0, 1.0, v.term.clock());
        } else {
            // Between the chevrons.
            let side = if b.shows.len() > 1 {
                bg.prev.2 + 6.0
            } else {
                4.0
            };
            let r = (r.0.max(p.0 + side), r.1, 0.0, r.3);
            let r = (r.0, r.1, p.0 + p.2 - side - r.0, r.3);
            self.prep_picture(out, pic.flatten(), r, clip, 1.0);
        }
        let mid = p.0 + p.2 / 2.0;
        let line = |out: &mut Vec<Sprite>, y: f32, px: f32, c, s: &str| {
            let room = p.2 - 16.0;
            let w = self.text_width(px, s).min(room);
            self.term_text(out, mid - w / 2.0, y, px, c, s, room);
        };
        let pitch = self.sized(20.0, 24.0);
        let y = p.1 + p.3 - self.sized(46.0, 58.0);
        line(out, y, PX, DINO(), &show.name.to_uppercase());
        line(out, y + pitch, SMALL, AMBER(), &show.role.label());
        if b.shows.len() > 1 {
            let head = format!("{}/{}", at + 1, b.shows.len());
            line(out, p.1 + 6.0, SMALL, LO(), &head);
            for (r, s, idle, lit) in [
                (bg.prev, "<", Slot::ArrowLeft, Slot::ArrowLeftHover),
                (bg.next, ">", Slot::ArrowRight, Slot::ArrowRightHover),
            ] {
                let on = inside(self.cursor, r);
                if self.ui_fitted(out, if on { lit } else { idle }, r, 1.0) {
                    continue;
                }
                self.term_box(out, r, PANEL(), if on { HI() } else { LINE() });
                let c = if on { HI() } else { MD() };
                let tx = r.0 + (r.2 - self.text_width(PX, s)) / 2.0;
                let ty = r.1 + (r.3 - self.text_size(PX)) / 2.0;
                self.text(out, tx, ty, PX, c, s);
            }
        }
    }

    /// No dinosaur to show, as the mission hides them all: the empty stand
    /// (the advanced look), and a line that says so.
    fn brief_nothing(&self, out: &mut Vec<Sprite>, v: &TermView, bg: &BriefGeom) {
        let p = bg.show;
        if self.advanced_ui() {
            self.prep_stand(out, bg.model, (p.0, p.0 + p.2), 1.0, 1.0, v.term.clock());
        }
        let s = tr(Key::MissionsBriefNoneShown);
        let w = self.text_width(PX, s).min(p.2 - 16.0);
        let y = p.1 + p.3 - self.sized(46.0, 58.0);
        self.term_text(out, p.0 + (p.2 - w) / 2.0, y, PX, LO(), s, p.2 - 16.0);
    }

    /// The guns: their pictures (the advanced look), then each one's name,
    /// rounds and tranquilizer.
    fn brief_guns(
        &self,
        out: &mut Vec<Sprite>,
        v: &TermView,
        b: &Briefing,
        bg: &BriefGeom,
        text: &BriefText,
    ) {
        if let Some(area) = bg.pictures {
            let column = &self.columns[Tab::Arms.index()].pics;
            for (r, gun) in grid(area, b.guns.len()).into_iter().zip(&b.guns) {
                let pic = v.map[Tab::Arms.index()]
                    .get(gun.item)
                    .and_then(|&ci| column.get(ci).copied().flatten());
                self.prep_picture(out, pic, r, (r.0, r.0 + r.2), 1.0);
            }
        }
        let p = bg.guns;
        let (px, pitch) = text_pitch(self.ui.compact);
        let (x, w) = (p.0 + 10.0, p.2 - 20.0);
        let mut y = bg.guns_top() + 6.0;
        self.text(out, x, y, px, LO(), tr(Key::MissionsBriefGuns));
        y += pitch + 3.0;
        let page = v.term.brief_page() % text.gun_pages;
        let shown = b.guns.iter().skip(page * text.guns_per);
        for gun in shown.take(text.guns_per) {
            self.term_text(out, x, y, px, HI(), &gun.name, w);
            let tranq = gun.tranq_label();
            let tw = self.text_width(px, tranq);
            let c = if gun.tranq == Tranq::Off {
                LO()
            } else {
                AMBER()
            };
            self.text(out, x + w - tw, y + pitch, px, c, tranq);
            // Short of room, the figure alone.
            let room = w - tw - 16.0;
            let ammo = match gun.rounds {
                Some(n) if self.text_width(px, &gun.ammo()) > room => n.to_string(),
                _ => gun.ammo(),
            };
            self.term_text(out, x + 8.0, y + pitch, px, MD(), &ammo, room);
            y += 2.0 * pitch + 6.0;
        }
        self.brief_more(out, bg, p, page, text.gun_pages);
    }

    /// The rules, a dash before each.
    fn brief_rules(&self, out: &mut Vec<Sprite>, v: &TermView, bg: &BriefGeom, text: &BriefText) {
        let p = bg.rules;
        let (px, pitch) = text_pitch(self.ui.compact);
        let page = v.term.brief_page() % text.rule_pages;
        let shown = text.rules.iter().enumerate().skip(page * text.rules_per);
        for (n, (i, (line, first))) in shown.take(text.rules_per).enumerate() {
            let y = p.1 + 8.0 + n as f32 * pitch;
            // The goal stands out.
            let c = if i == 0 { HI() } else { MD() };
            if *first {
                self.text(out, p.0 + 8.0, y, px, LO(), "-");
            }
            self.text(out, p.0 + rule_indent(self.ui.compact), y, px, c, line);
        }
        self.brief_more(out, bg, p, page, text.rule_pages);
    }

    /// "MORE 1/2" at a panel's foot, when its text has more pages.
    fn brief_more(&self, out: &mut Vec<Sprite>, bg: &BriefGeom, p: Rect, page: usize, n: usize) {
        if n < 2 {
            return;
        }
        let r = bg.more(p, self.ui.compact);
        let on = inside(self.cursor, r);
        self.ui_rule(out, (r.0 + 1.0, r.1, r.2 - 2.0, 1.0), LINE());
        let s = trf(Key::MissionsBriefMore, &[&(page + 1), &n]);
        let x = r.0 + (r.2 - self.text_width(SMALL, &s)) / 2.0;
        let y = r.1 + (r.3 - self.text_size(SMALL)) / 2.0;
        self.text(out, x, y, SMALL, if on { HI() } else { MD() }, &s);
    }

    /// The map with the start points and the exits at their real sizes.
    fn brief_map(
        &self,
        out: &mut Vec<Sprite>,
        v: &TermView,
        b: &Briefing,
        bg: &BriefGeom,
        index: usize,
    ) {
        let r = bg.map_square();
        let area = v
            .term
            .mission_loadout(index)
            .and_then(|l| v.map[Tab::Area.index()].get(l.area).copied());
        let pic = area.and_then(|ci| v.maps.get(ci));
        let clip = (r.0, r.0 + r.2);
        match pic {
            Some(Some(id)) => self.prep_picture(out, Some(id), r, clip, 1.0),
            // It can't be read: the menu's picture of the area.
            Some(None) => {
                let menu = area.and_then(|ci| self.columns[0].pics.get(ci).copied().flatten());
                self.prep_picture(out, menu, r, clip, 0.5);
            }
            None => self.fill(out, r, [0.0, 0.0, 0.0, 0.5]),
        }
        let k = r.2 / CELLS;
        let point = |c: [f32; 2]| (r.0 + c[0] * k, r.1 + c[1] * k);
        let dot = |out: &mut Vec<Sprite>, (x, y): (f32, f32), side: f32, c| {
            let d = (x - side / 2.0, y - side / 2.0, side, side);
            // Nothing past the picture's edge (a big exit near it).
            if d.0 >= r.0 && d.1 >= r.1 && d.0 + side <= r.0 + r.2 && d.1 + side <= r.1 + r.3 {
                self.fill(out, d, c);
            }
        };
        let shade = [0.0, 0.0, 0.0, 0.8];
        for e in &b.exits {
            let (cx, cy) = point(e.cell);
            let rad = (e.radius * k).max(CIRCLE_MIN);
            for (side, c) in [(3.0, shade), (1.5, EXIT)] {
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
            dot(out, p, 6.0, YELLOW());
        }
        // The legend, over the picture's foot.
        let mut x = r.0 + 6.0;
        let h = self.text_size(SMALL) + 4.0;
        let y = r.1 + r.3 - h;
        let legend = [
            (b.starts.is_empty(), Key::MissionsBriefStartPoint, YELLOW()),
            (b.exits.is_empty(), Key::MissionsBriefExitPoint, EXIT),
        ];
        if legend.iter().any(|l| !l.0) {
            self.fill(out, (r.0, y, r.2, h), [0.0, 0.0, 0.0, 0.6]);
        }
        for (none, key, c) in legend {
            if none {
                continue;
            }
            self.fill(out, (x, y + h / 2.0 - 3.0, 6.0, 6.0), c);
            self.text(out, x + 10.0, y + 2.0, SMALL, c, tr(key));
            x += 24.0 + self.text_width(SMALL, tr(key));
        }
    }

    /// "Go back" and the red "Start mission" (or what must come first),
    /// with a refusal between them.
    fn brief_buttons(&self, out: &mut Vec<Sprite>, v: &TermView, bg: &BriefGeom, row: &MissionRow) {
        let on = inside(self.cursor, bg.back);
        let slot = Button::Neutral.slot(hot(on));
        self.ui_box(out, slot, bg.back, PANEL(), if on { HI() } else { LINE() });
        let (back_key, start_key) = if self.pad_used {
            ("(B)", "(A)")
        } else {
            ("(ESC)", "(ENTER)")
        };
        let c = if on { HI() } else { MD() };
        self.button_label(out, bg.back, tr(Key::MissionsBriefGoBack), back_key, c);
        let label = if row.lock.is_some() {
            tr(Key::MissionsLocked).to_string()
        } else if row.cost > 0 {
            trf(Key::MissionsUnlockPts, &[&row.cost])
        } else {
            tr(Key::MissionsBriefStart).to_string()
        };
        self.prep_button(out, bg.start, row.lock.is_none(), &label, start_key);
        if let Some(n) = v.term.notice {
            let x = bg.back.0 + bg.back.2 + 12.0;
            let room = bg.start.0 - 12.0 - x;
            let s = format!("! {}", n.text());
            let y = bg.back.1 + (bg.back.3 - self.text_size(SMALL)) / 2.0;
            self.term_text(out, x, y, SMALL, AMBER(), &s, room);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gun_pictures_share_their_box() {
        let r = (10.0, 20.0, 200.0, 100.0);
        assert!(grid(r, 0).is_empty());
        assert_eq!(grid(r, 1), [(12.0, 22.0, 196.0, 96.0)]);
        for n in 2..=8 {
            let g = grid(r, n);
            assert_eq!(g.len(), n.min(GUN_PICTURES));
            for b in g {
                assert!(b.0 >= r.0 && b.0 + b.2 <= r.0 + r.2);
                assert!(b.1 >= r.1 && b.1 + b.3 <= r.1 + r.3);
            }
        }
    }
}
