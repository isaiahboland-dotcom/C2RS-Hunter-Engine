//! Model switcher for the 3D workshop: previous/next controls and a searchable
//! picker over the project's dinosaurs and weapons.

use std::path::{Path, PathBuf};

use c2_mods::creator::CreatorProject;
use c2_mods::pack::find_path;
use eframe::egui::{self, RichText};

use super::{Action, State};
use crate::theme;

const ROW_HEIGHT: f32 = 34.0;

/// Which project list a model belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModelKind {
    Dinosaur,
    Weapon,
}

/// State of the open picker window.
#[derive(Debug, Clone)]
pub(crate) struct Picker {
    tab: ModelKind,
    query: String,
}

fn count(proj: &CreatorProject, kind: ModelKind) -> usize {
    match kind {
        ModelKind::Dinosaur => proj.animals.len(),
        ModelKind::Weapon => proj.weapons.len(),
    }
}

fn entry_name(proj: &CreatorProject, kind: ModelKind, index: usize) -> String {
    let (name, fallback) = match kind {
        ModelKind::Dinosaur => (proj.animals.get(index).map(|a| &a.name), "Animal"),
        ModelKind::Weapon => (proj.weapons.get(index).map(|w| &w.name), "Weapon"),
    };
    match name {
        Some(n) if !n.is_empty() => n.clone(),
        _ => format!("{fallback} {}", index + 1),
    }
}

/// An entry's `.CAR` reference as a `/`-separated path, without quotes or a
/// leading `HUNTDAT/`.
fn entry_file(proj: &CreatorProject, kind: ModelKind, index: usize) -> Option<String> {
    let raw = match kind {
        ModelKind::Dinosaur => &proj.animals.get(index)?.file,
        ModelKind::Weapon => &proj.weapons.get(index)?.file,
    };
    let file = raw.trim().trim_matches('\'').trim().replace('\\', "/");
    let file = match file.split_once('/') {
        Some((top, rest)) if top.eq_ignore_ascii_case("huntdat") => rest.to_string(),
        _ => file,
    };
    (!file.is_empty()).then_some(file)
}

/// The entry's `.CAR` on disk, matched case-insensitively. `_RES.TXT` names
/// weapon files relative to `HUNTDAT/WEAPONS/`; files added by the Creator
/// carry the `WEAPONS/` prefix.
fn resolve(proj: &CreatorProject, kind: ModelKind, index: usize) -> Option<PathBuf> {
    let file = entry_file(proj, kind, index)?;
    let huntdat = find_path(&proj.root, "HUNTDAT")?;
    let in_weapons = || find_path(&huntdat, &format!("WEAPONS/{file}")).filter(|p| p.is_file());
    let direct = || find_path(&huntdat, &file).filter(|p| p.is_file());
    match kind {
        ModelKind::Dinosaur => direct(),
        ModelKind::Weapon => in_weapons().or_else(direct),
    }
}

/// `car_path` relative to the project's `HUNTDAT/`, lower-cased.
fn huntdat_relative(proj: &CreatorProject, car_path: &Path) -> Option<String> {
    let rel = car_path.strip_prefix(&proj.root).ok()?;
    let rel = rel
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    rel.strip_prefix("huntdat/").map(str::to_string)
}

fn entry_uses(proj: &CreatorProject, kind: ModelKind, index: usize, rel: &str) -> bool {
    entry_file(proj, kind, index).is_some_and(|file| {
        let file = file.to_ascii_lowercase();
        rel == file || (kind == ModelKind::Weapon && rel.strip_prefix("weapons/") == Some(&file))
    })
}

impl State {
    /// The entry shown in the viewer. The selected entry wins when several
    /// entries share one file.
    pub(crate) fn viewed_model(&self) -> Option<(ModelKind, usize)> {
        let proj = self.project.as_ref()?;
        self.car.as_ref()?;
        let rel = huntdat_relative(proj, self.car_path.as_deref()?)?;
        let selected = [
            (ModelKind::Dinosaur, self.selected_animal),
            (ModelKind::Weapon, self.selected_weapon),
        ];
        selected
            .into_iter()
            .find(|&(kind, i)| entry_uses(proj, kind, i, &rel))
            .or_else(|| {
                [ModelKind::Dinosaur, ModelKind::Weapon]
                    .into_iter()
                    .find_map(|kind| {
                        (0..count(proj, kind))
                            .find(|&i| entry_uses(proj, kind, i, &rel))
                            .map(|i| (kind, i))
                    })
            })
    }

    fn select_model(&mut self, kind: ModelKind, index: usize) {
        match kind {
            ModelKind::Dinosaur => self.selected_animal = index,
            ModelKind::Weapon => self.selected_weapon = index,
        }
    }

    /// Point the dinosaur/weapon selection at the model in the viewer.
    pub(crate) fn sync_selection_to_car(&mut self) {
        if let Some((kind, index)) = self.viewed_model() {
            self.select_model(kind, index);
        }
    }

