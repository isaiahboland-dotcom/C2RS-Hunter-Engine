//! The save and the trophy collection written together (`trophies`).
use super::*;
use crate::save_file::damaged::discard;
use crate::save_file::trophies::{
    clear_slot, commit, open, settle, store_hunt, withdraw, would_store, CardFiles, Commit, Hunter,
    Refusal,
};
use crate::trophy_collection::{
    CollectionFile, Place, Trophy, TrophyCollection, TrophyError, TrophyPlatform, TrophySource,
    ROOM_SLOTS,
};

const SAV: &str = "sd/trophy00.sav";
const TRM: &str = "sd/trophy00.trm";
const PC: TrophyPlatform = TrophyPlatform::Pc;

/// Trophy `n`, told apart by its score and time.
fn trophy(n: i32) -> Trophy {
    Trophy {
        ctype: 1 + n % 5,
        score: n,
        time: n,
        scale: 1.0,
        ..Trophy::default()
    }
}

/// A save whose first `n` stands hold trophies `from..`.
fn save_with(from: i32, n: usize) -> Save {
    let mut save = hunter();
    for (i, body) in save.bodies.iter_mut().take(n).enumerate() {
        *body = trophy(from + i as i32);
    }
    save
}

fn put(card: &mut Card, path: &str, bytes: Vec<u8>) {
    card.files.retain(|(n, _)| n != path);
    card.files.push((path.to_string(), bytes));
}

/// A card with the save and a collection of `rooms` rooms around it.
fn card_with(save: &Save, change: impl FnOnce(&mut TrophyCollection)) -> Card {
    let mut card = Card::default();
    let mut col = TrophyCollection::migrate_from_legacy(save, PC);
    change(&mut col);
    put(&mut card, SAV, sav::write(save));
    put(&mut card, TRM, CollectionFile::encode(&col, None));
    card
}

fn settled(card: &mut Card, platform: TrophyPlatform) -> Hunter {
    settle(&mut CardFiles::new(card, SAV), platform)
        .expect("readable")
        .expect("a collection")
        .hunter
}

/// Every trophy the files hold, by number, once each file is settled.
fn all(card: &mut Card, platform: TrophyPlatform) -> Vec<i32> {
    let hunter = settled(card, platform);
    let col = &hunter.collection;
    let room = col.active_room().expect("a room");
    let bodies = room.to_legacy_bodies();
    assert_eq!(hunter.save.bodies, bodies, "the room is the save's");
    let on_disk = sav::parse(card.get(SAV).expect("a save")).expect("readable");
    assert_eq!(on_disk, hunter.save, "the save is finished");
    let mut n: Vec<i32> = col
        .rooms
        .iter()
        .flat_map(|r| r.trophies.iter().flatten())
        .chain(&col.archive.trophies)
        .chain(col.pending_overflow.iter().map(|p| &p.trophy))
        .map(|t| t.score)
        .collect();
    n.sort_unstable();
    n
}

fn done<T>(outcome: Commit<T>) -> (T, Hunter) {
    match outcome {
        Commit::Done(value, hunter) => (value, hunter),
        Commit::KeptWillRetry(_, _, left) => panic!("waits: {}", left.why),
        Commit::Refused(why) => panic!("refused: {why}"),
    }
}

#[test]
fn hunt_then_reopen_hub_keeps_new_trophies() {
    let mut card = card_with(&save_with(0, 3), |_| {});
    // A hunt writes only the save.
    put(&mut card, SAV, sav::write(&save_with(0, 4)));
    let files = &mut CardFiles::new(&mut card, SAV);
    let hub = open(files, PC, &save_with(0, 4)).expect("open");
    assert_eq!(hub.hunter.collection.rooms[0].occupied_count(), 4);
    done(commit(files, PC, None, |c| c.create_room(None)));
    assert_eq!(all(&mut card, PC), [0, 1, 2, 3]);
}

#[test]
fn trophy_deleted_in_the_room_stays_deleted() {
    let mut card = card_with(&save_with(0, 3), |_| {});
    put(&mut card, SAV, sav::write(&save_with(0, 2)));
    let files = &mut CardFiles::new(&mut card, SAV);
    done(commit(files, PC, None, |c| c.create_room(None)));
    assert_eq!(all(&mut card, PC), [0, 1]);
}

