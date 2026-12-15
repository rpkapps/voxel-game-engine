//! Shared helpers for vx-image integration tests.
#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

/// SplitMix64: small deterministic generator for test data.
pub struct Rng(pub u64);

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in `0..n` (n > 0).
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }
    pub fn byte(&mut self) -> u8 {
        self.next_u64() as u8
    }
    pub fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.byte()).collect()
    }
}

/// Directory holding the committed fixtures.
pub fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

/// `true` if `python3` can be started. Tests that need it skip (and say so) otherwise.
pub fn python_available() -> bool {
    Command::new("python3").arg("-c").arg("import zlib").output().map(|o| o.status.success()).unwrap_or(false)
}

/// A fresh scratch directory under the system temp dir, unique per test name and process.
pub fn scratch_dir(test: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vx-image-test-{}-{}", test, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("create scratch dir");
    d
}

/// Number of fuzz iterations: `base` in optimised builds, `base / 4` otherwise, overridable
/// with the `VX_FUZZ_ITERS` environment variable.
pub fn fuzz_iters(base: usize) -> usize {
    if let Some(n) = std::env::var("VX_FUZZ_ITERS").ok().and_then(|s| s.parse().ok()) {
        return n;
    }
    if cfg!(debug_assertions) { base / 4 } else { base }
}

/// Applies 1-4 random mutations: bit flips, byte overwrites, truncation, insertion, deletion,
/// duplication of a range, or overwriting a 4-byte field with an extreme value.
pub fn mutate(rng: &mut Rng, data: &[u8]) -> Vec<u8> {
    let mut v = data.to_vec();
    let n_mut = 1 + rng.below(4);
    for _ in 0..n_mut {
        if v.is_empty() {
            v.push(rng.byte());
            continue;
        }
        let len = v.len() as u64;
        match rng.below(8) {
            0 | 1 => {
                let i = rng.below(len) as usize;
                v[i] ^= 1 << rng.below(8);
            }
            2 => {
                let i = rng.below(len) as usize;
                v[i] = rng.byte();
            }
            3 => {
                let cut = rng.below(len) as usize;
                v.truncate(cut);
            }
            4 => {
                let i = rng.below(len + 1) as usize;
                let k = 1 + rng.below(8) as usize;
                let extra = rng.bytes(k);
                v.splice(i..i, extra);
            }
            5 => {
                let i = rng.below(len) as usize;
                let j = (i + 1 + rng.below(16) as usize).min(v.len());
                v.drain(i..j);
            }
            6 => {
                let i = rng.below(len) as usize;
                let j = (i + 1 + rng.below(64) as usize).min(v.len());
                let dup = v[i..j].to_vec();
                v.splice(j..j, dup);
            }
            _ => {
                if v.len() >= 4 {
                    let i = rng.below(len - 3) as usize;
                    let val: u32 = match rng.below(4) {
                        0 => 0,
                        1 => u32::MAX,
                        2 => 0x7FFF_FFFF,
                        _ => rng.next_u64() as u32,
                    };
                    v[i..i + 4].copy_from_slice(&val.to_be_bytes());
                }
            }
        }
    }
    v
}
