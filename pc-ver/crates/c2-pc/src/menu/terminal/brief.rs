//! The mission briefing on PC and Android: where its parts go, what it
//! reads (the map picture, the 3D model of the dinosaur looked at) and its
//! pointer targets. What it says is `c2_core::dhc::briefing`; `brief_draw.rs`
//! draws it.
//!
//! With the Advanced DHC OS UI on it looks like a stage of the hunt menu
//! without its carousel: the guns at the left, the dinosaur's own model on
//! its stand in the middle, the map over the rules at the right. Otherwise
//! (the plain terminal, and the original menu's Missions) it is two framed
//! panels with the menu pictures. Either way "Go back" is at the bottom left
//! and the red "Start mission" at the bottom right, finger sized when the
//! sizes are compact.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use c2_core::dhc::briefing::{Briefing, Extra, GunFacts, Show};
use c2_core::dhc::terminal::Screen as TScreen;
use c2_core::dhc::Tab;

use super::brief_draw::{rule_indent, text_pitch};
use super::geom::{Geom, PRIMARY, TOUCH};
use super::previews::{Source, State};
use super::*;

/// The map picture's side, pixels (`c2_formats::overview::SIZE`).
const MAP_PX: u32 = c2_formats::overview::SIZE as u32;
const GAP: f32 = 10.0;

/// Where the briefing's parts go, in canvas units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BriefGeom {
    /// The mission's name.
    pub title: (f32, f32, f32),
    /// The dinosaur: its panel, and the box its model or picture is in.
    pub show: Rect,
    pub model: Rect,
    /// The guns' panel, and the part their pictures take (none in the
    /// plain layout).
    pub guns: Rect,
    pub pictures: Option<Rect>,
    pub map: Rect,
    pub rules: Rect,
    pub prev: Rect,
    pub next: Rect,
    pub back: Rect,
    pub start: Rect,
}

impl BriefGeom {
    pub(super) fn new(g: Geom, advanced: bool) -> Self {
        // Compact, the two buttons take the status bar's place.
        let (top, foot, button_h) = if g.compact {
            (66.0, 518.0, PRIMARY)
        } else {
            (72.0, 480.0, 64.0)
        };
        let h = foot - top;
        let button_y = foot + 6.0;
        let button_w = 230.0;
        let (side, mid) = if advanced {
            let side = (g.w * 0.29).clamp(220.0, 330.0);
            (side, g.w - 2.0 * side - 2.0 * GAP)
        } else {
            let side = (g.w - GAP) / 2.0;
            (side, side)
        };
        let right = g.right() - side;
        let share: f32 = if g.compact { 0.44 } else { 0.46 };
        let map_h = (h * share).min(side);
        let map = (right, top, side, map_h);
        let rules = (right, top + map_h + GAP, side, h - map_h - GAP);
        let (show, guns, pictures) = if advanced {
            let guns = (g.l, top, side, h);
            (
                (g.l + side + GAP, top, mid, h),
                guns,
                Some((g.l + 8.0, top + 8.0, side - 16.0, h * 0.34)),
            )
        } else {
            let show = (g.l, top, mid, map_h);
            (show, (g.l, rules.1, mid, rules.3), None)
        };
        // Under the model: the name, what it is there for, the status.
        let labels = if g.compact { 78.0 } else { 58.0 };
        let model = (show.0, show.1 + 8.0, show.2, show.3 - labels - 8.0);
        let model = if advanced {
            let w = model.2.min(model.3 / 0.75);
            let mh = w * 0.75;
            (
                model.0 + (model.2 - w) / 2.0,
                model.1 + (model.3 - mh) / 2.0,
                w,
                mh,
            )
        } else {
            // Under the "1/3".
            let head = if g.compact { 24.0 } else { 16.0 };
            (model.0, model.1 + head, model.2, model.3 - head)
        };
        let (cw, ch) = if g.compact {
            (TOUCH, PRIMARY)
        } else {
            (26.0, 52.0)
        };
        let cy = show.1 + (show.3 - labels - ch) / 2.0;
        // Room for the longest translation at the compact text size.
        let start_w = if g.compact { button_w + 30.0 } else { button_w };
        BriefGeom {
            title: (g.l, top - 28.0, g.w),
            show,
            model,
            guns,
            pictures,
            map,
            rules,
            prev: (show.0 + 2.0, cy, cw, ch),
            next: (show.0 + show.2 - cw - 2.0, cy, cw, ch),
            back: (g.l, button_y, button_w, button_h),
            start: (g.right() - start_w, button_y, start_w, button_h),
        }
    }

