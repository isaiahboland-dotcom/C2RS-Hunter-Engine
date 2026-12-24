//! Little-endian cursors, over a byte slice ([`Reader`]) or a file read in
//! pieces ([`Stream`]), plus the matching writer helpers.

use crate::error::{FormatError, FormatErrorKind, ReadError};
use alloc::{string::String, vec, vec::Vec};

/// The most a file that is read in pieces is asked for at once.
pub const PIECE: usize = 64 * 1024;

/// Parsing calls shared by both cursors, so a format has one parser whether
/// or not its file is in memory.
pub(crate) trait Cursor {
    type Error: From<FormatError>;

    fn pos(&self) -> usize;

    fn remaining(&self) -> usize;

    /// The next `n` bytes. The caller has checked that `n` is at most
    /// [`PIECE`] and at most [`Cursor::remaining`].
    fn piece(&mut self, n: usize) -> Result<&[u8], Self::Error>;

    fn err(&self, context: impl Into<String>, kind: FormatErrorKind) -> FormatError {
        FormatError {
            offset: self.pos(),
            context: context.into(),
            kind,
        }
    }

    /// Fails, without moving, if fewer than `n` bytes are left.
    fn need(&self, n: usize, ctx: &str) -> Result<(), FormatError> {
        match n.checked_sub(self.remaining()) {
            None | Some(0) => Ok(()),
            Some(needed) => Err(self.err(ctx, FormatErrorKind::UnexpectedEof { needed })),
        }
    }

    fn array<const N: usize>(&mut self, ctx: &str) -> Result<[u8; N], Self::Error> {
        self.need(N, ctx)?;
        let mut out = [0u8; N];
        out.copy_from_slice(self.piece(N)?);
        Ok(out)
    }

    fn u16(&mut self, ctx: &str) -> Result<u16, Self::Error> {
        Ok(u16::from_le_bytes(self.array(ctx)?))
    }

    fn i16(&mut self, ctx: &str) -> Result<i16, Self::Error> {
        Ok(i16::from_le_bytes(self.array(ctx)?))
    }

    fn i32(&mut self, ctx: &str) -> Result<i32, Self::Error> {
        Ok(i32::from_le_bytes(self.array(ctx)?))
    }

    fn f32(&mut self, ctx: &str) -> Result<f32, Self::Error> {
        Ok(f32::from_le_bytes(self.array(ctx)?))
    }

    /// Reads a non-negative `i32` count, rejecting values above `max`.
    fn count(&mut self, max: usize, ctx: &str) -> Result<usize, Self::Error> {
        let start = self.pos();
        let n = self.i32(ctx)?;
        match usize::try_from(n) {
            Ok(n) if n <= max => Ok(n),
            _ => Err(FormatError {
                offset: start,
                context: ctx.into(),
                kind: FormatErrorKind::BadCount(n.into()),
            }
            .into()),
        }
    }

    /// Reads a count of records of `elem_size` bytes each, rejecting counts
    /// the remaining input could not possibly hold. This bounds allocations
    /// by the input size instead of by arbitrary engine limits.
    fn count_of(&mut self, elem_size: usize, ctx: &str) -> Result<usize, Self::Error> {
        let max = self.remaining().saturating_sub(4) / elem_size.max(1);
        self.count(max, ctx)
    }

    /// Passes the next `n` bytes to `take`, a piece at a time. Every piece
    /// but the last is [`PIECE`] bytes, an even number.
    fn each_piece(&mut self, n: usize, mut take: impl FnMut(&[u8])) -> Result<(), Self::Error> {
        let mut left = n;
        while left > 0 {
            let piece = self.piece(left.min(PIECE))?;
            left -= piece.len();
            take(piece);
        }
        Ok(())
    }

    /// Reads `n` bytes into a buffer of their own.
    fn byte_vec(&mut self, n: usize, ctx: &str) -> Result<Vec<u8>, Self::Error> {
        self.need(n, ctx)?;
        let mut out = Vec::with_capacity(n);
        self.each_piece(n, |piece| out.extend_from_slice(piece))?;
        Ok(out)
    }

    /// Reads `n` two-byte values.
    fn pair_vec<T>(
        &mut self,
        n: usize,
        ctx: &str,
        value: impl Fn([u8; 2]) -> T,
    ) -> Result<Vec<T>, Self::Error> {
        let bytes = n
            .checked_mul(2)
            .ok_or_else(|| self.err(ctx, FormatErrorKind::BadCount(n as i64)))?;
        self.need(bytes, ctx)?;
        let mut out = Vec::with_capacity(n);
        self.each_piece(bytes, |piece| {
            out.extend(piece.as_chunks::<2>().0.iter().map(|&c| value(c)));
        })?;
        Ok(out)
    }

