use super::NumberField;
use eframe::egui::{self, Event, PointerButton, Pos2, Rect};

struct Page {
    ctx: egui::Context,
    value: u32,
    field: Rect,
    scroll: f32,
}

impl Page {
    fn new() -> Self {
        let mut p = Self {
            ctx: egui::Context::default(),
            value: 10,
            field: Rect::NOTHING,
            scroll: 0.0,
        };
        // The second frame knows the page is taller than the screen.
        p.frame(Vec::new());
        p.frame(Vec::new());
        p
    }

    /// One frame of a tall scrolling page with a phone number field on it.
    fn frame(&mut self, events: Vec<Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 300.0))),
            events,
            ..Default::default()
        };
        let Self {
            ctx,
            value,
            field,
            scroll,
        } = self;
        let mut output = ctx.run_ui(input, |ui| {
            let out = egui::ScrollArea::vertical()
                .scroll_source(egui::scroll_area::ScrollSource::ALL)
                .show(ui, |ui| {
                    ui.add_space(100.0);
                    let mut number = NumberField::new(value).range(1..=999_u32);
                    number.touch = true;
                    *field = ui.add(number).rect;
                    ui.add_space(1000.0);
                });
            *scroll = out.state.clamped_offset().y;
        });
        // Nothing is drawn, so the font textures are dropped.
        output.textures_delta.clear();
    }

    fn press(&mut self, at: Pos2, pressed: bool) {
        self.frame(vec![
            Event::PointerMoved(at),
            Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            },
        ]);
    }
}

#[test]
fn a_swipe_over_a_phone_number_scrolls_and_leaves_it_alone() {
    let mut p = Page::new();
    let start = p.field.center();
    p.press(start, true);
    for step in 1..=5 {
        let at = start + egui::vec2(8.0, -12.0 * step as f32);
        p.frame(vec![Event::PointerMoved(at)]);
    }
    p.press(start + egui::vec2(8.0, -60.0), false);
    p.frame(Vec::new());
    assert_eq!(p.value, 10);
    assert!(p.scroll > 0.0, "the page scrolls");
}

#[test]
fn a_tap_on_a_phone_number_lets_it_be_typed() {
    let mut p = Page::new();
    let at = p.field.center();
    p.press(at, true);
    p.press(at, false);
    p.frame(Vec::new());
    assert!(p.ctx.egui_wants_keyboard_input());
    // The whole number is selected, so typing replaces it.
    p.frame(vec![Event::Text("42".into())]);
    p.frame(Vec::new());
    assert_eq!(p.value, 42);
}