    /// The map picture: a square in the middle of its panel.
    pub(super) fn map_square(&self) -> Rect {
        let m = self.map;
        let side = m.2.min(m.3) - 8.0;
        (
            m.0 + (m.2 - side) / 2.0,
            m.1 + (m.3 - side) / 2.0,
            side,
            side,
        )
    }

    /// Where the guns' list starts in its panel, under the pictures.
    pub(super) fn guns_top(&self) -> f32 {
        self.pictures.map_or(self.guns.1, |p| p.1 + p.3)
    }

    /// The foot of a text panel: tapped for its next page.
    pub(super) fn more(&self, panel: Rect, compact: bool) -> Rect {
        let h = if compact { 40.0 } else { 20.0 };
        (panel.0, panel.1 + panel.3 - h, panel.2, h)
    }
}

/// The areas' map pictures, read on a worker thread the first time each is
/// asked for and kept.
#[derive(Default)]
pub(in crate::menu) struct MapPictures {
    /// By the area column's item: the picture, or none if it can't be read.
    done: Vec<(usize, Option<usize>)>,
    build: Option<(usize, Receiver<Option<Vec<u8>>>)>,
}

impl MapPictures {
    /// Area `item`'s picture: none while it is not read yet, `Some(None)`
    /// when it can't be.
    pub(super) fn get(&self, item: usize) -> Option<Option<usize>> {
        self.done.iter().find(|d| d.0 == item).map(|d| d.1)
    }

    /// Takes in a finished picture and asks for area `item`'s (`path`);
    /// `inline` reads it at once (a screenshot takes one frame).
    fn update(&mut self, hud: &mut Hud, gpu: &Gpu, item: usize, path: &Path, inline: bool) {
        if let Some((at, rx)) = &self.build {
            let got = match rx.try_recv() {
                Ok(px) => px,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => None,
            };
            let at = *at;
            self.build = None;
            self.keep(hud, gpu, at, got);
        }
        if self.get(item).is_some() {
            return;
        }
        if inline {
            let px = overview(path);
            self.keep(hud, gpu, item, px);
            return;
        }
        let (tx, rx) = mpsc::channel();
        let path = path.to_path_buf();
        let spawned = std::thread::Builder::new()
            .name("briefing-map".into())
            .spawn(move || {
                let _ = tx.send(overview(&path));
            });
        match spawned {
            Ok(_) => self.build = Some((item, rx)),
            Err(e) => {
                tracing::warn!("map picture worker: {e}");
                self.done.push((item, None));
            }
        }
    }

    fn keep(&mut self, hud: &mut Hud, gpu: &Gpu, item: usize, px: Option<Vec<u8>>) {
        let id = px.map(|px| hud.add_image_filtered(gpu, MAP_PX, MAP_PX, &px, true));
        self.done.push((item, id));
    }
}

/// The map's overview, the picture the hunt's own map shows (none: a file
/// can't be read; logged).
fn overview(map: &Path) -> Option<Vec<u8>> {
    let read = || -> anyhow::Result<_> {
        let rsc = crate::area_view::sibling(map, "rsc")?;
        let m = c2_formats::map::parse(&std::fs::read(map)?)?;
        let r = c2_formats::rsc::parse(&std::fs::read(&rsc)?)?;
        let px = c2_formats::overview::image(&m, &r);
        Ok(c2_core::color::image_to_rgba8(&px, false))
    };
    read()
        .map_err(|e| tracing::warn!("{}: {e:#}", map.display()))
        .ok()
}

