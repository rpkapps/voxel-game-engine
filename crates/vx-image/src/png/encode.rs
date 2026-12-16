//! PNG encoder.

use super::filter::{FilterStrategy, FilterType, RowFilter};
use super::{
    ADAM7, ColorType, FULL, PngImage, SIGNATURE, Transparency, filtered_size, pass_size, sample_count,
    validate_header, write_chunk,
};
use crate::deflate::Strategy;
use crate::{Error, Samples, zlib};

/// Default zlib level for PNG encoding. With [`DEFAULT_STRATEGY`] (RLE) any level from 1 to 9
/// gives the same output; the level is still recorded in the zlib header (FLEVEL).
pub const DEFAULT_LEVEL: u8 = 6;
/// Default zlib strategy for PNG encoding: run-length matches only.
///
/// Chosen from the measurements in this crate's README: on filtered scanlines of a synthetic
/// 1280x720 RGBA8 frame, RLE is linear-time (no data-dependent hash-chain walks, so no
/// pathological slow-down on noisy images) and both faster and smaller than LZ77 levels 1-3;
/// on a noisy frame it is smaller than every LZ77 level. Use [`Strategy::Default`] with level
/// 6-9 for the smallest files on smooth content.
pub const DEFAULT_STRATEGY: Strategy = Strategy::Rle;

/// Maximum `IDAT` chunk payload written by the encoder.
const IDAT_CHUNK: usize = 1 << 20;

/// Encoder settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EncodeOptions {
    /// zlib level, 0 (stored) ..= 9 (best). Values above 9 are treated as 9.
    pub level: u8,
    /// zlib match-finding strategy (see [`Strategy`]).
    pub strategy: Strategy,
    /// Row filter selection.
    pub filter: FilterStrategy,
}

impl Default for EncodeOptions {
    fn default() -> Self {
        EncodeOptions { level: DEFAULT_LEVEL, strategy: DEFAULT_STRATEGY, filter: FilterStrategy::Adaptive }
    }
}

/// Borrowed sample data.
#[derive(Clone, Copy)]
enum SampleRef<'a> {
    U8(&'a [u8]),
    U16(&'a [u16]),
}

/// Everything the encoder needs, borrowed.
struct View<'a> {
    width: u32,
    height: u32,
    color: ColorType,
    depth: u8,
    interlaced: bool,
    palette: &'a [[u8; 3]],
    transparency: Option<&'a Transparency>,
    samples: SampleRef<'a>,
}

/// Encodes a [`PngImage`] (any colour type and bit depth, interlaced or not). The image is
/// checked with [`PngImage::validate`] first.
pub fn encode(img: &PngImage, opts: &EncodeOptions) -> Result<Vec<u8>, Error> {
    img.validate()?;
    let samples = match &img.samples {
        Samples::U8(v) => SampleRef::U8(v),
        Samples::U16(v) => SampleRef::U16(v),
    };
    encode_view(
        &View {
            width: img.width,
            height: img.height,
            color: img.color_type,
            depth: img.bit_depth,
            interlaced: img.interlaced,
            palette: &img.palette,
            transparency: img.transparency.as_ref(),
            samples,
        },
        opts,
    )
}

/// Encodes 8-bit samples (`width * height * channels` bytes, row-major, channels interleaved)
/// as a non-interlaced PNG. `color` must not be [`ColorType::Indexed`] (use [`encode`]).
pub fn encode8(
    width: u32,
    height: u32,
    color: ColorType,
    data: &[u8],
    opts: &EncodeOptions,
) -> Result<Vec<u8>, Error> {
    check_plain(width, height, color, 8, data.len())?;
    encode_view(
        &View {
            width,
            height,
            color,
            depth: 8,
            interlaced: false,
            palette: &[],
            transparency: None,
            samples: SampleRef::U8(data),
        },
        opts,
    )
}

/// Encodes 16-bit samples as a non-interlaced PNG; see [`encode8`].
pub fn encode16(
    width: u32,
    height: u32,
    color: ColorType,
    data: &[u16],
    opts: &EncodeOptions,
) -> Result<Vec<u8>, Error> {
    check_plain(width, height, color, 16, data.len())?;
    encode_view(
        &View {
            width,
            height,
            color,
            depth: 16,
            interlaced: false,
            palette: &[],
            transparency: None,
            samples: SampleRef::U16(data),
        },
        opts,
    )
}

fn check_plain(width: u32, height: u32, color: ColorType, depth: u8, len: usize) -> Result<(), Error> {
    if color == ColorType::Indexed {
        return Err(Error::InvalidInput("indexed images need a palette: use png::encode"));
    }
    validate_header(width, height, color, depth)?;
    let n = sample_count(width, height, color).ok_or(Error::InvalidInput("image size overflows usize"))?;
    if n != len {
        return Err(Error::InvalidInput("sample count does not match width * height * channels"));
    }
    Ok(())
}

