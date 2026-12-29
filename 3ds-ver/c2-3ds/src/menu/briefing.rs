//! A mission's briefing on the 3DS, between the Missions list and its hunt.
//! The top screen shows the guns' pictures, one of the mission's dinosaurs
//! and the map with the start and exit points; the bottom screen lists each
//! gun's rounds and tranquilizers and the rules, over its touch buttons.
//! Places and lines are `briefing_view`; choosing, unlocking and starting
//! stay in `missions`.

use c2_core::dhc::briefing::{Briefing, Darts};
use c2_core::text::{tr, trf, Key};
use c2_vfs::Vfs;

use super::briefing_view::{self as bv, Tap, Tone};
use super::missions::Screen;
use super::missions_view::{self as mv, RowView};
use super::{Keys, Menu};
use crate::dhc_look::*;
use crate::draw2d::{Canvas, Rgba};
use crate::gpu::{Gpu, Texture};
use crate::hunt::Setup;
use crate::ui::load;

/// The points on the map: the hunt map's colours.
const START_INK: Rgba = [255, 217, 64, 255];
const EXIT_INK: Rgba = [64, 166, 255, 255];
const START_FILL: Rgba = [158, 32, 34, 255];
const WHITE: Rgba = [255; 4];

/// The pictures that stay while the briefing is open.
struct Pictures {
    guns: Vec<Option<Texture>>,
    map: Option<Texture>,
}

/// The open briefing, of the list's focused mission.
pub(super) struct Open {
    text: Briefing,
    lines: Vec<(Tone, String)>,
    /// The dinosaur shown, a place in `text.shows`.
    show: usize,
    page: usize,
    pictures: Option<Pictures>,
}

impl Menu {
    pub(super) fn open_briefing(&mut self, row: &RowView) {
        let darts = if self.save.options.tranq == 0 {
            Darts::Off
        } else if self.half_tranq() {
            Darts::Half
        } else {
            Darts::Full
        };
        let facts = self.rules.gun_facts();
        let text = Briefing::new(&self.missions, row.index, &self.term.cat, darts, &|k| {
            facts.get(k).copied().unwrap_or_default()
        });
        let (Some(text), Some(s)) = (text, self.mission_screen.as_deref_mut()) else {
            return;
        };
        s.brief = Some(Open {
            lines: bv::lines(&text),
            text,
            show: 0,
            page: 0,
            pictures: None,
        });
    }

    /// The picture of the dinosaur shown, while the briefing is open.
    pub(super) fn briefing_pic(&self) -> Option<String> {
        let b = self.mission_screen.as_deref()?.brief.as_ref()?;
        let item = b.text.shows.get(b.show).and_then(|s| s.item);
        let pic = item.and_then(|k| self.dinos.get(k));
        Some(pic.map(|d| d.1.pic_path.clone()).unwrap_or_default())
    }

    /// Loads the guns' pictures and the map once per briefing.
    pub(super) fn briefing_sync(&mut self, vfs: &Vfs, row: Option<&RowView>) {
        let area = row
            .and_then(|r| self.missions.loadout(r.index, &self.term.cat))
            .and_then(|l| self.areas.get(l.area))
            .map(|a| a.0.clone());
        let (weapons, screen) = (&self.weapons, self.mission_screen.as_deref_mut());
        let Some(b) = screen.and_then(|s| s.brief.as_mut()) else {
            return;
        };
        if b.pictures.is_none() {
            b.pictures = Some(Pictures {
                guns: b
                    .text
                    .guns
                    .iter()
                    .take(bv::GUN_PICTURES)
                    .map(|g| load(vfs, &weapons.get(g.item)?.pic_path))
                    .collect(),
                map: area.and_then(|a| load(vfs, &format!("C2RS/{a}/MAP.TX"))),
            });
        }
    }

