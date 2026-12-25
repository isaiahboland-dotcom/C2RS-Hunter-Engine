//! Unit tests for the Multi-Trophy Room & Archive backend data model.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use c2_formats::sav::{Options, Save, Stats, TrophyItem};

use super::{
    DeleteRoomPolicy, OverflowOutcome, Trophy, TrophyCollection, TrophyError, TrophyPlatform,
    TrophySource, ARCHIVE_CAP_N3DS, ARCHIVE_CAP_PC_ANDROID, ARCHIVE_CAP_WIIU, DEFAULT_ROOM_NAME,
    ROOM_SLOTS,
};
use crate::save_file::{
    load_trophy_collection, store_trophy_collection, trophy_collection_path, Disk,
};

fn trophy(ctype: i32, score: i32) -> Trophy {
    TrophyItem {
        ctype,
        score,
        weight: ctype * 100 + score,
        ..Default::default()
    }
}

fn empty_save() -> Save {
    Save {
        player_name_raw: [0; 128],
        reg_number: 0,
        score: 0,
        rank: 0,
        last: Stats::default(),
        total: Stats::default(),
        bodies: [TrophyItem::default(); ROOM_SLOTS],
        options: Options::default(),
    }
}

fn fill_active_room(col: &mut TrophyCollection, base_score: i32) {
    let active = col.active_room_id;
    let Some(room) = col.room_mut(active) else {
        panic!("active room missing");
    };
    for (slot, entry) in room.trophies.iter_mut().enumerate() {
        *entry = Some(trophy(1, base_score + slot as i32));
    }
}

fn fill_archive_to(col: &mut TrophyCollection, count: usize, base_score: i32) {
    for i in 0..count {
        if let Err(e) = col.archive.push(trophy(2, base_score + i as i32)) {
            panic!("failed filling archive at {i}: {e}");
        }
    }
}

#[derive(Default)]
struct MemDisk {
    files: BTreeMap<String, Vec<u8>>,
}

