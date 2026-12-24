//! `.MAP` area terrain: fixed 1024x1024 grids.
//! Loaded by `Resources.cpp: LoadResources` ("Load MAPs file").

use crate::error::{FormatError, FormatErrorKind};
use crate::reader::WriteLe;
use alloc::{vec, vec::Vec};
use core::convert::Infallible;

pub const MAP_SIZE: usize = 1024;
pub const CELLS: usize = MAP_SIZE * MAP_SIZE;
pub const HALF_SIZE: usize = 512;
pub const HALF_CELLS: usize = HALF_SIZE * HALF_SIZE;

/// A cell with no object. The `.MAP` stores 255; in memory object indices
/// are 16-bit so an area's side file ([`crate::obx`]) can name more models.
pub const NO_OBJECT: u16 = u16::MAX;
/// The landing marker (`.MAP` 254): a landing spot, not a model.
pub const LANDING: u16 = u16::MAX - 1;
/// Highest object index a `.MAP` can store (254 and 255 are the markers).
pub const MAX_MAP_OBJECT: u16 = 253;

fn object_from_byte(b: u8) -> u16 {
    match b {
        255 => NO_OBJECT,
        254 => LANDING,
        n => u16::from(n),
    }
}

/// An object as a `.MAP` byte; an index past [`MAX_MAP_OBJECT`] has no
/// byte and is written as no object (the side file holds those).
pub fn object_to_byte(o: u16) -> u8 {
    match o {
        NO_OBJECT => 255,
        LANDING => 254,
        n if n <= MAX_MAP_OBJECT => n as u8,
        _ => 255,
    }
}

/// `.MAP` object bytes as in-memory indices.
pub fn objects_from_bytes(raw: &[u8]) -> Vec<u16> {
    raw.iter().copied().map(object_from_byte).collect()
}
/// Total size of a `.MAP` file in bytes.
pub const FILE_SIZE: usize = CELLS * 13 + HALF_CELLS * 2;

/// All grids are row-major (`[y][x]` in the original).
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    /// `HMap`: terrain height, scaled by `ctHScale` (64) in-engine.
    pub height: Vec<u8>,
    /// `TMap1`: texture index per cell.
    pub texture1: Vec<u16>,
    /// `TMap2`: secondary texture index per cell.
    pub texture2: Vec<u16>,
    /// `OMap`: object (RSC model) index per cell, [`NO_OBJECT`] none,
    /// [`LANDING`] a landing spot.
    pub objects: Vec<u16>,
    /// `FMap`: per-cell flags.
    pub flags: Vec<u16>,
    /// `LMap`: light maps indexed by time of day (`OptDayNight`: 0 the menu's dawn, 1 day, 2 night).
    pub light: [Vec<u8>; 3],
    /// `WMap`: water index per cell.
    pub water: Vec<u8>,
    /// `HMapO`: object height map.
    pub object_height: Vec<u8>,
    /// `FogsMap` (512x512): fog zone index.
    pub fogs: Vec<u8>,
    /// `AmbMap` (512x512): ambient sound zone index.
    pub ambient: Vec<u8>,
}

/// A fingerprint of a map's terrain, as it is in the file: FNV-1a over a
/// sample of its height grid (every 61st cell) and its length. A trophy
/// room's own layout (`TROPHY.SPOT`) names the map it was made for, so a
/// mod that replaces the map leaves the old layout unused.
pub fn height_mark(height: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: u8| {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    };
    for b in (height.len() as u64).to_le_bytes() {
        eat(b);
    }
    for &b in height.iter().step_by(61) {
        eat(b);
    }
    h
}

pub fn parse(data: &[u8]) -> Result<Map, FormatError> {
    parse_lean(data, None)
}

/// Like [`parse`], but with `Some(light)` only that light map is kept and
/// `texture2` is skipped (left empty): what a renderer that draws one time
/// of day needs, for about 30% less memory.
pub fn parse_lean(data: &[u8], light: Option<usize>) -> Result<Map, FormatError> {
    let from_slice = |at: usize, out: &mut [u8]| {
        // `read_lean` only asks for ranges inside the length it was given.
        out.copy_from_slice(&data[at..at + out.len()]);
        Ok::<(), Infallible>(())
    };
    read_lean(data.len(), light, from_slice).map_err(|e| match e {
        ReadError::Format(e) => e,
        ReadError::Source(never) => match never {},
    })
}

/// The most [`read_lean`] asks its source for at once.
pub const PIECE: usize = 64 * 1024;

/// Why [`read_lean`] failed.
#[derive(Debug)]
pub enum ReadError<E> {
    /// The data is not a `.MAP`.
    Format(FormatError),
    /// The source could not be read.
    Source(E),
}

