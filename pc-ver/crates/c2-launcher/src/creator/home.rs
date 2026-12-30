//! Creator Suite Project Hub (`Screen::Hub`): Instance-style responsive card
//! grid for recent Add-on and Full Conversion projects, plus a "+ New Project"
//! card and quick standalone `.CAR` inspection.

use std::path::{Path, PathBuf};

use c2_mods::creator::{CreatorProject, ProjectKind};
use eframe::egui::{self, RichText};

use super::import_wizard::put_away_keyboard;
use super::{Action, ModImportDialog, Screen, State};
use crate::pick::{Intent, Spec, Want};
use crate::{theme, Mode};

const MIN_CARD_W: f32 = 270.0;
const CARD_H: f32 = 148.0;
const NEW_CARD_H: f32 = 188.0;
const GAP: f32 = 8.0;

/// Cached lightweight summary of a recent Creator project for Hub cards.
#[derive(Debug, Clone)]
pub(crate) struct ProjectSummary {
    pub name: String,
    pub kind: ProjectKind,
    pub dino_count: usize,
    pub weapon_count: usize,
}

impl ProjectSummary {
    pub(crate) fn from_project(proj: &CreatorProject) -> Self {
        Self {
            name: proj.name.clone(),
            kind: proj.kind,
            dino_count: proj.animals.len(),
            weapon_count: proj.weapons.len(),
        }
    }

    pub(crate) fn load_or_fallback(path: &Path) -> Self {
        if let Ok(proj) = CreatorProject::open(path) {
            return Self::from_project(&proj);
        }
        let fallback_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| path.display().to_string());
        Self {
            name: fallback_name,
            kind: ProjectKind::Addon,
            dino_count: 0,
            weapon_count: 0,
        }
    }
}

pub(crate) fn kind_badge(kind: ProjectKind) -> &'static str {
    match kind {
        ProjectKind::Addon => "Add-on",
        ProjectKind::FullConversion => "Full Conversion",
    }
}

pub(super) fn ui(
    state: &mut State,
    ui: &mut egui::Ui,
    mode: Mode,
    recent: &[PathBuf],
    base_game: Option<&Path>,
    actions: &mut Vec<Action>,
) {
    // A phone's on-screen keyboard can cover a centred window, so the mod
    // import form takes over the hub page, which scrolls to the typed field.
    if crate::touch::phone() {
        if let Some(dialog) = state.mod_import_dialog.take() {
            mod_import_page(state, ui, dialog, base_game, actions);
            return;
        }
    }

    ui.label(
        RichText::new("Creator Projects")
            .size(22.0)
            .color(theme::sand())
            .strong(),
    );
    crate::app::help(
        ui,
        "Pick a project to open in the guided Creator Editor, or start a new Add-on or Full Conversion.",
    );
    ui.add_space(6.0);

    if let Some(status) = &state.status {
        ui.label(RichText::new(status).color(theme::dim()).small());
        ui.add_space(4.0);
    }

    // Ensure cached summaries exist for every recent project path.
    for p in recent {
        if !state.hub_summaries.contains_key(p) {
            state
                .hub_summaries
                .insert(p.clone(), ProjectSummary::load_or_fallback(p));
        }
    }

    // Responsive card grid: recent projects + "+ New Project" + "Import Existing Mod".
    // Phone buttons and fields are finger-sized and do not fit the fixed card
    // height, so there every card is stacked, as tall as its contents.
    let phone = mode == Mode::Phone;
    let total_cards = if phone { 0 } else { recent.len() + 2 };
    let avail = ui.available_width().max(MIN_CARD_W);
    let cols = (((avail + GAP) / (MIN_CARD_W + GAP)).floor() as usize).max(1);
    let card_w = ((avail - GAP * (cols - 1) as f32) / cols as f32).floor();
    let row_h = if recent.is_empty() {
        NEW_CARD_H
    } else {
        CARD_H.max(NEW_CARD_H)
    };

    let mut to_open: Option<PathBuf> = None;

    for row in 0..total_cards.div_ceil(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for i in row * cols..((row + 1) * cols).min(total_cards) {
                let (rect, _resp) =
                    ui.allocate_exact_size(egui::vec2(card_w, row_h), egui::Sense::hover());
                let is_special = i >= recent.len();
                let stroke_col = if is_special {
                    theme::panel_hi()
                } else {
                    theme::card_line()
                };
                ui.painter().rect_filled(rect, 6.0, theme::panel());
                ui.painter().rect_stroke(
                    rect,
                    6.0,
                    egui::Stroke::new(1.0, stroke_col),
                    egui::StrokeKind::Inside,
                );
                let mut inner = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink(10.0))
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                inner.set_clip_rect(rect.shrink(2.0).intersect(ui.clip_rect()));

                if let Some(path) = recent.get(i) {
                    let summary = state
                        .hub_summaries
                        .get(path)
                        .cloned()
                        .unwrap_or_else(|| ProjectSummary::load_or_fallback(path));
                    if project_card(&mut inner, path, &summary, false) {
                        to_open = Some(path.clone());
                    }
                } else if i == recent.len() {
                    new_project_card(&mut inner, state, actions);
                } else {
                    import_mod_card(&mut inner, mode, actions);
                }
            }
        });
        ui.add_space(GAP);
    }

    if phone {
        for path in recent {
            let summary = state
                .hub_summaries
                .get(path)
                .cloned()
                .unwrap_or_else(|| ProjectSummary::load_or_fallback(path));
            stacked_card(ui, |ui| {
                if project_card(ui, path, &summary, true) {
                    to_open = Some(path.clone());
                }
            });
        }
        stacked_card(ui, |ui| new_project_card(ui, state, actions));
        stacked_card(ui, |ui| import_mod_card(ui, mode, actions));
    }

    if let Some(path) = to_open {
        state.on_open_project(path, actions);
    }

    ui.add_space(6.0);

    // Compact base-game preset status bar.
    crate::app::panel(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Base Game Presets")
                    .color(theme::section())
                    .strong(),
            );
            if ui.button("Load / Refresh Presets").clicked() {
                actions.push(Action::LoadPresets);
            }
            if let Some(bg) = base_game {
                ui.label(
                    RichText::new(bg.display().to_string())
                        .color(theme::dim())
                        .small(),
                );
            } else {
                ui.label(
                    RichText::new("No base game configured.")
                        .color(theme::warn())
                        .small(),
                );
            }
            if let Some(presets) = &state.presets {
                ui.label(
                    RichText::new(format!(
                        "{} dinos · {} weapons ready",
                        presets.animals.len(),
                        presets.weapons.len()
                    ))
                    .color(theme::sand())
                    .small(),
                );
            }
        });
        if let Some(err) = &state.presets_error {
            ui.label(RichText::new(err).color(theme::red()).small());
        }
    });
}

