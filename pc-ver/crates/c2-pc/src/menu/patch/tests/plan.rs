//! Measuring a button: the strip, the medallion and the plates left alone.

use super::*;

/// The strip's far end can reach the plate's bright inner frame line; it is
/// trimmed, so no column inside the erased box is a copy of the frame line
/// (the vertical seams on the Apocalypse plates).
#[test]
fn strip_stops_short_of_the_plate_border() {
    let e = Bx {
        x0: 100,
        y0: 100,
        x1: 244,
        y1: 130,
    };
    let mut img = vec![0u8; W * H * 4];
    for y in 90..140 {
        for x in 90..310 {
            // A flat plate of 50, a frame line of 86 at 297 (glow at 298).
            let v = match x {
                297 => 86,
                298 => 60,
                _ => 50,
            };
            set(&mut img, x, y, [v, v, v]);
        }
    }
    let strip = Strip::Right(245, 54);
    let Strip::Right(_, w) = trim_border(&img, e, strip) else {
        panic!("a right strip stays a right strip");
    };
    assert!(
        (40..=52).contains(&w),
        "frame line left in the strip: {w} wide"
    );
    let trimmed = trim_border(&img, e, strip);
    erase(&mut img, e, trimmed);
    for x in e.x0..=e.x1 {
        let v = column_mean(&img, e, x);
        assert!((v - 50.0).abs() < 4.0, "seam at column {x}: {v}");
    }
    // A clean strip is left whole.
    assert_eq!(
        trim_border(&img, e, Strip::Right(245, 40)),
        Strip::Right(245, 40)
    );
}

/// A medallion set close to its wording (CREDITS, QUIT on the Apocalypse
/// board) is a medallion all the same: the erase stops short of the ring and
/// every ring pixel survives the lettering.
#[test]
fn medallion_close_to_its_wording_is_not_erased() {
    let spec = Spec {
        medallion: true,
        text: Some((257, 90)),
        ..Spec::new()
    };
    let ring_right = X0 + 8 + spec.h - 16 - 1;
    let p = plan_of(&spec).expect("plan");
    assert!(p.medallion, "{p:?}");
    assert!(p.erase.x0 > ring_right, "{:?} reaches the ring", p.erase);
    let (mut art, hit) = spec.art();
    let before = art.clone();
    assert!(replace_options(&mut art, &hit).is_some());
    for y in Y0 + 8..Y0 + spec.h - 8 {
        for x in X0 + 8..=ring_right {
            assert!(!changed(&before.idle, &art.idle, x, y), "idle {x},{y}");
            assert!(!changed(&before.hover, &art.hover, x, y), "hover {x},{y}");
        }
    }
}

#[test]
fn short_button_of_48_px_is_read() {
    let spec = Spec {
        h: 48,
        ..Spec::new()
    };
    let p = plan_of(&spec).expect("plan");
    assert_eq!(p.button.h(), 48);
    let (mut art, hit) = spec.art();
    let before = art.idle.clone();
    assert!(replace_options(&mut art, &hit).is_some());
    assert_ne!(before, art.idle);
}

#[test]
fn low_confidence_leaves_the_art_alone() {
    // No wording: the hover differs from idle nowhere.
    assert!(plan_of(&Spec {
        text: None,
        ..Spec::new()
    })
    .is_none());
    // A region with its corners cut off is not a plate to mirror over.
    assert!(plan_of(&Spec {
        round: true,
        w: 60,
        h: 60,
        text: Some((220, 30)),
        ..Spec::new()
    })
    .is_none());
    // Wording that fills the plate and leaves no clean rows either.
    assert!(plan_of(&Spec {
        h: 12,
        text: Some((205, 232)),
        ..Spec::new()
    })
    .is_none());
    // And replace_options changes nothing then.
    let spec = Spec {
        text: None,
        ..Spec::new()
    };
    let (mut art, hit) = spec.art();
    let before = art.idle.clone();
    assert!(replace_options(&mut art, &hit).is_none());
    assert_eq!(before, art.idle);
    // No options region at all, or a hit map of the wrong size.
    assert!(button_box(&vec![0u8; W / 2 * (H / 2)], REGION).is_none());
    assert!(button_box(&[1, 2, 3], REGION).is_none());
}
