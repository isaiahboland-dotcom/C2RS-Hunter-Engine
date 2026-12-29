//! The Archive screen of the Wii U menu: its lists by pad and touch, what an
//! action writes, the choice for a waiting trophy and what a hunt's start
//! asks. The lists' own rules are `c2_core::trophy_collection::manage`'s.

use super::wiiu_menu_missions::{game, Card, WORLD};
use super::{font, hunt_setup, shot};
use crate::menu::{button::*, Action, Id, Menu, Page};
use c2_core::save_file::Disk;
use c2_core::trophy_collection::{
    CollectionFile, PendingTrophy, Trophy, TrophyCollection, TrophyPlatform, TrophyRoom,
    ARCHIVE_CAP_WIIU, ROOM_SLOTS,
};
use c2_formats::sav;

const SAV: &str = "trophy00.sav";
const TRM: &str = "trophy00.trm";

fn trophy(score: i32) -> Trophy {
    Trophy {
        ctype: 1,
        score,
        scale: 1.0,
        ..Trophy::default()
    }
}

/// A card with `room` trophies on the stands (scores from 1), `archive` in
/// the Archive (from 1000) and `waiting` (from 5000).
fn card(room: i32, archive: i32, waiting: i32) -> Card {
    let mut save = hunt_setup::new_save();
    save.score = 1000;
    for i in 0..room {
        save.bodies[i as usize] = trophy(1 + i);
    }
    let mut col = TrophyCollection::migrate_from_legacy(&save, TrophyPlatform::WiiU);
    col.archive.trophies = (0..archive).map(|i| trophy(1000 + i)).collect();
    col.pending_overflow = (0..waiting)
        .map(|i| PendingTrophy {
            trophy: trophy(5000 + i),
        })
        .collect();
    Card(vec![
        (SAV.into(), sav::write(&save)),
        (TRM.into(), CollectionFile::encode(&col, None)),
    ])
}

fn written(card: &mut Card) -> (Vec<i32>, TrophyCollection) {
    let bytes = card.read(SAV).unwrap().expect("a save");
    let save = sav::parse(&bytes).expect("readable");
    let stands = save.bodies.iter().filter(|b| b.ctype != 0);
    let bytes = card.read(TRM).unwrap().expect("a collection");
    let file = CollectionFile::decode(&bytes, TrophyPlatform::WiiU).expect("readable");
    (stands.map(|b| b.score).collect(), file.collection)
}

fn title(card: &mut Card) -> Menu {
    let mut m = Menu::new(font());
    m.set_install(game(WORLD));
    // The terminal's boot log would take the first button.
    m.load_settings("dhc_terminal=0\nmulti_trophy_room=1\n");
    m.read_profiles(card);
    m.open_title();
    m.load_settings("dhc_terminal=1\n");
    m
}

/// The Archive from the choice page.
fn archive(m: &mut Menu) {
    m.page = Page::TrophyChoice;
    m.focus = Id::OpenArchive;
    m.input(A);
    assert_eq!(m.page, Page::Archive);
}

/// A button, then what the console does after every input.
fn press(m: &mut Menu, card: &mut Card, button: u32) {
    m.input(button);
    m.write_archive(card);
}

fn touch(m: &mut Menu, card: &mut Card, x: f32, y: f32) {
    m.touch(x, y);
    m.write_archive(card);
}