fn encode_view(v: &View<'_>, opts: &EncodeOptions) -> Result<Vec<u8>, Error> {
    let filtered = filter_image(v, opts.filter)?;
    let z = zlib::compress_with(&filtered, opts.level, opts.strategy);
    drop(filtered);

    let mut out = Vec::with_capacity(z.len() + 1024);
    out.extend_from_slice(&SIGNATURE);
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&v.width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&v.height.to_be_bytes());
    ihdr[8] = v.depth;
    ihdr[9] = v.color.code();
    ihdr[12] = u8::from(v.interlaced);
    write_chunk(&mut out, b"IHDR", &ihdr);
    if !v.palette.is_empty() {
        let plte: Vec<u8> = v.palette.iter().flatten().copied().collect();
        write_chunk(&mut out, b"PLTE", &plte);
    }
    match v.transparency {
        None => {}
        Some(Transparency::Gray(g)) => write_chunk(&mut out, b"tRNS", &g.to_be_bytes()),
        Some(Transparency::Rgb(c)) => {
            let b: Vec<u8> = c.iter().flat_map(|s| s.to_be_bytes()).collect();
            write_chunk(&mut out, b"tRNS", &b);
        }
        Some(Transparency::Palette(a)) => write_chunk(&mut out, b"tRNS", a),
    }
    for c in z.chunks(IDAT_CHUNK) {
        write_chunk(&mut out, b"IDAT", c);
    }
    write_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

/// Produces the filtered scanlines of all passes (the zlib input).
fn filter_image(v: &View<'_>, strategy: FilterStrategy) -> Result<Vec<u8>, Error> {
    let total = filtered_size(v.width, v.height, v.color, v.depth, v.interlaced)
        .ok_or(Error::LimitExceeded("filtered image size overflows usize"))?;
    let ch = v.color.channels();
    let bits_pp = ch * usize::from(v.depth);
    let bpp = (bits_pp / 8).max(1);
    let strategy = match strategy {
        FilterStrategy::Adaptive if v.depth < 8 || v.color == ColorType::Indexed => {
            FilterStrategy::Fixed(FilterType::None)
        }
        s => s,
    };
    let mut filter = RowFilter::new(strategy, bpp);
    let mut out = Vec::with_capacity(total);
    let (w, h) = (v.width as usize, v.height as usize);
    let passes: &[_] = if v.interlaced { &ADAM7 } else { &FULL };
    for &pass in passes {
        let (pw, ph) = pass_size(w, h, pass);
        if pw == 0 || ph == 0 {
            continue;
        }
        let row_bytes = (pw * bits_pp).div_ceil(8);
        match v.samples {
            SampleRef::U8(data) if !v.interlaced && v.depth == 8 => {
                // Rows are the input bytes themselves.
                let zero = vec![0u8; row_bytes];
                let mut prior: &[u8] = &zero;
                for row in data.chunks_exact(row_bytes) {
                    filter.filter_row(row, prior, &mut out);
                    prior = row;
                }
            }
            _ => {
                let mut prior = vec![0u8; row_bytes];
                let mut cur = vec![0u8; row_bytes];
                for y in 0..ph {
                    pack_row(v, pass, pw, y, &mut cur);
                    filter.filter_row(&cur, &prior, &mut out);
                    std::mem::swap(&mut cur, &mut prior);
                }
            }
        }
    }
    debug_assert_eq!(out.len(), total);
    Ok(out)
}

/// Packs row `y` of `pass` into PNG byte layout (big-endian 16-bit, MSB-first sub-byte).
fn pack_row(v: &View<'_>, pass: (usize, usize, usize, usize), pw: usize, y: usize, out: &mut [u8]) {
    let (x0, y0, dx, dy) = pass;
    let ch = v.color.channels();
    let w = v.width as usize;
    let row_start = (y0 + y * dy) * w;
    match v.samples {
        SampleRef::U16(data) => {
            for i in 0..pw {
                let src = (row_start + x0 + i * dx) * ch;
                for c in 0..ch {
                    out[(i * ch + c) * 2..(i * ch + c) * 2 + 2].copy_from_slice(&data[src + c].to_be_bytes());
                }
            }
        }
        SampleRef::U8(data) if v.depth == 8 => {
            for i in 0..pw {
                let src = (row_start + x0 + i * dx) * ch;
                out[i * ch..(i + 1) * ch].copy_from_slice(&data[src..src + ch]);
            }
        }
        SampleRef::U8(data) => {
            // Sub-byte depths only occur with one channel.
            let d = usize::from(v.depth);
            out.fill(0);
            for i in 0..pw {
                let s = data[row_start + x0 + i * dx];
                let bit = i * d;
                out[bit / 8] |= s << (8 - d - bit % 8);
            }
        }
    }
}
