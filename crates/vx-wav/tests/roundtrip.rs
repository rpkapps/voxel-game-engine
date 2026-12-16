//! Write/read round trips, exact layout and bit-exactness.

mod common;

use common::Rng;
use vx_wav::convert::{Dither, QuantizeStats, quantize, to_f32, to_f64};
use vx_wav::{Extensible, SampleFormat, Samples, Wav, WriteOptions, read_wav, write_wav, write_wav_with};

const FORMATS: [SampleFormat; 6] = [
    SampleFormat::U8,
    SampleFormat::I16,
    SampleFormat::I24,
    SampleFormat::I32,
    SampleFormat::F32,
    SampleFormat::F64,
];

fn random_samples(rng: &mut Rng, format: SampleFormat, n: usize, valid_bits: u16) -> Samples {
    let shift = format.bits() - valid_bits;
    match format {
        SampleFormat::U8 => Samples::U8((0..n).map(|_| (rng.byte() >> shift) << shift).collect()),
        SampleFormat::I16 => {
            Samples::I16((0..n).map(|_| ((rng.next_u64() as i16) >> shift) << shift).collect())
        }
        SampleFormat::I24 => {
            Samples::I24((0..n).map(|_| (((rng.next_u64() as i32) << 8 >> 8) >> shift) << shift).collect())
        }
        SampleFormat::I32 => {
            Samples::I32((0..n).map(|_| ((rng.next_u64() as i32) >> shift) << shift).collect())
        }
        // Arbitrary bit patterns, including NaNs with payloads, infinities and subnormals.
        SampleFormat::F32 => Samples::F32((0..n).map(|_| f32::from_bits(rng.next_u64() as u32)).collect()),
        SampleFormat::F64 => Samples::F64((0..n).map(|_| f64::from_bits(rng.next_u64())).collect()),
    }
}

/// Little-endian encoding of samples as the specification lays them out.
fn raw_bytes(s: &Samples) -> Vec<u8> {
    let mut out = Vec::new();
    match s {
        Samples::U8(v) => out.extend_from_slice(v),
        Samples::I16(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
        Samples::I24(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes()[..3])),
        Samples::I32(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
        Samples::F32(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_bits().to_le_bytes())),
        Samples::F64(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_bits().to_le_bytes())),
    }
    out
}

