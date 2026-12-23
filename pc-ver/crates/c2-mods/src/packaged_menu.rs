//! The menu chosen for an instance, kept in its Android package.
//!
//! The app takes no arguments, so the launcher writes the choice into the
//! package's `game/` folder: [`FILE`] names the menu as a recipe's
//! `[settings] menu` does, and [`ART`] holds the menu frames when they are
//! another game's (what `c2-pc play --menu-art` takes on the PC). Being part
//! of `game/`, both go with every way a package reaches the phone.

use std::io;
use std::path::{Path, PathBuf};

use crate::pack::find_path;

/// `menu = NAME`, in the package's game folder.
pub const FILE: &str = "C2RS/MENU.TXT";
/// The folder of another game's menu frames (`MENU/`), in the game folder.
pub const ART: &str = "C2RS/MENU-ART";
/// The name of the phone's own menus; any other is a PC menu.
pub const PHONE: &str = "mobile";

/// The folder of the PC's menu frames of the game (or art) folder `dir`, if
/// it has the main menu's picture (`MENU/MENUM.TGA`, any case).
pub fn frames(dir: &Path) -> Option<PathBuf> {
    find_path(dir, "HUNTDAT/MENU")
        .or_else(|| find_path(dir, "MENU"))
        .filter(|m| find_path(m, "MENUM.TGA").is_some_and(|f| f.is_file()))
}

/// Records the menu `name` in the game folder `game`, with a copy of the
/// menu frames of `art`, if they are another game's.
pub fn write(game: &Path, name: &str, art: Option<&Path>) -> io::Result<()> {
    let file = game.join(FILE);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if let Some(from) = art.and_then(frames) {
        copy_files(&from, &game.join(ART).join("MENU"))?;
    }
    std::fs::write(file, format!("menu = {name}\n"))
}

/// The menu's name recorded in `game`; none in a folder made by hand or by
/// an earlier launcher.
pub fn read(game: &Path) -> Option<String> {
    let text = std::fs::read_to_string(game.join(FILE)).ok()?;
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(key, _)| key.trim() == "menu")
        .map(|(_, name)| name.trim().to_string())
}

/// The folder for `--menu-art` in `game`, if it has frames.
pub fn art(game: &Path) -> Option<PathBuf> {
    let dir = game.join(ART);
    frames(&dir).is_some().then_some(dir)
}

/// Copies the files directly in `from` (menu frames have no subfolders).
fn copy_files(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        if entry.path().is_file() {
            std::fs::copy(entry.path(), to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_choice_and_its_frames_are_read_back() {
        let root = std::env::temp_dir().join(format!("c2-packaged-menu-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (game, other) = (root.join("game"), root.join("other"));
        std::fs::create_dir_all(&game).unwrap();
        std::fs::create_dir_all(other.join("huntdat/menu")).unwrap();
        assert_eq!(read(&game), None);
        // A folder with no main menu picture has no frames to take.
        write(&game, "ice-age", Some(&other)).unwrap();
        assert_eq!(read(&game).as_deref(), Some("ice-age"));
        assert_eq!(art(&game), None);
        std::fs::write(other.join("huntdat/menu/menum.tga"), "x").unwrap();
        write(&game, "game:triassic", Some(&other)).unwrap();
        assert_eq!(read(&game).as_deref(), Some("game:triassic"));
        assert_eq!(art(&game), Some(game.join(ART)));
        let _ = std::fs::remove_dir_all(&root);
    }
}
