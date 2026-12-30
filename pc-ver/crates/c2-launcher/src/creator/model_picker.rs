//! Model switcher for the 3D workshop: previous/next controls and a searchable
//! picker over the project's dinosaurs and weapons.

use std::path::{Path, PathBuf};

use c2_mods::creator::CreatorProject;
use c2_mods::pack::find_path;
use eframe::egui::{self, RichText};

use super::animal_ui::stats_picker::{self, Entry};
use super::import_wizard::put_away_keyboard;
use super::{Action, State};
use crate::theme;

const ROW_HEIGHT: f32 = 34.0;
/// Room left around the phone's picker.
const PHONE_MARGIN: f32 = 4.0;
/// A phone lists results side by side, each at least this wide.
const PHONE_COLUMN: f32 = 300.0;
/// From this width a phone puts the tabs and the search box in one row.
const PHONE_ONE_ROW: f32 = 600.0;
/// A bottom inset over this share of the screen is the keyboard, as in
/// `app/keyboard.rs`.
const KEYBOARD_SHARE: f32 = 0.2;
/// Rows keep the full touch height above the keyboard (the share of a touch
/// height used there), so the 48 dp targets hold; the columns are narrower
/// so more results fit side by side.
const KEYBOARD_ROW: f32 = 1.0;
const KEYBOARD_COLUMN: f32 = 230.0;
const KEYBOARD_GAP: f32 = 4.0;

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

impl Picker {
    pub(super) fn new(tab: ModelKind, query: &str) -> Self {
        let query = query.to_string();
        Self { tab, query }
    }
}

/// The height of a phone's `< name >` row: all three widgets get the touch
/// height, so that they line up.
pub(super) fn row_height(ui: &egui::Ui) -> f32 {
    ROW_HEIGHT.max(ui.spacing().interact_size.y)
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

    // Phones use the touch height so the arrows and the name line up.
    let height = if crate::touch::phone() {
        row_height(ui)
    } else {
        ROW_HEIGHT
    };
    ui.horizontal(|ui| {
        let arrow = egui::vec2(height, height);
        if ui
            .add(egui::Button::new("<").min_size(arrow))
            .on_hover_text("Previous model")
            .clicked()
        {
            state.step_model(false, actions);
        }
        let width = (ui.available_width() - 2.0 * height - 24.0).clamp(80.0, 260.0);
        let title = egui::Button::new(RichText::new(name).color(theme::sand()).strong())
            .truncate()
            .min_size(egui::vec2(width, height));
        let open = ui
            .add_sized([width, height], title)
            .on_hover_text("Search dinosaurs and weapons")
            .clicked();
        if open {
            state.model_picker = Some(Picker::new(tab, ""));
        }
        if ui
            .add(egui::Button::new(">").min_size(arrow))
            .on_hover_text("Next model")
            .clicked()
        {
            state.step_model(true, actions);
        }
    });
    picker_window(state, ui.ctx(), actions, crate::touch::phone());
}

/// The phone's picker: all of the screen inside `pad` (top, bottom, left,
/// right), where the bottom is the keyboard's room while it is up.
fn phone_rect(screen: egui::Rect, [top, bottom, left, right]: [f32; 4]) -> egui::Rect {
    let min = screen.min + egui::vec2(left, top) + egui::Vec2::splat(PHONE_MARGIN);
    let max = screen.max - egui::vec2(right, bottom) - egui::Vec2::splat(PHONE_MARGIN);
    egui::Rect::from_min_max(min, max.max(min))
}

fn phone_columns(width: f32, column: f32) -> usize {
    ((width / column) as usize).max(1)
}

/// A phone's result: the name over its smaller, grey file name.
fn phone_entry(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    selected: bool,
    entry: &Entry,
) -> egui::Response {
    let response = ui.add_sized(size, egui::Button::selectable(selected, ""));
    response.widget_info(|| {
        let label = format!("{} {}", entry.name, entry.detail);
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label)
    });
    if !ui.is_rect_visible(response.rect) {
        return response;
    }
    let inner = response.rect.shrink2(egui::vec2(6.0, 0.0));
    let line = |text: RichText, style: egui::TextStyle| {
        egui::WidgetText::from(text).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            inner.width(),
            style,
        )
    };
    let color = ui
        .style()
        .interact_selectable(&response, selected)
        .text_color();
    let name = line(
        RichText::new(&entry.name).color(color),
        egui::TextStyle::Button,
    );
    let detail = (!entry.detail.is_empty()).then(|| {
        line(
            RichText::new(&entry.detail).color(theme::dim()),
            egui::TextStyle::Small,
        )
    });
    let height = name.size().y + detail.as_ref().map_or(0.0, |d| d.size().y);
    let mut y = inner.center().y - height / 2.0;
    let painter = ui.painter_at(response.rect);
    for galley in std::iter::once(name).chain(detail) {
        let at = egui::pos2(inner.center().x - galley.size().x / 2.0, y);
        y += galley.size().y;
        painter.galley(at, galley, color);
    }
    response
}

