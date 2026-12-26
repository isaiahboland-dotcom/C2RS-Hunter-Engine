//! Positions of the Advanced DHC OS carousel, its right-hand panel and the
//! action buttons under them, shared by the hit tests and the drawing. They
//! stretch with the window like the hunt menu's panels (`terminal/geom.rs`).

use super::super::terminal::geom::{Geom, PRIMARY, TOUCH};
use super::*;

/// The right-hand panel's width.
const INFO_W: f32 = 278.0;
const GAP: f32 = 10.0;
const TOP: f32 = 72.0;
/// The space between the panels and the button strip, as on the hunt menu.
const BAR_GAP: f32 = 8.0;
/// The chevrons sit about the middle of this height, below [`TOP`].
const CHEVRON_SPAN: f32 = 462.0;
/// The carousel's proportions, as on the hunt menu's dinosaur stage.
const ITEM_W: f32 = 0.62;
const SIDE_SCALE: f32 = 0.6;
const PEEK: f32 = 0.3;
/// The panel's inner margin and its action buttons.
const EDGE: f32 = 14.0;
const BTN_W: f32 = 121.0;
const BTN_H: f32 = 32.0;
const BTN_GAP: f32 = 8.0;
/// A button two places wide, for the longer words.
const WIDE_W: f32 = 2.0 * BTN_W + BTN_GAP;

pub(super) const ADV_DINO_ROW_H: f32 = 34.0;
pub(super) const ADV_DINO_VISIBLE_ROWS: usize = 6;

#[derive(Debug, Clone, Copy)]
pub(super) struct AdvGeom {
    pub carousel: Rect,
    pub info: Rect,
    /// The strip under both, which holds the action buttons.
    pub strip: Rect,
    /// Where the row of action buttons ends, and its top.
    row_end: f32,
    row_y: f32,
    compact: bool,
}

impl AdvGeom {
    pub(super) fn new(g: Geom) -> Self {
        let (bar, main) = g.hunt_bar();
        let panel_h = bar.1 - BAR_GAP - TOP;
        // As much of the hunt menu's bar as these lower buttons need.
        let strip_h = 2.0 * (main.1 - bar.1) + BTN_H;
        AdvGeom {
            carousel: (g.l, TOP, g.w - INFO_W - GAP, panel_h),
            info: (g.right() - INFO_W, TOP, INFO_W, panel_h),
            strip: (bar.0, bar.1, bar.2, strip_h),
            row_end: main.0 + main.2,
            row_y: main.1,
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
        (x, c.1 + CHEVRON_SPAN / 2.0 - h / 2.0 - 14.0, w, h)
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

    /// An action button `w` wide, `taken` left of the row's right end: the
    /// row grows leftwards from there.
    fn action(self, taken: f32, w: f32) -> Rect {
        (self.row_end - taken - w, self.row_y, w, BTN_H)
    }

    /// The room's button `col` places from the right.
    fn room_action(self, col: usize) -> Rect {
        self.action(col as f32 * (BTN_W + BTN_GAP), BTN_W)
    }

    /// View, Edit, Rename, Delete from the left; without Delete the others
    /// move up to the right end.
    pub(super) fn view_btn(self, can_delete: bool) -> Rect {
        self.room_action(2 + usize::from(can_delete))
    }

    pub(super) fn edit_btn(self, can_delete: bool) -> Rect {
        self.room_action(1 + usize::from(can_delete))
    }

    pub(super) fn rename_btn(self, can_delete: bool) -> Rect {
        self.room_action(usize::from(can_delete))
    }

    pub(super) fn delete_btn(self) -> Rect {
        self.room_action(0)
    }

    /// The Edit mode's choices for the selected dinosaur.
    pub(super) fn dino_move(self) -> Rect {
        self.action(BTN_W + WIDE_W + 2.0 * BTN_GAP, WIDE_W)
    }

    pub(super) fn dino_archive(self) -> Rect {
        self.action(BTN_W + BTN_GAP, WIDE_W)
    }

    pub(super) fn dino_delete(self) -> Rect {
        self.action(0.0, BTN_W)
    }

    /// Where Edit mode's panel asks for a dinosaur to be picked.
    pub(super) fn pick_hint(self) -> Rect {
        self.in_info(self.info.2 - EDGE - WIDE_W, 358.0, WIDE_W, BTN_H)
    }

    /// The choices for the Archive's dinosaur.
    pub(super) fn arch_move(self) -> Rect {
        self.action(2.0 * (BTN_W + BTN_GAP), WIDE_W)
    }

    pub(super) fn arch_swap(self) -> Rect {
        self.action(BTN_W + BTN_GAP, BTN_W)
    }

    pub(super) fn arch_delete(self) -> Rect {
        self.action(0.0, BTN_W)
    }
}

impl Menu {
    pub(super) fn adv_geom(&self) -> AdvGeom {
        AdvGeom::new(self.geom())
    }
}
