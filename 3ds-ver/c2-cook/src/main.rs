//! `c2-cook`: turns your game (vanilla, or with add-on mods / a recipe) into
//! one pack file for the 3DS: every area, animal and weapon as game files,
//! their textures and sounds already converted for the 3DS, and the menu
//! pictures. The 3DS loads only what is picked for a hunt.
//!
//! ```text
//! c2-cook --game ../source/c2-original [--overlay DIR]... [--mod DIR]...
//!         [--recipe R.toml --mods DIR] [--balance FILE] [--areas 1,2] [--target n3ds|o3ds]
//!         [--force] --out c2rs.c2pk
//! ```

use std::collections::BTreeMap;
#[cfg(test)]
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use c2_core::game::WeaponInfo;
use c2_core::sound::SAMPLE_RATE;
#[cfg(test)]
use c2_vfs::MemBackend;
use c2_vfs::Vfs;

#[cfg(test)]
use args::Args;
use args::{parse_args, USAGE};
use cook::{cook_area, cook_menu, hunt_files, Cooker};
#[cfg(test)]
use cook::{downscale, model_texture_px, model_texture_side, square_middle, to_mono16};
use game_rules::{ambients_on, files_in, roam_areas, rules, snowy, Rules};
use source::{has_addons, merged};
#[cfg(test)]
use source::{
    merged_game, offer_survival, refuse_recipe_script_mods, refuse_script_mods, species_registry,
};

mod area_sounds;
mod args;
mod base_check;
/// The 3DS benchmark's survival and hunt runs, their pure parts tested here
/// on the host.
#[cfg(test)]
#[path = "../../c2-3ds/src/bench_modes.rs"]
#[allow(dead_code)]
mod bench_modes;
/// The 3DS's sharing of a body between skins, tested here on the host.
#[cfg(test)]
#[path = "../../c2-3ds/src/bodies.rs"]
#[allow(dead_code)]
mod bodies;
/// The 3DS mission briefing's places and lines, tested here on the host.
#[cfg(test)]
#[path = "../../c2-3ds/src/menu/briefing_view.rs"]
#[allow(dead_code)]
mod briefing_view;
/// The 3DS's memory plan, for `--plan` and its tests (the app itself only
/// builds for the console).
#[path = "../../c2-3ds/src/budget.rs"]
#[allow(dead_code)]
mod budget;
mod check;
mod cook;
mod game_rules;
/// The 3DS Field Guide's places and file layout, tested here on the host.
#[cfg(test)]
#[path = "../../c2-3ds/src/menu/guide_layout.rs"]
#[allow(dead_code)]
mod guide_layout;
mod heap_peak;
/// The 3DS setup grids' cells by item, tested here on the host.
#[cfg(test)]
#[path = "../../c2-3ds/src/menu/item_grid.rs"]
mod item_grid;
mod memory_report;
mod mission_skip;
/// The 3DS Missions tab's logic and places, tested here on the host.
#[cfg(test)]
#[path = "../../c2-3ds/src/menu/missions_view.rs"]
#[allow(dead_code)]
mod missions_view;
mod output;
mod overlay_check;
mod pack_bodies;
mod pack_budget;
/// The 3DS's reading of INFO.TXT, for `--plan` and the tests of what is
/// written here.
#[path = "../../c2-3ds/src/pack_info.rs"]
#[allow(dead_code)]
mod pack_info;
mod pack_weapons;
mod plan_report;
/// The 3DS's reading of the pack's rules (`--check` hunts by them).
#[path = "../../c2-3ds/src/rules.rs"]
#[allow(dead_code)]
mod rules;
/// The 3DS test script's format, tested here on the host.
#[cfg(test)]
#[path = "../../c2-3ds/src/script.rs"]
#[allow(dead_code)]
mod script;
/// What each model adds to a 3DS hunt, for its plan.
#[path = "../../c2-3ds/src/skin_cost.rs"]
#[allow(dead_code)]
mod skin_cost;
/// The order a 3DS hunt loads a pick's skins in.
#[path = "../../c2-3ds/src/skin_order.rs"]
#[allow(dead_code)]
mod skin_order;
/// Which skins stay at the ordinary texture size (the hunter's).
mod skin_size;
mod source;
/// The 3DS title page's layout, tested here on the host.
#[cfg(test)]
#[path = "../../c2-3ds/src/menu/title_layout.rs"]
mod title_layout;
mod wiiu;

