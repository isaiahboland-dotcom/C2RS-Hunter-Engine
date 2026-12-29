//! The starter kit: a labelled wireframe atlas for each [`Set`], the
//! `theme.toml` that matches them and a table of the slots, all made from
//! [`Slot`].

use std::fmt::Write;
use std::io;
use std::path::Path;

use font8x8::{UnicodeFonts, BASIC_FONTS};

use super::load::Set;
use super::slots::Slot;
use super::MANIFEST;
use crate::dhc_theme;
use crate::touch_theme::Pic;

/// The guide pictures. Named apart from the atlases so that the template
/// folder itself changes nothing when selected.
pub const GUIDE: &str = "ui_atlas_template.png";
pub const GUIDE_ADVANCED: &str = "ui_atlas_advanced_template.png";
pub const TABLE: &str = "atlas_manifest.csv";
/// The template's side and atlas pixels to a canvas unit.
pub const SIDE: u32 = 2048;
pub const PPU: f32 = 2.0;
/// Clear pixels between sprites.
const GAP: u32 = 8;

const SETS: [Set; 2] = [Set::Regular, Set::Advanced];

/// Each slot's rectangle on `set`'s sheet: rows filled left to right,
/// tallest first. None when they do not fit.
pub fn layout(set: Set) -> Option<Vec<(Slot, [u32; 4])>> {
    let mut order: Vec<Slot> = Slot::ALL
        .iter()
        .copied()
        .filter(|s| set == Set::Advanced || !s.advanced_only())
        .collect();
    order.sort_by_key(|s| {
        let (w, h) = s.info().size;
        (u32::MAX - h, u32::MAX - w, s.index())
    });
    let (mut x, mut y, mut row) = (GAP, GAP, 0);
    let mut out = Vec::new();
    for slot in order {
        let (w, h) = slot.info().size;
        if x + w + GAP > SIDE {
            (x, y, row) = (GAP, y + row + GAP, 0);
        }
        if y + h + GAP > SIDE {
            return None;
        }
        out.push((slot, [x, y, w, h]));
        x += w + GAP;
        row = row.max(h);
    }
    out.sort_by_key(|(s, _)| s.index());
    Some(out)
}

fn category_color(category: &str) -> [u8; 3] {
    match category {
        "screen" => [150, 150, 150],
        "panel" => [80, 160, 255],
        "frame" => [190, 120, 255],
        "field" => [60, 210, 200],
        "tab" => [255, 210, 70],
        "row" => [120, 220, 90],
        "card" => [255, 150, 60],
        "button" => [255, 80, 80],
        "bar" => [255, 130, 190],
        _ => [240, 240, 240],
    }
}

fn put(pic: &mut Pic, x: u32, y: u32, c: [u8; 4]) {
    let i = (y as usize * pic.w + x as usize) * 4;
    if let Some(p) = pic.px.get_mut(i..i + 4) {
        p.copy_from_slice(&c);
    }
}

/// The labelled wireframe of `set`'s sheet.
pub fn guide(set: Set) -> Pic {
    let side = SIDE as usize;
    let mut pic = Pic {
        w: side,
        h: side,
        px: vec![0; side * side * 4],
    };
    for (slot, [x, y, w, h]) in layout(set).unwrap_or_default() {
        let info = slot.info();
        let [r, g, b] = category_color(info.category);
        for j in y..y + h {
            for i in x..x + w {
                let edge = i == x || j == y || i == x + w - 1 || j == y + h - 1;
                put(&mut pic, i, j, [r, g, b, if edge { 255 } else { 40 }]);
            }
        }
        // The insets, a pixel wide.
        let [l, t, rr, bb] = info.slice;
        let guide = [r, g, b, 150];
        for i in [(l > 0).then(|| x + l), (rr > 0).then(|| x + w - rr - 1)]
            .into_iter()
            .flatten()
        {
            (y + 1..y + h - 1).for_each(|j| put(&mut pic, i, j, guide));
        }
        for j in [(t > 0).then(|| y + t), (bb > 0).then(|| y + h - bb - 1)]
            .into_iter()
            .flatten()
        {
            (x + 1..x + w - 1).for_each(|i| put(&mut pic, i, j, guide));
        }
        // Name and size inside, broken where the box is narrow.
        let cols = ((w.saturating_sub(6)) / 8).max(1) as usize;
        let size = format!("{w}x{h}");
        let mut lines: Vec<String> = Vec::new();
        for text in [info.id, size.as_str()] {
            let chars: Vec<char> = text.chars().collect();
            lines.extend(chars.chunks(cols).map(|c| c.iter().collect()));
        }
        let top = y + h.saturating_sub(lines.len() as u32 * 10) / 2;
        for (n, line) in lines.iter().enumerate() {
            let lx = x + w.saturating_sub(line.len() as u32 * 8) / 2;
            for (k, ch) in line.chars().enumerate() {
                let Some(glyph) = BASIC_FONTS.get(ch) else {
                    continue;
                };
                for (row, bits) in glyph.iter().enumerate() {
                    for col in 0..8 {
                        if bits & (1 << col) != 0 {
                            let px = lx + k as u32 * 8 + col;
                            let py = top + n as u32 * 10 + row as u32;
                            if px < x + w && py < y + h {
                                put(&mut pic, px, py, [255, 255, 255, 255]);
                            }
                        }
                    }
                }
            }
        }
    }
    pic
}

