//! Pixel boxes of the board: a hit-map region's button and pixel access.

use super::*;

/// An inclusive pixel box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Bx {
    pub(super) x0: usize,
    pub(super) y0: usize,
    pub(super) x1: usize,
    pub(super) y1: usize,
}

impl Bx {
    pub(super) fn w(&self) -> usize {
        self.x1 - self.x0 + 1
    }
    pub(super) fn h(&self) -> usize {
        self.y1 - self.y0 + 1
    }
    pub(super) fn rect(&self) -> Rect {
        (
            self.x0 as f32,
            self.y0 as f32,
            self.w() as f32,
            self.h() as f32,
        )
    }
}

/// Region `region`'s pixel box and how much of it the region fills.
pub(super) fn button_box(hit: &[u8], region: u8) -> Option<(Bx, f32)> {
    if hit.len() != W / 2 * (H / 2) {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1, mut n) = (usize::MAX, usize::MAX, 0, 0, 0usize);
    for (i, _) in hit.iter().enumerate().filter(|(_, &r)| r == region) {
        let (x, y) = (i % (W / 2), i / (W / 2));
        (x0, y0, x1, y1, n) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y), n + 1);
    }
    if n == 0 {
        return None;
    }
    let b = Bx {
        x0: x0 * 2,
        y0: y0 * 2,
        x1: x1 * 2 + 1,
        y1: y1 * 2 + 1,
    };
    Some((b, (n * 4) as f32 / (b.w() * b.h()) as f32))
}

pub(super) fn px(img: &[u8], x: usize, y: usize) -> [u8; 4] {
    let i = (y * W + x) * 4;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

pub(super) fn set(img: &mut [u8], x: usize, y: usize, c: [u8; 3]) {
    let i = (y * W + x) * 4;
    img[i..i + 3].copy_from_slice(&c);
}
