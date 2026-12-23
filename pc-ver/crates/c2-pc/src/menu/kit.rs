//! Menus drawn as the phone game's, for a game built from the player's APK
//! (`c2-pc mobile-base`): its interface art and fonts are kept in
//! `HUNTDAT/MOBILE` (atlases, `SPRITES.CFG`, BMFont `.FNT`s). Each board
//! (background, lit buttons, hit map) is composed from that art where the
//! PC's frames would be read, so the menus' logic is the same; the buttons'
//! words are drawn over them in the game's own lettering.
//!
//! Where the phone puts things lives in its code: these layouts are by eye,
//! on the PC boards' button places (the menus' texts are drawn there).

use super::wording as w;
use super::*;
use c2_formats::mobile_ui::Sprite as KitSprite;
use std::collections::BTreeMap;

mod boards;
mod compose;
mod cutout;
mod font;
mod pages;
mod setup_art;

pub(super) use compose::Label;
use compose::{Canvas, Part};
pub(crate) use font::KitFont;
pub(crate) use pages::Overlay;
#[cfg(test)]
use pages::{main_menu_parts, more_parts};
pub(super) use setup_art::KitArt;

/// An RGBA picture.
#[derive(Clone)]
pub(super) struct Pic {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

fn decode_png(data: &[u8]) -> Option<Pic> {
    let (w, h, px) = c2_mods::mobile::decode_png(data)?;
    Some(Pic { w, h, px })
}

pub(crate) struct Kit {
    dir: PathBuf,
    sprites: BTreeMap<String, KitSprite>,
    atlases: std::cell::RefCell<BTreeMap<String, Option<Pic>>>,
    /// Headings and buttons (Lithos), body text, and the setup pages' red
    /// headlines (FieryTurk).
    pub(crate) title: Option<KitFont>,
    pub(crate) body: Option<KitFont>,
    pub(crate) heading: Option<KitFont>,
}

/// The menus' gold, as the phone game's buttons.
pub(crate) const GOLD: [f32; 4] = [0.96, 0.82, 0.45, 1.0];
pub(crate) const LIGHT: [f32; 4] = [1.0, 0.95, 0.8, 1.0];
/// The phone's button words, its descriptions, and its headlines.
pub(crate) const STONE: [f32; 4] = [0.8, 0.79, 0.76, 1.0];
pub(crate) const PALE: [f32; 4] = [0.86, 0.85, 0.82, 1.0];
pub(crate) const RED: [f32; 4] = [0.8, 0.05, 0.08, 1.0];

impl Kit {
    pub(crate) fn load(huntdat: &Path, hud: &mut Hud, gpu: &Gpu) -> Option<Self> {
        let dir = find_file(huntdat, "MOBILE")?;
        let cfg = std::fs::read(find_file(&dir, "SPRITES.CFG")?).ok()?;
        let mut sprites = BTreeMap::new();
        c2_formats::mobile_ui::parse(&String::from_utf8_lossy(&cfg), &mut sprites);
        let mut font = |name: &str| KitFont::load(&dir, name, hud, gpu);
        let title = font("LITH18.FNT");
        // The smaller has the pips of the descriptions' ratings (`=`, `{`,
        // `^`: full, half, empty), as the phone draws them.
        let body = font("OFS13.FNT").or_else(|| font("OFS15.FNT"));
        let heading = font("CCRA14.FNT");
        (!sprites.is_empty()).then(|| Self {
            dir,
            sprites,
            atlases: Default::default(),
            title,
            body,
            heading,
        })
    }

    /// A sprite's pixels.
    fn sprite(&self, name: &str) -> Option<Pic> {
        let s = self.sprites.get(name)?;
        let mut atlases = self.atlases.borrow_mut();
        let atlas = atlases
            .entry(s.texture.clone())
            .or_insert_with(|| {
                let f = find_file(&self.dir, &format!("{}.PNG", s.texture))?;
                decode_png(&std::fs::read(f).ok()?)
            })
            .as_ref()?;
        let (x0, y0, w, h) = s.rect_in(atlas.w, atlas.h)?;
        let mut px = Vec::with_capacity(w * h * 4);
        for y in y0..y0 + h {
            let i = (y.min(atlas.h.saturating_sub(1)) * atlas.w + x0) * 4;
            px.extend_from_slice(atlas.px.get(i..i + w * 4)?);
        }
        Some(Pic { w, h, px })
    }

    /// A picture of its own in `MOBILE` (`MAPS/AREA1_DAY.PNG`,
    /// `COMPAS.PNG`), as a HUD image.
    pub(crate) fn picture(&self, rel: &str, hud: &mut Hud, gpu: &Gpu) -> Option<usize> {
        let mut p = self.dir.clone();
        for part in rel.split('/') {
            p = find_file(&p, part)?;
        }
        let pic = decode_png(&std::fs::read(p).ok()?)?;
        Some(hud.add_image_filtered(gpu, pic.w as u32, pic.h as u32, &pic.px, true))
    }

    /// A sprite as a HUD image.
    pub(crate) fn image(&self, name: &str, hud: &mut Hud, gpu: &Gpu) -> Option<usize> {
        let p = self.sprite(name)?;
        Some(hud.add_image_filtered(gpu, p.w as u32, p.h as u32, &p.px, true))
    }
}

const FULL: Rect = (0.0, 0.0, CW, CH);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sprite_larger_than_its_atlas_is_not_cut() {
        let cut = |x: f32, y: f32, w: f32, h: f32| {
            let sprite = KitSprite {
                texture: "a".into(),
                x,
                y,
                w,
                h,
            };
            let atlas = Pic {
                w: 4,
                h: 4,
                px: vec![0; 64],
            };
            Kit {
                dir: PathBuf::new(),
                sprites: BTreeMap::from([("s".into(), sprite)]),
                atlases: BTreeMap::from([("a".into(), Some(atlas))]).into(),
                title: None,
                body: None,
                heading: None,
            }
            .sprite("s")
            .map(|p| (p.w, p.h, p.px.len()))
        };
        // Rows past the bottom repeat the last one.
        assert_eq!(cut(0.0, 3.0, 4.0, 3.0), Some((4, 3, 48)));
        for (x, y, w, h) in [
            (0.0, 0.0, 1e30, 1e30),
            (1.0, 0.0, 1e30, 1.0),
            (0.0, 1e30, 1.0, 1.0),
            (0.0, 0.0, 1.0, 5.0),
            (1.0, 0.0, 4.0, 1.0),
        ] {
            assert_eq!(cut(x, y, w, h), None, "{x} {y} {w} {h}");
        }
    }
}

#[cfg(test)]
#[path = "kit_board_tests.rs"]
mod board_tests;
