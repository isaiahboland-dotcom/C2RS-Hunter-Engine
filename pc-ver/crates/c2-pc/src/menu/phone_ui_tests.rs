//! The phone's menus over a PC game with the UI-only overlay
//! (`c2-pc mobile-ui`): the kit's art with no per-item sprites. Synthetic
//! kit; draws nothing to a window. Needs a graphics adapter (and, for the
//! one over the original game, `C2_ORIGINAL_DIR` and symlinks).

use super::*;
use crate::gpu::Gpu;

fn white(w: u32, h: u32) -> Vec<u8> {
    crate::png::encode_rgba(w, h, &vec![255u8; (w * h * 4) as usize])
}

/// A `MOBILE` folder as the overlay makes it: shared sprites on one atlas,
/// no per-item ones, the marker.
fn overlay_kit(huntdat: &Path) {
    let mobile = huntdat.join("MOBILE");
    std::fs::create_dir_all(&mobile).expect("kit folder");
    let mut cfg = String::new();
    for (name, x) in [("menu_hunt_cell_button", 0), ("button_small_01", 32)] {
        cfg += &format!(
            "sprite {name} {{\n texture = \"gui\"\n tc_x = {x}\n tc_y = 0\n tc_width = 32\n tc_height = 32\n}}\n"
        );
    }
    std::fs::write(mobile.join("SPRITES.CFG"), cfg).expect("sprites");
    std::fs::write(mobile.join("GUI.PNG"), white(64, 64)).expect("atlas");
    std::fs::write(
        mobile.join("phone-ui.txt"),
        "c2rs-phone-ui 1\nkind = ui-overlay\nsource-apk = sha256:0\n",
    )
    .expect("marker");
}

fn scratch(name: &str) -> crate::test_support::Scratch {
    crate::test_support::Scratch::new(&format!("phone-ui-{name}"))
}

/// Set in the process [`alone`] starts.
const CHILD: &str = "C2_TEST_PHONE_UI";

/// Runs `body` as the test `name` in a process of its own: a menu with the
/// phone's kit sets that for the whole process (`set_phone_kit`), which the
/// tests beside it would see.
fn alone(name: &str, body: fn()) {
    if std::env::var_os(CHILD).is_some() {
        return body();
    }
    let (_, module) = module_path!().split_once("::").expect("a module");
    let out = std::process::Command::new(std::env::current_exe().expect("the test program"))
        .args(["--exact", "--include-ignored", "--nocapture"])
        .arg(format!("{module}::{name}"))
        .env(CHILD, "1")
        .output()
        .expect("the test program runs");
    let text = [out.stdout, out.stderr].map(|t| String::from_utf8_lossy(&t).into_owned());
    // A name that matches nothing would pass without running anything.
    assert!(
        out.status.success() && text[0].contains("1 passed"),
        "{name}:\n{}\n{}",
        text[0],
        text[1]
    );
}

/// With no `MENU/PICS` pictures to cut from, an item's cell stays blank: no
/// colour picture, no silhouette, and no failure.
#[test]
#[ignore = "needs a graphics adapter"]
fn items_with_no_picture_and_no_sprite_get_blank_cells() {
    let scratch = scratch("blank");
    let game = scratch.path().to_path_buf();
    let huntdat = game.join("HUNTDAT");
    overlay_kit(&huntdat);
    let (gpu, _target) = Gpu::offscreen((64, 64)).expect("a graphics adapter");
    let mut hud = Hud::new(&gpu);
    let kit = kit::Kit::load(&huntdat, &mut hud, &gpu).expect("the kit loads");
    // Three pages of items, none with a menu picture.
    let none = [None; 3];
    let art = kit.art(&mut hud, &gpu, [&none[..], &none[..2], &none[..]]);
    assert_eq!(
        art.items.each_ref().map(Vec::len),
        [3, 2, 3],
        "a cell for every item"
    );
    for page in &art.items {
        assert!(
            page.iter().all(|&(c, s)| c.is_none() && s.is_none()),
            "{page:?}"
        );
    }
    // The shared art is still there.
    assert!(art.cell.is_some() && art.button.is_some());

    // A picture of the base's own (`MENU/PICS`) fills its cell through the
    // hex cut, with no per-item sprite.
    hud.keep_pixels = true;
    let pic = hud.add_image_filtered(&gpu, 32, 32, &[255u8; 32 * 32 * 4], true);
    let art = kit.art(&mut hud, &gpu, [&[Some(pic)][..], &[None], &[None]]);
    assert!(
        art.items[0][0].0.is_some(),
        "the base's picture is cut to a cell"
    );
    assert!(art.items[1][0].0.is_none());
}

/// The whole menu over the original game with the overlay laid over it.
#[cfg(unix)]
#[test]
#[ignore = "needs a graphics adapter and C2_ORIGINAL_DIR"]
fn a_pc_game_with_the_overlay_has_the_phone_menus_when_asked_and_not_otherwise() {
    let name = "a_pc_game_with_the_overlay_has_the_phone_menus_when_asked_and_not_otherwise";
    if crate::test_support::original_game(name).is_some() {
        alone(name, overlay_over_the_original);
    }
}

