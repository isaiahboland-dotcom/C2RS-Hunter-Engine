use super::*;
use crate::error::FormatErrorKind;
use crate::model::{Bone, Face, Mesh, Vertex};
use alloc::vec;

/// Pseudo-random values (xorshift), so every part differs from every other.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn i(&mut self) -> i32 {
        self.next() as i32
    }
    fn i3(&mut self) -> [i32; 3] {
        [self.i(), self.i(), self.i()]
    }
    /// Never a NaN, which would not equal itself.
    fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32
    }
    fn u16s(&mut self, n: usize) -> Vec<u16> {
        (0..n).map(|_| self.next() as u16).collect()
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
}

fn object(n: &mut Noise, vertices: usize, animated: bool) -> Object {
    let info = ObjectInfo {
        radius: n.i(),
        y_lo: n.i(),
        y_hi: n.i(),
        line_length: n.i(),
        line_intensity: n.i(),
        circle_radius: n.i(),
        circle_intensity: n.i(),
        flags: if animated { object_flags::ANIMATED } else { 5 },
        grass_radius: n.i(),
        default_light: n.i(),
        last_ani_time: n.i(),
        bound_r: n.f(),
        reserved: [n.next() as u8; 16],
    };
    let mesh = Mesh {
        vertices: (0..vertices)
            .map(|_| Vertex {
                x: n.f(),
                y: n.f(),
                z: n.f(),
                owner: n.i() as i16,
                hide: n.i() as i16,
            })
            .collect(),
        faces: (0..vertices * 2)
            .map(|_| Face {
                v: n.i3(),
                tu: n.i3(),
                tv: n.i3(),
                flags: n.next() as u16,
                dmask: n.next() as u16,
                distant: n.i(),
                next: n.i(),
                group: n.i(),
                reserved: [n.next() as u8; 12],
            })
            .collect(),
        texture: n.u16s(256 * 100),
    };
    let bones = vec![Bone {
        name_raw: [n.next() as u8; 32],
        x: n.f(),
        y: n.f(),
        z: n.f(),
        owner: 1,
        hide: 2,
    }];
    let animation = animated.then(|| ObjectAnimation {
        vcount_a: n.i(),
        vcount: vertices,
        kps: n.i(),
        frames_stored: 40,
        data: n
            .u16s(41 * vertices * 3)
            .into_iter()
            .map(|v| v as i16)
            .collect(),
    });
    Object {
        info,
        model: StaticModel { mesh, bones },
        sprite: n.u16s(SPRITE_SIZE * SPRITE_SIZE),
        animation,
    }
}

/// Every section present, with sounds of odd lengths so that what follows
/// them is unaligned, and parts longer than a piece.
fn sample() -> Rsc {
    let mut n = Noise(0x2545_f491);
    let ambient = |n: &mut Noise, len| Ambient {
        pcm: n.bytes(len),
        random: core::array::from_fn(|_| RandomSoundRef {
            number: n.i(),
            volume: n.i(),
            freq: n.i(),
            envir: n.next() as u16,
            flags: n.next() as u16,
        }),
        random_count: n.i(),
        volume: n.i(),
    };
    Rsc {
        fade_rgb: [n.i3(), n.i3(), n.i3()],
        trans_rgb: [n.i3(), n.i3(), n.i3()],
        textures: (0..5)
            .map(|_| n.u16s(TERRAIN_TEX_SIZE * TERRAIN_TEX_SIZE))
            .collect(),
        objects: vec![
            object(&mut n, 0, false),
            object(&mut n, 301, true),
            object(&mut n, 1200, false),
        ],
        skies: core::array::from_fn(|_| n.u16s(SKY_SIZE * SKY_SIZE)),
        sky_map: n.bytes(SKY_MAP_SIZE * SKY_MAP_SIZE),
        fogs: (0..3)
            .map(|_| Fog {
                rgb: n.i(),
                y_begin: n.f(),
                mortal: n.i(),
                transp: n.f(),
                f_limit: n.f(),
            })
            .collect(),
        random_sounds: vec![n.bytes(PIECE * 3 + 1), vec![], n.bytes(77)],
        ambients: vec![ambient(&mut n, PIECE + 33), ambient(&mut n, 0)],
        waters: (0..2)
            .map(|_| Water {
                texture_index: n.i(),
                level: n.i(),
                transp: n.f(),
                fog_rgb: n.i(),
            })
            .collect(),
    }
}

fn read_pieces(data: &[u8]) -> Result<Rsc, ReadError<()>> {
    read(data.len(), |at, out| {
        out.copy_from_slice(&data[at..at + out.len()]);
        Ok(())
    })
}

#[test]
fn pieces_give_the_whole_files_resources() {
    let want = sample();
    let data = write(&want);
    // Compared without `assert_eq!`, which would print megabytes.
    assert!(parse(&data).ok().as_ref() == Some(&want));
    let mut next = 0;
    let got = read(data.len(), |at, out| {
        assert!(!out.is_empty() && out.len() <= PIECE);
        // In order, and nothing twice.
        assert_eq!(at, next);
        next += out.len();
        out.copy_from_slice(&data[at..next]);
        Ok::<(), ()>(())
    });
    assert!(got.ok() == Some(want));
    assert_eq!(next, data.len());
}

#[test]
fn a_damaged_file_gives_the_same_error_either_way() {
    let data = write(&sample());
    let check = |data: &[u8], what: &str| {
        let whole = parse(data).err().map(|e| (e.offset, e.context, e.kind));
        let pieces = match read_pieces(data) {
            Err(ReadError::Format(e)) => Some((e.offset, e.context, e.kind)),
            _ => None,
        };
        assert!(whole.is_some(), "{what}");
        assert_eq!(whole, pieces, "{what}");
    };
    // Cut inside every section, and at the edges of a piece.
    let step = data.len() / 97;
    let edges = [PIECE - 1, PIECE, PIECE + 1, data.len() - 1];
    for len in (0..data.len()).step_by(step).chain(edges) {
        check(&data[..len], &alloc::format!("cut to {len}"));
    }
    let mut long = data.clone();
    long.push(0);
    check(&long, "one byte too many");
    let mut count = data;
    count[..4].copy_from_slice(&(-1i32).to_le_bytes());
    check(&count, "a negative count");
    let e = parse(&count).err().map(|e| e.kind);
    assert_eq!(e, Some(FormatErrorKind::BadCount(-1)));
}

#[test]
fn a_failed_read_is_reported() {
    let data = write(&sample());
    for fail_at in [0, PIECE * 4] {
        let got = read(data.len(), |at, out| {
            if at + out.len() > fail_at {
                return Err("card");
            }
            out.copy_from_slice(&data[at..at + out.len()]);
            Ok(())
        });
        assert!(matches!(got, Err(ReadError::Source("card"))));
    }
}
