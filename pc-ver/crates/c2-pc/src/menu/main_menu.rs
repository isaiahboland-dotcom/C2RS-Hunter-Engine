//! The main menu, its statistics (the phone's pop-up, the classic board's
//! panel), and the classic board's MORE page (the main board relettered,
//! `patch.rs`).

use super::actions::{region_action, MainAction, MenuEntry};
use super::wording as w;
use super::*;

/// The original board's extra buttons, stacked under the first: the one
/// `action` takes among those the menu offers (survival,
/// multiplayer, more), or the first's place when it is not offered.
fn extra_button_rect(offer: &super::actions::Offer, action: &MainAction) -> Rect {
    let order = [
        (
            MainAction::Survival,
            offer.survival && !offer.options_is_more,
        ),
        (
            MainAction::Multiplayer,
            offer.multiplayer && !offer.options_is_more,
        ),
        (
            MainAction::Missions,
            offer.missions && !offer.options_is_more,
        ),
    ];
    let n = order
        .iter()
        .take_while(|(a, _)| a != action)
        .filter(|(_, on)| *on)
        .count();
    (
        SURVIVAL_BUTTON.0,
        SURVIVAL_BUTTON.1 + n as f32 * (SURVIVAL_BUTTON.3 + 6.0),
        SURVIVAL_BUTTON.2,
        SURVIVAL_BUTTON.3,
    )
}

impl Menu {
    /// A click on the classic MORE page: the button of the region under the
    /// cursor, if the page has it. Elsewhere does nothing (Escape closes).
    fn click_more_page(&mut self, region: u8, survival: bool) {
        if inside(self.cursor, (84.0, 4.0, 272.0, 34.0)) {
            self.name = self.me().map(|p| p.player_name()).unwrap_or_default();
            self.picked = self.player;
            self.more = false;
            self.screen = Screen::Register;
            return;
        }
        let slots = self.more_page_slots();
        let hit = usize::from(region)
            .checked_sub(1)
            .and_then(|i| slots.get(i))
            .and_then(Option::as_ref);
        match hit.map(|e| &e.action) {
            Some(MainAction::Options) => (self.more, self.screen) = (false, Screen::Options),
            Some(MainAction::Survival) => (self.more, self.survival_pick) = (false, survival),
            Some(MainAction::HardcoreHunt) => {
                self.more = false;
                self.choice.hardcore = true;
                self.open_setup();
            }
            Some(MainAction::Missions) => {
                self.more = false;
                self.open_missions_screen();
            }
            #[cfg(feature = "multiplayer")]
            Some(MainAction::Multiplayer) => {
                self.more = false;
                self.open_multiplayer();
            }
            Some(MainAction::Back) => self.more = false,
            _ => {}
        }
    }

    /// The MORE page's wording over its erased art: the sprites of the
    /// buttons it has (lit under the cursor), a drawn badge for a button
    /// whose art could not be erased.
    fn draw_more_page_words(
        &self,
        out: &mut Vec<Sprite>,
        region: u8,
        slots: &[Option<MenuEntry>; 5],
    ) {
        for &(r, text, rect, idle, hover) in &self.more_page.labels {
            // A slot can have more than one wording; draw the one offered.
            if slots[usize::from(r) - 1]
                .as_ref()
                .is_some_and(|e| e.label == text)
            {
                self.image(out, Some(if r == region { hover } else { idle }), rect);
            }
        }
        for &(r, rect) in &self.more_page.badges {
            if let Some(e) = &slots[usize::from(r) - 1] {
                self.fill(out, rect, [0.0, 0.0, 0.0, 0.6]);
                let col = if r == region { HOVER } else { SAND };
                let x = rect.0 + (rect.2 - self.text_width(16.0, e.label)) / 2.0;
                self.text(out, x, rect.1 + (rect.3 - 16.0) / 2.0, 16.0, col, e.label);
            }
        }
    }

