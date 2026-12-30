//! Shared vanilla art helpers for DHC OS OFF screens (Missions, Multi-Trophy
//! Rooms, and Trophy Archive).
//!
//! All art is loaded and transformed in memory only — files in `HUNTDAT/MENU`
//! are never modified on disk.
//! - `OPT_ON.TGA` (800x600): the three baked header wordings (`GAME`, `CONTROLS`,
//!   `VIDEO`) are box-blurred using [`patch::blur_rect`] while preserving the
//!   circular icons, bronze/stone frames, and baked bottom-left `BACK` button.
//! - `TROPHY_G.TGA` (210x106): reusable scaled frame for the Missions List
//!   backdrop, the Create New Trophy Room modal, and the Archive Move-to-Room
//!   picker modal.

use std::path::Path;

use super::patch::{blur_rect, H as OPT_H, W as OPT_W, WORDING_BLUR};
use super::*;

/// The three `OPT_ON.TGA` header label boxes to blur (pixels, inclusive).
/// Keeps circular icons, stone borders, and the bottom-left `BACK` intact.
pub(super) const OPT_BLUR_UPPER_LEFT: (usize, usize, usize, usize) = (84, 12, 365, 58);
pub(super) const OPT_BLUR_RIGHT: (usize, usize, usize, usize) = (470, 12, 775, 58);
pub(super) const OPT_BLUR_LOWER_LEFT: (usize, usize, usize, usize) = (84, 280, 365, 328);

/// Shared `OPT_ON.TGA` interior content rects on the 800x600 canvas.
pub(in crate::menu) const OPT_UPPER_LEFT: Rect = (44.0, 74.0, 332.0, 192.0);
#[cfg(test)]
pub(in crate::menu) const OPT_LOWER_LEFT: Rect = (44.0, 344.0, 332.0, 200.0);
pub(in crate::menu) const OPT_RIGHT_TALL: Rect = (424.0, 74.0, 336.0, 470.0);

/// Baked bottom-left `BACK` button (matches `OPT_MAP.RAW` region 4).
pub(in crate::menu) const OPT_BACK_BTN: Rect = (0.0, 550.0, 130.0, 44.0);
/// Bottom-right `ARCHIVE` button, clear of `OPT_RIGHT_TALL` (ends at y=544).
pub(in crate::menu) const OPT_ARCHIVE_BTN: Rect = (630.0, 552.0, 156.0, 40.0);

/// Stamped heading boxes centered over the blurred header bars.
pub(in crate::menu) const OPT_HDR_UPPER_LEFT: Rect = (88.0, 22.0, 272.0, 30.0);
pub(in crate::menu) const OPT_HDR_LOWER_LEFT: Rect = (88.0, 290.0, 272.0, 30.0);
pub(in crate::menu) const OPT_HDR_RIGHT: Rect = (474.0, 22.0, 296.0, 30.0);

/// Warm vanilla bronze/wood colors matching `OPT_ON.TGA`.
const VANILLA_BTN_BG: [f32; 4] = [0.22, 0.17, 0.11, 0.94];
const VANILLA_BTN_HOVER: [f32; 4] = [0.33, 0.25, 0.15, 0.96];
const VANILLA_BTN_ACTIVE: [f32; 4] = [0.40, 0.30, 0.17, 0.98];
const VANILLA_BTN_DANGER: [f32; 4] = [0.32, 0.12, 0.10, 0.94];
const VANILLA_BTN_DANGER_HOVER: [f32; 4] = [0.46, 0.16, 0.13, 0.96];
const VANILLA_BTN_DISABLED: [f32; 4] = [0.14, 0.12, 0.09, 0.80];
const VANILLA_BEVEL_HI: [f32; 4] = [0.62, 0.49, 0.32, 0.90];
const VANILLA_BEVEL_LO: [f32; 4] = [0.06, 0.04, 0.02, 0.96];
const VANILLA_FRAME_BG: [f32; 4] = [0.14, 0.11, 0.08, 0.96];
const VANILLA_FRAME_TINT: [f32; 4] = [0.05, 0.04, 0.03, 0.68];
const VANILLA_WELL_BG: [f32; 4] = [0.06, 0.05, 0.04, 0.82];
const VANILLA_HDR_TEXT: [f32; 4] = [0.94, 0.80, 0.56, 1.0];
const VANILLA_MARGIN_IDLE: [f32; 4] = [0.90, 0.68, 0.34, 1.0];
const VANILLA_MARGIN_HOVER: [f32; 4] = [1.0, 0.88, 0.56, 1.0];

