//! A recipe mission's kind: the flat `type`, the table that holds each
//! kind's settings, and the settings every kind may have. [`convert`] gives
//! the file's terms; [`check`] reports what the game would not use. Both read
//! a mission's kind the same way, so a setting that the check calls ignored
//! is also left out of the file.
//!
//! ```toml
//! [[settings.world.missions]]
//! id = "night-horde"
//! type = "horde"                 # trophy (default), horde, extract or defend
//! area = "Vengar Peninsula"
//! time_limit = 300               # the clock; a horde's unset clock is 300
//! start_at = [120, 80]           # the hunter's cell, instead of an entry
//! ambients = false
//! weapon_limits = [{ name = "Shotgun", ammo = 10, tranq = false }]
//! dinos = [{ at = [140, 90], species = "Tyrannosaurus Rex" }]
//! hidden_dinos = ["Moa"]         # not shown in the briefing
//! hide_all_dinos = false         # true: none is, but the ones to kill
//!
//! [settings.world.missions.horde]
//! wave_every = 30                # seconds (default 30)
//! resupply = 120                 # seconds between refills; 0 or unset: none
//! finish = "timer"               # "timer" (default), "extract" or "kills"
//! kill_count = 10                # with finish = "kills"
//! pool = [{ from_wave = 1, species = "Velociraptor" }]
//!
//! [settings.world.missions.horde.boss]
//! species = "Tyrannosaurus Rex"
//! at = [300, 400]                # optional
//! speed = 150                    # percent (default 100)
//! health = "one-shot"            # "one-shot", "invincible", or health_pct
//! health_pct = 250               # percent (default 100)
//! ```

use serde::{Deserialize, Serialize};

use c2_formats::map::MAP_SIZE;
use c2_formats::mission as fmt;

use super::{area, same, Mission};
use crate::validate::Names;

/// The clock of a horde or a defend that names none, seconds: the clock is
/// the win of a timer horde and of a defend.
pub const HORDE_CLOCK: u32 = 300;

/// The kinds a recipe may name in `type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Trophy,
    Horde,
    Extract,
    Defend,
}

impl Kind {
    /// `type` as written, in any case; empty: trophy. None: not a kind.
    pub fn parse(v: &str) -> Option<Self> {
        match v.trim().to_ascii_lowercase().as_str() {
            "" | "trophy" => Some(Self::Trophy),
            "horde" => Some(Self::Horde),
            "extract" => Some(Self::Extract),
            "defend" => Some(Self::Defend),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Trophy => "trophy",
            Self::Horde => "horde",
            Self::Extract => "extract",
            Self::Defend => "defend",
        }
    }
}

/// `[...missions.trophy]`: the win of a trophy mission.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trophy {
    /// `on_kill` or `kill_and_extract`; unset: the kills, and an exit when
    /// the mission has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish: Option<String>,
}

/// `[...missions.horde]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Horde {
    /// Seconds between waves (default 30).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wave_every: Option<u32>,
    /// Seconds between refills of the guns; unset or 0: none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resupply: Option<u32>,
    /// `timer` (default), `extract` or `kills`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish: Option<String>,
    /// The kills that win, with `finish = "kills"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kill_count: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pool: Vec<Pool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boss: Option<Boss>,
}

/// `[...missions.extract]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extract {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boss: Option<Boss>,
}

/// `[...missions.defend]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Defend {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wave_every: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resupply: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pool: Vec<Pool>,
    /// The guarded area; required.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard: Option<Shape>,
    /// Where the waves come from; unset: the game's choice. One cell of
    /// clear ground is kept from the guarded area.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spawn: Option<Shape>,
}

/// A dinosaur that joins the wave pool from a wave on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pool {
    /// The first wave it appears in (from 1).
    pub from_wave: u16,
    pub species: String,
}

/// A boss dinosaur.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Boss {
    pub species: String,
    /// The cell it is placed at; unset: placed with the wave.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[i32; 2]>,
    /// Percent of the species' speed (default 100).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<u32>,
    /// `one-shot` or `invincible`; unset: `health_pct`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health: Option<String>,
    /// Percent of the species' health (default 100).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_pct: Option<u32>,
}

