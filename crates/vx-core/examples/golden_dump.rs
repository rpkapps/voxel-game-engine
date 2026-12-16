//! Golden dump for M0 exit gate 2: `dmath`, RNG and hash goldens exact across build variants.
//!
//! Prints a deterministic, line-oriented dump of vx-core outputs as hexadecimal bit patterns:
//! `dmath` (`f64` and `f32`, every function, 131 072 inputs or input pairs each), every [`Rng`]
//! output kind for eight `(seed, tick, stream)` keys, `philox4x32_10` and `rng64`, XXH64 (one-shot
//! and streaming), [`StableHasher`], [`FxHasher`], fixed-point ([`Fx32`], [`Fx64`]) operations,
//! Morton codes and bit-select helpers. The last line is the XXH64 digest of everything before it.
//!
//! `tools/m0/gate2-goldens.sh` builds this example in several build variants (`x86-64-v3`
//! release and debug, AVX-512, `native`, baseline `x86-64`) and requires byte-identical dumps;
//! the record is `docs/benchmarks/0003-m0-cross-build-goldens.md`.
//!
//! ```text
//! cargo run --release -p vx-core --example golden_dump > dump.txt
//! cargo run --release -p vx-core --example golden_dump -- --out dump.txt   # digest lines on stdout
//! ```
//!
//! `--out` writes the file directly, which avoids shell redirections that re-encode text (Windows
//! PowerShell 5 writes UTF-16 with `>`). Build information (target features, debug assertions) goes
//! to stderr only, so the dump itself is identical for every build that computes the same values.
//!
//! # Format (format 1)
//!
//! * `vx-core golden dump format=1` first.
//! * Each section starts with `section <name> <description>` and ends with
//!   `end <name> lines=<n> xxh64=<digest>`, where the digest covers the section's lines between
//!   those two (newline-terminated, as written).
//! * Data lines are space-separated upper-case hex bit patterns (16 digits for 64-bit values,
//!   8 for 32-bit ones; signed integers in two's complement), `-` for `None`, plus a few labels.
//! * `column <section> <function> xxh64=<digest>` lines digest one output column of a `dmath`
//!   table (the little-endian bytes of its bit patterns), so a mismatch can be located by digests
//!   alone.
//! * `total lines=<n> bytes=<n> xxh64=<digest>` last: the digest of all preceding bytes.
//!
//! Inputs come from vx-core's own [`Rng`] (fixed seeds) plus listed edge values; every data line
//! prints its inputs too, so a difference in input generation is visible in the dump.
//! Only vx-core and std are used. Operations that panic in debug builds on overflow (fixed-point
//! plain operators) are applied only where their checked variant succeeds, so debug and release
//! builds print the same text.

use std::fmt::Write as _;
use std::hash::{BuildHasher, Hasher};
use std::io::{self, BufWriter, Write};

use vx_core::bits::{Bits64, Bits512, select_u64};
use vx_core::dmath::{self, DFloat, f32 as s, f64 as d};
use vx_core::hash::{FxBuildHasher, FxHasher, StableHasher, Xxh64, stable_hash, xxh64};
use vx_core::morton;
use vx_core::rng::{Rng, philox4x32_10, rng64};
use vx_core::{Fx32, Fx64, IVec3, UVec3};

/// Seed of every input generator (the fractional bits of sqrt(2)).
const SEED: u64 = 0x6A09_E667_F3BC_C908;
/// Inputs per `dmath` unary table and input pairs per binary table (>= 10^5 per function).
const N_DMATH: usize = 1 << 17;

// ---------------------------------------------------------------------------------------------
// Output with running digests
// ---------------------------------------------------------------------------------------------

struct Section {
    name: String,
    hash: Xxh64,
    lines: u64,
}

struct Dump {
    out: BufWriter<Box<dyn Write>>,
    total: Xxh64,
    lines: u64,
    bytes: u64,
    sec: Option<Section>,
    summary: Vec<String>,
    /// The data line being assembled (see [`Dump::row`]).
    buf: String,
}

impl Dump {
    fn new(out: Box<dyn Write>) -> Self {
        Dump {
            out: BufWriter::with_capacity(1 << 20, out),
            total: Xxh64::new(0),
            lines: 0,
            bytes: 0,
            sec: None,
            summary: Vec::new(),
            buf: String::new(),
        }
    }

    fn put(&mut self, text: &str) -> io::Result<()> {
        let b = text.as_bytes();
        self.out.write_all(b)?;
        self.out.write_all(b"\n")?;
        self.total.update(b);
        self.total.update(b"\n");
        if let Some(sec) = &mut self.sec {
            sec.hash.update(b);
            sec.hash.update(b"\n");
            sec.lines += 1;
        }
        self.lines += 1;
        self.bytes += b.len() as u64 + 1;
        Ok(())
    }

    /// Writes the assembled line `buf` and clears it.
    fn row(&mut self) -> io::Result<()> {
        let line = std::mem::take(&mut self.buf);
        self.put(&line)?;
        self.buf = line;
        self.buf.clear();
        Ok(())
    }

    fn line(&mut self, text: String) -> io::Result<()> {
        self.put(&text)
    }

    fn begin(&mut self, name: &str, desc: &str) -> io::Result<()> {
        assert!(self.sec.is_none(), "section {name} started inside another one");
        self.put(&format!("section {name} {desc}"))?;
        self.sec = Some(Section { name: name.to_string(), hash: Xxh64::new(0), lines: 0 });
        Ok(())
    }

    /// A line that is also repeated in the digest summary.
    fn digest_line(&mut self, text: String) -> io::Result<()> {
        self.put(&text)?;
        self.summary.push(text);
        Ok(())
    }

    fn end(&mut self) -> io::Result<()> {
        let sec = self.sec.take().expect("end without section");
        let text = format!("end {} lines={} xxh64={:016X}", sec.name, sec.lines, sec.hash.digest());
        self.put(&text)?;
        self.summary.push(text);
        Ok(())
    }

    /// Writes the `total` line, flushes, and returns the digest summary lines.
    fn finish(mut self) -> io::Result<Vec<String>> {
        assert!(self.sec.is_none(), "unterminated section");
        let text =
            format!("total lines={} bytes={} xxh64={:016X}", self.lines, self.bytes, self.total.digest());
        self.out.write_all(text.as_bytes())?;
        self.out.write_all(b"\n")?;
        self.out.flush()?;
        self.summary.push(text);
        Ok(self.summary)
    }
}

fn hex(buf: &mut String, v: u64, digits: usize) {
    write!(buf, "{v:0digits$X}").expect("write to String");
}

fn h64(v: u64) -> String {
    format!("{v:016X}")
}

fn h32(v: u32) -> String {
    format!("{v:08X}")
}

fn b01(v: bool) -> String {
    if v { "1".into() } else { "0".into() }
}

// ---------------------------------------------------------------------------------------------
// Float plumbing shared by the f64 and f32 tables
// ---------------------------------------------------------------------------------------------

trait Bits: Copy {
    /// Hex digits of the bit pattern.
    const DIGITS: usize;
    fn bits(self) -> u64;
}

impl Bits for f64 {
    const DIGITS: usize = 16;
    fn bits(self) -> u64 {
        self.to_bits()
    }
}

impl Bits for f32 {
    const DIGITS: usize = 8;
    fn bits(self) -> u64 {
        self.to_bits() as u64
    }
}

/// One table: a line per input (`inputs` columns, then the outputs of `f`), then one column
/// digest per output.
fn table<I: Copy, T: Bits, const N: usize>(
    dump: &mut Dump,
    name: &str,
    input_names: &str,
    names: [&str; N],
    inputs: &[I],
    show: impl Fn(&mut String, I),
    f: impl Fn(I) -> [T; N],
) -> io::Result<()> {
    dump.begin(name, &format!("n={} columns={input_names},{}", inputs.len(), names.join(",")))?;
    let mut cols: Vec<Xxh64> = vec![Xxh64::new(0); N];
    for &x in inputs {
        dump.buf.clear();
        show(&mut dump.buf, x);
        for (col, v) in cols.iter_mut().zip(f(x)) {
            col.update(&v.bits().to_le_bytes()[..T::DIGITS / 2]);
            dump.buf.push(' ');
            hex(&mut dump.buf, v.bits(), T::DIGITS);
        }
        dump.row()?;
    }
    for (n, col) in names.iter().zip(&cols) {
        dump.digest_line(format!("column {name} {n} xxh64={:016X}", col.digest()))?;
    }
    dump.end()
}

