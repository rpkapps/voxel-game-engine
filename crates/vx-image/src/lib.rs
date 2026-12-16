//! Image codecs written from scratch, std only: PNG (with an own DEFLATE/zlib implementation),
//! PPM (binary `P5`/`P6`) and PFM (float).
//!
//! Module map:
//!
//! - [`crc32`] and [`adler32`]: the two checksums used by PNG and zlib.
//! - [`deflate`]: raw DEFLATE (RFC 1951) compressor and decompressor.
//! - [`zlib`]: the zlib wrapper (RFC 1950) around [`deflate`].
//! - [`png`]: PNG encoder and decoder (all colour types and bit depths, Adam7 included).
//! - [`pnm`]: binary PPM/PGM (`P6`/`P5`) and PFM (`PF`/`Pf`) reading and writing.
//!
//! All decoders treat their input as hostile: malformed data returns an [`Error`], never a
//! panic, and allocations are bounded by the input size or by an explicit limit.
//!
//! The crate contains no `unsafe` code.
#![forbid(unsafe_code)]

pub mod adler32;
pub mod crc32;
pub mod deflate;
mod error;
pub mod png;
pub mod pnm;
pub mod zlib;

pub use error::{ChecksumKind, Error};

/// Pixel sample storage shared by the PNG and PNM codecs.
///
/// Samples are stored row-major, top row first, with the channels of one pixel interleaved.
/// `U8` holds one sample per byte (also used for PNG bit depths 1, 2 and 4, unscaled), `U16`
/// holds one 16-bit sample per element in native integer form (no byte-order concerns).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Samples {
    /// Samples of at most 8 bits.
    U8(Vec<u8>),
    /// 16-bit samples.
    U16(Vec<u16>),
}

impl Samples {
    /// Number of samples stored.
    pub fn len(&self) -> usize {
        match self {
            Samples::U8(v) => v.len(),
            Samples::U16(v) => v.len(),
        }
    }

    /// `true` if no samples are stored.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
