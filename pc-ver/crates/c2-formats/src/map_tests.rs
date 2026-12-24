use super::*;

/// A `.MAP` of pseudo-random bytes (xorshift), so every grid and offset
/// differs from every other.
fn noise() -> Vec<u8> {
    let mut x = 0x2545_f491u32;
    (0..FILE_SIZE)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 24) as u8
        })
        .collect()
}

/// The layout decoded from the whole file at once, independently of
/// [`read_lean`].
fn expected(data: &[u8], light: Option<usize>) -> Map {
    let mut at = 0;
    let mut next = |n: usize| {
        at += n;
        &data[at - n..at]
    };
    let words = |raw: &[u8]| -> Vec<u16> {
        let pairs = raw.as_chunks::<2>().0;
        pairs.iter().map(|&c| u16::from_le_bytes(c)).collect()
    };
    let height = next(CELLS).to_vec();
    let texture1 = words(next(CELLS * 2));
    let texture2 = words(next(CELLS * 2));
    let objects = objects_from_bytes(next(CELLS));
    let flags = words(next(CELLS * 2));
    let mut lights: [Vec<u8>; 3] = Default::default();
    for (i, l) in lights.iter_mut().enumerate() {
        let raw = next(CELLS);
        if light.is_none_or(|only| only == i) {
            *l = raw.to_vec();
        }
    }
    Map {
        height,
        texture1,
        texture2: if light.is_none() {
            texture2
        } else {
            Vec::new()
        },
        objects,
        flags,
        light: lights,
        water: next(CELLS).to_vec(),
        object_height: next(CELLS).to_vec(),
        fogs: next(HALF_CELLS).to_vec(),
        ambient: next(HALF_CELLS).to_vec(),
    }
}

#[test]
fn pieces_give_the_whole_files_map_and_skip_what_is_dropped() {
    let data = noise();
    for light in [None, Some(0), Some(1), Some(2)] {
        let mut read = 0;
        let map = read_lean(data.len(), light, |at, out| {
            assert!(out.len() <= PIECE);
            read += out.len();
            out.copy_from_slice(&data[at..at + out.len()]);
            Ok::<(), ()>(())
        });
        // Compared without `assert_eq!`, which would print megabytes.
        assert!(map.ok() == Some(expected(&data, light)), "{light:?}");
        // `texture2` and two light maps are left in the file.
        let skipped = light.map_or(0, |_| CELLS * 4);
        assert_eq!(read, FILE_SIZE - skipped, "{light:?}");
    }
}

#[test]
fn a_wrong_length_or_a_failed_read_is_reported() {
    let data = noise();
    let short = parse(&data[..FILE_SIZE - 1]).err();
    assert_eq!(
        short.map(|e| (e.offset, e.context, e.kind)),
        Some((
            FILE_SIZE - HALF_CELLS,
            "map.ambmap".into(),
            FormatErrorKind::UnexpectedEof { needed: 1 }
        ))
    );
    let mut long = data;
    long.push(0);
    let long = parse_lean(&long, Some(1)).err();
    assert_eq!(
        long.map(|e| (e.offset, e.kind)),
        Some((FILE_SIZE, FormatErrorKind::TrailingData(1)))
    );
    let failed = read_lean(FILE_SIZE, None, |_, _| Err("card"));
    assert!(matches!(failed, Err(ReadError::Source("card"))));
}
