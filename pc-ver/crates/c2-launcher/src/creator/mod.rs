//! C2RS Creator Suite UI: project wizard, interactive 3D `.CAR` workshop,
//! animal & weapon editors, and compatibility validator / exporter.

mod animal_ui;
mod areas_ui;
mod branding_ui;
pub(crate) mod car_view;
mod export_ui;
mod home;
pub(crate) use home::{drop_import_error, IMPORT_FAILED};
pub(crate) mod import_wizard;
pub(crate) mod limits_ui;
mod model_picker;
mod rules_ui;
#[cfg(test)]
mod tests;
mod weapon_ui;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use c2_formats::car::{self, Car};
use c2_formats::{car_edit, gltf, tga, three_df, wav};
use c2_mods::car_package;
use c2_mods::creator::branding::{self, MenuPicSlot, MenuSoundSlot};
use c2_mods::creator::export::{validate_project, ExportTarget, ValidationReport};
use c2_mods::creator::import::{inspect_mod_source, ImportOptions, ImportReport};
use c2_mods::creator::presets::BasePresets;
use c2_mods::creator::{CreatorProject, ProjectKind};
use eframe::egui::{self, Color32, RichText};

use crate::pick::{self, Intent};
use crate::{theme, Mode};

/// Top-level screen inside the Creator tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Screen {
    #[default]
    Hub,
    Editor,
}

/// Guided 4-step flow inside `Screen::Editor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum EditorStep {
    #[default]
    ModelLook,
    AnimsSounds,
    StatsBehavior,
    TestExport,
}

impl EditorStep {
    pub(crate) const ALL: [Self; 4] = [
        Self::ModelLook,
        Self::AnimsSounds,
        Self::StatsBehavior,
        Self::TestExport,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::ModelLook => "1. Model & Look",
            Self::AnimsSounds => "2. Animations & Sounds",
            Self::StatsBehavior => "3. Stats & Behavior",
            Self::TestExport => "4. Test & Export",
        }
    }

    pub(crate) fn prev(self) -> Option<Self> {
        match self {
            Self::ModelLook => None,
            Self::AnimsSounds => Some(Self::ModelLook),
            Self::StatsBehavior => Some(Self::AnimsSounds),
            Self::TestExport => Some(Self::StatsBehavior),
        }
    }

    pub(crate) fn next(self) -> Option<Self> {
        match self {
            Self::ModelLook => Some(Self::AnimsSounds),
            Self::AnimsSounds => Some(Self::StatsBehavior),
            Self::StatsBehavior => Some(Self::TestExport),
            Self::TestExport => None,
        }
    }
}

/// Active sub-tab inside Step 3 (`EditorStep::StatsBehavior`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum StatsTab {
    #[default]
    Dinosaurs,
    Weapons,
    Areas,
    Branding,
    Rules,
}

/// Active tab inside [`areas_ui`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum AreasTab {
    #[default]
    Areas,
    Spawn,
    Pack,
    Trophy,
}

/// Active tab inside [`branding_ui`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BrandingTab {
    #[default]
    Prices,
    MenuPics,
    MenuTexts,
    MenuSounds,
    Theme,
}

/// Active tab inside [`rules_ui`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SidecarTab {
    #[default]
    Rules,
    Behavior,
    Predation,
    Flee,
    MapRules,
}

/// Confirmation dialog state before importing an existing mod into a new
/// Creator workspace.
#[derive(Debug, Clone)]
pub(crate) struct ModImportDialog {
    pub source: PathBuf,
    pub name: String,
    pub id: String,
    pub kind: ProjectKind,
    pub dest_dir: PathBuf,
    pub dest_text: String,
    pub diff_base_game: bool,
    pub detected_note: String,
}

/// Actions emitted by [`State::ui`] to `app/creator.rs`.
#[derive(Debug, Clone)]
pub(crate) enum Action {
    Pick(Intent, pick::Spec),
    TestInC2rs,
    Export {
        target: ExportTarget,
        out: PathBuf,
    },
    ImportExistingMod {
        source: PathBuf,
        dest: PathBuf,
        opts: ImportOptions,
    },
    LoadPresets,
    Note(String, Color32),
    RecentAdd(PathBuf),
    SaveCar,
}

/// A compact button on a desktop; on a phone a full one, since egui's small
/// button ignores the minimum tap height.
fn row_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    if crate::touch::phone() {
        ui.button(label)
    } else {
        ui.small_button(label)
    }
}

