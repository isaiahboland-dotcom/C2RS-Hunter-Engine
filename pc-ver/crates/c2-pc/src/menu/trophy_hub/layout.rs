//! Positions of everything in the hub on the 800x600 canvas, shared by the
//! hit tests and the drawing.

use super::label_text::HubButton;
use super::*;

pub(super) const HUB_BACK_BTN_CLASSIC: Rect = (696.0, 20.0, 80.0, 32.0);
pub(super) const HUB_BACK_BTN_DHC: Rect = (696.0, 62.0, 80.0, 32.0);
pub(super) const TAB_ROOMS_RECT: Rect = (24.0, 62.0, 200.0, 36.0);
pub(super) const TAB_ARCHIVE_RECT: Rect = (228.0, 62.0, 200.0, 36.0);
pub(super) const WELL_RECT: Rect = (24.0, 98.0, 752.0, 444.0);
pub(super) const STATUS_RECT: Rect = (24.0, 550.0, 752.0, 32.0);

pub(super) fn hub_back_btn(is_dhc: bool) -> Rect {
    if is_dhc {
        HUB_BACK_BTN_DHC
    } else {
        HUB_BACK_BTN_CLASSIC
    }
}

// Rooms card grid (3 columns x 2 visible rows inside WELL_RECT).
pub(super) const CARD_COLS: usize = 3;
pub(super) const CARD_VISIBLE_ROWS: usize = 2;
pub(super) const CARD_W: f32 = 224.0;
pub(super) const CARD_H: f32 = 152.0;
pub(super) const CARD_GAP_X: f32 = 16.0;
pub(super) const CARD_GAP_Y: f32 = 18.0;
pub(super) const CARD_ORIGIN_X: f32 = 46.0;
pub(super) const CARD_ORIGIN_Y: f32 = 162.0;
pub(super) const ROOMS_UP_BTN: Rect = (726.0, 114.0, 34.0, 26.0);
pub(super) const ROOMS_DOWN_BTN: Rect = (726.0, 504.0, 34.0, 26.0);

// Scrollable trophy list (Archive tab & Room Edit view).
pub(super) const LIST_X: f32 = 38.0;
pub(super) const LIST_W: f32 = 696.0;
pub(super) const LIST_Y: f32 = 180.0;
pub(super) const LIST_ROW_H: f32 = 44.0;
pub(super) const LIST_VISIBLE_ROWS: usize = 8;
pub(super) const LIST_UP_BTN: Rect = (740.0, 180.0, 26.0, 32.0);
pub(super) const LIST_DOWN_BTN: Rect = (
    740.0,
    180.0 + LIST_ROW_H * (LIST_VISIBLE_ROWS as f32) - 32.0,
    26.0,
    32.0,
);

// Room edit header action buttons.
pub(super) const EDIT_BACK_BTN: Rect = (38.0, 114.0, 128.0, 28.0);
pub(super) const EDIT_RENAME_BTN: Rect = (552.0, 114.0, 96.0, 28.0);
pub(super) const EDIT_VIEW_BTN: Rect = (656.0, 114.0, 108.0, 28.0);

// Advanced DHC OS 3D carousel layout (fits inside WELL_RECT).
pub(super) const ADV_CAROUSEL_PANEL: Rect = (24.0, 98.0, 466.0, 444.0);
pub(super) const ADV_INFO_PANEL: Rect = (498.0, 98.0, 278.0, 444.0);
pub(super) const ADV_CENTRE_BOX: Rect = (102.0, 148.0, 310.0, 244.0);
pub(super) const ADV_PREV_BTN: Rect = (30.0, 244.0, 32.0, 52.0);
pub(super) const ADV_NEXT_BTN: Rect = (452.0, 244.0, 32.0, 52.0);
pub(super) const ADV_NEW_ROOM_BTN: Rect = (368.0, 108.0, 112.0, 28.0);
pub(super) const ADV_SIDE_SCALE: f32 = 0.56;
pub(super) const ADV_SIDE_PEEK: f32 = 0.32;

// Advanced DHC OS Archive right-hand panel action buttons.
pub(super) const ADV_ARCH_MOVE_BTN: Rect = (512.0, 424.0, 250.0, 30.0);
pub(super) const ADV_ARCH_SWAP_BTN: Rect = (512.0, 460.0, 250.0, 30.0);
pub(super) const ADV_ARCH_DELETE_BTN: Rect = (512.0, 496.0, 250.0, 30.0);

