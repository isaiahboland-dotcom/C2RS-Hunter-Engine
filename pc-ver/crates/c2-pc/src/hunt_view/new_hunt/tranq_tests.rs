//! How the tranquilizer and multi ammo reach a hunt's options, in a normal
//! hunt and in a mission.

use super::hunt_options;
use super::radar_lock_tests::setup;
use crate::settings::PcSettings;
use c2_core::game::MissionPlan;
use c2_formats::sav::Options;

/// (tranq, half_tranq) for the hunter's option and `c2rs.cfg`.
fn of(tranq: i32, cfg: &str, mission: bool) -> (bool, bool) {
    let mut s = setup(PcSettings::parse(cfg));
    s.mission = mission.then(MissionPlan::default);
    let o = Options {
        tranq,
        ..Options::default()
    };
    let h = hunt_options(&o, &s);
    (h.tranq, h.half_tranq)
}

const HALF: &str = "multi_ammo = 1\nhalf_tranq = 1\n";
const FULL: &str = "multi_ammo = 1\nhalf_tranq = 0\n";

#[test]
fn a_normal_hunt_follows_the_hunters_option() {
    assert_eq!(of(0, HALF, false), (false, false));
    assert_eq!(of(1, HALF, false), (false, true));
    assert_eq!(of(1, FULL, false), (true, false));
    assert_eq!(of(1, "multi_ammo = 0\n", false), (true, false));
}

#[test]
fn a_mission_splits_loads_by_multi_ammo_alone() {
    for tranq in [0, 1] {
        assert!(of(tranq, HALF, true).1);
        assert!(!of(tranq, FULL, true).1);
        assert!(!of(tranq, "multi_ammo = 0\n", true).1);
    }
}
