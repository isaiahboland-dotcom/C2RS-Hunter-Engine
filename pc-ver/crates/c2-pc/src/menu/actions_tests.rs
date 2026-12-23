use super::MainAction::*;
use super::*;

fn actions(o: Offer) -> Vec<MainAction> {
    o.entries().into_iter().map(|e| e.action).collect()
}

#[test]
fn classic_pc_menu_has_no_hardcore_entry_even_with_the_ruleset() {
    // `--classic` plays the original menu: no terminal, so no entry; the
    // instance's ruleset applies to every hunt instead.
    let o = Offer {
        hardcore_rules: true,
        hardcore_entry: false,
        ..Offer::default()
    };
    assert_eq!(actions(o), [Hunt, Trophy, Options, Stats, Credits, Quit]);
}

#[test]
fn pc_menu_offers_survival_hardcore_and_multiplayer_by_state() {
    let plain = Offer::default();
    assert!(!actions(plain).contains(&Survival));
    let full = Offer {
        survival: true,
        hardcore_rules: true,
        hardcore_entry: true,
        multiplayer: true,
        ..Offer::default()
    };
    assert_eq!(
        actions(full),
        [
            Hunt,
            HardcoreHunt,
            Survival,
            Trophy,
            Multiplayer,
            Options,
            Stats,
            Credits,
            Quit
        ]
    );
    // The entry needs the ruleset, not only the terminal.
    let no_rules = Offer {
        hardcore_rules: false,
        ..full
    };
    assert!(!actions(no_rules).contains(&HardcoreHunt));
    assert!(actions(full).iter().all(|a| full.offers(a)));
}

#[test]
fn mee_regions_7_and_8_are_survival_and_multiplayer_without_the_kit() {
    assert_eq!(region_action(false, 7), Some(Survival));
    assert_eq!(region_action(false, 8), Some(Multiplayer));
    assert_eq!(region_action(false, 9), None);
    let o = Offer::default();
    // Not offered: the click does nothing, and never opens MORE.
    assert!(!o.offers(&Survival) && !o.offers(&Multiplayer));
    assert!(!o.offers(&More));
}

#[test]
fn kit_regions_are_the_phone_buttons_and_the_overlays_more() {
    assert_eq!(region_action(true, 2), Some(Options));
    assert_eq!(region_action(true, 6), Some(Stats));
    assert_eq!(region_action(true, 7), Some(Survival));
    assert_eq!(region_action(true, 8), Some(More));
    assert_eq!(region_action(true, 9), Some(Back));
    assert_eq!(region_action(true, 10), Some(Profile));
    assert_eq!(region_action(true, 11), Some(Multiplayer));
    assert_eq!(region_action(false, 11), None);
    assert_eq!(region_action(true, 0), None);
    // The phone's own main menu has no MORE; the overlay's does.
    assert!(!Offer {
        kit: true,
        ..Offer::default()
    }
    .offers(&More));
    assert!(Offer {
        kit: true,
        overlay: true,
        ..Offer::default()
    }
    .offers(&More));
}

#[test]
fn kit_main_menus_hold_every_option() {
    // The phone's main menu: every option, Profile beside Quit.
    let main = Offer {
        kit: true,
        survival: true,
        ..Offer::default()
    };
    assert_eq!(
        actions(main),
        [Hunt, Survival, Trophy, Stats, Options, Credits, Profile, Quit]
    );
    let no_survival = Offer {
        survival: false,
        ..main
    };
    assert_eq!(
        actions(no_survival),
        [Hunt, Trophy, Stats, Options, Credits, Profile, Quit]
    );
    // The overlay: the PC's column, with MORE; its MORE page has Back.
    let overlay = Offer {
        overlay: true,
        ..main
    };
    assert_eq!(actions(overlay), [Hunt, Survival, Trophy, Profile, More]);
    let page = Offer {
        more: true,
        ..overlay
    };
    assert_eq!(actions(page), [Stats, Options, Credits, Quit, Back]);
    assert!(!main.offers(&More) && !main.offers(&Multiplayer) && !main.offers(&Missions));
}

#[test]
fn kit_menus_hold_multiplayer_when_offered() {
    let main = Offer {
        kit: true,
        multiplayer: true,
        ..Offer::default()
    };
    assert_eq!(actions(main).last(), Some(&Multiplayer));
    assert!(main.offers(&Multiplayer));
    let overlay = Offer {
        overlay: true,
        ..main
    };
    assert!(!actions(overlay).contains(&Multiplayer));
    let page = Offer {
        more: true,
        ..overlay
    };
    assert_eq!(
        actions(page),
        [Stats, Options, Credits, Multiplayer, Quit, Back]
    );
}

