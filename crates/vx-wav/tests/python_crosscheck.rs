//! Cross-checks against Python's standard `wave` module (optional: skipped with a message when
//! `python3` is unavailable). The driver script is `tests/wave_check.py`.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::{Rng, python_available, scratch_dir};
use vx_wav::{Extensible, SampleFormat, Samples, Wav, WriteOptions, read_wav, write_wav_with};

fn script() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("wave_check.py")
}

fn run(mode: &str, dir: &Path) -> String {
    let out =
        Command::new("python3").arg("-I").arg(script()).arg(mode).arg(dir).output().expect("run python3");
    assert!(out.status.success(), "python failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).expect("utf-8 output")
}

fn raw(s: &Samples) -> Vec<u8> {
    let mut out = Vec::new();
    match s {
        Samples::U8(v) => out.extend_from_slice(v),
        Samples::I16(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
        Samples::I24(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes()[..3])),
        Samples::I32(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
        Samples::F32(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
        Samples::F64(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
    }
    out
}

#[test]
fn python_reads_our_pcm_files() {
    if !python_available() {
        eprintln!("SKIPPED: python3 with the wave module is not available");
        return;
    }
    let dir = scratch_dir("py-read");
    let mut rng = Rng(0xAB_CDEF);
    let mut expected = Vec::new();
    for format in [SampleFormat::U8, SampleFormat::I16, SampleFormat::I24, SampleFormat::I32] {
        for channels in [1u16, 2, 3, 6] {
            for frames in [0usize, 1, 3, 999] {
                // Auto writes WAVE_FORMAT_EXTENSIBLE for >2 channels or >16 bits; Python 3.12+
                // reads its PCM sub-format.
                for ext in [Extensible::Auto, Extensible::Never] {
                    let n = frames * usize::from(channels);
                    let samples = match format {
                        SampleFormat::U8 => Samples::U8(rng.bytes(n)),
                        SampleFormat::I16 => Samples::I16((0..n).map(|_| rng.next_u64() as i16).collect()),
                        SampleFormat::I24 => {
                            Samples::I24((0..n).map(|_| (rng.next_u64() as i32) >> 8).collect())
                        }
                        _ => Samples::I32((0..n).map(|_| rng.next_u64() as i32).collect()),
                    };
                    let rate = [8000, 44100, 48000, 192_000][rng.below(4) as usize];
                    let wav = Wav::new(channels, rate, samples).unwrap();
                    let file = write_wav_with(&wav, &WriteOptions { extensible: ext }).unwrap();
                    let name = format!("ours_{}_{channels}_{frames}_{ext:?}.wav", format.bits());
                    std::fs::write(dir.join(&name), &file).unwrap();
                    expected.push((name, wav));
                }
            }
        }
    }
    let out = run("read", &dir);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), expected.len());
    let mut checked = 0;
    for (name, wav) in &expected {
        let line = lines.iter().find(|l| l.split(' ').next() == Some(name.as_str())).expect("line for file");
        let f: Vec<&str> = line.split(' ').collect();
        assert_eq!(f[1], "ok", "python rejected {name}: {line}");
        assert_eq!(f[2].parse::<u16>().unwrap(), wav.channels, "{name}");
        assert_eq!(f[3].parse::<usize>().unwrap(), wav.format().bytes(), "{name}");
        assert_eq!(f[4].parse::<u32>().unwrap(), wav.sample_rate, "{name}");
        assert_eq!(f[5].parse::<usize>().unwrap(), wav.frames(), "{name}");
        let frames = std::fs::read(dir.join(format!("{name}.raw"))).unwrap();
        assert_eq!(frames, raw(&wav.samples), "{name}: frames differ");
        checked += 1;
    }
    assert_eq!(checked, 4 * 4 * 4 * 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn we_read_python_files_bit_exactly() {
    if !python_available() {
        eprintln!("SKIPPED: python3 with the wave module is not available");
        return;
    }
    let dir = scratch_dir("py-write");
    let out = run("write", &dir);
    let names: Vec<&str> = out.lines().collect();
    assert_eq!(names.len(), 4 * 4 * 5);
    for name in names {
        let file = std::fs::read(dir.join(format!("{name}.wav"))).unwrap();
        let frames = std::fs::read(dir.join(format!("{name}.raw"))).unwrap();
        let wav = read_wav(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
        let parts: Vec<usize> = name.split('_').skip(1).map(|p| p.parse().unwrap()).collect();
        let (sw, nch, nframes) = (parts[0], parts[1], parts[2]);
        assert_eq!(wav.format().bytes(), sw, "{name}");
        assert_eq!(usize::from(wav.channels), nch, "{name}");
        assert_eq!(wav.frames(), nframes, "{name}");
        assert_eq!(usize::from(wav.valid_bits), sw * 8, "{name}");
        assert_eq!(raw(&wav.samples), frames, "{name}: samples differ");

        // Python writes the plain 44-byte header and no pad byte after odd data; our writer in
        // `Never` mode produces the same bytes plus the pad byte (and RIFF size + 1).
        let ours = write_wav_with(&wav, &WriteOptions { extensible: Extensible::Never }).unwrap();
        if frames.len().is_multiple_of(2) {
            assert_eq!(ours, file, "{name}: re-written file differs");
        } else {
            let mut padded = file.clone();
            padded.push(0);
            let size = u32::from_le_bytes(padded[4..8].try_into().unwrap()) + 1;
            padded[4..8].copy_from_slice(&size.to_le_bytes());
            assert_eq!(ours, padded, "{name}: re-written file differs");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
