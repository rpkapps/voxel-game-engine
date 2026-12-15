//! RIFF/WAVE reading and writing, std only.
//!
//! - Formats: PCM 8 (unsigned), 16, 24 and 32 bit (signed); IEEE float 32 and 64 bit; any channel
//!   count, interleaved.
//! - Headers: `WAVE_FORMAT_PCM` (1), `WAVE_FORMAT_IEEE_FLOAT` (3) and `WAVE_FORMAT_EXTENSIBLE`
//!   (0xFFFE, PCM or float sub-format) are read. The writer uses `WAVE_FORMAT_EXTENSIBLE` exactly
//!   when Microsoft's rules require it (more than 2 channels, more than 16 bits per sample,
//!   valid bits below the container size, or a channel mask) unless told otherwise.
//! - Chunk walking is robust: unknown chunks are skipped, odd-sized chunks are followed by their
//!   pad byte (a missing pad byte after the last chunk is tolerated), `fmt ` may come after
//!   `data`, and every size is checked against the file before use. Truncated or inconsistent
//!   files return an [`Error`] with a message naming the problem; no input panics.
//! - [`convert`]: integer/float conversions with documented scaling, correct clipping, and
//!   optional deterministic TPDF dither.
//!
//! Not implemented: RF64/BW64 (files over 4 GiB), big-endian RIFX, compressed formats (ADPCM,
//! A-law, mu-law, ...), `LIST`/`cue `/`smpl` metadata (skipped on read, not written).
#![forbid(unsafe_code)]

pub mod convert;
mod read;
mod write;

pub use read::read_wav;
pub use write::{Extensible, WriteOptions, write_wav, write_wav_with};

use std::fmt;

/// Sample encoding of a WAVE file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SampleFormat {
    /// Unsigned 8-bit PCM (offset binary: 128 is zero).
    U8,
    /// Signed 16-bit PCM.
    I16,
    /// Signed 24-bit PCM (3 bytes per sample in the file).
    I24,
    /// Signed 32-bit PCM.
    I32,
    /// IEEE 754 binary32.
    F32,
    /// IEEE 754 binary64.
    F64,
}

impl SampleFormat {
    /// Container size in bits (8, 16, 24, 32 or 64).
    pub const fn bits(self) -> u16 {
        match self {
            SampleFormat::U8 => 8,
            SampleFormat::I16 => 16,
            SampleFormat::I24 => 24,
            SampleFormat::I32 | SampleFormat::F32 => 32,
            SampleFormat::F64 => 64,
        }
    }

    /// Container size in bytes.
    pub const fn bytes(self) -> usize {
        self.bits() as usize / 8
    }

    /// `true` for the IEEE float formats.
    pub const fn is_float(self) -> bool {
        matches!(self, SampleFormat::F32 | SampleFormat::F64)
    }
}

/// Interleaved sample data (all channels of frame 0, then frame 1, ...).
#[derive(Debug, Clone, PartialEq)]
pub enum Samples {
    /// Unsigned 8-bit PCM.
    U8(Vec<u8>),
    /// Signed 16-bit PCM.
    I16(Vec<i16>),
    /// Signed 24-bit PCM, sign-extended into `i32` (range `-2^23..2^23`).
    I24(Vec<i32>),
    /// Signed 32-bit PCM.
    I32(Vec<i32>),
    /// 32-bit float.
    F32(Vec<f32>),
    /// 64-bit float.
    F64(Vec<f64>),
}

impl Samples {
    /// The format of these samples.
    pub fn format(&self) -> SampleFormat {
        match self {
            Samples::U8(_) => SampleFormat::U8,
            Samples::I16(_) => SampleFormat::I16,
            Samples::I24(_) => SampleFormat::I24,
            Samples::I32(_) => SampleFormat::I32,
            Samples::F32(_) => SampleFormat::F32,
            Samples::F64(_) => SampleFormat::F64,
        }
    }

    /// Number of samples (frames times channels).
    pub fn len(&self) -> usize {
        match self {
            Samples::U8(v) => v.len(),
            Samples::I16(v) => v.len(),
            Samples::I24(v) | Samples::I32(v) => v.len(),
            Samples::F32(v) => v.len(),
            Samples::F64(v) => v.len(),
        }
    }

