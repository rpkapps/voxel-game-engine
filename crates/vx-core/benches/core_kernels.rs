//! vx-core kernel benchmarks for the vx-bench harness (`docs/benchmarks/0005-m0-icount-ll-pins.md`).
//!
//! Every kernel is sized so that one iteration executes at least about 10^5 instructions, and
//! every iteration does exactly the same work (no state that drifts between iterations), so the
//! icount N/2N/3N differences are exactly linear. Inputs are generated deterministically from
//! `vx_core::Rng` inside each benchmark's closure, before `iter`, so they are outside the
//! measurement and only the selected benchmark builds its inputs.
//!
//! Run (x86-64-v3 is the configured target CPU of this repository; see the record for the exact
//! build command). Always pass `--out` (or set `VX_BENCH_OUT`): vx-bench has no default
//! destination, and under `cargo bench` a relative `--out` path resolves in `crates/vx-core/`.
//!
//! ```text
//! cargo bench -p vx-core --bench core_kernels -- --list
//! <binary> --mode icount --icount-iters 8 --ll 9m,16m,32m --out <file.jsonl>
//! <binary> --mode alloc --out <file.jsonl>
//! ```

use std::hash::{Hash, Hasher};

use vx_bench::{Bencher, Params, Runner, black_box};
use vx_core::dmath;
use vx_core::{Handle, Pool, Rng, StableHasher, morton, xxh64};

// The counting allocator is required by alloc mode. Outside alloc mode it is disabled and costs
// two relaxed atomic loads per allocator call, which are included in the icount numbers.
#[global_allocator]
static ALLOC: vx_bench::alloc::CountingAlloc = vx_bench::alloc::CountingAlloc::new();

/// Seed of every input generator in this file.
const SEED: u64 = 0x5EED_0005_C0DE_0001;

/// Number of dmath inputs and Morton keys per iteration.
const N_INPUTS: usize = 4096;

/// Base parameters of every benchmark in this file. `GLIBC_TUNABLES` changes glibc's allocator and
/// with it the instruction counts of allocating code, so when it is set it is recorded as a
/// parameter: the gate then never matches such a record with one measured without it.
fn base_params() -> Params {
    match std::env::var("GLIBC_TUNABLES") {
        Ok(v) => Params::new().str("env_glibc_tunables", &v),
        Err(_) => Params::new(),
    }
}

/// `len` deterministic pseudo-random bytes.
fn random_bytes(len: usize, stream: u32) -> Vec<u8> {
    let mut rng = Rng::new(SEED, 0, stream);
    let mut v = Vec::with_capacity(len + 8);
    while v.len() < len {
        v.extend_from_slice(&rng.next_u64().to_le_bytes());
    }
    v.truncate(len);
    v
}

/// One iteration hashes the buffer `reps` times with seeds `0..reps`.
fn bench_xxh64(r: &mut Runner, id: &str, bytes: usize, reps: u64, note: Option<&str>) {
    let mut params = base_params().uint("bytes", bytes as u64).uint("reps", reps);
    if let Some(n) = note {
        params = params.str("note", n);
    }
    r.bench(id, params, |b: &mut Bencher| {
        let data = random_bytes(bytes, 1);
        b.iter(|| {
            let d = black_box(&data[..]);
            let mut acc = 0u64;
            for seed in 0..reps {
                acc ^= xxh64(d, seed);
            }
            acc
        });
    });
}

/// A record with fields of several widths; `derive(Hash)` writes each field with one fixed-width
/// `write_*` call (no integer slices, which std would hash as raw native-endian bytes).
#[derive(Clone, Copy, Hash)]
struct Rec {
    id: u32,
    x: i32,
    y: i32,
    z: i32,
    material: u16,
    flags: u8,
    mass: u64,
}

fn bench_stable_hasher(r: &mut Runner) {
    const RECORDS: usize = 4096;
    let params = base_params().uint("records", RECORDS as u64).str("fields", "u32,i32,i32,i32,u16,u8,u64");
    r.bench("core/stable-hasher/struct-stream", params, |b| {
        let mut rng = Rng::new(SEED, 0, 2);
        let recs: Vec<Rec> = (0..RECORDS as u32)
            .map(|id| Rec {
                id,
                x: rng.range_i32(-1 << 20, 1 << 20),
                y: rng.range_i32(-1 << 20, 1 << 20),
                z: rng.range_i32(-1 << 20, 1 << 20),
                material: rng.next_u32() as u16,
                flags: rng.next_u32() as u8,
                mass: rng.next_u64(),
            })
            .collect();
        b.iter(|| {
            let mut h = StableHasher::new();
            for rec in black_box(&recs) {
                rec.hash(&mut h);
            }
            h.finish()
        });
    });
}

