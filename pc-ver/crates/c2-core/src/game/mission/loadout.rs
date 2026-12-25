//! A mission's own loadout and wildlife, set when it starts: each weapon's
//! rounds and tranquilizer setting, the roster and ambients, and the
//! dinosaurs pinned to exact cells.
//!
//! The wildlife is filtered before the pins are placed, so a pinned animal
//! is never removed by the roster. A mission with none of these settings
//! draws no random numbers here, so its hunt starts as it always did.

#[cfg(not(feature = "std"))]
#[allow(unused_imports)]
use crate::portable_math::FloatMath;

use c2_formats::bits::Bits;
use c2_formats::mission::{DinoPin, RosterFilter, WeaponLimit};

use super::super::spawn_rules::species_named;
use super::super::{Hunt, Weapons};
use super::{same, MissionPlan};
use crate::area::Area;
use crate::CELL;

/// The land ambient animals are the ones below this AI number (the
/// original's `AI < 10`, as the herd placement counts them).
const AMBIENT_AI: i32 = 10;

/// Whether `roster` lets a wildlife animal called `name` live.
fn roster_allows(roster: Option<&RosterFilter>, name: &str) -> bool {
    match roster {
        None => true,
        Some(RosterFilter::Whitelist(list)) => list.iter().any(|n| same(n, name)),
        Some(RosterFilter::Blacklist(list)) => !list.iter().any(|n| same(n, name)),
    }
}

impl Hunt {
    /// Applies `plan`'s loadout and wildlife on `area`. Runs after the
    /// weapons are locked to the mission's.
    pub(super) fn apply_loadout(&mut self, area: &Area, plan: &MissionPlan) {
        for limit in &plan.weapon_limits {
            self.limit_weapon(limit);
        }
        self.filter_wildlife(plan.roster.as_ref(), plan.ambients);
        for pin in &plan.pins {
            self.pin_dino(area, pin);
        }
    }

    /// Sets a carried weapon's rounds and tranquilizer setting; a weapon the
    /// hunter does not carry is skipped.
    fn limit_weapon(&mut self, limit: &WeaponLimit) {
        let Some(i) = self.weapons.carried_named(&limit.name) else {
            return;
        };
        if let Some(on) = limit.tranq {
            self.weapons.set_tranq(i, on);
        }
        if let Some(rounds) = limit.ammo {
            self.weapons.set_rounds(i, rounds);
        }
    }

    /// Removes the wildlife that the roster rules out. An ambient animal
    /// follows `ambients` when that is set, else the roster. Wave animals
    /// and anything already placed for the mission are left alone.
    fn filter_wildlife(&mut self, roster: Option<&RosterFilter>, ambients: Option<bool>) {
        if roster.is_none() && ambients.is_none() {
            return;
        }
        for i in (0..self.herd.chars.len()).rev() {
            let c = &self.herd.chars[i];
            if c.wave > 0 {
                continue;
            }
            let Some(sp) = self.herd.species.get(c.ctype) else {
                continue;
            };
            let keep = match ambients {
                Some(on) if sp.info.ai < AMBIENT_AI => on,
                _ => roster_allows(roster, &sp.info.name),
            };
            if !keep {
                self.remove_character(i);
            }
        }
    }

    /// Places one pinned dinosaur at the centre of its cell, exactly, as the
    /// benchmark casts one. A pin that cannot stand there is logged and left
    /// out; the recipe check reports it at build time.
    fn pin_dino(&mut self, area: &Area, pin: &DinoPin) {
        let Some(ct) = species_named(&self.herd.species, &pin.species) else {
            #[cfg(feature = "std")]
            {
                tracing::warn!(animal = %pin.species, "mission: pinned animal is not in this game");
            }
            return;
        };
        let p = [
            (pin.cell[0] as f32 + 0.5) * CELL,
            (pin.cell[1] as f32 + 0.5) * CELL,
        ];
        if self.cast_at(area, ct, p).is_none() {
            #[cfg(feature = "std")]
            {
                tracing::warn!(animal = %pin.species, cell = ?pin.cell, "mission: pinned animal cannot stand there; left out");
            }
        }
    }
}

impl Weapons {
    /// The index of the carried weapon called `name` (case ignored).
    fn carried_named(&self, name: &str) -> Option<usize> {
        (0..self.info.len().min(Bits::LEN))
            .find(|&i| self.present.has(i) && same(&self.info[i].name, name))
    }

    /// Sets carried weapon `i`'s rounds to `total`, keeping those already
    /// chambered. The spare magazine is emptied, as the dart split does.
    fn set_rounds(&mut self, i: usize, total: u32) {
        let total = total.min(i32::MAX as u32) as i32;
        if self.info[i].chambers() {
            let chambered = self.chambered[i].min(total);
            self.chambered[i] = chambered;
            self.shots_left[i] = total - chambered;
            self.ammo_mag[i] = 0;
            self.mag_shots[i] = 0;
        } else {
            self.shots_left[i] = total;
            self.ammo_mag[i] = 0;
        }
    }

    /// Whether carried weapon `i` may fire tranquilizers.
    fn set_tranq(&mut self, i: usize, on: bool) {
        self.info[i].allow_tranq = on;
    }
}
