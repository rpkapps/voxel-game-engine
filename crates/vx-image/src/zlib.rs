//! zlib wrapper (RFC 1950): 2-byte header, raw DEFLATE data, big-endian Adler-32 trailer.
//!
//! Header validation matches zlib: compression method 8, window size at most 32 KiB
//! (CINFO <= 7) and a header check (FCHECK) that makes the first two bytes a multiple of 31.
//! Preset dictionaries (FDICT) are not supported and return [`Error::Unsupported`]. As in zlib,
//! a CINFO smaller than 7 is accepted and distances up to 32 KiB are still allowed.

use crate::adler32::adler32;
use crate::deflate::Strategy;
use crate::{ChecksumKind, Error, deflate};

/// Result of [`decompress_with_limit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZlibOutput {
    /// Decompressed bytes.
    pub data: Vec<u8>,
    /// Bytes of input that belong to the zlib stream, trailer included.
    pub consumed: usize,
}

/// Compresses `data` into a zlib stream at `level` (0..=9, see [`deflate::compress`]).
pub fn compress(data: &[u8], level: u8) -> Vec<u8> {
    compress_with(data, level, Strategy::Default)
}

/// Compresses `data` into a zlib stream with an explicit [`Strategy`].
pub fn compress_with(data: &[u8], level: u8, strategy: Strategy) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 2 + 64);
    compress_into(data, level, strategy, &mut out);
    out
}

/// Appends the zlib compression of `data` to `out`.
pub fn compress_into(data: &[u8], level: u8, strategy: Strategy, out: &mut Vec<u8>) {
    let level = level.min(deflate::MAX_LEVEL);
    // FLEVEL as written by zlib: 0 = fastest, 1 = fast, 2 = default, 3 = maximum.
    let flevel: u16 = match level {
        0 | 1 => 0,
        2..=5 => 1,
        6 => 2,
        _ => 3,
    };
    let cmf: u16 = 0x78; // deflate, 32 KiB window
    let mut flg = flevel << 6;
    let rem = ((cmf << 8) | flg) % 31;
    if rem != 0 {
        flg += 31 - rem;
    }
    debug_assert_eq!(((cmf << 8) | flg) % 31, 0);
    out.push(cmf as u8);
    out.push(flg as u8);
    deflate::compress_into(data, level, strategy, out);
    out.extend_from_slice(&adler32(data).to_be_bytes());
}

/// Decompresses a complete zlib stream. Bytes after the trailer are an error (use
/// [`decompress_with_limit`] to accept them).
pub fn decompress(input: &[u8]) -> Result<Vec<u8>, Error> {
    let out = decompress_with_limit(input, usize::MAX)?;
    if out.consumed != input.len() {
        return Err(Error::Zlib("trailing data after the end of the stream"));
    }
    Ok(out.data)
}

/// Decompresses one zlib stream from the start of `input`, producing at most `max_output`
/// bytes. Trailing bytes are allowed and reported through [`ZlibOutput::consumed`].
pub fn decompress_with_limit(input: &[u8], max_output: usize) -> Result<ZlibOutput, Error> {
    let mut data = Vec::new();
    let consumed = decompress_into(input, &mut data, max_output, 0)?;
    Ok(ZlibOutput { data, consumed })
}

