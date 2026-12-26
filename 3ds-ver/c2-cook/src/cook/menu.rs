//! The menu's pictures and descriptions, and the title screen.

use std::path::Path;

use anyhow::Result;
use c2_core::color::image_to_rgba8;
use c2_vfs::Vfs;

use super::{fit, Cooker};
use crate::Rules;

/// The menu's files, for `weapons` weapons, with `menu_art`'s title if given.
pub(crate) fn cook_menu(
    c: &mut Cooker,
    vfs: &Vfs,
    rules: &Rules,
    areas: &[String],
    weapons: usize,
    menu_art: Option<&Path>,
) -> Result<()> {
    // The menu: pictures of areas, animals, weapons, accessories, and the
    // descriptions (MENU/TXT).
    c.scope = "menu".into();
    for n in 1..=areas.iter().filter(|a| a.starts_with("AREA")).count() {
        c.menu_picture(
            vfs,
            &format!("AREA{n}.TGA"),
            &format!("C2RS/MENU/AREA{n}.TX"),
            256,
        );
    }
    for n in 1..=rules.menu.huntables.len() {
        let name = format!("C2RS/MENU/DINO{n}.TX");
        // An empty frame (Triassic's 10th animal): drawn from the model.
        let blank = vfs
            .read(&format!("HUNTDAT/MENU/PICS/DINO{n}.TGA"))
            .ok()
            .and_then(|d| c2_formats::tga::parse_console(&d).ok())
            .is_some_and(|t| c2_formats::portrait::blank_picture(&t.pixels, t.width, t.height));
        match rules.slot_files.get(&(n - 1)) {
            Some(file) if blank => c.portrait(vfs, &format!("HUNTDAT/{file}"), &name),
            _ => c.menu_picture(vfs, &format!("DINO{n}.TGA"), &name, 128),
        }
    }
    for n in 1..=weapons {
        c.menu_picture(
            vfs,
            &format!("WEAPON{n}.TGA"),
            &format!("C2RS/MENU/WEAPON{n}.TX"),
            128,
        );
    }
    for n in 1..=4 {
        c.menu_picture(
            vfs,
            &format!("EQUIP{n}.TGA"),
            &format!("C2RS/MENU/EQUIP{n}.TX"),
            128,
        );
    }
    // The title screen: the main menu's art (MENUM.TGA, 800x600), its
    // 800x480 middle at 400x240 on a 512x256 canvas.
    // The menu style's (`--menu-art`), else the game's.
    let style_title = menu_art.and_then(|d| {
        let mut v = Vfs::new();
        v.push("menu style", Box::new(c2_vfs::DirBackend::new(d).ok()?));
        let hd = v.files().find_map(|(_, r)| {
            let l = r.path.to_ascii_lowercase();
            l.ends_with("menu/menum.tga").then(|| r.path.clone())
        })?;
        v.read(&hd).ok()
    });
    if let Some(p) = style_title
        .or_else(|| vfs.read("HUNTDAT/MENU/MENUM.TGA").ok())
        .and_then(|d| c2_formats::tga::parse_console(&d).ok())
    {
        let px = image_to_rgba8(&p.pixels, false);
        let (y0, h) = (p.height.saturating_sub(480) / 2, p.height.min(480));
        let band = &px[(y0 * p.width * 4).min(px.len())..((y0 + h) * p.width * 4).min(px.len())];
        let fitted = fit(band, p.width, h, 400, 240, 512, 256);
        c.opaque("C2RS/MENU/TITLE.TX", &fitted, 512, 256);
    }
    let txt: Vec<String> = vfs
        .files()
        .filter(|(_, r)| r.path.to_ascii_uppercase().starts_with("HUNTDAT/MENU/TXT/"))
        .map(|(_, r)| r.path.clone())
        .collect();
    for path in txt {
        c.copy(vfs, &path)?;
    }
    Ok(())
}
