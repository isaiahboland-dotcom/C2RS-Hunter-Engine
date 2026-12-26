//! The memory each area and pick takes on the target, printed, and the
//! budget check.

use std::collections::BTreeMap;

use anyhow::{bail, Result};
use c2_core::dino::DinoInfo;

use crate::cook::Cooker;
use crate::heap_peak::load_peak;
use crate::{ambients_on, pack_weapons, Profile, Rules};

/// What the report measured, for `C2RS/INFO.TXT`.
pub(crate) struct Measured {
    /// Each area's loading peak with the hunter and its ambient animals, KiB.
    pub(crate) base_heap: BTreeMap<String, usize>,
    /// The same without the ambient animals.
    pub(crate) bare_heap: BTreeMap<String, usize>,
    /// Each area's ambient models.
    pub(crate) ambients_by_area: BTreeMap<String, Vec<String>>,
}

/// What was cooked, as the report reads it.
pub(crate) struct Contents<'a> {
    pub(crate) profile: &'a Profile,
    pub(crate) rules: &'a Rules,
    pub(crate) areas: &'a [String],
    /// Each cooked model's key, and whether every hunt loads it.
    pub(crate) cooked_models: &'a [(String, bool)],
    pub(crate) weapons: &'a pack_weapons::Cooked,
    pub(crate) weapon_count: usize,
}

