//! Animal editor sub-page for Creator Suite.

pub(super) mod stats_picker;

use c2_mods::creator::presets::clone_animal_into_project;
use c2_mods::creator::AnimalEntry;
use eframe::egui::{self, RichText};

use super::import_wizard::DinoCategory;
use super::model_picker::ModelKind;
use super::{limits_ui, Action, EditorStep, State, StatsTab};
use crate::number_field::NumberField;
use crate::{theme, Mode};

fn ai_label(ai: i32) -> &'static str {
    match ai {
        0 => "0: Hunter",
        1 => "1: Ambient (Moschops)",
        2 => "2: Ambient (Gallimimus)",
        3 => "3: Ambient (Dimorphodon)",
        4 => "4: Ambient (Pteranodon)",
        5 => "5: Ambient (Dimetrodon)",
        6 => "6: Ambient (Brachiosaurus)",
        10 => "10: Parasaurolophus",
        11 => "11: Stegosaurus",
        12 => "12: Allosaurus",
        13 => "13: Chasmosaurus",
        14 => "14: Velociraptor",
        15 => "15: Spinosaurus",
        16 => "16: Ceratosaurus",
        17 => "17: Ankylosaurus",
        18 => "18: Tyrannosaurus Rex",
        19..=36 => "19–36: MEE / Ice Age / Aquatic / Flyer",
        _ => "Custom AI Family",
    }
}

