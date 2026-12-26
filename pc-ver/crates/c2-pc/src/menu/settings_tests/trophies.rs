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

menu_test! {
    /// The Advanced hub: tabs on the top line, a "+ New Room" slot after the
    /// last room, and the status bar's Back as the way out.
    fn the_advanced_hub_adds_rooms_from_its_last_slot_and_leaves_by_the_status_bar(root) {
        let mut r = Rig::signed_in(root);
        r.m.pc.multi_trophy_room = 1;
        look(&mut r, 2);
        r.m.open_trophy_hub();
        r.frame();
        let rooms = |r: &Rig| r.m.trophy_hub.collection.as_ref().map_or(0, |c| c.rooms.len());
        assert_eq!(rooms(&r), 1);
        assert!(r.shows("ROOM 1 / 1") && r.shows("EMPTY TROPHY ROOM"));
        assert!(r.shows("HUNTER: ALPHA"), "{:?}", r.text());
        assert!(!r.shows("CAROUSEL"), "{:?}", r.text());
        r.snapshot("hub-empty-room");

        // Right of the last room: the new room's slot, and no further.
        r.key(KeyCode::ArrowRight);
        r.key(KeyCode::ArrowRight);
        for _ in 0..30 {
            r.frame();
        }
        assert_eq!(r.m.trophy_hub.rooms_cursor, 1);
        assert!(r.shows("+ New Room") && !r.shows("ACTIVE ROOM"), "{:?}", r.text());
        r.snapshot("hub-new-room");
        r.key(KeyCode::Enter);
        assert_eq!(rooms(&r), 2);
        assert_eq!(r.m.trophy_hub.rooms_cursor, 1);
        assert!(r.shows("ROOM 2 / 2"));

        // A press on the slot itself does the same.
        r.key(KeyCode::ArrowRight);
        for _ in 0..30 {
            r.frame();
        }
        r.tap(middle(r.m.hub_slot_rect()));
        assert_eq!(rooms(&r), 3);

        // The other tab, by its place on the top line, and out by Back.
        r.tap(middle(r.m.hub_tab_rect(1)));
        r.frame();
        assert!(r.shows("ARCHIVE EMPTY"), "{:?}", r.text());
        r.snapshot("hub-archive-empty");
        r.tap(middle(r.m.back_rect()));
        assert!(r.m.screen == Screen::Terminal);
    }
}

menu_test! {
    /// The Advanced hub with animals on the stands and in the Archive.
    fn the_advanced_hub_draws_its_trophies(root) {
        let mut r = full_hunter(root, 0);
        look(&mut r, 2);
        r.m.open_trophy_hub();
        for _ in 0..30 {
            r.frame();
        }
        assert!(r.shows("PEDESTAL #01"), "{:?}", r.text());
        r.snapshot("hub-full-room");
        r.tap(middle(r.m.hub_tab_rect(1)));
        r.key(KeyCode::ArrowRight);
        for _ in 0..30 {
            r.frame();
        }
        assert!(r.shows("SPECIMEN 2 /"), "{:?}", r.text());
        r.snapshot("hub-archive");
        r.m.pc.hints = 0;
        r.m.pc.dhc_terminal = 1;
        r.m.pc.dhc_advanced = 0;
        r.frame();
        r.snapshot("hub-standard");
    }
}

menu_test! {
    /// Large text on a 4:3 window: both tabs stay on the screen.
    fn the_advanced_hubs_tabs_fit_in_the_large_sizes(root) {
        let mut r = full_hunter(root, 0);
        r.m.pc.dhc_large_menu = 1;
        look(&mut r, 2);
        r.m.open_trophy_hub();
        for _ in 0..30 {
            r.frame();
        }
        r.snapshot("hub-large");
        let (a, b) = (r.m.hub_tab_rect(0), r.m.hub_tab_rect(1));
        assert!(a.0 >= r.m.geom().l && a.0 + a.2 <= b.0);
        assert!(b.0 + b.2 <= r.m.geom().right(), "{b:?}");
    }
}

menu_test! {
    /// The Advanced hub: Rename, Edit mode's choices for a dinosaur and the
    /// Archive's, in both text sizes.
    fn the_advanced_hub_edits_a_room_and_its_archive(root) {
        for large in [0, 1] {
            let _ = std::fs::remove_dir_all(crate::save::saves_dir());
            let mut r = Rig::signed_in(root);
            r.m.pc.multi_trophy_room = 1;
            r.m.pc.dhc_large_menu = large;
            let me = r.m.me_mut().unwrap();
            for (i, stand) in me.bodies.iter_mut().take(3).enumerate() {
                *stand = trophy(1, 1000 + i as i32);
            }
            let me = me.clone();
            crate::save::store(&me).unwrap();
            look(&mut r, 2);
            r.m.open_trophy_hub();
            r.frame();
            let col = |r: &Rig| r.m.trophy_hub.collection.clone().unwrap();
            let stands = |r: &Rig| col(r).rooms[0].occupied_count();

            // With one room there is no Delete, and Rename has its place.
            r.tap(middle(r.m.hub_room_buttons(false)[2]));
            assert!(r.m.hub_asking(), "the rename box");
            r.key(KeyCode::Backspace);
            r.key(KeyCode::Enter);
            assert_eq!(col(&r).rooms[0].name, "Trophy Room #");

            // Edit: no choices until a dinosaur is picked, and no other room.
            r.tap(middle(r.m.hub_room_buttons(false)[1]));
            r.frame();
            assert!(r.shows("EDITING ROOM") && r.shows("Pick a dinosaur"), "{:?}", r.text());
            assert!(!r.shows("Move to Archive"));
            r.key(KeyCode::ArrowRight);
            assert_eq!(r.m.trophy_hub.rooms_cursor, 0);
            r.snapshot(&format!("hub-edit-{large}"));

            r.tap(middle(r.m.hub_dino_row(1)));
            r.frame();
            assert!(r.shows("Move to Archive") && r.shows("PEDESTAL #02"), "{:?}", r.text());
            r.snapshot(&format!("hub-edit-picked-{large}"));
            r.tap(middle(r.m.hub_dino_buttons()[1]));
            assert_eq!((stands(&r), col(&r).archive.len()), (2, 1));

            r.tap(middle(r.m.hub_dino_row(0)));
            r.tap(middle(r.m.hub_dino_buttons()[2]));
            r.m.answer_confirm(true);
            assert_eq!((stands(&r), col(&r).archive.len()), (1, 1));

            r.tap(middle(r.m.hub_dino_row(0)));
            r.tap(middle(r.m.hub_dino_buttons()[0]));
            assert!(r.m.hub_asking(), "the room picker");
            r.key(KeyCode::Escape);
            r.key(KeyCode::Escape);
            r.frame();
            assert!(!r.shows("EDITING ROOM") && r.m.screen == Screen::TrophyHub);

            // The Archive's three choices.
            r.tap(middle(r.m.hub_tab_rect(1)));
            r.frame();
            assert!(r.shows("Replace"), "{:?}", r.text());
            r.snapshot(&format!("hub-archive-actions-{large}"));
            r.tap(middle(r.m.hub_archive_buttons()[1]));
            r.frame();
            r.snapshot(&format!("hub-archive-replace-{large}"));
            r.key(KeyCode::Escape);
            r.tap(middle(r.m.hub_archive_buttons()[0]));
            assert!(r.m.hub_asking(), "the room picker");
            r.key(KeyCode::Escape);
            r.tap(middle(r.m.hub_archive_buttons()[2]));
            r.m.answer_confirm(true);
            assert!(col(&r).archive.is_empty());
        }
    }
}