#[test]
fn classic_multiplayer_is_on_the_more_page_of_a_patched_board() {
    let base = Offer {
        multiplayer: true,
        ..Offer::default()
    };
    assert!(base.wants_more(true));
    let board = Offer {
        options_is_more: true,
        ..base
    };
    assert!(!actions(board).contains(&Multiplayer));
    let shown = Offer {
        more: true,
        ..board
    };
    assert_eq!(page(shown), ["OPTIONS", "", "MULTIPLAYER", "", "GO BACK"]);
    // Unpatched art has no MORE: the button stays under the board.
    assert!(!base.wants_more(false));
    assert!(actions(base).contains(&Multiplayer));
}

#[test]
fn missions_are_behind_more_on_the_patched_classic_board() {
    let main = Offer {
        survival: true,
        missions: true,
        options_is_more: true,
        ..Offer::default()
    };
    assert!(actions(main).contains(&More) && !actions(main).contains(&Missions));
    assert!(main.offers(&More));
    let page = Offer { more: true, ..main };
    assert!(actions(page).contains(&Missions) && actions(page).contains(&Back));
    assert!(page.offers(&Missions) && page.offers(&Back));
    // The phone's kit menus have none.
    let kit = Offer {
        kit: true,
        missions: true,
        ..Offer::default()
    };
    assert!(!actions(kit).contains(&Missions) && !kit.offers(&Missions));
}

#[test]
fn unpatched_board_has_a_missions_button_and_no_more_page() {
    let o = Offer {
        survival: true,
        missions: true,
        ..Offer::default()
    };
    assert!(actions(o).contains(&Missions) && !actions(o).contains(&More));
}

#[test]
fn more_page_back_returns_to_classic_board() {
    assert_eq!(region_action(false, 9), None);
    let page = Offer {
        more: true,
        missions: true,
        options_is_more: true,
        ..Offer::default()
    };
    assert!(page.offers(&Back));
    // Closing the page lists the board again, with MORE.
    let board = Offer {
        more: false,
        ..page
    };
    assert!(actions(board).contains(&More) && !actions(board).contains(&Back));
}

#[test]
fn more_is_not_offered_without_an_entry_behind_it() {
    // The kit has no MORE button: its main menu holds every option.
    let kit = Offer {
        kit: true,
        ..Offer::default()
    };
    assert!(!actions(kit).contains(&More));
    // Without the patch there is no MORE, only a Missions button.
    let o = Offer {
        missions: true,
        ..Offer::default()
    };
    assert!(!actions(o).contains(&More) && !o.offers(&More));
    assert!(actions(o).contains(&Missions));
}

#[test]
fn dhc_os_missions_entry_unchanged() {
    // The terminal's Missions entry is its own, not behind MORE.
    let src = include_str!("../../../c2-core/src/dhc/terminal/menu.rs");
    assert!(src.contains("MainItem::Missions"));
}

#[test]
fn patched_board_has_more_where_options_was() {
    let o = Offer {
        survival: true,
        options_is_more: true,
        ..Offer::default()
    };
    // MORE takes OPTIONS's place in the list; Settings is on its page.
    assert_eq!(actions(o), [Hunt, Trophy, More, Stats, Credits, Quit]);
    assert!(o.offers(&More));
    // Offered even with no mission (the page still holds Settings).
    assert!(Offer {
        options_is_more: true,
        ..Offer::default()
    }
    .offers(&More));
}

#[test]
fn survival_hardcore_and_missions_are_only_on_the_more_page() {
    let board = Offer {
        survival: true,
        hardcore_rules: true,
        hardcore_entry: true,
        missions: true,
        options_is_more: true,
        ..Offer::default()
    };
    let page = Offer {
        more: true,
        ..board
    };
    for a in [Survival, HardcoreHunt, Missions] {
        assert!(!actions(board).contains(&a), "{a:?} on the main board");
        assert!(actions(page).contains(&a), "{a:?} not on the MORE page");
    }
}

/// Labels of the page's five slots; `""` for a blank one.
fn page(o: Offer) -> Vec<&'static str> {
    o.more_slots()
        .iter()
        .map(|s| s.as_ref().map_or("", |e| e.label))
        .collect()
}

