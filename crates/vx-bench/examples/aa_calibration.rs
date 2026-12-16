//! A/A noise calibration (report 07 §3.7, `docs/benchmarks/0002-vm-noise-calibration.md`): each
//! kernel is registered with `bench_ab` using the *same* closure for arm A and arm B, so any
//! difference between the arms is measurement noise.
//!
//! Kernels:
//! - `aa/alu`: dependent xorshift64 + popcount chain (core-bound, no memory traffic);
//! - `aa/chase`: dependent pointer chase through a 64 MiB table forming one full-period LCG cycle
//!   (latency-bound; the position carries over between iterations so the walk does not stay in a
//!   small cached prefix);
//! - `aa/stream`: read-modify-write sweep over a 16 MiB `u64` buffer (bandwidth-bound).
//!
//! Run (x86-64-v3 is the configured default target CPU of this repository):
//!
//! ```text
//! cargo build --release -p vx-bench --example aa_calibration
//! target/release/examples/aa_calibration --mode wall --invocations 10 --out <file.jsonl>
//! target/release/examples/aa_calibration --mode icount --ll 32m,8m,96m --out <file.jsonl>
//! ```

use vx_bench::{Bencher, Params, Runner, black_box};

const ALU_ROUNDS: u64 = 100_000;
/// 2^24 `u32` entries = 64 MiB.
const CHASE_LOG2: u32 = 24;
const CHASE_STEPS: u32 = 20_000;
/// 2^21 `u64` = 16 MiB.
const STREAM_LEN: usize = 1 << 21;

fn alu(b: &mut Bencher) {
    b.iter(|| {
        let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ black_box(ALU_ROUNDS);
        let mut acc = 0u64;
        for _ in 0..black_box(ALU_ROUNDS) {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            acc = acc.wrapping_add(u64::from(x.count_ones()));
        }
        acc
    });
}

/// `next[i] = (1664525 * i + 7271263) mod 2^24`: by the Hull-Dobell theorem (c odd, a - 1
/// divisible by 4) this map is a single cycle through all 2^24 entries.
fn chase_table() -> Vec<u32> {
    let mask = (1u32 << CHASE_LOG2) - 1;
    (0..1u32 << CHASE_LOG2).map(|i| i.wrapping_mul(1_664_525).wrapping_add(7_271_263) & mask).collect()
}

fn chase(b: &mut Bencher) {
    let table = chase_table();
    let mut pos = 0u32;
    b.iter(|| {
        let mut p = pos;
        for _ in 0..CHASE_STEPS {
            p = table[p as usize];
        }
        pos = p;
        p
    });
}

fn stream(b: &mut Bencher) {
    let mut buf: Vec<u64> = (0..STREAM_LEN as u64).collect();
    b.iter(|| {
        let v = black_box(&mut buf);
        for x in v.iter_mut() {
            *x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1);
        }
        v[STREAM_LEN / 2]
    });
}

fn register(r: &mut Runner) {
    // The same function is passed for both arms: this is an A/A experiment by construction.
    r.bench_ab("aa/alu", Params::new().uint("rounds", ALU_ROUNDS), alu, alu);
    r.bench_ab(
        "aa/chase",
        Params::new().uint("table_bytes", 4u64 << CHASE_LOG2).uint("steps", u64::from(CHASE_STEPS)),
        chase,
        chase,
    );
    r.bench_ab("aa/stream", Params::new().uint("bytes", 8 * STREAM_LEN as u64), stream, stream);
}

fn main() {
    vx_bench::main(register);
}

#[cfg(test)]
mod tests {
    #[test]
    fn chase_table_is_one_full_cycle() {
        let t = super::chase_table();
        let mut seen = vec![false; t.len()];
        let mut p = 0u32;
        for _ in 0..t.len() {
            assert!(!seen[p as usize]);
            seen[p as usize] = true;
            p = t[p as usize];
        }
        assert_eq!(p, 0);
    }
}
