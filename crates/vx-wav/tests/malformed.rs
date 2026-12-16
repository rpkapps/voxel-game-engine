//! Hand-built files: chunk walking rules and every rejection path.

use vx_wav::{Error, SampleFormat, Samples, Wav, read_wav, write_wav};

fn chunk(id: &[u8; 4], body: &[u8], pad: bool) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend_from_slice(&(body.len() as u32).to_le_bytes());
    v.extend_from_slice(body);
    if pad && body.len() % 2 == 1 {
        v.push(0);
    }
    v
}

fn riff(chunks: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = chunks.concat();
    let mut v = b"RIFF".to_vec();
    v.extend_from_slice(&(body.len() as u32 + 4).to_le_bytes());
    v.extend_from_slice(b"WAVE");
    v.extend_from_slice(&body);
    v
}

/// A 16-byte `fmt ` body.
fn fmt(tag: u16, channels: u16, rate: u32, align: u16, bits: u16) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&tag.to_le_bytes());
    v.extend_from_slice(&channels.to_le_bytes());
    v.extend_from_slice(&rate.to_le_bytes());
    v.extend_from_slice(&(rate.wrapping_mul(u32::from(align))).to_le_bytes());
    v.extend_from_slice(&align.to_le_bytes());
    v.extend_from_slice(&bits.to_le_bytes());
    v
}

/// A 40-byte `WAVE_FORMAT_EXTENSIBLE` body.
fn fmt_ext(channels: u16, rate: u32, align: u16, bits: u16, valid: u16, mask: u32, sub: u16) -> Vec<u8> {
    let mut v = fmt(0xFFFE, channels, rate, align, bits);
    v.extend_from_slice(&22u16.to_le_bytes());
    v.extend_from_slice(&valid.to_le_bytes());
    v.extend_from_slice(&mask.to_le_bytes());
    v.extend_from_slice(&sub.to_le_bytes());
    v.extend_from_slice(&[
        0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
    ]);
    v
}

fn pcm16_mono() -> Vec<u8> {
    fmt(1, 1, 8000, 2, 16)
}

fn err(bytes: &[u8]) -> Error {
    match read_wav(bytes) {
        Err(e) => e,
        Ok(w) => panic!("expected an error, got {w:?}"),
    }
}

#[test]
fn skips_unknown_chunks_and_padding() {
    let data = [1u8, 0, 2, 0, 3, 0];
    let file = riff(&[
        chunk(b"JUNK", &[0; 27], true), // odd size, padded
        chunk(b"fmt ", &pcm16_mono(), true),
        chunk(b"LIST", b"INFOISFT\x05\x00\x00\x00test\x00", true),
        chunk(b"bext", &[7; 1], true),
        chunk(b"data", &data, true),
        chunk(b"cue ", &[0; 4], true),
    ]);
    let w = read_wav(&file).unwrap();
    assert_eq!(w, Wav::new(1, 8000, Samples::I16(vec![1, 2, 3])).unwrap());
}

#[test]
fn fmt_after_data_and_extended_pcm_fmt() {
    // fmt with an 18-byte body (cbSize = 0) after the data chunk.
    let mut f = fmt(1, 2, 22050, 2, 8);
    f.extend_from_slice(&0u16.to_le_bytes());
    let file = riff(&[chunk(b"data", &[0, 255, 128, 1], true), chunk(b"fmt ", &f, true)]);
    let w = read_wav(&file).unwrap();
    assert_eq!(w, Wav::new(2, 22050, Samples::U8(vec![0, 255, 128, 1])).unwrap());
}

#[test]
fn tolerates_missing_final_pad_byte() {
    // An odd data chunk at the end of the RIFF chunk without its pad byte (RIFF size counts
    // only real bytes): accepted.
    let file = riff(&[chunk(b"fmt ", &fmt(1, 1, 8000, 1, 8), true), chunk(b"data", &[9, 8, 7], false)]);
    assert_eq!(read_wav(&file).unwrap().samples, Samples::U8(vec![9, 8, 7]));
}

