//! CAL-1: the CPU calibration kernel suite (docs/ACCEPTANCE.md §1.6, ADR 0004 §6, SYN §3.2).
//! Record, protocol and the conversion-factor proposal: `docs/benchmarks/0006-cal1-vm-half.md`.
//! Driver on this VM: `tools/m0/gate5-cal1.sh`.
//!
//! CAL-1 runs the same single-threaded kernels on this VM and on tier PCs; the per-kernel time
//! ratios give a per-tier conversion factor with a range. Every kernel
//!
//! - builds its input from a fixed seed with integer arithmetic (the f32 inputs are 24-bit
//!   integers scaled by 2^-23 and shifted by 1, which is exact in f32) and checks an **input
//!   fingerprint** against a golden constant before it is measured;
//! - checks the **checksum of its first iteration** against a golden constant;
//! - checks invariants **after** the measurement: the state is restored, or equals the state
//!   predicted in closed form from the number of iterations run, or the outputs equal a simple
//!   reference implementation run during setup;
//! - panics on any mismatch, so the harness refuses to record (the child process fails).
//!
//! The goldens are compiled in, so equal checksums across runs, modes, build profiles and
//! machines are enforced by every invocation, not only by the tests.
//!
//! | id | one iteration | working set | stresses |
//! |---|---|---|---|
//! | `cal1/popcount` | per 512-bit brick mask (8 × `u64`, bit `x + 8y` of word `z`) of 1,024 bricks: solid count, exposed +x/+y/+z faces, overlap with a second mask set | 128 KiB (2 × 1,024 × 64 B) | popcount, shifts and masks; L1/L2 loads |
//! | `cal1/chase-4m` | 65,536 dependent loads through a random single cycle (Fisher–Yates order, SplitMix64) of 2^20 `u32` | 4 MiB table (+4 MiB order array, read only by the checks) | load latency at 4 MiB, TLB |
//! | `cal1/chase-64m` | the same with 2^24 `u32` | 64 MiB table (+64 MiB order array) | load latency at 64 MiB, TLB |
//! | `cal1/stream-256m` | read-modify-write sweep `x += K` with a running sum over 2^25 `u64` | 256 MiB | memory bandwidth (read + write) |
//! | `cal1/branchy-rle` | decodes 4,096 run-length-encoded voxel columns of height 256 (1- or 2-byte tokens): material histogram, column tops, air-to-solid events | 162 KiB (92 KiB stream, 61 KiB events, 8 KiB tops) | data-dependent branches, scalar integer code |
//! | `cal1/f32-l1` | 64 passes of `z = a·x + y` and `Σ z·w` over 1,024 `f32` in 16 fixed lanes | 16 KiB (4 × 4 KiB) | f32 mul/add, auto-vectorised (AVX2 at x86-64-v3); L1 |
//! | `cal1/f32-l2` | 8 passes over 8,192 `f32` (same element count) | 128 KiB (4 × 32 KiB) | the same from L2 |
//! | `cal1/voxel-edit` | 16 sphere carve/fill edits (r = 3–10) on a 128³ voxel world of 4,096 bricks looked up in an open-addressing hash table, then undo from a log | 352 KiB (256 KiB masks, 96 KiB table) + undo log (≤ 72 KiB) | mixed: hashing and probing, integer sqrt, branches, mask ops, popcount |
//!
//! Each kernel is registered with `bench_ab` and the same function for both arms (an A/A pair),
//! so wall mode interleaves invocations ABAB and every record set carries an in-session noise
//! check (the A/A ratio). The f32 kernels fix the evaluation order (16 lanes, then a fixed
//! tree), and Rust never contracts `a * b + c` into FMA, so their checksums do not depend on the
//! vector width (ADR 0002 §3, §4). Checked: the scalar test reference, the x86-64-v3 build (8-wide
//! `ymm`) and two AVX-512 builds (one with 16-wide `zmm` f32 code) give the goldens
//! (docs/benchmarks/0006-cal1-vm-half.md, "Build variants").
//!
//! Extra flags, handled before the harness parses the arguments (the harness never passes them
//! to its child processes):
//!
//! - `--goldens`: prints one JSON line per kernel with the computed and golden input
//!   fingerprint and first checksum and the result of the post-checks, which run after
//!   [`GOLDEN_CALLS`] calls (so a kernel whose later calls go wrong is caught here too, not only
//!   by the post-checks of the measured modes); exit status 1 on any mismatch.
//!   `tools/m0/gate5-cal1.sh reference` compares this output with an independent Python
//!   re-implementation of every kernel's input and first checksum.
//! - `--cpuid [PATH]`: prints (and writes to PATH) a JSON description of the CPU read with the
//!   CPUID instruction, including the hybrid core type of the logical CPU it runs on. It works
//!   on any x86-64 OS, so it also describes Windows machines, where vx-bench's machine record
//!   (read from `/proc`) is "unknown".
//!
//! ```text
//! cargo build --release -p vx-bench --example cal1
//! target/release/examples/cal1 --goldens
//! target/release/examples/cal1 --mode wall --invocations 5 --out cal1-wall.jsonl
//! target/release/examples/cal1 --mode icount --ll 32m --icount-iters 16 --out cal1-icount.jsonl
//! target/release/examples/cal1 --mode alloc --out cal1-alloc.jsonl
//! ```

use std::marker::PhantomData;
use vx_bench::json::{Json, ObjBuilder};
use vx_bench::rng::SplitMix64;
use vx_bench::{Bencher, Params, Runner, black_box};

/// The counting allocator makes `--mode alloc` work. Counting is off outside alloc mode, and the
/// measured loops do not allocate (alloc mode checks this).
#[global_allocator]
static ALLOC: vx_bench::alloc::CountingAlloc = vx_bench::alloc::CountingAlloc::new();

// ------------------------------------------------------------------------------------------
// Goldens
// ------------------------------------------------------------------------------------------

/// Expected values of one kernel: the fingerprint of the input built by `setup` and the
/// checksum returned by the first call of `run`.
#[derive(Clone, Copy, Debug)]
struct Golden {
    id: &'static str,
    input: u64,
    first: u64,
}

/// Produced by `cal1 --goldens` (release profile, opt-level 3, x86-64-v3) and checked by the
/// tests, which run in the test profile (opt-level 1) and in release, so code generated at both
/// optimisation levels computes the same values bit for bit.
const GOLDENS: &[Golden] = &[
    Golden { id: Popcount::ID, input: 0xB482_01D3_E978_5F85, first: 0x07CD_8476_0283_E114 },
    Golden { id: Chase4m::ID, input: 0x6830_2427_3C3E_8DE3, first: 0x0000_0000_0002_6DA6 },
    Golden { id: Chase64m::ID, input: 0x01B0_8EE7_A952_B43C, first: 0x0000_0000_001B_C345 },
    Golden { id: Stream::ID, input: 0x24CD_EA55_54CB_6E67, first: 0x1A33_020B_2700_0000 },
    Golden { id: Rle::ID, input: 0x6C52_F63D_CB5D_4E37, first: 0x0BE7_3197_F2EA_735B },
    Golden { id: F32L1::ID, input: 0x6767_A1FF_B9FB_F923, first: 0x0000_0000_4511_CF65 },
    Golden { id: F32L2::ID, input: 0x57D0_CFE5_2730_41A1, first: 0x0000_0000_C42D_5696 },
    Golden { id: VoxelEdit::ID, input: 0xF851_F1C5_2640_8133, first: 0x1AF6_5FDA_1CA9_EE06 },
];

fn golden(id: &str) -> Golden {
    *GOLDENS.iter().find(|g| g.id == id).unwrap_or_else(|| panic!("no golden for {id}"))
}

fn hex(v: u64) -> String {
    format!("{v:#018x}")
}

// ------------------------------------------------------------------------------------------
// Fingerprints
// ------------------------------------------------------------------------------------------

const FNV_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

/// One FNV-1a step over a whole word. For a fixed `h` it is a bijection in `v` (xor, then a
/// multiplication by an odd constant), so a change in any single word changes the result.
fn mix(h: u64, v: u64) -> u64 {
    (h ^ v).wrapping_mul(FNV_PRIME)
}