    /// Reads `n` little-endian `u16`s.
    fn u16_vec(&mut self, n: usize, ctx: &str) -> Result<Vec<u16>, Self::Error> {
        self.pair_vec(n, ctx, u16::from_le_bytes)
    }

    /// Reads `n` little-endian `i16`s.
    fn i16_vec(&mut self, n: usize, ctx: &str) -> Result<Vec<i16>, Self::Error> {
        self.pair_vec(n, ctx, i16::from_le_bytes)
    }

    fn finish(&self, ctx: &str) -> Result<(), FormatError> {
        match self.remaining() {
            0 => Ok(()),
            n => Err(self.err(ctx, FormatErrorKind::TrailingData(n))),
        }
    }
}

/// A cursor over data that is in memory.
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// The next `n` bytes, however many, borrowed from the data.
    pub fn bytes(&mut self, n: usize, ctx: &str) -> Result<&'a [u8], FormatError> {
        self.need(n, ctx)?;
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
}

impl Cursor for Reader<'_> {
    type Error = FormatError;

    fn pos(&self) -> usize {
        self.pos
    }

    fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    fn piece(&mut self, n: usize) -> Result<&[u8], FormatError> {
        self.bytes(n, "piece")
    }
}

/// A cursor over a file of `len` bytes that is not in memory:
/// `read(offset, out)` fills `out` from `offset`. Holds one buffer of at
/// most [`PIECE`] bytes, so small fields do not each cost a read.
pub(crate) struct Stream<F> {
    len: usize,
    pos: usize,
    read: F,
    buf: Vec<u8>,
    /// The bytes read but not yet taken: `buf[start..end]`, from `pos` on.
    start: usize,
    end: usize,
}

impl<F> Stream<F> {
    pub fn new(len: usize, read: F) -> Self {
        Self {
            len,
            pos: 0,
            read,
            buf: vec![0; len.min(PIECE)],
            start: 0,
            end: 0,
        }
    }
}

impl<E, F: FnMut(usize, &mut [u8]) -> Result<(), E>> Cursor for Stream<F> {
    type Error = ReadError<E>;

    fn pos(&self) -> usize {
        self.pos
    }

    fn remaining(&self) -> usize {
        self.len - self.pos
    }

    fn piece(&mut self, n: usize) -> Result<&[u8], ReadError<E>> {
        let held = self.end - self.start;
        if held < n {
            self.buf.copy_within(self.start..self.end, 0);
            let full = self.buf.len().min(self.remaining());
            (self.start, self.end) = (0, held);
            (self.read)(self.pos + held, &mut self.buf[held..full]).map_err(ReadError::Source)?;
            self.end = full;
        }
        let from = self.start;
        self.start += n;
        self.pos += n;
        Ok(&self.buf[from..self.start])
    }
}

pub(crate) trait WriteLe {
    fn put_i32(&mut self, v: i32);
    fn put_f32(&mut self, v: f32);
    fn put_u16s(&mut self, v: &[u16]);
    fn put_i16s(&mut self, v: &[i16]);
    /// Writes a count field. Counts come from `Vec` lengths that were read
    /// from (or validated against) an `i32`, so saturation never triggers in
    /// practice.
    fn put_len(&mut self, n: usize) {
        self.put_i32(i32::try_from(n).unwrap_or(i32::MAX));
    }
}

impl WriteLe for Vec<u8> {
    fn put_i32(&mut self, v: i32) {
        self.extend_from_slice(&v.to_le_bytes());
    }
    fn put_f32(&mut self, v: f32) {
        self.extend_from_slice(&v.to_le_bytes());
    }
    fn put_u16s(&mut self, v: &[u16]) {
        self.reserve(v.len() * 2);
        for x in v {
            self.extend_from_slice(&x.to_le_bytes());
        }
    }
    fn put_i16s(&mut self, v: &[i16]) {
        self.reserve(v.len() * 2);
        for x in v {
            self.extend_from_slice(&x.to_le_bytes());
        }
    }
}

/// Returns the bytes of a fixed-size, NUL-padded name up to the first NUL.
pub(crate) fn c_str(raw: &[u8]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).into_owned()
}
