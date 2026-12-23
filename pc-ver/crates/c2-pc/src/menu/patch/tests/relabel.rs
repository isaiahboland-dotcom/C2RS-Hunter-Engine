//! Lettering the main board's buttons.

use super::*;

#[test]
fn medallion_button_keeps_its_medallion_and_text_is_left_aligned() {
    let spec = Spec {
        medallion: true,
        text: Some((260, 90)),
        ..Spec::new()
    };
    let p = plan_of(&spec).expect("plan");
    assert!(p.medallion);
    assert!(p.text.x0 >= 260);
    let (mut art, hit) = spec.art();
    let before = Art {
        idle: art.idle.clone(),
        hover: art.hover.clone(),
        stats: art.stats.clone(),
    };
    assert!(replace_options(&mut art, &hit).is_some());
    outside_untouched(&before, &art, &spec);
    // The medallion's pixels are the old ones, in idle and hover.
    for (x, y) in [(X0 + 20, Y0 + 20), (X0 + 30, Y0 + 40)] {
        assert!(!changed(&before.idle, &art.idle, x, y));
        assert!(!changed(&before.hover, &art.hover, x, y));
    }
    // MORE is there: the idle picture has pixels near the idle colour, the
    // hover one near the hover colour, and the statistics picture matches idle.
    let near = |img: &[u8], c: [u8; 3]| {
        (Y0..Y0 + spec.h)
            .flat_map(|y| (p.erase.x0..=p.erase.x1).map(move |x| (x, y)))
            .filter(|&(x, y)| (0..3).all(|k| px(img, x, y)[k].abs_diff(c[k]) < 30))
            .count()
    };
    assert!(near(&art.idle, [180, 100, 40]) > 30);
    assert!(near(&art.hover, [255, 220, 140]) > 30);
    assert!(near(&art.stats, [180, 100, 40]) > 30);
    assert_ne!(art.idle, art.hover);
}

#[test]
fn centred_button_without_medallion_is_centred() {
    let spec = Spec {
        text: Some((280, 110)),
        ..Spec::new()
    };
    let p = plan_of(&spec).expect("plan");
    assert!(!p.medallion);
    let (mut art, hit) = spec.art();
    assert!(replace_options(&mut art, &hit).is_some());
    // The new lettering sits about where the old centre was.
    let (mut lo, mut hi) = (usize::MAX, 0);
    for y in Y0..Y0 + spec.h {
        for x in X0 + 4..X0 + spec.w - 4 {
            if px(&art.idle, x, y)[0] > 150 {
                (lo, hi) = (lo.min(x), hi.max(x));
            }
        }
    }
    assert!(hi > lo);
    let (centre, old) = ((lo + hi) / 2, 280 + 110 / 2);
    assert!(centre.abs_diff(old) <= 8, "centre {centre} vs {old}");
}

#[test]
fn dark_on_light_button_gets_dark_lettering() {
    let spec = Spec {
        dark_on_light: true,
        ..Spec::new()
    };
    let p = plan_of(&spec).expect("plan");
    assert!(p.idle_fg.iter().all(|&c| c < 80), "{:?}", p.idle_fg);
    assert!(p.hover_fg[0] > p.idle_fg[0]);
    let (mut art, hit) = spec.art();
    assert!(replace_options(&mut art, &hit).is_some());
    let dark = (Y0..Y0 + spec.h)
        .flat_map(|y| (X0 + 4..X0 + spec.w - 4).map(move |x| (x, y)))
        .filter(|&(x, y)| px(&art.idle, x, y)[0] < 90)
        .count();
    assert!(dark > 30);
}

#[test]
fn main_board_letters_all_five_buttons_in_one_face() {
    let specs = [(); 5].map(|_| Spec::new());
    let (art, hit) = board_of(&specs);
    let main = lettered_main(&art, &hit, false).expect("all five letter");
    assert_all_buttons_lettered(&main.idle, &art.idle, &hit);
    assert_all_buttons_lettered(&main.stats, &art.stats, &hit);
}

#[test]
fn long_wording_is_scaled_to_fit_the_plate() {
    let spec = Spec::new();
    let (art, hit) = spec.art();
    let p = plan(&art.idle, &art.hover, &hit, REGION).expect("plan");
    let font = font().expect("font");
    let short = lettering(&font, &p, "MORE").expect("short");
    let long = lettering(&font, &p, "HARDCORE HUNT").expect("long");
    let extent = |c: &Coverage| {
        let w = c.bx.w();
        let xs: Vec<usize> = (0..c.data.len())
            .filter(|&i| c.data[i] > 0.2)
            .map(|i| i % w + c.bx.x0)
            .collect();
        (*xs.iter().min().unwrap(), *xs.iter().max().unwrap())
    };
    let (lo, hi) = extent(&long);
    assert!(
        lo >= p.lo && hi + FIT_MARGIN <= p.hi + 1,
        "{lo}..{hi} vs {}..{}",
        p.lo,
        p.hi
    );
    // Condensed, not just clipped: the capitals are shorter than MORE's.
    let rows = |c: &Coverage| {
        let w = c.bx.w();
        let ys: Vec<usize> = (0..c.data.len())
            .filter(|&i| c.data[i] > 0.2)
            .map(|i| i / w)
            .collect();
        ys.iter().max().unwrap() - ys.iter().min().unwrap()
    };
    assert!(rows(&long) < rows(&short));
}