/// Fingerprint of a word sequence: four interleaved FNV-1a lanes (for instruction-level
/// parallelism), then the lanes and the length mixed in a fixed order.
fn fingerprint(words: impl Iterator<Item = u64>) -> u64 {
    let mut h = [FNV_OFFSET, FNV_OFFSET ^ 1, FNV_OFFSET ^ 2, FNV_OFFSET ^ 3];
    let mut n = 0u64;
    for (i, w) in words.enumerate() {
        h[i & 3] = mix(h[i & 3], w);
        n += 1;
    }
    h.iter().fold(mix(FNV_OFFSET, n), |acc, &l| mix(acc, l))
}

// ------------------------------------------------------------------------------------------
// Kernel interface
// ------------------------------------------------------------------------------------------

/// One CAL-1 kernel.
trait Kernel: Sized {
    const ID: &'static str;
    /// Builds the input from the kernel's fixed seed (not measured).
    fn setup() -> Self;
    /// Benchmark parameters recorded with every result (sizes, seed, what it stresses).
    fn params() -> Params;
    /// Fingerprint of the input built by `setup`, before any `run`.
    fn input_fingerprint(&self) -> u64;
    /// One measured iteration; returns its checksum.
    fn run(&mut self) -> u64;
    /// Invariants after `run` has been called at least once.
    fn verify(&mut self) -> Result<(), String>;
}

/// The benchmark body of every kernel: setup and golden checks, the measured loop, post-checks.
/// Any mismatch panics, which makes the child process fail, so nothing is recorded.
fn measure<K: Kernel>(b: &mut Bencher) {
    let mut k = K::setup();
    let g = golden(K::ID);
    let fp = k.input_fingerprint();
    assert!(
        fp == g.input,
        "{}: input fingerprint {} != golden {}; this build or machine generated different input \
         data, so the run is invalid",
        K::ID,
        hex(fp),
        hex(g.input)
    );
    let first = k.run();
    assert!(
        first == g.first,
        "{}: first checksum {} != golden {}; the kernel computes something different here, so the \
         run is invalid",
        K::ID,
        hex(first),
        hex(g.first)
    );
    b.iter(|| k.run());
    if let Err(e) = k.verify() {
        panic!("{}: check after the measurement failed: {e}", K::ID);
    }
}

fn register_kernel<K: Kernel>(r: &mut Runner) {
    let g = golden(K::ID);
    let params = K::params().str("golden_input", &hex(g.input)).str("golden_checksum", &hex(g.first));
    r.bench_ab(K::ID, params, measure::<K>, measure::<K>);
}

fn register(r: &mut Runner) {
    register_kernel::<Popcount>(r);
    register_kernel::<Chase4m>(r);
    register_kernel::<Chase64m>(r);
    register_kernel::<Stream>(r);
    register_kernel::<Rle>(r);
    register_kernel::<F32L1>(r);
    register_kernel::<F32L2>(r);
    register_kernel::<VoxelEdit>(r);
}

// ------------------------------------------------------------------------------------------
// cal1/popcount
// ------------------------------------------------------------------------------------------

const POP_BRICKS: usize = 1024;
/// Clears bit 7 of every byte: the +x neighbour of `x = 7` lies outside the brick.
const NOT_X7: u64 = 0x7F7F_7F7F_7F7F_7F7F;

/// Brick-mask statistics over two sets of 512-bit masks (bit `x + 8y` of word `z`).
#[derive(Debug)]
struct Popcount {
    a: Vec<[u64; 8]>,
    b: Vec<[u64; 8]>,
}

/// A random brick: empty, full, sparse (25 %), half (50 %), dense (75 %) or a terrain column.
fn random_brick(rng: &mut SplitMix64) -> [u64; 8] {
    let class = rng.below(6);
    let height = rng.below(9) as usize;
    std::array::from_fn(|z| match class {
        0 => 0,
        1 => u64::MAX,
        2 => rng.next_u64() & rng.next_u64(),
        3 => rng.next_u64(),
        4 => rng.next_u64() | rng.next_u64(),
        _ => {
            if z < height {
                u64::MAX
            } else {
                0
            }
        }
    })
}

/// (solid voxels, exposed +x/+y/+z faces, voxels also set in the second mask).
fn brick_stats(a: &[u64; 8], b: &[u64; 8]) -> (u64, u64, u64) {
    let (mut solid, mut faces, mut overlap) = (0u64, 0u64, 0u64);
    for z in 0..8 {
        let v = a[z];
        let above = if z < 7 { a[z + 1] } else { 0 };
        let nx = (v >> 1) & NOT_X7;
        let ny = v >> 8;
        solid += u64::from(v.count_ones());
        faces += u64::from((v & !nx).count_ones())
            + u64::from((v & !ny).count_ones())
            + u64::from((v & !above).count_ones());
        overlap += u64::from((v & b[z]).count_ones());
    }
    (solid, faces, overlap)
}

/// Packs the three counts into one checksum (each fits in 21 bits for 1,024 bricks).
fn pack_counts(solid: u64, faces: u64, overlap: u64) -> u64 {
    solid | faces << 21 | overlap << 42
}

impl Kernel for Popcount {
    const ID: &'static str = "cal1/popcount";

    fn setup() -> Self {
        let mut rng = SplitMix64::new(0xCA11_0001);
        let a = (0..POP_BRICKS).map(|_| random_brick(&mut rng)).collect();
        let b = (0..POP_BRICKS).map(|_| random_brick(&mut rng)).collect();
        Popcount { a, b }
    }

    fn params() -> Params {
        Params::new()
            .uint("bricks", POP_BRICKS as u64)
            .uint("working_set_bytes", 2 * 64 * POP_BRICKS as u64)
            .str("stresses", "popcount, shifts and masks over 512-bit brick masks; L1/L2")
    }

    fn input_fingerprint(&self) -> u64 {
        fingerprint(self.a.iter().chain(&self.b).flatten().copied())
    }

    fn run(&mut self) -> u64 {
        let s = black_box(&*self);
        let (mut solid, mut faces, mut overlap) = (0u64, 0u64, 0u64);
        for (a, b) in s.a.iter().zip(&s.b) {
            let (so, fa, ov) = brick_stats(a, b);
            solid += so;
            faces += fa;
            overlap += ov;
        }
        pack_counts(solid, faces, overlap)
    }

    fn verify(&mut self) -> Result<(), String> {
        // The kernel only reads its input, so another call must give the golden checksum.
        let c = self.run();
        let g = golden(Self::ID).first;
        if c == g { Ok(()) } else { Err(format!("checksum {} != golden {}", hex(c), hex(g))) }
    }
}

// ------------------------------------------------------------------------------------------
// cal1/chase-4m, cal1/chase-64m
// ------------------------------------------------------------------------------------------

/// Dependent loads per iteration.
const CHASE_STEPS: u32 = 1 << 16;

/// Size and identity of a pointer-chase kernel.
trait ChaseSize {
    const ID: &'static str;
    const LOG2: u32;
    const SEED: u64;
}

#[derive(Debug)]
struct Size4m;
impl ChaseSize for Size4m {
    const ID: &'static str = "cal1/chase-4m";
    const LOG2: u32 = 20;
    const SEED: u64 = 0xCA11_0002;
}

#[derive(Debug)]
struct Size64m;
impl ChaseSize for Size64m {
    const ID: &'static str = "cal1/chase-64m";
    const LOG2: u32 = 24;
    const SEED: u64 = 0xCA11_0003;
}

/// Pointer chase through `next`, a single cycle visiting the entries in the order `order`.
/// The position carries over between iterations, so the walk covers the whole table instead of
/// a cached prefix.
#[derive(Debug)]
struct Chase<S> {
    next: Vec<u32>,
    /// `order[j]` is the entry visited `j` steps after `order[0]` (used only by the checks).
    order: Vec<u32>,
    pos: u32,
    calls: u64,
    _size: PhantomData<S>,
}

