//! 9-slice geometry: a sprite's corners keep their size and shape, its
//! edges stretch along one axis and its middle along both.

/// One quad: where on screen (`x, y, w, h`, pixels) and which texels
/// (`u0, v0, u1, v1`, 0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub dst: [f32; 4],
    pub uv: [f32; 4],
}

/// The quads drawing the sprite at `rect` (insets `slice`, in an atlas
/// `side` pixels square) over `dst` screen pixels. `unit` is screen pixels
/// to an atlas pixel of border: borders scale alike in both directions,
/// whatever the shape of `dst`, and shrink together when it is too small
/// for them. Edges fall on whole pixels, so no seams show.
pub fn patches(
    rect: [u32; 4],
    slice: [u32; 4],
    side: u32,
    dst: [f32; 4],
    unit: f32,
) -> impl Iterator<Item = Patch> {
    let [x, y, w, h] = rect.map(|v| v as f32);
    let [l, t, r, b] = slice.map(|v| v as f32);
    let [dx, dy, dw, dh] = dst;
    let mut k = unit;
    if l + r > 0.0 {
        k = k.min(dw / (l + r));
    }
    if t + b > 0.0 {
        k = k.min(dh / (t + b));
    }
    let k = k.max(0.0);
    let edges = |at: f32, len: f32, a: f32, z: f32| {
        [at, at + a * k, at + len - z * k, at + len].map(f32::round)
    };
    let xs = edges(dx, dw, l, r);
    let ys = edges(dy, dh, t, b);
    let us = [x, x + l, x + w - r, x + w];
    let vs = [y, y + t, y + h - b, y + h];
    // Half a texel off the edges that could bleed: the sprite's own (its
    // neighbours in the atlas) and a stretched span's (its borders).
    let span = move |e: [f32; 4], i: usize, stretched: bool| {
        let (mut a, mut z) = (e[i], e[i + 1]);
        if stretched || i == 0 {
            a += 0.5;
        }
        if stretched || i == 2 {
            z -= 0.5;
        }
        let mid = (e[i] + e[i + 1]) / 2.0;
        (a.min(mid) / side as f32, z.max(mid) / side as f32)
    };
    (0..9).filter_map(move |n| {
        let (i, j) = (n % 3, n / 3);
        let (pw, ph) = (xs[i + 1] - xs[i], ys[j + 1] - ys[j]);
        let (tw, th) = (us[i + 1] - us[i], vs[j + 1] - vs[j]);
        if pw <= 0.0 || ph <= 0.0 || tw <= 0.0 || th <= 0.0 {
            return None;
        }
        // With no insets the one span is the whole sprite.
        let (sx, sy) = (i == 1 && l + r > 0.0, j == 1 && t + b > 0.0);
        let (u0, u1) = if l + r > 0.0 {
            span(us, i, sx)
        } else {
            ((x + 0.5) / side as f32, (x + w - 0.5) / side as f32)
        };
        let (v0, v1) = if t + b > 0.0 {
            span(vs, j, sy)
        } else {
            ((y + 0.5) / side as f32, (y + h - 0.5) / side as f32)
        };
        Some(Patch {
            dst: [xs[i], ys[j], pw, ph],
            uv: [u0, v0, u1, v1],
        })
    })
}
