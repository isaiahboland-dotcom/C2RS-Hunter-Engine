//! The launcher's whole frame on a phone, with a stand-in for the platform:
//! the keyboard takes the window's bottom inset, at once as on the handheld
//! or sliding.

use super::*;
use crate::phone::test_platform;
use eframe::egui::{Event, PointerButton, Pos2, Rect, Shape, Vec2};

/// The keyboard's height on the handheld, in points.
const KEYBOARD: i32 = 295;

pub(super) struct Phone {
    pub app: Launcher,
    pub ctx: egui::Context,
    frame: eframe::Frame,
    screen: Vec2,
    time: f64,
    inset: i32,
    /// How far the keyboard moves in a frame: all the way, unless slowed.
    pub slide: i32,
    /// The keyboard is on screen or sliding up.
    pub up: bool,
    /// Times it was told to close.
    pub closed: u32,
    /// egui-winit asks the platform only when its request changes.
    allow_ime: bool,
    /// Where each visible text of the last frame was drawn.
    texts: Vec<(String, Rect)>,
}

impl Drop for Phone {
    fn drop(&mut self) {
        test_platform::reset();
    }
}

impl Phone {
    /// A landscape phone on the home page, past the notices.
    pub fn new(height: f32) -> Self {
        test_platform::set_touch();
        test_platform::set_bottom(0);
        test_platform::asked();
        let mut app = super::launcher();
        app.ui.mode = Mode::Phone;
        for notice in [
            update_notice::VARIANTS_080,
            update_notice::SAVES_084,
            sources::WHATS_NEW,
        ] {
            app.cfg.notices_seen.insert(notice.to_string());
        }
        let ctx = egui::Context::default();
        // The sizes `screen::touch_style` gives a phone build.
        ctx.all_styles_mut(|s| {
            s.spacing.interact_size = Vec2::splat(crate::touch::TOUCH);
            s.spacing.button_padding = egui::vec2(14.0, 10.0);
            s.spacing.item_spacing = egui::vec2(10.0, 10.0);
        });
        let mut p = Self {
            app,
            ctx,
            frame: eframe::Frame::_new_kittest(),
            screen: egui::vec2(853.0, height),
            time: 0.0,
            inset: 0,
            slide: KEYBOARD,
            up: false,
            closed: 0,
            allow_ime: false,
            texts: Vec::new(),
        };
        p.settle();
        p
    }

    fn set_up(&mut self, up: bool) {
        if std::mem::replace(&mut self.up, up) && !up {
            self.closed += 1;
        }
    }

    pub fn run(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 60.0;
        self.inset = if self.up {
            (self.inset + self.slide).min(KEYBOARD)
        } else {
            (self.inset - self.slide).max(0)
        };
        test_platform::set_bottom(self.inset);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.screen)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let Self {
            app, ctx, frame, ..
        } = self;
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, frame));
        out.textures_delta.clear();
        let ime = out.platform_output.ime;
        let allow = ime.is_some();
        if std::mem::replace(&mut self.allow_ime, allow) != allow {
            self.set_up(allow);
        } else if ime.is_some_and(|i| i.should_interrupt_composition) {
            // egui-winit closes and reopens it, and the reopening is lost.
            self.set_up(false);
        }
        for show in test_platform::asked() {
            self.set_up(show);
        }
        self.texts = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) if s.clip_rect.contains(t.visual_bounding_rect().center()) => {
                    Some((t.galley.text().to_string(), t.visual_bounding_rect()))
                }
                _ => None,
            })
            .collect();
    }

    pub fn settle(&mut self) {
        for _ in 0..40 {
            self.run(Vec::new());
        }
    }

    /// Where the text `label` is visible.
    pub fn find(&self, label: &str) -> Option<Rect> {
        self.texts.iter().find(|(t, _)| t == label).map(|(_, r)| *r)
    }

    fn button(at: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    /// A finger's tap: over two frames, or both halves in one, as a quick tap
    /// arrives.
    pub fn tap(&mut self, at: Pos2, one_frame: bool) {
        let down = vec![Event::PointerMoved(at), Self::button(at, true)];
        let up = vec![Self::button(at, false), Event::PointerGone];
        if one_frame {
            self.run(down.into_iter().chain(up).collect());
        } else {
            self.run(down);
            self.run(up);
        }
        self.settle();
    }

    pub fn tap_text(&mut self, label: &str, one_frame: bool) {
        let at = self.find(label).expect(label).center();
        self.tap(at, one_frame);
    }

    /// A finger dragged from `from` by `by`.
    pub fn swipe(&mut self, from: Pos2, by: Vec2) {
        self.run(vec![Event::PointerMoved(from), Self::button(from, true)]);
        for step in 1..=4 {
            let at = from + by * (step as f32 / 4.0);
            self.run(vec![Event::PointerMoved(at)]);
        }
        // Held still, so it does not fling.
        for _ in 0..8 {
            self.run(vec![Event::PointerMoved(from + by)]);
        }
        self.run(vec![Self::button(from + by, false), Event::PointerGone]);
        self.settle();
    }

    /// Moves the page under `at` up by `by` points, without touching a
    /// widget on the way.
    pub fn scroll(&mut self, at: Pos2, by: f32) {
        self.run(vec![
            Event::PointerMoved(at),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -by),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: Default::default(),
            },
        ]);
        self.settle();
        self.run(vec![Event::PointerGone]);
    }

    /// The focused field's rect and the part of it that shows.
    pub fn focused(&self) -> Option<(Rect, Rect)> {
        let id = self.ctx.memory(|m| m.focused())?;
        let r = self.ctx.read_response(id)?;
        Some((r.rect, r.interact_rect))
    }
}

#[test]
fn the_popup_a_tap_opens_has_the_keyboard() {
    for label in ["+ New instance", "+ New"] {
        for one_frame in [false, true] {
            let mut p = Phone::new(800.0);
            p.tap_text(label, one_frame);
            assert!(
                matches!(p.app.ui.dialog, Some(home::Dialog::New(_))),
                "{label}"
            );
            assert!(p.ctx.text_edit_focused(), "{label}, {one_frame}");
            assert!(p.up, "{label}, {one_frame}");
        }
    }
}