/// What a target can hold.
struct Profile {
    name: &'static str,
    /// Terrain tile size in the atlas (the originals are 128x128).
    terrain_tile: usize,
    /// Largest side for object / character / weapon textures (originals 256).
    model_tex: usize,
    /// Largest side for the animals' skins (every character but the hunter).
    dino_tex: usize,
    /// View distance in cells.
    view: u32,
    /// Ground at full detail up to this many cells; past it, a quad per
    /// 2x2 cells (the original past `ctViewR1`, `renderd3d.cpp`).
    detail: u32,
    /// Objects are drawn up to this many cells away.
    object_view: u32,
    /// Main memory (heap) the app may use while loading, KiB.
    heap_kb: usize,
    /// GPU (linear) memory for textures, vertex buffers and sounds, KiB.
    linear_kb: usize,
    /// Sound sample rate (the originals are 22050 Hz).
    sound_rate: u32,
    /// An area's random sounds and ambient loops together fit this, KiB.
    area_sound_kb: usize,
    /// A character's animations at most this big (KiB); bigger ones keep
    /// every other frame until they fit (add-ons can be huge).
    anim_kb: usize,
}

const N3DS: Profile = Profile {
    name: "n3ds",
    terrain_tile: 64,
    model_tex: 128,
    dino_tex: 128,
    // The phone's 76 cells (`Game::Process`), drawn by the 3DS's frustum
    // culled chunks; full detail to the 42 drawn before.
    view: 76,
    detail: 42,
    object_view: 28,
    // ~124 MiB for the app: 24 MiB linear (`c2-3ds` sets it), code, slack.
    heap_kb: 96 * 1024,
    linear_kb: 22 * 1024,
    sound_rate: SAMPLE_RATE,
    area_sound_kb: 4 * 1024,
    anim_kb: 6 * 1024,
};

const O3DS: Profile = Profile {
    name: "o3ds",
    terrain_tile: 32,
    model_tex: 64,
    // A 128 skin takes 32 KiB of linear memory, a 64 one 8.
    dino_tex: 128,
    // The owner's Old 3DS ran 26 / 18 at 60 fps with time to spare.
    // Farther than the 34 drawn before (full detail to there): a guess
    // until measured on hardware.
    view: 56,
    detail: 34,
    object_view: 24,
    // 64 MiB for the app: 24 MiB linear, code, slack.
    heap_kb: 34 * 1024,
    linear_kb: 22 * 1024,
    sound_rate: SAMPLE_RATE,
    area_sound_kb: 4 * 1024,
    anim_kb: 2 * 1024,
};

