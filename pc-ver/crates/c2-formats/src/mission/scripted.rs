//! The settings every kind of mission may have: a pinned player start, a
//! mission-owned extraction zone, scripted dinosaurs, the wildlife roster,
//! the ambient animals, ammunition and tranquilizers per weapon, and the
//! dinosaurs its briefing hides.
//!
//! ```text
//! mission rex-hunt
//! spawn_pin 120 80             ; the hunter starts here, not at an entry
//! extract_zone 300 400 6 15    ; cell, radius in cells, hold in seconds
//! dino 140 90 Tyrannosaurus Rex ; a dinosaur placed at this cell
//! roster whitelist Velociraptor ; the wildlife is only these species
//! roster blacklist Moa          ; ...or every species but these
//! ambients off                  ; overrides the roster for ambient animals
//! ammo 10 Shotgun               ; rounds the weapon starts with
//! tranq off Shotgun             ; whether it may fire tranquilizers
//! brief_hide Moa                ; a dinosaur the briefing does not show
//! brief_hide_all on             ; it shows only what the kills ask for
//! ```
//!
//! None of these lines changes a mission that has none of them.

#[cfg(not(feature = "std"))]
use alloc::{format, string::String, vec::Vec};

use super::{cell_of, flag, take_word, Mission};

/// The radius of an extraction zone when none is named, cells (the exit
/// radius of the game).
pub const ZONE_RADIUS_DEFAULT: u8 = 6;
/// Accepted extraction zone radius, cells.
pub const ZONE_RADIUS_RANGE: (u32, u32) = (1, 64);
/// Longest accepted hold inside an extraction zone, seconds.
pub const HOLD_MAX: u32 = 600;
/// Accepted rounds for one weapon.
pub const AMMO_RANGE: (u32, u32) = (1, 9_999);

/// A dinosaur placed at an exact cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DinoPin {
    pub cell: [i32; 2],
    pub species: String,
}

/// The mission's own extraction zone. When a mission has none, its exits
/// serve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtractZone {
    pub cell: [i32; 2],
    /// Cells.
    pub radius: u8,
    /// Seconds the hunter must stay inside before it counts.
    pub hold_s: u32,
}

/// Which species the wildlife of the mission may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RosterFilter {
    /// Only these species.
    Whitelist(Vec<String>),
    /// Every species but these.
    Blacklist(Vec<String>),
}

/// The ammunition and tranquilizer setting of one weapon. `None`: the
/// game's own setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponLimit {
    pub name: String,
    pub ammo: Option<u32>,
    pub tranq: Option<bool>,
}

/// The dinosaurs a mission's briefing does not show. The ones its kills ask
/// for are shown all the same ([`Mission::hides`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hidden {
    pub all: bool,
    pub species: Vec<String>,
}

