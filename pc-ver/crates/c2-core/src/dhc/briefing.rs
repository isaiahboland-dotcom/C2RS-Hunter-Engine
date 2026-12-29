//! What a mission's briefing says before the hunt: the dinosaurs it can
//! showcase, each gun with its ammunition and whether it fires
//! tranquilizers, the start and exit points for the map, and the rules as
//! text lines. The figures come from the plan the hunt plays
//! ([`Missions::plan`]), so the briefing and the hunt agree. No rendering:
//! each platform draws it in its own menu's look.

use alloc::string::String;
use alloc::vec::Vec;

use c2_formats::mission::{HordeFinish, MissionKind, TrophyFinish};

use super::missions::Missions;
use super::{Catalog, Tab};
use crate::game::mission::{roster_allows, MissionZone};
use crate::game::mission_hud::{clock, kind_label};
use crate::game::MissionPlan;
use crate::text::{tr, trf, Key};

/// What a gun of the catalog has of its own, as the platform read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GunFacts {
    /// Rounds of a full load (0: not known).
    pub rounds: i32,
    /// `c2rs_allow_tranq`: may fire darts.
    pub tranq: bool,
}

impl Default for GunFacts {
    fn default() -> Self {
        Self {
            rounds: 0,
            tranq: true,
        }
    }
}

/// How a gun of the mission fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tranq {
    Off,
    On,
    /// Multi ammo's Half tranq: half of the load is darts.
    Half,
}

/// An animal the hunt may bring that the mission does not list, as the
/// platform found it ([`crate::game::mission::strays`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extra {
    /// The name the platform's hunt menu has for it, else its own.
    pub name: String,
    /// Its character's name, which the mission may hide it by.
    pub own: String,
}

/// Why a dinosaur is in the showcase (a species can be there for more than
/// one reason).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Role {
    pub boss: bool,
    /// How many of it the mission asks for (0: none by name).
    pub kills: u32,
    /// It counts toward kills of any of the mission's animals.
    pub any: bool,
    /// Placed at a cell of its own.
    pub placed: bool,
    /// It comes with the waves.
    pub waves: bool,
    /// The hunter has no licence for it: the mission does not make it a
    /// target.
    pub unlicensed: bool,
}

/// A dinosaur the briefing can showcase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Show {
    pub name: String,
    /// Its place in [`Catalog::animals`] (none: the menu does not list it).
    pub item: Option<usize>,
    pub role: Role,
}

/// A gun the hunter carries on the mission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gun {
    /// Its place in [`Catalog::weapons`].
    pub item: usize,
    pub name: String,
    /// The rounds it starts with (none: a full load of unknown size).
    pub rounds: Option<u32>,
    pub tranq: Tranq,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Briefing {
    pub title: String,
    /// The kind's label (none for a trophy mission).
    pub kind: Option<&'static str>,
    pub hard: bool,
    /// Every dinosaur the hunt may bring but background wildlife and the
    /// ones the mission hides; empty when it hides all of them.
    pub shows: Vec<Show>,
    pub guns: Vec<Gun>,
    /// Where the hunter may start, cells (empty: the map's own start).
    pub starts: Vec<[f32; 2]>,
    /// Where the hunter may finish, with their sizes in cells.
    pub exits: Vec<MissionZone>,
    /// The goal first, then the limits, then the rest.
    pub rules: Vec<String>,
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

impl Role {
    /// The label under the dinosaur ("BOSS / TARGET x2").
    pub fn label(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.boss {
            parts.push(tr(Key::MissionsBriefBoss).into());
        }
        if self.kills > 0 {
            parts.push(trf(Key::MissionsBriefTarget, &[&self.kills]));
        } else if self.any {
            parts.push(tr(Key::MissionsBriefTargetAny).into());
        }
        if self.placed {
            parts.push(tr(Key::MissionsBriefPlaced).into());
        }
        if self.waves {
            parts.push(tr(Key::MissionsBriefWaves).into());
        }
        if self.unlicensed {
            parts.push(tr(Key::MissionsBriefUnlicensed).into());
        }
        if parts.is_empty() {
            parts.push(tr(Key::MissionsBriefWildlife).into());
        }
        parts.join(" / ")
    }
}

impl Gun {
    /// The rounds it starts with, as text.
    pub fn ammo(&self) -> String {
        match self.rounds {
            Some(n) => trf(Key::MissionsBriefRounds, &[&n]),
            None => tr(Key::MissionsBriefFullLoad).into(),
        }
    }

    pub fn tranq_label(&self) -> &'static str {
        tr(match self.tranq {
            Tranq::Off => Key::MissionsBriefTranqOff,
            Tranq::On => Key::MissionsBriefTranqOn,
            Tranq::Half => Key::MissionsBriefTranqHalf,
        })
    }
}

