//! A mission's two kinds of point, as the editor presents them: **start
//! points**, where the hunter begins, and **exit points**, where he leaves.
//! Pure: [`super::mission_kind`] draws them and [`super::mission_place`]
//! routes the map's clicks here.
//!
//! The recipe keeps its own keys. Start points are the mission's `entries`
//! (ids of the map's starts; one is picked at random) or, in older recipes,
//! the single cell `start_at`, which overrides them. Exit points are its
//! `exits` (ids of the map's extraction points, [`EXIT_SIZE`] cells wide); an
//! exit with its own size or hold time is the mission's `zone`, which takes
//! their place.

use c2_formats::map::MAP_SIZE;
use c2_mods::mission::kind::Kind;
use c2_mods::mission::Mission;
use c2_mods::world::{Marker, World};

use super::pick;
use super::world_edit::{self as edit, Target};

/// The size (radius) of an exit point with none of its own, cells.
pub(super) const EXIT_SIZE: u32 = c2_core::game::mission::EXIT_RADIUS_CELLS;

/// Why a mission has no exit point: what wins it instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoExit {
    /// A trophy that ends on its kills.
    OnKill,
    /// A horde won by its clock.
    Clock,
    /// A horde won by a count of kills.
    Kills,
    /// A defend, won by holding the area.
    Defend,
}

/// Why reaching an exit does not count in `m`; `None`: it does.
pub(super) fn no_exit(m: &Mission) -> Option<NoExit> {
    let word = |f: Option<&String>| f.map(|f| f.trim().to_ascii_lowercase());
    match Kind::parse(&m.kind).unwrap_or(Kind::Trophy) {
        Kind::Trophy => (word(m.trophy.as_ref().and_then(|t| t.finish.as_ref())).as_deref()
            == Some("on_kill"))
        .then_some(NoExit::OnKill),
        Kind::Horde => match word(m.horde.as_ref().and_then(|h| h.finish.as_ref())).as_deref() {
            Some("extract") => None,
            Some("kills") => Some(NoExit::Kills),
            _ => Some(NoExit::Clock),
        },
        Kind::Extract => None,
        Kind::Defend => Some(NoExit::Defend),
    }
}

/// The one chosen exit point of `m` and its cell, among the area's `marks`:
/// the point a size or a hold time can be given to. `None` with no exit
/// chosen, or several.
pub(super) fn single_exit(m: &Mission, marks: &[Marker]) -> Option<[i32; 2]> {
    let mut chosen = marks.iter().filter(|p| {
        m.exits
            .iter()
            .any(|x| x.trim().eq_ignore_ascii_case(p.id.trim()))
    });
    let at = chosen.next()?.at?;
    chosen.next().is_none().then(|| whole(at))
}

fn whole(at: [f64; 2]) -> [i32; 2] {
    let max = MAP_SIZE as i32 - 1;
    at.map(|c| (c.round() as i32).clamp(0, max))
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The id of the area's point of `list` nearest `at` within `reach`, and how
/// far it is.
pub(super) fn nearest(
    list: &[Marker],
    area: &str,
    at: [f64; 2],
    reach: f64,
) -> Option<(String, f64)> {
    list.iter()
        .filter(|p| edit::same_area(&p.area, area))
        .filter_map(|p| Some((p.id.trim().to_string(), distance(p.at?, at))))
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Turns a start typed as a cell (`start_at`) into a start point of the map
/// at that cell, so it can be worked on like any other. The hunt starts in
/// the same place.
pub(super) fn adopt_start_cell(w: &mut World, m: &mut Mission) {
    let Some(cell) = m.start_at.take() else {
        return;
    };
    // A cell off the map is ignored by the game: the entries already apply.
    if cell.iter().any(|c| !(0..MAP_SIZE as i32).contains(c)) {
        return;
    }
    let at = cell.map(f64::from);
    let id = match nearest(&w.spawns, &m.area, at, 0.5) {
        Some((id, _)) => Some(id),
        None => add_marker(w, &m.area, at, true),
    };
    m.entries = id.into_iter().collect();
}

/// Adds a start point (`start`) or an exit point at `at` to the map, and
/// returns its id.
fn add_marker(w: &mut World, area: &str, at: [f64; 2], start: bool) -> Option<String> {
    let (Target::Spawn(i) | Target::Extraction(i)) = edit::add_marker(w, area, at, start) else {
        return None;
    };
    let list = if start { &w.spawns } else { &w.extractions };
    list.get(i).map(|p| p.id.trim().to_string())
}

fn toggle(list: &mut Vec<String>, id: &str) {
    let has = list.iter().any(|x| x.trim().eq_ignore_ascii_case(id));
    pick::set(list, id, !has);
}

/// Uses or drops the start point under `at`; false when there is none. A
/// click on a start typed as a cell only makes it a start point.
pub(super) fn toggle_start(w: &mut World, m: &mut Mission, at: [f64; 2], reach: f64) -> bool {
    let typed = m
        .start_at
        .map(|c| distance(c.map(f64::from), at))
        .filter(|d| *d <= reach);
    let point = nearest(&w.spawns, &m.area, at, reach);
    if typed.is_some_and(|t| point.as_ref().is_none_or(|p| t <= p.1)) {
        adopt_start_cell(w, m);
        return true;
    }
    let Some((id, _)) = point else {
        return false;
    };
    adopt_start_cell(w, m);
    toggle(&mut m.entries, &id);
    true
}

/// The start point tool: uses or drops the point under `at`, else adds one.
pub(super) fn click_start(w: &mut World, m: &mut Mission, at: [f64; 2], reach: f64) {
    if toggle_start(w, m, at, reach) {
        return;
    }
    adopt_start_cell(w, m);
    if let Some(id) = add_marker(w, &m.area.clone(), at, true) {
        pick::set(&mut m.entries, &id, true);
    }
}

/// Uses or drops the exit point under `at`; false when there is none, or
/// when the mission's exit has its own size (the others are not used).
pub(super) fn toggle_exit(w: &World, m: &mut Mission, at: [f64; 2], reach: f64) -> bool {
    if m.zone.is_some() || no_exit(m).is_some() {
        return false;
    }
    let Some((id, _)) = nearest(&w.extractions, &m.area, at, reach) else {
        return false;
    };
    toggle(&mut m.exits, &id);
    true
}

/// The exit point tool: moves the exit that has its own size; else uses or
/// drops the point under `at`, else adds one. Nothing where an exit does not
/// count.
pub(super) fn click_exit(w: &mut World, m: &mut Mission, at: [f64; 2], reach: f64) {
    if no_exit(m).is_some() {
        return;
    }
    if let Some(z) = m.zone.as_mut() {
        z.at = Some(whole(at));
        return;
    }
    if toggle_exit(w, m, at, reach) {
        return;
    }
    if let Some(id) = add_marker(w, &m.area.clone(), at, false) {
        pick::set(&mut m.exits, &id, true);
    }
}
