//! Branding UI: Prices & Accessories, Menu Pictures (`MENU/PICS/*.tga`),
//! Descriptions (`MENU/TXT/*`), Menu Sounds (`SOUNDFX/*.wav`), and C2RS Theme
//! (`theme.toml`).

use c2_mods::creator::branding::{MenuPicSlot, MenuSoundSlot, MenuTextEntry, TEMPLATE_THEME_TOML};
use eframe::egui::{self, RichText};

use super::{Action, BrandingTab, State};
use crate::number_field::NumberField;
use crate::pick::{Intent, Spec, Want};
use crate::theme;

const COMMON_MENU_PICS: &[&str] = &[
    "MAIN", "MENU1", "MENU2", "OPT", "LOAD", "TROPH", "STATS", "CREDITS",
];

const COMMON_MENU_SOUNDS: &[&str] = &["BUTTON", "SELECT", "OPT", "GUN", "WIND"];

const ACCESSORY_NAMES: &[&str; 6] = &[
    "Camo",
    "Radar",
    "Cover Scent",
    "Double Ammo",
    "Tranquilizer",
    "Observer",
];

pub(super) fn ui(state: &mut State, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    ui.label(
        RichText::new("Branding & Menu")
            .size(20.0)
            .color(theme::sand())
            .strong(),
    );
    crate::app::help(
        ui,
        "Configure economy prices, accessory score multipliers, menu pictures (auto-converted to RGB555 TGA), menu texts, sounds (auto-resampled to 22050 Hz mono PCM), and optional C2RS theme.toml.",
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
            (BrandingTab::Prices, "Prices & Accessories"),
            (BrandingTab::MenuPics, "Menu Pictures"),
            (BrandingTab::MenuTexts, "Descriptions"),
            (BrandingTab::MenuSounds, "Menu Sounds"),
            (BrandingTab::Theme, "C2RS Theme"),
        ];
        for (tab, label) in tabs {
            let sel = state.branding_tab == tab;
            let col = if sel { theme::gold() } else { theme::text() };
            if ui
                .selectable_label(sel, RichText::new(label).color(col))
                .clicked()
            {
                state.branding_tab = tab;
            }
        }
    });
    ui.separator();

    match state.branding_tab {
        BrandingTab::Prices => prices_tab(state, ui),
        BrandingTab::MenuPics => menu_pics_tab(state, ui, actions),
        BrandingTab::MenuTexts => menu_texts_tab(state, ui),
        BrandingTab::MenuSounds => menu_sounds_tab(state, ui, actions),
        BrandingTab::Theme => theme_tab(state, ui),
    }
}

fn prices_tab(state: &mut State, ui: &mut egui::Ui) {
    let Some(proj) = &mut state.project else {
        return;
    };

    crate::app::panel(ui, |ui| {
        ui.label(
            RichText::new("Economy & Starting Points")
                .color(theme::section())
                .strong(),
        );
        ui.add_space(4.0);
        egui::Grid::new("creator-prices-grid")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Starting credits (start):");
                ui.add(NumberField::new(&mut proj.prices.start).range(0..=1_000_000));
                ui.end_row();

                ui.label("Survival starting credits:");
                ui.add(NumberField::new(&mut proj.prices.survival_start).range(0..=1_000_000));
                ui.end_row();
            });
    });

    ui.add_space(6.0);
    crate::app::panel(ui, |ui| {
        ui.label(
            RichText::new("Accessory Prices")
                .color(theme::section())
                .strong(),
        );
        ui.add_space(4.0);
        egui::Grid::new("creator-acc-prices-grid")
            .num_columns(4)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                for (i, label) in ACCESSORY_NAMES.iter().enumerate() {
                    ui.label(*label);
                    ui.add(
                        NumberField::new(&mut proj.prices.accessory_prices[i]).range(0..=1_000_000),
                    );
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
    });

    ui.add_space(6.0);
    crate::app::panel(ui, |ui| {
        ui.label(
            RichText::new("Accessory Score Multipliers")
                .color(theme::section())
                .strong(),
        );
        ui.add_space(4.0);
        egui::Grid::new("creator-acc-mult-grid")
            .num_columns(4)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Camo:");
                ui.add(NumberField::new(&mut proj.accessories.camo).range(0.0..=10.0));
                ui.label("Radar:");
                ui.add(NumberField::new(&mut proj.accessories.radar).range(0.0..=10.0));
                ui.end_row();

                ui.label("Cover Scent:");
                ui.add(NumberField::new(&mut proj.accessories.scent).range(0.0..=10.0));
                ui.label("Double Ammo:");
                ui.add(NumberField::new(&mut proj.accessories.double).range(0.0..=10.0));
                ui.end_row();

                ui.label("Tranquilizer:");
                ui.add(NumberField::new(&mut proj.accessories.tranq).range(0.0..=10.0));
                ui.label("Observer:");
                ui.add(NumberField::new(&mut proj.accessories.observe).range(0.0..=10.0));
                ui.end_row();
            });
    });
}