    /// One frame of the briefing's input. A started mission is returned.
    pub(super) fn briefing_input(
        &mut self,
        row: Option<RowView>,
        k: Keys,
        tap: Option<(f32, f32)>,
    ) -> Option<Setup> {
        let s = self.mission_screen.as_deref_mut()?;
        let b = s.brief.as_mut()?;
        let shows = b.text.shows.len().max(1);
        let pages = bv::pages(b.lines.len()).1;
        let tapped = tap.and_then(|(x, y)| bv::hit(x, y, shows, pages));
        if k.left || tapped == Some(Tap::Prev) {
            b.show = (b.show + shows - 1) % shows;
        }
        if k.right || tapped == Some(Tap::Next) {
            b.show = (b.show + 1) % shows;
        }
        if k.up {
            b.page = (b.page + pages - 1) % pages;
        }
        if k.down || tapped == Some(Tap::More) {
            b.page = (b.page + 1) % pages;
        }
        if k.b || k.l || tapped == Some(Tap::Back) {
            s.brief = None;
            return None;
        }
        if k.a || tapped == Some(Tap::Start) {
            return self.choose_mission(&row?);
        }
        None
    }

    pub(super) fn briefing_top(&self, c: &mut Canvas, gpu: &mut Gpu, s: &Screen, row: &RowView) {
        let Some(b) = s.brief.as_ref() else { return };
        let title = mv::fit(&mv::titled(row).to_uppercase(), bv::TITLE_CHARS);
        c.text(gpu, 4.0, 4.0, 1.0, HI(), &title);
        let guns = b.pictures.as_ref().map_or(&[][..], |p| &p.guns);
        for (i, (g, t)) in b.text.guns.iter().zip(guns).enumerate() {
            let (r, named) = bv::gun_pic(i, guns.len());
            picture(c, gpu, t.as_ref(), r);
            if named {
                let name = mv::fit(&g.name.to_uppercase(), bv::SIDE_CHARS);
                let (x, y) = (bv::GUN_PICS[0] + bv::GUN_PICS[2] / 2.0, r[1] + r[3] + 4.0);
                c.text_c(gpu, x, y, 1.0, MD(), &name);
            }
        }
        if let Some(show) = b.text.shows.get(b.show) {
            let r = bv::SHOW;
            let x = r[0] + r[2] / 2.0;
            let n = b.text.shows.len();
            if n > 1 {
                let count = format!("{}/{n}", b.show + 1);
                c.text_c(gpu, x, bv::SHOW_COUNT_Y, 1.0, LO(), &count);
            }
            picture(c, gpu, s.pic.as_ref().and_then(|(_, t)| t.as_ref()), r);
            let lines = mv::wrap(&show.name.to_uppercase(), bv::SHOW_CHARS);
            let name = lines.iter().take(2).map(|l| (HI(), l));
            let role = mv::wrap(&show.role.label(), bv::SHOW_CHARS);
            let role = role.iter().take(4).map(|l| (AMBER, l));
            for (i, (ink, l)) in name.chain(role).enumerate() {
                let y = bv::SHOW_NAME_Y + i as f32 * 12.0;
                c.text_c(gpu, x, y, 1.0, ink, l);
            }
        }
        self.briefing_map(c, gpu, b);
        let (status, ink) = super::missions::status(row);
        for (i, l) in mv::wrap(&status, bv::SIDE_CHARS).iter().take(4).enumerate() {
            let y = bv::STATUS_Y + i as f32 * 12.0;
            c.text(gpu, bv::MAP[0], y, 1.0, ink, l);
        }
    }