/// State owned by the Creator Suite tab.
pub(crate) struct State {
    pub screen: Screen,
    pub editor_step: EditorStep,
    pub stats_tab: StatsTab,
    pub hub_summaries: HashMap<PathBuf, home::ProjectSummary>,
    pub import_wizard: Option<import_wizard::ImportWizard>,
    pub mod_import_dialog: Option<ModImportDialog>,
    pub last_import_report: Option<ImportReport>,
    pub animal_preset_filter: Option<import_wizard::DinoCategory>,
    pub project: Option<CreatorProject>,
    pub car: Option<Car>,
    pub car_path: Option<PathBuf>,
    pub car_dirty: bool,
    pub selected_animal: usize,
    pub selected_weapon: usize,
    pub selected_area: usize,
    pub selected_spawn: usize,
    pub selected_pack: usize,
    pub selected_trophy: usize,
    pub selected_menu_pic: usize,
    pub selected_menu_text: usize,
    pub selected_menu_sound: usize,
    pub areas_tab: AreasTab,
    pub branding_tab: BrandingTab,
    pub sidecar_tab: SidecarTab,
    pub pending_menu_pic_slot: Option<String>,
    pub pending_menu_sound_slot: Option<String>,
    pub glb_bake_fps: u32,
    pub glb_bake_scale: f32,
    pub presets: Option<BasePresets>,
    pub presets_error: Option<String>,
    pub export_target: ExportTarget,
    pub export_report: Option<ValidationReport>,
    pub new_kind: ProjectKind,
    pub new_name: String,
    pub new_id: String,
    pub workshop: car_view::Workshop,
    pub model_picker: Option<model_picker::Picker>,
    /// Set by the editor's "< Projects"; the app asks first if there are unsaved changes.
    pub leave_requested: bool,
    pub status: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            screen: Screen::Hub,
            editor_step: EditorStep::ModelLook,
            stats_tab: StatsTab::Dinosaurs,
            hub_summaries: HashMap::new(),
            import_wizard: None,
            mod_import_dialog: None,
            last_import_report: None,
            animal_preset_filter: None,
            project: None,
            car: None,
            car_path: None,
            car_dirty: false,
            selected_animal: 0,
            selected_weapon: 0,
            selected_area: 0,
            selected_spawn: 0,
            selected_pack: 0,
            selected_trophy: 0,
            selected_menu_pic: 0,
            selected_menu_text: 0,
            selected_menu_sound: 0,
            areas_tab: AreasTab::Areas,
            branding_tab: BrandingTab::Prices,
            sidecar_tab: SidecarTab::Rules,
            pending_menu_pic_slot: None,
            pending_menu_sound_slot: None,
            glb_bake_fps: 15,
            glb_bake_scale: 1.0,
            presets: None,
            presets_error: None,
            export_target: ExportTarget::C2rsAddonFolder,
            export_report: None,
            new_kind: ProjectKind::Addon,
            new_name: "My C2 Mod".into(),
            new_id: "my-c2-mod".into(),
            workshop: car_view::Workshop::default(),
            model_picker: None,
            leave_requested: false,
            status: None,
        }
    }
}

impl State {
    /// True when the Creator tab should bypass the outer `ScrollArea` and fill
    /// the central panel (the 3D `.CAR` workshop steps manage their own layout).
    pub(crate) fn wants_full_bleed(&self) -> bool {
        self.screen == Screen::Editor
            && matches!(
                self.editor_step,
                EditorStep::ModelLook | EditorStep::AnimsSounds
            )
    }

    /// Update the cached Hub summary for the currently active project.
    pub(crate) fn refresh_summary_for_active(&mut self) {
        if let Some(proj) = &self.project {
            self.hub_summaries
                .insert(proj.root.clone(), home::ProjectSummary::from_project(proj));
        }
    }

    /// Recompute `self.export_report` from the active project and target.
    pub(crate) fn refresh_report(&mut self) {
        self.export_report = self
            .project
            .as_ref()
            .map(|p| validate_project(p, self.export_target));
    }