// Advanced DHC OS Rooms right-hand panel dino list & action buttons.
pub(super) const ADV_DINO_LIST_X: f32 = 512.0;
pub(super) const ADV_DINO_LIST_Y: f32 = 204.0;
pub(super) const ADV_DINO_LIST_W: f32 = 228.0;
pub(super) const ADV_DINO_ROW_H: f32 = 34.0;
pub(super) const ADV_DINO_VISIBLE_ROWS: usize = 6;
pub(super) const ADV_DINO_UP_BTN: Rect = (744.0, 204.0, 22.0, 26.0);
pub(super) const ADV_DINO_DOWN_BTN: Rect = (
    744.0,
    204.0 + ADV_DINO_ROW_H * (ADV_DINO_VISIBLE_ROWS as f32) - 26.0,
    22.0,
    26.0,
);
pub(super) const ADV_ROOM_VIEW_BTN: Rect = (512.0, 456.0, 121.0, 32.0);
pub(super) const ADV_ROOM_EDIT_BTN: Rect = (641.0, 456.0, 121.0, 32.0);
pub(super) const ADV_ROOM_RENAME_BTN: Rect = (512.0, 496.0, 121.0, 32.0);
pub(super) const ADV_ROOM_DELETE_BTN: Rect = (641.0, 496.0, 121.0, 32.0);

/// Computes the box and brightness `[0.0, 1.0]` for an item at `offset` steps
/// from the center of the Advanced DHC OS 3D carousel (`None` when off-stage).
pub(super) fn adv_carousel_item_rect(offset: f32) -> Option<(Rect, f32)> {
    let a = offset.abs();
    if a >= 2.0 {
        return None;
    }
    let mid = ADV_CENTRE_BOX;
    let c = ADV_CAROUSEL_PANEL;
    let near = a.min(1.0);
    let scale = 1.0 - (1.0 - ADV_SIDE_SCALE) * near;
    let (w, h) = (mid.2 * scale, mid.3 * scale);
    let side_w = mid.2 * ADV_SIDE_SCALE;
    let reach = c.2 / 2.0 + side_w * (0.5 - ADV_SIDE_PEEK);
    let x = c.0 + c.2 / 2.0 + offset * reach - w / 2.0;
    let y = mid.1 + (mid.3 - h) / 2.0;
    let lit = if a <= 1.0 {
        1.0 - 0.65 * a
    } else {
        0.35 * (2.0 - a)
    };
    Some(((x, y, w, h), lit))
}

pub(super) fn adv_dino_row_rect(index_on_page: usize) -> Rect {
    (
        ADV_DINO_LIST_X,
        ADV_DINO_LIST_Y + index_on_page as f32 * ADV_DINO_ROW_H,
        ADV_DINO_LIST_W,
        ADV_DINO_ROW_H - 3.0,
    )
}

pub(super) fn room_card_rect(index_on_page: usize) -> Rect {
    let col = index_on_page % CARD_COLS;
    let row = index_on_page / CARD_COLS;
    (
        CARD_ORIGIN_X + col as f32 * (CARD_W + CARD_GAP_X),
        CARD_ORIGIN_Y + row as f32 * (CARD_H + CARD_GAP_Y),
        CARD_W,
        CARD_H,
    )
}

pub(super) fn list_row_rect(index_on_page: usize) -> Rect {
    (
        LIST_X,
        LIST_Y + index_on_page as f32 * LIST_ROW_H,
        LIST_W,
        LIST_ROW_H - 4.0,
    )
}

pub(super) fn room_choice_rect() -> Rect {
    (220.0, 146.0, 360.0, 308.0)
}

pub(super) fn room_choice_buttons(can_delete: bool) -> Vec<(Rect, HubButton, bool)> {
    let (bx, bw, bh, gap) = (256.0, 288.0, 34.0, 10.0);
    let y0 = 224.0;
    let mut btns = vec![
        ((bx, y0, bw, bh), HubButton::View, false),
        ((bx, y0 + (bh + gap), bw, bh), HubButton::Edit, false),
        (
            (bx, y0 + 2.0 * (bh + gap), bw, bh),
            HubButton::Rename,
            false,
        ),
    ];
    if can_delete {
        btns.push((
            (bx, y0 + 3.0 * (bh + gap), bw, bh),
            HubButton::DeleteRoom,
            true,
        ));
        btns.push((
            (bx, y0 + 4.0 * (bh + gap), bw, bh),
            HubButton::Cancel,
            false,
        ));
    } else {
        btns.push((
            (bx, y0 + 3.0 * (bh + gap), bw, bh),
            HubButton::Cancel,
            false,
        ));
    }
    btns
}

