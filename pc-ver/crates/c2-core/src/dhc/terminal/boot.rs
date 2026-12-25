//! The terminal's boot log: the lines the platform draws while the terminal
//! starts, and the pause after the last. [`Terminal::step`] leaves the boot
//! screen once they have all shown.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::dhc::{Catalog, Rules};

/// Seconds between boot log lines, and the pause after the last.
pub const BOOT_LINE_S: f32 = 0.12;
pub const BOOT_HOLD_S: f32 = 0.5;

/// The boot log for a catalog and its rules (each platform draws it).
pub fn boot_log(cat: &Catalog, rules: &Rules) -> Vec<String> {
    let restricted = rules
        .dhc
        .as_ref()
        .map_or(0, |d| d.islands.iter().filter(|i| !i.is_open()).count());
    let mut v = vec![
        crate::text::tr(crate::text::Key::DhcOsDhcOsFieldTerminalDinohunt).into(),
        crate::text::tr(crate::text::Key::DhcOsSecureLinkOk).into(),
        crate::text::trf(crate::text::Key::DhcOsAreaSurveys, &[&cat.areas.len()]),
        crate::text::trf(crate::text::Key::DhcOsSpecimenIndex, &[&cat.animals.len()]),
        crate::text::trf(crate::text::Key::DhcOsArmoury, &[&cat.weapons.len()]),
        crate::text::trf(
            crate::text::Key::DhcOsFieldEquipment,
            &[&cat.equipment.len()],
        ),
    ];
    match &rules.dhc {
        Some(d) => {
            v.push(crate::text::trf(
                crate::text::Key::DhcOsRestrictedIslands,
                &[&restricted],
            ));
            v.push(crate::text::trf(
                crate::text::Key::DhcOsLicenceFeePts,
                &[&d.licence_cost],
            ));
        }
        None => v.push(crate::text::tr(crate::text::Key::DhcOsCorporateRulesStandard).into()),
    }
    v.push(crate::text::tr(crate::text::Key::DhcOsReady).into());
    v
}
