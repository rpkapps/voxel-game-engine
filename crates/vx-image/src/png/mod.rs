//! PNG encoder and decoder (ISO/IEC 15948, PNG 3rd edition data format).
//!
//! # Decoding
//!
//! [`decode`] reads every standard colour type and bit depth (greyscale 1/2/4/8/16, RGB 8/16,
//! indexed 1/2/4/8, greyscale+alpha 8/16, RGBA 8/16), non-interlaced and Adam7-interlaced.
//! Every chunk CRC is verified. The result is a [`PngImage`] holding the samples exactly as
//! stored (unscaled, palette indices not expanded); [`PngImage::to_rgba8`] and
//! [`PngImage::to_rgba16`] expand any image to RGBA, applying `PLTE` and `tRNS`.
//!
//! Rules enforced (each violation is an [`Error`], never a panic): signature; `IHDR` first with
//! length 13 and a valid colour type / bit depth / compression / filter / interlace
//! combination; dimensions 1..=2^31-1; `PLTE` placement, length and entry count; `tRNS` placement
//! and length (bits of a greyscale/truecolour key above the bit depth are masked to 0, as the
//! specification requires of decoders); consecutive `IDAT` chunks; `IEND` present and empty; unknown
//! critical chunks rejected, unknown ancillary chunks skipped; zlib stream valid, with exactly
//! the expected amount of image data; valid filter types; palette indices within the palette.
//! Bytes after `IEND` and after the end of the zlib stream inside `IDAT` are ignored.
//! Colour-management chunks (`gAMA`, `cHRM`, `sRGB`, `iCCP`) and text chunks are skipped and
//! not applied.
//!
//! # Encoding
//!
//! [`encode`] writes any valid [`PngImage`] (every colour type and bit depth, optionally
//! Adam7-interlaced); [`encode8`] and [`encode16`] take a plain 8-bit or 16-bit sample slice
//! for the non-indexed colour types. Filtering is per row: adaptive (minimum sum of absolute values over the five
//! filter types, as recommended by the PNG specification; filter None for indexed and
//! sub-byte images) or a fixed filter. Compression uses this crate's zlib with the requested
//! level and strategy; the default is run-length matching ([`DEFAULT_STRATEGY`]).

mod decode;
mod encode;
mod filter;

pub use decode::{DecodeOptions, decode, decode_with};
pub use encode::{DEFAULT_LEVEL, DEFAULT_STRATEGY, EncodeOptions, encode, encode8, encode16};
pub use filter::{FilterStrategy, FilterType};

use crate::crc32::Crc32;
use crate::{ChecksumKind, Error, Samples};

/// The 8-byte PNG file signature.
pub const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Largest width or height PNG allows.
pub const MAX_DIMENSION: u32 = (1 << 31) - 1;

/// PNG colour type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorType {
    /// Greyscale (colour type 0): 1, 2, 4, 8 or 16 bits.
    Gray,
    /// Truecolour (colour type 2): 8 or 16 bits.
    Rgb,
    /// Palette indices (colour type 3): 1, 2, 4 or 8 bits.
    Indexed,
    /// Greyscale with alpha (colour type 4): 8 or 16 bits.
    GrayAlpha,
    /// Truecolour with alpha (colour type 6): 8 or 16 bits.
    Rgba,
}

impl ColorType {
    /// Samples per pixel.
    pub const fn channels(self) -> usize {
        match self {
            ColorType::Gray | ColorType::Indexed => 1,
            ColorType::GrayAlpha => 2,
            ColorType::Rgb => 3,
            ColorType::Rgba => 4,
        }
    }

    /// The colour type code stored in `IHDR`.
    pub const fn code(self) -> u8 {
        match self {
            ColorType::Gray => 0,
            ColorType::Rgb => 2,
            ColorType::Indexed => 3,
            ColorType::GrayAlpha => 4,
            ColorType::Rgba => 6,
        }
    }

