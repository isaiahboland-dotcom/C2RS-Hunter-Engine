//! Tests for the Multi-Trophy Room & Archive opt-in toggle and confirmation
//! modals (enable warning, backup clone, proceed, cancel, and disable warning).
use super::*;
use crate::app::sources::WHATS_NEW;

#[test]
fn enable_modal_warns_shows_save_path_and_cancel_leaves_off() {
    isolated(
        "multi_trophy::enable_modal_warns_shows_save_path_and_cancel_leaves_off",
        |scratch| {
            crate::game_cfg::refresh();
            let path = recipe(&scratch.join("recipes"), "");
            let save_dir = crate::config::instance_data_dir("r");
            std::fs::create_dir_all(&save_dir).unwrap();
            let sav_path = save_dir.join("trophy00.sav");
            std::fs::write(&sav_path, b"orig-save").unwrap();

            let mut w = Window::past_notices(scratch);
            w.app.cfg.notices_seen.insert(WHATS_NEW.into());
            w.app.edit_recipe(&path);
            w.settle();

            assert!(!crate::game_cfg::multi_trophy_room("r"));
            w.click("Multi-Trophy Room & Archive");

            // Modal is open and feature is still OFF.
            assert!(!crate::game_cfg::multi_trophy_room("r"));
            assert!(w.shows("Enable Multi-Trophy Room & Archive?"));
            assert!(w.shows("Turning this off later hides your other rooms and the Archive until you turn it on again. A backup of your saves is still a good idea."));
            assert!(w.shows(&sav_path.display().to_string()));
            assert!(w.shows("Create a Backup Clone"));
            assert!(w.shows("Proceed Anyway"));
            assert!(w.shows("Cancel"));

            w.click("Cancel");
            assert!(w.app.ui.dialog.is_none());
            assert!(!crate::game_cfg::multi_trophy_room("r"));
        },
    );
}

#[test]
fn create_backup_clone_copies_saves_and_confirms_in_modal() {
    isolated(
        "multi_trophy::create_backup_clone_copies_saves_and_confirms_in_modal",
        |scratch| {
            crate::game_cfg::refresh();
            let dir = scratch.join("recipes");
            let path = recipe(&dir, "");
            let save_dir = crate::config::instance_data_dir("r");
            std::fs::create_dir_all(&save_dir).unwrap();
            std::fs::write(save_dir.join("trophy00.sav"), b"trophy-data").unwrap();
            std::fs::write(save_dir.join("trophy00.rec"), b"rec-data").unwrap();

            let mut w = Window::past_notices(scratch);
            w.app.cfg.notices_seen.insert(WHATS_NEW.into());
            w.app.edit_recipe(&path);
            w.settle();

            w.click("Multi-Trophy Room & Archive");
            w.click("Create a Backup Clone");

            // Modal stays open and confirms backup succeeded.
            assert!(w.app.ui.dialog.is_some());
            assert!(w.shows("Backup clone `r backup` created at `"));
            assert!(!w.shows("safely"));
            assert!(!crate::game_cfg::multi_trophy_room("r"));

            // Backup clone recipe and save files exist independently.
            let backup_toml = dir.join("r-backup.toml");
            assert!(backup_toml.exists());
            let backup_dir = crate::config::instance_data_dir("r-backup");
            assert_eq!(
                std::fs::read(backup_dir.join("trophy00.sav")).unwrap(),
                b"trophy-data"
            );
            assert_eq!(
                std::fs::read(backup_dir.join("trophy00.rec")).unwrap(),
                b"rec-data"
            );

            // Proceeding enables the flag for this instance only.
            w.click("Enable");
            assert!(w.app.ui.dialog.is_none());
            assert!(crate::game_cfg::multi_trophy_room("r"));
            assert!(!crate::game_cfg::multi_trophy_room("r-backup"));
        },
    );
}

