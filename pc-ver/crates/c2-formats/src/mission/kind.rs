//! A mission's kind: what wins it, and the settings only some kinds use.
//!
//! A `kind` line names the kind and comes first among a mission's lines (the
//! writer puts it right after `mission <id>`). Its settings follow it; a
//! setting that does not fit the mission's kind is read and ignored. A
//! mission without a `kind` line is a trophy mission, as every mission was
//! before kinds existed.
//!
//! ```text
//! mission horde-run
//! kind horde kills 10      ; timer (default), extract, or kills <n>
//! wave_every 30            ; seconds between waves
//! resupply 120             ; seconds of refill during the mission; 0: none
//! pool 1 Velociraptor      ; from wave 1
//! pool 4 Tyrannosaurus Rex ; from wave 4
//! boss Tyrannosaurus Rex   ; optional boss dinosaur (horde and extract)
//! boss_cell 300 400        ; its cell; absent: placed as the wave dinos are
//! boss_speed 150           ; percent of the species' speed
//! boss_health one_shot     ; one_shot, invincible, or a percent
//! ```

#[cfg(not(feature = "std"))]
use alloc::{format, string::String, vec::Vec};

use super::{take_word, KILL_RANGE};

/// Seconds between waves when a mission names none.
pub const WAVE_DEFAULT: u32 = 30;
/// Accepted seconds between waves.
pub const WAVE_RANGE: (u32, u32) = (5, 600);
/// Largest accepted resupply interval, seconds (0: none).
pub const RESUPPLY_MAX: u32 = 3_600;
/// The waves a pool species may join from (waves count from 1).
pub const POOL_WAVE_RANGE: (u16, u16) = (1, 99);
/// A boss's speed when none is named, percent.
pub const BOSS_SPEED_DEFAULT: u16 = 100;
/// Accepted boss speed, percent.
pub const BOSS_SPEED_RANGE: (u16, u16) = (10, 300);
/// Accepted boss health, percent of the species' own.
pub const BOSS_HEALTH_RANGE: (u16, u16) = (1, 1_000);
/// Accepted radius of a defended circle, cells.
pub const DEFEND_RADIUS_RANGE: (u32, u32) = (1, 1_024);

/// What wins a mission and which settings it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissionKind {
    /// Kill the mission's animals. `finish: None` is today's rule: the kills
    /// win, and the hunter must also leave by an exit when the mission has
    /// any.
    Trophy { finish: Option<TrophyFinish> },
    /// Timed waves of the pool's dinosaurs, until the finish is met.
    Horde {
        wave_s: u32,
        pool: Vec<PoolEntry>,
        resupply_s: u32,
        finish: HordeFinish,
        boss: Option<BossDino>,
    },
    /// Reach an extraction point to win. No kill requirement.
    Extract { boss: Option<BossDino> },
    /// Hold a guarded area against waves of the pool's dinosaurs.
    Defend {
        wave_s: u32,
        pool: Vec<PoolEntry>,
        resupply_s: u32,
        /// The guarded area; none until drawn.
        area: Option<DefendArea>,
        /// Where the waves come from (`spawn_zone`); none: the game's own
        /// choice, outside the guarded area.
        spawn: Option<DefendArea>,
    },
}

impl Default for MissionKind {
    fn default() -> Self {
        Self::Trophy { finish: None }
    }
}

/// The win of a trophy mission, when it names one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrophyFinish {
    /// The kills alone win.
    OnKill,
    /// The kills and an exit.
    KillAndExtract,
}

impl TrophyFinish {
    fn parse(v: &str) -> Option<Self> {
        match v.to_ascii_lowercase().as_str() {
            "on_kill" => Some(Self::OnKill),
            "kill_and_extract" => Some(Self::KillAndExtract),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::OnKill => "on_kill",
            Self::KillAndExtract => "kill_and_extract",
        }
    }
}

/// The win of a horde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HordeFinish {
    /// Survive until the clock runs out.
    Timer,
    /// Kill this many of the wave animals.
    KillCount(u32),
    /// Reach an extraction point.
    Extract,
}