impl Disk for MemDisk {
    fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.files.get(path).cloned())
    }

    fn exists(&mut self, path: &str) -> Result<bool, String> {
        Ok(self.files.contains_key(path))
    }

    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.files.insert(path.to_string(), bytes.to_vec());
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        let Some(data) = self.files.remove(from) else {
            return Err("not found".to_string());
        };
        self.files.insert(to.to_string(), data);
        Ok(())
    }

    fn remove(&mut self, path: &str) -> Result<(), String> {
        self.files.remove(path);
        Ok(())
    }

    fn make_dir(&mut self, _dir: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn platform_archive_caps_and_multi_room_policy() {
    assert_eq!(TrophyPlatform::Pc.archive_cap(), ARCHIVE_CAP_PC_ANDROID);
    assert_eq!(
        TrophyPlatform::Android.archive_cap(),
        ARCHIVE_CAP_PC_ANDROID
    );
    assert_eq!(TrophyPlatform::WiiU.archive_cap(), ARCHIVE_CAP_WIIU);
    assert_eq!(TrophyPlatform::N3ds.archive_cap(), ARCHIVE_CAP_N3DS);

    assert_eq!(ARCHIVE_CAP_PC_ANDROID, 200);
    assert_eq!(ARCHIVE_CAP_WIIU, 100);
    assert_eq!(ARCHIVE_CAP_N3DS, 50);

    assert!(TrophyPlatform::Pc.supports_multi_room());
    assert!(TrophyPlatform::Android.supports_multi_room());
    assert!(!TrophyPlatform::WiiU.supports_multi_room());
    assert!(!TrophyPlatform::N3ds.supports_multi_room());
}

#[test]
fn legacy_save_migration_preserves_exact_pedestal_positions() {
    let mut save = empty_save();
    let t0 = trophy(1, 100);
    let t5 = trophy(3, 500);
    let t23 = trophy(7, 2300);
    save.bodies[0] = t0;
    save.bodies[5] = t5;
    save.bodies[23] = t23;

    let col = TrophyCollection::migrate_from_legacy(&save, TrophyPlatform::Pc);
    assert_eq!(col.rooms.len(), 1);
    assert_eq!(col.active_room_id, 1);
    assert!(col.archive.is_empty());
    assert_eq!(col.archive.cap(), 200);
    assert!(col.pending_overflow.is_empty());

    let Some(room) = col.active_room() else {
        panic!("missing migrated room");
    };
    assert_eq!(room.name, DEFAULT_ROOM_NAME);
    assert_eq!(room.trophies.len(), ROOM_SLOTS);
    assert_eq!(room.occupied_count(), 3);
    assert_eq!(room.trophies[0], Some(t0));
    assert_eq!(room.trophies[5], Some(t5));
    assert_eq!(room.trophies[23], Some(t23));
    for (slot, trophy) in room.trophies.iter().enumerate() {
        if slot != 0 && slot != 5 && slot != 23 {
            assert_eq!(*trophy, None);
        }
    }

    let mut exported = empty_save();
    col.sync_to_legacy_save(&mut exported);
    assert_eq!(exported.bodies, save.bodies);
}

#[test]
fn binary_round_trip_and_corrupt_rejection() {
    let mut col = TrophyCollection::new(TrophyPlatform::Pc);
    let Ok(room2) = col.create_room(Some("Apex Hall".to_string())) else {
        panic!("create room failed");
    };
    assert_eq!(
        col.place_hunt_trophy(trophy(1, 10), Some(4)),
        Ok(OverflowOutcome::PlacedInRoom {
            room_id: 1,
            slot: 4
        })
    );
    assert!(col.archive.push(trophy(4, 999)).is_ok());
    assert!(col.set_active_room(room2).is_ok());
    assert_eq!(
        col.place_hunt_trophy(trophy(2, 20), Some(19)),
        Ok(OverflowOutcome::PlacedInRoom {
            room_id: room2,
            slot: 19
        })
    );

    let bytes = col.to_bytes();
    let Ok(parsed) = TrophyCollection::from_bytes(&bytes, TrophyPlatform::Pc) else {
        panic!("parse failed");
    };
    assert_eq!(parsed, col);

    assert!(TrophyCollection::from_bytes(b"NOPE", TrophyPlatform::Pc).is_err());
    assert!(TrophyCollection::from_bytes(&bytes[..bytes.len() - 1], TrophyPlatform::Pc).is_err());
    let mut trailing = bytes;
    trailing.push(0xAB);
    assert!(TrophyCollection::from_bytes(&trailing, TrophyPlatform::Pc).is_err());
}

#[test]
fn save_file_sidecar_opt_in_and_migration() {
    let mut disk = MemDisk::default();
    let mut save = empty_save();
    save.bodies[11] = trophy(6, 777);
    let sav_path = "saves/trophy00.sav";

    assert_eq!(trophy_collection_path(sav_path), "saves/trophy00.trm");

    // Flag OFF: returns Ok(None) and writes nothing.
    assert_eq!(
        load_trophy_collection(&mut disk, sav_path, &save, TrophyPlatform::Pc, false),
        Ok(None)
    );
    assert!(disk.files.is_empty());

    // Flag ON without sidecar: migrates legacy save into Trophy Room #1.
    let Ok(Some(mut col)) =
        load_trophy_collection(&mut disk, sav_path, &save, TrophyPlatform::WiiU, true)
    else {
        panic!("expected migrated collection");
    };
    assert_eq!(col.archive.cap(), 100);
    assert_eq!(
        col.active_room().and_then(|r| r.trophies[11]),
        Some(trophy(6, 777))
    );

    // Persist and reload.
    assert!(col.archive.push(trophy(2, 222)).is_ok());
    assert!(store_trophy_collection(&mut disk, sav_path, &col).is_ok());
    let Ok(Some(reloaded)) = load_trophy_collection(
        &mut disk,
        sav_path,
        &empty_save(),
        TrophyPlatform::WiiU,
        true,
    ) else {
        panic!("expected persisted collection");
    };
    assert_eq!(reloaded, col);

    // Corrupt existing sidecar is never overwritten.
    let mut bad_disk = MemDisk::default();
    bad_disk
        .files
        .insert("saves/trophy00.trm".to_string(), vec![1, 2, 3, 4]);
    assert!(store_trophy_collection(&mut bad_disk, sav_path, &col).is_err());
    assert_eq!(
        bad_disk.files.get("saves/trophy00.trm"),
        Some(&vec![1, 2, 3, 4])
    );
}

#[test]
fn full_room_auto_overflow_routes_to_archive_with_notification() {
    let mut pc = TrophyCollection::new(TrophyPlatform::Pc);
    fill_active_room(&mut pc, 100);
    fill_archive_to(&mut pc, 44, 500);

    let incoming = trophy(9, 999);
    let outcome = pc.place_hunt_trophy(incoming, None);
    assert_eq!(
        outcome,
        Ok(OverflowOutcome::SentToArchive {
            archive_index: 44,
            archive_count: 45,
            archive_cap: 200,
            notification: "Trophy Room full - sent to Archive (45/200)".to_string(),
        })
    );
    assert_eq!(pc.archive.len(), 45);
    assert_eq!(pc.archive.trophies[44], incoming);

    // Console caps: Wii U (100/100) and 3DS (50/50).
    let mut wiiu = TrophyCollection::new(TrophyPlatform::WiiU);
    fill_active_room(&mut wiiu, 100);
    fill_archive_to(&mut wiiu, 99, 500);
    assert_eq!(
        wiiu.place_hunt_trophy(incoming, None),
        Ok(OverflowOutcome::SentToArchive {
            archive_index: 99,
            archive_count: 100,
            archive_cap: 100,
            notification: "Trophy Room full - sent to Archive (100/100)".to_string(),
        })
    );

    let mut n3ds = TrophyCollection::new(TrophyPlatform::N3ds);
    fill_active_room(&mut n3ds, 100);
    fill_archive_to(&mut n3ds, 49, 500);
    assert_eq!(
        n3ds.place_hunt_trophy(incoming, None),
        Ok(OverflowOutcome::SentToArchive {
            archive_index: 49,
            archive_count: 50,
            archive_cap: 50,
            notification: "Trophy Room full - sent to Archive (50/50)".to_string(),
        })
    );
}

#[test]
fn commit_hunt_room_updates_slots_and_overflows_extras() {
    let mut col = TrophyCollection::new(TrophyPlatform::Pc);
    let mut bodies = [TrophyItem::default(); ROOM_SLOTS];
    for (i, b) in bodies.iter_mut().enumerate() {
        *b = trophy(1, 1000 + i as i32);
    }
    let extra1 = trophy(5, 5001);
    let extra2 = trophy(6, 6002);

    let outcomes = col.commit_hunt_room(&bodies, [TrophyItem::default(), extra1, extra2]);
    assert_eq!(outcomes.len(), 2);
    assert_eq!(col.archive.trophies, vec![extra1, extra2]);
    assert_eq!(
        col.active_room().map(|r| r.occupied_count()),
        Some(ROOM_SLOTS)
    );
}

#[test]
fn full_archive_triggers_swap_or_discard_and_never_drops_trophy() {
    for platform in [
        TrophyPlatform::Pc,
        TrophyPlatform::Android,
        TrophyPlatform::WiiU,
        TrophyPlatform::N3ds,
    ] {
        let cap = platform.archive_cap();
        let mut col = TrophyCollection::new(platform);
        fill_active_room(&mut col, 100);
        fill_archive_to(&mut col, cap, 500);

        let pending_t = trophy(8, 8888);
        let outcome = col.place_hunt_trophy(pending_t, None);
        assert!(matches!(outcome, Ok(OverflowOutcome::SwapOrDiscard(_))));
        assert_eq!(col.pending_overflow.len(), 1);
        assert_eq!(col.pending_overflow[0].trophy, pending_t);
        assert_eq!(col.archive.len(), cap);

        // Locked room slot refuses swap without consuming pending trophy.
        if let Some(room) = col.room_mut(1) {
            if let Some(slot0) = room.trophies[0].as_mut() {
                slot0.set_locked(true);
            }
        }
        assert_eq!(
            col.resolve_overflow_swap_room(0, 1, 0),
            Err(TrophyError::TrophyLocked)
        );
        assert_eq!(col.pending_overflow.len(), 1);

        // Swap with unlocked room slot succeeds.
        let displaced_room = col.resolve_overflow_swap_room(0, 1, 1);
        assert_eq!(displaced_room, Ok(trophy(1, 101)));
        assert_eq!(col.room(1).and_then(|r| r.trophies[1]), Some(pending_t));
        assert!(col.pending_overflow.is_empty());

        // Swap with archive entry succeeds.
        let pending_a = trophy(7, 7777);
        assert!(matches!(
            col.place_hunt_trophy(pending_a, None),
            Ok(OverflowOutcome::SwapOrDiscard(_))
        ));
        let displaced_arch = col.resolve_overflow_swap_archive(0, 0);
        assert_eq!(displaced_arch, Ok(trophy(2, 500)));
        assert_eq!(col.archive.trophies[0], pending_a);
        assert!(col.pending_overflow.is_empty());

        // Explicit discard removes the pending trophy.
        let pending_d = trophy(3, 3333);
        assert!(matches!(
            col.place_hunt_trophy(pending_d, None),
            Ok(OverflowOutcome::SwapOrDiscard(_))
        ));
        assert_eq!(col.resolve_overflow_discard(0), Ok(pending_d));
        assert!(col.pending_overflow.is_empty());
    }
}

#[test]
fn move_operations_across_archive_and_rooms() {
    let mut pc = TrophyCollection::new(TrophyPlatform::Pc);
    let Ok(r2) = pc.create_room(None) else {
        panic!("create room failed");
    };
    let t = trophy(4, 420);
    assert!(pc.archive.push(t).is_ok());

    // Archive -> Room.
    assert_eq!(pc.move_archive_to_room(0, 1, 3), Ok(()));
    assert!(pc.archive.is_empty());
    assert_eq!(pc.room(1).and_then(|r| r.trophies[3]), Some(t));

    // Room -> Room (occupied target fails atomically).
    assert!(pc.archive.push(trophy(2, 111)).is_ok());
    assert_eq!(pc.move_archive_to_room(0, r2, 7), Ok(()));
    assert_eq!(
        pc.move_room_to_room(1, 3, r2, 7),
        Err(TrophyError::SlotOccupied {
            room_id: r2,
            slot: 7
        })
    );
    assert_eq!(pc.room(1).and_then(|r| r.trophies[3]), Some(t));

    // Room -> Room (empty target succeeds).
    assert_eq!(pc.move_room_to_room(1, 3, r2, 8), Ok(()));
    assert_eq!(pc.room(1).and_then(|r| r.trophies[3]), None);
    assert_eq!(pc.room(r2).and_then(|r| r.trophies[8]), Some(t));

    // Room -> Archive fails atomically when archive is full.
    fill_archive_to(&mut pc, ARCHIVE_CAP_PC_ANDROID, 1000);
    assert_eq!(
        pc.move_room_to_archive(r2, 8),
        Err(TrophyError::ArchiveFull {
            cap: ARCHIVE_CAP_PC_ANDROID
        })
    );
    assert_eq!(pc.room(r2).and_then(|r| r.trophies[8]), Some(t));
}

#[test]
fn atomic_swap_with_works_on_all_platforms_including_full_archive() {
    for platform in [
        TrophyPlatform::Pc,
        TrophyPlatform::Android,
        TrophyPlatform::WiiU,
        TrophyPlatform::N3ds,
    ] {
        let cap = platform.archive_cap();
        let mut col = TrophyCollection::new(platform);
        fill_active_room(&mut col, 100);
        fill_archive_to(&mut col, cap, 500);

        let room_before = col.room(1).and_then(|r| r.trophies[5]);
        let arch_before = col.archive.trophies[cap - 1];

        // Archive <-> Room swap succeeds even at 100% cap.
        assert_eq!(
            col.swap_with(TrophySource::Archive { index: cap - 1 }, 1, 5),
            Ok(())
        );
        assert_eq!(col.room(1).and_then(|r| r.trophies[5]), Some(arch_before));
        assert_eq!(Some(col.archive.trophies[cap - 1]), room_before);

        // Failure atomicity: out-of-bounds archive index leaves room untouched.
        assert_eq!(
            col.swap_with(TrophySource::Archive { index: cap }, 1, 5),
            Err(TrophyError::ArchiveIndexOutOfBounds { index: cap })
        );
        assert_eq!(col.room(1).and_then(|r| r.trophies[5]), Some(arch_before));

        // Failure atomicity: empty target slot leaves archive untouched.
        if let Some(r) = col.room_mut(1) {
            r.trophies[10] = None;
        }
        assert_eq!(
            col.swap_with(TrophySource::Archive { index: 0 }, 1, 10),
            Err(TrophyError::SlotEmpty {
                room_id: 1,
                slot: 10
            })
        );
        assert_eq!(col.archive.trophies[0], trophy(2, 500));

        // Same-room swap works on all platforms.
        let s0 = col.room(1).and_then(|r| r.trophies[0]);
        let s1 = col.room(1).and_then(|r| r.trophies[1]);
        assert_eq!(
            col.swap_with(
                TrophySource::Room {
                    room_id: 1,
                    slot: 0
                },
                1,
                1
            ),
            Ok(())
        );
        assert_eq!(col.room(1).and_then(|r| r.trophies[0]), s1);
        assert_eq!(col.room(1).and_then(|r| r.trophies[1]), s0);
    }

    // Cross-room swap on PC/Android.
    let mut pc = TrophyCollection::new(TrophyPlatform::Pc);
    let Ok(r2) = pc.create_room(Some("Second Room".to_string())) else {
        panic!("create room failed");
    };
    let a = trophy(1, 111);
    let b = trophy(2, 222);
    if let Some(r) = pc.room_mut(1) {
        r.trophies[2] = Some(a);
    }
    if let Some(r) = pc.room_mut(r2) {
        r.trophies[9] = Some(b);
    }
    assert_eq!(
        pc.swap_with(
            TrophySource::Room {
                room_id: 1,
                slot: 2
            },
            r2,
            9
        ),
        Ok(())
    );
    assert_eq!(pc.room(1).and_then(|r| r.trophies[2]), Some(b));
    assert_eq!(pc.room(r2).and_then(|r| r.trophies[9]), Some(a));
}

#[test]
fn room_crud_pc_android_only_and_delete_policies() {
    // Consoles reject multi-room CRUD.
    for console in [TrophyPlatform::WiiU, TrophyPlatform::N3ds] {
        let mut col = TrophyCollection::new(console);
        assert_eq!(
            col.create_room(None),
            Err(TrophyError::UnsupportedOnPlatform)
        );
        assert_eq!(
            col.rename_room(1, "Renamed".to_string()),
            Err(TrophyError::UnsupportedOnPlatform)
        );
        assert_eq!(
            col.delete_room(1, DeleteRoomPolicy::RequireEmpty),
            Err(TrophyError::UnsupportedOnPlatform)
        );
    }

    let mut pc = TrophyCollection::new(TrophyPlatform::Pc);
    assert_eq!(
        pc.delete_room(1, DeleteRoomPolicy::RequireEmpty),
        Err(TrophyError::CannotDeleteLastRoom)
    );

    let Ok(r2) = pc.create_room(None) else {
        panic!("create room failed");
    };
    assert_eq!(pc.room(r2).map(|r| r.name.as_str()), Some("Trophy Room #2"));

    assert_eq!(
        pc.rename_room(r2, "   ".to_string()),
        Err(TrophyError::EmptyRoomName)
    );
    assert_eq!(pc.rename_room(r2, "  Ice Wing  ".to_string()), Ok(()));
    assert_eq!(pc.room(r2).map(|r| r.name.as_str()), Some("Ice Wing"));

    // Non-empty delete with RequireEmpty fails without mutating.
    if let Some(r) = pc.room_mut(r2) {
        r.trophies[0] = Some(trophy(1, 10));
        r.trophies[4] = Some(trophy(2, 20));
    }
    assert_eq!(
        pc.delete_room(r2, DeleteRoomPolicy::RequireEmpty),
        Err(TrophyError::RoomNotEmpty {
            room_id: r2,
            count: 2
        })
    );
    assert!(pc.room(r2).is_some());

    // Insufficient archive space fails atomically.
    fill_archive_to(&mut pc, ARCHIVE_CAP_PC_ANDROID - 1, 900);
    assert_eq!(
        pc.delete_room(r2, DeleteRoomPolicy::MoveContentsToArchive),
        Err(TrophyError::ArchiveInsufficientSpace {
            needed: 2,
            available: 1
        })
    );
    assert!(pc.room(r2).is_some());
    assert_eq!(pc.archive.len(), ARCHIVE_CAP_PC_ANDROID - 1);

    // Free space and delete active room: moves contents and switches active room.
    pc.archive.trophies.pop();
    assert!(pc.set_active_room(r2).is_ok());
    assert_eq!(
        pc.delete_room(r2, DeleteRoomPolicy::MoveContentsToArchive),
        Ok(2)
    );
    assert!(pc.room(r2).is_none());
    assert_eq!(pc.active_room_id, 1);
    assert_eq!(pc.archive.len(), ARCHIVE_CAP_PC_ANDROID);
}

#[test]
fn delete_from_room_and_archive_respects_locks() {
    let mut col = TrophyCollection::new(TrophyPlatform::Pc);
    let mut locked = trophy(3, 500);
    locked.set_locked(true);
    let unlocked = trophy(4, 600);

    if let Some(room) = col.room_mut(1) {
        room.trophies[0] = Some(locked);
        room.trophies[1] = Some(unlocked);
    }
    assert!(col.archive.push(locked).is_ok());
    assert!(col.archive.push(unlocked).is_ok());

    assert_eq!(
        col.delete_from_room(1, 2),
        Err(TrophyError::SlotEmpty {
            room_id: 1,
            slot: 2
        })
    );
    assert_eq!(col.delete_from_room(1, 0), Err(TrophyError::TrophyLocked));
    assert_eq!(col.room(1).and_then(|r| r.trophies[0]), Some(locked));
    assert_eq!(col.delete_from_room(1, 1), Ok(unlocked));
    assert_eq!(col.room(1).and_then(|r| r.trophies[1]), None);

    assert_eq!(
        col.delete_from_archive(5),
        Err(TrophyError::ArchiveIndexOutOfBounds { index: 5 })
    );
    assert_eq!(col.delete_from_archive(0), Err(TrophyError::TrophyLocked));
    assert_eq!(col.archive.len(), 2);
    assert_eq!(col.delete_from_archive(1), Ok(unlocked));
    assert_eq!(col.archive.len(), 1);
    assert_eq!(col.archive.trophies[0], locked);
}