    /// The hunter list (Profile, or the name field): the registration
    /// screen with the signed-in hunter picked.
    fn open_profiles(&mut self) {
        self.name = self.me().map(|p| p.player_name()).unwrap_or_default();
        self.picked = self.player;
        (self.more, self.stats) = (false, false);
        self.screen = Screen::Register;
    }

    pub(super) fn update_main(&mut self, input: &Input, region: u8) {
        // The kit's statistics pop-up: a click or Escape closes it, and
        // nothing under it reacts.
        if self.stats && self.kit.is_some() {
            if input.clicked || input.pressed(KeyCode::Escape) {
                self.stats = false;
            }
            return;
        }
        if input.pressed(KeyCode::Escape) {
            if self.survival_pick {
                self.survival_pick = false;
            } else if self.more {
                (self.more, self.stats) = (false, false);
            } else {
                self.screen = Screen::Quit;
            }
            return;
        }
        if !input.clicked {
            return;
        }
        if self.survival_pick {
            // Which survival: a button each, elsewhere closes.
            let modes = self.survival_modes();
            let hit =
                (0..modes.len()).find(|&i| inside(self.cursor, Self::pick_rect(i, modes.len())));
            self.survival_pick = false;
            if let Some(i) = hit {
                self.start_survival(modes[i]);
            }
            return;
        }
        let offer = self.offer();
        let kit = offer.kit;
        let action = region_action(kit, region).filter(|a| offer.offers(a));
        // The patched board's OPTIONS region is MORE (Settings is on its page).
        let action = match action {
            Some(MainAction::Options) if offer.options_is_more => Some(MainAction::More),
            a => a,
        };
        if !kit && self.more {
            self.click_more_page(region, offer.survival);
            return;
        }
        // Behind MORE no button is drawn under the board, so only art with
        // its own SURVIVAL region (MEE 1.2) starts it from here.
        let survive = if kit {
            action == Some(MainAction::Survival)
        } else {
            offer.survival
                && (action == Some(MainAction::Survival)
                    || !offer.options_is_more && inside(self.cursor, SURVIVAL_BUTTON))
        };
        if survive {
            self.survival_pick = offer.survival;
            return;
        }
        // Where the art has no MORE, Missions is a button under the board.
        if !kit
            && offer.missions
            && !offer.options_is_more
            && inside(
                self.cursor,
                extra_button_rect(&offer, &MainAction::Missions),
            )
        {
            self.open_missions_screen();
            return;
        }
        #[cfg(feature = "multiplayer")]
        if offer.multiplayer
            && (action == Some(MainAction::Multiplayer)
                || !kit
                    && !offer.options_is_more
                    && inside(
                        self.cursor,
                        extra_button_rect(&offer, &MainAction::Multiplayer),
                    ))
        {
            (self.more, self.stats) = (false, false);
            self.open_multiplayer();
            return;
        }
        // The name field (the classic board's and the overlay's top bar):
        // change hunter. The phone's main menu has Profile for that.
        if (!kit || self.overlay) && inside(self.cursor, (84.0, 4.0, 272.0, 34.0)) {
            self.open_profiles();
            return;
        }
        match action {
            Some(MainAction::Hunt) => self.open_setup(),
            Some(MainAction::Options) => self.screen = Screen::Options,
            Some(MainAction::Trophy) => {
                if self.pc.multi_trophy_room != 0 {
                    self.open_trophy_hub();
                } else if let Some(trophy) =
                    find_file(&self.huntdat, "AREAS").and_then(|a| find_file(&a, "TROPHY.MAP"))
                {
                    self.start(trophy, TimeOfDay::Day, Bits::NONE, Bits::NONE, false, false);
                }
            }
            // Region 4 is the Dinopedia button where the mod's art has it.
            Some(MainAction::Credits) if !self.dinopedia_incompatible => {
                self.screen = Screen::Credits
            }
            Some(MainAction::Profile) => self.open_profiles(),
            Some(MainAction::Quit) => {
                self.more = false;
                self.screen = Screen::Quit;
            }
            Some(MainAction::More) => (self.more, self.stats) = (true, false),
            Some(MainAction::Back) => (self.more, self.stats) = (false, false),
            Some(MainAction::Stats) => {
                self.stats = !self.stats;
                if let (true, Some(p)) = (self.stats, self.me()) {
                    self.record = crate::save::load_record(p.reg_number);
                }
            }
            _ => {}
        }
    }