/// Loaded vanilla assets used by DHC OS OFF Missions and Trophy Hub screens.
#[derive(Debug, Default, Clone, Copy)]
pub(in crate::menu) struct VanillaAssets {
    /// 800x600 `OPT_ON.TGA` with `GAME`, `CONTROLS`, and `VIDEO` blurred out.
    pub opt_blurred: Option<usize>,
    /// `TROPHY_G.TGA` plaque texture for scaled frames and modals.
    pub trophy_frame: Option<usize>,
}

/// Blurs the three baked header labels in an 800x600 RGBA8 `OPT_ON.TGA` image.
pub(super) fn blur_opt_headers(rgba: &mut [u8]) {
    for (x0, y0, x1, y1) in [OPT_BLUR_UPPER_LEFT, OPT_BLUR_RIGHT, OPT_BLUR_LOWER_LEFT] {
        blur_rect(rgba, x0, y0, x1, y1, WORDING_BLUR);
    }
}

/// Fits an image of size `(iw, ih)` centered inside `bounds`, preserving its
/// aspect ratio. Returns `bounds` when dimensions are degenerate.
pub(in crate::menu) fn fit_rect(iw: f32, ih: f32, bounds: Rect) -> Rect {
    let (bx, by, bw, bh) = bounds;
    if iw <= 0.0 || ih <= 0.0 || bw <= 0.0 || bh <= 0.0 {
        return bounds;
    }
    let scale = (bw / iw).min(bh / ih);
    let w = iw * scale;
    let h = ih * scale;
    (bx + (bw - w) * 0.5, by + (bh - h) * 0.5, w, h)
}

impl VanillaAssets {
    /// Loads `OPT_ON.TGA` and `TROPHY_G.TGA` from `art` (falling back to `dir`).
    /// Never panics or writes to disk; missing or unexpected-size assets yield `None`.
    pub(in crate::menu) fn load(hud: &mut Hud, gpu: &Gpu, art: &Path, dir: &Path) -> Self {
        let opt_blurred = read_tga(art, "OPT_ON.TGA")
            .or_else(|| read_tga(dir, "OPT_ON.TGA"))
            .filter(|t| t.width == OPT_W && t.height == OPT_H)
            .map(|t| {
                let mut rgba = c2_core::color::image_to_rgba8(&t.pixels, false);
                blur_opt_headers(&mut rgba);
                hud.add_image_filtered(gpu, OPT_W as u32, OPT_H as u32, &rgba, true)
            });
        let trophy_frame = read_tga(art, "TROPHY_G.TGA")
            .or_else(|| read_tga(dir, "TROPHY_G.TGA"))
            .filter(|t| t.width > 0 && t.height > 0)
            .map(|t| {
                let rgba = c2_core::color::image_to_rgba8(&t.pixels, false);
                hud.add_image_filtered(gpu, t.width as u32, t.height as u32, &rgba, true)
            });
        Self {
            opt_blurred,
            trophy_frame,
        }
    }
}

impl Menu {
    /// Draws the blurred `OPT_ON.TGA` backdrop with per-screen headings stamped
    /// over the three blurred bars and subtle hover feedback on the baked `BACK`.
    /// Returns `false` when `OPT_ON.TGA` is unavailable so callers can fall back.
    pub(in crate::menu) fn draw_vanilla_opt_backdrop(
        &self,
        out: &mut Vec<Sprite>,
        h_upper_left: &str,
        h_lower_left: &str,
        h_right: &str,
    ) -> bool {
        let Some(id) = self.vanilla.opt_blurred else {
            return false;
        };
        self.image(out, Some(id), (0.0, 0.0, CW, CH));
        for (hdr, text) in [
            (OPT_HDR_UPPER_LEFT, h_upper_left),
            (OPT_HDR_LOWER_LEFT, h_lower_left),
            (OPT_HDR_RIGHT, h_right),
        ] {
            if text.is_empty() {
                continue;
            }
            let px = 17.0;
            let ty = hdr.1 + (hdr.3 - self.text_size(px)) * 0.5;
            self.text(out, hdr.0 + 4.0, ty, px, VANILLA_HDR_TEXT, text);
        }
        // Subtle warm highlight over the baked bottom-left BACK button on hover.
        if inside(self.cursor, OPT_BACK_BTN) {
            self.fill(out, OPT_BACK_BTN, [0.95, 0.78, 0.42, 0.14]);
        }
        true
    }

