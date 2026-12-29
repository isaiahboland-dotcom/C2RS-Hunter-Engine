//! A mission's briefing, by keyboard, pad and touch, in the plain and the
//! advanced look.

use super::*;
use crate::menu::terminal::Hit;

const WORLD: &str = "area area1\nspawn s 300 300\nextraction x 700 700\n\
    mission e1\ntitle First steps\nanimal Animal 01\nweapon Pistol\nweapon Rifle\n\
    kill 2 Animal 01\ndino 5 5 Animal 02\nlimit 90\nammo 7 Pistol\ntranq off Pistol\n\
    mission h1\ntitle Last stand\ntier hard\nanimal Animal 03\nweapon Rifle\nkill 1\n";

/// The Missions list, for a hunter who has completed `done`.
fn list(root: &Path, advanced: bool, done: &[&str]) -> Rig {
    let mut r = Rig::new(root);
    std::fs::write(root.join("game/HUNTDAT/_WORLD.TXT"), WORLD).unwrap();
    r.hunter("Alpha");
    r.m.pc.dhc_advanced = i32::from(advanced);
    r.main_menu();
    let mut state = c2_core::dhc::missions::State::default();
    done.iter().for_each(|id| state.complete(id, 60));
    let t = &mut r.m.term.as_mut().unwrap().term;
    t.set_mission_state(state);
    let at = t
        .main_items()
        .iter()
        .position(|&i| i == c2_core::dhc::terminal::MainItem::Missions)
        .unwrap();
    t.act(Action::Pick(at));
    r.frame();
    assert_eq!(r.term().screen, TScreen::Missions);
    r
}

fn target(r: &Rig, want: fn(&Hit) -> bool) -> (f32, f32) {
    let hits = r.m.terminal_hits();
    middle(hits.iter().find(|(_, h)| want(h)).expect("a target").0)
}

fn both_looks(root: &Path) {
    for (advanced, large) in [(false, 0), (false, 1), (true, 0), (true, 1)] {
        let mut r = list(root, advanced, &[]);
        r.m.pc.dhc_large_menu = large;
        r.frame();
        // The sizes are taken when a frame is drawn.
        r.m.refresh_metrics();
        r.key(KeyCode::Enter);
        assert_eq!(r.term().screen, TScreen::Briefing);
        assert!(r.m.launch.is_none(), "the briefing first");
        for part in [
            "FIRST STEPS",
            "ANIMAL 01",
            "Pistol",
            "Tranq off",
            "START MISSION",
        ] {
            assert!(r.shows(part), "{part}: {:?}", r.text());
        }
        assert!(r.shows("Hunt 2:") && r.shows("TARGET x2"));
        r.snapshot(&format!("briefing-{advanced}-{large}"));
        r.key(KeyCode::ArrowRight);
        assert!(r.shows("ANIMAL 02") && r.shows("PLACED"));
        r.key(KeyCode::Escape);
        assert_eq!(r.term().screen, TScreen::Missions);
    }
}

#[test]
fn a_mission_opens_its_briefing_in_both_looks_and_sizes() {
    in_child(
        concat!(
            module_path!(),
            "::a_mission_opens_its_briefing_in_both_looks_and_sizes"
        ),
        both_looks,
    );
}

fn touch(root: &Path) {
    for large in [0, 1] {
        let mut r = list(root, true, &[]);
        r.m.pc.dhc_large_menu = large;
        r.m.refresh_metrics();
        r.tap(target(&r, |h| matches!(h, Hit::Row(0))));
        assert_eq!(r.term().screen, TScreen::Briefing);
        r.tap(target(&r, |h| matches!(h, Hit::BriefNext)));
        assert_eq!(r.term().brief_show(), 1);
        // A swipe the other way.
        r.drag((360.0, 400.0), (460.0, 400.0));
        assert_eq!(r.term().brief_show(), 0);
        r.tap(target(&r, |h| matches!(h, Hit::Back)));
        assert_eq!(r.term().screen, TScreen::Missions);
        r.tap(target(&r, |h| matches!(h, Hit::Row(0))));
        r.tap(target(&r, |h| matches!(h, Hit::Deploy)));
        let plan = r.m.launch.take().and_then(|l| l.mission).expect("started");
        assert_eq!(plan.id, "e1");
    }
}

#[test]
fn a_finger_browses_goes_back_and_starts() {
    in_child(
        concat!(module_path!(), "::a_finger_browses_goes_back_and_starts"),
        touch,
    );
}

fn locked(root: &Path) {
    let mut r = list(root, true, &[]);
    r.pad(Button::DPadRight);
    r.pad(Button::South);
    assert_eq!(r.term().screen, TScreen::Briefing);
    assert!(r.shows("LOCKED"));
    r.pad(Button::South);
    assert!(r.m.launch.is_none() && r.shows("MISSION LOCKED"));
    r.pad(Button::East);
    assert_eq!(r.term().screen, TScreen::Missions);
    // Open but not paid for: the unlock question comes over the briefing,
    // and the 3D model does not cover it.
    let mut r = list(root, true, &["e1"]);
    r.m.term.as_mut().unwrap().term.score = 5000;
    r.pad(Button::DPadRight);
    r.pad(Button::South);
    assert!(r.shows("UNLOCK"));
    r.pad(Button::South);
    assert!(r.term().unlock_ask().is_some());
    assert!(r.m.prep_view_rects().is_empty());
    r.pad(Button::East);
    assert!(r.term().unlock_ask().is_none());
    assert_eq!(r.term().screen, TScreen::Briefing);
    r.pad(Button::South);
    r.pad(Button::South);
    assert_eq!(r.term().briefed().map(|b| b.cost), Some(0));
    assert!(r.shows("START MISSION") && r.m.launch.is_none());
    // Playing costs nothing, whatever is left on the account.
    r.m.me_mut().unwrap().score = 0;
    r.pad(Button::South);
    assert!(r.m.launch.is_some());
}

#[test]
fn a_locked_mission_can_be_read_and_a_priced_one_unlocked_there() {
    in_child(
        concat!(
            module_path!(),
            "::a_locked_mission_can_be_read_and_a_priced_one_unlocked_there"
        ),
        locked,
    );
}

fn from_the_original_menu(root: &Path) {
    let mut r = list(root, true, &[]);
    r.m.pc.dhc_terminal = 0;
    r.m.screen = Screen::Main;
    r.m.open_missions_screen();
    r.frame();
    r.key(KeyCode::Enter);
    assert_eq!(r.term().screen, TScreen::Briefing);
    // The Advanced UI needs the terminal's look, so this is the plain one.
    assert!(r.m.prep_view_rects().is_empty() && r.shows("GO BACK"));
    r.key(KeyCode::Escape);
    r.key(KeyCode::Escape);
    assert!(r.m.screen == Screen::Main);
}

#[test]
fn the_original_menus_missions_have_the_plain_briefing() {
    in_child(
        concat!(
            module_path!(),
            "::the_original_menus_missions_have_the_plain_briefing"
        ),
        from_the_original_menu,
    );
}