    pub(super) fn main_board(&self) -> &Board {
        let more = self.offer().options_is_more;
        if self.stats {
            if more {
                &self.stats_more
            } else {
                &self.stats_board
            }
        } else if self.more && self.kit.is_some() {
            &self.more_board
        } else if self.more && more {
            &self.more_page.board
        } else if more {
            &self.main_more
        } else {
            &self.main
        }
    }

    pub(super) fn draw_main(&self, out: &mut Vec<Sprite>, region: u8) {
        let b = self.main_board();
        let classic_more = self.more && self.kit.is_none();
        let slots = classic_more.then(|| self.more_page_slots());
        // The survival chooser covers the board: nothing under it lights.
        let mut lit = if self.survival_pick {
            Vec::new()
        } else {
            vec![region]
        };
        if let Some(slots) = &slots {
            // Only the buttons the page has light up.
            lit.retain(|&r| {
                slots
                    .get(usize::from(r).wrapping_sub(1))
                    .is_some_and(Option::is_some)
            });
        }
        if self.stats {
            lit.push(6);
        }
        self.board(out, b, &lit);
        if let Some(slots) = &slots {
            self.draw_more_page_words(out, region, slots);
        }
        let Some(p) = self.me() else { return };
        let kit = self.kit.is_some();
        // The overlay's top bar shows the hunter; the phone's main menu does
        // not, and the statistics pop-up covers it.
        if !kit || (self.overlay && !self.stats) {
            self.text(out, 92.0, 14.0, 16.0, SAND, &p.player_name());
            self.text(out, 474.0, 14.0, 16.0, SAND, &p.score.to_string());
        }
        // Survival: choose Classic/Modded, then launch immediately.
        let modes = self.survival_modes();
        let mut buttons = Vec::new();
        if self.survival_pick {
            self.fill(out, (0.0, 0.0, 1024.0, 768.0), [0.0, 0.0, 0.0, 0.5]);
            for (i, k) in modes.iter().enumerate() {
                let label = match k {
                    SurvivalKind::Classic => w::classic(),
                    SurvivalKind::Modded => w::modded(),
                    SurvivalKind::Hardcore => w::hardcore(),
                };
                buttons.push((Self::pick_rect(i, modes.len()), label));
            }
        } else if !kit && !self.more {
            // The buttons the original board has no region for.
            for e in self.main_entries() {
                match e.action {
                    // The patched art's MORE is in the picture; a badge stands
                    // in for it only where the art could not be patched.
                    MainAction::More if self.offer().options_is_more => {
                        if let Some(r) = self.more_badge {
                            buttons.push((r, e.label));
                        }
                    }
                    MainAction::Survival | MainAction::Missions | MainAction::Multiplayer => {
                        buttons.push((extra_button_rect(&self.offer(), &e.action), e.label));
                    }
                    _ => {}
                }
            }
        }
        for (r, label) in buttons {
            self.fill(out, r, [0.0, 0.0, 0.0, 0.6]);
            let col = if inside(self.cursor, r) { HOVER } else { SAND };
            let x = r.0 + (r.2 - self.text_width(16.0, label)) / 2.0;
            self.text(out, x, r.1 + 7.0, 16.0, col, label);
        }
        if !self.stats {
            return;
        }
        let us = p.options.sys != 0;
        let records = self.records_lines(us);
        if kit {
            self.draw_stats_popup(out, p, us, &records);
        } else {
            self.draw_stats_panel(out, p, us, &records);
        }
    }