impl HordeFinish {
    /// `timer`, `extract` or `kills <n>`; empty: the timer.
    fn parse(v: &str) -> Option<Self> {
        let (word, n) = take_word(v);
        match word.to_ascii_lowercase().as_str() {
            "" | "timer" => Some(Self::Timer),
            "extract" => Some(Self::Extract),
            "kills" => n
                .trim()
                .parse::<u32>()
                .ok()
                .map(|n| Self::KillCount(n.clamp(KILL_RANGE.0, KILL_RANGE.1))),
            _ => None,
        }
    }

    fn words(self) -> String {
        match self {
            Self::Timer => "timer".into(),
            Self::Extract => "extract".into(),
            Self::KillCount(n) => format!("kills {n}"),
        }
    }
}

/// A dinosaur that joins a pool from a wave on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolEntry {
    /// The first wave it appears in (from 1).
    pub from_wave: u16,
    pub species: String,
}

/// A boss dinosaur: one animal with its own speed and health.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BossDino {
    pub species: String,
    /// Where it is placed, cells; none: placed with the wave.
    pub cell: Option<[i32; 2]>,
    /// Percent of the species' own speed.
    pub speed_pct: u16,
    pub health: BossHealth,
}

impl BossDino {
    /// A boss of `species` at its usual speed and health.
    pub fn new(species: &str) -> Self {
        Self {
            species: species.into(),
            cell: None,
            speed_pct: BOSS_SPEED_DEFAULT,
            health: BossHealth::ScalePct(100),
        }
    }
}

/// How much health a boss has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BossHealth {
    /// One shot of any weapon kills it.
    OneShot,
    /// Percent of the species' own health.
    ScalePct(u16),
    /// It cannot be killed.
    Invincible,
}

impl BossHealth {
    fn parse(v: &str) -> Option<Self> {
        match v.to_ascii_lowercase().as_str() {
            "one_shot" => Some(Self::OneShot),
            "invincible" => Some(Self::Invincible),
            n => n
                .parse::<u16>()
                .ok()
                .map(|p| Self::ScalePct(p.clamp(BOSS_HEALTH_RANGE.0, BOSS_HEALTH_RANGE.1))),
        }
    }

    fn word(self) -> String {
        match self {
            Self::OneShot => "one_shot".into(),
            Self::Invincible => "invincible".into(),
            Self::ScalePct(p) => format!("{p}"),
        }
    }
}

/// The guarded area of a defend mission, in cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefendArea {
    Circle {
        cell: [i32; 2],
        radius: u32,
    },
    /// Three or more corners, in order.
    Polygon(Vec<[i32; 2]>),
}

impl DefendArea {
    /// Whether cell `(x, z)` is in the shape. A circle takes its cells'
    /// centres; a polygon is tested by even-odd ray casting from the cell's
    /// centre.
    pub fn covers(&self, x: i64, z: i64) -> bool {
        match self {
            Self::Circle {
                cell: [cx, cz],
                radius,
            } => {
                let (dx, dz) = (x - i64::from(*cx), z - i64::from(*cz));
                let r = i64::from(*radius);
                dx * dx + dz * dz <= r * r
            }
            Self::Polygon(points) => inside(points, x, z),
        }
    }

    /// Whether cell `(x, z)` is in the shape or next to one, diagonals
    /// included.
    pub fn reaches(&self, x: i64, z: i64) -> bool {
        (-1..=1).any(|dz| (-1..=1).any(|dx| self.covers(x + dx, z + dz)))
    }

    /// The cells `(min_x, min_z, max_x, max_z)` that hold the shape, inclusive.
    pub fn bounds(&self) -> (i64, i64, i64, i64) {
        match self {
            Self::Circle {
                cell: [cx, cz],
                radius,
            } => {
                let (cx, cz, r) = (i64::from(*cx), i64::from(*cz), i64::from(*radius));
                (cx - r, cz - r, cx + r, cz + r)
            }
            Self::Polygon(points) => points.iter().fold(
                (i64::MAX, i64::MAX, i64::MIN, i64::MIN),
                |(a, b, c, d), [x, z]| {
                    let (x, z) = (i64::from(*x), i64::from(*z));
                    (a.min(x), b.min(z), c.max(x), d.max(z))
                },
            ),
        }
    }
}

