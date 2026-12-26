//! Positions of the Advanced DHC OS carousel and its right-hand panel, shared
//! by the hit tests and the drawing. They stretch with the window like the
//! hunt menu's panels (`terminal/geom.rs`).

use super::super::terminal::geom::{Geom, PRIMARY, TOUCH};
use super::*;

/// The right-hand panel's width.
const INFO_W: f32 = 278.0;
const GAP: f32 = 10.0;
const TOP: f32 = 72.0;
/// Ends above the compact status bar.
const PANEL_H: f32 = 462.0;
/// The carousel's proportions, as on the hunt menu's dinosaur stage.
const ITEM_W: f32 = 0.62;
const SIDE_SCALE: f32 = 0.6;
const PEEK: f32 = 0.3;
/// The panel's inner margin and its action buttons.
const EDGE: f32 = 14.0;
const BTN_W: f32 = 121.0;
const BTN_H: f32 = 32.0;
const BTN_GAP: f32 = 8.0;
/// The three rows of action buttons, from the panel's top.
const TOP_Y: f32 = 318.0;
const UPPER_Y: f32 = 358.0;
const LOWER_Y: f32 = 398.0;

pub(super) const ADV_DINO_ROW_H: f32 = 34.0;
pub(super) const ADV_DINO_VISIBLE_ROWS: usize = 6;

#[derive(Debug, Clone, Copy)]
pub(super) struct AdvGeom {
    pub carousel: Rect,
    pub info: Rect,
    compact: bool,
}

impl AdvGeom {
    pub(super) fn new(g: Geom) -> Self {
        AdvGeom {
            carousel: (g.l, TOP, g.w - INFO_W - GAP, PANEL_H),
            info: (g.right() - INFO_W, TOP, INFO_W, PANEL_H),
            compact: g.compact,
        }
    }

    /// The centred item's box (and the 3D preview's).
    pub(super) fn centre(self) -> Rect {
        let c = self.carousel;
        let w = c.2 * ITEM_W;
        let h = (w * 0.75).min(c.3 - 110.0);
        (c.0 + (c.2 - w) / 2.0, c.1 + 44.0, w, h)
    }

    /// The box and brightness `[0.0, 1.0]` of the item `offset` steps from
    /// the centre (`None` when off the carousel).
    pub(super) fn item(self, offset: f32) -> Option<(Rect, f32)> {
        let a = offset.abs();
        if a >= 2.0 {
            return None;
        }
        let (c, mid) = (self.carousel, self.centre());
        let near = a.min(1.0);
        let scale = 1.0 - (1.0 - SIDE_SCALE) * near;
        let (w, h) = (mid.2 * scale, mid.3 * scale);
        let reach = c.2 / 2.0 + mid.2 * SIDE_SCALE * (0.5 - PEEK);
        let x = c.0 + c.2 / 2.0 + offset * reach - w / 2.0;
        let y = mid.1 + (mid.3 - h) / 2.0;
        let lit = if a <= 1.0 {
            1.0 - 0.65 * a
        } else {
            0.35 * (2.0 - a)
        };
        Some(((x, y, w, h), lit))
    }

    fn chevron(self, right: bool) -> Rect {
        let c = self.carousel;
        let (w, h) = if self.compact {
            (TOUCH, PRIMARY)
        } else {
            (26.0, 52.0)
        };
        let x = if right {
            c.0 + c.2 - w - 2.0
        } else {
            c.0 + 2.0
        };
        (x, c.1 + c.3 / 2.0 - h / 2.0 - 14.0, w, h)
    }

    pub(super) fn prev(self) -> Rect {
        self.chevron(false)
    }

    pub(super) fn next(self) -> Rect {
        self.chevron(true)
    }

    /// `(x, y, w, h)` measured from the right-hand panel's top left.
    fn in_info(self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        (self.info.0 + x, self.info.1 + y, w, h)
    }

    pub(super) fn dino_row(self, index_on_page: usize) -> Rect {
        let y = 106.0 + index_on_page as f32 * ADV_DINO_ROW_H;
        self.in_info(14.0, y, 228.0, ADV_DINO_ROW_H - 3.0)
    }

    pub(super) fn dino_up(self) -> Rect {
        self.in_info(246.0, 106.0, 22.0, 26.0)
    }

    pub(super) fn dino_down(self) -> Rect {
        let y = 106.0 + ADV_DINO_ROW_H * ADV_DINO_VISIBLE_ROWS as f32 - 26.0;
        self.in_info(246.0, y, 22.0, 26.0)
    }

    /// An action button `col` places left of the panel's right edge: the
    /// buttons fill from the right.
    fn action(self, col: usize, y: f32) -> Rect {
        let x = self.info.2 - EDGE - BTN_W - col as f32 * (BTN_W + BTN_GAP);
        self.in_info(x, y, BTN_W, BTN_H)
    }

    /// An action button two places wide, for the longer words.
    fn wide_action(self, y: f32) -> Rect {
        let w = 2.0 * BTN_W + BTN_GAP;
        self.in_info(self.info.2 - EDGE - w, y, w, BTN_H)
    }

    pub(super) fn view_btn(self) -> Rect {
        self.action(1, UPPER_Y)
    }

    pub(super) fn edit_btn(self) -> Rect {
        self.action(0, UPPER_Y)
    }

    /// Rename takes the right-hand place when there is no Delete.
    pub(super) fn rename_btn(self, can_delete: bool) -> Rect {
        self.action(usize::from(can_delete), LOWER_Y)
    }

    pub(super) fn delete_btn(self) -> Rect {
        self.action(0, LOWER_Y)
    }

    /// The Edit mode's choices for the selected dinosaur.
    pub(super) fn dino_move(self) -> Rect {
        self.wide_action(TOP_Y)
    }

    pub(super) fn dino_archive(self) -> Rect {
        self.wide_action(UPPER_Y)
    }

    pub(super) fn dino_delete(self) -> Rect {
        self.action(0, LOWER_Y)
    }

    /// The choices for the Archive's dinosaur.
    pub(super) fn arch_move(self) -> Rect {
        self.wide_action(UPPER_Y)
    }

    pub(super) fn arch_swap(self) -> Rect {
        self.action(1, LOWER_Y)
    }

    pub(super) fn arch_delete(self) -> Rect {
        self.action(0, LOWER_Y)
    }
}

impl Menu {
    pub(super) fn adv_geom(&self) -> AdvGeom {
        AdvGeom::new(self.geom())
    }
}