#[test]
fn ignores_bytes_after_riff_chunk() {
    let mut file = riff(&[chunk(b"fmt ", &pcm16_mono(), true), chunk(b"data", &[5, 0], true)]);
    file.extend_from_slice(b"trailing garbage that is not part of the RIFF chunk");
    assert_eq!(read_wav(&file).unwrap().samples, Samples::I16(vec![5]));
}

#[test]
fn legacy_pcm_odd_bit_depths() {
    // WAVE_FORMAT_PCM with 12 bits: 16-bit container, 12 valid bits.
    let file = riff(&[chunk(b"fmt ", &fmt(1, 1, 8000, 2, 12), true), chunk(b"data", &[0x10, 0x80], true)]);
    let w = read_wav(&file).unwrap();
    assert_eq!((w.format(), w.valid_bits), (SampleFormat::I16, 12));
    assert_eq!(w.samples, Samples::I16(vec![i16::from_le_bytes([0x10, 0x80])]));
    // 20 bits: 24-bit container.
    let file = riff(&[chunk(b"fmt ", &fmt(1, 1, 8000, 3, 20), true), chunk(b"data", &[0x10, 0, 0x80], true)]);
    let w = read_wav(&file).unwrap();
    assert_eq!((w.format(), w.valid_bits), (SampleFormat::I24, 20));
    assert_eq!(w.samples, Samples::I24(vec![-(1 << 23) + 0x10]));
    // Re-written with the extensible header (valid bits below container) and read back.
    assert_eq!(read_wav(&write_wav(&w).unwrap()).unwrap(), w);
}

#[test]
fn extensible_variants() {
    // Float sub-format, 4 channels, mask, valid bits ignored for float.
    let f = fmt_ext(4, 48000, 16, 32, 0, 0x33, 3);
    let data: Vec<u8> = [0.5f32, -0.25, 1.0, 0.0].iter().flat_map(|x| x.to_le_bytes()).collect();
    let w = read_wav(&riff(&[chunk(b"fmt ", &f, true), chunk(b"data", &data, true)])).unwrap();
    assert_eq!(w.samples, Samples::F32(vec![0.5, -0.25, 1.0, 0.0]));
    assert_eq!((w.channels, w.valid_bits, w.channel_mask), (4, 32, 0x33));
    // PCM, valid bits 0 means the full container.
    let f = fmt_ext(1, 8000, 4, 32, 0, 0, 1);
    let w = read_wav(&riff(&[chunk(b"fmt ", &f, true), chunk(b"data", &[1, 2, 3, 4], true)])).unwrap();
    assert_eq!((w.format(), w.valid_bits), (SampleFormat::I32, 32));
    // Extra bytes after the 40-byte structure are allowed.
    let mut f = fmt_ext(1, 8000, 3, 24, 18, 4, 1);
    f.extend_from_slice(&[0xAB; 6]);
    let w = read_wav(&riff(&[chunk(b"fmt ", &f, true), chunk(b"data", &[0, 0x40, 0], true)])).unwrap();
    assert_eq!((w.format(), w.valid_bits, w.channel_mask), (SampleFormat::I24, 18, 4));
    assert_eq!(w.samples, Samples::I24(vec![0x4000]));
}

#[test]
fn empty_data_is_valid() {
    let w = read_wav(&riff(&[chunk(b"fmt ", &pcm16_mono(), true), chunk(b"data", &[], true)])).unwrap();
    assert!(w.samples.is_empty());
    assert_eq!(w.frames(), 0);
}

fn is_truncated(e: &Error) -> bool {
    matches!(e, Error::Truncated(_))
}
fn is_malformed(e: &Error) -> bool {
    matches!(e, Error::Malformed(_))
}
fn is_unsupported(e: &Error) -> bool {
    matches!(e, Error::Unsupported(_))
}

