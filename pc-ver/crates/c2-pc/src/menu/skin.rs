//! Drawing the DHC OS menus with a theme's sprites
//! (`c2_formats::ui_theme`, `docs/UI-THEMES.md`).
//!
//! Each `ui_*` helper stands where a built-in shape was drawn: with a sprite
//! for its slot it draws that into the same rectangle, else it draws the
//! built-in shape, so without a theme the menus are as they always were.
//! Layout and hit areas never ask about the theme.

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use c2_formats::touch_theme::{self as ct, Choice};
use c2_formats::ui_theme::load::Tint;
use c2_formats::ui_theme::slice::patches;
use c2_formats::ui_theme::{self as ut, Set, Slot, Sprite as Art, Theme};

use super::terminal::palette;
use super::*;
use crate::touch_theme::ThemeKey;

/// A theme ready to draw.
pub(super) struct Skin {
    /// The atlas as a HUD image; none when the theme has no atlas.
    image: Option<(usize, u32)>,
    theme: Theme,
}

/// The menus' chosen theme and the sheets loaded so far (a HUD image cannot
/// be given back, so each sheet is loaded once a run).
#[derive(Default)]
pub(super) struct Skins {
    /// The theme, and whether the Advanced DHC OS UI is shown.
    chosen: (ThemeKey, bool),
    /// The sheets to draw from, the first with a slot winning: the regular
    /// one, with the advanced one ahead of it in the Advanced UI.
    current: [Option<Rc<Skin>>; 2],
    loaded: HashMap<(String, Set), Rc<Skin>>,
    /// Set while a screen in the terminal's look is composed.
    live: bool,
}

/// The themes' folder, shared by every instance: `themes` beside
/// `touch-themes`.
pub(super) fn root() -> PathBuf {
    crate::touch_theme::themes_root().with_file_name(ut::FOLDER)
}

/// The theme after `current`: the built-in look, then each installed theme.
pub(super) fn next(current: ThemeKey) -> ThemeKey {
    let ids = ut::installed_ids(&root());
    let now = if ids.iter().any(|i| i == current.as_str()) {
        Choice::Theme(current.as_str().to_string())
    } else {
        Choice::Default
    };
    match ct::next(&now, &ids) {
        Choice::Default => ThemeKey::default(),
        Choice::Theme(id) => ThemeKey::of(&id),
    }
}

/// The interactive state of a control, for its slot.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    Idle,
    Hover,
    Disabled,
}

/// A button's kind.
#[derive(Clone, Copy)]
pub(super) enum Button {
    Primary,
    Secondary,
    Neutral,
}

impl Button {
    pub(super) fn slot(self, look: Look) -> Slot {
        match (self, look) {
            (Button::Primary, Look::Idle) => Slot::Primary,
            (Button::Primary, Look::Hover) => Slot::PrimaryHover,
            (Button::Primary, Look::Disabled) => Slot::PrimaryDisabled,
            (Button::Secondary, Look::Idle) => Slot::Secondary,
            (Button::Secondary, Look::Hover) => Slot::SecondaryHover,
            (Button::Neutral, Look::Idle) => Slot::Neutral,
            (Button::Neutral, Look::Hover) => Slot::NeutralHover,
            (Button::Secondary | Button::Neutral, Look::Disabled) => Slot::NeutralDisabled,
        }
    }
}

pub(super) fn hot(hover: bool) -> Look {
    if hover {
        Look::Hover
    } else {
        Look::Idle
    }
}

pub(super) fn tab_slot(active: bool, hover: bool) -> Slot {
    match (active, hover) {
        (true, _) => Slot::TabActive,
        (false, true) => Slot::TabHover,
        (false, false) => Slot::Tab,
    }
}

impl Menu {
    /// Loads the theme the settings name, when it or the menus' UI has
    /// changed. Without a theme this is a comparison.
    pub(super) fn sync_skin(&mut self, gpu: &Gpu) {
        let advanced =
            self.pc.ui_theme != ThemeKey::default() && super::terminal::advanced_ui_look(&self.pc);
        let want = (self.pc.ui_theme, advanced);
        if want == self.skins.chosen {
            return;
        }
        self.skins.chosen = want;
        let id = want.0.as_str();
        let regular = self.load_skin(gpu, id, Set::Regular);
        self.skins.current = if advanced {
            [self.load_skin(gpu, id, Set::Advanced), regular]
        } else {
            [regular, None]
        };
    }