/// The dinosaurs mission `i` can showcase, each species once: the boss, the
/// ones it asks for, the placed ones, the waves', the mission's other
/// animals, then the `extra` ones its hunt may bring. Left out are the ones
/// the mission hides ([`c2_formats::mission::Mission::hides`]) and those of
/// its animals that its roster keeps off the map.
pub fn shows(missions: &Missions, i: usize, cat: &Catalog, extra: &[Extra]) -> Vec<Show> {
    let Some(e) = missions.list.get(i) else {
        return Vec::new();
    };
    let m = &e.mission;
    let licensed = missions.loadout(i, cat).map_or(Vec::new(), |l| l.animals);
    let mut out: Vec<Show> = Vec::new();
    let mut add = |name: &str, set: &dyn Fn(&mut Role)| {
        if name.trim().is_empty() || m.hides(name) {
            return;
        }
        let at = match out.iter().position(|s| same(&s.name, name)) {
            Some(at) => at,
            None => {
                let item = cat.animals.iter().position(|a| same(&a.name, name));
                out.push(Show {
                    name: name.trim().into(),
                    item,
                    role: Role {
                        unlicensed: !item.is_some_and(|k| licensed.contains(&k)),
                        ..Role::default()
                    },
                });
                out.len() - 1
            }
        };
        set(&mut out[at].role);
    };
    let (boss, pool) = match &m.kind {
        MissionKind::Horde { boss, pool, .. } => (boss.as_ref(), pool.as_slice()),
        MissionKind::Extract { boss } => (boss.as_ref(), &[][..]),
        MissionKind::Defend { pool, .. } => (None, pool.as_slice()),
        MissionKind::Trophy { .. } => (None, &[][..]),
    };
    if let Some(b) = boss {
        add(&b.species, &|r| r.boss = true);
    }
    // Only a trophy mission asks for its kills.
    let trophy = matches!(m.kind, MissionKind::Trophy { .. });
    for k in m.kills.iter().filter(|_| trophy) {
        if k.name.trim().is_empty() {
            for a in &m.animals {
                add(a, &|r| r.any = true);
            }
        } else {
            add(&k.name, &|r| r.kills += k.count);
        }
    }
    for p in &m.pins {
        add(&p.species, &|r| r.placed = true);
    }
    for e in pool {
        add(&e.species, &|r| r.waves = true);
    }
    for a in &m.animals {
        if roster_allows(m.roster.as_ref(), a) {
            add(a, &|_| {});
        }
    }
    for x in extra.iter().filter(|x| !m.hides(&x.own)) {
        add(&x.name, &|_| {});
    }
    // One the menu does not list goes last.
    out.sort_by_key(|s| s.item.is_none());
    out
}

/// The rounds and tranquilizer setting gun `name` starts with: what
/// `Hunt::start_mission` gives it. The mission's setting counts, else the
/// gun's own; `half`: multi ammo splits the loads that have darts.
fn gun(
    plan: &MissionPlan,
    item: usize,
    name: &str,
    own: GunFacts,
    double: bool,
    half: bool,
) -> Gun {
    let limit = plan.limit_for(name);
    let tranq = match limit.and_then(|l| l.tranq).unwrap_or(own.tranq) {
        false => Tranq::Off,
        true if half => Tranq::Half,
        true => Tranq::On,
    };
    let full = u32::try_from(own.rounds).ok().filter(|&n| n > 0).map(|n| {
        if double {
            n.saturating_mul(2)
        } else {
            n
        }
    });
    Gun {
        item,
        name: name.trim().into(),
        rounds: limit.and_then(|l| l.ammo).or(full),
        tranq,
    }
}

