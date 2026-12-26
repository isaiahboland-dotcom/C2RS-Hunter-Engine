//! The merge pipeline: the steps [`build_with`] runs, in order.

use std::path::PathBuf;

use c2_formats::res_txt::{Block, ResTxt};
use c2_vfs::{MemBackend, Vfs};

use super::hunters::merge_hunters;
use super::layers::{apply_patches, push_mod_layers};
use super::menu::{apply_menu, plan_additions};
use super::order::{apply_file_winners, order_mods};
use super::{vanilla, BuildOptions, ModSource, Pack, MENU_TXT};
use crate::detect::{read_res, RES_TXT};
use crate::res_merge::{block_id, merge, Change};
use crate::ModError;

/// `res` without the weapons its `_MENU.TXT` does not list (those past the
/// menu's last weapon), and those weapons.
fn split_unlisted_weapons(res: &ResTxt, vfs: &Vfs) -> (ResTxt, Vec<Block>) {
    let listed = vfs
        .resolve(MENU_TXT)
        .and_then(|r| vfs.read(&r.path.clone()).ok())
        .and_then(|b| read_res(&b).ok())
        .and_then(|m| m.section("weapons").map(|s| s.blocks.len()));
    let mut out = res.clone();
    let Some(s) = listed.and_then(|n| {
        out.sections
            .iter_mut()
            .find(|s| s.name.eq_ignore_ascii_case("weapons"))
            .filter(|s| s.blocks.len() > n)
            .map(|s| (s, n))
    }) else {
        return (out, Vec::new());
    };
    let tail = s.0.blocks.split_off(s.1);
    (out, tail)
}

/// Each mod's `_RES.TXT` changes, in load order, with the recipe's entry
/// winners applied (other mods' changes to that entry dropped).
pub(super) fn res_changes(
    mods: &[ModSource],
    opts: &BuildOptions,
    vanilla_res: &ResTxt,
    notes: &mut Vec<String>,
) -> Result<Vec<(String, Vec<Change>)>, ModError> {
    let mut changes: Vec<(String, Vec<Change>)> = mods
        .iter()
        .map(|m| (m.manifest.info.id.clone(), m.res_changes.clone()))
        .collect();
    for (section, name, winner) in &opts.res_winners {
        let sec = section.to_ascii_lowercase();
        let id = name.trim().to_ascii_lowercase();
        let mut targets = vec![(sec.clone(), format!("+{id}"))];
        if let Some(i) = vanilla_res.section(section).and_then(|s| {
            s.blocks
                .iter()
                .position(|b| block_id(b).as_deref() == Some(&id))
        }) {
            targets.push((sec.clone(), format!("#{i}")));
        }
        if !changes.iter().any(|(m, _)| m == winner) {
            return Err(ModError::Recipe(format!(
                "resolve {section}:{name}: no mod '{winner}'"
            )));
        }
        for (m, cs) in changes.iter_mut().filter(|(m, _)| m != winner) {
            let before = cs.len();
            cs.retain(|c| !targets.contains(&c.target()));
            if cs.len() != before {
                notes.push(format!(
                    "`_RES.TXT` {section} '{name}': `{winner}` chosen by the recipe over `{m}`"
                ));
            }
        }
    }
    crate::area_merge::bound(&mut changes, vanilla_res, opts.base_areas, notes);
    Ok(changes)
}

