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
#[ignore = "requires an available wgpu adapter"]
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
#[ignore = "requires an available wgpu adapter"]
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
#[ignore = "requires an available wgpu adapter"]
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
#[ignore = "requires an available wgpu adapter"]
fn the_original_menus_missions_have_the_plain_briefing() {
    in_child(
        concat!(
            module_path!(),
            "::the_original_menus_missions_have_the_plain_briefing"
        ),
        from_the_original_menu,
    );
}

/// Each dinosaur the open briefing cycles through, as "1/3 NAME LABEL".
fn cycle(r: &mut Rig) -> Vec<(String, String)> {
    let count = r.m.briefing().expect("open").shows.len();
    (0..count)
        .map(|_| {
            let b = r.m.briefing().unwrap();
            let s = &b.shows[r.term().brief_show()];
            let (name, role) = (s.name.clone(), s.role.label());
            assert!(r.shows(&name.to_uppercase()), "{name}: {:?}", r.text());
            r.key(KeyCode::ArrowRight);
            (name, role)
        })
        .collect()
}

/// The made-up game with models, so its animals can come unpicked.
fn with_models(root: &Path, lines: &str, secret_dinos: i32) -> Rig {
    let mut r = list(root, true, &[]);
    let huntdat = root.join("game/HUNTDAT");
    let characters: String = (0..ANIMALS)
        .map(|i| {
            let file = format!("a{i:02}.car");
            std::fs::write(huntdat.join(&file), []).unwrap();
            let ai = 10 + i;
            format!("{{\n name = 'Animal {i:02}'\n file = '{file}'\n ai = {ai}\n price = 1\n}}\n")
        })
        .collect();
    std::fs::write(
        huntdat.join("_RES.TXT"),
        format!("weapons {{\n}}\ncharacters {{\n{characters}}}\nprices {{\n area = 0\n}}\n"),
    )
    .unwrap();
    let world = c2_formats::world::World::parse(
        format!("area area1\nspawn s 300 300\nextraction x 700 700\nmission e1\n{lines}")
            .as_bytes(),
    );
    r.m.pc.secret_dinos = secret_dinos;
    let t = &mut r.m.term.as_mut().unwrap().term;
    t.offer_missions(
        c2_core::dhc::missions::Missions::from_world(&world),
        c2_core::dhc::missions::State::default(),
    );
    r.key(KeyCode::Enter);
    assert_eq!(r.term().screen, TScreen::Briefing);
    r
}

const TARGET: &str = "animal Animal 01\nweapon Pistol\nkill 2 Animal 01\n";

fn everything_in_the_hunt(root: &Path) {
    let mut r = with_models(root, TARGET, 1);
    assert!(r.shows("1/7"), "{:?}", r.text());
    r.key(KeyCode::ArrowRight);
    r.snapshot("briefing-unlicensed");
    r.key(KeyCode::ArrowLeft);
    let all = cycle(&mut r);
    // An original game draws from its first seven species.
    let names: Vec<&str> = all.iter().map(|a| a.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "Animal 01",
            "Animal 00",
            "Animal 02",
            "Animal 03",
            "Animal 04",
            "Animal 05",
            "Animal 06"
        ]
    );
    assert_eq!(all[0].1, "TARGET x2");
    assert!(all[1..].iter().all(|a| a.1 == "UNLICENSED"), "{all:?}");
    // "Secret dinosaurs" at none: the hunt brings only the targets.
    let mut r = with_models(root, TARGET, 0);
    assert_eq!(cycle(&mut r).len(), 1);
    assert!(!r.text().iter().any(|l| l == "1/1"), "{:?}", r.text());
    // Hidden ones are not counted, the target is shown all the same.
    let hide = "brief_hide Animal 01\nbrief_hide Animal 03\n";
    let mut r = with_models(root, &format!("{TARGET}{hide}"), 1);
    assert!(r.shows("1/6") && !cycle(&mut r).iter().any(|a| a.0 == "Animal 03"));
}

#[test]
#[ignore = "requires an available wgpu adapter"]
fn the_showcase_has_every_animal_the_hunt_may_bring() {
    in_child(
        concat!(
            module_path!(),
            "::the_showcase_has_every_animal_the_hunt_may_bring"
        ),
        everything_in_the_hunt,
    );
}

fn nothing_to_show(root: &Path) {
    for advanced in [0, 1] {
        let lines = "kind extract\nanimal Animal 01\nweapon Pistol\nbrief_hide_all on\n";
        let mut r = with_models(root, lines, 1);
        r.m.pc.dhc_advanced = advanced;
        r.frame();
        assert!(r.m.briefing().unwrap().shows.is_empty());
        assert!(r.shows("NOT REVEALED"), "{:?}", r.text());
        assert!(!r
            .text()
            .iter()
            .any(|l| l.contains("ANIMAL 0") || l == "0/0"));
        r.snapshot(&format!("briefing-hidden-{advanced}"));
        r.key(KeyCode::ArrowRight);
        r.key(KeyCode::ArrowLeft);
        r.key(KeyCode::Enter);
        assert!(r.m.launch.is_some(), "it still starts");
    }
}

#[test]
#[ignore = "requires an available wgpu adapter"]
fn a_briefing_that_hides_every_dinosaur_says_so() {
    in_child(
        concat!(
            module_path!(),
            "::a_briefing_that_hides_every_dinosaur_says_so"
        ),
        nothing_to_show,
    );
}
