//! Unit and headless egui tests for the Creator Suite UI state and gating logic.

use std::path::PathBuf;

use c2_formats::car::{Animation, Car, ANIFX_SLOTS};
use c2_formats::model::{face_flags, Face, Mesh, Vertex, TEXTURE_WIDTH};
use c2_mods::creator::branding::{
    MenuPicSlot, MenuSoundSlot, MenuTextEntry, TEMPLATE_BEHAVIOR_TXT, TEMPLATE_FLEE_TXT,
    TEMPLATE_MAP_RULES_TXT, TEMPLATE_PREDATION_TXT, TEMPLATE_RULES_TXT, TEMPLATE_THEME_TOML,
};
use c2_mods::creator::export::ExportTarget;
use c2_mods::creator::tables::{
    AreaEntry, PackGroupEntry, RegionEntry, SnowEntry, SpawnGroupEntry, SpawnLinkEntry,
    SurvivalSpotEntry, TrophySpotEntry,
};
use c2_mods::creator::{AnimalEntry, CreatorProject, WeaponEntry};
use eframe::egui;

use super::car_view::{PaintTool, Workshop};
use super::import_wizard::{confirm_import, DinoCategory, ImportKind, ImportWizard};
use super::limits_ui::{
    car_mesh_color, car_slot_color, count_color, MAX_ANIMS, MEE_MAX_ANIMALS, MEE_MAX_WEAPONS,
    VANILLA_MAX_ANIMALS, VANILLA_MAX_VERTS, VANILLA_MAX_WEAPONS,
};
use super::{AreasTab, BrandingTab, EditorStep, Screen, SidecarTab, State, StatsTab};
use crate::app::{home_tabs, Tab};
use crate::{theme, Mode};

fn sample_car() -> Car {
    Car {
        name_raw: [0; 32],
        mesh: Mesh {
            vertices: vec![
                Vertex {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    owner: 0,
                    hide: 0,
                },
                Vertex {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                    owner: 0,
                    hide: 0,
                },
                Vertex {
                    x: 0.0,
                    y: 1.0,
                    z: 0.0,
                    owner: 0,
                    hide: 0,
                },
            ],
            faces: vec![Face {
                v: [0, 1, 2],
                tu: [0, 128, 255],
                tv: [0, 0, 255],
                flags: 0,
                dmask: 0,
                distant: 0,
                next: 0,
                group: 0,
                reserved: [0; 12],
            }],
            texture: vec![0x7fff; TEXTURE_WIDTH * 2],
        },
        animations: vec![Animation {
            name_raw: *b"Walk\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
            kps: 10,
            frames: 1,
            data: vec![0; 9],
        }],
        sounds: Vec::new(),
        anim_sounds: Some([-1; ANIFX_SLOTS]),
        trailing: Vec::new(),
    }
}

#[test]
fn home_tabs_include_creator_on_desktop_and_phone() {
    let full = home_tabs(Mode::Full);
    assert!(full
        .iter()
        .any(|(t, name)| *t == Tab::Creator && *name == "Creator"));
    assert!(full.iter().any(|(t, _)| *t == Tab::Batch));

    let phone = home_tabs(Mode::Phone);
    assert!(phone
        .iter()
        .any(|(t, name)| *t == Tab::Creator && *name == "Creator"));
    assert!(!phone.iter().any(|(t, _)| *t == Tab::Batch));
}

#[test]
fn new_addon_project_add_entries_and_refresh_report() {
    let t = crate::publish::tests::Temp::new();
    let mut state = State {
        new_name: "Test Mod".into(),
        new_id: "test-mod".into(),
        ..Default::default()
    };
    let mut actions = Vec::new();
    state.on_new_project_dir(t.0.clone(), &mut actions);
    assert_eq!(state.screen, Screen::Editor);
    let Some(proj) = &mut state.project else {
        panic!("expected project to be created");
    };
    proj.animals.push(AnimalEntry {
        name: "Raptor X".into(),
        ..Default::default()
    });
    proj.weapons.push(WeaponEntry {
        name: "Dart Gun".into(),
        ..Default::default()
    });
    state.export_target = ExportTarget::C2rsAddonFolder;
    state.refresh_report();
    assert!(state.export_report.is_some());
    assert_eq!(
        state.export_report.as_ref().map(|r| r.target),
        Some(ExportTarget::C2rsAddonFolder)
    );

    // Confirm CreatorProject::open round-trips cleanly.
    if let Some(p) = &state.project {
        assert!(p.save().is_ok());
        let reopened = CreatorProject::open(&p.root);
        assert!(reopened.is_ok());
    }
}

