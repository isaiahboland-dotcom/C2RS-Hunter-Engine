//! DHC OS menu skins: a sprite atlas and `theme.toml` that replace the
//! menus' panels, buttons, tabs, bars and arrows, and may recolour their
//! text. Rectangles, spacing and hit areas are the menus' own: a skin only
//! changes what is drawn inside them.
//!
//! A theme is a folder `themes/<id>/` in the data folder holding
//! `theme.toml`, `ui_atlas.png` (the regular DHC OS) and
//! `ui_atlas_advanced.png` (the Advanced DHC OS UI), all optional; see
//! `docs/UI-THEMES.md`.
//! Whatever is missing or wrong is left to the built-in renderer. The GPU
//! side is in `c2-pc`'s `menu/skin.rs`.

pub mod load;
pub mod slice;
pub mod slots;
pub mod template;

pub use load::{installed_ids, load, parse, Palette, Set, Sprite, Theme};
pub use slots::Slot;

/// The folder under the data folder that holds the themes.
pub const FOLDER: &str = "themes";
/// The manifest's file name.
pub const MANIFEST: &str = "theme.toml";
/// The regular atlas's file name (fixed: a theme cannot name another path).
pub const ATLAS: &str = "ui_atlas.png";
/// The Advanced DHC OS UI's atlas.
pub const ATLAS_ADVANCED: &str = "ui_atlas_advanced.png";

#[cfg(test)]
mod tests;
