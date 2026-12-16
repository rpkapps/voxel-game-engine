//! dmath tests: special values, dense accuracy sweeps against std, symmetry, reduction
//! consistency, golden bit patterns, plus ignored exhaustive and timing runs.
//!
//! Accuracy methodology:
//! - `f64` functions are compared with std (glibc libm on the development machine) as integer
//!   ulp distance. std itself is not exact (glibc documents <= 1 ulp for these functions, most are
//!   within ~0.5x), so the true error is bounded by the measured distance plus std's error.
//! - `f32` functions are compared with the std `f64` function evaluated at the (exactly
//!   widened) argument, as a fractional ulp(f32) error. std's f64 error is ~2^-29 ulp(f32),
//!   negligible at the reported precision.

use super::f32 as s;
use super::f64 as d;

// ---------------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------------

/// SplitMix64: an independent sampler so these tests do not depend on `crate::rng`.
struct Sm(u64);
impl Sm {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }
    fn uniform(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
    /// Random finite f64 with a uniformly chosen bit pattern in the given exponent range.
    fn bits_in(&mut self, emin: u64, emax: u64, signed: bool) -> f64 {
        let e = emin + self.next() % (emax - emin + 1);
        let m = self.next() & ((1u64 << 52) - 1);
        let sgn = if signed { self.next() & (1u64 << 63) } else { 0 };
        f64::from_bits(sgn | (e << 52) | m)
    }
}

fn ord64(x: f64) -> i128 {
    let b = x.to_bits() as i64;
    if b < 0 { i64::MIN as i128 - b as i128 } else { b as i128 }
}

/// Integer ulp distance; both NaN -> 0, one NaN -> u64::MAX. +0 and -0 are 0 apart.
fn ulp64(a: f64, b: f64) -> u64 {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => 0,
        (false, false) => (ord64(a) - ord64(b)).unsigned_abs().min(u64::MAX as u128) as u64,
        _ => u64::MAX,
    }
}

/// Fractional error of `r` in ulp(f32) of the f64 reference `reference`.
fn err32(r: f32, reference: f64) -> f64 {
    if reference.is_nan() || r.is_nan() {
        return if reference.is_nan() && r.is_nan() { 0.0 } else { f64::INFINITY };
    }
    if r.is_infinite() || reference.abs() >= f32::MAX as f64 {
        return if (reference as f32) == r { 0.0 } else { f64::INFINITY };
    }
    let a = reference.abs();
    let ulp = if a < f32::MIN_POSITIVE as f64 {
        2f64.powi(-149)
    } else {
        let e = ((a.to_bits() >> 52) & 0x7ff) as i32 - 1023;
        2f64.powi(e - 23)
    };
    (r as f64 - reference).abs() / ulp
}

#[derive(Default, Debug)]
struct Stat64 {
    n: u64,
    max: u64,
    worst_x: f64,
    worst_y: f64,
    gt1: u64,
}
impl Stat64 {
    fn add(&mut self, x: f64, y: f64, ours: f64, reference: f64) {
        let u = ulp64(ours, reference);
        self.n += 1;
        if u > 1 {
            self.gt1 += 1;
        }
        if u > self.max {
            self.max = u;
            self.worst_x = x;
            self.worst_y = y;
        }
    }
}

#[derive(Default, Debug)]
struct Stat32 {
    n: u64,
    max: f64,
    worst_x: f32,
    worst_y: f32,
    not_cr: u64,
}
impl Stat32 {
    fn add(&mut self, x: f32, y: f32, ours: f32, reference: f64) {
        let e = err32(ours, reference);
        self.n += 1;
        if !(ours.is_nan() && reference.is_nan()) && ours.to_bits() != (reference as f32).to_bits() {
            self.not_cr += 1;
        }
        if e > self.max || e.is_nan() {
            self.max = e;
            self.worst_x = x;
            self.worst_y = y;
        }
    }
}

/// Sample count scaled for debug (opt-level 1) vs release test runs.
fn count(n: u64) -> u64 {
    if cfg!(debug_assertions) { n / 4 } else { n }
}

// ---------------------------------------------------------------------------------------------
// Domains shared by the f64 and f32 sweeps
// ---------------------------------------------------------------------------------------------

type Gen = fn(&mut Sm) -> f64;

fn trig_domains() -> Vec<(&'static str, Gen)> {
    vec![
        ("[-pi/4,pi/4]", |r| r.uniform(-core::f64::consts::FRAC_PI_4, core::f64::consts::FRAC_PI_4)),
        ("[-10,10]", |r| r.uniform(-10.0, 10.0)),
        ("[-1e5,1e5]", |r| r.uniform(-1e5, 1e5)),
        ("[-2e6,2e6]", |r| r.uniform(-2e6, 2e6)),
        ("|x| in [2^-40,2^30] log", |r| r.bits_in(1023 - 40, 1023 + 30, true)),
        ("|x| in [2^20,2^1023] log", |r| r.bits_in(1023 + 20, 2046, true)),
        ("near k*pi/2", |r| {
            let k = (r.next() % 2_000_000) as f64;
            let x = k * core::f64::consts::FRAC_PI_2;
            f64::from_bits(x.to_bits().wrapping_add(r.next() % 9).wrapping_sub(4))
        }),
    ]
}

fn atan_domains() -> Vec<(&'static str, Gen)> {
    vec![("[-4,4]", |r| r.uniform(-4.0, 4.0)), ("all magnitudes", |r| r.bits_in(0, 2046, true))]
}

fn asin_domains() -> Vec<(&'static str, Gen)> {
    vec![
        ("[-1,1]", |r| r.uniform(-1.0, 1.0)),
        ("near +-1", |r| {
            let v = 1.0 - r.bits_in(1023 - 60, 1023 - 1, false);
            if r.next() & 1 == 0 { v } else { -v }
        }),
        ("tiny", |r| r.bits_in(1023 - 60, 1023 - 2, true)),
    ]
}

fn exp_domains() -> Vec<(&'static str, Gen)> {
    vec![
        ("[-1,1]", |r| r.uniform(-1.0, 1.0)),
        ("[-746,710]", |r| r.uniform(-746.0, 710.0)),
        ("tiny", |r| r.bits_in(1023 - 60, 1023 - 1, true)),
    ]
}

fn exp2_domains() -> Vec<(&'static str, Gen)> {
    vec![
        ("[-1,1]", |r| r.uniform(-1.0, 1.0)),
        ("[-1076,1025]", |r| r.uniform(-1076.0, 1025.0)),
        ("tiny", |r| r.bits_in(1023 - 60, 1023 - 1, true)),
        ("[-1075,-1022] (subnormal results)", |r| r.uniform(-1075.0, -1022.0)),
    ]
}

fn log_domains() -> Vec<(&'static str, Gen)> {
    vec![
        ("[0.5,2]", |r| r.uniform(0.5, 2.0)),
        ("near 1", |r| {
            let d = r.bits_in(1023 - 50, 1023 - 2, false);
            if r.next() & 1 == 0 { 1.0 + d } else { 1.0 - d }
        }),
        ("all positive incl. subnormal", |r| r.bits_in(0, 2046, false)),
    ]
}

type Gen2 = fn(&mut Sm) -> (f64, f64);

fn atan2_domains() -> Vec<(&'static str, Gen2)> {
    vec![
        ("[-10,10]^2", |r| (r.uniform(-10.0, 10.0), r.uniform(-10.0, 10.0))),
        ("all magnitudes", |r| (r.bits_in(0, 2046, true), r.bits_in(0, 2046, true))),
        ("close magnitudes", |r| {
            let x = r.bits_in(1023 - 100, 1023 + 100, true);
            let y = x * r.uniform(-2.0, 2.0);
            (y, x)
        }),
        ("both subnormal or tiny", |r| (r.bits_in(0, 3, true), r.bits_in(0, 3, true))),
    ]
}

