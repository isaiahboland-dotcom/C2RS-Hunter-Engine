//! The MORE page's sprites and badges.

use super::*;

#[test]
fn page_relabels_every_button_not_only_region_2() {
    let specs = [(); 5].map(|_| Spec::new());
    let (art, hit) = board_of(&specs);
    let page = build_page(&art.idle, &art.hover, &hit).expect("page");
    assert!(page.badges.is_empty());
    assert_eq!(page.labels.len(), page_text().len());
    for (l, (region, text)) in page.labels.iter().zip(page_text()) {
        assert_eq!((l.region, l.text), (region, text));
        assert_eq!(l.idle.len(), l.rect.2 as usize * l.rect.3 as usize * 4);
        // The sprite has lettering in the idle colour, a brighter hover one.
        let lit = |v: &[u8]| v.chunks(4).filter(|p| p[3] > 128).count();
        assert!(lit(&l.idle) > 30 && lit(&l.hover) > 30);
        let c = l.idle.chunks(4).find(|p| p[3] > 128).unwrap();
        assert!(c[0].abs_diff(180) < 40, "{c:?}");
    }
    // The old wording is gone from the page art of regions 1, 3 and 5.
    for r in [0usize, 2, 4] {
        let y0 = Y0 + r * 80 - 200;
        for y in y0 + 5..y0 + 55 {
            for x in X0 + 5..X0 + 235 {
                assert!(px(&page.idle, x, y)[0] < 120, "ink left at {x},{y}");
                assert!(px(&page.hover, x, y)[0] < 120, "hover ink at {x},{y}");
            }
        }
    }
    // Outside the plates nothing moved.
    assert_eq!(px(&page.idle, 10, 10), px(&art.idle, 10, 10));
}

#[test]
fn unreadable_button_gets_a_badge_and_keeps_its_art() {
    let mut specs = [(); 5].map(|_| Spec::new());
    specs[3].text = None;
    let (art, hit) = board_of(&specs);
    let page = build_page(&art.idle, &art.hover, &hit).expect("page");
    assert_eq!(page.badges.len(), 1);
    assert_eq!(page.badges[0].0, 4);
    assert_eq!(page.labels.len(), page_text().len() - 1);
    let y = Y0 + 3 * 80 - 200 + 30;
    assert_eq!(px(&page.idle, X0 + 100, y), px(&art.idle, X0 + 100, y));
}

#[test]
fn page_rejects_wrongly_sized_art() {
    assert!(build_page(&[0; 16], &[0; 16], &[0; 4]).is_none());
}