    /// Animation labels from the currently loaded `.CAR`, if any.
    pub(crate) fn anim_names(&self) -> Vec<String> {
        let Some(car) = &self.car else {
            return Vec::new();
        };
        car.animations
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let name = a.name();
                if name.trim().is_empty() {
                    format!("{i}: (unnamed)")
                } else {
                    format!("{i}: {name}")
                }
            })
            .collect()
    }

    /// Render the active Creator screen (`Screen::Hub` or `Screen::Editor`).
    pub(crate) fn ui(
        &mut self,
        ui: &mut egui::Ui,
        mode: Mode,
        recent: &[PathBuf],
        base_game: Option<&Path>,
    ) -> Vec<Action> {
        let mut actions = Vec::new();

        // Phone stays streamlined; desktop exposes Full Conversion sub-tabs.
        if mode == Mode::Phone
            && matches!(
                self.stats_tab,
                StatsTab::Areas | StatsTab::Branding | StatsTab::Rules
            )
        {
            self.stats_tab = StatsTab::Dinosaurs;
        }

        match self.screen {
            Screen::Hub => {
                self.model_picker = None;
                home::ui(self, ui, mode, recent, base_game, &mut actions);
            }
            Screen::Editor => self.editor_ui(ui, mode, &mut actions),
        }

        // Guided one-shot import modal (when triggered inside an active project).
        if self.import_wizard.is_some() {
            let ctx = ui.ctx().clone();
            import_wizard::show_modal(self, &ctx, &mut actions);
        }

        // Existing mod import confirmation modal (triggered from the Hub).
        if self.mod_import_dialog.is_some() {
            let ctx = ui.ctx().clone();
            home::show_mod_import_modal(self, &ctx, base_game, &mut actions);
        }

        actions
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui, mode: Mode, actions: &mut Vec<Action>) {
        // Editor top header: < Projects | project name | badge | Save | Test in C2RS
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if ui
                .button(RichText::new("< Projects").color(theme::sand()))
                .on_hover_text("Return to the Creator Projects hub")
                .clicked()
            {
                self.leave_requested = true;
                return;
            }
            ui.separator();
            if let Some(proj) = &self.project {
                ui.label(
                    RichText::new(&proj.name)
                        .size(16.0)
                        .color(theme::sand())
                        .strong(),
                );
                let badge_col = match proj.kind {
                    ProjectKind::Addon => theme::gold(),
                    ProjectKind::FullConversion => theme::blue(),
                };
                ui.label(
                    RichText::new(home::kind_badge(proj.kind))
                        .color(badge_col)
                        .small()
                        .strong(),
                );
                if ui
                    .button("Save")
                    .on_hover_text("Save creator.toml, mod.toml, and HUNTDAT/_RES.TXT")
                    .clicked()
                {
                    match proj.save() {
                        Ok(()) => {
                            let msg = format!("Saved project '{}'.", proj.name);
                            self.status = Some(msg.clone());
                            actions.push(Action::Note(msg, theme::text()));
                        }
                        Err(e) => {
                            actions.push(Action::Note(format!("Save failed: {e}"), theme::red()));
                        }
                    }
                    if self.car_dirty && self.car.is_some() {
                        actions.push(Action::SaveCar);
                    }
                }
                if mode.plays()
                    && ui
                        .button(RichText::new("Test in C2RS").color(theme::gold()))
                        .on_hover_text("Save and launch this project in c2-pc")
                        .clicked()
                {
                    actions.push(Action::TestInC2rs);
                }
            } else {
                let label = self
                    .car_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Standalone .CAR".to_string());
                ui.label(
                    RichText::new(label)
                        .size(16.0)
                        .color(theme::sand())
                        .strong(),
                );
                ui.label(
                    RichText::new("Standalone .CAR")
                        .color(theme::dim())
                        .small()
                        .strong(),
                );
                if self.car.is_some() && self.car_dirty && ui.button("Save .CAR").clicked() {
                    actions.push(Action::SaveCar);
                }
            }
        });
        ui.add_space(2.0);

        // Guided 4-step clickable top bar.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for step in EditorStep::ALL {
                let selected = self.editor_step == step;
                let col = if selected {
                    theme::gold()
                } else {
                    theme::text()
                };
                if ui
                    .selectable_label(selected, RichText::new(step.label()).size(14.0).color(col))
                    .clicked()
                {
                    self.editor_step = step;
                    if step == EditorStep::TestExport {
                        self.refresh_report();
                    }
                }
            }
        });
        ui.separator();

        // Compact dismissible summary banner after importing an existing mod.
        if let Some(report) = self.last_import_report.clone() {
            let mut dismiss = false;
            crate::app::panel(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let kind_lbl = report.kind.map(home::kind_badge).unwrap_or("Mod");
                    ui.label(
                        RichText::new(format!(
                            "Imported {kind_lbl}: {} dino(s), {} weapon(s), {} area(s), {} branding, {} sidecar(s), {} passthrough, {} skipped.",
                            report.animals,
                            report.weapons,
                            report.areas,
                            report.branding_assets,
                            report.sidecars,
                            report.passthrough_files.len(),
                            report.skipped_files.len(),
                        ))
                        .color(theme::gold())
                        .small()
                        .strong(),
                    );
                    if !report.warnings.is_empty() {
                        ui.label(
                            RichText::new(format!("({} warning(s))", report.warnings.len()))
                                .color(theme::warn())
                                .small(),
                        );
                    }
                    if row_button(ui, "Dismiss").clicked() {
                        dismiss = true;
                    }
                });
                if !report.warnings.is_empty() {
                    egui::CollapsingHeader::new(
                        RichText::new("Import Warnings")
                            .color(theme::warn())
                            .small(),
                    )
                    .default_open(false)
                    .show(ui, |ui| {
                        for w in &report.warnings {
                            ui.label(RichText::new(format!("• {w}")).color(theme::dim()).small());
                        }
                    });
                }
            });
            ui.add_space(4.0);
            if dismiss {
                self.last_import_report = None;
            }
        }

        // Full-bleed steps reserve a bottom bar before `car_view::ui` claims CentralPanel.
        let full_bleed = matches!(
            self.editor_step,
            EditorStep::ModelLook | EditorStep::AnimsSounds
        );
        if full_bleed {
            egui::Panel::bottom("creator-step-nav")
                .show_separator_line(true)
                .show(ui, |ui| {
                    self.step_nav_bar(ui);
                });
            car_view::ui(self, ui, mode, actions);
            return;
        }

        match self.editor_step {
            EditorStep::ModelLook | EditorStep::AnimsSounds => {}
            EditorStep::StatsBehavior => self.stats_behavior_ui(ui, mode, actions),
            EditorStep::TestExport => export_ui::ui(self, ui, mode, actions),
        }

        ui.add_space(8.0);
        ui.separator();
        self.step_nav_bar(ui);
    }

    fn step_nav_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let prev = self.editor_step.prev();
            let next = self.editor_step.next();
            if ui
                .add_enabled(prev.is_some(), egui::Button::new("< Back"))
                .clicked()
            {
                if let Some(p) = prev {
                    self.editor_step = p;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(
                        next.is_some(),
                        egui::Button::new(RichText::new("Next >").color(if next.is_some() {
                            theme::gold()
                        } else {
                            theme::dim()
                        })),
                    )
                    .clicked()
                {
                    if let Some(n) = next {
                        self.editor_step = n;
                        if n == EditorStep::TestExport {
                            self.refresh_report();
                        }
                    }
                }
            });
        });
    }

    fn stats_behavior_ui(&mut self, ui: &mut egui::Ui, mode: Mode, actions: &mut Vec<Action>) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let desktop_tabs: &[(StatsTab, &str)] = &[
                (StatsTab::Dinosaurs, "Dinosaurs"),
                (StatsTab::Weapons, "Weapons"),
                (StatsTab::Areas, "Areas & Tables"),
                (StatsTab::Branding, "Branding & Menu"),
                (StatsTab::Rules, "C2RS Rules"),
            ];
            let phone_tabs: &[(StatsTab, &str)] = &[
                (StatsTab::Dinosaurs, "Dinosaurs"),
                (StatsTab::Weapons, "Weapons"),
            ];
            let tabs = if mode == Mode::Phone {
                phone_tabs
            } else {
                desktop_tabs
            };
            for &(tab, label) in tabs {
                let sel = self.stats_tab == tab;
                let col = if sel { theme::gold() } else { theme::text() };
                if ui
                    .selectable_label(sel, RichText::new(label).color(col))
                    .clicked()
                {
                    self.stats_tab = tab;
                }
            }
        });
        ui.separator();

        match self.stats_tab {
            StatsTab::Dinosaurs => animal_ui::ui(self, ui, mode, actions),
            StatsTab::Weapons => weapon_ui::ui(self, ui, mode, actions),
            StatsTab::Areas => areas_ui::ui(self, ui, actions),
            StatsTab::Branding => branding_ui::ui(self, ui, actions),
            StatsTab::Rules => rules_ui::ui(self, ui, actions),
        }
    }

    /// Save the active `.CAR` back to `car_path` (if set).
    pub(crate) fn save_car(&mut self) -> Result<PathBuf, String> {
        let Some(car) = &self.car else {
            return Err("No .CAR model is loaded.".into());
        };
        let path = self
            .car_path
            .clone()
            .or_else(|| self.project.as_ref().and_then(|p| p.active_car_path()))
            .ok_or_else(|| "No destination path for the active .CAR.".to_string())?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        let bytes = car::write(car);
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        self.car_path = Some(path.clone());
        self.car_dirty = false;
        if let Some(proj) = &mut self.project {
            proj.active_car = Some(path.clone());
        }
        self.status = Some(format!("Saved {}", path.display()));
        self.refresh_report();
        Ok(path)
    }

    /// Open a project folder and immediately enter `Screen::Editor`.
    pub(crate) fn on_open_project(&mut self, path: PathBuf, actions: &mut Vec<Action>) {
        match CreatorProject::open(&path) {
            Ok(proj) => {
                let car_to_load = proj.active_car_path();
                self.hub_summaries
                    .insert(path.clone(), home::ProjectSummary::from_project(&proj));
                self.selected_animal = 0;
                self.selected_weapon = 0;
                self.project = Some(proj);
                self.screen = Screen::Editor;
                self.editor_step = EditorStep::ModelLook;
                self.refresh_report();
                if let Some(cp) = car_to_load {
                    if cp.is_file() {
                        self.load_car_file(&cp, actions);
                    }
                }
                actions.push(Action::RecentAdd(path.clone()));
                let msg = format!("Opened {}", path.display());
                self.status = Some(msg.clone());
                actions.push(Action::Note(msg, theme::text()));
            }
            Err(e) => {
                actions.push(Action::Note(
                    format!("Could not open {}: {e}", path.display()),
                    theme::red(),
                ));
            }
        }
    }

    /// Open a `.CAR` file directly into the 3D workshop (standalone inspect).
    pub(crate) fn on_open_car(&mut self, path: PathBuf, actions: &mut Vec<Action>) {
        if self.screen == Screen::Hub {
            self.project = None;
        }
        self.load_car_file(&path, actions);
        self.screen = Screen::Editor;
        self.editor_step = EditorStep::ModelLook;
    }

    fn load_car_file(&mut self, path: &Path, actions: &mut Vec<Action>) {
        if self.load_car_model(path, actions) {
            self.refresh_report();
            let msg = format!("Loaded {}", path.display());
            self.status = Some(msg.clone());
            actions.push(Action::Note(msg, theme::text()));
        }
    }

    /// Load `path` into the viewer and sync the model selection, without
    /// revalidating the project (slow on a full conversion; the export step
    /// does it on entry). Reports failures only.
    fn load_car_model(&mut self, path: &Path, actions: &mut Vec<Action>) -> bool {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                actions.push(Action::Note(
                    format!("Read failed ({}): {e}", path.display()),
                    theme::red(),
                ));
                return false;
            }
        };
        match car::parse(&bytes) {
            Ok(parsed) => {
                self.workshop.reset_for_car(&parsed);
                self.car = Some(parsed);
                self.car_path = Some(path.to_path_buf());
                self.car_dirty = false;
                if let Some(proj) = &mut self.project {
                    proj.active_car = Some(path.to_path_buf());
                }
                self.sync_selection_to_car();
                true
            }
            Err(e) => {
                actions.push(Action::Note(
                    format!("Invalid .CAR ({}): {e}", path.display()),
                    theme::red(),
                ));
                false
            }
        }
    }

    /// Create a new project inside `dir` using `new_kind`, `new_name`, and `new_id`.
    pub(crate) fn on_new_project_dir(&mut self, dir: PathBuf, actions: &mut Vec<Action>) {
        let id = slugify(&self.new_id);
        let id = if id.is_empty() {
            "my-c2-mod".to_string()
        } else {
            id
        };
        let name = if self.new_name.trim().is_empty() {
            id.clone()
        } else {
            self.new_name.trim().to_string()
        };
        let proj_dir = if dir
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&id))
        {
            dir
        } else {
            dir.join(&id)
        };
        let proj = match self.new_kind {
            ProjectKind::Addon => CreatorProject::new_addon(proj_dir.clone(), &id, &name),
            ProjectKind::FullConversion => {
                CreatorProject::new_full_conversion(proj_dir.clone(), &id, &name)
            }
        };
        if let Err(e) = proj.save() {
            actions.push(Action::Note(
                format!("Failed to create project: {e}"),
                theme::red(),
            ));
            return;
        }
        self.hub_summaries
            .insert(proj_dir.clone(), home::ProjectSummary::from_project(&proj));
        self.project = Some(proj);
        self.screen = Screen::Editor;
        self.editor_step = EditorStep::ModelLook;
        self.selected_animal = 0;
        self.selected_weapon = 0;
        self.refresh_report();
        actions.push(Action::RecentAdd(proj_dir.clone()));
        let msg = format!("Created project at {}", proj_dir.display());
        self.status = Some(msg.clone());
        actions.push(Action::Note(msg, theme::text()));
    }

    /// Import a PNG or TGA texture into the active `.CAR`.
    pub(crate) fn on_import_texture(&mut self, path: PathBuf, actions: &mut Vec<Action>) {
        let Some(car) = &mut self.car else {
            actions.push(Action::Note(
                "Load a .CAR model first.".into(),
                theme::warn(),
            ));
            return;
        };
        let ext = ext_lower(&path);
        let decoded = if ext == "tga" {
            read_tga_rgba8(&path)
        } else {
            read_png_rgba8(&path)
        };
        match decoded {
            Ok((w, h, rgba)) => {
                car_edit::replace_texture_rgba8(car, &rgba, w, h);
                self.workshop.mark_dirty_tex(car);
                self.car_dirty = true;
                self.status = Some(format!("Imported texture {} ({w}x{h})", path.display()));
                actions.push(Action::Note(
                    format!("Imported texture {}", path.display()),
                    theme::text(),
                ));
            }
            Err(e) => {
                actions.push(Action::Note(
                    format!("Texture import failed: {e}"),
                    theme::red(),
                ));
            }
        }
    }

    /// Import a WAV sound into the active `.CAR` (replacing selected or appending).
    pub(crate) fn on_import_sound(&mut self, path: PathBuf, actions: &mut Vec<Action>) {
        let Some(car) = &mut self.car else {
            actions.push(Action::Note(
                "Load a .CAR model first.".into(),
                theme::warn(),
            ));
            return;
        };
        let raw = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                actions.push(Action::Note(format!("Read failed: {e}"), theme::red()));
                return;
            }
        };
        let parsed = match wav::parse(&raw) {
            Ok(w) => w,
            Err(e) => {
                actions.push(Action::Note(format!("Invalid WAV: {e}"), theme::red()));
                return;
            }
        };
        let pcm = match wav::to_vanilla_pcm(&parsed) {
            Ok(p) => p,
            Err(e) => {
                actions.push(Action::Note(
                    format!("WAV conversion failed: {e}"),
                    theme::red(),
                ));
                return;
            }
        };
        let msg = if let Some(idx) = self.workshop.replace_sound_target.take() {
            if car_edit::replace_sound_pcm(car, idx, pcm) {
                format!("Replaced sound #{idx} with {}", path.display())
            } else {
                let stem = file_stem_or(&path, "sound");
                let new_idx = car_edit::add_sound_pcm(car, &stem, vec![]);
                format!("Sound #{idx} out of range; added slot #{new_idx}")
            }
        } else {
            let stem = file_stem_or(&path, "sound");
            let idx = car_edit::add_sound_pcm(car, &stem, pcm);
            format!("Added sound #{idx} ('{stem}')")
        };
        self.car_dirty = true;
        self.status = Some(msg.clone());
        actions.push(Action::Note(msg, theme::text()));
    }

    /// Import a `.CAR`, `.3DF`, or `.GLB` model. When a project is active,
    /// launches the guided one-shot import wizard modal.
    pub(crate) fn on_import_model(&mut self, path: PathBuf, actions: &mut Vec<Action>) {
        let ext = ext_lower(&path);
        let parsed = match ext.as_str() {
            "car" => {
                let bytes = match std::fs::read(&path) {
                    Ok(b) => b,
                    Err(e) => {
                        actions.push(Action::Note(format!("Read failed: {e}"), theme::red()));
                        return;
                    }
                };
                match car::parse(&bytes) {
                    Ok(c) => c,
                    Err(e) => {
                        actions.push(Action::Note(format!("Invalid .CAR: {e}"), theme::red()));
                        return;
                    }
                }
            }
            "3df" => {
                let bytes = match std::fs::read(&path) {
                    Ok(b) => b,
                    Err(e) => {
                        actions.push(Action::Note(format!("Read failed: {e}"), theme::red()));
                        return;
                    }
                };
                match three_df::parse(&bytes) {
                    Ok(model) => {
                        let name = file_stem_or(&path, "model");
                        car_edit::car_from_three_df(&name, &model)
                    }
                    Err(e) => {
                        actions.push(Action::Note(format!("Invalid .3DF: {e}"), theme::red()));
                        return;
                    }
                }
            }
            "glb" => {
                let bytes = match std::fs::read(&path) {
                    Ok(b) => b,
                    Err(e) => {
                        actions.push(Action::Note(format!("Read failed: {e}"), theme::red()));
                        return;
                    }
                };
                match gltf::car_from_glb(&bytes, &gltf::Options { scale: 1.0 }) {
                    Ok(c) => c,
                    Err(e) => {
                        actions.push(Action::Note(format!("Invalid .GLB: {e}"), theme::red()));
                        return;
                    }
                }
            }
            _ => {
                actions.push(Action::Note(
                    format!("Unsupported model type: {}", path.display()),
                    theme::warn(),
                ));
                return;
            }
        };

        if self.project.is_some() {
            self.import_wizard = Some(import_wizard::ImportWizard::new(path, parsed));
        } else {
            self.workshop.reset_for_car(&parsed);
            self.car = Some(parsed);
            self.car_path = Some(if ext == "car" {
                path.clone()
            } else {
                path.with_extension("car")
            });
            self.car_dirty = ext != "car";
            self.screen = Screen::Editor;
            self.editor_step = EditorStep::ModelLook;
            actions.push(Action::Note(
                format!("Loaded {}", path.display()),
                theme::text(),
            ));
        }
    }

    /// Export the active project to `picked_path` (a directory for folder targets,
    /// or derived filename inside the picked directory for file targets).
    pub(crate) fn on_export_path(&mut self, picked_path: PathBuf, actions: &mut Vec<Action>) {
        let Some(proj) = &self.project else {
            actions.push(Action::Note("No project open.".into(), theme::warn()));
            return;
        };
        let target = self.export_target;
        let out = match target {
            ExportTarget::StandaloneCar => {
                if picked_path.is_dir() {
                    let stem = slugify(&proj.id);
                    picked_path.join(format!("{stem}.car"))
                } else {
                    picked_path
                }
            }
            ExportTarget::C2rsAddonZip => {
                if picked_path.is_dir() {
                    let stem = slugify(&proj.id);
                    picked_path.join(format!("{stem}.zip"))
                } else {
                    picked_path
                }
            }
            _ => picked_path,
        };
        actions.push(Action::Export { target, out });
    }

    /// Unpack the active `.CAR` into `dir`.
    pub(crate) fn on_unpack_dir(&mut self, dir: PathBuf, actions: &mut Vec<Action>) {
        let Some(car) = &self.car else {
            actions.push(Action::Note(
                "Load a .CAR model first.".into(),
                theme::warn(),
            ));
            return;
        };
        match car_package::unpack_car(car, &dir) {
            Ok(()) => {
                let msg = format!("Unpacked .CAR to {}", dir.display());
                self.status = Some(msg.clone());
                actions.push(Action::Note(msg, theme::text()));
            }
            Err(e) => {
                actions.push(Action::Note(format!("Unpack failed: {e}"), theme::red()));
            }
        }
    }

    /// Repack an unpacked `.CAR` folder back into the workshop.
    pub(crate) fn on_repack_dir(&mut self, dir: PathBuf, actions: &mut Vec<Action>) {
        match car_package::pack_car(&dir, self.car.as_ref()) {
            Ok(packed) => {
                self.workshop.reset_for_car(&packed);
                self.car = Some(packed);
                self.car_dirty = true;
                let msg = format!("Repacked .CAR from {}", dir.display());
                self.status = Some(msg.clone());
                actions.push(Action::Note(msg, theme::text()));
            }
            Err(e) => {
                actions.push(Action::Note(format!("Repack failed: {e}"), theme::red()));
            }
        }
    }

    /// Import an animated `.GLB`, baking its clips into `.CAR` vertex animations.
    pub(crate) fn on_import_glb_animated(&mut self, path: PathBuf, actions: &mut Vec<Action>) {
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                actions.push(Action::Note(format!("Read failed: {e}"), theme::red()));
                return;
            }
        };
        let opts = gltf::BakeOptions {
            scale: self.glb_bake_scale,
            fps: self.glb_bake_fps,
            ..Default::default()
        };
        match gltf::car_from_glb_animated(&bytes, &opts) {
            Ok(c) => {
                let anim_count = c.animations.len();
                if self.project.is_some() {
                    self.import_wizard = Some(import_wizard::ImportWizard::new(path.clone(), c));
                    let msg = format!(
                        "Baked animated .GLB {} ({anim_count} anims @ {} fps, {}x) — choose Weapon or Dinosaur",
                        path.display(),
                        self.glb_bake_fps,
                        self.glb_bake_scale
                    );
                    self.status = Some(msg.clone());
                    actions.push(Action::Note(msg, theme::text()));
                } else {
                    self.workshop.reset_for_car(&c);
                    self.car = Some(c);
                    self.car_path = Some(path.with_extension("car"));
                    self.car_dirty = true;
                    self.screen = Screen::Editor;
                    self.editor_step = EditorStep::ModelLook;
                    let msg = format!(
                        "Imported animated .GLB {} ({anim_count} anims @ {} fps, {}x)",
                        path.display(),
                        self.glb_bake_fps,
                        self.glb_bake_scale
                    );
                    self.status = Some(msg.clone());
                    actions.push(Action::Note(msg, theme::text()));
                }
            }
            Err(e) => {
                actions.push(Action::Note(
                    format!("Animated .GLB import failed: {e}"),
                    theme::red(),
                ));
            }
        }
    }

    /// Import a PNG/TGA image as a vanilla RGB555 TGA into `HUNTDAT/MENU/PICS/<slot>.TGA`.
    pub(crate) fn on_import_menu_pic(&mut self, path: PathBuf, actions: &mut Vec<Action>) {
        let Some(proj) = &mut self.project else {
            actions.push(Action::Note(
                "Open or create a project first.".into(),
                theme::warn(),
            ));
            return;
        };
        let raw_slot = self
            .pending_menu_pic_slot
            .take()
            .or_else(|| {
                proj.branding
                    .menu_pics
                    .get(self.selected_menu_pic)
                    .map(|s| s.slot_name.clone())
            })
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| file_stem_or(&path, "MENU_PIC"));
        let slot = sanitize_slot(&raw_slot, "MENU_PIC");
        let rel = format!("HUNTDAT/MENU/PICS/{slot}.TGA");
        let dst = proj.root.join(&rel);
        match branding::import_image_as_tga(&path, &dst) {
            Ok((w, h)) => {
                if let Some(existing) = proj
                    .branding
                    .menu_pics
                    .iter_mut()
                    .find(|s| s.slot_name.eq_ignore_ascii_case(&slot))
                {
                    existing.slot_name = slot.clone();
                    existing.rel_path = rel.clone();
                } else {
                    proj.branding.menu_pics.push(MenuPicSlot {
                        slot_name: slot.clone(),
                        rel_path: rel.clone(),
                    });
                    self.selected_menu_pic = proj.branding.menu_pics.len().saturating_sub(1);
                }
                let msg = format!("Imported menu picture {slot} ({w}x{h}) -> {rel}");
                self.status = Some(msg.clone());
                actions.push(Action::Note(msg, theme::text()));
            }
            Err(e) => {
                actions.push(Action::Note(
                    format!("Menu picture import failed: {e}"),
                    theme::red(),
                ));
            }
        }
    }

    /// Import a WAV file as vanilla 22050 Hz mono PCM into `HUNTDAT/SOUNDFX/<slot>.WAV`.
    pub(crate) fn on_import_menu_sound(&mut self, path: PathBuf, actions: &mut Vec<Action>) {
        let Some(proj) = &mut self.project else {
            actions.push(Action::Note(
                "Open or create a project first.".into(),
                theme::warn(),
            ));
            return;
        };
        let raw_slot = self
            .pending_menu_sound_slot
            .take()
            .or_else(|| {
                proj.branding
                    .menu_sounds
                    .get(self.selected_menu_sound)
                    .map(|s| s.slot_name.clone())
            })
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| file_stem_or(&path, "MENU_SND"));
        let slot = sanitize_slot(&raw_slot, "MENU_SND");
        let rel = format!("HUNTDAT/SOUNDFX/{slot}.WAV");
        let dst = proj.root.join(&rel);
        match branding::import_audio_as_vanilla_wav(&path, &dst) {
            Ok(bytes_len) => {
                if let Some(existing) = proj
                    .branding
                    .menu_sounds
                    .iter_mut()
                    .find(|s| s.slot_name.eq_ignore_ascii_case(&slot))
                {
                    existing.slot_name = slot.clone();
                    existing.rel_path = rel.clone();
                } else {
                    proj.branding.menu_sounds.push(MenuSoundSlot {
                        slot_name: slot.clone(),
                        rel_path: rel.clone(),
                    });
                    self.selected_menu_sound = proj.branding.menu_sounds.len().saturating_sub(1);
                }
                let msg = format!("Imported menu sound {slot} ({bytes_len} B PCM) -> {rel}");
                self.status = Some(msg.clone());
                actions.push(Action::Note(msg, theme::text()));
            }
            Err(e) => {
                actions.push(Action::Note(
                    format!("Menu sound import failed: {e}"),
                    theme::red(),
                ));
            }
        }
    }

    /// Copy a `.MAP` or `.RSC` file into `HUNTDAT/AREAS/<file>` and update the
    /// selected area's `mapfile` or `rscfile`.
    pub(crate) fn on_import_area_map(&mut self, path: PathBuf, actions: &mut Vec<Action>) {
        let Some(proj) = &mut self.project else {
            actions.push(Action::Note(
                "Open or create a project first.".into(),
                theme::warn(),
            ));
            return;
        };
        let Some(file_name) = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
        else {
            actions.push(Action::Note("Invalid area file path.".into(), theme::red()));
            return;
        };
        let ext = ext_lower(&path);
        if ext != "map" && ext != "rsc" {
            actions.push(Action::Note(
                format!("Expected .MAP or .RSC file, got {}", path.display()),
                theme::warn(),
            ));
            return;
        }
        let areas_dir = proj.root.join("HUNTDAT").join("AREAS");
        if let Err(e) = std::fs::create_dir_all(&areas_dir) {
            actions.push(Action::Note(
                format!("Could not create {}: {e}", areas_dir.display()),
                theme::red(),
            ));
            return;
        }
        let dst = areas_dir.join(&file_name);
        if let Err(e) = std::fs::copy(&path, &dst) {
            actions.push(Action::Note(
                format!("Copy failed ({}): {e}", dst.display()),
                theme::red(),
            ));
            return;
        }
        let rel = format!("AREAS/{file_name}");
        if proj.areas.is_empty() {
            proj.areas.push(c2_mods::creator::tables::AreaEntry {
                name: file_stem_or(&path, "Area 1"),
                ..Default::default()
            });
            self.selected_area = 0;
        }
        let idx = self.selected_area.min(proj.areas.len() - 1);
        if ext == "map" {
            proj.areas[idx].mapfile = rel.clone();
        } else {
            proj.areas[idx].rscfile = rel.clone();
        }
        let msg = format!("Imported {rel} for area '{}'", proj.areas[idx].name);
        self.status = Some(msg.clone());
        actions.push(Action::Note(msg, theme::text()));
    }

    /// Route files dropped on the window while the Creator tab is active.
    pub(crate) fn on_drop(&mut self, files: &[PathBuf], actions: &mut Vec<Action>) {
        let Some(first) = files.first() else {
            return;
        };
        if first.is_dir() {
            self.on_open_project(first.clone(), actions);
            return;
        }
        match ext_lower(first).as_str() {
            "car" | "3df" | "glb" => self.on_import_model(first.clone(), actions),
            "png" | "tga" => self.on_import_texture(first.clone(), actions),
            "wav" => self.on_import_sound(first.clone(), actions),
            _ => actions.push(Action::Note(
                format!("Unsupported drop in Creator: {}", first.display()),
                theme::warn(),
            )),
        }
    }
}

