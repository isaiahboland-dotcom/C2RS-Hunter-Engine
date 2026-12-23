//! Composing a board: the canvas, the parts a board is made of, and the
//! board built from them.

use super::*;

/// An 800 x 600 picture being composed.
pub(super) struct Canvas {
    pub(super) px: Vec<u8>,
}

impl Canvas {
    fn new() -> Self {
        Self {
            px: vec![0; CW as usize * CH as usize * 4],
        }
    }

    /// `p` scaled into `r` (bilinear), over what's there.
    fn blit(&mut self, p: &Pic, r: Rect, gain: f32) {
        let (cw, ch) = (CW as i32, CH as i32);
        let (x0, y0) = (r.0.round() as i32, r.1.round() as i32);
        let (w, h) = (r.2.round().max(1.0) as i32, r.3.round().max(1.0) as i32);
        for y in y0.max(0)..(y0 + h).min(ch) {
            for x in x0.max(0)..(x0 + w).min(cw) {
                let fx = ((x - x0) as f32 + 0.5) * p.w as f32 / w as f32 - 0.5;
                let fy = ((y - y0) as f32 + 0.5) * p.h as f32 / h as f32 - 0.5;
                let (ix, iy) = (fx.floor().max(0.0) as usize, fy.floor().max(0.0) as usize);
                let (tx, ty) = (
                    (fx - ix as f32).clamp(0.0, 1.0),
                    (fy - iy as f32).clamp(0.0, 1.0),
                );
                let at = |x: usize, y: usize| {
                    let i = (y.min(p.h - 1) * p.w + x.min(p.w - 1)) * 4;
                    [p.px[i], p.px[i + 1], p.px[i + 2], p.px[i + 3]].map(f32::from)
                };
                let (a, b, c, d) = (
                    at(ix, iy),
                    at(ix + 1, iy),
                    at(ix, iy + 1),
                    at(ix + 1, iy + 1),
                );
                let mut s = [0.0f32; 4];
                for k in 0..4 {
                    let top = a[k] * (1.0 - tx) + b[k] * tx;
                    let bot = c[k] * (1.0 - tx) + d[k] * tx;
                    s[k] = top * (1.0 - ty) + bot * ty;
                }
                let al = s[3] / 255.0;
                let i = ((y * cw + x) * 4) as usize;
                for (d, &sk) in self.px[i..i + 3].iter_mut().zip(&s[..3]) {
                    let v = (sk * gain).min(255.0);
                    *d = (v * al + f32::from(*d) * (1.0 - al)) as u8;
                }
                self.px[i + 3] = (al * 255.0 + f32::from(self.px[i + 3]) * (1.0 - al)) as u8;
            }
        }
    }

    /// A translucent fill.
    fn shade(&mut self, r: Rect, rgba: [u8; 4]) {
        let p = Pic {
            w: 1,
            h: 1,
            px: rgba.to_vec(),
        };
        self.blit(&p, r, 1.0);
    }

    /// The part of the canvas in `r`, as an image.
    fn cut(&self, r: Rect) -> Pic {
        let (x0, y0, w, h) = (r.0 as usize, r.1 as usize, r.2 as usize, r.3 as usize);
        let mut px = Vec::with_capacity(w * h * 4);
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let i = (y.min(CH as usize - 1) * CW as usize + x.min(CW as usize - 1)) * 4;
                px.extend_from_slice(&self.px[i..i + 4]);
            }
        }
        Pic { w, h, px }
    }
}

/// What a board is made of.
pub(super) enum Part<'a> {
    /// The picture behind it all, filling the window (drawn apart: the
    /// board is the 800 x 600 middle of a wider screen).
    Back(&'a str),
    /// A PC board's whole picture, drawn 1:1 over the canvas.
    Picture(&'a Pic),
    /// A sprite filling a rectangle.
    Art(&'a str, Rect),
    /// A darkened panel.
    Panel(Rect),
    /// A button: its region, rectangle, sprite and word.
    Button(u8, Rect, &'a str, &'a str),
    /// A click area over the picture that draws nothing (a button the
    /// picture already shows, such as the PC's top-bar STATISTICS).
    Hit(u8, Rect),
    /// Words (heading size when `true`), placed at `x`, `y`.
    Words(f32, f32, &'a str, bool),
}

impl Kit {
    /// A board from `parts`, in order.
    pub(super) fn board(&self, hud: &mut Hud, gpu: &Gpu, parts: &[Part]) -> Board {
        let mut c = Canvas::new();
        let mut hit = vec![0u8; 400 * 300];
        let mut buttons = Vec::new();
        let mut labels = Vec::new();
        let (mut back, mut dim) = (None, false);
        let mark = |hit: &mut Vec<u8>, id: u8, r: Rect| {
            for y in (r.1 / 2.0) as usize..((r.1 + r.3) / 2.0).min(300.0) as usize {
                for x in (r.0 / 2.0) as usize..((r.0 + r.2) / 2.0).min(400.0) as usize {
                    hit[y * 400 + x] = id;
                }
            }
        };
        for p in parts {
            match *p {
                Part::Back(name) => back = self.image(name, hud, gpu),
                Part::Picture(pic) => c.blit(pic, FULL, 1.0),
                Part::Art(name, r) => {
                    if let Some(s) = self.sprite(name) {
                        c.blit(&s, r, 1.0);
                    }
                }
                Part::Panel(r) => {
                    // A question over it all: the words and buttons under
                    // it go, with their hit areas.
                    if r == FULL {
                        dim = true;
                        labels.clear();
                        buttons.clear();
                        hit.fill(0);
                    }
                    c.shade(r, [0, 0, 0, 150]);
                }
                Part::Button(id, r, sprite, word) => {
                    if let Some(s) = self.sprite(sprite) {
                        c.blit(&s, r, 1.0);
                    }
                    mark(&mut hit, id, r);
                    buttons.push((id, r, sprite));
                    labels.push(Label {
                        rect: r,
                        text: word.to_string(),
                        title: true,
                        centred: true,
                    });
                }
                Part::Hit(id, r) => mark(&mut hit, id, r),
                Part::Words(x, y, text, title) => labels.push(Label {
                    rect: (x, y, 0.0, 0.0),
                    text: text.to_string(),
                    title,
                    centred: false,
                }),
            }
        }
        let base = hud.add_image_filtered(gpu, CW as u32, CH as u32, &c.px, true);
        // Lit: the button brighter, cut from a canvas with it redrawn.
        let mut lit = vec![None; 256];
        for (id, r, sprite) in buttons {
            let mut on = Canvas { px: c.px.clone() };
            if let Some(s) = self.sprite(sprite) {
                on.blit(&s, r, 1.45);
            }
            let r = (
                r.0.max(0.0).floor(),
                r.1.max(0.0).floor(),
                r.2.ceil(),
                r.3.ceil(),
            );
            let cut = on.cut(r);
            let img = hud.add_image_filtered(gpu, cut.w as u32, cut.h as u32, &cut.px, true);
            lit[usize::from(id)] = Some((img, r));
        }
        Board {
            base: Some(base),
            lit,
            hit,
            labels,
            back,
            dim,
        }
    }
}

/// Words a composed board shows.
#[derive(Debug, Clone)]
pub(in crate::menu) struct Label {
    pub rect: Rect,
    pub text: String,
    pub title: bool,
    pub centred: bool,
}
