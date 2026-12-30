//! Full Conversion tables UI: Areas (`.c2map`, snow FX, survival spot,
//! `.MAP`/`.RSC` import), Spawn Table, Pack Table, and Trophy Table.

use c2_mods::creator::tables::{
    AreaEntry, PackGroupEntry, RegionEntry, SnowEntry, SpawnGroupEntry, SpawnLinkEntry,
    SurvivalSpotEntry, TrophySpotEntry,
};
use eframe::egui::{self, RichText};

use super::{Action, AreasTab, State};
use crate::number_field::NumberField;
use crate::pick::{Intent, Spec, Want};
use crate::theme;

pub(super) fn ui(state: &mut State, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    ui.label(
        RichText::new("Areas & Tables")
            .size(20.0)
            .color(theme::sand())
            .strong(),
    );
    crate::app::help(
        ui,
        "Configure Full Conversion hunt areas (.c2map + .MAP/.RSC), spawn groups, pack ratios, and trophy room placements.",
    );
    ui.add_space(6.0);

    if state.project.is_none() {
        ui.label(
            RichText::new("Open or create a project on the Creator Home page first.")
                .color(theme::dim()),
        );
        return;
    }

    ui.horizontal_wrapped(|ui| {
        let tabs = [
            (AreasTab::Areas, "Areas"),
            (AreasTab::Spawn, "Spawn Table"),
            (AreasTab::Pack, "Pack Table"),
            (AreasTab::Trophy, "Trophy Table"),
        ];
        for (tab, label) in tabs {
            let sel = state.areas_tab == tab;
            let col = if sel { theme::gold() } else { theme::text() };
            if ui
                .selectable_label(sel, RichText::new(label).color(col))
                .clicked()
            {
                state.areas_tab = tab;
            }
        }
    });
    ui.separator();

    match state.areas_tab {
        AreasTab::Areas => areas_tab(state, ui, actions),
        AreasTab::Spawn => spawn_tab(state, ui),
        AreasTab::Pack => pack_tab(state, ui),
        AreasTab::Trophy => trophy_tab(state, ui),
    }
}

