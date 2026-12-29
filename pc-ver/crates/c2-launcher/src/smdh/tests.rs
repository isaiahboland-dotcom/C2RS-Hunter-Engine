use super::*;

const CODE: &[u8] = b"the program, which stays as it is";

/// A `.3dsx` with its title block after the program, and `after` behind it (as
/// a RomFS is).
pub(crate) fn app(after: &[u8]) -> Vec<u8> {
    let at = HEADER + CODE.len();
    let mut d = b"3DSX".to_vec();
    d.extend_from_slice(&(HEADER as u16).to_le_bytes());
    d.extend_from_slice(&8u16.to_le_bytes());
    d.resize(32, 0);
    for v in [at, LEN, if after.is_empty() { 0 } else { at + LEN }] {
        d.extend_from_slice(&(v as u32).to_le_bytes());
    }
    d.extend_from_slice(CODE);
    let mut smdh = b"SMDH".to_vec();
    smdh.resize(LEN, 0);
    // The settings between the titles and the icons.
    smdh[0x2008..0x2040].fill(7);
    d.extend_from_slice(&smdh);
    d.extend_from_slice(after);
    d
}

const TITLE: Title = Title {
    short: "triassic",
    long: "C2RS (homebrew) - triassic",
    publisher: "c2rs",
};

/// A picture whose pixel at `(x, y)` is `f(x, y)`.
fn picture(side: usize, f: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
    (0..side * side)
        .flat_map(|i| f(i % side, i / side))
        .collect()
}

pub(crate) fn text(field: &[u8]) -> String {
    let units = field
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b));
    let units: Vec<u16> = units.take_while(|&u| u != 0).collect();
    String::from_utf16(&units).unwrap()
}

#[test]
fn the_block_is_the_size_the_format_gives() {
    let (at, side) = ICONS[1];
    assert_eq!(LEN, 14_016);
    assert_eq!(at + side * side * 2, LEN);
    assert_eq!(ICONS[0].0 + 24 * 24 * 2, at);
    assert_eq!(TITLES + LANGUAGES * TITLE_LEN + 0x30 + 8, ICONS[0].0);
}

#[test]
fn only_the_titles_and_icons_change() {
    let before = app(b"a RomFS");
    let mut after = before.clone();
    let rgba = picture(48, |_, _| [255, 0, 0, 255]);
    let icon = Picture {
        width: 48,
        height: 48,
        rgba: &rgba,
    };
    patch(&mut after, &TITLE, &icon).unwrap();
    // The header still leads to the block, and nothing else moved.
    let range = block(&after).unwrap();
    assert_eq!(range, block(&before).unwrap());
    assert_eq!(after.len(), before.len());
    assert_eq!(after[..range.start], before[..range.start]);
    assert_eq!(after[range.end..], before[range.end..]);
    let b = &after[range];
    assert!(b.starts_with(b"SMDH"));
    assert!(b[0x2008..0x2040].iter().all(|&v| v == 7), "the settings");
    for language in 0..LANGUAGES {
        let t = &b[TITLES + language * TITLE_LEN..][..TITLE_LEN];
        assert_eq!(text(&t[..0x80]), TITLE.short);
        assert_eq!(text(&t[0x80..0x180]), TITLE.long);
        assert_eq!(text(&t[0x180..]), TITLE.publisher);
    }
    assert!(b[ICONS[0].0..]
        .as_chunks::<2>()
        .0
        .iter()
        .all(|p| *p == [0, 0xF8]));
}

#[test]
fn icon_pixels_are_z_ordered_in_tiles() {
    // Each pixel holds its own place: x in red, y in blue (5 bits hold 0-23).
    let rgba = picture(24, |x, y| [(x * 8) as u8, 0, (y * 8) as u8, 255]);
    let p = Picture {
        width: 24,
        height: 24,
        rgba: &rgba,
    };
    let out = tiled(&p, 24);
    let at = |i: usize| {
        let v = u16::from_le_bytes([out[i * 2], out[i * 2 + 1]]);
        (v >> 11, v & 31)
    };
    let first: Vec<_> = (0..8).map(at).collect();
    let want = [
        (0, 0),
        (1, 0),
        (0, 1),
        (1, 1),
        (2, 0),
        (3, 0),
        (2, 1),
        (3, 1),
    ];
    assert_eq!(first, want);
    // The last of the first tile, the second tile, the second row of tiles.
    assert_eq!((at(63), at(64), at(3 * 64)), ((7, 7), (8, 0), (0, 8)));
}

#[test]
fn a_clear_pixel_is_white_and_a_long_name_keeps_its_end() {
    let p = Picture {
        width: 1,
        height: 1,
        rgba: &[0, 0, 0, 0],
    };
    assert!(tiled(&p, 24).iter().all(|&b| b == 0xFF));
    let mut field = [1; 0x80];
    put_text(&mut field, &"x".repeat(100));
    assert_eq!(text(&field).len(), 63);
    // A pair of units is not cut in two.
    put_text(&mut field, &format!("{}\u{1F996}", "x".repeat(62)));
    assert_eq!(text(&field).len(), 62);
}

#[test]
fn a_file_without_a_whole_block_is_refused_and_unchanged() {
    let good = app(b"");
    let with = |at: usize, v: u32| {
        let mut d = good.clone();
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        d
    };
    let mut no_magic = good.clone();
    let at = block(&good).unwrap().start;
    no_magic[at] = b'X';
    for (what, bad) in [
        ("another file", b"app".to_vec()),
        ("the short header", with(4, 32)),
        ("no block", with(36, 0)),
        ("another size", with(36, LEN as u32 - 1)),
        ("past the end", with(32, u32::MAX)),
        ("cut short", good[..good.len() - 1].to_vec()),
        ("a cut header", good[..34].to_vec()),
        ("no magic", no_magic),
    ] {
        let icon = Picture {
            width: 1,
            height: 1,
            rgba: &[0; 4],
        };
        let mut d = bad.clone();
        assert!(patch(&mut d, &TITLE, &icon).is_err(), "{what}");
        assert_eq!(d, bad, "{what}");
    }
}