#[test]
fn actions_are_written_at_once_in_both_directions() {
    let mut card = card(2, 12, 0);
    let mut m = title(&mut card);
    archive(&mut m);
    shot(&m, "archive-list");
    // X: the first archived trophy to the first empty stand.
    press(&mut m, &mut card, X);
    let (stands, col) = written(&mut card);
    assert_eq!((stands, col.archive.len()), (vec![1, 2, 1000], 11));
    // The Room tab, and its first trophy to the Archive.
    press(&mut m, &mut card, RIGHT);
    shot(&m, "archive-room");
    press(&mut m, &mut card, X);
    let (stands, col) = written(&mut card);
    assert_eq!((stands, col.archive.len()), (vec![2, 1000], 12));
    // Y, then A on the other list's first: they trade places.
    press(&mut m, &mut card, Y);
    shot(&m, "archive-swap");
    press(&mut m, &mut card, A);
    let (stands, col) = written(&mut card);
    assert_eq!(stands, [1001, 1000]);
    assert_eq!(col.archive.trophies[0].score, 2);
    assert_eq!(m.room.bodies[1].score, 1001, "the menu's copy too");
    // Plus asks; the safe answer is focused.
    press(&mut m, &mut card, PLUS);
    shot(&m, "archive-delete");
    press(&mut m, &mut card, A);
    assert_eq!(written(&mut card).0.len(), 2);
    press(&mut m, &mut card, PLUS);
    press(&mut m, &mut card, LEFT);
    press(&mut m, &mut card, A);
    assert_eq!(written(&mut card).0, [1000]);
    press(&mut m, &mut card, B);
    assert_eq!(m.page, Page::TrophyChoice);
}

#[test]
fn the_lists_work_by_touch() {
    let mut card = card(3, 12, 0);
    let mut m = title(&mut card);
    archive(&mut m);
    // The third row, then Move.
    touch(&mut m, &mut card, 300.0, 96.0 + 48.0 * 2.0 + 10.0);
    touch(&mut m, &mut card, 400.0, 670.0);
    assert_eq!(written(&mut card).0, [1, 2, 3, 1002]);
    // The strip's lower half turns the page, the last row is the last trophy.
    touch(&mut m, &mut card, 1230.0, 500.0);
    touch(&mut m, &mut card, 300.0, 96.0 + 48.0 * 9.0 + 10.0);
    touch(&mut m, &mut card, 1000.0, 670.0);
    touch(&mut m, &mut card, 400.0, 550.0);
    let (_, col) = written(&mut card);
    assert_eq!(col.archive.len(), 10);
    assert!(!col.archive.trophies.contains(&trophy(1011)));
    // The Room tab, and Back.
    touch(&mut m, &mut card, 600.0, 50.0);
    touch(&mut m, &mut card, 400.0, 670.0);
    assert_eq!(written(&mut card).0, [2, 3, 1002]);
    touch(&mut m, &mut card, 100.0, 670.0);
    assert_eq!(m.page, Page::TrophyChoice);
}

#[test]
fn a_change_that_cant_be_written_changes_nothing() {
    let mut good = card(2, 3, 0);
    let mut m = title(&mut good);
    archive(&mut m);
    struct Full(Card);
    impl Disk for Full {
        fn read(&mut self, p: &str) -> Result<Option<Vec<u8>>, String> {
            self.0.read(p)
        }
        fn exists(&mut self, p: &str) -> Result<bool, String> {
            self.0.exists(p)
        }
        fn write(&mut self, _: &str, _: &[u8]) -> Result<(), String> {
            Err("the card is full".into())
        }
        fn rename(&mut self, a: &str, b: &str) -> Result<(), String> {
            self.0.rename(a, b)
        }
        fn remove(&mut self, p: &str) -> Result<(), String> {
            self.0.remove(p)
        }
        fn make_dir(&mut self, p: &str) -> Result<(), String> {
            self.0.make_dir(p)
        }
    }
    let mut full = Full(good);
    m.input(X);
    m.write_archive(&mut full);
    shot(&m, "archive-refused");
    let (stands, col) = written(&mut full.0);
    assert_eq!((stands, col.archive.len()), (vec![1, 2], 3));
    assert_eq!(m.room.bodies[2], Trophy::default());
    // The same press works once the card takes it.
    press(&mut m, &mut full.0, X);
    assert_eq!(written(&mut full.0).0, [1, 2, 1000]);
}