fn areas_tab(state: &mut State, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let Some(proj) = &mut state.project else {
        return;
    };

    ui.horizontal_wrapped(|ui| {
        if ui.button("+ New Area").clicked() {
            let n = proj.areas.len() + 1;
            proj.areas.push(AreaEntry {
                name: format!("Area {n}"),
                mapfile: format!("AREAS/AREA{n}.MAP"),
                rscfile: format!("AREAS/AREA{n}.RSC"),
                ..Default::default()
            });
            state.selected_area = proj.areas.len().saturating_sub(1);
        }
        if !proj.areas.is_empty() {
            if ui.button("Duplicate").clicked() {
                let idx = state.selected_area.min(proj.areas.len() - 1);
                let mut copy = proj.areas[idx].clone();
                copy.name = format!("{} Copy", copy.name);
                proj.areas.push(copy);
                state.selected_area = proj.areas.len().saturating_sub(1);
            }
            if ui.button("Delete").clicked() {
                let idx = state.selected_area.min(proj.areas.len() - 1);
                proj.areas.remove(idx);
                state.selected_area = state.selected_area.min(proj.areas.len().saturating_sub(1));
            }
        }
        if ui.button("Import .MAP / .RSC...").clicked() {
            actions.push(Action::Pick(
                Intent::CreatorImportAreaMap,
                Spec::new(Want::File).filter("Area map or resource", &["map", "rsc", "MAP", "RSC"]),
            ));
        }
    });

    if proj.areas.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new("No hunt areas defined yet.").color(theme::dim()));
        return;
    }

    let sel = state.selected_area.min(proj.areas.len() - 1);
    state.selected_area = sel;
    ui.horizontal_wrapped(|ui| {
        for (i, a) in proj.areas.iter().enumerate() {
            let label = if a.name.is_empty() {
                format!("Area {}", i + 1)
            } else {
                a.name.clone()
            };
            if ui.selectable_label(i == sel, label).clicked() {
                state.selected_area = i;
            }
        }
    });
    ui.add_space(4.0);

    let area = &mut proj.areas[state.selected_area];
    crate::app::panel(ui, |ui| {
        ui.label(
            RichText::new(".c2map & Area Properties")
                .color(theme::section())
                .strong(),
        );
        ui.add_space(4.0);
        egui::Grid::new("creator-area-grid")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Name:");
                ui.add(egui::TextEdit::singleline(&mut area.name).desired_width(240.0));
                ui.end_row();

                ui.label("Map file (.MAP):");
                ui.add(egui::TextEdit::singleline(&mut area.mapfile).desired_width(240.0));
                ui.end_row();

                ui.label("Resource file (.RSC):");
                ui.add(egui::TextEdit::singleline(&mut area.rscfile).desired_width(240.0));
                ui.end_row();

                ui.label("Menu picture:");
                ui.add(egui::TextEdit::singleline(&mut area.pic).desired_width(240.0));
                ui.end_row();

                ui.label("Description file:");
                ui.add(egui::TextEdit::singleline(&mut area.text).desired_width(240.0));
                ui.end_row();

                ui.label("Price:");
                ui.add(NumberField::new(&mut area.price).range(0..=1_000_000));
                ui.end_row();

                ui.label("Rank:");
                ui.add(NumberField::new(&mut area.rank).range(0..=100));
                ui.end_row();
            });
    });

    ui.add_space(6.0);
    crate::app::panel(ui, |ui| {
        ui.label(RichText::new("Snow FX").color(theme::section()).strong());
        ui.add_space(4.0);
        ui.checkbox(&mut area.snow, "Enable snow weather on this area");
        let mut custom_snow = area.snow_fx.is_some();
        if ui
            .checkbox(&mut custom_snow, "Custom snow particle parameters")
            .changed()
        {
            area.snow_fx = custom_snow.then(SnowEntry::default);
        }
        if let Some(fx) = &mut area.snow_fx {
            egui::Grid::new("creator-area-snow-grid")
                .num_columns(4)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("vSpd:");
                    ui.add(NumberField::new(&mut fx.v_spd).range(-2000..=2000));
                    ui.label("hSpd:");
                    ui.add(NumberField::new(&mut fx.h_spd).range(-2000..=2000));
                    ui.end_row();

                    ui.label("Density:");
                    ui.add(NumberField::new(&mut fx.dens).range(0..=20_000));
                    ui.label("Radius:");
                    ui.add(NumberField::new(&mut fx.rad).range(0.05..=20.0));
                    ui.end_row();

                    ui.label("Color (RGBA):");
                    ui.color_edit_button_srgba_unmultiplied(&mut fx.rgba);
                    ui.label("");
                    ui.label("");
                    ui.end_row();
                });
        }
    });

    ui.add_space(6.0);
    crate::app::panel(ui, |ui| {
        ui.label(
            RichText::new("Survival Spot")
                .color(theme::section())
                .strong(),
        );
        ui.add_space(4.0);
        let mut has_survival = area.survival.is_some();
        if ui
            .checkbox(&mut has_survival, "Configure survival mode spawn spot")
            .changed()
        {
            area.survival = has_survival.then(SurvivalSpotEntry::default);
        }
        if let Some(sv) = &mut area.survival {
            egui::Grid::new("creator-area-survival-grid")
                .num_columns(4)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("Player X:");
                    ui.add(NumberField::new(&mut sv.player_x).range(0..=2048));
                    ui.label("Player Y:");
                    ui.add(NumberField::new(&mut sv.player_y).range(0..=2048));
                    ui.end_row();

                    ui.label("Player Angle:");
                    ui.add(NumberField::new(&mut sv.player_a).range(-6.29..=6.29));
                    ui.label("");
                    ui.label("");
                    ui.end_row();

                    ui.label("Dino X Min:");
                    ui.add(NumberField::new(&mut sv.dino_x_min).range(0..=2048));
                    ui.label("Dino X Max:");
                    ui.add(NumberField::new(&mut sv.dino_x_max).range(0..=2048));
                    ui.end_row();

                    ui.label("Dino Y Min:");
                    ui.add(NumberField::new(&mut sv.dino_y_min).range(0..=2048));
                    ui.label("Dino Y Max:");
                    ui.add(NumberField::new(&mut sv.dino_y_max).range(0..=2048));
                    ui.end_row();
                });
        }
    });
}

