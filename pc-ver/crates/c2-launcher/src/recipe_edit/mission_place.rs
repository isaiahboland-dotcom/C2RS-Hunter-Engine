//! What a click on the mission map sets: the mission's own cells (the start,
//! a pinned dinosaur, the zone, the boss, the guarded area and the spawn) and
//! its entry and exit points, which are the map's player starts and
//! extraction points ([`super::world_edit`]). Pure: the map draws and
//! routes the pointer, and calls [`click`] with the cell under it.

use c2_formats::map::MAP_SIZE;
use c2_mods::mission::kind::{Boss, Defend, Dino, Extract, Horde, Kind, Shape, Zone};
use c2_mods::mission::Mission;
use c2_mods::world::{Marker, World};

use super::mission_kind::{
    kind_of, new_boss, new_circle, new_zone, trophy_leaves, GUARD_DEFAULT, SPAWN_DEFAULT,
};
use super::pick;
use super::world_edit::{self as edit, Grip, Target};

/// What a click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Put {
    /// Picks the map's point under the click as an entry or an exit.
    #[default]
    Pick,
    /// Adds a player start to the map and to the mission's entries.
    NewEntry,
    /// Adds an extraction point to the map and to the mission's exits.
    NewExit,
    /// The hunter's own cell (`start_at`).
    Start,
    /// Selects the pinned dinosaur under the click, or pins a new one.
    Pin,
    /// The extraction zone's centre.
    Zone,
    /// The boss's cell.
    Boss,
    /// The guarded circle's centre.
    Guard,
    /// The spawn circle's centre.
    Spawn,
}

/// What the map's next click does, and the pinned dinosaur it selected.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Selection {
    pub put: Put,
    /// The index of the selected pinned dinosaur in the mission's `dinos`.
    pub pin: Option<usize>,
    /// The next click moves the selected dinosaur instead of pinning one.
    pub moving: bool,
    /// How many pinned dinosaurs the mission had when `pin` was set.
    pins: usize,
}

impl Selection {
    /// Clears the selected pin, and a move, when the mission's pinned
    /// dinosaurs were added or removed since: the index would then name
    /// another dinosaur. Called each frame with the mission's count.
    pub(super) fn follow_pins(&mut self, pins: usize) {
        if self.pins != pins {
            self.pins = pins;
            self.pin = None;
            self.moving = false;
        }
    }

    /// Selects pinned dinosaur `j` of `m` (none for `None`), as the
    /// placement made it: the count is then the one it sees.
    fn select(&mut self, m: &Mission, j: Option<usize>) {
        self.pin = j;
        self.pins = m.dinos.len();
    }
}

impl Put {
    /// The puts a mission offers, in the order the map shows them: the
    /// points, then the cells its kind uses.
    pub(super) fn offered(m: &Mission) -> Vec<Put> {
        let mut out = vec![Put::Pick, Put::NewEntry, Put::NewExit, Put::Start, Put::Pin];
        match kind_of(m) {
            Kind::Trophy => {
                if trophy_leaves(m) {
                    out.push(Put::Zone);
                }
            }
            Kind::Horde => {
                if m.horde.as_ref().and_then(|h| h.finish.as_deref()) == Some("extract") {
                    out.push(Put::Zone);
                }
                out.push(Put::Boss);
            }
            Kind::Extract => out.extend([Put::Zone, Put::Boss]),
            Kind::Defend => out.extend([Put::Guard, Put::Spawn]),
        }
        out
    }

    /// The button's name and its tip.
    pub(super) fn describe(self) -> (&'static str, &'static str) {
        match self {
            Put::Pick => (
                "Pick points",
                "Click a player start to make it an entry of this mission, or an extraction point \
                 an exit; click again to take it out.",
            ),
            Put::NewEntry => (
                "New entry point",
                "Click where the hunter may begin this mission. Adds a player start to the map too.",
            ),
            Put::NewExit => (
                "New exit point",
                "Click where the hunter may leave this mission. Adds an extraction point to the \
                 map too.",
            ),
            Put::Start => (
                "Hunter's cell",
                "Click where the hunter begins. The cell replaces the entry points for this mission.",
            ),
            Put::Pin => (
                "Dinosaur",
                "Click a pinned dinosaur to select it, or elsewhere to pin a new one. Move or remove \
                 the selected one below the map.",
            ),
            Put::Zone => (
                "Extraction zone",
                "Click where the zone's centre is. Its radius and hold are set above.",
            ),
            Put::Boss => ("Boss", "Click where the boss starts."),
            Put::Guard => (
                "Guarded area",
                "Click the centre of the guarded circle. A polygon is kept as it is.",
            ),
            Put::Spawn => (
                "Spawn area",
                "Click the centre of the circle the waves come from. A polygon is kept as it is.",
            ),
        }
    }
}

/// The extraction zone the map draws: none for a trophy its kills alone
/// end, whose form hides the zone ([`trophy_leaves`]).
pub(super) fn shown_zone(m: &Mission) -> Option<&Zone> {
    let hidden = kind_of(m) == Kind::Trophy && !trophy_leaves(m);
    m.zone.as_ref().filter(|_| !hidden)
}

/// The map cell a click at `at` names (rounded), or `None` off the map.
pub(super) fn cell_of(at: [f64; 2]) -> Option<[i32; 2]> {
    let side = MAP_SIZE as f64;
    if at.iter().any(|c| !(0.0..side).contains(c)) {
        return None;
    }
    let cell = |c: f64| (c.round() as i32).min(MAP_SIZE as i32 - 1);
    Some([cell(at[0]), cell(at[1])])
}

