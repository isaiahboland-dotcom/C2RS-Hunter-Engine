//! The phone's on-screen keyboard. The window is not told when the keyboard
//! takes or gives back its room, so while a text field is in use the frame
//! is drawn again to see it; the field is scrolled clear of the keyboard, and
//! a tap on it brings back a keyboard the player put away. A field that is
//! left takes the keyboard with it, and the frame is drawn until the page has
//! the keyboard's room back. A keyboard the player puts away (Back) takes
//! the field's focus with it, so scrolling does not bring it back.
//!
//! Only opening a dialog or tapping a field gives it focus ([`name_field`]):
//! a field that asked for focus every frame would bring back a keyboard
//! closed with Enter or Back.
//!
//! The keyboard leaves a landscape phone little room, so the bars under the
//! page give theirs up while it is up, and a field clipped out of the page
//! keeps the keyboard until it is scrolled back into view. A dialog with a
//! text field moves into the room above it ([`dialog_area`]).

use std::time::Duration;

use eframe::egui;

/// How long after a field was left the room is still watched.
const SETTLE: f64 = 2.0;
const POLL: Duration = Duration::from_millis(250);
/// A bottom inset over this share of the window is the keyboard, not the
/// navigation bar.
const KEYBOARD_SHARE: f32 = 0.2;
/// Passes the page's height must hold still before the field is scrolled to.
/// A scroll shows in the layout two passes after it is asked for, and one
/// measured from the old layout in between would be added to it.
const STILL: u8 = 3;

#[derive(Default)]
pub(super) struct Keyboard {
    /// When a text field last had focus (egui's time).
    used: Option<f64>,
    /// Whether a text field had focus in the last frame.
    typing: bool,
    /// Whether the keyboard had its room in the last frame.
    up: bool,
    /// The field last scrolled into view, and the page's height then.
    shown: Option<(egui::Id, i32)>,
    /// A field and height not scrolled for yet, and the passes they have held.
    waiting: Option<((egui::Id, i32), u8)>,
}

impl Keyboard {
    /// Once a frame, after the panels are drawn.
    pub(super) fn watch(&mut self, ctx: &egui::Context) {
        let inset = crate::phone::system_insets().map_or(0, |i| i[1]) as f32;
        match self.step(ctx, inset) {
            Some(Ask::Show) => crate::phone::show_keyboard(),
            Some(Ask::Hide) => crate::phone::hide_keyboard(),
            None => {}
        }
    }

    /// [`Self::watch`] with the window's bottom `inset` in pixels, returning
    /// what to ask of the platform.
    fn step(&mut self, ctx: &egui::Context, inset: f32) -> Option<Ask> {
        let mut ask = None;
        let now = ctx.input(|i| i.time);
        ctx.add_plugin(KeepKeyboard);
        // A tapped number field has focus only from the next pass.
        let typing = ctx.text_edit_focused() || crate::number_field::focus_pending(ctx);
        if std::mem::replace(&mut self.typing, typing) && !typing {
            // winit's own hide does not close a keyboard a tap asked for.
            ask = Some(Ask::Hide);
            ctx.request_repaint();
        }
        if typing {
            self.used = Some(now);
            let tapped = ctx.input(|i| {
                i.pointer
                    .primary_clicked()
                    .then(|| i.pointer.interact_pos())
                    .flatten()
            });
            if let (Some(at), Some(field)) = (tapped, focused(ctx)) {
                if field.rect.contains(at) {
                    ask = Some(Ask::Show);
                }
            }
        }
        let share = inset / ctx.pixels_per_point() / ctx.content_rect().height();
        let was_up = self.up;
        if self.put_away(share, typing) {
            ctx.memory_mut(|m| m.stop_text_input());
            ctx.request_repaint();
        } else if typing {
            keep_ime(ctx);
        }
        if was_up != self.up {
            // The bars under the page leave or return.
            ctx.request_repaint();
        }
        if keep_watching(now, self.used, share) {
            ctx.request_repaint_after(POLL);
        }
        ask
    }

    /// Whether the keyboard had its room in the last frame.
    pub(super) fn up(&self) -> bool {
        self.up
    }

    /// Whether the keyboard gave its room back while a field was in use: the
    /// player put it away.
    fn put_away(&mut self, inset_share: f32, typing: bool) -> bool {
        let up = inset_share > KEYBOARD_SHARE;
        std::mem::replace(&mut self.up, up) && !up && typing
    }

