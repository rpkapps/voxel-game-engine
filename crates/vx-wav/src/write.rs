//! WAVE writer.

use crate::{Error, GUID_TAIL, Samples, TAG_EXTENSIBLE, TAG_FLOAT, TAG_PCM, Wav};

/// When to write a `WAVE_FORMAT_EXTENSIBLE` header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Extensible {
    /// As Microsoft's WAVEFORMATEXTENSIBLE documentation requires: when there are more than 2
    /// channels, more than 16 bits per sample (float included), valid bits below the container
    /// size, or a nonzero channel mask. Otherwise a plain PCM / IEEE-float header.
    #[default]
    Auto,
    /// Always write `WAVE_FORMAT_EXTENSIBLE`.
    Always,
    /// Never write it (for old readers). Fails if `valid_bits` is below the container size or
    /// a channel mask is set, since the plain header cannot express them. Multichannel and
    /// 24/32-bit data are still written, as many tools do, though the documentation asks for
    /// the extensible header there.
    Never,
}

/// Writer settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct WriteOptions {
    /// Header choice.
    pub extensible: Extensible,
}

/// Writes `wav` as a RIFF/WAVE file with [`WriteOptions::default`].
pub fn write_wav(wav: &Wav) -> Result<Vec<u8>, Error> {
    write_wav_with(wav, &WriteOptions::default())
}

/// Writes `wav` as a RIFF/WAVE file.
///
/// Layout: `RIFF` header, `fmt ` (16 bytes for PCM, 18 for float, 40 for extensible), `fact`
/// (frame count; float formats only, as the specification requires for non-PCM data), `data`
/// (little-endian samples, plus a pad byte if its size is odd).
pub fn write_wav_with(wav: &Wav, opts: &WriteOptions) -> Result<Vec<u8>, Error> {
    wav.validate()?;
    let format = wav.format();
    let container = format.bits();
    let auto = wav.channels > 2 || container > 16 || wav.valid_bits != container || wav.channel_mask != 0;
    let extensible = match opts.extensible {
        Extensible::Auto => auto,
        Extensible::Always => true,
        Extensible::Never => {
            if wav.valid_bits != container || wav.channel_mask != 0 {
                return Err(Error::InvalidInput(
                    "valid_bits below the container size or a channel mask need WAVE_FORMAT_EXTENSIBLE"
                        .into(),
                ));
            }
            false
        }
    };
    let base_tag = if format.is_float() { TAG_FLOAT } else { TAG_PCM };
    let block_align = usize::from(wav.channels) * format.bytes();
    let data_len = wav.samples.len().checked_mul(format.bytes()).ok_or(Error::TooLarge)?;
    let fmt_len: usize = if extensible {
        40
    } else if format.is_float() {
        18
    } else {
        16
    };
    let fact = format.is_float();
    let riff_size = 4 + (8 + fmt_len) + if fact { 12 } else { 0 } + 8 + data_len + (data_len & 1);
    let riff_size = u32::try_from(riff_size).map_err(|_| Error::TooLarge)?;

    let mut out = Vec::with_capacity(riff_size as usize + 8);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");

    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&(fmt_len as u32).to_le_bytes());
    out.extend_from_slice(&(if extensible { TAG_EXTENSIBLE } else { base_tag }).to_le_bytes());
    out.extend_from_slice(&wav.channels.to_le_bytes());
    out.extend_from_slice(&wav.sample_rate.to_le_bytes());
    out.extend_from_slice(&(wav.sample_rate * block_align as u32).to_le_bytes());
    out.extend_from_slice(&(block_align as u16).to_le_bytes());
    out.extend_from_slice(&container.to_le_bytes());
    if extensible {
        out.extend_from_slice(&22u16.to_le_bytes());
        out.extend_from_slice(&wav.valid_bits.to_le_bytes());
        out.extend_from_slice(&wav.channel_mask.to_le_bytes());
        out.extend_from_slice(&base_tag.to_le_bytes());
        out.extend_from_slice(&GUID_TAIL);
    } else if format.is_float() {
        out.extend_from_slice(&0u16.to_le_bytes()); // cbSize
    }
    if fact {
        out.extend_from_slice(b"fact");
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&(wav.frames() as u32).to_le_bytes());
    }

    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_len as u32).to_le_bytes());
    match &wav.samples {
        Samples::U8(v) => out.extend_from_slice(v),
        Samples::I16(v) => v.iter().for_each(|s| out.extend_from_slice(&s.to_le_bytes())),
        Samples::I24(v) => v.iter().for_each(|s| out.extend_from_slice(&s.to_le_bytes()[..3])),
        Samples::I32(v) => v.iter().for_each(|s| out.extend_from_slice(&s.to_le_bytes())),
        Samples::F32(v) => v.iter().for_each(|s| out.extend_from_slice(&s.to_bits().to_le_bytes())),
        Samples::F64(v) => v.iter().for_each(|s| out.extend_from_slice(&s.to_bits().to_le_bytes())),
    }
    if data_len % 2 == 1 {
        out.push(0);
    }
    debug_assert_eq!(out.len(), riff_size as usize + 8);
    Ok(out)
}