fn show1<T: Bits>(buf: &mut String, x: T) {
    hex(buf, x.bits(), T::DIGITS);
}

fn show2<T: Bits>(buf: &mut String, (a, b): (T, T)) {
    hex(buf, a.bits(), T::DIGITS);
    buf.push(' ');
    hex(buf, b.bits(), T::DIGITS);
}

const UNARY_NAMES: [&str; 13] = [
    "sin",
    "cos",
    "sin_cos.0",
    "sin_cos.1",
    "tan",
    "atan",
    "asin",
    "acos",
    "exp",
    "exp2",
    "ln",
    "log2",
    "sqrt",
];
const BINARY_NAMES: [&str; 2] = ["atan2(a,b)", "pow(a,b)"];

fn unary64(x: f64) -> [f64; 13] {
    let (sc0, sc1) = d::sin_cos(x);
    [
        d::sin(x),
        d::cos(x),
        sc0,
        sc1,
        d::tan(x),
        d::atan(x),
        d::asin(x),
        d::acos(x),
        d::exp(x),
        d::exp2(x),
        d::ln(x),
        d::log2(x),
        d::sqrt(x),
    ]
}

fn unary32(x: f32) -> [f32; 13] {
    let (sc0, sc1) = s::sin_cos(x);
    [
        s::sin(x),
        s::cos(x),
        sc0,
        sc1,
        s::tan(x),
        s::atan(x),
        s::asin(x),
        s::acos(x),
        s::exp(x),
        s::exp2(x),
        s::ln(x),
        s::log2(x),
        s::sqrt(x),
    ]
}

/// The generic front-end: `DFloat` methods for the unary functions, free functions for the
/// binary ones (`dmath::atan2(a, b)`, `dmath::pow(a, b)`).
fn generic<T: DFloat>((a, b): (T, T)) -> [T; 15] {
    let (sc0, sc1) = a.dsin_cos();
    [
        a.dsin(),
        a.dcos(),
        sc0,
        sc1,
        a.dtan(),
        a.datan(),
        a.dasin(),
        a.dacos(),
        a.dexp(),
        a.dexp2(),
        a.dln(),
        a.dlog2(),
        a.dsqrt(),
        dmath::atan2(a, b),
        dmath::pow(a, b),
    ]
}

// ---------------------------------------------------------------------------------------------
// dmath inputs
// ---------------------------------------------------------------------------------------------

/// Random finite `f64` with a uniformly chosen biased exponent in `emin..=emax`.
fn rand_exp64(g: &mut Rng, emin: u64, emax: u64, signed: bool) -> f64 {
    let e = emin + g.below_u64(emax - emin + 1);
    let m = g.next_u64() & ((1 << 52) - 1);
    let sign = if signed { g.next_u64() & (1 << 63) } else { 0 };
    f64::from_bits(sign | e << 52 | m)
}

/// Random `f32` with a uniformly chosen biased exponent in `emin..=emax`.
fn rand_exp32(g: &mut Rng, emin: u32, emax: u32, signed: bool) -> f32 {
    let e = emin + g.below_u32(emax - emin + 1);
    let m = g.next_u32() & ((1 << 23) - 1);
    let sign = if signed { g.next_u32() & (1 << 31) } else { 0 };
    f32::from_bits(sign | e << 23 | m)
}

/// `2^j` for `j` in `-1022..=1023` (built from bits, no libm).
fn pow2(j: i32) -> f64 {
    f64::from_bits(((1023 + j) as u64) << 52)
}

/// `x` and its neighbours `k` representable values to each side (same sign; never past zero or
/// beyond infinity).
fn around64(v: &mut Vec<f64>, x: f64, k: i64) {
    let sign = x.to_bits() & (1 << 63);
    let mag = (x.to_bits() & !(1 << 63)) as i64;
    for delta in -k..=k {
        let m = mag + delta;
        if (0..=0x7FF0_0000_0000_0000).contains(&m) {
            v.push(f64::from_bits(sign | m as u64));
        }
    }
}

fn around32(v: &mut Vec<f32>, x: f32, k: i32) {
    let sign = x.to_bits() & (1 << 31);
    let mag = (x.to_bits() & !(1 << 31)) as i32;
    for delta in -k..=k {
        let m = mag + delta;
        if (0..=0x7F80_0000).contains(&m) {
            v.push(f32::from_bits(sign | m as u32));
        }
    }
}

/// High words (`bits >> 32`, sign cleared) that `dmath::f64` compares against: reduction and
/// kernel thresholds of sin/cos/tan, atan, asin/acos, exp, exp2, ln/log2 and pow.
const HI_WORDS: [u32; 34] = [
    0x3E30_0000,
    0x3E40_0000,
    0x3E46_A09E,
    0x3E50_0000,
    0x3C60_0000,
    0x3F50_0000,
    0x3FD6_2E42,
    0x3FDC_0000,
    0x3FE0_0000,
    0x3FE5_9428,
    0x3FE6_0000,
    0x3FE6_A09E,
    0x3FE9_21FB,
    0x3FEF_3333,
    0x3FEF_FFFF,
    0x3FF0_0000,
    0x3FF0_A2B2,
    0x3FF3_0000,
    0x4003_8000,
    0x4086_232B,
    0x4086_2E42,
    0x4087_4910,
    0x408F_F800,
    0x4090_0000,
    0x4090_CC00,
    0x4139_21FB,
    0x41E0_0000,
    0x4340_0000,
    0x43E0_0000,
    0x43F0_0000,
    0x4410_0000,
    0x0010_0000,
    0x7FEF_FFFF,
    0x7FF0_0000,
];

/// Special and edge values (both widths start from this list).
fn specials64() -> Vec<f64> {
    use std::f64::consts::{E, FRAC_PI_2, FRAC_PI_4, LN_2, LOG2_E, PI, TAU};
    let mut v = vec![
        0.0,
        f64::INFINITY,
        f64::NAN,
        f64::from_bits(0x7FF0_0000_0000_0001), // signalling NaN
        f64::from_bits(0x7FF4_0000_0000_0000),
        f64::from_bits(0x7FF8_0000_DEAD_BEEF),
        f64::from_bits(0x7FFF_FFFF_FFFF_FFFF),
        1.0,
        0.5,
        2.0,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        f64::from_bits(0x000F_FFFF_FFFF_FFFF),
        f64::MAX,
        FRAC_PI_4,
        FRAC_PI_2,
        PI,
        TAU,
        E,
        LN_2,
        LOG2_E,
        1e-300,
        1e300,
        1e22,
        0.975,
        0.4375,
        2.4375,
        1.1875,
        0.6875,
        1022.0,
        1023.0,
        1024.0,
        1074.0,
        1075.0,
        6381956970095103.0 * pow2(797), // Kahan/McDonald: closest double to a multiple of pi/2
    ];
    let neg: Vec<f64> = v.iter().map(|x| -x).collect();
    v.extend(neg);
    v
}