type Chase4m = Chase<Size4m>;
type Chase64m = Chase<Size64m>;

/// A uniformly random cyclic permutation of `0..2^log2`: Fisher–Yates shuffles the visiting
/// order, then each entry points to its successor in that order (the last to the first).
fn chase_tables(log2: u32, seed: u64) -> (Vec<u32>, Vec<u32>) {
    let n = 1usize << log2;
    let mut order: Vec<u32> = (0..n as u32).collect();
    let mut rng = SplitMix64::new(seed);
    for i in (1..n).rev() {
        let j = rng.index(i + 1);
        order.swap(i, j);
    }
    let mut next = vec![0u32; n];
    for j in 0..n {
        next[order[j] as usize] = order[(j + 1) & (n - 1)];
    }
    (next, order)
}

impl<S: ChaseSize> Kernel for Chase<S> {
    const ID: &'static str = S::ID;

    fn setup() -> Self {
        let (next, order) = chase_tables(S::LOG2, S::SEED);
        let pos = order[0];
        Chase { next, order, pos, calls: 0, _size: PhantomData }
    }

    fn params() -> Params {
        Params::new()
            .uint("entries", 1u64 << S::LOG2)
            .uint("steps", u64::from(CHASE_STEPS))
            .uint("working_set_bytes", 4u64 << S::LOG2)
            .uint("seed", S::SEED)
            .str("stresses", "dependent load latency through a random single cycle; TLB")
    }

    fn input_fingerprint(&self) -> u64 {
        mix(fingerprint(self.next.iter().map(|&v| u64::from(v))), u64::from(self.pos))
    }

    fn run(&mut self) -> u64 {
        let next = black_box(&self.next[..]);
        let mut p = self.pos;
        for _ in 0..CHASE_STEPS {
            p = next[p as usize];
        }
        self.pos = p;
        self.calls += 1;
        u64::from(p)
    }

    fn verify(&mut self) -> Result<(), String> {
        // After T steps from order[0] the walk is at order[T mod n].
        let n = 1u64 << S::LOG2;
        let t = self.calls.wrapping_mul(u64::from(CHASE_STEPS)) % n;
        let want = self.order[t as usize];
        if self.pos == want {
            Ok(())
        } else {
            Err(format!("after {} calls the position is {} instead of {want}", self.calls, self.pos))
        }
    }
}

// ------------------------------------------------------------------------------------------
// cal1/stream-256m
// ------------------------------------------------------------------------------------------

/// 2^25 `u64` = 256 MiB.
const STREAM_LOG2: u32 = 25;
const STREAM_ADD: u64 = 0x9E37_79B9_7F4A_7C15;
const STREAM_INIT_MUL: u64 = 0xD1B5_4A32_D192_ED03;

/// Read-modify-write sweep with a running sum. After `c` calls, element `i` is
/// `i·M + c·K` and the sum returned by call `c` is `S0 + c·n·K` (all mod 2^64).
#[derive(Debug)]
struct Stream {
    buf: Vec<u64>,
    sum0: u64,
    calls: u64,
    last: u64,
}

fn stream_init(i: usize) -> u64 {
    (i as u64).wrapping_mul(STREAM_INIT_MUL)
}

impl Kernel for Stream {
    const ID: &'static str = "cal1/stream-256m";

    fn setup() -> Self {
        let buf: Vec<u64> = (0..1usize << STREAM_LOG2).map(stream_init).collect();
        let sum0 = buf.iter().fold(0u64, |a, &v| a.wrapping_add(v));
        Stream { buf, sum0, calls: 0, last: 0 }
    }

    fn params() -> Params {
        Params::new()
            .uint("words", 1u64 << STREAM_LOG2)
            .uint("working_set_bytes", 8u64 << STREAM_LOG2)
            .str("stresses", "memory bandwidth: read + write of 256 MiB per iteration")
    }

    fn input_fingerprint(&self) -> u64 {
        fingerprint(self.buf.iter().copied())
    }

    fn run(&mut self) -> u64 {
        let buf = black_box(&mut self.buf[..]);
        let mut acc = 0u64;
        for x in buf.iter_mut() {
            let v = x.wrapping_add(STREAM_ADD);
            *x = v;
            acc = acc.wrapping_add(v);
        }
        self.calls += 1;
        self.last = acc;
        acc
    }

    fn verify(&mut self) -> Result<(), String> {
        let c = self.calls;
        let shift = c.wrapping_mul(STREAM_ADD);
        let want_sum = self.sum0.wrapping_add(shift << STREAM_LOG2);
        if self.last != want_sum {
            return Err(format!("sum after {c} calls is {} instead of {}", hex(self.last), hex(want_sum)));
        }
        match self.buf.iter().enumerate().find(|&(i, &v)| v != stream_init(i).wrapping_add(shift)) {
            None => Ok(()),
            Some((i, v)) => Err(format!("element {i} is {} after {c} calls", hex(*v))),
        }
    }
}

// ------------------------------------------------------------------------------------------
// cal1/branchy-rle
// ------------------------------------------------------------------------------------------

const RLE_COLS: usize = 4096;
const RLE_HEIGHT: u32 = 256;
/// Stream (94,664 B) + events (15,734 × 4 B) + tops (4,096 × 2 B) of the generated input; checked
/// by `rle_input_matches_independent_python_generator`.
const RLE_WORKING_SET_BYTES: u64 = 94_664 + 15_734 * 4 + 4_096 * 2;

/// Run-length-encoded voxel columns. Token byte `t`:
/// - `t < 0x80`: material `t >> 4` (0–7), length `(t & 15) + 1` (1–16);
/// - otherwise: material `t & 15` (0–15), length `next byte + 1` (1–256).
///
/// Material 0 is air. Runs never cross a column boundary.
#[derive(Debug)]
struct Rle {
    stream: Vec<u8>,
    tops: Vec<u16>,
    events: Vec<u32>,
    last_events: usize,
    last_hist: [u32; 16],
    reference: RleDecoded,
}

/// Decoded statistics: per-material voxel counts, per-column top (one above the highest
/// non-air voxel, 0 for an all-air column), and air-to-solid events `col << 8 | z` (a non-air
/// voxel at `z` whose voxel below is air or which is at `z = 0`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct RleDecoded {
    hist: [u32; 16],
    tops: Vec<u16>,
    events: Vec<u32>,
}

fn rle_stream(seed: u64, cols: usize) -> Vec<u8> {
    let mut rng = SplitMix64::new(seed);
    let mut s = Vec::new();
    for _ in 0..cols {
        let mut z = 0u32;
        while z < RLE_HEIGHT {
            let m = if rng.below(100) < 35 { 0u8 } else { 1 + rng.below(15) as u8 };
            let len = if rng.below(100) < 70 { 1 + rng.below(16) } else { 17 + rng.below(48) };
            let len = (len as u32).min(RLE_HEIGHT - z);
            if m < 8 && len <= 16 {
                s.push(m << 4 | (len - 1) as u8);
            } else {
                s.push(0x80 | m);
                s.push((len - 1) as u8);
            }
            z += len;
        }
    }
    s
}

/// Reference decoder: expands every column into dense voxels, then scans them.
fn rle_reference(stream: &[u8], cols: usize) -> RleDecoded {
    let mut out = RleDecoded { hist: [0; 16], tops: Vec::new(), events: Vec::new() };
    let mut p = 0usize;
    for col in 0..cols {
        let mut column: Vec<u8> = Vec::with_capacity(RLE_HEIGHT as usize);
        while column.len() < RLE_HEIGHT as usize {
            let t = stream[p];
            let (m, len) = match t {
                0x00..=0x7F => {
                    p += 1;
                    (t >> 4, usize::from(t & 15) + 1)
                }
                _ => {
                    let l = stream[p + 1];
                    p += 2;
                    (t & 15, usize::from(l) + 1)
                }
            };
            column.extend(std::iter::repeat_n(m, len));
        }
        assert_eq!(column.len(), RLE_HEIGHT as usize, "a run crosses a column boundary");
        let mut top = 0u16;
        for (z, &m) in column.iter().enumerate() {
            out.hist[usize::from(m)] += 1;
            if m != 0 {
                top = z as u16 + 1;
                if z == 0 || column[z - 1] == 0 {
                    out.events.push((col as u32) << 8 | z as u32);
                }
            }
        }
        out.tops.push(top);
    }
    assert_eq!(p, stream.len(), "trailing bytes in the stream");
    out
}

