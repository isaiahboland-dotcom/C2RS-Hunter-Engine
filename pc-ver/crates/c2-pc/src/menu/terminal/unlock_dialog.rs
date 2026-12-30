//! The warning before a mission is unlocked (PC and Android): the
//! permanent-spend text, a "Hide next time" box (kept per hunter) and the
//! two answers. Its three targets are rows 0 (pay), 1 (cancel) and 2 (the
//! box), the same numbers `Terminal::act_unlock_ask` takes.

use c2_core::dhc::terminal::{unlock_warning, Terminal, UnlockAsk};

use super::draw::PX;
use super::palette::{FAINT, HI, INV, LINE, MD, PANEL};
use super::*;
use c2_formats::ui_theme::Slot;

/// Characters to a line of the warning.
const WRAP: usize = 46;

/// `text` broken at spaces into lines of at most `width` characters.
fn lines(text: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match out.last_mut() {
            Some(l) if l.len() + 1 + word.len() <= width => {
                l.push(' ');
                l.push_str(word);
            }
            _ => out.push(word.to_string()),
        }
    }
    out
}

impl Menu {
    /// The panel and its three targets: pay, cancel, the box.
    pub(in crate::menu) fn unlock_rects(&self) -> (Rect, [Rect; 3]) {
        if self.is_vanilla_missions() {
            return (
                vanilla_missions::UNLOCK_PANEL,
                [
                    vanilla_missions::UNLOCK_PAY_BTN,
                    vanilla_missions::UNLOCK_CANCEL_BTN,
                    vanilla_missions::UNLOCK_HIDE_BOX,
                ],
            );
        }
        let g = self.geom();
        let (x, y) = (g.main_x() - 24.0, 150.0);
        (
            (x, y, 520.0, 230.0),
            [
                (x + 20.0, y + 176.0, 220.0, 38.0),
                (x + 280.0, y + 176.0, 220.0, 38.0),
                (x + 20.0, y + 134.0, 300.0, 26.0),
            ],
        )
    }

    pub(in crate::menu) fn draw_unlock_dialog(
        &self,
        out: &mut Vec<Sprite>,
        t: &Terminal,
        ask: UnlockAsk,
    ) {
        let (panel, [pay, cancel, hide]) = self.unlock_rects();
        self.ui_scrim(out, (0.0, 0.0, 1024.0, 768.0), 0.55);
        self.ui_box(out, Slot::Modal, panel, PANEL(), LINE());
        for (i, l) in lines(unlock_warning(), WRAP).iter().enumerate() {
            self.text(
                out,
                panel.0 + 20.0,
                panel.1 + 16.0 + i as f32 * 22.0,
                PX,
                HI(),
                l,
            );
        }
        let price = c2_core::text::trf(
            c2_core::text::Key::MissionsUnlockForPtsAccount,
            &[&ask.cost, &t.score],
        );
        self.text(out, panel.0 + 20.0, panel.1 + 96.0, PX, MD(), &price);
        let mark = if ask.hide { "[X]" } else { "[ ]" };
        self.ui_box(out, Slot::Neutral, hide, FAINT(), LINE());
        self.text(
            out,
            hide.0 + 8.0,
            hide.1 + 4.0,
            PX,
            HI(),
            &c2_core::text::trf(c2_core::text::Key::MissionsHideNextTime, &[&mark]),
        );
        for (r, label) in [
            (pay, c2_core::text::tr(c2_core::text::Key::MissionsUnlock)),
            (
                cancel,
                c2_core::text::tr(c2_core::text::Key::MissionsCancel),
            ),
        ] {
            // Paying is the action; the other goes back.
            let slot = if r == pay {
                Slot::Secondary
            } else {
                Slot::Neutral
            };
            let ink = if r != pay && self.ui_has(slot) {
                MD()
            } else {
                INV()
            };
            self.ui_box(out, slot, r, MD(), LINE());
            self.text(out, r.0 + 16.0, r.1 + 9.0, PX, ink, label);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_warning_wraps_without_losing_words() {
        let l = lines(unlock_warning(), WRAP);
        assert!(l.len() > 1 && l.iter().all(|s| s.len() <= WRAP));
        assert_eq!(l.join(" "), unlock_warning());
    }
}