fn f64_unary_inputs() -> Vec<f64> {
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, PI};
    let mut v = specials64();
    for &hw in &HI_WORDS {
        for sign in [0u64, 1 << 63] {
            around64(&mut v, f64::from_bits(sign | (hw as u64) << 32), 16);
            around64(&mut v, f64::from_bits(sign | (hw as u64) << 32 | 0xFFFF_FFFF), 2);
        }
    }
    let exact = [
        FRAC_PI_4,
        FRAC_PI_2,
        PI,
        FRAC_PI_2 * 1_048_576.0, // 2^20 pi/2: medium/large reduction switch
        f64::from_bits(0x4086_2E42_FEFA_39EF), // exp overflow threshold, 709.78...
        f64::from_bits(0xC086_232B_DD7A_BCD2), // exp: smallest normal result, -708.39...
        f64::from_bits(0xC087_4910_D52D_3051), // exp underflow threshold, -745.13...
        1024.0,
        -1022.0,
        -1074.0,
        -1075.0,
        LN_2,
        1.0,
        0.5,
    ];
    for x in exact {
        around64(&mut v, x, 64);
        around64(&mut v, -x, 64);
    }
    // Near multiples of pi/2 (k * pi/2 rounded once), and huge 2^j * pi/2.
    for k in 1..=2048u32 {
        let x = k as f64 * FRAC_PI_2;
        around64(&mut v, x, 2);
        around64(&mut v, -x, 2);
    }
    for j in 0..=1000 {
        around64(&mut v, FRAC_PI_2 * pow2(j), 1);
    }
    around64(&mut v, 6381956970095103.0 * pow2(797), 8);
    // Every exponent (subnormals, every binade, infinities and NaNs), both signs.
    let mut g = Rng::new(SEED, 0, 1);
    for e in 0..2048u64 {
        for sign in [0u64, 1 << 63] {
            for m in [0, 1, 1 << 51, (1 << 52) - 1, g.next_u64() & ((1 << 52) - 1)] {
                v.push(f64::from_bits(sign | e << 52 | m));
            }
        }
    }
    assert!(v.len() < N_DMATH / 2, "f64 unary edge list too long: {}", v.len());
    let mut i = 0u64;
    while v.len() < N_DMATH {
        v.push(match i % 9 {
            0 => f64::from_bits(g.next_u64()),
            1 => rand_exp64(&mut g, 0, 2046, true),
            2 => rand_exp64(&mut g, 1023 - 30, 1023 + 30, true),
            3 => g.range_f64(-10.0, 10.0),
            4 => g.range_f64(-1.0, 1.0),
            5 => g.range_f64(-800.0, 800.0),
            6 => g.range_f64(-2.0e6, 2.0e6),
            7 => {
                let dd = rand_exp64(&mut g, 1023 - 60, 1023 - 2, false);
                if g.next_bool() { 1.0 + dd } else { 1.0 - dd }
            }
            _ => rand_exp64(&mut g, 0, 0, true),
        });
        i += 1;
    }
    v
}

fn f32_unary_inputs() -> Vec<f32> {
    use std::f64::consts::FRAC_PI_2;
    let mut v: Vec<f32> = specials64().iter().map(|&x| x as f32).collect();
    v.extend([
        f32::MIN_POSITIVE,
        f32::from_bits(1),
        f32::from_bits(0x007F_FFFF),
        f32::MAX,
        f32::from_bits(0x7F80_0001),
        f32::from_bits(0x7FA0_0000),
        f32::from_bits(0xFFC0_DEAD),
    ]);
    // The f64 thresholds seen through f32 inputs.
    for &hw in &HI_WORDS {
        for sign in [0u64, 1 << 63] {
            around32(&mut v, f64::from_bits(sign | (hw as u64) << 32) as f32, 8);
        }
    }
    // f32-specific result thresholds: exp overflow, smallest normal result, underflow; exp2 128,
    // -126, -149, -150; pi/4, pi/2, pi, 2^20 pi/2; 1, 0.5, 0.975.
    for b in [
        0x42B1_7218u32,
        0xC2AE_AC50,
        0xC2CF_F1B5,
        0x4300_0000,
        0xC2FC_0000,
        0xC315_0000,
        0xC316_0000,
        0x3F49_0FDB,
        0x3FC9_0FDB,
        0x4049_0FDB,
        0x49C9_0FDB,
        0x3F80_0000,
        0x3F00_0000,
        0x3F79_999A,
    ] {
        let x = f32::from_bits(b);
        around32(&mut v, x, 64);
        around32(&mut v, -x, 64);
    }
    for k in 1..=4096u32 {
        let x = (k as f64 * FRAC_PI_2) as f32;
        around32(&mut v, if k % 2 == 0 { x } else { -x }, 2);
    }
    let mut g = Rng::new(SEED, 0, 2);
    for e in 0..256u32 {
        for sign in [0u32, 1 << 31] {
            for _ in 0..4 {
                v.push(f32::from_bits(sign | e << 23 | (g.next_u32() & ((1 << 23) - 1))));
            }
            for m in [0, 1, 1 << 22, (1 << 23) - 1] {
                v.push(f32::from_bits(sign | e << 23 | m));
            }
        }
    }
    assert!(v.len() < N_DMATH / 2, "f32 unary edge list too long: {}", v.len());
    let mut i = 0u64;
    while v.len() < N_DMATH {
        v.push(match i % 9 {
            0 => f32::from_bits(g.next_u32()),
            1 => rand_exp32(&mut g, 0, 254, true),
            2 => rand_exp32(&mut g, 127 - 30, 127 + 30, true),
            3 => g.range_f32(-10.0, 10.0),
            4 => g.range_f32(-1.0, 1.0),
            5 => g.range_f32(-150.0, 150.0),
            6 => g.range_f32(-2.0e6, 2.0e6),
            7 => {
                let dd = rand_exp32(&mut g, 127 - 24, 127 - 2, false);
                if g.next_bool() { 1.0 + dd } else { 1.0 - dd }
            }
            _ => rand_exp32(&mut g, 0, 0, true),
        });
        i += 1;
    }
    v
}

fn binary_specials64() -> Vec<f64> {
    let mut v = vec![
        0.0,
        1.0,
        2.0,
        0.5,
        3.0,
        1.5,
        0.75,
        0.1,
        f64::INFINITY,
        f64::NAN,
        f64::from_bits(0x7FF0_0000_0000_0001),
        1e300,
        1e-300,
        f64::from_bits(1),
        f64::MIN_POSITIVE,
        f64::MAX,
        9007199254740992.0,
        9007199254740991.0,
        2147483649.0,
        1e20,
        0.9999999999999999,
        1.0000000000000002,
        1024.0,
        1075.0,
    ];
    let neg: Vec<f64> = v.iter().map(|x| -x).collect();
    v.extend(neg);
    v
}

fn f64_binary_inputs() -> Vec<(f64, f64)> {
    let sp = binary_specials64();
    let mut v: Vec<(f64, f64)> = sp.iter().flat_map(|&a| sp.iter().map(move |&b| (a, b))).collect();
    // pow's |y| thresholds 2^31, 2^63, 2^64 with x within 3 ulps of 1.
    let one = 1f64.to_bits();
    for x in [one + 1, one + 2, one + 3, one - 1, one - 2, one - 3].map(f64::from_bits) {
        for t in [0x41E0_0000_0000_0000u64, 0x43E0_0000_0000_0000, 0x43F0_0000_0000_0000] {
            for delta in 0..7u64 {
                let y = f64::from_bits(t - 3 + delta);
                v.push((x, y));
                v.push((x, -y));
            }
        }
    }
    let mut g = Rng::new(SEED, 0, 3);
    let mut i = 0u64;
    while v.len() < N_DMATH {
        v.push(match i % 8 {
            0 => (f64::from_bits(g.next_u64()), f64::from_bits(g.next_u64())),
            1 => {
                // In-range pow results for every exponent of x.
                let x = rand_exp64(&mut g, 0, 2046, false);
                (x, g.range_f64(-1074.0, 1023.9) / d::log2(x))
            }
            2 => {
                // x ~ 1 with |y| > 2^31 (pow's rewritten log2 path).
                let dd = rand_exp64(&mut g, 1023 - 52, 1023 - 21, false);
                let x = if g.next_bool() { 1.0 + dd } else { 1.0 - dd };
                let y = g.range_f64(-1074.0, 1023.0) / d::log2(x);
                (x, if y.abs() > 2147483648.0 { y } else { 2147483649.0f64.copysign(y) })
            }
            3 => (-g.range_f64(0.0, 50.0), g.below_u64(400) as f64 - 200.0),
            4 => (g.range_f64(-10.0, 10.0), g.range_f64(-10.0, 10.0)),
            5 => {
                // Close magnitudes (atan2).
                let x = rand_exp64(&mut g, 1023 - 100, 1023 + 100, true);
                (x * g.range_f64(-2.0, 2.0), x)
            }
            6 => (rand_exp64(&mut g, 0, 60, true), rand_exp64(&mut g, 0, 60, true)),
            _ => {
                // x within 1024 ulps of 1, huge |y|.
                let k = g.below_u64(1024);
                let x = f64::from_bits(if g.next_bool() { one + k } else { one - k });
                let y = rand_exp64(&mut g, 1023 + 28, 1023 + 66, false);
                (x, if g.next_bool() { y } else { -y })
            }
        });
        i += 1;
    }
    v
}