    /// Inverse of [`ColorType::code`].
    pub const fn from_code(code: u8) -> Option<ColorType> {
        match code {
            0 => Some(ColorType::Gray),
            2 => Some(ColorType::Rgb),
            3 => Some(ColorType::Indexed),
            4 => Some(ColorType::GrayAlpha),
            6 => Some(ColorType::Rgba),
            _ => None,
        }
    }

    /// Bit depths PNG allows for this colour type.
    pub const fn allowed_bit_depths(self) -> &'static [u8] {
        match self {
            ColorType::Gray => &[1, 2, 4, 8, 16],
            ColorType::Indexed => &[1, 2, 4, 8],
            _ => &[8, 16],
        }
    }
}

/// Simple transparency (`tRNS` chunk).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transparency {
    /// Greyscale images: this raw sample value is fully transparent.
    Gray(u16),
    /// Truecolour images: this raw `[r, g, b]` value is fully transparent.
    Rgb([u16; 3]),
    /// Indexed images: alpha of the first `len` palette entries (the rest are opaque).
    Palette(Vec<u8>),
}

/// A PNG image in its stored form.
///
/// `samples` holds `width * height * color_type.channels()` samples, row-major, top row first,
/// channels interleaved, always in full-image order (Adam7 is undone by the decoder and applied
/// by the encoder). Bit depths up to 8 use [`Samples::U8`] with unscaled values
/// (`0..2^bit_depth`, palette indices for [`ColorType::Indexed`]); bit depth 16 uses
/// [`Samples::U16`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngImage {
    /// Width in pixels (1..=2^31-1).
    pub width: u32,
    /// Height in pixels (1..=2^31-1).
    pub height: u32,
    /// Colour type.
    pub color_type: ColorType,
    /// Bits per sample.
    pub bit_depth: u8,
    /// Adam7 interlacing (as stored in the file / as requested for encoding).
    pub interlaced: bool,
    /// `PLTE` entries. Required for indexed images; an optional suggested palette for RGB and
    /// RGBA; must be empty for greyscale.
    pub palette: Vec<[u8; 3]>,
    /// `tRNS` contents, if any.
    pub transparency: Option<Transparency>,
    /// Sample data (see the type documentation).
    pub samples: Samples,
}

/// Checks the `IHDR`-level parameters.
pub(crate) fn validate_header(width: u32, height: u32, color: ColorType, depth: u8) -> Result<(), Error> {
    if width == 0 || height == 0 {
        return Err(Error::InvalidInput("PNG width and height must be at least 1"));
    }
    if width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(Error::InvalidInput("PNG width and height must be below 2^31"));
    }
    if !color.allowed_bit_depths().contains(&depth) {
        return Err(Error::InvalidInput("bit depth not allowed for this colour type"));
    }
    Ok(())
}

/// `width * height * channels` with overflow checking.
pub(crate) fn sample_count(width: u32, height: u32, color: ColorType) -> Option<usize> {
    (width as usize).checked_mul(height as usize)?.checked_mul(color.channels())
}

