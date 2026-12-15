//! PNG decoder.

use super::filter::unfilter;
use super::{
    ADAM7, ColorType, FULL, MAX_DIMENSION, PngImage, Transparency, chunks, filtered_size, pass_size,
    sample_count,
};
use crate::{Error, Samples, zlib};

/// Decoder settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DecodeOptions {
    /// Upper bound, in bytes, on both the decompressed (filtered) image data and the decoded
    /// sample buffer. Files whose header implies more are rejected with
    /// [`Error::LimitExceeded`] before any large allocation. Default: 1 GiB.
    pub max_bytes: usize,
}

impl Default for DecodeOptions {
    fn default() -> Self {
        DecodeOptions { max_bytes: 1 << 30 }
    }
}

/// Decodes a PNG file with default options. See the [module documentation](super).
pub fn decode(png: &[u8]) -> Result<PngImage, Error> {
    decode_with(png, &DecodeOptions::default())
}

/// Decodes a PNG file.
pub fn decode_with(png: &[u8], opts: &DecodeOptions) -> Result<PngImage, Error> {
    let mut it = chunks(png)?;
    let ihdr = it.next().ok_or(Error::UnexpectedEof("IHDR chunk"))??;
    if ihdr.kind != *b"IHDR" {
        return Err(Error::Png("first chunk is not IHDR"));
    }
    let h = ihdr.data;
    if h.len() != 13 {
        return Err(Error::Png("IHDR length is not 13"));
    }
    let width = u32::from_be_bytes([h[0], h[1], h[2], h[3]]);
    let height = u32::from_be_bytes([h[4], h[5], h[6], h[7]]);
    let depth = h[8];
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(Error::Png("width and height must be in 1..=2^31-1"));
    }
    let color = ColorType::from_code(h[9]).ok_or(Error::Png("invalid colour type"))?;
    if !color.allowed_bit_depths().contains(&depth) {
        return Err(Error::Png("bit depth not allowed for the colour type"));
    }
    if h[10] != 0 {
        return Err(Error::Png("unknown compression method"));
    }
    if h[11] != 0 {
        return Err(Error::Png("unknown filter method"));
    }
    let interlaced = match h[12] {
        0 => false,
        1 => true,
        _ => return Err(Error::Png("unknown interlace method")),
    };
    let max_sample = (1u32 << depth) - 1;

    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut seen_plte = false;
    let mut transparency: Option<Transparency> = None;
    let mut idat: Vec<u8> = Vec::new();
    let mut seen_idat = false;
    let mut idat_done = false;
    loop {
        let c = it.next().ok_or(Error::UnexpectedEof("IEND chunk"))??;
        if c.kind != *b"IDAT" && seen_idat {
            idat_done = true;
        }
        match &c.kind {
            b"IDAT" => {
                if idat_done {
                    return Err(Error::Png("IDAT chunks are not consecutive"));
                }
                seen_idat = true;
                idat.extend_from_slice(c.data);
            }
            b"IEND" => {
                if !c.data.is_empty() {
                    return Err(Error::Png("IEND chunk is not empty"));
                }
                break;
            }
            b"IHDR" => return Err(Error::Png("duplicate IHDR")),
            b"PLTE" => {
                if seen_plte {
                    return Err(Error::Png("duplicate PLTE"));
                }
                if seen_idat {
                    return Err(Error::Png("PLTE after IDAT"));
                }
                if transparency.is_some() {
                    return Err(Error::Png("PLTE after tRNS"));
                }
                if matches!(color, ColorType::Gray | ColorType::GrayAlpha) {
                    return Err(Error::Png("PLTE in a greyscale image"));
                }
                let n = c.data.len() / 3;
                if c.data.len() % 3 != 0 || n == 0 || n > 256 {
                    return Err(Error::Png("PLTE length must be 3 * (1..=256)"));
                }
                if color == ColorType::Indexed && n > 1 << depth {
                    return Err(Error::Png("PLTE has more entries than the bit depth can index"));
                }
                palette = c.data.chunks_exact(3).map(|e| [e[0], e[1], e[2]]).collect();
                seen_plte = true;
            }
            b"tRNS" => {
                if transparency.is_some() {
                    return Err(Error::Png("duplicate tRNS"));
                }
                if seen_idat {
                    return Err(Error::Png("tRNS after IDAT"));
                }
                let d = c.data;
                let t = match color {
                    ColorType::Gray => {
                        if d.len() != 2 {
                            return Err(Error::Png("greyscale tRNS length is not 2"));
                        }
                        Transparency::Gray(u16::from_be_bytes([d[0], d[1]]))
                    }
                    ColorType::Rgb => {
                        if d.len() != 6 {
                            return Err(Error::Png("truecolour tRNS length is not 6"));
                        }
                        Transparency::Rgb([
                            u16::from_be_bytes([d[0], d[1]]),
                            u16::from_be_bytes([d[2], d[3]]),
                            u16::from_be_bytes([d[4], d[5]]),
                        ])
                    }
                    ColorType::Indexed => {
                        if !seen_plte {
                            return Err(Error::Png("tRNS before PLTE"));
                        }
                        if d.is_empty() || d.len() > palette.len() {
                            return Err(Error::Png("palette tRNS length must be 1..=palette entries"));
                        }
                        Transparency::Palette(d.to_vec())
                    }
                    ColorType::GrayAlpha | ColorType::Rgba => {
                        return Err(Error::Png("tRNS in an image with an alpha channel"));
                    }
                };
                let in_range = match &t {
                    Transparency::Gray(g) => u32::from(*g) <= max_sample,
                    Transparency::Rgb(rgb) => rgb.iter().all(|&s| u32::from(s) <= max_sample),
                    Transparency::Palette(_) => true,
                };
                if !in_range {
                    return Err(Error::Png("tRNS value exceeds the bit depth"));
                }
                transparency = Some(t);
            }
            kind => {
                if kind[0].is_ascii_uppercase() {
                    return Err(Error::Unsupported("unknown critical chunk"));
                }
                // Unknown or uninterpreted ancillary chunk: skipped.
            }
        }
    }
    if !seen_idat {
        return Err(Error::Png("no IDAT chunk"));
    }
    if color == ColorType::Indexed && !seen_plte {
        return Err(Error::Png("indexed image without PLTE"));
    }

    // Sizes and limits.
    let expected = filtered_size(width, height, color, depth, interlaced)
        .ok_or(Error::LimitExceeded("image data size overflows usize"))?;
    let n_samples =
        sample_count(width, height, color).ok_or(Error::LimitExceeded("image size overflows usize"))?;
    let sample_bytes = n_samples.checked_mul(if depth == 16 { 2 } else { 1 });
    if expected > opts.max_bytes || sample_bytes.is_none_or(|b| b > opts.max_bytes) {
        return Err(Error::LimitExceeded("decoded image exceeds DecodeOptions::max_bytes"));
    }

    let mut filtered = Vec::new();
    match zlib::decompress_into(&idat, &mut filtered, expected, expected) {
        Ok(_) => {}
        Err(Error::LimitExceeded(_)) => {
            return Err(Error::Png("IDAT contains more image data than the image needs"));
        }
        Err(e) => return Err(e),
    }
    drop(idat);
    if filtered.len() != expected {
        return Err(Error::Png("IDAT ends before the image data is complete"));
    }

    let samples =
        reconstruct(&mut filtered, width as usize, height as usize, color, depth, interlaced, n_samples)?;
    if color == ColorType::Indexed
        && let Samples::U8(v) = &samples
        && v.iter().any(|&i| usize::from(i) >= palette.len())
    {
        return Err(Error::Png("palette index out of range"));
    }
    Ok(PngImage {
        width,
        height,
        color_type: color,
        bit_depth: depth,
        interlaced,
        palette,
        transparency,
        samples,
    })
}

