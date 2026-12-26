//! The game folder and script mods a command runs on.

use super::args::{accepted_overlays, ambients, skips, Opts};
use crate::mods_cli;
#[cfg(not(feature = "lua"))]
use anyhow::bail;
use anyhow::Result;
use std::path::PathBuf;

/// `--script-mod DIR` (repeatable): the Lua script mods of this run.
pub(super) fn script_mods(o: &Opts, game: &std::path::Path) -> Result<()> {
    let dirs: Vec<PathBuf> = o
        .values("script-mod")
        .into_iter()
        .map(PathBuf::from)
        .collect();
    if dirs.is_empty() {
        return Ok(());
    }
    #[cfg(feature = "lua")]
    {
        crate::scripts::enable(&dirs, game);
        Ok(())
    }
    #[cfg(not(feature = "lua"))]
    {
        let _ = game;
        bail!("--script-mod: this c2-pc was built without Lua (cargo feature `lua`)")
    }
}

/// The game folder `play` (and `hands`) open for `path` and the options:
/// `path` itself, or the combined game built from it with the overlays,
/// standalones, recipe, mods and balance file.
pub(super) fn game_dir(o: &Opts, path: PathBuf) -> Result<PathBuf> {
    // --mod DIR (repeatable): play a combined game from the data dir.
    let mods: Vec<PathBuf> = o
        .values("mod")
        .into_iter()
        .flat_map(|m| c2_mods::expand_addons(std::path::Path::new(m)))
        .collect();
    let recipe = o.value("recipe").map(PathBuf::from);
    anyhow::ensure!(
        recipe.is_some() || !o.has("classic"),
        "--classic plays a recipe without its enhanced rules: give --recipe RECIPE.toml"
    );
    // --overlay DIR (repeatable): files copied over the game first
    // (the Modder's Edition release over the original game).
    let overlays = o.values("overlay");
    let bases = mods_cli::bases(o.positional.first().map(String::as_str), &overlays)?;
    // --balance FILE: the player's prices and scores over the game.
    let balance = o.value("balance").map(std::path::Path::new);
    // --standalone DIR (repeatable): standalone games beside the base.
    let standalones: Vec<PathBuf> = o
        .values("standalone")
        .into_iter()
        .map(PathBuf::from)
        .collect();
    Ok(if !standalones.is_empty() {
        let out = mods_cli::combined_dir(&standalones, &mods);
        mods_cli::build_combined(
            &bases,
            &standalones,
            &mods,
            balance,
            ambients(o)?,
            skips(o, standalones.len())?,
            &out,
        )?;
        out
    } else if let Some(r) = recipe {
        let mods: Vec<PathBuf> = o.values("mods").into_iter().map(PathBuf::from).collect();
        let mods = mods_cli::mods_dirs(&c2_mods::recipe::Recipe::load(&r)?, &mods)?;
        // --classic: Play Vanilla, the instance without its enhanced
        // rules, in its own pack folder and with the same saves.
        let classic = o.has("classic");
        if classic {
            crate::classic::enable();
        }
        let out = mods_cli::recipe_pack_dir(&r, classic);
        mods_cli::build_recipe(
            &r,
            &bases,
            &mods,
            balance,
            &out,
            o.has("accept-base"),
            &accepted_overlays(o),
            classic,
            mods_cli::species_mode(
                o.has("species-registry"),
                o.has("species-registry-active"),
                o.has("no-species-registry"),
            ),
        )?;
        out
    } else if mods.is_empty()
        && overlays.is_empty()
        && balance.is_none()
        && !mods_cli::is_ice_age(&path)
    {
        path
    } else {
        // Ice Age alone: its rules are rewritten (named after it).
        let named = if mods_cli::is_ice_age(&path) {
            &bases[..]
        } else {
            &bases[1..]
        };
        let out = mods_cli::pack_dir(named, &mods);
        mods_cli::build_pack(&bases, &mods, balance, &out)?;
        out
    })
}