fn pow_domains() -> Vec<(&'static str, Gen2)> {
    vec![
        ("x in [2^-20,2^20], y in [-30,30]", |r| {
            (r.bits_in(1023 - 20, 1023 + 20, false), r.uniform(-30.0, 30.0))
        }),
        ("x in [0,4], y in [-200,200]", |r| (r.uniform(0.0, 4.0), r.uniform(-200.0, 200.0))),
        ("x near 1, |y| large", |r| {
            let d = r.bits_in(1023 - 40, 1023 - 10, false);
            let x = if r.next() & 1 == 0 { 1.0 + d } else { 1.0 - d };
            (x, r.uniform(-1e12, 1e12))
        }),
        ("x near 1, 2^20 <= |y| <= 2^31", |r| {
            let d = r.bits_in(1023 - 40, 1023 - 8, false);
            let x = if r.next() & 1 == 0 { 1.0 + d } else { 1.0 - d };
            let y = r.uniform(1048576.0, 2147483648.0);
            (x, if r.next() & 1 == 0 { y } else { -y })
        }),
        ("x near 1, |y| > 2^31, finite result", |r| {
            let d = r.bits_in(1023 - 52, 1023 - 21, false);
            let x = if r.next() & 1 == 0 { 1.0 + d } else { 1.0 - d };
            let y = r.uniform(-1100.0, 1100.0) / x.log2();
            (x, if y.abs() > 2147483648.0 { y } else { y.signum() * 2147483649.0 })
        }),
        ("x < 0, integer y", |r| (-r.uniform(0.0, 50.0), (r.next() % 400) as f64 - 200.0)),
        ("results near over/underflow", |r| {
            let x = r.uniform(1.5, 1e4);
            let target = if r.next() & 1 == 0 { 1023.5 } else { -1074.0 };
            let y = target / x.log2() * r.uniform(0.995, 1.005);
            (x, y)
        }),
        ("x subnormal or huge", |r| (r.bits_in(0, 2046, false), r.uniform(-2.0, 2.0))),
        ("x any exponent, y s.t. result in range", |r| {
            let x = r.bits_in(0, 2046, false);
            (x, r.uniform(-1074.0, 1023.9) / x.log2())
        }),
        ("x near 1, |y| within 5000 of 2^31 (path switch)", |r| {
            let d = r.bits_in(1023 - 52, 1023 - 20, false);
            let x = if r.next() & 1 == 0 { 1.0 + d } else { 1.0 - d };
            let y = r.uniform(2147483648.0 - 5000.0, 2147483648.0 + 5000.0);
            (x, if r.next() & 1 == 0 { y } else { -y })
        }),
    ]
}

// ---------------------------------------------------------------------------------------------
// Sweeps
// ---------------------------------------------------------------------------------------------

/// Runs a unary f64 sweep; returns the overall max ulp distance.
fn sweep64(
    name: &str,
    ours: fn(f64) -> f64,
    reference: fn(f64) -> f64,
    domains: &[(&str, Gen)],
    n: u64,
) -> u64 {
    let mut overall = 0;
    for (i, (dname, g)) in domains.iter().enumerate() {
        let mut r = Sm(0xD1CE_0000 + i as u64);
        let mut st = Stat64::default();
        for _ in 0..count(n) {
            let x = g(&mut r);
            st.add(x, 0.0, ours(x), reference(x));
        }
        println!(
            "f64 {name:6} {dname:30} n={:8} max_ulp={} (>1ulp: {}) worst x={:e}",
            st.n, st.max, st.gt1, st.worst_x
        );
        overall = overall.max(st.max);
    }
    overall
}

fn sweep64_2(
    name: &str,
    ours: fn(f64, f64) -> f64,
    reference: fn(f64, f64) -> f64,
    domains: &[(&str, Gen2)],
    n: u64,
) -> u64 {
    let mut overall = 0;
    for (i, (dname, g)) in domains.iter().enumerate() {
        let mut r = Sm(0xB1CE_0000 + i as u64);
        let mut st = Stat64::default();
        for _ in 0..count(n) {
            let (a, b) = g(&mut r);
            st.add(a, b, ours(a, b), reference(a, b));
        }
        println!(
            "f64 {name:6} {dname:30} n={:8} max_ulp={} (>1ulp: {}) worst=({:e}, {:e})",
            st.n, st.max, st.gt1, st.worst_x, st.worst_y
        );
        overall = overall.max(st.max);
    }
    overall
}

fn sweep32(
    name: &str,
    ours: fn(f32) -> f32,
    reference: fn(f64) -> f64,
    domains: &[(&str, Gen)],
    n: u64,
) -> f64 {
    let mut overall: f64 = 0.0;
    for (i, (dname, g)) in domains.iter().enumerate() {
        let mut r = Sm(0x5EED_0000 + i as u64);
        let mut st = Stat32::default();
        for _ in 0..count(n) {
            let x = g(&mut r) as f32;
            st.add(x, 0.0, ours(x), reference(x as f64));
        }
        println!(
            "f32 {name:6} {dname:30} n={:8} max_err={:.6} ulp (not correctly rounded: {}) worst x={:e}",
            st.n, st.max, st.not_cr, st.worst_x
        );
        // The README states that no sampled f32 result differs from `(std f64 result) as f32`.
        // (Reference quality: this relies on the host libm's f64 result rounding to the same
        // f32, which holds for glibc 2.39; see the module docs.)
        assert_eq!(st.not_cr, 0, "f32 {name} {dname}: results differ from (std f64) as f32");
        overall = overall.max(st.max);
    }
    overall
}

fn sweep32_2(
    name: &str,
    ours: fn(f32, f32) -> f32,
    reference: fn(f64, f64) -> f64,
    domains: &[(&str, Gen2)],
    n: u64,
) -> f64 {
    let mut overall: f64 = 0.0;
    for (i, (dname, g)) in domains.iter().enumerate() {
        let mut r = Sm(0x7EED_0000 + i as u64);
        let mut st = Stat32::default();
        for _ in 0..count(n) {
            let (a, b) = g(&mut r);
            let (a, b) = (a as f32, b as f32);
            st.add(a, b, ours(a, b), reference(a as f64, b as f64));
        }
        println!(
            "f32 {name:6} {dname:30} n={:8} max_err={:.6} ulp (not correctly rounded: {}) worst=({:e}, {:e})",
            st.n, st.max, st.not_cr, st.worst_x, st.worst_y
        );
        assert_eq!(st.not_cr, 0, "f32 {name} {dname}: results differ from (std f64) as f32");
        overall = overall.max(st.max);
    }
    overall
}

const N: u64 = 400_000;
/// Documented bound for f64 functions: max ulp distance from std over all sweeps.
const MAX_ULP_F64: u64 = 1;
/// Documented bound for f32 functions: 0.5 ulp + double-rounding slack (theory: 2^-28).
const MAX_ERR_F32: f64 = 0.5 + 1e-6;

#[test]
fn accuracy_f64_trig() {
    let dom = trig_domains();
    let a = sweep64("sin", d::sin, f64::sin, &dom, N);
    let b = sweep64("cos", d::cos, f64::cos, &dom, N);
    let c = sweep64("tan", d::tan, f64::tan, &dom, N);
    println!("max: sin {a} cos {b} tan {c}");
    assert!(a <= MAX_ULP_F64 && b <= MAX_ULP_F64 && c <= MAX_ULP_F64);
}

#[test]
fn accuracy_f64_inverse_trig() {
    let a = sweep64("atan", d::atan, f64::atan, &atan_domains(), N);
    let b = sweep64("asin", d::asin, f64::asin, &asin_domains(), N);
    let c = sweep64("acos", d::acos, f64::acos, &asin_domains(), N);
    let e = sweep64_2("atan2", d::atan2, f64::atan2, &atan2_domains(), N);
    println!("max: atan {a} asin {b} acos {c} atan2 {e}");
    assert!([a, b, c, e].iter().all(|&m| m <= MAX_ULP_F64));
}

#[test]
fn accuracy_f64_exp_log_pow() {
    let a = sweep64("exp", d::exp, f64::exp, &exp_domains(), N);
    let b = sweep64("exp2", d::exp2, f64::exp2, &exp2_domains(), N);
    let c = sweep64("ln", d::ln, f64::ln, &log_domains(), N);
    let e = sweep64("log2", d::log2, f64::log2, &log_domains(), N);
    let f = sweep64_2("pow", d::pow, f64::powf, &pow_domains(), N);
    println!("max: exp {a} exp2 {b} ln {c} log2 {e} pow {f}");
    assert!([a, b, c, e, f].iter().all(|&m| m <= MAX_ULP_F64));
}

#[test]
fn accuracy_f32_all() {
    let mut t32 = trig_domains();
    t32.push(("|x| in [2^20,2^127] log", |r| r.bits_in(1023 + 20, 1023 + 127, true)));
    let mut pow32 = pow_domains();
    pow32.push(("f32 results near over/underflow", |r| {
        let x = r.uniform(1.5, 1e4);
        let target = if r.next() & 1 == 0 { 127.5 } else { -149.0 };
        (x, target / x.log2() * r.uniform(0.99, 1.01))
    }));
    let r = [
        sweep32("sin", s::sin, f64::sin, &t32, N),
        sweep32("cos", s::cos, f64::cos, &t32, N),
        sweep32("tan", s::tan, f64::tan, &t32, N),
        sweep32("atan", s::atan, f64::atan, &atan_domains(), N),
        sweep32("asin", s::asin, f64::asin, &asin_domains(), N),
        sweep32("acos", s::acos, f64::acos, &asin_domains(), N),
        sweep32("exp", s::exp, f64::exp, &exp_domains(), N),
        sweep32("exp2", s::exp2, f64::exp2, &exp2_domains(), N),
        sweep32("ln", s::ln, f64::ln, &log_domains(), N),
        sweep32("log2", s::log2, f64::log2, &log_domains(), N),
        sweep32_2("atan2", s::atan2, f64::atan2, &atan2_domains(), N),
        sweep32_2("pow", s::pow, f64::powf, &pow32, N),
    ];
    println!("f32 max errors: {r:?}");
    assert!(r.iter().all(|&e| e <= MAX_ERR_F32), "f32 error bound exceeded: {r:?}");
}

