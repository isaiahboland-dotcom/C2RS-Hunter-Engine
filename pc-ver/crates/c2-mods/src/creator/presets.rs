//! Load cloneable animal and weapon presets from an existing game install.

use std::path::{Path, PathBuf};

use c2_formats::menu_txt::MenuData;
use c2_formats::res_txt::ResTxt;

use super::{AnimalEntry, CreatorProject, WeaponEntry};
use crate::pack::{find_game_root, find_path};
use crate::{io, ModError};

/// An animal preset loaded from a base game install.
#[derive(Debug, Clone)]
pub struct AnimalPreset {
    pub entry: AnimalEntry,
    pub car_path: Option<PathBuf>,
}

/// A weapon preset loaded from a base game install.
#[derive(Debug, Clone)]
pub struct WeaponPreset {
    pub entry: WeaponEntry,
    pub car_path: Option<PathBuf>,
}

/// All animal and weapon presets discovered in a base game install.
#[derive(Debug, Clone, Default)]
pub struct BasePresets {
    pub animals: Vec<AnimalPreset>,
    pub weapons: Vec<WeaponPreset>,
}

fn resolve_car_path(huntdat: &Path, file_ref: &str) -> Option<PathBuf> {
    let cleaned = file_ref.trim().trim_matches('\'').trim();
    if cleaned.is_empty() {
        return None;
    }
    let normalized = cleaned.replace('\\', "/");
    if let Some(p) = find_path(huntdat, &normalized) {
        if p.is_file() {
            return Some(p);
        }
    }
    // Strip a leading HUNTDAT/ prefix if present in the entry.
    let without_prefix = normalized
        .strip_prefix("HUNTDAT/")
        .or_else(|| normalized.strip_prefix("huntdat/"));
    if let Some(rel) = without_prefix {
        if let Some(p) = find_path(huntdat, rel) {
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Load animal and weapon presets from `game_root` (located via [`find_game_root`]).
///
/// Parses `HUNTDAT/_RES.TXT` and optionally `HUNTDAT/_MENU.TXT` for prices,
/// resolving each entry's `.CAR` file case-insensitively on disk.
pub fn load_base_presets(game_root: &Path) -> Result<BasePresets, ModError> {
    let root =
        find_game_root(game_root).ok_or_else(|| ModError::NoHuntdat(game_root.to_path_buf()))?;
    let huntdat = find_path(&root, "HUNTDAT").ok_or_else(|| ModError::NoHuntdat(root.clone()))?;
    let res_path =
        find_path(&huntdat, "_RES.TXT").ok_or_else(|| ModError::NoHuntdat(root.clone()))?;

    let bytes = std::fs::read(&res_path).map_err(io(&res_path))?;
    let text = String::from_utf8_lossy(&bytes);
    let res = ResTxt::parse(&text)?;

    let menu_data = find_path(&huntdat, "_MENU.TXT")
        .and_then(|p| std::fs::read(&p).ok())
        .and_then(|b| ResTxt::parse(&String::from_utf8_lossy(&b)).ok())
        .map(|m| MenuData::from_res(&m));
    let fallback_prices = res.to_data().prices;

    let mut animals = Vec::new();
    if let Some(sec) = res.section("characters") {
        let mut hunt_idx = 0usize;
        for b in &sec.blocks {
            let mut entry = AnimalEntry::from_res_block(b);
            if entry.ai >= 10 {
                if let Some(p) = menu_data
                    .as_ref()
                    .and_then(|m| m.huntables.get(hunt_idx))
                    .map(|i| i.price)
                    .or_else(|| {
                        fallback_prices
                            .as_ref()
                            .and_then(|p| p.dino.get(hunt_idx).copied())
                    })
                {
                    if p != 0 {
                        entry.price = p;
                    }
                }
                hunt_idx += 1;
            }
            let car_path = resolve_car_path(&huntdat, &entry.file);
            animals.push(AnimalPreset { entry, car_path });
        }
    }

    let mut weapons = Vec::new();
    if let Some(sec) = res.section("weapons") {
        for (i, b) in sec.blocks.iter().enumerate() {
            let mut entry = WeaponEntry::from_res_block(b);
            if let Some(p) = menu_data
                .as_ref()
                .and_then(|m| m.weapons.get(i))
                .map(|w| w.price)
                .or_else(|| {
                    fallback_prices
                        .as_ref()
                        .and_then(|p| p.weapon.get(i).copied())
                })
            {
                if p != 0 {
                    entry.price = p;
                }
            }
            let car_path = resolve_car_path(&huntdat, &entry.file);
            weapons.push(WeaponPreset { entry, car_path });
        }
    }

    Ok(BasePresets { animals, weapons })
}

/// Clone `preset` into `project.animals` under `new_name`, optionally copying
/// its `.CAR` file into `project.root/HUNTDAT/`. Returns the inserted index.
pub fn clone_animal_into_project(
    project: &mut CreatorProject,
    preset: &AnimalPreset,
    new_name: &str,
    copy_car: bool,
) -> Result<usize, ModError> {
    let mut entry = preset.entry.clone();
    entry.name = new_name.to_string();

    if copy_car {
        if let Some(src) = &preset.car_path {
            let slug = crate::manifest::slug(new_name);
            let stem = if slug.is_empty() {
                "animal".to_string()
            } else {
                slug
            };
            let rel = format!("{stem}.car");
            let dst = project.root.join("HUNTDAT").join(&rel);
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent).map_err(io(parent))?;
            }
            std::fs::copy(src, &dst).map_err(io(&dst))?;
            entry.file = rel;
        }
    }

    let idx = project.animals.len();
    project.animals.push(entry);
    Ok(idx)
}

/// Clone `preset` into `project.weapons` under `new_name`, optionally copying
/// its `.CAR` file into `project.root/HUNTDAT/WEAPONS/`. Returns the inserted index.
pub fn clone_weapon_into_project(
    project: &mut CreatorProject,
    preset: &WeaponPreset,
    new_name: &str,
    copy_car: bool,
) -> Result<usize, ModError> {
    let mut entry = preset.entry.clone();
    entry.name = new_name.to_string();

    if copy_car {
        if let Some(src) = &preset.car_path {
            let slug = crate::manifest::slug(new_name);
            let stem = if slug.is_empty() {
                "weapon".to_string()
            } else {
                slug
            };
            let rel = format!("WEAPONS/{stem}.car");
            let dst = project.root.join("HUNTDAT").join(&rel);
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent).map_err(io(parent))?;
            }
            std::fs::copy(src, &dst).map_err(io(&dst))?;
            entry.file = rel;
        }
    }

    let idx = project.weapons.len();
    project.weapons.push(entry);
    Ok(idx)
}
