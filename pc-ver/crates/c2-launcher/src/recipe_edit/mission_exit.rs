//! The mission forms' exit block, drawn after the win
//! ([`super::mission_kind::win_ui`]): the exit points, the size and hold time
//! of a single one, or why the mission has none.

use crate::number_field::NumberField;
use c2_core::text::{tr, Key};
use c2_formats::mission as fmt;
use c2_mods::mission::kind::Zone;
use c2_mods::mission::Mission;
use eframe::egui::{self, RichText};

use super::mission_kind::{cell_edit, title, Lists, Pick, ZONE_DEFAULT};
use super::mission_points::{self as points, NoExit, EXIT_SIZE};
use crate::app::phone_size;
use crate::theme;

/// Why a mission has no exit point, for its form.
fn no_exit_text(why: NoExit) -> &'static str {
    tr(match why {
        NoExit::OnKill => Key::MissionEditorExitNoneOnKill,
        NoExit::Clock => Key::MissionEditorExitNoneClock,
        NoExit::Kills => Key::MissionEditorExitNoneKills,
        NoExit::Defend => Key::MissionEditorExitNoneDefend,
    })
}

/// The exit points. Size and hold time are a property of a single exit;
/// setting either stores it as the mission's zone. Where reaching an exit
/// does not count, the block says so, and offers to remove a zone still set.
pub(super) fn exit_ui(
    ui: &mut egui::Ui,
    k: usize,
    m: &mut Mission,
    lists: &Lists,
    pick: &mut Pick,
) {
    title(ui, tr(Key::MissionEditorHeadingExit));
    phone_size(ui, |ui| {
        if let Some(why) = points::no_exit(m) {
            ui.label(RichText::new(no_exit_text(why)).color(theme::dim()));
            if m.zone.is_some() {
                ui.label(RichText::new(tr(Key::MissionEditorExitStillMarked)).color(theme::gold()));
                if ui.button(tr(Key::MissionEditorRemove)).clicked() {
                    m.zone = None;
                }
            }
            return;
        }
        // Drawn first, under its own id, so a drag survives the change from
        // a chosen point to the zone.
        let single = points::single_exit(m, lists.exits);
        if m.zone.is_some() || single.is_some() {
            ui.push_id(("mission-exit-size", k), |ui| exit_size_ui(ui, m, single));
        } else if m.exits.len() > 1 {
            ui.label(RichText::new(tr(Key::MissionEditorExitOneOnly)).color(theme::dim()));
        }
        if m.zone.is_some() {
            let mut gone = false;
            ui.horizontal_wrapped(|ui| {
                ui.label(tr(Key::MissionEditorPutExit));
                if let Some(z) = m.zone.as_mut() {
                    cell_edit(ui, &mut z.at);
                }
                gone = ui
                    .small_button("✕")
                    .on_hover_text(tr(Key::MissionEditorRemove))
                    .clicked();
            });
            if gone {
                m.zone = None;
            } else if !m.exits.is_empty() {
                ui.label(RichText::new(tr(Key::MissionEditorExitPointsUnused)).color(theme::dim()));
            }
        } else {
            let ids: Vec<String> = lists
                .exits
                .iter()
                .map(|p| p.id.trim().to_string())
                .filter(|id| !id.is_empty())
                .collect();
            pick(
                ui,
                format!("mission-exits-{k}"),
                &mut m.exits,
                &ids,
                tr(Key::MissionEditorHintNoneExtract),
            );
        }
    });
}

/// The exit's size and hold time. With no zone yet, the first change makes
/// one at `single`, the chosen exit point's cell.
fn exit_size_ui(ui: &mut egui::Ui, m: &mut Mission, single: Option<[i32; 2]>) {
    let (radius, hold) = match &m.zone {
        Some(z) => (z.radius.unwrap_or(ZONE_DEFAULT), z.hold.unwrap_or(0)),
        None => (EXIT_SIZE, 0),
    };
    let (mut new_radius, mut new_hold) = (radius, hold);
    ui.horizontal_wrapped(|ui| {
        ui.label(tr(Key::MissionEditorExitSize));
        let cells = format!(" {}", tr(Key::MissionEditorExitCells));
        ui.add(
            NumberField::new(&mut new_radius)
                .range(fmt::ZONE_RADIUS_RANGE.0..=fmt::ZONE_RADIUS_RANGE.1)
                .suffix(cells),
        );
        ui.label(tr(Key::MissionEditorExitHold));
        ui.add(
            NumberField::new(&mut new_hold)
                .range(0..=fmt::HOLD_MAX)
                .suffix(" s"),
        );
    });
    if (new_radius, new_hold) == (radius, hold) {
        return;
    }
    let zone = m.zone.get_or_insert(Zone {
        at: single,
        radius: Some(radius),
        hold: None,
    });
    if new_radius != radius {
        zone.radius = Some(new_radius);
    }
    if new_hold != hold {
        zone.hold = Some(new_hold);
    }
}
