//! What the cook reads of the game's rules: characters, models, the menu,
//! and where ambient and roaming animals are.

use std::collections::BTreeMap;

use anyhow::Result;
use c2_core::dino::DinoInfo;
use c2_vfs::Vfs;

use crate::skin_size;

/// The pack's rules, read the way the 3DS reads them.
pub(crate) struct Rules {
    /// Modder's Edition `_RES.TXT` (resolved per hunt on the 3DS).
    pub(crate) dialect: bool,
    /// Characters and weapons for a neutral hunt (area 1, day, every slot
    /// picked); in the dialect the 3DS resolves each hunt itself.
    pub(crate) res: c2_formats::res_txt::ResData,
    /// Every model a character can use, by `model_key`: (file, loaded
    /// for every hunt). The others load only when picked.
    pub(crate) models: BTreeMap<String, (String, bool)>,
    /// The hunters' models: their skins stay at `model_tex` (`skin_size`).
    pub(crate) hunter_skins: std::collections::BTreeSet<String>,
    /// The dialect's `_RES.TXT` as written (each area's ambients).
    pub(crate) raw: Option<c2_formats::res_txt::ResTxt>,
    /// The menu: `_MENU.TXT` if there is one, else `_RES.TXT`.
    pub(crate) menu: c2_formats::menu_txt::MenuData,
    /// The model of each menu slot's animal (slot 0 = `DINO1.TGA`), for
    /// menu pictures that are an empty frame.
    pub(crate) slot_files: BTreeMap<usize, String>,
}

/// A dialect character with a menu slot (`callNo`): a hunt target. Without
/// one, AI under 10 (the hunter, small ambient animals, flyers) is loaded
/// for every hunt; the rest (add-ons that roam, brachiosaurs, fish) only
/// when picked. `c2-3ds` (`hunt::Role`) decides the same way.
fn has_slot(b: &c2_formats::res_txt::Block) -> bool {
    b.get(&["callNo"])
        .is_some_and(|v| c2_formats::res_txt::c_atoi(v) >= 0)
}

/// The models of the hunter and ambient animals a hunt on `area` loads
/// (`hunt::Role` on the 3DS): a dialect ambient whose tables spawn it only
/// on other maps (a combined game's) isn't, at any time of day.
pub(crate) fn ambients_on(
    raw: &c2_formats::res_txt::ResTxt,
    area: &str,
) -> std::collections::BTreeSet<String> {
    let blocks = raw.section("characters").map_or(&[][..], |s| &s.blocks);
    let mut out = std::collections::BTreeSet::new();
    for time in 0..3 {
        let h = c2_formats::mee::Hunt {
            area: c2_formats::mee::area_of(area),
            time,
            picked: c2_formats::bits::Bits::ALL,
        };
        let m = c2_core::mee::read(raw, &h);
        for (i, c) in m.tables.characters.iter().enumerate() {
            let info = DinoInfo::from_def(&m.res.characters[i]);
            let elsewhere = blocks.get(i).is_some_and(c2_formats::mee::has_spawns) && !c.spawns();
            if (0..10).contains(&info.ai) && !has_slot(&c.block) && !elsewhere {
                out.insert(c2_formats::cooked::model_key(&info.file));
            }
        }
    }
    out
}

/// The `file` of every block under `b`, quotes removed.
pub(crate) fn files_in(b: &c2_formats::res_txt::Block, out: &mut Vec<String>) {
    for e in &b.entries {
        if e.key.eq_ignore_ascii_case("file") {
            let v = e.value.trim().trim_matches('\'').trim().to_string();
            if !v.is_empty() {
                out.push(v);
            }
        }
    }
    for s in &b.subs {
        files_in(&s.block, out);
    }
}

