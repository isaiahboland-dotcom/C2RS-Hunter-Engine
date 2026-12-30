//! Guided one-shot import wizard for `.CAR`, `.GLB`, and `.3DF` models.
//!
//! When importing a model into an active project, prompts "Weapon or Dinosaur?",
//! picks a dinosaur category (`Huntable`, `Ambient`, `Aquatic`, `Unlicensed`),
//! pre-fills sensible defaults, filters "Clone from Base Dino" presets, writes
//! the `.CAR` straight into `HUNTDAT/` (or `HUNTDAT/WEAPONS/`), registers the
//! entry, and loads it into the 3D workshop.

use std::path::PathBuf;

use c2_formats::car::{self, Car};
use c2_mods::creator::{AnimalEntry, WeaponEntry};
use eframe::egui::{self, RichText};

use super::{file_stem_or, Action, EditorStep, Screen, State};
use crate::theme;

/// Target asset type chosen in the guided import wizard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ImportKind {
    #[default]
    Dinosaur,
    Weapon,
}

/// Dinosaur category determining default stats, advice, and preset filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum DinoCategory {
    #[default]
    Huntable,
    Ambient,
    Aquatic,
    Unlicensed,
}

impl DinoCategory {
    pub(crate) const ALL: [Self; 4] = [
        Self::Huntable,
        Self::Ambient,
        Self::Aquatic,
        Self::Unlicensed,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Huntable => "Huntable",
            Self::Ambient => "Ambient",
            Self::Aquatic => "Aquatic",
            Self::Unlicensed => "Unlicensed",
        }
    }

    pub(crate) fn advice(self) -> &'static str {
        match self {
            Self::Huntable => {
                "Standard trophy target: selectable on the hunt screen, appears on radar, earns points and reacts to shots."
            }
            Self::Ambient => {
                "Background wildlife (AI 1–6): free to roam, hidden from radar, zero trophy score or license price."
            }
            Self::Aquatic => {
                "Water-capable species: enables swimming speed and water depth so it spawns and moves in lakes/oceans."
            }
            Self::Unlicensed => {
                "Free-roaming threat or bonus target: no license price or rank required, still tracked on radar with base score."
            }
        }
    }

    /// Pre-fill sensible default `_RES.TXT` stats for this category.
    pub(crate) fn defaults(self, name: &str, file: &str) -> AnimalEntry {
        let mut entry = AnimalEntry {
            name: name.to_string(),
            file: file.to_string(),
            ..Default::default()
        };
        match self {
            Self::Huntable => {
                entry.ai = 10;
                entry.radar = true;
                entry.price = 100;
                entry.basescore = 100.0;
                entry.health = 100;
                entry.fear_shot_hit = true;
                entry.fear_shot_hear = true;
                entry.canswim = false;
                entry.water_level = 0;
            }
            Self::Ambient => {
                entry.ai = 1;
                entry.radar = false;
                entry.price = 0;
                entry.basescore = 0.0;
                entry.health = 40;
                entry.aggress = 0;
                entry.fear_shot_hit = true;
                entry.fear_shot_hear = true;
            }
            Self::Aquatic => {
                entry.ai = 10;
                entry.canswim = true;
                entry.swmspd = 1.2;
                entry.water_level = 32;
                entry.radar = true;
                entry.price = 150;
                entry.basescore = 150.0;
            }
            Self::Unlicensed => {
                entry.ai = 10;
                entry.price = 0;
                entry.rank = 0;
                entry.call_no = -1;
                entry.radar = true;
                entry.basescore = 50.0;
            }
        }
        entry
    }

    /// True if a base-game animal preset matches this category filter.
    pub(crate) fn matches_preset(self, entry: &AnimalEntry) -> bool {
        match self {
            Self::Ambient => entry.ai < 10,
            Self::Aquatic => entry.canswim || entry.swmspd > 0.0,
            Self::Unlicensed => entry.price == 0 && entry.ai >= 10,
            Self::Huntable => entry.ai >= 10,
        }
    }
}

