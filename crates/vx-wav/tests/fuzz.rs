//! Fuzz-style tests: mutated and generated inputs must never panic, and anything accepted must
//! be self-consistent (validates, re-writes, reads back identically).
//!
//! Iteration counts scale with `VX_FUZZ_ITERS` (see `common::fuzz_iters`).

mod common;

use common::{Rng, fuzz_iters, mutate};
use vx_wav::{Extensible, SampleFormat, Samples, Wav, WriteOptions, read_wav, write_wav, write_wav_with};

/// Checks the invariants of an accepted file.
fn check_accepted(w: &Wav) {
    w.validate().expect("accepted file must validate");
    let file = write_wav(w).expect("accepted file must re-write");
    let back = read_wav(&file).expect("re-written file must read");
    let file2 = write_wav(&back).expect("second write");
    assert_eq!(file, file2, "write(read(write(w))) must equal write(w)");
    assert_eq!(back.channels, w.channels);
    assert_eq!(back.valid_bits, w.valid_bits);
    assert_eq!(back.format(), w.format());
    assert_eq!(back.samples.len(), w.samples.len());
}

fn seed_files() -> Vec<Vec<u8>> {
    let mut rng = Rng(0xF0F0);
    let mut seeds = Vec::new();
    let formats = [
        SampleFormat::U8,
        SampleFormat::I16,
        SampleFormat::I24,
        SampleFormat::I32,
        SampleFormat::F32,
        SampleFormat::F64,
    ];
    for (i, format) in formats.into_iter().enumerate() {
        for channels in [1u16, 2, 5] {
            let n = usize::from(channels) * (1 + i * 3);
            let samples = match format {
                SampleFormat::U8 => Samples::U8(rng.bytes(n)),
                SampleFormat::I16 => Samples::I16((0..n).map(|_| rng.next_u64() as i16).collect()),
                SampleFormat::I24 => Samples::I24((0..n).map(|_| (rng.next_u64() as i32) >> 8).collect()),
                SampleFormat::I32 => Samples::I32((0..n).map(|_| rng.next_u64() as i32).collect()),
                SampleFormat::F32 => Samples::F32((0..n).map(|_| rng.next_u64() as f32).collect()),
                SampleFormat::F64 => Samples::F64((0..n).map(|_| rng.next_u64() as f64).collect()),
            };
            let wav = Wav::new(channels, 44100, samples).unwrap();
            for ext in [Extensible::Always, Extensible::Never] {
                let mut f = write_wav_with(&wav, &WriteOptions { extensible: ext }).unwrap();
                if channels == 2 {
                    // Add an odd-sized unknown chunk before data to exercise skipping.
                    let data_len = wav.samples.len() * format.bytes();
                    let pos = f.len() - 8 - data_len - (data_len & 1);
                    assert_eq!(&f[pos..pos + 4], b"data");
                    let extra = [b'L', b'I', b'S', b'T', 3, 0, 0, 0, 1, 2, 3, 0];
                    f.splice(pos..pos, extra);
                    let n = f.len() as u32 - 8;
                    f[4..8].copy_from_slice(&n.to_le_bytes());
                }
                seeds.push(f);
            }
        }
    }
    for s in &seeds {
        read_wav(s).expect("seed files must be valid");
    }
    seeds
}

#[test]
fn mutated_files_never_panic() {
    let seeds = seed_files();
    let mut rng = Rng(0xDEAD_BEEF);
    let iters = fuzz_iters(400_000);
    let mut accepted = 0usize;
    for _ in 0..iters {
        let base = &seeds[rng.below(seeds.len() as u64) as usize];
        let m = mutate(&mut rng, base);
        if let Ok(w) = read_wav(&m) {
            check_accepted(&w);
            accepted += 1;
        }
    }
    println!("mutated: {iters} inputs, {accepted} accepted");
    assert!(accepted > 0);
    assert!(accepted < iters);
}

/// Corruption switch: in "clean" files (half of them) nothing is corrupted; in "hostile" files
/// each corruption site fires with probability `1/k`.
struct Faults {
    hostile: bool,
}

impl Faults {
    fn hit(&self, rng: &mut Rng, k: u64) -> bool {
        self.hostile && rng.below(k) == 0
    }
}