/// [`parse_lean`] for a `.MAP` of `len` bytes that is not in memory:
/// `read(offset, out)` fills `out` from `offset`, at most [`PIECE`] bytes at
/// a time. No buffer of the file's size is needed: the largest allocation is
/// one grid of [`CELLS`] `u16`s. Skipped grids are not read.
pub fn read_lean<E>(
    len: usize,
    light: Option<usize>,
    read: impl FnMut(usize, &mut [u8]) -> Result<(), E>,
) -> Result<Map, ReadError<E>> {
    let mut p = Pieces {
        len,
        pos: 0,
        read,
        scratch: Vec::new(),
    };
    let keep = |i: usize| light.is_none_or(|l| l == i);
    let height = p.bytes(CELLS, "map.hmap")?;
    let texture1 = p.u16s("map.tmap1")?;
    let texture2 = if light.is_none() {
        p.u16s("map.tmap2")?
    } else {
        p.take(CELLS * 2, "map.tmap2")?;
        Vec::new()
    };
    let objects = p.objects("map.omap")?;
    let flags = p.u16s("map.fmap")?;
    // The last grid that needs decoding; freed before the rest are read.
    p.scratch = Vec::new();
    let mut lights: [Vec<u8>; 3] = Default::default();
    for (i, (l, c)) in lights
        .iter_mut()
        .zip(["map.lmap.day", "map.lmap.dusk", "map.lmap.night"])
        .enumerate()
    {
        if keep(i) {
            *l = p.bytes(CELLS, c)?;
        } else {
            p.take(CELLS, c)?;
        }
    }
    let map = Map {
        height,
        texture1,
        texture2,
        objects,
        flags,
        light: lights,
        water: p.bytes(CELLS, "map.wmap")?,
        object_height: p.bytes(CELLS, "map.hmapo")?,
        fogs: p.bytes(HALF_CELLS, "map.fogsmap")?,
        ambient: p.bytes(HALF_CELLS, "map.ambmap")?,
    };
    match p.len - p.pos {
        0 => Ok(map),
        n => Err(p.error("map", FormatErrorKind::TrailingData(n))),
    }
}

/// [`read_lean`]'s position in its source.
struct Pieces<F> {
    len: usize,
    pos: usize,
    read: F,
    /// Raw bytes of a grid that is decoded as it is read.
    scratch: Vec<u8>,
}

impl<F> Pieces<F> {
    fn error<E>(&self, context: &str, kind: FormatErrorKind) -> ReadError<E> {
        ReadError::Format(FormatError {
            offset: self.pos,
            context: context.into(),
            kind,
        })
    }

    /// Claims the next `n` bytes, returning where they start.
    fn take<E>(&mut self, n: usize, context: &str) -> Result<usize, ReadError<E>> {
        let remaining = self.len - self.pos;
        if remaining < n {
            let needed = n - remaining;
            return Err(self.error(context, FormatErrorKind::UnexpectedEof { needed }));
        }
        let at = self.pos;
        self.pos += n;
        Ok(at)
    }

    /// A byte grid, read straight into place.
    fn bytes<E>(&mut self, n: usize, context: &str) -> Result<Vec<u8>, ReadError<E>>
    where
        F: FnMut(usize, &mut [u8]) -> Result<(), E>,
    {
        let at = self.take(n, context)?;
        let mut out = vec![0; n];
        for (i, piece) in out.chunks_mut(PIECE).enumerate() {
            (self.read)(at + i * PIECE, piece).map_err(ReadError::Source)?;
        }
        Ok(out)
    }

    /// Reads `n` bytes through the scratch buffer, a piece at a time.
    fn each_piece<E>(
        &mut self,
        n: usize,
        context: &str,
        mut decode: impl FnMut(&[u8]),
    ) -> Result<(), ReadError<E>>
    where
        F: FnMut(usize, &mut [u8]) -> Result<(), E>,
    {
        let at = self.take(n, context)?;
        self.scratch.resize(PIECE, 0);
        for from in (0..n).step_by(PIECE) {
            let piece = &mut self.scratch[..PIECE.min(n - from)];
            (self.read)(at + from, piece).map_err(ReadError::Source)?;
            decode(piece);
        }
        Ok(())
    }

    /// A grid of [`CELLS`] little-endian `u16`s.
    fn u16s<E>(&mut self, context: &str) -> Result<Vec<u16>, ReadError<E>>
    where
        F: FnMut(usize, &mut [u8]) -> Result<(), E>,
    {
        let mut out = Vec::with_capacity(CELLS);
        // `PIECE` is even, so no value straddles two pieces.
        self.each_piece(CELLS * 2, context, |piece| {
            let pairs = piece.as_chunks::<2>().0;
            out.extend(pairs.iter().map(|&c| u16::from_le_bytes(c)));
        })?;
        Ok(out)
    }

    /// The object grid ([`objects_from_bytes`]).
    fn objects<E>(&mut self, context: &str) -> Result<Vec<u16>, ReadError<E>>
    where
        F: FnMut(usize, &mut [u8]) -> Result<(), E>,
    {
        let mut out = Vec::with_capacity(CELLS);
        self.each_piece(CELLS, context, |piece| {
            out.extend(piece.iter().copied().map(object_from_byte));
        })?;
        Ok(out)
    }
}

pub fn write(m: &Map) -> Vec<u8> {
    let mut w = Vec::with_capacity(FILE_SIZE);
    w.extend_from_slice(&m.height);
    w.put_u16s(&m.texture1);
    w.put_u16s(&m.texture2);
    w.extend(m.objects.iter().copied().map(object_to_byte));
    w.put_u16s(&m.flags);
    for l in &m.light {
        w.extend_from_slice(l);
    }
    w.extend_from_slice(&m.water);
    w.extend_from_slice(&m.object_height);
    w.extend_from_slice(&m.fogs);
    w.extend_from_slice(&m.ambient);
    w
}

#[cfg(test)]
#[path = "map_tests.rs"]
mod tests;
