//! Everything a hunt can use, whatever is picked: rule files, fixed models,
//! animals and their pictures, calls, shared sounds and buffers.

use anyhow::{Context, Result};
use c2_core::color::image_to_rgba8;
use c2_core::model::PreparedModel;
use c2_vfs::Vfs;

use super::{fit, font, Cooker};
use crate::{skin_size, Profile, Rules};

/// The rule files, the ship and ring, the sky's models and the scope mask.
pub(crate) fn cook_fixed(c: &mut Cooker, vfs: &Vfs) -> Result<()> {
    c.copy(vfs, "HUNTDAT/_RES.TXT")?;
    if vfs.resolve("HUNTDAT/_MENU.TXT").is_some() {
        c.copy(vfs, "HUNTDAT/_MENU.TXT")?;
    }
    for p in [
        c2_formats::predation::PATH,
        c2_formats::flee::PATH,
        c2_formats::rules::PATH,
        c2_formats::dhc::PATH,
        c2_formats::world::PATH,
        c2_formats::species_reg::PATH,
    ] {
        if vfs.resolve(p).is_some() {
            c.copy(vfs, p)?;
        }
    }
    for (file, tx) in [("SHIP2A.CAR", "SHIP"), ("WCIRCLE2.CAR", "RING")] {
        let path = format!("HUNTDAT/{file}");
        if vfs.resolve(&path).is_some() {
            let rgba = c.car(vfs, &path, &format!("{tx}_"))?;
            c.model_texture(format!("C2RS/{tx}.TX"), &rgba);
        }
    }
    // Binoculars, sun and moon (`Hunt2.cpp`: MOON.3DF at night).
    for (file, tx) in [("BINOCUL", "BINOC"), ("SUN2", "SUN"), ("MOON", "MOON")] {
        let path = format!("HUNTDAT/{file}.3DF");
        if let Ok(d) = vfs.read(&path) {
            let m = c2_formats::three_df::parse(&d).with_context(|| format!("parsing {path}"))?;
            c.add(format!("C2RS/{tx}.3DF"), d);
            c.model_texture(
                format!("C2RS/{tx}.TX"),
                &PreparedModel::from_mesh(&m.mesh).texture_rgba,
            );
        }
    }
    // The phone's scope mask (`--phone-pictures scope`): its left half on a
    // 256x256 canvas. One-bit alpha: the faint cross-hairs (alpha ~70)
    // and the ring's soft edge kept by a low cut, in black.
    if let Some((w, h, px)) = vfs
        .read(c2_mods::mobile::SCOPE)
        .ok()
        .as_deref()
        .and_then(c2_mods::mobile::parse_scope)
    {
        let mut canvas = vec![0u8; 256 * 256 * 4];
        for y in 0..h.min(256) {
            for x in 0..w.min(256) {
                let a = px[(y * w + x) * 4 + 3];
                let d = (y * 256 + x) * 4;
                canvas[d + 3] = if a >= 32 { 255 } else { 0 };
            }
        }
        c.scope = "hunt".into();
        c.picture("C2RS/SCOPE.TX", &canvas, 256, 256);
    }
    Ok(())
}

/// Every character model the rules use: its key, and whether every hunt
/// loads it.
pub(crate) fn cook_models(
    c: &mut Cooker,
    vfs: &Vfs,
    profile: &Profile,
    rules: &Rules,
) -> Result<Vec<(String, bool)>> {
    // Character models by file (`model_key`): texture `C2RS/M/{key}.TX`,
    // sounds `C2RS/SND/M/{key}/{k}.PCM`.
    let mut cooked_models = Vec::new();
    for (key, (file, always)) in &rules.models {
        let path = format!("HUNTDAT/{file}");
        if vfs.resolve(&path).is_none() {
            continue;
        }
        c.scope = format!("m:{key}");
        let rgba = c.car(vfs, &path, &format!("M/{key}/"))?;
        let side = skin_size::skin_side(profile, &rules.hunter_skins, key);
        c.model_texture_at(format!("C2RS/M/{key}.TX"), &rgba, side);
        cooked_models.push((key.clone(), *always));
        // A picture of every model, from its own skin: the menu's for
        // roaming add-ons, and the low-memory trophy room's stands.
        c.scope = "menu".into();
        c.portrait(vfs, &path, &format!("C2RS/MENU/R/{key}.TX"));
        c.scope = format!("m:{key}");
    }
    Ok(cooked_models)
}