/// The measured decoder: run by run, with data-dependent branches on the token type, on air
/// versus solid and on the column end. Decodes `tops.len()` columns.
fn rle_decode(stream: &[u8], tops: &mut [u16], events: &mut [u32]) -> ([u32; 16], usize, u64) {
    let mut p = 0usize;
    let mut hist = [0u32; 16];
    let mut n_ev = 0usize;
    let mut top_sum = 0u64;
    for (col, top_out) in tops.iter_mut().enumerate() {
        let mut z = 0u32;
        let mut top = 0u32;
        let mut prev_air = true;
        while z < RLE_HEIGHT {
            let t = stream[p];
            let (m, len) = if t < 0x80 {
                p += 1;
                (t >> 4, u32::from(t & 15) + 1)
            } else {
                let l = stream[p + 1];
                p += 2;
                (t & 15, u32::from(l) + 1)
            };
            hist[usize::from(m)] += len;
            let solid = m != 0;
            if solid {
                if prev_air {
                    events[n_ev] = (col as u32) << 8 | z;
                    n_ev += 1;
                }
                top = z + len;
            }
            prev_air = !solid;
            z += len;
        }
        *top_out = top as u16;
        top_sum += u64::from(top);
    }
    let h = hist.iter().fold(FNV_OFFSET, |h, &c| mix(h, u64::from(c)));
    (hist, n_ev, mix(mix(mix(h, n_ev as u64), p as u64), top_sum))
}

impl Kernel for Rle {
    const ID: &'static str = "cal1/branchy-rle";

    fn setup() -> Self {
        let stream = rle_stream(0xCA11_0005, RLE_COLS);
        let reference = rle_reference(&stream, RLE_COLS);
        Rle {
            tops: vec![0; RLE_COLS],
            // Exactly as many slots as the reference produced: an extra event would panic.
            events: vec![0; reference.events.len()],
            last_events: 0,
            last_hist: [0; 16],
            stream,
            reference,
        }
    }

    fn params() -> Params {
        Params::new()
            .uint("columns", RLE_COLS as u64)
            .uint("height", u64::from(RLE_HEIGHT))
            .uint("working_set_bytes", RLE_WORKING_SET_BYTES)
            .str("stresses", "data-dependent branches in a voxel run-length decoder; scalar integer")
    }

    fn input_fingerprint(&self) -> u64 {
        fingerprint(self.stream.iter().map(|&b| u64::from(b)))
    }

    fn run(&mut self) -> u64 {
        let s = black_box(&mut *self);
        let (hist, n_ev, checksum) = rle_decode(&s.stream, &mut s.tops, &mut s.events);
        s.last_hist = hist;
        s.last_events = n_ev;
        checksum
    }

    fn verify(&mut self) -> Result<(), String> {
        let r = &self.reference;
        if self.last_hist != r.hist {
            return Err(format!("histogram {:?} != reference {:?}", self.last_hist, r.hist));
        }
        if self.last_events != r.events.len() || self.events != r.events {
            return Err(format!(
                "{} events differ from the reference's {}",
                self.last_events,
                r.events.len()
            ));
        }
        if self.tops != r.tops {
            return Err("column tops differ from the reference".into());
        }
        Ok(())
    }
}

// ------------------------------------------------------------------------------------------
// cal1/f32-l1, cal1/f32-l2
// ------------------------------------------------------------------------------------------

/// Fixed virtual width of the f32 accumulation (ADR 0002 §3).
const LANES: usize = 16;

/// Array length and pass count of an f32 kernel (length × passes = 65,536 elements).
trait F32Size {
    const ID: &'static str;
    const LEN: usize;
    const PASSES: usize;
    const SEED: u64;
}

#[derive(Debug)]
struct SizeL1;
impl F32Size for SizeL1 {
    const ID: &'static str = "cal1/f32-l1";
    const LEN: usize = 1024;
    const PASSES: usize = 64;
    const SEED: u64 = 0xCA11_0006;
}

#[derive(Debug)]
struct SizeL2;
impl F32Size for SizeL2 {
    const ID: &'static str = "cal1/f32-l2";
    const LEN: usize = 8192;
    const PASSES: usize = 8;
    const SEED: u64 = 0xCA11_0007;
}

/// Per pass `p`: `z = a·x + y` with `a = 1 + p/64` and the dot product `Σ z·w`, accumulated in
/// 16 lanes and reduced by a fixed tree; the pass results are summed in pass order.
#[derive(Debug)]
struct F32Axpy<S> {
    x: Vec<f32>,
    y: Vec<f32>,
    w: Vec<f32>,
    z: Vec<f32>,
    _size: PhantomData<S>,
}

type F32L1 = F32Axpy<SizeL1>;
type F32L2 = F32Axpy<SizeL2>;

/// A uniform value in [-1, 1) with 24 significant bits (exact in f32).
fn random_f32(rng: &mut SplitMix64) -> f32 {
    (rng.next_u64() >> 40) as f32 * (1.0 / 8_388_608.0) - 1.0
}

/// Sums the lanes pairwise in a fixed tree: lane l += lane l + width/2, halving the width.
fn lane_tree_sum(acc: &[f32; LANES]) -> f32 {
    let mut a = *acc;
    let mut width = LANES;
    while width > 1 {
        width /= 2;
        for l in 0..width {
            a[l] += a[l + width];
        }
    }
    a[0]
}

/// `z = a·x + y`. Not inlined, like [`dot16`], so that its vectorisation does not depend on the
/// caller: checked in the x86-64-v3 release build with `objdump -d`, the main loop uses 8-wide
/// `vmulps`/`vaddps` on `ymm` registers.
#[inline(never)]
fn axpy(a: f32, x: &[f32], y: &[f32], z: &mut [f32]) {
    for ((z, x), y) in z.iter_mut().zip(x).zip(y) {
        *z = a * x + y;
    }
}

/// Dot product in 16 lanes: lane `l` sums `z[i]·w[i]` for `i ≡ l (mod 16)` in index order.
/// Not inlined: when this loop was inlined next to [`lane_tree_sum`] (and when it was fused
/// with the AXPY), LLVM vectorised it only 2 lanes wide (`vmovsd` + `vmulps xmm`); on its own it
/// uses `ymm` registers (checked with `objdump -d` on the x86-64-v3 release build).
#[inline(never)]
fn dot16(z: &[f32], w: &[f32]) -> [f32; LANES] {
    let (zs, _) = z.as_chunks::<LANES>();
    let (ws, _) = w.as_chunks::<LANES>();
    let mut acc = [0.0f32; LANES];
    for (z, w) in zs.iter().zip(ws) {
        for l in 0..LANES {
            acc[l] += z[l] * w[l];
        }
    }
    acc
}

fn pass_scale(p: usize) -> f32 {
    1.0 + p as f32 * (1.0 / 64.0)
}

impl<S: F32Size> Kernel for F32Axpy<S> {
    const ID: &'static str = S::ID;

    fn setup() -> Self {
        assert!(S::LEN.is_multiple_of(LANES));
        let mut rng = SplitMix64::new(S::SEED);
        let x = (0..S::LEN).map(|_| random_f32(&mut rng)).collect();
        let y = (0..S::LEN).map(|_| random_f32(&mut rng)).collect();
        let w = (0..S::LEN).map(|_| random_f32(&mut rng)).collect();
        F32Axpy { x, y, w, z: vec![0.0; S::LEN], _size: PhantomData }
    }

    fn params() -> Params {
        Params::new()
            .uint("len", S::LEN as u64)
            .uint("passes", S::PASSES as u64)
            .uint("lanes", LANES as u64)
            .uint("working_set_bytes", 16 * S::LEN as u64)
            .str("stresses", "auto-vectorised f32 mul/add (AXPY + dot), fixed evaluation order")
    }