/// A random, plausibly structured RIFF/WAVE file: a consistent format, then optional faults in
/// every field and in the chunk structure.
fn generate(rng: &mut Rng) -> Vec<u8> {
    let fx = Faults { hostile: rng.below(2) == 0 };
    // (tag, bits) of a valid format; extensible is chosen separately.
    let (base_tag, container_bits): (u16, u16) =
        [(1, 8), (1, 16), (1, 24), (1, 32), (3, 32), (3, 64)][rng.below(6) as usize];
    let extensible = rng.below(2) == 0;
    let mut tag = if extensible { 0xFFFE } else { base_tag };
    if fx.hit(rng, 6) {
        tag = [2, 6, 7, 0x55, rng.next_u64() as u16][rng.below(5) as usize];
    }
    let mut channels = 1 + rng.below(6) as u16;
    if fx.hit(rng, 8) {
        channels = [0, u16::MAX, rng.next_u64() as u16][rng.below(3) as usize];
    }
    let mut bits = container_bits;
    if fx.hit(rng, 6) {
        bits = [0, 12, 20, 40, 64, 16, rng.next_u64() as u16][rng.below(7) as usize];
    }
    let true_align = usize::from(channels) * usize::from(bits).div_ceil(8);
    let mut align = true_align as u16;
    if fx.hit(rng, 8) {
        align = rng.next_u64() as u16;
    }
    let mut rate: u32 = [8000, 44100, 48000, 192_000][rng.below(4) as usize];
    if fx.hit(rng, 8) {
        rate = [0, u32::MAX, rng.next_u64() as u32][rng.below(3) as usize];
    }
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&tag.to_le_bytes());
    fmt.extend_from_slice(&channels.to_le_bytes());
    fmt.extend_from_slice(&rate.to_le_bytes());
    fmt.extend_from_slice(&rate.wrapping_mul(u32::from(align)).to_le_bytes());
    fmt.extend_from_slice(&align.to_le_bytes());
    fmt.extend_from_slice(&bits.to_le_bytes());
    if tag == 0xFFFE || rng.below(4) == 0 {
        let cb: u16 = if fx.hit(rng, 6) { [0, 21, rng.next_u64() as u16][rng.below(3) as usize] } else { 22 };
        fmt.extend_from_slice(&cb.to_le_bytes());
        let valid = if base_tag == 1 && rng.below(3) == 0 {
            1 + rng.below(u64::from(container_bits)) as u16
        } else if fx.hit(rng, 6) {
            [0, bits.wrapping_add(1), rng.next_u64() as u16][rng.below(3) as usize]
        } else {
            container_bits
        };
        fmt.extend_from_slice(&valid.to_le_bytes());
        fmt.extend_from_slice(&(rng.next_u64() as u32).to_le_bytes());
        let sub =
            if fx.hit(rng, 6) { [2, 0, rng.next_u64() as u16][rng.below(3) as usize] } else { base_tag };
        fmt.extend_from_slice(&sub.to_le_bytes());
        let mut guid = [0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71];
        if fx.hit(rng, 8) {
            guid[rng.below(14) as usize] ^= 1 << rng.below(8);
        }
        fmt.extend_from_slice(&guid);
        if rng.below(8) == 0 {
            let extra = rng.below(6) as usize;
            fmt.extend(rng.bytes(extra));
        }
    }
    if fx.hit(rng, 8) {
        let k = rng.below(fmt.len() as u64 + 1) as usize;
        fmt.truncate(k);
    }
    let frames = rng.below(20) as usize;
    let mut data_len = (frames * true_align).min(4096);
    if fx.hit(rng, 8) {
        data_len += 1 + rng.below(3) as usize;
    }
    let data = rng.bytes(data_len);

    let mut chunks: Vec<(Vec<u8>, Vec<u8>)> = vec![(b"fmt ".to_vec(), fmt), (b"data".to_vec(), data)];
    if rng.below(5) == 0 {
        chunks.swap(0, 1); // fmt after data is legal
    }
    for _ in 0..rng.below(3) {
        let id = match rng.below(4) {
            0 => b"LIST".to_vec(),
            1 => b"fact".to_vec(),
            2 => b"JUNK".to_vec(),
            _ => rng.bytes(4),
        };
        let n = rng.below(9) as usize;
        let body = rng.bytes(n);
        let at = rng.below(chunks.len() as u64 + 1) as usize;
        chunks.insert(at, (id, body));
    }
    if fx.hit(rng, 10) {
        // Duplicate or drop a chunk.
        let k = rng.below(chunks.len() as u64) as usize;
        if rng.below(2) == 0 {
            let c = chunks[k].clone();
            chunks.insert(k, c);
        } else {
            chunks.remove(k);
        }
    }
    let mut body = b"WAVE".to_vec();
    let last = chunks.len() - 1;
    for (i, (id, b)) in chunks.iter().enumerate() {
        body.extend_from_slice(id);
        let mut size = b.len() as u32;
        if fx.hit(rng, 20) {
            size = size.wrapping_add(rng.below(5) as u32).wrapping_sub(2);
        }
        body.extend_from_slice(&size.to_le_bytes());
        body.extend_from_slice(b);
        // Pad byte; omitting it is legal only after the last chunk.
        if b.len() % 2 == 1 && !(i == last && rng.below(2) == 0) && !fx.hit(rng, 10) {
            body.push(0);
        }
    }
    let mut riff_size = body.len() as u32;
    if fx.hit(rng, 10) {
        riff_size = riff_size.wrapping_add(rng.below(9) as u32).wrapping_sub(4);
    }
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(&body);
    if rng.below(10) == 0 {
        let extra = rng.below(5) as usize;
        out.extend(rng.bytes(extra));
    }
    out
}