impl PngImage {
    /// Checks that the image is encodable: header parameters, sample storage type and count,
    /// sample ranges, palette and transparency consistency. Decoded images always pass.
    pub fn validate(&self) -> Result<(), Error> {
        validate_header(self.width, self.height, self.color_type, self.bit_depth)?;
        let n = sample_count(self.width, self.height, self.color_type)
            .ok_or(Error::InvalidInput("image size overflows usize"))?;
        let depth = self.bit_depth;
        let max_sample: u32 = (1u32 << depth) - 1;
        match &self.samples {
            Samples::U8(v) => {
                if depth == 16 {
                    return Err(Error::InvalidInput("16-bit images need Samples::U16"));
                }
                if v.len() != n {
                    return Err(Error::InvalidInput("sample count does not match width * height * channels"));
                }
                if depth < 8 && v.iter().any(|&s| u32::from(s) > max_sample) {
                    return Err(Error::InvalidInput("sample value exceeds the bit depth"));
                }
                if self.color_type == ColorType::Indexed
                    && v.iter().any(|&s| usize::from(s) >= self.palette.len())
                {
                    return Err(Error::InvalidInput("palette index out of range"));
                }
            }
            Samples::U16(v) => {
                if depth != 16 {
                    return Err(Error::InvalidInput("Samples::U16 requires bit depth 16"));
                }
                if v.len() != n {
                    return Err(Error::InvalidInput("sample count does not match width * height * channels"));
                }
            }
        }
        match self.color_type {
            ColorType::Indexed => {
                if self.palette.is_empty() || self.palette.len() > 256 || self.palette.len() > 1 << depth {
                    return Err(Error::InvalidInput(
                        "indexed images need 1..=min(256, 2^depth) palette entries",
                    ));
                }
            }
            ColorType::Rgb | ColorType::Rgba => {
                if self.palette.len() > 256 {
                    return Err(Error::InvalidInput("a suggested palette has at most 256 entries"));
                }
            }
            ColorType::Gray | ColorType::GrayAlpha => {
                if !self.palette.is_empty() {
                    return Err(Error::InvalidInput("greyscale images cannot have a palette"));
                }
            }
        }
        match (&self.transparency, self.color_type) {
            (None, _) => {}
            (Some(Transparency::Gray(g)), ColorType::Gray) if u32::from(*g) <= max_sample => {}
            (Some(Transparency::Rgb(c)), ColorType::Rgb) if c.iter().all(|&s| u32::from(s) <= max_sample) => {
            }
            (Some(Transparency::Palette(a)), ColorType::Indexed)
                if !a.is_empty() && a.len() <= self.palette.len() => {}
            _ => return Err(Error::InvalidInput("transparency does not fit the colour type or bit depth")),
        }
        Ok(())
    }

    /// Expands to 8-bit RGBA (`width * height * 4` bytes).
    ///
    /// Scaling: depths 1, 2 and 4 are scaled by bit replication (exactly `v * 255 / (2^d - 1)`),
    /// 16-bit samples are rounded to nearest (`(v * 255 + 32767) / 65535`). Greyscale is
    /// replicated into R, G and B. Palette indices are looked up in `palette`. Alpha comes from
    /// the alpha channel, from `tRNS` (a colour key matches on the raw stored values; palette
    /// alpha applies per entry), or is 255.
    pub fn to_rgba8(&self) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        self.expand(|r, g, b, a| out.extend_from_slice(&[r, g, b, a]), scale_to_8)?;
        Ok(out)
    }

    /// Expands to 16-bit RGBA (`width * height * 4` values). Samples of depth `d < 16` are
    /// scaled exactly by `65535 / (2^d - 1)` (bit replication); palette entries and palette
    /// alpha by 257. Otherwise as [`PngImage::to_rgba8`].
    pub fn to_rgba16(&self) -> Result<Vec<u16>, Error> {
        let mut out = Vec::new();
        self.expand(|r, g, b, a| out.extend_from_slice(&[r, g, b, a]), scale_to_16)?;
        Ok(out)
    }

    fn expand<T: Copy>(
        &self,
        mut emit: impl FnMut(T, T, T, T),
        scale: impl Fn(u16, u8) -> T,
    ) -> Result<(), Error> {
        self.validate()?;
        let d = self.bit_depth;
        let ch = self.color_type.channels();
        let max = scale(((1u32 << d) - 1) as u16, d);
        let get = |i: usize| -> u16 {
            match &self.samples {
                Samples::U8(v) => u16::from(v[i]),
                Samples::U16(v) => v[i],
            }
        };
        let pixels = self.width as usize * self.height as usize;
        for p in 0..pixels {
            let i = p * ch;
            match self.color_type {
                ColorType::Gray => {
                    let v = get(i);
                    let a = match self.transparency {
                        Some(Transparency::Gray(k)) if k == v => scale(0, d),
                        _ => max,
                    };
                    let s = scale(v, d);
                    emit(s, s, s, a);
                }
                ColorType::GrayAlpha => {
                    let s = scale(get(i), d);
                    emit(s, s, s, scale(get(i + 1), d));
                }
                ColorType::Rgb => {
                    let c = [get(i), get(i + 1), get(i + 2)];
                    let a = match self.transparency {
                        Some(Transparency::Rgb(k)) if k == c => scale(0, d),
                        _ => max,
                    };
                    emit(scale(c[0], d), scale(c[1], d), scale(c[2], d), a);
                }
                ColorType::Rgba => {
                    emit(scale(get(i), d), scale(get(i + 1), d), scale(get(i + 2), d), scale(get(i + 3), d));
                }
                ColorType::Indexed => {
                    let idx = usize::from(get(i));
                    let [r, g, b] = self.palette[idx];
                    let a = match &self.transparency {
                        Some(Transparency::Palette(t)) => t.get(idx).copied().unwrap_or(255),
                        _ => 255,
                    };
                    emit(
                        scale(u16::from(r), 8),
                        scale(u16::from(g), 8),
                        scale(u16::from(b), 8),
                        scale(u16::from(a), 8),
                    );
                }
            }
        }
        Ok(())
    }
}

