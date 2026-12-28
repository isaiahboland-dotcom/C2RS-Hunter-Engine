//! What "All dinos huntable" (`all_huntable`) adds to the hunt menu beyond
//! its own animals and the roaming add-ons ([`crate::mee::roamers`]): the
//! ambient wildlife and the unscored water animals. Every platform's menu
//! builds its list from here. Only the poacher is left out ([`is_poacher`]).
//!
//! The original never offers an ambient animal: its menu starts at AI 10 and
//! passes the picks as `din=` times 1024 (`Game.cpp`, the command line), so a
//! target bit below 10 is never set. Here an original game's ambient is
//! picked by its own AI bit (1 to 6). A Modder's Edition game's gets a menu
//! slot after the roaming add-ons', as they do.

#[cfg(not(feature = "std"))]
#[allow(unused_imports)]
use alloc::{format, string::String, vec::Vec};

use c2_formats::bits::Bits;
use c2_formats::mee::{menu_identity, Hunt, MenuIdentity, Tables};
use c2_formats::res_txt::{c_atoi, Block, CharacterDef, ResData, ResTxt};

use crate::dino::{ai, mee::mee_ai};
use crate::mee;

/// An animal the setting adds: its character (`_RES.TXT` index) and the
/// target bit it is hunted under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wildlife {
    pub char: usize,
    pub target: usize,
}

/// Whether an entry is the poacher, the one creature the setting never
/// offers. The Modder's Edition gives him an AI of his own (`AI_POACHER`, 8,
/// in its `Hunt.h`), but the games that ship him run him on a huntable's
/// (Apocalypse 17, Dangergrounds 16) with no other mark, so those entries are
/// known by his model: `poacher.car`, or a variant of it (`poacher_a.car`).
pub fn is_poacher(ai: i32, file: &str) -> bool {
    let file = file.trim().trim_matches('\'').trim().to_ascii_lowercase();
    let stem = file.rsplit(['/', '\\']).next().unwrap_or("");
    let model = stem
        .strip_prefix("poacher")
        .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric()));
    ai == mee_ai::POACHER || model
}

/// The names the poacher's entries go by, for the menus, whose own lists
/// (`_MENU.TXT`) give no model.
pub fn poacher_names(characters: &[CharacterDef]) -> Vec<String> {
    characters
        .iter()
        .filter(|d| is_poacher(d.ai.unwrap_or(0), d.file.as_deref().unwrap_or("")))
        .filter_map(|d| Some(d.name.as_deref()?.trim().to_ascii_lowercase()))
        .filter(|n| !n.is_empty())
        .collect()
}

/// The animals the setting adds to a game: `raw`, a Modder's Edition game's
/// `_RES.TXT`, takes menu slots from `first_slot` on; an original game's
/// `data` (`raw` none) its AI bits.
pub fn wildlife(raw: Option<&ResTxt>, data: &ResData, first_slot: usize) -> Vec<Wildlife> {
    match raw {
        Some(res) => dialect(res, first_slot)
            .into_iter()
            .map(|(char, slot)| Wildlife {
                char,
                target: slot + 10,
            })
            .collect(),
        None => original(&data.characters),
    }
}

/// A Modder's Edition game's animals picked by a slot past the menu's own:
/// the roaming add-ons, then the wildlife, each (character, slot).
pub fn pickable(res: &ResTxt, first_slot: usize) -> Vec<(usize, usize)> {
    let mut out = mee::roamers(res, first_slot);
    let next = out.last().map_or(first_slot, |r| r.1 + 1);
    out.extend(dialect(res, next));
    out
}

/// An original game's ambient animals, one per AI: the engine places and
/// hunts by AI (`Herd::by_ai`), so a second entry could not be told apart.
fn original(characters: &[CharacterDef]) -> Vec<Wildlife> {
    let mut seen = Bits::NONE;
    let mut out = Vec::new();
    for (char, d) in characters.iter().enumerate() {
        let ai = d.ai.unwrap_or(0);
        if !(ai::MOSH..=ai::BRACH).contains(&ai) || seen.has(ai as usize) {
            continue;
        }
        seen.set(ai as usize);
        let named = d
            .name
            .as_deref()
            .is_some_and(|n| n.chars().any(char::is_alphabetic));
        let file = d.file.as_deref().unwrap_or("");
        if named && !file.trim().is_empty() && !is_poacher(ai, file) {
            out.push(Wildlife {
                char,
                target: ai as usize,
            });
        }
    }
    out
}

/// A Modder's Edition game's wildlife, each with its slot from `first` on.
fn dialect(res: &ResTxt, first: usize) -> Vec<(usize, usize)> {
    let raw = res.section("characters").map_or(&[][..], |s| &s.blocks);
    let all = Tables::read(
        res,
        &Hunt {
            area: None,
            time: 1,
            picked: Bits::ALL,
        },
    );
    all.characters
        .iter()
        .enumerate()
        .filter(|&(i, c)| {
            is_dialect_wildlife(raw.get(i), &c.block)
                && !mee::is_roaming_ai(&all, i, &c.block)
                && mee::roamer_visible(res, i)
        })
        .map(|(i, _)| i)
        .zip(first..Bits::LEN - 10)
        .collect()
}