fn f32_binary_inputs() -> Vec<(f32, f32)> {
    let mut sp: Vec<f32> = binary_specials64().iter().map(|&x| x as f32).collect();
    for x in [f32::from_bits(1), 16777216.0, 0.99999994, 1.0000001, 128.0, 150.0, 0.33333334] {
        sp.push(x);
        sp.push(-x);
    }
    let mut v: Vec<(f32, f32)> = sp.iter().flat_map(|&a| sp.iter().map(move |&b| (a, b))).collect();
    let one = 1f32.to_bits();
    let mut g = Rng::new(SEED, 0, 4);
    let mut i = 0u64;
    while v.len() < N_DMATH {
        v.push(match i % 8 {
            0 => (f32::from_bits(g.next_u32()), f32::from_bits(g.next_u32())),
            1 => {
                let x = rand_exp32(&mut g, 0, 254, false);
                (x, g.range_f32(-149.0, 127.9) / s::log2(x))
            }
            2 => {
                let dd = rand_exp32(&mut g, 127 - 23, 127 - 10, false);
                let x = if g.next_bool() { 1.0 + dd } else { 1.0 - dd };
                (x, g.range_f32(-149.0, 127.0) / s::log2(x))
            }
            3 => (-g.range_f32(0.0, 50.0), g.below_u32(400) as f32 - 200.0),
            4 => (g.range_f32(-10.0, 10.0), g.range_f32(-10.0, 10.0)),
            5 => {
                let x = rand_exp32(&mut g, 127 - 60, 127 + 60, true);
                (x * g.range_f32(-2.0, 2.0), x)
            }
            6 => (rand_exp32(&mut g, 0, 8, true), rand_exp32(&mut g, 0, 8, true)),
            _ => {
                let k = g.below_u32(64);
                let x = f32::from_bits(if g.next_bool() { one + k } else { one - k });
                let y = rand_exp32(&mut g, 127 + 20, 127 + 40, false);
                (x, if g.next_bool() { y } else { -y })
            }
        });
        i += 1;
    }
    v
}

fn dmath_sections(dump: &mut Dump) -> io::Result<()> {
    let u64s = f64_unary_inputs();
    table(dump, "dmath.f64.unary", "x", UNARY_NAMES, &u64s, show1, unary64)?;
    let u32s = f32_unary_inputs();
    table(dump, "dmath.f32.unary", "x", UNARY_NAMES, &u32s, show1, unary32)?;
    let b64 = f64_binary_inputs();
    table(dump, "dmath.f64.binary", "a,b", BINARY_NAMES, &b64, show2, |(a, b)| {
        [d::atan2(a, b), d::pow(a, b)]
    })?;
    let b32 = f32_binary_inputs();
    table(dump, "dmath.f32.binary", "a,b", BINARY_NAMES, &b32, show2, |(a, b)| {
        [s::atan2(a, b), s::pow(a, b)]
    })?;
    let mut gnames = UNARY_NAMES.map(|n| n.to_string()).to_vec();
    gnames.extend(["atan2(a,b)".to_string(), "pow(a,b)".to_string()]);
    let gnames: [&str; 15] = std::array::from_fn(|i| gnames[i].as_str());
    // The first 2048 unary inputs paired with binary b values; f64 via the DFloat methods.
    let g64: Vec<(f64, f64)> = u64s.iter().zip(&b64).take(2048).map(|(&a, &(_, b))| (a, b)).collect();
    table(dump, "dmath.f64.generic", "a,b", gnames, &g64, show2, generic)?;
    let g32: Vec<(f32, f32)> = u32s.iter().zip(&b32).take(2048).map(|(&a, &(_, b))| (a, b)).collect();
    table(dump, "dmath.f32.generic", "a,b", gnames, &g32, show2, generic)
}

// ---------------------------------------------------------------------------------------------
// RNG
// ---------------------------------------------------------------------------------------------

type Kind = (String, Box<dyn Fn(&mut Rng) -> String>);

fn kind(label: impl Into<String>, f: impl Fn(&mut Rng) -> String + 'static) -> Kind {
    (label.into(), Box::new(f))
}

/// Every `Rng` output kind, with parameters that reach the rejection and edge paths.
fn rng_kinds() -> Vec<Kind> {
    let mut k = vec![
        kind("next_u64", |r| h64(r.next_u64())),
        kind("next_u32", |r| h32(r.next_u32())),
        kind("next_f64", |r| h64(r.next_f64().to_bits())),
        kind("next_f32", |r| h32(r.next_f32().to_bits())),
        kind("next_bool", |r| b01(r.next_bool())),
    ];
    for p in [0.0, f64::MIN_POSITIVE, 0.3, 0.5, 1.0 - f64::EPSILON / 2.0, 1.0, f64::NAN, -1.0, 2.0] {
        k.push(kind(format!("chance({})", h64(p.to_bits())), move |r| b01(r.chance(p))));
    }
    for n in [1u32, 2, 3, 7, 1000, 0x8000_0001, u32::MAX] {
        k.push(kind(format!("below_u32({n:X})"), move |r| h32(r.below_u32(n))));
    }
    for n in [1u64, 3, 1000, (1 << 32) + 1, (1 << 63) + 1, (1 << 63) + (1 << 62) + 1, u64::MAX] {
        k.push(kind(format!("below_u64({n:X})"), move |r| h64(r.below_u64(n))));
    }
    for (lo, hi) in
        [(-7, 1000), (i32::MIN, i32::MAX), (i32::MIN, i32::MIN + 1), (-1, 0), (i32::MAX - 1, i32::MAX)]
    {
        k.push(kind(format!("range_i32({lo},{hi})"), move |r| h32(r.range_i32(lo, hi) as u32)));
    }
    for (lo, hi) in [(i64::MIN, i64::MAX), (-5, 5), (0, 1 << 62)] {
        k.push(kind(format!("range_i64({lo},{hi})"), move |r| h64(r.range_i64(lo, hi) as u64)));
    }
    for (lo, hi) in [(10, 11), (0, u64::MAX), (u64::MAX - 3, u64::MAX), (1 << 40, (1 << 40) + 999)] {
        k.push(kind(format!("range_u64({lo},{hi})"), move |r| h64(r.range_u64(lo, hi))));
    }
    for (lo, hi) in [
        (-3.5f64, 2.25f64),
        (1.0, 1.0 + f64::EPSILON),
        (0.0, f64::MIN_POSITIVE),
        (0.0, f64::from_bits(8)),
        (-1e300, 1e300),
        (0.0, 1.0),
        (-1.0, -0.5),
    ] {
        let label = format!("range_f64({},{})", h64(lo.to_bits()), h64(hi.to_bits()));
        k.push(kind(label, move |r| h64(r.range_f64(lo, hi).to_bits())));
    }
    for (lo, hi) in
        [(-3.5f32, 2.25f32), (1.0, 1.0 + f32::EPSILON), (0.0, f32::MIN_POSITIVE), (-1e30, 1e30), (0.0, 1.0)]
    {
        let label = format!("range_f32({},{})", h32(lo.to_bits()), h32(hi.to_bits()));
        k.push(kind(label, move |r| h32(r.range_f32(lo, hi).to_bits())));
    }
    k.push(kind("normal_pair_f64", |r| {
        let (a, b) = r.normal_pair_f64();
        format!("{} {}", h64(a.to_bits()), h64(b.to_bits()))
    }));
    k.push(kind("normal_f64", |r| h64(r.normal_f64().to_bits())));
    k.push(kind("gaussian_f64(10,2)", |r| h64(r.gaussian_f64(10.0, 2.0).to_bits())));
    k.push(kind("gaussian_f64(-1e10,1e-3)", |r| h64(r.gaussian_f64(-1e10, 1e-3).to_bits())));
    k.push(kind("normal_pair_f32", |r| {
        let (a, b) = r.normal_pair_f32();
        format!("{} {}", h32(a.to_bits()), h32(b.to_bits()))
    }));
    k.push(kind("normal_f32", |r| h32(r.normal_f32().to_bits())));
    k.push(kind("unit_vec2", |r| {
        let v = r.unit_vec2();
        format!("{} {}", h32(v.x.to_bits()), h32(v.y.to_bits()))
    }));
    k.push(kind("unit_vec3", |r| {
        let v = r.unit_vec3();
        format!("{} {} {}", h32(v.x.to_bits()), h32(v.y.to_bits()), h32(v.z.to_bits()))
    }));
    for len in [0u16, 1, 2, 3, 10, 100] {
        k.push(kind(format!("shuffle({len})"), move |r| {
            let mut a: Vec<u16> = (0..len).collect();
            r.shuffle(&mut a);
            let items: Vec<String> = a.iter().map(|v| format!("{v:X}")).collect();
            format!("[{}]", items.join(","))
        }));
    }
    for len in [0u64, 1, 5, 1000] {
        k.push(kind(format!("choose({len})"), move |r| {
            let a: Vec<u64> = (0..len).map(|i| i * 3 + 1).collect();
            r.choose(&a).map_or("-".to_string(), |&v| h64(v))
        }));
    }
    k
}

