//! The buttons' lettering face: laying out a label over a plate and
//! compositing it.

use super::plan::Plan;
use super::regions::{px, set, Bx};
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont, VariableFont};

/// Weight of the lettering (the face ranges 400 to 900); stems come out 6 px at the vanilla size.
const WEIGHT: f32 = 800.0;
/// Share of the old wording's measured height used for the new capitals. The
/// measured box includes the bevel and the overshoot of round letters, so the
/// vanilla capitals are about 0.84 of it (23 px of 27 on the main board).
const CAP_SCALE: f32 = 0.84;
const FONT: &[u8] = include_bytes!("../../../assets/fonts/Cinzel.ttf");

/// Space kept between new wording and the plate's right border.
pub(super) const FIT_MARGIN: usize = 14;

/// The buttons' lettering face: heavy (the face is variable, 400..900).
pub(super) fn font() -> Option<FontRef<'static>> {
    let mut font = FontRef::try_from_slice(FONT).ok()?;
    font.set_variation(b"wght", WEIGHT);
    Some(font)
}

/// Coverage (0..1) of the lettering over the button's pixel box.
pub(super) struct Coverage {
    pub(super) bx: Bx,
    pub(super) data: Vec<f32>,
}

/// Where a button's lettering goes: its size, and its centre's offset from
/// the plate's centre.
#[derive(Clone, Copy, Debug)]
pub(super) struct Metrics {
    pub(super) size: f32,
    pub(super) dy: f32,
}

/// The cap height of `font` at `size` px.
fn cap_height(font: &FontRef, size: f32) -> Option<f32> {
    let g = font
        .glyph_id('M')
        .with_scale_and_position(size, point(0.0, 0.0));
    font.outline_glyph(g).map(|o| o.px_bounds().height())
}

/// The metrics the plate's own wording gives: the size from its ink's
/// height, the offset from the ink's centre.
pub(super) fn metrics(font: &FontRef, plan: &Plan) -> Option<Metrics> {
    let size = plan.text.h() as f32 * CAP_SCALE * 100.0 / cap_height(font, 100.0)?.max(1.0);
    let dy =
        (plan.text.y0 + plan.text.y1) as f32 / 2.0 - (plan.button.y0 + plan.button.y1) as f32 / 2.0;
    Some(Metrics { size, dy })
}

pub(super) fn lettering(font: &FontRef, plan: &Plan, text: &str) -> Option<Coverage> {
    lettering_with(font, plan, text, metrics(font, plan)?)
}

/// The span a label may take inside its plate: `(left, hi)`, inclusive.
fn room(plan: &Plan) -> (usize, usize) {
    let left = if plan.medallion {
        plan.text.x0
    } else {
        plan.lo
    };
    (left, plan.hi.saturating_sub(FIT_MARGIN).max(left + 1))
}

/// The advance width of `text` at `size` px, with the letter spacing.
fn width_at(font: &FontRef, text: &str, size: f32) -> f32 {
    let n = text.chars().count().saturating_sub(1) as f32;
    let sf = font.as_scaled(PxScale::from(size));
    let adv: f32 = text.chars().map(|c| sf.h_advance(font.glyph_id(c))).sum();
    adv + size * 0.08 * n
}

/// `size`, condensed if needed so `text` fits the plate's room.
pub(super) fn fit_size(font: &FontRef, plan: &Plan, text: &str, size: f32) -> f32 {
    let (left, hi) = room(plan);
    let room = (hi - left) as f32;
    let w = width_at(font, text, size);
    if w > room {
        size * room / w
    } else {
        size
    }
}

/// `text` in the face, as tall as the old wording's capitals, aligned as
/// they were (left beside a medallion, else centred), and condensed in size
/// to fit the room inside the plate border when it is longer.
///
/// [`lettering`] at the given metrics, so several plates can share one face.
pub(super) fn lettering_with(
    font: &FontRef,
    plan: &Plan,
    text: &str,
    m: Metrics,
) -> Option<Coverage> {
    let size = fit_size(font, plan, text, m.size);
    let hi = room(plan).1;
    let scale = PxScale::from(size);
    let sf = font.as_scaled(scale);
    let w = width_at(font, text, size);
    let x0 = if plan.medallion {
        plan.text.x0 as f32
    } else {
        let c = (plan.text.x0 + plan.text.x1) as f32 / 2.0 - w / 2.0;
        c.clamp(plan.lo as f32, (hi as f32 - w).max(plan.lo as f32))
    };
    let centre = (plan.button.y0 + plan.button.y1) as f32 / 2.0 + m.dy;
    let baseline = centre + cap_height(font, size)? / 2.0;
    let bx = plan.button;
    let mut data = vec![0.0f32; bx.w() * bx.h()];
    let mut pen = x0;
    for c in text.chars() {
        let id = font.glyph_id(c);
        if let Some(o) = font.outline_glyph(id.with_scale_and_position(scale, point(pen, baseline)))
        {
            let b = o.px_bounds();
            o.draw(|gx, gy, v| {
                let (x, y) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                if x >= bx.x0 as i32 && y >= bx.y0 as i32 {
                    let (x, y) = (x as usize - bx.x0, y as usize - bx.y0);
                    if x < bx.w() && y < bx.h() {
                        data[y * bx.w() + x] = data[y * bx.w() + x].max(v.clamp(0.0, 1.0));
                    }
                }
            });
        }
        pen += sf.h_advance(id) + size * 0.08;
    }
    Some(Coverage { bx, data })
}

/// The lettering's alpha at (`x`, `y`) of its box; with `bloom`, under a
/// soft halo.
fn alpha(cov: &Coverage, x: usize, y: usize, bloom: bool) -> f32 {
    let (w, h) = (cov.bx.w(), cov.bx.h());
    let t = cov.data[y * w + x];
    if !bloom {
        return t;
    }
    let mut s = 0.0;
    for dy in -2i32..=2 {
        for dx in -2i32..=2 {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if (0..w as i32).contains(&nx) && (0..h as i32).contains(&ny) {
                s += cov.data[ny as usize * w + nx as usize];
            }
        }
    }
    t.max((s / 25.0 * 1.6).min(1.0) * 0.55)
}

/// The lettering as straight-alpha RGBA the size of its box.
pub(super) fn sprite(cov: &Coverage, fg: [u8; 3], bloom: bool) -> Vec<u8> {
    let (w, h) = (cov.bx.w(), cov.bx.h());
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let a = alpha(cov, x, y, bloom);
            let o = (y * w + x) * 4;
            out[o..o + 3].copy_from_slice(&fg);
            out[o + 3] = (a * 255.0).round() as u8;
        }
    }
    out
}

/// Composites the lettering in `fg`; with `bloom`, under a soft halo.
pub(super) fn stamp(img: &mut [u8], cov: &Coverage, fg: [u8; 3], bloom: bool) {
    let (w, h) = (cov.bx.w(), cov.bx.h());
    for y in 0..h {
        for x in 0..w {
            let a = alpha(cov, x, y, bloom);
            if a <= 0.0 {
                continue;
            }
            let (px_, py_) = (cov.bx.x0 + x, cov.bx.y0 + y);
            let old = px(img, px_, py_);
            set(
                img,
                px_,
                py_,
                [0, 1, 2]
                    .map(|c| (f32::from(fg[c]) * a + f32::from(old[c]) * (1.0 - a)).round() as u8),
            );
        }
    }
}
