//! Phone layout of the Stats entry lists: a `< name >` row with "View model"
//! and a searchable window, in place of the desktop's grid of chips.

use std::collections::HashMap;

use c2_mods::creator::CreatorProject;
use eframe::egui::{self, RichText};

use crate::creator::import_wizard::put_away_keyboard;
use crate::creator::model_picker::{models_window, row_height, ModelKind, Picker};
use crate::theme;

const ROW_HEIGHT: f32 = 34.0;
const WINDOW_ID: &str = "creator-stats-models";

/// What the user did in the row or its window this frame.
#[derive(Default)]
pub(crate) struct RowResponse {
    /// Entry stepped to or picked; it may belong to the other list.
    pub chosen: Option<(ModelKind, usize)>,
    pub view: bool,
}

/// The open window, kept in egui's memory.
#[derive(Clone)]
struct Search {
    picker: Picker,
    /// Frame last drawn, so a window left behind on another page stays closed.
    frame: u64,
}

/// `.CAR` file name without folders, quotes or extension.
fn file_stem(file: &str) -> &str {
    let file = file.trim().trim_matches('\'').trim();
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// An entry as the lists show it.
pub(crate) struct Entry {
    pub name: String,
    /// The file stem, with the position when a repeated name's stem is missing
    /// or repeats too. Empty for a unique name without a file.
    pub detail: String,
    /// Another entry has the same name.
    repeated: bool,
}

/// One [`Entry`] per `(name, file)` pair.
fn describe<'a>(entries: impl Iterator<Item = (&'a str, &'a str)>, fallback: &str) -> Vec<Entry> {
    let entries: Vec<(String, &str)> = entries
        .enumerate()
        .map(|(i, (name, file))| {
            let name = match name {
                "" => format!("{fallback} {}", i + 1),
                n => n.to_string(),
            };
            (name, file_stem(file))
        })
        .collect();
    let mut names: HashMap<&str, usize> = HashMap::new();
    let mut pairs: HashMap<(&str, String), usize> = HashMap::new();
    for (name, stem) in &entries {
        *names.entry(name).or_default() += 1;
        *pairs.entry((name, stem.to_ascii_lowercase())).or_default() += 1;
    }
    entries
        .iter()
        .enumerate()
        .map(|(i, (name, stem))| {
            let repeated = names[name.as_str()] > 1;
            let detail = if !repeated {
                stem.to_string()
            } else if stem.is_empty() {
                format!("#{}", i + 1)
            } else if pairs[&(name.as_str(), stem.to_ascii_lowercase())] > 1 {
                format!("{stem} #{}", i + 1)
            } else {
                stem.to_string()
            };
            Entry {
                name: name.clone(),
                detail,
                repeated,
            }
        })
        .collect()
}

/// One-line labels: the name, with the detail where the name repeats.
fn labels(entries: Vec<Entry>) -> Vec<String> {
    entries
        .into_iter()
        .map(|e| {
            if e.repeated {
                format!("{} ({})", e.name, e.detail)
            } else {
                e.name
            }
        })
        .collect()
}

pub(crate) fn entries(proj: &CreatorProject, kind: ModelKind) -> Vec<Entry> {
    match kind {
        ModelKind::Dinosaur => describe(
            proj.animals
                .iter()
                .map(|a| (a.name.as_str(), a.file.as_str())),
            "Animal",
        ),
        ModelKind::Weapon => describe(
            proj.weapons
                .iter()
                .map(|w| (w.name.as_str(), w.file.as_str())),
            "Weapon",
        ),
    }
}

/// The row for `kind`'s list with `selected` shown, plus the window when open.
pub(crate) fn phone_row(
    ui: &mut egui::Ui,
    proj: &CreatorProject,
    kind: ModelKind,
    selected: usize,
) -> RowResponse {
    let mut out = RowResponse::default();
    let names = labels(entries(proj, kind));
    let len = names.len();
    let Some(current) = names.get(selected) else {
        return out;
    };
    let id = egui::Id::unique(WINDOW_ID);
    let frame = ui.ctx().cumulative_frame_nr();
    let mut search = ui
        .ctx()
        .data_mut(|d| d.get_temp::<Search>(id))
        .filter(|s| frame <= s.frame + 1);

    let height = row_height(ui);
    ui.horizontal(|ui| {
        let arrow = egui::vec2(height, height);
        if ui.add(egui::Button::new("<").min_size(arrow)).clicked() {
            out.chosen = Some((kind, (selected + len - 1) % len));
        }
        let width = (ui.available_width() - 2.0 * height - 24.0).clamp(80.0, 420.0);
        let title = egui::Button::new(RichText::new(current).color(theme::sand()).strong())
            .truncate()
            .min_size(egui::vec2(width, height));
        if ui.add_sized([width, height], title).clicked() {
            search = Some(Search {
                picker: Picker::new(kind, ""),
                frame,
            });
        }
        if ui.add(egui::Button::new(">").min_size(arrow)).clicked() {
            out.chosen = Some((kind, (selected + 1) % len));
        }
    });
    out.view = ui
        .add(egui::Button::new("View model").min_size(egui::vec2(160.0, ROW_HEIGHT)))
        .clicked();

    if let Some(mut s) = search {
        s.frame = frame;
        let window = egui::Id::unique((WINDOW_ID, "window"));
        let marked = Some((kind, selected));
        let (chosen, mut open) = models_window(ui.ctx(), window, proj, marked, &mut s.picker, true);
        if chosen.is_some() {
            out.chosen = chosen;
            open = false;
        }
        if !open {
            put_away_keyboard(ui.ctx());
        }
        ui.ctx().data_mut(|d| {
            if open {
                d.insert_temp(id, s);
            } else {
                d.remove::<Search>(id);
            }
        });
    } else {
        ui.ctx().data_mut(|d| d.remove::<Search>(id));
    }
    out
}

