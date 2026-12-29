//! Which menus an instance offers, plays with and packages for Android.
use super::*;

/// A game folder `name` in `t` with the empty files `files`.
fn folder(t: &crate::publish::tests::Temp, name: &str, files: &[&str]) -> PathBuf {
    let dir = t.0.join(name);
    for file in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }
    dir
}

/// A game built from an APK beside a standalone: Android (in place of
/// Original and Mod), Ice Age or the standalone's menu. On its own it has
/// the phone's only. The same with a recipe and without one.
#[test]
fn a_phone_base_offers_other_menus_only_beside_a_standalone() {
    let t = crate::publish::tests::Temp::new();
    let apk = folder(&t, "apk", &["HUNTDAT/MOBILE/GUI.PNG", "from-apk.txt"]);
    let extra = folder(&t, "extra", &["HUNTDAT/MENU/MENUM.TGA"]);
    let recipe = t.0.join("r.toml");
    std::fs::write(
        &recipe,
        "[recipe]\nid = 'r'\nbase = ''\n\n[[standalones]]\nid = 'extra'\n[standalones.files]\n'HUNTDAT/X.CAR' = 'sha256:00'\n",
    )
    .unwrap();
    let with_recipe = |beside: bool| {
        let mut app = launcher();
        app.cfg.recipe = Some(RecipeUse {
            path: recipe.clone(),
            game: Some(apk.clone()),
            overlays: Some(Vec::new()),
            folders: beside
                .then(|| ("extra".to_string(), extra.clone()))
                .into_iter()
                .collect(),
            on: true,
            ..Default::default()
        });
        app
    };
    let without_recipe = |beside: bool| {
        let mut app = launcher();
        app.cfg.base = Some(apk.clone());
        app.cfg.standalones.push(AddOn {
            path: extra.clone(),
            enabled: beside,
            skip: Default::default(),
        });
        app
    };
    for (beside, mut app) in [
        (false, with_recipe(false)),
        (true, with_recipe(true)),
        (false, without_recipe(false)),
        (true, without_recipe(true)),
    ] {
        assert!(app.has_phone_base() && app.has_phone_menus());
        app.cfg.menu_game = Some("extra".into());
        for (chosen, shown) in [
            (MenuStyle::Original, MenuStyle::Mobile),
            (MenuStyle::Mod, MenuStyle::Mobile),
            (MenuStyle::Mobile, MenuStyle::Mobile),
            (MenuStyle::IceAge, MenuStyle::IceAge),
            (MenuStyle::Game, MenuStyle::Game),
        ] {
            app.cfg.menu_style = chosen;
            let shown = if beside { shown } else { MenuStyle::Mobile };
            assert_eq!(app.menu_style(), shown, "{chosen:?} {beside}");
        }
        assert_eq!(app.menu_args()[0] == "--menu-art", beside);
    }
}

