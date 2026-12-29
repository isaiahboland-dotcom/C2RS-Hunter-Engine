//! The `c2-pc` command line: `play` and the viewers and mod tools.

mod args;
mod game;
mod mods;
mod multiplayer;
mod scenes;
mod tools;

use crate::{app, save, settings};
use anyhow::{bail, Context, Result};
use args::Opts;
pub use multiplayer::{MultiplayerLaunch, MultiplayerMode, DEFAULT_MP_PORT};
use std::path::PathBuf;
use std::sync::OnceLock;

static HAS_MODS: OnceLock<bool> = OnceLock::new();
static HAS_BALANCE_FILE: OnceLock<bool> = OnceLock::new();

/// Whether `--mod` was passed for this run.
pub fn has_mods() -> bool {
    HAS_MODS.get().copied().unwrap_or(false)
}

/// Whether `--balance` was passed for this run.
pub fn has_balance_file() -> bool {
    HAS_BALANCE_FILE.get().copied().unwrap_or(false)
}

const USAGE: &str = "usage:
  c2-pc play  <GAME_DIR> [--overlay DIR]... [--standalone GAME_DIR]... [--mod MOD_DIR]... [--recipe RECIPE.toml --mods DIR... [--accept-base] [--accept-overlay ID]... [--classic] [--species-registry | --species-registry-active | --no-species-registry]] [--balance FILE] [--offer-survival] [--survival-waves FILE]
              [--screen main|stats|hunt|options|credits|register|quit|loading|terminal|terminal-hunt|terminal-prep|terminal-prep-hints|terminal-login|terminal-waiver|terminal-delete|terminal-options|terminal-quit|terminal-manual|terminal-manual-3d|terminal-mission|terminal-mission-advanced]
              [--script 'X,Y;'TEXT;enter;esc;up;down;left;right'] [--shot out.png] [--script-mod MOD_DIR]...
  c2-pc script-test <TEST_DIR> <GAME_DIR | --synthetic> [--hunt] [--timeout SECONDS] [--seed N] [play's game options]
                                        (a script API conformance test, headless; exit code 1 when it fails;
                                        --synthetic: on a small game it writes itself, no game files needed)
  c2-pc benchmark <GAME_DIR> [--pass fast|full] [--maps 1,3,5] [--seconds N] [--shots-only] [--window] [--out DIR] [--size WxH]
                                        (the scripted benchmark offscreen: result.json, summary.txt and a screenshot a segment)
  c2-pc menu-parity <GAME_DIR> --data DIR [--out FILE.json]   (the DHC OS terminal and the original hunt setup start the same hunts)
  c2-pc balance <GAME_DIR> [--overlay DIR]... [--mod MOD_DIR]...   (prints prices and scores as a balance file)
  c2-pc mobile <APK> --base <GAME_DIR> [--overlay DIR]... --out <DIR>   (the mobile game's animals as add-ons)
  c2-pc mobile <APK> --values                                         (its tuning values)
  c2-pc mobile-base <APK> --out <DIR>   (the APK rebuilt as a game folder; so far areas, animals, weapons)
  c2-pc mobile-ui <APK> --out <DIR>     (the phone's menus and touch art alone, as an overlay for a PC game on Android)
  c2-pc mobile-ui --digest <DIR>        (an overlay folder's digest, as pinned)
  c2-pc iceage <ICE_AGE_DIR> --base <GAME_DIR> [--overlay DIR]... --out <DIR>
                                        (Ice Age's animals and areas as add-ons beside C2's)
  c2-pc combine <GAME_DIR>... --base <GAME_DIR> --overlay <ME_DIR> [--mod DIR]... [--ambients tied|random] --out <DIR>
                                        (standalone games beside the base, add-ons over them)
  c2-pc mod detect <MOD_DIR>... --base <GAME_DIR> [--write]
  c2-pc mod build  <MOD_DIR>... --base <GAME_DIR> --out <DIR>
  c2-pc mod species [ID=]<GAME_DIR>... [--combined BUILT_GAME_DIR]   (the species registry report; shadow mode)
  c2-pc mod species --base <GAME_DIR> [--overlay DIR]... --mod <ADDON_DIR>...   (the base and its add-ons as sources)
  c2-pc mod estimate <BUILT_GAME_DIR> [--hunts N]   (simulated encounter estimates for the launcher)
  c2-pc recipe verify <RECIPE.toml> --base <GAME_DIR> [--overlay DIR]... --mods <DIR>... [--accept-base] [--accept-overlay ID]...
  c2-pc recipe build  <RECIPE.toml> --base <GAME_DIR> [--overlay DIR]... --mods <DIR>... --out <DIR> [--accept-base] [--accept-overlay ID]... [--classic] [--species-registry | --species-registry-active | --no-species-registry]
  c2-pc recipe preview <RECIPE.toml> [--recipe-path <PATH>] --base <GAME_DIR> [--overlay DIR]... --mods <DIR>... --out <DIR> [--accept-overlay ID]...   (the species registry a build would make; no game written)
  c2-pc recipe new    <MOD_DIR>... --base <GAME_DIR> [--overlay DIR]... [--standalone GAME_DIR]... --id ID [--name NAME] [--base-id ID] [--out RECIPE.toml]
  c2-pc recipe base   --base <GAME_DIR> [--id c2-vanilla|ice-age] [--out recipes/bases/c2-vanilla.toml]
  c2-pc area-layers <BASE.MAP> --layer <LAYER.MAP>... --out <DIR>
                                        (copies of an area joined past 254 kinds of object: AREAn.OBX + .RSX)
  c2-pc texture-review --manifest FILE --out NEW_DIR [--baseline RUN_DIR] [--limit N] [--keep-models]
  c2-pc scene-review --manifest FILE --out NEW_DIR   (private native scene/sky diagnostic)
  c2-pc model <file.car|file.3df|file.glb|dir> [--anim N] [--time MS] [--yaw RAD] [--shot out.png]
  c2-pc hands <GAME_DIR|HUNTDAT|dir|file.car> [play's game options] [--click 'X,Y;X,Y'] [--shot out.png]
                                        (weapon hands editor: the player's hands.txt)
  c2-pc area  <AREA.MAP> [--dusk|--night] [--cam X,Y,Z,YAW,PITCH] [--view CELLS] [--models] [--foliage CELLS] [--high-end] [--waves] [--sky-glow] [--reflections] [--fog-glow] [--rt-sky [--rt-tier 0|1|2]] [--shot out.png]
              [--bench FRAMES [--size WxH]]   (GPU time per frame offscreen, ground drawn and skipped)
  c2-pc hunt  <AREA.MAP|TROPHY.MAP> [--dusk|--night] [--sim MS,AI,DIST,AFTER] [--target AI,..|all]
              [--weapon N] [--bino] [--advanced-binoculars] [--scuba] [--pause] [--exit] [--dhc-terminal] [--message TEXT] [--kill] [--plaque] [--tranq] [--pick] [--call] [--fill] [--die AI,MS[,NAME]] [--dive MS] [--modern] [--original-underwater] [--hide-hud] [--crosshair-dot] [--lefty] [--fire-mode 0|1|2] [--observer] [--player N] [--survival classic|modded] [--seed N]\n              [--touch] [--shot out.png] [--script-mod MOD_DIR]...   (--touch: an APK game's phone buttons, as after a touch)

model: drag to orbit, wheel zoom, [ ] next/prev file, N/P next/prev animation, Space pause
hands: as model; click a piece to hide or show it in gun-only views (saved at once), H gun only,
       R back to the game's rules for this model; each change prints the model's _HANDS.TXT lines
area:  WASD/QE move, drag to look, wheel = speed, Shift = fast, +/- view distance
play:  the menus; a hunt returns to them. --mod (repeatable) plays vanilla plus those add-on mods,
       combined into the data dir (see MERGE_REPORT.md there); --balance applies a balance file's
       prices and scores (see `c2-pc balance`); --menu-art GAME_DIR takes the menu frames from another
       game (the original's, a mod's, Ice Age's); --pc-menu-advisory FILE a one-time touch advisory before the menus (hidden for good once FILE exists);
       --mobile-menu the experimental
       mobile layout of the hunt setup; --dhc-only locks the menus to the DHC OS terminal
       (Advanced DHC OS UI, no switch to turn it off); --max-picks N at most N animals and N weapons per hunt;
       --offer-survival shows survival in the menus (always shown for a game built from an APK);
       --demo-missions and --demo-hardcore make the menus offer Missions or the Hardcore Hunt entry
       (screenshots of the classic MORE page);
       --survival-waves FILE the instance's waves file, for scripted Modded and Hardcore survival;
       --accept-overlay ID uses the folder given as --mods ID=FOLDER for the recipe's pinned overlay
       ID although its files differ (also recipe verify, build and preview);
       --script-mod DIR (repeatable) runs a Lua script mod (builds with the `lua` feature)
mod:   detect prints (or --write saves) an inferred mod.toml; build writes a combined game folder
hunt:  click to capture mouse; keys follow the player's bindings (default WASD move, mouse look,
       LMB fire, E show/hide weapon, 1-6 choose weapon, Shift toggles run, X crouch, Space jump/swim,
       arrows turn/look, B binoculars, Tab map, Alt call, C change call),
       Pause/P pause, Esc exit prompt (Y leave and save, R restart); trophy room: R removes a trophy, Esc leaves";

/// Runs one `c2-pc` command (`arguments` without the program name).
pub fn run(arguments: Vec<String>) -> Result<()> {
    let mut args = arguments.into_iter();
    let cmd = args.next().unwrap_or_default();
    let o = Opts::parse(args);
    let instance = o.value("save-instance").map(str::to_owned).or_else(|| {
        o.value("recipe")
            .and_then(|p| c2_mods::recipe::Recipe::load(std::path::Path::new(p)).ok())
            .map(|r| r.recipe.id)
    });
    if let Some(id) = instance {
        anyhow::ensure!(
            !id.is_empty() && id.len() <= 100,
            "Instance ID must be 1–100 bytes"
        );
        let _ = save::INSTANCE.set(id);
    }
    if cmd == "menu-parity" {
        return tools::menu_parity(&o);
    }
    // Before any text is built: menu lists and HUD labels are made once.
    settings::apply_language();
    if cmd == "balance" {
        return mods::balance(&o);
    }
    if cmd == "mobile" {
        return mods::mobile(&o);
    }
    if cmd == "area-layers" {
        return tools::area_layers(&o);
    }
    if cmd == "mobile-base" {
        return mods::mobile_base(&o);
    }
    if cmd == "mobile-ui" {
        return mods::mobile_ui(&o);
    }
    if cmd == "iceage" {
        return mods::iceage(&o);
    }
    // Standalone games combined beside the base (README M16).
    if cmd == "combine" {
        return mods::combine(&o);
    }
    if cmd == "scene-review" {
        return tools::scene_review(&o);
    }
    if cmd == "texture-review" {
        return tools::texture_review(&o);
    }
    if cmd == "benchmark" {
        return tools::benchmark(&o);
    }
    if cmd == "script-test" {
        return tools::script_test(&o);
    }
    if cmd == "regress" {
        return tools::regress(&o);
    }
    // `mod estimate` reads a built game: no --base.
    if cmd == "mod" && o.positional.first().map(String::as_str) == Some("estimate") {
        return mods::estimate(&o);
    }
    // `mod species` reads game folders only: no --base.
    if cmd == "mod" && o.positional.first().map(String::as_str) == Some("species") {
        return mods::species(&o);
    }
    if cmd == "mod" {
        return mods::mod_tool(&o);
    }
    // `recipe preview`: the registry a build would make, no game written.
    if cmd == "recipe" && o.positional.first().map(String::as_str) == Some("preview") {
        return mods::recipe_preview(&o);
    }
    if cmd == "recipe" {
        return mods::recipe(&o);
    }
    let Some(path) = o.positional.first().map(PathBuf::from) else {
        bail!("{USAGE}");
    };
    let shot = o.value("shot").map(PathBuf::from);

    let make: app::MakeScene = match cmd.as_str() {
        "model" => scenes::model(&o, path)?,
        "hands" => scenes::hands(&o, path)?,
        "hunt" => scenes::hunt(&o, path)?,
        "play" => scenes::play(&o, path)?,
        "area" => scenes::area(&o, path)?,
        _ => bail!("{USAGE}"),
    };
    if o.has("touch") {
        let _ = app::SHOT_TOUCH.set(true);
    }
    // --bench FRAMES [--size WxH]: GPU time per frame offscreen, the ground
    // drawn each way (src/bench.rs).
    if let Some(frames) = o.value("bench") {
        let frames = frames.parse().context("--bench FRAMES")?;
        return crate::bench::run(
            crate::regress::size(o.value("size").unwrap_or("1280x720"))?,
            frames,
            make,
        )
        .map(|_| ());
    }
    match shot {
        Some(out) => app::screenshot((1280, 720), &out, make),
        None => app::run(make),
    }
}
