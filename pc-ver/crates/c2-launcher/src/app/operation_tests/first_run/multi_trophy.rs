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
            assert!(w.shows("additional confirmation"));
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
            assert!(w.shows("Backup clone '"));
            assert!(w.shows("2 file(s) copied"));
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
            w.click("Proceed Anyway");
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
            // Verify persisted on disk after cache clear.
            crate::game_cfg::refresh();
            assert!(!crate::game_cfg::multi_trophy_room("r"));
        },
    );
}
