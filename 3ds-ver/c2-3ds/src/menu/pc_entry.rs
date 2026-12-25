//! X on the title page leaves the game for the PC screens (`get.rs`), where
//! the app can be updated or a pack downloaded. It asks first.

use super::{Menu, Step};

fn ask() -> &'static str {
    c2_core::text::tr(c2_core::text::Key::OtherPcEntryAsk)
}
fn hint() -> &'static str {
    c2_core::text::tr(c2_core::text::Key::OtherPcEntryUpdate)
}

impl Menu {
    /// X was pressed; `true` to leave for the PC screens.
    pub fn pc_button(&mut self) -> bool {
        if self.step != Step::Title || self.survival_pick {
            return false;
        }
        if self.message.as_deref() == Some(ask()) {
            return true;
        }
        self.message = Some(ask().into());
        false
    }

    /// The line under the title's buttons, and whether it is only the hint.
    pub(super) fn title_line(&self) -> (String, bool) {
        match &self.message {
            Some(m) => (m.chars().take(38).collect(), false),
            None => (hint().into(), true),
        }
    }
}
