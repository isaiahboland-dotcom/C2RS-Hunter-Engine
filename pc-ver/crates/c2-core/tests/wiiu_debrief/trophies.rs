//! The Wii U's trophy collection: read as the app starts, kept with the save
//! by hunts and Archive actions.

use super::*;
use c2_core::game::SurvivalOptions;
use c2_core::save_file::trophies::{commit, CardFiles};
use c2_core::save_queue::RETRY_MS;
use c2_core::trophy_collection::{
    CollectionFile, Trophy, TrophyCollection, TrophyPlatform, ARCHIVE_CAP_WIIU,
};
use c2_formats::sav::Save;

const SAV: &str = "trophy00.sav";
const TRM: &str = "trophy00.trm";

fn trophy(score: i32) -> Trophy {
    Trophy {
        ctype: 1,
        score,
        ..Trophy::default()
    }
}

fn collection(card: &Card) -> TrophyCollection {
    let bytes = card.get(TRM).expect("a collection");
    let file = CollectionFile::decode(bytes, TrophyPlatform::WiiU);
    file.expect("readable").collection
}

fn save(card: &Card) -> Save {
    sav::parse(card.get(SAV).expect("a save")).expect("readable")
}

fn menu_on() -> Menu {
    let mut menu = Menu::new(font());
    menu.load_settings("multi_trophy_room=1\n");
    menu
}

/// A hunt whose room is full, with one trophy more.
fn full(menu: &Menu) -> Hunt {
    let (_, mut hunt) = hunt();
    hunt.room = menu.room.clone();
    for (i, body) in hunt.room.bodies.iter_mut().enumerate() {
        *body = trophy(i as i32);
    }
    hunt.multi_trophy_room = menu.keeps_overflow(&hunt);
    hunt.overflow_trophies.push(trophy(100));
    hunt
}

/// `every_platform_sets_the_flag`, the Wii U's part (`c2_hunt_load`).
#[test]
fn only_a_hunt_that_keeps_trophies_uses_the_archive() {
    let (area, mut hunt) = hunt();
    assert!(!Menu::new(font()).keeps_overflow(&hunt), "off by default");
    let mut menu = menu_on();
    assert!(menu.keeps_overflow(&hunt));
    hunt.opts.trophy = true;
    assert!(!menu.keeps_overflow(&hunt), "the trophy room");
    hunt.opts.trophy = false;
    hunt.opts.observer = true;
    assert!(!menu.keeps_overflow(&hunt), "an observer");
    hunt.opts.observer = false;
    let survival = SurvivalOptions {
        roster: vec![(1, 0)],
        ..Default::default()
    };
    hunt.start_survival(&area, survival);
    assert!(!menu.keeps_overflow(&hunt), "a survival");
    // One that can't be read: the original rules.
    let mut card = Card::default();
    card.files.push((TRM.into(), b"damaged".to_vec()));
    card.files
        .push((SAV.into(), sav::write(&hunt_setup::new_save())));
    menu.read_profiles(&mut card);
    let (_, plain) = super::hunt();
    assert!(!menu.keeps_overflow(&plain));
    assert_eq!(card.get(TRM), Some(&b"damaged"[..]));
}

#[test]
fn full_room_hunt_goes_to_the_archive() {
    let (mut menu, mut card) = (menu_on(), Card::default());
    let mut hunt = full(&menu);
    menu.keep_hunt(&mut hunt, &[], true);
    assert_eq!(menu.save_profiles(&mut card), 0);
    assert_eq!(save(&card).bodies[23], trophy(23));
    assert_eq!(collection(&card).archive.trophies, [trophy(100)]);
    // The next start reads it.
    let mut menu = menu_on();
    menu.read_profiles(&mut card);
    assert_eq!(menu.room, save(&card));
}

#[test]
fn a_dropped_hunt_keeps_no_overflow() {
    let (mut menu, mut card) = (menu_on(), Card::default());
    let mut hunt = full(&menu);
    menu.keep_hunt(&mut hunt, &[], false);
    menu.save_profiles(&mut card);
    assert!(card.get(TRM).is_none());
}