    /// Inside the page's scroll area: scrolls to the focused field once the
    /// page's height settles after it gains focus or the keyboard moves, and
    /// not again, so the player can scroll away from it.
    pub(super) fn follow(&mut self, ui: &mut egui::Ui) {
        let field = focused(ui.ctx()).filter(|f| f.layer_id == ui.layer_id());
        let Some(field) = field.filter(|_| ui.ctx().text_edit_focused()) else {
            self.shown = None;
            self.waiting = None;
            return;
        };
        let key = (field.id, ui.clip_rect().height().round() as i32);
        if self.shown == Some(key) {
            self.waiting = None;
            return;
        }
        let held = match self.waiting {
            Some((waited, passes)) if waited == key => passes + 1,
            _ => 0,
        };
        if held < STILL {
            self.waiting = Some((key, held));
            ui.ctx().request_repaint();
            return;
        }
        self.shown = Some(key);
        self.waiting = None;
        // At once, so that it is done before the next one is measured.
        let at_once = egui::style::ScrollAnimation::none();
        ui.scroll_to_rect_animation(field.rect.expand(8.0), None, at_once);
    }
}

/// egui asks to interrupt the keyboard's composition on a press in a text
/// field, which egui-winit does by closing and reopening the keyboard. The
/// phone's keyboard composes nothing here (winit's Android side sends only
/// keys), and it does not always come back.
struct KeepKeyboard;

impl egui::Plugin for KeepKeyboard {
    fn debug_name(&self) -> &'static str {
        "keep-keyboard"
    }

    fn output_hook(&mut self, _: &egui::Context, output: &mut egui::FullOutput) {
        if let Some(ime) = &mut output.platform_output.ime {
            ime.should_interrupt_composition = false;
        }
    }
}

/// What the launcher asks of the platform's keyboard, beyond egui's requests.
#[derive(Debug, PartialEq)]
enum Ask {
    Show,
    Hide,
}

