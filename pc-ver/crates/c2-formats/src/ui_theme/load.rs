//! Reading a theme folder. Theme files are untrusted: sizes are limited,
//! only the fixed file names are read, links are refused, and whatever
//! does not pass the checks is dropped with a warning. Loading never fails:
//! the worst theme is an empty one, which draws as the built-in look.

use std::io::Read;
use std::path::Path;

use toml::{Table, Value};

use super::slots::Slot;
use super::{ATLAS, ATLAS_ADVANCED, MANIFEST};
use crate::dhc::parse_color;
use crate::dhc_theme;
use crate::touch_theme::{decode_sheet, valid_id, Pic};

/// The longest `theme.toml` read.
pub const MANIFEST_MAX: u64 = 64 << 10;
/// The largest atlas read.
pub const ATLAS_MAX: u64 = 32 << 20;
/// The atlas's sides.
pub const SIZES: [u32; 2] = [1024, 2048];

/// One of a theme's two sheets: its atlas and the sprites in it. Each is
/// read on its own, so the regular menus never load the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Set {
    /// `ui_atlas.png` and `[sprites]`.
    Regular,
    /// `ui_atlas_advanced.png` and `[advanced.sprites]`.
    Advanced,
}

impl Set {
    pub fn atlas(self) -> &'static str {
        match self {
            Set::Regular => ATLAS,
            Set::Advanced => ATLAS_ADVANCED,
        }
    }
}

/// Where a slot's picture is in the atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sprite {
    /// `x, y, w, h`, atlas pixels.
    pub rect: [u32; 4],
    /// The 9-slice insets `left, top, right, bottom`.
    pub slice: [u32; 4],
    pub tint: Tint,
}

/// What a sprite's texels are multiplied with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    /// `#rrggbb` or `#rrggbbaa`.
    Rgba([u8; 4]),
    /// A menu colour by its key, so grey art follows the colour theme.
    Slot(usize),
}

impl Default for Tint {
    fn default() -> Self {
        Tint::Rgba([255; 4])
    }
}

/// The `[palette]` block; each key optional.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Palette {
    pub text_primary: Option<[u8; 3]>,
    pub text_muted: Option<[u8; 3]>,
    pub text_heading: Option<[u8; 3]>,
    pub text_active: Option<[u8; 3]>,
    pub text_warning: Option<[u8; 3]>,
    /// The opacity of the dim layer behind dialogs, 0 to 1.
    pub scrim_alpha: Option<f32>,
}

/// A loaded theme, with the sprites of one [`Set`].
#[derive(Clone, Debug)]
pub struct Theme {
    sprites: Vec<Option<Sprite>>,
    pub palette: Palette,
    /// `[colors]`: single menu colours, by the recipe's keys.
    pub colors: dhc_theme::Theme,
    /// Atlas pixels to one unit of the menus' 800x600 canvas.
    pub pixels_per_unit: f32,
    pub atlas: Option<Pic>,
    /// What was dropped, for the log.
    pub warnings: Vec<String>,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            sprites: vec![None; Slot::ALL.len()],
            palette: Palette::default(),
            colors: dhc_theme::Theme::new(),
            pixels_per_unit: 1.0,
            atlas: None,
            warnings: Vec::new(),
        }
    }
}

impl Theme {
    /// The slot's sprite; none leaves it to the built-in renderer.
    pub fn sprite(&self, slot: Slot) -> Option<&Sprite> {
        self.sprites.get(slot.index())?.as_ref()
    }

    pub fn sprite_count(&self) -> usize {
        self.sprites.iter().flatten().count()
    }
}

fn color(v: &Value) -> Option<[u8; 3]> {
    let s = v.as_str()?;
    // Six ASCII digits after the `#`: checked before any slicing.
    (s.is_ascii() && s.len() <= 7)
        .then(|| parse_color(s))
        .flatten()
}