#[test]
fn option_off_session_then_on_keeps_the_save() {
    let mut card = card_with(&save_with(0, 24), |c| {
        c.archive.push(trophy(50)).expect("space");
        let room = c.create_room(None).expect("a room");
        c.room_mut(room).expect("it").trophies[7] = Some(trophy(60));
    });
    let trm = card.get(TRM).expect("there").to_vec();
    // The original rules replaced the last stand.
    let mut played = save_with(0, 24);
    played.bodies[23] = trophy(99);
    store_hunt(&mut CardFiles::new(&mut card, SAV), PC, Some(&played), &[]).expect("written");
    assert_eq!(card.get(TRM), Some(&trm[..]), "only the save is written");
    let mut want: Vec<i32> = (0..23).collect();
    want.extend([50, 60, 99]);
    assert_eq!(all(&mut card, PC), want);
}

#[test]
fn a_hunter_without_a_collection_gets_none() {
    let mut card = Card::default();
    put(&mut card, SAV, sav::write(&hunter()));
    let files = &mut CardFiles::new(&mut card, SAV);
    assert_eq!(settle(files, PC), Ok(None));
    assert_eq!(
        store_hunt(files, PC, Some(&save_with(0, 2)), &[]),
        Ok(vec![])
    );
    assert_eq!(card.names(), [SAV]);
}

#[test]
fn full_room_and_archive_leaves_it_waiting() {
    for platform in [PC, TrophyPlatform::WiiU, TrophyPlatform::N3ds] {
        let cap = platform.archive_cap();
        let mut card = card_with(&save_with(0, 24), |c| {
            c.archive.trophies = (0..cap as i32 - 1).map(|n| trophy(100 + n)).collect();
        });
        let files = &mut CardFiles::new(&mut card, SAV);
        let mut room = save_with(0, 24);
        room.score = 777;
        let places = store_hunt(files, platform, Some(&room), &[trophy(1000), trophy(1001)]);
        assert_eq!(places, Ok(vec![Place::Archive, Place::Waiting]));
        let hunter = settled(&mut card, platform);
        assert_eq!(hunter.save, room, "24 stands as they were, and the score");
        assert_eq!(hunter.collection.archive.len(), cap);
        assert_eq!(hunter.collection.pending_overflow.len(), 1);
        assert_eq!(all(&mut card, platform).len(), 24 + cap + 1);
    }
}

/// The changes to both files: a move, a swap, another room, a hunt.
/// A change to try: its name, and what makes it (whether it is accepted).
type Change = (&'static str, fn(&mut CardFiles) -> bool);

fn changes() -> Vec<Change> {
    fn ok<T>(outcome: Commit<T>) -> bool {
        matches!(outcome, Commit::Done(..))
    }
    vec![
        ("move", |f| {
            ok(commit(f, PC, None, |c| c.move_room_to_archive(1, 3)))
        }),
        ("swap", |f| {
            ok(commit(f, PC, None, |c| {
                c.swap_with(TrophySource::Archive { index: 0 }, 1, 5)
            }))
        }),
        ("view", |f| {
            ok(commit(f, PC, None, |c| c.set_active_room(2)))
        }),
        ("overflow", |f| {
            let mut room = save_with(0, 24);
            room.score = 5000;
            store_hunt(f, PC, Some(&room), &[trophy(70), trophy(71)]).is_ok()
        }),
    ]
}

fn full_card() -> Card {
    card_with(&save_with(0, 24), |c| {
        c.archive.push(trophy(50)).expect("space");
        let room = c.create_room(None).expect("a room");
        assert_eq!(room, 2);
        c.room_mut(room).expect("it").trophies[7] = Some(trophy(60));
    })
}

#[test]
fn losing_power_at_any_step_keeps_every_trophy() {
    let before: Vec<i32> = (0..24).chain([50, 60]).collect();
    for (name, change) in changes() {
        let mut finished = false;
        for steps in 0..40 {
            let mut card = full_card();
            card.power = Some(steps);
            finished = change(&mut CardFiles::new(&mut card, SAV));
            // The console starts again.
            card.power = None;
            let mut now = all(&mut card, PC);
            if name == "overflow" {
                // All of the hunt or none of it, its score included.
                let hunt = now.len() == before.len() + 2;
                let score = settled(&mut card, PC).save.score;
                assert_eq!(score == 5000, hunt, "{name} at {steps}");
                assert!(hunt || !finished);
                now.retain(|n| ![70, 71].contains(n));
            }
            assert_eq!(now, before, "{name} at {steps}");
            if finished && steps > 0 && card.power.is_none() {
                break;
            }
        }
        assert!(finished, "{name} never finished");
    }
}

#[test]
fn viewing_another_room_cut_short_keeps_both_rooms() {
    for steps in 0..14 {
        let mut card = full_card();
        card.power = Some(steps);
        let _ = commit(&mut CardFiles::new(&mut card, SAV), PC, None, |c| {
            c.set_active_room(2)
        });
        card.power = None;
        let col = settled(&mut card, PC).collection;
        let first: Vec<i32> = col.rooms[0]
            .trophies
            .iter()
            .flatten()
            .map(|t| t.score)
            .collect();
        assert_eq!(first, (0..24).collect::<Vec<_>>(), "at {steps}");
        assert_eq!(col.rooms[1].trophies[7], Some(trophy(60)), "at {steps}");
        assert_eq!(col.rooms[1].occupied_count(), 1, "at {steps}");
    }
}

/// `card`, whose save can't be replaced.
struct NoSave<'a>(&'a mut Card);

