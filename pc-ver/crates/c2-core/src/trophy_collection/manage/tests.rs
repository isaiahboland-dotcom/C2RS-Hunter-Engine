use super::*;
use crate::text::Lang;
use crate::trophy_collection::{PendingTrophy, TrophyPlatform, TrophyRoom};
#[cfg(not(feature = "std"))]
use alloc::{format, vec};

const CONSOLES: [TrophyPlatform; 2] = [TrophyPlatform::N3ds, TrophyPlatform::WiiU];

fn trophy(score: i32) -> Trophy {
    Trophy {
        ctype: 1,
        score,
        ..Trophy::default()
    }
}

/// `room` trophies on the stands (scores from 0) and `archive` in the
/// Archive (from 1000).
fn manager(platform: TrophyPlatform, room: usize, archive: usize) -> Manager {
    let mut col = TrophyCollection::new(platform);
    for (i, stand) in col.rooms[0].trophies.iter_mut().take(room).enumerate() {
        *stand = Some(trophy(i as i32));
    }
    for i in 0..archive {
        col.archive.trophies.push(trophy(1000 + i as i32));
    }
    Manager::new(col, 7, platform == TrophyPlatform::N3ds, false)
}

/// With trophies waiting (scores from 5000).
fn waiting(platform: TrophyPlatform, room: usize, archive: usize, n: i32) -> Manager {
    let mut col = manager(platform, room, archive).collection;
    col.pending_overflow = (0..n)
        .map(|i| PendingTrophy {
            trophy: trophy(5000 + i),
        })
        .collect();
    Manager::new(col, 7, platform == TrophyPlatform::N3ds, false)
}

/// Presses, writing what it answers with to a copy as a console does.
fn press(m: &mut Manager, press: Press) -> Pressed {
    let answer = m.press(press);
    if let Pressed::Write(change) = answer {
        let mut col = m.collection.clone();
        match change.apply(&mut col) {
            Ok(done) => m.wrote(col, done, |t| format!("Animal {}", t.score)),
            Err(e) => m.refused(&Refusal::Rule(e)),
        }
    }
    answer
}

fn scores(m: &Manager) -> Vec<i32> {
    m.shown()
        .iter()
        .filter_map(|(spot, _)| m.trophy(*spot).map(|t| t.score))
        .collect()
}

fn total(m: &Manager) -> usize {
    m.len(Tab::Room) + m.len(Tab::Archive) + m.waiting()
}

#[test]
fn console_moves_room_to_archive_until_the_cap() {
    for platform in CONSOLES {
        let cap = platform.archive_cap();
        let mut m = manager(platform, 3, cap - 2);
        press(&mut m, Press::Tab(Tab::Room));
        for left in [2, 1] {
            assert!(m.can_move());
            assert!(matches!(press(&mut m, Press::Move), Pressed::Write(_)));
            assert_eq!(m.len(Tab::Room), left);
        }
        assert_eq!(
            m.notice.as_deref(),
            Some(&*format!("Moved to Archive ({cap}/{cap})."))
        );
        // The next one is refused and the room unchanged.
        assert!(!m.can_move());
        assert_eq!(press(&mut m, Press::Move), Pressed::Redraw);
        assert!(m.notice.as_ref().is_some_and(|n| n.contains("Swap With")));
        assert_eq!((m.len(Tab::Room), m.len(Tab::Archive)), (1, cap));
    }
}

#[test]
fn swap_works_at_the_cap() {
    for platform in CONSOLES {
        let cap = platform.archive_cap();
        for tab in Tab::ALL {
            let mut m = manager(platform, ROOM_SLOTS, cap);
            press(&mut m, Press::Tab(tab));
            assert!(!m.can_move() && m.can_swap());
            press(&mut m, Press::Down);
            let mine = m.highlighted().expect("one").score;
            press(&mut m, Press::Swap);
            assert_eq!(m.list(), Some(tab.other()));
            assert_eq!(m.compared().expect("it").score, mine);
            let theirs = m.highlighted().expect("one").score;
            press(&mut m, Press::Act);
            assert_eq!(m.page, Page::Browse);
            assert_eq!(m.highlighted().expect("one").score, theirs, "in its place");
            assert_eq!((m.len(Tab::Room), m.len(Tab::Archive)), (ROOM_SLOTS, cap));
        }
    }
}

