//! WAVE reader.

use crate::{Error, GUID_TAIL, SampleFormat, Samples, TAG_EXTENSIBLE, TAG_FLOAT, TAG_PCM, Wav};

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn chunk_name(id: &[u8]) -> String {
    id.iter().map(|&c| if c.is_ascii_graphic() || c == b' ' { c as char } else { '?' }).collect()
}

/// Parsed `fmt ` chunk.
struct Fmt {
    format: SampleFormat,
    channels: u16,
    sample_rate: u32,
    valid_bits: u16,
    channel_mask: u32,
    block_align: usize,
}

/// Reads a RIFF/WAVE file. See the [crate documentation](crate) for what is accepted.
///
/// Rules: the RIFF size must not exceed the file (bytes after the RIFF chunk are ignored); every
/// chunk must fit inside the RIFF chunk; exactly one `fmt ` and one `data` chunk; `fmt ` at
/// least 16 bytes (40 for `WAVE_FORMAT_EXTENSIBLE`); nonzero channels and sample rate; block
/// align equal to channels times the container size, with `sample_rate * block_align` below
/// 2^32; `data` size a whole number of frames. The stored average-bytes-per-second field is not
/// compared (writers often get it wrong). For `WAVE_FORMAT_PCM`, `wBitsPerSample` that is not a
/// multiple of 8 (e.g. 12 or 20) means that many valid bits in the next whole-byte container;
/// a valid-bits value of 0 in `WAVE_FORMAT_EXTENSIBLE` means the full container. Sizes are
/// trusted only as far as the file reaches: a RIFF or chunk size past the end of the file is
/// [`Error::Truncated`], so streaming placeholders such as `0xFFFFFFFF` are rejected.
pub fn read_wav(bytes: &[u8]) -> Result<Wav, Error> {
    if bytes.len() < 12 {
        return match bytes.get(..4) {
            Some(b"RIFF") | None => Err(Error::Truncated("file shorter than the 12-byte RIFF header".into())),
            Some(_) => Err(Error::NotWav("missing RIFF signature")),
        };
    }
    match &bytes[..4] {
        b"RIFF" => {}
        b"RF64" | b"BW64" => return Err(Error::Unsupported("RF64/BW64 files".into())),
        b"RIFX" => return Err(Error::Unsupported("big-endian RIFX files".into())),
        _ => return Err(Error::NotWav("missing RIFF signature")),
    }
    if &bytes[8..12] != b"WAVE" {
        return Err(Error::NotWav("RIFF form type is not WAVE"));
    }
    let riff_size = u32_at(bytes, 4) as usize;
    if riff_size < 4 {
        return Err(Error::Malformed(format!("RIFF size {riff_size} is smaller than the form type")));
    }
    let riff_end = riff_size.checked_add(8).filter(|&e| e <= bytes.len()).ok_or_else(|| {
        Error::Truncated(format!(
            "RIFF chunk declares {riff_size} bytes but the file holds only {}",
            bytes.len() - 8
        ))
    })?;

    let mut fmt_chunk: Option<&[u8]> = None;
    let mut data_chunk: Option<&[u8]> = None;
    let mut pos = 12;
    while pos < riff_end {
        if riff_end - pos < 8 {
            return Err(Error::Truncated(format!(
                "{} bytes at offset {pos} are too short for a chunk header",
                riff_end - pos
            )));
        }
        let id = &bytes[pos..pos + 4];
        let size = u32_at(bytes, pos + 4) as usize;
        let body = pos + 8;
        let end = body.checked_add(size).filter(|&e| e <= riff_end).ok_or_else(|| {
            Error::Truncated(format!(
                "chunk '{}' at offset {pos} declares {size} bytes but only {} remain",
                chunk_name(id),
                riff_end - body
            ))
        })?;
        match id {
            b"fmt " if fmt_chunk.is_some() => return Err(Error::Malformed("more than one fmt chunk".into())),
            b"fmt " => fmt_chunk = Some(&bytes[body..end]),
            b"data" if data_chunk.is_some() => {
                return Err(Error::Unsupported("more than one data chunk".into()));
            }
            b"data" => data_chunk = Some(&bytes[body..end]),
            _ => {} // unknown or metadata chunk: skipped
        }
        // Odd sizes are followed by a pad byte; tolerate its absence at the very end.
        pos = if size % 2 == 1 && end < riff_end { end + 1 } else { end };
    }
    let fmt = parse_fmt(fmt_chunk.ok_or_else(|| Error::Malformed("no fmt chunk".into()))?)?;
    let data = data_chunk.ok_or_else(|| Error::Malformed("no data chunk".into()))?;
    if data.len() % fmt.block_align != 0 {
        return Err(Error::Malformed(format!(
            "data chunk size {} is not a multiple of the frame size {}",
            data.len(),
            fmt.block_align
        )));
    }
    let samples = decode_samples(fmt.format, data);
    Ok(Wav {
        channels: fmt.channels,
        sample_rate: fmt.sample_rate,
        valid_bits: fmt.valid_bits,
        channel_mask: fmt.channel_mask,
        samples,
    })
}

