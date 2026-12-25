//! Every board of the menus, composed from its parts.

use super::pages::{main_menu_parts, more_parts, phone_main_parts, stats_popup_tail};
use super::*;

/// The menus' boards, composed.
pub(in crate::menu) struct Boards {
    pub main: Board,
    /// The overlay's MORE page (an empty board over the phone's art).
    pub more: Board,
    pub stats: Board,
    pub quit: Board,
    pub reg: Board,
    pub waiver: Board,
    pub delete: Board,
    pub options: Board,
    pub credits: Board,
    pub loading: Board,
}

impl Kit {
    /// The boards of the menus. A phone game's main menu is the phone's; a
    /// PC game with the overlay has the PC's picture and touch buttons in its
    /// column, with MORE. The statistics pop-up opens over the board it is
    /// asked from (the MORE page over an overlay).
    pub(in crate::menu) fn boards(
        &self,
        hud: &mut Hud,
        gpu: &Gpu,
        title: &str,
        survive: bool,
        multiplayer: bool,
        overlay: Option<&Overlay>,
    ) -> Boards {
        use Part::*;
        let main_parts = main_menu_parts(survive, multiplayer, overlay);
        let main = self.board(hud, gpu, &main_parts);
        let more = match overlay {
            Some(o) => self.board(hud, gpu, &more_parts(o, multiplayer)),
            None => Board::default(),
        };
        let mut stats_parts = match overlay {
            Some(o) => more_parts(o, multiplayer),
            None => phone_main_parts(survive, multiplayer),
        };
        stats_parts.extend(stats_popup_tail());
        let stats = self.board(hud, gpu, &stats_parts);
        let mut quit_parts = main_parts;
        quit_parts.append(&mut vec![
            Panel(FULL),
            Art("base_popup_background", (250.0, 270.0, 300.0, 124.0)),
            Words(
                296.0,
                290.0,
                c2_core::text::tr(c2_core::text::Key::MainMenuQuitGame),
                true,
            ),
            Button(
                1,
                (270.0, 344.0, 128.0, 38.0),
                "button_small_01",
                c2_core::text::tr(c2_core::text::Key::CommonYes),
            ),
            Button(
                2,
                (402.0, 344.0, 128.0, 38.0),
                "button_small_01",
                c2_core::text::tr(c2_core::text::Key::CommonNo),
            ),
        ]);
        let quit = self.board(hud, gpu, &quit_parts);
        // Registration: on the phone's second picture, a panel with the
        // name field and the hunters.
        let reg_parts = |extra: &mut Vec<Part<'static>>| {
            let mut p: Vec<Part<'static>> = vec![
                Back("menu_more_background"),
                Art("menu_main_logo_small", (230.0, 40.0, 340.0, 102.0)),
                Art("base_popup_background", (270.0, 240.0, 260.0, 304.0)),
                Words(296.0, 262.0, w::please_register(), true),
                Panel((300.0, 316.0, 200.0, 26.0)),
                Panel((300.0, 362.0, 200.0, 126.0)),
                Button(
                    1,
                    (290.0, 496.0, 108.0, 36.0),
                    "button_small_01",
                    c2_core::text::tr(c2_core::text::Key::CommonOk),
                ),
                Button(
                    2,
                    (402.0, 496.0, 108.0, 36.0),
                    "button_small_01",
                    w::delete(),
                ),
            ];
            p.append(extra);
            p
        };
        let reg = self.board(hud, gpu, &reg_parts(&mut Vec::new()));
        let delete = self.board(
            hud,
            gpu,
            &reg_parts(&mut vec![
                Panel(FULL),
                Art("base_popup_background", (262.0, 384.0, 278.0, 104.0)),
                Words(
                    300.0,
                    400.0,
                    c2_core::text::tr(c2_core::text::Key::MainMenuDeleteThisHunter),
                    false,
                ),
                Button(
                    1,
                    (270.0, 444.0, 130.0, 36.0),
                    "button_small_01",
                    w::delete(),
                ),
                Button(
                    2,
                    (402.0, 444.0, 130.0, 36.0),
                    "button_small_01",
                    w::cancel(),
                ),
            ]),
        );
        let waiver = self.board(
            hud,
            gpu,
            &reg_parts(&mut vec![
                Panel(FULL),
                Art("base_popup_background", (180.0, 330.0, 440.0, 210.0)),
                Words(350.0, 344.0, w::waiver(), true),
                Words(
                    204.0,
                    388.0,
                    c2_core::text::tr(c2_core::text::Key::NoticesHuntingDinosaursIsDangerousIHun),
                    false,
                ),
                Words(
                    204.0,
                    408.0,
                    c2_core::text::tr(c2_core::text::Key::NoticesRiskAndIAcceptTheReserveSRule),
                    false,
                ),
                Button(
                    1,
                    (192.0, 494.0, 206.0, 38.0),
                    "button_small_01",
                    w::accept(),
                ),
                Button(
                    2,
                    (402.0, 494.0, 206.0, 38.0),
                    "button_small_01",
                    w::decline(),
                ),
            ]),
        );
        // Options: the phone's options picture; its list is drawn over it
        // (`mobile::draw_kit_options`).
        let options = self.board(hud, gpu, &[Back("menu_options_background")]);
        let credits = self.board(
            hud,
            gpu,
            &[
                Back("menu_about_background"),
                Art("menu_main_logo", (200.0, 40.0, 400.0, 120.0)),
                Panel((150.0, 210.0, 500.0, 230.0)),
                Words(
                    176.0,
                    228.0,
                    c2_core::text::tr(c2_core::text::Key::NoticesBuiltFromYourOwnCopyOf),
                    false,
                ),
                Words(176.0, 252.0, title, true),
                Words(
                    176.0,
                    300.0,
                    c2_core::text::tr(c2_core::text::Key::NoticesCarnivoresTatemGamesActionForms),
                    false,
                ),
                Words(
                    176.0,
                    324.0,
                    c2_core::text::tr(c2_core::text::Key::NoticesThisPortC2rs),
                    false,
                ),
                Words(
                    176.0,
                    380.0,
                    c2_core::text::tr(c2_core::text::Key::NoticesClickToGoBack),
                    false,
                ),
            ],
        );
        // While a hunt loads: the phone's picture and logo.
        let loading = self.board(
            hud,
            gpu,
            &[
                Back("menu_main_background"),
                Art("menu_main_logo", (200.0, 120.0, 400.0, 120.0)),
                Words(
                    330.0,
                    420.0,
                    c2_core::text::tr(c2_core::text::Key::MainMenuLoading),
                    true,
                ),
            ],
        );
        Boards {
            main,
            more,
            stats,
            quit,
            reg,
            waiver,
            delete,
            options,
            credits,
            loading,
        }
    }
}
