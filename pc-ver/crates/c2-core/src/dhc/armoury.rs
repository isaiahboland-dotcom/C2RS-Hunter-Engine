//! The Field Guide's armoury files (DHC OS on PC and Android): what the
//! terminal says about one weapon of the catalog, from its `_RES.TXT`
//! entry, the island rules and the hunter's record. The areas it is
//! restricted to are links to their surveys, in [`links`]'s order.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::specimen::{areas_allowing, length, Line};
use super::{Catalog, Rules, Tab};
use crate::record::Record;

/// One weapon's facts, as the platform read them (`WeaponInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arm {
    /// `shots`: rounds carried (0: not given).
    pub rounds: i32,
    /// `reload`: rounds per magazine (0: none).
    pub magazine: i32,
    /// `trace`: pellets per shot.
    pub pellets: i32,
    pub scope: bool,
    /// Fires under water (the Modder's Edition's `harpoon`).
    pub harpoon: bool,
    /// `c2rs_allow_tranq`: may fire darts.
    pub tranq: bool,
    /// `c2rs_allow_trophy`: its kills go to the trophy room.
    pub trophy: bool,
}

impl Default for Arm {
    fn default() -> Self {
        Arm {
            rounds: 0,
            magazine: 0,
            pellets: 1,
            scope: false,
            harpoon: false,
            tranq: true,
            trophy: true,
        }
    }
}

/// The files weapon `weapon`'s armoury file links to: the areas whose
/// island rules issue it, only when that is not every area.
pub fn links(cat: &Catalog, rules: &Rules, weapon: usize) -> Vec<(Tab, usize)> {
    areas_allowing(cat, rules, Tab::Arms, weapon, None)
        .unwrap_or_default()
        .into_iter()
        .map(|a| (Tab::Area, a))
        .collect()
}

impl Arm {
    /// Weapon `weapon`'s file: its specifications, price, its restrictions
    /// and the areas that issue it (links) when the recipe sets any, and
    /// the hunter's record with it (`rec`; none: no hunter signed in).
    /// `us`: US units.
    pub fn lines(
        &self,
        cat: &Catalog,
        rules: &Rules,
        weapon: usize,
        rec: Option<&Record>,
        us: bool,
    ) -> Vec<Line> {
        let Some(it) = cat.weapons.get(weapon) else {
            return Vec::new();
        };
        let mut v = vec![Line::Head(crate::text::tr(
            crate::text::Key::DhcOsSpecifications,
        ))];
        if self.rounds > 0 {
            v.push(Line::Fact(
                crate::text::tr(crate::text::Key::DhcOsRounds),
                self.rounds.to_string(),
            ));
        }
        if self.magazine > 0 {
            v.push(Line::Fact(
                crate::text::tr(crate::text::Key::DhcOsMagazine),
                self.magazine.to_string(),
            ));
        }
        if self.pellets > 1 {
            v.push(Line::Fact(
                crate::text::tr(crate::text::Key::DhcOsPellets),
                crate::text::trf(crate::text::Key::DhcOsPerShot, &[&self.pellets]),
            ));
        }
        if self.scope {
            v.push(Line::Fact(
                crate::text::tr(crate::text::Key::DhcOsOptics),
                crate::text::tr(crate::text::Key::DhcOsTelescopicSight).into(),
            ));
        }
        if self.harpoon {
            v.push(Line::Fact(
                crate::text::tr(crate::text::Key::DhcOsWater),
                crate::text::tr(crate::text::Key::DhcOsFiresBelowTheSurface).into(),
            ));
        }
        v.push(Line::Blank);
        v.push(Line::Head(crate::text::tr(
            crate::text::Key::DhcOsLicensing,
        )));
        v.push(Line::Fact(
            crate::text::tr(crate::text::Key::DhcOsPrice),
            crate::text::trf(crate::text::Key::DhcOsPts, &[&it.price]),
        ));
        // Restrictions and authorised areas show only when the recipe's
        // settings set them (weapon restrictions, the island rules).
        if !self.tranq || !self.trophy {
            v.push(Line::Blank);
            v.push(Line::Head(crate::text::tr(
                crate::text::Key::DhcOsRestrictions,
            )));
            if !self.tranq {
                v.push(Line::Fact(
                    crate::text::tr(crate::text::Key::DhcOsTranq),
                    crate::text::tr(crate::text::Key::DhcOsDartsNotPermitted).into(),
                ));
            }
            if !self.trophy {
                v.push(Line::Fact(
                    crate::text::tr(crate::text::Key::DhcOsTrophies),
                    crate::text::tr(crate::text::Key::DhcOsKillsAreNotKept).into(),
                ));
            }
        }
        match areas_allowing(cat, rules, Tab::Arms, weapon, None) {
            None => {}
            Some(a) if a.is_empty() => {
                v.push(Line::Blank);
                v.push(Line::Head(crate::text::tr(
                    crate::text::Key::DhcOsAuthorisedAreas,
                )));
                v.push(Line::Item(
                    crate::text::tr(crate::text::Key::DhcOsNoAuthorisedArea).into(),
                ));
            }
            Some(_) => {
                v.push(Line::Blank);
                v.push(Line::Head(crate::text::tr(
                    crate::text::Key::DhcOsAuthorisedAreas,
                )));
                v.extend(
                    links(cat, rules, weapon)
                        .iter()
                        .enumerate()
                        .map(|(k, &(_, a))| {
                            let name = cat.areas.get(a).map_or("", |x| x.name.as_str());
                            Line::Link(k, name.trim().to_uppercase())
                        }),
                );
            }
        }
        v.push(Line::Blank);
        v.push(Line::Head(crate::text::tr(
            crate::text::Key::DhcOsHunterRecords,
        )));
        let Some(rec) = rec else {
            v.push(Line::Item(
                crate::text::tr(crate::text::Key::DhcOsNoHunterSignedIn).into(),
            ));
            return v;
        };
        let brought = rec.brought(&it.name);
        if brought > 0 {
            v.push(Line::Fact(
                crate::text::tr(crate::text::Key::DhcOsBrought),
                crate::text::trf(crate::text::Key::DhcOsHunts2, &[&brought]),
            ));
        }
        let (fired, hits) = rec.shots_with(&it.name);
        if fired > 0 {
            v.push(Line::Fact(
                crate::text::tr(crate::text::Key::DhcOsFired),
                crate::text::trf(crate::text::Key::DhcOsRounds2, &[&fired]),
            ));
            v.push(Line::Fact(
                crate::text::tr(crate::text::Key::DhcOsMissed),
                fired.saturating_sub(hits).to_string(),
            ));
            let pct = hits as f32 * 100.0 / fired as f32;
            v.push(Line::Fact(
                crate::text::tr(crate::text::Key::DhcOsAccuracy),
                format!("{pct:.0}%"),
            ));
        }
        let kills: Vec<_> = rec.kills_with(&it.name).collect();
        if kills.is_empty() {
            v.push(Line::Item(
                crate::text::tr(crate::text::Key::DhcOsNoKillsOnFile).into(),
            ));
            return v;
        }
        v.push(Line::Fact(
            crate::text::tr(crate::text::Key::DhcOsKills),
            kills.len().to_string(),
        ));
        if let Some(k) = kills.iter().max_by(|a, b| a.range.total_cmp(&b.range)) {
            let s: String = format!(
                "{} ({})",
                length(k.range, us),
                k.animal.trim().to_uppercase()
            );
            v.push(Line::Fact(
                crate::text::tr(crate::text::Key::DhcOsLongShot),
                s,
            ));
        }
        v
    }
}