fn spawn_tab(state: &mut State, ui: &mut egui::Ui) {
    let Some(proj) = &mut state.project else {
        return;
    };

    ui.horizontal_wrapped(|ui| {
        if ui.button("+ New Spawn Group").clicked() {
            let n = proj.spawn_groups.len() + 1;
            proj.spawn_groups.push(SpawnGroupEntry {
                name: format!("Spawn {n}"),
                ..Default::default()
            });
            state.selected_spawn = proj.spawn_groups.len().saturating_sub(1);
        }
        if !proj.spawn_groups.is_empty() {
            if ui.button("Duplicate").clicked() {
                let idx = state.selected_spawn.min(proj.spawn_groups.len() - 1);
                let mut copy = proj.spawn_groups[idx].clone();
                copy.name = format!("{} Copy", copy.name);
                proj.spawn_groups.push(copy);
                state.selected_spawn = proj.spawn_groups.len().saturating_sub(1);
            }
            if ui.button("Delete").clicked() {
                let idx = state.selected_spawn.min(proj.spawn_groups.len() - 1);
                proj.spawn_groups.remove(idx);
                state.selected_spawn = state
                    .selected_spawn
                    .min(proj.spawn_groups.len().saturating_sub(1));
            }
        }
    });

    if proj.spawn_groups.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new("No spawn groups defined yet.").color(theme::dim()));
        return;
    }

    let sel = state.selected_spawn.min(proj.spawn_groups.len() - 1);
    state.selected_spawn = sel;
    ui.horizontal_wrapped(|ui| {
        for (i, sg) in proj.spawn_groups.iter().enumerate() {
            let label = if sg.name.is_empty() {
                format!("#{i}")
            } else {
                format!("#{i} {}", sg.name)
            };
            if ui.selectable_label(i == sel, label).clicked() {
                state.selected_spawn = i;
            }
        }
    });
    ui.add_space(4.0);

    let sg = &mut proj.spawn_groups[state.selected_spawn];
    crate::app::panel(ui, |ui| {
        egui::Grid::new("creator-spawn-grid")
            .num_columns(4)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Name:");
                ui.add(egui::TextEdit::singleline(&mut sg.name).desired_width(160.0));
                ui.label("Density multi:");
                ui.add(NumberField::new(&mut sg.density_multi).range(0..=100));
                ui.end_row();

                ui.label("Min:");
                ui.add(NumberField::new(&mut sg.min).range(0..=500));
                ui.label("Max:");
                ui.add(NumberField::new(&mut sg.max).range(0..=500));
                ui.end_row();

                ui.label("Rate:");
                ui.add(NumberField::new(&mut sg.rate).range(0.0..=100.0));
                ui.label("");
                ui.label("");
                ui.end_row();
            });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut sg.move_forward, "moveForward");
            ui.checkbox(&mut sg.randomise, "randomise");
            ui.checkbox(&mut sg.only_active_nearby, "onlyActiveNearby");
            ui.checkbox(&mut sg.stay_in_region, "stayInRegion");
        });
    });

    ui.add_space(6.0);
    region_list_panel(ui, "Spawn Regions", "creator-spawn-reg", &mut sg.regions);
    ui.add_space(6.0);
    region_list_panel(ui, "Avoid Regions", "creator-spawn-avoid", &mut sg.avoid);
}

fn region_list_panel(ui: &mut egui::Ui, title: &str, salt: &str, list: &mut Vec<RegionEntry>) {
    crate::app::panel(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).color(theme::section()).strong());
            if ui.small_button("+ Add").clicked() {
                list.push(RegionEntry::default());
            }
        });
        if list.is_empty() {
            ui.label(RichText::new("None").color(theme::dim()).small());
            return;
        }
        let mut remove_idx = None;
        for (i, r) in list.iter_mut().enumerate() {
            ui.push_id((salt, i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("#{i}")).color(theme::dim()).small());
                    ui.label("xmin:");
                    ui.add(NumberField::new(&mut r.xmin).range(0..=2048));
                    ui.label("xmax:");
                    ui.add(NumberField::new(&mut r.xmax).range(0..=2048));
                    ui.label("ymin:");
                    ui.add(NumberField::new(&mut r.ymin).range(0..=2048));
                    ui.label("ymax:");
                    ui.add(NumberField::new(&mut r.ymax).range(0..=2048));
                    if ui.small_button("Remove").clicked() {
                        remove_idx = Some(i);
                    }
                });
            });
        }
        if let Some(i) = remove_idx {
            list.remove(i);
        }
    });
}

