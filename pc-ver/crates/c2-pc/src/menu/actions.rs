//! What the main menu offers and what each of its board regions does.
//!
//! The boards come from three sources whose region ids overlap: the
//! original `MAIN_MAP.RAW` (1 hunt, 2 options, 3 trophy, 4 credits, 5 quit,
//! 6 statistics; MEE 1.2 maps add 7 survival and 8 multiplayer), and the
//! phone kit's boards (7 survive, 8 more, 9 back, 10 profile, 11
//! multiplayer).
//! [`region_action`] is the
//! single place that tells them apart; [`Offer::entries`] lists what a menu
//! shows from the game state, so dispatch, drawing and tests share it.

use super::wording as w;
use super::*;

/// One thing the main menu (or its MORE page) can do.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)] // LuaMods and Custom: reserved, no menu offers them yet.
pub(super) enum MainAction {
    Hunt,
    HardcoreHunt,
    Survival,
    Trophy,
    Options,
    Stats,
    Credits,
    Quit,
    More,
    Back,
    LuaMods,
    Multiplayer,
    Missions,
    /// The phone's hunter list (switch profile).
    Profile,
    Custom(String),
}

/// A menu button: its action, its label and whether it can be used now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MenuEntry {
    pub action: MainAction,
    pub label: &'static str,
    pub enabled: bool,
}

impl MenuEntry {
    fn new(action: MainAction, label: &'static str) -> Self {
        Self {
            action,
            label,
            enabled: true,
        }
    }
}

/// The game state the menu's entries depend on.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Offer {
    /// The phone's kit boards are in use (an APK-built game or `--mobile-menu`).
    pub kit: bool,
    /// The MORE page is open (the overlay's kit page, or the classic board's).
    pub more: bool,
    /// A PC game's picture with the phone's touch buttons over it (the
    /// overlay): MORE is on its main column.
    pub overlay: bool,
    /// `survival_modes()` is not empty.
    pub survival: bool,
    /// The instance turned the hardcore hunt ruleset on.
    pub hardcore_rules: bool,
    /// The menu has its own Hardcore Hunt entry (the terminal look; never
    /// under `--classic`, which plays the original menu).
    pub hardcore_entry: bool,
    pub multiplayer: bool,
    /// The pack has a mission this build can play.
    pub missions: bool,
    /// The classic board's OPTIONS button is MORE (`patch.rs`): the board
    /// is patched and at least one of Survival, Hardcore Hunt, Missions and
    /// Multiplayer is offered. Options (the settings screen) then sits on the MORE
    /// page. With none of them the art stays vanilla, with OPTIONS.
    pub options_is_more: bool,
}

/// Whether the menus offer Multiplayer: the build has it and it was not
/// switched off (`--no-multiplayer`).
pub(super) fn multiplayer_offered() -> bool {
    #[cfg(feature = "multiplayer")]
    return super::OFFER_MULTIPLAYER.get().copied().unwrap_or(true);
    #[cfg(not(feature = "multiplayer"))]
    false
}

/// What clicking region `region` of a main-menu board does; `None` for an
/// id the board does not use. The MEE board's region 8 is Multiplayer, the
/// kit's is MORE (the overlay's), hence `kit`.
pub(super) fn region_action(kit: bool, region: u8) -> Option<MainAction> {
    Some(match (region, kit) {
        (1, _) => MainAction::Hunt,
        (2, _) => MainAction::Options,
        (3, _) => MainAction::Trophy,
        (4, _) => MainAction::Credits,
        (5, _) => MainAction::Quit,
        (6, _) => MainAction::Stats,
        (7, _) => MainAction::Survival,
        (8, true) => MainAction::More,
        (8, false) => MainAction::Multiplayer,
        (9, true) => MainAction::Back,
        (10, true) => MainAction::Profile,
        (11, true) => MainAction::Multiplayer,
        _ => return None,
    })
}

