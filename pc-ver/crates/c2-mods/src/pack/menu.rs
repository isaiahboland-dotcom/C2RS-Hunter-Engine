//! The `_MENU.TXT` step: what the add-ons change in the menu, planned before
//! the merge and written after it.

use c2_formats::res_txt::{Block, ResTxt};
use c2_vfs::{key, MemBackend, Vfs};

use super::build::res_changes;
use super::slots::assign_slots;
use super::{open_root, BuildOptions, ModSource, MENU_TXT};
use crate::detect::read_res;
use crate::res_merge::{block_id, merge, Change, Merged};
use crate::ModError;

/// Each mod's own `_MENU.TXT` (id, parsed), taken out of its layered
/// files: an add-on's menu is merged by its changes (`crate::menu_merge`),
/// so its copy never covers the bases' menu.
fn take_menus(mods: &mut [ModSource]) -> Result<Vec<(String, ResTxt)>, ModError> {
    let mut out = Vec::new();
    for m in mods.iter_mut() {
        let Some(path) = m.files.iter().find(|f| key(f) == MENU_TXT).cloned() else {
            continue;
        };
        let data = match m.map.iter().find(|(p, _)| key(p) == MENU_TXT) {
            Some((_, disk)) => std::fs::read(disk).map_err(|source| ModError::Io {
                path: disk.clone(),
                source,
            })?,
            None => open_root(&m.root)?.read(&path)?,
        };
        m.files.retain(|f| key(f) != MENU_TXT);
        m.map.retain(|(p, _)| key(p) != MENU_TXT);
        out.push((m.manifest.info.id.clone(), read_res(&data)?));
    }
    Ok(out)
}

/// The add-ons' menu additions, planned before their files are layered.
pub(super) struct Additions {
    /// Each add-on's own `_MENU.TXT`.
    addon_menus: Vec<(String, ResTxt)>,
    /// The bases' `_MENU.TXT`, if any.
    bases_menu: Option<ResTxt>,
    menu_plan: crate::menu_merge::Plan,
    /// Changes for the loose add-ons' own menu slots.
    menu_changes: Vec<(String, Vec<Change>)>,
}

/// Places add-on weapons, plans the menu merge and assigns menu slots.
pub(super) fn plan_additions(
    vfs: &Vfs,
    vanilla_res: &ResTxt,
    mods: &mut [ModSource],
    opts: &BuildOptions,
    notes: &mut Vec<String>,
) -> Result<Additions, ModError> {
    // Add-ons' `_MENU.TXT`: merged by their changes, never laid over the
    // bases' menu (C1, `crate::menu_merge`).
    let addon_menus = take_menus(mods)?;
    let bases_menu = match vfs.resolve(MENU_TXT) {
        Some(r) => Some(read_res(&vfs.read(&r.path.clone())?)?),
        None => None,
    };
    // Add-on weapons against the base game's own (C2,
    // `crate::weapon_merge`), and where the merge will append each.
    let base_weapons = opts
        .base_weapons
        .unwrap_or_else(|| vanilla_res.section("weapons").map_or(0, |s| s.blocks.len()));
    for m in mods.iter_mut() {
        crate::weapon_merge::bound(m, vanilla_res, base_weapons, opts.base_areas, notes);
    }
    let weapon_places = {
        let changes = res_changes(mods, opts, vanilla_res, &mut Vec::new())?;
        crate::weapon_merge::placements(&merge(vanilla_res, &changes), mods)
    };
    crate::weapon_merge::place_files(mods, &weapon_places, base_weapons, notes);
    let menu_plan = {
        let combined = bases_menu.as_ref().unwrap_or(vanilla_res);
        let baseline = opts.menu_baseline.as_ref().unwrap_or(combined);
        let weapon_at =
            |id: &str, own: usize| crate::weapon_merge::placed_at(&weapon_places, id, own);
        crate::menu_merge::plan(combined, baseline, &addon_menus, &weapon_at, notes)
    };
    let menu_changes = assign_slots(
        vfs,
        vanilla_res,
        mods,
        (menu_plan.huntables, menu_plan.weapons),
        notes,
    )?;
    Ok(Additions {
        addon_menus,
        bases_menu,
        menu_plan,
        menu_changes,
    })
}

