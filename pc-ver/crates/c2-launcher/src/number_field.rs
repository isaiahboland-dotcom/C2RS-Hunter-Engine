//! The launcher's number field. On a PC it is egui's `DragValue`: a drag
//! changes the number, a click types it. On the phone a swipe must never change
//! a number, so the field is a plain button that leaves swipes to the page; a
//! tap turns it into a text field with the on-screen keyboard.

use std::ops::RangeInclusive;

use eframe::egui::{self, emath::Numeric};

/// The phone field last tapped and not yet focused, with the pass of the tap.
type Tap = (egui::Id, u64);

fn tap_id() -> egui::Id {
    egui::Id::unique("number-field-tapped")
}

fn tapped(ctx: &egui::Context) -> Option<Tap> {
    ctx.data(|d| d.get_temp(tap_id()))
}

/// Whether a tapped number field takes focus in the next pass. Until then no
/// field has focus, and the keyboard must not be taken for closed.
pub(crate) fn focus_pending(ctx: &egui::Context) -> bool {
    tapped(ctx).is_some_and(|(_, pass)| pass + 1 >= ctx.cumulative_pass_nr())
}

/// The part of `egui::DragValue`'s builder the launcher uses.
pub(crate) struct NumberField<'a, N: Numeric> {
    value: &'a mut N,
    range: Option<RangeInclusive<f64>>,
    speed: Option<f64>,
    prefix: String,
    suffix: String,
    fixed_decimals: Option<usize>,
    max_decimals: Option<usize>,
    touch: bool,
}

impl<'a, N: Numeric> NumberField<'a, N> {
    pub(crate) fn new(value: &'a mut N) -> Self {
        Self {
            value,
            range: None,
            speed: None,
            prefix: String::new(),
            suffix: String::new(),
            fixed_decimals: None,
            max_decimals: None,
            touch: crate::touch::phone(),
        }
    }

    /// The phone's field, whatever the tests run on.
    #[cfg(test)]
    pub(crate) fn touch(mut self) -> Self {
        self.touch = true;
        self
    }

    pub(crate) fn range<R: Numeric>(mut self, range: RangeInclusive<R>) -> Self {
        self.range = Some(range.start().to_f64()..=range.end().to_f64());
        self
    }

    pub(crate) fn speed(mut self, speed: impl Into<f64>) -> Self {
        self.speed = Some(speed.into());
        self
    }

    pub(crate) fn prefix(mut self, prefix: impl ToString) -> Self {
        self.prefix = prefix.to_string();
        self
    }

    pub(crate) fn suffix(mut self, suffix: impl ToString) -> Self {
        self.suffix = suffix.to_string();
        self
    }

    pub(crate) fn fixed_decimals(mut self, decimals: usize) -> Self {
        self.fixed_decimals = Some(decimals);
        self
    }

    pub(crate) fn max_decimals(mut self, decimals: usize) -> Self {
        self.max_decimals = Some(decimals);
        self
    }

    fn drag_value(self) -> egui::DragValue<'a> {
        let mut field = egui::DragValue::new(self.value)
            .prefix(self.prefix)
            .suffix(self.suffix);
        if let Some(r) = self.range {
            field = field.range(r);
        }
        if let Some(s) = self.speed {
            field = field.speed(s);
        }
        if let Some(d) = self.fixed_decimals {
            field = field.fixed_decimals(d);
        }
        if let Some(d) = self.max_decimals {
            field = field.max_decimals(d);
        }
        field
    }

    /// The number as the button shows it.
    fn text(&self, ui: &egui::Ui) -> String {
        let decimals = match self.fixed_decimals {
            Some(d) => d..=d,
            None if N::INTEGRAL => 0..=0,
            None => {
                let speed = self.speed.unwrap_or(1.0).abs();
                let auto = (1.0 / speed).log10().ceil().clamp(0.0, 15.0) as usize;
                let max = self.max_decimals.unwrap_or(auto + 2);
                auto.min(max)..=max
            }
        };
        let number = ui
            .style()
            .number_formatter
            .format(self.value.to_f64(), decimals);
        format!("{}{number}{}", self.prefix, self.suffix)
    }
}

impl<N: Numeric> egui::Widget for NumberField<'_, N> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        // The id `DragValue` takes in this place, so focus carries over to it.
        let id = ui.next_auto_id();
        // A tap last frame: focus now, so `DragValue` sees it gain focus and
        // selects the number, and typing replaces it.
        if tapped(ui.ctx()).is_some_and(|(field, _)| field == id) {
            ui.data_mut(|d| d.remove::<Tap>(tap_id()));
            ui.memory_mut(|m| m.request_focus(id));
        }
        if !self.touch || (ui.is_enabled() && ui.memory(|m| m.has_focus(id))) {
            return ui.add(self.drag_value());
        }
        // As `DragValue` does, bring a value from outside the range into it.
        let old = self.value.to_f64();
        if let Some(r) = &self.range {
            let held = old.clamp(*r.start(), *r.end());
            if held != old {
                *self.value = N::from_f64(held);
            }
        }
        let changed = self.value.to_f64() != old;
        let text = self.text(ui);
        let mut response = ui.add(
            egui::Button::new(text)
                .wrap_mode(egui::TextWrapMode::Extend)
                .min_size(ui.spacing().interact_size),
        );
        if response.clicked() {
            let tap: Tap = (id, ui.ctx().cumulative_pass_nr());
            ui.data_mut(|d| d.insert_temp(tap_id(), tap));
            ui.ctx().request_repaint();
        }
        if changed {
            response.mark_changed();
        }
        response
    }
}

#[cfg(test)]
#[path = "number_field_tests.rs"]
mod tests;
