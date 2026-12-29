//! Menu themes over a real menu: without usable art the screens are drawn
//! exactly as before, and a theme's art moves no hit area.

use c2_formats::ui_theme::{self as ut, template};

use super::*;
use crate::touch_theme::ThemeKey;

/// Writes `files` as theme `id`.
fn install(id: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let dir = crate::menu::skin::root().join(id);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).unwrap();
    }
    dir
}

/// The screen shown, drawn with theme `id` ("" for the built-in look).
fn drawn(r: &mut Rig, id: &str) -> String {
    r.m.pc.ui_theme = ThemeKey::of(id);
    r.m.sync_skin(&r.gpu);
    format!("{:?}", r.m.compose())
}

/// The template as a theme with the sheets named painted.
fn painted(id: &str, sheets: &[&str]) {
    let dir = install(id, &[]);
    template::write_template(&dir).unwrap();
    for (guide, atlas) in [
        (template::GUIDE, ut::ATLAS),
        (template::GUIDE_ADVANCED, ut::ATLAS_ADVANCED),
    ] {
        if sheets.contains(&atlas) {
            std::fs::rename(dir.join(guide), dir.join(atlas)).unwrap();
        }
    }
}

fn unusable(root: &Path) {
    let mut r = Rig::signed_in(root);
    install("empty", &[]);
    install(
        "broken",
        &[(ut::MANIFEST, b"not [toml"), (ut::ATLAS, b"not a png")],
    );
    install(
        "no-atlas",
        &[(ut::MANIFEST, b"[sprites.panel]\nrect = [0, 0, 64, 64]\n")],
    );
    for screen in [Screen::Main, Screen::Options] {
        r.m.screen = screen;
        r.frame();
        let plain = drawn(&mut r, "");
        for id in ["not-installed", "empty", "broken", "no-atlas"] {
            // The options screen names the theme chosen, so it is compared
            // on the main menu only.
            if r.m.screen == Screen::Main {
                assert_eq!(drawn(&mut r, id), plain, "theme {id}");
            } else {
                assert!(!drawn(&mut r, id).is_empty());
            }
        }
    }
}

#[test]
#[ignore = "requires an available wgpu adapter"]
fn a_missing_or_broken_theme_draws_the_built_in_look() {
    in_child(
        concat!(
            module_path!(),
            "::a_missing_or_broken_theme_draws_the_built_in_look"
        ),
        unusable,
    );
}

fn geometry(root: &Path) {
    let mut r = Rig::signed_in(root);
    painted("whole", &[ut::ATLAS, ut::ATLAS_ADVANCED]);
    for tab in [Tab::Area, Tab::Targets, Tab::Arms, Tab::Gear] {
        r.setup(tab);
        let plain = drawn(&mut r, "");
        let hits: Vec<Rect> = r.m.terminal_hits().iter().map(|h| h.0).collect();
        assert_ne!(drawn(&mut r, "whole"), plain);
        let themed: Vec<Rect> = r.m.terminal_hits().iter().map(|h| h.0).collect();
        assert_eq!(themed, hits);
        // And back.
        assert_eq!(drawn(&mut r, ""), plain);
    }
}

#[test]
#[ignore = "requires an available wgpu adapter"]
fn a_theme_moves_no_hit_area_and_can_be_left_again() {
    in_child(
        concat!(
            module_path!(),
            "::a_theme_moves_no_hit_area_and_can_be_left_again"
        ),
        geometry,
    );
}

/// A theme may paint only one sheet. The regular menus never draw from the
/// advanced one; the Advanced UI draws the regular art its own leaves out.
fn one_sheet(root: &Path) {
    let mut r = Rig::signed_in(root);
    painted("regular", &[ut::ATLAS]);
    painted("advanced", &[ut::ATLAS_ADVANCED]);

    r.setup(Tab::Targets);
    let plain = drawn(&mut r, "");
    assert_ne!(drawn(&mut r, "regular"), plain);
    let only_advanced = drawn(&mut r, "advanced");
    // The colour blocks are commented out, so no art means no change.
    assert_eq!(only_advanced, plain);

    drawn(&mut r, "");
    r.prep(c2_core::dhc::prep::Stage::Map);
    let plain = drawn(&mut r, "");
    for id in ["regular", "advanced"] {
        assert_ne!(drawn(&mut r, id), plain, "theme {id}");
    }
}

#[test]
#[ignore = "requires an available wgpu adapter"]
fn a_theme_may_paint_only_the_regular_or_the_advanced_sheet() {
    in_child(
        concat!(
            module_path!(),
            "::a_theme_may_paint_only_the_regular_or_the_advanced_sheet"
        ),
        one_sheet,
    );
}
