//! The benchmark installs: one pack in its own folder, with the marker that
//! makes the app offer its fixed test run. The 3DS's (docs/3DS.md,
//! Benchmark) is shared by the launcher and `c2-3ds-builder --benchmark`,
//! and takes the original game or a pack already cooked (with mods or a
//! recipe); the Wii U's (wiiu-ver/perf-probe/README.md) is
//! `c2-wiiu-builder --benchmark`, of the original game only.

use std::path::{Path, PathBuf};

use c2_mods::recipe::{sha256_file, Base, Recipe};

use crate::config::{find_ci, RecipeUse, Target};
use crate::jobs::Step;

/// The install's name, so a benchmark never touches a played install's
/// packs or saves.
pub const NAME: &str = "benchmark";
/// The file beside the packs that the app looks for.
const MARKER: &str = "benchmark.txt";

/// Where the install goes on the card `sd`.
pub fn folder(sd: &Path) -> PathBuf {
    sd.join("3ds").join(NAME)
}

/// What the 3DS benchmark runs.
pub enum Source<'a> {
    /// A game folder, with nothing added, cooked here, and the name the
    /// results give it ([`game_name`]).
    Game(&'a Path, String),
    /// A pack `c2-cook` already made, copied as it is; `cook` is not run.
    Pack(&'a Path),
}

/// The name of the original game in the results.
const VANILLA: &str = "vanilla";

/// What the results call the game in `game`: `vanilla` for the original,
/// else the id of the first of `instances` that is that game on its own
/// (nothing added, as the benchmark cooks it), else the folder's name.
/// Games are told apart by their `_RES.TXT`, so a copy of a folder is the
/// same game.
pub fn game_name<'a>(game: &Path, instances: impl IntoIterator<Item = &'a RecipeUse>) -> String {
    let rules = |dir: &Path| {
        let file = find_ci(&find_ci(dir, "HUNTDAT")?, "_RES.TXT")?;
        sha256_file(&file).ok()
    };
    let cooked = rules(game);
    let original = crate::sources::bundled::text("c2-vanilla")
        .and_then(|t| Base::parse(t).ok())
        .and_then(|mut b| b.files.remove("HUNTDAT/_RES.TXT"));
    if cooked.is_some() && cooked == original {
        return VANILLA.into();
    }
    let same = |dir: &Path| dir == game || (cooked.is_some() && rules(dir) == cooked);
    for used in instances {
        if !used.game.as_deref().is_some_and(same) {
            continue;
        }
        let Ok(r) = Recipe::load(&used.path) else {
            continue;
        };
        if r.mods.is_empty() && r.overlays.is_empty() && r.standalones.is_empty() {
            if r.recipe.base == "c2-vanilla" {
                return VANILLA.into();
            }
            if !r.recipe.id.is_empty() {
                return r.recipe.id;
            }
        }
    }
    // The name alone: the results must not carry the PC's folders.
    let name = game.file_name().unwrap_or_default().to_string_lossy();
    name.into_owned()
}

fn game_marker(name: &str) -> String {
    if name == VANILLA {
        format!("source = {VANILLA}\n")
    } else {
        format!("source = game\nname = {name}\n")
    }
}

/// Cooks or copies the source's pack, copies the app and writes the marker.
pub fn steps(cook: PathBuf, app: PathBuf, source: Source, sd: &Path, target: Target) -> Vec<Step> {
    let dir = folder(sd);
    let pack = dir.join("c2rs.c2pk");
    let (make, marker) = match source {
        Source::Game(game, name) => (
            Step::Run {
                program: cook,
                args: vec![
                    "--game".into(),
                    game.display().to_string(),
                    "--target".into(),
                    target.arg().into(),
                    "--out".into(),
                    pack.display().to_string(),
                ],
            },
            game_marker(&name),
        ),
        Source::Pack(from) => {
            // The name alone: the results must not carry the PC's folders.
            let name = from.file_stem().unwrap_or_default().to_string_lossy();
            let marker = format!("source = pack\nname = {name}\n");
            let copy = Step::Copy {
                from: from.to_path_buf(),
                to: pack,
            };
            (copy, marker)
        }
    };
    vec![
        make,
        Step::Copy {
            from: app,
            to: dir.join(format!("{NAME}.3dsx")),
        },
        write_marker(dir.join(MARKER), marker),
    ]
}