    /// The signed-in hunter's records (ours: `trophy0N.rec`), as the
    /// statistics show them under their heading.
    fn records_lines(&self, us: bool) -> Vec<(String, [f32; 4])> {
        use c2_core::record::Mode;
        let r = &self.record;
        let dist = |m: f32| {
            if us {
                c2_core::text::trf(
                    c2_core::text::Key::MainMenuFt,
                    &[&format_args!("{:.0}", m / 0.3)],
                )
            } else {
                c2_core::text::trf(c2_core::text::Key::MainMenuM, &[&format_args!("{m:.0}")])
            }
        };
        let short = |s: &str| s.chars().take(12).collect::<String>();
        let mut lines = Vec::new();
        if let Some(k) = r.longest() {
            lines.push((
                c2_core::text::trf(c2_core::text::Key::MainMenuLongest, &[&dist(k.range)]),
                SAND,
            ));
            lines.push((
                format!("  {} ({})", short(&k.animal), short(&k.weapon)),
                TEXT,
            ));
        }
        if let Some(k) = r.best() {
            lines.push((
                c2_core::text::trf(c2_core::text::Key::MainMenuBestKill, &[&k.score]),
                SAND,
            ));
            lines.push((format!("  {}", short(&k.animal)), TEXT));
        }
        lines.push((
            c2_core::text::trf(
                c2_core::text::Key::MainMenuKillsHunt,
                &[&r.count(Mode::Hunt)],
            ),
            SAND,
        ));
        lines.push((
            c2_core::text::trf(
                c2_core::text::Key::MainMenuSurvival2,
                &[&r.count(Mode::Survival)],
            ),
            SAND,
        ));
        lines.push((
            c2_core::text::trf(c2_core::text::Key::SurvivalBestWave, &[&r.best_wave]),
            SAND,
        ));
        lines
    }

    /// The kit's statistics pop-up (`kit.rs`, `stats_popup_tail`): the last
    /// hunt and the overall figures on the left, the records on the right.
    fn draw_stats_popup(
        &self,
        out: &mut Vec<Sprite>,
        p: &Save,
        us: bool,
        records: &[(String, [f32; 4])],
    ) {
        let blocks = super::stats_panel::panel_blocks(&p.last, &p.total, p.rank, us);
        for (i, (_, lines)) in blocks.iter().enumerate() {
            let top = if i == 0 { 116.0 } else { 256.0 };
            for (j, l) in lines.iter().enumerate() {
                self.text(out, 176.0, top + j as f32 * 20.0, 14.0, SAND, l);
            }
        }
        for (i, (l, c)) in records.iter().enumerate() {
            self.text(out, 340.0, 116.0 + i as f32 * 20.0, 13.0, *c, l);
        }
    }

    /// The classic board's statistics panel at the right edge (the PC's).
    fn draw_stats_panel(
        &self,
        out: &mut Vec<Sprite>,
        p: &Save,
        us: bool,
        records: &[(String, [f32; 4])],
    ) {
        let (sx, sw) = (612.0, 186.0);
        for (y0, lines) in super::stats_panel::panel_blocks(&p.last, &p.total, p.rank, us) {
            for (i, l) in lines.iter().enumerate() {
                self.text(out, sx, y0 + i as f32 * 18.0, 12.0, SAND, l);
            }
        }
        let mut lines = vec![(
            c2_core::text::tr(c2_core::text::Key::MainMenuRecords2).to_string(),
            PICKED,
        )];
        lines.extend(records.iter().map(|(l, c)| (l.clone(), *c)));
        let h = lines.len() as f32 * 18.0 + 10.0;
        self.fill(out, (sx - 8.0, 322.0, sw, h), [0.0, 0.0, 0.0, 0.65]);
        for (i, (l, c)) in lines.iter().enumerate() {
            self.text(out, sx, 330.0 + i as f32 * 18.0, 12.0, *c, l);
        }
    }
}