    /// Draws a scaled `TROPHY_G.TGA` plaque frame over `r` with a dark inner
    /// veil for text readability. Falls back to a classic bronze-bordered panel
    /// if `TROPHY_G.TGA` is missing. Returns `true` when the texture was used.
    pub(in crate::menu) fn draw_vanilla_trophy_frame(
        &self,
        out: &mut Vec<Sprite>,
        r: Rect,
    ) -> bool {
        let used = if let Some(id) = self.vanilla.trophy_frame {
            self.image(out, Some(id), r);
            // Darken the interior slightly while leaving the beveled border visible.
            let pad = 10.0_f32.min(r.2 * 0.1).min(r.3 * 0.1);
            let inner = (
                r.0 + pad,
                r.1 + pad,
                (r.2 - 2.0 * pad).max(0.0),
                (r.3 - 2.0 * pad).max(0.0),
            );
            self.fill(out, inner, VANILLA_FRAME_TINT);
            true
        } else {
            self.fill(out, r, VANILLA_FRAME_BG);
            false
        };
        // Crisp beveled outer rim for legibility on both textured and fallback frames.
        self.fill(out, (r.0, r.1, r.2, 2.0), VANILLA_BEVEL_HI);
        self.fill(out, (r.0, r.1, 2.0, r.3), VANILLA_BEVEL_HI);
        self.fill(out, (r.0, r.1 + r.3 - 2.0, r.2, 2.0), VANILLA_BEVEL_LO);
        self.fill(out, (r.0 + r.2 - 2.0, r.1, 2.0, r.3), VANILLA_BEVEL_LO);
        used
    }

    /// Draws a 2D picture scaled inside `bounds` preserving aspect ratio.
    /// When `pic` is `None` or missing from `Hud`, draws a dark bordered
    /// placeholder box without panicking.
    pub(in crate::menu) fn draw_pic_fitted(
        &self,
        out: &mut Vec<Sprite>,
        pic: Option<usize>,
        bounds: Rect,
    ) {
        self.fill(out, bounds, VANILLA_WELL_BG);
        if let Some((id, iw, ih)) =
            pic.and_then(|i| self.hud.image(i).map(|im| (i, im.w as f32, im.h as f32)))
        {
            let fitted = fit_rect(iw, ih, bounds);
            self.image(out, Some(id), fitted);
        } else {
            // Clean placeholder border.
            self.fill(out, (bounds.0, bounds.1, bounds.2, 1.0), VANILLA_BEVEL_HI);
            self.fill(out, (bounds.0, bounds.1, 1.0, bounds.3), VANILLA_BEVEL_HI);
            self.fill(
                out,
                (bounds.0, bounds.1 + bounds.3 - 1.0, bounds.2, 1.0),
                VANILLA_BEVEL_LO,
            );
            self.fill(
                out,
                (bounds.0 + bounds.2 - 1.0, bounds.1, 1.0, bounds.3),
                VANILLA_BEVEL_LO,
            );
        }
    }

    /// Draws a warm bronze/dark-wood beveled button matching `OPT_ON.TGA`.
    pub(in crate::menu) fn draw_vanilla_button(
        &self,
        out: &mut Vec<Sprite>,
        r: Rect,
        label: &str,
        active: bool,
        danger: bool,
        disabled: bool,
    ) {
        let hovered = !disabled && inside(self.cursor, r);
        let bg = if disabled {
            VANILLA_BTN_DISABLED
        } else if danger {
            if hovered {
                VANILLA_BTN_DANGER_HOVER
            } else {
                VANILLA_BTN_DANGER
            }
        } else if hovered {
            VANILLA_BTN_HOVER
        } else if active {
            VANILLA_BTN_ACTIVE
        } else {
            VANILLA_BTN_BG
        };
        self.fill(out, r, bg);
        let (tl, br) = if disabled {
            ([0.30, 0.25, 0.18, 0.5], VANILLA_BEVEL_LO)
        } else {
            (VANILLA_BEVEL_HI, VANILLA_BEVEL_LO)
        };
        self.fill(out, (r.0, r.1, r.2, 1.0), tl);
        self.fill(out, (r.0, r.1, 1.0, r.3), tl);
        self.fill(out, (r.0, r.1 + r.3 - 1.0, r.2, 1.0), br);
        self.fill(out, (r.0 + r.2 - 1.0, r.1, 1.0, r.3), br);

        let px = if r.3 >= 34.0 { 13.0 } else { 12.0 };
        let fg = if disabled {
            [0.52, 0.46, 0.36, 0.85]
        } else if danger {
            [0.98, 0.72, 0.62, 1.0]
        } else if hovered || active {
            [1.0, 0.92, 0.72, 1.0]
        } else {
            SAND
        };
        let tw = self.text_width(px, label);
        let tx = r.0 + (r.2 - tw).max(4.0) * 0.5;
        let ty = r.1 + (r.3 - self.text_size(px)) * 0.5;
        self.text(out, tx, ty, px, fg, label);
    }