/// Scales a `depth`-bit sample to 8 bits.
fn scale_to_8(v: u16, depth: u8) -> u8 {
    match depth {
        1 => (v * 255) as u8,
        2 => (v * 85) as u8,
        4 => (v * 17) as u8,
        8 => v as u8,
        _ => ((u32::from(v) * 255 + 32_767) / 65_535) as u8,
    }
}

/// Scales a `depth`-bit sample to 16 bits.
fn scale_to_16(v: u16, depth: u8) -> u16 {
    match depth {
        1 => v * 65_535,
        2 => v * 21_845,
        4 => v * 4_369,
        8 => v * 257,
        _ => v,
    }
}

/// One PNG chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunk<'a> {
    /// Chunk type, e.g. `*b"IDAT"`.
    pub kind: [u8; 4],
    /// Chunk data (CRC already verified).
    pub data: &'a [u8],
}

/// Iterator over the chunks of a PNG file; see [`chunks`].
#[derive(Debug, Clone)]
pub struct ChunkIter<'a> {
    bytes: &'a [u8],
    pos: usize,
    done: bool,
}

/// Checks the signature and returns an iterator over the chunks of `png`.
///
/// Each item is a chunk with a verified CRC, or an error (after which iteration stops).
/// Iteration also stops after `IEND` or at the end of the input.
pub fn chunks(png: &[u8]) -> Result<ChunkIter<'_>, Error> {
    let sig = png.get(..8).ok_or(Error::UnexpectedEof("PNG signature"))?;
    if sig != SIGNATURE {
        return Err(Error::Png("bad signature"));
    }
    Ok(ChunkIter { bytes: png, pos: 8, done: false })
}

impl<'a> Iterator for ChunkIter<'a> {
    type Item = Result<Chunk<'a>, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done || self.pos == self.bytes.len() {
            return None;
        }
        let r = self.read_chunk();
        match &r {
            Ok(c) if c.kind != *b"IEND" => {}
            _ => self.done = true,
        }
        Some(r)
    }
}

impl<'a> ChunkIter<'a> {
    fn read_chunk(&mut self) -> Result<Chunk<'a>, Error> {
        let b = self.bytes;
        let head = b.get(self.pos..self.pos + 8).ok_or(Error::UnexpectedEof("PNG chunk header"))?;
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]);
        if len > MAX_DIMENSION {
            return Err(Error::Png("chunk length exceeds 2^31 - 1"));
        }
        let kind = [head[4], head[5], head[6], head[7]];
        if !kind.iter().all(u8::is_ascii_alphabetic) {
            return Err(Error::Png("invalid chunk type"));
        }
        let data_start = self.pos + 8;
        let data_end = data_start.checked_add(len as usize).ok_or(Error::UnexpectedEof("PNG chunk data"))?;
        let data = b.get(data_start..data_end).ok_or(Error::UnexpectedEof("PNG chunk data"))?;
        let crc_bytes = b.get(data_end..data_end + 4).ok_or(Error::UnexpectedEof("PNG chunk CRC"))?;
        let stored = u32::from_be_bytes([crc_bytes[0], crc_bytes[1], crc_bytes[2], crc_bytes[3]]);
        let mut crc = Crc32::new();
        crc.update(&kind);
        crc.update(data);
        if crc.value() != stored {
            return Err(Error::ChecksumMismatch { kind: ChecksumKind::Crc32, stored, computed: crc.value() });
        }
        self.pos = data_end + 4;
        Ok(Chunk { kind, data })
    }
}

