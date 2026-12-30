//! Touch list of a model's animations and sounds for step 2 on phones, where
//! the desktop inspector is not shown. The phone layout places and scrolls it.

use c2_formats::wav::{self, WavFormat};
use eframe::egui::{self, RichText};

use super::{export_sidecar_path, Action, State};
use crate::theme;
use crate::touch::TOUCH;

/// Playing time of 16-bit PCM in the game's sound format.
fn sound_seconds(pcm_len: usize) -> f32 {
    let format = WavFormat::VANILLA;
    let frame = u32::from(format.channels) * u32::from(format.bits / 8);
    pcm_len as f32 / (format.sample_rate * frame) as f32
}

pub(super) fn list_ui(state: &mut State, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let names = state.anim_names();
    let Some(car) = &state.car else {
        return;
    };
    let row = |ui: &egui::Ui| egui::vec2(ui.available_width(), TOUCH);

    heading(ui, format!("Animations ({})", names.len()));
    let rest =
        egui::Button::selectable(state.workshop.anim_idx.is_none(), "Rest pose").min_size(row(ui));
    if ui.add(rest).clicked() {
        state.workshop.anim_idx = None;
        state.workshop.playing = false;
    }
    for (i, (name, anim)) in names.iter().zip(&car.animations).enumerate() {
        let seconds = anim.frames as f32 / anim.kps.max(1) as f32;
        let selected = state.workshop.anim_idx == Some(i);
        let button = egui::Button::selectable(selected, format!("{name}  ({seconds:.1} s)"))
            .truncate()
            .min_size(row(ui));
        if ui.add(button).clicked() {
            state.workshop.anim_idx = Some(i);
            state.workshop.phase = 0.0;
            state.workshop.playing = true;
        }
    }

    ui.add_space(8.0);
    heading(ui, format!("Sounds ({})", car.sounds.len()));
    for (i, sound) in car.sounds.iter().enumerate() {
        ui.horizontal(|ui| {
            let export = egui::Button::new("Export").min_size(egui::vec2(TOUCH, TOUCH));
            if ui.add(export).clicked() {
                let out = export_sidecar_path(state.car_path.as_ref(), &format!("sound_{i}.wav"));
                actions.push(match std::fs::write(&out, wav::write_vanilla(&sound.pcm)) {
                    Ok(()) => {
                        Action::Note(format!("Exported WAV to {}", out.display()), theme::text())
                    }
                    Err(e) => Action::Note(format!("WAV export failed: {e}"), theme::red()),
                });
            }
            let text = format!(
                "#{i} {}  ({:.1} s)",
                sound.name(),
                sound_seconds(sound.pcm.len())
            );
            ui.add(egui::Label::new(text).truncate());
        });
    }
}

fn heading(ui: &mut egui::Ui, text: String) {
    ui.label(RichText::new(text).color(theme::section()).strong());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_length_follows_the_game_format() {
        assert_eq!(sound_seconds(44_100), 1.0);
        assert_eq!(sound_seconds(0), 0.0);
    }
}
