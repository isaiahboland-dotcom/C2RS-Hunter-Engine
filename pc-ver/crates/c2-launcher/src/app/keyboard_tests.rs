//! The keyboard over whole frames: the name popup and a phone number field,
//! with a stand-in for the platform's keyboard.

use eframe::egui::{self, Event, Key, PointerButton, Pos2, Rect};

use super::{dialog_area, name_field, Ask, Keyboard};
use crate::number_field::NumberField;

const SCREEN: egui::Vec2 = egui::vec2(800.0, 400.0);
const ROOM: f32 = 200.0;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    /// The "+ New instance" popup.
    Popup,
    /// A scrolling page with a number field low enough for the keyboard's
    /// room to clip it.
    Number,
}

struct Phone {
    ctx: egui::Context,
    page: Page,
    keyboard: Keyboard,
    name: String,
    value: u32,
    field: Rect,
    /// The keyboard is on screen.
    up: bool,
    /// Times it opened and closed.
    opened: u32,
    closed: u32,
    /// Times Enter confirmed the popup.
    entered: u32,
    /// egui-winit asks the platform only when its request changes.
    allow_ime: bool,
}

impl Phone {
    fn new(page: Page) -> Self {
        let mut p = Self {
            ctx: egui::Context::default(),
            page,
            keyboard: Keyboard::default(),
            name: String::new(),
            value: 10,
            field: Rect::NOTHING,
            up: false,
            opened: 0,
            closed: 0,
            entered: 0,
            allow_ime: false,
        };
        p.settle();
        p
    }

    fn set_up(&mut self, up: bool) {
        if std::mem::replace(&mut self.up, up) != up {
            if up {
                self.opened += 1;
            } else {
                self.closed += 1;
            }
        }
    }

    fn frame(&mut self, events: Vec<Event>) {
        let inset = if self.up { ROOM } else { 0.0 };
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        };
        let Self {
            ctx,
            page,
            keyboard,
            name,
            value,
            field,
            entered,
            ..
        } = self;
        let mut ask = None;
        let mut out = ctx.run_ui(input, |ui| {
            egui::Panel::bottom("system-inset")
                .exact_size(inset)
                .show_separator_line(false)
                .frame(egui::Frame::new())
                .show(ui, |_| {});
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if *page == Page::Number {
                        ui.add_space(300.0);
                        *field = ui.add(NumberField::new(value).touch()).rect;
                        ui.add_space(600.0);
                        keyboard.follow(ui);
                    }
                });
            });
            if *page == Page::Popup {
                egui::Modal::new(egui::Id::unique("popup")).show(ui.ctx(), |ui| {
                    *entered += u32::from(name_field(ui, name));
                    *field = ui.min_rect();
                });
            }
            ask = keyboard.step(ui.ctx(), inset);
        });
        out.textures_delta.clear();
        let allow = out.platform_output.ime.is_some();
        if std::mem::replace(&mut self.allow_ime, allow) != allow {
            self.set_up(allow);
        }
        match ask {
            Some(Ask::Show) => self.set_up(true),
            Some(Ask::Hide) => self.set_up(false),
            None => {}
        }
    }

    fn settle(&mut self) {
        for _ in 0..30 {
            self.frame(Vec::new());
        }
    }

    fn tap(&mut self) {
        let at = self.field.center();
        for pressed in [true, false] {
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
        self.settle();
    }

    fn type_text(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())]);
        self.settle();
    }

    fn enter(&mut self) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            }]);
        }
        self.settle();
    }

    /// The system's Back or close button on the keyboard: the app gets no
    /// event, only its room back.
    fn dismiss(&mut self) {
        self.set_up(false);
        self.settle();
    }

    fn counts(&self) -> (bool, u32, u32) {
        (self.up, self.opened, self.closed)
    }
}

#[test]
fn the_popup_opens_the_keyboard_once_and_it_stays_while_typing() {
    let mut p = Phone::new(Page::Popup);
    assert_eq!(p.counts(), (true, 1, 0));
    p.type_text("Ice");
    p.type_text(" Age");
    assert_eq!(p.name, "Ice Age");
    assert_eq!(p.counts(), (true, 1, 0));
}

#[test]
fn enter_confirms_the_popup_and_closes_the_keyboard() {
    let mut p = Phone::new(Page::Popup);
    p.type_text("Ice");
    p.enter();
    assert_eq!(p.entered, 1);
    assert_eq!(p.name, "Ice");
    assert_eq!(p.counts(), (false, 1, 1));
}

#[test]
fn a_dismissed_keyboard_stays_closed_until_the_field_is_tapped() {
    let mut p = Phone::new(Page::Popup);
    p.type_text("Ice");
    p.dismiss();
    assert_eq!(p.counts(), (false, 1, 1));
    assert!(!p.ctx.text_edit_focused());
    assert_eq!((p.name.as_str(), p.entered), ("Ice", 0));
    p.tap();
    assert_eq!(p.counts(), (true, 2, 1));
}

#[test]
fn a_popup_opened_again_opens_the_keyboard_again() {
    let mut p = Phone::new(Page::Popup);
    p.dismiss();
    p.page = Page::Number;
    p.settle();
    p.page = Page::Popup;
    p.settle();
    assert_eq!(p.counts(), (true, 2, 1));
}

#[test]
fn a_tapped_number_field_keeps_its_keyboard() {
    let mut p = Phone::new(Page::Number);
    assert_eq!(p.counts(), (false, 0, 0));
    p.tap();
    assert_eq!(p.counts(), (true, 1, 0), "no flash");
    p.type_text("42");
    assert_eq!(p.value, 42);
    assert_eq!(p.counts(), (true, 1, 0));
}

#[test]
fn enter_or_dismissal_leaves_a_number_typed_and_the_keyboard_closed() {
    for by_enter in [true, false] {
        let mut p = Phone::new(Page::Number);
        p.tap();
        p.type_text("42");
        if by_enter {
            p.enter();
        } else {
            p.dismiss();
        }
        assert_eq!(p.value, 42);
        assert_eq!(p.counts(), (false, 1, 1), "by Enter: {by_enter}");
    }
}

#[test]
fn a_dialog_sits_above_the_keyboard() {
    for height in [0.0, ROOM, 250.0] {
        let ctx = egui::Context::default();
        let mut name = String::new();
        let mut rect = Rect::NOTHING;
        for _ in 0..4 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let id = egui::Id::unique("popup");
                let modal = egui::Modal::new(id).area(dialog_area(id, height));
                rect = modal
                    .show(ui.ctx(), |ui| {
                        ui.label("Instance name");
                        name_field(ui, &mut name);
                        ui.horizontal(|ui| [ui.button("OK"), ui.button("Cancel")]);
                    })
                    .response
                    .rect;
            });
            out.textures_delta.clear();
        }
        let room = SCREEN.y - height;
        assert!(rect.top() >= 0.0 && rect.bottom() <= room, "{rect:?}");
        assert!((rect.center().y - room / 2.0).abs() <= 1.0, "{rect:?}");
    }
}
