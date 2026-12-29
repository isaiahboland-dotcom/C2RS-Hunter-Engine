//! The pack's rules: `_RES.TXT` (resolved per hunt when it is in the
//! Modder's Edition dialect) and the menu's lists (`_MENU.TXT` if packed,
//! else `_RES.TXT`).

use anyhow::Result;
use c2_core::area::TimeOfDay;
use c2_core::dhc::briefing::GunFacts;
use c2_core::dino::DinoInfo;
use c2_core::game::WeaponInfo;
use c2_formats::mee::Tables;
use c2_formats::menu_txt::MenuData;
use c2_formats::res_txt::{c_atoi, ResData, ResTxt};
use c2_vfs::Vfs;

/// How a character is loaded on the 3DS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The hunter: every hunt.
    Hunter,
    /// Small ambient animals and flyers (AI under 10): every hunt, unless
    /// turned off in the settings (a dialect one whose tables spawn it on
    /// other maps only: [`Role::Off`]; a combined game's are its own game's).
    Ambient,
    /// A menu animal: loaded when its slot is picked (call id 10 + slot).
    Slot(usize),
    /// A huntable AI (10-29) without a menu slot (add-ons that only roam):
    /// offered in the menu; once picked, [`Rules::hunt_with`] resolves it
    /// as a [`Role::Slot`] under its roaming slot. `c2-cook` sorts models
    /// the same way for its memory figures.
    Roamer,
    /// Fish, sea animals and waders (AI 30 to 34) without a slot: loaded
    /// last, with what memory the rest of the hunt leaves (`budget.rs`),
    /// on maps with water, and kept near the hunter
    /// (`c2_core::game::AquaticRoam`).
    Aquatic,
    /// Not loaded on the 3DS: an ambient animal of other maps, a land
    /// wanderer of AI 35 and up.
    Off,
}

/// The first call slot given to roaming add-ons, unless the menu's own go
/// further (a combined game's); call id 10 + slot stays under `Bits::LEN`.
pub const ROAM_SLOT0: usize = 64;

/// Target masks: bit 10 + menu slot.
pub type Targets = c2_formats::bits::Bits;

/// A roaming add-on as a hunt target: its character (`_RES.TXT` index),
/// the call slot it is hunted under (`ROAM_SLOT0` on, so it is a target
/// and shows on the radar; the slot is never called, as its add-on
/// supplies no call), and the menu slot of an animal with its AI whose
/// price it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Roam {
    pub char: usize,
    pub slot: usize,
    pub donor: Option<usize>,
    /// Its hunt target bit: 10 + `slot`, or an original game's ambient's AI
    /// number (`slot` is then unused).
    pub target: usize,
    /// Wildlife "All dinos huntable" adds (`c2_core::all_huntable`): never
    /// one of a survival's animals.
    pub wild: bool,
}

/// The animals picked by a target bit past the menu's own, in list order:
/// the `roamers` (character, slot, donor), then the wildlife, numbered after
/// them. The poacher is never one (`c2_core::all_huntable::is_poacher`).
fn past_menu(
    raw: Option<&ResTxt>,
    res: &ResData,
    first: usize,
    roamers: Vec<(usize, usize, Option<usize>)>,
) -> Vec<Roam> {
    let next = roamers.last().map_or(first, |r| r.1 + 1);
    let poacher = |char: usize| {
        res.characters.get(char).is_some_and(|d| {
            c2_core::all_huntable::is_poacher(d.ai.unwrap_or(0), d.file.as_deref().unwrap_or(""))
        })
    };
    let wildlife = c2_core::all_huntable::wildlife(raw, res, next);
    roamers
        .into_iter()
        .filter(|r| !poacher(r.0))
        .map(|(char, slot, donor)| Roam {
            char,
            slot,
            donor,
            target: slot + 10,
            wild: false,
        })
        .chain(wildlife.into_iter().map(|w| Roam {
            char: w.char,
            slot: w.target.saturating_sub(10),
            donor: None,
            target: w.target,
            wild: true,
        }))
        .collect()
}

