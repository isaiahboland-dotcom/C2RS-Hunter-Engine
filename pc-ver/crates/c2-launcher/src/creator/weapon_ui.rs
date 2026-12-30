//! Weapon editor sub-page for Creator Suite.

use c2_mods::creator::presets::clone_weapon_into_project;
use c2_mods::creator::WeaponEntry;
use eframe::egui::{self, RichText};

use super::animal_ui::{anim_slot, stats_picker};
use super::model_picker::ModelKind;
use super::{limits_ui, Action, EditorStep, State, StatsTab};
use crate::number_field::NumberField;
use crate::{theme, Mode};

pub(super) fn ui(state: &mut State, ui: &mut egui::Ui, mode: Mode, actions: &mut Vec<Action>) {
    let anim_names = state.anim_names();
    let presets = state.presets.as_ref().map(|p| p.weapons.clone());
    let Some(proj) = &mut state.project else {
        ui.label(
            RichText::new("Open or create a project from < Projects first.").color(theme::dim()),
        );
        return;
    };

    let mut list_changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("Weapons")
                .size(20.0)
                .color(theme::sand())
                .strong(),
        );
        limits_ui::weapon_limits_ui(ui, proj.weapons.len(), proj.kind);
        if ui.button("+ New").clicked() {
            let n = proj.weapons.len() + 1;
            proj.weapons.push(WeaponEntry {
                name: format!("Weapon {n}"),
                ..Default::default()
            });
            state.selected_weapon = proj.weapons.len().saturating_sub(1);
            list_changed = true;
        }
        if let Some(list) = &presets {
            egui::ComboBox::from_id_salt("creator-clone-weapon")
                .selected_text("Clone from Preset...")
                .show_ui(ui, |ui| {
                    for wp in list {
                        if ui.selectable_label(false, &wp.entry.name).clicked() {
                            let name = format!("{} Custom", wp.entry.name);
                            match clone_weapon_into_project(proj, wp, &name, true) {
                                Ok(idx) => {
                                    state.selected_weapon = idx;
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
                });
        }
        if !proj.weapons.is_empty() {
            if ui.button("Duplicate").clicked() {
                let idx = state.selected_weapon.min(proj.weapons.len() - 1);
                let mut copy = proj.weapons[idx].clone();
                copy.name = format!("{} Copy", copy.name);
                proj.weapons.push(copy);
                state.selected_weapon = proj.weapons.len() - 1;
                list_changed = true;
            }
            if ui.button("Delete").clicked() {
                let idx = state.selected_weapon.min(proj.weapons.len() - 1);
                proj.weapons.remove(idx);
                state.selected_weapon = state
                    .selected_weapon
                    .min(proj.weapons.len().saturating_sub(1));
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

    if proj.weapons.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new("No weapons in this project yet.").color(theme::dim()));
        return;
    }

    let sel = state.selected_weapon.min(proj.weapons.len() - 1);
    state.selected_weapon = sel;
    // The row chosen by a tap; loaded once the project borrow ends.
    let mut chosen = None;
    let view;
    let phone = mode == Mode::Phone;
    if phone {
        let row = stats_picker::phone_row(ui, proj, ModelKind::Weapon, sel);
        (chosen, view) = (row.chosen, row.view);
    } else {
        ui.horizontal_wrapped(|ui| {
            for (i, w) in proj.weapons.iter().enumerate() {
                let label = if w.name.is_empty() {
                    format!("Weapon {}", i + 1)
                } else {
                    w.name.clone()
                };
                if ui.selectable_label(i == sel, label).clicked() {
                    chosen = Some((ModelKind::Weapon, i));
                }
            }
        });
        view = ui.button("View model").clicked();
    }
    match chosen {
        Some((ModelKind::Weapon, i)) => state.selected_weapon = i,
        Some((ModelKind::Dinosaur, i)) => {
            state.selected_animal = i;
            state.stats_tab = StatsTab::Dinosaurs;
        }
        None => {}
    }
    ui.separator();

    let w = &mut proj.weapons[state.selected_weapon];

    // Identity & Assets
    egui::CollapsingHeader::new("Identity & Assets")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Name:");
                ui.text_edit_singleline(&mut w.name);
                ui.label("File (.CAR):");
                ui.text_edit_singleline(&mut w.file);
                ui.label("Pic1:");
                ui.text_edit_singleline(&mut w.pic1);
                ui.label("PicC:");
                ui.text_edit_singleline(&mut w.picc);
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Gunshot:");
                ui.text_edit_singleline(&mut w.gunshot);
                ui.label("Bullet model:");
                ui.text_edit_singleline(&mut w.b_model);
                ui.label("Price:");
                ui.add(
                    NumberField::new(&mut w.price)
                        .range(0..=1_000_000)
                        .prefix("$"),
                );
                ui.label("Rank:");
                ui.add(NumberField::new(&mut w.rank).range(0..=100));
            });
        });

    // Land & Underwater Ballistics
    egui::CollapsingHeader::new("Land & Underwater Ballistics")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Land Power:");
                ui.add(NumberField::new(&mut w.land_power).speed(0.1));
                ui.label("Prec:");
                ui.add(NumberField::new(&mut w.land_prec).speed(0.05));
                ui.label("Veloc:");
                ui.add(NumberField::new(&mut w.land_veloc).speed(1.0));
                ui.label("Fall:");
                ui.add(NumberField::new(&mut w.land_fall).speed(0.05));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Aqua Power:");
                ui.add(NumberField::new(&mut w.aqua_power).speed(0.1));
                ui.label("Prec:");
                ui.add(NumberField::new(&mut w.aqua_prec).speed(0.05));
                ui.label("Veloc:");
                ui.add(NumberField::new(&mut w.aqua_veloc).speed(1.0));
                ui.label("Fall:");
                ui.add(NumberField::new(&mut w.aqua_fall).speed(0.05));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Loud:");
                ui.add(NumberField::new(&mut w.loud).speed(0.05));
                ui.label("Rate:");
                ui.add(NumberField::new(&mut w.rate).speed(0.05));
                ui.label("Shots:");
                ui.add(NumberField::new(&mut w.shots).range(1..=999));
                ui.label("Reload:");
                ui.add(NumberField::new(&mut w.reload).range(0..=999));
                ui.label("Trace:");
                ui.add(NumberField::new(&mut w.trace).range(0..=100));
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut w.cannot_mortal, "Cannot mortal");
                ui.checkbox(&mut w.harpoon, "Harpoon");
                ui.checkbox(&mut w.retrieve, "Retrieve");
            });
        });

    // Handling & Optics
    egui::CollapsingHeader::new("Handling & Optics")
        .default_open(!phone)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Optic:");
                ui.add(NumberField::new(&mut w.optic).speed(0.1));
                ui.label("Shake:");
                ui.add(NumberField::new(&mut w.shake).speed(0.05));
                ui.label("Recoil:");
                ui.add(NumberField::new(&mut w.recoil).speed(0.05));
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut w.unzoom, "Unzoom");
                ui.checkbox(&mut w.can_run, "Can run");
                ui.checkbox(&mut w.semi_auto, "Semi-auto");
                ui.checkbox(&mut w.full_auto, "Full-auto");
                ui.checkbox(&mut w.must_rack, "Must rack");
                ui.checkbox(&mut w.auto_rack, "Auto rack");
                ui.checkbox(&mut w.auto_reload, "Auto reload");
            });
        });

    // Crosshair, Muzzle & Tracker Radar
    egui::CollapsingHeader::new("Crosshair, Muzzle & Tracker Radar")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut w.cross, "Crosshair");
                ui.label("Color:");
                ui.color_edit_button_srgb(&mut w.cro_rgb);
                ui.checkbox(&mut w.muzzflash, "Muzzle flash");
                ui.checkbox(&mut w.chamflash, "Chamber flash");
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut w.radar, "Radar");
                ui.label("Radar color:");
                ui.color_edit_button_srgb(&mut w.rad_rgb);
                ui.label("Radar time:");
                ui.add(NumberField::new(&mut w.rad_time).range(0..=1000));
            });
        });

    // Animation Slots backed by loaded `.CAR` animation names
    egui::CollapsingHeader::new("Animation Slots")
        .default_open(false)
        .show(ui, |ui| {
            anim_slot(ui, "Get", "w-get", &mut w.get_anim, &anim_names);
            anim_slot(ui, "Shoot", "w-sht", &mut w.sht_anim, &anim_names);
            anim_slot(ui, "Put", "w-put", &mut w.put_anim, &anim_names);
            anim_slot(
                ui,
                "Reload Full",
                "w-rldf",
                &mut w.rld_anim_full,
                &anim_names,
            );
            anim_slot(
                ui,
                "Reload Part",
                "w-rldp",
                &mut w.rld_anim_part,
                &anim_names,
            );
            anim_slot(ui, "Rack", "w-rck", &mut w.rck_anim, &anim_names);
        });

    // Deferred until the project borrow ends.
    let target = chosen.or_else(|| view.then_some((ModelKind::Weapon, state.selected_weapon)));
    if let Some((kind, i)) = target {
        if state.show_model(kind, i, actions) && view {
            state.editor_step = EditorStep::ModelLook;
        }
    }
}