pub(crate) fn ext_lower(p: &Path) -> String {
    p.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

pub(crate) fn file_stem_or(p: &Path, fallback: &str) -> String {
    p.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

pub(crate) fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if (c == '-' || c == '_' || c == ' ') && !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

pub(crate) fn sanitize_slot(s: &str, fallback: &str) -> String {
    let mut out = String::new();
    for c in s.trim().chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c.to_ascii_uppercase());
        } else if c == ' ' && !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    if out.is_empty() {
        fallback.to_string()
    } else {
        out
    }
}

pub(crate) fn write_png_rgba8(
    path: &Path,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let w = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgba).map_err(|e| e.to_string())
}

fn read_png_rgba8(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| "PNG buffer size overflow".to_string())?;
    let mut buf = vec![0u8; buf_size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => raw
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => raw
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => raw.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("Unsupported indexed PNG".into()),
    };
    Ok((info.width, info.height, rgba))
}

fn read_tga_rgba8(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let pic = tga::parse(&bytes).map_err(|e| e.to_string())?;
    let w = pic.width as u32;
    let h = pic.height as u32;
    let mut rgba = Vec::with_capacity(pic.pixels.len() * 4);
    for &px in &pic.pixels {
        let expand = |shift: u16| -> u8 {
            let v = (px >> shift) & 31;
            ((v << 3) | (v >> 2)) as u8
        };
        let a = if px == 0 { 0 } else { 255 };
        rgba.extend_from_slice(&[expand(10), expand(5), expand(0), a]);
    }
    Ok((w, h, rgba))
}