/// Prints the report; an error when no area fits the budget, unless `force`.
pub(crate) fn report(c: &Cooker, contents: &Contents, force: bool) -> Result<Measured> {
    let &Contents {
        profile,
        rules,
        areas,
        cooked_models,
        weapons,
        weapon_count,
    } = contents;
    let infos: Vec<DinoInfo> = rules
        .res
        .characters
        .iter()
        .map(DinoInfo::from_def)
        .collect();
    // Memory. For each area, the base: the area, the hunter and the
    // ambient animals (measured loading peak; linear memory). Then each
    // pick's share, which the 3DS menu adds up for the real picks; here the
    // three costliest huntable animals and weapons are shown (the menu
    // takes three of each).
    const PICKS: usize = 3;
    let mib = |kb: usize| kb as f32 / 1024.0;
    let sum = |s: &str| c.linear.get(s).map_or(0, |m| m.values().sum::<usize>());
    let heap_of = |s: &str| c.heap.get(s).copied().unwrap_or(0);
    let model_cost = |k: &str| sum(&format!("m:{k}"));
    let always: Vec<String> = cooked_models
        .iter()
        .filter(|m| m.1)
        .map(|m| m.0.clone())
        .collect();
    let mut hunted: Vec<String> = cooked_models
        .iter()
        .filter(|m| !m.1)
        .map(|m| m.0.clone())
        .collect();
    hunted.sort_by_key(|k| std::cmp::Reverse(model_cost(k) + heap_of(&format!("m:{k}"))));
    hunted.truncate(PICKS);
    // A weapon at its costliest model (some hunts use another one).
    let gun = |i: usize, of: &dyn Fn(&str) -> usize| {
        weapons.scopes[i].iter().map(|s| of(s)).max().unwrap_or(0)
    };
    let mut guns: Vec<usize> = (0..weapon_count).collect();
    guns.sort_by_key(|&i| std::cmp::Reverse(gun(i, &sum)));
    guns.truncate(PICKS);
    if std::env::var_os("C2COOK_DEBUG").is_some() {
        for (k, h) in cooked_models {
            let kinds = c.linear.get(&format!("m:{k}"));
            eprintln!(
                "  {k:<28} always {h:<5} heap {:>6} KiB  linear {:?}",
                heap_of(&format!("m:{k}")),
                kinds
            );
        }
        for (s, k) in &c.linear {
            if !s.starts_with("m:") {
                eprintln!("  {s:<28} linear {k:?}");
            }
        }
    }
    let picks_linear: usize = hunted.iter().map(|k| model_cost(k)).sum::<usize>()
        + guns.iter().map(|&i| gun(i, &sum)).sum::<usize>();
    let picks_heap: usize = hunted
        .iter()
        .map(|k| heap_of(&format!("m:{k}")))
        .sum::<usize>()
        + guns.iter().map(|&i| gun(i, &heap_of)).sum::<usize>();
    println!(
        "{} pack{}: {} ({} animals, {} models, {} weapons)",
        profile.name,
        if rules.dialect {
            " (Modder's Edition)"
        } else {
            ""
        },
        areas.join(", "),
        infos.len(),
        cooked_models.len(),
        weapon_count
    );
    if weapons.alternates > 0 {
        println!(
            "  {} other weapon models for the maps, times or picks that use them",
            weapons.alternates
        );
    }
    println!(
        "  3DS memory: base (area, hunter, ambient animals) + the 3 costliest animals and weapons"
    );
    // Areas whose base (area, hunter, every ambient animal there) is over.
    let mut over_areas: Vec<String> = Vec::new();
    let mut worst = false;
    let mut base_heap = BTreeMap::new();
    // The same without the ambient animals, and which models those are:
    // with them the 3DS budgets the ambient animals itself (`budget.rs`).
    let mut bare_heap = BTreeMap::new();
    let mut ambients_by_area = BTreeMap::new();
    let hunters: Vec<String> = infos
        .iter()
        .filter(|d| d.ai == 0)
        .map(|d| c2_formats::cooked::model_key(&d.file))
        .collect();
    for name in areas {
        let here: Vec<String> = match &rules.raw {
            // The trophy room loads the hunter and what is on display.
            _ if name.eq_ignore_ascii_case("TROPHY") => rules
                .res
                .characters
                .iter()
                .map(DinoInfo::from_def)
                .filter(|d| d.ai == 0)
                .map(|d| c2_formats::cooked::model_key(&d.file))
                .filter(|k| always.contains(k))
                .collect(),
            Some(raw) => {
                let on = ambients_on(raw, name);
                always.iter().filter(|k| on.contains(*k)).cloned().collect()
            }
            None => always.clone(),
        };
        let ambient: usize = here.iter().map(|k| model_cost(k)).sum();
        let base = load_peak(&c.entries, name, rules.dialect, &here, &[])? / 1024;
        let lin = sum("hunt") + sum(name) + ambient;
        base_heap.insert(name.clone(), base);
        let (bare, ambient_models): (Vec<String>, Vec<String>) =
            here.iter().cloned().partition(|k| hunters.contains(k));
        let bare_kb = if ambient_models.is_empty() {
            base
        } else {
            load_peak(&c.entries, name, rules.dialect, &bare, &[])? / 1024
        };
        bare_heap.insert(name.clone(), bare_kb);
        ambients_by_area.insert(name.clone(), ambient_models);
        println!(
            "    {name:<8} heap {:>5.1} + {:>4.1} MiB, linear {:>5.1} + {:>4.1} MiB",
            mib(base),
            mib(picks_heap),
            mib(lin),
            mib(picks_linear)
        );
        if base > profile.heap_kb || lin > profile.linear_kb {
            over_areas.push(name.clone());
        }
        worst |= base + picks_heap > profile.heap_kb || lin + picks_linear > profile.linear_kb;
    }
    println!(
        "    budget: heap {:.0} MiB, linear {:.0} MiB; menu pictures {:.1} MiB (menu only)",
        mib(profile.heap_kb),
        mib(profile.linear_kb),
        mib(sum("menu"))
    );
    if worst && over_areas.is_empty() {
        println!(
            "  The costliest picks don't fit together; the 3DS menu says when picks are too much."
        );
    }
    // The console checks each hunt as picked (the ambient animals it places,
    // the picks) and refuses one that doesn't fit ("Too much for this
    // console"): a pack with some areas over plays the rest (JPHL Special
    // Edition on Old 3DS, owner's hardware). Only a pack where no area fits
    // is refused.
    if !over_areas.is_empty() {
        if over_areas.len() == areas.len() && !force {
            bail!(
                "over the {} budget in every area; use --target o3ds for smaller textures, or --force",
                profile.name
            );
        }
        println!(
            "  Over the budget with every ambient animal: {}. The 3DS menu refuses a hunt there that \
             doesn't fit (\"Too much for this console\"); fewer ambient animals or picks may fit.",
            over_areas.join(", ")
        );
    }
    Ok(Measured {
        base_heap,
        bare_heap,
        ambients_by_area,
    })
}
