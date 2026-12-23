//! The phone overlay's art: the blur over the PC wording, and the files it
//! needs.

use super::*;

#[test]
fn a_blur_at_the_canvas_corner_stays_in_its_box() {
    let before = stripes();
    let mut after = before.clone();
    let b = Bx {
        x0: 0,
        y0: H - 20,
        x1: 29,
        y1: H - 1,
    };
    blur_box(&mut after, b, WORDING_BLUR);
    for y in 0..H {
        for x in 0..W {
            let inside = x <= b.x1 && y >= b.y0;
            assert_eq!(changed(&before, &after, x, y), inside, "{x} {y}");
        }
    }
}

#[test]
fn a_blur_of_no_radius_or_of_no_button_changes_nothing() {
    let before = stripes();
    let mut after = before.clone();
    let b = Bx {
        x0: 100,
        y0: 100,
        x1: 139,
        y1: 119,
    };
    blur_box(&mut after, b, 0);
    assert!(after == before, "radius 0");
    blur_wording(&mut after, &hit_map(&[]));
    assert!(after == before, "no buttons");
}

/// The overlay's art from a folder with a `w` x `h` MENUM.TGA and the hit map
/// `map`, each left out when `None`.
fn overlay_from(picture: Option<(usize, usize)>, map: Option<&[u8]>) -> Option<OverlayArt> {
    let dir = crate::test_support::Scratch::new("overlay-art");
    if let Some((width, height)) = picture {
        let pic = c2_formats::tga::Picture {
            width,
            height,
            pixels: vec![0x1234; width * height],
        };
        std::fs::write(dir.path().join("MENUM.TGA"), c2_formats::tga::write(&pic))
            .expect("picture");
    }
    if let Some(map) = map {
        std::fs::write(dir.path().join("MAIN_MAP.RAW"), map).expect("hit map");
    }
    overlay_art(dir.path())
}

#[test]
fn the_overlay_needs_the_boards_picture_and_hit_map_at_their_sizes() {
    let map = vanilla_column(None);
    let art = overlay_from(Some((W, H)), Some(&map)).expect("a whole board");
    assert_eq!(art.rgba.len(), W * H * 4);
    assert_eq!(Some(art.column), column_box(&map));

    assert!(overlay_from(None, Some(&map)).is_none(), "no picture");
    for size in [(W, H - 1), (H, W), (64, 48)] {
        assert!(overlay_from(Some(size), Some(&map)).is_none(), "{size:?}");
    }
    assert!(overlay_from(Some((W, H)), None).is_none(), "no hit map");
    let short = &map[..map.len() - 1];
    let long = [&map[..], &[0]].concat();
    for map in [short, &long, &[]] {
        let len = map.len();
        assert!(overlay_from(Some((W, H)), Some(map)).is_none(), "{len}");
    }
}