#[test]
fn retry_adds_overflow_once() {
    let (mut menu, mut card) = (menu_on(), Card::default());
    card.refused = SAV;
    let mut hunt = full(&menu);
    menu.keep_hunt(&mut hunt, &[], true);
    // The collection holds the hunt, the save waits.
    assert_eq!(menu.save_profiles(&mut card) & 1, 1);
    for _ in 0..3 {
        menu.retry_profiles(&mut card, RETRY_MS);
    }
    assert!(menu.save_failing());
    card.refused = "";
    assert!(menu.retry_profiles(&mut card, RETRY_MS));
    assert_eq!(collection(&card).archive.trophies, [trophy(100)]);
    assert_eq!(save(&card).bodies[0], trophy(0));
}

#[test]
fn both_files_fail_and_the_overflow_waits_with_the_save() {
    let (mut menu, mut card) = (menu_on(), Card::default());
    card.full = true;
    for _ in 0..2 {
        let mut hunt = full(&menu);
        menu.keep_hunt(&mut hunt, &[], true);
        menu.save_profiles(&mut card);
    }
    card.full = false;
    menu.retry_profiles(&mut card, RETRY_MS);
    assert_eq!(collection(&card).archive.len(), 2, "both hunts'");
}

#[test]
fn a_recovery_copy_holds_the_collection() {
    let (mut menu, mut card) = (menu_on(), Card::default());
    card.refused = SAV;
    card.also_refused = TRM;
    let mut hunt = full(&menu);
    menu.keep_hunt(&mut hunt, &[], true);
    menu.save_profiles(&mut card);
    menu.close_profiles(&mut card, "app");
    let copy = card
        .files
        .iter()
        .find(|f| f.0.contains("recovery") && f.0.ends_with(TRM))
        .expect("a copy of the collection");
    let file = CollectionFile::decode(&copy.1, TrophyPlatform::WiiU).expect("readable");
    assert_eq!(file.collection.archive.trophies, [trophy(100)]);
}

#[test]
fn a_change_cut_short_is_finished_at_the_start() {
    let mut card = Card::default();
    let mut room = hunt_setup::new_save();
    room.bodies[2] = trophy(9);
    card.files.push((SAV.into(), sav::write(&room)));
    card.refused = SAV;
    let _ = commit(
        &mut CardFiles::new(&mut card, SAV),
        TrophyPlatform::WiiU,
        None,
        |c| c.move_room_to_archive(1, 2),
    );
    // Still refused: the menu holds it as written, and tries again.
    let mut menu = menu_on();
    menu.read_profiles(&mut card);
    assert_eq!(menu.room.bodies[2], Trophy::default());
    assert!(menu.save_failing());
    card.refused = "";
    menu.retry_profiles(&mut card, RETRY_MS);
    assert_eq!(save(&card), menu.room);
    assert_eq!(collection(&card).archive.trophies, [trophy(9)]);
}

#[test]
fn a_screens_hunt_waits_in_the_archive_list_past_its_cap() {
    let mut s = Sim::new();
    s.menu.load_settings("multi_trophy_room=1\n");
    let mut col = TrophyCollection::new(TrophyPlatform::WiiU);
    for i in 0..ARCHIVE_CAP_WIIU {
        col.archive.push(trophy(i as i32)).expect("space");
    }
    s.card
        .files
        .push((SAV.into(), sav::write(&hunt_setup::new_save())));
    s.card
        .files
        .push((TRM.into(), CollectionFile::encode(&col, None)));
    s.menu.read_profiles(&mut s.card);
    let done = full(&s.menu);
    s.hunt.room = done.room;
    s.hunt.overflow_trophies = done.overflow_trophies;
    s.hunt.leave_now();
    s.run(5_000);
    assert_eq!(s.title(), "Hunt Successful!");
    let col = collection(&s.card);
    assert_eq!(col.archive.len(), ARCHIVE_CAP_WIIU);
    assert_eq!(col.pending_overflow.len(), 1);
    assert_eq!(s.menu.room, save(&s.card));
}
