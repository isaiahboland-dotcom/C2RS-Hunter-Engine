//! Synthetic boards and checks shared by the board patch's tests.

use super::erase::{erase, pingpong, texture, CROSSFADE, TEXTURED};
use super::lettering::{font, lettering, Coverage, FIT_MARGIN};
use super::overlay::{blur_box, blur_wording, column_box, WORDING_BLUR};
use super::plan::{column_mean, plan, trim_border, Plan, Strip};
use super::regions::{px, set, Bx};
use super::*;

mod erase;
mod overlay;
mod page;
mod plan;
mod real_art;
mod relabel;

/// One synthetic button: a plate of `h` rows at (200, 300), `w` wide.
pub(super) struct Spec {
    pub(super) w: usize,
    pub(super) h: usize,
    pub(super) medallion: bool,
    /// Wording left edge and width (`None`: no wording at all).
    pub(super) text: Option<(usize, usize)>,
    pub(super) dark_on_light: bool,
    /// Cut the plate's corners off (a non-rectangular region).
    pub(super) round: bool,
}

pub(super) const X0: usize = 200;
pub(super) const Y0: usize = 300;

impl Spec {
    pub(super) fn new() -> Self {
        Self {
            w: 240,
            h: 60,
            medallion: false,
            text: Some((250, 90)),
            dark_on_light: false,
            round: false,
        }
    }

    fn bg(&self, x: usize, y: usize) -> [u8; 4] {
        // Vertical shading and a horizontal grain, so mirroring is visible.
        let base = if self.dark_on_light { 200 } else { 30 };
        let v = base + ((y - Y0) / 2) as u8 + (x % 7) as u8 * 2;
        let edge = x < X0 + 3 || y < Y0 + 3 || x >= X0 + self.w - 3 || y >= Y0 + self.h - 3;
        let v = if edge { v / 2 } else { v };
        [v, v, v, 255]
    }

    fn lit(&self, x: usize, y: usize) -> bool {
        let Some((tx, tw)) = self.text else {
            return false;
        };
        let (top, bot) = (Y0 + self.h / 2 - self.h / 6, Y0 + self.h / 2 + self.h / 6);
        let letter = (x >= tx && x < tx + tw && (x - tx) % 16 < 10) && y >= top && y < bot;
        let medal = self.medallion
            && x >= X0 + 8
            && x < X0 + 8 + self.h - 16
            && y >= Y0 + 8
            && y < Y0 + self.h - 8;
        letter || medal
    }

    /// (idle, hover, stats, hit map).
    pub(super) fn art(&self) -> (Art, Vec<u8>) {
        let (idle_c, hov_c) = if self.dark_on_light {
            ([40, 20, 10], [120, 60, 30])
        } else {
            ([180, 100, 40], [255, 220, 140])
        };
        let mut idle = vec![0u8; W * H * 4];
        let mut hover = idle.clone();
        let mut stats = idle.clone();
        let mut hit = vec![0u8; W / 2 * (H / 2)];
        for y in 0..H {
            for x in 0..W {
                let inside = x >= X0 && x < X0 + self.w && y >= Y0 && y < Y0 + self.h;
                let mut p = if inside {
                    self.bg(x, y)
                } else {
                    [5, 5, 5, 255]
                };
                let (mut i, mut hv) = (p, p);
                if inside && self.lit(x, y) {
                    i[..3].copy_from_slice(&idle_c);
                    hv[..3].copy_from_slice(&hov_c);
                }
                p[0] = p[0].saturating_add(3);
                let o = (y * W + x) * 4;
                idle[o..o + 4].copy_from_slice(&i);
                hover[o..o + 4].copy_from_slice(&hv);
                // The statistics picture: the same button, a different page.
                stats[o..o + 4].copy_from_slice(&if inside && !self.lit(x, y) { p } else { i });
            }
        }
        for y in (Y0..Y0 + self.h).step_by(2) {
            for x in (X0..X0 + self.w).step_by(2) {
                let corner = self.round
                    && (x < X0 + 20 || x >= X0 + self.w - 20)
                    && (y < Y0 + 20 || y >= Y0 + self.h - 20);
                if !corner {
                    hit[(y / 2) * (W / 2) + x / 2] = REGION;
                }
            }
        }
        (Art { idle, hover, stats }, hit)
    }
}

