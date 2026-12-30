//! Full-screen mode of the 3D workshop viewer. It draws the same
//! [`Workshop`](super::Workshop) state as the normal viewer, which skips its
//! own drawing while this mode is open.

use eframe::egui::{self, RichText};

use super::{model_picker, Action, State, Workshop};
use crate::{theme, Mode};

impl Workshop {
    /// Start or pause playback. A rest pose starts the first animation.
    pub(super) fn toggle_play(&mut self, anim_count: usize) {
        if anim_count == 0 {
            self.playing = false;
            return;
        }
        self.playing = !self.playing;
        if self.playing && self.anim_idx.is_none() {
            self.anim_idx = Some(0);
        }
    }

    /// Show the previous or next animation, wrapping at both ends.
    pub(super) fn step_anim(&mut self, forward: bool, anim_count: usize) {
        if anim_count == 0 {
            return;
        }
        let next = match (self.anim_idx, forward) {
            (Some(i), true) => (i + 1) % anim_count,
            (Some(i), false) => (i + anim_count - 1) % anim_count,
            (None, true) => 0,
            (None, false) => anim_count - 1,
        };
        self.anim_idx = Some(next);
        self.phase = 0.0;
    }
}

impl State {
    /// Close the model picker, else the full-screen viewer. Returns `false`
    /// when neither was open. Used by Escape and available to Back-key routing.
    pub(crate) fn close_viewer_overlay(&mut self) -> bool {
        if self.model_picker.take().is_some() {
            return true;
        }
        std::mem::take(&mut self.workshop.fullscreen)
    }
}

/// Cover the whole window with the viewer. The layer sits above the launcher's
/// panels and below windows, so the model picker stays on top.
pub(super) fn show(state: &mut State, ctx: &egui::Context, mode: Mode, actions: &mut Vec<Action>) {
    if !egui::Popup::is_any_open(ctx) && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.close_viewer_overlay();
        if !state.workshop.fullscreen {
            return;
        }
    }

    let screen = ctx.content_rect();
    let [top, bottom, left, right] = if mode == Mode::Phone {
        crate::phone::padding(crate::phone::system_insets(), ctx.pixels_per_point())
    } else {
        [0.0; 4]
    };
    let inner = egui::Rect::from_min_max(
        screen.min + egui::vec2(left + 8.0, top + 8.0),
        screen.max - egui::vec2(right + 8.0, bottom + 8.0),
    );

    egui::Area::new(egui::Id::unique("creator-viewer-fullscreen"))
        .order(egui::Order::Background)
        .fixed_pos(screen.min)
        .default_size(screen.size())
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            ui.painter().rect_filled(screen, 0.0, theme::panel());
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                contents(state, ui, mode, actions);
            });
        });
}

fn contents(state: &mut State, ui: &mut egui::Ui, mode: Mode, actions: &mut Vec<Action>) {
    let height = if mode == Mode::Phone {
        crate::touch::TOUCH
    } else {
        30.0
    };

    ui.horizontal(|ui| {
        let exit = egui::Button::new(RichText::new("Exit full screen").color(theme::gold()))
            .min_size(egui::vec2(height, height));
        if ui.add(exit).clicked() {
            state.workshop.fullscreen = false;
        }
        // Notes are shown under this layer, so repeat the switcher's here.
        let before = actions.len();
        ui.vertical(|ui| model_picker::switcher_ui(state, ui, actions));
        for action in &actions[before..] {
            if let Action::Note(text, _) = action {
                state.workshop.notice = Some(text.clone());
            }
        }
    });
    if !state.car_dirty {
        state.workshop.notice = None;
    }
    if let Some(notice) = &state.workshop.notice {
        ui.label(RichText::new(notice).color(theme::warn()));
    }

    // Controls first, so the viewport gets the height that is left.
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        controls_ui(state, ui, height);
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            super::viewport_ui(state, ui, mode, false);
        });
    });
}