#[test]
fn an_archive_over_the_cap_only_lets_trophies_out() {
    let mut col = manager(TrophyPlatform::N3ds, 3, 120).collection;
    col.rooms.push(TrophyRoom::new(7, "PC room"));
    let mut m = Manager::new(col, 7, true, false);
    assert_eq!(m.tab_text(Tab::Archive), "Archive 120/50");
    assert_eq!(m.other_rooms(), 1);
    press(&mut m, Press::Move);
    assert_eq!((m.len(Tab::Room), m.len(Tab::Archive)), (4, 119));
    press(&mut m, Press::Sideways);
    press(&mut m, Press::Move);
    assert_eq!(m.len(Tab::Archive), 119);
}

#[test]
fn an_empty_side_says_so() {
    let mut m = manager(TrophyPlatform::WiiU, 0, 0);
    assert!(!m.can_move() && !m.can_swap() && !m.can_delete());
    for p in [Press::Move, Press::Swap, Press::Delete] {
        press(&mut m, p);
        assert_eq!(m.notice.as_deref(), Some("Archive is empty"));
        assert_eq!(m.page, Page::Browse);
    }
    let mut m = manager(TrophyPlatform::WiiU, 0, 1);
    press(&mut m, Press::Swap);
    assert_eq!(m.notice.as_deref(), Some("Trophy Room is empty"));
}

#[test]
fn deleting_asks_first_and_spares_a_locked_trophy() {
    for tab in Tab::ALL {
        let mut m = manager(TrophyPlatform::WiiU, 2, 2);
        press(&mut m, Press::Tab(tab));
        press(&mut m, Press::Delete);
        assert!(matches!(m.page, Page::Ask { yes: false, .. }));
        press(&mut m, Press::Act);
        assert_eq!(total(&m), 4, "the safe answer is focused");
        press(&mut m, Press::Delete);
        press(&mut m, Press::Sideways);
        press(&mut m, Press::Act);
        assert_eq!((m.len(tab), total(&m)), (1, 3));
    }
    let mut m = manager(TrophyPlatform::N3ds, 0, 1);
    m.collection.archive.trophies[0].set_locked(true);
    press(&mut m, Press::Delete);
    assert_eq!(m.page, Page::Browse);
    assert_eq!(m.notice.as_deref(), Some("Trophy is locked"));
}

#[test]
fn the_list_scrolls_pages_and_takes_taps() {
    let mut m = manager(TrophyPlatform::N3ds, 0, 20);
    assert!(m.scrolls());
    for _ in 0..7 {
        press(&mut m, Press::Down);
    }
    assert_eq!(scores(&m), (1001..1008).collect::<Vec<_>>());
    press(&mut m, Press::PageDown);
    assert_eq!(m.highlighted().expect("one").score, 1014);
    press(&mut m, Press::PageDown);
    assert_eq!(m.highlighted().expect("one").score, 1019);
    assert_eq!(scores(&m).len(), 7);
    press(&mut m, Press::Row(0));
    assert_eq!(m.highlighted().expect("one").score, 1013);
    for _ in 0..4 {
        press(&mut m, Press::PageUp);
    }
    assert_eq!(m.highlighted().expect("one").score, 1000);
    // A tap under the last row does nothing.
    let mut m = manager(TrophyPlatform::N3ds, 0, 2);
    assert_eq!(press(&mut m, Press::Row(5)), Pressed::Nothing);
    assert!(!m.scrolls());
}