    fn input_fingerprint(&self) -> u64 {
        fingerprint(self.x.iter().chain(&self.y).chain(&self.w).map(|v| u64::from(v.to_bits())))
    }

    fn run(&mut self) -> u64 {
        let s = black_box(&mut *self);
        let mut total = 0.0f32;
        for p in 0..S::PASSES {
            axpy(pass_scale(p), &s.x, &s.y, &mut s.z);
            total += lane_tree_sum(&dot16(&s.z, &s.w));
        }
        u64::from(total.to_bits())
    }

    fn verify(&mut self) -> Result<(), String> {
        // `z` is overwritten with the same values every pass set, so another call must give the
        // golden checksum.
        let c = self.run();
        let g = golden(Self::ID).first;
        if c == g { Ok(()) } else { Err(format!("checksum {} != golden {}", hex(c), hex(g))) }
    }
}

// ------------------------------------------------------------------------------------------
// cal1/voxel-edit
// ------------------------------------------------------------------------------------------

/// Bricks per axis (16³ = 4,096 bricks of 8³ voxels: a 128³ voxel world).
const VE_BRICKS: i32 = 16;
const VE_SIZE: i32 = VE_BRICKS * 8;
/// Hash table slots (load factor 0.5).
const VE_SLOTS_LOG2: u32 = 13;
const VE_EDITS: usize = 16;
/// Undo log capacity: 16 edits × at most 4³ bricks (r ≤ 10 spans at most 21 voxels, so at most
/// 4 bricks per axis).
const VE_UNDO_CAP: usize = VE_EDITS * 64;
const EMPTY_KEY: u64 = u64::MAX;
/// Masks (4,096 × 64 B) + keys (8,192 × 8 B) + values (8,192 × 4 B) + the undo log's capacity
/// (1,024 × 72 B; only the entries of changed bricks are touched).
const VE_WORKING_SET_BYTES: u64 = 4096 * 64 + 8192 * 8 + 8192 * 4 + VE_UNDO_CAP as u64 * 72;

/// A sphere edit in voxel coordinates: carve clears, fill sets the voxels with
/// `dx² + dy² + dz² ≤ r²`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Edit {
    c: [i32; 3],
    r: i32,
    carve: bool,
}

/// Sparse-world stand-in: brick masks found through an open-addressing (linear probing) hash
/// table keyed by brick coordinates. One iteration applies 16 sphere edits, logging the old
/// mask of every changed brick, then undoes them in reverse order, so the world is the same
/// before every iteration.
#[derive(Debug)]
struct VoxelEdit {
    keys: Vec<u64>,
    vals: Vec<u32>,
    masks: Vec<[u64; 8]>,
    edits: Vec<Edit>,
    undo: Vec<(u32, [u64; 8])>,
    fp0: u64,
}

fn brick_key(b: [i32; 3]) -> u64 {
    b[0] as u64 | (b[1] as u64) << 21 | (b[2] as u64) << 42
}

fn slot_of(key: u64) -> usize {
    (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - VE_SLOTS_LOG2)) as usize
}

fn lookup(keys: &[u64], vals: &[u32], key: u64) -> Option<usize> {
    let mask = keys.len() - 1;
    let mut i = slot_of(key);
    loop {
        let k = keys[i];
        if k == key {
            return Some(vals[i] as usize);
        }
        if k == EMPTY_KEY {
            return None;
        }
        i = (i + 1) & mask;
    }
}

/// Terrain height (voxels) of column (x, y): 40–71, constant over 4 × 4 voxel tiles.
fn ve_height(x: i32, y: i32) -> i32 {
    40 + (mix(FNV_OFFSET, (x >> 2) as u64 | ((y >> 2) as u64) << 32) >> 59) as i32
}

fn ve_solid(v: [i32; 3]) -> bool {
    v[2] < ve_height(v[0], v[1])
}

fn ve_edits(seed: u64) -> Vec<Edit> {
    let mut rng = SplitMix64::new(seed);
    (0..VE_EDITS)
        .map(|i| {
            let cx = 10 + rng.below(108) as i32;
            let cy = 10 + rng.below(108) as i32;
            let cz = 36 + rng.below(48) as i32;
            let r = 3 + rng.below(8) as i32;
            Edit { c: [cx, cy, cz], r, carve: i % 2 == 0 }
        })
        .collect()
}

/// Applies one sphere edit to the bricks it overlaps, pushing the old mask of every changed
/// brick to `undo`; returns the number of voxels that changed.
fn apply_edit(
    keys: &[u64],
    vals: &[u32],
    masks: &mut [[u64; 8]],
    undo: &mut Vec<(u32, [u64; 8])>,
    e: &Edit,
) -> u64 {
    let r2 = e.r * e.r;
    let lo = e.c.map(|c| (c - e.r).max(0) >> 3);
    let hi = e.c.map(|c| (c + e.r).min(VE_SIZE - 1) >> 3);
    let mut changed = 0u64;
    for bz in lo[2]..=hi[2] {
        for by in lo[1]..=hi[1] {
            for bx in lo[0]..=hi[0] {
                let Some(idx) = lookup(keys, vals, brick_key([bx, by, bz])) else { continue };
                let old = masks[idx];
                let mut m = old;
                let x_base = bx * 8;
                for (lz, word) in m.iter_mut().enumerate() {
                    let dz = bz * 8 + lz as i32 - e.c[2];
                    let rem_z = r2 - dz * dz;
                    if rem_z < 0 {
                        continue;
                    }
                    let mut sphere = 0u64;
                    for ly in 0..8 {
                        let dy = by * 8 + ly - e.c[1];
                        let rem = rem_z - dy * dy;
                        if rem < 0 {
                            continue;
                        }
                        let half = (rem as u32).isqrt() as i32;
                        let x0 = (e.c[0] - half).max(x_base) - x_base;
                        let x1 = (e.c[0] + half).min(x_base + 7) - x_base;
                        if x0 > x1 {
                            continue;
                        }
                        let row = (0xFFu64 >> (7 - x1)) & (0xFFu64 << x0);
                        sphere |= row << (8 * ly);
                    }
                    *word = if e.carve { *word & !sphere } else { *word | sphere };
                }
                if m != old {
                    for (n, o) in m.iter().zip(&old) {
                        changed += u64::from((n ^ o).count_ones());
                    }
                    undo.push((idx as u32, old));
                    masks[idx] = m;
                }
            }
        }
    }
    changed
}

impl Kernel for VoxelEdit {
    const ID: &'static str = "cal1/voxel-edit";

    fn setup() -> Self {
        let slots = 1usize << VE_SLOTS_LOG2;
        let mut keys = vec![EMPTY_KEY; slots];
        let mut vals = vec![0u32; slots];
        let mut masks = Vec::with_capacity((VE_BRICKS * VE_BRICKS * VE_BRICKS) as usize);
        for bz in 0..VE_BRICKS {
            for by in 0..VE_BRICKS {
                for bx in 0..VE_BRICKS {
                    let mask: [u64; 8] = std::array::from_fn(|lz| {
                        (0..64).fold(0u64, |w, bit| {
                            let v = [bx * 8 + (bit & 7), by * 8 + (bit >> 3), bz * 8 + lz as i32];
                            if ve_solid(v) { w | 1 << bit } else { w }
                        })
                    });
                    let key = brick_key([bx, by, bz]);
                    let mut i = slot_of(key);
                    while keys[i] != EMPTY_KEY {
                        i = (i + 1) & (slots - 1);
                    }
                    keys[i] = key;
                    vals[i] = masks.len() as u32;
                    masks.push(mask);
                }
            }
        }
        let fp0 = fingerprint(masks.iter().flatten().copied());
        VoxelEdit {
            keys,
            vals,
            masks,
            edits: ve_edits(0xCA11_0008),
            undo: Vec::with_capacity(VE_UNDO_CAP),
            fp0,
        }
    }