// ---------------------------------------------------------------------------------------------
// Special values against std
// ---------------------------------------------------------------------------------------------

fn specials64() -> Vec<f64> {
    use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};
    vec![
        0.0,
        -0.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        -f64::NAN,
        // NaNs with payloads, a signalling NaN and a negative quiet NaN with payload.
        f64::from_bits(0x7FF0_0000_0000_0001),
        f64::from_bits(0x7FF4_0000_0000_0000),
        f64::from_bits(0xFFF8_0000_DEAD_BEEF),
        1.0,
        -1.0,
        0.5,
        -0.5,
        2.0,
        -2.0,
        f64::MIN_POSITIVE,
        -f64::MIN_POSITIVE,
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::from_bits(0x000F_FFFF_FFFF_FFFF),
        f64::MAX,
        -f64::MAX,
        FRAC_PI_4,
        FRAC_PI_2,
        -FRAC_PI_2,
        PI,
        1e-300,
        1e300,
        1e22,
        709.782712893384,
        709.7827128933841,
        -708.3964185322641,
        -745.1332191019411,
        -745.1332191019412,
        1023.9999999999999,
        1024.0,
        -1022.0,
        -1074.0,
        -1074.5,
        -1075.0,
        -1075.0000000000002,
        0.9999999999999999,
        1.0000000000000002,
        0.975,
        -0.975,
        2.4375,
        0.4375,
        1.1875,
        // Kahan/McDonald hardest case for reduction modulo pi/2.
        6381956970095103.0 * 2f64.powi(797),
    ]
}

/// A result that must match std bit for bit (not merely within 1 ulp): NaN, infinities and
/// signed zeros. (Results of exactly +-1 are not included: glibc's pow(1 - 2^-53, -1) returns
/// 1.0 while the correctly rounded value is 1 + 2^-52, which is what dmath returns.)
fn exact_class(v: f64) -> bool {
    v.is_nan() || v.is_infinite() || v == 0.0
}

/// Inputs where glibc 2.39 is known to be wrong by more than 1 ulp; these are verified against
/// exact arithmetic in `known_glibc_inaccuracies` instead.
fn glibc_is_inaccurate(name: &str, x: f64) -> bool {
    matches!(name, "cos" | "tan") && x == 6381956970095103.0 * 2f64.powi(797)
}

fn check_special64(name: &str, ours: f64, reference: f64, args: &str) {
    if reference.is_nan() {
        assert_eq!(
            ours.to_bits(),
            f64::NAN.to_bits(),
            "{name}({args}): expected canonical NaN, got {ours:e}"
        );
    } else if exact_class(reference) {
        assert_eq!(ours.to_bits(), reference.to_bits(), "{name}({args}): ours {ours:e} std {reference:e}");
    } else {
        assert!(
            ulp64(ours, reference) <= MAX_ULP_F64 && ours.is_sign_negative() == reference.is_sign_negative(),
            "{name}({args}): ours {ours:e} std {reference:e}"
        );
    }
}

fn check_special32(name: &str, ours: f32, reference: f64, args: &str) {
    if reference.is_nan() {
        assert_eq!(
            ours.to_bits(),
            f32::NAN.to_bits(),
            "{name}({args}): expected canonical NaN, got {ours:e}"
        );
        return;
    }
    let cr = reference as f32;
    if exact_class(reference) || exact_class(cr as f64) {
        assert_eq!(ours.to_bits(), cr.to_bits(), "{name}({args}): ours {ours:e} ref {reference:e}");
    } else {
        assert!(err32(ours, reference) <= MAX_ERR_F32, "{name}({args}): ours {ours:e} ref {reference:e}");
    }
}