#[test]
fn replacing_needs_an_unlocked_trophy() {
    for platform in CONSOLES {
        let cap = platform.archive_cap();
        let mut m = waiting(platform, ROOM_SLOTS, cap, 1);
        m.collection.archive.trophies[0].set_locked(true);
        assert!(matches!(m.page, Page::Waiting { .. }));
        assert_eq!(m.highlighted().expect("it").score, 5000);
        let row = |m: &Manager, c| m.choices().iter().position(|x| *x == c).expect("offered");
        let replace = row(&m, Choice::Replace);
        press(&mut m, Press::Row(replace));
        press(&mut m, Press::Act);
        assert_eq!(m.page, Page::Replace, "refused");
        assert_eq!(
            (m.waiting(), m.notice.as_deref()),
            (1, Some("Trophy is locked"))
        );
        // A room trophy that isn't locked, asked first.
        press(&mut m, Press::Sideways);
        press(&mut m, Press::Act);
        assert!(matches!(m.page, Page::Ask { yes: false, .. }));
        assert_eq!(m.compared().expect("it").score, 5000);
        press(&mut m, Press::Yes);
        assert_eq!((m.waiting(), m.page), (0, Page::Browse));
        assert_eq!(total(&m), ROOM_SLOTS + cap);
        assert_eq!(m.highlighted().expect("it").score, 5000);
    }
}

#[test]
fn waiting_trophies_are_settled_one_at_a_time() {
    let mut m = waiting(TrophyPlatform::N3ds, ROOM_SLOTS, 50, 2);
    // Both full: no space is offered.
    assert_eq!(m.choices()[0], Choice::MakeSpace);
    // Making space brings the choice back.
    press(&mut m, Press::Row(0));
    assert_eq!(m.page, Page::Browse);
    press(&mut m, Press::Delete);
    press(&mut m, Press::Yes);
    assert_eq!(
        (m.page, m.choices()[0]),
        (Page::Waiting { focus: 0 }, Choice::ToArchive)
    );
    press(&mut m, Press::Act);
    assert_eq!((m.waiting(), m.page), (1, Page::Waiting { focus: 0 }));
    // Discard asks; Back is no.
    press(&mut m, Press::Up);
    press(&mut m, Press::Up);
    press(&mut m, Press::Act);
    assert!(matches!(
        m.page,
        Page::Ask {
            ask: Ask::Discard,
            ..
        }
    ));
    press(&mut m, Press::Back);
    assert_eq!(m.waiting(), 1);
    assert_eq!(press(&mut m, Press::Back), Pressed::Close, "later");
    assert_eq!(m.waiting(), 1);
}

#[test]
fn a_stand_that_came_free_is_offered() {
    let mut m = waiting(TrophyPlatform::WiiU, ROOM_SLOTS - 1, 100, 1);
    assert_eq!(m.choices()[0], Choice::PutOnStand);
    press(&mut m, Press::Act);
    assert_eq!(m.notice.as_deref(), Some("Moved to stand #24"));
    assert_eq!((m.waiting(), m.page), (0, Page::Browse));
}

#[test]
fn nothing_changes_while_a_hunt_waits_to_be_written() {
    let col = waiting(TrophyPlatform::N3ds, 3, 3, 1).collection;
    let mut m = Manager::new(col, 7, true, true);
    assert_eq!(m.page, Page::Browse, "no choice to make yet");
    for p in [Press::Move, Press::Swap, Press::Delete] {
        press(&mut m, p);
        assert_eq!((m.page, total(&m)), (Page::Browse, 7));
    }
    assert_eq!(press(&mut m, Press::Down), Pressed::Redraw);
}