/// A full-width card as tall as its contents, for the phone layout.
fn stacked_card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme::panel())
        .stroke(egui::Stroke::new(1.0, theme::panel_hi()))
        .corner_radius(6.0)
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui);
        });
    ui.add_space(GAP);
}

/// A recent project's card; true when "Open" is pressed. A fixed-height card
/// pins the button to the bottom; a `stacked` (phone) card is as tall as its
/// contents, so the button follows the path instead of covering it.
fn project_card(ui: &mut egui::Ui, path: &Path, summary: &ProjectSummary, stacked: bool) -> bool {
    ui.add(
        egui::Label::new(
            RichText::new(&summary.name)
                .size(17.0)
                .color(theme::sand())
                .strong(),
        )
        .truncate(),
    )
    .on_hover_text(path.display().to_string());

    ui.add_space(2.0);
    let badge_col = match summary.kind {
        ProjectKind::Addon => theme::gold(),
        ProjectKind::FullConversion => theme::blue(),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(kind_badge(summary.kind))
                .color(badge_col)
                .small()
                .strong(),
        );
        ui.label(RichText::new("·").color(theme::dim()).small());
        ui.label(
            RichText::new(format!(
                "{} dino{} · {} weapon{}",
                summary.dino_count,
                if summary.dino_count == 1 { "" } else { "s" },
                summary.weapon_count,
                if summary.weapon_count == 1 { "" } else { "s" },
            ))
            .color(theme::text())
            .small(),
        );
    });

    ui.add_space(4.0);
    ui.add(
        egui::Label::new(
            RichText::new(path.display().to_string())
                .color(theme::path())
                .small(),
        )
        .truncate(),
    );

    let open = |ui: &mut egui::Ui| {
        ui.add(
            egui::Button::new(
                RichText::new("Open")
                    .size(15.0)
                    .color(theme::gold())
                    .strong(),
            )
            .fill(theme::green())
            .min_size(egui::vec2(ui.available_width(), 30.0)),
        )
        .clicked()
    };
    if stacked {
        open(ui)
    } else {
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), open)
            .inner
    }
}

