//! The interface's bitmap fonts: loading one, measuring and drawing text.

use super::*;

/// A font: its glyphs, its atlas (a HUD image) and atlas pixels per unit.
pub(crate) struct KitFont {
    font: c2_formats::bmfont::Font,
    image: usize,
    k: f32,
    aw: f32,
    ah: f32,
}

impl KitFont {
    /// The font `name` in `dir`, its atlas added to `hud`.
    pub(super) fn load(dir: &Path, name: &str, hud: &mut Hud, gpu: &Gpu) -> Option<Self> {
        let text = std::fs::read(find_file(dir, name)?).ok()?;
        let font = c2_formats::bmfont::parse(&String::from_utf8_lossy(&text));
        let pic = decode_png(&std::fs::read(find_file(dir, &font.page)?).ok()?)?;
        let image = hud.add_image_filtered(gpu, pic.w as u32, pic.h as u32, &pic.px, true);
        Some(Self {
            k: pic.w as f32 / font.scale_w.max(1) as f32,
            aw: pic.w as f32,
            ah: pic.h as f32,
            font,
            image,
        })
    }

    /// Width of `text` at `px` tall.
    pub(crate) fn width(&self, px: f32, text: &str) -> f32 {
        self.font.width(text) as f32 * px / self.font.line_height.max(1) as f32
    }

    /// `text` at canvas-space `x`, `y` (its top), `px` tall: screen sprites
    /// for scale `s` and origin `ox`, `oy`.
    pub(crate) fn sprites(
        &self,
        out: &mut Vec<Sprite>,
        (s, ox, oy): (f32, f32, f32),
        (x, y): (f32, f32),
        px: f32,
        color: [f32; 4],
        text: &str,
    ) {
        let f = &self.font;
        let unit = px / f.line_height.max(1) as f32;
        let mut cx = x;
        let mut prev = None;
        for c in text.chars().map(u32::from) {
            if let Some(p) = prev {
                cx += f.kerning.get(&(p, c)).copied().unwrap_or(0) as f32 * unit;
            }
            prev = Some(c);
            let Some(g) = f.glyphs.get(&c) else {
                cx += px / 3.0;
                continue;
            };
            if g.w > 0 && g.h > 0 {
                let (u0, v0) = (g.x as f32 * self.k / self.aw, g.y as f32 * self.k / self.ah);
                let (u1, v1) = (
                    (g.x + g.w) as f32 * self.k / self.aw,
                    (g.y + g.h) as f32 * self.k / self.ah,
                );
                let gx = cx + g.x_offset as f32 * unit;
                let gy = y + g.y_offset as f32 * unit;
                out.push(Sprite {
                    uv: [u0, v0, u1, v1],
                    size: Some([g.w as f32 * unit * s, g.h as f32 * unit * s]),
                    color,
                    ..Sprite::new(self.image, ox + gx * s, oy + gy * s, 1.0)
                });
            }
            cx += g.advance as f32 * unit;
        }
    }
}