fn menu_pics_tab(state: &mut State, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let Some(proj) = &mut state.project else {
        return;
    };

    ui.horizontal_wrapped(|ui| {
        if ui.button("+ Add Slot").clicked() {
            let n = proj.branding.menu_pics.len() + 1;
            let slot = format!("SLOT{n}");
            proj.branding.menu_pics.push(MenuPicSlot {
                rel_path: format!("HUNTDAT/MENU/PICS/{slot}.TGA"),
                slot_name: slot,
            });
            state.selected_menu_pic = proj.branding.menu_pics.len().saturating_sub(1);
        }
        egui::ComboBox::from_id_salt("creator-common-menu-pic")
            .selected_text("Quick-add slot...")
            .show_ui(ui, |ui| {
                for &slot in COMMON_MENU_PICS {
                    if ui.selectable_label(false, slot).clicked() {
                        if let Some(pos) = proj
                            .branding
                            .menu_pics
                            .iter()
                            .position(|s| s.slot_name.eq_ignore_ascii_case(slot))
                        {
                            state.selected_menu_pic = pos;
                        } else {
                            proj.branding.menu_pics.push(MenuPicSlot {
                                slot_name: slot.to_string(),
                                rel_path: format!("HUNTDAT/MENU/PICS/{slot}.TGA"),
                            });
                            state.selected_menu_pic =
                                proj.branding.menu_pics.len().saturating_sub(1);
                        }
                    }
                }
            });
        if ui.button("Import PNG/TGA...").clicked() {
            state.pending_menu_pic_slot = proj
                .branding
                .menu_pics
                .get(state.selected_menu_pic)
                .map(|s| s.slot_name.clone());
            actions.push(Action::Pick(
                Intent::CreatorImportMenuPic,
                Spec::new(Want::File).filter("Image (PNG/TGA)", &["png", "tga", "PNG", "TGA"]),
            ));
        }
        if !proj.branding.menu_pics.is_empty() && ui.button("Delete").clicked() {
            let idx = state
                .selected_menu_pic
                .min(proj.branding.menu_pics.len() - 1);
            proj.branding.menu_pics.remove(idx);
            state.selected_menu_pic = state
                .selected_menu_pic
                .min(proj.branding.menu_pics.len().saturating_sub(1));
        }
    });

    ui.add_space(4.0);
    if proj.branding.menu_pics.is_empty() {
        ui.label(
            RichText::new("No menu pictures configured. Add a slot or import a PNG/TGA.")
                .color(theme::dim()),
        );
        return;
    }

    let sel = state
        .selected_menu_pic
        .min(proj.branding.menu_pics.len() - 1);
    state.selected_menu_pic = sel;
    ui.horizontal_wrapped(|ui| {
        for (i, slot) in proj.branding.menu_pics.iter().enumerate() {
            let label = if slot.slot_name.is_empty() {
                format!("#{}", i + 1)
            } else {
                slot.slot_name.clone()
            };
            if ui.selectable_label(i == sel, label).clicked() {
                state.selected_menu_pic = i;
            }
        }
    });
    ui.add_space(4.0);

    let slot = &mut proj.branding.menu_pics[state.selected_menu_pic];
    crate::app::panel(ui, |ui| {
        egui::Grid::new("creator-menu-pic-grid")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Slot name:");
                ui.add(egui::TextEdit::singleline(&mut slot.slot_name).desired_width(180.0));
                ui.end_row();

                ui.label("Project path:");
                ui.add(egui::TextEdit::singleline(&mut slot.rel_path).desired_width(300.0));
                ui.end_row();
            });
        ui.add_space(4.0);
        ui.label(
            RichText::new("Imported PNG/TGA files are converted to vanilla 16-bit RGB555 TGA with opaque-black colorkey protection.")
                .color(theme::dim())
                .small(),
        );
    });
}