/// The Android package takes the menu Play uses, and the Android tab names
/// it, with a word where its pictures are missing.
#[test]
fn the_android_package_takes_the_instances_menu() {
    let t = crate::publish::tests::Temp::new();
    let pc = folder(&t, "pc", &["HUNTDAT/MENU/MENUM.TGA"]);
    let bare = folder(&t, "bare", &["HUNTDAT/_RES.TXT"]);
    let ice = folder(&t, "ice", &["HUNTDAT/MENU/MENUM.TGA"]);
    let kit = folder(&t, "ui", &["HUNTDAT/MOBILE/GUI.PNG"]);
    let mut app = launcher();
    let play = |app: &mut Launcher, game: &Path, style| {
        app.cfg.recipe = Some(RecipeUse {
            path: t.0.join("r.toml"),
            game: Some(game.to_path_buf()),
            overlays: Some(vec![kit.clone()]),
            on: true,
            ..Default::default()
        });
        app.cfg.menu_style = style;
        let menu = app.package_menu();
        let (label, note) = app.package_menu_text();
        (menu.name, menu.art, label, note.is_some())
    };
    let is = |name: &str, art: Option<&PathBuf>, label: &str, note: bool| {
        (name.to_string(), art.cloned(), label.to_string(), note)
    };
    assert_eq!(
        play(&mut app, &pc, MenuStyle::Mobile),
        is("mobile", None, "Android", false)
    );
    assert_eq!(
        play(&mut app, &pc, MenuStyle::Mod),
        is("mod", None, "Mod", false)
    );
    // No Carnivores 2 known: the game's own pictures stand in, as in Play.
    assert_eq!(
        play(&mut app, &pc, MenuStyle::Original),
        is("original", None, "Original", true)
    );
    app.cfg.ice_age = Some(ice.clone());
    assert_eq!(
        play(&mut app, &pc, MenuStyle::IceAge),
        is("ice-age", Some(&ice), "Ice Age", false)
    );
    // No PC pictures at all: the app falls back to the phone's menus.
    assert_eq!(
        play(&mut app, &bare, MenuStyle::Mod),
        is("mod", None, "Mod", true)
    );
    let note = app.package_menu_text().1.unwrap();
    assert!(note.contains("Android menu"), "{note}");
}

/// A PC game with the phone's menus as a UI-only overlay (the Apacolypse
/// case) can show them: Android is offered and chosen, and the PC menus
/// stay the choice of a PC game. Without the overlay it cannot.
#[test]
fn a_pc_game_with_the_phone_menus_as_an_overlay_offers_android() {
    let mut app = launcher();
    let t = crate::publish::tests::Temp::new();
    let (pc, ui) = (t.0.join("pc-game"), t.0.join("ui"));
    std::fs::create_dir_all(pc.join("HUNTDAT")).unwrap();
    std::fs::create_dir_all(ui.join("HUNTDAT/MOBILE")).unwrap();
    std::fs::write(
        ui.join(c2_mods::mobile_base::UI_MARKER),
        "c2rs-phone-ui 1\nkind = ui-overlay\nsource-apk = sha256:0\n",
    )
    .unwrap();
    let used = |overlays: Vec<PathBuf>| RecipeUse {
        path: t.0.join("r.toml"),
        game: Some(pc.clone()),
        overlays: Some(overlays),
        on: true,
        ..Default::default()
    };
    app.cfg.recipe = Some(used(vec![ui.clone()]));
    // Played with the overlay and the phone's menus, which the app draws.
    app.cfg.menu_style = MenuStyle::Mobile;
    let args = app.play_args();
    assert!(args
        .windows(2)
        .any(|a| a == ["--overlay", &ui.display().to_string()]));
    assert!(args.iter().any(|a| a == "--mobile-menu"), "{args:?}");
    assert!(app.has_phone_menus());
    assert!(!app.has_phone_base(), "the base is a PC game");
    // The overlay does not force Android: Original, Mod and Android each hold.
    for style in [MenuStyle::Original, MenuStyle::Mod, MenuStyle::Mobile] {
        app.cfg.menu_style = style;
        assert_eq!(app.menu_style(), style);
    }
    // Without the overlay there is no Android menu to choose.
    app.cfg.recipe = Some(used(Vec::new()));
    assert!(!app.has_phone_menus());
    app.cfg.menu_style = MenuStyle::Mobile;
    assert_eq!(app.menu_style(), MenuStyle::Mod);
}