/// A dialog's name field. It takes focus, and so opens the keyboard, when the
/// dialog opens and not again. Returns whether Enter was pressed in it.
pub(super) fn name_field(ui: &mut egui::Ui, name: &mut String) -> bool {
    let r = ui.text_edit_singleline(name);
    let pass = ui.ctx().cumulative_pass_nr();
    let drawn = r.id.with("name-field-drawn");
    let before = ui.data_mut(|d| {
        let before = d.get_temp::<u64>(drawn);
        d.insert_temp(drawn, pass);
        before
    });
    // Not drawn in the pass before: the dialog has just opened.
    if before.is_none_or(|p| p + 1 < pass) {
        r.request_focus();
    }
    r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

/// The height the keyboard takes at the bottom of the window, in points; 0
/// when it is closed.
pub(super) fn height(ctx: &egui::Context) -> f32 {
    let inset = crate::phone::system_insets().map_or(0, |i| i[1]) as f32;
    let inset = inset / ctx.pixels_per_point();
    if inset > KEYBOARD_SHARE * ctx.content_rect().height() {
        inset
    } else {
        0.0
    }
}

/// A dialog's place with the keyboard `height` points tall: centred in the
/// room above it.
pub(super) fn dialog_area(id: egui::Id, height: f32) -> egui::Area {
    egui::Modal::default_area(id).anchor(egui::Align2::CENTER_CENTER, [0.0, -height / 2.0])
}

/// Whether the frame is still to be drawn on a timer: a field was in use
/// lately, or the page still leaves the keyboard its room.
fn keep_watching(now: f64, used: Option<f64>, inset_share: f32) -> bool {
    inset_share > KEYBOARD_SHARE || used.is_some_and(|t| now - t < SETTLE)
}

/// egui asks for the keyboard only while the focused field is on screen, and
/// taking it away hides it. The keyboard's own room can clip the field for a
/// frame (before [`Keyboard::follow`] scrolls to it), which would put the
/// keyboard away as soon as it came up.
fn keep_ime(ctx: &egui::Context) {
    let rect = focused(ctx).map_or(egui::Rect::ZERO, |f| f.rect);
    ctx.output_mut(|o| {
        o.ime.get_or_insert(egui::output::IMEOutput {
            purpose: egui::IMEPurpose::Normal,
            rect,
            cursor_rect: rect,
            should_interrupt_composition: false,
        });
    });
}

/// Stands in for a bar under the page that gives its room to the keyboard.
/// Leaving the panel out would shift the ids of later widgets and drop the
/// typed-in field's focus.
pub(super) fn collapsed_bar(ui: &mut egui::Ui, id: &'static str) {
    egui::Panel::bottom(id)
        .exact_size(0.0)
        .show_separator_line(false)
        .frame(egui::Frame::new())
        .show(ui, |_| {});
}

/// The focused widget's response, from the frame after it gained focus.
/// Reading a response counts a click in this frame that missed the widget as
/// one elsewhere, so a field focused in the click's own frame (in a dialog
/// that a button just opened) would lose focus by being read.
fn focused(ctx: &egui::Context) -> Option<egui::Response> {
    let id = ctx.memory(|m| m.focused().filter(|&id| m.had_focus_last_frame(id)))?;
    ctx.read_response(id)
}

#[cfg(test)]
#[path = "keyboard_tests.rs"]
mod field_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_is_watched_while_the_keyboard_has_room() {
        assert!(keep_watching(10.0, Some(9.0), 0.0));
        assert!(!keep_watching(10.0, Some(1.0), 0.0));
        assert!(!keep_watching(10.0, None, 0.08), "a navigation bar");
        assert!(keep_watching(10.0, Some(1.0), 0.5), "still shrunk");
    }

    #[test]
    fn only_a_keyboard_that_leaves_drops_the_focus() {
        let mut k = Keyboard::default();
        assert!(!k.put_away(0.08, true), "not up yet");
        assert!(!k.put_away(0.5, true), "came up");
        assert!(!k.put_away(0.5, true), "still up");
        assert!(k.put_away(0.08, true), "put away");
        assert!(!k.put_away(0.08, true), "once");
        assert!(!k.put_away(0.5, true));
        assert!(!k.put_away(0.0, false), "left with its field");
    }

    /// Whether a focused field keeps focus when the keyboard takes its room,
    /// in the launcher's layout: a bottom panel, then the page. An automatic
    /// id counts the panels before it, `fixed` does not.
    fn focus_survives(always_add_room: bool, fixed: Option<egui::Id>) -> bool {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut id = None;
        let mut frame = |room: f32| {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                if always_add_room || room > 0.0 {
                    egui::Panel::bottom("system-inset")
                        .exact_size(room)
                        .show_separator_line(false)
                        .frame(egui::Frame::new())
                        .show(ui, |_| {});
                }
                egui::CentralPanel::default().show(ui, |ui| {
                    let mut edit = egui::TextEdit::singleline(&mut text);
                    if let Some(fixed) = fixed {
                        edit = edit.id(fixed);
                    }
                    let r = ui.add(edit);
                    if id.is_none() {
                        r.request_focus();
                        id = Some(r.id);
                    }
                });
            });
            out.textures_delta.clear();
        };
        for _ in 0..3 {
            frame(0.0);
        }
        for _ in 0..3 {
            frame(300.0);
        }
        ctx.text_edit_focused()
    }

    #[test]
    fn a_field_keeps_focus_when_the_keyboard_takes_its_room() {
        assert!(!focus_survives(false, None), "the cause");
        assert!(focus_survives(true, None));
        assert!(focus_survives(false, Some(egui::Id::unique("field"))));
    }

    #[test]
    fn a_field_keeps_focus_when_a_bar_gives_up_its_room() {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut asked = false;
        let mut frame = |collapsed: bool| {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                if collapsed {
                    collapsed_bar(ui, "bar-collapsed");
                } else {
                    egui::Panel::bottom("bar").show(ui, |ui| ui.label("bar"));
                }
                egui::CentralPanel::default().show(ui, |ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut text));
                    if !std::mem::replace(&mut asked, true) {
                        r.request_focus();
                    }
                });
            });
            out.textures_delta.clear();
        };
        for collapsed in [false, false, false, true, true, true, false, false] {
            frame(collapsed);
        }
        assert!(ctx.text_edit_focused());
    }

    /// A focused field clipped out of its scroll area asks for no keyboard.
    #[test]
    fn a_field_out_of_view_keeps_the_keyboard() {
        let ask = |keep: bool| {
            let ctx = egui::Context::default();
            let mut text = String::new();
            let mut ime = false;
            for _ in 0..3 {
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(100.0)
                            .show(ui, |ui| {
                                ui.add_space(600.0);
                                ui.add(egui::TextEdit::singleline(&mut text))
                                    .request_focus();
                            });
                    });
                    if keep {
                        keep_ime(ui.ctx());
                    }
                });
                out.textures_delta.clear();
                ime = out.platform_output.ime.is_some();
            }
            ime
        };
        assert!(!ask(false), "the cause");
        assert!(ask(true));
    }

    /// The handheld's sequence: the keyboard takes its room at once, and the
    /// page is one height for a pass and another from the next. A scroll
    /// asked for in both was applied twice over, past the field.
    #[test]
    fn a_page_that_changes_height_twice_is_scrolled_once() {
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
                        .show(ui, |ui| {
                            ui.add_space(250.0);
                            let r = ui.add(egui::TextEdit::singleline(&mut text).id(field));
                            r.request_focus();
                            seen = ui.clip_rect().contains_rect(r.rect);
                            ui.add_space(900.0);
                            keyboard.follow(ui);
                        });
                });
            });
            out.textures_delta.clear();
            seen
        };
        for _ in 0..8 {
            frame(480.0);
        }
        frame(80.0);
        for _ in 0..8 {
            frame(104.0);
        }
        assert!(frame(104.0));
    }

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
        for _ in 0..8 {
            frame(500.0);
        }
        assert!(frame(500.0), "scrolled to");
        for _ in 0..8 {
            frame(250.0);
        }
        assert!(frame(250.0), "still in view above the keyboard");
    }
}
