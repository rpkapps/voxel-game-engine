//! Raw DEFLATE (RFC 1951): compressor and decompressor.
//!
//! # Compressor
//!
//! LZ77 over a 32 KiB window (distances up to 32 767). The match finder follows libdeflate's
//! layout: hash chains keyed on 4 bytes (2^15 buckets) plus a single-entry table keyed on 3
//! bytes (2^15 entries) that supplies length-3 matches, which are only used within 4096 bytes
//! (zlib's `TOO_FAR`). Parsing is greedy at levels 1-3 and lazy at levels 4-9, with zlib's
//! per-level parameters (`good`/`lazy`/`nice` lengths and chain limit). Symbols are collected
//! into blocks of at most 16 384 symbols; each block is emitted as whichever of dynamic
//! Huffman, fixed Huffman or stored is smallest, computed exactly in bits. Dynamic codes are
//! optimal length-limited prefix codes (15 bits for literal/length and distance codes, 7 bits
//! for the code-length code): a plain Huffman code when it fits the limit, otherwise
//! package-merge. Level 0 emits stored blocks only.
//!
//! [`Strategy::Rle`] (distance-1 runs only) and [`Strategy::HuffmanOnly`] (no matching) are
//! linear-time alternatives with zlib's meaning; level 0 is stored blocks for every strategy.
//!
//! The output is a deterministic function of `(input, level, strategy)`.
//!
//! # Decompressor
//!
//! Supports stored, fixed and dynamic blocks. Validation follows zlib's `inflate` exactly in
//! what it accepts and rejects (this is checked by a differential test against Python's zlib):
//! over-subscribed codes and incomplete codes are rejected, except a single 1-bit code for
//! literal/length or distance alphabets; a missing end-of-block code, more than 286
//! literal/length or 30 distance codes, invalid repeat codes, lengths/distances with invalid
//! symbols (286, 287, 30, 31), distances reaching before the start of the output, stored-block
//! length mismatches, block type 3 and truncated input are all errors. Decoding uses two-level
//! lookup tables (10-bit primary for literal/length, 8-bit for distances).
//!
//! The decompressor never panics on any input. The output buffer's capacity never grows past
//! its length on entry plus the caller's output limit (growth is geometric but capped at the
//! limit); the decode tables add a few KiB.

mod compress;
mod huffman;
mod inflate;

pub use compress::{MAX_LEVEL, Strategy};

use crate::Error;

/// Smallest match length DEFLATE can encode.
pub(crate) const MIN_MATCH: usize = 3;
/// Largest match length DEFLATE can encode.
pub(crate) const MAX_MATCH: usize = 258;

/// Base length of length codes 257..=285.
pub(crate) const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195,
    227, 258,
];
/// Extra bits of length codes 257..=285.
pub(crate) const LENGTH_EXTRA: [u8; 29] =
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
/// Base distance of distance codes 0..=29.
pub(crate) const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073,
    4097, 6145, 8193, 12289, 16385, 24577,
];
/// Extra bits of distance codes 0..=29.
pub(crate) const DIST_EXTRA: [u8; 30] =
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
/// Order in which code-length code lengths are transmitted.
pub(crate) const CL_ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// Code lengths of the fixed literal/length code (RFC 1951 3.2.6).
pub(crate) fn fixed_litlen_lengths() -> [u8; 288] {
    let mut l = [0u8; 288];
    for (i, v) in l.iter_mut().enumerate() {
        *v = match i {
            0..=143 => 8,
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        };
    }
    l
}

/// Result of [`decompress`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inflated {
    /// Decompressed bytes.
    pub data: Vec<u8>,
    /// Number of input bytes that belong to the DEFLATE stream (the byte holding the last bit of
    /// the final block counts as consumed). Bytes after this are not part of the stream.
    pub consumed: usize,
}

/// Compresses `data` into a raw DEFLATE stream at `level` (0 = stored only, 1 = fastest,
/// 9 = best ratio; values above 9 are treated as 9) with [`Strategy::Default`].
pub fn compress(data: &[u8], level: u8) -> Vec<u8> {
    compress_with(data, level, Strategy::Default)
}

/// Compresses `data` with an explicit [`Strategy`]. Level 0 always means stored blocks; for
/// [`Strategy::Rle`] and [`Strategy::HuffmanOnly`] other levels behave identically.
pub fn compress_with(data: &[u8], level: u8, strategy: Strategy) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 2 + 64);
    compress::compress_into(data, level, strategy, &mut out);
    out
}

/// Appends the raw DEFLATE compression of `data` to `out`. See [`compress_with`].
pub fn compress_into(data: &[u8], level: u8, strategy: Strategy, out: &mut Vec<u8>) {
    compress::compress_into(data, level, strategy, out);
}

/// Decompresses one raw DEFLATE stream from the start of `input`.
///
/// Bytes after the end of the stream are ignored and reported through
/// [`Inflated::consumed`]. Producing more than `max_output` bytes is an
/// [`Error::LimitExceeded`]; pass `usize::MAX` for no limit.
pub fn decompress(input: &[u8], max_output: usize) -> Result<Inflated, Error> {
    let mut data = Vec::new();
    let consumed = inflate::inflate(input, &mut data, max_output, 0)?;
    Ok(Inflated { data, consumed })
}

/// Like [`decompress`] but appends to `out` and pre-reserves `size_hint` bytes (capped by
/// `max_output` and by what the input could possibly expand to). Returns the bytes consumed.
pub fn decompress_into(
    input: &[u8],
    out: &mut Vec<u8>,
    max_output: usize,
    size_hint: usize,
) -> Result<usize, Error> {
    inflate::inflate(input, out, max_output, size_hint)
}

#[cfg(test)]
pub(crate) use compress::compress_with_segment;

#[cfg(test)]
mod tests;
