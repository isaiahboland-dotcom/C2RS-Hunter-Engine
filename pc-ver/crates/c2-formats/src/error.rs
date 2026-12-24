use alloc::string::String;
use core::fmt;

/// A parse failure at a specific byte offset.
#[derive(Debug, thiserror::Error)]
#[error("{context} at offset {offset:#x}: {kind}")]
pub struct FormatError {
    /// Byte offset in the input where the problem was found.
    pub offset: usize,
    /// What was being read, e.g. `"car.face[12]"`.
    pub context: String,
    pub kind: FormatErrorKind,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FormatErrorKind {
    /// Input ended `needed` bytes early.
    UnexpectedEof { needed: usize },
    /// A count or size field holds an impossible value.
    BadCount(i64),
    /// Bytes left over after a format that should consume the whole file.
    TrailingData(usize),
    /// Malformed text input.
    Syntax(String),
}

/// Why a file that is read in pieces could not be parsed.
#[derive(Debug)]
pub enum ReadError<E> {
    /// The data is not in the expected format.
    Format(FormatError),
    /// The source could not be read.
    Source(E),
}

impl<E> From<FormatError> for ReadError<E> {
    fn from(e: FormatError) -> Self {
        Self::Format(e)
    }
}

impl fmt::Display for FormatErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof { needed } => {
                write!(f, "unexpected end of data ({needed} more bytes needed)")
            }
            Self::BadCount(n) => write!(f, "invalid count/size {n}"),
            Self::TrailingData(n) => write!(f, "{n} unexpected trailing bytes"),
            Self::Syntax(s) => write!(f, "syntax error: {s}"),
        }
    }
}