fn rng_sections(dump: &mut Dump) -> io::Result<()> {
    // Philox: Random123 known-answer inputs, then random counters and keys.
    dump.begin("rng.philox4x32_10", "columns=ctr0..3,key0..1,out0..3")?;
    let mut cases: Vec<([u32; 4], [u32; 2])> = vec![
        ([0; 4], [0; 2]),
        ([u32::MAX; 4], [u32::MAX; 2]),
        ([0x243F_6A88, 0x85A3_08D3, 0x1319_8A2E, 0x0370_7344], [0xA409_3822, 0x299F_31D0]),
    ];
    let mut g = Rng::new(SEED, 0, 5);
    for _ in 0..1024 {
        cases.push(([g.next_u32(), g.next_u32(), g.next_u32(), g.next_u32()], [g.next_u32(), g.next_u32()]));
    }
    for (ctr, key) in cases {
        let o = philox4x32_10(ctr, key);
        let words: Vec<String> = ctr.iter().chain(&key).chain(&o).map(|&w| h32(w)).collect();
        dump.line(words.join(" "))?;
    }
    dump.end()?;

    dump.begin("rng.rng64", "columns=seed,tick,stream,index,value")?;
    let seeds = [0, 1, 0xFFFF_FFFF, 1 << 32, u64::MAX, SEED];
    let ticks = [0, 1, 216_000, 0xFFFF_FFFF, 1 << 32, u64::MAX];
    let streams = [0, 1, 42, u32::MAX];
    let indices = [0, 1, 2, 1 << 32, u64::MAX];
    for &seed in &seeds {
        for &tick in &ticks {
            for &stream in &streams {
                for &index in &indices {
                    let v = rng64(seed, tick, stream, index);
                    dump.line(format!(
                        "{} {} {} {} {}",
                        h64(seed),
                        h64(tick),
                        h32(stream),
                        h64(index),
                        h64(v)
                    ))?;
                }
            }
        }
    }
    for index in 0..4096 {
        let v = rng64(SEED, 60 * 3600, 7, index);
        dump.line(format!("{} {} {} {} {}", h64(SEED), h64(60 * 3600), h32(7), h64(index), h64(v)))?;
    }
    dump.end()?;

    // Derived outputs: each kind draws 128 times from a fresh Rng per key; the index after each
    // draw pins how many raw draws it consumed (rejection sampling).
    let keys: [(u64, u64, u32); 8] = [
        (0, 0, 0),
        (1, 0, 0),
        (0, 1, 0),
        (0, 0, 1),
        (u64::MAX, u64::MAX, u32::MAX),
        (0x1234_5678_9ABC_DEF0, 216_000, 42),
        (0xFEED, 42, 9),
        (1 << 63, 1 << 32, 7),
    ];
    let kinds = rng_kinds();
    dump.begin(
        "rng.derived",
        &format!(
            "keys={} kinds={} draws=128 columns=key,kind,draw,value,index_after",
            keys.len(),
            kinds.len()
        ),
    )?;
    for (ki, &(seed, tick, stream)) in keys.iter().enumerate() {
        dump.line(format!("key k{ki} seed={} tick={} stream={}", h64(seed), h64(tick), h32(stream)))?;
        for (label, f) in &kinds {
            let mut r = Rng::new(seed, tick, stream);
            for draw in 0..128 {
                let value = f(&mut r);
                dump.line(format!("k{ki} {label} {draw} {value} {}", h64(r.index())))?;
            }
        }
        // Index wrap-around and seeking.
        let mut r = Rng::new(seed, tick, stream);
        r.set_index(u64::MAX - 2);
        for draw in 0..6 {
            let v = r.next_u64();
            dump.line(format!("k{ki} wrap {draw} {} {}", h64(v), h64(r.index())))?;
        }
    }
    dump.end()
}

// ---------------------------------------------------------------------------------------------
// Hashes
// ---------------------------------------------------------------------------------------------

/// One `Hasher` write call.
#[derive(Clone, Copy)]
enum W {
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    U128(u128),
    Usize(usize),
    I8(i8),
    I16(i16),
    I32(i32),
    I64(i64),
    I128(i128),
    Isize(isize),
    Bytes(usize),
}

impl W {
    fn apply(self, h: &mut impl Hasher, data: &[u8]) {
        match self {
            W::U8(v) => h.write_u8(v),
            W::U16(v) => h.write_u16(v),
            W::U32(v) => h.write_u32(v),
            W::U64(v) => h.write_u64(v),
            W::U128(v) => h.write_u128(v),
            W::Usize(v) => h.write_usize(v),
            W::I8(v) => h.write_i8(v),
            W::I16(v) => h.write_i16(v),
            W::I32(v) => h.write_i32(v),
            W::I64(v) => h.write_i64(v),
            W::I128(v) => h.write_i128(v),
            W::Isize(v) => h.write_isize(v),
            W::Bytes(n) => h.write(&data[..n]),
        }
    }

    fn label(self) -> String {
        match self {
            W::U8(v) => format!("u8:{v:X}"),
            W::U16(v) => format!("u16:{v:X}"),
            W::U32(v) => format!("u32:{v:X}"),
            W::U64(v) => format!("u64:{v:X}"),
            W::U128(v) => format!("u128:{v:X}"),
            W::Usize(v) => format!("usize:{v:X}"),
            W::I8(v) => format!("i8:{v:X}"),
            W::I16(v) => format!("i16:{v:X}"),
            W::I32(v) => format!("i32:{v:X}"),
            W::I64(v) => format!("i64:{v:X}"),
            W::I128(v) => format!("i128:{v:X}"),
            W::Isize(v) => format!("isize:{v:X}"),
            W::Bytes(n) => format!("bytes:{n}"),
        }
    }
}