/// Appends the decompression of one zlib stream to `out` (pre-reserving `size_hint` bytes)
/// and returns the number of input bytes consumed.
pub fn decompress_into(
    input: &[u8],
    out: &mut Vec<u8>,
    max_output: usize,
    size_hint: usize,
) -> Result<usize, Error> {
    let header = input.get(..2).ok_or(Error::UnexpectedEof("zlib header"))?;
    let (cmf, flg) = (header[0], header[1]);
    if ((u16::from(cmf) << 8) | u16::from(flg)) % 31 != 0 {
        return Err(Error::Zlib("header check (FCHECK) failed"));
    }
    if cmf & 0x0F != 8 {
        return Err(Error::Zlib("unknown compression method"));
    }
    if cmf >> 4 > 7 {
        return Err(Error::Zlib("invalid window size"));
    }
    if flg & 0x20 != 0 {
        return Err(Error::Unsupported("zlib preset dictionary"));
    }
    let start = out.len();
    let n = deflate::decompress_into(&input[2..], out, max_output, size_hint)?;
    let end = 2 + n;
    let trailer = input.get(end..end + 4).ok_or(Error::UnexpectedEof("zlib Adler-32 trailer"))?;
    let stored = u32::from_be_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
    let computed = adler32(&out[start..]);
    if stored != computed {
        return Err(Error::ChecksumMismatch { kind: ChecksumKind::Adler32, stored, computed });
    }
    Ok(end + 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_match_zlib() {
        // zlib.compress(b'', level) from CPython: 78 01 / 78 5e / 78 9c / 78 da prefixes.
        assert_eq!(compress(b"", 1)[..2], [0x78, 0x01]);
        assert_eq!(compress(b"", 3)[..2], [0x78, 0x5E]);
        assert_eq!(compress(b"", 6), [0x78, 0x9C, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01]);
        assert_eq!(compress(b"", 9)[..2], [0x78, 0xDA]);
        assert_eq!(compress(b"", 0)[..2], [0x78, 0x01]);
    }

    #[test]
    fn round_trip_and_trailing() {
        let data: Vec<u8> = (0..100_000u32).map(|i| (i.wrapping_mul(i) >> 7) as u8).collect();
        for level in 0..=9 {
            let c = compress(&data, level);
            assert_eq!(decompress(&c).unwrap(), data);
            let mut t = c.clone();
            t.push(0);
            assert_eq!(decompress(&t), Err(Error::Zlib("trailing data after the end of the stream")));
            let o = decompress_with_limit(&t, usize::MAX).unwrap();
            assert_eq!((o.data.len(), o.consumed), (data.len(), c.len()));
        }
    }

    #[test]
    fn decodes_python_zlib_output() {
        // zlib.compress(b'hello world' * 10, 6) from CPython 3.13 with zlib 1.3.
        let c = [
            0x78, 0x9c, 0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0x28, 0xcf, 0x2f, 0xca, 0x49, 0xc9, 0xa0, 0x3d,
            0x13, 0x00, 0x72, 0xd9, 0x2b, 0x99,
        ];
        assert_eq!(decompress(&c).unwrap(), b"hello world".repeat(10));
        // zlib.compress(b'', 0): a single empty stored block.
        let stored = [0x78, 0x01, 0x01, 0x00, 0x00, 0xff, 0xff, 0x00, 0x00, 0x00, 0x01];
        assert_eq!(decompress(&stored).unwrap(), b"");
        assert_eq!(compress(b"", 0), stored);
    }

    #[test]
    fn rejects_bad_headers_and_trailers() {
        let good = compress(b"payload payload", 6);
        assert!(matches!(decompress(&good[..1]), Err(Error::UnexpectedEof(_))));
        let mut bad = good.clone();
        bad[1] ^= 1;
        assert_eq!(decompress(&bad), Err(Error::Zlib("header check (FCHECK) failed")));
        // Method 7 with a valid FCHECK.
        let cmf = 0x77u16;
        let flg = 31 - (cmf << 8) % 31;
        let mut m = good.clone();
        m[0] = cmf as u8;
        m[1] = flg as u8;
        assert_eq!(decompress(&m), Err(Error::Zlib("unknown compression method")));
        // CINFO 8 with a valid FCHECK.
        let cmf = 0x88u16;
        let flg = 31 - (cmf << 8) % 31;
        m[0] = cmf as u8;
        m[1] = flg as u8;
        assert_eq!(decompress(&m), Err(Error::Zlib("invalid window size")));
        // FDICT set.
        let cmf = 0x78u16;
        let mut flg = 0x20u16;
        let rem = ((cmf << 8) | flg) % 31;
        if rem != 0 {
            flg += 31 - rem;
        }
        m[0] = cmf as u8;
        m[1] = flg as u8;
        assert_eq!(decompress(&m), Err(Error::Unsupported("zlib preset dictionary")));
        // Corrupt Adler-32.
        let mut a = good.clone();
        let k = a.len() - 1;
        a[k] ^= 0x80;
        assert!(matches!(decompress(&a), Err(Error::ChecksumMismatch { kind: ChecksumKind::Adler32, .. })));
        // Missing trailer.
        assert!(matches!(decompress(&good[..good.len() - 2]), Err(Error::UnexpectedEof(_))));
    }
}