    /// The map with the start points and the exits at their real sizes.
    fn briefing_map(&self, c: &mut Canvas, gpu: &mut Gpu, b: &Open) {
        let m = bv::MAP;
        frame(c, grown(m), BG(), LINE());
        c.flush(gpu);
        if let Some(t) = b.pictures.as_ref().and_then(|p| p.map.as_ref()) {
            c.image(gpu, t, m, [0.0, 0.0, 1.0, 1.0], WHITE);
        }
        for e in &b.text.exits {
            let ((x, y), r) = (bv::on_map(e.cell), bv::exit_radius(e.radius));
            for i in 0..32 {
                let a = i as f32 / 32.0 * std::f32::consts::TAU;
                let (px, py) = (x + a.cos() * r, y + a.sin() * r);
                if crate::draw2d::inside(m, px, py) {
                    c.rect([px - 1.0, py - 1.0, 2.0, 2.0], EXIT_INK);
                }
            }
        }
        for &s in &b.text.starts {
            let (x, y) = bv::on_map(s);
            c.rect([x - 3.0, y - 3.0, 6.0, 6.0], [0, 0, 0, 255]);
            c.rect([x - 2.0, y - 2.0, 4.0, 4.0], START_INK);
        }
        let mut y = bv::LEGEND_Y;
        for (none, key, ink) in [
            (
                b.text.starts.is_empty(),
                Key::MissionsBriefStartPoint,
                START_INK,
            ),
            (
                b.text.exits.is_empty(),
                Key::MissionsBriefExitPoint,
                EXIT_INK,
            ),
        ] {
            if !none {
                c.rect([m[0], y + 1.0, 6.0, 6.0], ink);
                c.flush(gpu);
                c.text(gpu, m[0] + 12.0, y, 1.0, ink, tr(key));
                y += 12.0;
            }
        }
    }

    pub(super) fn briefing_bottom(&self, c: &mut Canvas, gpu: &mut Gpu, s: &Screen, row: &RowView) {
        let Some(b) = s.brief.as_ref() else { return };
        let (per, pages) = bv::pages(b.lines.len());
        for (i, (tone, l)) in b.lines.iter().skip(b.page * per).take(per).enumerate() {
            let y = bv::LINE_TOP + i as f32 * bv::LINE_PITCH;
            let ink = if *tone == Tone::Strong { HI() } else { MD() };
            c.text(gpu, bv::LINE_X, y, 1.0, ink, l);
        }
        let mut button = |r: [f32; 4], fill: Rgba, line: Rgba, ink: Rgba, label: &str| {
            frame(c, r, fill, line);
            c.flush(gpu);
            let label = mv::fit(label, (r[2] / 8.0) as usize);
            let y = r[1] + (r[3] - 8.0) / 2.0;
            c.text_c(gpu, r[0] + r[2] / 2.0, y, 1.0, ink, &label);
        };
        if pages > 1 {
            let label = trf(Key::MissionsBriefMore, &[&(b.page + 1), &pages]);
            button(bv::MORE, PANEL(), LINE(), HI(), &label);
        }
        button(bv::BACK, PANEL(), MD(), HI(), tr(Key::MissionsBriefGoBack));
        if b.text.shows.len() > 1 {
            button(bv::PREV, PANEL(), MD(), HI(), "<");
            button(bv::NEXT, PANEL(), MD(), HI(), ">");
        }
        if row.lock.is_some() {
            button(bv::START, PANEL(), LINE(), LO(), tr(Key::MissionsLocked));
        } else if row.cost > 0 {
            let label = trf(Key::MissionsUnlockPts, &[&row.cost]);
            button(bv::START, START_FILL, RED, WHITE, &label);
        } else {
            let label = tr(Key::MissionsBriefStart);
            button(bv::START, START_FILL, RED, WHITE, label);
        }
        let (ink, text) = match &s.notice {
            Some(n) => (AMBER, n.as_str()),
            None => (LO(), tr(Key::MissionsBriefHintConsole)),
        };
        c.text_c(gpu, 160.0, bv::MESSAGE_Y, 1.0, ink, text);
    }
}

fn grown(r: [f32; 4]) -> [f32; 4] {
    [r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0]
}

/// A menu picture (its texture's top 0.58), or an empty frame.
fn picture(c: &mut Canvas, gpu: &mut Gpu, t: Option<&Texture>, r: [f32; 4]) {
    frame(c, grown(r), PANEL(), LINE());
    c.flush(gpu);
    if let Some(t) = t {
        c.image(gpu, t, r, [0.0, 0.0, 1.0, 0.58], WHITE);
    }
}