fn bench_rng(r: &mut Runner) {
    const DRAWS: u64 = 1 << 16;
    r.bench("core/rng/u64", base_params().uint("draws", DRAWS), |b| {
        b.iter(|| {
            let mut rng = Rng::new(black_box(SEED), 7, 3);
            let mut acc = 0u64;
            for _ in 0..DRAWS {
                acc ^= rng.next_u64();
            }
            acc
        });
    });
    r.bench("core/rng/f32", base_params().uint("draws", DRAWS), |b| {
        b.iter(|| {
            let mut rng = Rng::new(black_box(SEED), 7, 4);
            let mut acc = 0u32;
            for _ in 0..DRAWS {
                acc = acc.wrapping_add(rng.next_f32().to_bits());
            }
            acc
        });
    });
}

/// Inputs uniform in `[lo, hi)`.
fn uniform_f64(lo: f64, hi: f64, stream: u32) -> Vec<f64> {
    let mut rng = Rng::new(SEED, 0, stream);
    (0..N_INPUTS).map(|_| rng.range_f64(lo, hi)).collect()
}

/// Inputs `m · 2^e` with a uniform random significand and `e` uniform in `[-20, 20]`, i.e.
/// log-uniform over `[2^-20, 2^21)`. Built from bits, so no libm is involved.
fn log_uniform_f64(stream: u32) -> Vec<f64> {
    let mut rng = Rng::new(SEED, 0, stream);
    (0..N_INPUTS)
        .map(|_| {
            let e = rng.range_i64(-20, 21);
            f64::from_bits(((1023 + e) as u64) << 52 | (rng.next_u64() >> 12))
        })
        .collect()
}

/// Sums the bit patterns of `f` over `xs` (wrapping), so every result is consumed.
fn bench_unary_f64(r: &mut Runner, id: &str, domain: &str, xs: fn() -> Vec<f64>, f: impl Fn(f64) -> f64) {
    let params = base_params().uint("inputs", N_INPUTS as u64).str("domain", domain);
    r.bench(id, params, |b| {
        let xs = xs();
        b.iter(|| {
            let mut acc = 0u64;
            for &x in black_box(&xs) {
                acc = acc.wrapping_add(f(x).to_bits());
            }
            acc
        });
    });
}

/// The `f32` inputs are the `f64` inputs rounded to `f32` (same domains).
fn bench_unary_f32(r: &mut Runner, id: &str, domain: &str, xs: fn() -> Vec<f64>, f: impl Fn(f32) -> f32) {
    let params = base_params().uint("inputs", N_INPUTS as u64).str("domain", domain);
    r.bench(id, params, |b| {
        let xs: Vec<f32> = xs().into_iter().map(|x| x as f32).collect();
        b.iter(|| {
            let mut acc = 0u32;
            for &x in black_box(&xs) {
                acc = acc.wrapping_add(f(x).to_bits());
            }
            acc
        });
    });
}

fn trig_inputs() -> Vec<f64> {
    uniform_f64(-100.0, 100.0, 10)
}

fn exp_inputs() -> Vec<f64> {
    uniform_f64(-80.0, 80.0, 11)
}

fn ln_inputs() -> Vec<f64> {
    log_uniform_f64(12)
}

fn bench_dmath(r: &mut Runner) {
    const TRIG: &str = "uniform [-100, 100)";
    const EXP: &str = "uniform [-80, 80)";
    const LN: &str = "log-uniform [2^-20, 2^21)";
    bench_unary_f64(r, "core/dmath/f64/sin", TRIG, trig_inputs, dmath::f64::sin);
    bench_unary_f64(r, "core/dmath/f64/cos", TRIG, trig_inputs, dmath::f64::cos);
    bench_unary_f64(r, "core/dmath/f64/exp", EXP, exp_inputs, dmath::f64::exp);
    bench_unary_f64(r, "core/dmath/f64/ln", LN, ln_inputs, dmath::f64::ln);
    bench_unary_f32(r, "core/dmath/f32/sin", TRIG, trig_inputs, dmath::f32::sin);
    bench_unary_f32(r, "core/dmath/f32/cos", TRIG, trig_inputs, dmath::f32::cos);
    bench_unary_f32(r, "core/dmath/f32/exp", EXP, exp_inputs, dmath::f32::exp);
    bench_unary_f32(r, "core/dmath/f32/ln", LN, ln_inputs, dmath::f32::ln);
}

/// `N_INPUTS` keys with each axis uniform in `[0, 2^21)`.
fn morton_keys() -> Vec<(u32, u32, u32)> {
    let mut rng = Rng::new(SEED, 0, 20);
    (0..N_INPUTS).map(|_| (rng.below_u32(1 << 21), rng.below_u32(1 << 21), rng.below_u32(1 << 21))).collect()
}

