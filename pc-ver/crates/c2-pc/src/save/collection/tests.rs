use std::path::PathBuf;

use c2_core::save_file::trophies::Commit;
use c2_core::trophy_collection::{Place, Trophy, TrophyError, TrophyPlatform};
use c2_formats::sav::{self, Save};

use super::*;
use crate::save::pending::Pending;
use crate::save::{new_player, slot_path, store};

/// A data folder of this test thread's own. The run's queue is shared by the
/// tests, but each folder's files are only its own test's.
struct Data(PathBuf);

impl Data {
    fn new(name: &str) -> Self {
        let dir = crate::test_support::scratch_root()
            .join(format!("c2-trm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch folder");
        crate::save::isolate_thread(dir.clone());
        Data(dir)
    }

    fn sav(&self) -> PathBuf {
        slot_path(0)
    }

    /// The file `name.tmp` can't be made: `name` can't be written.
    fn block(&self, name: &str) {
        std::fs::create_dir(self.0.join(format!("{name}.tmp"))).expect("in the way");
    }

    fn unblock(&self, name: &str) {
        std::fs::remove_dir(self.0.join(format!("{name}.tmp"))).expect("cleared");
    }

    fn on_disk(&self) -> Save {
        sav::parse(&std::fs::read(self.sav()).expect("a save")).expect("readable")
    }

    fn collection(&self) -> TrophyCollection {
        let bytes = std::fs::read(path_of(&self.sav())).expect("a collection");
        CollectionFile::decode(&bytes, TrophyPlatform::current())
            .expect("readable")
            .collection
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        pending::lock(pending::queue()).forget(&self.sav());
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn trophy(score: i32) -> Trophy {
    Trophy {
        ctype: 1,
        score,
        scale: 1.0,
        ..Default::default()
    }
}

/// A hunter with trophies `scores` on the first stands.
fn hunter(scores: &[i32]) -> Save {
    let mut save = new_player("t", 0, 100);
    for (stand, score) in save.bodies.iter_mut().zip(scores) {
        *stand = trophy(*score);
    }
    save
}

fn opened(save: &Save) -> trophies::Hunter {
    match open(save) {
        Opened::Open(hunter) => *hunter,
        other => panic!("not open: {other:?}"),
    }
}

fn to_archive(save: &Save, slot: usize) -> Save {
    match change(save, |c| c.move_room_to_archive(c.active_room_id, slot)) {
        Commit::Done(_, hunter) => hunter.save,
        other => panic!("not written: {other:?}"),
    }
}

/// The bug behind the shared rules: the hub went by an old collection.
#[test]
fn hunt_then_reopen_hub_keeps_new_trophies() {
    let data = Data::new("reopen");
    let mut save = hunter(&[1, 2]);
    store(&save).expect("saved");
    save = to_archive(&save, 0);
    // A hunt writes only the save.
    save.bodies[2] = trophy(3);
    store(&save).expect("saved");
    let hub = opened(&save);
    assert_eq!(
        hub.collection.active_room().map(|r| r.occupied_count()),
        Some(2)
    );
    let save = to_archive(&hub.save, 1);
    assert_eq!(save.bodies[2].score, 3, "the hunt's trophy is there");
    assert_eq!(data.on_disk().bodies[2].score, 3);
    let archived: Vec<i32> = data
        .collection()
        .archive
        .trophies
        .iter()
        .map(|t| t.score)
        .collect();
    assert_eq!(archived, [1, 2]);
}

#[test]
fn hub_is_read_only_while_a_hunt_waits() {
    let data = Data::new("readonly");
    let save = hunter(&[1]);
    store(&save).expect("saved");
    data.block("trophy00.sav");
    assert!(store(&hunter(&[1, 2])).is_err());
    assert!(
        pending::lock(pending::queue()).failing(),
        "the notice shows"
    );
    assert!(matches!(open(&save), Opened::ViewOnly(_)));
    data.unblock("trophy00.sav");
    opened(&hunter(&[1, 2]));
    let written = data.on_disk().bodies[1].score;
    assert_eq!(written, 2, "written as the hub opened");
}

#[test]
fn a_change_whose_save_fails_is_kept_and_finished() {
    let data = Data::new("kept");
    let save = hunter(&[1, 2]);
    store(&save).expect("saved");
    data.block("trophy00.sav");
    let done = change(&save, |c| c.move_room_to_archive(1, 0));
    let Commit::KeptWillRetry(_, hunter, _) = done else {
        panic!("{done:?}");
    };
    assert_eq!(hunter.save.bodies[0].ctype, 0);
    assert_eq!(data.on_disk().bodies[0].score, 1, "still the old one");
    data.unblock("trophy00.sav");
    pending::lock(pending::queue())
        .flush(false)
        .expect("written");
    assert_eq!(data.on_disk().bodies[0].ctype, 0);
    assert_eq!(data.collection().archive.trophies, [trophy(1)]);
}

#[test]
fn a_change_whose_first_write_fails_changes_nothing() {
    let data = Data::new("refused");
    let save = hunter(&[1]);
    store(&save).expect("saved");
    data.block("trophy00.trm");
    let done = change(&save, |c| c.move_room_to_archive(1, 0));
    let Commit::Refused(why) = done else {
        panic!("{done:?}");
    };
    let why = why.to_string();
    assert!(why.contains("trophy00.trm"), "{why}");
    assert_eq!(data.on_disk().bodies[0].score, 1);
    assert!(!path_of(&data.sav()).exists());
    // One the rules refuse writes nothing either.
    let done = change(&save, |c| c.move_room_to_archive(1, 5));
    assert!(matches!(
        done,
        Commit::Refused(trophies::Refusal::Rule(TrophyError::SlotEmpty { .. }))
    ));
}

#[test]
fn an_unreadable_collection_closes_the_archive() {
    let data = Data::new("closed");
    let save = hunter(&[1]);
    store(&save).expect("saved");
    let trm = path_of(&data.sav());
    std::fs::write(&trm, b"not a collection").expect("written");
    let Opened::Closed(why) = open(&save) else {
        panic!("open");
    };
    assert!(why.contains("trophy00.trm"), "{why}");
    assert!(matches!(readiness(&save), Readiness::Closed(_)));
    assert!(!takes_overflow(0), "hunts use the original rules");
    assert!(first_warning(&save) && !first_warning(&save), "said once");
    store(&hunter(&[1, 2])).expect("the save is still written");
    assert_eq!(std::fs::read(&trm).expect("there"), b"not a collection");
}

/// Two hunts of a full room: the second must not lose the first's overflow,
/// and a retry must not add any twice.
#[test]
fn waiting_hunts_keep_their_overflow_and_add_it_once() {
    let data = Data::new("overflow");
    let full: Vec<i32> = (1..=24).collect();
    let save = hunter(&full);
    store(&save).expect("saved");
    data.block("trophy00.sav");
    let (sav, rec) = (data.sav(), data.sav().with_extension("rec"));
    let mut queue = Pending::default();
    let mut played = hunter(&full);
    played.score = 300;
    let first = queue.push((&sav, &rec), (Some(played), vec![trophy(100)]), None, true);
    for _ in 0..3 {
        assert!(queue.flush(true).is_err());
    }
    assert_eq!(queue.take_places(&[first]), [Place::Archive]);
    let mut richer = hunter(&full);
    richer.score = 500;
    queue.push((&sav, &rec), (Some(richer), vec![trophy(200)]), None, true);
    assert!(queue.flush(true).is_err());
    data.unblock("trophy00.sav");
    queue.flush(true).expect("written");
    assert_eq!(data.on_disk().score, 500);
    let mut archived: Vec<i32> = data
        .collection()
        .archive
        .trophies
        .iter()
        .map(|t| t.score)
        .collect();
    archived.sort_unstable();
    assert_eq!(archived, [100, 200]);
}

#[test]
fn leave_without_saving_takes_the_overflow_back() {
    let data = Data::new("leave");
    let full: Vec<i32> = (1..=24).collect();
    store(&hunter(&full)).expect("saved");
    data.block("trophy00.sav");
    let (sav, rec) = (data.sav(), data.sav().with_extension("rec"));
    let mut played = hunter(&full);
    played.score = 900;
    let mut queue = Pending::default();
    let id = queue.push((&sav, &rec), (Some(played), vec![trophy(100)]), None, true);
    assert!(queue.flush(true).is_err());
    assert_eq!(data.collection().archive.len(), 1);
    // While it can't be taken back the hunt stays, unless the player insists.
    data.block("trophy00.trm");
    assert!(queue.discard(&[id], false).is_err());
    assert!(queue.waiting(&[id]));
    data.unblock("trophy00.trm");
    queue.discard(&[id], false).expect("taken back");
    data.unblock("trophy00.sav");
    settle_slot(&sav);
    assert_eq!(data.on_disk().score, 100);
    assert!(data.collection().archive.is_empty());
}

#[test]
fn a_new_hunter_does_not_get_an_old_archive() {
    let data = Data::new("slot");
    let save = hunter(&[1]);
    store(&save).expect("saved");
    to_archive(&save, 0);
    // The hunter's save goes, their collection stays.
    std::fs::remove_file(data.sav()).expect("deleted");
    clear_slot(0);
    let new = new_player("new", 0, 100);
    store(&new).expect("saved");
    assert!(opened(&new).collection.archive.is_empty());
    assert!(data.0.join("trophy00.trm.1").exists(), "kept aside");
}

#[test]
fn deleting_a_hunter_takes_the_save_first() {
    let data = Data::new("delete");
    let save = hunter(&[1]);
    store(&save).expect("saved");
    to_archive(&save, 0);
    // A save that can't be deleted keeps its Archive.
    std::fs::rename(data.sav(), data.0.join("aside")).expect("moved");
    std::fs::create_dir(data.sav()).expect("in the way");
    assert!(crate::save::delete(0).is_err());
    assert!(path_of(&data.sav()).exists());
    std::fs::remove_dir(data.sav()).expect("cleared");
    std::fs::rename(data.0.join("aside"), data.sav()).expect("moved back");
    crate::save::delete(0).expect("deleted");
    assert!(!path_of(&data.sav()).exists() && !data.sav().exists());
}