type Un64 = (&'static str, fn(f64) -> f64, fn(f64) -> f64);
type Un32 = (&'static str, fn(f32) -> f32, fn(f64) -> f64);

fn unary64() -> Vec<Un64> {
    vec![
        ("sin", d::sin, f64::sin),
        ("cos", d::cos, f64::cos),
        ("tan", d::tan, f64::tan),
        ("atan", d::atan, f64::atan),
        ("asin", d::asin, f64::asin),
        ("acos", d::acos, f64::acos),
        ("exp", d::exp, f64::exp),
        ("exp2", d::exp2, f64::exp2),
        ("ln", d::ln, f64::ln),
        ("log2", d::log2, f64::log2),
        ("sqrt", d::sqrt, f64::sqrt),
    ]
}

fn unary32() -> Vec<Un32> {
    vec![
        ("sin", s::sin, f64::sin),
        ("cos", s::cos, f64::cos),
        ("tan", s::tan, f64::tan),
        ("atan", s::atan, f64::atan),
        ("asin", s::asin, f64::asin),
        ("acos", s::acos, f64::acos),
        ("exp", s::exp, f64::exp),
        ("exp2", s::exp2, f64::exp2),
        ("ln", s::ln, f64::ln),
        ("log2", s::log2, f64::log2),
        ("sqrt", s::sqrt, f64::sqrt),
    ]
}

#[test]
fn special_values_unary_f64() {
    for (name, ours, reference) in unary64() {
        for x in specials64() {
            if glibc_is_inaccurate(name, x) {
                continue;
            }
            check_special64(name, ours(x), reference(x), &format!("{x:e}"));
        }
    }
}

#[test]
fn special_values_unary_f32() {
    let mut xs: Vec<f32> = specials64().iter().map(|&v| v as f32).collect();
    xs.extend([
        f32::MAX,
        -f32::MAX,
        f32::MIN_POSITIVE,
        f32::from_bits(1),
        88.72283,
        88.72284,
        -103.97208,
        -103.27893,
        127.99999,
        128.0,
        -149.0,
        -150.0,
        -149.5,
        0.99999994,
        1.0000001,
        f32::from_bits(0x7F80_0001),
        f32::from_bits(0xFFC0_1234),
        f32::from_bits(0x7FA0_0000),
    ]);
    for (name, ours, reference) in unary32() {
        for &x in &xs {
            check_special32(name, ours(x), reference(x as f64), &format!("{x:e}"));
        }
    }
}

fn binary_specials() -> Vec<f64> {
    vec![
        0.0,
        -0.0,
        1.0,
        -1.0,
        2.0,
        -2.0,
        0.5,
        -0.5,
        3.0,
        -3.0,
        1.5,
        -1.5,
        0.75,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        -f64::NAN,
        f64::from_bits(0x7FF0_0000_0000_0001),
        1e300,
        -1e300,
        1e-300,
        f64::from_bits(1),
        -f64::from_bits(1),
        9007199254740992.0,
        -9007199254740991.0,
        2147483649.0,
        1e20,
        0.9999999999999999,
        1.0000000000000002,
        -1024.0,
        1024.0,
        -1075.0,
    ]
}

#[test]
fn special_values_binary() {
    // glibc treats a signalling NaN in pow(1, y) / pow(x, 0) as NaN; dmath follows C99 Annex F
    // ("pow(+1, y) returns 1 for any y, even a NaN"; "pow(x, +-0) returns 1 for any x, even a
    // NaN") for every NaN, signalling or not, because Rust does not preserve signalling-ness.
    let is_snan = |v: f64| v.is_nan() && v.to_bits() & (1 << 51) == 0;
    let v = binary_specials();
    for &a in &v {
        for &b in &v {
            let args = format!("{a:e}, {b:e}");
            if is_snan(a) || is_snan(b) {
                let want = if a == 1.0 || b == 0.0 { 1.0 } else { f64::NAN };
                assert_eq!(d::pow(a, b).to_bits(), want.to_bits(), "pow({args})");
                let (a32, b32) = (a as f32, b as f32);
                let want32 = if a32 == 1.0 || b32 == 0.0 { 1.0 } else { f32::NAN };
                assert_eq!(s::pow(a32, b32).to_bits(), want32.to_bits(), "powf({args})");
                assert_eq!(d::atan2(a, b).to_bits(), f64::NAN.to_bits(), "atan2({args})");
                assert_eq!(s::atan2(a as f32, b as f32).to_bits(), f32::NAN.to_bits(), "atan2f({args})");
                continue;
            }
            check_special64("pow", d::pow(a, b), a.powf(b), &args);
            check_special64("atan2", d::atan2(a, b), a.atan2(b), &args);
            let (a32, b32) = (a as f32, b as f32);
            check_special32("pow", s::pow(a32, b32), (a32 as f64).powf(b32 as f64), &args);
            check_special32("atan2", s::atan2(a32, b32), (a32 as f64).atan2(b32 as f64), &args);
        }
    }
}

#[test]
fn exact_results() {
    // Results that are exact by construction.
    // 2^k built from bits (std's powi underflows for k < -1022 because it computes 1/2^-k).
    let p2 = |k: i32| {
        if k >= -1022 { f64::from_bits(((k + 1023) as u64) << 52) } else { f64::from_bits(1 << (k + 1074)) }
    };
    let p2f = |k: i32| {
        if k >= -126 { f32::from_bits(((k + 127) as u32) << 23) } else { f32::from_bits(1 << (k + 149)) }
    };
    for k in -1074..=1023 {
        assert_eq!(d::exp2(k as f64), p2(k), "exp2({k})");
        assert_eq!(d::log2(p2(k)), k as f64, "log2(2^{k})");
    }
    for k in -149..=127 {
        assert_eq!(s::exp2(k as f32), p2f(k), "exp2f({k})");
        assert_eq!(s::log2(p2f(k)), k as f32, "log2f(2^{k})");
    }
    assert_eq!(d::exp(0.0), 1.0);
    assert_eq!(d::ln(1.0), 0.0);
    assert_eq!(d::cos(0.0), 1.0);
    assert_eq!(d::sin(-0.0).to_bits(), (-0.0f64).to_bits());
    assert_eq!(d::tan(-0.0).to_bits(), (-0.0f64).to_bits());
    assert_eq!(d::atan(-0.0).to_bits(), (-0.0f64).to_bits());
    assert_eq!(d::asin(-0.0).to_bits(), (-0.0f64).to_bits());
    // Integer powers that are exactly representable.
    for b in 2..=20i32 {
        for e in 0..=20i32 {
            let exact = (b as f64).powi(e);
            if exact < 9007199254740992.0 {
                assert_eq!(d::pow(b as f64, e as f64), exact, "pow({b},{e})");
                assert_eq!(d::pow(-(b as f64), e as f64), if e % 2 == 0 { exact } else { -exact });
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Structural properties
// ---------------------------------------------------------------------------------------------

#[test]
fn symmetry_and_sin_cos_consistency() {
    let mut r = Sm(42);
    for i in 0..count(200_000) {
        let x = match i % 3 {
            0 => r.uniform(-20.0, 20.0),
            1 => r.bits_in(0, 2046, false),
            _ => r.bits_in(1023 - 30, 1023 + 30, false),
        };
        assert_eq!(d::sin(-x).to_bits(), (-d::sin(x)).to_bits(), "sin odd at {x:e}");
        assert_eq!(d::cos(-x).to_bits(), d::cos(x).to_bits(), "cos even at {x:e}");
        assert_eq!(d::tan(-x).to_bits(), (-d::tan(x)).to_bits(), "tan odd at {x:e}");
        assert_eq!(d::atan(-x).to_bits(), (-d::atan(x)).to_bits(), "atan odd at {x:e}");
        let (sv, cv) = d::sin_cos(x);
        assert_eq!((sv.to_bits(), cv.to_bits()), (d::sin(x).to_bits(), d::cos(x).to_bits()), "sin_cos {x:e}");
        let xf = x as f32;
        let (sf, cf) = s::sin_cos(xf);
        assert_eq!((sf.to_bits(), cf.to_bits()), (s::sin(xf).to_bits(), s::cos(xf).to_bits()));
        let u = r.uniform(-1.0, 1.0);
        assert_eq!(d::asin(-u).to_bits(), (-d::asin(u)).to_bits(), "asin odd at {u:e}");
        let y = r.uniform(-5.0, 5.0);
        assert_eq!(d::atan2(-y, x).to_bits(), (-d::atan2(y, x)).to_bits(), "atan2 odd in y at {y:e},{x:e}");
    }
    // Small range checks on the edge of each special-case threshold.
    for &x in &[0x3e50_0000u32, 0x3e46_a09e, 0x3e40_0000, 0x3fe9_21fb] {
        let v = f64::from_bits((x as u64) << 32);
        for k in -3i64..=3 {
            let w = f64::from_bits((v.to_bits() as i64 + k) as u64);
            assert!(ulp64(d::sin(w), w.sin()) <= 1 && ulp64(d::cos(w), w.cos()) <= 1);
            assert!(ulp64(d::tan(w), w.tan()) <= 1);
        }
    }
}

/// The integer Payne-Hanek path must agree with the Cody-Waite path where both apply.
#[test]
fn large_reduction_matches_medium_reduction() {
    let mut r = Sm(7);
    for i in 0..count(400_000) {
        let x = match i % 3 {
            0 => r.uniform(0.79, 1.6e6),
            1 => r.bits_in(1023, 1023 + 20, true),
            _ => {
                // Near multiples of pi/2, where cancellation is worst.
                let k = (r.next() % 1_000_000 + 1) as f64;
                let x = k * core::f64::consts::FRAC_PI_2;
                f64::from_bits(x.to_bits().wrapping_add(r.next() % 5).wrapping_sub(2))
            }
        };
        if x.abs() >= 1.6e6 || x.abs() < 0.79 {
            continue;
        }
        let (n1, a0, a1) = d::rem_pio2(x);
        let (n2, b0, b1) = d::rem_pio2_large(x);
        assert_eq!(n1, n2, "quadrant mismatch at {x:e}");
        let diff = (a0 - b0) + (a1 - b1);
        assert!(
            diff.abs() <= a0.abs() * 2f64.powi(-62),
            "reduction mismatch at {x:e}: {a0:e}+{a1:e} vs {b0:e}+{b1:e}"
        );
    }
}

/// FDLIBM's `ipio2` table (24-bit chunks of 2/pi) as a hex string: an independent source for the
/// first 1584 bits of [`super::f64::TWO_OVER_PI`].
const FDLIBM_IPIO2_HEX: &str = concat!(
    "A2F9836E4E441529FC2757D1F534DDC0DB6295993C439041FE5163ABDEBBC561B7246E3A424DD2E006492EEA09D1921C",
    "FE1DEB1CB129A73EE88235F52EBB4484E99C7026B45F7E413991D639835339F49C845F8BBDF9283B1FF897FFDE05980F",
    "EF2F118B5A0A6D1F6D367ECF27CB09B74F463F669E5FEA2D7527BAC7EBE5F17B3D0739F78A5292EA6BFB5FB11F8D5D08",
    "56033046FC7B6BABF0CFBC209AF4361DA9E391615EE61B086599855F14A068408DFFD8804D73273106061556CA73A8C9",
    "60E27BC08C6B"
);

#[test]
fn two_over_pi_table_matches_fdlibm() {
    let table = &d::TWO_OVER_PI;
    assert_eq!(table[0], 0, "padding word");
    let hex: String = table[1..].iter().map(|w| format!("{w:016X}")).collect();
    assert_eq!(hex.len() * 4, 1536);
    assert!(FDLIBM_IPIO2_HEX.starts_with(&hex), "2/pi table disagrees with FDLIBM ipio2");
}

/// Optional independent cross-check: recompute 2/pi with Python's integer arithmetic (Machin's
/// formula) and compare all table bits. Skipped when python3 is unavailable.
#[test]
fn two_over_pi_table_matches_python_machin() {
    let script = r#"
def atan_inv(n, bits):
    one = 1 << bits; x = one // n; t = x; k = 1; s = -1; n2 = n*n
    while x:
        x //= n2; t += s * (x // (2*k+1)); s = -s; k += 1
    return t
B = 1700 + 64
pi = 4 * (4 * atan_inv(5, B) - atan_inv(239, B))
v = (2 << (B + 1600)) // pi
print('%0400X' % v)
"#;
    let out = match std::process::Command::new("python3").arg("-c").arg(script).output() {
        Ok(o) if o.status.success() => o,
        _ => {
            println!("python3 unavailable: skipping cross-check");
            return;
        }
    };
    let py = String::from_utf8(out.stdout).unwrap();
    let py = py.trim();
    let hex: String = d::TWO_OVER_PI[1..].iter().map(|w| format!("{w:016X}")).collect();
    // Compare all but the last few hex digits (Python's value is truncated, not rounded).
    assert_eq!(&hex[..380], &py[..380]);
}

// ---------------------------------------------------------------------------------------------
// Golden bit patterns: any change in results fails here.
// ---------------------------------------------------------------------------------------------

/// FNV-1a over output bit patterns of a deterministic input stream: a compact digest of many
/// results per function.
fn digest64(f: &dyn Fn(f64) -> f64, sample: &dyn Fn(&mut Sm) -> f64, seed: u64) -> u64 {
    let mut r = Sm(seed);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for _ in 0..20_000 {
        let v = f(sample(&mut r)).to_bits();
        for b in v.to_le_bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

fn golden_inputs() -> Vec<(&'static str, Vec<f64>)> {
    vec![
        (
            "trig",
            vec![
                0.0,
                -0.0,
                1e-300,
                1e-9,
                0.5,
                1.0,
                -2.5,
                core::f64::consts::PI,
                100.0,
                1e6,
                -1.7e9,
                1e22,
                1e300,
                f64::INFINITY,
                f64::NAN,
            ],
        ),
        (
            "inv",
            vec![0.0, -0.0, 1e-10, 0.3, 0.5, 0.7, 0.98, 1.0, -1.0, 1.5, 3.0, 1e10, f64::INFINITY, f64::NAN],
        ),
        (
            "exp",
            vec![
                0.0,
                -0.0,
                1e-20,
                0.5,
                1.0,
                -1.0,
                10.0,
                -10.0,
                100.0,
                709.7,
                -708.5,
                -745.0,
                710.0,
                -746.0,
                -1074.5,
                1023.5,
                f64::NEG_INFINITY,
                f64::NAN,
            ],
        ),
        (
            "log",
            vec![
                1.0,
                2.0,
                0.5,
                10.0,
                1e-310,
                5e-324,
                1e300,
                1.0000001,
                0.9999999,
                0.0,
                -1.0,
                f64::INFINITY,
                f64::NAN,
            ],
        ),
    ]
}

/// Prints the golden tables below (run with `--ignored --nocapture` after an intended change).
#[test]
#[ignore]
fn print_golden_vectors() {
    let funcs: Vec<(&str, &str, FnPair)> = vec![
        ("sin", "trig", (d::sin, s::sin)),
        ("cos", "trig", (d::cos, s::cos)),
        ("tan", "trig", (d::tan, s::tan)),
        ("atan", "inv", (d::atan, s::atan)),
        ("asin", "inv", (d::asin, s::asin)),
        ("acos", "inv", (d::acos, s::acos)),
        ("exp", "exp", (d::exp, s::exp)),
        ("exp2", "exp", (d::exp2, s::exp2)),
        ("ln", "log", (d::ln, s::ln)),
        ("log2", "log", (d::log2, s::log2)),
    ];
    let inputs = golden_inputs();
    for (name, set, (f, g)) in funcs {
        let xs = &inputs.iter().find(|(n, _)| *n == set).unwrap().1;
        let o64: Vec<String> = xs.iter().map(|&x| format!("0x{:016X}", f(x).to_bits())).collect();
        let o32: Vec<String> = xs.iter().map(|&x| format!("0x{:08X}", g(x as f32).to_bits())).collect();
        println!("(\"{name}\", \"{set}\", &[{}], &[{}]),", o64.join(", "), o32.join(", "));
    }
    for (name, f) in [("pow", d::pow as fn(f64, f64) -> f64), ("atan2", d::atan2)] {
        let v: Vec<String> =
            golden_pairs().iter().map(|&(a, b)| format!("0x{:016X}", f(a, b).to_bits())).collect();
        println!("{name}64: [{}]", v.join(", "));
    }
    for (name, f) in [("pow", s::pow as fn(f32, f32) -> f32), ("atan2", s::atan2)] {
        let v: Vec<String> = golden_pairs()
            .iter()
            .map(|&(a, b)| format!("0x{:08X}", f(a as f32, b as f32).to_bits()))
            .collect();
        println!("{name}32: [{}]", v.join(", "));
    }
    for (i, (name, f, _)) in unary64().iter().enumerate() {
        println!("digest64 {name}: 0x{:016X}", digest64(f, &|r| r.bits_in(0, 2046, true), i as u64));
    }
    for (i, (name, f, _)) in unary32().iter().enumerate() {
        let g = |x: f64| f(x as f32) as f64;
        println!(
            "digest32 {name}: 0x{:016X}",
            digest64(&g, &|r| f32::from_bits(r.next() as u32) as f64, i as u64)
        );
    }
    for (name, f, g) in binary_fns() {
        println!("digest2 {name}: (0x{:016X}, 0x{:016X})", digest2_64(f), digest2_32(g));
    }
}

/// Input pairs for the binary-function digests, built without any libm call (only dmath and
/// `+ - * /`) so the inputs are identical on every platform: random bit patterns (overflow,
/// underflow, NaN, infinities), in-range `pow` results for every exponent of `x` including
/// subnormals, the `|y| > 2^31`, `x ~ 1` path of `pow` (whose `log2` was rewritten for this
/// crate), negative `x` with integer `y`, `atan2` arguments of mixed and of close magnitude, and
/// every pair of the [`binary_specials`] grid (the special-case branches of both functions).
fn golden_pair(r: &mut Sm, i: u64) -> (f64, f64) {
    match i % 7 {
        0 => (r.bits_in(0, 2047, true), r.bits_in(0, 2047, true)),
        1 => {
            let x = r.bits_in(0, 2046, false);
            (x, r.uniform(-1074.0, 1023.9) / d::log2(x))
        }
        2 => {
            let dd = r.bits_in(1023 - 52, 1023 - 21, false);
            let x = if r.next() & 1 == 0 { 1.0 + dd } else { 1.0 - dd };
            let y = r.uniform(-1074.0, 1023.0) / d::log2(x);
            (x, if y.abs() > 2147483648.0 { y } else { 2147483649.0 })
        }
        3 => (-r.uniform(0.0, 50.0), (r.next() % 400) as f64 - 200.0),
        4 => (r.uniform(-10.0, 10.0), r.uniform(-10.0, 10.0)),
        5 => {
            let x = r.bits_in(1023 - 100, 1023 + 100, true);
            (x * r.uniform(-2.0, 2.0), x)
        }
        _ => {
            // 24 000 / 7 > 32 * 32: every grid pair occurs at least three times.
            let v = binary_specials();
            let k = (i / 7) as usize;
            (v[k % v.len()], v[(k / v.len()) % v.len()])
        }
    }
}

/// FNV-1a over 24 000 outputs of a binary f64 function on [`golden_pair`] inputs.
fn digest2_64(f: fn(f64, f64) -> f64) -> u64 {
    let mut r = Sm(0x0060_1DE2);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for i in 0..24_000 {
        let (a, b) = golden_pair(&mut r, i);
        for byte in f(a, b).to_bits().to_le_bytes() {
            h = (h ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// As [`digest2_64`] for the f32 function, on the inputs rounded to f32.
fn digest2_32(f: fn(f32, f32) -> f32) -> u64 {
    let mut r = Sm(0x0060_1DE2);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for i in 0..24_000 {
        let (a, b) = golden_pair(&mut r, i);
        for byte in f(a as f32, b as f32).to_bits().to_le_bytes() {
            h = (h ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

type Bin = (&'static str, fn(f64, f64) -> f64, fn(f32, f32) -> f32);

fn binary_fns() -> [Bin; 2] {
    [("pow", d::pow, s::pow), ("atan2", d::atan2, s::atan2)]
}

fn golden_pairs() -> Vec<(f64, f64)> {
    vec![
        (2.0, 0.5),
        (3.0, 1.5),
        (10.0, -2.5),
        (0.5, 100.0),
        (-2.0, 3.0),
        (-2.0, 0.5),
        (1.0000001, 1e9),
        (7.0, -0.25),
        (1e-300, 0.01),
        (0.0, -1.0),
        (-0.0, -3.0),
        (f64::INFINITY, -2.0),
        (1.5, 2000.0),
        (-1.0, 1.0),
        (1.0, -1.0),
        (-0.3, -0.7),
    ]
}

// ---------------------------------------------------------------------------------------------
// Ignored: exhaustive f32 runs and timing helpers
// ---------------------------------------------------------------------------------------------

/// Every f32 input (2^32 bit patterns) for each unary function, on all available threads.
/// `cargo test -p vx-core --release -- --ignored --nocapture exhaustive_f32_unary`
/// Optional filter: `VX_EXHAUSTIVE=sin,cos`.
#[test]
#[ignore]
fn exhaustive_f32_unary() {
    let filter = std::env::var("VX_EXHAUSTIVE").ok();
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4) as u64;
    for (name, ours, reference) in unary32() {
        if let Some(f) = &filter
            && !f.split(',').any(|n| n == name)
        {
            continue;
        }
        let start = std::time::Instant::now();
        let chunk = (1u64 << 32) / threads;
        let results: Vec<(f64, u32, u64, u64)> = std::thread::scope(|sc| {
            let hs: Vec<_> = (0..threads)
                .map(|t| {
                    sc.spawn(move || {
                        let (mut max, mut worst, mut not_cr, mut gt_half) = (0.0f64, 0u32, 0u64, 0u64);
                        let lo = t * chunk;
                        let hi = if t + 1 == threads { 1u64 << 32 } else { lo + chunk };
                        for b in lo..hi {
                            let x = f32::from_bits(b as u32);
                            let o = ours(x);
                            let rf = reference(x as f64);
                            let e = err32(o, rf);
                            if !(o.is_nan() && rf.is_nan()) && o.to_bits() != (rf as f32).to_bits() {
                                not_cr += 1;
                            }
                            if e > 0.5 {
                                gt_half += 1;
                            }
                            if e > max {
                                max = e;
                                worst = b as u32;
                            }
                        }
                        (max, worst, not_cr, gt_half)
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let (mut max, mut worst, mut not_cr, mut gt_half) = (0.0f64, 0u32, 0u64, 0u64);
        for (m, w, n, g) in results {
            not_cr += n;
            gt_half += g;
            if m > max {
                max = m;
                worst = w;
            }
        }
        println!(
            "exhaustive f32 {name:5}: max_err={max:.9} ulp at x={:e} (0x{worst:08X}); results != (f64 std as f32): {not_cr}; err > 0.5 ulp: {gt_half}; {:.1}s",
            f32::from_bits(worst),
            start.elapsed().as_secs_f64()
        );
        assert!(max <= MAX_ERR_F32, "{name}: exhaustive max error {max}");
        assert_eq!(not_cr, 0, "{name}: results differ from (std f64) as f32");
    }
}

fn time_it(label: &str, n: u64, f: &dyn Fn(u64) -> f64) {
    let t = std::time::Instant::now();
    let mut acc = 0.0;
    for i in 0..n {
        acc += f(std::hint::black_box(i));
    }
    std::hint::black_box(acc);
    println!("{label:28} {:7.2} ns/call", t.elapsed().as_nanos() as f64 / n as f64);
}

/// Rough single-thread timing vs std (informal; not a recorded benchmark).
/// `cargo test -p vx-core --release -- --ignored --nocapture timing_dmath`
#[test]
#[ignore]
fn timing_dmath() {
    const N: u64 = 20_000_000;
    let x64 = |i: u64| (i % 100_000) as f64 * 1e-4 * 6.0 - 3.0;
    let x32 = |i: u64| x64(i) as f32;
    time_it("dmath f64 sin", N, &|i| d::sin(x64(i)));
    time_it("std   f64 sin", N, &|i| x64(i).sin());
    time_it("dmath f64 exp", N, &|i| d::exp(x64(i)));
    time_it("std   f64 exp", N, &|i| x64(i).exp());
    time_it("dmath f64 ln", N, &|i| d::ln(x64(i) + 3.5));
    time_it("std   f64 ln", N, &|i| (x64(i) + 3.5).ln());
    time_it("dmath f64 atan2", N, &|i| d::atan2(x64(i), 0.7));
    time_it("std   f64 atan2", N, &|i| x64(i).atan2(0.7));
    time_it("dmath f64 pow", N, &|i| d::pow(x64(i) + 3.5, 1.37));
    time_it("std   f64 pow", N, &|i| (x64(i) + 3.5).powf(1.37));
    time_it("dmath f32 sin", N, &|i| s::sin(x32(i)) as f64);
    time_it("std   f32 sin", N, &|i| x32(i).sin() as f64);
    time_it("dmath f32 sin_cos", N, &|i| {
        let (a, b) = s::sin_cos(x32(i));
        (a + b) as f64
    });
    time_it("dmath f32 exp", N, &|i| s::exp(x32(i)) as f64);
    time_it("std   f32 exp", N, &|i| x32(i).exp() as f64);
    time_it("dmath f32 atan2", N, &|i| s::atan2(x32(i), 0.7) as f64);
    time_it("std   f32 atan2", N, &|i| x32(i).atan2(0.7) as f64);
    time_it("dmath f32 pow", N, &|i| s::pow(x32(i) + 3.5, 1.37) as f64);
    time_it("std   f32 pow", N, &|i| (x32(i) + 3.5).powf(1.37) as f64);
    time_it("dmath f64 sin (|x|~1e10)", N / 10, &|i| d::sin(1e10 + i as f64));
}

// ---------------------------------------------------------------------------------------------
// Exact-arithmetic references (independent of glibc)
// ---------------------------------------------------------------------------------------------

/// The Kahan/McDonald double closest to a multiple of pi/2: `x mod pi/2 ~ 4.687e-19`.
/// Correctly rounded results computed with exact rational arithmetic (3000-bit pi, Python
/// `fractions`); glibc 2.39 returns cos(x) = -4.68716592425462e-19 here (8 ulp off).
#[test]
fn known_glibc_inaccuracies() {
    let x = 6381956970095103.0 * 2f64.powi(797);
    assert_eq!(d::cos(x).to_bits(), 13556198710138610223, "cos(KM) = {:e}", d::cos(x));
    assert_eq!(d::sin(x), 1.0);
    // tan = -1/tan(r) with r = 4.687165924254627611e-19 (glibc: -2.1334853857537075e18).
    assert!(ulp64(d::tan(x), -1.0 / 4.687165924254628e-19) <= 1, "tan(KM) = {:e}", d::tan(x));
}

/// Optional: sin/cos/tan of hard and huge arguments against exact arithmetic in Python
/// (rational reduction with 3000-bit pi, 320-bit fixed-point Taylor series, correctly rounded
/// conversion). Skipped when python3 is unavailable.
#[test]
fn trig_exact_cross_check_python() {
    let mut xs: Vec<f64> = vec![6381956970095103.0 * 2f64.powi(797), 1e22, 1e300, f64::MAX, 1.0, 2.0, 1e6];
    let mut r = Sm(99);
    for i in 0..300 {
        xs.push(match i % 3 {
            0 => r.bits_in(1023 + 20, 2046, true),
            1 => r.bits_in(1023 - 2, 1023 + 30, true),
            _ => {
                let k = (r.next() % 1_000_000_000 + 1) as f64;
                f64::from_bits(
                    (k * core::f64::consts::FRAC_PI_2).to_bits().wrapping_add(r.next() % 5).wrapping_sub(2),
                )
            }
        });
    }
    let script = r#"
import sys
from fractions import Fraction
def atan_inv(n, bits):
    one = 1 << bits; x = one // n; t = x; k = 1; s = -1; n2 = n*n
    while x:
        x //= n2; t += s * (x // (2*k+1)); s = -s; k += 1
    return t
B = 3000
pi = Fraction(4 * (4 * atan_inv(5, B + 64) - atan_inv(239, B + 64)) >> 64, 1 << B)
F = 320
def sincos_fixed(R):
    # R = r * 2^F, |r| <= pi/4; returns (sin, cos) * 2^F
    one = 1 << F
    s = 0; c = 0; term = one; k = 0
    while term != 0:
        if k % 4 == 0: c += term
        elif k % 4 == 1: s += term
        elif k % 4 == 2: c -= term
        else: s -= term
        k += 1
        term = term * R // (one * k)
    return s, c
for line in sys.stdin:
    b = int(line, 16)
    sign = -1 if b >> 63 else 1
    e = (b >> 52) & 0x7ff
    m = b & ((1 << 52) - 1)
    x = Fraction(m + (1 << 52), 1) * Fraction(2) ** (e - 1075) if e else Fraction(m, 1) * Fraction(2) ** -1074
    q = x / (pi / 2)
    n = q.numerator // q.denominator
    f = q - n
    if f > Fraction(1, 2):
        n += 1; f -= 1
    rr = f * pi / 2
    R = (rr.numerator << F) // rr.denominator
    s, c = sincos_fixed(R)
    s, c = {0: (s, c), 1: (c, -s), 2: (-s, -c), 3: (-c, s)}[n % 4]
    s *= sign
    import struct
    def bits(v): return struct.unpack('<Q', struct.pack('<d', v))[0]
    print('%016x %016x %016x' % (bits(float(Fraction(s, 1 << F))), bits(float(Fraction(c, 1 << F))), bits(float(Fraction(s, c)))))
"#;
    use std::io::Write;
    let child = std::process::Command::new("python3")
        .arg("-c")
        .arg(script)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(_) => {
            println!("python3 unavailable: skipping cross-check");
            return;
        }
    };
    {
        let mut stdin = child.stdin.take().unwrap();
        for x in &xs {
            writeln!(stdin, "{:016x}", x.to_bits()).unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "python failed");
    let text = String::from_utf8(out.stdout).unwrap();
    let (mut exact, mut glibc_exact, mut total) = (0, 0, 0);
    for (x, line) in xs.iter().zip(text.lines()) {
        let v: Vec<f64> =
            line.split(' ').map(|h| f64::from_bits(u64::from_str_radix(h, 16).unwrap())).collect();
        let ours = [d::sin(*x), d::cos(*x), d::tan(*x)];
        let glibc = [x.sin(), x.cos(), x.tan()];
        for k in 0..3 {
            total += 1;
            assert!(
                ulp64(ours[k], v[k]) <= MAX_ULP_F64,
                "fn {k} at {x:e}: ours {:e} exact {:e}",
                ours[k],
                v[k]
            );
            exact += (ours[k].to_bits() == v[k].to_bits()) as u32;
            glibc_exact += (glibc[k].to_bits() == v[k].to_bits()) as u32;
        }
    }
    assert_eq!(text.lines().count(), xs.len());
    println!(
        "sin/cos/tan exact cross-check: {exact}/{total} correctly rounded (glibc: {glibc_exact}/{total})"
    );
}

/// Golden outputs (generated by `print_golden_vectors`, then checked against std within the
/// documented bounds by `golden_vectors_are_sane`). Inputs: `golden_inputs()`; f32 columns use
/// the inputs rounded to f32.
#[rustfmt::skip]
const GOLDEN_UNARY: &[(&str, &str, &[u64], &[u32])] = &[
    ("sin", "trig", &[0x0000000000000000, 0x8000000000000000, 0x01A56E1FC2F8F359, 0x3E112E0BE826D695, 0x3FDEAEE8744B05F0, 0x3FEAED548F090CEE, 0xBFE326AF0DCFCAB0, 0x3CA1A62633145C07, 0xBFE03425B78C4DB8, 0xBFD6664B2568D867, 0xBFEFF9BD967C41B1, 0xBFEB453AB76BF397, 0xBFEA2C16B010E385, 0x7FF8000000000000, 0x7FF8000000000000], &[0x00000000, 0x80000000, 0x00000000, 0x3089705F, 0x3EF57744, 0x3F576AA4, 0xBF193578, 0xB3BBBD2E, 0xBF01A12E, 0xBEB33259, 0xBF7FCDED, 0xBF3BECC4, 0x7FC00000, 0x7FC00000, 0x7FC00000]),
    ("cos", "trig", &[0x3FF0000000000000, 0x3FF0000000000000, 0x3FF0000000000000, 0x3FF0000000000000, 0x3FEC1528065B7D50, 0x3FE14A280FB5068C, 0xBFE9A2F7EF858B7D, 0xBFF0000000000000, 0x3FEB981DBF665FDF, 0x3FEDF9DF9906D32C, 0xBFA402E10FD1625B, 0x3FE0BE2CEF01C8F4, 0xBFE2699022ADC4C1, 0x7FF8000000000000, 0x7FF8000000000000], &[0x3F800000, 0x3F800000, 0x3F800000, 0x3F800000, 0x3F60A940, 0x3F0A5140, 0xBF4D17BF, 0xBF800000, 0x3F5CC0EE, 0x3F6FCEFD, 0xBD201708, 0x3F2DD6F7, 0x7FC00000, 0x7FC00000, 0x7FC00000]),
    ("tan", "trig", &[0x0000000000000000, 0x8000000000000000, 0x01A56E1FC2F8F359, 0x3E112E0BE826D695, 0x3FE17B4F5BF3474A, 0x3FF8EB245CBEE3A6, 0x3FE7E79B4E00BB15, 0xBCA1A62633145C07, 0xBFE2CA74D62B5D38, 0xBFD7E9768AB734C0, 0x403990E97B5C0EC8, 0xBFFA0F79C1B6B258, 0x3FF6BE411F37AC77, 0x7FF8000000000000, 0x7FF8000000000000], &[0x00000000, 0x80000000, 0x00000000, 0x3089705F, 0x3F0BDA7B, 0x3FC75923, 0x3F3F3CDA, 0x33BBBD2E, 0xBF1653A7, 0xBEBF4BB4, 0x41CC874C, 0xBF8A5EFE, 0x7FC00000, 0x7FC00000, 0x7FC00000]),
    ("atan", "inv", &[0x0000000000000000, 0x8000000000000000, 0x3DDB7CDFD9D7BDBB, 0x3FD2A73A661EAF06, 0x3FDDAC670561BB4F, 0x3FE38B112D7BD4AD, 0x3FE8CF3CB22F51E5, 0x3FE921FB54442D18, 0xBFE921FB54442D18, 0x3FEF730BD281F69B, 0x3FF3FC176B7A8560, 0x3FF921FB543D4DE0, 0x3FF921FB54442D18, 0x7FF8000000000000], &[0x00000000, 0x80000000, 0x2EDBE6FF, 0x3E9539D4, 0x3EED6338, 0x3F1C5889, 0x3F4679E6, 0x3F490FDB, 0xBF490FDB, 0x3F7B985F, 0x3F9FE0BB, 0x3FC90FDB, 0x3FC90FDB, 0x7FC00000]),
    ("asin", "inv", &[0x0000000000000000, 0x8000000000000000, 0x3DDB7CDFD9D7BDBB, 0x3FD380159E14F6FF, 0x3FE0C152382D7366, 0x3FE8D00E692AFD95, 0x3FF5ED690583BE07, 0x3FF921FB54442D18, 0xBFF921FB54442D18, 0x7FF8000000000000, 0x7FF8000000000000, 0x7FF8000000000000, 0x7FF8000000000000, 0x7FF8000000000000], &[0x00000000, 0x80000000, 0x2EDBE6FF, 0x3E9C00AD, 0x3F060A92, 0x3F468073, 0x3FAF6B49, 0x3FC90FDB, 0xBFC90FDB, 0x7FC00000, 0x7FC00000, 0x7FC00000, 0x7FC00000, 0x7FC00000]),
    ("acos", "inv", &[0x3FF921FB54442D18, 0x3FF921FB54442D18, 0x3FF921FB543D4DE0, 0x3FF441F5ECBEEF59, 0x3FF0C152382D7366, 0x3FE973E83F5D5C9B, 0x3FC9A49276037887, 0x0000000000000000, 0x400921FB54442D18, 0x7FF8000000000000, 0x7FF8000000000000, 0x7FF8000000000000, 0x7FF8000000000000, 0x7FF8000000000000], &[0x3FC90FDB, 0x3FC90FDB, 0x3FC90FDB, 0x3FA20FAF, 0x3F860A92, 0x3F4B9F42, 0x3E4D248D, 0x00000000, 0x40490FDB, 0x7FC00000, 0x7FC00000, 0x7FC00000, 0x7FC00000, 0x7FC00000]),
    ("exp", "exp", &[0x3FF0000000000000, 0x3FF0000000000000, 0x3FF0000000000000, 0x3FFA61298E1E069C, 0x4005BF0A8B14576A, 0x3FD78B56362CEF38, 0x40D5829DCF950560, 0x3F07CD79B5647C9A, 0x48F3494A9B171BF5, 0x7FED75AE7A50EE14, 0x000E6CF6D08897AC, 0x0000000000000001, 0x7FF0000000000000, 0x0000000000000000, 0x0000000000000000, 0x7FF0000000000000, 0x0000000000000000, 0x7FF8000000000000], &[0x3F800000, 0x3F800000, 0x3F800000, 0x3FD3094C, 0x402DF854, 0x3EBC5AB2, 0x46AC14EE, 0x383E6BCE, 0x7F800000, 0x7F800000, 0x00000000, 0x00000000, 0x7F800000, 0x00000000, 0x00000000, 0x7F800000, 0x00000000, 0x7FC00000]),
    ("exp2", "exp", &[0x3FF0000000000000, 0x3FF0000000000000, 0x3FF0000000000000, 0x3FF6A09E667F3BCC, 0x4000000000000000, 0x3FE0000000000000, 0x4090000000000000, 0x3F50000000000000, 0x4630000000000000, 0x6C49FDF8BCCE5424, 0x13A6A09E667F3BCC, 0x1160000000000000, 0x6C50000000000000, 0x1150000000000000, 0x0000000000000001, 0x7FE6A09E667F3BCC, 0x0000000000000000, 0x7FF8000000000000], &[0x3F800000, 0x3F800000, 0x3F800000, 0x3FB504F3, 0x40000000, 0x3F000000, 0x44800000, 0x3A800000, 0x71800000, 0x7F800000, 0x00000000, 0x00000000, 0x7F800000, 0x00000000, 0x00000000, 0x7F800000, 0x00000000, 0x7FC00000]),
    ("ln", "log", &[0x0000000000000000, 0x3FE62E42FEFA39EF, 0xBFE62E42FEFA39EF, 0x40026BB1BBB55516, 0xC0864E69394D9508, 0xC0874385446D71C3, 0x4085963447F87FB5, 0x3E7AD7F2847B6492, 0xBE7AD7F2B1049B9F, 0xFFF0000000000000, 0x7FF8000000000000, 0x7FF0000000000000, 0x7FF8000000000000], &[0x00000000, 0x3F317218, 0xBF317218, 0x40135D8E, 0xFF800000, 0xFF800000, 0x7F800000, 0x33FFFFFF, 0xB4000001, 0xFF800000, 0x7FC00000, 0x7F800000, 0x7FC00000]),
    ("log2", "log", &[0x0000000000000000, 0x3FF0000000000000, 0xBFF0000000000000, 0x400A934F0979A371, 0xC0901730DABCA5F6, 0xC090C80000000000, 0x408F24A09F1A8B89, 0x3E835D0FEA5FCCB7, 0xBE835D100A8009B2, 0xFFF0000000000000, 0x7FF8000000000000, 0x7FF0000000000000, 0x7FF8000000000000], &[0x00000000, 0x3F800000, 0xBF800000, 0x40549A78, 0xFF800000, 0xFF800000, 0x7F800000, 0x3438AA3A, 0xB438AA3C, 0xFF800000, 0x7FC00000, 0x7F800000, 0x7FC00000]),
];
#[rustfmt::skip]
const GOLDEN_POW64: &[u64] = &[0x3FF6A09E667F3BCD, 0x4014C8DC2E423980, 0x3F69E7C6E43390B7, 0x39B0000000000000, 0xC020000000000000, 0x7FF8000000000000, 0x48F349445C228792, 0x3FE3AC58345C9B0B, 0x3F50624DD2F1A9FB, 0x7FF0000000000000, 0xFFF0000000000000, 0x0000000000000000, 0x7FF0000000000000, 0xBFF0000000000000, 0x3FF0000000000000, 0x7FF8000000000000];
#[rustfmt::skip]
const GOLDEN_ATAN2_64: &[u64] = &[0x3FF5368C951E9CFD, 0x3FF1B6E192EBBE44, 0x3FFD0D6A1369BD34, 0x3F747AD6186952B5, 0xBFE2D0EAD6066395, 0xBFF5368C951E9CFD, 0x3E112E0C04F9892D, 0x3FF9B4348FDB7055, 0x0210BE08D0527E1D, 0x400921FB54442D18, 0xC00921FB54442D18, 0x3FF921FB54442D18, 0x3F4893746F1B4B1B, 0xBFE921FB54442D18, 0x4002D97C7F3321D2, 0xC005E4C36CA0118A];
#[rustfmt::skip]
const GOLDEN_POW32: &[u32] = &[0x3FB504F3, 0x40A646E1, 0x3B4F3E37, 0x0D800000, 0xC1000000, 0x7FC00000, 0x7F800000, 0x3F1D62C2, 0x00000000, 0x7F800000, 0xFF800000, 0x00000000, 0x7F800000, 0xBF800000, 0x3F800000, 0x7FC00000];
#[rustfmt::skip]
const GOLDEN_ATAN2_32: &[u32] = &[0x3FA9B465, 0x3F8DB70D, 0x3FE86B51, 0x3BA3D6B1, 0xBF168757, 0xBFA9B465, 0x30897060, 0x3FCDA1A4, 0x00000000, 0x40490FDB, 0xC0490FDB, 0x3FC90FDB, 0x3A449BA3, 0xBF490FDB, 0x4016CBE4, 0xC02F261B];
/// Digests (FNV-1a of 20 000 outputs per function, see `digest64`).
const GOLDEN_DIGEST64: &[(&str, u64)] = &[
    ("sin", 0x1CEC671B66992F65),
    ("cos", 0x1FF48E40323E0B9A),
    ("tan", 0x7ACFEFCC33DA4895),
    ("atan", 0x00B70296AC3CA4C3),
    ("asin", 0x2FBA5A682FD0BD9A),
    ("acos", 0xFB2D915B42D14177),
    ("exp", 0xE93E2705E1A981DE),
    ("exp2", 0x04F89DDA3C766099),
    ("ln", 0x89ADF3897B7E86C3),
    ("log2", 0x762159E22BC5B4DB),
    ("sqrt", 0x128C25F55D2BD4DF),
];
const GOLDEN_DIGEST32: &[(&str, u64)] = &[
    ("sin", 0x63B3A256A4040609),
    ("cos", 0xEF917FC5260264F3),
    ("tan", 0x1A467B68CF64CBC9),
    ("atan", 0xCE16E689BCA30F4D),
    ("asin", 0xDDFCD286E04B9EA8),
    ("acos", 0xFD44010DEE82ADD9),
    ("exp", 0x4EF94516DE2C6D44),
    ("exp2", 0x8EAED5F2D80E01EC),
    ("ln", 0x3222CB2E99FDC1CE),
    ("log2", 0xCAE6956F28335B99),
    ("sqrt", 0xBCA4278B0B708F1C),
];

/// An f64 function and its f32 counterpart.
type FnPair = (fn(f64) -> f64, fn(f32) -> f32);

fn golden_fn(name: &str) -> FnPair {
    match name {
        "sin" => (d::sin, s::sin),
        "cos" => (d::cos, s::cos),
        "tan" => (d::tan, s::tan),
        "atan" => (d::atan, s::atan),
        "asin" => (d::asin, s::asin),
        "acos" => (d::acos, s::acos),
        "exp" => (d::exp, s::exp),
        "exp2" => (d::exp2, s::exp2),
        "ln" => (d::ln, s::ln),
        "log2" => (d::log2, s::log2),
        _ => unreachable!(),
    }
}

#[test]
fn golden_vectors() {
    let inputs = golden_inputs();
    for &(name, set, o64, o32) in GOLDEN_UNARY {
        let (f, g) = golden_fn(name);
        let xs = &inputs.iter().find(|(n, _)| *n == set).unwrap().1;
        assert_eq!(xs.len(), o64.len());
        for (i, &x) in xs.iter().enumerate() {
            assert_eq!(f(x).to_bits(), o64[i], "{name}(f64 {x:e}) changed");
            assert_eq!(g(x as f32).to_bits(), o32[i], "{name}(f32 {x:e}) changed");
        }
    }
    for (i, &(a, b)) in golden_pairs().iter().enumerate() {
        assert_eq!(d::pow(a, b).to_bits(), GOLDEN_POW64[i], "pow({a:e},{b:e}) changed");
        assert_eq!(d::atan2(a, b).to_bits(), GOLDEN_ATAN2_64[i], "atan2({a:e},{b:e}) changed");
        assert_eq!(s::pow(a as f32, b as f32).to_bits(), GOLDEN_POW32[i], "powf({a:e},{b:e}) changed");
        assert_eq!(s::atan2(a as f32, b as f32).to_bits(), GOLDEN_ATAN2_32[i], "atan2f({a:e},{b:e}) changed");
    }
    for (i, (name, f, _)) in unary64().iter().enumerate() {
        let want = GOLDEN_DIGEST64.iter().find(|(n, _)| n == name).unwrap().1;
        assert_eq!(digest64(f, &|r| r.bits_in(0, 2046, true), i as u64), want, "f64 {name} digest changed");
    }
    for (i, (name, f, _)) in unary32().iter().enumerate() {
        let g = |x: f64| f(x as f32) as f64;
        let want = GOLDEN_DIGEST32.iter().find(|(n, _)| n == name).unwrap().1;
        assert_eq!(
            digest64(&g, &|r| f32::from_bits(r.next() as u32) as f64, i as u64),
            want,
            "f32 {name} digest changed"
        );
    }
}

/// Digests of 24 000 `pow` / `atan2` results each (f64, f32) on [`golden_pair`] inputs; generated
/// by `print_golden_vectors`. The 16 `golden_pairs` alone do not reach several `pow` paths.
const GOLDEN_DIGEST2: &[(&str, u64, u64)] =
    &[("pow", 0x75BDA74C65F35BD4, 0x7C31E5A674D37D0B), ("atan2", 0x35A114269EBC11D7, 0x72A61DD786CA3341)];

#[test]
fn golden_digests_binary() {
    for (name, f, g) in binary_fns() {
        let &(_, want64, want32) = GOLDEN_DIGEST2.iter().find(|(n, _, _)| *n == name).unwrap();
        assert_eq!(digest2_64(f), want64, "f64 {name} digest changed");
        assert_eq!(digest2_32(g), want32, "f32 {name} digest changed");
    }
}

/// Every result behind [`GOLDEN_DIGEST2`] is within the documented bounds of std.
#[test]
fn golden_digest_inputs_are_sane() {
    // Signalling NaNs are excluded: there dmath deliberately differs from glibc (see
    // `special_values_binary`, which checks those cases).
    let is_snan = |v: f64| v.is_nan() && v.to_bits() & (1 << 51) == 0;
    for (name, f, g) in binary_fns() {
        let reference: fn(f64, f64) -> f64 = if name == "pow" { f64::powf } else { f64::atan2 };
        let mut r = Sm(0x0060_1DE2);
        for i in 0..24_000 {
            let (a, b) = golden_pair(&mut r, i);
            if is_snan(a) || is_snan(b) {
                continue;
            }
            let args = format!("{a:e}, {b:e}");
            check_special64(name, f(a, b), reference(a, b), &args);
            let (a32, b32) = (a as f32, b as f32);
            check_special32(name, g(a32, b32), reference(a32 as f64, b32 as f64), &args);
        }
    }
}

/// The golden values themselves are within the documented bounds of std.
#[test]
fn golden_vectors_are_sane() {
    let inputs = golden_inputs();
    for &(name, set, o64, o32) in GOLDEN_UNARY {
        let reference = unary64().iter().find(|(n, _, _)| *n == name).unwrap().2;
        let xs = &inputs.iter().find(|(n, _)| *n == set).unwrap().1;
        for (i, &x) in xs.iter().enumerate() {
            check_special64(name, f64::from_bits(o64[i]), reference(x), &format!("{x:e}"));
            let xf = x as f32;
            check_special32(name, f32::from_bits(o32[i]), reference(xf as f64), &format!("{xf:e}"));
        }
    }
}
