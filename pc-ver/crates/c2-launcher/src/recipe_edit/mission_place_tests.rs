use super::super::mission_points::{self as points, NoExit};
use super::*;
use c2_mods::mission::kind::{Horde, Shape, Trophy, Zone};
use c2_mods::world::Marker;

fn world() -> World {
    let marker = |id: &str, x: f64| Marker {
        id: id.into(),
        area: "Ravan".into(),
        at: Some([x, 100.0]),
    };
    World {
        spawns: vec![marker("beach", 100.0), marker("gate", 400.0)],
        extractions: vec![marker("pad", 700.0)],
        ..World::default()
    }
}

fn mission(kind: &str) -> Mission {
    Mission {
        id: "m".into(),
        area: "Ravan".into(),
        kind: kind.into(),
        ..Mission::default()
    }
}

fn animals() -> Vec<String> {
    vec!["Moa".into(), "Rex".into()]
}

/// One click with `put` at `at` (reach 6 cells).
fn tap(w: &mut World, m: &mut Mission, sel: &mut Selection, put: Put, at: [f64; 2]) {
    sel.put = put;
    click(w, m, sel, "Ravan", at, 6.0, &animals());
}

#[test]
fn with_no_tool_a_click_uses_and_drops_the_point_under_it() {
    let (mut w, mut m, mut sel) = (world(), mission("trophy"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Points, [101.0, 103.0]);
    assert_eq!(m.entries, ["beach"]);
    tap(&mut w, &mut m, &mut sel, Put::Points, [701.0, 103.0]);
    assert_eq!(m.exits, ["pad"]);
    tap(&mut w, &mut m, &mut sel, Put::Points, [100.0, 103.0]);
    assert!(m.entries.is_empty(), "a second click drops it");
    tap(&mut w, &mut m, &mut sel, Put::Points, [250.0, 103.0]);
    assert!(m.entries.is_empty() && m.exits == ["pad"], "nothing there");
    assert_eq!(
        (w.spawns.len(), w.extractions.len()),
        (2, 1),
        "adds nothing"
    );
}

#[test]
fn the_start_and_exit_tools_use_a_point_or_add_one() {
    let (mut w, mut m, mut sel) = (world(), mission("trophy"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Start, [101.0, 100.0]);
    assert_eq!((m.entries.len(), w.spawns.len()), (1, 2), "the point there");
    tap(&mut w, &mut m, &mut sel, Put::Start, [50.0, 60.0]);
    assert_eq!(w.spawns.len(), 3);
    assert_eq!(m.entries, ["beach".to_string(), w.spawns[2].id.clone()]);
    tap(&mut w, &mut m, &mut sel, Put::Exit, [60.0, 70.0]);
    assert_eq!((w.extractions.len(), m.exits.len()), (2, 1));
    tap(&mut w, &mut m, &mut sel, Put::Exit, [60.0, 70.0]);
    assert_eq!((w.extractions.len(), m.exits.len()), (2, 0), "dropped");
}

#[test]
fn a_click_off_the_map_sets_nothing() {
    let (mut w, mut m, mut sel) = (world(), mission("trophy"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Start, [-0.4, 500.0]);
    tap(&mut w, &mut m, &mut sel, Put::Exit, [1024.0, 5.0]);
    assert!(m.entries.is_empty() && m.exits.is_empty() && w.spawns.len() == 2);
}

#[test]
fn a_typed_start_cell_becomes_a_start_point_in_the_same_place() {
    let (mut w, mut m, mut sel) = (world(), mission("trophy"), Selection::default());
    m.entries = vec!["beach".into()];
    m.start_at = Some([300, 40]);
    // A click elsewhere with no tool changes nothing.
    tap(&mut w, &mut m, &mut sel, Put::Points, [600.0, 600.0]);
    assert_eq!(m.start_at, Some([300, 40]));
    // A click on it only makes it a point; the unused entry goes.
    tap(&mut w, &mut m, &mut sel, Put::Points, [301.0, 40.0]);
    assert_eq!(m.start_at, None);
    assert_eq!(w.spawns[2].at, Some([300.0, 40.0]));
    assert_eq!(m.entries, [w.spawns[2].id.clone()]);

    m.start_at = Some([100, 100]);
    points::adopt_start_cell(&mut w, &mut m);
    assert_eq!(m.entries, ["beach"], "the point already there is used");
    assert_eq!(w.spawns.len(), 3);
}

#[test]
fn an_exit_with_its_own_size_is_moved_and_the_other_points_left_alone() {
    let (mut w, mut m, mut sel) = (world(), mission("extract"), Selection::default());
    m.zone = Some(Zone {
        at: Some([200, 210]),
        radius: Some(6),
        hold: Some(30),
    });
    tap(&mut w, &mut m, &mut sel, Put::Points, [700.0, 100.0]);
    assert!(m.exits.is_empty());
    tap(&mut w, &mut m, &mut sel, Put::Exit, [220.0, 230.0]);
    let z = m.zone.expect("a zone");
    assert_eq!(
        (z.at, z.radius, z.hold),
        (Some([220, 230]), Some(6), Some(30))
    );
    assert_eq!(w.extractions.len(), 1);
}

#[test]
fn only_a_single_chosen_exit_can_be_given_a_size() {
    let w = world();
    let mut m = mission("extract");
    assert_eq!(points::single_exit(&m, &w.extractions), None);
    m.exits = vec!["PAD".into()];
    assert_eq!(points::single_exit(&m, &w.extractions), Some([700, 100]));
    let mut two = w.extractions.clone();
    two.push(Marker {
        id: "other".into(),
        ..two[0].clone()
    });
    m.exits.push("other".into());
    assert_eq!(points::single_exit(&m, &two), None);
}

#[test]
fn cells_round_and_stay_on_the_map() {
    assert_eq!(cell_of([10.4, 10.6]), Some([10, 11]));
    assert_eq!(cell_of([1023.4, 0.0]), Some([1023, 0]));
    assert_eq!(cell_of([1023.7, 0.0]), Some([1023, 0]));
    assert_eq!(cell_of([1024.0, 0.0]), None);
    assert_eq!(cell_of([f64::NAN, 0.0]), None);
}

#[test]
fn a_pin_is_added_selected_and_then_found_by_a_nearby_click() {
    let (mut w, mut m, mut sel) = (world(), mission("trophy"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Pin, [50.0, 50.0]);
    assert_eq!(m.dinos.len(), 1);
    assert_eq!((m.dinos[0].species.as_str(), sel.pin), ("Moa", Some(0)));
    tap(&mut w, &mut m, &mut sel, Put::Pin, [53.0, 52.0]);
    assert_eq!(m.dinos.len(), 1, "a click near the pin selects it");
    tap(&mut w, &mut m, &mut sel, Put::Pin, [300.0, 300.0]);
    assert_eq!((m.dinos.len(), sel.pin), (2, Some(1)));
}

#[test]
fn a_moving_pin_goes_where_the_next_click_is() {
    let (mut w, mut m, mut sel) = (world(), mission("trophy"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Pin, [50.0, 50.0]);
    sel.moving = true;
    tap(&mut w, &mut m, &mut sel, Put::Pin, [400.0, 60.0]);
    assert_eq!(m.dinos.len(), 1, "moved, not added");
    assert_eq!(m.dinos[0].at, Some([400, 60]));
    assert!(!sel.moving);
    remove_pin(&mut m, &mut sel);
    assert!(m.dinos.is_empty() && sel.pin.is_none());
}

#[test]
fn an_exit_is_offered_only_where_reaching_it_counts() {
    let mut m = mission("trophy");
    assert!(Put::offered(&m).contains(&Put::Exit), "no finish");
    for (finish, offered) in [("kill_and_extract", true), ("on_kill", false)] {
        m.trophy = Some(Trophy {
            finish: Some(finish.into()),
        });
        assert_eq!(Put::offered(&m).contains(&Put::Exit), offered, "{finish}");
    }
    let mut horde = mission("horde");
    assert_eq!(points::no_exit(&horde), Some(NoExit::Clock));
    for (finish, why) in [("kills", Some(NoExit::Kills)), ("extract", None)] {
        horde.horde = Some(Horde {
            finish: Some(finish.into()),
            ..Horde::default()
        });
        assert_eq!(points::no_exit(&horde), why, "{finish}");
    }
    assert_eq!(points::no_exit(&mission("extract")), None);
    assert_eq!(points::no_exit(&mission("defend")), Some(NoExit::Defend));
}

#[test]
fn where_an_exit_does_not_count_the_map_places_none() {
    let (mut w, mut m, mut sel) = (world(), mission("horde"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Exit, [60.0, 70.0]);
    tap(&mut w, &mut m, &mut sel, Put::Points, [700.0, 100.0]);
    assert!(m.exits.is_empty() && m.zone.is_none());
    assert_eq!(w.extractions.len(), 1);
}

#[test]
fn a_pin_removed_above_the_map_clears_the_selection_and_a_move() {
    let (mut w, mut m, mut sel) = (world(), mission("trophy"), Selection::default());
    for at in [[50.0, 50.0], [300.0, 300.0], [600.0, 600.0]] {
        tap(&mut w, &mut m, &mut sel, Put::Pin, at);
    }
    tap(&mut w, &mut m, &mut sel, Put::Pin, [300.0, 300.0]);
    assert_eq!(sel.pin, Some(1));
    sel.moving = true;
    // The form's remove button on the first pin: the middle pin is now index 0.
    m.dinos.remove(0);
    sel.follow_pins(m.dinos.len());
    assert_eq!(sel.pin, None, "the index must not name the next pin");
    assert!(!sel.moving);
    m.dinos.push(m.dinos[0].clone());
    tap(&mut w, &mut m, &mut sel, Put::Pin, [600.0, 600.0]);
    sel.follow_pins(m.dinos.len());
    assert_eq!(sel.pin, Some(1), "a pin the map selects stays selected");
    m.dinos.push(m.dinos[0].clone());
    sel.follow_pins(m.dinos.len());
    assert_eq!(sel.pin, None, "a pin added in the form clears it too");
}

#[test]
fn a_pin_the_map_adds_or_removes_keeps_the_selection_in_step() {
    let (mut w, mut m, mut sel) = (world(), mission("trophy"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Pin, [50.0, 50.0]);
    tap(&mut w, &mut m, &mut sel, Put::Pin, [300.0, 300.0]);
    assert_eq!(sel.pin, Some(1));
    sel.follow_pins(m.dinos.len());
    assert_eq!(sel.pin, Some(1), "the map's own add is not a change");
    m.dinos[1].species = "Rex".into();
    sel.follow_pins(m.dinos.len());
    assert_eq!(sel.pin, Some(1), "an edit of a pin is not a change");
    remove_pin(&mut m, &mut sel);
    sel.follow_pins(m.dinos.len());
    assert_eq!((m.dinos.len(), sel.pin), (1, None));
}

#[test]
fn a_horde_or_extract_boss_is_placed_and_made_with_the_first_animal() {
    let (mut w, mut m, mut sel) = (world(), mission("horde"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Boss, [90.0, 91.0]);
    let b = m
        .horde
        .as_ref()
        .and_then(|h| h.boss.clone())
        .expect("a boss");
    assert_eq!((b.species.as_str(), b.at), ("Moa", Some([90, 91])));

    let (mut w, mut m, mut sel) = (world(), mission("extract"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Boss, [10.0, 11.0]);
    let b = m.extract.and_then(|e| e.boss).expect("a boss");
    assert_eq!(b.at, Some([10, 11]));
}

#[test]
fn a_trophy_has_no_boss_to_place() {
    let (mut w, mut m, mut sel) = (world(), mission("trophy"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Boss, [10.0, 11.0]);
    assert!(m.horde.is_none() && m.extract.is_none());
}

#[test]
fn a_guard_circle_is_made_then_moved_and_a_polygon_is_kept() {
    let (mut w, mut m, mut sel) = (world(), mission("defend"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Guard, [500.0, 500.0]);
    let g = m
        .defend
        .as_ref()
        .and_then(|d| d.guard.clone())
        .expect("a guard");
    assert_eq!((g.at, g.radius), (Some([500, 500]), Some(GUARD_DEFAULT)));
    tap(&mut w, &mut m, &mut sel, Put::Guard, [510.0, 520.0]);
    assert_eq!(
        m.defend.as_ref().and_then(|d| d.guard.as_ref()?.at),
        Some([510, 520])
    );

    m.defend.as_mut().unwrap().guard = Some(Shape {
        shape: "polygon".into(),
        at: None,
        radius: None,
        points: vec![[1, 1], [9, 1], [9, 9]],
    });
    tap(&mut w, &mut m, &mut sel, Put::Guard, [600.0, 600.0]);
    let g = m.defend.unwrap().guard.unwrap();
    assert_eq!((g.shape.as_str(), g.points.len()), ("polygon", 3));
    assert!(g.at.is_none(), "a polygon is not moved by a click");
}

#[test]
fn a_spawn_circle_is_made_with_its_own_default_radius() {
    let (mut w, mut m, mut sel) = (world(), mission("defend"), Selection::default());
    tap(&mut w, &mut m, &mut sel, Put::Spawn, [30.0, 40.0]);
    let s = m.defend.unwrap().spawn.unwrap();
    assert_eq!((s.at, s.radius), (Some([30, 40]), Some(SPAWN_DEFAULT)));
}

#[test]
fn each_kind_offers_the_tools_it_uses() {
    assert_eq!(
        Put::offered(&mission("trophy")),
        [Put::Start, Put::Exit, Put::Pin]
    );
    assert_eq!(
        Put::offered(&mission("horde")),
        [Put::Start, Put::Pin, Put::Boss]
    );
    assert_eq!(
        Put::offered(&mission("extract")),
        [Put::Start, Put::Exit, Put::Pin, Put::Boss]
    );
    assert_eq!(
        Put::offered(&mission("defend")),
        [Put::Start, Put::Pin, Put::Guard, Put::Spawn]
    );
}