    fn load_skin(&mut self, gpu: &Gpu, id: &str, set: Set) -> Option<Rc<Skin>> {
        if !ct::valid_id(id) || id == "default" {
            return None;
        }
        let key = (id.to_string(), set);
        if let Some(s) = self.skins.loaded.get(&key) {
            return Some(s.clone());
        }
        let dir = root().join(id);
        if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            tracing::warn!("menu theme {id}: not installed");
            return None;
        }
        let mut theme = ut::load(&dir, set);
        for w in &theme.warnings {
            tracing::warn!("menu theme {id}: {w}");
        }
        let image = theme.atlas.take().map(|p| {
            let at = self
                .hud
                .add_image_filtered(gpu, p.w as u32, p.h as u32, &p.px, true);
            (at, p.w as u32)
        });
        let skin = Rc::new(Skin { image, theme });
        self.skins.loaded.insert(key, skin.clone());
        Some(skin)
    }

    /// Around composing a screen: the theme's colours hold only inside.
    pub(super) fn skin_begin(&mut self) {
        self.skins.live = self.terminal_shown();
        // Both sheets come from one manifest, so either has the colours.
        let skin = self.skins().next();
        palette::set_skin(skin.map(|s| (s.theme.palette, s.theme.colors)));
    }

    pub(super) fn skin_end(&mut self) {
        self.skins.live = false;
        palette::set_skin(None);
    }

    /// The sheets in use, none without a theme.
    fn skins(&self) -> impl Iterator<Item = &Skin> {
        let live = self.skins.live;
        self.skins
            .current
            .iter()
            .flatten()
            .filter(move |_| live)
            .map(Rc::as_ref)
    }

    /// The first sheet's art for `slot`: its image and side, the sprite and
    /// the theme it is from.
    fn art(&self, slot: Slot) -> Option<((usize, u32), &Art, &Theme)> {
        self.skins()
            .find_map(|s| Some((s.image?, s.theme.sprite(slot)?, &s.theme)))
    }

    /// Whether the theme draws `slot`.
    pub(super) fn ui_has(&self, slot: Slot) -> bool {
        self.art(slot).is_some()
    }

    /// The window in canvas units (wider or taller than the canvas).
    pub(super) fn window_rect(&self) -> Rect {
        if self.screen_size.0 == 0 || self.screen_size.1 == 0 {
            return (0.0, 0.0, CW, CH);
        }
        let (s, ox, oy) = self.canvas();
        let (w, h) = (self.screen_size.0 as f32, self.screen_size.1 as f32);
        (-ox / s, -oy / s, w / s, h / s)
    }

    /// Draws `slot`'s sprite 9-sliced over `r`, faded to `alpha`. False when
    /// the theme has none: the caller draws the built-in shape.
    pub(super) fn ui_sprite(&self, out: &mut Vec<Sprite>, slot: Slot, r: Rect, alpha: f32) -> bool {
        let Some(((image, side), sprite, theme)) = self.art(slot) else {
            return false;
        };
        let color = match sprite.tint {
            Tint::Rgba(c) => c.map(|v| f32::from(v) / 255.0),
            Tint::Slot(i) => palette::by_index(i),
        };
        let color = [color[0], color[1], color[2], color[3] * alpha];
        let (s, ox, oy) = self.canvas();
        let dst = [ox + r.0 * s, oy + r.1 * s, r.2 * s, r.3 * s];
        let unit = s / theme.pixels_per_unit;
        out.extend(
            patches(sprite.rect, sprite.slice, side, dst, unit).map(|p| Sprite {
                image,
                x: p.dst[0],
                y: p.dst[1],
                scale: 1.0,
                uv: p.uv,
                size: Some([p.dst[2], p.dst[3]]),
                color,
            }),
        );
        true
    }

    /// The sprite's size in canvas units.
    fn ui_size(&self, slot: Slot) -> Option<(f32, f32)> {
        let (_, sprite, theme) = self.art(slot)?;
        let [_, _, w, h] = sprite.rect;
        let ppu = theme.pixels_per_unit;
        Some((w as f32 / ppu, h as f32 / ppu))
    }

    /// As [`Menu::ui_sprite`] with the sprite's shape kept: centred in `r`
    /// (arrows and the model's pedestal, which must not be stretched).
    pub(super) fn ui_fitted(&self, out: &mut Vec<Sprite>, slot: Slot, r: Rect, alpha: f32) -> bool {
        let Some((w, h)) = self.ui_size(slot) else {
            return false;
        };
        let k = (r.2 / w).min(r.3 / h);
        let (w, h) = (w * k, h * k);
        let at = (r.0 + (r.2 - w) / 2.0, r.1 + (r.3 - h) / 2.0, w, h);
        self.ui_sprite(out, slot, at, alpha)
    }

    /// A framed box ([`Menu::term_box`]).
    pub(super) fn ui_box(
        &self,
        out: &mut Vec<Sprite>,
        slot: Slot,
        r: Rect,
        fill: [f32; 4],
        line: [f32; 4],
    ) {
        if !self.ui_sprite(out, slot, r, 1.0) {
            self.term_box(out, r, fill, line);
        }
    }

    /// A filled rectangle.
    pub(super) fn ui_fill(&self, out: &mut Vec<Sprite>, slot: Slot, r: Rect, c: [f32; 4]) {
        if !self.ui_sprite(out, slot, r, 1.0) {
            self.fill(out, r, c);
        }
    }

    /// A horizontal rule: the divider sprite at its own height, centred on
    /// the line.
    pub(super) fn ui_rule(&self, out: &mut Vec<Sprite>, r: Rect, c: [f32; 4]) {
        if let Some((_, h)) = self.ui_size(Slot::Divider) {
            let at = (r.0, r.1 + (r.3 - h) / 2.0, r.2, h);
            self.ui_sprite(out, Slot::Divider, at, 1.0);
        } else {
            self.fill(out, r, c);
        }
    }

    /// The flat background under a panel; a skinned background shows through
    /// instead.
    pub(super) fn ui_under(&self, out: &mut Vec<Sprite>, r: Rect) {
        if !self.ui_has(Slot::Background) {
            self.fill(out, r, palette::BG());
        }
    }

    /// The dim layer behind a dialog, `alpha` strong unless the theme says.
    pub(super) fn ui_scrim(&self, out: &mut Vec<Sprite>, r: Rect, alpha: f32) {
        let own = self.skins().find_map(|s| s.theme.palette.scrim_alpha);
        if !self.ui_sprite(out, Slot::Scrim, r, own.unwrap_or(1.0)) {
            self.fill(out, r, [0.0, 0.0, 0.0, own.unwrap_or(alpha)]);
        }
    }

    /// The screen's backdrop: the background (cropped to the window when it
    /// has no insets, so it is not stretched), then the vignette.
    pub(super) fn ui_backdrop(&self, out: &mut Vec<Sprite>) {
        let win = self.window_rect();
        let sliced = self
            .art(Slot::Background)
            .is_some_and(|(_, s, _)| s.slice != [0; 4]);
        let at = match self.ui_size(Slot::Background) {
            Some((w, h)) if !sliced => {
                let k = (win.2 / w).max(win.3 / h);
                let (w, h) = (w * k, h * k);
                (win.0 + (win.2 - w) / 2.0, win.1 + (win.3 - h) / 2.0, w, h)
            }
            _ => win,
        };
        if !self.ui_sprite(out, Slot::Background, at, 1.0) {
            self.fill(out, self.cover(), palette::BG());
        }
        self.ui_sprite(out, Slot::Vignette, win, 1.0);
    }

    /// The arrow sprite in place of the chevron `label` in `r`.
    pub(super) fn ui_arrow(&self, out: &mut Vec<Sprite>, label: &str, r: Rect) -> bool {
        let over = inside(self.cursor, r);
        let slot = match (label, over) {
            ("<", false) => Slot::ArrowLeft,
            ("<", true) => Slot::ArrowLeftHover,
            (">", false) => Slot::ArrowRight,
            (">", true) => Slot::ArrowRightHover,
            ("^", _) => Slot::ArrowUp,
            _ => Slot::ArrowDown,
        };
        self.ui_fitted(out, slot, r, 1.0)
    }

    /// A scrollbar's track and thumb.
    pub(super) fn ui_scrollbar(
        &self,
        out: &mut Vec<Sprite>,
        (track, track_c): (Rect, [f32; 4]),
        (thumb, thumb_c): (Rect, [f32; 4]),
    ) {
        self.ui_fill(out, Slot::ScrollTrack, track, track_c);
        self.ui_fill(out, Slot::ScrollThumb, thumb, thumb_c);
    }
}