    /// Select an entry and load its model into the viewer. Returns `false` and
    /// leaves the viewer unchanged when the file cannot be loaded or the
    /// current model has unsaved edits.
    pub(crate) fn show_model(
        &mut self,
        kind: ModelKind,
        index: usize,
        actions: &mut Vec<Action>,
    ) -> bool {
        self.select_model(kind, index);
        let Some(proj) = &self.project else {
            return false;
        };
        let Some(path) = resolve(proj, kind, index) else {
            actions.push(Action::Note(
                format!("No .CAR file for '{}'.", entry_name(proj, kind, index)),
                theme::warn(),
            ));
            return false;
        };
        if self.car.is_some() {
            if self.car_path.as_ref() == Some(&path) {
                return true;
            }
            if self.car_dirty {
                actions.push(Action::Note(
                    "The current model has unsaved changes. Save before switching.".into(),
                    theme::warn(),
                ));
                return false;
            }
        }
        self.load_car_model(&path, actions)
    }

    /// Move to the previous or next entry of the current list, skipping entries
    /// without a model file.
    fn step_model(&mut self, forward: bool, actions: &mut Vec<Action>) {
        let viewed = self.viewed_model();
        let Some(proj) = &self.project else {
            return;
        };
        let kind = viewed.map_or(
            if proj.animals.is_empty() {
                ModelKind::Weapon
            } else {
                ModelKind::Dinosaur
            },
            |(kind, _)| kind,
        );
        let len = count(proj, kind);
        if len == 0 {
            return;
        }
        let start = match viewed {
            Some((_, i)) => i,
            None if forward => len - 1,
            None => 0,
        };
        let step = if forward { 1 } else { len - 1 };
        let next = (1..=len)
            .map(|n| (start + n * step) % len)
            .find(|&i| resolve(proj, kind, i).is_some());
        match next {
            Some(i) => {
                self.show_model(kind, i, actions);
            }
            None => actions.push(Action::Note(
                "No model files found in this list.".into(),
                theme::warn(),
            )),
        }
    }
}

/// The `< name >` row above the viewport, plus the picker window when open.
pub(super) fn switcher_ui(state: &mut State, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let Some(proj) = &state.project else {
        return;
    };
    if proj.animals.is_empty() && proj.weapons.is_empty() {
        return;
    }
    let viewed = state.viewed_model();
    let name = match viewed {
        Some((kind, i)) => entry_name(proj, kind, i),
        None => state
            .car_path
            .as_ref()
            .filter(|_| state.car.is_some())
            .and_then(|p| p.file_name())
            .map_or_else(
                || "Choose model".to_string(),
                |n| n.to_string_lossy().into_owned(),
            ),
    };
    let tab = viewed.map_or(ModelKind::Dinosaur, |(kind, _)| kind);

    ui.horizontal(|ui| {
        let arrow = egui::vec2(ROW_HEIGHT, ROW_HEIGHT);
        if ui
            .add(egui::Button::new("<").min_size(arrow))
            .on_hover_text("Previous model")
            .clicked()
        {
            state.step_model(false, actions);
        }
        let width = (ui.available_width() - 2.0 * ROW_HEIGHT - 24.0).clamp(80.0, 260.0);
        let title = egui::Button::new(RichText::new(name).color(theme::sand()).strong())
            .truncate()
            .min_size(egui::vec2(width, ROW_HEIGHT));
        let open = ui
            .add_sized([width, ROW_HEIGHT], title)
            .on_hover_text("Search dinosaurs and weapons")
            .clicked();
        if open {
            state.model_picker = Some(Picker {
                tab,
                query: String::new(),
            });
        }
        if ui
            .add(egui::Button::new(">").min_size(arrow))
            .on_hover_text("Next model")
            .clicked()
        {
            state.step_model(true, actions);
        }
    });
    picker_window(state, ui.ctx(), actions);
}

