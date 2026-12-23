//! "Phone menus from an Android APK..." on the Base game page: offered for an
//! instance whose base game has no phone menus, not for one built from an APK.
use super::apk_repair::{apk_recipe, built};
use super::*;
use crate::source_text as text;

/// The editor on an instance whose game folder is `game`.
fn editing(scratch: &Path, game: Option<PathBuf>) -> Window {
    let path = apk_recipe(&scratch.join("recipes"), b"apk");
    let mut w = Window::past_notices(scratch);
    remember(&mut w, &path, game);
    w.app.edit_recipe(&path);
    w.settle();
    w
}

#[test]
fn a_pc_instance_offers_the_phone_menus_from_an_apk() {
    isolated(
        "menu_apk::a_pc_instance_offers_the_phone_menus_from_an_apk",
        |scratch| {
            let w = editing(scratch, None);
            assert!(w.shows(text::PHONE_MENUS_BUTTON), "{:?}", w.drawn);
        },
    );
}

#[test]
fn an_apk_built_base_already_has_its_phone_menus() {
    isolated(
        "menu_apk::an_apk_built_base_already_has_its_phone_menus",
        |scratch| {
            let game = built(&crate::config::data_dir().join("apk-base/game"), b"apk");
            // A game built from an APK has the phone's menus in HUNTDAT/MOBILE.
            std::fs::create_dir_all(game.join("HUNTDAT/MOBILE")).unwrap();
            let w = editing(scratch, Some(game));
            assert!(!w.shows(text::PHONE_MENUS_BUTTON), "{:?}", w.drawn);
        },
    );
}