#[test]
fn car_workshop_gates_editing_on_phone_and_supports_undo_on_desktop() {
    assert!(Workshop::allows_editing(Mode::Full));
    assert!(!Workshop::allows_editing(Mode::Phone));

    let mut car = sample_car();
    let mut ws = Workshop::default();
    ws.tool = PaintTool::PaintMortal;

    // Phone must refuse painting.
    assert!(!ws.apply_paint(&mut car, 0, Mode::Phone));
    assert_eq!(car.mesh.faces[0].flags, 0);

    // Desktop toggles flag and undo restores it.
    assert!(ws.apply_paint(&mut car, 0, Mode::Full));
    assert_eq!(
        car.mesh.faces[0].flags & face_flags::MORTAL,
        face_flags::MORTAL
    );
    assert!(ws.undo_paint(&mut car));
    assert_eq!(car.mesh.faces[0].flags, 0);
}

fn render_creator_page(state: &mut State, mode: Mode, recent: &[PathBuf]) -> egui::FullOutput {
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        let _ = state.ui(ui, mode, recent, None);
    });
    out.textures_delta.clear();
    out
}

fn output_contains_text(out: &egui::FullOutput, needle: &str) -> bool {
    out.shapes.iter().any(|cs| match &cs.shape {
        egui::Shape::Text(t) => t.galley.job.text.contains(needle),
        _ => false,
    })
}

fn populated_fc_project(root: PathBuf) -> CreatorProject {
    let mut proj = CreatorProject::new_full_conversion(root, "fc-test", "FC Test");
    proj.animals.push(AnimalEntry {
        name: "T-Rex".into(),
        file: "TREX.CAR".into(),
        ..Default::default()
    });
    proj.weapons.push(WeaponEntry {
        name: "Rifle".into(),
        file: "WEAPONS/RIFLE.CAR".into(),
        ..Default::default()
    });
    proj.areas.push(AreaEntry {
        name: "Glacier Ridge".into(),
        mapfile: "AREAS/GLACIER.MAP".into(),
        rscfile: "AREAS/GLACIER.RSC".into(),
        pic: "MENU/PICS/GLACIER.TGA".into(),
        text: "MENU/TXT/GLACIER.TXT".into(),
        price: 150,
        rank: 2,
        snow: true,
        snow_fx: Some(SnowEntry::default()),
        survival: Some(SurvivalSpotEntry::default()),
    });
    proj.spawn_groups.push(SpawnGroupEntry {
        name: "Raptor Pack".into(),
        min: 1,
        max: 4,
        rate: 1.5,
        regions: vec![RegionEntry {
            xmin: 10,
            xmax: 50,
            ymin: 10,
            ymax: 50,
        }],
        avoid: vec![RegionEntry {
            xmin: 20,
            xmax: 30,
            ymin: 20,
            ymax: 30,
        }],
        ..Default::default()
    });
    proj.pack_groups.push(PackGroupEntry {
        name: "Main Pack".into(),
        min: 1,
        max: 3,
        density: 1.0,
        spawn: vec![SpawnLinkEntry {
            group: 0,
            ratio: 0.75,
        }],
    });
    proj.trophy_spots.push(TrophySpotEntry {
        group: Some(0),
        pos: 1,
        alpha: 45.0,
        offset: [10, 20, 30],
        scale: [100, 100, 100],
        plaque: [1, 2, 3],
        anim: 0,
        play: true,
        ..Default::default()
    });
    proj.branding.menu_pics.push(MenuPicSlot {
        slot_name: "MAIN".into(),
        rel_path: "HUNTDAT/MENU/PICS/MAIN.TGA".into(),
    });
    proj.branding.menu_texts.push(MenuTextEntry {
        rel_path: "HUNTDAT/MENU/TXT/DESC1.TXT".into(),
        content: "Glacier Ridge description.".into(),
    });
    proj.branding.menu_sounds.push(MenuSoundSlot {
        slot_name: "BUTTON".into(),
        rel_path: "HUNTDAT/SOUNDFX/BUTTON.WAV".into(),
    });
    proj.branding.theme_toml = Some(TEMPLATE_THEME_TOML.to_string());
    proj.sidecars.rules_txt = TEMPLATE_RULES_TXT.to_string();
    proj.sidecars.behavior_txt = TEMPLATE_BEHAVIOR_TXT.to_string();
    proj.sidecars.predation_txt = TEMPLATE_PREDATION_TXT.to_string();
    proj.sidecars.flee_txt = TEMPLATE_FLEE_TXT.to_string();
    proj.sidecars.map_rules_txt = TEMPLATE_MAP_RULES_TXT.to_string();
    proj
}

