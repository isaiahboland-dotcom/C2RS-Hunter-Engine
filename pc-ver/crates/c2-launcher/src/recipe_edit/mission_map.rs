//! The mission editor's map: the mission's area with its points and cells
//! drawn over the picture ([`super::world`]). A click sets what the chosen
//! tool names ([`super::mission_place`]); a drag pans, and Ctrl+scroll or a
//! pinch zooms.
//!
//! One mission's map is shown at a time. It alone owns the picture: the
//! picture is read for that mission's area and no other, so two open maps
//! cannot take each other's read.

use c2_core::text::{tr, trf, Key};
use c2_mods::mission::kind::{Boss, Kind, Shape};
use c2_mods::mission::Mission;
use c2_mods::world::World;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Vec2};

use super::instance::Extras;
use super::mission_kind::{kind_of, species_combo, ZONE_DEFAULT};
use super::mission_place::{self as place, is_circle, Put, Selection};
use super::mission_points as points;
use super::world::State;
use super::world_edit::{self as edit, View};
use super::world_map::{map_square, paint_picture, EXIT, START};
use crate::jobs::balance::Instance;
use crate::jobs::Handle;
use crate::theme;

const REACH: f32 = 9.0;
const MAX_SIDE: f32 = 480.0;
/// The zoom range: the whole map up to eight times it.
const ZOOM: (f32, f32) = (1.0, 8.0);
const PIN: Color32 = Color32::from_rgb(255, 160, 60);
const SPAWN: Color32 = Color32::from_rgb(200, 130, 240);

/// The mission map's state across frames.
pub(super) struct Map {
    /// The picture, and its read.
    pub(super) state: State,
    /// The index of the mission whose map is shown.
    owner: Option<usize>,
    /// How many missions there were when the owner was taken: a change
    /// moves the indices, so the owner is forgotten.
    count: usize,
    sel: Selection,
    zoom: f32,
    /// The picture's top left, from the map's top left, in points.
    pan: Vec2,
}

impl Default for Map {
    fn default() -> Self {
        Self {
            state: State::default(),
            owner: None,
            count: 0,
            sel: Selection::default(),
            zoom: ZOOM.0,
            pan: Vec2::ZERO,
        }
    }
}

impl Map {
    /// The mission whose map is shown, by its index.
    #[cfg(test)]
    pub(super) fn owner(&self) -> Option<usize> {
        self.owner
    }

    /// Shows mission `k`'s map, in place of another's.
    pub(super) fn own(&mut self, k: usize) {
        self.owner = Some(k);
        self.sel = Selection::default();
        self.fit();
    }

    /// Gives mission `k` the map when no mission has it, and reports whether
    /// the map is now that mission's.
    pub(super) fn claim(&mut self, k: usize) -> bool {
        if self.owner.is_none() {
            self.own(k);
        }
        self.owner == Some(k)
    }

    /// Forgets the owner when the list's length changed, since the indices
    /// have moved.
    pub(super) fn follow(&mut self, missions: usize) {
        if self.count != missions {
            self.count = missions;
            self.owner = None;
            self.sel = Selection::default();
        }
    }

    fn fit(&mut self) {
        self.zoom = ZOOM.0;
        self.pan = Vec2::ZERO;
    }

    /// Zooms by `factor` about `at`, which is on the picture at `origin`.
    fn zoom_about(&mut self, factor: f32, at: Pos2, origin: Pos2, side: f32) {
        let to = (self.zoom * factor).clamp(ZOOM.0, ZOOM.1);
        self.pan = pan_for_zoom(self.pan, self.zoom, to, side, at, origin);
        self.zoom = to;
        self.pan = clamp_pan(self.pan, side, self.zoom);
    }

