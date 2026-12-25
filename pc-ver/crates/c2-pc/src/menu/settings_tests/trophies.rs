//! The trophy hub's choice for a trophy that found no space, in its three
//! looks, by mouse, finger and pad.

use c2_core::save_file::trophies::{keep_all, Commit};
use c2_core::trophy_collection::{Trophy, TrophyPlatform};

use super::*;

fn trophy(ctype: i32, score: i32) -> Trophy {
    Trophy {
        ctype,
        score,
        scale: 1.0,
        ..Default::default()
    }
}

/// A hunter whose room and Archive are full, with `waiting` trophies more.
fn full_hunter(root: &Path, waiting: i32) -> Rig {
    let mut r = Rig::signed_in(root);
    r.m.pc.multi_trophy_room = 1;
    let me = r.m.me_mut().unwrap();
    for (i, stand) in me.bodies.iter_mut().enumerate() {
        *stand = trophy(1, 1000 + i as i32);
    }
    me.bodies[0].set_locked(true);
    let me = me.clone();
    crate::save::store(&me).unwrap();
    let cap = TrophyPlatform::current().archive_cap() as i32;
    let more: Vec<Trophy> = (0..cap)
        .map(|i| trophy(2, i))
        .chain((0..waiting).map(|i| trophy(3, 9000 + i)))
        .collect();
    let done = crate::save::collection::change(&me, |c| keep_all(c, &more));
    assert!(matches!(done, Commit::Done(..)));
    r
}

/// The looks: the original board's, DHC OS and its Advanced UI.
fn look(r: &mut Rig, which: usize) -> &'static str {
    r.m.pc.dhc_terminal = i32::from(which > 0);
    r.m.pc.dhc_advanced = i32::from(which > 1);
    ["board", "terminal", "advanced"][which]
}

fn waiting(r: &Rig) -> usize {
    let hub = &r.m.trophy_hub;
    hub.collection
        .as_ref()
        .map_or(0, |c| c.pending_overflow.len())
}

fn press(r: &mut Rig, words: &str) {
    let rect =
        r.m.waiting_button(words)
            .unwrap_or_else(|| panic!("no button {words:?}"));
    assert!(rect.3 >= 44.0, "{words}: big enough for a finger");
    r.tap(middle(rect));
}

menu_test! {
    /// Begin Hunt asks first; every answer is written, and the hunt starts
    /// once nothing waits.
    fn begin_hunt_waits_until_the_waiting_trophies_are_settled(root) {
        for which in 0..3 {
            let _ = std::fs::remove_dir_all(crate::save::saves_dir());
            let mut r = full_hunter(root, 3);
            let name = look(&mut r, which);
            r.m.choice.dinos = Bits::bit(0);
            r.m.choice.weapons = Bits::bit(0);
            r.m.launch_hunt();
            assert!(r.m.launch.is_none() && r.m.screen == Screen::TrophyHub);
            r.frame();
            assert!(r.shows("No space for this trophy"), "{:?}", r.text());
            assert!(r.shows("3 waiting"));
            r.snapshot(&format!("waiting-{name}"));

            // Discarding asks; no goes back to the choice.
            press(&mut r, "Discard");
            r.snapshot(&format!("waiting-discard-{name}"));
            r.key(KeyCode::Escape);
            assert!(r.shows("No space for this trophy"));
            press(&mut r, "Discard");
            r.m.answer_confirm(true);
            assert_eq!(waiting(&r), 2);

            // A locked trophy can't be picked to be replaced.
            press(&mut r, "Keep it, replace another");
            r.snapshot(&format!("waiting-pick-{name}"));
            r.m.pick_swap_row(0);
            assert_eq!(waiting(&r), 2);
            assert!(r.m.trophy_hub.notice.as_ref().is_some_and(|n| n.1));
            r.m.pick_swap_row(1);
            r.frame();
            r.snapshot(&format!("waiting-replace-{name}"));
            r.m.answer_confirm(true);
            assert_eq!(waiting(&r), 1);
            assert_eq!(r.save().bodies[1].score, 9001);

            // Later leaves it, and the badge brings the choice back.
            press(&mut r, "Later");
            assert!(!r.shows("No space for this trophy") && r.shows("1 waiting"));
            r.snapshot(&format!("waiting-later-{name}"));
            r.m.launch_hunt();
            assert!(r.m.launch.is_none());

            // Space made elsewhere brings it back too.
            press(&mut r, "Make space");
            r.m.delete_archived(0);
            r.frame();
            assert!(r.shows("No space for this trophy"));
            press(&mut r, "Move to Archive");
            assert_eq!(waiting(&r), 0);
            r.m.launch_hunt();
            assert!(r.m.launch.is_some(), "nothing waits: the hunt starts");
        }
    }
}

menu_test! {
    /// An Archive that can't be read is said once, then hunts go on by the
    /// original rules.
    fn a_closed_archive_warns_once_before_a_hunt(root) {
        let mut r = Rig::signed_in(root);
        r.m.pc.multi_trophy_room = 1;
        let trm = crate::save::collection::path_of(&crate::save::slot_path(0));
        std::fs::write(&trm, b"damaged").unwrap();
        r.m.choice.dinos = Bits::bit(0);
        r.m.choice.weapons = Bits::bit(0);
        r.m.launch_hunt();
        assert!(r.m.launch.is_none());
        r.frame();
        assert!(r.shows("trophy00.trm"), "{:?}", r.text());
        assert!(r.shows("Hunts use the original trophy rules"));
        r.snapshot("archive-closed");
        r.m.launch_hunt();
        assert!(r.m.launch.is_some());
        assert_eq!(std::fs::read(&trm).unwrap(), b"damaged");
    }
}
