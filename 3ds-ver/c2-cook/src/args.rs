//! The command line: its usage text and the parsed arguments.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};

pub(crate) const USAGE: &str = "usage:
  c2-cook --game <GAME_DIR> [--overlay DIR]... [--mod MOD]...
          [--recipe RECIPE.toml --mods DIR...] [--balance FILE] [--areas N,N]
          [--phone-game DIR --phone-pictures weapons,animals,scope]
          [--offer-survival] [--accept-base] [--accept-overlay ID]...
          [--target n3ds|o3ds] [--force]
          --out <PACK.c2pk>

  c2-cook --game <GAME_DIR> ... --target wiiu [--title NAME] --out <DIR>
                                the game as the Wii U reads it: a folder of the
                                merged game files (upper-case names), with
                                INFO.TXT and an index, for `wiiu/apps/<name>/`

  c2-cook --check <PACK.c2pk>   loads a pack as the 3DS does and plays a short
                                hunt for each animal (finds missing files);
                                with --bench NAME, that animal up close, killed

  c2-cook --plan <PACK.c2pk>    the memory plan the 3DS makes for each area:
                                animals, secrets, ambient and aquatic animals
                                that fit with one pick and with the costliest

  --overlay  a game folder copied over GAME_DIR first (e.g. the Modder's
             Edition, which most add-ons are made for); repeatable
  --mod      an add-on merged over GAME_DIR and the overlays; repeatable. Not
             over a game combined from standalones: add it to the recipe that
             combines them (`c2-pc recipe build`), then cook that folder
  --accept-base  with --recipe: cook although --game differs from the recipe's
             base game (another version of the same game)
  --accept-overlay  with --recipe: cook with the folder given as --mods ID=FOLDER
             for the recipe's pinned overlay ID although its files differ
             (another release or your own edit of it); repeatable
  --balance  prices and scores over the game (a balance file; see `c2-pc balance`)
  --menu-art the menu style: a game folder whose title art is used (Ice Age's)
  --phone-game  a game built from your APK (`c2-pc mobile-base`): with
             --phone-pictures, its weapon pictures, animal pictures (and call
             icons from them) and scope mask replace the game's own, matched
             by model file
  --offer-survival  the menus offer survival (off by default; always on for
             a game built from your APK)
  --areas    only these areas (default: all, plus the trophy room)
  --target   n3ds (New 3DS, default) or o3ds (Old 3DS / 2DS: smaller textures, shorter view)
  --force    write the pack even if it is over the target's memory budget
  --skip-list FILE  write the missions the 3DS plan leaves out to FILE (one
             per line: id, title, area, reason, tab-separated; empty if none)
  --skip-list-only  with --skip-list: stop once it is written, no pack
  --no-sound a pack with no sounds at all (to measure what sound costs in
             memory and speed; the app starts without audio)

Copy the pack to sdmc:/3ds/c2rs/ on the SD card. Several packs (say
c2rs.c2pk and modded.c2pk) can sit side by side: the app asks which one.";

#[derive(Default)]
pub(crate) struct Args {
    pub(crate) game: Option<PathBuf>,
    pub(crate) check: Option<PathBuf>,
    /// `--plan PACK`: print the 3DS's memory plan for each area.
    pub(crate) plan: Option<PathBuf>,
    pub(crate) bench: Option<String>,
    pub(crate) overlays: Vec<PathBuf>,
    pub(crate) mods: Vec<PathBuf>,
    pub(crate) recipe: Option<PathBuf>,
    /// `--accept-base`: cook over a game that differs from the recipe's base.
    pub(crate) accept_base: bool,
    /// `--accept-overlay ID` (repeatable): cook with that pinned overlay's
    /// folder although it differs from the recipe.
    pub(crate) accept_overlays: Vec<String>,
    /// `--mods` (repeatable): downloads folders, or a mod's own folder.
    pub(crate) mods_dirs: Vec<PathBuf>,
    pub(crate) balance: Option<PathBuf>,
    /// Menu style: the game folder whose title art is used (Ice Age's).
    pub(crate) menu_art: Option<PathBuf>,
    pub(crate) areas: Option<String>,
    pub(crate) target: Option<String>,
    /// The game's name on the Wii U's title screen.
    pub(crate) title: Option<String>,
    /// A game built from the APK, and which of its pictures to use.
    pub(crate) phone_game: Option<PathBuf>,
    pub(crate) phone_pictures: Option<String>,
    pub(crate) force: bool,
    /// `--no-sound`: a pack without any sound (for measuring what sound costs).
    pub(crate) no_sound: bool,
    /// `--offer-survival`: the pack's menus offer survival (the launcher's
    /// switch; always for a game built from the APK).
    pub(crate) offer_survival: bool,
    pub(crate) out: Option<PathBuf>,
    /// `--skip-list FILE`: where the skipped missions are written.
    pub(crate) skip_list: Option<PathBuf>,
    /// `--skip-list-only`: stop after writing it.
    pub(crate) skip_list_only: bool,
}

pub(crate) fn parse_args() -> Result<Args> {
    let mut a = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut val = || {
            it.next()
                .with_context(|| format!("{arg} needs a value\n\n{USAGE}"))
        };
        match arg.as_str() {
            "--game" => a.game = Some(val()?.into()),
            "--mod" => a
                .mods
                .extend(c2_mods::expand_addons(std::path::Path::new(&val()?))),
            "--overlay" => a.overlays.push(val()?.into()),
            "--check" => a.check = Some(val()?.into()),
            "--plan" => a.plan = Some(val()?.into()),
            "--bench" => a.bench = Some(val()?),
            "--recipe" => a.recipe = Some(val()?.into()),
            "--mods" => a.mods_dirs.push(val()?.into()),
            "--accept-base" => a.accept_base = true,
            "--accept-overlay" => a.accept_overlays.push(val()?),
            "--balance" => a.balance = Some(val()?.into()),
            "--menu-art" => a.menu_art = Some(val()?.into()),
            // Older launchers' survival choices: survival is always
            // Classic / Modded now.
            "--mobile-survival" | "--survival-modes" => {
                val()?;
            }
            "--areas" => a.areas = Some(val()?),
            "--target" => a.target = Some(val()?),
            "--title" => a.title = Some(val()?),
            "--phone-game" => a.phone_game = Some(val()?.into()),
            "--phone-pictures" => a.phone_pictures = Some(val()?),
            "--out" => a.out = Some(val()?.into()),
            "--skip-list" => a.skip_list = Some(val()?.into()),
            "--skip-list-only" => a.skip_list_only = true,
            "--force" => a.force = true,
            "--no-sound" => a.no_sound = true,
            "--offer-survival" => a.offer_survival = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => bail!("unknown argument {other:?}\n\n{USAGE}"),
        }
    }
    Ok(a)
}