/// A drawn area: `shape = "circle"` with `at` and `radius`, or
/// `shape = "polygon"` with `points`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shape {
    pub shape: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[i32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<[i32; 2]>,
}

/// `[...missions.zone]`: the mission's own extraction zone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Zone {
    /// The zone's centre cell (required).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[i32; 2]>,
    /// Cells (default 6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<u32>,
    /// Seconds the hunter must stay inside (default 0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold: Option<u32>,
}

/// `[...missions.roster]`: which species the wildlife may be.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Roster {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub whitelist: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blacklist: Vec<String>,
}

/// A dinosaur placed at an exact cell (`dinos`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dino {
    pub at: Option<[i32; 2]>,
    pub species: String,
}

/// The rounds and tranquilizer setting of one weapon (`weapon_limits`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeaponLimit {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ammo: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tranq: Option<bool>,
}

/// The file's terms for a mission's kind and its shared settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    pub kind: fmt::MissionKind,
    pub spawn_pin: Option<[i32; 2]>,
    pub extract_zone: Option<fmt::ExtractZone>,
    pub pins: Vec<fmt::DinoPin>,
    pub roster: Option<fmt::RosterFilter>,
    pub ambients: Option<bool>,
    pub weapon_limits: Vec<fmt::WeaponLimit>,
    pub hidden: fmt::Hidden,
}

/// Whether `m` uses any key that only the kinds bring (schema 4).
pub fn uses_kinds(m: &Mission) -> bool {
    !m.kind.trim().is_empty()
        || m.start_at.is_some()
        || !m.dinos.is_empty()
        || m.ambients.is_some()
        || !m.weapon_limits.is_empty()
        || m.hide_all_dinos
        || !m.hidden_dinos.is_empty()
        || m.zone.is_some()
        || m.roster.is_some()
        || m.trophy.is_some()
        || m.horde.is_some()
        || m.extract.is_some()
        || m.defend.is_some()
}

/// The kind of `m` and the settings that go with it; None: the kind is not
/// one, or a required setting is missing or unusable (`check` says which).
pub fn convert(m: &Mission) -> Option<Converted> {
    let kind = Kind::parse(&m.kind)?;
    let kind_fmt = match kind {
        Kind::Trophy => fmt::MissionKind::Trophy {
            finish: trophy_finish(m.trophy.as_ref().and_then(|t| t.finish.as_deref())),
        },
        Kind::Horde => {
            let h = m.horde.clone().unwrap_or_default();
            fmt::MissionKind::Horde {
                wave_s: wave_s(h.wave_every),
                pool: pool(&h.pool),
                resupply_s: resupply(h.resupply),
                finish: horde_finish(&h, !m.exits.is_empty() || m.zone.is_some()),
                boss: h.boss.as_ref().and_then(boss),
            }
        }
        Kind::Extract => fmt::MissionKind::Extract {
            boss: m
                .extract
                .as_ref()
                .and_then(|e| e.boss.as_ref())
                .and_then(boss),
        },
        Kind::Defend => {
            let d = m.defend.clone().unwrap_or_default();
            fmt::MissionKind::Defend {
                wave_s: wave_s(d.wave_every),
                pool: pool(&d.pool),
                resupply_s: resupply(d.resupply),
                area: Some(d.guard.as_ref().and_then(shape)?),
                spawn: d.spawn.as_ref().and_then(shape),
            }
        }
    };
    if kind == Kind::Extract && m.zone.is_none() && m.exits.is_empty() {
        return None;
    }
    Some(Converted {
        kind: kind_fmt,
        spawn_pin: m.start_at.filter(|c| on_map(*c)),
        extract_zone: m.zone.as_ref().and_then(zone),
        pins: m
            .dinos
            .iter()
            .filter_map(|d| {
                let (cell, species) = (d.at.filter(|c| on_map(*c))?, d.species.trim());
                (!species.is_empty()).then(|| fmt::DinoPin {
                    cell,
                    species: species.into(),
                })
            })
            .collect(),
        roster: m.roster.as_ref().and_then(roster),
        ambients: m.ambients,
        weapon_limits: m
            .weapon_limits
            .iter()
            .filter(|w| !w.name.trim().is_empty())
            .map(|w| fmt::WeaponLimit {
                name: w.name.trim().into(),
                ammo: w
                    .ammo
                    .map(|a| a.clamp(fmt::AMMO_RANGE.0, fmt::AMMO_RANGE.1)),
                tranq: w.tranq,
            })
            .collect(),
        hidden: fmt::Hidden {
            all: m.hide_all_dinos,
            species: super::clean(&m.hidden_dinos),
        },
    })
}