/// Bitwise equality (NaN-safe) of two `Wav`s.
fn same(a: &Wav, b: &Wav) -> bool {
    a.channels == b.channels
        && a.sample_rate == b.sample_rate
        && a.valid_bits == b.valid_bits
        && a.channel_mask == b.channel_mask
        && a.format() == b.format()
        && raw_bytes(&a.samples) == raw_bytes(&b.samples)
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// Walks the chunks of a file we wrote and returns (id, offset of body, size).
fn chunk_list(file: &[u8]) -> Vec<([u8; 4], usize, usize)> {
    let mut v = Vec::new();
    let mut pos = 12;
    while pos + 8 <= file.len() {
        let id: [u8; 4] = file[pos..pos + 4].try_into().unwrap();
        let size = u32_at(file, pos + 4) as usize;
        v.push((id, pos + 8, size));
        pos += 8 + size + (size & 1);
    }
    assert_eq!(pos, file.len(), "chunks must exactly tile the file");
    v
}

#[test]
fn round_trip_all_formats_and_layouts() {
    let mut rng = Rng(0x5EED_0001);
    let mut cases = 0;
    for format in FORMATS {
        for channels in [1u16, 2, 3, 6, 8, 17] {
            for frames in [0usize, 1, 2, 7, 1000] {
                for ext in [Extensible::Auto, Extensible::Always, Extensible::Never] {
                    let container = format.bits();
                    // Fewer valid bits and channel masks need the extensible header.
                    let (valid_bits, mask) =
                        if ext != Extensible::Never && !format.is_float() && rng.below(2) == 0 {
                            (1 + rng.below(u64::from(container)) as u16, rng.next_u64() as u32)
                        } else {
                            (container, 0)
                        };
                    let samples =
                        random_samples(&mut rng, format, frames * usize::from(channels), valid_bits);
                    let wav = Wav {
                        channels,
                        sample_rate: 1 + rng.below(384_000) as u32,
                        valid_bits,
                        channel_mask: mask,
                        samples,
                    };
                    let file = write_wav_with(&wav, &WriteOptions { extensible: ext }).unwrap();
                    let back = read_wav(&file).unwrap();
                    assert!(same(&wav, &back), "{format:?} ch={channels} frames={frames} {ext:?}");

                    // Header layout.
                    assert_eq!(&file[0..4], b"RIFF");
                    assert_eq!(u32_at(&file, 4) as usize, file.len() - 8);
                    assert_eq!(&file[8..12], b"WAVE");
                    let chunks = chunk_list(&file);
                    let ids: Vec<&[u8; 4]> = chunks.iter().map(|c| &c.0).collect();
                    if format.is_float() {
                        assert_eq!(ids, [b"fmt ", b"fact", b"data"]);
                        assert_eq!(u32_at(&file, chunks[1].1) as usize, frames, "fact frame count");
                    } else {
                        assert_eq!(ids, [b"fmt ", b"data"]);
                    }
                    let (_, f, fmt_len) = chunks[0];
                    let extensible = match ext {
                        Extensible::Always => true,
                        Extensible::Never => false,
                        Extensible::Auto => {
                            channels > 2 || container > 16 || valid_bits != container || mask != 0
                        }
                    };
                    let base_tag = if format.is_float() { 3 } else { 1 };
                    if extensible {
                        assert_eq!(fmt_len, 40);
                        assert_eq!(u16_at(&file, f), 0xFFFE);
                        assert_eq!(u16_at(&file, f + 16), 22);
                        assert_eq!(u16_at(&file, f + 18), valid_bits);
                        assert_eq!(u32_at(&file, f + 20), mask);
                        assert_eq!(u16_at(&file, f + 24), base_tag);
                    } else {
                        assert_eq!(fmt_len, if format.is_float() { 18 } else { 16 });
                        assert_eq!(u16_at(&file, f), base_tag);
                    }
                    let block = usize::from(channels) * format.bytes();
                    assert_eq!(u16_at(&file, f + 2), channels);
                    assert_eq!(u32_at(&file, f + 4), wav.sample_rate);
                    assert_eq!(u32_at(&file, f + 8) as usize, wav.sample_rate as usize * block);
                    assert_eq!(usize::from(u16_at(&file, f + 12)), block);
                    assert_eq!(u16_at(&file, f + 14), container);

                    // Bit-exact sample data.
                    let (_, d, dlen) = *chunks.last().unwrap();
                    assert_eq!(&file[d..d + dlen], &raw_bytes(&wav.samples)[..]);
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 6 * 6 * 5 * 3);
}

#[test]
fn canonical_16_bit_stereo_header() {
    // Hand-computed canonical 44-byte header: 3 frames of 16-bit stereo at 44100 Hz.
    let wav = Wav::new(2, 44100, Samples::I16(vec![1, -1, 256, -256, i16::MAX, i16::MIN])).unwrap();
    let file = write_wav(&wav).unwrap();
    #[rustfmt::skip]
    let expected: [u8; 56] = [
        b'R', b'I', b'F', b'F', 48, 0, 0, 0, b'W', b'A', b'V', b'E',
        b'f', b'm', b't', b' ', 16, 0, 0, 0,
        1, 0,                 // PCM
        2, 0,                 // channels
        0x44, 0xAC, 0, 0,     // 44100
        0x10, 0xB1, 2, 0,     // 176400 bytes/s
        4, 0,                 // block align
        16, 0,                // bits
        b'd', b'a', b't', b'a', 12, 0, 0, 0,
        1, 0, 0xFF, 0xFF, 0, 1, 0, 0xFF, 0xFF, 0x7F, 0, 0x80,
    ];
    assert_eq!(file, expected);
}

#[test]
fn odd_data_gets_pad_byte() {
    let wav = Wav::new(1, 8000, Samples::U8(vec![1, 2, 3])).unwrap();
    let file = write_wav(&wav).unwrap();
    assert_eq!(file.len(), 44 + 3 + 1);
    assert_eq!(u32_at(&file, 40), 3, "data size excludes the pad byte");
    assert_eq!(u32_at(&file, 4), 40, "RIFF size includes the pad byte");
    assert_eq!(*file.last().unwrap(), 0);
    assert_eq!(read_wav(&file).unwrap(), wav);
    // 24-bit mono with an odd frame count: 3 bytes of data, extensible header.
    let wav = Wav::new(1, 48000, Samples::I24(vec![-(1 << 23)])).unwrap();
    let file = write_wav(&wav).unwrap();
    assert_eq!(file.len() % 2, 0);
    assert_eq!(read_wav(&file).unwrap(), wav);
}

#[test]
fn writer_rejects_invalid_input() {
    let bad = [
        Wav { channels: 0, sample_rate: 1, valid_bits: 16, channel_mask: 0, samples: Samples::I16(vec![]) },
        Wav { channels: 1, sample_rate: 0, valid_bits: 16, channel_mask: 0, samples: Samples::I16(vec![]) },
        Wav { channels: 2, sample_rate: 1, valid_bits: 16, channel_mask: 0, samples: Samples::I16(vec![1]) },
        Wav { channels: 1, sample_rate: 1, valid_bits: 0, channel_mask: 0, samples: Samples::I16(vec![]) },
        Wav { channels: 1, sample_rate: 1, valid_bits: 17, channel_mask: 0, samples: Samples::I16(vec![]) },
        Wav { channels: 1, sample_rate: 1, valid_bits: 24, channel_mask: 0, samples: Samples::F32(vec![]) },
        Wav {
            channels: 1,
            sample_rate: 1,
            valid_bits: 24,
            channel_mask: 0,
            samples: Samples::I24(vec![1 << 23]),
        },
        Wav {
            channels: 1,
            sample_rate: 1,
            valid_bits: 24,
            channel_mask: 0,
            samples: Samples::I24(vec![-(1 << 23) - 1]),
        },
        // 8193 channels x 8 bytes > 65535-byte frame.
        Wav {
            channels: 8193,
            sample_rate: 1,
            valid_bits: 64,
            channel_mask: 0,
            samples: Samples::F64(vec![]),
        },
        // Byte rate over 2^32 - 1.
        Wav {
            channels: 2,
            sample_rate: u32::MAX,
            valid_bits: 16,
            channel_mask: 0,
            samples: Samples::I16(vec![]),
        },
    ];
    for (i, w) in bad.iter().enumerate() {
        assert!(matches!(write_wav(w), Err(vx_wav::Error::InvalidInput(_))), "case {i}");
    }
    // Plain headers cannot express reduced valid bits or a channel mask.
    let never = WriteOptions { extensible: Extensible::Never };
    let w =
        Wav { channels: 1, sample_rate: 1, valid_bits: 12, channel_mask: 0, samples: Samples::I16(vec![]) };
    assert!(write_wav_with(&w, &never).is_err());
    let w =
        Wav { channels: 1, sample_rate: 1, valid_bits: 16, channel_mask: 4, samples: Samples::I16(vec![]) };
    assert!(write_wav_with(&w, &never).is_err());
    assert!(write_wav(&w).is_ok());
    // Largest frame that fits: 65535 bytes = 21845 channels x 3 bytes.
    let w = Wav::new(21845, 1, Samples::I24(vec![0; 21845])).unwrap();
    assert_eq!(read_wav(&write_wav(&w).unwrap()).unwrap(), w);
}

#[test]
fn float_conversion_through_files() {
    let mut rng = Rng(77);
    let n = 20_000;
    // In-range signal plus some out-of-range values.
    let x: Vec<f32> = (0..n)
        .map(|i| if i % 1000 == 0 { 1.5 } else { (rng.next_u64() >> 40) as f32 / (1u64 << 23) as f32 - 1.0 })
        .collect();
    for format in [SampleFormat::U8, SampleFormat::I16, SampleFormat::I24, SampleFormat::I32] {
        for dither in [Dither::None, Dither::Tpdf { seed: 99 }] {
            let bits = format.bits();
            let (s, stats) = quantize(&x, format, bits, dither).unwrap();
            let wav = Wav::new(2, 48000, s).unwrap();
            let file = write_wav(&wav).unwrap();
            let back = read_wav(&file).unwrap();
            assert_eq!(back, wav);
            let y = to_f64(&back.samples);
            let lsb = 1.0 / f64::from(1u32 << (bits - 1));
            let tol = match dither {
                Dither::None => 0.5 * lsb,
                Dither::Tpdf { .. } => 1.5 * lsb,
            };
            let mut over = 0;
            for (a, b) in x.iter().zip(&y) {
                let a = f64::from(*a);
                if a >= 1.0 {
                    over += 1;
                    assert_eq!(*b, 1.0 - lsb, "clipped to the largest code");
                } else if (-1.0 + lsb..1.0 - 2.0 * lsb).contains(&a) {
                    assert!((a - b).abs() <= tol * (1.0 + 1e-9), "{format:?} {dither:?}: {a} -> {b}");
                }
            }
            assert!(stats.clipped >= over, "{format:?} {dither:?}: {stats:?} vs {over}");
            assert_eq!(stats.nan, 0);
            // to_f32 agrees with to_f64 where both are exact.
            if format != SampleFormat::I32 {
                let y32 = to_f32(&back.samples);
                assert!(y32.iter().zip(&y).all(|(a, b)| f64::from(*a) == *b));
            }
        }
    }
    // Float targets are lossless for f32 input.
    let (s, stats) = quantize(&x, SampleFormat::F32, 32, Dither::None).unwrap();
    assert_eq!(stats, QuantizeStats::default());
    let back = read_wav(&write_wav(&Wav::new(1, 1, s).unwrap()).unwrap()).unwrap();
    assert_eq!(to_f32(&back.samples), x);
    let (s, _) = quantize(&x, SampleFormat::F64, 64, Dither::None).unwrap();
    let back = read_wav(&write_wav(&Wav::new(1, 1, s).unwrap()).unwrap()).unwrap();
    assert_eq!(to_f32(&back.samples), x);
}

#[test]
fn writer_is_deterministic() {
    let mut rng = Rng(5);
    let s = random_samples(&mut rng, SampleFormat::F32, 3000, 32);
    let wav = Wav::new(3, 96000, s).unwrap();
    assert_eq!(write_wav(&wav).unwrap(), write_wav(&wav.clone()).unwrap());
}