/// An overlay pinned by the recipe (its folder in `folders`, its entry in
/// `[[overlays]]`, not in `RecipeUse.overlays`) gives the phone's menus too:
/// that is what the Base game page's "Phone menus" button makes.
#[test]
fn a_pinned_phone_overlay_offers_android() {
    let mut app = launcher();
    let t = crate::publish::tests::Temp::new();
    let (pc, ui) = (t.0.join("pc-game"), t.0.join("ui"));
    std::fs::create_dir_all(pc.join("HUNTDAT")).unwrap();
    std::fs::create_dir_all(ui.join("HUNTDAT/MOBILE")).unwrap();
    std::fs::write(
        ui.join(c2_mods::mobile_base::UI_MARKER),
        "c2rs-phone-ui 1\nkind = ui-overlay\nsource-apk = sha256:0\n",
    )
    .unwrap();
    let recipe = t.0.join("pinned.toml");
    std::fs::write(
        &recipe,
        "[recipe]\nid = 'pinned'\nbase = ''\n\n[[overlays]]\nid = 'ui'\ncredit = ''\nurl = ''\nfolder = 'ui'\n\n[overlays.files]\n\"HUNTDAT/MOBILE/GUI.PNG\" = \"sha256:{}\"\n".replace("{}", &"0".repeat(64)),
    )
    .unwrap();
    let used = RecipeUse {
        path: recipe,
        game: Some(pc.clone()),
        overlays: Some(Vec::new()),
        folders: [("ui".to_string(), ui.clone())].into_iter().collect(),
        on: true,
        ..Default::default()
    };
    app.cfg.recipe = Some(used);
    assert!(app.has_phone_menus(), "a pinned overlay with the kit");
    app.cfg.menu_style = MenuStyle::Mobile;
    assert_eq!(app.menu_style(), MenuStyle::Mobile);
    assert!(app.play_args().iter().any(|a| a == "--mobile-menu"));
}

/// The Base game page's menu choices are asked for many times a frame: the
/// recipe is parsed once, not per question, and again after it changes.
#[test]
fn drawing_the_menu_choices_parses_the_recipe_once() {
    let t = crate::publish::tests::Temp::new();
    let (game, sa) = (t.0.join("game"), t.0.join("sa"));
    for dir in [&game, &sa] {
        std::fs::create_dir_all(dir.join("HUNTDAT")).unwrap();
        std::fs::write(dir.join("HUNTDAT/_RES.TXT"), "characters {\n}\n.\n").unwrap();
    }
    let path = t.0.join("r.toml");
    std::fs::write(&path, "[recipe]\nid = 'r'\nname = 'R'\n").unwrap();
    let mut app = launcher();
    let used = RecipeUse {
        path: path.clone(),
        game: Some(game.clone()),
        folders: [("triassic".to_string(), sa)].into_iter().collect(),
        on: true,
        ..Default::default()
    };
    app.cfg.remembered.push(used.clone());
    app.cfg.recipe = Some(used);
    app.edit_recipe(&path);
    let ctx = egui::Context::default();
    let frame = |app: &mut Launcher| {
        app.cache.begin_frame();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.page(ui));
        });
        out.textures_delta.clear();
        app.cache.end_frame();
    };
    for _ in 0..3 {
        frame(&mut app);
    }
    let parses = app.cache.parses();
    assert!(parses <= 2, "{parses} parses in three frames");
    for _ in 0..3 {
        frame(&mut app);
    }
    assert_eq!(app.cache.parses(), parses, "an unchanged recipe");
    assert!(app.menu_games().is_empty());

    // A standalone added and saved is offered at once.
    let entry = format!(
        "\n[[standalones]]\nid = 'triassic'\ncredit = ''\nurl = ''\nfolder = 'sa'\n\n\
         [standalones.files]\n\"HUNTDAT/_RES.TXT\" = \"sha256:{}\"\n",
        "0".repeat(64)
    );
    let text = std::fs::read_to_string(&path).unwrap() + &entry;
    std::fs::write(&path, text).unwrap();
    assert_eq!(app.menu_games().len(), 1);
    // So is a base that gains the phone's menus, on the next frame.
    assert!(!app.has_phone_menus());
    std::fs::create_dir_all(game.join("HUNTDAT/MOBILE")).unwrap();
    frame(&mut app);
    assert!(app.has_phone_menus());
}