#[test]
fn disabling_requires_confirmation_and_shows_save_path() {
    isolated(
        "multi_trophy::disabling_requires_confirmation_and_shows_save_path",
        |scratch| {
            crate::game_cfg::refresh();
            let path = recipe(&scratch.join("recipes"), "");
            let save_dir = crate::config::instance_data_dir("r");
            std::fs::create_dir_all(&save_dir).unwrap();
            let sav_path = save_dir.join("trophy00.sav");
            std::fs::write(&sav_path, b"orig-save").unwrap();
            crate::game_cfg::set_multi_trophy_room("r", true).unwrap();

            let mut w = Window::past_notices(scratch);
            w.app.cfg.notices_seen.insert(WHATS_NEW.into());
            w.app.edit_recipe(&path);
            w.settle();

            w.click("Multi-Trophy Room & Archive");
            // Still ON until confirmed.
            assert!(crate::game_cfg::multi_trophy_room("r"));
            assert!(w.shows("Disable Multi-Trophy Room & Archive?"));
            assert!(w.shows(&sav_path.display().to_string()));

            w.click("Cancel");
            assert!(crate::game_cfg::multi_trophy_room("r"));

            w.click("Multi-Trophy Room & Archive");
            w.click("Disable");
            assert!(w.app.ui.dialog.is_none());
            assert!(!crate::game_cfg::multi_trophy_room("r"));
            assert!(w.note().contains("Back up your saves again now."));
            // Verify persisted on disk after cache clear.
            crate::game_cfg::refresh();
            assert!(!crate::game_cfg::multi_trophy_room("r"));
        },
    );
}

/// The editor of an instance `r` with a hunter's two files, in a game of
/// its own.
fn editing(scratch: &Path) -> (Window, PathBuf) {
    crate::game_cfg::refresh();
    let path = recipe(&scratch.join("recipes"), "");
    let saves = crate::config::instance_data_dir("r");
    std::fs::create_dir_all(&saves).unwrap();
    std::fs::write(saves.join("trophy00.sav"), b"save").unwrap();
    std::fs::write(saves.join("trophy00.trm"), b"collection").unwrap();
    let mut w = Window::past_notices(scratch);
    w.app.cfg.notices_seen.insert(WHATS_NEW.into());
    remember(&mut w, &path, Some(game(&scratch.join("game"), b"sa")));
    w.app.edit_recipe(&path);
    w.settle();
    (w, path)
}

#[test]
fn disable_offers_a_backup_clone() {
    isolated("multi_trophy::disable_offers_a_backup_clone", |scratch| {
        let (mut w, path) = editing(scratch);
        crate::game_cfg::set_multi_trophy_room("r", true).unwrap();
        w.settle();
        w.click("Multi-Trophy Room & Archive");
        assert!(w.shows("It keeps this setting on"));
        w.click("Create a Backup Clone");
        // Made, and the original still on until it is confirmed.
        assert!(w.shows("Backup clone `r backup` created"));
        assert!(crate::game_cfg::multi_trophy_room("r"));
        let saves = crate::config::instance_data_dir("r-backup");
        assert_eq!(
            std::fs::read(saves.join("trophy00.trm")).unwrap(),
            b"collection"
        );
        w.click("Disable");
        assert!(!crate::game_cfg::multi_trophy_room("r"));
        assert!(crate::game_cfg::multi_trophy_room("r-backup"));
        assert!(path.with_file_name("r-backup.toml").exists());
    });
}

#[test]
fn enable_reads_enable_after_a_backup() {
    isolated(
        "multi_trophy::enable_reads_enable_after_a_backup",
        |scratch| {
            let (mut w, _) = editing(scratch);
            let has = |w: &Window, label: &str| w.drawn.iter().any(|(t, _)| t == label);
            w.click("Multi-Trophy Room & Archive");
            assert!(has(&w, "Proceed Anyway") && !has(&w, "Enable"));
            w.click("Create a Backup Clone");
            assert!(has(&w, "Enable") && !has(&w, "Proceed Anyway"));
            // Another question starts over.
            w.click("Cancel");
            w.click("Multi-Trophy Room & Archive");
            assert!(has(&w, "Proceed Anyway"));
        },
    );
}

