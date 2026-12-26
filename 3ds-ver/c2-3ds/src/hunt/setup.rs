//! What the menu picked for a hunt, and what follows from it.

use c2_core::area::TimeOfDay;
use c2_core::game::SurvivalKind;
use c2_formats::bits::Bits;
use c2_formats::rules::Rules as InstRules;

use crate::budget::{Plan, Request};
use crate::pack_info::PackInfo;
use crate::rules::{HuntRules, Roam};

/// What the menu picked (the original menu passes these to the game on its
/// command line: `prj=`, `din=`, `wep=`, `dtm=`, `-double`, `-observ`).
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    /// `AREA1`.., or `TROPHY` for the trophy room.
    pub area: String,
    pub time: TimeOfDay,
    /// Bit 10 + menu slot per target (`TargetDino`; in the original the
    /// slot is the AI - 10, so the bit is the AI).
    pub targets: Bits,
    /// Roaming add-ons picked (no menu slot of their own); their call
    /// slots are among the targets.
    pub roamers: Vec<Roam>,
    /// Target calls the pack has no sound for (add-ons without one): no
    /// button, and ZR doesn't call them. Filled when the hunt loads.
    pub silent_calls: Vec<i32>,
    /// Bit per carried weapon.
    pub weapons: Bits,
    pub double_ammo: bool,
    pub observer: bool,
    /// Extra ammo gear (3DS only): refills to carry, and what it does to
    /// kill scores.
    pub resupplies: u32,
    pub score_factor: f32,
    /// Settings (3DS only): small ambient animals at most (0 = none), and
    /// the animals' running speed (0.5..=1).
    pub max_ambient: i32,
    pub dino_run_k: f32,
    /// Setting: unpicked animals the map's own tables may bring at most
    /// (0: none); memory can allow fewer (`budget.rs`).
    pub secret_max: u32,
    /// Bounded fleeing (experimental here): scared animals stay on the map
    /// and a flight has limits (`_FLEE.TXT`, else built-in ones).
    pub bounded_flee: bool,
    /// Settings: "Show secret dinosaurs on radar" (`c2_core::game::radar`).
    pub secret_radar: bool,
    /// Settings: blood, and the death camera.
    pub blood: bool,
    pub death_anim: bool,
    /// Hunt options: "3DS friendly" (animals notice and chase the hunter
    /// from a shorter range), stealth crouch (ZL toggles; crouched: gyro
    /// aim, half as visible and loud), and 4 random ambient species
    /// (modded games).
    pub friendly: bool,
    pub stealth: bool,
    /// Settings: the map as the mobile game draws it; teleporting by the
    /// map.
    pub map_mobile: bool,
    pub teleport: bool,
    /// Settings: the controls along the bottom of the top screen.
    pub hints: bool,
    pub random_ambients: bool,
    /// Hunt option: trees and plants drawn as their sprites, near too.
    pub tree_sprites: bool,
    /// Setting: basic shadows under the animals.
    pub shadows: bool,
    /// The crouch button (setting).
    pub crouch_key: crate::settings::CrouchKey,
    /// Gyro aim: view degrees per console degree (setting).
    pub gyro_k: f32,
    /// A survival instead of a hunt (README M13).
    pub survival: Option<SurvivalKind>,
    /// Multi ammo's Half tranq (with the tranquilizer): each weapon's
    /// rounds split between lethal ones and darts, swapped by the bottom
    /// screen's ammo switch.
    pub half_tranq: bool,
    /// Advanced observer mode (with the observer): unlimited instant
    /// teleports, flying and stopping time.
    pub free_observer: bool,
    /// The DHC OS terminal (setting): the hunt takes its screens
    /// (`debrief`).
    pub dhc_terminal: bool,
    /// A mission hunt (`menu/missions.rs`): its kills, exits and limit
    /// (`c2_core::game::MissionPlan`).
    pub mission: Option<c2_core::game::MissionPlan>,
    /// Trophies a full room has no stand for go to the Archive (setting
    /// on, hunts that keep trophies).
    pub keeps_overflow: bool,
}

impl Setup {
    pub fn trophy(&self) -> bool {
        self.area.eq_ignore_ascii_case("TROPHY")
    }

    /// Whether call id `id` can be called: roamers' slots can't (their
    /// add-ons supply no call; they score +10% instead).
    pub fn callable(&self, id: i32) -> bool {
        !self.roamers.iter().any(|r| r.slot as i32 + 10 == id) && !self.silent_calls.contains(&id)
    }

    pub fn carried(&self) -> Vec<usize> {
        self.weapons.iter().collect()
    }

    /// The instance's secret animals for this area (`_RULES.TXT`), one
    /// entry per species: its character, how many, and the rule's name
    /// for it. None in a survival or the trophy room.
    pub fn rule_secrets(&self, rules: &HuntRules, inst: &InstRules) -> Vec<(usize, usize, String)> {
        if self.trophy() || self.survival.is_some() {
            return Vec::new();
        }
        let names: Vec<String> = rules
            .res
            .characters
            .iter()
            .map(|d| c2_core::dino::DinoInfo::from_def(d).name)
            .collect();
        let mut out: Vec<(usize, usize, String)> = Vec::new();
        for s in inst.secrets_on(&self.area) {
            let Some(c) = c2_core::game::index_named(names.iter().map(String::as_str), &s.name)
            else {
                continue;
            };
            match out.iter_mut().find(|e| e.0 == c) {
                Some(e) => e.1 += s.count as usize,
                None => out.push((c, s.count as usize, s.name.clone())),
            }
        }
        out
    }

    /// The hunt's memory plan (`budget.rs`): which models load and how
    /// many animals of each are placed. `density` is the hunt's option;
    /// `ambient_only`, the species "Random ambients" drew.
    pub fn plan(
        &self,
        info: &PackInfo,
        rules: &HuntRules,
        inst: &InstRules,
        density: i32,
        ambient_only: Option<Vec<usize>>,
        seed: Option<u32>,
    ) -> Plan {
        let secrets = self.rule_secrets(rules, inst);
        crate::budget::plan(
            info,
            rules,
            &Request {
                area: self.area.clone(),
                hunting: !self.trophy() && self.survival.is_none(),
                targets: self.targets,
                roamers: self.roamers.iter().map(|r| r.char).collect(),
                weapons: self.carried(),
                ambient_max: usize::try_from(self.max_ambient).unwrap_or(0),
                ambient_only,
                secret_max: self.secret_max as usize,
                rule_secrets: secrets.iter().map(|s| (s.0, s.1)).collect(),
                // `PlaceCharacters`: 8 + density / 30 and up to 5 more.
                huntable_want: usize::try_from(8 + density / 30 + 5).unwrap_or(8),
                water: info.has_water(&self.area),
                // A mission names its animals: file order, as the cooker
                // checked it.
                seed: seed.filter(|_| self.mission.is_none()),
            },
        )
    }
}
