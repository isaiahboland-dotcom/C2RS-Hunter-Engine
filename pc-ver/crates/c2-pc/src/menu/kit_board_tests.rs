//! The overlay's boards: which buttons they hold, and what a full-screen
//! panel leaves of the board under it.

use super::super::actions::{region_action, MainAction, Offer};
use super::*;
use MainAction::*;

fn overlay() -> Overlay {
    Overlay {
        picture: Pic {
            w: 1,
            h: 1,
            px: vec![0; 4],
        },
        column: (22.0, 214.0, 284.0, 350.0),
        stats: None,
    }
}

/// The buttons among `parts`, in order: what each does and its word.
fn buttons(parts: &[Part]) -> Vec<(MainAction, String)> {
    parts
        .iter()
        .filter_map(|p| match *p {
            Part::Button(id, _, _, word) => {
                Some((region_action(true, id).expect("a kit region"), word.into()))
            }
            _ => None,
        })
        .collect()
}

/// What the menu's logic offers on the board shown.
fn offered(offer: Offer) -> Vec<(MainAction, String)> {
    let entries = offer.entries().into_iter();
    entries.map(|e| (e.action, e.label.into())).collect()
}

fn actions(buttons: &[(MainAction, String)]) -> Vec<MainAction> {
    buttons.iter().map(|b| b.0.clone()).collect()
}

/// The PC's top-bar STATISTICS is a click area on the overlay's pages, not a
/// touch button: the MORE column has no Statistics of its own.
#[test]
fn the_overlay_keeps_the_pc_statistics_as_its_own_click_area() {
    let o = Overlay {
        stats: Some((300.0, 40.0, 200.0, 30.0)),
        ..overlay()
    };
    for parts in [
        main_menu_parts(false, false, Some(&o)),
        more_parts(&o, false),
    ] {
        assert!(parts.iter().any(|p| matches!(p, Part::Hit(6, _))));
        assert!(!actions(&buttons(&parts)).contains(&Stats));
    }
    let without = Overlay {
        stats: None,
        ..overlay()
    };
    assert!(!main_menu_parts(false, false, Some(&without))
        .iter()
        .any(|p| matches!(p, Part::Hit(6, _))));
}

/// The overlay's boards draw exactly the buttons the menu's logic offers.
#[test]
fn the_overlays_boards_show_what_is_offered() {
    let o = overlay();
    for (survival, multiplayer) in [(false, false), (false, true), (true, false), (true, true)] {
        let main = Offer {
            kit: true,
            overlay: true,
            survival,
            multiplayer,
            ..Offer::default()
        };
        let drawn = buttons(&main_menu_parts(survival, multiplayer, Some(&o)));
        assert_eq!(drawn, offered(main));
        if !survival {
            assert_eq!(actions(&drawn), [Hunt, Trophy, Profile, More]);
        }

        let page = Offer { more: true, ..main };
        let drawn = buttons(&more_parts(&o, multiplayer));
        assert_eq!(drawn, offered(page));
        assert_eq!(actions(&drawn).contains(&Multiplayer), multiplayer);
        assert_eq!(actions(&drawn).last(), Some(&Back));
    }
}

/// A question over a board (Quit) takes away the buttons under it, hit areas
/// and words included, and keeps its own.
#[test]
#[ignore = "needs a graphics adapter"]
fn a_full_screen_panel_clears_the_board_under_it() {
    let (gpu, _target) = Gpu::offscreen((64, 64)).expect("a graphics adapter");
    let mut hud = Hud::new(&gpu);
    let kit = Kit {
        dir: PathBuf::new(),
        sprites: BTreeMap::new(),
        atlases: Default::default(),
        title: None,
        body: None,
        heading: None,
    };
    let under = || {
        vec![
            Part::Button(3, (20.0, 20.0, 200.0, 60.0), "none", "UNDER"),
            Part::Words(20.0, 100.0, "WORDS", true),
        ]
    };
    let small = Part::Panel((0.0, 0.0, 400.0, 300.0));
    let over = Part::Button(1, (300.0, 400.0, 100.0, 40.0), "none", "YES");
    let mut board = |parts: Vec<Part>| {
        let b = kit.board(&mut hud, &gpu, &parts);
        let lit: Vec<usize> = (0..b.lit.len()).filter(|&i| b.lit[i].is_some()).collect();
        let words: Vec<String> = b.labels.iter().map(|l| l.text.clone()).collect();
        let at = |x, y| b.region(Some((x, y)));
        (lit, words, at(100.0, 50.0), at(350.0, 420.0), b.dim)
    };

    // A smaller panel is only a shade.
    let mut parts = under();
    parts.push(small);
    let words = ["UNDER", "WORDS"].map(String::from).to_vec();
    assert_eq!(board(parts), (vec![3], words, 3, 0, false));

    let mut parts = under();
    parts.push(Part::Panel(FULL));
    assert_eq!(board(parts), (vec![], vec![], 0, 0, true));

    let mut parts = under();
    parts.extend([Part::Panel(FULL), over]);
    assert_eq!(board(parts), (vec![1], vec!["YES".into()], 0, 1, true));
}