#[test]
fn generated_files_never_panic() {
    let mut rng = Rng(0x0005_7EAD);
    let iters = fuzz_iters(400_000);
    let mut accepted = 0usize;
    let mut kinds = [0usize; 6];
    for _ in 0..iters {
        let f = generate(&mut rng);
        match read_wav(&f) {
            Ok(w) => {
                check_accepted(&w);
                accepted += 1;
            }
            Err(e) => {
                assert!(!e.to_string().is_empty());
                let k = match e {
                    vx_wav::Error::NotWav(_) => 0,
                    vx_wav::Error::Truncated(_) => 1,
                    vx_wav::Error::Malformed(_) => 2,
                    vx_wav::Error::Unsupported(_) => 3,
                    vx_wav::Error::InvalidInput(_) => 4,
                    _ => 5,
                };
                kinds[k] += 1;
            }
        }
    }
    println!("generated: {iters} inputs, {accepted} accepted, rejections by kind {kinds:?}");
    // Clean files (half the inputs) are always valid, so at least half must be accepted, and
    // the hostile half must reach each main rejection kind.
    assert!(accepted * 2 >= iters, "accepted {accepted} of {iters}");
    assert!(kinds[1] > 0 && kinds[2] > 0 && kinds[3] > 0, "{kinds:?}");
    assert_eq!(kinds[4] + kinds[5], 0, "readers never report writer errors");
}

#[test]
fn random_bytes_never_panic() {
    let mut rng = Rng(0xBAD);
    let iters = fuzz_iters(200_000);
    for i in 0..iters {
        let n = rng.below(200) as usize;
        let mut f = rng.bytes(n);
        if i % 2 == 0 && f.len() >= 12 {
            f[..4].copy_from_slice(b"RIFF");
            f[8..12].copy_from_slice(b"WAVE");
        }
        if let Ok(w) = read_wav(&f) {
            check_accepted(&w);
        }
    }
}

#[test]
fn random_writer_input_never_panics() {
    let mut rng = Rng(0x3141);
    let iters = fuzz_iters(100_000);
    let mut written = 0usize;
    for _ in 0..iters {
        let channels = match rng.below(4) {
            0 => rng.next_u64() as u16,
            1 => 0,
            _ => 1 + rng.below(6) as u16,
        };
        let n = rng.below(40) as usize;
        let samples = match rng.below(6) {
            0 => Samples::U8(rng.bytes(n)),
            1 => Samples::I16((0..n).map(|_| rng.next_u64() as i16).collect()),
            // Mostly in range, sometimes not.
            2 => Samples::I24((0..n).map(|_| (rng.next_u64() as i32) >> (7 + rng.below(3))).collect()),
            3 => Samples::I32((0..n).map(|_| rng.next_u64() as i32).collect()),
            4 => Samples::F32((0..n).map(|_| f32::from_bits(rng.next_u64() as u32)).collect()),
            _ => Samples::F64((0..n).map(|_| f64::from_bits(rng.next_u64())).collect()),
        };
        let container = samples.format().bits();
        let wav = Wav {
            channels,
            sample_rate: if rng.below(4) == 0 { rng.next_u64() as u32 } else { 48000 },
            valid_bits: if rng.below(3) == 0 { rng.below(70) as u16 } else { container },
            channel_mask: if rng.below(3) == 0 { rng.next_u64() as u32 } else { 0 },
            samples,
        };
        let ext = [Extensible::Auto, Extensible::Always, Extensible::Never][rng.below(3) as usize];
        match write_wav_with(&wav, &WriteOptions { extensible: ext }) {
            Ok(f) => {
                assert!(wav.validate().is_ok());
                let back = read_wav(&f).expect("written file must read");
                assert_eq!(write_wav_with(&back, &WriteOptions { extensible: ext }).unwrap(), f);
                written += 1;
            }
            Err(_) => assert!(
                wav.validate().is_err()
                    || (ext == Extensible::Never && (wav.valid_bits != container || wav.channel_mask != 0))
            ),
        }
    }
    println!("writer: {iters} inputs, {written} written");
    assert!(written > 0);
}
