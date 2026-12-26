//! `C2RS/INFO.TXT`, the missions left out of it, and the pack file.

use std::path::Path;

use anyhow::{Context, Result};
use c2_formats::cooked::write_pack_sharing;
use c2_net::PackIdentity;
use c2_vfs::Vfs;

use crate::cook::Cooker;
use crate::memory_report::{Contents, Measured};
use crate::{mission_skip, pack_bodies, pack_budget, pack_info, pack_weapons, roam_areas, snowy};

/// The pack's `C2RS/INFO.TXT`, and the bodies its models share.
pub(crate) fn info_text(
    c: &Cooker,
    vfs: &Vfs,
    contents: &Contents,
    measured: Measured,
    wet: Vec<String>,
    identity: &PackIdentity,
    addons: bool,
) -> (String, pack_bodies::Bodies) {
    let &Contents {
        profile,
        rules,
        areas,
        cooked_models,
        weapons,
        ..
    } = contents;
    let mut info = format!(
        "pack = 5\ntarget = {}\ndialect = {}\nareas = {}\nview = {}\ndetail = {}\n\
         object_view = {}\nsound_rate = {}\nsound = {}\nlinear_kb = {}\nheap_kb = {}\n\
         model_tex = {}\n",
        profile.name,
        u8::from(rules.dialect),
        areas.join(","),
        profile.view,
        profile.detail,
        profile.object_view,
        profile.sound_rate,
        u8::from(c.sound_on),
        profile.linear_kb,
        profile.heap_kb,
        profile.model_tex,
    );
    // Only where the animals' skins differ, so other packs do not change.
    if profile.dino_tex != profile.model_tex {
        info += &format!("dino_tex = {}\n", profile.dino_tex);
    }
    info += &pack_budget::lines(&pack_budget::Figures {
        linear: c
            .linear
            .iter()
            .filter(|(scope, _)| *scope != "menu")
            .map(|(scope, kinds)| (scope.clone(), kinds.values().sum()))
            .collect(),
        heap: c.heap.clone(),
        area_heap: measured.base_heap,
        area_heap_bare: measured.bare_heap,
        ambients: measured.ambients_by_area,
        corners: c.corners.clone(),
        water: wet,
    });
    let models: Vec<pack_bodies::Model> = cooked_models
        .iter()
        .map(|(key, _)| pack_bodies::Model {
            key,
            car: format!("HUNTDAT/{}", rules.models[key].0),
        })
        .collect();
    let bodies = pack_bodies::find(&c.entries, &models, &c.heap, &c.linear);
    info += &bodies.info;
    info += &weapons.info;
    info += &identity.info_lines();
    info += &format!("addons = {}\n", u8::from(addons));
    let snowy = snowy(vfs, areas);
    if !snowy.is_empty() {
        info += &format!("snow = {}\n", snowy.join(","));
    }
    // Where each roaming add-on spawns (per area its tables), so the 3DS
    // menu needn't resolve the rules for every area when it opens (seconds
    // on an Old 3DS for a combined game's many).
    if let Some(raw) = &rules.raw {
        info += "roam_map = 1\n";
        for (i, list) in roam_areas(raw, areas) {
            info += &format!("roam.{i} = {}\n", list.join(","));
        }
    }
    (info, bodies)
}

/// Leaves out of the pack the missions its memory plan cannot hold, and
/// writes their list to `skip_list` if given.
pub(crate) fn skip_missions(
    c: &mut Cooker,
    vfs: &Vfs,
    info: &str,
    skip_list: Option<&Path>,
) -> Result<()> {
    // Missions the memory plan cannot hold stay off the 3DS (warned, never
    // an error: the build goes on without them).
    if let Some(i) = c
        .entries
        .iter()
        .position(|(p, _)| p.eq_ignore_ascii_case(c2_formats::world::PATH))
    {
        let world = c2_formats::world::World::parse(&c.entries[i].1);
        let plan_rules = crate::rules::Rules::load(vfs)?;
        let skips = mission_skip::skipped(&pack_info::PackInfo::parse(info), &plan_rules, &world);
        if !skips.is_empty() {
            eprint!("{}", mission_skip::warning(&skips));
            c.entries[i].1 = mission_skip::filtered(&world, &skips)
                .to_text()
                .into_bytes();
        }
        if let Some(f) = skip_list {
            std::fs::write(f, mission_skip::list_text(&skips))
                .with_context(|| format!("writing {}", f.display()))?;
        }
    }
    Ok(())
}

/// Adds `info` to the pack's files and writes the pack to `out`.
pub(crate) fn write_pack(
    c: &mut Cooker,
    info: String,
    bodies: &pack_bodies::Bodies,
    out: &Path,
) -> Result<()> {
    c.entries.push(("C2RS/INFO.TXT".into(), info.into_bytes()));
    let bytes = write_pack_sharing(&c.entries, |e| {
        pack_weapons::shares_data(e) || bodies.shares_data(e)
    });
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(out, &bytes).with_context(|| format!("writing {}", out.display()))?;
    println!(
        "wrote {} ({:.1} MiB, {} files) — copy it to sdmc:/3ds/c2rs/",
        out.display(),
        bytes.len() as f32 / (1024.0 * 1024.0),
        c.entries.len()
    );
    Ok(())
}