    /// Draws a margin button styled to match the baked bottom-left `BACK`
    /// lettering (warm gold/amber text with drop shadow, no heavy box).
    pub(in crate::menu) fn draw_vanilla_margin_button(
        &self,
        out: &mut Vec<Sprite>,
        r: Rect,
        label: &str,
    ) {
        let hovered = inside(self.cursor, r);
        let color = if hovered {
            VANILLA_MARGIN_HOVER
        } else {
            VANILLA_MARGIN_IDLE
        };
        let px = 18.0;
        let tw = self.text_width(px, label);
        let tx = r.0 + (r.2 - tw).max(0.0) * 0.5;
        let ty = r.1 + (r.3 - self.text_size(px)) * 0.5;
        self.text(out, tx, ty, px, color, label);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_opt_headers_modifies_target_boxes_and_keeps_icons_and_back_intact() {
        let mut rgba = vec![0u8; OPT_W * OPT_H * 4];
        // Vertical stripes so any blur measurably changes pixel values.
        for y in 0..OPT_H {
            for x in 0..OPT_W {
                let i = (y * OPT_W + x) * 4;
                let v = if (x / 2) % 2 == 0 { 220u8 } else { 30u8 };
                rgba[i] = v;
                rgba[i + 1] = v;
                rgba[i + 2] = v;
                rgba[i + 3] = 255;
            }
        }
        let before = rgba.clone();
        blur_opt_headers(&mut rgba);

        let px = |buf: &[u8], x: usize, y: usize| -> u8 { buf[(y * OPT_W + x) * 4] };
        // Inside each blurred header label box: changed.
        assert_ne!(px(&rgba, 150, 30), px(&before, 150, 30));
        assert_ne!(px(&rgba, 550, 30), px(&before, 550, 30));
        assert_ne!(px(&rgba, 150, 300), px(&before, 150, 300));
        // Circular icon region at top-left, interior panel, and baked BACK: untouched.
        assert_eq!(px(&rgba, 40, 35), px(&before, 40, 35));
        assert_eq!(px(&rgba, 430, 35), px(&before, 430, 35));
        assert_eq!(px(&rgba, 40, 305), px(&before, 40, 305));
        assert_eq!(px(&rgba, 200, 180), px(&before, 200, 180));
        assert_eq!(px(&rgba, 60, 570), px(&before, 60, 570));
    }

    #[test]
    fn fit_rect_preserves_aspect_ratio_and_centers() {
        // Wide image inside square bounds.
        let r = fit_rect(200.0, 100.0, (10.0, 20.0, 100.0, 100.0));
        assert_eq!(r, (10.0, 45.0, 100.0, 50.0));
        // Tall image inside wide bounds.
        let r = fit_rect(50.0, 100.0, (0.0, 0.0, 200.0, 100.0));
        assert_eq!(r, (75.0, 0.0, 50.0, 100.0));
        // Degenerate image falls back to bounds.
        assert_eq!(
            fit_rect(0.0, 100.0, (5.0, 5.0, 40.0, 30.0)),
            (5.0, 5.0, 40.0, 30.0)
        );
    }

    #[test]
    fn shared_opt_layout_rects_stay_on_canvas_and_do_not_overlap() {
        let apart = |a: Rect, b: Rect| {
            a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1
        };
        let panels = [
            OPT_UPPER_LEFT,
            OPT_LOWER_LEFT,
            OPT_RIGHT_TALL,
            OPT_BACK_BTN,
            OPT_ARCHIVE_BTN,
        ];
        for (i, &a) in panels.iter().enumerate() {
            assert!(a.0 >= 0.0 && a.1 >= 0.0);
            assert!(a.0 + a.2 <= CW && a.1 + a.3 <= CH);
            for &b in &panels[i + 1..] {
                assert!(apart(a, b), "overlap: {a:?} vs {b:?}");
            }
        }
    }
}