#[test]
fn hub_renders_cards_and_transitions_with_editor() {
    let t = crate::publish::tests::Temp::new();
    let proj_dir = t.0.join("fc-proj");
    let proj = populated_fc_project(proj_dir.clone());
    assert!(proj.save().is_ok());

    let mut state = State::default();
    assert_eq!(state.screen, Screen::Hub);

    // Hub renders project card name, badge, dino/weapon counts, Open, and + New Project.
    let out = render_creator_page(&mut state, Mode::Full, std::slice::from_ref(&proj_dir));
    assert!(output_contains_text(&out, "FC Test"));
    assert!(output_contains_text(&out, "Full Conversion"));
    assert!(output_contains_text(&out, "1 dino · 1 weapon"));
    assert!(output_contains_text(&out, "Open"));
    assert!(output_contains_text(&out, "+ New Project"));

    // Opening enters Editor immediately.
    let mut actions = Vec::new();
    state.on_open_project(proj_dir.clone(), &mut actions);
    assert_eq!(state.screen, Screen::Editor);
    assert_eq!(state.editor_step, EditorStep::ModelLook);

    let editor_out = render_creator_page(&mut state, Mode::Full, std::slice::from_ref(&proj_dir));
    assert!(output_contains_text(&editor_out, "← Projects"));
    assert!(output_contains_text(&editor_out, "FC Test"));
    assert!(output_contains_text(&editor_out, "Full Conversion"));
}

#[test]
fn desktop_renders_areas_branding_and_rules_empty_and_populated() {
    let t = crate::publish::tests::Temp::new();
    let empty_proj = CreatorProject::new_full_conversion(t.0.join("empty"), "empty-fc", "Empty FC");
    let full_proj = populated_fc_project(t.0.join("full"));

    for proj in [empty_proj, full_proj] {
        let mut state = State {
            screen: Screen::Editor,
            editor_step: EditorStep::StatsBehavior,
            project: Some(proj),
            ..Default::default()
        };

        state.stats_tab = StatsTab::Areas;
        for tab in [
            AreasTab::Areas,
            AreasTab::Spawn,
            AreasTab::Pack,
            AreasTab::Trophy,
        ] {
            state.areas_tab = tab;
            let out = render_creator_page(&mut state, Mode::Full, &[]);
            assert!(output_contains_text(&out, "Areas & Tables"));
        }

        state.stats_tab = StatsTab::Branding;
        for tab in [
            BrandingTab::Prices,
            BrandingTab::MenuPics,
            BrandingTab::MenuTexts,
            BrandingTab::MenuSounds,
            BrandingTab::Theme,
        ] {
            state.branding_tab = tab;
            let out = render_creator_page(&mut state, Mode::Full, &[]);
            assert!(output_contains_text(&out, "Branding & Menu"));
        }

        state.stats_tab = StatsTab::Rules;
        for tab in [
            SidecarTab::Rules,
            SidecarTab::Behavior,
            SidecarTab::Predation,
            SidecarTab::Flee,
            SidecarTab::MapRules,
        ] {
            state.sidecar_tab = tab;
            let out = render_creator_page(&mut state, Mode::Full, &[]);
            assert!(output_contains_text(&out, "C2RS Sidecar Rules"));
            assert!(output_contains_text(&out, "C2RS-only"));
        }
    }
}

