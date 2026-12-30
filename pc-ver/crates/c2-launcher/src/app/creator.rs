//! Wiring for the Creator Suite tab (`crate::creator`): pickers, presets,
//! recent projects, Test in C2RS, and async export.

use std::path::PathBuf;

use c2_mods::creator::export::{export_project, ExportTarget};
use c2_mods::creator::presets::load_base_presets;
use c2_mods::creator::ProjectKind;
use eframe::egui;

use super::*;
use crate::creator::Action;

impl Launcher {
    /// Locate a configured base game root for loading Creator presets and
    /// launching add-ons in "Test in C2RS".
    pub(super) fn creator_base_game(&self) -> Option<PathBuf> {
        self.active_recipe()
            .and_then(|r| r.game.clone())
            .filter(|p| describe_game(p).is_some())
            .or_else(|| self.cfg.base.clone().filter(|p| describe_game(p).is_some()))
            .or_else(|| {
                self.cfg
                    .remembered
                    .iter()
                    .filter_map(|u| u.game.clone())
                    .find(|p| describe_game(p).is_some())
            })
    }

    pub(super) fn creator_tab(&mut self, ui: &mut egui::Ui) {
        let base_game = self.creator_base_game();
        let mode = self.ui.mode;
        let recent = self.cfg.recent_creator_projects.clone();
        let actions = self.ui.creator.ui(ui, mode, &recent, base_game.as_deref());
        self.apply_creator_actions(actions);
    }

    pub(super) fn apply_creator_actions(&mut self, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::Pick(intent, spec) => {
                    use crate::pick::Intent;
                    if matches!(
                        intent,
                        Intent::CreatorImportModFolder | Intent::CreatorImportModZip
                    ) {
                        self.drop_import_error();
                    }
                    crate::pick::ask(intent, spec);
                }
                Action::Note(msg, col) => {
                    self.ui.note = Some((msg, col));
                }
                Action::RecentAdd(path) => {
                    self.cfg.recent_creator_projects.retain(|p| p != &path);
                    self.cfg.recent_creator_projects.insert(0, path);
                    self.cfg.recent_creator_projects.truncate(12);
                    self.save();
                }
                Action::LoadPresets => {
                    self.load_creator_presets();
                }
                Action::SaveCar => match self.ui.creator.save_car() {
                    Ok(path) => {
                        self.ui.note = Some((format!("Saved {}", path.display()), theme::text()));
                    }
                    Err(e) => {
                        self.ui.note = Some((e, theme::red()));
                    }
                },
                Action::TestInC2rs => {
                    self.test_creator_in_c2rs();
                }
                Action::Export { target, out } => {
                    self.export_creator_project(target, out);
                }
                Action::ImportExistingMod { source, dest, opts } => {
                    self.drop_import_error();
                    self.import_existing_creator_mod(source, dest, opts);
                }
            }
        }
    }

    fn drop_import_error(&mut self) {
        crate::creator::drop_import_error(&mut self.ui.creator.status, &mut self.ui.note);
    }

    fn load_creator_presets(&mut self) {
        let Some(base) = self.creator_base_game() else {
            let msg = "No base game folder configured. Pick one in Instances or Settings first."
                .to_string();
            self.ui.creator.presets_error = Some(msg.clone());
            self.ui.note = Some((msg, theme::warn()));
            return;
        };
        match load_base_presets(&base) {
            Ok(presets) => {
                let msg = format!(
                    "Loaded {} animals and {} weapons from {}.",
                    presets.animals.len(),
                    presets.weapons.len(),
                    base.display()
                );
                self.ui.creator.presets = Some(presets);
                self.ui.creator.presets_error = None;
                self.ui.creator.status = Some(msg.clone());
                self.ui.note = Some((msg, theme::text()));
            }
            Err(e) => {
                let msg = format!("Failed to load presets from {}: {e}", base.display());
                self.ui.creator.presets_error = Some(msg.clone());
                self.ui.note = Some((msg, theme::red()));
            }
        }
    }

    fn test_creator_in_c2rs(&mut self) {
        if !self.can_start_operation() {
            return;
        }
        let Some(proj) = &self.ui.creator.project else {
            self.ui.note = Some((
                "Open or create a Creator project first.".into(),
                theme::warn(),
            ));
            return;
        };
        if let Err(e) = proj.save() {
            self.ui.note = Some((format!("Save failed before test: {e}"), theme::red()));
            return;
        }
        let kind = proj.kind;
        let root = proj.root.clone();
        if self.ui.creator.car_dirty && self.ui.creator.car.is_some() {
            let _ = self.ui.creator.save_car();
        }
        let args = match kind {
            ProjectKind::Addon => {
                let Some(base) = self.creator_base_game() else {
                    self.ui.note = Some((
                        "Testing an add-on requires a configured base game.".into(),
                        theme::red(),
                    ));
                    return;
                };
                vec![
                    "play".into(),
                    base.display().to_string(),
                    "--mod".into(),
                    root.display().to_string(),
                ]
            }
            ProjectKind::FullConversion => {
                vec!["play".into(), root.display().to_string()]
            }
        };
        if self.ui.mode == Mode::Phone {
            self.start_on_phone(Some(args));
            return;
        }
        let Some(pc) = find_tool("c2-pc", self.cfg.tools.as_deref()) else {
            self.ui.note = Some((
                "c2-pc not found: set the tools folder in Settings.".into(),
                theme::red(),
            ));
            return;
        };
        let step = Step::Launch { program: pc, args };
        if let Err(e) = self.job.start_task("Testing Creator project", move |job| {
            let (secs, result) = job.run_game(step);
            Ok(crate::jobs::Completion::Played(Box::new((
                None, secs, result,
            ))))
        }) {
            self.ui.note = Some((e, theme::red()));
        }
    }

    fn export_creator_project(&mut self, target: ExportTarget, out: PathBuf) {
        if !self.can_start_operation() {
            return;
        }
        let Some(proj) = self.ui.creator.project.clone() else {
            self.ui.note = Some(("No Creator project open.".into(), theme::warn()));
            return;
        };
        if self.ui.creator.car_dirty && self.ui.creator.car.is_some() {
            let _ = self.ui.creator.save_car();
        }
        let base_game = self.creator_base_game();
        if let Err(e) = self
            .job
            .start_task("Exporting Creator project", move |job| {
                job.log(format!("Exporting to {}...", out.display()));
                let res = export_project(&proj, target, &out, base_game.as_deref())
                    .map_err(|e| e.to_string());
                Ok(crate::jobs::Completion::CreatorExport(res))
            })
        {
            self.ui.note = Some((e, theme::red()));
        }
    }

    fn import_existing_creator_mod(
        &mut self,
        source: PathBuf,
        dest: PathBuf,
        opts: c2_mods::creator::import::ImportOptions,
    ) {
        if !self.can_start_operation() {
            return;
        }
        if let Err(e) = self.job.start_task("Importing existing mod", move |job| {
            job.log(format!(
                "Importing {} -> {}...",
                source.display(),
                dest.display()
            ));
            let res = c2_mods::creator::import::import_mod(&source, &dest, &opts)
                .map_err(|e| e.to_string());
            Ok(crate::jobs::Completion::CreatorModImport(Box::new(res)))
        }) {
            self.ui.note = Some((e, theme::red()));
        }
    }
}