/// One hunt's characters and weapons.
pub struct HuntRules {
    pub res: ResData,
    /// The dialect's spawn and pack tables.
    pub tables: Option<Tables>,
    /// Per character: its role, and the name its model is cooked under.
    pub roles: Vec<Role>,
    pub keys: Vec<String>,
}

impl HuntRules {
    /// The first AI 0 character: the hunter every kill without a `hunterFile`
    /// of its own plays on, and the one a death by no animal takes
    /// (`c2_core::game::death`). Always loaded.
    pub fn first_hunter(&self) -> Option<usize> {
        self.roles.iter().position(|&r| r == Role::Hunter)
    }

    /// The hunter character the kills of `c` play on: the first AI 0
    /// character whose model file is `c`'s `hunterFile` (as the game's
    /// `kill_hunter` finds it), else the first one. `None` without a
    /// hunter. A tableless pack's characters name none.
    pub fn hunter_of(&self, c: usize) -> Option<usize> {
        let named = self
            .tables
            .as_ref()
            .and_then(|t| t.characters.get(c))
            .and_then(|ch| ch.block.get(&["hunterFile"]))
            .map(|f| f.trim().trim_matches('\''))
            .and_then(|f| {
                (0..self.roles.len()).find(|&h| {
                    self.roles[h] == Role::Hunter
                        && DinoInfo::from_def(&self.res.characters[h])
                            .file
                            .eq_ignore_ascii_case(f)
                })
            });
        named.or_else(|| self.first_hunter())
    }

    /// The hunters a hunt that loads the characters `loaded` needs: the
    /// first, and each one a loaded character's kills play on.
    pub fn hunters_for(&self, loaded: impl IntoIterator<Item = usize>) -> Vec<usize> {
        let mut out: Vec<usize> = self.first_hunter().into_iter().collect();
        for c in loaded {
            if let Some(h) = self.hunter_of(c) {
                if !out.contains(&h) {
                    out.push(h);
                }
            }
        }
        out
    }
}

pub struct Rules {
    /// The dialect `_RES.TXT`, or `None` for an original one.
    raw: Option<ResTxt>,
    vanilla: Option<ResData>,
    pub menu: MenuData,
}

fn parse(vfs: &Vfs, path: &str) -> Result<ResTxt> {
    Ok(ResTxt::parse(&String::from_utf8_lossy(&vfs.read(path)?))?)
}

impl Rules {
    pub fn load(vfs: &Vfs) -> Result<Self> {
        // The pack's areas say which maps the install hunts on: an area block
        // of another map lends no model (`ResTxt::hunt_areas`).
        let areas = vfs
            .read("C2RS/INFO.TXT")
            .ok()
            .map(|b| {
                let info = crate::pack_info::PackInfo::parse(&String::from_utf8_lossy(&b));
                c2_formats::mee::hunt_areas(info.areas)
            })
            // No area maps listed: the pack's maps are unknown, not none.
            .filter(|a| !a.is_empty());
        let raw = ResTxt {
            hunt_areas: areas,
            ..parse(vfs, "HUNTDAT/_RES.TXT")?
        };
        let menu = match parse(vfs, "HUNTDAT/_MENU.TXT") {
            Ok(m) => MenuData::from_res(&m),
            Err(_) => MenuData::from_res(&raw),
        };
        Ok(if c2_formats::mee::is_dialect(&raw) {
            Self {
                raw: Some(raw),
                vanilla: None,
                menu,
            }
        } else {
            Self {
                vanilla: Some(raw.to_data()),
                raw: None,
                menu,
            }
        })
    }

    /// Whether the pack's rules are the Modder's Edition's (modded games).
    pub fn dialect(&self) -> bool {
        self.raw.is_some()
    }

    /// What each weapon has of its own, as the menu lists them.
    pub fn gun_facts(&self) -> Vec<GunFacts> {
        let parsed = self.raw.as_ref().map(ResTxt::to_data);
        let Some(data) = parsed.as_ref().or(self.vanilla.as_ref()) else {
            return Vec::new();
        };
        self.menu
            .weapon_defs(data)
            .into_iter()
            .map(|d| {
                d.map(WeaponInfo::from_def)
                    .map_or(GunFacts::default(), |w| GunFacts {
                        rounds: w.shots,
                        tranq: w.allow_tranq,
                    })
            })
            .collect()
    }