impl HunterFiles for NoSave<'_> {
    fn read(&mut self, which: HunterFile) -> Result<Option<Vec<u8>>, String> {
        CardFiles::new(self.0, SAV).read(which)
    }
    fn write(&mut self, which: HunterFile, bytes: &[u8]) -> Result<(), String> {
        if which == HunterFile::Save {
            return Err("card full".to_string());
        }
        CardFiles::new(self.0, SAV).write(which, bytes)
    }
    fn keep_first_version(&mut self, bytes: &[u8]) -> Result<(), String> {
        CardFiles::new(self.0, SAV).keep_first_version(bytes)
    }
}

use crate::save_file::trophies::{HunterFile, HunterFiles};

#[test]
fn a_failed_second_write_is_finished_at_start() {
    let mut card = full_card();
    let mut room = save_with(0, 24);
    room.score = 4321;
    let unsaved =
        store_hunt(&mut NoSave(&mut card), PC, Some(&room), &[trophy(70)]).expect_err("fails");
    assert_eq!(unsaved.why, "card full");
    assert_eq!(unsaved.kept.expect("kept").places, [Place::Archive]);
    // The next start still can't write: the hunter reads as saved.
    let waits = settle(&mut NoSave(&mut card), PC)
        .expect("fine")
        .expect("it");
    assert!(waits.waits.is_some());
    assert_eq!(waits.hunter.save.score, 4321);
    // Then it can.
    let hunter = settled(&mut card, PC);
    assert_eq!(hunter.save.score, 4321);
    assert_eq!(all(&mut card, PC).iter().filter(|&&n| n == 70).count(), 1);
    let file = CollectionFile::decode(card.get(TRM).expect("there"), PC).expect("readable");
    assert_eq!(file.staged, None, "nothing is left staged");
}

#[test]
fn a_hunt_given_up_is_taken_back_out() {
    let mut card = full_card();
    let before = all(&mut card, PC);
    let mut room = save_with(0, 24);
    room.score = 4321;
    let unsaved =
        store_hunt(&mut NoSave(&mut card), PC, Some(&room), &[trophy(70)]).expect_err("fails");
    let undo = unsaved.kept.expect("kept").undo;
    withdraw(&mut NoSave(&mut card), &undo).expect("written");
    assert_eq!(all(&mut card, PC), before);
    assert_ne!(settled(&mut card, PC).save.score, 4321);
}

#[test]
fn a_failed_first_write_changes_nothing() {
    for (name, change) in changes() {
        let mut card = full_card();
        let files = card.files.clone();
        card.full = true;
        assert!(!change(&mut CardFiles::new(&mut card, SAV)), "{name}");
        assert_eq!(card.files, files, "{name}");
    }
    let mut card = full_card();
    card.full = true;
    let outcome = commit(&mut CardFiles::new(&mut card, SAV), PC, None, |c| {
        c.move_room_to_archive(1, 0)
    });
    assert_eq!(
        outcome,
        Commit::Refused(Refusal::Write(
            "Could not write trophy00.trm: card full".to_string()
        ))
    );
}

#[test]
fn a_newer_save_is_not_replaced_by_a_staged_one() {
    let mut card = full_card();
    // The archived trophy moves to a stand another one left; the save fails.
    put(&mut card, SAV, sav::write(&save_with(0, 23)));
    let outcome = commit(&mut NoSave(&mut card), PC, None, |c| {
        c.move_archive_to_room(0, 1, 23)
    });
    assert!(matches!(outcome, Commit::KeptWillRetry(..)));
    // An older build then hunts from the old save.
    let mut newer = save_with(0, 23);
    newer.bodies[22] = trophy(80);
    newer.score = 9000;
    put(&mut card, SAV, sav::write(&newer));
    let hunter = settled(&mut card, PC);
    assert_eq!(hunter.save, newer);
    let waiting: Vec<i32> = hunter
        .collection
        .pending_overflow
        .iter()
        .map(|p| p.trophy.score)
        .collect();
    // The archived one, and the one the older build replaced, which was in
    // the staged room too.
    assert_eq!(waiting, [22, 50]);
    // Settled once.
    assert_eq!(settled(&mut card, PC), hunter);
}