/// One pass over 4,096 keys is about 7 * 10^4 instructions, so an iteration makes `PASSES` passes.
fn bench_morton(r: &mut Runner) {
    const PASSES: u64 = 2;
    let params =
        || base_params().uint("keys", N_INPUTS as u64).uint("bits_per_axis", 21).uint("passes", PASSES);
    r.bench("core/morton/encode3", params(), |b| {
        let keys = morton_keys();
        b.iter(|| {
            let mut acc = 0u64;
            for _ in 0..PASSES {
                for &(x, y, z) in black_box(&keys) {
                    acc = acc.wrapping_add(morton::encode3(x, y, z));
                }
            }
            acc
        });
    });
    r.bench("core/morton/decode3", params(), |b| {
        let codes: Vec<u64> = morton_keys().into_iter().map(|(x, y, z)| morton::encode3(x, y, z)).collect();
        for (&c, k) in codes.iter().zip(morton_keys()) {
            assert_eq!(morton::decode3(c), k, "Morton round trip");
        }
        b.iter(|| {
            let mut acc = 0u32;
            for _ in 0..PASSES {
                for &c in black_box(&codes) {
                    let (x, y, z) = morton::decode3(c);
                    acc = acc.wrapping_add(x ^ y.rotate_left(11) ^ z.rotate_left(22));
                }
            }
            acc
        });
    });
}

/// Pool churn: a pool of `LIVE` values; one iteration removes `CHURN` of them in a fixed
/// pseudo-random order of slot indices and inserts `CHURN` new values. The lowest-free-index
/// rule refills exactly the freed slots, so every iteration performs the same operation sequence
/// on the same occupancy (only generations grow).
fn bench_pool(r: &mut Runner) {
    const LIVE: usize = 4096;
    const CHURN: usize = 2048;
    let params = base_params().uint("live", LIVE as u64).uint("churn", CHURN as u64).str("value", "u64");
    r.bench("core/pool/churn", params, |b| {
        let mut pool: Pool<u64> = Pool::with_capacity(LIVE);
        let mut handles: Vec<Handle<u64>> = (0..LIVE as u64).map(|v| pool.insert(v)).collect();
        for (i, h) in handles.iter().enumerate() {
            assert_eq!(h.index() as usize, i, "a fresh pool assigns indices 0, 1, 2, ...");
        }
        let mut order: Vec<u32> = (0..LIVE as u32).collect();
        Rng::new(SEED, 0, 30).shuffle(&mut order);
        order.truncate(CHURN);
        let mut next = LIVE as u64;
        b.iter(|| {
            let mut acc = 0u64;
            for &i in black_box(&order) {
                acc = acc.wrapping_add(pool.remove(handles[i as usize]).expect("live handle"));
            }
            for _ in 0..CHURN {
                let h = pool.insert(next);
                next += 1;
                handles[h.index() as usize] = h;
            }
            debug_assert_eq!(pool.len(), LIVE);
            acc
        });
    });
}

fn register(r: &mut Runner) {
    // 64 KiB: one XXH64 pass is about 5 * 10^4 instructions, so an iteration hashes it 4 times.
    bench_xxh64(r, "core/xxh64/64KiB", 64 << 10, 4, Some("4 passes (seeds 0..4) per iteration"));
    bench_xxh64(r, "core/xxh64/4MiB", 4 << 20, 1, None);
    // Larger than the 9 MiB LL pin and smaller than the 16 MiB one: a control that the pins differ.
    bench_xxh64(r, "core/xxh64/12MiB", 12 << 20, 1, Some("LL-pin control: between the 9 and 16 MiB pins"));
    bench_stable_hasher(r);
    bench_rng(r);
    bench_dmath(r);
    bench_morton(r);
    bench_pool(r);
}

fn main() {
    // `cargo test --benches` and `cargo test --all-targets` build bench targets in the test profile
    // and run them without arguments. vx-bench then measures and writes nothing (erratum 14(c),
    // 2026-12-16); until then it ran every benchmark in wall mode and appended the results to
    // docs/benchmarks/results/, hence this guard (b1782da), which returns first in debug builds.
    // Release builds lack it. It follows all panic locations of the file: their code is unchanged.
    #[cfg(debug_assertions)]
    if std::env::args_os().len() <= 1 {
        eprintln!("core_kernels: debug build run without arguments (as `cargo test` does): nothing measured");
        eprintln!(
            "  run `cargo bench -p vx-core --bench core_kernels -- --out <file.jsonl>` or pass options"
        );
        return;
    }
    vx_bench::main(register);
}