fn rgba(s: &str) -> Option<[u8; 4]> {
    let hex = s.strip_prefix('#')?;
    if !(hex.len() == 6 || hex.len() == 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    let a = if hex.len() == 8 { byte(6)? } else { 255 };
    Some([byte(0)?, byte(2)?, byte(4)?, a])
}

fn number(v: &Value) -> Option<f64> {
    v.as_float()
        .or_else(|| v.as_integer().map(|i| i as f64))
        .filter(|n| n.is_finite())
}

fn four(v: &Value) -> Option<[u32; 4]> {
    let a = v.as_array()?;
    let n: Vec<u32> = a
        .iter()
        .filter_map(|v| u32::try_from(v.as_integer()?).ok())
        .collect();
    (a.len() == 4).then_some(())?;
    n.try_into().ok()
}

fn sprite(t: &Table, side: u32) -> Result<Sprite, &'static str> {
    let rect = t
        .get("rect")
        .and_then(four)
        .ok_or("rect must be [x, y, w, h]")?;
    let [x, y, w, h] = rect;
    let inside = |at: u32, len: u32| len > 0 && at.checked_add(len).is_some_and(|e| e <= side);
    if !inside(x, w) || !inside(y, h) {
        return Err("rect is outside the atlas");
    }
    let slice = match t.get("slice") {
        Some(v) => four(v).ok_or("slice must be [left, top, right, bottom]")?,
        None => [0; 4],
    };
    let [l, top, r, b] = slice;
    if l.checked_add(r).is_none_or(|n| n >= w) || top.checked_add(b).is_none_or(|n| n >= h) {
        return Err("slice insets leave no middle");
    }
    let tint = match t.get("tint") {
        None => Tint::default(),
        Some(v) => {
            let s = v.as_str().ok_or("tint must be a string")?;
            rgba(s)
                .map(Tint::Rgba)
                .or_else(|| dhc_theme::find(s).map(Tint::Slot))
                .ok_or("tint must be #rrggbb, #rrggbbaa or a colour key")?
        }
    };
    Ok(Sprite { rect, slice, tint })
}

/// Reads a manifest for `set`, whose atlas is `side` pixels square (none:
/// no atlas, so no sprites).
pub fn parse(text: &str, set: Set, side: Option<u32>) -> Theme {
    let mut theme = Theme::default();
    let side_px = side.unwrap_or(SIZES[1]);
    theme.pixels_per_unit = side_px as f32 / SIZES[0] as f32;
    let mut warn = Vec::new();
    let table = match text.parse::<Table>() {
        Ok(t) => t,
        Err(e) => {
            theme
                .warnings
                .push(format!("{MANIFEST}: not readable ({})", e.message()));
            return theme;
        }
    };
    if table
        .get("format")
        .is_some_and(|f| f.as_integer() != Some(1))
    {
        theme
            .warnings
            .push(format!("{MANIFEST}: format: this game reads format 1"));
        return theme;
    }
    // The advanced sheet's own keys are under `[advanced]`.
    let (own, prefix) = match set {
        Set::Regular => (Some(&table), ""),
        Set::Advanced => (table.get("advanced").and_then(Value::as_table), "advanced."),
    };
    if let Some(v) = own.and_then(|t| t.get("pixels_per_unit")) {
        match number(v).filter(|n| (0.25..=16.0).contains(n)) {
            Some(n) => theme.pixels_per_unit = n as f32,
            None => warn.push(format!("{prefix}pixels_per_unit: must be 0.25 to 16")),
        }
    }
    if let Some(p) = table.get("palette").and_then(Value::as_table) {
        let mut ink = |key: &str| {
            let v = p.get(key)?;
            let c = color(v);
            if c.is_none() {
                warn.push(format!("palette.{key}: must be \"#rrggbb\""));
            }
            c
        };
        theme.palette = Palette {
            text_primary: ink("text_primary"),
            text_muted: ink("text_muted"),
            text_heading: ink("text_heading"),
            text_active: ink("text_active"),
            text_warning: ink("text_warning"),
            scrim_alpha: None,
        };
        if let Some(v) = p.get("scrim_alpha") {
            match number(v).filter(|n| (0.0..=1.0).contains(n)) {
                Some(n) => theme.palette.scrim_alpha = Some(n as f32),
                None => warn.push("palette.scrim_alpha: must be 0 to 1".to_string()),
            }
        }
    }
    if let Some(c) = table.get("colors").and_then(Value::as_table) {
        for (key, v) in c {
            match (dhc_theme::find(key), color(v)) {
                (Some(i), Some(c)) => theme.colors.set(i, Some(c)),
                _ => warn.push(format!("colors.{key}: unknown key or bad colour")),
            }
        }
    }
    if let Some(s) = own.and_then(|t| t.get("sprites")).and_then(Value::as_table) {
        for (id, v) in s {
            let Some(slot) = Slot::find(id) else {
                warn.push(format!("{prefix}sprites.{id}: unknown slot"));
                continue;
            };
            let Some(side) = side else {
                continue;
            };
            match v
                .as_table()
                .ok_or("not a table")
                .and_then(|t| sprite(t, side))
            {
                Ok(s) => theme.sprites[slot.index()] = Some(s),
                Err(why) => warn.push(format!("{prefix}sprites.{id}: {why}")),
            }
        }
    }
    theme
        .warnings
        .extend(warn.into_iter().map(|w| format!("{MANIFEST}: {w}")));
    theme
}

