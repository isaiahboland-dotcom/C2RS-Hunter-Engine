//! Creator Suite Project Hub (`Screen::Hub`): Instance-style responsive card
//! grid for recent Add-on and Full Conversion projects, plus a "+ New Project"
//! card and quick standalone `.CAR` inspection.

use std::path::{Path, PathBuf};

use c2_mods::creator::{CreatorProject, ProjectKind};
use eframe::egui::{self, RichText};

use super::{Action, State};
use crate::pick::{Intent, Spec, Want};
use crate::theme;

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
    recent: &[PathBuf],
    base_game: Option<&Path>,
    actions: &mut Vec<Action>,
) {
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

    // Responsive card grid: recent projects + "+ New Project" card.
    let total_cards = recent.len() + 1;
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
                let is_new = i == recent.len();
                let stroke_col = if is_new {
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
                    if project_card(&mut inner, path, &summary) {
                        to_open = Some(path.clone());
                    }
                } else {
                    new_project_card(&mut inner, state, actions);
                }
            }
        });
        ui.add_space(GAP);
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

fn project_card(ui: &mut egui::Ui, path: &Path, summary: &ProjectSummary) -> bool {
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

    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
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
    })
    .inner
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
