//! Measures a lettered button: its wording, the box to erase, the clean strip
//! to mirror over it and the lettering's colours.

use super::regions::{button_box, px, Bx};
use super::*;

/// Summed channel difference (idle vs hover) of a pixel that belongs to the text.
const LIT: i32 = 60;
/// Fewest text pixels a plate must show to be trusted as having wording.
const MIN_LIT: usize = 40;
/// Gap between two columns of text pixels that still belong to one word.
const WORD_GAP: usize = 8;
/// The narrower gap that separates a medallion from wording set close to it.
const RING_GAP: usize = 4;
/// Margin kept around the text.
const PAD: usize = 4;

/// Narrowest clean strip worth mirroring.
const MIN_STRIP: usize = 6;
const MAX_STRIP: usize = 64;

/// Far-end strip columns checked for the plate border, and how far (of 255)
/// from the strip's median brightness one must be to count as border.
const BORDER_COLS: usize = 3;
const BORDER_DEV: f32 = 14.0;

/// Smallest fill of its bounding box that a button may have.
const MIN_FILL: f32 = 0.85;

/// Where the clean strip that is mirrored over the text lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Strip {
    /// Right of the erased box: `x0`.., `w` wide.
    Right(usize, usize),
    /// Left of it, ending just before the box: `w` wide.
    Left(usize, usize),
    /// None beside it: blend the rows above and below.
    Vertical,
}

/// Everything the erase and the stamp need, measured from the art.
#[derive(Debug)]
pub(super) struct Plan {
    pub(super) button: Bx,
    pub(super) erase: Bx,
    pub(super) text: Bx,
    pub(super) strip: Strip,
    /// The button has a medallion left of its wording, which stays left-aligned.
    pub(super) medallion: bool,
    /// The room inside the plate border, left and right.
    pub(super) lo: usize,
    pub(super) hi: usize,
    pub(super) idle_fg: [u8; 3],
    pub(super) hover_fg: [u8; 3],
}

/// The colour of the lettering in `img`: the mean of the quarter of the
/// text-box pixels that differ most from the plate (the mean of the box's
/// pixels that are not wording, which the glow does not reach).
fn ink(img: &[u8], wording: &[&(usize, usize, i32)], text: Bx) -> [u8; 3] {
    let mut on = vec![false; W * H];
    for l in wording {
        on[l.1 * W + l.0] = true;
    }
    let (mut plate, mut n) = ([0usize; 3], 0usize);
    for y in text.y0..=text.y1 {
        for x in text.x0..=text.x1 {
            if !on[y * W + x] {
                let p = px(img, x, y);
                (0..3).for_each(|c| plate[c] += usize::from(p[c]));
                n += 1;
            }
        }
    }
    let plate = [0, 1, 2].map(|c| (plate[c] / n.max(1)) as i32);
    let far = |l: &(usize, usize, i32)| {
        let p = px(img, l.0, l.1);
        (0..3)
            .map(|c| (i32::from(p[c]) - plate[c]).abs())
            .sum::<i32>()
    };
    let mut v: Vec<_> = wording
        .iter()
        .map(|l| (far(l), px(img, l.0, l.1)))
        .collect();
    v.sort_by_key(|e| std::cmp::Reverse(e.0));
    v.truncate((v.len() / 4).max(1));
    [0, 1, 2].map(|c| (v.iter().map(|e| usize::from(e.1[c])).sum::<usize>() / v.len()) as u8)
}