/// Unfilters every pass in place and scatters the samples into full-image order.
fn reconstruct(
    filtered: &mut [u8],
    w: usize,
    h: usize,
    color: ColorType,
    depth: u8,
    interlaced: bool,
    n_samples: usize,
) -> Result<Samples, Error> {
    let ch = color.channels();
    let bits_pp = ch * usize::from(depth);
    let bpp = (bits_pp / 8).max(1);
    let mut out8 = if depth == 16 { Vec::new() } else { vec![0u8; n_samples] };
    let mut out16 = if depth == 16 { vec![0u16; n_samples] } else { Vec::new() };
    let passes: &[_] = if interlaced { &ADAM7 } else { &FULL };
    let mut offset = 0;
    for &pass in passes {
        let (pw, ph) = pass_size(w, h, pass);
        if pw == 0 || ph == 0 {
            continue;
        }
        let (x0, y0, dx, dy) = pass;
        let row_bytes = (pw * bits_pp).div_ceil(8);
        let stride = row_bytes + 1;
        let region = &mut filtered[offset..offset + stride * ph];
        offset += stride * ph;
        let zero = vec![0u8; row_bytes];
        for y in 0..ph {
            let (before, rest) = region.split_at_mut(y * stride);
            let prior: &[u8] = if y == 0 { &zero } else { &before[(y - 1) * stride + 1..] };
            let (ftype, row) = rest[..stride].split_at_mut(1);
            unfilter(ftype[0], row, prior, bpp)?;
            let row: &[u8] = row;
            let base = (y0 + y * dy) * w;
            if depth == 16 {
                for i in 0..pw {
                    let dst = (base + x0 + i * dx) * ch;
                    for c in 0..ch {
                        let k = (i * ch + c) * 2;
                        out16[dst + c] = u16::from_be_bytes([row[k], row[k + 1]]);
                    }
                }
            } else if depth == 8 {
                if dx == 1 {
                    out8[base * ch..(base + pw) * ch].copy_from_slice(row);
                } else {
                    for i in 0..pw {
                        let dst = (base + x0 + i * dx) * ch;
                        out8[dst..dst + ch].copy_from_slice(&row[i * ch..(i + 1) * ch]);
                    }
                }
            } else {
                let d = usize::from(depth);
                let mask = ((1u16 << d) - 1) as u8;
                for i in 0..pw {
                    let bit = i * d;
                    out8[base + x0 + i * dx] = (row[bit / 8] >> (8 - d - bit % 8)) & mask;
                }
            }
        }
    }
    Ok(if depth == 16 { Samples::U16(out16) } else { Samples::U8(out8) })
}