/// The clone plays with its own game, and deleting it takes that along.
#[test]
fn a_backup_clone_plays_from_its_own_folders() {
    isolated(
        "multi_trophy::a_backup_clone_plays_from_its_own_folders",
        |scratch| {
            let (mut w, path) = editing(scratch);
            w.click("Multi-Trophy Room & Archive");
            w.click("Create a Backup Clone");
            let to = path.with_file_name("r-backup.toml");
            let used = w.app.cfg.remembered(&to).cloned().unwrap();
            let own = used.game.clone().unwrap();
            assert!(own.starts_with(crate::config::data_dir().join("clones")));
            std::fs::remove_dir_all(scratch.join("game")).unwrap();
            assert_eq!(std::fs::read(own.join("HUNTDAT/X.CAR")).unwrap(), b"sa");
            // Play is given the clone's folder.
            w.click("Cancel");
            w.app.cfg.recipe = Some(RecipeUse { on: true, ..used });
            let args = w.app.play_args();
            assert_eq!(args[1], own.display().to_string());
            // Another backup takes another name, also after this one is
            // deleted: its saves are still there.
            w.app.remove_instance(&to).unwrap();
            assert!(!own.exists());
            assert!(crate::config::instance_data_dir("r-backup").exists());
            w.settle();
            w.app.start_backup_clone(&path).unwrap();
            w.settle();
            assert!(path.with_file_name("r-backup-2.toml").exists());
        },
    );
}

/// A backup of an instance with a program of its own, made after the
/// launcher got another one, keeps the instance's.
#[test]
fn a_backup_clone_takes_the_program_its_source_plays_with() {
    isolated(
        "multi_trophy::a_backup_clone_takes_the_program_its_source_plays_with",
        |scratch| {
            let (mut w, path) = editing(scratch);
            let file = format!("c2-pc{}", std::env::consts::EXE_SUFFIX);
            let program = |dir: &str, bytes: &str| {
                std::fs::create_dir_all(scratch.join(dir)).unwrap();
                std::fs::write(scratch.join(dir).join(&file), bytes).unwrap();
                scratch.join(dir).join(&file)
            };
            program("tools", "launcher's");
            let own = program("own", "source's");
            w.app.cfg.tools = Some(scratch.join("tools"));
            w.app.cfg.instance_engines.insert(path.clone(), own.clone());
            let mut backup = |to: &str| {
                w.app.start_backup_clone(&path).unwrap();
                w.settle();
                let to = path.with_file_name(to);
                let engine = w.app.cfg.instance_engines[&to].clone();
                assert!(engine.starts_with(crate::config::data_dir().join("clones")));
                std::fs::read_to_string(engine).unwrap()
            };
            assert_eq!(backup("r-backup.toml"), "source's");
            // One that was removed is not played with any more.
            std::fs::remove_file(&own).unwrap();
            assert_eq!(backup("r-backup-2.toml"), "launcher's");
        },
    );
}

#[test]
fn dialogs_fit_a_phone() {
    isolated("multi_trophy::dialogs_fit_a_phone", |scratch| {
        for on in [false, true] {
            let (mut w, _) = editing(scratch);
            crate::game_cfg::set_multi_trophy_room("r", on).unwrap();
            w.app.ui.mode = Mode::Phone;
            w.settle();
            w.click("Multi-Trophy Room & Archive");
            let go = if on { "Disable" } else { "Proceed Anyway" };
            // Upright, and on its side.
            for size in [egui::vec2(360.0, 640.0), egui::vec2(640.0, 360.0)] {
                w.size = size;
                w.settle();
                let place = |label: &str| {
                    let found = w.drawn.iter().find(|(t, _)| t == label);
                    found.unwrap_or_else(|| panic!("no {label} at {size:?}")).1
                };
                let labels = ["Create a Backup Clone", go, "Cancel"].map(place);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                for pair in labels.windows(2) {
                    // One under the other, a finger's height each.
                    let step = pair[1].center().y - pair[0].center().y;
                    assert!(step >= crate::touch::TOUCH, "{step} at {size:?}");
                }
                for label in labels {
                    let tall = egui::vec2(label.width(), crate::touch::TOUCH);
                    let button = egui::Rect::from_center_size(label.center(), tall);
                    assert!(screen.contains_rect(button), "{button:?} at {size:?}");
                }
                // The paths a phone's player can't open are left out.
                assert!(!w.shows("trophy00.sav"));
            }
            w.size = egui::vec2(1200.0, 3000.0);
            w.settle();
            w.click("Create a Backup Clone");
            assert!(w.shows("created ("), "{:?}", w.drawn);
            assert!(!w.shows("created at"));
            w.click("Cancel");
        }
    });
}
