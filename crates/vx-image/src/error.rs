use std::fmt;

/// Which checksum failed to verify.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumKind {
    /// CRC-32 of a PNG chunk.
    Crc32,
    /// Adler-32 trailer of a zlib stream.
    Adler32,
}

/// Errors returned by every codec in this crate.
///
/// The `&'static str` payloads are human-readable descriptions of the exact rule that was
/// violated. They are part of the diagnostic output, not of the API contract: match on the
/// variant, not on the text.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The input ended before a complete structure was read. The payload names the structure.
    UnexpectedEof(&'static str),
    /// The DEFLATE stream is malformed.
    Deflate(&'static str),
    /// The zlib wrapper (header or trailer) is malformed.
    Zlib(&'static str),
    /// The PNG file is malformed.
    Png(&'static str),
    /// The PPM/PGM/PFM file is malformed.
    Pnm(&'static str),
    /// A stored checksum does not match the data.
    ChecksumMismatch {
        /// Which checksum.
        kind: ChecksumKind,
        /// Value stored in the file.
        stored: u32,
        /// Value computed from the data.
        computed: u32,
    },
    /// The data is well formed but uses a feature this crate does not implement.
    Unsupported(&'static str),
    /// A caller-supplied or default resource limit would be exceeded.
    LimitExceeded(&'static str),
    /// The arguments passed to an encoder are inconsistent (dimensions, data length, ...).
    InvalidInput(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnexpectedEof(what) => write!(f, "unexpected end of input while reading {what}"),
            Error::Deflate(msg) => write!(f, "invalid deflate stream: {msg}"),
            Error::Zlib(msg) => write!(f, "invalid zlib stream: {msg}"),
            Error::Png(msg) => write!(f, "invalid PNG: {msg}"),
            Error::Pnm(msg) => write!(f, "invalid PNM/PFM: {msg}"),
            Error::ChecksumMismatch { kind, stored, computed } => {
                write!(f, "{kind:?} checksum mismatch: stored {stored:#010x}, computed {computed:#010x}")
            }
            Error::Unsupported(msg) => write!(f, "unsupported: {msg}"),
            Error::LimitExceeded(msg) => write!(f, "limit exceeded: {msg}"),
            Error::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
        }
    }
}

impl std::error::Error for Error {}