/// Appends a chunk (length, type, data, CRC) to `out`.
pub(crate) fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    debug_assert!(data.len() <= MAX_DIMENSION as usize);
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc = Crc32::new();
    crc.update(kind);
    crc.update(data);
    out.extend_from_slice(&crc.value().to_be_bytes());
}

/// Adam7 passes: `(x0, y0, dx, dy)`.
pub(crate) const ADAM7: [(usize, usize, usize, usize); 7] =
    [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)];
/// The single "pass" of a non-interlaced image.
pub(crate) const FULL: [(usize, usize, usize, usize); 1] = [(0, 0, 1, 1)];

/// Size of a reduced image (pass) in pixels.
pub(crate) fn pass_size(width: usize, height: usize, pass: (usize, usize, usize, usize)) -> (usize, usize) {
    let (x0, y0, dx, dy) = pass;
    (width.saturating_sub(x0).div_ceil(dx), height.saturating_sub(y0).div_ceil(dy))
}

/// Total size of the filtered (pre-zlib) image data, or `None` on overflow.
pub(crate) fn filtered_size(
    width: u32,
    height: u32,
    color: ColorType,
    depth: u8,
    interlaced: bool,
) -> Option<usize> {
    let bits_pp = color.channels() * usize::from(depth);
    let passes: &[_] = if interlaced { &ADAM7 } else { &FULL };
    let mut total = 0usize;
    for &p in passes {
        let (pw, ph) = pass_size(width as usize, height as usize, p);
        if pw == 0 || ph == 0 {
            continue;
        }
        let row = pw.checked_mul(bits_pp)?.div_ceil(8).checked_add(1)?;
        total = total.checked_add(row.checked_mul(ph)?)?;
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adam7_passes_cover_every_pixel_once() {
        for w in 1..20usize {
            for h in 1..20usize {
                let mut seen = vec![0u8; w * h];
                for &p in &ADAM7 {
                    let (pw, ph) = pass_size(w, h, p);
                    for j in 0..ph {
                        for i in 0..pw {
                            seen[(p.1 + j * p.3) * w + p.0 + i * p.2] += 1;
                        }
                    }
                }
                assert!(seen.iter().all(|&s| s == 1), "{w}x{h}");
            }
        }
    }

    #[test]
    fn scaling_is_bit_replication() {
        for d in [1u8, 2, 4, 8] {
            for v in 0..(1u16 << d) {
                // Bit replication: repeat the d-bit pattern to fill 8 / 16 bits.
                let mut r8 = 0u32;
                let mut r16 = 0u32;
                let mut filled = 0;
                while filled < 16 {
                    r16 = (r16 << d) | u32::from(v);
                    if filled < 8 {
                        r8 = (r8 << d) | u32::from(v);
                    }
                    filled += d;
                }
                assert_eq!(u32::from(scale_to_8(v, d)), r8);
                assert_eq!(u32::from(scale_to_16(v, d)), r16);
            }
        }
        assert_eq!(scale_to_8(0, 16), 0);
        assert_eq!(scale_to_8(65_535, 16), 255);
        assert_eq!(scale_to_8(128, 16), 0); // 0.498 -> 0
        assert_eq!(scale_to_8(129, 16), 1); // 0.502 -> 1
        for v in 0..=255u16 {
            assert_eq!(scale_to_8(v * 257, 16), v as u8);
        }
    }
}