/// [`build`](super::build) with a recipe's resolutions and patches.
pub fn build_with(
    bases: &[PathBuf],
    mods: Vec<ModSource>,
    opts: &BuildOptions,
) -> Result<Pack, ModError> {
    // `base_weapons` is part of the combine's record (`add_on_sources`);
    // without it a game with others merged in takes no add-ons (C6-F5).
    if !mods.is_empty() && opts.base_weapons.is_none() {
        if let Some(base) = crate::combined_base::find(bases)? {
            return Err(crate::combined_base::refusal(base, &mods));
        }
    }
    let mut vfs = vanilla(bases)?;
    let n_bases = bases.len();
    let mut notes = Vec::new();
    let full_res = read_res(&vfs.read(RES_TXT)?)?;
    // Weapons defined past the menu's list are not offered (the engine pairs
    // the k-th of each): they leave the merge, so an add-on's weapon lands
    // at its menu position, and are written after everything it adds (D4).
    let (vanilla_res, unlisted_weapons) = split_unlisted_weapons(&full_res, &vfs);
    let mut mods = order_mods(mods, opts, &mut notes)?;
    // Snapshot variant assets before shared-path winner decisions discard a
    // source's copy. Those decisions still govern the ordinary shared files.
    let (variant_members, variant_assets) = crate::variants::preserve(
        &opts.variants,
        &opts.residents,
        &vfs,
        &vanilla_res,
        &mut mods,
    )?;
    apply_file_winners(&mut mods, opts, &mut notes)?;
    // Add-ons' spawn, pack and trophy groups against the base game's, and
    // their characters' links translated to where each group went (C5-A).
    let layout = opts
        .tables
        .clone()
        .unwrap_or_else(|| crate::table_merge::Layout::of(&vanilla_res));
    let table_plan = crate::table_merge::Plan::new(&mut mods, &vanilla_res, &layout);
    notes.extend(table_plan.notes.iter().cloned());
    let additions = plan_additions(&vfs, &vanilla_res, &mut mods, opts, &mut notes)?;
    push_mod_layers(&mut vfs, &mods, &mut notes)?;
    if !opts.variants.is_empty() {
        vfs.push("(private variant assets)", Box::new(variant_assets));
    }
    let hunter = merge_hunters(&mut vfs, &vanilla_res, &mut mods, &mut notes)?;
    let changes = res_changes(&mods, opts, &vanilla_res, &mut notes)?;
    let mut merged = merge(&vanilla_res, &changes);
    table_plan.apply(&mut merged.res);
    merged
        .conflicts
        .extend(table_plan.conflicts.iter().cloned());
    let tables = table_plan.check(&merged.res, &vanilla_res, &merged, &mods, &layout);
    notes.extend(tables.notes());
    let merged_menu = apply_menu(
        additions,
        &mut vfs,
        &vanilla_res,
        &mut merged,
        &mods,
        opts,
        &mut notes,
    );
    if let Some((path, data)) = hunter {
        let mut mem = MemBackend::new();
        mem.insert(&path, data);
        vfs.push("(merged hunter)", Box::new(mem));
    }
    crate::weapon_merge::check(&merged, merged_menu.as_ref(), &vfs, &mut notes);
    if !opts.variants.is_empty() {
        crate::variants::finish(
            &opts.variants,
            &opts.residents,
            &variant_members,
            &mut merged.res,
            &mut vfs,
        )?;
        notes.push(format!(
            "{} explicit variant group(s); private assets and VARIANTS.TOML generated",
            opts.variants.len()
        ));
    }
    if !unlisted_weapons.is_empty() {
        if let Some(s) = merged
            .res
            .sections
            .iter_mut()
            .find(|s| s.name.eq_ignore_ascii_case("weapons"))
        {
            s.blocks.extend(unlisted_weapons);
        }
    }
    if merged.res != full_res {
        let mut mem = MemBackend::new();
        mem.insert("HUNTDAT/_RES.TXT", merged.res.write().into_bytes());
        vfs.push("(merged _RES.TXT)", Box::new(mem));
    }
    if let Some(l) = crate::standalone::spawn_layer(&vfs)? {
        vfs.push(crate::standalone::SPAWN_LAYER, Box::new(l));
    }
    apply_patches(&mut vfs, &opts.patches, &mut notes)?;
    Ok(Pack {
        vfs,
        vanilla_res: full_res,
        merged,
        bases: n_bases,
        mods,
        notes,
        tables,
    })
}