/// What a click at cell `at` of `area` does to mission `m` of `w`, under
/// the selection `sel`. `reach` is how close, in cells, a pinned dinosaur
/// or a point must be to be picked; `animals` are the animals the area
/// leaves, the default of a new pin or boss.
pub(super) fn click(
    w: &mut World,
    m: &mut Mission,
    sel: &mut Selection,
    area: &str,
    at: [f64; 2],
    reach: f64,
    animals: &[String],
) {
    let Some(cell) = cell_of(at) else { return };
    match sel.put {
        Put::Pick => pick_point(w, m, area, at, reach),
        Put::NewEntry => add_point(w, m, area, at, true),
        Put::NewExit => add_point(w, m, area, at, false),
        Put::Start => m.start_at = Some(cell),
        Put::Pin => pin(m, sel, cell, reach, animals),
        Put::Zone => match m.zone.as_mut() {
            Some(z) => z.at = Some(cell),
            None => m.zone = Some(new_zone(cell)),
        },
        Put::Boss => {
            if let Some(b) = boss_of(m, animals) {
                b.at = Some(cell);
            }
        }
        Put::Guard => shape_at(
            &mut m.defend.get_or_insert_with(Defend::default).guard,
            cell,
            GUARD_DEFAULT,
        ),
        Put::Spawn => shape_at(
            &mut m.defend.get_or_insert_with(Defend::default).spawn,
            cell,
            SPAWN_DEFAULT,
        ),
    }
}

/// Picks or drops the map point under `at`, as the mission's entry or exit.
fn pick_point(w: &mut World, m: &mut Mission, area: &str, at: [f64; 2], reach: f64) {
    let Some(g) = edit::nearest_point(w, area, at, reach) else {
        return;
    };
    let Some((id, start)) = point_of(w, g) else {
        return;
    };
    let list = if start { &mut m.entries } else { &mut m.exits };
    let has = list.iter().any(|x| x.trim().eq_ignore_ascii_case(&id));
    pick::set(list, &id, !has);
}

/// Adds a player start (`start`) or an extraction point at `at` to the map
/// and to the mission's entries or exits.
fn add_point(w: &mut World, m: &mut Mission, area: &str, at: [f64; 2], start: bool) {
    let t = edit::add_marker(w, area, at, start);
    let (Target::Spawn(i) | Target::Extraction(i)) = t else {
        return;
    };
    let list = if start { &w.spawns } else { &w.extractions };
    let Some(id) = list.get(i).map(|p| p.id.trim().to_string()) else {
        return;
    };
    pick::set(if start { &mut m.entries } else { &mut m.exits }, &id, true);
}

/// The id of the point `g` names, and whether it is a start.
fn point_of(w: &World, g: Grip) -> Option<(String, bool)> {
    let get = |l: &[Marker], i: usize| l.get(i).map(|m| m.id.trim().to_string());
    match g {
        Grip::Spawn(i) => get(&w.spawns, i).map(|id| (id, true)),
        Grip::Extraction(i) => get(&w.extractions, i).map(|id| (id, false)),
        _ => None,
    }
}

/// Selects the pinned dinosaur near `cell`, moves the selected one when the
/// selection is moving, or pins a new dinosaur of the area's first animal.
fn pin(m: &mut Mission, sel: &mut Selection, cell: [i32; 2], reach: f64, animals: &[String]) {
    if std::mem::take(&mut sel.moving) {
        if let Some(d) = sel.pin.and_then(|j| m.dinos.get_mut(j)) {
            d.at = Some(cell);
            return;
        }
    }
    let near = m
        .dinos
        .iter()
        .enumerate()
        .filter_map(|(j, d)| d.at.map(|c| (j, distance(c, cell))))
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    match near {
        Some((j, _)) => sel.select(m, Some(j)),
        None => {
            m.dinos.push(Dino {
                at: Some(cell),
                species: animals.first().cloned().unwrap_or_default(),
            });
            sel.select(m, Some(m.dinos.len() - 1));
        }
    }
}

/// Removes the selected pinned dinosaur, if there is one.
pub(super) fn remove_pin(m: &mut Mission, sel: &mut Selection) {
    if let Some(j) = sel.pin.filter(|j| *j < m.dinos.len()) {
        m.dinos.remove(j);
    }
    sel.select(m, None);
    sel.moving = false;
}

/// The boss of the mission's kind (horde or extract), made if it is not set.
fn boss_of<'a>(m: &'a mut Mission, animals: &[String]) -> Option<&'a mut Boss> {
    match kind_of(m) {
        Kind::Horde => Some(
            m.horde
                .get_or_insert_with(Horde::default)
                .boss
                .get_or_insert_with(|| new_boss(animals)),
        ),
        Kind::Extract => Some(
            m.extract
                .get_or_insert_with(Extract::default)
                .boss
                .get_or_insert_with(|| new_boss(animals)),
        ),
        Kind::Trophy | Kind::Defend => None,
    }
}

/// Sets a circle's centre, or starts a circle there. A polygon keeps its
/// corners and is not moved.
fn shape_at(slot: &mut Option<Shape>, cell: [i32; 2], radius: u32) {
    match slot {
        Some(s) if !is_circle(s) => {}
        Some(s) => s.at = Some(cell),
        None => *slot = Some(new_circle(cell, radius)),
    }
}

/// Whether a shape is a circle (the map edits only circles).
pub(super) fn is_circle(s: &Shape) -> bool {
    s.shape.trim().eq_ignore_ascii_case("circle")
}

/// The distance between two cells.
fn distance(a: [i32; 2], b: [i32; 2]) -> f64 {
    let (dx, dy) = (f64::from(a[0] - b[0]), f64::from(a[1] - b[1]));
    dx.hypot(dy)
}

#[cfg(test)]
#[path = "mission_place_tests.rs"]
mod tests;