#[test]
fn a_refused_change_says_why_and_keeps_everything() {
    let why = Refusal::Write("SD card error -30".into());
    for (platform, line, reason) in [
        (
            TrophyPlatform::N3ds,
            "Not saved, nothing changed",
            Some("SD card error -30"),
        ),
        (
            TrophyPlatform::WiiU,
            "Not saved, nothing changed: SD card error -30",
            None,
        ),
    ] {
        let mut m = manager(platform, 3, 3);
        assert!(matches!(m.press(Press::Move), Pressed::Write(_)));
        m.refused(&why);
        assert_eq!(
            (m.notice.as_deref(), m.reason.as_deref()),
            (Some(line), reason)
        );
        assert_eq!((m.len(Tab::Room), m.len(Tab::Archive)), (3, 3));
    }
}

/// The 3DS's one-line texts with the longest values they get.
fn lines(text: impl Fn(Key, &[&dyn core::fmt::Display]) -> String) -> Vec<String> {
    vec![
        text(Key::TrophyArchiveArchiveFullShort, &[&200, &50]),
        text(Key::TrophyArchiveRoomFull, &[]),
        text(Key::TrophyArchiveRoomEmpty, &[]),
        text(Key::TrophyArchiveEmpty, &[]),
        text(Key::TrophyArchiveLocked, &[]),
        text(Key::TrophyArchiveMovedToStand, &[&24]),
        text(Key::TrophyArchiveMovedToArchive, &[&50, &50]),
        text(Key::TrophyArchiveSwappedWithStand, &[&24]),
        text(Key::TrophyArchiveNotSavedRevertedShort, &[]),
        text(Key::TrophyArchiveHuntNotSavedYet, &[]),
        text(Key::TrophyArchiveRoomFullInHunt, &[]),
        text(Key::TrophyArchiveClosedRules, &[]),
        text(Key::TrophyArchiveWaitingBeforeHunt, &[]),
        text(Key::TrophyArchiveWaitingTitle, &[]),
        text(Key::TrophyArchiveOtherRooms, &[&999]),
    ]
}

#[test]
fn english_3ds_notices_fit_the_line() {
    for lang in Lang::ALL {
        for line in lines(|key, args| crate::text::trf_in(lang, key, args)) {
            let long = line.chars().count();
            if lang == Lang::En {
                assert!(long <= SHORT_LINE, "{long}: {line}");
            } else if long > SHORT_LINE {
                #[cfg(feature = "std")]
                std::eprintln!("warning: {}: {long} characters: {line}", lang.code());
            }
        }
    }
    // Both tabs beside each other.
    let m = manager(TrophyPlatform::N3ds, ROOM_SLOTS, 200);
    for tab in Tab::ALL {
        assert!(m.tab_text(tab).chars().count() <= 18);
    }
}

/// The 3DS's question before the setting turns on: four lines of 34.
#[test]
fn english_3ds_question_fits_its_panel() {
    assert!(tr(Key::TrophyArchiveConsoleAskTitle).chars().count() <= 34);
    let mut lines = vec![0usize];
    for word in tr(Key::TrophyArchiveConsoleAskBody).split(' ') {
        let last = lines.last_mut().expect("one");
        let long = word.chars().count();
        if *last > 0 && *last + 1 + long > 34 {
            lines.push(long);
        } else {
            *last += long + usize::from(*last > 0);
        }
    }
    assert!(lines.len() <= 4, "{lines:?}");
}

#[test]
fn a_long_name_is_cut_and_not_the_sentence() {
    let name = "Tyrannosaurus Rex of the Forgotten Valley";
    for key in [
        Key::TrophyArchiveDeleted,
        Key::TrophyArchiveWaitingReplaceAsk,
        Key::TrophyArchiveWaitingDiscardAsk,
        Key::TrophyArchiveArchiveClosed,
    ] {
        let line = fit(key, name, SHORT_LINE);
        assert!(line.chars().count() <= SHORT_LINE, "{line}");
        let sentence = trf(key, &[&""]);
        assert!(line.ends_with(sentence.trim_start()) || line.starts_with(sentence.trim_end()));
        assert!(line.contains("Tyr"), "{line}");
    }
    assert_eq!(
        fit(Key::TrophyArchiveDeleted, "Rex", SHORT_LINE),
        "Deleted Rex"
    );
}