/// Pending state for the guided model import modal.
pub(crate) struct ImportWizard {
    pub source_path: PathBuf,
    pub car: Car,
    pub kind: ImportKind,
    pub category: DinoCategory,
    pub entry_name: String,
    pub stem: String,
    pub clone_preset_idx: Option<usize>,
}

impl ImportWizard {
    pub(crate) fn new(source_path: PathBuf, car: Car) -> Self {
        let raw_stem = file_stem_or(&source_path, "MODEL");
        let entry_name = title_from_stem(&raw_stem);
        let stem = sanitize_car_stem(&raw_stem);
        Self {
            source_path,
            car,
            kind: ImportKind::Dinosaur,
            category: DinoCategory::Huntable,
            entry_name,
            stem,
            clone_preset_idx: None,
        }
    }

    /// Destination path relative to `<project>/HUNTDAT/` and absolute on disk.
    pub(crate) fn target_paths(&self, project_root: &std::path::Path) -> (String, PathBuf) {
        let stem = sanitize_car_stem(&self.stem);
        match self.kind {
            ImportKind::Dinosaur => {
                let rel = format!("{stem}.CAR");
                let abs = project_root.join("HUNTDAT").join(&rel);
                (rel, abs)
            }
            ImportKind::Weapon => {
                let rel = format!("WEAPONS/{stem}.CAR");
                let abs = project_root
                    .join("HUNTDAT")
                    .join("WEAPONS")
                    .join(format!("{stem}.CAR"));
                (rel, abs)
            }
        }
    }
}

pub(crate) fn sanitize_car_stem(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_uppercase());
        } else if (c == '_' || c == '-' || c == ' ') && !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "MODEL".to_string()
    } else {
        trimmed
    }
}

fn title_from_stem(stem: &str) -> String {
    let words: Vec<String> = stem
        .split(['_', '-', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => {
                    let rest = chars.as_str().to_ascii_lowercase();
                    format!("{}{}", first.to_ascii_uppercase(), rest)
                }
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        "New Asset".to_string()
    } else {
        words.join(" ")
    }
}

/// What the player chose in the import form this frame.
#[derive(Default)]
struct Answer {
    confirmed: bool,
    cancelled: bool,
}

/// Closes the on-screen keyboard along with the dialog or list that opened it.
/// Dropping the focus alone leaves a keyboard up that a tap asked for.
pub(crate) fn put_away_keyboard(ctx: &egui::Context) {
    if !ctx.text_edit_focused() {
        return;
    }
    ctx.memory_mut(|m| m.stop_text_input());
    #[cfg(target_os = "android")]
    if let Some(app) = crate::phone::app() {
        app.hide_soft_input(false);
    }
    // The room it gives back is only seen by drawing again.
    ctx.request_repaint();
    ctx.request_repaint_after(std::time::Duration::from_millis(500));
}

/// Draw the guided import modal when `state.import_wizard` is `Some`. A phone
/// draws [`show_page`] instead.
pub(super) fn show_modal(state: &mut State, ctx: &egui::Context, actions: &mut Vec<Action>) {
    if crate::touch::phone() {
        return;
    }
    let Some(mut wiz) = state.import_wizard.take() else {
        return;
    };
    let mut open = true;
    let mut answer = Answer::default();

    egui::Window::new("Import Model")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            form(state, &mut wiz, ui, &mut answer);
        });

    finish(state, wiz, open, answer, ctx, actions);
}

/// The import form as a whole page, for a phone: the caller scrolls it.
pub(crate) fn show_page(state: &mut State, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let Some(mut wiz) = state.import_wizard.take() else {
        return;
    };
    let mut answer = Answer::default();
    form(state, &mut wiz, ui, &mut answer);
    let ctx = ui.ctx().clone();
    finish(state, wiz, true, answer, &ctx, actions);
}