pub(super) fn plan_of(spec: &Spec) -> Option<Plan> {
    let (art, hit) = spec.art();
    plan(&art.idle, &art.hover, &hit, REGION)
}

pub(super) fn changed(a: &[u8], b: &[u8], x: usize, y: usize) -> bool {
    px(a, x, y) != px(b, x, y)
}

/// Every pixel outside the button is as it was, in all three pictures.
pub(super) fn outside_untouched(before: &Art, after: &Art, spec: &Spec) {
    for y in 0..H {
        for x in 0..W {
            if x >= X0 && x < X0 + spec.w && y >= Y0 && y < Y0 + spec.h {
                continue;
            }
            assert!(!changed(&before.idle, &after.idle, x, y));
            assert!(!changed(&before.hover, &after.hover, x, y));
            assert!(!changed(&before.stats, &after.stats, x, y));
        }
    }
}

/// A synthetic board with five stacked buttons (regions 1 to 5), each its own
/// `Spec` plate: regions share idle, hover and hit pictures.
pub(super) fn board_of(specs: &[Spec; 5]) -> (Art, Vec<u8>) {
    let mut art = specs[0].art().0;
    let mut hit = vec![0u8; W / 2 * (H / 2)];
    let (mut idle, mut hover) = (art.idle.clone(), art.hover.clone());
    idle.fill(5);
    hover.fill(5);
    for (i, spec) in specs.iter().enumerate() {
        let (one, h) = spec.art();
        // Move the plate (at Y0) down by i * 80 rows.
        let dy = i * 80;
        for y in Y0..Y0 + spec.h {
            for x in X0..X0 + spec.w {
                let (s, d) = ((y * W + x) * 4, ((y + dy - 200) * W + x) * 4);
                idle[d..d + 4].copy_from_slice(&one.idle[s..s + 4]);
                hover[d..d + 4].copy_from_slice(&one.hover[s..s + 4]);
                if h[(y / 2) * (W / 2) + x / 2] == REGION {
                    hit[((y + dy - 200) / 2) * (W / 2) + x / 2] = i as u8 + 1;
                }
            }
        }
    }
    art.idle = idle;
    art.hover = hover;
    (art, hit)
}

/// Each main-board button (regions 1 to 5) differs from `vanilla` inside its
/// box, and no pixel outside the five boxes does.
pub(super) fn assert_all_buttons_lettered(idle: &[u8], vanilla: &[u8], hit: &[u8]) {
    let mut boxed = vec![false; W * H];
    for region in 1..=5u8 {
        let (b, _) = button_box(hit, region).expect("button box");
        let mut changed = false;
        for y in b.y0..=b.y1 {
            for x in b.x0..=b.x1 {
                boxed[y * W + x] = true;
                changed |= px(idle, x, y) != px(vanilla, x, y);
            }
        }
        assert!(changed, "region {region} kept its old wording");
    }
    for i in (0..W * H).filter(|&i| !boxed[i]) {
        let (x, y) = (i % W, i / W);
        assert_eq!(
            px(idle, x, y),
            px(vanilla, x, y),
            "({x}, {y}) outside the buttons changed"
        );
    }
}

/// A main-board hit map (half resolution) with the given regions' boxes,
/// given in full-resolution pixels as `(region, x0, y0, x1, y1)`.
pub(super) fn hit_map(boxes: &[(u8, usize, usize, usize, usize)]) -> Vec<u8> {
    let mut hit = vec![0u8; W / 2 * (H / 2)];
    for &(r, x0, y0, x1, y1) in boxes {
        for y in y0 / 2..=y1 / 2 {
            for x in x0 / 2..=x1 / 2 {
                hit[y * (W / 2) + x] = r;
            }
        }
    }
    hit
}

/// The vanilla left column: five 284 x 70 buttons from y 214.
pub(super) fn vanilla_column(skip: Option<u8>) -> Vec<u8> {
    let boxes: Vec<_> = (1u8..=5)
        .filter(|r| Some(*r) != skip)
        .map(|r| {
            let y = 214 + 70 * (r as usize - 1);
            (r, 22, y, 305, y + 69)
        })
        .collect();
    hit_map(&boxes)
}
