//! Opt-in gate and confirmation modal for the "Multi-Trophy Room & Archive"
//! feature. Stored per-instance in `instance.cfg` (`game_cfg::MULTI_TROPHY_ROOM`,
//! default: off). No trophy room UI or save schema changes live here.

use std::path::PathBuf;

use super::*;
use crate::game_cfg::{multi_trophy_room, set_multi_trophy_room};
use crate::touch::TOUCH;
use c2_core::text::{tr, trf, Key};

/// A finished backup clone.
#[derive(Clone)]
pub(super) struct BackupStatus {
    pub(super) name: String,
    pub(super) path: PathBuf,
    pub(super) files_copied: usize,
}

impl BackupStatus {
    /// A phone's player can't open the folder: its path is left out.
    pub(super) fn text(&self, phone: bool) -> String {
        if phone {
            trf(
                Key::TrophyArchiveLauncherBackupDonePhone,
                &[&self.name, &self.files_copied],
            )
        } else {
            trf(
                Key::TrophyArchiveLauncherBackupDone,
                &[&self.name, &self.path.display(), &self.files_copied],
            )
        }
    }
}

pub(super) fn failed(why: &str) -> String {
    trf(Key::TrophyArchiveLauncherBackupFailed, &[&why])
}

/// The question before Multi-Trophy Room & Archive is turned on or off.
pub(super) struct Prompt {
    /// Turning it on.
    enable: bool,
    path: PathBuf,
    id: String,
    /// The backup clone being made.
    copying: bool,
    backup: Option<Result<BackupStatus, String>>,
}

impl Prompt {
    /// The clone asked for from `path` is done; whether this question asked.
    pub(super) fn backed_up(&mut self, path: &Path, status: &Result<BackupStatus, String>) -> bool {
        let mine = self.copying && self.path == path;
        if mine {
            self.copying = false;
            self.backup = Some(status.clone());
        }
        mine
    }

    /// The button that goes on: "Enable" once there is a clone to go back to.
    fn go_text(&self) -> &'static str {
        tr(match (self.enable, &self.backup) {
            (false, _) => Key::TrophyArchiveLauncherDisable,
            (true, Some(Ok(_))) => Key::TrophyArchiveLauncherEnable,
            (true, _) => Key::TrophyArchiveLauncherProceed,
        })
    }
}

#[derive(Clone, Copy)]
enum Answer {
    Backup,
    Go,
    Cancel,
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
        if crate::setting_previews_ui::setting_switch(
            ui,
            &mut checked,
            tr(Key::TrophyArchiveLauncherToggle),
            self.ui.mode,
        )
        .changed()
        {
            self.ui.dialog = Some(home::Dialog::MultiTrophy(Prompt {
                enable: !on,
                path,
                id,
                copying: false,
                backup: None,
            }));
        }
        help(ui, tr(Key::TrophyArchiveLauncherToggleHelp));
    }

    /// The question; returns `true` when it should close.
    pub(super) fn multi_trophy_dialog(&mut self, ctx: &egui::Context, prompt: &mut Prompt) -> bool {
        let phone = self.ui.mode == Mode::Phone;
        let busy = self.busy();
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("multi-trophy-dialog")).show(ctx, |ui| {
            let screen = ctx.content_rect().size();
            ui.set_width((screen.x - 48.0).clamp(200.0, 500.0));
            let title = if prompt.enable {
                Key::TrophyArchiveLauncherEnableTitle
            } else {
                Key::TrophyArchiveLauncherDisableTitle
            };
            ui.label(RichText::new(tr(title)).color(theme::gold()).strong());
            ui.add_space(4.0);
            // The body scrolls; the buttons stay in view.
            let buttons = if phone { 3.0 * (TOUCH + 8.0) } else { 60.0 };
            egui::ScrollArea::vertical()
                .max_height((screen.y - buttons - 110.0).max(TOUCH))
                .show(ui, |ui| prompt.body(ui, phone));
            ui.add_space(8.0);
            let choices = [
                (
                    Answer::Backup,
                    RichText::new(tr(Key::TrophyArchiveLauncherBackupButton)).color(theme::gold()),
                    !busy,
                ),
                (
                    Answer::Go,
                    RichText::new(prompt.go_text()).color(if prompt.enable {
                        theme::gold()
                    } else {
                        theme::red()
                    }),
                    !prompt.copying,
                ),
                (Answer::Cancel, RichText::new(tr(Key::CommonCancel2)), true),
            ];
            let mut button = |ui: &mut egui::Ui, (choice, text, on): (Answer, RichText, bool)| {
                let mut button = egui::Button::new(text);
                if phone {
                    button = button.min_size(egui::vec2(ui.available_width(), TOUCH));
                }
                if prompt.enable && matches!(choice, Answer::Go) {
                    button = button.fill(theme::green());
                }
                if ui.add_enabled(on, button).clicked() {
                    answer = Some(choice);
                }
            };
            if phone {
                choices.into_iter().for_each(|c| button(ui, c));
            } else {
                ui.horizontal_wrapped(|ui| choices.into_iter().for_each(|c| button(ui, c)));
            }
        });
        match answer {
            None => return false,
            Some(Answer::Backup) => {
                match self.start_backup_clone(&prompt.path) {
                    Ok(()) => {
                        prompt.copying = true;
                        prompt.backup = None;
                    }
                    Err(e) => prompt.backup = Some(Err(e)),
                }
                return false;
            }
            Some(Answer::Go) => match set_multi_trophy_room(&prompt.id, prompt.enable) {
                Err(e) => {
                    self.ui.note = Some((
                        trf(Key::TrophyArchiveLauncherSavingSettings, &[&e]),
                        theme::red(),
                    ));
                }
                Ok(()) if !prompt.enable => {
                    self.ui.note = Some((
                        tr(Key::TrophyArchiveLauncherDisabledReminder).into(),
                        theme::gold(),
                    ));
                }
                Ok(()) => {}
            },
            Some(Answer::Cancel) => {}
        }
        true
    }
}

impl Prompt {
    fn body(&self, ui: &mut egui::Ui, phone: bool) {
        let (note, advice) = if self.enable {
            (
                Key::TrophyArchiveLauncherEnableNote,
                Key::TrophyArchiveLauncherEnableBackup,
            )
        } else {
            (
                Key::TrophyArchiveLauncherDisableNote,
                Key::TrophyArchiveLauncherDisableBackup,
            )
        };
        ui.label(tr(note));
        ui.add_space(4.0);
        ui.label(tr(advice));
        if phone {
            ui.add_space(4.0);
            ui.label(tr(Key::TrophyArchiveLauncherBackupStorage));
        } else {
            ui.add_space(6.0);
            save_location_ui(ui, &self.id);
        }
        if self.copying {
            ui.add_space(8.0);
            ui.spinner();
        }
        if let Some(backup) = &self.backup {
            ui.add_space(8.0);
            let (text, color) = match backup {
                Ok(b) => (b.text(phone), theme::gold()),
                Err(e) => (failed(e), theme::red()),
            };
            ui.label(RichText::new(text).color(color));
        }
    }
}