    fn params() -> Params {
        Params::new()
            .uint("bricks", (VE_BRICKS * VE_BRICKS * VE_BRICKS) as u64)
            .uint("slots", 1u64 << VE_SLOTS_LOG2)
            .uint("edits", VE_EDITS as u64)
            .uint("working_set_bytes", VE_WORKING_SET_BYTES)
            .str(
                "stresses",
                "mixed: hash lookups, integer sqrt, branches, brick-mask ops, popcount, undo log",
            )
    }

    fn input_fingerprint(&self) -> u64 {
        let edits = self.edits.iter().map(|e| {
            (e.c[0] as u64)
                | (e.c[1] as u64) << 16
                | (e.c[2] as u64) << 32
                | (e.r as u64) << 48
                | u64::from(e.carve) << 63
        });
        let table = self.keys.iter().zip(&self.vals).map(|(&k, &v)| k ^ u64::from(v).rotate_left(32));
        mix(mix(self.fp0, fingerprint(table)), fingerprint(edits))
    }

    fn run(&mut self) -> u64 {
        let s = black_box(&mut *self);
        let mut h = FNV_OFFSET;
        for e in &s.edits {
            h = mix(h, apply_edit(&s.keys, &s.vals, &mut s.masks, &mut s.undo, e));
        }
        h = mix(h, s.undo.len() as u64);
        while let Some((idx, old)) = s.undo.pop() {
            s.masks[idx as usize] = old;
        }
        h
    }

    fn verify(&mut self) -> Result<(), String> {
        if !self.undo.is_empty() {
            return Err("undo log not empty".into());
        }
        if self.undo.capacity() != VE_UNDO_CAP {
            return Err(format!("undo log reallocated (capacity {})", self.undo.capacity()));
        }
        let fp = fingerprint(self.masks.iter().flatten().copied());
        if fp != self.fp0 {
            return Err("the world differs from its initial state after undo".into());
        }
        let c = self.run();
        let g = golden(Self::ID).first;
        if c == g { Ok(()) } else { Err(format!("checksum {} != golden {}", hex(c), hex(g))) }
    }
}

// ------------------------------------------------------------------------------------------
// --goldens and --cpuid
// ------------------------------------------------------------------------------------------

/// Calls of `run` before the post-checks of `--goldens` (the first call gives the checksum).
/// More than one, so a kernel that is right on its first call and wrong afterwards fails here
/// (found in review: with one call, a stream kernel that stopped writing after its first call
/// passed `--goldens`; the measured modes rejected it).
const GOLDEN_CALLS: u32 = 3;

/// Input fingerprint, first checksum, and the post-check result after [`GOLDEN_CALLS`] calls.
fn golden_eval<K: Kernel>() -> (u64, u64, Result<(), String>) {
    let mut k = K::setup();
    let fp = k.input_fingerprint();
    let first = k.run();
    for _ in 1..GOLDEN_CALLS {
        black_box(k.run());
    }
    (fp, first, k.verify())
}

fn golden_line<K: Kernel>() -> bool {
    let (fp, first, verified) = golden_eval::<K>();
    let g = golden(K::ID);
    let ok = fp == g.input && first == g.first && verified.is_ok();
    let line = ObjBuilder::new()
        .put("id", Json::str(K::ID))
        .put("input_fingerprint", Json::str(hex(fp)))
        .put("golden_input", Json::str(hex(g.input)))
        .put("checksum", Json::str(hex(first)))
        .put("golden_checksum", Json::str(hex(g.first)))
        .put("verify", Json::str(verified.err().unwrap_or_else(|| "ok".into())))
        .put("ok", Json::Bool(ok))
        .build();
    println!("{}", line.to_compact());
    ok
}

/// Prints the computed and golden values of every kernel; `true` if all match.
fn print_goldens() -> bool {
    // Evaluate every kernel even after a mismatch, so the output is complete.
    let results = [
        golden_line::<Popcount>(),
        golden_line::<Chase4m>(),
        golden_line::<Chase64m>(),
        golden_line::<Stream>(),
        golden_line::<Rle>(),
        golden_line::<F32L1>(),
        golden_line::<F32L2>(),
        golden_line::<VoxelEdit>(),
    ];
    results.iter().all(|&ok| ok)
}

/// On a hybrid CPU (CPUID.07H:EDX\[15\]), the type of the core this thread runs on at this
/// instant (CPUID.1AH:EAX\[31:24\]); `None` on other CPUs.
#[cfg(target_arch = "x86_64")]
fn hybrid_core_type() -> Option<String> {
    use std::arch::x86_64::{__cpuid_count, __get_cpuid_max};
    let (max_basic, _) = __get_cpuid_max(0);
    let hybrid = max_basic >= 7 && (__cpuid_count(7, 0).edx >> 15) & 1 == 1;
    if !hybrid {
        return None;
    }
    if max_basic < 0x1A {
        return Some("hybrid CPU without leaf 0x1A".to_string());
    }
    Some(match __cpuid_count(0x1A, 0).eax >> 24 {
        0x40 => "performance core (Intel Core)".to_string(),
        0x20 => "efficiency core (Intel Atom)".to_string(),
        t => format!("unknown core type {t:#04x}"),
    })
}

#[cfg(not(target_arch = "x86_64"))]
fn hybrid_core_type() -> Option<String> {
    None
}

#[cfg(target_arch = "x86_64")]
fn cpuid_json() -> Json {
    use std::arch::x86_64::{__cpuid, __get_cpuid_max};
    fn regs_to_string(regs: &[u32]) -> String {
        let bytes: Vec<u8> = regs.iter().flat_map(|r| r.to_le_bytes()).collect();
        String::from_utf8_lossy(&bytes).trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string()
    }
    let l0 = __cpuid(0);
    let vendor = regs_to_string(&[l0.ebx, l0.edx, l0.ecx]);
    let (max_ext, _) = __get_cpuid_max(0x8000_0000);
    let brand = if max_ext >= 0x8000_0004 {
        let r: Vec<u32> = (0x8000_0002..=0x8000_0004u32)
            .flat_map(|l| {
                let c = __cpuid(l);
                [c.eax, c.ebx, c.ecx, c.edx]
            })
            .collect();
        regs_to_string(&r)
    } else {
        String::new()
    };
    let eax1 = __cpuid(1).eax;
    let base_family = (eax1 >> 8) & 0xF;
    let family = if base_family == 0xF { base_family + ((eax1 >> 20) & 0xFF) } else { base_family };
    let base_model = (eax1 >> 4) & 0xF;
    let model = if base_family == 0x6 || base_family == 0xF {
        ((eax1 >> 16) & 0xF) << 4 | base_model
    } else {
        base_model
    };
    let stepping = eax1 & 0xF;
    let hybrid_core = hybrid_core_type();
    let hybrid = hybrid_core.is_some();
    let core_type = hybrid_core.unwrap_or_else(|| "not a hybrid CPU".to_string());
    let features: Vec<Json> = [
        ("sse4.2", std::arch::is_x86_feature_detected!("sse4.2")),
        ("popcnt", std::arch::is_x86_feature_detected!("popcnt")),
        ("avx2", std::arch::is_x86_feature_detected!("avx2")),
        ("fma", std::arch::is_x86_feature_detected!("fma")),
        ("bmi2", std::arch::is_x86_feature_detected!("bmi2")),
        ("avx512f", std::arch::is_x86_feature_detected!("avx512f")),
    ]
    .iter()
    .filter(|f| f.1)
    .map(|f| Json::str(f.0))
    .collect();
    let tc = vx_bench::machine::toolchain();
    ObjBuilder::new()
        .put("schema", Json::str("vx-cal1-cpuid/1"))
        .put("vendor", Json::str(vendor))
        .put("brand", Json::str(brand))
        .put("family_model_stepping", Json::str(format!("{family}/{model}/{stepping}")))
        .put("hybrid", Json::Bool(hybrid))
        .put("core_type_of_this_cpu", Json::str(core_type))
        .put("runtime_features", Json::Arr(features))
        .put(
            "available_parallelism",
            std::thread::available_parallelism().map_or(Json::Null, |n| Json::u64(n.get() as u64)),
        )
        .put("os", Json::str(std::env::consts::OS))
        .put("arch", Json::str(std::env::consts::ARCH))
        .put("build_target", Json::str(tc.target))
        .put("build_target_cpu", Json::str(tc.target_cpu))
        .put("build_profile", Json::str(tc.profile))
        .put("built_with_avx512", Json::Bool(vx_bench::machine::compiled_with_avx512()))
        .build()
}