/// How the mission is won.
fn goal(plan: &MissionPlan, exits: bool, out: &mut Vec<String>) {
    match &plan.kind {
        MissionKind::Trophy { finish } => {
            for k in &plan.kills {
                out.push(if k.name.trim().is_empty() {
                    trf(Key::MissionsBriefHuntAny, &[&k.count])
                } else {
                    trf(Key::MissionsBriefHunt, &[&k.count, &k.name.trim()])
                });
            }
            if *finish == Some(TrophyFinish::OnKill) {
                out.push(tr(Key::MissionsBriefEndsOnKills).into());
            } else if exits && plan.kills.is_empty() {
                out.push(tr(Key::MissionsBriefReachExit).into());
            } else if exits {
                out.push(tr(Key::MissionsBriefThenExit).into());
            }
        }
        MissionKind::Extract { .. } => out.push(tr(Key::MissionsBriefReachExit).into()),
        MissionKind::Defend { .. } => out.push(tr(Key::MissionsBriefDefend).into()),
        MissionKind::Horde { finish, .. } => out.push(match finish {
            HordeFinish::Timer => tr(Key::MissionsBriefSurvive).into(),
            HordeFinish::KillCount(n) => trf(Key::MissionsBriefKillWaves, &[n]),
            HordeFinish::Extract => tr(Key::MissionsBriefReachExit).into(),
        }),
    }
}

fn rules(plan: &MissionPlan, exits: &[MissionZone], time: usize, guns: &[Gun]) -> Vec<String> {
    let mut out = Vec::new();
    goal(plan, !exits.is_empty(), &mut out);
    if let Some(hold) = exits.iter().map(|z| z.hold_s).find(|&s| s > 0) {
        out.push(trf(Key::MissionsBriefHold, &[&hold]));
    }
    out.push(if plan.limit_s > 0 {
        trf(Key::MissionsBriefLimit, &[&clock(plan.limit_s)])
    } else {
        tr(Key::MissionsNoTimeLimit).into()
    });
    if let MissionKind::Horde {
        wave_s, resupply_s, ..
    }
    | MissionKind::Defend {
        wave_s, resupply_s, ..
    } = &plan.kind
    {
        if *wave_s > 0 {
            out.push(trf(Key::MissionsBriefWaveEvery, &[&clock(*wave_s)]));
        }
        if *resupply_s > 0 {
            out.push(trf(Key::MissionsBriefResupplyEvery, &[&clock(*resupply_s)]));
        }
    }
    let when = tr([Key::MainMenuDawn, Key::MainMenuDay, Key::MainMenuNight][time.min(2)]);
    out.push(trf(Key::MissionsBriefTime, &[&when]));
    let gear: Vec<&str> = plan
        .equipment
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if gear.is_empty() {
        out.push(tr(Key::MissionsBriefNoGear).into());
    } else {
        out.push(trf(Key::MissionsGear, &[&gear.join(", ")]));
    }
    out.push(
        tr(if plan.escape_normal {
            Key::MissionsBriefEscapeNormal
        } else {
            Key::MissionsBriefEscapeFails
        })
        .into(),
    );
    out.push(
        tr(if plan.trophies {
            Key::MissionsBriefTrophiesKept
        } else {
            Key::MissionsBriefTrophiesNot
        })
        .into(),
    );
    // A tranquilized animal is not a kill.
    let asked = matches!(plan.kind, MissionKind::Trophy { .. }) && !plan.kills.is_empty();
    if asked && guns.iter().any(|g| g.tranq != Tranq::Off) {
        out.push(tr(Key::MissionsBriefTranqNoCount).into());
    }
    out
}

impl Briefing {
    /// Mission `i`'s briefing. `extra`: the animals its hunt may bring that
    /// it does not list; `half`: multi ammo is on and answers Half tranq (the
    /// hunter's tranquilizer option does not matter); `facts` tells what
    /// weapon `n` of the catalog has of its own.
    /// `None`: no such mission, or the catalog cannot play it.
    pub fn new(
        missions: &Missions,
        i: usize,
        cat: &Catalog,
        extra: &[Extra],
        half: bool,
        facts: &dyn Fn(usize) -> GunFacts,
    ) -> Option<Self> {
        let plan = missions.plan(i)?;
        let l = missions.loadout(i, cat)?;
        let mission = &missions.list.get(i)?.mission;
        let double = l
            .equipment
            .iter()
            .filter_map(|&k| cat.list(Tab::Gear).get(k))
            .any(|it| same(&it.name, "Double Ammo"));
        let guns: Vec<Gun> = l
            .weapons
            .iter()
            .filter_map(|&k| {
                let it = cat.weapons.get(k)?;
                Some(gun(&plan, k, &it.name, facts(k), double, half))
            })
            .collect();
        let exits = plan.exit_points();
        let rules = rules(&plan, &exits, l.time, &guns);
        Some(Briefing {
            title: plan.title.clone(),
            kind: kind_label(&plan.kind),
            hard: mission.hard,
            shows: shows(missions, i, cat, extra),
            guns,
            starts: plan.entries.clone(),
            exits,
            rules,
        })
    }
}

#[cfg(test)]
#[path = "tests/briefing.rs"]
mod tests;