/// The clock of `m`'s mission in seconds (0: none). A horde or a defend runs
/// [`HORDE_CLOCK`] unless its `time_limit` is a positive number.
pub fn clock(m: &Mission) -> u32 {
    let limit = m.time_limit;
    if matches!(Kind::parse(&m.kind), Some(Kind::Horde | Kind::Defend)) {
        return match limit {
            Some(s) if s > 0 => s.clamp(fmt::LIMIT_RANGE.0, fmt::LIMIT_RANGE.1),
            _ => HORDE_CLOCK,
        };
    }
    limit
        .filter(|s| *s > 0)
        .map_or(0, |s| s.clamp(fmt::LIMIT_RANGE.0, fmt::LIMIT_RANGE.1))
}

fn on_map(c: [i32; 2]) -> bool {
    let n = MAP_SIZE as i32;
    (0..n).contains(&c[0]) && (0..n).contains(&c[1])
}

fn trophy_finish(v: Option<&str>) -> Option<fmt::TrophyFinish> {
    match v?.trim().to_ascii_lowercase().as_str() {
        "on_kill" => Some(fmt::TrophyFinish::OnKill),
        "kill_and_extract" => Some(fmt::TrophyFinish::KillAndExtract),
        _ => None,
    }
}

fn horde_finish(h: &Horde, has_extraction: bool) -> fmt::HordeFinish {
    match h.finish.as_deref().map(|f| f.trim().to_ascii_lowercase()) {
        Some(f) if f == "extract" && has_extraction => fmt::HordeFinish::Extract,
        Some(f) if f == "kills" => match h.kill_count {
            Some(n) => fmt::HordeFinish::KillCount(n.clamp(fmt::KILL_RANGE.0, fmt::KILL_RANGE.1)),
            None => fmt::HordeFinish::Timer,
        },
        _ => fmt::HordeFinish::Timer,
    }
}

fn wave_s(v: Option<u32>) -> u32 {
    v.map_or(fmt::WAVE_DEFAULT, |s| {
        s.clamp(fmt::WAVE_RANGE.0, fmt::WAVE_RANGE.1)
    })
}

fn resupply(v: Option<u32>) -> u32 {
    v.unwrap_or(0).min(fmt::RESUPPLY_MAX)
}

fn pool(list: &[Pool]) -> Vec<fmt::PoolEntry> {
    list.iter()
        .filter(|p| !p.species.trim().is_empty())
        .map(|p| fmt::PoolEntry {
            from_wave: p
                .from_wave
                .clamp(fmt::POOL_WAVE_RANGE.0, fmt::POOL_WAVE_RANGE.1),
            species: p.species.trim().into(),
        })
        .collect()
}