/// How the message for a mod folder that cannot be read starts.
pub(crate) const INSPECT_FAILED: &str = "Cannot inspect mod source: ";
/// How the message for a mod import that failed starts.
pub(crate) const IMPORT_FAILED: &str = "Mod import failed: ";

/// Drops an earlier import's error from the hub status and the status bar as
/// another import begins. Other messages are kept.
pub(crate) fn drop_import_error(
    status: &mut Option<String>,
    note: &mut Option<(String, egui::Color32)>,
) {
    let old = |m: &str| m.starts_with(INSPECT_FAILED) || m.starts_with(IMPORT_FAILED);
    if status.as_deref().is_some_and(old) {
        *status = None;
    }
    if note.as_ref().is_some_and(|(m, _)| old(m)) {
        *note = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_import_drops_only_import_errors() {
        let red = egui::Color32::RED;
        for old in [INSPECT_FAILED, IMPORT_FAILED] {
            let mut status = Some(format!("{old}no HUNTDAT folder found"));
            let mut note = status.clone().map(|m| (m, red));
            drop_import_error(&mut status, &mut note);
            assert_eq!((status, note), (None, None));
        }
        let mut status = Some("Saved project 'a'.".to_string());
        let mut note = status.clone().map(|m| (m, red));
        drop_import_error(&mut status, &mut note);
        assert!(status.is_some() && note.is_some());
    }
}

fn new_project_card(ui: &mut egui::Ui, state: &mut State, actions: &mut Vec<Action>) {
    ui.label(
        RichText::new("+ New Project")
            .size(17.0)
            .color(theme::gold())
            .strong(),
    );
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("Name:");
        ui.add(egui::TextEdit::singleline(&mut state.new_name).desired_width(140.0));
    });
    ui.horizontal(|ui| {
        ui.label("ID:");
        ui.add(egui::TextEdit::singleline(&mut state.new_id).desired_width(140.0));
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(RichText::new("New Add-on...").color(theme::gold()))
            .on_hover_text("Pick a folder to create a loadable C2RS add-on project")
            .clicked()
        {
            state.new_kind = ProjectKind::Addon;
            actions.push(Action::Pick(
                Intent::CreatorNewProjectDir,
                Spec::new(Want::Folder),
            ));
        }
        if ui
            .button("New Full Conversion...")
            .on_hover_text("Create a standalone HUNTDAT workspace")
            .clicked()
        {
            state.new_kind = ProjectKind::FullConversion;
            actions.push(Action::Pick(
                Intent::CreatorNewProjectDir,
                Spec::new(Want::Folder),
            ));
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Open Existing Folder...")
            .on_hover_text("Open a creator.toml, mod.toml, or HUNTDAT folder")
            .clicked()
        {
            actions.push(Action::Pick(
                Intent::CreatorOpenProject,
                Spec::new(Want::Folder),
            ));
        }
        if ui
            .button("Open .CAR File...")
            .on_hover_text("Quick inspect a standalone .CAR model in 3D")
            .clicked()
        {
            actions.push(Action::Pick(
                Intent::CreatorOpenCar,
                Spec::new(Want::File).filter("Carnivores model", &["car", "CAR"]),
            ));
        }
    });
}

fn import_mod_card(ui: &mut egui::Ui, mode: Mode, actions: &mut Vec<Action>) {
    ui.label(
        RichText::new("Import Existing Mod...")
            .size(17.0)
            .color(theme::gold())
            .strong(),
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new(
            "Load an existing Add-on or Full Conversion into a new Creator workspace. The source is never modified.",
        )
        .color(theme::dim())
        .small(),
    );
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(RichText::new("Import Folder...").color(theme::gold()))
            .on_hover_text("Pick a mod folder containing HUNTDAT/")
            .clicked()
        {
            actions.push(Action::Pick(
                Intent::CreatorImportModFolder,
                Spec::new(Want::Folder),
            ));
        }
        if mode != Mode::Phone
            && ui
                .button("Import .zip...")
                .on_hover_text("Extract and import a mod .zip archive")
                .clicked()
        {
            actions.push(Action::Pick(
                Intent::CreatorImportModZip,
                Spec::new(Want::File).filter("Mod archive", &["zip", "ZIP"]),
            ));
        }
    });
    if mode == Mode::Phone {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Archive (.zip) import is desktop-only.")
                .color(theme::dim())
                .small(),
        );
    }
}