/// Imports, keeps the wizard open, or drops it.
fn finish(
    state: &mut State,
    wiz: ImportWizard,
    open: bool,
    answer: Answer,
    ctx: &egui::Context,
    actions: &mut Vec<Action>,
) {
    if answer.confirmed {
        put_away_keyboard(ctx);
        confirm_import(state, wiz, actions);
    } else if open && !answer.cancelled {
        state.import_wizard = Some(wiz);
    } else {
        put_away_keyboard(ctx);
    }
}

fn form(state: &State, wiz: &mut ImportWizard, ui: &mut egui::Ui, answer: &mut Answer) {
    ui.label(
        RichText::new("Weapon or Dinosaur?")
            .size(18.0)
            .color(theme::sand())
            .strong(),
    );
    ui.label(
        RichText::new(format!("Source: {}", wiz.source_path.display()))
            .color(theme::dim())
            .small(),
    );
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        if ui
            .selectable_label(
                wiz.kind == ImportKind::Dinosaur,
                RichText::new("Dinosaur")
                    .size(15.0)
                    .color(if wiz.kind == ImportKind::Dinosaur {
                        theme::gold()
                    } else {
                        theme::text()
                    }),
            )
            .clicked()
        {
            wiz.kind = ImportKind::Dinosaur;
            wiz.clone_preset_idx = None;
        }
        if ui
            .selectable_label(
                wiz.kind == ImportKind::Weapon,
                RichText::new("Weapon")
                    .size(15.0)
                    .color(if wiz.kind == ImportKind::Weapon {
                        theme::gold()
                    } else {
                        theme::text()
                    }),
            )
            .clicked()
        {
            wiz.kind = ImportKind::Weapon;
            wiz.clone_preset_idx = None;
        }
    });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("Name:");
        // Fixed ids: the page's automatic ones change when the keyboard
        // takes its room, which would drop the focus of the first tap.
        ui.add(
            egui::TextEdit::singleline(&mut wiz.entry_name).id(egui::Id::unique("import-wiz-name")),
        );
    });
    ui.horizontal(|ui| {
        ui.label("File stem:");
        ui.add(egui::TextEdit::singleline(&mut wiz.stem).id(egui::Id::unique("import-wiz-stem")));
    });

    if wiz.kind == ImportKind::Dinosaur {
        ui.add_space(6.0);
        ui.label(RichText::new("Category:").color(theme::section()).strong());
        ui.horizontal_wrapped(|ui| {
            for cat in DinoCategory::ALL {
                let sel = wiz.category == cat;
                let col = if sel { theme::gold() } else { theme::text() };
                if ui
                    .selectable_label(sel, RichText::new(cat.label()).color(col))
                    .clicked()
                {
                    wiz.category = cat;
                    wiz.clone_preset_idx = None;
                }
            }
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(wiz.category.advice())
                .color(theme::dim())
                .small(),
        );

        // Show summary of defaults that will be applied.
        let preview = wiz.category.defaults(&wiz.entry_name, &wiz.stem);
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "Defaults: AI {} · HP {} · Price ${} · Score {:.0} · Radar {}{}{}",
                preview.ai,
                preview.health,
                preview.price,
                preview.basescore,
                if preview.radar { "On" } else { "Off" },
                if preview.canswim { " · Swims" } else { "" },
                if preview.water_level > 0 {
                    format!(" · Water {}", preview.water_level)
                } else {
                    String::new()
                },
            ))
            .color(theme::sand())
            .small(),
        );

        // Filtered "Clone from Base Dino" suggestion.
        if let Some(presets) = &state.presets {
            let matching: Vec<(usize, String)> = presets
                .animals
                .iter()
                .enumerate()
                .filter(|(_, ap)| wiz.category.matches_preset(&ap.entry))
                .map(|(i, ap)| (i, ap.entry.name.clone()))
                .collect();
            if !matching.is_empty() {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Clone from Base Dino:");
                    let current = wiz
                        .clone_preset_idx
                        .and_then(|idx| presets.animals.get(idx))
                        .map_or("Category Defaults".to_string(), |ap| ap.entry.name.clone());
                    egui::ComboBox::from_id_salt("import-wiz-base-dino")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut wiz.clone_preset_idx,
                                None,
                                "Category Defaults",
                            );
                            for (i, label) in matching {
                                ui.selectable_value(&mut wiz.clone_preset_idx, Some(i), label);
                            }
                        });
                });
            }
        }
    } else {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Writes into HUNTDAT/WEAPONS/<STEM>.CAR and adds a Weapon entry.")
                .color(theme::dim())
                .small(),
        );
    }

    if let Some(proj) = &state.project {
        let (_, dst) = wiz.target_paths(&proj.root);
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("Destination: {}", dst.display()))
                .color(theme::path())
                .small(),
        );
    }

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui
            .button(RichText::new("Import & Add to Project").color(theme::gold()))
            .clicked()
        {
            answer.confirmed = true;
        }
        if ui.button("Cancel").clicked() {
            answer.cancelled = true;
        }
    });
}