impl State {
    /// Inspect an existing mod folder or `.zip` and open the confirmation modal.
    pub(crate) fn on_import_mod_source(
        &mut self,
        source: PathBuf,
        _base_game: Option<&Path>,
        actions: &mut Vec<Action>,
    ) {
        let preview = match inspect_mod_source(&source) {
            Ok(p) => p,
            Err(e) => {
                let msg = format!("{}{e}", home::INSPECT_FAILED);
                self.status = Some(msg.clone());
                actions.push(Action::Note(msg, theme::red()));
                return;
            }
        };
        let dest_dir = crate::config::data_dir()
            .join("creator-projects")
            .join(&preview.suggested_id);
        let dest_text = dest_dir.display().to_string();
        let mut details = Vec::new();
        if preview.has_mod_toml {
            details.push("mod.toml".to_string());
        }
        if preview.has_res_txt {
            details.push("_RES.TXT".to_string());
        }
        if preview.has_menu_txt {
            details.push("_MENU.TXT".to_string());
        }
        if preview.c2map_count > 0 {
            details.push(format!("{} .c2map", preview.c2map_count));
        }
        if preview.car_count > 0 {
            details.push(format!("{} .CAR", preview.car_count));
        }
        let detected_note = if details.is_empty() {
            format!("Detected as {}", home::kind_badge(preview.detected_kind))
        } else {
            format!(
                "Detected as {} ({})",
                home::kind_badge(preview.detected_kind),
                details.join(", ")
            )
        };
        self.mod_import_dialog = Some(ModImportDialog {
            source,
            name: preview.suggested_name,
            id: preview.suggested_id,
            kind: preview.detected_kind,
            dest_dir,
            dest_text,
            diff_base_game: false,
            detected_note,
        });
    }