#[test]
fn phone_hides_areas_branding_and_rules_from_stats_tabs() {
    let t = crate::publish::tests::Temp::new();
    let mut state = State {
        screen: Screen::Editor,
        editor_step: EditorStep::StatsBehavior,
        stats_tab: StatsTab::Areas,
        project: Some(populated_fc_project(t.0.clone())),
        ..Default::default()
    };
    let out = render_creator_page(&mut state, Mode::Phone, &[]);
    assert_eq!(state.stats_tab, StatsTab::Dinosaurs);
    assert!(!output_contains_text(&out, "Areas & Tables"));
    assert!(!output_contains_text(&out, "Branding & Menu"));
    assert!(!output_contains_text(&out, "C2RS Rules"));
    assert!(output_contains_text(&out, "Dinosaurs"));
    assert!(output_contains_text(&out, "Weapons"));
}

#[test]
fn guided_four_step_flow_desktop_and_phone() {
    let t = crate::publish::tests::Temp::new();
    let mut step = EditorStep::ModelLook;
    assert_eq!(step.prev(), None);
    step = step.next().unwrap_or(step);
    assert_eq!(step, EditorStep::AnimsSounds);
    step = step.next().unwrap_or(step);
    assert_eq!(step, EditorStep::StatsBehavior);
    step = step.next().unwrap_or(step);
    assert_eq!(step, EditorStep::TestExport);
    assert_eq!(step.next(), None);
    step = step.prev().unwrap_or(step);
    assert_eq!(step, EditorStep::StatsBehavior);

    for mode in [Mode::Full, Mode::Phone] {
        let mut state = State {
            screen: Screen::Editor,
            project: Some(populated_fc_project(t.0.join("steps"))),
            car: Some(sample_car()),
            ..Default::default()
        };
        for s in EditorStep::ALL {
            state.editor_step = s;
            let expected_bleed = matches!(s, EditorStep::ModelLook | EditorStep::AnimsSounds);
            assert_eq!(state.wants_full_bleed(), expected_bleed);
            let out = render_creator_page(&mut state, mode, &[]);
            assert!(output_contains_text(&out, "1. Model & Look"));
            assert!(output_contains_text(&out, "2. Animations & Sounds"));
            assert!(output_contains_text(&out, "3. Stats & Behavior"));
            assert!(output_contains_text(&out, "4. Test & Export"));
            assert!(output_contains_text(&out, "← Back"));
            assert!(output_contains_text(&out, "Next →"));
        }
    }
}