fn menu_texts_tab(state: &mut State, ui: &mut egui::Ui) {
    let Some(proj) = &mut state.project else {
        return;
    };

    ui.horizontal_wrapped(|ui| {
        if ui.button("+ Add Description").clicked() {
            let n = proj.branding.menu_texts.len() + 1;
            proj.branding.menu_texts.push(MenuTextEntry {
                rel_path: format!("HUNTDAT/MENU/TXT/DESC{n}.TXT"),
                content: String::new(),
            });
            state.selected_menu_text = proj.branding.menu_texts.len().saturating_sub(1);
        }
        if !proj.branding.menu_texts.is_empty() && ui.button("Delete").clicked() {
            let idx = state
                .selected_menu_text
                .min(proj.branding.menu_texts.len() - 1);
            proj.branding.menu_texts.remove(idx);
            state.selected_menu_text = state
                .selected_menu_text
                .min(proj.branding.menu_texts.len().saturating_sub(1));
        }
    });

    ui.add_space(4.0);
    if proj.branding.menu_texts.is_empty() {
        ui.label(RichText::new("No menu description files configured.").color(theme::dim()));
        return;
    }

    let sel = state
        .selected_menu_text
        .min(proj.branding.menu_texts.len() - 1);
    state.selected_menu_text = sel;
    ui.horizontal_wrapped(|ui| {
        for (i, entry) in proj.branding.menu_texts.iter().enumerate() {
            let label = entry
                .rel_path
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or("text");
            if ui.selectable_label(i == sel, label).clicked() {
                state.selected_menu_text = i;
            }
        }
    });
    ui.add_space(4.0);

    let entry = &mut proj.branding.menu_texts[state.selected_menu_text];
    crate::app::panel(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("Path:");
            ui.add(egui::TextEdit::singleline(&mut entry.rel_path).desired_width(320.0));
        });
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::multiline(&mut entry.content)
                .desired_rows(10)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace),
        );
    });
}