#[global_allocator]
static ALLOC: heap_peak::Counting = heap_peak::Counting;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .init();
    let a = parse_args()?;
    if let Some(p) = &a.plan {
        return plan_report::report(p);
    }
    if let Some(p) = &a.check {
        return check::check(p, a.bench.as_deref());
    }
    let game = a.game.clone().context(USAGE)?;
    let out = a.out.clone().context(USAGE)?;
    let wiiu_target = a.target.as_deref() == Some("wiiu");
    let profile = match a.target.as_deref().unwrap_or("n3ds") {
        "n3ds" | "wiiu" => &N3DS,
        "o3ds" => &O3DS,
        t => bail!("unknown target {t:?} (n3ds, o3ds or wiiu)"),
    };
    let (vfs, identity) = merged(&a, &game)?;
    let addons = has_addons(&a, &game);
    let rules = rules(&vfs)?;
    let mut c = Cooker {
        profile,
        entries: Vec::new(),
        linear: BTreeMap::new(),
        scope: "hunt".into(),
        sound_rate: profile.sound_rate,
        sound_on: !a.no_sound,
        heap: BTreeMap::new(),
        corners: BTreeMap::new(),
    };
    let winfos: Vec<WeaponInfo> = rules.res.weapons.iter().map(WeaponInfo::from_def).collect();

    let areas = areas_to_cook(&vfs, a.areas.as_deref())?;
    if wiiu_target {
        let info = wiiu::Info {
            identity,
            name: a.title.as_deref().unwrap_or("Carnivores 2"),
            areas: &areas,
            snow: snowy(&vfs, &areas),
            roams: rules
                .raw
                .as_ref()
                .map(|raw| roam_areas(raw, &areas))
                .unwrap_or_default(),
        };
        return wiiu::install(&vfs, &info, &out);
    }

    hunt_files::cook_fixed(&mut c, &vfs)?;
    let cooked_models = hunt_files::cook_models(&mut c, &vfs, profile, &rules)?;
    hunt_files::cook_guide_pictures(&mut c, &vfs, &rules);
    hunt_files::cook_calls(&mut c, &vfs, &rules);
    let weapons = pack_weapons::cook(&mut c, &vfs, &winfos, rules.raw.as_ref(), &areas)?;
    hunt_files::cook_sounds_and_buffers(&mut c, &vfs, profile);
    cook_menu(
        &mut c,
        &vfs,
        &rules,
        &areas,
        winfos.len(),
        a.menu_art.as_deref(),
    )?;

    // Areas with water: where the 3DS plans aquatic animals.
    let mut wet = Vec::new();
    for name in &areas {
        if cook_area(&mut c, &vfs, name)? && !name.eq_ignore_ascii_case("TROPHY") {
            wet.push(name.clone());
        }
    }
    let contents = memory_report::Contents {
        profile,
        rules: &rules,
        areas: &areas,
        cooked_models: &cooked_models,
        weapons: &weapons,
        weapon_count: winfos.len(),
    };
    let measured = memory_report::report(&c, &contents, a.force)?;
    let (info, bodies) = output::info_text(&c, &vfs, &contents, measured, wet, &identity, addons);
    output::skip_missions(&mut c, &vfs, &info, a.skip_list.as_deref())?;
    if a.skip_list_only && a.skip_list.is_some() {
        return Ok(());
    }
    output::write_pack(&mut c, info, &bodies, &out)
}