/// A file of at most `max` bytes; `Ok(None)` when there is none.
fn read(path: &Path, max: u64) -> Result<Option<Vec<u8>>, String> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    if !meta.is_file() {
        return Err("is not a plain file (links are not followed)".to_string());
    }
    let mut data = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(max + 1).read_to_end(&mut data))
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > max {
        return Err(format!("is over {} KiB", max >> 10));
    }
    Ok(Some(data))
}

/// Loads `set` of the theme in folder `dir`. A sprite whose region of the
/// atlas is fully transparent counts as not painted.
pub fn load(dir: &Path, set: Set) -> Theme {
    let mut warn = Vec::new();
    let name = set.atlas();
    let atlas = match read(&dir.join(name), ATLAS_MAX) {
        Ok(Some(data)) => match decode_sheet(name, &data) {
            Ok((pic, _)) => Some(pic),
            Err(e) => {
                warn.push(e.to_string());
                None
            }
        },
        Ok(None) => None,
        Err(e) => {
            warn.push(format!("{name}: {e}"));
            None
        }
    };
    let text = match read(&dir.join(MANIFEST), MANIFEST_MAX) {
        Ok(data) => data.map(|d| String::from_utf8_lossy(&d).into_owned()),
        Err(e) => {
            warn.push(format!("{MANIFEST}: {e}"));
            None
        }
    };
    let side = atlas.as_ref().map(|p| p.w as u32);
    let mut theme = text.map_or_else(Theme::default, |t| parse(&t, set, side));
    if let Some(pic) = &atlas {
        for s in &mut theme.sprites {
            let blank = s.is_some_and(|s| {
                let [x, y, w, h] = s.rect;
                pic.crop((x, y, w, h)).is_none_or(|p| p.is_blank())
            });
            if blank {
                *s = None;
            }
        }
    }
    theme.atlas = atlas;
    theme.warnings.splice(0..0, warn);
    theme
}

/// The ids of the themes in `root`, sorted: folders with a legal name that
/// hold a manifest or an atlas.
pub fn installed_ids(root: &Path) -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| {
            [MANIFEST, ATLAS, ATLAS_ADVANCED]
                .iter()
                .any(|f| e.path().join(f).is_file())
        })
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| valid_id(n) && n != "default")
        .take(100)
        .collect();
    ids.sort();
    ids
}