fn parse_fmt(f: &[u8]) -> Result<Fmt, Error> {
    if f.len() < 16 {
        return Err(Error::Malformed(format!("fmt chunk is {} bytes, need at least 16", f.len())));
    }
    let tag = u16_at(f, 0);
    let channels = u16_at(f, 2);
    let sample_rate = u32_at(f, 4);
    let block_align = usize::from(u16_at(f, 12));
    let bits = u16_at(f, 14);
    if channels == 0 {
        return Err(Error::Malformed("channel count is 0".into()));
    }
    if sample_rate == 0 {
        return Err(Error::Malformed("sample rate is 0".into()));
    }
    let (is_float, container, mut valid, mask) = match tag {
        // Saturating: bits above 65528 must not overflow; they are rejected below anyway.
        TAG_PCM => (false, bits.div_ceil(8).saturating_mul(8), bits, 0),
        TAG_FLOAT => (true, bits, bits, 0),
        TAG_EXTENSIBLE => {
            if f.len() < 40 {
                return Err(Error::Malformed(format!(
                    "WAVE_FORMAT_EXTENSIBLE fmt chunk is {} bytes, need 40",
                    f.len()
                )));
            }
            let cb_size = u16_at(f, 16);
            if cb_size < 22 {
                return Err(Error::Malformed(format!("WAVE_FORMAT_EXTENSIBLE cbSize is {cb_size}, need 22")));
            }
            if f[26..40] != GUID_TAIL {
                return Err(Error::Unsupported("WAVE_FORMAT_EXTENSIBLE sub-format GUID".into()));
            }
            let is_float = match u16_at(f, 24) {
                TAG_PCM => false,
                TAG_FLOAT => true,
                other => {
                    return Err(Error::Unsupported(format!(
                        "WAVE_FORMAT_EXTENSIBLE sub-format {other:#06x}"
                    )));
                }
            };
            if !bits.is_multiple_of(8) {
                return Err(Error::Malformed(format!(
                    "extensible container size {bits} is not a whole number of bytes"
                )));
            }
            (is_float, bits, u16_at(f, 18), u32_at(f, 20))
        }
        other => return Err(Error::Unsupported(format!("format tag {other:#06x}"))),
    };
    let format = match (is_float, container) {
        (false, 8) => SampleFormat::U8,
        (false, 16) => SampleFormat::I16,
        (false, 24) => SampleFormat::I24,
        (false, 32) => SampleFormat::I32,
        (true, 32) => SampleFormat::F32,
        (true, 64) => SampleFormat::F64,
        _ => {
            return Err(Error::Unsupported(format!(
                "{} samples of {bits} bits",
                if is_float { "float" } else { "PCM" }
            )));
        }
    };
    if is_float {
        // Valid bits carry no meaning for float data.
        valid = container;
    } else if valid == 0 {
        // Some writers leave wValidBitsPerSample at 0: treat as the full container.
        valid = container;
    } else if valid > container {
        return Err(Error::Malformed(format!("valid bits {valid} exceed the container size {container}")));
    }
    let expected_align = usize::from(channels) * format.bytes();
    if block_align != expected_align {
        return Err(Error::Malformed(format!(
            "block align {block_align} does not equal channels ({channels}) x {} bytes",
            format.bytes()
        )));
    }
    if u64::from(sample_rate) * expected_align as u64 > u64::from(u32::MAX) {
        return Err(Error::Malformed(format!(
            "sample rate {sample_rate} x block align {block_align} does not fit the 32-bit byte-rate field"
        )));
    }
    Ok(Fmt { format, channels, sample_rate, valid_bits: valid, channel_mask: mask, block_align })
}

fn decode_samples(format: SampleFormat, d: &[u8]) -> Samples {
    match format {
        SampleFormat::U8 => Samples::U8(d.to_vec()),
        SampleFormat::I16 => {
            Samples::I16(d.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect())
        }
        SampleFormat::I24 => {
            Samples::I24(d.chunks_exact(3).map(|c| i32::from_le_bytes([0, c[0], c[1], c[2]]) >> 8).collect())
        }
        SampleFormat::I32 => {
            Samples::I32(d.chunks_exact(4).map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
        }
        SampleFormat::F32 => {
            Samples::F32(d.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
        }
        SampleFormat::F64 => Samples::F64(
            d.chunks_exact(8)
                .map(|c| f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
                .collect(),
        ),
    }
}
