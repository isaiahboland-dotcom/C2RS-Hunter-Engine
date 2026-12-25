//! Opt-in gate and confirmation modals for the "Multi-Trophy Room & Archive"
//! feature. Stored per-instance in `instance.cfg` (`game_cfg::MULTI_TROPHY_ROOM`,
//! default: off). No trophy room UI or save schema changes live here.

use std::path::PathBuf;

use super::*;
use crate::game_cfg::{multi_trophy_room, set_multi_trophy_room};
use c2_core::text::{tr, trf, Key};

/// Result summary for a backup clone created from the enable modal.
pub(super) struct BackupStatus {
    pub(super) name: String,
    pub(super) path: PathBuf,
    pub(super) files_copied: usize,
}

/// Modal state when attempting to enable Multi-Trophy Room & Archive.
pub(super) struct EnablePrompt {
    pub(super) path: PathBuf,
    pub(super) id: String,
    pub(super) backup: Option<Result<BackupStatus, String>>,
}

/// Modal state when attempting to disable Multi-Trophy Room & Archive.
pub(super) struct DisablePrompt {
    pub(super) id: String,
}

/// Returns the instance's save folder and any existing `trophy0N.sav` files in it.
pub(super) fn instance_save_info(id: &str) -> (PathBuf, Vec<PathBuf>) {
    let dir = crate::config::instance_data_dir(id);
    let mut sav_files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            let is_slot = lower
                .strip_prefix("trophy0")
                .and_then(|r| r.strip_suffix(".sav"))
                .and_then(|d| d.parse::<i32>().ok())
                .is_some_and(|d| (0..10).contains(&d));
            if is_slot && path.is_file() {
                sav_files.push(path);
            }
        }
    }
    sav_files.sort();
    (dir, sav_files)
}

fn save_location_ui(ui: &mut egui::Ui, id: &str) {
    let (dir, sav_files) = instance_save_info(id);
    ui.label(
        RichText::new(tr(Key::TrophyArchiveLauncherSaveLocation))
            .color(theme::sand())
            .strong(),
    );
    ui.label(RichText::new(dir.display().to_string()).color(theme::path()));
    if sav_files.is_empty() {
        help(ui, tr(Key::TrophyArchiveLauncherNoSaves));
    } else {
        for sav in &sav_files {
            ui.label(RichText::new(format!("  • {}", sav.display())).color(theme::path()));
        }
    }
}

impl Launcher {
    /// Instance editor panel offering the opt-in toggle.
    pub(super) fn multi_trophy_ui(&mut self, ui: &mut egui::Ui) {
        let Some(e) = &self.ui.recipe_edit else {
            return;
        };
        let id = e.saved_id().to_owned();
        let path = e.path.clone();
        ui.label(RichText::new(tr(Key::TrophyArchiveLauncherSection)).color(theme::section()));
        let on = multi_trophy_room(&id);
        let mut checked = on;
        if ui
            .checkbox(&mut checked, tr(Key::TrophyArchiveLauncherToggle))
            .changed()
        {
            if !on && checked {
                self.ui.dialog = Some(home::Dialog::MultiTrophyEnable(EnablePrompt {
                    path,
                    id,
                    backup: None,
                }));
            } else if on && !checked {
                self.ui.dialog = Some(home::Dialog::MultiTrophyDisable(DisablePrompt { id }));
            }
        }
        help(ui, tr(Key::TrophyArchiveLauncherToggleHelp));
    }

    /// Modal shown when trying to enable Multi-Trophy Room & Archive.
    /// Returns `true` when the modal should close.
    pub(super) fn multi_trophy_enable_dialog(
        &mut self,
        ctx: &egui::Context,
        prompt: &mut EnablePrompt,
    ) -> bool {
        let mut done = false;
        let mut create_backup = false;
        let mut proceed = false;
        egui::Modal::new(egui::Id::unique("multi-trophy-enable-dialog")).show(ctx, |ui| {
            ui.set_width(500.0);
            ui.label(
                RichText::new(tr(Key::TrophyArchiveLauncherEnableTitle))
                    .color(theme::gold())
                    .strong(),
            );
            ui.add_space(4.0);
            ui.label(tr(Key::TrophyArchiveLauncherEnableNote));
            ui.add_space(4.0);
            ui.label(tr(Key::TrophyArchiveLauncherEnableBackup));
            ui.add_space(6.0);
            save_location_ui(ui, &prompt.id);
            if let Some(backup) = &prompt.backup {
                ui.add_space(8.0);
                match backup {
                    Ok(b) => {
                        ui.label(
                            RichText::new(trf(
                                Key::TrophyArchiveLauncherBackupDone,
                                &[&b.name, &b.path.display(), &b.files_copied],
                            ))
                            .color(theme::gold()),
                        );
                    }
                    Err(err) => {
                        ui.label(
                            RichText::new(trf(Key::TrophyArchiveLauncherBackupFailed, &[err]))
                                .color(theme::red()),
                        );
                    }
                }
            }
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(
                        RichText::new(tr(Key::TrophyArchiveLauncherBackupButton))
                            .color(theme::gold()),
                    )
                    .clicked()
                {
                    create_backup = true;
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(tr(Key::TrophyArchiveLauncherProceed))
                                .color(theme::gold()),
                        )
                        .fill(theme::green()),
                    )
                    .clicked()
                {
                    proceed = true;
                }
                if ui.button(tr(Key::CommonCancel2)).clicked() {
                    done = true;
                }
            });
        });
        if create_backup {
            prompt.backup = Some(
                self.clone_backup_instance(&prompt.path)
                    .map(|c| BackupStatus {
                        name: c.name,
                        path: c.path,
                        files_copied: c.files_copied,
                    }),
            );
        }
        if proceed {
            if let Err(e) = set_multi_trophy_room(&prompt.id, true) {
                self.ui.note = Some((
                    trf(Key::TrophyArchiveLauncherSavingSettings, &[&e]),
                    theme::red(),
                ));
            }
            done = true;
        }
        done
    }

    /// Modal shown when trying to disable Multi-Trophy Room & Archive after
    /// it has been enabled. Returns `true` when the modal should close.
    pub(super) fn multi_trophy_disable_dialog(
        &mut self,
        ctx: &egui::Context,
        prompt: &DisablePrompt,
    ) -> bool {
        let mut done = false;
        let mut disable = false;
        egui::Modal::new(egui::Id::unique("multi-trophy-disable-dialog")).show(ctx, |ui| {
            ui.set_width(480.0);
            ui.label(
                RichText::new(tr(Key::TrophyArchiveLauncherDisableTitle))
                    .color(theme::gold())
                    .strong(),
            );
            ui.add_space(4.0);
            ui.label(tr(Key::TrophyArchiveLauncherDisableNote));
            ui.add_space(6.0);
            save_location_ui(ui, &prompt.id);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .button(
                        RichText::new(tr(Key::TrophyArchiveLauncherDisable)).color(theme::red()),
                    )
                    .clicked()
                {
                    disable = true;
                }
                if ui.button(tr(Key::CommonCancel2)).clicked() {
                    done = true;
                }
            });
        });
        if disable {
            if let Err(e) = set_multi_trophy_room(&prompt.id, false) {
                self.ui.note = Some((
                    trf(Key::TrophyArchiveLauncherSavingSettings, &[&e]),
                    theme::red(),
                ));
            }
            done = true;
        }
        done
    }
}
