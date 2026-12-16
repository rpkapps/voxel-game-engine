//! End-to-end self-test of the harness on three small deterministic kernels.
//!
//! ```text
//! cargo run --release -p vx-bench --example selftest -- --out -                 # wall, JSON on stdout
//! cargo run --release -p vx-bench --example selftest -- --mode icount --out -   # needs valgrind
//! cargo run --release -p vx-bench --example selftest -- --mode alloc --out -
//! ```
//!
//! Run icount mode twice: `per_iter.Ir` and the raw `counters` are identical across runs, and
//! `harness.ir_exact` is true (the N→2N and 2N→3N differences agree). The automated version of
//! this check is `tests/e2e.rs`.

use vx_bench::{Params, black_box};

#[global_allocator]
static ALLOC: vx_bench::alloc::CountingAlloc = vx_bench::alloc::CountingAlloc::new();

/// ALU-bound kernel: xorshift64 + popcount, `rounds` dependent steps.
fn alu(rounds: u64) -> u64 {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut acc = 0u64;
    for _ in 0..rounds {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        acc = acc.wrapping_add(u64::from(x.count_ones()));
    }
    acc
}

fn main() {
    vx_bench::main(|r| {
        r.bench("selftest/alu", Params::new().uint("rounds", 20_000), |b| b.iter(|| alu(black_box(20_000))));
        r.bench("selftest/setup-scale", Params::new().uint("len", 1024), |b| {
            b.iter_with_setup(
                || vec![3u64; 1024],
                |mut v| {
                    for x in &mut v {
                        *x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(7);
                    }
                    v
                },
            )
        });
        r.bench("selftest/alloc-vec", Params::new().uint("len", 100), |b| {
            b.iter(|| vec![black_box(1u8); 100])
        });
    });
}
