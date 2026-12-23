//! The hunt setup's art: cells, buttons, icons and each page's items.

use super::*;

/// The hunt setup's pieces from the kit.
pub(in crate::menu) struct KitArt {
    pub bg: Option<usize>,
    /// A hexagon's plate, and the ring on a picked one.
    pub cell: Option<usize>,
    pub selector: Option<usize>,
    /// Buttons: with the lamp off and on, and plain.
    pub lamp_off: Option<usize>,
    pub lamp_on: Option<usize>,
    pub button: Option<usize>,
    /// The bottom bar's planks; the honeycomb's empty cells; the toggles'
    /// pictures (dawn, day, night, observer, tranquilizer, radar, cover
    /// scent, camouflage).
    pub plank: Option<usize>,
    pub empty: Option<usize>,
    pub icons: [Option<usize>; 8],
    /// Each page's items: (in colour, as a silhouette).
    pub items: [Vec<(Option<usize>, Option<usize>)>; 3],
}

impl Kit {
    /// A sprite scaled to `w` x `h`, as a HUD image.
    pub(in crate::menu) fn image_sized(
        &self,
        name: &str,
        w: usize,
        h: usize,
        hud: &mut Hud,
        gpu: &Gpu,
    ) -> Option<usize> {
        let p = self.sprite(name)?;
        let mut c = Canvas {
            px: vec![0; w * h * 4],
        };
        // `blit` works on the 800-wide canvas; scale by hand here.
        for y in 0..h {
            for x in 0..w {
                let sx = (x * p.w / w.max(1)).min(p.w - 1);
                let sy = (y * p.h / h.max(1)).min(p.h - 1);
                let s = (sy * p.w + sx) * 4;
                c.px[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&p.px[s..s + 4]);
            }
        }
        Some(hud.add_image_filtered(gpu, w as u32, h as u32, &c.px, true))
    }

    /// Crop the circular indicator away from the phone's full checkbox
    /// background. Mask its corners so the plank remains visible there.
    fn lamp_image(&self, name: &str, hud: &mut Hud, gpu: &Gpu) -> Option<usize> {
        let p = self.sprite(name)?;
        let size = 52usize;
        let mut px = vec![0; size * size * 4];
        for y in 0..size {
            for x in 0..size {
                let dx = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let dy = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let alpha = ((1.0 - dx.hypot(dy)) * size as f32).clamp(0.0, 1.0);
                let sx =
                    ((14.0 + (x as f32 + 0.5) * 50.0 / size as f32) * p.w as f32 / 456.0) as usize;
                let sy =
                    ((8.0 + (y as f32 + 0.5) * 52.0 / size as f32) * p.h as f32 / 78.0) as usize;
                let src = (sy.min(p.h - 1) * p.w + sx.min(p.w - 1)) * 4;
                let dst = (y * size + x) * 4;
                px[dst..dst + 4].copy_from_slice(&p.px[src..src + 4]);
                px[dst + 3] = (f32::from(px[dst + 3]) * alpha) as u8;
            }
        }
        Some(hud.add_image_filtered(gpu, size as u32, size as u32, &px, true))
    }

    /// The hunt setup's art; `pics` the menu pictures of the items on each
    /// page (maps, animals, weapons), numbered as the phone's sprites (the
    /// weapons' 7th is the photo camera, so the revolver is 8th). An item
    /// with no sprite (an add-on's) gets its picture cut to a cell, if
    /// `hud` kept its pixels.
    pub(in crate::menu) fn art(
        &self,
        hud: &mut Hud,
        gpu: &Gpu,
        pics: [&[Option<usize>]; 3],
    ) -> KitArt {
        let mut img = |n: &str| self.image(n, hud, gpu);
        let bg = img("menu_hunt_background");
        let cell = img("menu_hunt_cell_button");
        let selector = img("menu_hunt_cell_selector");

        let button = img("button_small_01");
        let plank = img("button_med_01");
        let empty = img("menu_hunt_cell_empty");
        let icons = [
            "dawn",
            "day",
            "night",
            "observer",
            "tranquilizer",
            "radar",
            "cover_scent",
            "camouflage",
        ]
        .map(|n| img(&format!("icon_{n}")));
        let mut items: [Vec<(Option<usize>, Option<usize>)>; 3] = Default::default();
        for (page, kind) in ["area", "dino", "weapon"].iter().enumerate() {
            for i in 0..pics[page].len() {
                let n = if page == 2 && i >= 6 { i + 2 } else { i + 1 };
                items[page].push((
                    img(&format!("button_{kind}_active_{n}")),
                    img(&format!("button_{kind}_inactive_{n}")),
                ));
            }
        }
        if let Some(cell_pic) = self.sprite("menu_hunt_cell_button") {
            for (page, list) in items.iter_mut().enumerate() {
                for (item, pic) in list.iter_mut().zip(pics[page]) {
                    if item.0.is_some() {
                        continue;
                    }
                    let Some(id) = *pic else { continue };
                    let Some((w, h)) = hud.image(id).map(|im| (im.w as usize, im.h as usize))
                    else {
                        continue;
                    };
                    let cut = hud
                        .pixels(id)
                        .and_then(|px| cutout::hex_cut(&cell_pic, w, h, px));
                    if let Some(c) = cut {
                        let id = hud.add_image_filtered(gpu, c.w as u32, c.h as u32, &c.px, true);
                        *item = (Some(id), None);
                    }
                }
            }
        }
        let lamp_off = self.lamp_image("button_checkbox_wide_off", hud, gpu);
        let lamp_on = self.lamp_image("button_checkbox_wide_on", hud, gpu);
        KitArt {
            bg,
            cell,
            selector,
            lamp_off,
            lamp_on,
            button,
            plank,
            empty,
            icons,
            items,
        }
    }
}
