//! Every way the editor stores an exit, followed from the recipe through
//! `_WORLD.TXT` to the exit points the hunt marks.

use c2_core::dhc::missions::Missions;

use super::kind::{Horde, Zone};
use super::{Kill, Mission};
use crate::world::{Marker, World};

fn world(m: Mission) -> World {
    let marker = |id: &str, at: [f64; 2]| Marker {
        id: id.into(),
        area: "Ravan".into(),
        at: Some(at),
    };
    World {
        enabled: true,
        spawns: vec![marker("start-1", [10.0, 10.0])],
        extractions: vec![marker("exit-1", [900.0, 360.0])],
        missions: vec![m],
        ..World::default()
    }
}

fn mission(kind: &str) -> Mission {
    Mission {
        id: "m".into(),
        area: "Ravan".into(),
        kind: kind.into(),
        entries: vec!["start-1".into()],
        kills: vec![Kill {
            name: String::new(),
            count: 1,
        }],
        ..Mission::default()
    }
}

/// The exit points the hunt marks: cell, size and hold time.
fn marked(m: Mission) -> Vec<([f32; 2], f32, u32)> {
    let maps = [("Ravan".to_string(), "area1".to_string())];
    let text = world(m).to_format(&maps).to_text();
    let read = c2_formats::world::World::parse(text.as_bytes());
    let plan = Missions::from_world(&read).plan(0).expect("the mission");
    plan.exit_points()
        .iter()
        .map(|e| (e.cell, e.radius, e.hold_s))
        .collect()
}

#[test]
fn an_exit_point_and_an_exit_with_its_own_size_are_both_marked() {
    for kind in ["", "extract", "horde"] {
        let mut m = mission(kind);
        m.horde = (kind == "horde").then(|| Horde {
            finish: Some("extract".into()),
            ..Horde::default()
        });
        m.exits = vec!["exit-1".into()];
        assert_eq!(marked(m.clone()), [([900.0, 360.0], 16.0, 0)], "{kind:?}");

        // With its own size, with or without the point still listed.
        m.zone = Some(Zone {
            at: Some([905, 372]),
            radius: Some(6),
            hold: Some(5),
        });
        let own = [([905.0, 372.0], 6.0, 5)];
        assert_eq!(marked(m.clone()), own, "{kind:?}");
        m.exits.clear();
        assert_eq!(marked(m), own, "{kind:?}");
    }
}

#[test]
fn a_mission_won_another_way_marks_no_exit_point() {
    for kind in ["horde", "defend"] {
        let mut m = mission(kind);
        m.exits = vec!["exit-1".into()];
        if kind == "defend" {
            m.defend = Some(super::kind::Defend {
                guard: Some(super::kind::Shape {
                    shape: "circle".into(),
                    at: Some([200, 200]),
                    radius: Some(12),
                    points: Vec::new(),
                }),
                ..Default::default()
            });
        }
        assert!(marked(m).is_empty(), "{kind}");
    }
}