    /// `true` if there are no samples.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A WAVE file's audio: format parameters plus interleaved samples.
#[derive(Debug, Clone, PartialEq)]
pub struct Wav {
    /// Number of interleaved channels (>= 1).
    pub channels: u16,
    /// Frames per second (>= 1).
    pub sample_rate: u32,
    /// Meaningful bits per sample, at most the container size. Samples with fewer valid bits
    /// are stored left-justified in their container (low bits zero), so the
    /// [`convert`] scaling by container size is correct for them. Equal to the container size
    /// unless a file says otherwise. For float formats it always equals the container size.
    pub valid_bits: u16,
    /// Speaker positions (`dwChannelMask` of `WAVE_FORMAT_EXTENSIBLE`); 0 means unspecified.
    pub channel_mask: u32,
    /// The samples.
    pub samples: Samples,
}

impl Wav {
    /// A `Wav` with `valid_bits` equal to the container size and no channel mask. Fails if
    /// `channels` or `sample_rate` is 0 or the sample count is not a multiple of `channels`.
    pub fn new(channels: u16, sample_rate: u32, samples: Samples) -> Result<Wav, Error> {
        let w = Wav { channels, sample_rate, valid_bits: samples.format().bits(), channel_mask: 0, samples };
        w.validate()?;
        Ok(w)
    }

    /// Sample format.
    pub fn format(&self) -> SampleFormat {
        self.samples.format()
    }

    /// Number of frames (`samples.len() / channels`).
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(self.channels.max(1))
    }

    /// Checks the invariants the writer relies on: nonzero channels and rate, whole frames,
    /// 24-bit values in range, `valid_bits` in `1..=container` (equal for floats), and frame
    /// size / byte rate representable in the header.
    pub fn validate(&self) -> Result<(), Error> {
        if self.channels == 0 {
            return Err(Error::InvalidInput("channel count must be at least 1".into()));
        }
        if self.sample_rate == 0 {
            return Err(Error::InvalidInput("sample rate must be at least 1".into()));
        }
        if !self.samples.len().is_multiple_of(usize::from(self.channels)) {
            return Err(Error::InvalidInput("sample count is not a multiple of the channel count".into()));
        }
        let f = self.format();
        if f.is_float() {
            if self.valid_bits != f.bits() {
                return Err(Error::InvalidInput(
                    "float formats must have valid_bits equal to the container size".into(),
                ));
            }
        } else if self.valid_bits == 0 || self.valid_bits > f.bits() {
            return Err(Error::InvalidInput("valid_bits must be in 1..=container bits".into()));
        }
        if let Samples::I24(v) = &self.samples
            && v.iter().any(|&s| !(-(1 << 23)..(1 << 23)).contains(&s))
        {
            return Err(Error::InvalidInput("24-bit sample out of range -2^23..2^23".into()));
        }
        let block = u32::from(self.channels) * f.bytes() as u32;
        if block > u32::from(u16::MAX) {
            return Err(Error::InvalidInput("frame size exceeds 65535 bytes".into()));
        }
        if u64::from(self.sample_rate) * u64::from(block) > u64::from(u32::MAX) {
            return Err(Error::InvalidInput("byte rate exceeds 2^32 - 1".into()));
        }
        Ok(())
    }
}

/// Errors from reading, writing and converting.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The input is not a RIFF/WAVE file.
    NotWav(&'static str),
    /// The file ends before a structure it declares (header, chunk, sample data).
    Truncated(String),
    /// The file is structurally invalid or internally inconsistent.
    Malformed(String),
    /// Valid WAVE content this crate does not implement (format tag, RF64, ...).
    Unsupported(String),
    /// Arguments to the writer or converters are inconsistent.
    InvalidInput(String),
    /// The output would exceed the 4 GiB RIFF size limit.
    TooLarge,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotWav(m) => write!(f, "not a WAVE file: {m}"),
            Error::Truncated(m) => write!(f, "truncated WAVE file: {m}"),
            Error::Malformed(m) => write!(f, "malformed WAVE file: {m}"),
            Error::Unsupported(m) => write!(f, "unsupported WAVE content: {m}"),
            Error::InvalidInput(m) => write!(f, "invalid input: {m}"),
            Error::TooLarge => write!(f, "WAVE data too large for a RIFF file (4 GiB limit)"),
        }
    }
}

impl std::error::Error for Error {}

/// `KSDATAFORMAT_SUBTYPE_*` GUID bytes after the leading 2-byte format code (which is
/// followed by two zero bytes): `xxxx0000-0000-0010-8000-00aa00389b71` in file byte order.
pub(crate) const GUID_TAIL: [u8; 14] =
    [0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71];
/// `WAVE_FORMAT_PCM`.
pub(crate) const TAG_PCM: u16 = 1;
/// `WAVE_FORMAT_IEEE_FLOAT`.
pub(crate) const TAG_FLOAT: u16 = 3;
/// `WAVE_FORMAT_EXTENSIBLE`.
pub(crate) const TAG_EXTENSIBLE: u16 = 0xFFFE;
