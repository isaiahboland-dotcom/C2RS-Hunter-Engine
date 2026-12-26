//! Menu slots of their own for loose add-on entries, and the renumbering
//! that goes with them.

use c2_formats::res_txt::{Block, ResTxt};
use c2_vfs::Vfs;

use super::{ModSource, MENU_TXT};
use crate::detect::read_res;
use crate::res_merge::{block_id, Change};
use crate::ModError;

/// `CALL7_A.WAV` with prefix `call`, from 7 to 11 -> `CALL11_A.WAV`.
pub(crate) fn renumber(name: &str, prefixes: &[&str], from: usize, to: usize) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let p = prefixes.iter().find(|p| lower.starts_with(*p))?;
    let rest = &name[p.len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.parse::<usize>().ok()? != from {
        return None;
    }
    Some(format!("{}{to}{}", &name[..p.len()], &rest[digits.len()..]))
}

/// `overwrite char6 area2` -> `overwrite char10 area2` (menu-slot
/// conditions follow an entry to its new slot).
fn retarget_conditions(b: &mut Block, from: usize, to: usize) {
    let (old, new) = (format!("char{from}"), format!("char{to}"));
    for s in &mut b.subs {
        s.name = s
            .name
            .split_whitespace()
            .map(|w| {
                if w.eq_ignore_ascii_case(&old) {
                    new.as_str()
                } else {
                    w
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        retarget_conditions(&mut s.block, from, to);
    }
}

fn retarget_character_art(b: &mut Block, from: usize, to: usize) {
    for e in &mut b.entries {
        if e.key.eq_ignore_ascii_case("pic") {
            let path = e.value.trim().trim_matches('\'').replace('\\', "/");
            let (dir, name) = path
                .rsplit_once('/')
                .map_or(("", path.as_str()), |(d, n)| (d, n));
            if let Some(name) = renumber(name, &["dino"], from, to) {
                e.value = if dir.is_empty() {
                    format!("'{name}'")
                } else {
                    format!("'{dir}/{name}'")
                };
            }
        } else if e.key.eq_ignore_ascii_case("callNo")
            && c2_formats::res_txt::c_atoi(&e.value) == from as i32 - 1
        {
            e.value = (to - 1).to_string();
        }
    }
    for s in &mut b.subs {
        retarget_character_art(&mut s.block, from, to);
    }
}

/// Gives loose add-on entries made for a menu slot (`loose::SlotAdd`) a
/// slot of their own, the next free one in load order: their menu files
/// (`DINO7.TGA`, `CALL7_A.WAV`, `WEAPON1.TXT`, `BULLET1.TGA`) are renumbered,
/// their slot conditions (`overwrite char6`) and `callNo` / `pic` follow,
/// and the menu gets the entry at the price of the slot it was made for
/// (`_MENU.TXT` when the base has one, else `_RES.TXT`'s `prices`).
/// `taken`: huntables and weapons the menu has before them (the bases'
/// and the add-ons' `_MENU.TXT` additions). Returns each mod's
/// `_MENU.TXT` changes.
pub(super) fn assign_slots(
    vfs: &Vfs,
    res: &ResTxt,
    mods: &mut [ModSource],
    taken: (usize, usize),
    notes: &mut Vec<String>,
) -> Result<Vec<(String, Vec<Change>)>, ModError> {
    let menu_res = match vfs.resolve(MENU_TXT) {
        Some(r) => Some(read_res(&vfs.read(&r.path.clone())?)?),
        None => None,
    };
    let menu = c2_formats::menu_txt::MenuData::from_res(menu_res.as_ref().unwrap_or(res));
    let (mut dinos, mut weapons) = taken;
    // An entry another add-on added before (two add-ons of the same
    // animal): the merge keeps one, the later, in the earlier's place, so it
    // takes the earlier's number, or every slot after would show the next
    // one's picture and text.
    let mut given: Vec<((String, String), usize)> = Vec::new();
    let mut out = Vec::new();
    for m in mods.iter_mut() {
        let mut mc = Vec::new();
        let mut file_moves = std::collections::HashMap::new();
        for s in m.slots.clone() {
            let chars = s.section == "characters";
            // No entry to add: no slot (its number would go to nothing).
            let entry_ai = m.res_changes.iter().find_map(|c| match c {
                Change::Add { section, block }
                    if *section == s.section && block_id(block).as_deref() == Some(&s.id) =>
                {
                    Some(block.get(&["ai"]).map_or(0, c2_formats::res_txt::c_atoi))
                }
                _ => None,
            });
            let Some(entry_ai) = entry_ai else {
                continue;
            };
            // An animal the menu does not list (an ambient AI, under 10):
            // no slot, and its menu files are left out rather than put over
            // the slot it was made for.
            if chars && entry_ai < 10 {
                // Another of its entries made for that slot takes the files.
                let shared = m.slots.iter().any(|o| {
                    o.id != s.id
                        && o.section == s.section
                        && o.from == s.from
                        && m.res_changes.iter().any(|c| {
                            matches!(c, Change::Add { section, block }
                                if *section == o.section
                                    && block_id(block).as_deref() == Some(&o.id)
                                    && block.get(&["ai"]).map_or(0, c2_formats::res_txt::c_atoi) >= 10)
                        })
                });
                m.map.retain(|(p, _)| {
                    if shared {
                        return true;
                    }
                    let name = p.rsplit_once('/').map_or(p.as_str(), |(_, n)| n);
                    !crate::loose::numbered(name).is_some_and(|(pre, k)| {
                        k == s.from && ["dino", "call"].contains(&pre.to_ascii_lowercase().as_str())
                    })
                });
                m.files = m.map.iter().map(|(p, _)| p.clone()).collect();
                notes.push(format!(
                    "`{}`: '{}' is not huntable (AI {entry_ai}): no menu slot; its slot {} menu files left out",
                    m.manifest.info.id, s.id, s.from
                ));
                continue;
            }
            let key = (s.section.to_ascii_lowercase(), s.id.to_ascii_lowercase());
            let again = given.iter().find(|(k, _)| *k == key).map(|&(_, n)| n);
            let n = match again {
                Some(n) => n,
                None if chars => {
                    dinos += 1;
                    dinos
                }
                None => {
                    weapons += 1;
                    weapons
                }
            };
            if again.is_none() {
                given.push((key, n));
            }
            let prefixes: &[&str] = if chars {
                &["dino", "call"]
            } else {
                &["weapon", "bullet"]
            };
            for (p, _) in &m.map {
                let (dir, name) = p.rsplit_once('/').unwrap_or(("", p.as_str()));
                if let Some(new) = renumber(name, prefixes, s.from, n) {
                    file_moves.insert(p.clone(), format!("{dir}/{new}"));
                }
            }
            // `from` is filtered to >= 1 where it is derived
            // (`loose::menu_slot_number`); checked anyway so a future
            // derivation path cannot reach an unchecked subtraction
            // (audit F2).
            let slot_price = if chars {
                s.from
                    .checked_sub(1)
                    .and_then(|i| menu.huntables.get(i))
                    .map(|i| i.price)
            } else {
                s.from
                    .checked_sub(1)
                    .and_then(|i| menu.weapons.get(i))
                    .map(|i| i.price)
            }
            .unwrap_or(0);
            let Some(block) = m.res_changes.iter_mut().find_map(|c| match c {
                Change::Add { section, block }
                    if *section == s.section && block_id(block).as_deref() == Some(&s.id) =>
                {
                    Some(block)
                }
                _ => None,
            }) else {
                continue;
            };
            if chars {
                if let Some(from0) = s.from.checked_sub(1) {
                    retarget_conditions(block, from0, n - 1);
                }
                retarget_character_art(block, s.from, n);
                // It answers its own slot's call (`callNo`; an entry for the
                // original game has none, and would answer slot 0's).
                if block.get(&["callNo"]).is_none() {
                    block.entries.push(c2_formats::res_txt::Entry {
                        key: "callNo".into(),
                        value: (n - 1).to_string(),
                    });
                }
            }
            for e in &mut block.entries {
                let k = e.key.to_ascii_lowercase();
                if chars && k == "callno" {
                    e.value = (n - 1).to_string();
                }
                if !chars && k == "pic" {
                    let v = e.value.trim().trim_matches('\'');
                    if let Some(new) = renumber(v, &["bullet"], s.from, n) {
                        e.value = format!("'{new}'");
                    }
                }
            }
            // Its own `price` if the entry has one (imported mobile animals),
            // else the price of the slot it was made for.
            let price = block
                .get(&["price"])
                .map(c2_formats::res_txt::c_atoi)
                .unwrap_or(slot_price);
            let price = Change::Entry {
                section: "prices".into(),
                key: if chars { "dino" } else { "weapon" }.into(),
                n: n - 1,
                value: price.to_string(),
            };
            {
                // The menu's own list: the entry's name and menu stats.
                let keep: &[&str] = if chars {
                    &[
                        "name", "ai", "smell", "hear", "look", "pic", "mass", "length",
                    ]
                } else {
                    &["name", "power", "prec", "loud", "rate"]
                };
                let entry = Block {
                    entries: block
                        .entries
                        .iter()
                        .filter(|e| keep.iter().any(|k| e.key.eq_ignore_ascii_case(k)))
                        .cloned()
                        .collect(),
                    ..Default::default()
                };
                mc.push(Change::Add {
                    section: s.section.clone(),
                    block: entry,
                });
                mc.push(price.clone());
            }
            if menu_res.is_none() {
                m.res_changes.push(price);
            }
            notes.push(format!(
                "`{}`: '{}' added as {} {n}, alongside '{}' (made for slot {}; its menu files renumbered)",
                m.manifest.info.id,
                s.id,
                if chars { "huntable" } else { "weapon" },
                s.alongside,
                s.from
            ));
        }
        // Apply once: a destination number can itself be another entry's
        // source number in the same add-on.
        for (p, _) in &mut m.map {
            if let Some(new) = file_moves.get(p) {
                *p = new.clone();
            }
        }
        if !m.map.is_empty() {
            m.files = m.map.iter().map(|(p, _)| p.clone()).collect();
        }
        out.push((m.manifest.info.id.clone(), mc));
    }
    Ok(out)
}