pub(super) fn ui(state: &mut State, ui: &mut egui::Ui, mode: Mode, actions: &mut Vec<Action>) {
    let anim_names = state.anim_names();
    let presets = state.presets.as_ref().map(|p| p.animals.clone());
    let Some(proj) = &mut state.project else {
        ui.label(
            RichText::new("Open or create a project from < Projects first.").color(theme::dim()),
        );
        return;
    };

    let mut list_changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("Dinosaurs")
                .size(20.0)
                .color(theme::sand())
                .strong(),
        );
        limits_ui::animal_limits_ui(ui, proj.animals.len(), proj.kind);
        if ui.button("+ New").clicked() {
            let n = proj.animals.len() + 1;
            proj.animals.push(AnimalEntry {
                name: format!("Animal {n}"),
                ..Default::default()
            });
            state.selected_animal = proj.animals.len().saturating_sub(1);
            list_changed = true;
        }
        if let Some(list) = &presets {
            egui::ComboBox::from_id_salt("creator-clone-animal-cat")
                .selected_text(match state.animal_preset_filter {
                    Some(cat) => format!("Filter: {}", cat.label()),
                    None => "Filter: All".to_string(),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.animal_preset_filter, None, "All");
                    for cat in DinoCategory::ALL {
                        ui.selectable_value(
                            &mut state.animal_preset_filter,
                            Some(cat),
                            cat.label(),
                        );
                    }
                });
            egui::ComboBox::from_id_salt("creator-clone-animal")
                .selected_text("Clone from Preset...")
                .show_ui(ui, |ui| {
                    let mut any = false;
                    for ap in list {
                        if let Some(cat) = state.animal_preset_filter {
                            if !cat.matches_preset(&ap.entry) {
                                continue;
                            }
                        }
                        any = true;
                        if ui.selectable_label(false, &ap.entry.name).clicked() {
                            let name = format!("{} Custom", ap.entry.name);
                            match clone_animal_into_project(proj, ap, &name, true) {
                                Ok(idx) => {
                                    state.selected_animal = idx;
                                    list_changed = true;
                                    actions.push(Action::Note(
                                        format!("Cloned '{name}'."),
                                        theme::text(),
                                    ));
                                }
                                Err(e) => actions
                                    .push(Action::Note(format!("Clone failed: {e}"), theme::red())),
                            }
                        }
                    }
                    if !any {
                        ui.label(
                            RichText::new("No presets match this category.")
                                .color(theme::dim())
                                .small(),
                        );
                    }
                });
        }
        if !proj.animals.is_empty() {
            if ui.button("Duplicate").clicked() {
                let idx = state.selected_animal.min(proj.animals.len() - 1);
                let mut copy = proj.animals[idx].clone();
                copy.name = format!("{} Copy", copy.name);
                proj.animals.push(copy);
                state.selected_animal = proj.animals.len() - 1;
                list_changed = true;
            }
            if ui.button("Delete").clicked() {
                let idx = state.selected_animal.min(proj.animals.len() - 1);
                proj.animals.remove(idx);
                state.selected_animal = state
                    .selected_animal
                    .min(proj.animals.len().saturating_sub(1));
                list_changed = true;
            }
        }
    });
    if list_changed {
        state.hub_summaries.insert(
            proj.root.clone(),
            super::home::ProjectSummary::from_project(proj),
        );
    }

    if proj.animals.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new("No animals in this project yet.").color(theme::dim()));
        return;
    }

    let sel = state.selected_animal.min(proj.animals.len() - 1);
    state.selected_animal = sel;
    // The row chosen by a tap; loaded once the project borrow ends.
    let mut chosen = None;
    let view;
    let phone = mode == Mode::Phone;
    if phone {
        let row = stats_picker::phone_row(ui, proj, ModelKind::Dinosaur, sel);
        (chosen, view) = (row.chosen, row.view);
    } else {
        ui.horizontal_wrapped(|ui| {
            for (i, a) in proj.animals.iter().enumerate() {
                let label = if a.name.is_empty() {
                    format!("Animal {}", i + 1)
                } else {
                    a.name.clone()
                };
                if ui.selectable_label(i == sel, label).clicked() {
                    chosen = Some((ModelKind::Dinosaur, i));
                }
            }
        });
        view = ui.button("View model").clicked();
    }
    match chosen {
        Some((ModelKind::Dinosaur, i)) => state.selected_animal = i,
        Some((ModelKind::Weapon, i)) => {
            state.selected_weapon = i;
            state.stats_tab = StatsTab::Weapons;
        }
        None => {}
    }
    ui.separator();

    let a = &mut proj.animals[state.selected_animal];

    // Identity & AI
    egui::CollapsingHeader::new("Identity & AI")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Name:");
                ui.text_edit_singleline(&mut a.name);
                ui.label("File (.CAR):");
                ui.text_edit_singleline(&mut a.file);
                ui.label("Pic:");
                ui.text_edit_singleline(&mut a.pic);
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("AI Family:")
                    .on_hover_text("Behavior family ID (0 Hunter, 1–6 Ambients, 10–18 Vanilla, 19–36 MEE/IceAge/Aquatic/Flyers)");
                egui::ComboBox::from_id_salt("animal-ai")
                    .selected_text(ai_label(a.ai))
                    .show_ui(ui, |ui| {
                        for id in [0, 1, 2, 3, 4, 5, 6, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 25, 30, 36] {
                            ui.selectable_value(&mut a.ai, id, ai_label(id));
                        }
                    });
                ui.add(NumberField::new(&mut a.ai).range(0..=255).prefix("ID "));
                ui.label("Call #:");
                ui.add(NumberField::new(&mut a.call_no).range(-1..=255));
                ui.label("Price:");
                ui.add(NumberField::new(&mut a.price).range(0..=1_000_000).prefix("$"));
                ui.label("Rank:");
                ui.add(NumberField::new(&mut a.rank).range(0..=100));
            });
        });

    // Physical & Scoring
    egui::CollapsingHeader::new("Physical & Scoring")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Health:");
                ui.add(NumberField::new(&mut a.health).range(1..=100_000));
                ui.label("HP (Armor/Alt):");
                ui.add(NumberField::new(&mut a.hp_a).range(0..=100_000));
                ui.label("Mass:");
                ui.add(NumberField::new(&mut a.mass).speed(0.1).range(0.0..=1000.0));
                ui.label("Length:");
                ui.add(
                    NumberField::new(&mut a.length)
                        .speed(0.1)
                        .range(0.0..=1000.0),
                );
                ui.label("Radius:");
                ui.add(
                    NumberField::new(&mut a.radius)
                        .speed(1.0)
                        .range(0.0..=10_000.0),
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Scale0:");
                ui.add(NumberField::new(&mut a.scale0).range(1..=10_000));
                ui.label("ScaleA:");
                ui.add(NumberField::new(&mut a.scale_a).range(0..=10_000));
                ui.label("Base score:");
                ui.add(NumberField::new(&mut a.basescore).speed(1.0));
                ui.label("Ship delta:");
                ui.add(NumberField::new(&mut a.shipdelta).speed(0.1));
                ui.label("Morph time:");
                ui.add(NumberField::new(&mut a.morph_time).speed(0.1));
            });
        });

    // Senses & Combat
    egui::CollapsingHeader::new("Senses & Combat")
        .default_open(!phone)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Smell K:");
                ui.add(NumberField::new(&mut a.smell_k).speed(0.05));
                ui.label("Hear K:");
                ui.add(NumberField::new(&mut a.hear_k).speed(0.05));
                ui.label("Look K:");
                ui.add(NumberField::new(&mut a.look_k).speed(0.05));
                ui.label("Aggress:");
                ui.add(NumberField::new(&mut a.aggress).range(0..=100));
                ui.label("Kill dist:");
                ui.add(NumberField::new(&mut a.killdist).range(0..=10_000));
                ui.label("Weave range:");
                ui.add(NumberField::new(&mut a.weave_range).speed(1.0));
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut a.defensive, "Defensive");
                ui.checkbox(&mut a.fear_shot_hit, "Fear shot hit");
                ui.checkbox(&mut a.fear_shot_hear, "Fear shot hear");
                ui.checkbox(&mut a.dont_weave, "Don't weave");
                ui.checkbox(&mut a.dash, "Dash");
                ui.checkbox(&mut a.danger_fish, "Danger fish");
                ui.checkbox(&mut a.trex_obj_collide, "T-Rex obj collide");
            });
        });

    // Locomotion
    egui::CollapsingHeader::new("Locomotion")
        .default_open(!phone)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Walk:");
                ui.add(NumberField::new(&mut a.wlkspd).speed(0.05));
                ui.label("Run:");
                ui.add(NumberField::new(&mut a.runspd).speed(0.05));
                ui.label("Swim:");
                ui.add(NumberField::new(&mut a.swmspd).speed(0.05));
                ui.label("Jump:");
                ui.add(NumberField::new(&mut a.jmpspd).speed(0.05));
                ui.label("Fly:");
                ui.add(NumberField::new(&mut a.flyspd).speed(0.05));
                ui.label("Glide:");
                ui.add(NumberField::new(&mut a.gldspd).speed(0.05));
                ui.label("Takeoff:");
                ui.add(NumberField::new(&mut a.tkfspd).speed(0.05));
                ui.label("Land:");
                ui.add(NumberField::new(&mut a.lndspd).speed(0.05));
                ui.label("Dive:");
                ui.add(NumberField::new(&mut a.divspd).speed(0.05));
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut a.canswim, "Can swim");
                ui.label("Water level:");
                ui.add(NumberField::new(&mut a.water_level));
            });
        });

    // Radar & HUD (collapsed on phone by default)
    egui::CollapsingHeader::new("Radar & HUD")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut a.radar, "Show on radar");
                ui.label("Radar RGB:");
                ui.color_edit_button_srgb(&mut a.rad_rgb);
                ui.checkbox(&mut a.mystery, "Mystery");
                ui.checkbox(&mut a.hide_binoc, "Hide binoc");
            });
        });

    // Animation Slots backed by loaded `.CAR` animation names
    egui::CollapsingHeader::new("Animation Slots")
        .default_open(false)
        .show(ui, |ui| {
            anim_slot(ui, "Run", "a-run", &mut a.run_anim, &anim_names);
            anim_slot(ui, "Walk", "a-walk", &mut a.walk_anim, &anim_names);
            anim_slot(ui, "Swim", "a-swim", &mut a.swim_anim, &anim_names);
            anim_slot(ui, "Jump", "a-jump", &mut a.jump_anim, &anim_names);
            anim_slot(ui, "Fly", "a-fly", &mut a.fly_anim, &anim_names);
            anim_slot(ui, "Look", "a-look", &mut a.look_anim, &anim_names);
            anim_slot(ui, "Roar", "a-roar", &mut a.roar_anim, &anim_names);
            anim_slot(ui, "Die", "a-die", &mut a.die_anim, &anim_names);
            anim_slot(ui, "Sleep", "a-sleep", &mut a.sleep_anim, &anim_names);
        });

    // Deferred until the project borrow ends.
    let target = chosen.or_else(|| view.then_some((ModelKind::Dinosaur, state.selected_animal)));
    if let Some((kind, i)) = target {
        if state.show_model(kind, i, actions) && view {
            state.editor_step = EditorStep::ModelLook;
        }
    }
}

pub(super) fn anim_slot(
    ui: &mut egui::Ui,
    label: &str,
    salt: &str,
    val: &mut i32,
    names: &[String],
) {
    ui.horizontal(|ui| {
        ui.label(format!("{label}:"));
        let selected = if *val < 0 {
            "Default (-1)".to_string()
        } else {
            names
                .get(*val as usize)
                .cloned()
                .unwrap_or_else(|| format!("Index {}", *val))
        };
        egui::ComboBox::from_id_salt(salt)
            .selected_text(selected)
            .show_ui(ui, |ui| {
                ui.selectable_value(val, -1, "Default (-1)");
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(val, i as i32, n);
                }
            });
        ui.add(NumberField::new(val).range(-1..=63));
    });
}
