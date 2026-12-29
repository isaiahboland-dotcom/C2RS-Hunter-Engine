//! The animals a mission's hunt may bring besides its targets, for its
//! briefing (`c2_core::game::mission::strays`): from the files and by the
//! rules the hunt itself loads with (`load.rs`, `new_hunt.rs`), without
//! reading a model or the map.

use super::*;
use c2_core::game::mission::strays::{characters, Ground, Stray};
use c2_core::game::MissionPlan;

/// What `plan`'s hunt on `map` may bring besides `targets`; `unpicked`:
/// the "Secret dinosaurs" setting is not zero.
pub fn strays(
    map: &Path,
    time: TimeOfDay,
    targets: c2_formats::bits::Bits,
    unpicked: bool,
    plan: &MissionPlan,
) -> Result<Vec<Stray>> {
    let huntdat = map
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(Path::new("."));
    let (res, tables) = load::read_res(huntdat, map, time, targets, false)?;
    let mut species = characters(&res, |_| true);
    if let Some(t) = &tables {
        c2_core::mee::tune(&mut species, t);
    }
    variants::load(huntdat, map, &mut species)?;
    let stem = map.file_stem().unwrap_or_default().to_string_lossy();
    let area = c2_formats::mee::area_of(&stem);
    crate::species_play::play_identity(huntdat, &mut species, area);
    let mut found = Ground {
        eco: new_hunt::ecosystem(map, &species, time),
        species,
        tables: tables.as_ref(),
        targets,
        unpicked,
        rules: &crate::instance_rules::read(huntdat),
        stem: &stem,
        placed: &[],
    }
    .strays(plan);
    // One whose model is missing is never placed. Looked up for these
    // alone: every lookup reads a folder.
    found.retain(|s| {
        let file = res.characters.get(s.char).and_then(|d| d.file.as_deref());
        file.is_some_and(|f| find_file(huntdat, f).is_some())
    });
    Ok(found)
}

#[cfg(test)]
#[path = "strays_tests.rs"]
mod tests;
