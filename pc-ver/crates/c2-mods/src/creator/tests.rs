use std::path::{Path, PathBuf};

use c2_formats::car::{Animation, Car, Sound, ANIFX_SLOTS};
use c2_formats::menu_txt::{parse_c2map, MenuData};
use c2_formats::model::{face_flags, Face, Mesh, Vertex, TEXTURE_WIDTH};
use c2_formats::res_txt::ResTxt;
use c2_formats::{car, gltf, tga, wav};

use super::branding::{
    import_audio_as_vanilla_wav, import_image_as_tga, BrandingConfig, C2rsSidecars, MenuPicSlot,
    MenuSoundSlot, MenuTextEntry, TEMPLATE_RULES_TXT, TEMPLATE_THEME_TOML,
};
use super::export::{export_project, validate_project, ExportTarget, Severity};
use super::presets::{clone_animal_into_project, clone_weapon_into_project, load_base_presets};
use super::tables::{
    AccessoriesConfig, AreaEntry, PackGroupEntry, PricesConfig, RegionEntry, SnowEntry,
    SpawnGroupEntry, SpawnLinkEntry, SurvivalSpotEntry, TrophySpotEntry,
};
use super::{AnimalEntry, CreatorProject, ProjectKind, WeaponEntry};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("c2_mods_creator_{tag}_{nanos}"));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn make_car(verts: usize, faces: usize, mortal: bool, kps: i32) -> Car {
    let vertices: Vec<Vertex> = (0..verts)
        .map(|i| Vertex {
            x: i as f32,
            y: (i % 3) as f32,
            z: 0.0,
            owner: 0,
            hide: 0,
        })
        .collect();
    let flags = if mortal { face_flags::MORTAL } else { 0 };
    let face_list: Vec<Face> = (0..faces)
        .map(|_| Face {
            v: [
                0,
                1.min(verts.saturating_sub(1)) as i32,
                2.min(verts.saturating_sub(1)) as i32,
            ],
            tu: [0, 32, 0],
            tv: [0, 0, 32],
            flags,
            dmask: 0,
            distant: 0,
            next: 0,
            group: 0,
            reserved: [0; 12],
        })
        .collect();
    let mut name_raw = [0u8; 32];
    name_raw[..4].copy_from_slice(b"Test");
    let mut anim_name = [0u8; 32];
    anim_name[..4].copy_from_slice(b"Idle");
    Car {
        name_raw,
        mesh: Mesh {
            vertices,
            faces: face_list,
            texture: vec![0x7C00u16; TEXTURE_WIDTH * 8],
        },
        animations: vec![Animation {
            name_raw: anim_name,
            kps,
            frames: 1,
            data: vec![0i16; verts * 3],
        }],
        sounds: vec![Sound {
            name_raw: [0u8; 32],
            pcm: vec![0u8; 8],
        }],
        anim_sounds: Some([-1; ANIFX_SLOTS]),
        trailing: Vec::new(),
    }
}

fn assert_no_symlinks(dir: &Path) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            if let Ok(meta) = std::fs::symlink_metadata(&path) {
                assert!(
                    !meta.file_type().is_symlink(),
                    "unexpected symlink: {}",
                    path.display()
                );
                if meta.is_dir() {
                    assert_no_symlinks(&path);
                }
            }
        }
    }
}