#[cfg(unix)]
fn overlay_over_the_original() {
    let original = crate::test_support::original_game("overlay").expect("the game");
    let scratch = scratch("menu");
    let game = scratch.path().to_path_buf();
    let huntdat = game.join("HUNTDAT");
    std::fs::create_dir_all(&huntdat).expect("huntdat");
    for e in std::fs::read_dir(original.join("HUNTDAT")).expect("the game") {
        let e = e.expect("an entry");
        std::os::unix::fs::symlink(e.path(), huntdat.join(e.file_name())).expect("a link");
    }
    overlay_kit(&huntdat);
    crate::save::isolate_thread(game.join("data"));
    std::fs::create_dir_all(crate::save::data_dir()).expect("data folder");
    let (gpu, _target) = Gpu::offscreen((64, 64)).expect("a graphics adapter");

    let menu = |asked: bool| Menu::build(&gpu, &game, None, None, asked).expect("the menu");
    // Not asked: the PC's own menus, as before the overlay.
    let pc = menu(false);
    assert!(pc.kit.is_none() && pc.mobile.is_none() && !pc.overlay);
    // Asked (the Android app): the phone's.
    let phone = menu(true);
    assert!(phone.kit.is_some() && phone.mobile.is_some());
    // Over the PC's picture, with a MORE page.
    assert!(phone.overlay && !phone.more_board.hit.is_empty());
    // The overlay does not offer Survival; the game's own rule decides.
    assert!(!phone.survival_offered);
    // A game built from the APK does offer it, on the phone's own menu.
    std::fs::write(game.join("from-apk.txt"), "sha256:0\n").expect("marker");
    let apk = menu(true);
    assert!(apk.survival_offered && !apk.overlay);
}

/// The menu of a made-up PC game (a blank board with the five buttons of the
/// left column) with the overlay, a hunter signed in, on the main menu.
fn overlay_menu(gpu: &Gpu, game: &Path) -> Menu {
    let huntdat = game.join("HUNTDAT");
    let frames = huntdat.join("MENU");
    std::fs::create_dir_all(&frames).expect("frames folder");
    overlay_kit(&huntdat);
    std::fs::write(
        huntdat.join("_RES.TXT"),
        "weapons {\n{\n name = 'Pistol'\n}\n}\ncharacters {\n{\n name = 'Rex'\n ai = 10\n}\n}\n",
    )
    .expect("res");
    let board = c2_formats::tga::Picture {
        width: 800,
        height: 600,
        pixels: vec![0; 800 * 600],
    };
    std::fs::write(frames.join("MENUM.TGA"), c2_formats::tga::write(&board)).expect("board");
    let mut hit = vec![0u8; 400 * 300];
    for y in 107..282 {
        hit[y * 400 + 11..y * 400 + 153].fill(((y - 107) / 35) as u8 + 1);
    }
    std::fs::write(frames.join("MAIN_MAP.RAW"), hit).expect("hit map");
    let data = game.join("data");
    std::fs::create_dir_all(&data).expect("data folder");
    crate::save::isolate_thread(data);

    let mut m = Menu::build(gpu, game, None, None, true).expect("the menu");
    m.pc.dhc_terminal = 0;
    m.name = "Hunter".into();
    m.accept_waiver();
    m.screen = Screen::Main;
    assert!(m.overlay && !m.terminal_style());
    m
}

/// The middle of region `id` of the board shown.
fn button(m: &Menu, id: u8) -> (f32, f32) {
    let (_, r) = m.main_board().lit[usize::from(id)].expect("a button");
    (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0)
}

fn click(at: (f32, f32)) -> Input {
    let mut input = Input::default();
    (input.cursor, input.clicked) = (Some(at), true);
    input
}

/// With the statistics open a click only closes them, also on the pop-up's
/// Back (its region is Hunt's on the main menu) and where a button of the
/// menu is.
#[test]
#[ignore = "needs a graphics adapter"]
fn a_click_on_the_statistics_only_closes_them() {
    alone(
        "a_click_on_the_statistics_only_closes_them",
        statistics_click,
    );
}

fn statistics_click() {
    let scratch = scratch("stats");
    let (gpu, _target) = Gpu::offscreen((64, 64)).expect("a graphics adapter");
    let mut m = overlay_menu(&gpu, scratch.path());
    let hunt = button(&m, 1);
    m.stats = true;
    let back = button(&m, 1);
    assert_ne!(hunt, back);
    for at in [back, hunt] {
        m.stats = true;
        m.update(&gpu, 0.0, &click(at));
        assert!(!m.stats, "closed by a click at {at:?}");
        assert_eq!(m.screen, Screen::Main, "{at:?}");
    }
    // Closed, the same click is Hunt's.
    m.update(&gpu, 0.0, &click(hunt));
    assert_eq!(m.screen, Screen::Setup);
}

/// A touch just beside a button lands on it, but not under the survival
/// chooser, which covers the buttons.
#[test]
#[ignore = "needs a graphics adapter"]
fn a_touch_does_not_snap_to_a_button_under_the_survival_chooser() {
    alone(
        "a_touch_does_not_snap_to_a_button_under_the_survival_chooser",
        chooser_touch,
    );
}

fn chooser_touch() {
    let scratch = scratch("snap");
    let (gpu, _target) = Gpu::offscreen((64, 64)).expect("a graphics adapter");
    let mut m = overlay_menu(&gpu, scratch.path());
    let (_, r) = m.main_board().lit[1].expect("Hunt");
    let beside = (r.0 + r.2 + 8.0, r.1 + r.3 / 2.0);
    let mut touch = Input::default();
    (touch.cursor, touch.touch_mode) = (Some(beside), true);

    m.update(&gpu, 0.0, &touch);
    assert_eq!(m.main_board().region(m.cursor), 1);

    m.survival_pick = true;
    m.update(&gpu, 0.0, &touch);
    assert_eq!(m.cursor, Some(beside));
}