#[test]
fn an_unreadable_collection_closes_the_archive() {
    let mut card = full_card();
    let mut damaged = card.get(TRM).expect("there").to_vec();
    damaged[40] ^= 1;
    put(&mut card, TRM, damaged);
    let files_before = card.files.clone();
    let files = &mut CardFiles::new(&mut card, SAV);
    assert!(settle(files, PC).is_err());
    assert!(open(files, PC, &hunter()).is_err());
    let outcome = commit(files, PC, None, |c| c.move_room_to_archive(1, 0));
    assert!(matches!(outcome, Commit::Refused(Refusal::Closed(_))));
    let refused = store_hunt(files, PC, Some(&save_with(0, 24)), &[trophy(70)]);
    assert!(refused.is_err_and(|e| e.kept.is_none()));
    assert_eq!(card.files, files_before);
    // Hunts go on by the original rules.
    let mut room = save_with(0, 24);
    room.score = 12;
    store_hunt(&mut CardFiles::new(&mut card, SAV), PC, Some(&room), &[]).expect("written");
    assert_eq!(card.get(TRM), Some(&files_before[1].1[..]));
    assert_eq!(
        sav::parse(card.get(SAV).expect("there")).expect("a save"),
        room
    );
}

#[test]
fn an_unreadable_save_is_left_alone() {
    let mut card = full_card();
    put(&mut card, SAV, b"junk".to_vec());
    let before = card.files.clone();
    let files = &mut CardFiles::new(&mut card, SAV);
    assert!(settle(files, PC).is_err());
    assert!(store_hunt(files, PC, Some(&hunter()), &[]).is_err());
    assert_eq!(card.files, before);
}

/// The first version's file of `col`: no staged save and no checksum.
fn first_version(col: &TrophyCollection) -> Vec<u8> {
    let mut v1 = CollectionFile::encode(col, None);
    v1.truncate(v1.len() - 9);
    v1[4..6].copy_from_slice(&1u16.to_le_bytes());
    v1
}

#[test]
fn v1_reads_and_is_kept_beside_the_first_v2_write() {
    let mut card = Card::default();
    let mut col = TrophyCollection::migrate_from_legacy(&save_with(0, 3), PC);
    col.archive.push(trophy(50)).expect("space");
    let v1 = first_version(&col);
    put(&mut card, SAV, sav::write(&save_with(0, 4)));
    put(&mut card, TRM, v1.clone());
    assert_eq!(all(&mut card, PC), [0, 1, 2, 3, 50]);
    assert_eq!(card.names(), [SAV, TRM], "reading writes nothing");
    for slot in 0..2 {
        done(commit(&mut CardFiles::new(&mut card, SAV), PC, None, |c| {
            c.move_room_to_archive(1, slot)
        }));
    }
    assert_eq!(card.get("sd/trophy00.trm.v1"), Some(&v1[..]));
    assert_eq!(all(&mut card, PC), [0, 1, 2, 3, 50]);
}

#[test]
fn over_cap_and_extra_rooms_survive_a_console_save() {
    let console = TrophyPlatform::N3ds;
    let mut card = card_with(&save_with(0, 24), |c| {
        c.archive.trophies = (0..120).map(|n| trophy(100 + n)).collect();
        let room = c.create_room(Some("North Hall".into())).expect("a room");
        c.room_mut(room).expect("it").trophies[7] = Some(trophy(60));
    });
    let files = &mut CardFiles::new(&mut card, SAV);
    let full = commit(files, console, None, |c| c.move_room_to_archive(1, 0));
    let full = matches!(
        full,
        Commit::Refused(Refusal::Rule(TrophyError::ArchiveFull { cap: 50 }))
    );
    assert!(full);
    done(commit(files, console, None, |c| c.delete_from_archive(119)));
    let col = settled(&mut card, PC).collection;
    assert_eq!(col.archive.len(), 119);
    assert_eq!(col.rooms[1].name, "North Hall");
    assert_eq!(col.rooms[1].trophies[7], Some(trophy(60)));
}