/// Write calls with edge and random values of every integer width, and byte strings of
/// lengths around XXH64's 4/8/32-byte steps. `usize`/`isize` values fit 32 bits, so the list is
/// the same on 32-bit targets.
fn hasher_writes(g: &mut Rng) -> Vec<W> {
    let mut w = Vec::new();
    for _ in 0..2 {
        let r = g.next_u64();
        let r2 = g.next_u64();
        w.extend([W::U8(r as u8), W::U16(r as u16), W::U32(r as u32), W::U64(r)]);
        w.extend([W::U128((r as u128) << 64 | r2 as u128), W::Usize(r as u32 as usize)]);
        w.extend([W::I8(r as i8), W::I16(r as i16), W::I32(r as i32), W::I64(r as i64)]);
        w.extend([W::I128(((r as u128) << 64 | r2 as u128) as i128), W::Isize(r as i32 as isize)]);
    }
    w.extend([W::U8(0), W::U8(1), W::U8(0x7F), W::U8(0x80), W::U8(0xFF)]);
    w.extend([W::U16(0), W::U16(u16::MAX), W::U32(0), W::U32(u32::MAX), W::U64(0), W::U64(u64::MAX)]);
    w.extend([W::U128(0), W::U128(u128::MAX), W::Usize(0), W::Usize(u32::MAX as usize)]);
    w.extend([W::I8(i8::MIN), W::I8(-1), W::I16(i16::MIN), W::I16(-1), W::I32(i32::MIN), W::I32(-1)]);
    w.extend([
        W::I64(i64::MIN),
        W::I64(-1),
        W::I128(i128::MIN),
        W::I128(-1),
        W::Isize(-1),
        W::Isize(i32::MIN as isize),
    ]);
    for n in [0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 100, 255, 256, 1000] {
        w.push(W::Bytes(n));
    }
    w
}