/// Measures the button; `None` when it is not a lettered, rectangular plate
/// with a clean strip (or clean rows) to mirror.
pub(super) fn plan(idle: &[u8], hover: &[u8], hit: &[u8], region: u8) -> Option<Plan> {
    let (button, fill) = button_box(hit, region)?;
    if fill < MIN_FILL {
        return None;
    }
    // The pixels the hover changes: the wording (and its glow).
    let mut lit = Vec::new();
    for y in button.y0..=button.y1 {
        for x in button.x0..=button.x1 {
            if hit[(y / 2) * (W / 2) + x / 2] != region {
                continue;
            }
            let (a, b) = (px(idle, x, y), px(hover, x, y));
            let d: i32 = (0..3)
                .map(|c| (i32::from(a[c]) - i32::from(b[c])).abs())
                .sum();
            if d >= LIT {
                lit.push((x, y, d));
            }
        }
    }
    if lit.len() < MIN_LIT {
        return None;
    }
    // Word runs by column; a first run well apart from the rest, within the
    // button's height of its left edge, is a medallion (not wording).
    let mut cols = vec![false; W];
    for &(x, _, _) in &lit {
        cols[x] = true;
    }
    let runs_with = |from: usize, gap: usize| {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for x in (from..=button.x1).filter(|&x| cols[x]) {
            match runs.last_mut() {
                Some(r) if x - r.1 <= gap => r.1 = x,
                _ => runs.push((x, x)),
            }
        }
        runs
    };
    let mut runs = runs_with(button.x0, WORD_GAP);
    // A ring set close to its wording (CREDITS, QUIT) merges with it under
    // the word gap: split off a ring-sized first run at a narrower gap.
    let reach = button.x0 + button.h() * 6 / 5;
    if let Some(&ring) = runs_with(button.x0, RING_GAP).first() {
        let near = ring.0 <= button.x0 + button.h() / 4 && ring.1 <= reach;
        if runs[0].1 > ring.1 && near && ring.1 - ring.0 >= button.h() / 2 {
            let mut split = vec![ring];
            split.extend(runs_with(ring.1 + 1, WORD_GAP));
            runs = split;
        }
    }
    let medallion = runs.len() >= 2 && runs[0].1 - button.x0 <= button.h() * 6 / 5;
    let text_x0 = if medallion { runs[1].0 } else { runs[0].0 };
    let wording: Vec<_> = lit.iter().filter(|l| l.0 >= text_x0).collect();
    if wording.len() < MIN_LIT {
        return None;
    }
    let text = Bx {
        x0: text_x0,
        y0: wording.iter().map(|l| l.1).min()?,
        x1: wording.iter().map(|l| l.0).max()?,
        y1: wording.iter().map(|l| l.1).max()?,
    };
    // The wording's colour in each state.
    let (idle_fg, hover_fg) = (ink(idle, &wording, text), ink(hover, &wording, text));

    // The box to erase and the clean room around it, inside the plate border.
    let inset = (button.h() / 8).max(4);
    let lo = if medallion {
        runs[0].1 + 3
    } else {
        button.x0 + inset
    };
    let hi = button.x1.saturating_sub(inset);
    let erase = Bx {
        x0: text.x0.saturating_sub(PAD).max(lo),
        y0: text.y0.saturating_sub(PAD).max(button.y0 + 1),
        x1: (text.x1 + PAD).min(hi),
        y1: (text.y1 + PAD).min(button.y1 - 1),
    };
    let right = hi.saturating_sub(erase.x1);
    let left = erase.x0.saturating_sub(lo);
    let strip = if right >= MIN_STRIP {
        Strip::Right(erase.x1 + 1, right.min(MAX_STRIP))
    } else if left >= MIN_STRIP {
        Strip::Left(erase.x0 - left.min(MAX_STRIP), left.min(MAX_STRIP))
    } else if erase.y0 >= button.y0 + 3 && erase.y1 + 3 <= button.y1 {
        Strip::Vertical
    } else {
        return None;
    };
    let strip = trim_border(idle, erase, strip);
    Some(Plan {
        button,
        erase,
        text,
        strip,
        medallion,
        lo,
        hi,
        idle_fg,
        hover_fg,
    })
}

/// Mean brightness of column `x` over the rows of `e`.
pub(super) fn column_mean(img: &[u8], e: Bx, x: usize) -> f32 {
    let sum: f32 = (e.y0..=e.y1)
        .map(|y| {
            px(img, x, y)[..3]
                .iter()
                .map(|&c| f32::from(c))
                .sum::<f32>()
        })
        .sum();
    sum / (3 * e.h()) as f32
}

/// The strip without the plate's own border: its far end can reach the
/// bright inner frame line, which repeating would copy into the erased box
/// as vertical lines. Drops far-end columns while one of the last
/// [`BORDER_COLS`] departs from the strip's median by over [`BORDER_DEV`].
pub(super) fn trim_border(img: &[u8], e: Bx, strip: Strip) -> Strip {
    let (x0, w, right) = match strip {
        Strip::Right(x, w) => (x, w, true),
        Strip::Left(x, w) => (x, w, false),
        Strip::Vertical => return strip,
    };
    let v: Vec<f32> = (x0..x0 + w).map(|x| column_mean(img, e, x)).collect();
    let mut sorted = v.clone();
    sorted.sort_by(f32::total_cmp);
    let median = sorted[w / 2];
    let odd = |i: usize| (v[i] - median).abs() > BORDER_DEV;
    let mut keep = w;
    while keep > MIN_STRIP {
        let far = |k: usize| if right { keep - 1 - k } else { w - keep + k };
        if (0..BORDER_COLS).any(|k| odd(far(k))) {
            keep -= 1;
        } else {
            break;
        }
    }
    match strip {
        Strip::Right(x, _) => Strip::Right(x, keep),
        _ => Strip::Left(x0 + w - keep, keep),
    }
}