    /// Applies this frame's drag and zoom to the picture of side `side`.
    fn view_input(&mut self, ui: &egui::Ui, resp: &egui::Response, origin: Pos2, side: f32) {
        if resp.dragged_by(egui::PointerButton::Primary) {
            self.pan += resp.drag_delta();
        }
        let factor = ui.input(|i| i.zoom_delta());
        if factor != 1.0 && resp.hovered() {
            if let Some(p) = resp.hover_pos() {
                self.zoom_about(factor, p, origin, side);
            }
        }
        self.pan = clamp_pan(self.pan, side, self.zoom);
    }
}

/// The pan that keeps the picture point under `at` where it is at zoom
/// `to`. The picture's top left is `origin + pan`, and its side is
/// `side * zoom` points.
fn pan_for_zoom(pan: Vec2, zoom: f32, to: f32, side: f32, at: Pos2, origin: Pos2) -> Vec2 {
    let top = origin + pan;
    let across = (at - top) / (side * zoom);
    (at - across * (side * to)) - origin
}

/// A pan that keeps the picture covering the map's square: between the
/// picture's own overhang and none.
fn clamp_pan(pan: Vec2, side: f32, zoom: f32) -> Vec2 {
    let low = side - side * zoom;
    Vec2::new(pan.x.clamp(low, 0.0), pan.y.clamp(low, 0.0))
}

/// The map of mission `m` (on its area, with the animals it may use).
pub(super) fn mission_map_ui(
    ui: &mut egui::Ui,
    map: &mut Map,
    w: &mut World,
    m: &mut Mission,
    animals: &[String],
) {
    map.state.area = m.area.clone();
    map.sel.follow_pins(m.dinos.len());
    let puts = Put::offered(m);
    if !puts.contains(&map.sel.put) {
        map.sel.put = Put::Points;
    }
    ui.horizontal_wrapped(|ui| {
        for p in puts {
            let (name, tip) = p.describe();
            let on = map.sel.put == p;
            // A second click on the chosen tool puts it down.
            if ui.selectable_label(on, name).on_hover_text(tip).clicked() {
                map.sel.put = if on { Put::Points } else { p };
            }
        }
    });
    if map.sel.put == Put::Points {
        ui.label(RichText::new(Put::Points.describe().1).color(theme::gold()));
    }
    // Unzoomed there is nothing to pan, so a phone's swipe scrolls the page.
    let sense = if crate::touch::phone() && map.zoom <= ZOOM.0 {
        egui::Sense::click()
    } else {
        egui::Sense::click_and_drag()
    };
    let resp = map_square(ui, MAX_SIDE, sense);
    let (rect, side) = (resp.rect, resp.rect.width());
    map.view_input(ui, &resp, rect.min, side);
    let shown = Rect::from_min_size(rect.min + map.pan, Vec2::splat(side * map.zoom));
    let view = View {
        min: [shown.min.x, shown.min.y],
        side: shown.width(),
    };
    let painter = ui.painter_at(rect);
    paint_picture(&painter, shown, &map.state);
    if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let area = m.area.clone();
            let at = view.to_cell([p.x, p.y]);
            place::click(w, m, &mut map.sel, &area, at, view.cells(REACH), animals);
        }
    }
    draw(&painter, &map.state.area, w, m, view, map.sel);
    ui.horizontal(|ui| {
        if ui.small_button(tr(Key::MissionEditorZoomIn)).clicked() {
            map.zoom_about(2.0, rect.center(), rect.min, side);
        }
        if ui.small_button(tr(Key::MissionEditorZoomOut)).clicked() {
            map.zoom_about(0.5, rect.center(), rect.min, side);
        }
        if ui.small_button(tr(Key::MissionEditorZoomFit)).clicked() {
            map.fit();
        }
        ui.label(RichText::new(tr(Key::MissionEditorMapDragHint)).color(theme::dim()));
    });
    inspector(ui, map, m, animals);
    ui.label(RichText::new(tr(Key::MissionEditorMapOwnerHint)).color(theme::dim()));
}