fn menu_sounds_tab(state: &mut State, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let Some(proj) = &mut state.project else {
        return;
    };

    ui.horizontal_wrapped(|ui| {
        if ui.button("+ Add Slot").clicked() {
            let n = proj.branding.menu_sounds.len() + 1;
            let slot = format!("SND{n}");
            proj.branding.menu_sounds.push(MenuSoundSlot {
                rel_path: format!("HUNTDAT/SOUNDFX/{slot}.WAV"),
                slot_name: slot,
            });
            state.selected_menu_sound = proj.branding.menu_sounds.len().saturating_sub(1);
        }
        egui::ComboBox::from_id_salt("creator-common-menu-sound")
            .selected_text("Quick-add slot...")
            .show_ui(ui, |ui| {
                for &slot in COMMON_MENU_SOUNDS {
                    if ui.selectable_label(false, slot).clicked() {
                        if let Some(pos) = proj
                            .branding
                            .menu_sounds
                            .iter()
                            .position(|s| s.slot_name.eq_ignore_ascii_case(slot))
                        {
                            state.selected_menu_sound = pos;
                        } else {
                            proj.branding.menu_sounds.push(MenuSoundSlot {
                                slot_name: slot.to_string(),
                                rel_path: format!("HUNTDAT/SOUNDFX/{slot}.WAV"),
                            });
                            state.selected_menu_sound =
                                proj.branding.menu_sounds.len().saturating_sub(1);
                        }
                    }
                }
            });
        if ui.button("Import WAV...").clicked() {
            state.pending_menu_sound_slot = proj
                .branding
                .menu_sounds
                .get(state.selected_menu_sound)
                .map(|s| s.slot_name.clone());
            actions.push(Action::Pick(
                Intent::CreatorImportMenuSound,
                Spec::new(Want::File).filter("WAV audio", &["wav", "WAV"]),
            ));
        }
        if !proj.branding.menu_sounds.is_empty() && ui.button("Delete").clicked() {
            let idx = state
                .selected_menu_sound
                .min(proj.branding.menu_sounds.len() - 1);
            proj.branding.menu_sounds.remove(idx);
            state.selected_menu_sound = state
                .selected_menu_sound
                .min(proj.branding.menu_sounds.len().saturating_sub(1));
        }
    });

    ui.add_space(4.0);
    if proj.branding.menu_sounds.is_empty() {
        ui.label(
            RichText::new("No menu sounds configured. Add a slot or import a WAV file.")
                .color(theme::dim()),
        );
        return;
    }

    let sel = state
        .selected_menu_sound
        .min(proj.branding.menu_sounds.len() - 1);
    state.selected_menu_sound = sel;
    ui.horizontal_wrapped(|ui| {
        for (i, slot) in proj.branding.menu_sounds.iter().enumerate() {
            let label = if slot.slot_name.is_empty() {
                format!("#{}", i + 1)
            } else {
                slot.slot_name.clone()
            };
            if ui.selectable_label(i == sel, label).clicked() {
                state.selected_menu_sound = i;
            }
        }
    });
    ui.add_space(4.0);

    let slot = &mut proj.branding.menu_sounds[state.selected_menu_sound];
    crate::app::panel(ui, |ui| {
        egui::Grid::new("creator-menu-sound-grid")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Slot name:");
                ui.add(egui::TextEdit::singleline(&mut slot.slot_name).desired_width(180.0));
                ui.end_row();

                ui.label("Project path:");
                ui.add(egui::TextEdit::singleline(&mut slot.rel_path).desired_width(300.0));
                ui.end_row();
            });
        ui.add_space(4.0);
        ui.label(
            RichText::new("Imported WAV files are automatically resampled to vanilla 22050 Hz mono 16-bit PCM.")
                .color(theme::dim())
                .small(),
        );
    });
}

fn theme_tab(state: &mut State, ui: &mut egui::Ui) {
    let Some(proj) = &mut state.project else {
        return;
    };

    crate::app::panel(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("C2RS Theme (theme.toml)")
                    .color(theme::section())
                    .strong(),
            );
            if ui.button("Load Starter Template").clicked() {
                proj.branding.theme_toml = Some(TEMPLATE_THEME_TOML.to_string());
            }
            if proj.branding.theme_toml.is_some() && ui.button("Clear Theme").clicked() {
                proj.branding.theme_toml = None;
            }
        });
        ui.add_space(4.0);
        match &mut proj.branding.theme_toml {
            Some(text) => {
                ui.add(
                    egui::TextEdit::multiline(text)
                        .desired_rows(12)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                );
            }
            None => {
                ui.label(
                    RichText::new("No custom theme.toml configured. Click \"Load Starter Template\" to create one.")
                        .color(theme::dim()),
                );
            }
        }
    });
}
