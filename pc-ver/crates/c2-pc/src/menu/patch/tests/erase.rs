//! Erasing the old wording: the mirrored, repeated and blended fills.

use super::*;

#[test]
fn erase_leaves_no_old_text_and_copies_the_margin() {
    let spec = Spec::new();
    let (art, hit) = spec.art();
    let p = plan(&art.idle, &art.hover, &hit, REGION).expect("plan");
    // The right margin is clean and wide: it is the one mirrored.
    let Strip::Right(sx, sw) = p.strip else {
        panic!("expected the right margin, got {:?}", p.strip);
    };
    let mut img = art.idle.clone();
    erase(&mut img, p.erase, p.strip);
    for y in p.erase.y0..=p.erase.y1 {
        for x in p.erase.x0..=p.erase.x1 {
            // The old wording was (180, 100, 40); the plate stays under 120.
            assert!(px(&img, x, y)[0] < 120, "bright pixel left at {x},{y}");
        }
    }
    // Inside the feather the pixel is the mirrored strip, on the same row.
    let (y, x) = ((p.erase.y0 + p.erase.y1) / 2, p.erase.x1 - 6);
    assert_eq!(px(&img, x, y), px(&art.idle, sx + pingpong(6, sw), y));
    // Beside the box nothing moved.
    assert_eq!(
        px(&img, p.erase.x0 - 1, y),
        px(&art.idle, p.erase.x0 - 1, y)
    );
}

/// A camouflage-like strip (bright blobs on dark, column spread well over
/// [`TEXTURED`]) is repeated, not mirrored: no paired blobs, no fold.
#[test]
fn textured_strip_is_repeated_not_mirrored() {
    let e = Bx {
        x0: 100,
        y0: 100,
        x1: 219,
        y1: 130,
    };
    // Strip right of the box: columns 220..=283, brightness a one-way ramp
    // 20, 24, ... 272 that never repeats a value (so a mirror would).
    let strip = Strip::Right(220, 64);
    let mut img = vec![0u8; W * H * 4];
    for y in 90..140 {
        for x in 220..284 {
            let v = (20 + (x - 220) * 4) as u8;
            set(&mut img, x, y, [v, v, v]);
        }
    }
    assert!(texture(&img, e, strip) >= TEXTURED);
    let src = img.clone();
    erase(&mut img, e, strip);
    let y = 115;
    let at = |d: usize| px(&img, e.x1 - d, y)[0];
    let want = |j: usize| px(&src, 220 + j, y)[0];
    let period = 64 - CROSSFADE;
    // The first repeat reads the strip outward, as a mirror would...
    assert_eq!(at(10), want(10));
    // ...and the second does not fold back: it reads outward again.
    assert_eq!(at(period + CROSSFADE + 5), want(CROSSFADE + 5));
    assert_ne!(
        at(period + CROSSFADE + 5),
        want(pingpong(period + CROSSFADE + 5, 64))
    );
    // The repeat seam fades: a step smaller than the strip's own full drop.
    let seam = (at(period - 1) as i32 - at(period) as i32).abs();
    assert!(seam < 64, "hard seam of {seam}");
}

#[test]
fn flat_plates_keep_the_mirror_and_the_strip_measure_is_low() {
    let (art, _) = Spec::new().art();
    let e = Bx {
        x0: 250,
        y0: 310,
        x1: 340,
        y1: 340,
    };
    assert!(texture(&art.idle, e, Strip::Right(341, 30)) < TEXTURED);
}

#[test]
fn wide_text_falls_back_to_the_rows_above_and_below() {
    // Wording nearly edge to edge: no margin left, but clean rows remain.
    let spec = Spec {
        text: Some((210, 224)),
        ..Spec::new()
    };
    let p = plan_of(&spec).expect("plan");
    assert_eq!(p.strip, Strip::Vertical);
    let (art, _) = spec.art();
    let mut img = art.idle.clone();
    erase(&mut img, p.erase, p.strip);
    for y in p.erase.y0..=p.erase.y1 {
        for x in p.erase.x0..=p.erase.x1 {
            assert!(px(&img, x, y)[0] < 120);
        }
    }
}

#[test]
fn pingpong_bounces_over_the_strip() {
    let v: Vec<_> = (0..8).map(|j| pingpong(j, 3)).collect();
    assert_eq!(v, [0, 1, 2, 2, 1, 0, 0, 1]);
}