/// The Field Guide's pictures of the animals.
pub(crate) fn cook_guide_pictures(c: &mut Cooker, vfs: &Vfs, rules: &Rules) {
    // The Field Guide's pictures (D56), `C2RS/MENU/S/<key>.TX`: a model's
    // supplied picture, else the menu picture drawn for it (a registry
    // skin's `menu`); the guide falls back to the drawn one (`R`). A skin
    // the registry lists but no character uses gets its drawn one here.
    c.scope = "menu".into();
    let skins: Vec<c2_formats::species_reg::Skin> = c2_core::load::species_registry(vfs)
        .and_then(Result::ok)
        .map(|r| r.skin_sets.into_iter().flat_map(|s| s.skins).collect())
        .unwrap_or_default();
    let mut pictured: Vec<(String, String, Option<usize>)> = rules
        .models
        .iter()
        .map(|(key, (file, _))| (key.clone(), file.clone(), None))
        .collect();
    for k in &skins {
        let key = c2_formats::cooked::model_key(&k.file);
        match pictured.iter_mut().find(|(x, _, _)| *x == key) {
            Some(p) => p.2 = p.2.or(k.menu),
            None => {
                if vfs.resolve(&format!("HUNTDAT/{}", k.file)).is_some() {
                    c.portrait(
                        vfs,
                        &format!("HUNTDAT/{}", k.file),
                        &format!("C2RS/MENU/R/{key}.TX"),
                    );
                }
                pictured.push((key, k.file.clone(), k.menu));
            }
        }
    }
    for (key, file, menu) in pictured {
        let name = format!("C2RS/MENU/S/{key}.TX");
        let blank = |n: usize| {
            vfs.read(&format!("HUNTDAT/MENU/PICS/DINO{}.TGA", n + 1))
                .ok()
                .and_then(|d| c2_formats::tga::parse_console(&d).ok())
                .is_none_or(|t| c2_formats::portrait::blank_picture(&t.pixels, t.width, t.height))
        };
        for path in c2_core::dhc::book::picture_files(&file, menu.filter(|&n| !blank(n))) {
            if c.picture_at(vfs, &path, &name, 128) {
                break;
            }
        }
    }
}

/// The animal calls and their icons, by menu slot.
pub(crate) fn cook_calls(c: &mut Cooker, vfs: &Vfs, rules: &Rules) {
    // Calls by menu slot n (call id n + 9; in the original the slot is the
    // AI - 10): MENU/PICS/CALLn.TGA, SOUNDFX/CALLS/CALLn_*.WAV.
    for n in 1..=rules.menu.huntables.len().max(1) {
        let id = n + 9;
        // Its own scope: the 3DS loads a call only for a picked target
        // (`call{id}` in `Setup::load_kb`), not with the last model.
        c.scope = format!("call{id}");
        for (v, l) in ["A", "B", "C"].iter().enumerate() {
            let f = format!("HUNTDAT/SOUNDFX/CALLS/CALL{n}_{l}.WAV");
            c.wav(vfs, &f, &format!("K{id}_{v}"));
        }
        let pic = |f: &str| {
            vfs.read(&format!("HUNTDAT/MENU/PICS/{f}"))
                .ok()
                .and_then(|d| c2_formats::tga::parse_console(&d).ok())
        };
        if let Some(p) = pic(&format!("CALL{n}.TGA")) {
            let px = image_to_rgba8(&p.pixels, false);
            let px = fit(&px, p.width, p.height, 64, 52, 64, 64);
            c.picture(&format!("C2RS/CALL{id}.TX"), &px, 64, 64);
        } else if let Some(p) = pic(&format!("DINO{n}.TGA")) {
            // Add-ons often ship calls without an icon: the animal's menu
            // picture (its middle, where the animal is) stands in.
            let px = image_to_rgba8(&p.pixels, false);
            let (w, h) = (p.width, p.height);
            let side = h.min(w);
            let x0 = (w - side) / 2;
            let mut sq = Vec::with_capacity(side * side * 4);
            for y in 0..side {
                let i = (y * w + x0) * 4;
                sq.extend_from_slice(px.get(i..i + side * 4).unwrap_or_default());
            }
            if sq.len() == side * side * 4 {
                let px = fit(&sq, side, side, 64, 64, 64, 64);
                c.picture(&format!("C2RS/CALL{id}.TX"), &px, 64, 64);
            }
        }
    }
}

/// The shared sounds and font, and the screens' and terrain's memory.
pub(crate) fn cook_sounds_and_buffers(c: &mut Cooker, vfs: &Vfs, profile: &Profile) {
    // SOUNDFX: underwater, steps, screams, every call.
    c.wav(vfs, "HUNTDAT/SOUNDFX/A_UNDERW.WAV", "U");
    for n in 1..=3 {
        let steps = "HUNTDAT/SOUNDFX/STEPS";
        c.wav(
            vfs,
            &format!("{steps}/HWALK{n}.WAV"),
            &format!("F{}", n - 1),
        );
        c.wav(
            vfs,
            &format!("{steps}/FOOTW{n}.WAV"),
            &format!("FW{}", n - 1),
        );
    }
    for n in 1..=4 {
        let f = format!("HUNTDAT/SOUNDFX/HUM_DIE{n}.WAV");
        c.wav(vfs, &f, &format!("H{}", n - 1));
    }
    c.picture("C2RS/FONT.TX", &font(), 128, 128);
    // Framebuffers, depth buffer, command buffer; terrain chunks around the
    // hunter, those with their middle within the view and a chunk (6
    // corners per cell, 24 bytes each; past `detail`, a quarter of the cells
    // and their skirts, 3/8 of the corners in all).
    c.count("screens", 3 << 20);
    let disc = |r: u32| (std::f64::consts::PI * f64::from(r + 16).powi(2)) as usize;
    let (near, all) = (disc(profile.detail), disc(profile.view.max(profile.detail)));
    c.count("vertex buffers", (near + (all - near) * 3 / 8) * 6 * 24);
}