fn write_marker(marker: PathBuf, source: String) -> Step {
    Step::Task(Box::new(move |_| {
        std::fs::write(&marker, format!("c2rs benchmark install\n{source}"))
            .map_err(|e| format!("writing {}: {e}", marker.display()))
    }))
}

/// The step that makes the Wii U install in `dir` a benchmark.
pub fn wiiu_marker(dir: &Path) -> Step {
    write_marker(dir.join(MARKER), String::new())
}

/// A benchmark cooks the original game with nothing added, so `cook_args`
/// may only name the game.
pub fn only_the_game(cook_args: &[String]) -> Result<(), String> {
    match cook_args {
        [flag, _] if flag == "--game" => Ok(()),
        _ => Err("--benchmark takes only `-- --game DIR` (the original game)".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_added_to_the_game() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(only_the_game(&args(&["--game", "g"])).is_ok());
        assert!(only_the_game(&args(&[])).is_err());
        assert!(only_the_game(&args(&["--game", "g", "--recipe", "r"])).is_err());
    }

    #[test]
    fn cooks_only_the_game_into_its_own_folder() {
        let s = steps(
            "c2-cook".into(),
            "c2-3ds.3dsx".into(),
            Source::Game(Path::new("game"), "vanilla".into()),
            Path::new("sd"),
            Target::New,
        );
        let Some(Step::Run { args, .. }) = s.first() else {
            panic!("the first step cooks");
        };
        let pack = folder(Path::new("sd")).join("c2rs.c2pk");
        assert_eq!(
            args,
            &[
                "--game",
                "game",
                "--target",
                "n3ds",
                "--out",
                &pack.display().to_string()
            ]
        );
        assert!(
            matches!(s.get(1), Some(Step::Copy { to, .. }) if to.ends_with("3ds/benchmark/benchmark.3dsx"))
        );
        assert!(matches!(s.get(2), Some(Step::Task(_))));
    }

    #[test]
    fn the_game_is_named_for_the_instance_that_is_it_on_its_own() {
        let dir = std::env::temp_dir().join(format!("c2rs-bench-name-{}", std::process::id()));
        let game = |folder: &str| {
            let g = dir.join(folder);
            std::fs::create_dir_all(g.join("HUNTDAT")).unwrap();
            std::fs::write(g.join("HUNTDAT/_RES.TXT"), "legends").unwrap();
            g
        };
        let (cooked, copy) = (game("Legends Edition"), game("copy"));
        let instance = |file: &str, extra: &str| {
            let path = dir.join(file);
            let text = format!("[recipe]\nid = \"{file}\"\nbase = \"jphl\"\n{extra}");
            std::fs::write(&path, text).unwrap();
            RecipeUse {
                path,
                game: Some(copy.clone()),
                ..Default::default()
            }
        };
        let modded = instance("modded", "[[mods]]\nid = \"m\"\nsha256 = {}\n");
        let plain = instance("jphl", "");
        assert_eq!(game_name(&cooked, [&modded, &plain]), "jphl");
        assert_eq!(game_name(&cooked, [&modded]), "Legends Edition");
        assert_eq!(game_marker("jphl"), "source = game\nname = jphl\n");
        assert_eq!(game_marker("vanilla"), "source = vanilla\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_cooked_pack_is_copied_not_cooked() {
        let s = steps(
            PathBuf::new(),
            "c2-3ds.3dsx".into(),
            Source::Pack(Path::new("packs/modded.c2pk")),
            Path::new("sd"),
            Target::Old,
        );
        let pack = folder(Path::new("sd")).join("c2rs.c2pk");
        assert!(matches!(s.first(), Some(Step::Copy { to, .. }) if *to == pack));
        assert_eq!(s.len(), 3);
    }
}