/// An animal outside the menu's huntable AIs that this engine can place,
/// with a name and a model, and no slot of its own. The hunting dog's AI
/// (multiplayer only) has no family here, so it could never turn up.
fn is_dialect_wildlife(raw: Option<&Block>, b: &Block) -> bool {
    let ai = b.get(&["ai"]).map_or(0, c_atoi);
    let runs = crate::dino::mee::is_ported(ai) || mee::family(ai).is_some();
    if ai <= 0 || (10..30).contains(&ai) || !runs || !mee::offered(b) {
        return false;
    }
    // The menu lists only AI 10 and up: an ambient's `callNo` is no slot.
    let slotted = match menu_identity(raw, b) {
        MenuIdentity::Slot(_) => ai >= 10 || b.get(&["menuSlot"]).is_some(),
        _ => false,
    };
    !slotted && !is_poacher(ai, b.get(&["file"]).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> ResTxt {
        ResTxt::parse(text).unwrap_or_else(|e| panic!("{e}"))
    }

    fn animal(name: &str, file: &str, ai: i32, extra: &str) -> String {
        format!("{{\n name = '{name}'\n file = '{file}'\n ai = {ai}\n{extra}\n}}\n")
    }

    #[test]
    fn only_the_poacher_is_the_poacher() {
        assert!(is_poacher(8, "man.car"));
        assert!(is_poacher(17, "zombies/poacher.car"));
        assert!(is_poacher(16, "'MODS\\dg\\Poacher_A.CAR'"));
        for (ai, file) in [
            (9, "dog.car"),
            (1, "mosh.car"),
            (0, "hunter1.car"),
            (3, "poachersbane.car"),
            (13, "poacher/allo.car"),
        ] {
            assert!(!is_poacher(ai, file), "{file}");
        }
    }

    #[test]
    fn an_original_game_adds_its_ambients_by_their_ai_bit() {
        let text = format!(
            "characters {{\n{}{}{}{}{}}}\n",
            animal("Hunter", "hunter1.car", 0, ""),
            animal("Moschops", "mosh.car", 1, ""),
            animal("Poacher", "poacher.car", 5, ""),
            animal("Brachiosaurus", "brachi1.car", 6, ""),
            animal("Rex", "tirex.car", 18, ""),
        );
        let data = parse(&text).to_data();
        let got = wildlife(None, &data, 64);
        let want = [(1, 1), (3, 6)].map(|(char, target)| Wildlife { char, target });
        assert_eq!(got, want);
        assert_eq!(poacher_names(&data.characters), ["poacher"]);
    }

    #[test]
    fn a_dialect_games_wildlife_follows_the_roamers() {
        let text = format!(
            "characters {{\n{}{}{}{}{}{}{}{}{}}}\n",
            animal("Hunter", "h.car", 0, ""),
            animal("Moschops", "m.car", 1, " callNo = 0"),
            animal("Raptor", "r.car", 13, " callNo = 0"),
            animal("Fish", "f.car", 32, " basescore = 0"),
            animal("Roamer", "x.car", 14, " menuSlot = -1"),
            animal("Dog", "d.car", 9, ""),
            animal("Poacher", "p.car", 8, ""),
            animal("Left out", "l.car", 2, " menuSlot = -2"),
            animal("?", "q.car", 3, ""),
        );
        let res = parse(&text);
        assert_eq!(pickable(&res, 1), [(4, 1), (1, 2), (3, 3)]);
        let got = wildlife(Some(&res), &ResData::default(), 2);
        assert_eq!(got.first().map(|w| (w.char, w.target)), Some((1, 12)));
    }

    #[test]
    fn a_picked_dialect_ambient_is_placed_and_marked() {
        let text = format!(
            "characters {{\n{}{}}}\n",
            animal("Moschops", "m.car", 1, " callNo = 0"),
            animal("Raptor", "r.car", 13, " callNo = 0"),
        );
        let res = parse(&text);
        let hunt = |picked| {
            let h = Hunt {
                area: Some(1),
                time: 1,
                picked,
            };
            mee::read_hunt(&res, &h, &pickable(&res, 1)).tables
        };
        let marked = |t: &Tables, i: usize| {
            let c = &t.characters[i];
            (c.spawns(), c.block.get(&[mee::PICKED_KEY]).is_some())
        };
        let own = hunt(Bits::bit(0));
        assert_eq!(marked(&own, 0), (false, false), "the raptor's hunt");
        let wild = hunt(Bits::bit(1));
        assert_eq!(marked(&wild, 0), (true, true), "its own hunt");
        assert!(!wild.characters[1].spawns());
    }
}