/// The areas to cook: AREA1.. as present (or as `asked`), then the trophy
/// room.
fn areas_to_cook(vfs: &Vfs, asked: Option<&str>) -> Result<Vec<String>> {
    let wanted: Option<Vec<u32>> =
        asked.map(|l| l.split(',').filter_map(|v| v.trim().parse().ok()).collect());
    let mut areas: Vec<String> = (1..=99)
        .filter(|n| wanted.as_ref().is_none_or(|w| w.contains(n)))
        .map(|n| format!("AREA{n}"))
        .filter(|n| vfs.resolve(&format!("HUNTDAT/AREAS/{n}.MAP")).is_some())
        .collect();
    if areas.is_empty() {
        bail!("no areas found (HUNTDAT/AREAS/AREAn.MAP)");
    }
    if wanted.is_none() && vfs.resolve("HUNTDAT/AREAS/TROPHY.MAP").is_some() {
        areas.push("TROPHY".into());
    }
    Ok(areas)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The console cook's registry carries the same base identity the PC
    /// game reads at hunt load: the same fixture and expectation as the
    /// PC's `species_play` test, read by `Registry::set_bases`.
    #[test]
    #[allow(clippy::expect_used)]
    fn the_cooked_registry_carries_the_written_games_base_identity() {
        let mut m = MemBackend::new();
        m.insert(
            c2_mods::species::packed::PATH,
            include_bytes!("../../../pc-ver/crates/c2-pc/src/species_play/fixture_species.toml")
                .to_vec(),
        );
        m.insert(
            "HUNTDAT/_RES.TXT",
            include_bytes!("../../../pc-ver/crates/c2-pc/src/species_play/fixture_res.txt")
                .to_vec(),
        );
        let mut vfs = Vfs::new();
        vfs.push("game", Box::new(m));
        let Some(cooked) = species_registry(&vfs).expect("cooks") else {
            panic!("an active build cooks a registry");
        };
        let mut out = Vfs::new();
        out.push("cooked", Box::new(cooked));
        let text = String::from_utf8(
            out.read(c2_formats::species_reg::PATH)
                .expect("_SPECIES.TXT"),
        )
        .expect("utf8");
        let reg = c2_formats::species_reg::Registry::parse(&text).expect("parses");
        let bases: Vec<(usize, String, Option<i32>)> = reg
            .characters
            .iter()
            .map(|c| {
                let Some(b) = c.base.clone() else {
                    panic!("character {} has a base", c.index);
                };
                (c.index, b.name, b.ai)
            })
            .collect();
        assert_eq!(
            bases,
            [
                (1, "Stegosaurus (F)".to_string(), Some(10)),
                (2, "Stegosaurus (M)".to_string(), Some(10)),
                (3, "Troodon".to_string(), Some(13)),
                (4, "Utahraptor (F)".to_string(), Some(13)),
            ]
        );
        // Without the game's `_RES.TXT` the older form is written: no base.
        let mut bare = MemBackend::new();
        bare.insert(
            c2_mods::species::packed::PATH,
            include_bytes!("../../../pc-ver/crates/c2-pc/src/species_play/fixture_species.toml")
                .to_vec(),
        );
        let mut vfs = Vfs::new();
        vfs.push("game", Box::new(bare));
        let mut out = Vfs::new();
        let Some(cooked) = species_registry(&vfs).expect("cooks") else {
            panic!("an active build cooks a registry");
        };
        out.push("cooked", Box::new(cooked));
        let text = String::from_utf8(
            out.read(c2_formats::species_reg::PATH)
                .expect("_SPECIES.TXT"),
        )
        .expect("utf8");
        assert!(c2_formats::species_reg::Registry::parse(&text)
            .expect("parses")
            .characters
            .iter()
            .all(|c| c.base.is_none()));
    }

    /// `_GUIDE.TXT` reaches the cooked registry's `char` lines; one that
    /// can't be read leaves the registry as without it.
    #[test]
    #[allow(clippy::expect_used)]
    fn the_cooked_registry_carries_the_games_guide_classes() {
        use c2_formats::guide_class::GuideClass;
        let mut p = c2_mods::species::packed::Packed::parse(include_str!(
            "../../../pc-ver/crates/c2-pc/src/species_play/fixture_species.toml"
        ))
        .expect("fixture");
        let sp = p
            .sources
            .iter_mut()
            .flat_map(|s| &mut s.species)
            .find(|sp| sp.animal.as_deref() == Some("Utahraptor (F)"))
            .expect("roamer");
        sp.wild = Some(c2_mods::species::Wild::Ambient);
        let classes = [(sp.id.0.clone(), GuideClass::Aquatic)];
        let cook = |guide: Option<String>| {
            let mut m = MemBackend::new();
            let toml = p.to_toml().expect("toml");
            m.insert(c2_mods::species::packed::PATH, toml.into_bytes());
            if let Some(g) = guide {
                m.insert(c2_formats::guide_class::PATH, g.into_bytes());
            }
            let mut vfs = Vfs::new();
            vfs.push("game", Box::new(m));
            let mut out = Vfs::new();
            let layer = species_registry(&vfs).expect("cooks").expect("active");
            out.push("cooked", Box::new(layer));
            let text = out.read(c2_formats::species_reg::PATH).expect("cooked");
            String::from_utf8(text).expect("utf8")
        };
        let plain = cook(None);
        assert!(!plain.contains("guide="));
        let classed = cook(Some(c2_formats::guide_class::to_text(&classes)));
        let reg = c2_formats::species_reg::Registry::parse(&classed).expect("parses");
        let got: Vec<(usize, GuideClass)> = reg
            .characters
            .iter()
            .filter_map(|c| Some((c.index, c.guide?)))
            .collect();
        assert_eq!(got, [(4, GuideClass::Aquatic)]);
        assert_eq!(cook(Some("nonsense".into())), plain);
    }

    #[test]
    fn offering_survival_keeps_the_instance_rules() {
        let mut m = MemBackend::new();
        m.insert(c2_formats::rules::PATH, b"times day\nhide Rex\n".to_vec());
        let mut vfs = Vfs::new();
        vfs.push("game", Box::new(m));
        assert!(!c2_core::load::rules(&vfs).survival, "off by default");
        vfs.push("survival", Box::new(offer_survival(&vfs)));
        let r = c2_core::load::rules(&vfs);
        assert!(r.survival);
        assert_eq!(r.times, 0b010);
        assert_eq!(r.hidden, ["Rex"]);
        // A game without a rules file gets one with the line alone.
        let mut bare = Vfs::new();
        bare.push("game", Box::new(MemBackend::new()));
        bare.push("survival", Box::new(offer_survival(&bare)));
        assert!(c2_core::load::rules(&bare).survival);
    }

    #[test]
    fn a_sound_past_the_converted_ceiling_is_left_out() {
        // At 1 Hz every sample becomes 22050: 4000 bytes would become 88 MB.
        assert!(to_mono16(&[0; 4000], 1, 1, 16, 22050).is_empty());
        // 100 samples of a low but usual rate still convert.
        assert_eq!(to_mono16(&[0; 200], 8000, 1, 16, 22050).len(), 275 * 2);
    }

    /// A whole run-length TGA of one colour: under 400 KB for 4097 x 4096.
    fn rle_tga(w: u16, h: u16) -> Vec<u8> {
        let mut d = vec![0, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        d.extend_from_slice(&w.to_le_bytes());
        d.extend_from_slice(&h.to_le_bytes());
        d.extend_from_slice(&[16, 0x20]);
        for _ in 0..(usize::from(w) * usize::from(h)).div_ceil(128) {
            d.extend_from_slice(&[0xff, 0x1f, 0x7c]);
        }
        d
    }

    #[test]
    fn a_picture_past_the_consoles_ceiling_is_not_cooked() {
        assert!(square_middle(&rle_tga(4097, 4096)).is_none());
        assert!(square_middle(&rle_tga(64, 4)).is_some());
    }

    #[test]
    fn a_large_model_skin_cooks_to_each_profiles_size() {
        // A 1024 skin: opaque green with a clear block in the top left corner.
        let mut skin = [10, 200, 30, 255].repeat(1024 * 1024);
        for y in 0..512 {
            for x in 0..512 {
                skin[(y * 1024 + x) * 4 + 3] = 0;
            }
        }
        for (profile, side) in [(N3DS.model_tex, 128), (O3DS.model_tex, 64)] {
            let (px, got) = model_texture_px(&skin, profile);
            assert_eq!(got, side);
            assert_eq!(px.len(), side * side * 4);
            assert_eq!(px[3], 0, "the clear corner stays clear");
            let last = (side * side - 1) * 4;
            assert_eq!(&px[last..last + 4], &[10, 200, 30, 255]);
        }
        // A 512 skin, and one that is not a power of two, reach the same sizes.
        let mid = [1, 2, 3, 255].repeat(512 * 512);
        assert_eq!(model_texture_px(&mid, 128).1, 128);
        let odd = [1, 2, 3, 255].repeat(300 * 300);
        let (px, side) = model_texture_px(&odd, 128);
        assert_eq!((side, px.len()), (128, 128 * 128 * 4));
        assert_eq!(&px[..4], &[1, 2, 3, 255]);
    }

    #[test]
    fn a_small_texture_is_never_enlarged() {
        let small = [9, 9, 9, 255].repeat(64 * 64);
        assert_eq!(model_texture_px(&small, 128).1, 64);
        // Not a square picture: read as the games' 256, as before.
        assert_eq!(model_texture_side(&[0; 12]), 256);
    }

    #[test]
    fn a_256_texture_goes_through_the_box_filter_alone() {
        let px: Vec<u8> = (0..256 * 256 * 4).map(|i| (i * 7 % 251) as u8).collect();
        assert_eq!(
            model_texture_px(&px, 128).0,
            downscale(&px, 256, 256, 128, 128)
        );
        assert_eq!(
            model_texture_px(&px, 64).0,
            downscale(&px, 256, 256, 64, 64)
        );
    }

    #[test]
    fn downscale_keeps_cutouts() {
        // 2x2 -> 1x1: three opaque red texels, one transparent.
        let px = [255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 0];
        assert_eq!(downscale(&px, 2, 2, 1, 1), vec![255, 0, 0, 255]);
        let clear = [0, 0, 0, 0, 0, 0, 0, 0, 9, 9, 9, 255, 0, 0, 0, 0];
        assert_eq!(downscale(&clear, 2, 2, 1, 1)[3], 0);
    }

    /// Model texture goldens (docs/TEST-INVENTORY.md): a 256x256 model
    /// texture cooks to the same bytes at each profile's size, so HDTEX-2
    /// (any input size) leaves existing packs byte-identical.
    #[test]
    fn model_textures_cook_unchanged_from_256() {
        assert_eq!((N3DS.model_tex, O3DS.model_tex), (128, 64));
        let fnv = |b: &[u8]| {
            b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &x| {
                (h ^ u64::from(x)).wrapping_mul(0x0100_0000_01b3)
            })
        };
        let mut seed = 0x5eed_c00cu32;
        let texels: Vec<u16> = (0..256 * 256)
            .map(|i| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                if i % 19 == 0 {
                    0
                } else {
                    seed as u16 & 0x7fff
                }
            })
            .collect();
        let rgba = c2_core::color::image_to_rgba8(&texels, true);
        let got: Vec<String> = [N3DS.model_tex, O3DS.model_tex]
            .iter()
            .map(|&side| format!("{:016x}", fnv(&downscale(&rgba, 256, 256, side, side))))
            .collect();
        assert_eq!(
            got,
            ["3d07b33df08a778c", "ebe94851662133ac"],
            "cooked model textures changed"
        );
    }

    #[test]
    fn script_mod_instances_are_refused() -> Result<()> {
        let root = std::env::temp_dir().join(format!("c2-cook-script-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let plain = root.join("plain");
        let direct = root.join("direct");
        let nested = root.join("nested");
        std::fs::create_dir_all(&plain)?;
        std::fs::create_dir_all(&direct)?;
        std::fs::create_dir_all(nested.join("scripts/my-mod"))?;
        std::fs::write(direct.join("main.lua"), "-- lua")?;
        std::fs::write(nested.join("scripts/my-mod/mod.json"), "{}")?;

        assert!(refuse_script_mods(&plain).is_ok());
        assert!(refuse_script_mods(&direct).is_err());
        assert!(refuse_script_mods(&nested).is_err());

        let args = Args {
            mods: vec![direct],
            ..Args::default()
        };
        let Err(err) = merged_game(&args, &plain) else {
            panic!("must refuse --mod with main.lua");
        };
        assert!(err.to_string().contains("script mods"), "{err}");

        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }

    #[test]
    fn script_mod_zips_are_refused() -> Result<()> {
        use std::io::Write;
        let root = std::env::temp_dir().join(format!("c2-cook-script-zip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root)?;
        let make = |name: &str, entries: &[&str]| -> Result<PathBuf> {
            let p = root.join(name);
            let mut w = zip::ZipWriter::new(std::fs::File::create(&p)?);
            for e in entries {
                w.start_file(*e, zip::write::SimpleFileOptions::default())?;
                w.write_all(b"x")?;
            }
            w.finish()?;
            Ok(p)
        };
        let bad = make("bad.zip", &["HUNTDAT/_RES.TXT", "scripts/x.lua"])?;
        let clean = make("clean.zip", &["HUNTDAT/_RES.TXT"])?;
        assert!(refuse_script_mods(&bad).is_err());
        assert!(refuse_script_mods(&clean).is_ok());
        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }

    #[test]
    fn recipe_script_mods_and_overlays_are_refused() -> Result<()> {
        let root = std::env::temp_dir().join(format!("c2-cook-script-rcp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let clean = root.join("clean/HUNTDAT");
        let scripted = root.join("scripted");
        std::fs::create_dir_all(&clean)?;
        std::fs::create_dir_all(&scripted)?;
        std::fs::write(scripted.join("main.lua"), "-- lua")?;
        let located = |dir: &Path| c2_mods::recipe::Located {
            id: "m".into(),
            root: Some(dir.to_path_buf()),
            ..Default::default()
        };
        let base = vec![root.join("clean")];
        // A mod found under `--mods`, and a recipe overlay among the bases.
        assert!(refuse_recipe_script_mods(&base, &[located(&root.join("clean"))]).is_ok());
        let Err(err) = refuse_recipe_script_mods(&base, &[located(&scripted)]) else {
            panic!("a script mod found for the recipe must be refused");
        };
        assert!(err.to_string().contains("script mods"), "{err}");
        let with_overlay = vec![root.join("clean"), scripted];
        assert!(refuse_recipe_script_mods(&with_overlay, &[]).is_err());
        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }
}
