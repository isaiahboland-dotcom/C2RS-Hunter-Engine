//! "Maximum dinos": the game's `animals_per_hunt` setting (the most
//! characters placed in one hunt of a dialect game), offered in Settings,
//! and the one-time warning before the first Play above the default. The
//! value lives in the game's settings file (`game_cfg`); the launcher only
//! keeps that the warning was acknowledged.

use super::*;
use crate::game_cfg::{animals_per_hunt, set_animals_per_hunt, ANIMALS_MAX, ANIMALS_MIN};
use crate::number_field::NumberField;

/// Shown beside the setting (as visible text, so the phone has it too).
pub(super) const SETTING_HELP: &str = "256 is the default. This is the most dinos placed in one \
     hunt of a modded game. Increasing this setting won't make an immediate change if the game \
     has been configured to have certain spawn conditions. It only opens the door wider for \
     expansive modpacks that aim to expand further than what the original game offers. \
     This setting only raises the engine's limit. It won't override your personal settings or \
     a mod's balance changes. Multiplayer hunts and the 3DS always keep 256.";

const WARNING: &str = "Performance can suffer on older hardware due to this setting.";

/// Whether the warning is due: the value is above the default and it has
/// not been acknowledged.
pub(super) fn warning_due(value: i32, acknowledged: bool) -> bool {
    value > ANIMALS_MIN && !acknowledged
}

impl Launcher {
    /// The Settings section for the setting.
    pub(super) fn animals_ui(&mut self, ui: &mut egui::Ui) {
        panel(ui, |ui| {
            ui.label(RichText::new("Maximum dinos").color(theme::section()));
            help(ui, SETTING_HELP);
            let id = ui.scope_id().with("animals-per-hunt");
            let mut n: i32 = ui.data(|d| d.get_temp(id)).unwrap_or_else(animals_per_hunt);
            let r = phone_size(ui, |ui| {
                ui.add(
                    NumberField::new(&mut n)
                        .range(ANIMALS_MIN..=ANIMALS_MAX)
                        .speed(2.0),
                )
            });
            ui.data_mut(|d| d.insert_temp(id, n));
            if r.drag_stopped() || r.lost_focus() {
                match set_animals_per_hunt(n) {
                    Ok(()) => self.ui.note = None,
                    Err(e) => {
                        self.ui.note =
                            Some((format!("Saving the game's settings: {e}"), theme::red()))
                    }
                }
            }
            if n > ANIMALS_MIN {
                ui.small(RichText::new(WARNING).color(theme::sand()));
            }
        });
    }

    /// Whether Play shows the warning first.
    pub(super) fn animals_warning_due(&self) -> bool {
        warning_due(animals_per_hunt(), self.cfg.animals_warned)
    }

    /// The warning's modal body; `true` once OK is clicked.
    pub(super) fn animals_warning_ui(ui: &mut egui::Ui) -> bool {
        ui.label(
            RichText::new("Maximum dinos is above 256")
                .color(theme::sand())
                .strong(),
        );
        help(ui, WARNING);
        help(ui, "It can be changed in Settings. Shown once.");
        ui.button(RichText::new("OK").color(theme::gold()))
            .clicked()
    }

    /// OK on the warning: kept as acknowledged, then the game starts.
    pub(super) fn animals_warning_ok(&mut self) {
        self.cfg.animals_warned = true;
        self.save();
        self.launch_game(false);
    }
}

#[cfg(test)]
mod tests {
    use super::warning_due;

    #[test]
    fn the_warning_is_due_once_above_the_default() {
        assert!(!warning_due(256, false), "the default needs none");
        assert!(warning_due(257, false));
        assert!(warning_due(1014, false));
        assert!(!warning_due(1014, true), "once acknowledged");
    }
}