#[cfg(not(target_arch = "x86_64"))]
fn cpuid_json() -> Json {
    ObjBuilder::new()
        .put("schema", Json::str("vx-cal1-cpuid/1"))
        .put("error", Json::str("CPUID is only read on x86_64"))
        .put("arch", Json::str(std::env::consts::ARCH))
        .build()
}

fn main() {
    if vx_bench::is_child() {
        // On a hybrid CPU, say which core type the measuring process started on. vx-bench keeps
        // the last lines of a child's stderr in the record (`stderr_tail`), so a run on a hybrid
        // CPU carries this evidence; nothing is printed on other CPUs.
        if let Some(t) = hybrid_core_type() {
            eprintln!("cal1: CPUID core type at child start: {t}");
        }
    } else {
        let args: Vec<String> =
            std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
        match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
            ["--goldens"] => std::process::exit(if print_goldens() { 0 } else { 1 }),
            ["--cpuid", rest @ ..] if rest.len() <= 1 => {
                let line = cpuid_json().to_compact();
                println!("{line}");
                if let Some(path) = rest.first()
                    && let Err(e) = std::fs::write(path, format!("{line}\n"))
                {
                    eprintln!("cal1: cannot write {path}: {e}");
                    std::process::exit(2);
                }
                return;
            }
            _ => {}
        }
    }
    vx_bench::main(register);
}

