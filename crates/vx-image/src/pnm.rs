//! Binary Netpbm greymaps/pixmaps (`P5`, `P6`) and Portable FloatMaps (`Pf`, `PF`).
//!
//! # PPM / PGM (`P6` / `P5`)
//!
//! Header: magic, width, height, maxval as ASCII decimals separated by whitespace, with `#`
//! comments allowed between tokens (Netpbm rules), then exactly one whitespace byte, then the
//! raster. `maxval` is 1..=65535; samples are one byte when `maxval < 256`, else two bytes
//! big-endian. Samples above `maxval` are rejected. Only the first image of a multi-image file
//! is read; bytes after its raster are ignored. The ASCII variants (`P1`-`P3`), bitmaps (`P4`)
//! and PAM (`P7`) are not implemented.
//!
//! # PFM (`Pf` greyscale / `PF` RGB)
//!
//! Header: magic, width, height and a scale factor as whitespace-separated ASCII tokens, then
//! one whitespace byte, then `f32` samples. A negative scale means little-endian samples, a
//! positive one big-endian; its magnitude is reported in [`PfmImage::scale`] but not applied.
//! The file stores rows bottom-to-top; [`PfmImage::data`] is always top-to-bottom. The encoder
//! writes little-endian samples. Float bit patterns (NaN payloads included) are preserved
//! exactly. The non-standard 4-channel `PF4` variant is not implemented.

use crate::{Error, Samples};

/// A decoded `P5`/`P6` image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PnmImage {
    /// Width in pixels (>= 1).
    pub width: u32,
    /// Height in pixels (>= 1).
    pub height: u32,
    /// 1 (`P5`, greyscale) or 3 (`P6`, RGB).
    pub channels: u8,
    /// Maximum sample value (1..=65535).
    pub maxval: u16,
    /// Samples, row-major, top row first: [`Samples::U8`] when `maxval < 256`, else
    /// [`Samples::U16`].
    pub samples: Samples,
}

/// A decoded PFM image.
#[derive(Debug, Clone, PartialEq)]
pub struct PfmImage {
    /// Width in pixels (>= 1).
    pub width: u32,
    /// Height in pixels (>= 1).
    pub height: u32,
    /// 1 (`Pf`) or 3 (`PF`).
    pub channels: u8,
    /// Magnitude of the header scale factor (finite, > 0). Not applied to the samples.
    pub scale: f32,
    /// Samples, row-major, **top row first**, channels interleaved.
    pub data: Vec<f32>,
}

/// Header token reader shared by both formats.
struct Header<'a> {
    b: &'a [u8],
    pos: usize,
    comments: bool,
}

fn is_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C)
}

impl<'a> Header<'a> {
    /// Skips whitespace (and comments, for PNM) before a token.
    fn skip(&mut self) {
        while let Some(&c) = self.b.get(self.pos) {
            if is_ws(c) {
                self.pos += 1;
            } else if c == b'#' && self.comments {
                while let Some(&c) = self.b.get(self.pos) {
                    self.pos += 1;
                    if c == b'\n' || c == b'\r' {
                        break;
                    }
                }
            } else {
                break;
            }
        }
    }