/// Every on/off combination of Survival, Hardcore Hunt and Missions.
fn combos() -> impl Iterator<Item = (bool, bool, bool, Offer)> {
    (0..8).map(|n| {
        let (s, h, m) = (n & 1 != 0, n & 2 != 0, n & 4 != 0);
        let base = Offer {
            survival: s,
            hardcore_rules: h,
            hardcore_entry: h,
            missions: m,
            ..Offer::default()
        };
        let more = base.wants_more(true);
        (
            s,
            h,
            m,
            Offer {
                options_is_more: more,
                ..base
            },
        )
    })
}

#[test]
fn more_page_has_five_slots_in_the_main_boards_positions() {
    let all = Offer {
        more: true,
        survival: true,
        hardcore_rules: true,
        hardcore_entry: true,
        missions: true,
        options_is_more: true,
        ..Offer::default()
    };
    assert_eq!(
        page(all),
        [
            "OPTIONS",
            "SURVIVAL",
            "HARDCORE HUNT",
            "MISSIONS",
            "GO BACK"
        ]
    );
    assert_eq!(
        actions(all),
        [Options, Survival, HardcoreHunt, Missions, Back]
    );
    // Survival only: the others are blank; Options and Go Back remain.
    let survival = Offer {
        hardcore_rules: false,
        missions: false,
        ..all
    };
    assert_eq!(page(survival), ["OPTIONS", "SURVIVAL", "", "", "GO BACK"]);
    assert_eq!(actions(survival), [Options, Survival, Back]);
}

#[test]
fn more_button_follows_what_the_pack_offers() {
    for (s, h, m, o) in combos() {
        let any = s || h || m;
        assert_eq!(o.options_is_more, any, "{s} {h} {m}");
        let board = actions(o);
        if any {
            // MORE replaces OPTIONS; Options is on the page.
            assert!(board.contains(&More) && !board.contains(&Options));
            assert!(o.offers(&More));
            let slots = page(Offer { more: true, ..o });
            assert_eq!(slots[0], "OPTIONS");
            assert_eq!(slots[4], "GO BACK");
            assert_eq!(!slots[1].is_empty(), s);
            assert_eq!(!slots[2].is_empty(), h);
            assert_eq!(!slots[3].is_empty(), m);
        } else {
            // Nothing behind it: plain OPTIONS, vanilla art, no MORE.
            assert!(board.contains(&Options) && !board.contains(&More));
            assert!(!o.offers(&More));
        }
    }
    // Hardcore needs the entry and the ruleset, as on the board.
    let rules_only = Offer {
        hardcore_rules: true,
        ..Offer::default()
    };
    assert!(!rules_only.wants_more(true));
    // An unpatched board (or the kit) never swaps OPTIONS.
    assert!(!Offer {
        survival: true,
        ..Offer::default()
    }
    .wants_more(false));
    assert!(!Offer {
        kit: true,
        survival: true,
        ..Offer::default()
    }
    .wants_more(true));
}

#[test]
fn kit_and_unpatched_boards_keep_options() {
    // The phone's main menu and the unpatched (`--classic`) board keep Options.
    let kit = Offer {
        kit: true,
        options_is_more: false,
        ..Offer::default()
    };
    assert_eq!(
        actions(kit),
        [Hunt, Trophy, Stats, Options, Credits, Profile, Quit]
    );
    assert_eq!(region_action(false, 2), Some(Options));
    assert!(actions(Offer::default()).contains(&Options));
    assert!(!actions(Offer::default()).contains(&More));
}

#[test]
fn nothing_behind_more_keeps_the_vanilla_classic_board() {
    // Patched art, but no survival, hardcore entry or mission (the ruleset
    // alone, or hardcore without its entry, does not count): the board is
    // the vanilla one, OPTIONS in region 2, no MORE and no page.
    for (rules, entry) in [(false, false), (true, false), (false, true)] {
        let o = Offer {
            hardcore_rules: rules,
            hardcore_entry: entry,
            ..Offer::default()
        };
        assert!(!o.wants_more(true), "{rules} {entry}");
        assert_eq!(actions(o), actions(Offer::default()));
        assert!(actions(o).contains(&Options) && !actions(o).contains(&More));
        assert!(!o.offers(&More) && !o.offers(&Back));
        assert_eq!(region_action(false, 2), Some(Options));
    }
}
