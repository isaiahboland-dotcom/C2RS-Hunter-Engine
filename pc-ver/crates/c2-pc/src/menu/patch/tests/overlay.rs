//! The phone overlay's art: the blur over the PC wording, and the files it
//! needs.

use super::*;

#[test]
fn the_column_slots_cover_the_five_left_buttons() {
    let column = column_box(&vanilla_column(None)).expect("five buttons");
    assert_eq!(column, (22.0, 214.0, 284.0, 350.0));
    // Five or six rows, each inside the column, in order with a gap.
    for n in [5, 6] {
        let slots: Vec<_> = column_slots(column, n).collect();
        assert_eq!(slots.len(), n);
        let mut bottom = column.1;
        for s in slots {
            assert_eq!((s.0, s.2), (column.0, column.2));
            assert!(s.1 > bottom, "{s:?}");
            bottom = s.1 + s.3;
        }
        assert!(bottom <= column.1 + column.3);
    }
}

#[test]
fn a_missing_region_keeps_the_column() {
    // Bilewaters has no region 3: the column is the same.
    assert_eq!(
        column_box(&vanilla_column(Some(3))),
        column_box(&vanilla_column(None))
    );
}

#[test]
fn a_column_needs_two_regions() {
    let one = hit_map(&[(1, 22, 214, 305, 283)]);
    assert!(column_box(&one).is_none());
    assert!(column_box(&hit_map(&[])).is_none());
}

#[test]
fn the_overlay_blurs_every_button_including_mee_survival_and_multiplayer() {
    let mut rgba = stripes();
    let hit = hit_map(&[(7, 400, 100, 499, 139), (8, 400, 200, 499, 239)]);
    blur_wording(&mut rgba, &hit);
    for y in [120, 220] {
        assert_ne!(px(&rgba, 450, y)[0], 0, "row {y}");
    }
    assert_eq!(px(&rgba, 450, 300)[0], 0);
}

#[test]
fn the_overlay_leaves_the_top_bar_statistics_as_drawn() {
    let mut rgba = stripes();
    let hit = hit_map(&[(1, 400, 100, 499, 139), (6, 400, 200, 499, 239)]);
    blur_wording(&mut rgba, &hit);
    assert_ne!(px(&rgba, 450, 120)[0], 0, "a column button is blurred");
    assert_eq!(
        px(&rgba, 450, 220)[0],
        0,
        "the statistics keep their wording"
    );
}

/// Vertical stripes, which a blur changes wherever it reaches.
fn stripes() -> Vec<u8> {
    (0..W * H)
        .flat_map(|i| {
            let v = if (i % W).is_multiple_of(2) { 0 } else { 200 };
            [v, v, v, 255]
        })
        .collect()
}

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