/// Build the [`Action::ImportExistingMod`] from a confirmed [`ModImportDialog`].
pub(crate) fn confirm_mod_import(dialog: ModImportDialog, base_game: Option<&Path>) -> Action {
    let dest = PathBuf::from(dialog.dest_text.trim());
    let dest = if dest.as_os_str().is_empty() {
        dialog.dest_dir
    } else {
        dest
    };
    let diff_base = if dialog.diff_base_game {
        base_game.map(Path::to_path_buf)
    } else {
        None
    };
    Action::ImportExistingMod {
        source: dialog.source,
        dest,
        opts: c2_mods::creator::import::ImportOptions {
            kind_override: Some(dialog.kind),
            name_override: Some(dialog.name),
            id_override: Some(dialog.id),
            base_game: diff_base,
        },
    }
}

/// What the player chose in the mod import form this frame.
#[derive(Default)]
struct ImportAnswer {
    confirmed: bool,
    cancelled: bool,
}

/// The mod import form in a centred window. A phone draws it in the hub page
/// instead ([`mod_import_page`]).
pub(super) fn show_mod_import_modal(
    state: &mut State,
    ctx: &egui::Context,
    base_game: Option<&Path>,
    actions: &mut Vec<Action>,
) {
    if crate::touch::phone() && state.screen == Screen::Hub {
        return;
    }
    let Some(mut dialog) = state.mod_import_dialog.take() else {
        return;
    };
    let mut answer = ImportAnswer::default();

    egui::Window::new("Import Existing Mod")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_min_width(400.0);
            mod_import_form(ui, &mut dialog, base_game, actions, &mut answer);
        });

    finish_mod_import(state, dialog, answer, base_game, actions);
}

/// The mod import form as part of the scrolling hub page, for a phone.
fn mod_import_page(
    state: &mut State,
    ui: &mut egui::Ui,
    mut dialog: ModImportDialog,
    base_game: Option<&Path>,
    actions: &mut Vec<Action>,
) {
    let mut answer = ImportAnswer::default();
    ui.label(
        RichText::new("Import Existing Mod")
            .size(22.0)
            .color(theme::sand())
            .strong(),
    );
    mod_import_form(ui, &mut dialog, base_game, actions, &mut answer);
    if answer.confirmed || answer.cancelled {
        put_away_keyboard(ui.ctx());
    }
    finish_mod_import(state, dialog, answer, base_game, actions);
}

/// Imports, drops the dialog, or keeps it open.
fn finish_mod_import(
    state: &mut State,
    dialog: ModImportDialog,
    answer: ImportAnswer,
    base_game: Option<&Path>,
    actions: &mut Vec<Action>,
) {
    if answer.confirmed {
        actions.push(confirm_mod_import(dialog, base_game));
    } else if !answer.cancelled {
        state.mod_import_dialog = Some(dialog);
    }
}

fn mod_import_form(
    ui: &mut egui::Ui,
    dialog: &mut ModImportDialog,
    base_game: Option<&Path>,
    actions: &mut Vec<Action>,
    answer: &mut ImportAnswer,
) {
    ui.label(
        RichText::new(dialog.source.display().to_string())
            .color(theme::path())
            .small(),
    );
    ui.label(
        RichText::new(&dialog.detected_note)
            .color(theme::sand())
            .small(),
    );
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        ui.label("Project name:");
        ui.add(egui::TextEdit::singleline(&mut dialog.name).desired_width(220.0));
    });
    ui.horizontal(|ui| {
        ui.label("Project ID:");
        ui.add(egui::TextEdit::singleline(&mut dialog.id).desired_width(220.0));
    });
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        ui.label("Type:");
        ui.radio_value(&mut dialog.kind, ProjectKind::Addon, "Add-on");
        ui.radio_value(
            &mut dialog.kind,
            ProjectKind::FullConversion,
            "Full Conversion",
        );
    });
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        ui.label("Destination:");
        ui.add(egui::TextEdit::singleline(&mut dialog.dest_text).desired_width(210.0));
        if ui.button("Browse...").clicked() {
            actions.push(Action::Pick(
                Intent::CreatorImportModDest,
                Spec::new(Want::Folder),
            ));
        }
    });

    if let Some(bg) = base_game {
        ui.add_space(4.0);
        ui.checkbox(
            &mut dialog.diff_base_game,
            "Only keep changes vs. base game",
        )
        .on_hover_text(format!(
            "Skip files and _RES.TXT entries identical to {}",
            bg.display()
        ));
    }

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui.button("Cancel").clicked() {
            answer.cancelled = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .button(RichText::new("Import Mod").color(theme::gold()).strong())
                .clicked()
            {
                answer.confirmed = true;
            }
        });
    });
}
