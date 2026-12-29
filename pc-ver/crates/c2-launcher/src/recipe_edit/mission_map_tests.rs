use super::*;
use c2_mods::mission::kind::{Defend, Dino, Extract, Horde, Zone};
use c2_mods::world::Marker;

fn world() -> World {
    let marker = |id: &str, x: f64| Marker {
        id: id.into(),
        area: "Ravan".into(),
        at: Some([x, 100.0]),
    };
    World {
        spawns: vec![marker("beach", 100.0)],
        extractions: vec![marker("pad", 700.0)],
        ..World::default()
    }
}

fn animals() -> Vec<String> {
    vec!["Moa".into(), "Rex".into()]
}

#[test]
fn one_map_is_owned_at_a_time_and_a_change_of_list_forgets_it() {
    let mut map = Map::default();
    map.follow(3);
    assert_eq!(map.owner(), None);
    map.own(1);
    assert_eq!(map.owner(), Some(1));
    map.own(2);
    assert_eq!(
        map.owner(),
        Some(2),
        "the newest map replaces the shown one"
    );
    map.follow(3);
    assert_eq!(map.owner(), Some(2), "the same list keeps its owner");
    map.follow(2);
    assert_eq!(map.owner(), None, "a removed mission moves the indices");
}

#[test]
fn the_first_mission_opened_takes_the_map() {
    let mut map = Map::default();
    assert!(map.claim(1));
    assert!(!map.claim(2), "another mission keeps it");
    map.own(2);
    assert!(map.claim(2));
    assert!(!map.claim(1));
}

#[test]
fn a_zoom_keeps_the_point_under_the_pointer_in_place() {
    let origin = Pos2::new(10.0, 20.0);
    let at = Pos2::new(210.0, 220.0);
    // Zoom 1 to 2 about the picture's centre: the centre stays put.
    let pan = pan_for_zoom(Vec2::ZERO, 1.0, 2.0, 400.0, at, origin);
    assert_eq!(pan, Vec2::new(-200.0, -200.0));
    let top = origin + pan;
    let across = (at - top) / 800.0;
    assert!((across.x - 0.5).abs() < 1e-4 && (across.y - 0.5).abs() < 1e-4);
}

#[test]
fn a_pan_keeps_the_picture_over_the_map() {
    assert_eq!(
        clamp_pan(Vec2::new(50.0, -999.0), 400.0, 2.0),
        Vec2::new(0.0, -400.0)
    );
    assert_eq!(clamp_pan(Vec2::new(-5.0, -5.0), 400.0, 1.0), Vec2::ZERO);
    assert_eq!(
        clamp_pan(Vec2::new(-100.0, -100.0), 400.0, 4.0),
        Vec2::new(-100.0, -100.0)
    );
}

#[test]
fn zoom_stays_between_the_whole_map_and_its_largest_view() {
    let mut map = Map::default();
    map.zoom_about(100.0, Pos2::new(200.0, 200.0), Pos2::ZERO, 400.0);
    assert_eq!(map.zoom, ZOOM.1);
    map.zoom_about(0.001, Pos2::new(200.0, 200.0), Pos2::ZERO, 400.0);
    assert_eq!(map.zoom, ZOOM.0);
    assert_eq!(map.pan, Vec2::ZERO);
}

/// Mission `m`'s map drawn headless, with no pointer input: the mission
/// is unchanged.
fn laid_out(m: &mut Mission, w: &mut World) {
    let mut map = Map::default();
    let before = m.clone();
    let animals = animals();
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        mission_map_ui(ui, &mut map, w, m, &animals)
    });
    out.textures_delta.clear();
    assert_eq!(*m, before, "drawing changes nothing without a click");
    assert_eq!(map.state.area, "Ravan");
    assert_eq!(map.sel.put, Put::Points);
}

#[test]
fn every_kind_with_its_cells_is_laid_out_and_drawing_changes_nothing() {
    let pin = Dino {
        at: Some([50, 60]),
        species: "Moa".into(),
    };
    let mut trophy = Mission {
        id: "t".into(),
        area: "Ravan".into(),
        dinos: vec![pin.clone()],
        start_at: Some([10, 10]),
        ..Mission::default()
    };
    let mut horde = Mission {
        id: "h".into(),
        area: "Ravan".into(),
        kind: "horde".into(),
        horde: Some(Horde {
            finish: Some("extract".into()),
            boss: Some(new_boss_at([300, 300])),
            ..Horde::default()
        }),
        zone: Some(zone_at([500, 500])),
        dinos: vec![pin.clone()],
        ..Mission::default()
    };
    let mut extract = Mission {
        id: "e".into(),
        area: "Ravan".into(),
        kind: "extract".into(),
        extract: Some(Extract {
            boss: Some(new_boss_at([320, 320])),
        }),
        zone: Some(zone_at([520, 520])),
        ..Mission::default()
    };
    let mut defend = Mission {
        id: "d".into(),
        area: "Ravan".into(),
        kind: "defend".into(),
        defend: Some(Defend {
            guard: Some(Shape {
                shape: "circle".into(),
                at: Some([700, 700]),
                radius: Some(30),
                points: vec![],
            }),
            spawn: Some(Shape {
                shape: "polygon".into(),
                at: None,
                radius: None,
                points: vec![[10, 10], [40, 10], [40, 40]],
            }),
            ..Defend::default()
        }),
        dinos: vec![pin],
        ..Mission::default()
    };
    let mut w = world();
    for m in [&mut trophy, &mut horde, &mut extract, &mut defend] {
        laid_out(m, &mut w);
    }
}

fn new_boss_at(at: [i32; 2]) -> Boss {
    Boss {
        species: "Rex".into(),
        at: Some(at),
        ..Boss::default()
    }
}

fn zone_at(at: [i32; 2]) -> Zone {
    Zone {
        at: Some(at),
        radius: Some(6),
        hold: None,
    }
}