pub(super) fn rename_modal_rect() -> Rect {
    (200.0, 200.0, 400.0, 194.0)
}

pub(super) fn rename_input_rect() -> Rect {
    (232.0, 266.0, 336.0, 34.0)
}

pub(super) fn rename_buttons() -> (Rect, Rect) {
    ((232.0, 326.0, 158.0, 34.0), (410.0, 326.0, 158.0, 34.0))
}

pub(super) fn confirm_modal_rect() -> Rect {
    (190.0, 196.0, 420.0, 208.0)
}

pub(super) fn confirm_buttons() -> (Rect, Rect) {
    ((224.0, 342.0, 196.0, 34.0), (434.0, 342.0, 142.0, 34.0))
}

pub(super) fn detail_modal_rect() -> Rect {
    (112.0, 126.0, 576.0, 348.0)
}

pub(super) fn archive_detail_buttons() -> [(Rect, HubButton, bool); 4] {
    [
        (
            (136.0, 416.0, 166.0, 34.0),
            HubButton::MoveToTrophyRoom,
            false,
        ),
        ((312.0, 416.0, 126.0, 34.0), HubButton::SwapWith, false),
        ((448.0, 416.0, 108.0, 34.0), HubButton::Delete, true),
        ((566.0, 416.0, 98.0, 34.0), HubButton::Close, false),
    ]
}

pub(super) fn room_trophy_buttons() -> [(Rect, HubButton, bool); 5] {
    [
        ((132.0, 416.0, 134.0, 34.0), HubButton::MoveToArchive, false),
        ((274.0, 416.0, 162.0, 34.0), HubButton::MoveToRoom, false),
        ((444.0, 416.0, 96.0, 34.0), HubButton::SwapWith, false),
        ((548.0, 416.0, 68.0, 34.0), HubButton::Delete, true),
        ((624.0, 416.0, 46.0, 34.0), HubButton::Close, false),
    ]
}

pub(super) fn picker_modal_rect() -> Rect {
    (138.0, 106.0, 524.0, 388.0)
}

pub(super) const PICKER_VISIBLE_ROWS: usize = 6;
pub(super) const PICKER_ROW_H: f32 = 38.0;

pub(super) fn picker_row_rect(index_on_page: usize) -> Rect {
    (
        164.0,
        176.0 + index_on_page as f32 * PICKER_ROW_H,
        444.0,
        PICKER_ROW_H - 4.0,
    )
}

pub(super) fn picker_scroll_buttons() -> (Rect, Rect) {
    ((616.0, 176.0, 26.0, 30.0), (616.0, 370.0, 26.0, 30.0))
}

pub(super) fn picker_cancel_rect() -> Rect {
    (496.0, 436.0, 146.0, 34.0)
}

pub(super) fn picker_create_rect() -> Rect {
    (164.0, 436.0, 224.0, 34.0)
}

pub(super) fn swap_tab_rect(idx: usize) -> Rect {
    (164.0 + idx as f32 * 96.0, 146.0, 90.0, 24.0)
}

/// The button that opens the choice for the waiting trophies again.
pub(super) const WAITING_BTN: Rect = (440.0, 62.0, 200.0, 32.0);

/// The box of the choice for a waiting trophy.
pub(super) fn waiting_modal_rect() -> Rect {
    (112.0, 40.0, 576.0, 506.0)
}

/// Its buttons, two a row, tall enough for a finger. `archive`: the Archive
/// has space by now.
pub(super) fn waiting_buttons(archive: bool) -> Vec<(Rect, HubButton, bool)> {
    let mut buttons = vec![(HubButton::MoveToRoom, false)];
    if archive {
        buttons.push((HubButton::MoveToArchive, false));
    }
    buttons.extend([
        (HubButton::ReplaceAnother, false),
        (HubButton::MakeSpace, false),
        (HubButton::Discard, true),
        (HubButton::Later, false),
    ]);
    let (x, y, w, h, gap) = (136.0, 366.0, 258.0, 46.0, 12.0);
    buttons
        .into_iter()
        .enumerate()
        .map(|(i, (button, danger))| {
            let at = ((i % 2) as f32, (i / 2) as f32);
            let r = (x + at.0 * (w + gap), y + at.1 * (h + gap), w, h);
            (r, button, danger)
        })
        .collect()
}