#[test]
fn waiting_trophies_come_first_and_hold_the_next_hunt() {
    let cap = ARCHIVE_CAP_WIIU as i32;
    let mut card = card(ROOM_SLOTS as i32, cap, 2);
    let mut m = title(&mut card);
    // The title opens on the choice; Later leaves it.
    assert_eq!(m.page, Page::Archive);
    shot(&m, "archive-waiting");
    press(&mut m, &mut card, B);
    assert_eq!(m.page, Page::Title);
    // Begin Hunt asks first.
    m.focus = Id::Play;
    m.input(A);
    m.choice.animals.set(0, true);
    m.input(PLUS);
    assert_eq!((m.page, m.action), (Page::Archive, Action::None));
    shot(&m, "archive-before-hunt");
    press(&mut m, &mut card, B);
    assert_eq!(m.page, Page::Area, "back where it was");
    m.input(PLUS);
    // Replace a room trophy, then discard the other.
    press(&mut m, &mut card, DOWN);
    press(&mut m, &mut card, A);
    press(&mut m, &mut card, RIGHT);
    shot(&m, "archive-replace");
    press(&mut m, &mut card, A);
    shot(&m, "archive-replace-ask");
    press(&mut m, &mut card, LEFT);
    press(&mut m, &mut card, A);
    let (stands, col) = written(&mut card);
    assert_eq!((stands[0], stands.len()), (5000, ROOM_SLOTS));
    assert_eq!(col.pending_overflow.len(), 1);
    press(&mut m, &mut card, DOWN);
    press(&mut m, &mut card, DOWN);
    press(&mut m, &mut card, A);
    press(&mut m, &mut card, LEFT);
    press(&mut m, &mut card, A);
    let (_, col) = written(&mut card);
    assert!(col.pending_overflow.is_empty());
    assert_eq!(col.archive.len(), ARCHIVE_CAP_WIIU);
    press(&mut m, &mut card, B);
    m.input(PLUS);
    assert_eq!(m.action, Action::Hunt);
}

#[test]
fn a_mission_waits_for_the_choice_too() {
    let mut card = card(0, 0, 1);
    let mut m = title(&mut card);
    press(&mut m, &mut card, B);
    m.record.missions.unlock("e1");
    m.focus = Id::Missions;
    m.input(A);
    m.input(A);
    m.input(A);
    assert_eq!((m.page, m.action), (Page::Archive, Action::None));
    press(&mut m, &mut card, A);
    press(&mut m, &mut card, B);
    assert_eq!(m.page, Page::Missions);
    m.input(A);
    assert_eq!(m.action, Action::Hunt);
}

#[test]
fn a_collection_that_cant_be_read_is_said_once_before_a_hunt() {
    let mut card = card(3, 3, 0);
    card.write(TRM, b"damaged").unwrap();
    let mut m = title(&mut card);
    assert_eq!(m.page, Page::Title);
    m.focus = Id::Play;
    m.input(A);
    m.choice.animals.set(0, true);
    m.input(PLUS);
    assert_eq!((m.page, m.action), (Page::TrophyChoice, Action::None));
    shot(&m, "archive-closed");
    // The Archive can't be opened, and its file stays as it is.
    m.focus = Id::OpenArchive;
    m.input(A);
    assert_eq!(m.page, Page::TrophyChoice);
    m.input(B);
    m.focus = Id::Play;
    m.input(A);
    m.input(PLUS);
    assert_eq!(m.action, Action::Hunt, "told once");
    assert_eq!(card.read(TRM).unwrap().as_deref(), Some(&b"damaged"[..]));
}

#[test]
fn over_the_cap_and_extra_rooms_are_kept_and_said() {
    let mut card = card(24, 120, 0);
    let (_, mut col) = written(&mut card);
    col.rooms.push(TrophyRoom::new(9, "From the PC"));
    card.write(TRM, &CollectionFile::encode(&col, None))
        .unwrap();
    let mut m = title(&mut card);
    m.page = Page::TrophyChoice;
    m.focus = Id::OpenArchive;
    shot(&m, "archive-choice");
    m.input(A);
    // Full both ways: only a swap or a delete does something.
    press(&mut m, &mut card, X);
    shot(&m, "archive-over-cap");
    press(&mut m, &mut card, PLUS);
    press(&mut m, &mut card, RIGHT);
    press(&mut m, &mut card, A);
    let (_, now) = written(&mut card);
    assert_eq!((now.archive.len(), now.rooms.len()), (119, 2));
}
