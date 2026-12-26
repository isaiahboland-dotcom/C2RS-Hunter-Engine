//! Combining vanilla and mods into one game ("pack"): layering, the merged
//! `_RES.TXT`, the merge report, and writing the result out as a folder the
//! engine can run from.

use std::path::PathBuf;

use c2_formats::res_txt::ResTxt;
use c2_vfs::Vfs;

use crate::res_merge::Merged;
use crate::ModError;

mod build;
mod hunters;
mod layers;
mod menu;
mod order;
mod paths;
mod report;
mod slots;
mod source;
#[cfg(test)]
mod tests;
mod write;

pub use build::build_with;
pub use paths::{expand_addons, find_game_root, find_path, find_root, mod_root, open_root};
pub(crate) use slots::renumber;
pub(crate) use source::load_loose;
pub use source::{load_mod, vanilla, vanilla_files, ModSource};
pub(crate) use write::staging_dir;
pub use write::{materialize, materialize_with_budget, DEFAULT_PACK_BUDGET, KEY_FILE};

/// Marks a folder written by [`materialize`] (and so safe to replace).
pub const PACK_MARKER: &str = ".c2rs-pack";
pub const REPORT_FILE: &str = "MERGE_REPORT.md";

/// Vanilla plus mods, merged.
pub struct Pack {
    pub vfs: Vfs,
    pub vanilla_res: ResTxt,
    pub merged: Merged,
    /// Base layers (the game folder and its overlays): VFS layers
    /// `0..bases`.
    pub bases: usize,
    /// Mods in load order (VFS layers `bases..bases + mods.len()`; later
    /// layers are generated files).
    pub mods: Vec<ModSource>,
    /// Recipe resolutions and patches, for the report.
    pub notes: Vec<String>,
    /// Where every spawn, pack and trophy group link of the merged game
    /// points, against where its source meant it to (C5-A).
    pub tables: crate::table_merge::Report,
}

/// Recipe decisions applied while building.
#[derive(Debug, Clone, Default)]
pub struct BuildOptions {
    pub variants: Vec<crate::variants::Group>,
    /// Variant sources already in the base being built over: a recipe's
    /// combined standalones and the base itself (`standalone::Built::residents`).
    pub residents: Vec<crate::variants::Resident>,
    /// `(path, mod id)`: this mod's copy of the file wins.
    pub file_winners: Vec<(String, String)>,
    /// `(section, entry name, mod id)`: only this mod's change to the entry applies.
    pub res_winners: Vec<(String, String, String)>,
    /// `(target path, patch name, unified diff)`, applied in order after merging.
    pub patches: Vec<(String, String, String)>,
    /// The base game's own menu (`_MENU.TXT`, else `_RES.TXT`) when the
    /// bases are a combined game whose menu starts with it: add-ons'
    /// `_MENU.TXT` changes are read against it (`crate::menu_merge`).
    /// `None`: the bases' own menu.
    pub menu_baseline: Option<ResTxt>,
    /// Weapons of the base game the add-ons were made for: the first of the
    /// bases' when they are a combined game (C2, `crate::weapon_merge`).
    /// `None`: all of the bases'.
    pub base_weapons: Option<usize>,
    /// Areas of the base game the add-ons were made for, when the bases are
    /// a combined game with standalones' areas after them: add-ons' area
    /// table blocks past these are other games' (C5-C, `crate::area_merge`).
    /// `None`: every block is the add-ons' own.
    pub base_areas: Option<usize>,
    /// Where the groups of the bases' spawn, pack and trophy tables come
    /// from when they are a combined game (C5-A, `crate::table_merge`).
    /// `None`: all of the bases'.
    pub tables: Option<crate::table_merge::Layout>,
}

const MENU_TXT: &str = "huntdat/_menu.txt";

/// Layers the mods (in dependency order) over vanilla and merges `_RES.TXT`.
pub fn build(bases: &[PathBuf], mods: Vec<ModSource>) -> Result<Pack, ModError> {
    build_with(bases, mods, &BuildOptions::default())
}