/// The text of a briefing as its panels show it, split into pages.
pub(super) struct BriefText {
    /// Guns to a page, and pages of them.
    pub guns_per: usize,
    pub gun_pages: usize,
    /// The rules' lines (each with whether it starts a rule), lines to a
    /// page and pages of them.
    pub rules: Vec<(String, bool)>,
    pub rules_per: usize,
    pub rule_pages: usize,
}

/// Rows of `pitch` that fit `room`, and the pages `n` rows need: when they
/// don't all fit, the `more` line at the foot takes some of the room.
pub(super) fn pages(n: usize, room: f32, pitch: f32, more: f32) -> (usize, usize) {
    let fit = |room: f32| ((room / pitch) as usize).max(1);
    if n <= fit(room) {
        return (fit(room), 1);
    }
    let per = fit(room - more);
    (per, n.div_ceil(per))
}

impl Menu {
    /// Whether a mission's briefing shows.
    pub(super) fn brief_shown(&self) -> bool {
        self.screen == Screen::Terminal
            && self
                .term
                .as_ref()
                .is_some_and(|v| v.term.screen == TScreen::Briefing)
    }

    pub(super) fn brief_geom(&self) -> BriefGeom {
        BriefGeom::new(self.geom(), self.advanced_ui())
    }

    /// What the open briefing says.
    pub(in crate::menu) fn briefing(&self) -> Option<Briefing> {
        let v = self.term.as_ref()?;
        // As `hunt_view::new_hunt` splits a mission's loads.
        v.term.briefing(self.pc.splits_ammo(), &|k| {
            let arm = v.map[Tab::Arms.index()]
                .get(k)
                .and_then(|&ci| self.specimens.arms.get(ci));
            arm.map_or(GunFacts::default(), |a| GunFacts { rounds: a.rounds })
        })
    }

    pub(super) fn brief_text(&self, b: &Briefing, bg: &BriefGeom) -> BriefText {
        let (px, pitch) = text_pitch(self.ui.compact);
        let more = bg.more(bg.rules, self.ui.compact).3;
        let (guns_per, gun_pages) = pages(
            b.guns.len(),
            bg.guns.1 + bg.guns.3 - bg.guns_top() - 28.0,
            2.0 * pitch + 6.0,
            more,
        );
        let mut rules = Vec::new();
        for r in &b.rules {
            let lines = wrap(
                &self.hud,
                px,
                bg.rules.2 - rule_indent(self.ui.compact) - 6.0,
                std::slice::from_ref(r),
            );
            rules.extend(lines.into_iter().enumerate().map(|(i, l)| (l, i == 0)));
        }
        let (rules_per, rule_pages) = pages(rules.len(), bg.rules.3 - 10.0, pitch, more);
        BriefText {
            guns_per,
            gun_pages,
            rules,
            rules_per,
            rule_pages,
        }
    }

    /// The briefing's pointer targets.
    pub(super) fn brief_hits(&self) -> Vec<(Rect, Hit)> {
        if self.is_vanilla_missions() && self.vanilla.opt_blurred.is_some() {
            return self.vanilla_brief_hits();
        }
        let bg = self.brief_geom();
        let mut out = vec![(bg.back, Hit::Back), (bg.start, Hit::Deploy)];
        let Some(b) = self.briefing() else { return out };
        if b.shows.len() > 1 {
            out.extend([(bg.prev, Hit::BriefPrev), (bg.next, Hit::BriefNext)]);
        }
        let t = self.brief_text(&b, &bg);
        for (panel, n) in [(bg.guns, t.gun_pages), (bg.rules, t.rule_pages)] {
            if n > 1 {
                out.push((bg.more(panel, self.ui.compact), Hit::BriefMore));
            }
        }
        out
    }

    /// Tells a briefing just opened which other animals its hunt may bring.
    pub(super) fn find_brief_extra(&mut self) {
        let Some(v) = &self.term else { return };
        let Some(index) = v.term.brief_wants_extra() else {
            return;
        };
        let extra = self.brief_extra(index);
        if let Some(v) = &mut self.term {
            v.term.set_brief_extra(extra);
        }
    }