    /// The dialect `_RES.TXT` as written (its spawn tables).
    pub fn raw(&self) -> Option<&ResTxt> {
        self.raw.as_ref()
    }

    /// The rules for a hunt in `area` (`AREA3`, `TROPHY`) at `time`, with
    /// `targets` (bit 10 + menu slot) picked.
    pub fn hunt(&self, area: &str, time: TimeOfDay, targets: Targets) -> HuntRules {
        self.hunt_with(area, time, targets, &[])
    }

    /// The animals the menu offers past its own with "All dinos huntable"
    /// on: the roaming add-ons in `_RES.TXT` order, each with its call slot
    /// and donor (see [`Roam`]), then the wildlife, from a hunt with
    /// everything picked (`neutral`).
    pub fn roams(&self, neutral: &HuntRules) -> Vec<Roam> {
        // A roamer with no model on this pack's hunts is not shown; the slots
        // are numbered before that check, so the others keep theirs.
        let raw = self.raw.as_ref();
        let areas = raw.and_then(|r| r.hunt_areas.as_deref());
        let shown = |char: usize| {
            raw.and_then(|r| r.section("characters")?.blocks.get(char))
                .is_none_or(|b| c2_core::mee::hunt_visible(areas, b))
        };
        let ai = |i: usize| {
            neutral
                .tables
                .as_ref()
                .and_then(|t| t.characters.get(i))
                .and_then(|c| c.block.get(&["ai"]))
                .map(c_atoi)
        };
        let offered = |i: usize| {
            neutral
                .tables
                .as_ref()
                .and_then(|t| t.characters.get(i))
                .is_none_or(|c| c2_core::mee::offered(&c.block))
        };
        let is_roamer = |i: usize| {
            let role_ok = matches!(neutral.roles[i], Role::Roamer | Role::Aquatic);
            let ai_ok = neutral.tables.as_ref().is_none_or(|t| {
                t.characters
                    .get(i)
                    .is_some_and(|c| c2_core::mee::is_roaming_ai(t, i, &c.block))
            });
            role_ok && ai_ok && offered(i)
        };
        let roamers = (0..neutral.roles.len()).filter(|&i| is_roamer(i));
        let first = neutral
            .roles
            .iter()
            .filter_map(|r| match r {
                Role::Slot(k) => Some(k + 1),
                _ => None,
            })
            .fold(ROAM_SLOT0, usize::max);
        let donor = |char: usize| {
            neutral.roles.iter().enumerate().find_map(|(j, r)| match r {
                Role::Slot(k) if ai(j).is_some() && ai(j) == ai(char) => Some(*k),
                _ => None,
            })
        };
        let roamers = roamers
            .zip(first..Targets::LEN - 10)
            .map(|(char, slot)| (char, slot, donor(char)))
            .collect();
        let mut out = past_menu(raw, &neutral.res, first, roamers);
        out.retain(|r| shown(r.char));
        out
    }

