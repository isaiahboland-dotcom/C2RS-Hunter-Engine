//! The patch on local game art; skipped without it.

use super::*;

/// The game's own art, when a local copy is named (`C2_ORIGINAL_HUNTDAT`)
/// or sits in `source/`: the patch must be taken, leave other pixels alone,
/// and write nothing. Skipped without it (never a committed asset).
#[test]
fn real_board_is_patched_in_memory_when_the_game_is_here() {
    let root = std::env::var_os("C2_ORIGINAL_HUNTDAT")
        .map(PathBuf::from)
        .or_else(|| {
            let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../source/c2-original");
            here.exists().then_some(here)
        });
    let Some(menu) = root
        .and_then(|r| find_file(&r, "HUNTDAT").or(Some(r)))
        .and_then(|h| find_file(&h, "MENU"))
    else {
        eprintln!("skipped: no local game art");
        return;
    };
    let Some(Patch {
        main: Prepared::Patched(art),
        page,
        plain,
    }) = prepare(&menu, false)
    else {
        panic!("the original board should be patched");
    };
    // Nothing to offer behind MORE: the menu draws the vanilla art, so the
    // plain board is only ever made for the INCOMPATIBLE wording.
    assert!(
        plain.is_none(),
        "no relabelled plain board without a reason"
    );
    assert_eq!(page.labels.len() + page.badges.len(), page_text().len());
    assert!(page.badges.is_empty(), "{:?}", page.badges);
    assert_eq!(art.idle.len(), W * H * 4);
    // The five main-board buttons are lettered; nothing outside them moved.
    let vanilla = board::read_tga(&menu, "MENUM.TGA").expect("tga");
    let vanilla = c2_core::color::image_to_rgba8(&vanilla.pixels, false);
    let hit = std::fs::read(find_file(&menu, "MAIN_MAP.RAW").expect("map")).expect("map");
    assert_all_buttons_lettered(&art.idle, &vanilla, &hit);
    if let Some(dir) = std::env::var_os("C2_MORE_DUMP") {
        let dir = PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        let orig = |n: &str| {
            let t = board::read_tga(&menu, n).expect("tga");
            c2_core::color::image_to_rgba8(&t.pixels, false)
        };
        let (oi, oh) = (orig("MENUM.TGA"), orig("MENUM_ON.TGA"));
        for (name, img) in [
            ("orig_idle", &oi),
            ("orig_hover", &oh),
            ("idle", &art.idle),
            ("hover", &art.hover),
            ("stats", &art.stats),
            ("page_idle", &page.idle),
            ("page_hover", &page.hover),
        ] {
            let png = crate::png::encode_rgba(W as u32, H as u32, img);
            let _ = std::fs::write(dir.join(format!("more_{name}.png")), png);
        }
    }
}

/// Fallen Kings' art (`C2_FK_HUNTDAT`, a local copy): on the plain board
/// region 4 reads INCOMPATIBLE and nothing outside its box changes. Skipped
/// without the art.
#[test]
fn fallen_kings_dinopedia_reads_incompatible_on_the_plain_board() {
    let Some(menu) = std::env::var_os("C2_FK_HUNTDAT")
        .map(PathBuf::from)
        .and_then(|h| find_file(&h, "MENU"))
    else {
        eprintln!("skipped: no local Fallen Kings art");
        return;
    };
    let hit = std::fs::read(find_file(&menu, "MAIN_MAP.RAW").expect("map")).expect("map");
    let patch = prepare(&menu, true).expect("the Fallen Kings board");
    let Some(plain) = patch.plain.clone() else {
        panic!("INCOMPATIBLE should be lettered on the Dinopedia plate");
    };
    if let (Prepared::Patched(main), Some(dir)) =
        (&patch.main, std::env::var_os("C2_INCOMPATIBLE_DUMP"))
    {
        let png = crate::png::encode_rgba(W as u32, H as u32, &main.idle);
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(PathBuf::from(dir).join("incompatible_main_idle.png"), png);
    }
    let orig = |n: &str| {
        let t = board::read_tga(&menu, n).expect("tga");
        c2_core::color::image_to_rgba8(&t.pixels, false)
    };
    let (idle, hover, stats) = (orig("MENUM.TGA"), orig("MENUM_ON.TGA"), orig("MENUS.TGA"));
    if let Some(dir) = std::env::var_os("C2_INCOMPATIBLE_DUMP") {
        let dir = PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        let png = crate::png::encode_rgba(W as u32, H as u32, &plain.idle);
        let _ = std::fs::write(dir.join("incompatible_idle.png"), png);
        let png = crate::png::encode_rgba(W as u32, H as u32, &plain.hover);
        let _ = std::fs::write(dir.join("incompatible_hover.png"), png);
    }
    let (b, _) = button_box(&hit, INCOMPATIBLE_REGION).expect("region 4");
    for (after, before) in [
        (&plain.idle, &idle),
        (&plain.hover, &hover),
        (&plain.stats, &stats),
    ] {
        let changed = (0..W * H).filter(|i| after[i * 4..i * 4 + 4] != before[i * 4..i * 4 + 4]);
        for i in changed {
            let (x, y) = (i % W, i / W);
            assert!(
                (b.x0..=b.x1).contains(&x) && (b.y0..=b.y1).contains(&y),
                "pixel ({x}, {y}) outside region 4 changed"
            );
        }
    }
}