#[test]
fn import_wizard_category_defaults_filtering_and_confirm() {
    let hunt = DinoCategory::Huntable.defaults("Raptor", "RAPTOR.CAR");
    assert_eq!(hunt.ai, 10);
    assert!(hunt.radar);
    assert_eq!(hunt.price, 100);
    assert_eq!(hunt.basescore, 100.0);
    assert_eq!(hunt.health, 100);
    assert!(hunt.fear_shot_hit);
    assert!(hunt.fear_shot_hear);
    assert!(!hunt.canswim);
    assert_eq!(hunt.water_level, 0);

    let amb = DinoCategory::Ambient.defaults("Moschops", "MOSCH.CAR");
    assert_eq!(amb.ai, 1);
    assert!(!amb.radar);
    assert_eq!(amb.price, 0);
    assert_eq!(amb.basescore, 0.0);
    assert_eq!(amb.health, 40);
    assert_eq!(amb.aggress, 0);
    assert!(amb.fear_shot_hit);
    assert!(amb.fear_shot_hear);

    let aqua = DinoCategory::Aquatic.defaults("Kronosaurus", "KRONO.CAR");
    assert_eq!(aqua.ai, 10);
    assert!(aqua.canswim);
    assert!((aqua.swmspd - 1.2).abs() < 1e-5);
    assert_eq!(aqua.water_level, 32);
    assert!(aqua.radar);
    assert_eq!(aqua.price, 150);
    assert_eq!(aqua.basescore, 150.0);

    let unlic = DinoCategory::Unlicensed.defaults("Carno", "CARNO.CAR");
    assert_eq!(unlic.ai, 10);
    assert_eq!(unlic.price, 0);
    assert_eq!(unlic.rank, 0);
    assert_eq!(unlic.call_no, -1);
    assert!(unlic.radar);
    assert_eq!(unlic.basescore, 50.0);

    // Preset filtering rules.
    assert!(DinoCategory::Ambient.matches_preset(&amb));
    assert!(!DinoCategory::Ambient.matches_preset(&hunt));
    assert!(DinoCategory::Aquatic.matches_preset(&aqua));
    assert!(!DinoCategory::Aquatic.matches_preset(&hunt));
    assert!(DinoCategory::Unlicensed.matches_preset(&unlic));
    assert!(!DinoCategory::Unlicensed.matches_preset(&hunt));
    assert!(DinoCategory::Huntable.matches_preset(&hunt));
    assert!(!DinoCategory::Huntable.matches_preset(&amb));

    // Confirm import writes .CAR directly and registers entries.
    let t = crate::publish::tests::Temp::new();
    let proj = CreatorProject::new_addon(t.0.clone(), "imp-mod", "Imp Mod");
    let mut state = State {
        project: Some(proj),
        ..Default::default()
    };
    let mut actions = Vec::new();
    let mut wiz = ImportWizard::new(PathBuf::from("/tmp/mega_raptor.glb"), sample_car());
    wiz.kind = ImportKind::Dinosaur;
    wiz.category = DinoCategory::Aquatic;
    wiz.entry_name = "Mega Raptor".into();
    wiz.stem = "MEGA_RAPTOR".into();
    confirm_import(&mut state, wiz, &mut actions);
    assert!(t.0.join("HUNTDAT/MEGA_RAPTOR.CAR").is_file());
    assert_eq!(state.screen, Screen::Editor);
    assert_eq!(state.editor_step, EditorStep::ModelLook);
    assert_eq!(state.selected_animal, 0);
    if let Some(p) = &state.project {
        assert_eq!(p.animals.len(), 1);
        assert_eq!(p.animals[0].file, "MEGA_RAPTOR.CAR");
        assert!(p.animals[0].canswim);
    } else {
        panic!("expected project");
    }

    let mut ww = ImportWizard::new(PathBuf::from("/tmp/blaster.glb"), sample_car());
    ww.kind = ImportKind::Weapon;
    ww.entry_name = "Blaster".into();
    ww.stem = "BLASTER".into();
    confirm_import(&mut state, ww, &mut actions);
    assert!(t.0.join("HUNTDAT/WEAPONS/BLASTER.CAR").is_file());
    assert_eq!(state.selected_weapon, 0);
    if let Some(p) = &state.project {
        assert_eq!(p.weapons.len(), 1);
        assert_eq!(p.weapons[0].file, "WEAPONS/BLASTER.CAR");
    } else {
        panic!("expected project");
    }
}

#[test]
fn full_conversion_limit_counter_colors_and_labels() {
    assert_eq!(
        count_color(VANILLA_MAX_ANIMALS, VANILLA_MAX_ANIMALS, MEE_MAX_ANIMALS),
        theme::dim()
    );
    assert_eq!(
        count_color(
            VANILLA_MAX_ANIMALS + 1,
            VANILLA_MAX_ANIMALS,
            MEE_MAX_ANIMALS
        ),
        theme::warn()
    );
    assert_eq!(
        count_color(MEE_MAX_ANIMALS + 1, VANILLA_MAX_ANIMALS, MEE_MAX_ANIMALS),
        theme::red()
    );

    assert_eq!(
        count_color(VANILLA_MAX_WEAPONS, VANILLA_MAX_WEAPONS, MEE_MAX_WEAPONS),
        theme::dim()
    );
    assert_eq!(
        count_color(
            VANILLA_MAX_WEAPONS + 1,
            VANILLA_MAX_WEAPONS,
            MEE_MAX_WEAPONS
        ),
        theme::warn()
    );
    assert_eq!(
        count_color(MEE_MAX_WEAPONS + 1, VANILLA_MAX_WEAPONS, MEE_MAX_WEAPONS),
        theme::red()
    );

    assert_eq!(car_mesh_color(VANILLA_MAX_VERTS), theme::dim());
    assert_eq!(car_mesh_color(VANILLA_MAX_VERTS + 1), theme::warn());
    assert_eq!(car_slot_color(MAX_ANIMS), theme::dim());
    assert_eq!(car_slot_color(MAX_ANIMS + 1), theme::red());

    let t = crate::publish::tests::Temp::new();
    let mut state = State {
        screen: Screen::Editor,
        editor_step: EditorStep::StatsBehavior,
        stats_tab: StatsTab::Dinosaurs,
        project: Some(populated_fc_project(t.0.clone())),
        car: Some(sample_car()),
        ..Default::default()
    };
    let out_d = render_creator_page(&mut state, Mode::Full, &[]);
    assert!(output_contains_text(
        &out_d,
        "Vanilla: 1/32 | MEE: 1/128 | C2RS: ∞"
    ));

    state.stats_tab = StatsTab::Weapons;
    let out_w = render_creator_page(&mut state, Mode::Full, &[]);
    assert!(output_contains_text(
        &out_w,
        "Vanilla: 1/8 | MEE: 1/10 | C2RS: ∞"
    ));

    state.editor_step = EditorStep::ModelLook;
    let out_c = render_creator_page(&mut state, Mode::Full, &[]);
    assert!(output_contains_text(&out_c, "3/1024 V"));
    assert!(output_contains_text(&out_c, "1/1024 F"));
    assert!(output_contains_text(&out_c, "1/64 A"));
    assert!(output_contains_text(&out_c, "0/64 S"));
}