/// Layers the merged menu, when the game has one, and marks the merged
/// characters' menu slots. Returns that menu.
pub(super) fn apply_menu(
    additions: Additions,
    vfs: &mut Vfs,
    vanilla_res: &ResTxt,
    merged: &mut Merged,
    mods: &[ModSource],
    opts: &BuildOptions,
    notes: &mut Vec<String>,
) -> Option<ResTxt> {
    let Additions {
        addon_menus,
        bases_menu,
        menu_plan,
        menu_changes,
    } = additions;
    // The merged menu, when the game has one (for `weapon_merge::check`).
    let mut merged_menu = None;
    // Freeze the menu independently of the simulation roster. Roaming
    // add-ons belong after its slots, even when the base has no _MENU.TXT.
    // Rebuilding a menu from the merged character order shifts pictures,
    // prices and hunt bits as soon as a roamer precedes a slotted add-on.
    if !opts.variants.is_empty()
        || c2_formats::mee::is_dialect(&merged.res)
        || vfs.resolve(MENU_TXT).is_some()
        || !addon_menus.is_empty()
    {
        // The bases' menu (no mod layers one: `take_menus`), with the
        // add-ons' `_MENU.TXT` changes.
        let path = vfs
            .resolve(MENU_TXT)
            .map_or_else(|| "HUNTDAT/_MENU.TXT".to_string(), |r| r.path.clone());
        let mut menu = bases_menu.unwrap_or_else(|| vanilla_res.clone());
        crate::menu_merge::apply(&menu_plan, &mut menu);
        // A replacement keeps its original menu slot, but its name
        // and stats must follow the replacement too.
        for section in ["characters", "weapons"] {
            let Some(original) = vanilla_res.section(section) else {
                continue;
            };
            let Some(final_res) = merged.res.section(section) else {
                continue;
            };
            let Some(items) = menu
                .sections
                .iter_mut()
                .find(|s| s.name.eq_ignore_ascii_case(section))
            else {
                continue;
            };
            for (i, (old, new)) in original.blocks.iter().zip(&final_res.blocks).enumerate() {
                if old == new {
                    continue;
                }
                let Some(id) = block_id(old) else { continue };
                // One menu entry follows, never every entry of that name
                // (two sources may share one, C1): a weapon is the menu's
                // weapon at its own position, a huntable the first entry
                // of its name (the base's slot comes first).
                let named = |b: &Block| block_id(b).as_deref() == Some(id.as_str());
                let at = if section == "weapons" && items.blocks.get(i).is_some_and(named) {
                    Some(i)
                } else {
                    items.blocks.iter().position(named)
                };
                let Some(item) = at.and_then(|k| items.blocks.get_mut(k)) else {
                    continue;
                };
                // Retain explicit menu art if the replacement did not
                // provide a different one.
                let pic = item.get(&["pic"]).map(str::to_string);
                // A menu read from `_RES.TXT` lists ambients too: an entry
                // that becomes huntable (or stops being so) would shift
                // every later slot, so it keeps its own `ai` then.
                let huntable =
                    |b: &Block| b.get(&["ai"]).map_or(0, c2_formats::res_txt::c_atoi) >= 10;
                let keep_ai = (section == "characters" && huntable(item) != huntable(new))
                    .then(|| item.get(&["ai"]).map(str::to_string))
                    .flatten();
                *item = new.clone();
                if let Some(ai) = keep_ai {
                    for e in item
                        .entries
                        .iter_mut()
                        .filter(|e| e.key.eq_ignore_ascii_case("ai"))
                    {
                        e.value.clone_from(&ai);
                    }
                }
                if item.get(&["pic"]).is_none() {
                    if let Some(value) = &pic {
                        item.entries.push(c2_formats::res_txt::Entry {
                            key: "pic".into(),
                            value: value.clone(),
                        });
                    }
                }
            }
        }
        let m = merge(&menu, &menu_changes);
        let roster = c2_formats::menu_txt::MenuData::from_res(&m.res);
        let mut menu_slots = std::collections::HashMap::new();
        for (slot, h) in roster.huntables.iter().enumerate() {
            // Match the first duplicate, as the visible menu does. Normalize
            // once rather than allocating a name for every character lookup.
            menu_slots
                .entry(h.name.trim().to_ascii_lowercase())
                .or_insert(slot);
        }
        let loose_additions: std::collections::HashSet<_> = mods
            .iter()
            .filter(|m| m.is_loose())
            .flat_map(|m| m.res_changes.iter())
            .filter_map(|c| match c {
                Change::Add { section, block } if section == "characters" => block_id(block),
                _ => None,
            })
            .collect();
        // Characters an add-on (not a loose one: `assign_slots` numbers
        // those) placed, by merged index: their `callNo` and radar marks
        // count in their own game's slots.
        let owner: std::collections::HashMap<usize, String> = merged
            .applied
            .iter()
            .zip(&merged.placed)
            .filter_map(|((m, c), at)| match c {
                Change::Add { section, .. } | Change::Modify { section, .. }
                    if section.eq_ignore_ascii_case("characters") =>
                {
                    Some(((*at)?, m.clone()))
                }
                _ => None,
            })
            .filter(|(_, m)| {
                mods.iter()
                    .any(|s| &s.manifest.info.id == m && !s.is_loose())
            })
            .collect();
        let native_base = !c2_formats::mee::is_dialect(vanilla_res);
        let dialect = c2_formats::mee::is_dialect(&merged.res);
        let base_chars = vanilla_res
            .section("characters")
            .map_or(&[][..], |s| &s.blocks[..]);
        if let Some(s) = merged
            .res
            .sections
            .iter_mut()
            .find(|s| s.name.eq_ignore_ascii_case("characters"))
        {
            for (i, b) in s.blocks.iter_mut().enumerate() {
                let id = block_id(b);
                let by_name = id.as_ref().and_then(|id| menu_slots.get(id)).copied();
                // A combined standalone's character no add-on changed keeps
                // the identity its own game gave it (its `callNo`, or none:
                // a roamer). Another game's menu entry with the same name
                // never picks it (Anachronous's area-9 Carnotaurus and
                // Genesis's Carnotaurus, docs/SPECIES-VARIANTS.md §8.11).
                let untouched = base_chars.get(i) == Some(&*b) && crate::standalone::is_combined(b);
                let slot = if untouched {
                    by_name.filter(|&k| c2_formats::mee::menu_slot(Some(b), b) == Some(k))
                } else {
                    by_name
                };
                // The menu owns selection identity; callNo in a loose
                // add-on may still name a slot in its source game.
                // An add-on character answering a slot of its own game
                // that is another source's licence here (its menu entry
                // was not added at that number, `menu_merge`): no slot,
                // never another game's licence (C1).
                let foreign = slot.is_none()
                    && owner.get(&i).is_some_and(|m| {
                        c2_formats::mee::menu_slot(Some(b), b).is_some_and(|k| {
                            let out = k < roster.huntables.len() && !menu_plan.keeps_slot(m, k);
                            if out {
                                notes.push(format!(
                                    "`{m}`: '{}' answers its game's huntable slot {}, another source's licence here: no menu slot (roaming)",
                                    id.as_deref().unwrap_or("?"),
                                    k + 1
                                ));
                            }
                            out
                        })
                    });
                if slot.is_some()
                    || foreign
                    || id.as_ref().is_some_and(|id| loose_additions.contains(id))
                {
                    b.entries
                        .retain(|e| !e.key.eq_ignore_ascii_case("menuSlot"));
                    b.entries.push(c2_formats::res_txt::Entry {
                        key: "menuSlot".into(),
                        value: slot.map_or_else(|| "-1".into(), |n| n.to_string()),
                    });
                }
                // Original-engine characters in a mixed pack retain
                // their original AI and fixed animation layout, whichever
                // layer they came from (a standalone's stock replacements
                // over a Modder's Edition base too).
                let original_ai = b
                    .get(&["ai"])
                    .and_then(|v| v.trim().parse::<i32>().ok())
                    .is_some_and(|ai| (1..=18).contains(&ai))
                    // An APK base's extra animal: an AI number past the PC's
                    // (19..), the kind it plays as in `runsAs`. The dialect
                    // reads that number as one of its own, with no gait.
                    || b.get(&["runsAs"]).is_some() && !crate::loose::has_anims(b);
                let marked = b
                    .entries
                    .iter()
                    .any(|e| e.key.eq_ignore_ascii_case("nativeAI"));
                if (native_base || dialect && original_ai) && !marked && !crate::loose::has_anims(b)
                {
                    b.entries.push(c2_formats::res_txt::Entry {
                        key: "nativeAI".into(),
                        value: "TRUE".into(),
                    });
                }
            }
        }
        let mut mem = MemBackend::new();
        mem.insert(&path, m.res.write().into_bytes());
        vfs.push("(merged _MENU.TXT)", Box::new(mem));
        merged_menu = Some(m.res);
    }
    merged_menu
}