/// Write the `.CAR` into the project, register the new animal/weapon, load it
/// into the workshop, select it, and enter the editor.
pub(super) fn confirm_import(state: &mut State, wiz: ImportWizard, actions: &mut Vec<Action>) {
    let Some(proj) = &mut state.project else {
        actions.push(Action::Note("No project open.".into(), theme::warn()));
        return;
    };

    let (rel_file, dst_path) = wiz.target_paths(&proj.root);
    if let Some(parent) = dst_path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            actions.push(Action::Note(
                format!("Failed to create {}: {e}", parent.display()),
                theme::red(),
            ));
            return;
        }
    }

    let bytes = car::write(&wiz.car);
    if let Err(e) = std::fs::write(&dst_path, bytes) {
        actions.push(Action::Note(
            format!("Failed to write {}: {e}", dst_path.display()),
            theme::red(),
        ));
        return;
    }

    let name = if wiz.entry_name.trim().is_empty() {
        title_from_stem(&wiz.stem)
    } else {
        wiz.entry_name.trim().to_string()
    };

    let msg = match wiz.kind {
        ImportKind::Dinosaur => {
            let mut entry = if let Some(preset_entry) = wiz
                .clone_preset_idx
                .and_then(|i| state.presets.as_ref().and_then(|p| p.animals.get(i)))
                .map(|ap| ap.entry.clone())
            {
                let mut e = preset_entry;
                e.name = name.clone();
                e.file = rel_file.clone();
                e
            } else {
                wiz.category.defaults(&name, &rel_file)
            };
            entry.name = name.clone();
            entry.file = rel_file.clone();
            proj.animals.push(entry);
            state.selected_animal = proj.animals.len().saturating_sub(1);
            format!(
                "Imported {} dinosaur '{}' -> HUNTDAT/{rel_file}",
                wiz.category.label(),
                name
            )
        }
        ImportKind::Weapon => {
            let entry = WeaponEntry {
                name: name.clone(),
                file: rel_file.clone(),
                ..Default::default()
            };
            proj.weapons.push(entry);
            state.selected_weapon = proj.weapons.len().saturating_sub(1);
            format!("Imported weapon '{}' -> HUNTDAT/{rel_file}", name)
        }
    };

    proj.active_car = Some(dst_path.clone());
    state.workshop.reset_for_car(&wiz.car);
    state.car = Some(wiz.car);
    state.car_path = Some(dst_path);
    state.car_dirty = false;
    state.screen = Screen::Editor;
    state.editor_step = EditorStep::ModelLook;
    state.refresh_summary_for_active();
    state.refresh_report();
    state.status = Some(msg.clone());
    actions.push(Action::Note(msg, theme::text()));
}