fn pack_tab(state: &mut State, ui: &mut egui::Ui) {
    let Some(proj) = &mut state.project else {
        return;
    };

    ui.horizontal_wrapped(|ui| {
        if ui.button("+ New Pack Group").clicked() {
            let n = proj.pack_groups.len() + 1;
            proj.pack_groups.push(PackGroupEntry {
                name: format!("Pack {n}"),
                ..Default::default()
            });
            state.selected_pack = proj.pack_groups.len().saturating_sub(1);
        }
        if !proj.pack_groups.is_empty() {
            if ui.button("Duplicate").clicked() {
                let idx = state.selected_pack.min(proj.pack_groups.len() - 1);
                let mut copy = proj.pack_groups[idx].clone();
                copy.name = format!("{} Copy", copy.name);
                proj.pack_groups.push(copy);
                state.selected_pack = proj.pack_groups.len().saturating_sub(1);
            }
            if ui.button("Delete").clicked() {
                let idx = state.selected_pack.min(proj.pack_groups.len() - 1);
                proj.pack_groups.remove(idx);
                state.selected_pack = state
                    .selected_pack
                    .min(proj.pack_groups.len().saturating_sub(1));
            }
        }
    });

    if proj.pack_groups.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new("No pack groups defined yet.").color(theme::dim()));
        return;
    }

    let sel = state.selected_pack.min(proj.pack_groups.len() - 1);
    state.selected_pack = sel;
    ui.horizontal_wrapped(|ui| {
        for (i, pg) in proj.pack_groups.iter().enumerate() {
            let label = if pg.name.is_empty() {
                format!("#{i}")
            } else {
                format!("#{i} {}", pg.name)
            };
            if ui.selectable_label(i == sel, label).clicked() {
                state.selected_pack = i;
            }
        }
    });
    ui.add_space(4.0);

    let spawn_names: Vec<String> = proj
        .spawn_groups
        .iter()
        .enumerate()
        .map(|(i, sg)| {
            if sg.name.is_empty() {
                format!("#{i}")
            } else {
                format!("#{i}: {}", sg.name)
            }
        })
        .collect();

    let pg = &mut proj.pack_groups[state.selected_pack];
    crate::app::panel(ui, |ui| {
        egui::Grid::new("creator-pack-grid")
            .num_columns(4)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Name:");
                ui.add(egui::TextEdit::singleline(&mut pg.name).desired_width(160.0));
                ui.label("Density:");
                ui.add(NumberField::new(&mut pg.density).range(0.0..=100.0));
                ui.end_row();

                ui.label("Min:");
                ui.add(NumberField::new(&mut pg.min).range(0..=500));
                ui.label("Max:");
                ui.add(NumberField::new(&mut pg.max).range(0..=500));
                ui.end_row();
            });
    });

    ui.add_space(6.0);
    crate::app::panel(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Spawn Links (spawninfo)")
                    .color(theme::section())
                    .strong(),
            );
            if ui.small_button("+ Add Link").clicked() {
                pg.spawn.push(SpawnLinkEntry::default());
            }
        });
        if pg.spawn.is_empty() {
            ui.label(RichText::new("No spawn links.").color(theme::dim()).small());
            return;
        }
        let mut remove_idx = None;
        for (i, link) in pg.spawn.iter_mut().enumerate() {
            ui.push_id(("creator-pack-link", i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    let selected_text = spawn_names
                        .get(link.group)
                        .cloned()
                        .unwrap_or_else(|| format!("#{}", link.group));
                    ui.label("Group:");
                    egui::ComboBox::from_id_salt(("pack-link-group", i))
                        .selected_text(selected_text)
                        .show_ui(ui, |ui| {
                            if spawn_names.is_empty() {
                                ui.label(RichText::new("No spawn groups").color(theme::dim()));
                            }
                            for (si, sn) in spawn_names.iter().enumerate() {
                                ui.selectable_value(&mut link.group, si, sn);
                            }
                        });
                    ui.add(NumberField::new(&mut link.group).range(0..=999));
                    ui.label("Ratio:");
                    ui.add(NumberField::new(&mut link.ratio).range(0.0..=100.0));
                    if ui.small_button("Remove").clicked() {
                        remove_idx = Some(i);
                    }
                });
            });
        }
        if let Some(i) = remove_idx {
            pg.spawn.remove(i);
        }
    });
}

