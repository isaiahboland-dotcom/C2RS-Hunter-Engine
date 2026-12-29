use std::path::PathBuf;

use super::load::{Set, Tint, ATLAS_MAX, MANIFEST_MAX};
use super::slice::patches;
use super::template::{self, SIDE};
use super::*;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("c2-ui-theme-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }

    fn put(&self, name: &str, data: impl AsRef<[u8]>) {
        std::fs::write(self.0.join(name), data).unwrap();
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn png_of(side: u32, fill: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, side, side);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(&vec![fill; (side * side * 4) as usize])
        .unwrap();
    out
}

#[test]
fn template_rects_stay_inside_the_atlas_with_a_middle_left() {
    for set in [Set::Regular, Set::Advanced] {
        let theme = parse(&template::manifest(), set, Some(SIDE));
        assert!(theme.warnings.is_empty(), "{:?}", theme.warnings);
        assert_eq!(theme.palette, Palette::default());
        assert!(theme.colors.is_empty());
        let mut taken: Vec<[u32; 4]> = Vec::new();
        for &slot in Slot::ALL {
            let Some(s) = theme.sprite(slot) else {
                assert!(set == Set::Regular && slot.advanced_only(), "{slot:?}");
                continue;
            };
            let [x, y, w, h] = s.rect;
            let [l, t, r, b] = s.slice;
            assert!(x + w <= SIDE && y + h <= SIDE, "{slot:?}");
            assert!(l + r < w && t + b < h, "{slot:?}");
            for o in &taken {
                let apart = x + w <= o[0] || o[0] + o[2] <= x || y + h <= o[1] || o[1] + o[3] <= y;
                assert!(apart, "{slot:?} overlaps");
            }
            taken.push(s.rect);
        }
        assert_eq!(theme.sprite_count(), taken.len());
    }
}

/// Either sheet alone is a theme; neither reads the other's art.
#[test]
fn each_sheet_is_optional_and_read_on_its_own() {
    let d = Dir::new("sets");
    let one = "[sprites.panel]\nrect = [0, 0, 64, 64]\n\
               [advanced]\npixels_per_unit = 4\n\
               [advanced.sprites.modal]\nrect = [0, 0, 64, 64]\n";
    d.put(MANIFEST, one);
    d.put(ATLAS, png_of(1024, 255));
    let (r, a) = (load(&d.0, Set::Regular), load(&d.0, Set::Advanced));
    assert!(r.sprite(Slot::Panel).is_some() && r.sprite(Slot::Modal).is_none());
    assert_eq!((a.sprite_count(), a.atlas.is_none()), (0, true));
    std::fs::remove_file(d.0.join(ATLAS)).unwrap();
    d.put(ATLAS_ADVANCED, png_of(1024, 255));
    let (r, a) = (load(&d.0, Set::Regular), load(&d.0, Set::Advanced));
    assert_eq!((r.sprite_count(), r.atlas.is_none()), (0, true));
    assert!(a.sprite(Slot::Modal).is_some() && a.sprite(Slot::Panel).is_none());
    assert_eq!(a.pixels_per_unit, 4.0);
}

#[test]
fn slot_ids_are_unique_and_indices_match() {
    for (i, &s) in Slot::ALL.iter().enumerate() {
        assert_eq!(s.index(), i);
        assert_eq!(Slot::find(s.info().id), Some(s));
    }
}

/// The files in `themes/template` are the generator's (line endings aside).
#[test]
fn the_committed_template_is_current() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../themes/template");
    for (name, want) in [
        (MANIFEST, template::manifest()),
        (template::TABLE, template::table()),
    ] {
        let have = std::fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!(have.replace("\r\n", "\n"), want, "{name}: regenerate");
    }
    for (name, set) in [
        (template::GUIDE, Set::Regular),
        (template::GUIDE_ADVANCED, Set::Advanced),
    ] {
        let data = std::fs::read(dir.join(name)).unwrap();
        let (pic, _) = crate::touch_theme::decode_sheet("guide", &data).unwrap();
        assert!(pic == template::guide(set), "{name}: regenerate");
    }
}

#[test]
fn a_missing_or_partial_theme_loads_what_it_can() {
    let d = Dir::new("partial");
    // Nothing at all, then a manifest with no atlas.
    assert_eq!(load(&d.0, Set::Regular).sprite_count(), 0);
    d.put(MANIFEST, template::manifest());
    let t = load(&d.0, Set::Regular);
    assert_eq!((t.sprite_count(), t.atlas.is_none()), (0, true));
    // An atlas with no manifest.
    std::fs::remove_file(d.0.join(MANIFEST)).unwrap();
    d.put(ATLAS, png_of(1024, 255));
    assert_eq!(load(&d.0, Set::Regular).sprite_count(), 0);
    // One sprite given; a clear region is not painted.
    let one = "[sprites.panel]\nrect = [0, 0, 64, 64]\nslice = [8, 8, 8, 8]\n";
    d.put(MANIFEST, one);
    let t = load(&d.0, Set::Regular);
    assert!(t.sprite(Slot::Panel).is_some() && t.sprite(Slot::Modal).is_none());
    d.put(ATLAS, png_of(1024, 0));
    assert_eq!(load(&d.0, Set::Regular).sprite_count(), 0);
}

