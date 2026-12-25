//! The menus' button and heading wording, in one place.
//!
//! Each word is looked up in the active language (`locales/*.toml`). The tests
//! pin every English string so a change is deliberate.

macro_rules! words {
    ($($(#[$doc:meta])* $name:ident = $key:ident;)*) => {
        $(
            $(#[$doc])*
            pub(super) fn $name() -> &'static str {
                c2_core::text::tr(c2_core::text::Key::$key)
            }
        )*
    };
}

words! {
    hunt = MainMenuHunt;
    hardcore_hunt = MainMenuHardcoreHunt;
    survival = MainMenuSurvival;
    survive = SurvivalSurvive;
    trophy = MainMenuTrophy;
    multiplayer = MainMenuMultiplayer;
    more = CommonMore;
    options = MainMenuOptions;
    statistics = MainMenuStatistics;
    credits = MainMenuCredits;
    quit = MainMenuQuit;
    missions = MainMenuMissions;
    back = CommonBack;
    go_back = CommonGoBack;
    /// Lettered on the Fallen Kings Dinopedia button where it cannot run.
    incompatible = MainMenuIncompatible;
    /// The survival mode picker.
    classic = SurvivalClassic;
    modded = SurvivalModded;
    hardcore = SurvivalHardcore;
    /// The phone kit's statistics and registration pages.
    last_hunt = MainMenuLastHunt;
    overall = MainMenuOverall;
    records = MainMenuRecords;
    profile = MainMenuProfile;
    please_register = MainMenuPleaseRegister;
    delete = CommonDelete;
    cancel = CommonCancel;
    waiver = MainMenuWaiver;
    accept = CommonAccept;
    decline = CommonDecline;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wording_table_is_pinned() {
        let table = [
            (hunt(), "HUNT"),
            (hardcore_hunt(), "HARDCORE HUNT"),
            (survival(), "SURVIVAL"),
            (survive(), "SURVIVE"),
            (trophy(), "TROPHY"),
            (multiplayer(), "MULTIPLAYER"),
            (more(), "MORE"),
            (options(), "OPTIONS"),
            (statistics(), "STATISTICS"),
            (credits(), "CREDITS"),
            (quit(), "QUIT"),
            (missions(), "MISSIONS"),
            (back(), "BACK"),
            (go_back(), "GO BACK"),
            (incompatible(), "INCOMPATIBLE"),
            (classic(), "CLASSIC"),
            (modded(), "MODDED"),
            (hardcore(), "HARDCORE"),
            (last_hunt(), "LAST HUNT"),
            (overall(), "OVERALL"),
            (records(), "RECORDS"),
            (profile(), "PROFILE"),
            (please_register(), "REGISTER HUNTER"),
            (delete(), "DELETE"),
            (cancel(), "CANCEL"),
            (waiver(), "WAIVER"),
            (accept(), "ACCEPT"),
            (decline(), "DECLINE"),
        ];
        for (got, want) in table {
            assert_eq!(got, want);
        }
    }
}