/// The selected pinned dinosaur: its animal, and whether it moves or goes.
fn inspector(ui: &mut egui::Ui, map: &mut Map, m: &mut Mission, animals: &[String]) {
    let Some(j) = map.sel.pin.filter(|j| *j < m.dinos.len()) else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(trf(Key::MissionEditorPinnedDinosaur, &[&(j + 1)])).color(theme::sand()),
        );
        species_combo(
            ui,
            ("mission-map-pin", j),
            &mut m.dinos[j].species,
            animals,
            tr(Key::MissionEditorChooseAnimal),
        );
        let moving = map.sel.moving;
        let label = if moving {
            tr(Key::MissionEditorCancelMove)
        } else {
            tr(Key::MissionEditorMove)
        };
        if ui
            .button(label)
            .on_hover_text(tr(Key::MissionEditorThenClickMove))
            .clicked()
        {
            map.sel.moving = !moving;
        }
        if ui.button(tr(Key::MissionEditorRemove)).clicked() {
            place::remove_pin(m, &mut map.sel);
        }
    });
    if map.sel.moving {
        ui.label(RichText::new(tr(Key::MissionEditorClickDinosaurPlace)).color(theme::gold()));
    }
}

fn whole(c: [i32; 2]) -> [f64; 2] {
    [f64::from(c[0]), f64::from(c[1])]
}