#[test]
fn broken_and_hostile_files_are_dropped_with_a_warning() {
    let d = Dir::new("broken");
    d.put(ATLAS, b"not a png");
    d.put(MANIFEST, b"= = =\xff");
    let t = load(&d.0, Set::Regular);
    assert_eq!((t.sprite_count(), t.warnings.len()), (0, 2));
    // Wrong size, over-long files.
    d.put(ATLAS, png_of(512, 255));
    d.put(MANIFEST, vec![b'#'; MANIFEST_MAX as usize + 1]);
    let t = load(&d.0, Set::Regular);
    assert!(t.atlas.is_none() && t.warnings.len() == 2);
    let f = std::fs::File::create(d.0.join(ATLAS)).unwrap();
    f.set_len(ATLAS_MAX + 1).unwrap();
    assert!(load(&d.0, Set::Regular).atlas.is_none());
    // Bad entries are dropped one by one.
    let text = "
[sprites.panel]
rect = [1000, 0, 64, 64]
[sprites.modal]
rect = [0, 0, 16, 16]
slice = [8, 0, 8, 0]
[sprites.tab]
rect = [4294967295, 0, 4294967295, 1]
[sprites.row]
rect = [-1, 0, 4, 4]
[sprites.card]
rect = [0, 0, 16]
[sprites.stand]
rect = [0, 0, 16, 16]
tint = \"red-ish\"
[sprites.nonsense]
rect = [0, 0, 1, 1]
[sprites.divider]
rect = [0, 0, 16, 16]
tint = \"hi\"
";
    let t = parse(text, Set::Regular, Some(1024));
    assert_eq!(t.sprite_count(), 1);
    assert!(matches!(
        t.sprite(Slot::Divider).unwrap().tint,
        Tint::Slot(_)
    ));
    assert_eq!(t.warnings.len(), 7, "{:?}", t.warnings);
    assert_eq!(
        parse("format = 2", Set::Regular, Some(1024)).sprite_count(),
        0
    );
}

#[cfg(unix)]
#[test]
fn links_out_of_the_theme_are_not_followed() {
    let d = Dir::new("link");
    let other = Dir::new("link-target");
    other.put("secret", "[palette]\ntext_primary = \"#ffffff\"\n");
    std::os::unix::fs::symlink(other.0.join("secret"), d.0.join(MANIFEST)).unwrap();
    let t = load(&d.0, Set::Regular);
    assert_eq!(t.palette, Palette::default());
    assert_eq!(t.warnings.len(), 1);
}

#[test]
fn the_palette_reads_each_key_and_falls_back_on_bad_values() {
    let t = parse(
        "[palette]\ntext_primary = \"#e8dcc0\"\ntext_muted = \"#8a7a5c\"\n\
         text_heading = \"#FFF0D0\"\ntext_active = \"#201808\"\n\
         text_warning = \"#d08030\"\nscrim_alpha = 0.4\n",
        Set::Regular,
        None,
    );
    assert!(t.warnings.is_empty(), "{:?}", t.warnings);
    assert_eq!(
        t.palette,
        Palette {
            text_primary: Some([0xe8, 0xdc, 0xc0]),
            text_muted: Some([0x8a, 0x7a, 0x5c]),
            text_heading: Some([0xff, 0xf0, 0xd0]),
            text_active: Some([0x20, 0x18, 0x08]),
            text_warning: Some([0xd0, 0x80, 0x30]),
            scrim_alpha: Some(0.4),
        }
    );
    let bad = parse(
        "[palette]\ntext_primary = \"cyan\"\ntext_muted = 7\ntext_heading = \"#12\"\n\
         text_active = \"#ééé\"\ntext_warning = \"#d08030\"\nscrim_alpha = 7.0\n",
        Set::Regular,
        None,
    );
    assert_eq!(
        bad.palette,
        Palette {
            text_warning: Some([0xd0, 0x80, 0x30]),
            ..Palette::default()
        }
    );
    assert_eq!(bad.warnings.len(), 5, "{:?}", bad.warnings);
    assert_eq!(
        parse("[palette]\nscrim_alpha = nan", Set::Regular, None)
            .palette
            .scrim_alpha,
        None
    );
}

#[test]
fn installed_themes_have_legal_names_and_a_file() {
    let d = Dir::new("installed");
    for name in ["dig-site", "Bad Name", "empty", "default"] {
        std::fs::create_dir_all(d.0.join(name)).unwrap();
        if name != "empty" {
            std::fs::write(d.0.join(name).join(MANIFEST), "").unwrap();
        }
    }
    assert_eq!(installed_ids(&d.0), ["dig-site"]);
    assert!(installed_ids(&d.0.join("none")).is_empty());
}

/// Corners keep their shape on any rectangle; the quads cover it exactly.
#[test]
fn nine_slices_keep_corners_and_cover_the_rect() {
    let (rect, slice) = ([8, 8, 64, 64], [16, 12, 16, 12]);
    for (w, h) in [(1600.0, 90.0), (90.0, 1600.0), (400.0, 300.0), (10.0, 6.0)] {
        let p: Vec<_> = patches(rect, slice, 1024, [3.0, 5.0, w, h], 2.0).collect();
        let area: f32 = p.iter().map(|p| p.dst[2] * p.dst[3]).sum();
        assert!((area - w * h).abs() < 1.0, "{w}x{h}: {area}");
        let c = p[0];
        assert!(
            (c.dst[2] / c.dst[3] - 16.0 / 12.0).abs() < 0.35,
            "{w}x{h}: {c:?}"
        );
        if w >= 64.0 && h >= 48.0 {
            assert_eq!((c.dst[2], c.dst[3]), (32.0, 24.0));
        }
        for q in &p {
            let [u0, v0, u1, v1] = q.uv.map(|v| v * 1024.0);
            assert!(u0 >= 8.0 && v0 >= 8.0 && u1 <= 72.0 && v1 <= 72.0);
        }
    }
    assert_eq!(
        patches(rect, [0; 4], 1024, [0.0, 0.0, 9.0, 9.0], 1.0).count(),
        1
    );
}
