//! The phone's on-screen keyboard. The window is not told when the keyboard
//! takes or gives back its room, so while a text field is in use the frame
//! is drawn again to see it; the field is scrolled clear of the keyboard, and
//! a tap on it brings back a keyboard the player put away.

use std::time::Duration;

use eframe::egui;

/// How long after a field was left the room is still watched.
const SETTLE: f64 = 2.0;
const POLL: Duration = Duration::from_millis(250);

#[derive(Default)]
pub(super) struct Keyboard {
    /// When a text field last had focus (egui's time).
    used: Option<f64>,
    /// The field last scrolled into view, and the page's height then.
    shown: Option<(egui::Id, i32)>,
}

impl Keyboard {
    /// Once a frame, after the panels are drawn.
    pub(super) fn watch(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if ctx.text_edit_focused() {
            self.used = Some(now);
            let tapped = ctx.input(|i| {
                i.pointer
                    .primary_clicked()
                    .then(|| i.pointer.interact_pos())
                    .flatten()
            });
            if let (Some(at), Some(field)) = (tapped, focused(ctx)) {
                if field.rect.contains(at) {
                    crate::phone::show_keyboard();
                }
            }
        }
        if self.used.is_some_and(|t| now - t < SETTLE) {
            ctx.request_repaint_after(POLL);
        }
    }

    /// Inside the page's scroll area: scrolls to the focused field when it
    /// gains focus or the page changes height, and not again, so the player
    /// can scroll away from it.
    pub(super) fn follow(&mut self, ui: &mut egui::Ui) {
        let field = focused(ui.ctx()).filter(|f| f.layer_id == ui.layer_id());
        let Some(field) = field.filter(|_| ui.ctx().text_edit_focused()) else {
            self.shown = None;
            return;
        };
        let key = (field.id, ui.clip_rect().height().round() as i32);
        if self.shown != Some(key) {
            self.shown = Some(key);
            ui.scroll_to_rect(field.rect.expand(8.0), None);
        }
    }
}

fn focused(ctx: &egui::Context) -> Option<egui::Response> {
    let id = ctx.memory(|m| m.focused())?;
    ctx.read_response(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A field below the fold is scrolled to once it has focus, and again
    /// when the page gets shorter (the keyboard came up).
    #[test]
    fn the_focused_field_is_scrolled_into_view() {
        let ctx = egui::Context::default();
        let mut keyboard = Keyboard::default();
        let mut text = String::new();
        let field = egui::Id::unique("field");
        let mut frame = |height: f32| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, height),
                )),
                ..Default::default()
            };
            let mut seen = false;
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink(false)
                        .animated(false)
                        .show(ui, |ui| {
                            ui.add_space(600.0);
                            let r = ui.add(egui::TextEdit::singleline(&mut text).id(field));
                            r.request_focus();
                            seen = ui.clip_rect().contains_rect(r.rect);
                            ui.add_space(600.0);
                            keyboard.follow(ui);
                        });
                });
            });
            out.textures_delta.clear();
            seen
        };
        for _ in 0..3 {
            frame(500.0);
        }
        assert!(frame(500.0), "scrolled to");
        for _ in 0..3 {
            frame(250.0);
        }
        assert!(frame(250.0), "still in view above the keyboard");
    }
}