/// Even-odd ray casting from the centre of cell `(x, z)`.
fn inside(points: &[[i32; 2]], x: i64, z: i64) -> bool {
    let (px, pz) = (x as f64 + 0.5, z as f64 + 0.5);
    let mut inside = false;
    let n = points.len();
    for i in 0..n {
        let [x1, z1] = points[i].map(f64::from);
        let [x2, z2] = points[(i + 1) % n].map(f64::from);
        if (z1 > pz) != (z2 > pz) && px < (x2 - x1) * (pz - z1) / (z2 - z1) + x1 {
            inside = !inside;
        }
    }
    inside
}

/// Reads a `kind` line: `trophy [on_kill | kill_and_extract]`, `horde
/// [timer | extract | kills <n>]`, `extract`, or `defend`. None: not a kind
/// (the line is ignored and the mission keeps its kind).
fn parse_kind(rest: &str) -> Option<MissionKind> {
    let (name, tail) = take_word(rest);
    let tail = tail.trim();
    match name.to_ascii_lowercase().as_str() {
        "trophy" => {
            let finish = match tail {
                "" => None,
                t => Some(TrophyFinish::parse(t)?),
            };
            Some(MissionKind::Trophy { finish })
        }
        "horde" => Some(MissionKind::Horde {
            wave_s: WAVE_DEFAULT,
            pool: Vec::new(),
            resupply_s: 0,
            finish: HordeFinish::parse(tail)?,
            boss: None,
        }),
        "extract" => Some(MissionKind::Extract { boss: None }),
        "defend" => Some(MissionKind::Defend {
            wave_s: WAVE_DEFAULT,
            pool: Vec::new(),
            resupply_s: 0,
            area: None,
            spawn: None,
        }),
        _ => None,
    }
}

fn number(v: &str) -> Option<u32> {
    v.trim().parse().ok()
}

impl MissionKind {
    fn boss_slot(&mut self) -> Option<&mut Option<BossDino>> {
        match self {
            Self::Horde { boss, .. } | Self::Extract { boss } => Some(boss),
            _ => None,
        }
    }

    /// Reads one of the mission's kind lines. False: `key` is not one.
    /// Lines of another kind are read and dropped.
    pub(crate) fn line(&mut self, key: &str, rest: &str) -> bool {
        match key {
            "kind" => {
                if let Some(kind) = parse_kind(rest) {
                    *self = kind;
                }
            }
            "wave_every" => {
                if let Self::Horde { wave_s, .. } | Self::Defend { wave_s, .. } = self {
                    if let Some(s) = number(rest) {
                        *wave_s = s.clamp(WAVE_RANGE.0, WAVE_RANGE.1);
                    }
                }
            }
            "resupply" => {
                if let Self::Horde { resupply_s, .. } | Self::Defend { resupply_s, .. } = self {
                    if let Some(s) = number(rest) {
                        *resupply_s = s.min(RESUPPLY_MAX);
                    }
                }
            }
            "pool" => {
                if let Self::Horde { pool, .. } | Self::Defend { pool, .. } = self {
                    let (wave, species) = take_word(rest);
                    let species = species.trim();
                    if let Some(w) = wave.parse::<u16>().ok().filter(|_| !species.is_empty()) {
                        pool.push(PoolEntry {
                            from_wave: w.clamp(POOL_WAVE_RANGE.0, POOL_WAVE_RANGE.1),
                            species: species.into(),
                        });
                    }
                }
            }
            "boss" => {
                let species = rest.trim();
                if let (Some(slot), false) = (self.boss_slot(), species.is_empty()) {
                    match slot.as_mut() {
                        Some(b) => b.species = species.into(),
                        None => *slot = Some(BossDino::new(species)),
                    }
                }
            }
            "boss_cell" | "boss_speed" | "boss_health" => {
                let slot = self.boss_slot();
                let Some(b) = slot.and_then(|s| s.as_mut()) else {
                    return true;
                };
                match key {
                    "boss_cell" => {
                        let (x, tail) = take_word(rest);
                        let (z, _) = take_word(tail);
                        if let (Ok(x), Ok(z)) = (x.parse(), z.parse()) {
                            b.cell = Some([x, z]);
                        }
                    }
                    "boss_speed" => {
                        if let Some(p) = number(rest) {
                            let p = p.min(u32::from(u16::MAX)) as u16;
                            b.speed_pct = p.clamp(BOSS_SPEED_RANGE.0, BOSS_SPEED_RANGE.1);
                        }
                    }
                    _ => {
                        if let Some(h) = BossHealth::parse(rest) {
                            b.health = h;
                        }
                    }
                }
            }
            "guard" => {
                if let (Self::Defend { area, .. }, Some(a)) = (self, parse_area(rest)) {
                    *area = Some(a);
                }
            }
            "spawn_zone" => {
                if let (Self::Defend { spawn, .. }, Some(a)) = (self, parse_area(rest)) {
                    *spawn = Some(a);
                }
            }
            _ => return false,
        }
        true
    }