fn picker_window(state: &mut State, ctx: &egui::Context, actions: &mut Vec<Action>) {
    let viewed = state.viewed_model();
    let Some(mut picker) = state.model_picker.take() else {
        return;
    };
    let Some(proj) = &state.project else {
        return;
    };
    let screen = ctx.content_rect().size();
    let width = (screen.x - 32.0).clamp(200.0, 460.0);
    let list_height = (screen.y - 180.0).clamp(100.0, 460.0);
    let mut open = true;
    let mut chosen = None;

    // Anchored to the top so an on-screen keyboard leaves the results visible.
    egui::Window::new("Models")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 8.0))
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                for (kind, label) in [
                    (ModelKind::Dinosaur, "Dinosaurs"),
                    (ModelKind::Weapon, "Weapons"),
                ] {
                    let text = format!("{label} ({})", count(proj, kind));
                    let tab = egui::Button::selectable(picker.tab == kind, text)
                        .min_size(egui::vec2(0.0, ROW_HEIGHT));
                    if ui.add(tab).clicked() {
                        picker.tab = kind;
                    }
                }
            });
            ui.add(
                egui::TextEdit::singleline(&mut picker.query)
                    .hint_text("Search")
                    .desired_width(f32::INFINITY),
            );
            let query = picker.query.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .max_height(list_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let mut any = false;
                    for i in 0..count(proj, picker.tab) {
                        let name = entry_name(proj, picker.tab, i);
                        if !name.to_lowercase().contains(&query) {
                            continue;
                        }
                        any = true;
                        let selected = viewed == Some((picker.tab, i));
                        let row = egui::Button::selectable(selected, name)
                            .min_size(egui::vec2(ui.available_width(), ROW_HEIGHT));
                        if ui.add(row).clicked() {
                            chosen = Some((picker.tab, i));
                        }
                    }
                    if !any {
                        ui.label(RichText::new("No matching models.").color(theme::dim()));
                    }
                });
        });

    match chosen {
        Some((kind, i)) => {
            state.show_model(kind, i, actions);
        }
        None if open => state.model_picker = Some(picker),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use c2_formats::car::{self, Car};
    use c2_formats::model::{Mesh, TEXTURE_WIDTH};
    use c2_mods::creator::{AnimalEntry, WeaponEntry};

    use super::*;

    fn project(root: &Path) -> CreatorProject {
        let mut proj = CreatorProject::new_full_conversion(root.to_path_buf(), "fc", "FC");
        proj.animals = [
            ("Hunter", "HUNTER1.CAR"),
            ("Missing", "none.car"),
            ("Ptera", "ptera.car"),
        ]
        .map(|(name, file)| AnimalEntry {
            name: name.into(),
            file: file.into(),
            ..Default::default()
        })
        .to_vec();
        proj.weapons = vec![WeaponEntry {
            name: "Pistol".into(),
            file: "pistol.car".into(),
            ..Default::default()
        }];
        let bytes = car::write(&Car {
            name_raw: [0; 32],
            mesh: Mesh {
                vertices: Vec::new(),
                faces: Vec::new(),
                texture: vec![0; TEXTURE_WIDTH],
            },
            animations: Vec::new(),
            sounds: Vec::new(),
            anim_sounds: None,
            trailing: Vec::new(),
        });
        std::fs::create_dir_all(root.join("HUNTDAT/WEAPONS")).unwrap();
        for file in ["hunter1.car", "PTERA.CAR", "WEAPONS/PISTOL.CAR"] {
            std::fs::write(root.join("HUNTDAT").join(file), &bytes).unwrap();
        }
        proj
    }

    #[test]
    fn switches_between_models_and_keeps_unsaved_edits() {
        let t = crate::publish::tests::Temp::new();
        let mut state = State {
            project: Some(project(&t.0)),
            ..Default::default()
        };
        let mut actions = Vec::new();

        state.step_model(true, &mut actions);
        assert_eq!(state.viewed_model(), Some((ModelKind::Dinosaur, 0)));
        // The entry without a file is skipped in both directions.
        state.step_model(true, &mut actions);
        assert_eq!(state.viewed_model(), Some((ModelKind::Dinosaur, 2)));
        assert_eq!(state.selected_animal, 2);
        state.step_model(false, &mut actions);
        assert_eq!(state.viewed_model(), Some((ModelKind::Dinosaur, 0)));

        assert!(state.show_model(ModelKind::Weapon, 0, &mut actions));
        assert_eq!(state.viewed_model(), Some((ModelKind::Weapon, 0)));

        state.car_dirty = true;
        let before = state.car_path.clone();
        assert!(!state.show_model(ModelKind::Dinosaur, 2, &mut actions));
        assert_eq!(state.car_path, before);
        assert!(state.car_dirty);
        assert_eq!(state.selected_animal, 2);
    }

    #[test]
    fn opening_a_model_file_selects_its_entry() {
        let t = crate::publish::tests::Temp::new();
        let mut state = State {
            project: Some(project(&t.0)),
            screen: super::super::Screen::Editor,
            ..Default::default()
        };
        state.on_open_car(t.0.join("HUNTDAT/PTERA.CAR"), &mut Vec::new());
        assert_eq!(state.selected_animal, 2);
    }

    #[test]
    fn open_picker_lists_the_selected_tab() {
        let t = crate::publish::tests::Temp::new();
        let mut state = State {
            project: Some(project(&t.0)),
            model_picker: Some(Picker {
                tab: ModelKind::Dinosaur,
                query: "pt".into(),
            }),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 700.0),
            )),
            ..Default::default()
        };
        // A new window is measured on its first frame and painted afterwards.
        let mut texts = Vec::new();
        for _ in 0..3 {
            let mut full = ctx.run_ui(input.clone(), |ui| {
                switcher_ui(&mut state, ui, &mut Vec::new());
            });
            full.textures_delta.clear();
            texts = full
                .shapes
                .iter()
                .filter_map(|cs| match &cs.shape {
                    egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                    _ => None,
                })
                .collect();
        }
        for shown in ["Dinosaurs (3)", "Weapons (1)", "Ptera"] {
            assert!(texts.iter().any(|t| t == shown), "{shown}: {texts:?}");
        }
        assert!(!texts.iter().any(|t| t == "Missing"), "{texts:?}");
        assert!(state.model_picker.is_some());
    }
}
