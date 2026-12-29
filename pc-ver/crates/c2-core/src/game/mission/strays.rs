//! The animals a mission's hunt may bring besides the ones it lists: the
//! original's random wildlife, a Modder's Edition game's spawn tables and
//! the instance's secret animals. The mission briefing shows them, so the
//! hunter knows what is out there. Told from the same tables and by the same
//! rules the hunt places its animals with, without loading a model or a map.
//!
//! It says what may come, not what will: which of them a hunt places is
//! drawn when it starts.

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};

use c2_formats::bits::Bits;
use c2_formats::mee::Tables;
use c2_formats::mission::AMBIENT_AI;
use c2_formats::res_txt::ResData;
use c2_formats::rules::Rules;

use super::super::spawn_rules::species_named;
use super::loadout::roster_allows;
use super::MissionPlan;
use crate::dino::mee::mee_ai;
use crate::dino::{eco, Herd, Species};

/// An animal the hunt may bring that is not one of its targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stray {
    /// Its character (`_RES.TXT` index).
    pub char: usize,
    /// The target bit it would be hunted under, when it has one: a menu
    /// lists it by that.
    pub call: Option<i32>,
    /// Its character's name.
    pub name: String,
}

/// What a platform's hunt places its animals from.
pub struct Ground<'a> {
    /// The hunt's characters ([`characters`]), tuned and with their skin
    /// groups as the hunt has them.
    pub species: Vec<Species>,
    /// The Modder's Edition's spawn tables, read for this hunt.
    pub tables: Option<&'a Tables>,
    pub targets: Bits,
    /// Whether unpicked animals may come at all (the "Secret dinosaurs"
    /// setting is not zero).
    pub unpicked: bool,
    /// The instance's spawn rules, and the map they are read for (`area3`).
    pub rules: &'a Rules,
    pub stem: &'a str,
    /// The spawn ecosystem, where the platform has it.
    pub eco: Option<eco::State>,
    /// Characters the platform places itself, whatever the tables and the
    /// roster say (the 3DS's aquatic animals).
    pub placed: &'a [usize],
}

/// `res`'s characters without their models, to tell what a hunt may place.
/// `loaded`: whether the platform has character `i`'s model for the hunt; one
/// without is never placed.
pub fn characters(res: &ResData, loaded: impl Fn(usize) -> bool) -> Vec<Species> {
    let none = |_: usize, _: &crate::dino::DinoInfo| None::<c2_formats::car::Car>;
    let (mut species, _) = crate::load::species_from(res, none);
    for (i, s) in species.iter_mut().enumerate() {
        if loaded(i) {
            // What `Species::placeable` knows a model by.
            s.ani_time.push(1);
        }
    }
    species
}

/// Whether `s` is background wildlife, which the briefing leaves out: the
/// animals the mission's ambient switch turns off, sea birds and fish.
fn background(s: &Species) -> bool {
    s.info.ai < AMBIENT_AI || matches!(s.info.ai, mee_ai::ICTH | mee_ai::FISH)
}

impl Ground<'_> {
    /// The animals mission `plan`'s hunt may bring besides its targets, each
    /// once, in character order; background wildlife is left out. The skins
    /// of one animal count as the animal.
    pub fn strays(self, plan: &MissionPlan) -> Vec<Stray> {
        let herd = Herd {
            species: self.species,
            eco: self.eco,
            ..Default::default()
        };
        let owner = |i: usize| herd.species[i].variant.as_ref().map_or(i, |v| v.owner);
        let hunted = |i: usize| {
            let call = herd.species[i].call();
            call.is_some_and(|b| self.targets.has(b as usize))
        };
        let mut chars: Vec<usize> = Vec::new();
        if self.unpicked {
            // As `Hunt::filter_wildlife` goes by the name of the skin drawn.
            let allowed = |i: usize| {
                let name = |k: usize| herd.species[k].info.name.as_str();
                let roster = plan.roster.as_ref();
                herd.skins_of(i)
                    .iter()
                    .any(|&k| roster_allows(roster, name(k)))
            };
            let placed = herd.may_place(self.tables);
            chars.extend(placed.into_iter().filter(|&i| allowed(i)));
        }
        // The instance's own come after the roster and the setting.
        chars.extend(
            self.rules
                .secrets_on(self.stem)
                .filter(|s| s.count > 0)
                .filter_map(|s| species_named(&herd.species, &s.name))
                .filter(|&i| herd.can_be_placed(i)),
        );
        chars.extend(self.placed.iter().filter(|&&i| herd.can_be_placed(i)));
        let mut out: Vec<usize> = chars
            .into_iter()
            .filter(|&i| !hunted(i) && !background(&herd.species[i]))
            .map(owner)
            .filter(|&i| i < herd.species.len() && !hunted(i))
            .collect();
        out.sort_unstable();
        out.dedup();
        out.into_iter()
            .map(|char| Stray {
                char,
                call: herd.species[char].call(),
                name: herd.species[char].info.name.trim().into(),
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../tests/mission_strays.rs"]
mod tests;