/// The map's markers and shapes: the world's zones and points, then the
/// mission's own cells (its start, zone, pins, and the boss, guarded area and
/// spawn of its kind).
fn draw(painter: &egui::Painter, area: &str, w: &World, m: &Mission, view: View, sel: Selection) {
    let pos = |c: [f64; 2]| {
        let p = view.to_screen(c);
        egui::pos2(p[0], p[1])
    };
    let label = |at: Pos2, text: &str, color: Color32| {
        painter.text(
            at + egui::vec2(7.0, -7.0),
            egui::Align2::LEFT_BOTTOM,
            text,
            egui::FontId::proportional(12.0),
            color,
        );
    };
    for z in w.zones.iter().filter(|z| edit::same_area(&z.area, area)) {
        let stroke = Stroke::new(1.0, theme::gold().gamma_multiply(0.5));
        if let (Some(c), Some(r)) = (z.center, z.radius) {
            painter.circle_stroke(pos(c), view.points(r), stroke);
        } else if z.points.len() > 2 {
            let pts = z.points.iter().map(|p| pos(*p)).collect();
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
    }
    // A start typed as a cell, and an exit with its own size, take the
    // place of the points, which are then drawn dim.
    let unused: &[String] = &[];
    let starts = if m.start_at.is_none() {
        m.entries.as_slice()
    } else {
        unused
    };
    let exits = if m.zone.is_none() && points::no_exit(m).is_none() {
        m.exits.as_slice()
    } else {
        unused
    };
    for (list, mine, base) in [(&w.spawns, starts, START), (&w.extractions, exits, EXIT)] {
        for p in list.iter().filter(|p| edit::same_area(&p.area, area)) {
            let Some(at) = p.at else { continue };
            let used = mine
                .iter()
                .any(|x| x.trim().eq_ignore_ascii_case(p.id.trim()));
            let (fill, ring) = if used {
                (base, Color32::WHITE)
            } else {
                (base.gamma_multiply(0.3), Color32::from_gray(60))
            };
            painter.circle(
                pos(at),
                if used { 6.0 } else { 4.0 },
                fill,
                Stroke::new(1.5, ring),
            );
            label(pos(at), p.id.trim(), fill);
        }
    }
    own_cells(painter, m, view, sel, &label);
}

/// The mission's own cells, drawn over the world's markers.
fn own_cells(
    painter: &egui::Painter,
    m: &Mission,
    view: View,
    sel: Selection,
    label: &dyn Fn(Pos2, &str, Color32),
) {
    let pos = |c: [i32; 2]| {
        let p = view.to_screen(whole(c));
        egui::pos2(p[0], p[1])
    };
    if let Some(c) = m.start_at {
        let p = pos(c);
        painter.rect_filled(Rect::from_center_size(p, Vec2::splat(9.0)), 0.0, START);
        label(p, tr(Key::MissionEditorMapMarkerStart), START);
    }
    // Drawn whatever wins the mission: the hunt marks it.
    if let Some(z) = m.zone.as_ref() {
        if let Some(c) = z.at {
            let r = z.radius.unwrap_or(ZONE_DEFAULT);
            let stroke = Stroke::new(1.5, EXIT);
            painter.circle_stroke(pos(c), view.points(f64::from(r)), stroke);
            label(pos(c), tr(Key::MissionEditorMapMarkerExit), EXIT);
        }
    }
    let boss: Option<&Boss> = match kind_of(m) {
        Kind::Horde => m.horde.as_ref().and_then(|h| h.boss.as_ref()),
        Kind::Extract => m.extract.as_ref().and_then(|e| e.boss.as_ref()),
        Kind::Trophy | Kind::Defend => None,
    };
    if let Some(b) = boss {
        if let Some(c) = b.at {
            let p = pos(c);
            painter.circle(p, 6.0, theme::red(), Stroke::new(1.5, Color32::BLACK));
            label(p, &b.species, theme::red());
        }
    }
    if let Some(d) = m.defend.as_ref() {
        if let Some(s) = d.guard.as_ref() {
            shape(painter, view, s, theme::gold());
        }
        if let Some(s) = d.spawn.as_ref() {
            shape(painter, view, s, SPAWN);
        }
    }
    for (j, d) in m.dinos.iter().enumerate() {
        let Some(c) = d.at else { continue };
        let picked = sel.pin == Some(j);
        let width = if picked { 2.5 } else { 1.5 };
        let ring = if picked {
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        let p = pos(c);
        painter.circle(p, 5.0, PIN, Stroke::new(width, ring));
        label(p, &d.species, PIN);
    }
}

/// A guarded or spawn shape: a circle, or a polygon's outline.
fn shape(painter: &egui::Painter, view: View, s: &Shape, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let pos = |c: [i32; 2]| {
        let p = view.to_screen(whole(c));
        egui::pos2(p[0], p[1])
    };
    if is_circle(s) {
        if let (Some(c), Some(r)) = (s.at, s.radius) {
            painter.circle_stroke(pos(c), view.points(f64::from(r)), stroke);
        }
    } else if s.points.len() > 2 {
        let pts = s.points.iter().map(|c| pos(*c)).collect();
        painter.add(egui::Shape::closed_line(pts, stroke));
    }
}

/// Which mission a map section is for: its index, the animals its area
/// leaves, and the instance its picture is read from (none: no game).
pub(super) struct Who<'a> {
    pub k: usize,
    pub animals: &'a [String],
    pub inst: Option<&'a Instance>,
}

impl Extras {
    /// The map section of a mission: the map with the picture read for this
    /// mission's area, or a button to show it here when another mission's map
    /// is shown. The first mission opened takes the map.
    pub(super) fn mission_section(
        &mut self,
        ui: &mut egui::Ui,
        w: &mut World,
        who: Who,
        m: &mut Mission,
        handle: &mut Handle,
    ) {
        let Who { k, animals, inst } = who;
        if !self.mission_map.claim(k) {
            if ui
                .button(tr(Key::MissionEditorShowMissionMap))
                .on_hover_text(tr(Key::MissionEditorOneMapAtATime))
                .clicked()
            {
                self.mission_map.own(k);
            }
            return;
        }
        if let Some(i) = inst {
            let of = (i.clone(), m.area.clone());
            self.want_picture(true, &of, handle);
        }
        mission_map_ui(ui, &mut self.mission_map, w, m, animals);
    }
}

#[cfg(test)]
#[path = "mission_map_tests.rs"]
mod tests;