fn controls_ui(state: &mut State, ui: &mut egui::Ui, height: f32) {
    super::advance(state, ui.ctx());
    let names = state.anim_names();
    let count = names.len();
    let current = match state.workshop.anim_idx {
        Some(i) => names.get(i).map_or("(unnamed)", String::as_str),
        None => "Rest pose",
    };

    ui.horizontal(|ui| {
        let square = egui::vec2(height, height);
        let wide = egui::vec2(72.0, height);
        let spacing = ui.spacing().item_spacing.x;
        let name_width =
            (ui.available_width() - 2.0 * height - 2.0 * wide.x - 4.0 * spacing).clamp(60.0, 320.0);
        let has_anims = count > 0;
        let arrow = |label| egui::Button::new(label).min_size(square);
        if ui.add_enabled(has_anims, arrow("<")).clicked() {
            state.workshop.step_anim(false, count);
        }
        let label = if has_anims { current } else { "No animations" };
        ui.add_sized(
            [name_width, height],
            egui::Label::new(RichText::new(label).color(theme::sand())).truncate(),
        );
        if ui.add_enabled(has_anims, arrow(">")).clicked() {
            state.workshop.step_anim(true, count);
        }
        let play = if state.workshop.playing {
            "Pause"
        } else {
            "Play"
        };
        if ui
            .add_enabled(has_anims, egui::Button::new(play).min_size(wide))
            .clicked()
        {
            state.workshop.toggle_play(count);
        }
        if ui
            .add(egui::Button::new("Reset view").min_size(wide))
            .clicked()
        {
            state.workshop.reset_camera();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animation_steps_wrap_and_play_toggles() {
        let mut ws = Workshop::default();
        ws.toggle_play(0);
        assert!(!ws.playing);
        ws.step_anim(true, 0);
        assert_eq!(ws.anim_idx, None);

        ws.step_anim(false, 3);
        assert_eq!(ws.anim_idx, Some(2));
        ws.phase = 0.5;
        ws.step_anim(true, 3);
        assert_eq!(ws.anim_idx, Some(0));
        assert_eq!(ws.phase, 0.0);
        ws.step_anim(false, 3);
        assert_eq!(ws.anim_idx, Some(2));

        ws.anim_idx = None;
        ws.toggle_play(3);
        assert!(ws.playing);
        assert_eq!(ws.anim_idx, Some(0));
        ws.toggle_play(3);
        assert!(!ws.playing);
    }

    #[test]
    fn closes_the_picker_before_leaving_full_screen() {
        let mut state = State::default();
        assert!(!state.close_viewer_overlay());
        state.workshop.fullscreen = true;
        assert!(state.close_viewer_overlay());
        assert!(!state.workshop.fullscreen);
    }

    #[test]
    fn full_screen_shows_its_controls_and_escape_closes_it() {
        let mut state = State {
            car: Some(super::super::tests_support::car(&["a_walk"])),
            ..Default::default()
        };
        state.workshop.fullscreen = true;
        state.workshop.anim_idx = Some(0);
        let ctx = egui::Context::default();
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 700.0),
            )),
            ..Default::default()
        };
        // A new area is measured on its first frame and painted afterwards.
        let mut texts = Vec::new();
        for _ in 0..3 {
            let mut out = ctx.run_ui(input.clone(), |ui| {
                show(&mut state, ui.ctx(), Mode::Phone, &mut Vec::new());
            });
            out.textures_delta.clear();
            texts = super::super::tests_support::texts(&out);
        }
        for shown in ["Exit full screen", "<", ">", "Play", "0: a_walk"] {
            assert!(texts.iter().any(|t| t == shown), "{shown}: {texts:?}");
        }

        input.events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let mut out = ctx.run_ui(input, |ui| {
            show(&mut state, ui.ctx(), Mode::Phone, &mut Vec::new());
        });
        out.textures_delta.clear();
        assert!(!state.workshop.fullscreen);
    }
}
