//! Erases a button's wording by tiling the clean strip (or blending the clean
//! rows) over it.

use super::plan::{column_mean, Strip};
use super::regions::{px, set, Bx};
use super::*;

/// Width of the soft seam at the erased box's edges.
const FEATHER: usize = 3;

/// Strip texture (see [`texture`]) from which a plate counts as camouflage:
/// it is repeated, not mirrored, and its margin rows are smoothed.
pub(super) const TEXTURED: f32 = 10.0;
/// Overlap of two repeats of the strip, and the reach of the margin-row smoothing.
pub(super) const CROSSFADE: usize = 8;

const SMOOTH: usize = 10;

/// Spread (standard deviation) of the strip's column brightness: flat
/// plates stay under 9, the camouflage plates of Fallen Kings read 10 to 24.
pub(super) fn texture(img: &[u8], e: Bx, strip: Strip) -> f32 {
    let (x0, x1) = match strip {
        Strip::Right(x, w) | Strip::Left(x, w) => (x, x + w - 1),
        Strip::Vertical => (e.x0, e.x1),
    };
    let v: Vec<f32> = (x0..=x1).map(|x| column_mean(img, e, x)).collect();
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    (v.iter().map(|a| (a - mean).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
}

/// Colour of `a` and `b` mixed `t` (0 = `a`).
fn mix(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    [0, 1, 2, 3].map(|c| (f32::from(a[c]) * (1.0 - t) + f32::from(b[c]) * t).round() as u8)
}

/// Row `y` averaged over `x` +- [`SMOOTH`]: the margin rows of a camouflage
/// plate (clean of wording) without their blobs, so the rows blended
/// across the erased box do not streak.
fn smooth_row(img: &[u8], x: usize, y: usize) -> [u8; 4] {
    let (lo, hi) = (x.saturating_sub(SMOOTH), (x + SMOOTH).min(W - 1));
    let n = (hi - lo + 1) as u32;
    [0, 1, 2, 3].map(|c| ((lo..=hi).map(|i| u32::from(px(img, i, y)[c])).sum::<u32>() / n) as u8)
}

/// The strip sample for `d` pixels from the box edge, tiled by translation
/// (not mirrored) with a [`CROSSFADE`] at each repeat: a camouflage plate
/// mirrored shows paired blobs and folds, a repeated one only a soft seam.
fn repeat_at(strip: Strip, d: usize, sample: impl Fn(usize) -> [u8; 4]) -> [u8; 4] {
    let w = match strip {
        Strip::Right(_, w) | Strip::Left(_, w) => w,
        Strip::Vertical => return sample(0),
    };
    let fade = CROSSFADE.min(w / 3);
    let period = w - fade;
    let j = d % period;
    if d < period || j >= fade {
        sample(j)
    } else {
        // Continues the previous repeat's end into this repeat's start.
        mix(
            sample(j + period),
            sample(j),
            (j + 1) as f32 / (fade + 1) as f32,
        )
    }
}

/// Index `j` bounced back and forth over `0..n`: 0 1 2 2 1 0 0 1 ...
pub(super) fn pingpong(j: usize, n: usize) -> usize {
    let m = j % (2 * n);
    if m < n {
        m
    } else {
        2 * n - 1 - m
    }
}

/// Paints the clean strip, mirrored and tiled (repeated on a textured plate),
/// over box `e`; the box's edges
/// blend into what was there over [`FEATHER`] pixels.
pub(super) fn erase(img: &mut [u8], e: Bx, strip: Strip) {
    let src = img.to_vec();
    let textured = texture(&src, e, strip) >= TEXTURED;
    for y in e.y0..=e.y1 {
        for x in e.x0..=e.x1 {
            let tiled = match strip {
                Strip::Right(x0, _) if textured => {
                    repeat_at(strip, e.x1 - x, |j| px(&src, x0 + j, y))
                }
                Strip::Left(x0, w) if textured => {
                    repeat_at(strip, x - e.x0, |j| px(&src, x0 + w - 1 - j, y))
                }
                Strip::Right(x0, w) => px(&src, x0 + pingpong(e.x1 - x, w), y),
                Strip::Left(x0, w) => px(&src, x0 + w - 1 - pingpong(x - e.x0, w), y),
                Strip::Vertical => {
                    let row = |y| {
                        if textured {
                            smooth_row(&src, x, y)
                        } else {
                            px(&src, x, y)
                        }
                    };
                    let t = (y - e.y0 + 1) as f32 / (e.y1 - e.y0 + 2) as f32;
                    mix(row(e.y0 - 1), row(e.y1 + 1), t)
                }
            };
            let edge = (x - e.x0).min(e.x1 - x).min(y - e.y0).min(e.y1 - y);
            let a = ((edge + 1) as f32 / (FEATHER + 1) as f32).min(1.0);
            let old = px(&src, x, y);
            set(
                img,
                x,
                y,
                [0, 1, 2].map(|c| {
                    (f32::from(tiled[c]) * a + f32::from(old[c]) * (1.0 - a)).round() as u8
                }),
            );
        }
    }
}