    /// [`Rules::hunt`] as played: picked animals (and picked roamers) come
    /// on this map even if their tables put them on others
    /// (`c2_core::mee::spawn_picked_anywhere`); each picked roamer takes its
    /// call slot as `callNo` and `menuSlot` (`c2_core::mee::read_hunt`, as
    /// on PC), so it loads and hunts as a menu animal: [`Role::Slot`].
    pub fn hunt_with(
        &self,
        area: &str,
        time: TimeOfDay,
        targets: Targets,
        roamers: &[Roam],
    ) -> HuntRules {
        let (res, tables) = match (&self.raw, &self.vanilla) {
            (Some(raw), _) => {
                let h = c2_formats::mee::Hunt {
                    area: c2_formats::mee::area_of(area),
                    time: match time {
                        TimeOfDay::Dusk => 0,
                        TimeOfDay::Day => 1,
                        TimeOfDay::Night => 2,
                    },
                    picked: targets.down(10),
                };
                let slots: Vec<(usize, usize)> = roamers.iter().map(|r| (r.char, r.slot)).collect();
                let m = c2_core::mee::read_hunt(raw, &h, &slots);
                (m.res, Some(m.tables))
            }
            (None, Some(v)) => (v.clone(), None),
            (None, None) => (ResData::default(), None),
        };
        let infos: Vec<DinoInfo> = res.characters.iter().map(DinoInfo::from_def).collect();
        // Dialect ambients with tables that don't spawn them here.
        let elsewhere = |i: usize| match (&self.raw, &tables) {
            (Some(raw), Some(t)) => {
                let raw_char = raw
                    .section("characters")
                    .and_then(|s| s.blocks.get(i))
                    .is_some_and(c2_formats::mee::has_spawns);
                raw_char && !t.characters.get(i).is_some_and(|c| c.spawns())
            }
            _ => false,
        };
        let roles = infos
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let raw_char = |i: usize| self.raw.as_ref()?.section("characters")?.blocks.get(i);
                let slot = match &tables {
                    Some(t) => t
                        .characters
                        .get(i)
                        .and_then(|c| c2_formats::mee::menu_slot(raw_char(i), &c.block))
                        .map(|n| n as i32),
                    None => (d.ai >= 10).then_some(d.ai - 10),
                };
                match slot {
                    _ if d.ai == 0 => Role::Hunter,
                    Some(n) => Role::Slot(n as usize),
                    None if (0..10).contains(&d.ai) && elsewhere(i) => Role::Off,
                    None if (0..10).contains(&d.ai) => Role::Ambient,
                    None if (10..30).contains(&d.ai) => Role::Roamer,
                    // The dialect's waders and swimmers (brachiosaurs,
                    // fish, Mosasaurus, Ichthyornis); its land brachiosaur
                    // and anything later stay out.
                    None if (30..=34).contains(&d.ai) => Role::Aquatic,
                    None => Role::Off,
                }
            })
            .collect();
        let keys = infos
            .iter()
            .map(|d| c2_formats::cooked::model_key(&d.file))
            .collect();
        HuntRules {
            res,
            tables,
            roles,
            keys,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names and target bits "All dinos huntable" adds to the game `res`.
    fn added(res: &str) -> Vec<(String, usize)> {
        let mut mem = c2_vfs::MemBackend::new();
        mem.insert("HUNTDAT/_RES.TXT", res.as_bytes().to_vec());
        let mut vfs = Vfs::new();
        vfs.push("game", Box::new(mem));
        let rules = Rules::load(&vfs).unwrap_or_else(|e| panic!("{e}"));
        let neutral = rules.hunt_with("AREA1", TimeOfDay::Day, Targets::ALL, &[]);
        rules
            .roams(&neutral)
            .into_iter()
            .map(|r| {
                let name = neutral.res.characters[r.char].name.clone();
                (name.unwrap_or_default(), r.target)
            })
            .collect()
    }

    fn entry(name: &str, file: &str, ai: i32, extra: &str) -> String {
        format!("{{\n name = '{name}'\n file = '{file}'\n ai = {ai}\n{extra}\n}}\n")
    }

    #[test]
    fn an_original_games_ambients_are_offered_by_their_ai_bit() {
        let res = format!(
            "characters {{\n{}{}{}{}}}\n",
            entry("Hunter", "hunter1.car", 0, ""),
            entry("Moschops", "mosh.car", 1, ""),
            entry("Raptor", "raptor.car", 10, ""),
            entry("Poacher", "poacher.car", 5, ""),
        );
        assert_eq!(added(&res), [("Moschops".to_string(), 1)]);
    }

    #[test]
    fn wildlife_follows_the_roamers_and_the_poacher_is_not_offered() {
        let res = format!(
            "spawntable {{\n}}\ncharacters {{\n{}{}{}{}{}}}\n",
            entry("Hunter", "hunter.car", 0, ""),
            entry("Moschops", "mosh.car", 1, ""),
            entry("Raptor", "raptor.car", 13, " callNo = 0"),
            entry("Poacher", "poacher_a.car", 16, ""),
            entry("Roamer", "roamer.car", 14, ""),
        );
        let slots = ROAM_SLOT0 + 10;
        // The poacher's slot stays empty: no other roamer's number moves.
        let want = [("Roamer", slots + 1), ("Moschops", slots + 2)];
        assert_eq!(added(&res), want.map(|(n, b)| (n.to_string(), b)));
    }
}