#[cfg(test)]
mod tests {
    use c2_mods::creator::AnimalEntry;

    use super::*;
    use crate::creator::State;
    use crate::Mode;

    #[test]
    fn repeated_names_are_told_apart() {
        let entries = [
            ("Raptor", "'RAPTOR1.CAR'"),
            ("Raptor", "dinos\\raptor2.car"),
            ("Raptor", ""),
            ("Ptera", "ptera.car"),
            ("", "x.car"),
            ("Rex", "rex.car"),
            ("Rex", "REX.CAR"),
        ];
        assert_eq!(
            labels(describe(entries.into_iter(), "Animal")),
            [
                "Raptor (RAPTOR1)",
                "Raptor (raptor2)",
                "Raptor (#3)",
                "Ptera",
                "Animal 5",
                "Rex (rex #6)",
                "Rex (REX #7)",
            ]
        );
    }

    #[test]
    fn every_entry_has_its_file_stem_to_show_and_search() {
        let entries = [
            ("Ptera", "ptera.car"),
            ("Rex", ""),
            ("Stego", "a.car"),
            ("Stego", "a.car"),
        ];
        let details: Vec<String> = describe(entries.into_iter(), "Animal")
            .into_iter()
            .map(|e| e.detail)
            .collect();
        assert_eq!(details, ["ptera", "", "a #3", "a #4"]);
    }

    /// The `<`, name and `>` rectangles of the row, with `touch` tall controls.
    fn row_rects(touch: f32) -> Vec<egui::Rect> {
        let mut proj = CreatorProject::new_full_conversion("fc".into(), "fc", "FC");
        proj.animals = vec![AnimalEntry {
            name: "Alpha".into(),
            ..Default::default()
        }];
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.spacing.interact_size = egui::Vec2::splat(touch));
        let mut texts = Vec::new();
        for _ in 0..3 {
            let mut full = ctx.run_ui(Default::default(), |ui| {
                phone_row(ui, &proj, ModelKind::Dinosaur, 0);
            });
            full.textures_delta.clear();
            texts = full
                .shapes
                .iter()
                .filter_map(|cs| match &cs.shape {
                    egui::Shape::Text(t) if ["<", "Alpha", ">"].contains(&t.galley.text()) => {
                        Some(t.visual_bounding_rect())
                    }
                    _ => None,
                })
                .collect();
        }
        texts
    }

    #[test]
    fn the_row_lines_up_with_touch_sized_controls() {
        let rects = row_rects(80.0);
        assert_eq!(rects.len(), 3);
        let middle = rects[1].center().y;
        for r in &rects {
            assert!((r.center().y - middle).abs() < 3.0, "{rects:?}");
        }
    }

    fn shown(mode: Mode, open: bool) -> Vec<String> {
        let mut proj = CreatorProject::new_full_conversion("fc".into(), "fc", "FC");
        proj.animals = ["Alpha", "Beta", "Gamma"]
            .map(|name| AnimalEntry {
                name: name.into(),
                ..Default::default()
            })
            .to_vec();
        let mut state = State {
            project: Some(proj),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 800.0),
            )),
            ..Default::default()
        };
        // A new window is measured on its first frame and painted afterwards.
        let mut texts = Vec::new();
        for _ in 0..3 {
            if open {
                let frame = ctx.cumulative_frame_nr();
                let search = Search {
                    picker: Picker::new(ModelKind::Dinosaur, "gam"),
                    frame,
                };
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique(WINDOW_ID), search));
            }
            let mut full = ctx.run_ui(input.clone(), |ui| {
                crate::creator::animal_ui::ui(&mut state, ui, mode, &mut Vec::new());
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
        texts
    }

    #[test]
    fn phone_shows_one_entry_and_desktop_every_chip() {
        let has = |texts: &[String], t: &str| texts.iter().any(|x| x == t);
        let phone = shown(Mode::Phone, false);
        for t in ["<", "Alpha", ">", "View model"] {
            assert!(has(&phone, t), "{t}: {phone:?}");
        }
        assert!(!has(&phone, "Beta"), "{phone:?}");

        let desktop = shown(Mode::Full, false);
        for t in ["Alpha", "Beta", "Gamma", "View model"] {
            assert!(has(&desktop, t), "{t}: {desktop:?}");
        }
        assert!(!has(&desktop, "<"), "{desktop:?}");

        let searched = shown(Mode::Phone, true);
        assert!(has(&searched, "Gamma"), "{searched:?}");
        assert!(!has(&searched, "Beta"), "{searched:?}");
    }
}
