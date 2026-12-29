//! Where a mission sends the hunter: the waypoint a front end points at, and
//! leaving from there by the exit prompt, which keeps the hunt's trophies.
//! The marked places themselves are [`Hunt::mission_marks`].

#[cfg(not(feature = "std"))]
#[allow(unused_imports)]
use crate::portable_math::FloatMath;
#[cfg(not(feature = "std"))]
#[allow(unused_imports)]
use alloc::vec::Vec;

use c2_formats::mission::{HordeFinish, MissionKind, TrophyFinish, WeaponLimit};

use super::{same, Hunt, MissionPlan, MissionZone, EXIT_RADIUS_CELLS};
use crate::game::radar::MissionMark;

impl MissionPlan {
    /// Whether reaching one of the exits is part of winning: an extract, a
    /// horde that ends at its extraction, or a trophy mission that does not
    /// finish on its kills alone. (A zone takes the exits' place.)
    pub(crate) fn exits_win(&self) -> bool {
        matches!(
            self.kind,
            MissionKind::Extract { .. }
                | MissionKind::Horde {
                    finish: HordeFinish::Extract,
                    ..
                }
        ) || matches!(self.kind, MissionKind::Trophy { finish } if finish != Some(TrophyFinish::OnKill))
    }

    /// The exit points the hunt marks, each with its size and hold time:
    /// the mission's own zone alone when it has one, else every exit when
    /// reaching one is part of winning. Empty: the mission marks no exit.
    /// The start points are [`MissionPlan::entries`].
    pub fn exit_points(&self) -> Vec<MissionZone> {
        if let Some(zone) = self.zone {
            return alloc::vec![zone];
        }
        if !self.exits_win() {
            return Vec::new();
        }
        self.exits
            .iter()
            .map(|&cell| MissionZone {
                cell,
                radius: EXIT_RADIUS_CELLS as f32,
                hold_s: 0,
            })
            .collect()
    }

    /// The rounds and tranquilizer setting of `weapon`; none: the weapon's
    /// own.
    pub fn limit_for(&self, weapon: &str) -> Option<&WeaponLimit> {
        self.weapon_limits.iter().find(|l| same(&l.name, weapon))
    }
}

impl Hunt {
    /// The marked place nearest the hunter, while the mission is under way
    /// and he is alive: where the beacon and the screen marker stand.
    pub fn mission_waypoint(&self) -> Option<MissionMark> {
        let m = self.mission()?;
        if m.result.is_some() || self.death.is_some() || self.health <= 0 {
            return None;
        }
        let far = |k: &MissionMark| (self.player.x - k.x).powi(2) + (self.player.z - k.z).powi(2);
        self.mission_marks()
            .into_iter()
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Whether the hunter stands inside one of the mission's marked places.
    pub fn in_mission_target(&self) -> bool {
        self.mission_waypoint().is_some_and(|k| {
            let d = (self.player.x - k.x).powi(2) + (self.player.z - k.z).powi(2);
            d <= k.radius * k.radius
        })
    }

    /// Whether to prompt for the escape key: in a marked place, with nothing
    /// else already asked.
    pub fn mission_escape_offered(&self) -> bool {
        !self.paused && !self.exit_prompt && self.exit_time == 0 && self.in_mission_target()
    }

    /// Whether leaving by the exit prompt is from a marked place: as it was
    /// when the leave was confirmed, else as the hunter stands now.
    pub(crate) fn leaving_from_target(&self) -> bool {
        self.mission().is_some_and(|m| {
            m.left_from_target
                .unwrap_or_else(|| self.in_mission_target())
        })
    }

    /// Remembers where a leave was confirmed (`None`: it was called off).
    pub(crate) fn note_leave(&mut self, confirmed: bool) {
        let from = confirmed.then(|| self.in_mission_target());
        if let Some(m) = self.mission.as_deref_mut() {
            m.left_from_target = from;
        }
    }
}