    /// The kind line and the settings of the kind.
    pub(crate) fn write(&self, s: &mut String) {
        match self {
            Self::Trophy { finish } => {
                if let Some(f) = finish {
                    s.push_str(&format!("kind trophy {}\n", f.word()));
                }
            }
            Self::Horde {
                wave_s,
                pool,
                resupply_s,
                finish,
                boss,
            } => {
                s.push_str(&format!("kind horde {}\n", finish.words()));
                write_waves(*wave_s, pool, *resupply_s, s);
                write_boss(boss.as_ref(), s);
            }
            Self::Extract { boss } => {
                s.push_str("kind extract\n");
                write_boss(boss.as_ref(), s);
            }
            Self::Defend {
                wave_s,
                pool,
                resupply_s,
                area,
                spawn,
            } => {
                s.push_str("kind defend\n");
                write_waves(*wave_s, pool, *resupply_s, s);
                if let Some(a) = area {
                    write_area("guard", a, s);
                }
                if let Some(a) = spawn {
                    write_area("spawn_zone", a, s);
                }
            }
        }
    }
}

/// `guard circle <x> <z> <radius>` or `guard polygon <x> <z> <x> <z> ...`.
fn parse_area(rest: &str) -> Option<DefendArea> {
    let (shape, tail) = take_word(rest);
    let nums: Vec<i32> = tail
        .split_whitespace()
        .map_while(|w| w.parse().ok())
        .collect();
    match (shape.to_ascii_lowercase().as_str(), nums.as_slice()) {
        ("circle", [x, z, r]) => {
            let radius = u32::try_from(*r).unwrap_or(0);
            Some(DefendArea::Circle {
                cell: [*x, *z],
                radius: radius.clamp(DEFEND_RADIUS_RANGE.0, DEFEND_RADIUS_RANGE.1),
            })
        }
        ("polygon", pts) if pts.len() >= 6 && pts.len() % 2 == 0 => Some(DefendArea::Polygon(
            pts.chunks(2).map(|c| [c[0], c[1]]).collect(),
        )),
        _ => None,
    }
}

/// A shape line: `<key> circle <x> <z> <radius>` or `<key> polygon <x> <z> ...`.
fn write_area(key: &str, a: &DefendArea, s: &mut String) {
    match a {
        DefendArea::Circle {
            cell: [x, z],
            radius,
        } => {
            s.push_str(&format!("{key} circle {x} {z} {radius}\n"));
        }
        DefendArea::Polygon(points) => {
            let mut line = format!("{key} polygon");
            for [x, z] in points {
                line.push_str(&format!(" {x} {z}"));
            }
            s.push_str(&line);
            s.push('\n');
        }
    }
}

fn write_waves(wave_s: u32, pool: &[PoolEntry], resupply_s: u32, s: &mut String) {
    if wave_s != WAVE_DEFAULT {
        s.push_str(&format!("wave_every {wave_s}\n"));
    }
    if resupply_s > 0 {
        s.push_str(&format!("resupply {resupply_s}\n"));
    }
    for p in pool {
        s.push_str(&format!("pool {} {}\n", p.from_wave, p.species));
    }
}

fn write_boss(boss: Option<&BossDino>, s: &mut String) {
    let Some(b) = boss else { return };
    s.push_str(&format!("boss {}\n", b.species));
    if let Some([x, z]) = b.cell {
        s.push_str(&format!("boss_cell {x} {z}\n"));
    }
    if b.speed_pct != BOSS_SPEED_DEFAULT {
        s.push_str(&format!("boss_speed {}\n", b.speed_pct));
    }
    if b.health != BossHealth::ScalePct(100) {
        s.push_str(&format!("boss_health {}\n", b.health.word()));
    }
}