fn tabs_ui(ui: &mut egui::Ui, proj: &CreatorProject, tab: &mut ModelKind) {
    for (kind, label) in [
        (ModelKind::Dinosaur, "Dinosaurs"),
        (ModelKind::Weapon, "Weapons"),
    ] {
        let text = format!("{label} ({})", count(proj, kind));
        let button =
            egui::Button::selectable(*tab == kind, text).min_size(egui::vec2(0.0, ROW_HEIGHT));
        if ui.add(button).clicked() {
            *tab = kind;
        }
    }
}

fn search_ui(ui: &mut egui::Ui, query: &mut String, width: f32) {
    ui.add(
        egui::TextEdit::singleline(query)
            .hint_text("Search")
            .desired_width(width),
    );
}

fn picker_window(state: &mut State, ctx: &egui::Context, actions: &mut Vec<Action>, phone: bool) {
    let viewed = state.viewed_model();
    let Some(mut picker) = state.model_picker.take() else {
        return;
    };
    let Some(proj) = &state.project else {
        return;
    };
    let id = egui::Id::unique("creator-viewer-models");
    let (chosen, open) = models_window(ctx, id, proj, viewed, &mut picker, phone);
    match chosen {
        Some((kind, i)) => {
            put_away_keyboard(ctx);
            state.show_model(kind, i, actions);
        }
        None if open => state.model_picker = Some(picker),
        None => put_away_keyboard(ctx),
    }
}

