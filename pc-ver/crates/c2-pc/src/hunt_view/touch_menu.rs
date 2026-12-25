//! The exit menu for a player without keys or a pad: the original leave
//! prompt (`EXIT.TGA`, or the phone's hexagons with their keys) as buttons
//! to tap, while the last input was a touch. Its answers are the prompt's own
//! (`flow::answer`), and Settings. DHC OS has its field menu instead.

use super::flow::Answer;
use super::*;
use crate::touch_geom::Rect;

/// The prompt's `entries` as buttons to tap: no keys, and OPTIONS by the
/// name the other menus give it.
pub(super) fn for_touch(entries: &mut [(&'static str, &'static str, Answer)]) {
    for (label, key, answer) in entries {
        *key = "";
        if *answer == Answer::Settings {
            *label = c2_core::text::tr(c2_core::text::Key::InHuntSettings);
        }
    }
}

/// Where the menu's `n` buttons are: the phone's hunt menu places with its
/// art (`kit`), else the pickers' larger hexagons.
fn places(kit: bool, screen: (u32, u32), n: usize) -> Vec<Rect> {
    if kit {
        HuntKit::menu_places(screen, n)
    } else {
        HuntKit::hex_places(screen, n)
    }
}

impl HuntView {
    /// The last input was a touch, on a hunt that has touch buttons: hints
    /// name those instead of keys.
    pub(super) fn touch_user(&self) -> bool {
        self.touch_last && self.touch_hunt()
    }

    /// The exit prompt shows as the touch menu.
    pub(super) fn touch_exit_menu(&self) -> bool {
        !self.dhc() && self.touch_user() && self.hunt.show_exit()
    }

    /// Where the prompt's buttons are when it shows as buttons.
    pub(super) fn exit_places(&self, screen: (u32, u32), n: usize) -> Vec<Rect> {
        places(self.kit.is_some(), screen, n)
    }

    /// The menu, in the phone's art or (without it) the drawn buttons'.
    pub(super) fn draw_touch_exit_menu(&self, screen: (u32, u32), out: &mut Vec<Sprite>) {
        let entries = self.hex_entries();
        if let Some(k) = &self.kit {
            let items: Vec<_> = entries.iter().map(|e| (e.0, e.1)).collect();
            k.menu(&self.hud, screen, &items, out);
        } else {
            let labels: Vec<_> = entries.iter().map(|e| e.0).collect();
            self.draw_drawn_menu(&self.exit_places(screen, labels.len()), &labels, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Restart, resume, escape and settings: finger sized, on the 800x600
    /// canvas, and each one's middle its own.
    #[test]
    fn the_touch_menu_buttons_are_finger_sized_and_on_screen() {
        let screen = (800, 600);
        for kit in [false, true] {
            for n in [1, 3, 4] {
                let all = places(kit, screen, n);
                assert_eq!(all.len(), n);
                for (i, &(x, y, w, h)) in all.iter().enumerate() {
                    // The top row's art reaches past the screen's top.
                    let shown = h + y.min(0.0);
                    assert!(w >= 48.0 && shown >= 48.0, "{kit} {n}: {w} x {shown}");
                    assert!(x >= 0.0 && x + w <= 800.0 && y + h <= 600.0);
                    let middle = (x + w / 2.0, y + h / 2.0);
                    let hit = all
                        .iter()
                        .position(|&r| crate::touch_geom::in_rect(middle, r));
                    assert_eq!(hit, Some(i), "{kit} {n}");
                }
            }
        }
    }

    #[test]
    fn the_touch_menu_names_no_keys() {
        let mut entries = vec![
            ("RESTART", "R", Answer::Restart),
            ("RESUME", "N", Answer::Resume),
            ("ESCAPE!", "Y", Answer::Leave),
            ("OPTIONS", "4", Answer::Settings),
        ];
        for_touch(&mut entries);
        let shown: Vec<_> = entries.iter().map(|e| (e.0, e.1)).collect();
        assert_eq!(
            shown,
            [
                ("RESTART", ""),
                ("RESUME", ""),
                ("ESCAPE!", ""),
                ("SETTINGS", "")
            ]
        );
    }
}
