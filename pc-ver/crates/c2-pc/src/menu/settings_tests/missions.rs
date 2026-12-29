//! A Missions list longer than its screen: scrolled by keyboard, pad, wheel
//! and finger, from the terminal and from the original menu.

use super::*;
use crate::menu::terminal::Hit;

const MISSIONS: usize = 20;

/// The Missions list with more rows than fit, in the sizes `large` asks for,
/// opened through the original menu when `classic`.
fn list(root: &Path, large: bool, classic: bool) -> Rig {
    let mut world = String::from("area area1\nspawn s 300 300\nextraction x 700 700\n");
    for i in 0..MISSIONS {
        world.push_str(&format!(
            "mission m{i:02}\ntitle Errand {i:02}\nanimal Animal 01\nweapon Pistol\nkill 1\n"
        ));
    }
    let mut r = Rig::new(root);
    std::fs::write(root.join("game/HUNTDAT/_WORLD.TXT"), world).unwrap();
    r.hunter("Alpha");
    r.m.pc.dhc_large_menu = i32::from(large);
    if classic {
        r.m.pc.dhc_terminal = 0;
        r.m.screen = Screen::Main;
        r.m.open_missions_screen();
    } else {
        r.main_menu();
        let t = &mut r.m.term.as_mut().unwrap().term;
        let at = t
            .main_items()
            .iter()
            .position(|&i| i == c2_core::dhc::terminal::MainItem::Missions)
            .unwrap();
        t.act(Action::Pick(at));
    }
    r.frame();
    assert_eq!(r.term().screen, TScreen::Missions);
    assert_eq!(r.m.geom().compact, large);
    assert!(r.m.mission_shown() < MISSIONS);
    r
}

fn first(r: &Rig) -> usize {
    r.m.term.as_ref().unwrap().missions_scroll.first
}

/// The rows a pointer can reach, by their place in the list.
fn rows(r: &Rig) -> Vec<(usize, Rect)> {
    let hits = r.m.terminal_hits().into_iter();
    hits.filter_map(|(rect, h)| match h {
        Hit::Row(i) => Some((i, rect)),
        _ => None,
    })
    .collect()
}

fn in_view(r: &Rig) -> bool {
    rows(r).iter().any(|&(i, _)| i == r.term().mission_row())
}

menu_test! {
    fn keys_and_pad_keep_the_focused_mission_in_view(root) {
        for (large, classic) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut r = list(root, large, classic);
            let shown = r.m.mission_shown();
            assert_eq!(rows(&r).len(), shown);
            for _ in 0..MISSIONS {
                r.key(KeyCode::ArrowDown);
                assert!(in_view(&r), "{large} {classic}");
            }
            assert_eq!(first(&r), MISSIONS - shown);
            assert!(r.shows("ERRAND 19") || r.shows("Errand 19"), "{:?}", r.text());
            r.snapshot(&format!("missions-{large}-{classic}"));
            for _ in 0..MISSIONS {
                r.pad(Button::DPadUp);
                assert!(in_view(&r));
            }
            assert_eq!((first(&r), r.term().mission_row()), (0, 0));
            r.key(KeyCode::PageDown);
            assert!(r.term().mission_row() > 0 && in_view(&r));
        }
    }
}

menu_test! {
    fn the_wheel_scrolls_without_moving_the_focus(root) {
        let mut r = list(root, false, false);
        r.input.scroll = -30.0;
        r.frame();
        assert_eq!(first(&r), MISSIONS - r.m.mission_shown());
        assert_eq!(r.term().mission_row(), 0);
        let (track, thumb) = r.m.mission_scrollbar(first(&r), MISSIONS).unwrap();
        assert!((thumb.1 + thumb.3 - track.1 - track.3).abs() < 0.01);
        // A key at the list's end of the focus brings it back.
        r.key(KeyCode::ArrowUp);
        assert_eq!(first(&r), 0);
    }
}

menu_test! {
    fn a_swipe_scrolls_and_picks_nothing(root) {
        for classic in [false, true] {
            let mut r = list(root, true, classic);
            let area = r.m.mission_list();
            let x = area.0 + 100.0;
            r.drag((x, area.1 + area.3 - 20.0), (x, area.1 + 20.0));
            assert_eq!(r.term().screen, TScreen::Missions, "a swipe opens nothing");
            let at = first(&r);
            assert!(at >= 3, "{classic}: {at}");
            // A tap opens the row it lands on; Back keeps the place.
            let (i, rect) = rows(&r)[2];
            assert_eq!(i, at + 2);
            let tab = r.m.mission_tab(true);
            assert!(rect.3 >= 56.0 && tab.3 >= 56.0, "{rect:?} {tab:?}");
            r.tap(middle(rect));
            assert_eq!(r.term().screen, TScreen::Briefing);
            r.key(KeyCode::Escape);
            assert_eq!(r.term().screen, TScreen::Missions);
            assert_eq!((first(&r), r.term().mission_row()), (at, i), "{classic}");
        }
    }
}

menu_test! {
    fn reopening_from_the_original_menu_starts_at_the_top(root) {
        let mut r = list(root, false, true);
        r.input.scroll = -5.0;
        r.frame();
        assert!(first(&r) > 0);
        r.key(KeyCode::Escape);
        assert!(r.m.screen == Screen::Main);
        r.m.open_missions_screen();
        r.frame();
        assert_eq!((first(&r), r.term().mission_row()), (0, 0));
    }
}