    /// Update the destination folder in the open mod-import confirmation modal.
    pub(crate) fn on_import_mod_dest(&mut self, dest: PathBuf) {
        if let Some(d) = &mut self.mod_import_dialog {
            d.dest_text = dest.display().to_string();
            d.dest_dir = dest;
        }
    }

    /// Finish a background existing-mod import, register it, and open `Screen::Editor`.
    pub(crate) fn on_mod_import_finished(
        &mut self,
        proj: CreatorProject,
        report: ImportReport,
        actions: &mut Vec<Action>,
    ) {
        let root = proj.root.clone();
        let name = proj.name.clone();
        let warn_count = report.warnings.len();
        self.hub_summaries
            .insert(root.clone(), home::ProjectSummary::from_project(&proj));
        let active_car_path = proj.active_car_path();
        self.project = Some(proj);
        self.car = None;
        self.car_path = None;
        self.car_dirty = false;
        self.selected_animal = 0;
        self.selected_weapon = 0;
        self.workshop = car_view::Workshop::default();
        if let Some(cp) = active_car_path {
            if cp.is_file() {
                if let Ok(bytes) = std::fs::read(&cp) {
                    if let Ok(parsed) = car::parse(&bytes) {
                        self.car = Some(parsed);
                        self.car_path = Some(cp);
                    }
                }
            }
        }
        self.sync_selection_to_car();
        self.last_import_report = Some(report);
        self.screen = Screen::Editor;
        self.editor_step = EditorStep::ModelLook;
        self.refresh_report();
        actions.push(Action::RecentAdd(root));
        let msg = if warn_count > 0 {
            format!("Imported '{name}' with {warn_count} warning(s).")
        } else {
            format!("Imported '{name}'.")
        };
        let col = if warn_count > 0 {
            theme::warn()
        } else {
            theme::gold()
        };
        self.status = Some(msg.clone());
        actions.push(Action::Note(msg, col));
    }
}
