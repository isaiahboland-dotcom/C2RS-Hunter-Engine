//! Finding add-on and game folders on disk, and opening their files.

use std::path::{Path, PathBuf};

use c2_vfs::{Backend, DirBackend, ZipBackend};

use crate::ModError;

/// The folder holding `HUNTDAT` (`dir` itself, or a single subfolder).
pub fn find_root(dir: &Path) -> Option<PathBuf> {
    let has = |d: &Path| {
        std::fs::read_dir(d).ok().is_some_and(|rd| {
            rd.flatten().any(|e| {
                e.file_name().eq_ignore_ascii_case("huntdat")
                    && e.file_type().is_ok_and(|t| t.is_dir())
            })
        })
    };
    if has(dir) {
        return Some(dir.to_path_buf());
    }
    let subs: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && has(p))
        .collect();
    match subs.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

/// `rel` (either slash, any case) under `base`, if it exists.
pub fn find_path(base: &Path, rel: &str) -> Option<PathBuf> {
    rel.split(['/', '\\'])
        .filter(|c| !c.is_empty() && *c != ".")
        .try_fold(base.to_path_buf(), |d, c| {
            std::fs::read_dir(&d)
                .ok()?
                .flatten()
                .map(|e| e.path())
                .find(|p| {
                    p.file_name()
                        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(c))
                })
        })
}

pub(super) fn is_zip(p: &Path) -> bool {
    p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

/// The add-ons a folder given as one stands for: a collection (no files
/// of its own but notes such as a list of links, and three or more add-on folders in it, or two not named
/// like versions of one add-on: "MEE", "Legacy"...) is its add-ons, each
/// on its own; anything else is itself. Read as one, a collection's add-ons
/// would trample each other's menu files.
pub fn expand_addons(dir: &Path) -> Vec<PathBuf> {
    let itself = || vec![dir.to_path_buf()];
    if !dir.is_dir() || find_root(dir).as_deref() == Some(dir) {
        return itself();
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return itself();
    };
    let entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    let hidden = |p: &PathBuf| {
        p.file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with('.'))
    };
    if entries
        .iter()
        .any(|p| p.is_file() && !hidden(p) && !crate::loose::is_note(p))
    {
        return itself();
    }
    let mut subs: Vec<PathBuf> = entries
        .into_iter()
        .filter(|p| p.is_dir() && !hidden(p))
        .filter(|p| mod_root(p).is_some() || crate::loose::is_loose(p))
        .collect();
    subs.sort();
    // One add-on's copies for different games (`C+`, `C2`, `ME_Res`): the
    // loose reader picks the base's, so they are not separate add-ons.
    let names: Vec<String> = subs
        .iter()
        .filter_map(|p| p.file_name())
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .collect();
    if crate::loose::per_game_copies(&names) {
        return itself();
    }
    let versions = subs.iter().any(|p| {
        let n = p
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        [
            "mee",
            "modder",
            "legacy",
            "classic",
            "vanilla",
            "speed patch",
            "version",
        ]
        .iter()
        .any(|w| n.contains(w))
    });
    if subs.len() >= 3 || (subs.len() == 2 && !versions) {
        subs
    } else {
        itself()
    }
}

/// A whole game's folder (a standalone, an overlay release) inside `dir`:
/// the shallowest folder, up to five down, holding a `HUNTDAT` with a
/// `_RES.TXT` (downloads often wrap the game in a few folders).
pub fn find_game_root(dir: &Path) -> Option<PathBuf> {
    // A UI-only overlay (`c2-pc mobile-ui`) has no rules file: its marker
    // makes it a game folder to pin and check.
    let is_game = |d: &Path| {
        find_path(d, "HUNTDAT/_RES.TXT").is_some_and(|p| p.is_file())
            || crate::mobile_base::is_ui_overlay(d)
    };
    let mut level = vec![dir.to_path_buf()];
    for _ in 0..6 {
        let mut found: Vec<PathBuf> = level.iter().filter(|d| is_game(d)).cloned().collect();
        found.sort();
        if let Some(d) = found.into_iter().next() {
            return Some(d);
        }
        let mut next = Vec::new();
        for d in &level {
            if let Ok(rd) = std::fs::read_dir(d) {
                let mut subs: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.is_dir()
                            && !p
                                .file_name()
                                .is_some_and(|n| n.eq_ignore_ascii_case("huntdat"))
                    })
                    .collect();
                subs.sort();
                next.extend(subs);
            }
        }
        level = next;
    }
    None
}

/// Where a mod's game data is: a `.zip` (its `HUNTDAT` found inside when
/// opened), else the folder holding `HUNTDAT` (see [`find_root`]).
pub fn mod_root(path: &Path) -> Option<PathBuf> {
    if is_zip(path) {
        return Some(path.to_path_buf());
    }
    find_root(path)
}

/// The files of a [`mod_root`].
pub fn open_root(root: &Path) -> Result<Box<dyn Backend>, ModError> {
    open_root_noted(root).map(|(b, _)| b)
}

/// [`open_root`], with a note for each link in the folder that leads outside
/// it (a mod must not pull in files from elsewhere on the machine).
pub(crate) fn open_root_noted(root: &Path) -> Result<(Box<dyn Backend>, Vec<String>), ModError> {
    if is_zip(root) {
        return match ZipBackend::find(root, "huntdat")? {
            Some(z) => Ok((Box::new(z), Vec::new())),
            None => Err(ModError::NoHuntdat(root.to_path_buf())),
        };
    }
    let dir = DirBackend::new_confined(root)?;
    let notes = dir
        .skipped()
        .iter()
        .map(|f| format!("skipped `{f}`: a link to something outside the mod folder"))
        .collect();
    Ok((Box::new(dir), notes))
}