fn boss(b: &Boss) -> Option<fmt::BossDino> {
    let species = b.species.trim();
    if species.is_empty() {
        return None;
    }
    let health = match health_word(b.health.as_deref()) {
        Some(HealthWord::OneShot) => fmt::BossHealth::OneShot,
        Some(HealthWord::Invincible) => fmt::BossHealth::Invincible,
        None => {
            let pct = b.health_pct.unwrap_or(100);
            fmt::BossHealth::ScalePct(pct.clamp(
                u32::from(fmt::BOSS_HEALTH_RANGE.0),
                u32::from(fmt::BOSS_HEALTH_RANGE.1),
            ) as u16)
        }
    };
    let speed = b.speed.unwrap_or(u32::from(fmt::BOSS_SPEED_DEFAULT));
    Some(fmt::BossDino {
        species: species.into(),
        cell: b.at.filter(|c| on_map(*c)),
        speed_pct: speed.clamp(
            u32::from(fmt::BOSS_SPEED_RANGE.0),
            u32::from(fmt::BOSS_SPEED_RANGE.1),
        ) as u16,
        health,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HealthWord {
    OneShot,
    Invincible,
}

/// `one-shot` (or `one_shot`) and `invincible`; other words are none.
fn health_word(v: Option<&str>) -> Option<HealthWord> {
    match v?.trim().to_ascii_lowercase().as_str() {
        "one-shot" | "one_shot" => Some(HealthWord::OneShot),
        "invincible" => Some(HealthWord::Invincible),
        _ => None,
    }
}

/// A drawn shape in the file's terms; None when it is incomplete, or
/// leaves the map.
pub(super) fn shape(s: &Shape) -> Option<fmt::DefendArea> {
    match s.shape.trim().to_ascii_lowercase().as_str() {
        "circle" => {
            let cell = s.at.filter(|c| on_map(*c))?;
            let radius = s
                .radius?
                .clamp(fmt::DEFEND_RADIUS_RANGE.0, fmt::DEFEND_RADIUS_RANGE.1);
            Some(fmt::DefendArea::Circle { cell, radius })
        }
        "polygon" => (s.points.len() >= 3 && s.points.iter().all(|c| on_map(*c)))
            .then(|| fmt::DefendArea::Polygon(s.points.clone())),
        _ => None,
    }
}

fn zone(z: &Zone) -> Option<fmt::ExtractZone> {
    Some(fmt::ExtractZone {
        cell: z.at.filter(|c| on_map(*c))?,
        radius: z
            .radius
            .unwrap_or(u32::from(fmt::ZONE_RADIUS_DEFAULT))
            .clamp(fmt::ZONE_RADIUS_RANGE.0, fmt::ZONE_RADIUS_RANGE.1) as u8,
        hold_s: z.hold.unwrap_or(0).min(fmt::HOLD_MAX),
    })
}

fn roster(r: &Roster) -> Option<fmt::RosterFilter> {
    let names = |list: &[String]| -> Vec<String> {
        list.iter()
            .map(|n| n.trim())
            .filter(|n| !n.is_empty())
            .map(String::from)
            .collect()
    };
    if !r.whitelist.is_empty() {
        Some(fmt::RosterFilter::Whitelist(names(&r.whitelist)))
    } else if !r.blacklist.is_empty() {
        Some(fmt::RosterFilter::Blacklist(names(&r.blacklist)))
    } else {
        None
    }
}

/// The checks on `m`'s kind and its settings, as warnings under `at`.
/// `names`: the built game's (none: species and weapons are not checked).
pub(super) fn check(
    m: &Mission,
    at: &str,
    names: Option<&Names>,
    warn: &mut dyn FnMut(String, String),
) {
    if !m.kind.trim().is_empty() && Kind::parse(&m.kind).is_none() {
        warn(
            format!("{at}.type"),
            format!(
                "{:?} is not trophy, horde, extract or defend; the mission is skipped",
                m.kind
            ),
        );
        return;
    }
    let kind = Kind::parse(&m.kind).unwrap_or(Kind::Trophy);
    for (name, present) in [
        ("trophy", m.trophy.is_some()),
        ("horde", m.horde.is_some()),
        ("extract", m.extract.is_some()),
        ("defend", m.defend.is_some()),
    ] {
        if present && name != kind.word() {
            warn(
                format!("{at}.{name}"),
                format!("this table belongs to a {name} mission; ignored"),
            );
        }
    }
    if kind != Kind::Trophy && !m.kills.is_empty() {
        warn(
            format!("{at}.kills"),
            format!(
                "kills belong to trophy missions; the {} mission ignores them",
                kind.word()
            ),
        );
    }
    match kind {
        Kind::Trophy => {
            check_trophy(m, at, warn);
            check_kill_species(m, at, names, warn);
        }
        Kind::Horde => check_horde(m, at, warn),
        Kind::Extract => check_extract(m, at, warn),
        Kind::Defend => check_defend(m, at, warn),
    }
    check_shared(m, kind, at, names, warn);
}

fn check_trophy(m: &Mission, at: &str, warn: &mut dyn FnMut(String, String)) {
    let Some(t) = m.trophy.as_ref() else { return };
    match t.finish.as_deref().map(|f| f.trim().to_ascii_lowercase()) {
        None => {}
        Some(f) if f == "on_kill" => {}
        Some(f) if f == "kill_and_extract" => {
            if m.exits.is_empty() && m.zone.is_none() {
                warn(
                    format!("{at}.trophy.finish"),
                    "kill_and_extract needs an exit point; the kills alone win".into(),
                );
            }
        }
        Some(other) => warn(
            format!("{at}.trophy.finish"),
            format!("{other:?} is not on_kill or kill_and_extract; the kills alone win"),
        ),
    }
}

/// A kill whose species the game removes cannot be made, unless a dinosaur
/// pin of that species stays on the map (pins are placed after the filter).
/// The game's wildlife filter decides an ambient animal by `ambients` when it
/// is set, and any other by the roster; so a set `ambients` covers the
/// ambients and the roster the rest. Ambients are known only with the built
/// game's facts: an unknown species is not flagged while `ambients` is set.
fn check_kill_species(
    m: &Mission,
    at: &str,
    names: Option<&Names>,
    warn: &mut dyn FnMut(String, String),
) {
    if m.roster.is_none() && m.ambients.is_none() {
        return;
    }
    // The same reading as the game's: a whitelist, when one is set, wins.
    let allowed = |name: &str| {
        m.roster.as_ref().is_none_or(|r| {
            if r.whitelist.is_empty() {
                !r.blacklist.iter().any(|n| same(n, name))
            } else {
                r.whitelist.iter().any(|n| same(n, name))
            }
        })
    };
    for (j, k) in m.kills.iter().enumerate() {
        let name = k.name.trim();
        if k.count == 0 || name.is_empty() || m.dinos.iter().any(|d| same(&d.species, name)) {
            continue;
        }
        let ambient = names.and_then(|n| ambient_of(n, name));
        let (why, removed) = match (ambient, m.ambients) {
            (Some(true), Some(on)) => ("ambients = false", !on),
            (None, Some(_)) => continue,
            _ => ("the roster", !allowed(name)),
        };
        if removed {
            warn(
                format!("{at}.kills[{j}].name"),
                format!(
                    "{why} removes {name:?}, so this kill cannot be made; \
                     allow it or pin a dinosaur of it"
                ),
            );
        }
    }
}

/// Whether the built game's animal `name` is ambient (its AI is below the
/// ambient line); `None` when the game's facts do not list it.
fn ambient_of(names: &Names, name: &str) -> Option<bool> {
    if names.animal_facts.len() != names.animals.len() {
        return None;
    }
    let i = names.animals.iter().position(|a| same(a, name))?;
    let ai = names.animal_facts.get(i)?.0?;
    Some(ai < fmt::AMBIENT_AI)
}

fn check_horde(m: &Mission, at: &str, warn: &mut dyn FnMut(String, String)) {
    let h = m.horde.clone().unwrap_or_default();
    check_waves(&h.wave_every, h.resupply, &h.pool, at, "horde", warn);
    let finish = h.finish.as_deref().map(|f| f.trim().to_ascii_lowercase());
    match finish.as_deref() {
        None | Some("timer") | Some("extract") => {}
        Some("kills") => match h.kill_count {
            None => warn(
                format!("{at}.horde.kill_count"),
                "finish = \"kills\" needs a kill_count; the clock wins instead".into(),
            ),
            Some(n) if !(fmt::KILL_RANGE.0..=fmt::KILL_RANGE.1).contains(&n) => warn(
                format!("{at}.horde.kill_count"),
                format!(
                    "{n} is outside {}..={}; the nearest is used",
                    fmt::KILL_RANGE.0,
                    fmt::KILL_RANGE.1
                ),
            ),
            Some(_) => {}
        },
        Some(other) => warn(
            format!("{at}.horde.finish"),
            format!("{other:?} is not timer, extract or kills; the clock wins instead"),
        ),
    }
    if finish.as_deref() == Some("extract") && m.exits.is_empty() && m.zone.is_none() {
        warn(
            format!("{at}.horde.finish"),
            "finish = \"extract\" needs an exit point; the clock wins instead".into(),
        );
    }
    if let Some(0) = m.time_limit {
        warn(
            format!("{at}.time_limit"),
            format!("0 would mean no clock; a horde runs {HORDE_CLOCK} seconds"),
        );
    }
    if let Some(b) = h.boss.as_ref() {
        check_boss(b, at, "horde", warn);
    }
}

fn check_extract(m: &Mission, at: &str, warn: &mut dyn FnMut(String, String)) {
    if m.zone.is_none() && m.exits.is_empty() {
        warn(
            format!("{at}.extract"),
            "an extract needs an exit point; the mission is skipped".into(),
        );
    }
    if let Some(b) = m.extract.as_ref().and_then(|e| e.boss.as_ref()) {
        check_boss(b, at, "extract", warn);
    }
}

fn check_defend(m: &Mission, at: &str, warn: &mut dyn FnMut(String, String)) {
    let d = m.defend.clone().unwrap_or_default();
    check_waves(&d.wave_every, d.resupply, &d.pool, at, "defend", warn);
    if let Some(0) = m.time_limit {
        warn(
            format!("{at}.time_limit"),
            format!("0 would mean no clock; a defend runs {HORDE_CLOCK} seconds"),
        );
    }
    let guard = match d.guard.as_ref() {
        None => {
            warn(
                format!("{at}.defend.guard"),
                "no guarded area is drawn; the mission is skipped".into(),
            );
            None
        }
        Some(g) => {
            let shape_fmt = shape(g);
            if shape_fmt.is_none() {
                warn(
                    format!("{at}.defend.guard"),
                    "the guarded area needs a circle with at and radius, or a polygon of three or more cells; the mission is skipped".into(),
                );
            }
            shape_fmt
        }
    };
    if let Some(s) = d.spawn.as_ref() {
        match (shape(s), guard.as_ref()) {
            (None, _) => warn(
                format!("{at}.defend.spawn"),
                "the spawn zone needs a circle with at and radius, or a polygon of three or more cells; it is ignored".into(),
            ),
            (Some(spawn), Some(g)) if area::too_close(g, &spawn) => warn(
                format!("{at}.defend.spawn"),
                "the spawn zone must keep one cell of clear ground from the guarded area".into(),
            ),
            _ => {}
        }
    }
}

fn check_waves(
    wave_every: &Option<u32>,
    resupply: Option<u32>,
    pool: &[Pool],
    at: &str,
    kind: &str,
    warn: &mut dyn FnMut(String, String),
) {
    if let Some(s) = wave_every.filter(|s| !(fmt::WAVE_RANGE.0..=fmt::WAVE_RANGE.1).contains(s)) {
        warn(
            format!("{at}.{kind}.wave_every"),
            format!(
                "{s} is outside {}..={} seconds; the nearest is used",
                fmt::WAVE_RANGE.0,
                fmt::WAVE_RANGE.1
            ),
        );
    }
    if resupply.is_some_and(|s| s > fmt::RESUPPLY_MAX) {
        warn(
            format!("{at}.{kind}.resupply"),
            format!(
                "more than {} seconds; the largest is used",
                fmt::RESUPPLY_MAX
            ),
        );
    }
    for (j, p) in pool.iter().enumerate() {
        if p.species.trim().is_empty() {
            warn(
                format!("{at}.{kind}.pool[{j}]"),
                "no species is named; ignored".into(),
            );
        }
        if !(fmt::POOL_WAVE_RANGE.0..=fmt::POOL_WAVE_RANGE.1).contains(&p.from_wave) {
            warn(
                format!("{at}.{kind}.pool[{j}].from_wave"),
                format!(
                    "{} is outside {}..={}; the nearest is used",
                    p.from_wave,
                    fmt::POOL_WAVE_RANGE.0,
                    fmt::POOL_WAVE_RANGE.1
                ),
            );
        }
    }
}

fn check_boss(b: &Boss, at: &str, kind: &str, warn: &mut dyn FnMut(String, String)) {
    let key = format!("{at}.{kind}.boss");
    if b.species.trim().is_empty() {
        warn(
            key.clone(),
            "a boss needs a species; the boss is ignored".into(),
        );
    }
    if let Some(c) = b.at.filter(|c| !on_map(*c)) {
        warn(
            format!("{key}.at"),
            format!("{c:?} is off the map; the boss is placed with the wave"),
        );
    }
    if let Some(p) = b.speed.filter(|p| {
        !(u32::from(fmt::BOSS_SPEED_RANGE.0)..=u32::from(fmt::BOSS_SPEED_RANGE.1)).contains(p)
    }) {
        warn(
            format!("{key}.speed"),
            format!(
                "{p} is outside {}..={} percent; the nearest is used",
                fmt::BOSS_SPEED_RANGE.0,
                fmt::BOSS_SPEED_RANGE.1
            ),
        );
    }
    if let Some(h) = b
        .health
        .as_deref()
        .filter(|_| health_word(b.health.as_deref()).is_none())
    {
        warn(
            format!("{key}.health"),
            format!("{h:?} is not one-shot or invincible; health_pct is used"),
        );
    }
    if let Some(p) = b.health_pct.filter(|p| {
        !(u32::from(fmt::BOSS_HEALTH_RANGE.0)..=u32::from(fmt::BOSS_HEALTH_RANGE.1)).contains(p)
    }) {
        warn(
            format!("{key}.health_pct"),
            format!(
                "{p} is outside {}..={} percent; the nearest is used",
                fmt::BOSS_HEALTH_RANGE.0,
                fmt::BOSS_HEALTH_RANGE.1
            ),
        );
    }
}

/// The settings every kind may have, checked against the mission's own
/// animals and weapons and the built game's.
fn check_shared(
    m: &Mission,
    kind: Kind,
    at: &str,
    names: Option<&Names>,
    warn: &mut dyn FnMut(String, String),
) {
    let species_ok = |species: &str, key: String, warn: &mut dyn FnMut(String, String)| {
        let s = species.trim();
        if s.is_empty() {
            return;
        }
        if !m.animals.is_empty() && !m.animals.iter().any(|a| same(a, s)) {
            warn(
                key.clone(),
                format!("{s:?} is not among the mission's animals; it may not load"),
            );
        }
        if names.is_some_and(|n| !n.animals.iter().any(|a| same(a, s))) {
            warn(key, format!("the game has no animal named {s:?}"));
        }
    };
    if let Some(c) = m.start_at.filter(|c| !on_map(*c)) {
        warn(
            format!("{at}.start_at"),
            format!("{c:?} is off the map; ignored"),
        );
    }
    if let Some(z) = m.zone.as_ref() {
        match z.at {
            None => warn(
                format!("{at}.zone.at"),
                "an exit with its own size needs a cell; ignored".into(),
            ),
            Some(c) if !on_map(c) => warn(
                format!("{at}.zone.at"),
                format!("{c:?} is off the map; ignored"),
            ),
            Some(_) => {}
        }
        if let Some(r) = z
            .radius
            .filter(|r| !(fmt::ZONE_RADIUS_RANGE.0..=fmt::ZONE_RADIUS_RANGE.1).contains(r))
        {
            warn(
                format!("{at}.zone.radius"),
                format!(
                    "{r} is outside {}..={} cells; the nearest is used",
                    fmt::ZONE_RADIUS_RANGE.0,
                    fmt::ZONE_RADIUS_RANGE.1
                ),
            );
        }
        if z.hold.is_some_and(|h| h > fmt::HOLD_MAX) {
            warn(
                format!("{at}.zone.hold"),
                format!("more than {} seconds; the largest is used", fmt::HOLD_MAX),
            );
        }
    }
    for (j, d) in m.dinos.iter().enumerate() {
        let key = format!("{at}.dinos[{j}]");
        match d.at {
            None => warn(key.clone(), "a dinosaur needs a cell (at); ignored".into()),
            Some(c) if !on_map(c) => warn(key.clone(), format!("{c:?} is off the map; ignored")),
            Some(_) => {}
        }
        if d.species.trim().is_empty() {
            warn(key.clone(), "no species is named; ignored".into());
        }
        species_ok(&d.species, key, warn);
    }
    if let Some(p) = pool_species(m, kind) {
        for (j, s) in p {
            species_ok(&s, format!("{at}.{}.pool[{j}]", kind.word()), warn);
        }
    }
    for w in &m.weapon_limits {
        let key = format!("{at}.weapon_limits");
        if w.name.trim().is_empty() {
            warn(key.clone(), "a weapon limit needs a name; ignored".into());
            continue;
        }
        if !m.weapons.is_empty() && !m.weapons.iter().any(|x| same(x, &w.name)) {
            warn(
                key.clone(),
                format!("{:?} is not among the mission's weapons; ignored", w.name),
            );
        }
        if names.is_some_and(|n| !n.weapons.iter().any(|x| same(x, &w.name))) {
            warn(
                key.clone(),
                format!("the game has no weapon named {:?}", w.name),
            );
        }
        if w.ammo
            .is_some_and(|a| !(fmt::AMMO_RANGE.0..=fmt::AMMO_RANGE.1).contains(&a))
        {
            warn(
                key,
                format!(
                    "ammo is outside {}..={}; the nearest is used",
                    fmt::AMMO_RANGE.0,
                    fmt::AMMO_RANGE.1
                ),
            );
        }
    }
    if let Some(r) = m.roster.as_ref() {
        let key = format!("{at}.roster");
        match (r.whitelist.is_empty(), r.blacklist.is_empty()) {
            (false, false) => warn(
                key.clone(),
                "both whitelist and blacklist are set; the whitelist is used".into(),
            ),
            (true, true) => warn(
                key.clone(),
                "the roster names no species; it is ignored".into(),
            ),
            _ => {}
        }
        for n in r.whitelist.iter().chain(r.blacklist.iter()) {
            species_ok(n, key.clone(), warn);
        }
    }
    for n in m.hidden_dinos.iter().filter(|n| !n.trim().is_empty()) {
        let key = format!("{at}.hidden_dinos");
        if m.must_know(n) {
            warn(
                key,
                format!("{n:?} is needed to win, so the briefing shows it all the same"),
            );
        } else if names.is_some_and(|g| !g.animals.iter().any(|a| same(a, n))) {
            warn(key, format!("the game has no animal named {n:?}"));
        }
    }
    if let Some(b) = kind_boss(m, kind) {
        species_ok(&b.species, format!("{at}.{}.boss", kind.word()), warn);
    }
}

/// The pool entries of a horde or defend mission, with their index.
fn pool_species(m: &Mission, kind: Kind) -> Option<Vec<(usize, String)>> {
    let pool = match kind {
        Kind::Horde => &m.horde.as_ref()?.pool,
        Kind::Defend => &m.defend.as_ref()?.pool,
        _ => return None,
    };
    Some(
        pool.iter()
            .enumerate()
            .map(|(j, p)| (j, p.species.clone()))
            .collect(),
    )
}

fn kind_boss(m: &Mission, kind: Kind) -> Option<&Boss> {
    match kind {
        Kind::Horde => m.horde.as_ref()?.boss.as_ref(),
        Kind::Extract => m.extract.as_ref()?.boss.as_ref(),
        _ => None,
    }
}

#[cfg(test)]
#[path = "kind_tests.rs"]
mod tests;