impl Mission {
    /// Reads one of the shared mission lines. False: `key` is not one.
    pub(crate) fn scripted_line(&mut self, key: &str, rest: &str) -> bool {
        match key {
            "spawn_pin" => {
                if let Some((cell, _)) = cell_of(rest) {
                    self.spawn_pin = Some(cell);
                }
            }
            "extract_zone" => {
                if let Some((cell, tail)) = cell_of(rest) {
                    let (radius, tail) = take_word(tail);
                    let (hold, _) = take_word(tail);
                    let radius = radius
                        .parse::<u32>()
                        .unwrap_or(u32::from(ZONE_RADIUS_DEFAULT))
                        .clamp(ZONE_RADIUS_RANGE.0, ZONE_RADIUS_RANGE.1);
                    self.extract_zone = Some(ExtractZone {
                        cell,
                        radius: radius as u8,
                        hold_s: hold.parse::<u32>().unwrap_or(0).min(HOLD_MAX),
                    });
                }
            }
            "dino" => {
                if let Some((cell, species)) = cell_of(rest) {
                    let species = species.trim();
                    if !species.is_empty() {
                        self.pins.push(DinoPin {
                            cell,
                            species: species.into(),
                        });
                    }
                }
            }
            "roster" => {
                let (mode, name) = take_word(rest);
                let mode = mode.to_ascii_lowercase();
                if mode != "whitelist" && mode != "blacklist" {
                    return true;
                }
                let mut names = match self.roster.take() {
                    Some(RosterFilter::Whitelist(l)) if mode == "whitelist" => l,
                    Some(RosterFilter::Blacklist(l)) if mode == "blacklist" => l,
                    _ => Vec::new(),
                };
                let name = name.trim();
                if !name.is_empty() {
                    names.push(name.into());
                }
                self.roster = Some(if mode == "whitelist" {
                    RosterFilter::Whitelist(names)
                } else {
                    RosterFilter::Blacklist(names)
                });
            }
            "ambients" => {
                if let Some(on) = flag(rest) {
                    self.ambients = Some(on);
                }
            }
            "ammo" => {
                let (rounds, name) = take_word(rest);
                let name = name.trim();
                if let (Ok(rounds), false) = (rounds.parse::<u32>(), name.is_empty()) {
                    self.weapon_limit(name).ammo = Some(rounds.clamp(AMMO_RANGE.0, AMMO_RANGE.1));
                }
            }
            "tranq" => {
                let (on, name) = take_word(rest);
                let name = name.trim();
                if let (Some(on), false) = (flag(on), name.is_empty()) {
                    self.weapon_limit(name).tranq = Some(on);
                }
            }
            "brief_hide_all" => self.hidden.all = flag(rest).unwrap_or(self.hidden.all),
            "brief_hide" => {
                let name = rest.trim();
                if !name.is_empty() {
                    self.hidden.species.push(name.into());
                }
            }
            _ => return false,
        }
        true
    }

    /// The limit of weapon `name` (case ignored), added when it has none.
    fn weapon_limit(&mut self, name: &str) -> &mut WeaponLimit {
        let at = match self
            .weapon_limits
            .iter()
            .position(|w| w.name.eq_ignore_ascii_case(name))
        {
            Some(i) => i,
            None => {
                self.weapon_limits.push(WeaponLimit {
                    name: name.into(),
                    ammo: None,
                    tranq: None,
                });
                self.weapon_limits.len() - 1
            }
        };
        &mut self.weapon_limits[at]
    }

    /// The shared lines that the mission sets.
    pub(crate) fn write_scripted(&self, s: &mut String) {
        if let Some([x, z]) = self.spawn_pin {
            s.push_str(&format!("spawn_pin {x} {z}\n"));
        }
        if let Some(zone) = self.extract_zone {
            let [x, z] = zone.cell;
            s.push_str(&format!(
                "extract_zone {x} {z} {} {}\n",
                zone.radius, zone.hold_s
            ));
        }
        for p in &self.pins {
            let [x, z] = p.cell;
            s.push_str(&format!("dino {x} {z} {}\n", p.species));
        }
        match &self.roster {
            None => {}
            Some(RosterFilter::Whitelist(names)) => write_roster("whitelist", names, s),
            Some(RosterFilter::Blacklist(names)) => write_roster("blacklist", names, s),
        }
        if let Some(on) = self.ambients {
            s.push_str(if on {
                "ambients on\n"
            } else {
                "ambients off\n"
            });
        }
        for w in &self.weapon_limits {
            if let Some(rounds) = w.ammo {
                s.push_str(&format!("ammo {rounds} {}\n", w.name));
            }
            if let Some(on) = w.tranq {
                s.push_str(&format!(
                    "tranq {} {}\n",
                    if on { "on" } else { "off" },
                    w.name
                ));
            }
        }
        if self.hidden.all {
            s.push_str("brief_hide_all on\n");
        }
        for n in &self.hidden.species {
            s.push_str(&format!("brief_hide {n}\n"));
        }
    }
}

/// One `roster` line per species; a bare line when the list is empty, so
/// an empty list survives a round trip.
fn write_roster(mode: &str, names: &[String], s: &mut String) {
    if names.is_empty() {
        s.push_str(&format!("roster {mode}\n"));
    }
    for n in names {
        s.push_str(&format!("roster {mode} {n}\n"));
    }
}
