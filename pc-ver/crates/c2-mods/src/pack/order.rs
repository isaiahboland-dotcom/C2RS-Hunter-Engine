//! Which add-ons load, in what order, and whose copy of a file is kept.

use c2_vfs::key;

use super::{BuildOptions, ModSource};
use crate::manifest::Manifest;
use crate::resolve::order;
use crate::ModError;

/// The add-ons in load order, with ids told apart.
pub(super) fn order_mods(
    mods: Vec<ModSource>,
    opts: &BuildOptions,
    notes: &mut Vec<String>,
) -> Result<Vec<ModSource>, ModError> {
    // Two add-ons whose ids are the same (ids made up from folder names: a
    // Dilophosaurus add-on and the mobile import's): the later one is told
    // apart, not refused.
    let mut mods = mods;
    let mut seen = std::collections::HashSet::new();
    for m in &mut mods {
        let id = m.manifest.info.id.clone();
        if !opts.variants.is_empty() && m.variant_origin.is_none() {
            m.variant_origin = Some((id.clone(), None));
        }
        if !seen.insert(id.clone()) {
            let new = (2..)
                .map(|n| format!("{id}-{n}"))
                .find(|n| !seen.contains(n))
                .unwrap_or_default();
            notes.push(format!(
                "two add-ons are both `{id}`: the later one is `{new}`"
            ));
            seen.insert(new.clone());
            m.manifest.info.id = new;
        }
    }
    // Animals imported from the mobile games load first: where a PC add-on
    // brings the same animal, the PC one wins (PC is the default where both
    // exist, owner's rule).
    mods.sort_by_key(|m| !crate::mobile::is_import(&m.root));
    let manifests: Vec<Manifest> = mods.iter().map(|m| m.manifest.clone()).collect();
    let ord = order(&manifests)?;
    let mut slots: Vec<Option<ModSource>> = mods.into_iter().map(Some).collect();
    let mods: Vec<ModSource> = ord.into_iter().filter_map(|i| slots[i].take()).collect();
    Ok(mods)
}

/// Applies the recipe's file winners.
pub(super) fn apply_file_winners(
    mods: &mut [ModSource],
    opts: &BuildOptions,
    notes: &mut Vec<String>,
) -> Result<(), ModError> {
    // File winners: drop the file from every other mod.
    for (path, winner) in &opts.file_winners {
        let k = key(path);
        let has = |m: &ModSource| m.files.iter().any(|f| key(f) == k);
        let Some(w) = mods.iter().find(|m| &m.manifest.info.id == winner) else {
            return Err(ModError::Recipe(format!(
                "resolve {path}: no mod '{winner}'"
            )));
        };
        if !has(w) {
            return Err(ModError::Recipe(format!(
                "resolve {path}: '{winner}' does not provide it"
            )));
        }
        let mut losers = Vec::new();
        for m in mods.iter_mut().filter(|m| &m.manifest.info.id != winner) {
            if has(m) {
                m.files.retain(|f| key(f) != k);
                losers.push(m.manifest.info.id.clone());
            }
        }
        notes.push(format!(
            "file `{path}`: `{winner}` chosen by the recipe over {}",
            if losers.is_empty() {
                "nobody".into()
            } else {
                losers.join(", ")
            }
        ));
    }
    Ok(())
}