#[test]
fn save_and_open_addon_round_trip() {
    let dir = temp_dir("addon_rt");
    let mut proj = CreatorProject::new_addon(dir.clone(), "my-raptor", "My Raptor Pack");
    proj.author = "Alice".into();
    proj.animals.push(AnimalEntry {
        name: "Swift Raptor".into(),
        file: "swiftrap.car".into(),
        ai: 10,
        price: 50,
        dash: true,
        hp_a: 10,
        ..Default::default()
    });
    proj.weapons.push(WeaponEntry {
        name: "Heavy Rifle".into(),
        file: "WEAPONS/heavy.car".into(),
        price: 75,
        land_power: 4.5,
        aqua_power: 1.5,
        ..Default::default()
    });
    assert!(proj.save().is_ok());
    assert!(dir.join("creator.toml").is_file());
    assert!(dir.join("mod.toml").is_file());
    assert!(dir.join("HUNTDAT/_RES.TXT").is_file());

    let reopened = CreatorProject::open(&dir);
    assert!(reopened.is_ok(), "{reopened:?}");
    if let Ok(r) = reopened {
        assert_eq!(r.kind, ProjectKind::Addon);
        assert_eq!(r.id, "my-raptor");
        assert_eq!(r.author, "Alice");
        assert_eq!(r.animals.len(), 1);
        assert_eq!(r.animals[0].name, "Swift Raptor");
        assert!(r.animals[0].dash);
        assert_eq!(r.weapons.len(), 1);
        assert_eq!(r.weapons[0].name, "Heavy Rifle");
        assert_eq!(r.weapons[0].aqua_power, 1.5);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_and_open_full_conversion_and_single_car() {
    let dir = temp_dir("fc_rt");
    let mut proj = CreatorProject::new_full_conversion(dir.clone(), "fc-mod", "Full Conv");
    proj.animals.push(AnimalEntry {
        name: "Titan".into(),
        file: "titan.car".into(),
        ai: 18,
        ..Default::default()
    });
    assert!(proj.save().is_ok());
    assert!(!dir.join("mod.toml").exists());

    let opened = CreatorProject::open(&dir);
    assert!(opened.is_ok());
    if let Ok(p) = opened {
        assert_eq!(p.kind, ProjectKind::FullConversion);
        assert_eq!(p.id, "fc-mod");
    }

    // Open a standalone .CAR file directly.
    let car_path = dir.join("HUNTDAT/titan.car");
    let car_bytes = car::write(&make_car(3, 1, true, 10));
    assert!(std::fs::write(&car_path, car_bytes).is_ok());
    let from_car = CreatorProject::open(&car_path);
    assert!(from_car.is_ok());
    if let Ok(p) = from_car {
        assert_eq!(p.kind, ProjectKind::Addon);
        assert_eq!(p.active_car_path(), Some(car_path));
    }

    // Open from HUNTDAT/_RES.TXT only (no creator.toml).
    let _ = std::fs::remove_file(dir.join("creator.toml"));
    let from_res = CreatorProject::open(&dir);
    assert!(from_res.is_ok());
    if let Ok(p) = from_res {
        assert_eq!(p.kind, ProjectKind::FullConversion);
        assert_eq!(p.animals.len(), 1);
        assert_eq!(p.animals[0].name, "Titan");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn validate_limits_for_vanilla_mee_and_c2rs() {
    let dir = temp_dir("validate");
    let huntdat = dir.join("HUNTDAT");
    assert!(std::fs::create_dir_all(&huntdat).is_ok());

    let mut proj = CreatorProject::new_addon(dir.clone(), "limit-test", "Limit Test");
    // 33 animals, 11 weapons.
    for i in 0..33 {
        proj.animals.push(AnimalEntry {
            name: format!("Dino{i}"),
            file: if i == 0 {
                "big.car".into()
            } else {
                String::new()
            },
            ai: 10,
            dash: true,
            ..Default::default()
        });
    }
    for i in 0..11 {
        proj.weapons.push(WeaponEntry {
            name: format!("Gun{i}"),
            ..Default::default()
        });
    }
    // High-poly .CAR (1100 verts, > 1024).
    let big_car = car::write(&make_car(1100, 1, false, 10));
    assert!(std::fs::write(huntdat.join("big.car"), big_car).is_ok());

    let vanilla = validate_project(&proj, ExportTarget::HuntdatVanillaC2);
    assert!(!vanilla.is_ok());
    assert!(vanilla
        .issues
        .iter()
        .any(|i| i.code == "vanilla_verts" && i.severity == Severity::Error));
    assert!(vanilla
        .issues
        .iter()
        .any(|i| i.code == "vanilla_animals" && i.severity == Severity::Error));
    assert!(vanilla
        .issues
        .iter()
        .any(|i| i.code == "vanilla_weapons" && i.severity == Severity::Error));
    assert!(vanilla
        .issues
        .iter()
        .any(|i| i.code == "mee_keys_stripped" && i.severity == Severity::Warning));
    assert!(vanilla
        .issues
        .iter()
        .any(|i| i.code == "missing_mortal_flag" && i.severity == Severity::Warning));

    let mee = validate_project(&proj, ExportTarget::HuntdatMee);
    assert!(!mee.is_ok());
    assert!(!mee.issues.iter().any(|i| i.code == "vanilla_verts"));
    assert!(mee
        .issues
        .iter()
        .any(|i| i.code == "mee_weapons" && i.severity == Severity::Error));

    let c2rs = validate_project(&proj, ExportTarget::HuntdatC2rs);
    assert!(c2rs.is_ok());
    assert!(c2rs.warnings() >= 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_folder_zip_mee_and_vanilla() {
    let dir = temp_dir("export");
    let huntdat = dir.join("HUNTDAT");
    assert!(std::fs::create_dir_all(huntdat.join("C2RS")).is_ok());

    let mut proj = CreatorProject::new_addon(dir.clone(), "exp-mod", "Export Mod");
    proj.animals.push(AnimalEntry {
        name: "Export Dino".into(),
        file: "exp.car".into(),
        ai: 10,
        dash: true,
        hp_a: 25,
        ..Default::default()
    });
    assert!(proj.save().is_ok());

    // Sidecar files that must be stripped on MEE and Vanilla exports.
    assert!(std::fs::write(huntdat.join("_RULES.TXT"), "rule = 1").is_ok());
    assert!(std::fs::write(huntdat.join("C2RS/extra.txt"), "hi").is_ok());
    assert!(std::fs::write(huntdat.join("custom.obx"), "obx").is_ok());

    // Non-vanilla WAV (44100 Hz stereo 16-bit PCM).
    let stereo_pcm: Vec<u8> = (0..441)
        .flat_map(|i| {
            let s = ((i * 50) as i16).to_le_bytes();
            [s[0], s[1], s[0], s[1]]
        })
        .collect();
    let wav_44k = wav::write(
        &stereo_pcm,
        wav::WavFormat {
            tag: 1,
            channels: 2,
            sample_rate: 44_100,
            bits: 16,
        },
    );
    assert!(std::fs::write(huntdat.join("roar.wav"), wav_44k).is_ok());

    // .glb model that must convert to .car.
    let src_car = make_car(3, 1, true, 12);
    let glb = gltf::car_to_glb(&src_car, 1.0);
    assert!(glb.is_ok());
    if let Ok(bytes) = glb {
        assert!(std::fs::write(huntdat.join("statue.glb"), bytes).is_ok());
    }

    // 1. C2rsAddonFolder
    let addon_out = temp_dir("export_addon");
    let r = export_project(&proj, ExportTarget::C2rsAddonFolder, &addon_out, None);
    assert!(r.is_ok(), "{r:?}");
    assert!(addon_out.join("mod.toml").is_file());
    assert!(addon_out.join("HUNTDAT/_RULES.TXT").is_file());
    assert_no_symlinks(&addon_out);

    // 2. C2rsAddonZip
    let zip_out = dir.join("addon.zip");
    let r = export_project(&proj, ExportTarget::C2rsAddonZip, &zip_out, None);
    assert!(r.is_ok(), "{r:?}");
    assert!(zip_out.is_file());
    if let Ok(f) = std::fs::File::open(&zip_out) {
        if let Ok(mut archive) = zip::ZipArchive::new(f) {
            assert!(archive.by_name("mod.toml").is_ok());
            assert!(archive.by_name("HUNTDAT/_RES.TXT").is_ok());
        }
    }

    // 3. HuntdatMee
    let mee_out = temp_dir("export_mee");
    let r = export_project(&proj, ExportTarget::HuntdatMee, &mee_out, None);
    assert!(r.is_ok(), "{r:?}");
    let mee_h = mee_out.join("HUNTDAT");
    assert!(!mee_h.join("_RULES.TXT").exists());
    assert!(!mee_h.join("C2RS/extra.txt").exists());
    assert!(!mee_h.join("custom.obx").exists());
    assert!(mee_h.join("statue.car").is_file());
    assert_no_symlinks(&mee_out);

    if let Ok(wav_bytes) = std::fs::read(mee_h.join("roar.wav")) {
        let parsed = wav::parse(&wav_bytes);
        assert!(parsed.is_ok());
        if let Ok(w) = parsed {
            assert_eq!(w.format, Some(wav::WavFormat::VANILLA));
        }
    }

    // 4. HuntdatVanillaC2
    let van_out = temp_dir("export_vanilla");
    let r = export_project(&proj, ExportTarget::HuntdatVanillaC2, &van_out, None);
    assert!(r.is_ok(), "{r:?}");
    let van_h = van_out.join("HUNTDAT");
    assert!(!van_h.join("_RULES.TXT").exists());
    assert!(van_h.join("statue.car").is_file());
    if let Ok(res_text) = std::fs::read_to_string(van_h.join("_RES.TXT")) {
        assert!(!res_text.contains("dash = TRUE"));
        assert!(!res_text.contains("hpA ="));
        assert!(ResTxt::parse(&res_text).is_ok());
    }
    assert_no_symlinks(&van_out);

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&addon_out);
    let _ = std::fs::remove_dir_all(&mee_out);
    let _ = std::fs::remove_dir_all(&van_out);
}

#[test]
fn presets_load_and_clone() {
    let base = temp_dir("presets_base");
    let base_h = base.join("HUNTDAT");
    assert!(std::fs::create_dir_all(base_h.join("WEAPONS")).is_ok());
    let res = "\
weapons {\r\n\
{\r\n\
 name = 'Rifle'\r\n\
 file = 'WEAPONS/rifle.car'\r\n\
 power = 4\r\n\
}\r\n\
}\r\n\
characters {\r\n\
{\r\n\
 name = 'Raptor'\r\n\
 file = 'rap.car'\r\n\
 ai = 10\r\n\
 health = 50\r\n\
}\r\n\
}\r\n\
prices {\r\n\
 dino = 20\r\n\
 weapon = 35\r\n\
}\r\n\
.\r\n";
    assert!(std::fs::write(base_h.join("_RES.TXT"), res).is_ok());
    let car_bytes = car::write(&make_car(3, 1, true, 10));
    assert!(std::fs::write(base_h.join("RAP.CAR"), &car_bytes).is_ok());
    assert!(std::fs::write(base_h.join("WEAPONS/RIFLE.CAR"), &car_bytes).is_ok());

    let presets = load_base_presets(&base);
    assert!(presets.is_ok(), "{presets:?}");
    if let Ok(p) = presets {
        assert_eq!(p.animals.len(), 1);
        assert_eq!(p.animals[0].entry.price, 20);
        assert!(p.animals[0].car_path.is_some());
        assert_eq!(p.weapons.len(), 1);
        assert_eq!(p.weapons[0].entry.price, 35);
        assert!(p.weapons[0].car_path.is_some());

        let dst = temp_dir("presets_dst");
        let mut proj = CreatorProject::new_addon(dst.clone(), "clone-test", "Clone Test");
        assert!(clone_animal_into_project(&mut proj, &p.animals[0], "Blue Raptor", true).is_ok());
        assert!(clone_weapon_into_project(&mut proj, &p.weapons[0], "Scoped Rifle", true).is_ok());
        assert_eq!(proj.animals[0].name, "Blue Raptor");
        assert!(dst.join("HUNTDAT/blue-raptor.car").is_file());
        assert_eq!(proj.weapons[0].name, "Scoped Rifle");
        assert!(dst.join("HUNTDAT/WEAPONS/scoped-rifle.car").is_file());
        let _ = std::fs::remove_dir_all(&dst);
    }

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn full_conversion_tables_branding_and_sidecars_round_trip() {
    let dir = temp_dir("stage2_rt");
    let mut proj = CreatorProject::new_full_conversion(dir.clone(), "ice-pack", "Ice Pack");
    proj.animals.push(AnimalEntry {
        name: "Frost Raptor".into(),
        file: "frostrap.car".into(),
        ai: 10,
        price: 30,
        ..Default::default()
    });
    proj.weapons.push(WeaponEntry {
        name: "Snow Rifle".into(),
        file: "WEAPONS/snow.car".into(),
        price: 45,
        ..Default::default()
    });
    proj.areas.push(AreaEntry {
        name: "Frozen Basin".into(),
        mapfile: "AREAS/frozen.map".into(),
        rscfile: "AREAS/frozen.rsc".into(),
        pic: "MENU/PICS/frozen.tga".into(),
        text: "MENU/TXT/frozen.txt".into(),
        price: 25,
        rank: 1,
        snow: true,
        snow_fx: Some(SnowEntry::default()),
        survival: Some(SurvivalSpotEntry {
            player_x: 120,
            player_y: 140,
            player_a: 90.0,
            dino_x_min: 100,
            dino_x_max: 200,
            dino_y_min: 100,
            dino_y_max: 200,
        }),
    });
    proj.spawn_groups.push(SpawnGroupEntry {
        name: "North Herd".into(),
        min: 2,
        max: 5,
        rate: 0.75,
        density_multi: 2,
        move_forward: true,
        randomise: true,
        only_active_nearby: false,
        stay_in_region: true,
        regions: vec![RegionEntry {
            xmin: 10,
            xmax: 100,
            ymin: 20,
            ymax: 120,
        }],
        avoid: vec![RegionEntry {
            xmin: 40,
            xmax: 60,
            ymin: 40,
            ymax: 60,
        }],
    });
    proj.pack_groups.push(PackGroupEntry {
        name: "Raptor Pack".into(),
        min: 1,
        max: 3,
        density: 0.5,
        spawn: vec![SpawnLinkEntry {
            group: 0,
            ratio: 1.0,
        }],
    });
    proj.trophy_spots.push(TrophySpotEntry {
        group: Some(0),
        pos: 3,
        alpha: 45.0,
        beta: 0.0,
        gamma: 0.0,
        offset: [0, 10, -5],
        scale: [1, 1, 1],
        plaque: [0, 20, 0],
        anim: 1,
        play: true,
    });
    proj.prices = PricesConfig {
        start: 250,
        survival_start: 150,
        accessory_prices: [10, 20, 30, 40, 50, 60],
    };
    proj.accessories = AccessoriesConfig {
        camo: 0.85,
        radar: 0.75,
        scent: 0.9,
        double: 0.5,
        tranq: 1.25,
        observe: 0.0,
    };
    proj.branding = BrandingConfig {
        menu_pics: vec![MenuPicSlot {
            slot_name: "title".into(),
            rel_path: "HUNTDAT/MENU/PICS/TITLE.TGA".into(),
        }],
        menu_texts: vec![MenuTextEntry {
            rel_path: "HUNTDAT/MENU/TXT/frozen.txt".into(),
            content: "Frozen Basin description.".into(),
        }],
        menu_sounds: vec![MenuSoundSlot {
            slot_name: "click".into(),
            rel_path: "HUNTDAT/MENU/SOUNDS/CLICK.WAV".into(),
        }],
        theme_toml: Some(TEMPLATE_THEME_TOML.to_string()),
    };
    proj.sidecars = C2rsSidecars {
        rules_txt: TEMPLATE_RULES_TXT.to_string(),
        behavior_txt: "patrol = 1\n".into(),
        predation_txt: "predator = 0\n".into(),
        flee_txt: "flee = 1\n".into(),
        map_rules_txt: "wind = 2\n".into(),
    };

    assert!(proj.save().is_ok());

    let c2map_path = dir.join("HUNTDAT/AREAS/frozen.c2map");
    assert!(c2map_path.is_file());
    assert!(dir.join("HUNTDAT/MENU/TXT/frozen.txt").is_file());
    assert!(dir.join("themes/ice-pack/theme.toml").is_file());
    assert!(dir.join("HUNTDAT/_RULES.TXT").is_file());
    assert!(dir.join("HUNTDAT/_BEHAVIOR.TXT").is_file());
    assert!(dir.join("HUNTDAT/_PREDATION.TXT").is_file());
    assert!(dir.join("HUNTDAT/_FLEE.TXT").is_file());
    assert!(dir.join("HUNTDAT/_WORLD.TXT").is_file());

    // Verify .c2map parses via c2_formats::menu_txt::parse_c2map.
    if let Ok(c2map_text) = std::fs::read_to_string(&c2map_path) {
        let parsed = parse_c2map(&c2map_text);
        assert!(parsed.is_some(), "c2map failed to parse: {c2map_text}");
        if let Some(area) = parsed {
            assert_eq!(area.name.as_deref(), Some("Frozen Basin"));
            assert_eq!(area.project, "frozen");
            assert_eq!(area.price, 25);
            assert!(area.snow);
        }
    }

    // Verify _RES.TXT parses via res_txt::parse and MenuData::from_res.
    if let Ok(res_text) = std::fs::read_to_string(dir.join("HUNTDAT/_RES.TXT")) {
        let parsed = ResTxt::parse(&res_text);
        assert!(parsed.is_ok(), "res_txt parse failed: {parsed:?}");
        if let Ok(res) = parsed {
            assert!(res.section("areatable").is_some());
            assert!(res.section("spawntable").is_some());
            assert!(res.section("packtable").is_some());
            assert!(res.section("trophytable").is_some());
            assert!(res.section("prices").is_some());
            assert!(res.section("accessories").is_some());
            let menu = MenuData::from_res(&res);
            assert_eq!(menu.start, 250);
            assert_eq!(menu.survival_budget, 150);
            assert_eq!(menu.areas.len(), 1);
            assert_eq!(menu.huntables.len(), 1);
            assert_eq!(menu.weapons.len(), 1);
            assert_eq!(menu.accessory_prices, vec![10, 20, 30, 40, 50, 60]);
            assert_eq!(menu.accessory_scores.len(), 6);
        }
    }

    // Re-open and verify round-trip.
    let reopened = CreatorProject::open(&dir);
    assert!(reopened.is_ok(), "{reopened:?}");
    if let Ok(r) = reopened {
        assert_eq!(r.areas, proj.areas);
        assert_eq!(r.spawn_groups, proj.spawn_groups);
        assert_eq!(r.pack_groups, proj.pack_groups);
        assert_eq!(r.trophy_spots, proj.trophy_spots);
        assert_eq!(r.prices, proj.prices);
        assert_eq!(r.accessories, proj.accessories);
        assert_eq!(r.branding, proj.branding);
        assert_eq!(r.sidecars, proj.sidecars);
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_image_as_tga_protects_colorkey_black() {
    let dir = temp_dir("img_import");
    let png_path = dir.join("test.png");
    let tga_path = dir.join("out.tga");

    // 2x1 RGBA PNG: opaque pure black + transparent black.
    let mut png_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png_bytes, 2, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let writer = enc.write_header();
        assert!(writer.is_ok());
        if let Ok(mut w) = writer {
            let data = [0u8, 0, 0, 255, 0, 0, 0, 0];
            assert!(w.write_image_data(&data).is_ok());
        }
    }
    assert!(std::fs::write(&png_path, png_bytes).is_ok());

    let dims = import_image_as_tga(&png_path, &tga_path);
    assert!(dims.is_ok(), "{dims:?}");
    assert_eq!(dims.ok(), Some((2, 1)));

    if let Ok(bytes) = std::fs::read(&tga_path) {
        let parsed = tga::parse(&bytes);
        assert!(parsed.is_ok(), "{parsed:?}");
        if let Ok(pic) = parsed {
            assert_eq!(pic.width, 2);
            assert_eq!(pic.height, 1);
            // Opaque black clamped away from 0x0000 colorkey to 0x0001 (with alpha bit set).
            assert_eq!(pic.pixels[0] & 0x7FFF, 0x0001);
            assert_eq!(pic.pixels[1], 0x0000);
        }
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_audio_as_vanilla_wav_resamples() {
    let dir = temp_dir("wav_import");
    let src_wav = dir.join("src.wav");
    let dst_wav = dir.join("dst.wav");

    let stereo_pcm: Vec<u8> = (0..441)
        .flat_map(|i| {
            let s = ((i * 25) as i16).to_le_bytes();
            [s[0], s[1], s[0], s[1]]
        })
        .collect();
    let wav_44k = wav::write(
        &stereo_pcm,
        wav::WavFormat {
            tag: 1,
            channels: 2,
            sample_rate: 44_100,
            bits: 16,
        },
    );
    assert!(std::fs::write(&src_wav, wav_44k).is_ok());

    let pcm_len = import_audio_as_vanilla_wav(&src_wav, &dst_wav);
    assert!(pcm_len.is_ok(), "{pcm_len:?}");
    let expected_len = pcm_len.unwrap_or(0);
    assert!(expected_len > 0);

    if let Ok(bytes) = std::fs::read(&dst_wav) {
        let parsed = wav::parse(&bytes);
        assert!(parsed.is_ok(), "{parsed:?}");
        if let Ok(w) = parsed {
            assert_eq!(w.format, Some(wav::WavFormat::VANILLA));
            assert_eq!(w.pcm.len(), expected_len);
        }
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_strips_themes_sidecars_and_c2map_with_warnings() {
    let dir = temp_dir("stage2_export");
    let mut proj = CreatorProject::new_full_conversion(dir.clone(), "strip-mod", "Strip Mod");
    proj.areas.push(AreaEntry {
        name: "Tundra".into(),
        mapfile: "AREAS/tundra.map".into(),
        price: 15,
        ..Default::default()
    });
    proj.areas.push(AreaEntry {
        name: "Nameless".into(),
        mapfile: String::new(),
        ..Default::default()
    });
    proj.pack_groups.push(PackGroupEntry {
        name: "Bad Pack".into(),
        spawn: vec![SpawnLinkEntry {
            group: 99,
            ratio: 1.0,
        }],
        ..Default::default()
    });
    proj.branding.theme_toml = Some(TEMPLATE_THEME_TOML.to_string());
    proj.sidecars.rules_txt = TEMPLATE_RULES_TXT.to_string();
    assert!(proj.save().is_ok());

    // Place a themes/ file inside HUNTDAT too to verify directory stripping.
    let h_theme = dir.join("HUNTDAT/themes/strip-mod/theme.toml");
    assert!(std::fs::create_dir_all(dir.join("HUNTDAT/themes/strip-mod")).is_ok());
    assert!(std::fs::write(&h_theme, TEMPLATE_THEME_TOML).is_ok());

    // Validate & export for MEE.
    let mee_out = temp_dir("stage2_mee");
    let mee_report = export_project(&proj, ExportTarget::HuntdatMee, &mee_out, None);
    assert!(mee_report.is_ok(), "{mee_report:?}");
    if let Ok(rep) = mee_report {
        assert!(rep.issues.iter().any(|i| i.code == "theme_stripped"));
        assert!(rep.issues.iter().any(|i| i.code == "c2rs_sidecar_stripped"));
        assert!(rep.issues.iter().any(|i| i.code == "empty_area_mapfile"));
        assert!(rep
            .issues
            .iter()
            .any(|i| i.code == "invalid_spawn_group_ref"));
    }
    assert!(!mee_out.join("HUNTDAT/themes/strip-mod/theme.toml").exists());
    assert!(!mee_out.join("HUNTDAT/_RULES.TXT").exists());
    assert!(mee_out.join("HUNTDAT/AREAS/tundra.c2map").is_file());

    // Validate & export for Vanilla C2.
    let van_out = temp_dir("stage2_van");
    let van_report = export_project(&proj, ExportTarget::HuntdatVanillaC2, &van_out, None);
    assert!(van_report.is_ok(), "{van_report:?}");
    if let Ok(rep) = van_report {
        assert!(rep.issues.iter().any(|i| i.code == "mee_tables_stripped"));
        assert!(rep.issues.iter().any(|i| i.code == "c2map_stripped"));
        assert!(rep.issues.iter().any(|i| i.code == "theme_stripped"));
        assert!(rep.issues.iter().any(|i| i.code == "c2rs_sidecar_stripped"));
    }
    assert!(!van_out.join("HUNTDAT/themes/strip-mod/theme.toml").exists());
    assert!(!van_out.join("HUNTDAT/_RULES.TXT").exists());
    assert!(!van_out.join("HUNTDAT/AREAS/tundra.c2map").exists());
    if let Ok(res_text) = std::fs::read_to_string(van_out.join("HUNTDAT/_RES.TXT")) {
        assert!(!res_text.contains("areatable"));
        assert!(!res_text.contains("spawntable"));
        assert!(!res_text.contains("packtable"));
        assert!(!res_text.contains("trophytable"));
        assert!(ResTxt::parse(&res_text).is_ok());
    }

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&mee_out);
    let _ = std::fs::remove_dir_all(&van_out);
}
