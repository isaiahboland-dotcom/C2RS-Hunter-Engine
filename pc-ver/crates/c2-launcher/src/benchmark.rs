//! The benchmark installs: one pack in its own folder, with the marker that
//! makes the app offer its fixed test run. The 3DS's (docs/3DS.md,
//! Benchmark) is shared by the launcher, which cooks the instance in use,
//! and `c2-3ds-builder --benchmark`, which takes a game folder with nothing
//! added or a pack already cooked (with mods or a recipe); the Wii U's (wiiu-ver/perf-probe/README.md) is
//! `c2-wiiu-builder --benchmark`, of the original game only.

use std::path::{Path, PathBuf};

use c2_mods::recipe::{sha256_file, Base};

use crate::config::{find_ci, Target};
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
    /// Cooked here: `c2-cook`'s arguments without the target and output,
    /// and the name the results give it (the instance's id, or
    /// [`game_name`] for a game folder).
    Cook { args: Vec<String>, name: String },
    /// A pack `c2-cook` already made, copied as it is; `cook` is not run.
    Pack(&'a Path),
}

/// The name of the original game in the results.
const VANILLA: &str = "vanilla";

/// What the results call the game folder `game`, cooked on the command
/// line with nothing added: `vanilla` for the original (by its
/// `_RES.TXT`), else the folder's name.
pub fn game_name(game: &Path) -> String {
    let cooked = find_ci(game, "HUNTDAT")
        .and_then(|h| find_ci(&h, "_RES.TXT"))
        .and_then(|f| sha256_file(&f).ok());
    let original = crate::sources::bundled::text("c2-vanilla")
        .and_then(|t| Base::parse(t).ok())
        .and_then(|mut b| b.files.remove("HUNTDAT/_RES.TXT"));
    if cooked.is_some() && cooked == original {
        return VANILLA.into();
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
    let app_copy = dir.join(format!("{NAME}.3dsx"));
    // Checksummed for the results' header, as installed.
    let installed = vec![
        ("app_sha256", app_copy.clone()),
        ("pack_sha256", pack.clone()),
    ];
    let (make, marker) = match source {
        Source::Cook { mut args, name } => {
            args.extend([
                "--target".into(),
                target.arg().into(),
                "--out".into(),
                pack.display().to_string(),
            ]);
            let cook = Step::Run {
                program: cook,
                args,
            };
            (cook, game_marker(&name))
        }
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
            to: app_copy,
        },
        write_marker(dir.join(MARKER), marker, installed),
    ]
}

/// Writes the marker ([`marker_text`]) once the files it sums are in place.
fn write_marker(marker: PathBuf, source: String, installed: Vec<(&'static str, PathBuf)>) -> Step {
    Step::Task(Box::new(move |_| {
        std::fs::write(&marker, marker_text(&source, &installed))
            .map_err(|e| format!("writing {}: {e}", marker.display()))
    }))
}

/// The marker's text: `source`, then a `key = <sha256>` line for each of
/// `installed` that can be read (the app shows `-` for a missing one).
fn marker_text(source: &str, installed: &[(&str, PathBuf)]) -> String {
    let mut text = format!("c2rs benchmark install\n{source}");
    for (key, file) in installed {
        if let Ok(sum) = sha256_file(file) {
            let hex = sum.strip_prefix("sha256:").unwrap_or(&sum);
            text.push_str(&format!("{key} = {hex}\n"));
        }
    }
    text
}

/// The step that makes the Wii U install in `dir` a benchmark.
pub fn wiiu_marker(dir: &Path) -> Step {
    write_marker(dir.join(MARKER), String::new(), Vec::new())
}

/// The Wii U benchmark cooks the original game with nothing added, so
/// `cook_args` may only name the game.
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
    fn cooks_into_its_own_folder() {
        let s = steps(
            "c2-cook".into(),
            "c2-3ds.3dsx".into(),
            Source::Cook {
                args: vec!["--game".into(), "game".into()],
                name: "vanilla".into(),
            },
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
    fn a_game_folder_is_named_without_its_path() {
        assert_eq!(
            game_name(Path::new("games/Legends Edition")),
            "Legends Edition"
        );
        assert_eq!(game_marker("jphl"), "source = game\nname = jphl\n");
        assert_eq!(game_marker("vanilla"), "source = vanilla\n");
    }

    #[test]
    fn the_marker_carries_the_installed_files_checksums() {
        let dir = std::env::temp_dir().join(format!("c2-bench-marker-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let app = dir.join("app");
        std::fs::write(&app, b"abc").unwrap();
        let installed = [("app_sha256", app), ("pack_sha256", dir.join("absent"))];
        let text = marker_text("source = vanilla\n", &installed);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            text,
            "c2rs benchmark install\nsource = vanilla\n\
             app_sha256 = ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n"
        );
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