/// The searchable window over both lists, with `selected` marked. Returns the
/// entry picked and whether the window stays open.
pub(super) fn models_window(
    ctx: &egui::Context,
    id: egui::Id,
    proj: &CreatorProject,
    selected: Option<(ModelKind, usize)>,
    picker: &mut Picker,
    phone: bool,
) -> (Option<(ModelKind, usize)>, bool) {
    let screen = ctx.content_rect();
    let mut open = true;
    let mut close = false;
    let mut chosen = None;
    let mut keyboard = false;

    let window = egui::Window::new("Models")
        .id(id)
        .collapsible(false)
        .resizable(false);
    let (window, width, height) = if phone {
        let pad = crate::phone::padding(crate::phone::system_insets(), ctx.pixels_per_point());
        keyboard = pad[1] > screen.height() * KEYBOARD_SHARE;
        let rect = phone_rect(screen, pad);
        let inner = rect.size()
            - egui::Frame::window(&ctx.global_style())
                .total_margin()
                .sum();
        // No title bar: its height is better spent on results.
        let window = window.title_bar(false).fixed_pos(rect.min);
        (window, inner.x, inner.y)
    } else {
        let width = (screen.width() - 32.0).clamp(200.0, 460.0);
        let height = (screen.height() - 180.0).clamp(100.0, 460.0);
        // Anchored to the top so an on-screen keyboard leaves the results
        // visible.
        let window = window
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 8.0))
            .open(&mut open);
        (window, width, height)
    };

    window.show(ctx, |ui| {
        ui.set_width(width);
        if keyboard {
            let spacing = ui.spacing_mut();
            spacing.interact_size.y *= KEYBOARD_ROW;
            spacing.item_spacing.y = KEYBOARD_GAP;
        }
        let top = ui.cursor().top();
        if phone {
            let one_row = width >= PHONE_ONE_ROW;
            ui.horizontal(|ui| {
                tabs_ui(ui, proj, &mut picker.tab);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = ui.button("Close").clicked();
                    if one_row {
                        search_ui(ui, &mut picker.query, ui.available_width());
                    }
                });
            });
            if !one_row {
                search_ui(ui, &mut picker.query, f32::INFINITY);
            }
        } else {
            ui.horizontal(|ui| tabs_ui(ui, proj, &mut picker.tab));
            search_ui(ui, &mut picker.query, f32::INFINITY);
        }
        let query = picker.query.trim().to_lowercase();
        let matches: Vec<(usize, Entry)> = stats_picker::entries(proj, picker.tab)
            .into_iter()
            .enumerate()
            // The file name is only shown, and so only searched, on a phone.
            .filter(|(_, e)| {
                e.name.to_lowercase().contains(&query)
                    || phone && e.detail.to_lowercase().contains(&query)
            })
            .collect();
        let column = if keyboard {
            KEYBOARD_COLUMN
        } else {
            PHONE_COLUMN
        };
        let columns = if phone {
            phone_columns(width, column)
        } else {
            1
        };
        // A phone's list takes all that the header leaves.
        let list_height = if phone {
            let row = ui.spacing().interact_size.y;
            (height - (ui.cursor().top() - top)).max(row)
        } else {
            height
        };
        egui::ScrollArea::vertical()
            .max_height(list_height)
            .min_scrolled_height(list_height)
            .auto_shrink([false, !phone])
            .show(ui, |ui| {
                let gap = ui.spacing().item_spacing.x;
                let cell = (width - gap * columns as f32) / columns as f32;
                let marked = |i: usize| selected == Some((picker.tab, i));
                if phone {
                    for line in matches.chunks(columns) {
                        ui.horizontal(|ui| {
                            let size = egui::vec2(cell, row_height(ui));
                            for (i, entry) in line {
                                if phone_entry(ui, size, marked(*i), entry).clicked() {
                                    chosen = Some((picker.tab, *i));
                                }
                            }
                        });
                    }
                } else {
                    for (i, entry) in &matches {
                        let row = egui::Button::selectable(marked(*i), entry.name.as_str())
                            .min_size(egui::vec2(ui.available_width(), ROW_HEIGHT));
                        if ui.add(row).clicked() {
                            chosen = Some((picker.tab, *i));
                        }
                    }
                }
                if matches.is_empty() {
                    ui.label(RichText::new("No matching models.").color(theme::dim()));
                }
            });
    });
    (chosen, open && !close)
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
    fn choosing_a_result_closes_the_picker_and_drops_the_search_focus() {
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
        let frame = |state: &mut State, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 700.0),
                )),
                events,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                switcher_ui(state, ui, &mut Vec::new());
            });
            full.textures_delta.clear();
            full.shapes
                .iter()
                .filter_map(|cs| match &cs.shape {
                    egui::Shape::Text(t) => {
                        Some((t.galley.job.text.clone(), t.visual_bounding_rect()))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let mut texts = Vec::new();
        for _ in 0..3 {
            texts = frame(&mut state, Vec::new());
        }
        let at = |text: &str, texts: &[(String, egui::Rect)]| {
            texts.iter().find(|(t, _)| t == text).unwrap().1.center()
        };
        let click = |pos| {
            [true, false].map(|pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            })
        };
        let search = at("pt", &texts);
        let result = at("Ptera", &texts);
        let [down, up] = click(search);
        frame(&mut state, vec![egui::Event::PointerMoved(search), down]);
        frame(&mut state, vec![up]);
        frame(&mut state, Vec::new());
        assert!(ctx.text_edit_focused(), "the search field has the keyboard");

        let [down, up] = click(result);
        frame(&mut state, vec![egui::Event::PointerMoved(result), down]);
        frame(&mut state, vec![up]);
        assert!(state.model_picker.is_none());
        assert_eq!(state.selected_animal, 2);
        assert!(!ctx.text_edit_focused());
    }

    #[test]
    fn the_phone_picker_fills_the_room_above_the_keyboard() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 680.0));
        let shut = phone_rect(screen, [28.0, 0.0, 0.0, 0.0]);
        let up = phone_rect(screen, [28.0, 360.0, 0.0, 0.0]);
        assert_eq!(shut.height(), 680.0 - 28.0 - 2.0 * PHONE_MARGIN);
        assert_eq!(up.height(), shut.height() - 360.0);
        assert_eq!(up.top(), shut.top());
        assert_eq!(phone_columns(1180.0, PHONE_COLUMN), 3);
        assert_eq!(phone_columns(250.0, PHONE_COLUMN), 1);
    }

    #[test]
    fn the_phone_picker_keeps_the_search_above_its_results() {
        let t = crate::publish::tests::Temp::new();
        let mut state = State {
            project: Some(project(&t.0)),
            model_picker: Some(Picker {
                tab: ModelKind::Dinosaur,
                query: String::new(),
            }),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 320.0),
            )),
            ..Default::default()
        };
        let mut texts = Vec::new();
        for _ in 0..3 {
            let mut full = ctx.run_ui(input.clone(), |ui| {
                picker_window(&mut state, ui.ctx(), &mut Vec::new(), true);
            });
            full.textures_delta.clear();
            texts = full
                .shapes
                .iter()
                .filter_map(|cs| match &cs.shape {
                    egui::Shape::Text(t) => {
                        Some((t.galley.job.text.clone(), t.visual_bounding_rect()))
                    }
                    _ => None,
                })
                .collect();
        }
        let at = |text: &str| texts.iter().find(|(t, _)| t == text).map(|(_, r)| *r);
        let search = at("Search").expect("search box");
        let (first, last) = (at("Hunter").expect("first"), at("Ptera").expect("last"));
        assert!(search.bottom() < first.top(), "{search:?} {first:?}");
        assert_eq!(first.center().y, last.center().y, "side by side");
        assert!(last.bottom() < 320.0);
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
