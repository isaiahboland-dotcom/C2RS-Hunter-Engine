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

    pub(super) fn view_btn(self) -> Rect {
        self.in_info(14.0, 358.0, 121.0, 32.0)
    }

    pub(super) fn edit_btn(self) -> Rect {
        self.in_info(143.0, 358.0, 121.0, 32.0)
    }

    pub(super) fn rename_btn(self) -> Rect {
        self.in_info(14.0, 398.0, 121.0, 32.0)
    }

    pub(super) fn delete_btn(self) -> Rect {
        self.in_info(143.0, 398.0, 121.0, 32.0)
    }

    pub(super) fn arch_move(self) -> Rect {
        self.in_info(14.0, 326.0, 250.0, 30.0)
    }

    pub(super) fn arch_swap(self) -> Rect {
        self.in_info(14.0, 362.0, 250.0, 30.0)
    }

    pub(super) fn arch_delete(self) -> Rect {
        self.in_info(14.0, 398.0, 250.0, 30.0)
    }
}

impl Menu {
    pub(super) fn adv_geom(&self) -> AdvGeom {
        AdvGeom::new(self.geom())
    }
}