fn trophy_tab(state: &mut State, ui: &mut egui::Ui) {
    let Some(proj) = &mut state.project else {
        return;
    };

    ui.horizontal_wrapped(|ui| {
        if ui.button("+ New Trophy Spot").clicked() {
            let next_pos = proj.trophy_spots.len();
            proj.trophy_spots.push(TrophySpotEntry {
                pos: next_pos,
                ..Default::default()
            });
            state.selected_trophy = proj.trophy_spots.len().saturating_sub(1);
        }
        if !proj.trophy_spots.is_empty() {
            if ui.button("Duplicate").clicked() {
                let idx = state.selected_trophy.min(proj.trophy_spots.len() - 1);
                let copy = proj.trophy_spots[idx].clone();
                proj.trophy_spots.push(copy);
                state.selected_trophy = proj.trophy_spots.len().saturating_sub(1);
            }
            if ui.button("Delete").clicked() {
                let idx = state.selected_trophy.min(proj.trophy_spots.len() - 1);
                proj.trophy_spots.remove(idx);
                state.selected_trophy = state
                    .selected_trophy
                    .min(proj.trophy_spots.len().saturating_sub(1));
            }
        }
    });

    if proj.trophy_spots.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new("No trophy room spots defined yet.").color(theme::dim()));
        return;
    }

    let sel = state.selected_trophy.min(proj.trophy_spots.len() - 1);
    state.selected_trophy = sel;
    ui.horizontal_wrapped(|ui| {
        for (i, spot) in proj.trophy_spots.iter().enumerate() {
            let label = match spot.group {
                Some(g) => format!("#{i} (g{g} p{})", spot.pos),
                None => format!("#{i} (p{})", spot.pos),
            };
            if ui.selectable_label(i == sel, label).clicked() {
                state.selected_trophy = i;
            }
        }
    });
    ui.add_space(4.0);

    let spot = &mut proj.trophy_spots[state.selected_trophy];
    crate::app::panel(ui, |ui| {
        egui::Grid::new("creator-trophy-grid")
            .num_columns(4)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Position (tropPos):");
                ui.add(NumberField::new(&mut spot.pos).range(0..=999));
                let mut grouped = spot.group.is_some();
                if ui.checkbox(&mut grouped, "In trophygroup").changed() {
                    spot.group = grouped.then_some(0);
                }
                if let Some(g) = &mut spot.group {
                    ui.add(NumberField::new(g).range(0..=999));
                } else {
                    ui.label("");
                }
                ui.end_row();

                ui.label("Alpha:");
                ui.add(NumberField::new(&mut spot.alpha).range(-360.0..=360.0));
                ui.label("Beta:");
                ui.add(NumberField::new(&mut spot.beta).range(-360.0..=360.0));
                ui.end_row();

                ui.label("Gamma:");
                ui.add(NumberField::new(&mut spot.gamma).range(-360.0..=360.0));
                ui.label("Anim (tropAnim):");
                ui.add(NumberField::new(&mut spot.anim).range(-1..=127));
                ui.end_row();

                ui.label("Play anim:");
                ui.checkbox(&mut spot.play, "playAnim");
                ui.label("");
                ui.label("");
                ui.end_row();
            });

        ui.add_space(6.0);
        xyz_row(ui, "Offset (x/y/z):", &mut spot.offset, -100_000..=100_000);
        xyz_row(ui, "Scale (x/y/z):", &mut spot.scale, -100_000..=100_000);
        xyz_row(ui, "Plaque (x/y/z):", &mut spot.plaque, -100_000..=100_000);
    });
}

fn xyz_row(
    ui: &mut egui::Ui,
    label: &str,
    vals: &mut [i32; 3],
    range: std::ops::RangeInclusive<i32>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        ui.label("X:");
        ui.add(NumberField::new(&mut vals[0]).range(range.clone()));
        ui.label("Y:");
        ui.add(NumberField::new(&mut vals[1]).range(range.clone()));
        ui.label("Z:");
        ui.add(NumberField::new(&mut vals[2]).range(range));
    });
}
