//! Answers to `pick::ask`: the chooser's page on the phone, and each pick
//! handed to the page that asked for it.

use eframe::egui;

use super::apk_choice::Making;
use super::Launcher;
use crate::pick::Intent;
use crate::theme;

impl Launcher {
    /// Opens the chooser for a request waiting (the phone only).
    pub(super) fn open_chooser(&mut self) {
        #[cfg(target_os = "android")]
        if let Some((intent, spec)) = crate::pick::take_request() {
            self.ui.chooser = Some(crate::chooser::Chooser::open(intent, spec));
        }
    }

    /// The chooser, drawn in place of the page while it is open.
    pub(super) fn chooser_page(&mut self, ui: &mut egui::Ui) {
        let Some(c) = &mut self.ui.chooser else {
            return;
        };
        match c.ui(ui) {
            None => {}
            Some(crate::chooser::Done::Cancelled) => self.ui.chooser = None,
            Some(crate::chooser::Done::Storage(intent, spec)) => {
                self.ui.chooser = None;
                // A running job may be reading the last pick's copy (an APK
                // build does), so the next pick waits for it.
                #[cfg(target_os = "android")]
                if self.busy() {
                    self.ui.note = Some((
                        "Wait for the running job to finish, then pick the file again.".into(),
                        theme::red(),
                    ));
                } else {
                    crate::pick::system(intent, spec);
                }
                #[cfg(not(target_os = "android"))]
                let _ = (intent, spec);
            }
            Some(crate::chooser::Done::Picked(intent, paths)) => {
                self.ui.chooser = None;
                #[cfg(target_os = "android")]
                crate::pick::give(intent, paths);
                #[cfg(not(target_os = "android"))]
                let _ = (intent, paths);
            }
        }
    }

    /// Hands each answer to what asked for it.
    pub(super) fn handle_picks(&mut self) {
        if let Some(e) = crate::pick::take_error() {
            self.ui.note = Some((e, theme::red()));
        }
        while let Some((intent, paths)) = crate::pick::take() {
            let first = paths.first().cloned();
            match intent {
                Intent::ImportRecipe => {
                    if let Some(p) = first {
                        self.import_recipe_from(&p);
                    }
                }
                Intent::BaseApk => {
                    if let Some(apk) = first {
                        self.apk_chosen(apk, Making::BaseGame);
                    }
                }
                Intent::MenuApk => {
                    if let Some(apk) = first {
                        self.apk_chosen(apk, Making::MenuOverlay);
                    }
                }
                Intent::ApkBuildFolder => {
                    if let Some(dir) = first {
                        self.apk_folder_picked(dir);
                    }
                }
                Intent::RepairFolder(recipe) => {
                    if let Some(dir) = first {
                        self.repair_folder_picked(recipe, dir);
                    }
                }
                Intent::RepairOverlay(recipe, id) => {
                    if let Some(dir) = first {
                        self.repair_overlay_picked(recipe, &id, &dir);
                    }
                }
                Intent::Source(t) => {
                    if let Some(p) = first {
                        self.source_picked(Some(t), p);
                    }
                }
                Intent::SourceFolder => {
                    if let Some(p) = first {
                        self.source_folder_picked(p);
                    }
                }
                Intent::Downloads => {
                    if let Some(p) = first {
                        if self.cfg.add_search_dir(p) {
                            self.save();
                        }
                    }
                }
                #[cfg(feature = "hands-editor")]
                Intent::HandsFile => {
                    if let (Some(p), Some(e)) = (first, &mut self.ui.recipe_edit) {
                        if let Err(msg) = e.hands_import_file(p) {
                            self.ui.note = Some((msg, theme::red()));
                        }
                    }
                }
                Intent::BaseFolder | Intent::Pins(_) | Intent::EntryFolder(_) => {
                    if let Some(e) = &mut self.ui.recipe_edit {
                        e.picked(intent, paths);
                    }
                }
                Intent::CreatorOpenProject => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_open_project(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorOpenCar => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_open_car(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorImportTexture => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_import_texture(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorImportSound => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_import_sound(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorImportModel => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_import_model(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorExportPath => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_export_path(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorNewProjectDir => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_new_project_dir(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorUnpackDir => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_unpack_dir(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorRepackDir => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_repack_dir(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorImportGlbAnimated => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_import_glb_animated(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorImportMenuPic => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_import_menu_pic(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorImportMenuSound => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_import_menu_sound(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorImportAreaMap => {
                    if let Some(p) = first {
                        let mut actions = Vec::new();
                        self.ui.creator.on_import_area_map(p, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorImportModFolder | Intent::CreatorImportModZip => {
                    if let Some(p) = first {
                        let base = self.creator_base_game();
                        let mut actions = Vec::new();
                        self.ui
                            .creator
                            .on_import_mod_source(p, base.as_deref(), &mut actions);
                        self.apply_creator_actions(actions);
                    }
                }
                Intent::CreatorImportModDest => {
                    if let Some(p) = first {
                        self.ui.creator.on_import_mod_dest(p);
                    }
                }
            }
        }
    }
}
