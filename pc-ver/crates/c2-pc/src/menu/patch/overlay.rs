//! The phone overlay's art: the PC board with its wording blurred, and the
//! left column its touch buttons are laid in.

use super::regions::{button_box, px, set, Bx};
use super::*;

/// The overlay's art from the PC game's `dir` (its MENU frames). `None`
/// when the board is missing, not the 800x600 one, or has no left column.
pub(in crate::menu) fn overlay_art(dir: &Path) -> Option<OverlayArt> {
    let t = board::read_tga(dir, "MENUM.TGA").filter(|t| t.width == W && t.height == H)?;
    let mut rgba = c2_core::color::image_to_rgba8(&t.pixels, false);
    let hit = std::fs::read(find_file(dir, "MAIN_MAP.RAW")?)
        .ok()
        .filter(|h| h.len() == W / 2 * (H / 2))?;
    let column = column_box(&hit)?;
    let stats = button_box(&hit, STATS_REGION).map(|(b, _)| b.rect());
    blur_wording(&mut rgba, &hit);
    Some(OverlayArt {
        rgba,
        column,
        stats,
    })
}

/// The PC board's top-bar STATISTICS region. It keeps its wording in an
/// overlay: the PC's own button does the job, so it is not blurred.
pub(in crate::menu) const STATS_REGION: u8 = 6;

/// Blurs every button of the PC board: none of its wording or plates may show
/// under the touch buttons or beside them. That covers the left column (1 to
/// 5) and the MEE boards' Survival and Multiplayer (7 and 8). The top bar's
/// STATISTICS (6) is left as drawn.
pub(super) fn blur_wording(rgba: &mut [u8], hit: &[u8]) {
    for (b, _) in (1..=8)
        .filter(|&r| r != STATS_REGION)
        .filter_map(|r| button_box(hit, r))
    {
        blur_box(rgba, b, WORDING_BLUR);
    }
}

/// Blur radius (pixels) of the PC wording boxes in an overlay (the words stay
/// unreadable).
pub(in crate::menu) const WORDING_BLUR: usize = 14;

/// Blurs `[x0..=x1, y0..=y1]` in an 800x600 RGBA8 image with box radius `r`.
pub(in crate::menu) fn blur_rect(
    img: &mut [u8],
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    r: usize,
) {
    if img.len() < W * H * 4 || r == 0 || x0 > x1 || y0 > y1 {
        return;
    }
    let b = Bx {
        x0: x0.min(W - 1),
        y0: y0.min(H - 1),
        x1: x1.min(W - 1),
        y1: y1.min(H - 1),
    };
    blur_box(img, b, r);
}

/// The box of the PC's left column: the boxes of regions 1 to 5 taken
/// together. `None` when fewer than two of the regions exist.
pub(super) fn column_box(hit: &[u8]) -> Option<Rect> {
    let boxes: Vec<Bx> = (1..=5)
        .filter_map(|r| button_box(hit, r).map(|(b, _)| b))
        .collect();
    if boxes.len() < 2 {
        return None;
    }
    Some(
        Bx {
            x0: boxes.iter().map(|b| b.x0).min()?,
            y0: boxes.iter().map(|b| b.y0).min()?,
            x1: boxes.iter().map(|b| b.x1).max()?,
            y1: boxes.iter().map(|b| b.y1).max()?,
        }
        .rect(),
    )
}

/// `column` cut into `n` equal rows with a small gap.
pub(in crate::menu) fn column_slots((x, y, w, h): Rect, n: usize) -> impl Iterator<Item = Rect> {
    const GAP: f32 = 2.0;
    let row = h / n as f32;
    (0..n).map(move |i| (x, y + i as f32 * row + GAP, w, row - 2.0 * GAP))
}

/// Blurs the pixels in `b` with a box of radius `r` (two separable passes,
/// clamped at the picture's edges). The box is read as it was before, so the
/// blur does not spread across it as it goes.
pub(super) fn blur_box(img: &mut [u8], b: Bx, r: usize) {
    let src = img.to_vec();
    let top = b.y0.saturating_sub(r);
    let bottom = (b.y1 + r).min(H - 1);
    let cols = b.w();
    // Horizontal pass over the rows the vertical pass reads.
    let mut mid = vec![[0f32; 3]; (bottom - top + 1) * cols];
    for y in top..=bottom {
        for (ci, x) in (b.x0..=b.x1).enumerate() {
            let (xa, xb) = (x.saturating_sub(r), (x + r).min(W - 1));
            let mut sum = [0f32; 3];
            for xx in xa..=xb {
                let c = px(&src, xx, y);
                for k in 0..3 {
                    sum[k] += f32::from(c[k]);
                }
            }
            let n = (xb - xa + 1) as f32;
            mid[(y - top) * cols + ci] = sum.map(|v| v / n);
        }
    }
    // Vertical pass, written into the box.
    for y in b.y0..=b.y1 {
        let (ya, yb) = (y.saturating_sub(r), (y + r).min(H - 1));
        for (ci, x) in (b.x0..=b.x1).enumerate() {
            let mut sum = [0f32; 3];
            for yy in ya..=yb {
                let m = mid[(yy - top) * cols + ci];
                for k in 0..3 {
                    sum[k] += m[k];
                }
            }
            let n = (yb - ya + 1) as f32;
            set(img, x, y, sum.map(|v| (v / n).round() as u8));
        }
    }
}