#[test]
fn hub_import_existing_mod_modal_and_finish_opens_editor() {
    let t = crate::publish::tests::Temp::new();
    let src = t.0.join("sample_mod");
    let dst = t.0.join("imported_workspace");
    assert!(std::fs::create_dir_all(src.join("HUNTDAT")).is_ok());
    assert!(std::fs::write(
        src.join("mod.toml"),
        "[mod]\nid = \"hub-mod\"\nname = \"Hub Mod\"\nversion = \"1.0.0\"\n"
    )
    .is_ok());
    assert!(std::fs::write(
        src.join("HUNTDAT/_RES.TXT"),
        "characters {\n {\n  name = 'HubDino'\n  file = 'hubdino.car'\n  ai = 10\n }\n}\n.\n"
    )
    .is_ok());
    let car_bytes = c2_formats::car::write(&sample_car());
    assert!(std::fs::write(src.join("HUNTDAT/hubdino.car"), &car_bytes).is_ok());

    let mut state = State::default();
    let hub_out = render_creator_page(&mut state, Mode::Full, &[]);
    assert!(output_contains_text(&hub_out, "Import Existing Mod..."));
    assert!(output_contains_text(&hub_out, "Import Folder..."));
    assert!(output_contains_text(&hub_out, "Import .zip..."));

    let mut actions = Vec::new();
    state.on_import_mod_source(src.clone(), None, &mut actions);
    assert!(state.mod_import_dialog.is_some());
    if let Some(d) = &mut state.mod_import_dialog {
        assert_eq!(d.name, "Hub Mod");
        assert_eq!(d.id, "hub-mod");
        d.dest_dir = dst.clone();
        d.dest_text = dst.display().to_string();
    }

    // Modal renders cleanly in headless egui (anchored windows paint on frame 2).
    let ctx = egui::Context::default();
    let mut modal_out = egui::FullOutput::default();
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        modal_out = ctx.run_ui(input, |ui| {
            let _ = state.ui(ui, Mode::Full, &[], None);
        });
        modal_out.textures_delta.clear();
    }
    assert!(output_contains_text(&modal_out, "Import Existing Mod"));
    assert!(output_contains_text(&modal_out, "Project name:"));
    assert!(output_contains_text(&modal_out, "Import Mod"));

    // Confirm modal -> ImportExistingMod action -> execute -> finish opens Screen::Editor.
    let dialog = state.mod_import_dialog.take();
    assert!(dialog.is_some());
    if let Some(d) = dialog {
        let action = super::home::confirm_mod_import(d, None);
        if let super::Action::ImportExistingMod { source, dest, opts } = action {
            let res = c2_mods::creator::import::import_mod(&source, &dest, &opts);
            assert!(res.is_ok(), "{res:?}");
            if let Ok((proj, report)) = res {
                let mut finish_actions = Vec::new();
                state.on_mod_import_finished(proj, report, &mut finish_actions);
                assert_eq!(state.screen, Screen::Editor);
                assert!(state.last_import_report.is_some());
                assert!(finish_actions
                    .iter()
                    .any(|a| matches!(a, super::Action::RecentAdd(p) if p == &dst)));
                let ed_out =
                    render_creator_page(&mut state, Mode::Full, std::slice::from_ref(&dst));
                assert!(output_contains_text(&ed_out, "Imported Add-on:"));
            }
        } else {
            panic!("expected Action::ImportExistingMod");
        }
    }
}