// ------------------------------------------------------------------------------------------
// Tests: every kernel against a simple reference implementation, plus the goldens.
// ------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Voxel (x, y, z) of a brick mask, or `false` outside the brick.
    fn voxel(m: &[u64; 8], x: i32, y: i32, z: i32) -> bool {
        (0..8).contains(&x)
            && (0..8).contains(&y)
            && (0..8).contains(&z)
            && m[z as usize] >> (x + 8 * y) & 1 == 1
    }

    #[test]
    fn popcount_matches_per_voxel_reference() {
        let k = Popcount::setup();
        let (mut solid, mut faces, mut overlap) = (0u64, 0u64, 0u64);
        for (a, b) in k.a.iter().zip(&k.b) {
            for z in 0..8 {
                for y in 0..8 {
                    for x in 0..8 {
                        if voxel(a, x, y, z) {
                            solid += 1;
                            faces += u64::from(!voxel(a, x + 1, y, z))
                                + u64::from(!voxel(a, x, y + 1, z))
                                + u64::from(!voxel(a, x, y, z + 1));
                            overlap += u64::from(voxel(b, x, y, z));
                        }
                    }
                }
            }
        }
        let mut k = k;
        assert_eq!(k.run(), pack_counts(solid, faces, overlap));
        assert!(solid < 1 << 21 && faces < 1 << 21 && overlap < 1 << 21);
        // The input is varied: not all empty or full.
        assert!(solid > 0 && solid < 512 * POP_BRICKS as u64);
    }

    #[test]
    fn chase_tables_form_one_cycle_and_positions_follow_the_order() {
        let (next, order) = chase_tables(12, 99);
        let n = next.len();
        let mut seen = vec![false; n];
        let mut p = order[0];
        for (j, &o) in order.iter().enumerate() {
            assert_eq!(p, o, "step {j}");
            assert!(!seen[p as usize]);
            seen[p as usize] = true;
            p = next[p as usize];
        }
        assert_eq!(p, order[0]);
        assert!(seen.iter().all(|&s| s));
    }

    #[test]
    fn chase_kernel_walks_the_expected_number_of_steps() {
        let mut k = Chase4m::setup();
        let mut naive = k.order[0];
        for _ in 0..3 {
            k.run();
            for _ in 0..CHASE_STEPS {
                naive = k.next[naive as usize];
            }
        }
        assert_eq!(k.pos, naive);
        assert_eq!(k.verify(), Ok(()));
        k.pos ^= 1;
        assert!(k.verify().is_err());
    }

    #[test]
    fn stream_closed_form_matches_the_buffer() {
        let mut k = Stream::setup();
        let first = k.run();
        let naive: u64 = (0..1usize << STREAM_LOG2)
            .fold(0u64, |a, i| a.wrapping_add(stream_init(i).wrapping_add(STREAM_ADD)));
        assert_eq!(first, naive);
        k.run();
        assert_eq!(k.verify(), Ok(()));
        k.buf[12345] ^= 1;
        assert!(k.verify().is_err());
    }

    #[test]
    fn rle_decoder_matches_dense_reference() {
        let stream = rle_stream(7, 64);
        let r = rle_reference(&stream, 64);
        let mut tops = vec![0u16; 64];
        let mut events = vec![0u32; r.events.len()];
        let (hist, n_ev, _) = rle_decode(&stream, &mut tops, &mut events);
        assert_eq!(hist, r.hist);
        assert_eq!(n_ev, r.events.len());
        assert_eq!(events, r.events);
        assert_eq!(tops, r.tops);
        assert_eq!(hist.iter().map(|&c| u64::from(c)).sum::<u64>(), 64 * u64::from(RLE_HEIGHT));
        // Both token kinds occur, and there is air and non-air.
        assert!(stream.iter().any(|&t| t < 0x80) && stream.iter().any(|&t| t >= 0x80));
        assert!(hist[0] > 0 && hist[1..].iter().any(|&c| c > 0));
    }

    /// The expected sizes come from an independent Python re-implementation of SplitMix64,
    /// Lemire's bounded draw and `rle_stream`: 94,664 stream bytes, 61,795 tokens, 15,734
    /// air-to-solid events. `tools/m0/gate5-cal1.sh reference` contains that generator (written
    /// again in review) and prints these sizes.
    #[test]
    fn rle_input_matches_independent_python_generator() {
        let k = Rle::setup();
        assert_eq!(k.stream.len(), 94_664);
        let (mut tokens, mut p) = (0, 0);
        while p < k.stream.len() {
            p += if k.stream[p] < 0x80 { 1 } else { 2 };
            tokens += 1;
        }
        assert_eq!((tokens, p), (61_795, k.stream.len()));
        assert_eq!(k.reference.events.len(), 15_734);
        assert_eq!(
            RLE_WORKING_SET_BYTES,
            (k.stream.len() + 4 * k.reference.events.len() + 2 * k.tops.len()) as u64
        );
        assert_eq!(std::mem::size_of::<(u32, [u64; 8])>(), 72);
    }

    #[test]
    fn rle_kernel_verifies_against_its_reference() {
        let mut k = Rle::setup();
        k.run();
        assert_eq!(k.verify(), Ok(()));
        k.tops[5] ^= 1;
        assert!(k.verify().is_err());
    }

    /// Plain scalar version of the f32 kernel with the same evaluation order.
    fn f32_reference<S: F32Size>(k: &F32Axpy<S>) -> f32 {
        let mut total = 0.0f32;
        for p in 0..S::PASSES {
            let a = pass_scale(p);
            let mut acc = [0.0f32; LANES];
            for i in 0..S::LEN {
                let v = a * k.x[i] + k.y[i];
                acc[i % LANES] += v * k.w[i];
            }
            total += lane_tree_sum(&acc);
        }
        total
    }

    fn f32_check<S: F32Size>() {
        let mut k = F32Axpy::<S>::setup();
        let want = f32_reference(&k);
        assert_eq!(k.run(), u64::from(want.to_bits()));
        // Sanity against f64 arithmetic in natural order (not bit-exact).
        let mut exact = 0.0f64;
        for p in 0..S::PASSES {
            let a = f64::from(pass_scale(p));
            for i in 0..S::LEN {
                exact += (a * f64::from(k.x[i]) + f64::from(k.y[i])) * f64::from(k.w[i]);
            }
        }
        assert!((f64::from(want) - exact).abs() < 1e-2 * (1.0 + exact.abs()), "{want} vs {exact}");
        let last = S::PASSES - 1;
        let a = pass_scale(last);
        assert!(k.z.iter().zip(&k.x).zip(&k.y).all(|((z, x), y)| *z == a * x + y));
    }

    #[test]
    fn f32_kernels_match_scalar_reference_bit_for_bit() {
        f32_check::<SizeL1>();
        f32_check::<SizeL2>();
    }

    #[test]
    fn lane_tree_sum_order() {
        let mut acc = [0.0f32; LANES];
        for (i, a) in acc.iter_mut().enumerate() {
            *a = i as f32;
        }
        assert_eq!(lane_tree_sum(&acc), 120.0);
        // 1e8 + 1 - 1e8 depends on the order: lanes 0 and 8 meet first.
        let mut acc = [0.0f32; LANES];
        acc[0] = 1e8;
        acc[8] = -1e8;
        acc[1] = 1.0;
        assert_eq!(lane_tree_sum(&acc), 1.0);
    }

    /// Dense voxel world for the voxel-edit reference.
    fn dense_world() -> Vec<bool> {
        let n = VE_SIZE as usize;
        let mut w = vec![false; n * n * n];
        for z in 0..VE_SIZE {
            for y in 0..VE_SIZE {
                for x in 0..VE_SIZE {
                    w[(x as usize) + n * (y as usize) + n * n * (z as usize)] = ve_solid([x, y, z]);
                }
            }
        }
        w
    }

    fn dense_from_masks(k: &VoxelEdit) -> Vec<bool> {
        let n = VE_SIZE as usize;
        let mut w = vec![false; n * n * n];
        for bz in 0..VE_BRICKS {
            for by in 0..VE_BRICKS {
                for bx in 0..VE_BRICKS {
                    let idx = lookup(&k.keys, &k.vals, brick_key([bx, by, bz])).expect("brick present");
                    for z in 0..8 {
                        for y in 0..8 {
                            for x in 0..8 {
                                let v = [bx * 8 + x, by * 8 + y, bz * 8 + z].map(|c| c as usize);
                                w[v[0] + n * v[1] + n * n * v[2]] = voxel(&k.masks[idx], x, y, z);
                            }
                        }
                    }
                }
            }
        }
        w
    }

    #[test]
    fn voxel_edit_matches_dense_reference_and_undo_restores() {
        let mut k = VoxelEdit::setup();
        let mut dense = dense_world();
        assert_eq!(dense_from_masks(&k), dense);
        let n = VE_SIZE as usize;
        let mut total_changed = 0;
        let edits = k.edits.clone();
        for e in &edits {
            let mut want = 0u64;
            for z in (e.c[2] - e.r).max(0)..=(e.c[2] + e.r).min(VE_SIZE - 1) {
                for y in (e.c[1] - e.r).max(0)..=(e.c[1] + e.r).min(VE_SIZE - 1) {
                    for x in (e.c[0] - e.r).max(0)..=(e.c[0] + e.r).min(VE_SIZE - 1) {
                        let d = [x - e.c[0], y - e.c[1], z - e.c[2]];
                        if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= e.r * e.r {
                            let cell = &mut dense[x as usize + n * y as usize + n * n * z as usize];
                            if *cell == e.carve {
                                *cell = !e.carve;
                                want += 1;
                            }
                        }
                    }
                }
            }
            let got = apply_edit(&k.keys, &k.vals, &mut k.masks, &mut k.undo, e);
            assert_eq!(got, want, "{e:?}");
            total_changed += got;
        }
        assert!(total_changed > 0);
        assert_eq!(dense_from_masks(&k), dense);
        assert!(k.undo.len() <= VE_UNDO_CAP);
        while let Some((idx, old)) = k.undo.pop() {
            k.masks[idx as usize] = old;
        }
        assert_eq!(fingerprint(k.masks.iter().flatten().copied()), k.fp0);
        // Every brick is reachable through the hash table, and a missing key is not found.
        assert_eq!(lookup(&k.keys, &k.vals, brick_key([VE_BRICKS, 0, 0])), None);
    }

    #[test]
    fn edits_respect_the_undo_bound() {
        for e in ve_edits(0xCA11_0008) {
            let span = |c: i32| ((c + e.r).min(VE_SIZE - 1) >> 3) - ((c - e.r).max(0) >> 3) + 1;
            assert!(span(e.c[0]) * span(e.c[1]) * span(e.c[2]) <= 64, "{e:?}");
        }
    }

    #[test]
    fn fingerprint_detects_single_word_changes_and_length() {
        let a = [1u64, 2, 3, 4, 5];
        let base = fingerprint(a.iter().copied());
        for i in 0..a.len() {
            let mut b = a;
            b[i] ^= 1 << 40;
            assert_ne!(fingerprint(b.iter().copied()), base);
        }
        assert_ne!(fingerprint(a[..4].iter().copied()), base);
        assert_ne!(fingerprint([0u64; 4].iter().copied()), fingerprint([0u64; 5].iter().copied()));
    }

    fn golden_check<K: Kernel>() {
        let (fp, first, verified) = golden_eval::<K>();
        let g = golden(K::ID);
        assert_eq!(hex(fp), hex(g.input), "{} input", K::ID);
        assert_eq!(hex(first), hex(g.first), "{} first checksum", K::ID);
        assert_eq!(verified, Ok(()), "{}", K::ID);
    }

    /// Right on its first call, wrong afterwards: it stops walking but still counts its calls.
    #[derive(Debug)]
    struct LateBug(Chase4m);

    impl Kernel for LateBug {
        const ID: &'static str = Chase4m::ID;
        fn setup() -> Self {
            LateBug(Chase4m::setup())
        }
        fn params() -> Params {
            Chase4m::params()
        }
        fn input_fingerprint(&self) -> u64 {
            self.0.input_fingerprint()
        }
        fn run(&mut self) -> u64 {
            if self.0.calls == 0 {
                self.0.run()
            } else {
                self.0.calls += 1;
                u64::from(self.0.pos)
            }
        }
        fn verify(&mut self) -> Result<(), String> {
            self.0.verify()
        }
    }

    /// `--goldens` runs more than one call before its post-checks, so a kernel that only goes
    /// wrong after its first call is rejected there (with one call, `LateBug` passed).
    #[test]
    fn goldens_check_more_than_the_first_call() {
        let (fp, first, verified) = golden_eval::<LateBug>();
        let g = golden(Chase4m::ID);
        assert_eq!((fp, first), (g.input, g.first));
        assert!(verified.is_err(), "{verified:?}");
        let mut one_call = LateBug::setup();
        one_call.run();
        assert_eq!(one_call.verify(), Ok(()), "a single call cannot see the bug");
        assert_eq!(golden_eval::<Chase4m>().2, Ok(()));
    }

    /// The goldens were produced by the release build (`cal1 --goldens`, opt-level 3); run in
    /// the test profile (opt-level 1), these tests check that less optimised code computes the
    /// same values.
    #[test]
    fn goldens_small_kernels() {
        golden_check::<Popcount>();
        golden_check::<Chase4m>();
        golden_check::<Rle>();
        golden_check::<F32L1>();
        golden_check::<F32L2>();
        golden_check::<VoxelEdit>();
    }

    #[test]
    fn goldens_chase_64m() {
        golden_check::<Chase64m>();
    }

    #[test]
    fn goldens_stream_256m() {
        golden_check::<Stream>();
    }

    #[test]
    fn every_kernel_has_one_golden() {
        let ids = [
            Popcount::ID,
            Chase4m::ID,
            Chase64m::ID,
            Stream::ID,
            Rle::ID,
            F32L1::ID,
            F32L2::ID,
            VoxelEdit::ID,
        ];
        assert_eq!(GOLDENS.len(), ids.len());
        for id in ids {
            assert_eq!(GOLDENS.iter().filter(|g| g.id == id).count(), 1, "{id}");
        }
    }
}