    fn token(&mut self, what: &'static str) -> Result<&'a [u8], Error> {
        self.skip();
        let start = self.pos;
        while let Some(&c) = self.b.get(self.pos) {
            if is_ws(c) || (c == b'#' && self.comments) {
                break;
            }
            self.pos += 1;
        }
        if start == self.pos {
            return Err(Error::UnexpectedEof(what));
        }
        Ok(&self.b[start..self.pos])
    }

    fn number(&mut self, what: &'static str, max: u32) -> Result<u32, Error> {
        let t = self.token(what)?;
        if t.len() > 10 || !t.iter().all(u8::is_ascii_digit) {
            return Err(Error::Pnm("header number is not a decimal integer"));
        }
        let v = t.iter().fold(0u64, |acc, &d| acc * 10 + u64::from(d - b'0'));
        if v == 0 || v > u64::from(max) {
            return Err(Error::Pnm("header number out of range"));
        }
        Ok(v as u32)
    }

    /// Consumes the single whitespace byte that ends the header.
    fn end(&mut self) -> Result<usize, Error> {
        match self.b.get(self.pos) {
            Some(&c) if is_ws(c) => Ok(self.pos + 1),
            Some(_) => Err(Error::Pnm("header is not followed by whitespace")),
            None => Err(Error::UnexpectedEof("header terminator")),
        }
    }
}

/// Raster byte count `w * h * ch * bytes_per_sample`, or an error if it cannot be present in a
/// buffer of `available` bytes.
fn raster_len(w: u32, h: u32, ch: usize, bps: usize, available: usize) -> Result<usize, Error> {
    let n = (w as usize)
        .checked_mul(h as usize)
        .and_then(|x| x.checked_mul(ch))
        .and_then(|x| x.checked_mul(bps))
        .ok_or(Error::LimitExceeded("image size overflows usize"))?;
    if n > available {
        return Err(Error::UnexpectedEof("raster data"));
    }
    Ok(n)
}

/// Decodes a binary PGM (`P5`) or PPM (`P6`) file.
pub fn decode_pnm(bytes: &[u8]) -> Result<PnmImage, Error> {
    let magic = bytes.get(..2).ok_or(Error::UnexpectedEof("PNM magic"))?;
    let channels = match magic {
        b"P5" => 1u8,
        b"P6" => 3,
        [b'P', b'1'..=b'4' | b'7'] => {
            return Err(Error::Unsupported("only binary P5/P6 Netpbm files are supported"));
        }
        _ => return Err(Error::Pnm("bad magic")),
    };
    let mut hd = Header { b: bytes, pos: 2, comments: true };
    if !bytes.get(2).copied().is_some_and(|c| is_ws(c) || c == b'#') {
        return Err(Error::Pnm("magic is not followed by whitespace"));
    }
    let width = hd.number("width", u32::MAX)?;
    let height = hd.number("height", u32::MAX)?;
    let maxval = hd.number("maxval", 65_535)? as u16;
    let start = hd.end()?;
    let raster = &bytes[start..];
    let ch = usize::from(channels);
    let samples = if maxval < 256 {
        let n = raster_len(width, height, ch, 1, raster.len())?;
        let v = raster[..n].to_vec();
        if maxval < 255 && v.iter().any(|&s| u16::from(s) > maxval) {
            return Err(Error::Pnm("sample exceeds maxval"));
        }
        Samples::U8(v)
    } else {
        let n = raster_len(width, height, ch, 2, raster.len())?;
        let v: Vec<u16> = raster[..n].chunks_exact(2).map(|p| u16::from_be_bytes([p[0], p[1]])).collect();
        if maxval < 65_535 && v.iter().any(|&s| s > maxval) {
            return Err(Error::Pnm("sample exceeds maxval"));
        }
        Samples::U16(v)
    };
    Ok(PnmImage { width, height, channels, maxval, samples })
}

/// Encodes a [`PnmImage`] as binary `P5`/`P6`. The sample storage must match `maxval`
/// (`U8` iff `maxval < 256`) and every sample must be at most `maxval`.
pub fn encode_pnm(img: &PnmImage) -> Result<Vec<u8>, Error> {
    let magic = match img.channels {
        1 => "P5",
        3 => "P6",
        _ => return Err(Error::InvalidInput("PNM images have 1 or 3 channels")),
    };
    if img.width == 0 || img.height == 0 || img.maxval == 0 {
        return Err(Error::InvalidInput("width, height and maxval must be at least 1"));
    }
    let n = (img.width as usize)
        .checked_mul(img.height as usize)
        .and_then(|x| x.checked_mul(usize::from(img.channels)))
        .ok_or(Error::InvalidInput("image size overflows usize"))?;
    let header = format!("{magic}\n{} {}\n{}\n", img.width, img.height, img.maxval);
    let mut out = Vec::new();
    match &img.samples {
        Samples::U8(v) if img.maxval < 256 => {
            if v.len() != n {
                return Err(Error::InvalidInput("sample count does not match width * height * channels"));
            }
            if v.iter().any(|&s| u16::from(s) > img.maxval) {
                return Err(Error::InvalidInput("sample exceeds maxval"));
            }
            out.reserve(header.len() + n);
            out.extend_from_slice(header.as_bytes());
            out.extend_from_slice(v);
        }
        Samples::U16(v) if img.maxval >= 256 => {
            if v.len() != n {
                return Err(Error::InvalidInput("sample count does not match width * height * channels"));
            }
            if v.iter().any(|&s| s > img.maxval) {
                return Err(Error::InvalidInput("sample exceeds maxval"));
            }
            out.reserve(header.len() + 2 * n);
            out.extend_from_slice(header.as_bytes());
            for &s in v {
                out.extend_from_slice(&s.to_be_bytes());
            }
        }
        _ => return Err(Error::InvalidInput("use Samples::U8 when maxval < 256 and Samples::U16 otherwise")),
    }
    Ok(out)
}

/// Decodes a PFM file (`Pf` or `PF`).
pub fn decode_pfm(bytes: &[u8]) -> Result<PfmImage, Error> {
    let magic = bytes.get(..2).ok_or(Error::UnexpectedEof("PFM magic"))?;
    let channels = match magic {
        b"Pf" => 1u8,
        b"PF" => 3,
        _ => return Err(Error::Pnm("bad PFM magic")),
    };
    if !bytes.get(2).copied().is_some_and(is_ws) {
        return Err(Error::Pnm("magic is not followed by whitespace"));
    }
    let mut hd = Header { b: bytes, pos: 2, comments: false };
    let width = hd.number("width", u32::MAX)?;
    let height = hd.number("height", u32::MAX)?;
    let tok = hd.token("scale")?;
    let scale: f32 = std::str::from_utf8(tok)
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or(Error::Pnm("scale is not a number"))?;
    if !scale.is_finite() || scale == 0.0 {
        return Err(Error::Pnm("scale must be finite and nonzero"));
    }
    let little = scale < 0.0;
    let start = hd.end()?;
    let raster = &bytes[start..];
    let ch = usize::from(channels);
    let n = raster_len(width, height, ch, 4, raster.len())?;
    let row = width as usize * ch;
    let mut data = Vec::with_capacity(n / 4);
    // File rows are bottom-to-top.
    for file_row in raster[..n].chunks_exact(row * 4).rev() {
        data.extend(file_row.chunks_exact(4).map(|b| {
            let b = [b[0], b[1], b[2], b[3]];
            f32::from_bits(if little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
        }));
    }
    Ok(PfmImage { width, height, channels, scale: scale.abs(), data })
}

/// Encodes a [`PfmImage`] with little-endian samples (scale written as `-scale`).
pub fn encode_pfm(img: &PfmImage) -> Result<Vec<u8>, Error> {
    let magic = match img.channels {
        1 => "Pf",
        3 => "PF",
        _ => return Err(Error::InvalidInput("PFM images have 1 or 3 channels")),
    };
    if img.width == 0 || img.height == 0 {
        return Err(Error::InvalidInput("width and height must be at least 1"));
    }
    if !img.scale.is_finite() || img.scale <= 0.0 {
        return Err(Error::InvalidInput("PFM scale must be finite and positive"));
    }
    let row = (img.width as usize)
        .checked_mul(usize::from(img.channels))
        .ok_or(Error::InvalidInput("image size overflows usize"))?;
    if Some(img.data.len()) != row.checked_mul(img.height as usize) {
        return Err(Error::InvalidInput("sample count does not match width * height * channels"));
    }
    let header = format!("{magic}\n{} {}\n{}\n", img.width, img.height, -img.scale);
    let mut out = Vec::with_capacity(header.len() + img.data.len() * 4);
    out.extend_from_slice(header.as_bytes());
    for r in img.data.chunks_exact(row).rev() {
        for &v in r {
            out.extend_from_slice(&v.to_bits().to_le_bytes());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ppm_round_trip_8_and_16() {
        let img = PnmImage {
            width: 3,
            height: 2,
            channels: 3,
            maxval: 255,
            samples: Samples::U8((0..18).map(|i| (i * 13) as u8).collect()),
        };
        let enc = encode_pnm(&img).unwrap();
        assert!(enc.starts_with(b"P6\n3 2\n255\n"));
        assert_eq!(decode_pnm(&enc).unwrap(), img);
        let img16 = PnmImage {
            width: 2,
            height: 2,
            channels: 1,
            maxval: 1000,
            samples: Samples::U16(vec![0, 1, 999, 1000]),
        };
        let enc = encode_pnm(&img16).unwrap();
        assert_eq!(&enc[enc.len() - 8..], &[0, 0, 0, 1, 0x03, 0xE7, 0x03, 0xE8]);
        assert_eq!(decode_pnm(&enc).unwrap(), img16);
    }

    #[test]
    fn pnm_header_comments_and_whitespace() {
        let file = b"P5 # comment\n#another\r\n 2\t\n# x\n1 \n# m\n7\nab";
        // The last header byte is the single '\n' after maxval; the raster is "ab"? No: 2x1x1 = 2
        // bytes, and samples must not exceed maxval 7.
        assert_eq!(decode_pnm(file), Err(Error::Pnm("sample exceeds maxval")));
        let file = b"P5 # comment\n#another\r\n 2\t\n# x\n1 \n# m\n7\n\x03\x07trailing";
        let img = decode_pnm(file).unwrap();
        assert_eq!((img.width, img.height, img.channels, img.maxval), (2, 1, 1, 7));
        assert_eq!(img.samples, Samples::U8(vec![3, 7]));
        // Raster starting with a whitespace byte value: only one terminator byte is consumed.
        let file = b"P5\n2 1\n255\n\n\n";
        assert_eq!(decode_pnm(file).unwrap().samples, Samples::U8(vec![b'\n', b'\n']));
    }

    #[test]
    fn pnm_rejects_malformed() {
        let cases: &[&[u8]] = &[
            b"",
            b"P",
            b"P9\n1 1\n255\n\0",
            b"P6",
            b"P6\n",
            b"P6\n1",
            b"P6\n1 1",
            b"P6\n1 1\n255",
            b"P6\n1 1\n255\n\0\0",
            b"P6\n0 1\n255\n",
            b"P6\n1 1\n0\n\0\0\0",
            b"P6\n1 1\n65536\n\0\0\0",
            b"P6\n1 1\n-5\n\0\0\0",
            b"P6\n1 1\n255x\0\0\0",
            b"P6\n99999999999 1\n255\n",
            b"P6\n4294967295 4294967295\n65535\n",
            b"P61 1 255\n\0\0\0",
        ];
        for c in cases {
            assert!(decode_pnm(c).is_err(), "{:?}", String::from_utf8_lossy(c));
        }
        assert!(matches!(decode_pnm(b"P3\n1 1\n255\n0 0 0"), Err(Error::Unsupported(_))));
    }

    #[test]
    fn pnm_encoder_rejects_bad_input() {
        let mut img =
            PnmImage { width: 1, height: 1, channels: 3, maxval: 255, samples: Samples::U8(vec![0; 3]) };
        assert!(encode_pnm(&img).is_ok());
        img.channels = 2;
        assert!(encode_pnm(&img).is_err());
        img.channels = 3;
        img.maxval = 300;
        assert!(encode_pnm(&img).is_err());
        img.maxval = 10;
        img.samples = Samples::U8(vec![0, 11, 0]);
        assert!(encode_pnm(&img).is_err());
        img.samples = Samples::U8(vec![0; 4]);
        assert!(encode_pnm(&img).is_err());
    }

    #[test]
    fn pfm_round_trip_and_row_order() {
        let data: Vec<f32> =
            vec![1.0, -2.5, f32::INFINITY, 0.0, -0.0, 1e-30, f32::from_bits(0x7FC0_1234), 3.25, 7.0];
        let img = PfmImage { width: 1, height: 3, channels: 3, scale: 1.0, data: data.clone() };
        let enc = encode_pfm(&img).unwrap();
        assert!(enc.starts_with(b"PF\n1 3\n-1\n"));
        // Bottom row (index 2) is written first.
        let first = f32::from_le_bytes(enc[10..14].try_into().unwrap());
        assert_eq!(first.to_bits(), data[6].to_bits());
        let dec = decode_pfm(&enc).unwrap();
        assert_eq!(
            dec.data.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
            data.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!((dec.width, dec.height, dec.channels, dec.scale), (1, 3, 3, 1.0));
    }

    #[test]
    fn pfm_big_endian_and_malformed() {
        let mut file = b"Pf\n2 1\n2.0\n".to_vec();
        file.extend_from_slice(&1.5f32.to_be_bytes());
        file.extend_from_slice(&(-4.0f32).to_be_bytes());
        let img = decode_pfm(&file).unwrap();
        assert_eq!(img.data, vec![1.5, -4.0]);
        assert_eq!(img.scale, 2.0);
        let bad: &[&[u8]] = &[
            b"",
            b"PF",
            b"PG\n1 1\n-1\n",
            b"Pf\n1 1\n0\n\0\0\0\0",
            b"Pf\n1 1\nnan\n\0\0\0\0",
            b"Pf\n1 1\ninf\n\0\0\0\0",
            b"Pf\n1 1\nabc\n\0\0\0\0",
            b"Pf\n1 1\n-1\n\0\0\0",
            b"Pf\n1 1\n-1",
            b"Pf # c\n1 1\n-1\n\0\0\0\0",
        ];
        for c in bad {
            assert!(decode_pfm(c).is_err(), "{:?}", String::from_utf8_lossy(c));
        }
        let mut img = PfmImage { width: 1, height: 1, channels: 1, scale: 1.0, data: vec![0.5] };
        assert!(encode_pfm(&img).is_ok());
        img.scale = -1.0;
        assert!(encode_pfm(&img).is_err());
        img.scale = 1.0;
        img.channels = 4;
        assert!(encode_pfm(&img).is_err());
    }
}
