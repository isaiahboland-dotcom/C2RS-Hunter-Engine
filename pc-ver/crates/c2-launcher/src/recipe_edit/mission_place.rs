//! What a click on the mission map sets: the mission's start and exit points
//! ([`super::mission_points`], which also owns the map's points) and its own
//! cells (a pinned dinosaur, the boss, the guarded area and the spawn). Pure:
//! the map draws and routes the pointer, and calls [`click`] with the cell
//! under it.

use c2_core::text::{tr, Key};
use c2_formats::map::MAP_SIZE;
use c2_mods::mission::kind::{Boss, Defend, Dino, Extract, Horde, Kind, Shape};
use c2_mods::mission::Mission;
use c2_mods::world::World;

use super::mission_kind::{kind_of, new_boss, new_circle, GUARD_DEFAULT, SPAWN_DEFAULT};
use super::mission_points as points;

/// What a click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Put {
    /// No tool: uses or drops the start or exit point under the click.
    #[default]
    Points,
    /// A start point.
    Start,
    /// An exit point.
    Exit,
    /// Selects the pinned dinosaur under the click, or pins a new one.
    Pin,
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
    /// The tools a mission offers, in the order the map shows them. An exit
    /// point is offered only where reaching it counts.
    pub(super) fn offered(m: &Mission) -> Vec<Put> {
        let mut out = vec![Put::Start];
        if points::no_exit(m).is_none() {
            out.push(Put::Exit);
        }
        out.push(Put::Pin);
        match kind_of(m) {
            Kind::Trophy => {}
            Kind::Horde | Kind::Extract => out.push(Put::Boss),
            Kind::Defend => out.extend([Put::Guard, Put::Spawn]),
        }
        out
    }

    /// The tool's button name and its tip.
    pub(super) fn describe(self) -> (&'static str, &'static str) {
        let (name, tip) = match self {
            Put::Points => (
                Key::MissionEditorMapHeading,
                Key::MissionEditorMapPointsHint,
            ),
            Put::Start => (Key::MissionEditorPutStart, Key::MissionEditorPutStartTip),
            Put::Exit => (Key::MissionEditorPutExit, Key::MissionEditorPutExitTip),
            Put::Pin => (
                Key::MissionEditorPutDinosaur,
                Key::MissionEditorPutDinosaurTip,
            ),
            Put::Boss => (Key::MissionEditorPutBoss, Key::MissionEditorPutBossTip),
            Put::Guard => (
                Key::MissionEditorGuardedArea,
                Key::MissionEditorPutGuardedAreaTip,
            ),
            Put::Spawn => (
                Key::MissionEditorPutSpawnArea,
                Key::MissionEditorPutSpawnAreaTip,
            ),
        };
        (tr(name), tr(tip))
    }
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
    // The points belong to the mission's area.
    debug_assert_eq!(m.area, area);
    match sel.put {
        Put::Points => {
            // The nearer of a start and an exit under the click.
            let start = points::nearest(&w.spawns, area, at, reach).map(|p| p.1);
            let exit = points::nearest(&w.extractions, area, at, reach).map(|p| p.1);
            let exit_first = exit.is_some_and(|e| start.is_none_or(|s| e < s));
            if !(exit_first && points::toggle_exit(w, m, at, reach)) {
                points::toggle_start(w, m, at, reach);
            }
        }
        Put::Start => points::click_start(w, m, at, reach),
        Put::Exit => points::click_exit(w, m, at, reach),
        Put::Pin => pin(m, sel, cell, reach, animals),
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