#[test]
fn rejects_bad_container() {
    assert!(is_truncated(&err(b"")));
    assert!(is_truncated(&err(b"RIFF\x04\x00\x00\x00WAV")));
    assert!(matches!(err(b"RIF"), Error::Truncated(_)));
    assert!(matches!(err(b"ABCDEFGHIJKLMNOP"), Error::NotWav(_)));
    assert!(matches!(err(b"RIFF\x04\x00\x00\x00AVI "), Error::NotWav(_)));
    assert!(is_unsupported(&err(b"RF64\xff\xff\xff\xffWAVE")));
    assert!(is_unsupported(&err(b"RIFX\x00\x00\x00\x04WAVE")));
    assert!(is_malformed(&err(b"RIFF\x00\x00\x00\x00WAVE")));
    // RIFF size beyond the end of the file.
    let mut f = riff(&[chunk(b"fmt ", &pcm16_mono(), true), chunk(b"data", &[0, 0], true)]);
    f[4] = f[4].wrapping_add(2);
    let e = err(&f);
    assert!(is_truncated(&e), "{e}");
    assert!(e.to_string().contains("RIFF chunk declares"), "{e}");
    // Streaming placeholder sizes.
    let mut f = riff(&[chunk(b"fmt ", &pcm16_mono(), true), chunk(b"data", &[0, 0], true)]);
    f[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(is_truncated(&err(&f)));
}

#[test]
fn rejects_bad_chunks() {
    let fmt_c = chunk(b"fmt ", &pcm16_mono(), true);
    // Chunk size beyond the RIFF chunk.
    let mut data = chunk(b"data", &[0, 0], true);
    data[4] = 4;
    let e = err(&riff(&[fmt_c.clone(), data]));
    assert!(is_truncated(&e) && e.to_string().contains("chunk 'data'"), "{e}");
    // A dangling partial chunk header.
    let mut f = riff(&[fmt_c.clone(), chunk(b"data", &[0, 0], true)]);
    f.extend_from_slice(b"LIS");
    let n = f.len() as u32 - 8;
    f[4..8].copy_from_slice(&n.to_le_bytes());
    assert!(is_truncated(&err(&f)));
    // Missing / duplicate chunks.
    assert!(is_malformed(&err(&riff(&[chunk(b"data", &[0, 0], true)]))));
    assert!(is_malformed(&err(&riff(std::slice::from_ref(&fmt_c)))));
    assert!(is_malformed(&err(&riff(&[fmt_c.clone(), fmt_c.clone(), chunk(b"data", &[], true)]))));
    assert!(is_unsupported(&err(&riff(&[
        fmt_c.clone(),
        chunk(b"data", &[], true),
        chunk(b"data", &[], true)
    ]))));
    // Data not a whole number of frames.
    let e = err(&riff(&[fmt_c, chunk(b"data", &[0, 0, 0], true)]));
    assert!(is_malformed(&e) && e.to_string().contains("multiple of the frame size"), "{e}");
}

#[test]
fn rejects_bad_fmt() {
    let with = |f: Vec<u8>, data: &[u8]| err(&riff(&[chunk(b"fmt ", &f, true), chunk(b"data", data, true)]));
    let mut short = pcm16_mono();
    short.truncate(14);
    assert!(is_malformed(&with(short, &[])));
    assert!(is_malformed(&with(fmt(1, 0, 8000, 0, 16), &[])));
    assert!(is_malformed(&with(fmt(1, 1, 0, 2, 16), &[])));
    assert!(is_malformed(&with(fmt(1, 2, 8000, 2, 16), &[]))); // block align should be 4
    assert!(is_malformed(&with(fmt(1, 1, 8000, 3, 16), &[])));
    assert!(is_malformed(&with(fmt(1, 2, u32::MAX, 4, 16), &[]))); // byte rate overflow
    assert!(is_unsupported(&with(fmt(2, 1, 8000, 2, 4), &[]))); // MS ADPCM
    assert!(is_unsupported(&with(fmt(6, 1, 8000, 1, 8), &[]))); // A-law
    assert!(is_unsupported(&with(fmt(1, 1, 8000, 5, 40), &[]))); // 40-bit PCM
    assert!(is_unsupported(&with(fmt(1, 1, 8000, 0, 0), &[]))); // 0-bit PCM
    assert!(is_unsupported(&with(fmt(1, 1, 8000, 0, u16::MAX), &[]))); // regression: overflow in fuzzing
    assert!(is_unsupported(&with(fmt(3, 1, 8000, 2, 16), &[]))); // 16-bit float
    assert!(is_unsupported(&with(fmt(3, 1, 8000, 3, 24), &[])));
    // Extensible problems.
    let mut f = fmt_ext(1, 8000, 2, 16, 16, 0, 1);
    f.truncate(39);
    assert!(is_malformed(&with(f, &[])));
    let mut f = fmt_ext(1, 8000, 2, 16, 16, 0, 1);
    f[16] = 21; // cbSize
    assert!(is_malformed(&with(f, &[])));
    let mut f = fmt_ext(1, 8000, 2, 16, 16, 0, 1);
    f[39] ^= 1; // GUID
    assert!(is_unsupported(&with(f, &[])));
    assert!(is_unsupported(&with(fmt_ext(1, 8000, 2, 16, 16, 0, 2), &[]))); // ADPCM sub-format
    assert!(is_malformed(&with(fmt_ext(1, 8000, 2, 16, 17, 0, 1), &[]))); // valid > container
    assert!(is_malformed(&with(fmt_ext(1, 8000, 2, 12, 12, 0, 1), &[]))); // container not bytes
    assert!(is_unsupported(&with(fmt_ext(1, 8000, 2, 16, 16, 0, 3), &[]))); // 16-bit float
}

#[test]
fn every_truncation_is_rejected() {
    for format in [SampleFormat::U8, SampleFormat::I24, SampleFormat::F64] {
        let samples = match format {
            SampleFormat::U8 => Samples::U8(vec![1, 2, 3, 4, 5]),
            SampleFormat::I24 => Samples::I24(vec![1, -2, 3, -4, 5, -6]),
            _ => Samples::F64(vec![0.5, -0.5, 0.25]),
        };
        let ch = if format == SampleFormat::U8 { 1 } else { 3 };
        let file = write_wav(&Wav::new(ch, 44100, samples).unwrap()).unwrap();
        assert!(read_wav(&file).is_ok());
        for cut in 0..file.len() {
            let e = err(&file[..cut]);
            assert!(is_truncated(&e), "{format:?} cut {cut}: {e}");
            assert!(!e.to_string().is_empty());
        }
    }
}

#[test]
fn error_messages_name_the_problem() {
    let e = err(&riff(&[chunk(b"fmt ", &fmt(1, 2, 8000, 2, 16), true), chunk(b"data", &[], true)]));
    assert_eq!(e.to_string(), "malformed WAVE file: block align 2 does not equal channels (2) x 2 bytes");
    let e = err(&riff(&[chunk(b"fmt ", &fmt(0x55, 1, 8000, 2, 16), true), chunk(b"data", &[], true)]));
    assert_eq!(e.to_string(), "unsupported WAVE content: format tag 0x0055");
    let mut f = riff(&[chunk(b"fmt ", &pcm16_mono(), true)]);
    f.extend_from_slice(b"da\x01a\x10\x00\x00\x00");
    let n = f.len() as u32 - 8;
    f[4..8].copy_from_slice(&n.to_le_bytes());
    let e = err(&f);
    assert_eq!(
        e.to_string(),
        "truncated WAVE file: chunk 'da?a' at offset 36 declares 16 bytes but only 0 remain"
    );
}
