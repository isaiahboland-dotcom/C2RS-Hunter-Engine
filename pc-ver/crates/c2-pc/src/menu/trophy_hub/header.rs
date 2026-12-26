//! The hub's tabs, waiting button and way out: where they are in each look.
//! Advanced DHC OS puts the tabs where the hunt menu has its trail of stages
//! and leaves through the status bar; the other looks keep their own row.

use super::*;

impl Menu {
    /// The words on the Trophy Rooms and Archive tabs.
    pub(super) fn hub_tab_labels(&self) -> [String; 2] {
        let (rooms, len, cap) = self
            .trophy_hub
            .collection
            .as_ref()
            .map_or((0, 0, 200), |c| {
                (c.rooms.len(), c.archive.len(), c.archive.cap())
            });
        [
            trf(Key::TrophyArchiveTabRooms, &[&rooms]),
            trf(Key::TrophyArchiveTabArchive, &[&len, &cap]),
        ]
    }

    /// Where the two tabs are drawn.
    pub(super) fn hub_tab_rects(&self) -> [Rect; 2] {
        if !self.advanced_ui() {
            return [TAB_ROOMS_RECT, TAB_ARCHIVE_RECT];
        }
        let g = self.geom();
        let (y, h) = if g.compact { (1.0, 32.0) } else { (5.0, 26.0) };
        let widths = self.hub_tab_labels();
        let widths = widths.map(|label| self.text_width(13.0, &label) + 24.0);
        let mut x = if self.hub_tabs_cover_corp() {
            g.l
        } else {
            g.l + self.corp_width()
        };
        widths.map(|w| {
            let r = (x, y, w, h);
            x += w + 6.0;
            r
        })
    }

    /// The corporation's name and the gap after it.
    fn corp_width(&self) -> f32 {
        self.text_width(14.0, tr(Key::DhcOsDinohuntCorpDhcOs)) + 24.0
    }

    /// Whether the tabs take the corporation name's place: a narrow window
    /// with large text has no room for both.
    pub(in crate::menu) fn hub_tabs_cover_corp(&self) -> bool {
        if self.screen != Screen::TrophyHub || !self.advanced_ui() {
            return false;
        }
        let tabs: f32 = self
            .hub_tab_labels()
            .iter()
            .map(|label| self.text_width(13.0, label) + 30.0)
            .sum();
        self.corp_width() + tabs - 6.0 > self.geom().w
    }

    /// Where the two tabs are pressed: taller than drawn for a finger.
    pub(super) fn hub_tab_hits(&self) -> [Rect; 2] {
        let tall = self.advanced_ui() && self.geom().compact;
        self.hub_tab_rects()
            .map(|r| if tall { (r.0, 0.0, r.2, 40.0) } else { r })
    }

    /// Where the Advanced hub's tabs end on the top line, for the hunter's
    /// name to give way to them.
    pub(in crate::menu) fn hub_tabs_end(&self) -> Option<f32> {
        if self.screen != Screen::TrophyHub || !self.advanced_ui() {
            return None;
        }
        let [_, r] = self.hub_tab_rects();
        Some(r.0 + r.2)
    }

    pub(super) fn hub_waiting_rect(&self) -> Rect {
        if !self.advanced_ui() {
            return WAITING_BTN;
        }
        (self.geom().l, 40.0, 200.0, 28.0)
    }

    /// The strip that says why an answer was refused, over a modal.
    pub(super) fn hub_status_strip(&self) -> Rect {
        if !self.advanced_ui() {
            return STATUS_RECT;
        }
        let g = self.geom();
        (g.l, STATUS_RECT.1, g.w, STATUS_RECT.3)
    }

    /// A press on the way out: whether it was one. The Advanced hub's is the
    /// status bar's Back, which steps back as ESC does.
    pub(super) fn click_hub_exit(&mut self) -> bool {
        if self.advanced_ui() {
            let pressed = inside(self.cursor, self.back_rect());
            if pressed {
                if self.trophy_hub.room_edit.is_some() {
                    self.trophy_hub.room_edit = None;
                } else {
                    self.leave_trophy_hub();
                }
            }
            return pressed;
        }
        let pressed = inside(self.cursor, hub_back_btn(self.terminal_style()));
        if pressed {
            self.leave_trophy_hub();
        }
        pressed
    }
}