impl Offer {
    /// The buttons of the board now shown, top to bottom.
    pub(super) fn entries(&self) -> Vec<MenuEntry> {
        use MainAction::*;
        let mut v = Vec::new();
        let mut add = |on: bool, a, label| {
            if on {
                v.push(MenuEntry::new(a, label));
            }
        };
        if self.kit && self.more {
            // The overlay's MORE page: the PC's column, with Back. The PC's
            // top-bar STATISTICS is its own button, not one of these.
            add(true, Options, w::options());
            add(true, Credits, w::credits());
            add(self.multiplayer, Multiplayer, w::multiplayer());
            add(true, Quit, w::quit());
            add(true, Back, w::back());
        } else if self.kit && self.overlay {
            add(true, Hunt, w::hunt());
            add(self.survival, Survival, w::survive());
            add(true, Trophy, w::trophy());
            add(true, Profile, w::profile());
            add(true, More, w::more());
        } else if self.kit {
            add(true, Hunt, w::hunt());
            add(self.survival, Survival, w::survive());
            add(true, Trophy, w::trophy());
            add(true, Stats, w::statistics());
            add(true, Options, w::options());
            add(true, Credits, w::credits());
            add(true, Profile, w::profile());
            add(true, Quit, w::quit());
            add(self.multiplayer, Multiplayer, w::multiplayer());
        } else if self.more {
            // The classic board's MORE page: the entries of its slots.
            v.extend(self.more_slots().into_iter().flatten());
        } else {
            add(true, Hunt, w::hunt());
            // Behind MORE, Survival, Hardcore Hunt and Multiplayer are only
            // on its page.
            add(
                self.hardcore_entry && self.hardcore_rules && !self.options_is_more,
                HardcoreHunt,
                w::hardcore_hunt(),
            );
            add(
                self.survival && !self.options_is_more,
                Survival,
                w::survival(),
            );
            add(true, Trophy, w::trophy());
            add(
                self.multiplayer && !self.options_is_more,
                Multiplayer,
                w::multiplayer(),
            );
            // The patched art says MORE where it said OPTIONS (same region).
            add(!self.options_is_more, Options, w::options());
            add(self.options_is_more, More, w::more());
            add(true, Stats, w::statistics());
            add(true, Credits, w::credits());
            add(true, Quit, w::quit());
            // Where the art has no MORE, Missions is a button of its own.
            add(
                self.missions && !self.options_is_more,
                Missions,
                w::missions(),
            );
        }
        v
    }

    /// The classic MORE page's five buttons in the main board's positions
    /// (region 1 to 5): Options, Survival, Hardcore Hunt or Multiplayer,
    /// Missions, Back. Hardcore Hunt is the terminal look's entry, and the
    /// terminal has its own Multiplayer, so the two share a slot.
    /// A button the pack does not offer is `None` (blank, no hit area);
    /// Options and Back are always there, so Settings stays reachable.
    pub(super) fn more_slots(&self) -> [Option<MenuEntry>; 5] {
        use MainAction::*;
        let slot = |on: bool, a, label| on.then(|| MenuEntry::new(a, label));
        [
            slot(true, Options, w::options()),
            slot(self.survival, Survival, w::survival()),
            slot(
                self.hardcore_entry && self.hardcore_rules,
                HardcoreHunt,
                w::hardcore_hunt(),
            )
            .or_else(|| slot(self.multiplayer, Multiplayer, w::multiplayer())),
            slot(self.missions, Missions, w::missions()),
            slot(true, Back, w::go_back()),
        ]
    }

    /// Whether the MORE button replaces OPTIONS: the art is patched and one
    /// of the entries behind it is offered.
    pub(super) fn wants_more(&self, patched: bool) -> bool {
        patched
            && !self.kit
            && (self.survival
                || (self.hardcore_entry && self.hardcore_rules)
                || self.missions
                || self.multiplayer)
    }

    /// Whether `action` is offered now (an unoffered region click is ignored).
    pub(super) fn offers(&self, action: &MainAction) -> bool {
        match action {
            MainAction::Survival => self.survival,
            MainAction::Multiplayer => self.multiplayer,
            MainAction::Missions => self.missions && !self.kit,
            MainAction::More => self.options_is_more || self.overlay,
            MainAction::Back => self.more,
            _ => true,
        }
    }
}

impl Menu {
    /// The state the entries are built from.
    pub(super) fn offer(&self) -> Offer {
        let mut o = Offer {
            kit: self.kit.is_some(),
            overlay: self.overlay,
            more: self.more,
            survival: !self.survival_modes().is_empty(),
            missions: self.has_missions(),
            hardcore_rules: !crate::instance_rules::get().hunt.is_empty(),
            hardcore_entry: self.hardcore_entry(),
            options_is_more: false,
            multiplayer: multiplayer_offered(),
        };
        let demo = |i: usize| DEMO_OFFERS[i].load(std::sync::atomic::Ordering::Relaxed);
        o.missions |= demo(0);
        (o.hardcore_entry, o.hardcore_rules) =
            (o.hardcore_entry || demo(1), o.hardcore_rules || demo(1));
        o.options_is_more = o.wants_more(self.more_patched);
        o
    }

    /// The main board's entries.
    pub(super) fn main_entries(&self) -> Vec<MenuEntry> {
        Offer {
            more: false,
            ..self.offer()
        }
        .entries()
    }

    /// The classic board's MORE page buttons, by slot (see [`Offer::more_slots`]).
    pub(super) fn more_page_slots(&self) -> [Option<MenuEntry>; 5] {
        Offer {
            more: true,
            ..self.offer()
        }
        .more_slots()
    }
}

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
