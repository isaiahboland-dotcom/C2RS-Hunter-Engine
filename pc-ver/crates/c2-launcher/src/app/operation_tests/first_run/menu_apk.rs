//! "Phone menus from an Android APK..." on the Base game page: offered for an
//! instance whose base game has no phone menus, not for one built from an APK.
use super::apk_repair::{apk_recipe, built};
use super::*;
use crate::source_text as text;

/// The editor on the instance `path`, whose game folder is `game`.
fn editing(scratch: &Path, path: &Path, game: PathBuf) -> Window {
    let mut w = Window::past_notices(scratch);
    remember(&mut w, path, Some(game));
    w.app.edit_recipe(path);
    w.settle();
    w
}

#[test]
fn a_pc_instance_offers_the_phone_menus_from_an_apk() {
    isolated(
        "menu_apk::a_pc_instance_offers_the_phone_menus_from_an_apk",
        |scratch| {
            let path = recipe(&scratch.join("recipes"), "");
            let pc = game(&scratch.join("pc"), b"pc");
            let w = editing(scratch, &path, pc);
            assert!(w.shows(text::PHONE_MENUS_BUTTON), "{:?}", w.drawn);
        },
    );
}

/// Pinned, the phone's menus are not offered a second time; an overlay of
/// anything else does not count as them.
#[test]
fn a_pinned_menu_overlay_ends_the_offer() {
    isolated(
        "menu_apk::a_pinned_menu_overlay_ends_the_offer",
        |scratch| {
            let pc = game(&scratch.join("pc"), b"pc");
            for (file, offered) in [
                (c2_mods::mobile_base::UI_MARKER, false),
                ("HUNTDAT/X.CAR", true),
            ] {
                let path = recipe(&scratch.join("recipes"), "");
                let pinned = format!(
                    "\n[[overlays]]\nid = 'ui'\n\n[overlays.files]\n'{file}' = '{}'\n",
                    c2_mods::recipe::sha256(b"x")
                );
                let head = std::fs::read_to_string(&path).unwrap();
                std::fs::write(&path, head + &pinned).unwrap();
                let w = editing(scratch, &path, pc.clone());
                // The Base game page is up, with the overlay in its list.
                assert!(w.shows("Choose game folder...") && w.shows("ui"));
                assert_eq!(w.shows(text::PHONE_MENUS_BUTTON), offered, "{file}");
            }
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
            let path = apk_recipe(&scratch.join("recipes"), b"apk");
            let w = editing(scratch, &path, game);
            assert!(!w.shows(text::PHONE_MENUS_BUTTON), "{:?}", w.drawn);
        },
    );
}