pub(crate) fn rules(vfs: &Vfs) -> Result<Rules> {
    use c2_formats::res_txt::ResTxt;
    let text = String::from_utf8_lossy(&vfs.read("HUNTDAT/_RES.TXT")?).into_owned();
    let raw = ResTxt::parse(&text)?;
    let dialect = c2_formats::mee::is_dialect(&raw);
    let (res, slots) = if dialect {
        let h = c2_formats::mee::Hunt {
            area: Some(1),
            time: 1,
            picked: c2_formats::bits::Bits::ALL,
        };
        let m = c2_core::mee::read(&raw, &h);
        let raw_chars = raw.section("characters").map_or(&[][..], |s| &s.blocks);
        let slots: Vec<Option<usize>> = m
            .tables
            .characters
            .iter()
            .enumerate()
            .map(|(i, c)| c2_formats::mee::menu_slot(raw_chars.get(i), &c.block))
            .collect();
        (m.res, slots)
    } else {
        (c2_core::load::res(vfs)?, Vec::new())
    };
    let mut models = BTreeMap::new();
    let mut slot_files = BTreeMap::new();
    for (i, def) in res.characters.iter().enumerate() {
        let info = DinoInfo::from_def(def);
        let key = c2_formats::cooked::model_key(&info.file);
        let slot = if dialect {
            slots.get(i).copied().flatten()
        } else {
            // The original's slot is the AI - 10.
            usize::try_from(info.ai - 10).ok()
        };
        if let Some(k) = slot {
            slot_files.entry(k).or_insert_with(|| info.file.clone());
        }
        let always = if dialect {
            slot.is_none() && (0..10).contains(&info.ai)
        } else {
            info.ai < 10
        };
        let e = models.entry(key).or_insert((info.file.clone(), always));
        e.1 &= always;
    }
    if dialect {
        // Models only an area or time override uses.
        let mut all = Vec::new();
        for b in raw.section("characters").map_or(&[][..], |s| &s.blocks) {
            files_in(b, &mut all);
        }
        for f in all {
            models
                .entry(c2_formats::cooked::model_key(&f))
                .or_insert((f, false));
        }
    }
    let menu_src = match vfs.read("HUNTDAT/_MENU.TXT") {
        Ok(d) => ResTxt::parse(&String::from_utf8_lossy(&d))?,
        Err(_) => raw.clone(),
    };
    let menu = c2_formats::menu_txt::MenuData::from_res(&menu_src);
    let hunter_skins = skin_size::hunter_models(&res, dialect.then_some(&raw));
    Ok(Rules {
        dialect,
        hunter_skins,
        res,
        models,
        raw: dialect.then_some(raw),
        menu,
        slot_files,
    })
}

/// Areas whose `.c2map` says it snows (Ice Age's beside C2's).
pub(crate) fn snowy<'a>(vfs: &Vfs, areas: &'a [String]) -> Vec<&'a str> {
    areas
        .iter()
        .filter(|n| {
            vfs.read(&format!("HUNTDAT/AREAS/{n}.c2map"))
                .ok()
                .and_then(|d| c2_formats::menu_txt::parse_c2map(&String::from_utf8_lossy(&d)))
                .is_some_and(|a| a.snow)
        })
        .map(String::as_str)
        .collect()
}

/// Where each roaming add-on spawns (per area its tables), so the menus
/// needn't resolve the rules for every area when they open (seconds on an
/// Old 3DS for a combined game's many): the areas by character.
pub(crate) fn roam_areas<'a>(
    raw: &c2_formats::res_txt::ResTxt,
    areas: &'a [String],
) -> BTreeMap<usize, Vec<&'a str>> {
    let mut by_char: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    for name in areas.iter().filter(|a| !a.eq_ignore_ascii_case("TROPHY")) {
        let h = c2_formats::mee::Hunt {
            area: c2_formats::mee::area_of(name),
            time: 1,
            picked: c2_formats::bits::Bits::ALL,
        };
        let t = c2_formats::mee::Tables::read(raw, &h);
        let raw_chars = raw.section("characters").map_or(&[][..], |s| &s.blocks);
        for (i, ch) in t.characters.iter().enumerate() {
            // `menuSlot = -2`: never offered, spawning by its own rules.
            let roams = c2_formats::mee::menu_identity(raw_chars.get(i), &ch.block)
                == c2_formats::mee::MenuIdentity::Roaming
                && c2_core::mee::is_roaming_ai(&t, i, &ch.block);
            if roams && (!ch.spawn.is_empty() || !ch.packs.is_empty()) {
                by_char.entry(i).or_default().push(name);
            }
        }
    }
    by_char
}