    /// The animals mission `index`'s hunt may bring that it does not list,
    /// by the names the menu has for them. The hunt is the one
    /// `Menu::start_mission` starts.
    fn brief_extra(&self, index: usize) -> Vec<Extra> {
        let hunt = self.term.as_ref().and_then(|v| {
            let l = v.term.mission_loadout(index)?;
            let plan = v.term.missions()?.plan(index)?;
            let at = *v.map[Tab::Area.index()].get(l.area)?;
            let picked: Bits = l
                .animals
                .iter()
                .filter_map(|&k| v.map[Tab::Targets.index()].get(k).copied())
                .collect();
            Some((self.areas.get(at)?, l.time, picked, plan))
        });
        let Some((map, time, picked, plan)) = hunt else {
            return Vec::new();
        };
        let time = crate::instance_rules::get().allowed_time(time);
        let time = [TimeOfDay::Dusk, TimeOfDay::Day, TimeOfDay::Night][time.min(2)];
        let targets = crate::menu::roster::hunt_targets(&self.animals.bits, &picked);
        let unpicked = self.pc.secret_dinos > 0;
        let found = crate::hunt_view::strays::strays(map, time, targets, unpicked, &plan);
        let names = &self.columns[Tab::Targets.index()].names;
        found
            .unwrap_or_else(|e| {
                tracing::warn!("the briefing shows the mission's own animals only: {e:#}");
                Vec::new()
            })
            .into_iter()
            .map(|s| {
                let bit = s.call.and_then(|b| usize::try_from(b).ok());
                let row = self.animals.bits.iter().position(|&b| Some(b) == bit);
                Extra {
                    name: row.and_then(|r| names.get(r)).unwrap_or(&s.name).clone(),
                    own: s.name,
                }
            })
            .collect()
    }

    /// The column item of a dinosaur shown. One the hunt setup does not
    /// offer is found by its name (none: the game's lists lack it).
    pub(super) fn brief_item(&self, v: &TermView, s: &Show) -> Option<usize> {
        let column = Tab::Targets.index();
        match s.item {
            Some(k) => v.map[column].get(k).copied(),
            None => {
                let names = &self.columns[column].names;
                let named = |n: &String| n.trim().eq_ignore_ascii_case(s.name.trim());
                names.iter().position(named)
            }
        }
    }

    /// The column item of the dinosaur looked at.
    fn brief_animal(&self, v: &TermView) -> Option<usize> {
        let b = self.briefing()?;
        self.brief_item(v, b.shows.get(v.term.brief_show())?)
    }

    /// Keeps the briefing's map picture and 3D model coming, and the text's
    /// pages known. Off the briefing nothing is previewed.
    pub(super) fn update_brief(&mut self, gpu: &Gpu, dt: f32) {
        self.find_brief_extra();
        let mut want: Vec<(Tab, usize, Source)> = Vec::new();
        let mut live = None;
        let mut map: Option<(usize, PathBuf)> = None;
        let mut page_count = 1;
        if let (Some(b), Some(v)) = (self.briefing(), &self.term) {
            page_count = if self.is_vanilla_missions() && self.vanilla.opt_blurred.is_some() {
                self.vanilla_brief_page_count(&b)
            } else {
                let bg = self.brief_geom();
                let text = self.brief_text(&b, &bg);
                text.gun_pages.max(text.rule_pages)
            };
            let area = v
                .term
                .briefed()
                .and_then(|r| v.term.mission_loadout(r.index))
                .and_then(|l| v.map[Tab::Area.index()].get(l.area).copied());
            map = area.and_then(|ci| Some((ci, self.areas.get(ci)?.clone())));
            if self.advanced_ui() {
                live = self.brief_animal(v);
                // The one looked at first, then the ones after it.
                let at = v.term.brief_show().min(b.shows.len());
                let (before, after) = b.shows.split_at(at);
                let others = after
                    .iter()
                    .chain(before)
                    .filter_map(|s| self.brief_item(v, s));
                for ci in live.into_iter().chain(others).take(6) {
                    let path = self.specimens.model_path(&self.huntdat, ci);
                    want.extend(path.map(|p| (Tab::Targets, ci, Source::Animal(p))));
                }
            }
        }
        let Some(v) = &mut self.term else { return };
        v.previews.update(gpu, dt, &want, live);
        v.term.set_brief_pages(page_count);
        if let Some((ci, path)) = map {
            let inline = v.previews.inline;
            v.maps.update(&mut self.hud, gpu, ci, &path, inline);
        }
    }