fn hash_sections(dump: &mut Dump) -> io::Result<()> {
    let data: Vec<u8> = (0..1u64 << 17).flat_map(|i| rng64(SEED, 1, 1, i).to_le_bytes()).collect(); // 1 MiB
    let seeds = [0, 1, 0x9E37_79B1_85EB_CA87, u64::MAX, SEED];

    dump.begin("hash.xxh64", "columns=seed,offset,len,digest")?;
    for &seed in &seeds {
        for offset in [0usize, 3] {
            for len in (0..=256).chain([511, 512, 513, 1000, 4096, 8192, 1 << 16]) {
                let digest = xxh64(&data[offset..offset + len], seed);
                dump.line(format!("{} {offset} {len} {}", h64(seed), h64(digest)))?;
            }
        }
        dump.line(format!("{} 0 {} {}", h64(seed), data.len(), h64(xxh64(&data, seed))))?;
    }
    dump.end()?;

    dump.begin(
        "hash.xxh64.streaming",
        "columns=seed,chunk,fed,digest (digest after every update for chunks >= 31)",
    )?;
    for &seed in &seeds[..3] {
        for chunk in [1usize, 2, 3, 7, 13, 31, 32, 33, 64, 100, 1000] {
            let mut h = Xxh64::new(seed);
            let mut fed = 0;
            for part in data[..5000].chunks(chunk) {
                h.update(part);
                fed += part.len();
                if chunk >= 31 || fed == 5000 {
                    dump.line(format!("{} {chunk} {fed} {}", h64(seed), h64(h.digest())))?;
                }
            }
            h.reset();
            h.update(b"abc");
            dump.line(format!("{} {chunk} reset+abc {}", h64(seed), h64(h.digest())))?;
        }
    }
    dump.end()?;

    let mut g = Rng::new(SEED, 0, 6);
    let writes = hasher_writes(&mut g);
    for (name, seeded) in [("hash.stable", true), ("hash.fx", false)] {
        dump.begin(
            name,
            "columns=mode,write,finish (seq: one hasher across all writes; fresh: one hasher per write)",
        )?;
        let one = |w: W| -> u64 {
            if seeded {
                let mut h = StableHasher::new();
                w.apply(&mut h, &data);
                h.finish()
            } else {
                let mut h = FxHasher::default();
                w.apply(&mut h, &data);
                h.finish()
            }
        };
        let mut stable_seq = StableHasher::new();
        let mut stable_seeded = StableHasher::with_seed(SEED);
        let mut fx_seq = FxHasher::default();
        for &w in &writes {
            if seeded {
                w.apply(&mut stable_seq, &data);
                w.apply(&mut stable_seeded, &data);
                dump.line(format!("seq {} {}", w.label(), h64(stable_seq.finish())))?;
                dump.line(format!("seq_seeded {} {}", w.label(), h64(stable_seeded.finish())))?;
            } else {
                w.apply(&mut fx_seq, &data);
                dump.line(format!("seq {} {}", w.label(), h64(fx_seq.finish())))?;
            }
            dump.line(format!("fresh {} {}", w.label(), h64(one(w))))?;
        }
        if seeded {
            // std's Hash impls of composite types (length prefixes, str terminator) through it.
            #[derive(Hash)]
            struct S {
                a: u32,
                b: i64,
                c: [u8; 3],
                d: &'static str,
            }
            let values: [(&str, u64); 10] = [
                ("str()", stable_hash("")),
                ("str(abc)", stable_hash("abc")),
                ("str(utf8 2-byte e-acute)", stable_hash("h\u{e9}llo")),
                ("tuple(1u32,-2i64)", stable_hash(&(1u32, -2i64))),
                ("array(str a, str bc)", stable_hash(&["a", "bc"])),
                ("option(Some 5u16)", stable_hash(&Some(5u16))),
                ("option(None u16)", stable_hash(&None::<u16>)),
                ("char(x) bool(true)", stable_hash(&('x', true))),
                ("unit", stable_hash(&())),
                ("struct S", stable_hash(&S { a: 1, b: -2, c: [3, 4, 5], d: "d" })),
            ];
            for (label, v) in values {
                dump.line(format!("stable_hash {} {}", label.replace(' ', "_"), h64(v)))?;
            }
        } else {
            let b = FxBuildHasher::default();
            let values: [(&str, u64); 5] = [
                ("u64(0)", b.hash_one(0u64)),
                ("u64(MAX)", b.hash_one(u64::MAX)),
                ("str(abc)", b.hash_one("abc")),
                ("tuple(7u32,9u8)", b.hash_one((7u32, 9u8))),
                ("array_u16(1,2,3)", b.hash_one([1u16, 2, 3])),
            ];
            for (label, v) in values {
                dump.line(format!("hash_one {label} {}", h64(v)))?;
            }
        }
        dump.end()?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Fixed point
// ---------------------------------------------------------------------------------------------

macro_rules! fixed_section {
    ($dump:expr, $name:literal, $t:ident, $raw:ty, $digits:literal, $stream:expr, $edges:expr, $small:expr) => {{
        let dump: &mut Dump = $dump;
        let hx = |v: $t| format!("{:0w$X}", v.to_raw(), w = $digits);
        let opt = |o: Option<$t>| o.map_or("-".to_string(), hx);
        let mut g = Rng::new(SEED, 0, $stream);
        let mut vals: Vec<$t> = $edges.iter().map(|&r: &$raw| $t::from_raw(r)).collect();
        for _ in 0..32 {
            vals.push($t::from_raw(g.next_u64() as $raw));
        }
        for _ in 0..32 {
            vals.push($t::from_raw((g.next_u64() as $raw) >> ($digits * 4 - $small)));
        }

        dump.begin(
            concat!($name, ".binary"),
            "columns=a,b,checked(add,sub,mul,div),wrapping(add,sub,mul,div),saturating(add,sub,mul,div),plain(+,-,*,/) where checked succeeds",
        )?;
        for &a in &vals {
            for &b in &vals {
                let nz = b != $t::ZERO;
                let (ca, cs, cm, cd) = (a.checked_add(b), a.checked_sub(b), a.checked_mul(b), a.checked_div(b));
                let plain = [ca.map(|_| a + b), cs.map(|_| a - b), cm.map(|_| a * b), cd.map(|_| a / b)];
                let cols = [
                    opt(ca),
                    opt(cs),
                    opt(cm),
                    opt(cd),
                    hx(a.wrapping_add(b)),
                    hx(a.wrapping_sub(b)),
                    hx(a.wrapping_mul(b)),
                    opt(nz.then(|| a.wrapping_div(b))),
                    hx(a.saturating_add(b)),
                    hx(a.saturating_sub(b)),
                    hx(a.saturating_mul(b)),
                    opt(nz.then(|| a.saturating_div(b))),
                    opt(plain[0]),
                    opt(plain[1]),
                    opt(plain[2]),
                    opt(plain[3]),
                ];
                dump.line(format!("{} {} {}", hx(a), hx(b), cols.join(" ")))?;
            }
        }
        dump.end()?;

        dump.begin(
            concat!($name, ".unary"),
            "columns=a,neg(checked,wrapping,saturating,plain),abs(checked,wrapping,saturating,plain),signum,floor,ceil,trunc,round,fract,int(floor,trunc,round),sqrt,f32,f64,display,display.3,debug",
        )?;
        let mut unary = vals.clone();
        for _ in 0..2048 {
            unary.push($t::from_raw(g.next_u64() as $raw));
        }
        for &a in &unary {
            // ceil/trunc/round add ONE to the floor: only below MAX - ONE (plain-operator policy).
            let rounding_ok = a.to_raw() <= $t::MAX.to_raw() - $t::ONE.to_raw();
            let cols = [
                opt(a.checked_neg()),
                hx(a.wrapping_neg()),
                hx(a.saturating_neg()),
                opt(a.checked_neg().map(|_| -a)),
                opt(a.checked_abs()),
                hx(a.wrapping_abs()),
                hx(a.saturating_abs()),
                opt(a.checked_abs().map(|_| a.abs())),
                hx(a.signum()),
                hx(a.floor()),
                opt(rounding_ok.then(|| a.ceil())),
                opt(rounding_ok.then(|| a.trunc())),
                opt(rounding_ok.then(|| a.round())),
                hx(a.fract()),
                h32(a.to_int_floor() as u32),
                h32(a.to_int_trunc() as u32),
                h64(a.to_int_round() as u64),
                opt(a.checked_sqrt()),
                h32(a.to_f32().to_bits()),
                h64(a.to_f64().to_bits()),
                format!("{a}"),
                format!("{a:.3}"),
                format!("{a:?}"),
            ];
            dump.line(format!("{} {}", hx(a), cols.join(" ")))?;
        }
        dump.end()?;

        dump.begin(concat!($name, ".convert"), "from_int / from_ratio / from_f64 / from_f32 / lerp / sum / constants")?;
        for v in [i32::MIN, -32769, -32768, -1, 0, 1, 32767, 32768, i32::MAX] {
            let c = $t::checked_from_int(v);
            let plain = c.map(|_| $t::from_int(v));
            dump.line(format!("from_int {} {} {} {}", h32(v as u32), opt(c), hx($t::saturating_from_int(v)), opt(plain)))?;
        }
        for num in [i32::MIN, -32768, -7, -1, 0, 1, 3, 22, 355, 32767, i32::MAX] {
            for den in [i32::MIN, -3, -1, 1, 2, 3, 7, 113, 65536, i32::MAX] {
                // Only quotients that fit the format (plain-operator overflow policy otherwise).
                let fits = (num as i64).abs() * 2 < ($t::MAX.to_raw() as i128 >> ($digits * 2 - 1)) as i64 * (den as i64).abs();
                let r = fits.then(|| $t::from_ratio(num, den));
                dump.line(format!("from_ratio {} {} {}", h32(num as u32), h32(den as u32), opt(r)))?;
            }
        }
        let mut floats = specials64();
        for k in -64..64 {
            floats.push((k as f64 + 0.5) / (1u64 << ($digits * 2)) as f64); // ties in the last place
        }
        let lim = ($t::MAX.to_raw() as f64) / (1u64 << ($digits * 2)) as f64;
        for x in [lim, -lim - 1.0, 0.25, 1.0 / 3.0] {
            around64(&mut floats, x, 3);
            around64(&mut floats, -x, 3);
        }
        for _ in 0..1024 {
            floats.push(g.range_f64(-1.2 * lim, 1.2 * lim));
            floats.push(f64::from_bits(g.next_u64()));
        }
        for x in floats {
            let (a, b, c) = ($t::from_f64(x), $t::checked_from_f64(x), $t::from_f32(x as f32));
            dump.line(format!("from_f64 {} {} {} {}", h64(x.to_bits()), hx(a), opt(b), hx(c)))?;
        }
        for i in 0..256usize {
            let (a, b) = (vals[(i * 7) % vals.len()], vals[(i * 13 + 5) % vals.len()]);
            let t = $t::from_raw((g.next_u64() as $raw).rem_euclid($t::ONE.to_raw() + 1)); // [0, 1]
            let ok = b.checked_sub(a).and_then(|d| d.checked_mul(t)).and_then(|d| d.checked_add(a)).is_some();
            dump.line(format!("lerp {} {} {} {}", hx(a), hx(b), hx(t), opt(ok.then(|| a.lerp(b, t)))))?;
        }
        let small: Vec<$t> = (0..100).map(|_| $t::from_raw((g.next_u64() as $raw) >> ($digits * 4 - 20))).collect();
        dump.line(format!("sum {}", hx(small.iter().copied().sum::<$t>())))?;
        let consts = [
            $t::PI,
            $t::TAU,
            $t::FRAC_PI_2,
            $t::FRAC_PI_4,
            $t::E,
            $t::SQRT_2,
            $t::LN_2,
            $t::ONE,
            $t::NEG_ONE,
            $t::HALF,
            $t::DELTA,
            $t::MIN,
            $t::MAX,
        ];
        let consts: Vec<String> = consts.iter().map(|&c| hx(c)).collect();
        dump.line(format!("constants {}", consts.join(" ")))?;
        dump.end()?;
        Ok::<Vec<$t>, io::Error>(vals)
    }};
}

const FX32_EDGES: [i32; 30] = [
    i32::MIN,
    i32::MIN + 1,
    i32::MIN + 0x8000,
    -0x4000_0000,
    -0x0001_8000,
    -0x0001_0001,
    -0x0001_0000,
    -0xFFFF,
    -0x8001,
    -0x8000,
    -0x7FFF,
    -2,
    -1,
    0,
    1,
    2,
    0x7FFF,
    0x8000,
    0x8001,
    0xFFFF,
    0x0001_0000,
    0x0001_0001,
    0x0001_8000,
    0x0002_8000,
    0xB505,
    0x0003_243F,
    0x4000_0000,
    i32::MAX - 0x8000,
    i32::MAX - 1,
    i32::MAX,
];

const FX64_EDGES: [i64; 30] = [
    i64::MIN,
    i64::MIN + 1,
    i64::MIN + 0x8000_0000,
    -0x4000_0000_0000_0000,
    -0x0000_0001_8000_0000,
    -0x0000_0001_0000_0001,
    -0x0000_0001_0000_0000,
    -0xFFFF_FFFF,
    -0x8000_0001,
    -0x8000_0000,
    -0x7FFF_FFFF,
    -2,
    -1,
    0,
    1,
    2,
    0x7FFF_FFFF,
    0x8000_0000,
    0x8000_0001,
    0xFFFF_FFFF,
    0x0000_0001_0000_0000,
    0x0000_0001_0000_0001,
    0x0000_0001_8000_0000,
    0x0000_0002_8000_0000,
    0xB504_F334,
    0x0000_0003_243F_6A89,
    0x4000_0000_0000_0000,
    i64::MAX - 0x8000_0000,
    i64::MAX - 1,
    i64::MAX,
];

fn fixed_sections(dump: &mut Dump) -> io::Result<()> {
    let v32 = fixed_section!(dump, "fixed.fx32", Fx32, i32, 8, 7, FX32_EDGES, 20)?;
    let v64 = fixed_section!(dump, "fixed.fx64", Fx64, i64, 16, 8, FX64_EDGES, 40)?;
    dump.begin(
        "fixed.cross",
        "columns=value,Fx32->Fx64 | Fx64->checked Fx32,to_fx32 (where checked succeeds)",
    )?;
    for a in v32 {
        dump.line(format!("fx32 {} {}", h32(a.to_raw() as u32), h64(Fx64::from(a).to_raw() as u64)))?;
    }
    for a in v64 {
        let c = a.checked_to_fx32();
        let p = c.map(|_| a.to_fx32());
        let f = |o: Option<Fx32>| o.map_or("-".to_string(), |v| h32(v.to_raw() as u32));
        dump.line(format!("fx64 {} {} {}", h64(a.to_raw() as u64), f(c), f(p)))?;
    }
    dump.end()
}

// ---------------------------------------------------------------------------------------------
// Morton codes and bit selection
// ---------------------------------------------------------------------------------------------

fn morton_bits_sections(dump: &mut Dump) -> io::Result<()> {
    let mut g = Rng::new(SEED, 0, 9);
    dump.begin("morton.3d", "columns=x,y,z,encode3,decode3(x,y,z),encode3_uvec")?;
    let mut triples: Vec<(u32, u32, u32)> =
        vec![(0, 0, 0), (morton::MORTON3_MAX, morton::MORTON3_MAX, morton::MORTON3_MAX)];
    triples.push((u32::MAX, u32::MAX, u32::MAX));
    for b in 0..32 {
        triples.extend([(1 << b, 0, 0), (0, 1 << b, 0), (0, 0, 1 << b)]);
    }
    for _ in 0..4096 {
        triples.push((g.next_u32(), g.next_u32(), g.next_u32()));
    }
    for (x, y, z) in triples {
        let c = morton::encode3(x, y, z);
        let (a, b, cc) = morton::decode3(c);
        let u = morton::encode3_uvec(UVec3::new(x, y, z));
        let du = morton::decode3_uvec(c);
        assert_eq!((du.x, du.y, du.z), (a, b, cc));
        dump.line(format!(
            "{} {} {} {} {} {} {} {}",
            h32(x),
            h32(y),
            h32(z),
            h64(c),
            h32(a),
            h32(b),
            h32(cc),
            h64(u)
        ))?;
    }
    dump.end()?;

    dump.begin("morton.3d_i32", "columns=x,y,z,encode3_i32,decode3_i32")?;
    for i in 0..3072 {
        let v = if i < 2048 {
            IVec3::new(
                g.range_i32(-(1 << 20), 1 << 20),
                g.range_i32(-(1 << 20), 1 << 20),
                g.range_i32(-(1 << 20), 1 << 20),
            )
        } else {
            IVec3::new(g.next_u32() as i32, g.next_u32() as i32, g.next_u32() as i32)
        };
        let c = morton::encode3_i32(v);
        let back = morton::decode3_i32(c);
        dump.line(format!(
            "{} {} {} {} {} {} {}",
            h32(v.x as u32),
            h32(v.y as u32),
            h32(v.z as u32),
            h64(c),
            h32(back.x as u32),
            h32(back.y as u32),
            h32(back.z as u32)
        ))?;
    }
    dump.end()?;

    dump.begin(
        "morton.2d",
        "columns=x,y,encode2,decode2(x,y) | spread3,compact3,spread2,compact2 of a random word",
    )?;
    for i in 0..2048 {
        let (x, y) = if i < 64 {
            (1u32 << (i % 32), (i as u32 / 32) * u32::MAX)
        } else {
            (g.next_u32(), g.next_u32())
        };
        let c = morton::encode2(x, y);
        let (a, b) = morton::decode2(c);
        dump.line(format!("{} {} {} {} {}", h32(x), h32(y), h64(c), h32(a), h32(b)))?;
    }
    for _ in 0..1024 {
        let (v, w) = (g.next_u32(), g.next_u64());
        dump.line(format!(
            "bits {} {} {} {} {} {}",
            h32(v),
            h64(w),
            h64(morton::spread_bits3(v)),
            h32(morton::compact_bits3(w)),
            h64(morton::spread_bits2(v)),
            h32(morton::compact_bits2(w))
        ))?;
    }
    dump.end()?;

    dump.begin("bits", "select_u64 / Bits64 rank, select, first_one / Bits512 count, rank, select")?;
    let opt = |o: Option<u32>| o.map_or("-".to_string(), |v| format!("{v}"));
    for i in 0..1024 {
        let w = match i % 4 {
            0 => g.next_u64(),
            1 => g.next_u64() & g.next_u64() & g.next_u64(),
            2 => g.next_u64() | g.next_u64(),
            _ => 1u64.rotate_left(i as u32 / 4),
        };
        let c = w.count_ones();
        let sel = [0, c / 2, c.saturating_sub(1), c].map(|k| opt(select_u64(w, k)));
        let b = Bits64(w);
        let rank = [0, 1, 17, 63, 64].map(|r| format!("{}", b.rank(r)));
        dump.line(format!(
            "word {} {c} {} {} {} {}",
            h64(w),
            sel.join(" "),
            rank.join(" "),
            opt(b.select(c / 3)),
            opt(b.first_one())
        ))?;
    }
    for _ in 0..64 {
        let words: [u64; 8] = std::array::from_fn(|_| g.next_u64() & g.next_u64());
        let b = Bits512(words);
        let c = b.count();
        let rank: Vec<String> = (0..=512).step_by(37).map(|i| format!("{}", b.rank(i))).collect();
        let sel: Vec<String> = [0, 1, c / 2, c.saturating_sub(1), c]
            .iter()
            .map(|&k| b.select(k).map_or("-".to_string(), |v| format!("{v}")))
            .collect();
        let w: Vec<String> = words.iter().map(|&x| h64(x)).collect();
        dump.line(format!("brick {} {c} {} {}", w.join(" "), rank.join(","), sel.join(",")))?;
    }
    dump.end()
}

// ---------------------------------------------------------------------------------------------

/// Target features fixed at compile time (stderr only: they differ between variants by design).
fn build_info() -> String {
    let feats = [
        ("sse2", cfg!(target_feature = "sse2")),
        ("sse4.1", cfg!(target_feature = "sse4.1")),
        ("popcnt", cfg!(target_feature = "popcnt")),
        ("avx", cfg!(target_feature = "avx")),
        ("avx2", cfg!(target_feature = "avx2")),
        ("fma", cfg!(target_feature = "fma")),
        ("bmi2", cfg!(target_feature = "bmi2")),
        ("avx512f", cfg!(target_feature = "avx512f")),
        ("avx512vl", cfg!(target_feature = "avx512vl")),
        ("avx512dq", cfg!(target_feature = "avx512dq")),
        ("avx512bw", cfg!(target_feature = "avx512bw")),
    ];
    let f: Vec<String> = feats.iter().map(|(n, on)| format!("{}{n}", if *on { "+" } else { "-" })).collect();
    format!(
        "golden_dump build: arch={} debug_assertions={} target_features={}",
        std::env::consts::ARCH,
        cfg!(debug_assertions),
        f.join(",")
    )
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, to_file): (Box<dyn Write>, bool) = match args.as_slice() {
        [] => (Box::new(io::stdout().lock()), false),
        [flag, path] if flag == "--out" => (Box::new(std::fs::File::create(path)?), true),
        _ => {
            eprintln!("usage: golden_dump [--out PATH]");
            std::process::exit(2);
        }
    };
    eprintln!("{}", build_info());
    let mut dump = Dump::new(out);
    dump.line("vx-core golden dump format=1".to_string())?;
    dmath_sections(&mut dump)?;
    rng_sections(&mut dump)?;
    hash_sections(&mut dump)?;
    fixed_sections(&mut dump)?;
    morton_bits_sections(&mut dump)?;
    let summary = dump.finish()?;
    if to_file {
        let mut so = io::stdout().lock();
        for line in summary {
            writeln!(so, "{line}")?;
        }
    }
    Ok(())
}