/// The template's `theme.toml`. The colour blocks are commented out: set,
/// they override the player's colour theme.
pub fn manifest() -> String {
    let hex = |key: &str| {
        let c = dhc_theme::find(key).map_or([0; 3], |i| dhc_theme::SLOTS[i].default);
        crate::dhc::color_text(c)
    };
    let mut s = String::from(
        "# A DHC OS menu theme (docs/UI-THEMES.md). Paint over a guide and save the\n\
         # result beside this file:\n\
         #   ui_atlas_template.png          -> ui_atlas.png           (regular DHC OS)\n\
         #   ui_atlas_advanced_template.png -> ui_atlas_advanced.png  (Advanced DHC OS UI)\n\
         # Either atlas alone is a whole theme. The Advanced UI uses the regular\n\
         # sprite for whatever its own sheet leaves out. A sprite removed here, or\n\
         # left fully transparent, keeps the built-in look.\n\
         format = 1\n\
         # Atlas pixels to one unit of the menus' 800x600 canvas.\n",
    );
    let _ = writeln!(s, "pixels_per_unit = {PPU:.1}");
    s.push_str(
        "\n# Text colours. Uncomment to change; the values shown are the default\n\
         # green look's. Each also colours the accents drawn in the same ink.\n\
         [palette]\n",
    );
    for (key, from, about) in [
        ("text_primary", "md", "body text, menu rows, item names"),
        ("text_muted", "lo", "captions and hints"),
        ("text_heading", "hi", "titles and dinosaur names"),
        (
            "text_active",
            "inv",
            "text on a selected row, tab or button",
        ),
        ("text_warning", "amber", "notices and cautions"),
    ] {
        let _ = writeln!(s, "# {key} = \"{}\"  # {about}", hex(from));
    }
    s.push_str(
        "# The dim layer behind dialogs, 0 to 1 (each dialog's own by default).\n\
         # scrim_alpha = 0.65\n\
         \n# Single menu colours, by the recipe's keys (docs/RECIPE-SETTINGS.md).\n\
         [colors]\n",
    );
    for slot in &dhc_theme::SLOTS {
        let _ = writeln!(s, "# {} = \"{}\"", slot.key, hex(slot.key));
    }
    s.push_str(
        "\n# rect = [x, y, w, h], slice = [left, top, right, bottom], atlas pixels.\n\
         # tint = \"#rrggbb\" (or a colour key such as \"hi\") multiplies the sprite.\n",
    );
    for set in SETS {
        let table = match set {
            Set::Regular => "sprites",
            Set::Advanced => {
                s.push_str("\n# The Advanced DHC OS UI's sheet.\n[advanced]\n");
                let _ = writeln!(s, "pixels_per_unit = {PPU:.1}");
                "advanced.sprites"
            }
        };
        for (slot, [x, y, w, h]) in layout(set).unwrap_or_default() {
            let info = slot.info();
            let [l, t, r, b] = info.slice;
            let _ = write!(
                s,
                "\n[{table}.{}]\nrect = [{x}, {y}, {w}, {h}]\nslice = [{l}, {t}, {r}, {b}]\ntint = \"#ffffff\"\n",
                info.id
            );
        }
    }
    s
}

/// The slots as a spreadsheet.
pub fn table() -> String {
    let mut s = String::from(
        "section,slot_id,category,x,y,w,h,slice_l,slice_t,slice_r,slice_b,states,tintable,used_on_screens,notes\n",
    );
    for set in SETS {
        let section = match set {
            Set::Regular => "regular",
            Set::Advanced => "advanced",
        };
        for (slot, [x, y, w, h]) in layout(set).unwrap_or_default() {
            let i = slot.info();
            let [l, t, r, b] = i.slice;
            let _ = writeln!(
                s,
                "{section},{},{},{x},{y},{w},{h},{l},{t},{r},{b},{},yes,{},\"{}\"",
                i.id,
                i.category,
                i.state,
                i.screens,
                i.notes.replace('"', "\"\"")
            );
        }
    }
    s
}

/// Writes the template's files into `dir`.
pub fn write_template(dir: &Path) -> io::Result<()> {
    if SETS.iter().any(|&set| layout(set).is_none()) {
        return Err(io::Error::other("the slots do not fit the template"));
    }
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(MANIFEST), manifest())?;
    std::fs::write(dir.join(TABLE), table())?;
    write_guide(&dir.join(GUIDE), Set::Regular)?;
    write_guide(&dir.join(GUIDE_ADVANCED), Set::Advanced)
}

fn write_guide(path: &Path, set: Set) -> io::Result<()> {
    let pic = guide(set);
    let file = io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, pic.w as u32, pic.h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(&pic.px))
        .map_err(io::Error::other)
}