    /// The dinosaur's 3D model to draw over the sprites, as
    /// `Menu::prep_view_rects` lists a carousel's (none: not built, not the
    /// advanced look, or the unlock question is over it).
    pub(super) fn brief_view(&self) -> Option<super::prep_draw::PrepView> {
        let v = self.term.as_ref()?;
        if !self.brief_shown() || !self.advanced_ui() || v.term.unlock_ask().is_some() {
            return None;
        }
        let ci = self.brief_animal(v)?;
        if v.previews.state(Tab::Targets, ci) != State::Ready {
            return None;
        }
        let (s, ox, oy) = self.canvas();
        let bg = self.brief_geom();
        let (r, p) = (bg.model, bg.show);
        Some((
            Tab::Targets,
            ci,
            (ox + r.0 * s, oy + r.1 * s, r.2 * s, r.3 * s),
            (ox + p.0 * s, ox + (p.0 + p.2) * s),
            1.0,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::super::geom::DESIGN_W;
    use super::*;

    fn apart(a: Rect, b: Rect) -> bool {
        a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1
    }

    #[test]
    fn the_panels_and_buttons_are_apart_and_on_the_canvas() {
        for win in [CW, 960.0, 1330.0, 1600.0] {
            for compact in [false, true] {
                for advanced in [false, true] {
                    let g = Geom::for_width(win).sized(compact);
                    let b = BriefGeom::new(g, advanced);
                    let all = [b.show, b.guns, b.map, b.rules, b.back, b.start];
                    for (i, &r) in all.iter().enumerate() {
                        assert!(r.0 >= g.l - 0.1 && r.0 + r.2 <= g.right() + 0.1, "{r:?}");
                        assert!(r.1 >= 34.0 && r.1 + r.3 <= CH, "{r:?}");
                        assert!(r.2 > 0.0 && r.3 > 0.0, "{r:?}");
                        for &o in &all[i + 1..] {
                            assert!(apart(r, o), "{win} {compact} {advanced}: {r:?} {o:?}");
                        }
                    }
                    // The normal status bar stays clear.
                    assert!(compact || b.start.1 + b.start.3 <= 568.0);
                    assert!(b.back.0 < b.start.0);
                    let m = b.map_square();
                    assert!((m.2 - m.3).abs() < 0.01 && m.2 > 150.0, "{m:?}");
                }
            }
        }
    }

    #[test]
    fn compact_buttons_are_finger_sized() {
        let g = Geom::for_width(1330.0).sized(true);
        for advanced in [false, true] {
            let b = BriefGeom::new(g, advanced);
            for r in [b.back, b.start, b.prev, b.next] {
                assert!(r.2 >= TOUCH && r.3 >= TOUCH, "{r:?}");
            }
            assert!(b.start.3 >= PRIMARY);
        }
    }

    #[test]
    fn the_design_width_gives_the_advanced_layout_three_columns() {
        let g = Geom::for_width(CW);
        assert_eq!(g.w, DESIGN_W);
        let b = BriefGeom::new(g, true);
        assert!(b.guns.0 < b.show.0 && b.show.0 < b.map.0);
        assert_eq!(b.map.0, b.rules.0);
        assert!(b.pictures.is_some());
        // The plain one has two, without the guns' pictures.
        let p = BriefGeom::new(g, false);
        assert_eq!((p.show.0, p.map.0), (p.guns.0, p.rules.0));
        assert!(p.pictures.is_none());
    }

    #[test]
    fn text_that_does_not_fit_is_split_into_pages() {
        assert_eq!(pages(5, 100.0, 20.0, 20.0), (5, 1));
        assert_eq!(pages(6, 100.0, 20.0, 20.0), (4, 2));
        assert_eq!(pages(0, 100.0, 20.0, 20.0).1, 1);
        // Too little room still shows a row at a time.
        assert_eq!(pages(3, 10.0, 20.0, 20.0), (1, 3));
    }
}