#[test]
fn a_new_hunter_does_not_get_an_old_archive() {
    let mut card = full_card();
    let old = card.get(TRM).expect("there").to_vec();
    card.files.retain(|(n, _)| n != SAV);
    put(&mut card, "sd/trophy00.trm.1", b"an older one".to_vec());
    clear_slot(&mut card, SAV).expect("cleared");
    assert_eq!(card.names(), ["sd/trophy00.trm.1", "sd/trophy00.trm.2"]);
    assert_eq!(card.get("sd/trophy00.trm.2"), Some(&old[..]));
    clear_slot(&mut card, SAV).expect("nothing to do");
}

#[test]
fn a_damaged_saves_collection_goes_to_the_slots_next_hunter() {
    let mut card = full_card();
    put(&mut card, SAV, b"junk".to_vec());
    discard(&mut card, SAV).expect("deleted");
    clear_slot(&mut card, SAV).expect("kept");
    // The hunter plays before the save is there.
    let console = TrophyPlatform::N3ds;
    let files = &mut CardFiles::new(&mut card, SAV);
    let opened = open(files, console, &hunter()).expect("open");
    assert_eq!(opened.hunter.collection.archive.len(), 25);
    done(commit(files, console, Some(&hunter()), |c| {
        c.move_archive_to_room(0, 1, 0)
    }));
    assert_eq!(all(&mut card, console).len(), 26);
    // It is this hunter's now: the next one does not get it.
    card.files.retain(|(n, _)| n != SAV);
    clear_slot(&mut card, SAV).expect("set aside");
    assert_eq!(card.names(), ["sd/trophy00.trm.1"]);
}

#[test]
fn a_recovery_copy_would_hold_the_hunt() {
    let mut card = full_card();
    let mut room = save_with(0, 24);
    room.score = 1;
    let files = &mut CardFiles::new(&mut card, SAV);
    let (bytes, note) = would_store(files, PC, Some(&room), &[trophy(70)]);
    assert_eq!(note, None);
    let col = CollectionFile::decode(&bytes.expect("bytes"), PC)
        .expect("readable")
        .collection;
    assert_eq!(col.archive.trophies, [trophy(50), trophy(70)]);
    // Around a collection that can't be read, only the hunt is known.
    put(&mut card, TRM, b"junk".to_vec());
    let files = &mut CardFiles::new(&mut card, SAV);
    let (bytes, note) = would_store(files, PC, Some(&room), &[trophy(70)]);
    assert!(note.is_some());
    let col = CollectionFile::decode(&bytes.expect("bytes"), PC)
        .expect("readable")
        .collection;
    assert_eq!(col.rooms[0].occupied_count(), ROOM_SLOTS);
    assert_eq!(col.archive.trophies, [trophy(70)]);
    // Without a collection or overflow there is nothing to add.
    let mut card = Card::default();
    let files = &mut CardFiles::new(&mut card, SAV);
    assert_eq!(would_store(files, PC, Some(&room), &[]), (None, None));
}

mod format {
    use super::*;

    fn decode(bytes: &[u8]) -> Result<CollectionFile, String> {
        CollectionFile::decode(bytes, PC)
    }

    #[test]
    fn huge_counts_are_refused() {
        let v1 = first_version(&TrophyCollection::new(PC));
        assert!(decode(&v1).is_ok());
        for at in [16, 20, 24] {
            let mut bytes = v1.clone();
            bytes[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            let e = decode(&bytes).expect_err("refused");
            assert!(e.contains("more than the file holds"), "{e}");
        }
    }

    #[test]
    fn a_used_next_room_id_is_raised() {
        let mut col = TrophyCollection::new(PC);
        let second = col.create_room(None).expect("a room");
        col.next_room_id = 1;
        let mut col = decode(&CollectionFile::encode(&col, None))
            .expect("readable")
            .collection;
        let third = col.create_room(None).expect("a room");
        assert!(third != 1 && third != second);
        assert!(decode(&CollectionFile::encode(&col, None)).is_ok());
    }

    #[test]
    fn a_flipped_byte_is_refused() {
        let mut col = TrophyCollection::migrate_from_legacy(&save_with(0, 2), PC);
        col.archive.push(trophy(9)).expect("space");
        let bytes = CollectionFile::encode(&col, None);
        for at in 0..bytes.len() {
            let mut bytes = bytes.clone();
            bytes[at] ^= 0x10;
            assert!(decode(&bytes).is_err(), "byte {at}");
        }
    }

    #[test]
    fn an_empty_trophy_is_refused() {
        let mut col = TrophyCollection::new(PC);
        col.archive.trophies.push(Trophy::default());
        assert!(decode(&CollectionFile::encode(&col, None)).is_err());
    }
}
