//! Deterministic `f64` transcendental functions.
//!
//! The algorithms and polynomial coefficients are derived from FDLIBM 5.3 (via the musl libc
//! port). Every coefficient was checked for decimal/hex consistency, and every constant that can
//! be derived (π/2 splits, ln 2 splits, atan table, 2/(3 ln 2), log2(1.5)) was re-derived with
//! exact integer arithmetic; see `crates/vx-core/README.md`. Only `+ - * /`, `sqrt` and bit
//! manipulation are used, so results are bit-identical wherever `f64` arithmetic is IEEE-754
//! binary64 with round-to-nearest-even and no extended precision (every 64-bit Rust target).
//!
//! The huge-argument reduction for sin/cos/tan ([`rem_pio2_large`]) is not FDLIBM's: it is an
//! integer Payne–Hanek reduction written for this crate (see its documentation).
//!
//! FDLIBM notice (preserved as its licence requires):
//!
//! ```text
//! Copyright (C) 1993-2004 by Sun Microsystems, Inc. All rights reserved.
//!
//! Developed at SunSoft, a Sun Microsystems, Inc. business.
//! Permission to use, copy, modify, and distribute this
//! software is freely granted, provided that this notice
//! is preserved.
//! ```
//!
//! NaN results are always the canonical quiet NaN `f64::NAN` (bits `0x7FF8_0000_0000_0000`), so
//! the output bits never depend on the platform's NaN propagation rules.

// The constants below are written with the full digit strings of their FDLIBM sources so they
// can be compared with the reference; the extra digits are harmless.
#![allow(clippy::excessive_precision, clippy::unreadable_literal)]

const NAN: f64 = f64::NAN;
const INF: f64 = f64::INFINITY;

/// `1.5 * 2^52`: adding and subtracting it rounds a value with `|v| < 2^51` to the nearest
/// integer (ties to even).
const TOINT: f64 = 6755399441055744.0;

#[inline(always)]
fn hi_word(x: f64) -> u32 {
    (x.to_bits() >> 32) as u32
}

#[inline(always)]
fn lo_word(x: f64) -> u32 {
    x.to_bits() as u32
}

/// `x` with the low 32 bits of its representation cleared.
#[inline(always)]
fn zero_lo(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0xFFFF_FFFF_0000_0000)
}

#[inline(always)]
fn from_words(hi: u32, lo: u32) -> f64 {
    f64::from_bits(((hi as u64) << 32) | lo as u64)
}

#[inline(always)]
fn with_hi(x: f64, hi: u32) -> f64 {
    from_words(hi, lo_word(x))
}

/// Exact product `a * b = p + e` (Dekker/Veltkamp, no FMA). Exact unless the product or the
/// splitting overflows or underflows; callers only use it on moderate magnitudes.
#[inline(always)]
pub(crate) fn two_prod(a: f64, b: f64) -> (f64, f64) {
    const SPLIT: f64 = 134217729.0; // 2^27 + 1
    let p = a * b;
    let ca = SPLIT * a;
    let ah = ca - (ca - a);
    let al = a - ah;
    let cb = SPLIT * b;
    let bh = cb - (cb - b);
    let bl = b - bh;
    let e = ((ah * bh - p) + ah * bl + al * bh) + al * bl;
    (p, e)
}

/// `x * 2^n` with a single rounding (FDLIBM/musl `scalbn`).
pub(crate) fn scalbn(x: f64, mut n: i32) -> f64 {
    let mut y = x;
    if n > 1023 {
        y *= f64::from_bits(0x7FE0_0000_0000_0000); // 2^1023
        n -= 1023;
        if n > 1023 {
            y *= f64::from_bits(0x7FE0_0000_0000_0000);
            n -= 1023;
            if n > 1023 {
                n = 1023;
            }
        }
    } else if n < -1022 {
        // Scale by 2^-1022 * 2^53 so that the final multiplication is the only one that can
        // round into the subnormal range (avoids double rounding).
        const S: f64 = f64::from_bits(0x0360_0000_0000_0000); // 2^-969
        y *= S;
        n += 1022 - 53;
        if n < -1022 {
            y *= S;
            n += 1022 - 53;
            if n < -1022 {
                n = -1022;
            }
        }
    }
    y * f64::from_bits(((0x3ff + n) as u64) << 52)
}

// ---------------------------------------------------------------------------------------------
// Argument reduction modulo pi/2
// ---------------------------------------------------------------------------------------------

const INVPIO2: f64 = core::f64::consts::FRAC_2_PI; // 6.36619772367581382433e-01 0x3FE45F30_6DC9C883
const PIO2_1: f64 = 1.57079632673412561417e+00; // 0x3FF921FB_54400000, first 33 bits of pi/2
const PIO2_1T: f64 = 6.07710050650619224932e-11; // 0x3DD0B461_1A626331, pi/2 - PIO2_1
const PIO2_2: f64 = 6.07710050630396597660e-11; // 0x3DD0B461_1A600000, second 33 bits
const PIO2_2T: f64 = 2.02226624879595063154e-21; // 0x3BA3198A_2E037073
const PIO2_3: f64 = 2.02226624871116645580e-21; // 0x3BA3198A_2E000000, third 33 bits
const PIO2_3T: f64 = 8.47842766036889956997e-32; // 0x397B839A_252049C1
const PIO2_HI: f64 = core::f64::consts::FRAC_PI_2; // 1.57079632679489655800e+00 0x3FF921FB_54442D18
const PIO2_LO: f64 = 6.12323399573676603587e-17; // 0x3C91A626_33145C07

/// Bits of 2/π, most significant first, preceded by one word of zeros. Bit `q` of this string
/// (counting from the most significant bit of word 0) is the binary digit `b_{q-63}` of
/// `2/π = Σ b_i 2^-i`; `b_i = 0` for `i <= 0`. Generated with exact integer arithmetic (Machin's
/// formula) and checked against FDLIBM's 24-bit `ipio2` table (they agree on all 1536 bits
/// stored here; see the `two_over_pi_table_*` tests).
pub(crate) const TWO_OVER_PI: [u64; 25] = [
    0x0000000000000000,
    0xA2F9836E4E441529,
    0xFC2757D1F534DDC0,
    0xDB6295993C439041,
    0xFE5163ABDEBBC561,
    0xB7246E3A424DD2E0,
    0x06492EEA09D1921C,
    0xFE1DEB1CB129A73E,
    0xE88235F52EBB4484,
    0xE99C7026B45F7E41,
    0x3991D639835339F4,
    0x9C845F8BBDF9283B,
    0x1FF897FFDE05980F,
    0xEF2F118B5A0A6D1F,
    0x6D367ECF27CB09B7,
    0x4F463F669E5FEA2D,
    0x7527BAC7EBE5F17B,
    0x3D0739F78A5292EA,
    0x6BFB5FB11F8D5D08,
    0x56033046FC7B6BAB,
    0xF0CFBC209AF4361D,
    0xA9E391615EE61B08,
    0x6599855F14A06840,
    0x8DFFD8804D732731,
    0x06061556CA73A8C9,
];

/// Reduces finite `x` to `n * pi/2 + (y0 + y1)` with `|y0 + y1| <= ~pi/4`.
///
/// Returns `(n mod 4, y0, y1)` (`n` in `0..=3`). Medium arguments (`|x| < 2^20 * pi/2`) use
/// FDLIBM's three-stage Cody–Waite reduction with 33+33+33+53 bits of pi/2; larger ones use
/// [`rem_pio2_large`].
#[inline]
pub(crate) fn rem_pio2(x: f64) -> (i32, f64, f64) {
    let ix = hi_word(x) & 0x7fff_ffff;
    if ix < 0x4139_21fb {
        // |x| ~< 2^20 * (pi/2): medium size.
        let fnv = x * INVPIO2 + TOINT - TOINT; // round to nearest integer
        let n = fnv as i32;
        let mut r = x - fnv * PIO2_1; // exact: fnv has <= 21 bits, PIO2_1 has 33
        let mut w = fnv * PIO2_1T;
        let mut y0 = r - w;
        let ex = (ix >> 20) as i32;
        let ey = ((y0.to_bits() >> 52) & 0x7ff) as i32;
        if ex - ey > 16 {
            // Second iteration, good to 118 bits.
            let t = r;
            w = fnv * PIO2_2;
            r = t - w;
            w = fnv * PIO2_2T - ((t - r) - w);
            y0 = r - w;
            let ey = ((y0.to_bits() >> 52) & 0x7ff) as i32;
            if ex - ey > 49 {
                // Third iteration, good to 151 bits; covers all cases.
                let t = r;
                w = fnv * PIO2_3;
                r = t - w;
                w = fnv * PIO2_3T - ((t - r) - w);
                y0 = r - w;
            }
        }
        let y1 = (r - y0) - w;
        return (n & 3, y0, y1);
    }
    rem_pio2_large(x)
}

/// Integer Payne–Hanek reduction for any finite `x` with `|x| >= 2^-10`.
///
/// With `x = m * 2^k` (`m` the 53-bit integer significand), only the bits `b_i` of 2/π with
/// `i >= k - 1` matter modulo 4. A 192-bit window `W = b_{k-1} .. b_{k+190}` is multiplied by
/// `m` exactly (u128 arithmetic); bits 190 and 191 of the product are `n mod 4` and bits
/// 0..189 the fraction. The truncated tail of 2/π contributes less than `2^-137` (in units of
/// quadrants) and the fraction is kept to 128 bits (`2^-128` resolution). The smallest
/// `|x mod pi/2|` over all doubles is about `2^-61` (Kahan/McDonald worst case
/// `6381956970095103 * 2^797`), so the reduced argument has at least 66 correct bits, enough for
/// the double-double `y0 + y1` that the kernels consume.
pub(crate) fn rem_pio2_large(x: f64) -> (i32, f64, f64) {
    let bits = x.to_bits();
    let negative = (bits >> 63) != 0;
    let e = ((bits >> 52) & 0x7ff) as i32;
    debug_assert!((1013..2047).contains(&e), "rem_pio2_large: |x| out of range");
    let m = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
    let k = e - 1075; // x = m * 2^k
    let p = (k + 62) as usize; // bit position of b_{k-1} in TWO_OVER_PI
    let wi = p / 64;
    let sh = (p % 64) as u32;
    let get = |i: usize| -> u64 {
        if sh == 0 { TWO_OVER_PI[i] } else { (TWO_OVER_PI[i] << sh) | (TWO_OVER_PI[i + 1] >> (64 - sh)) }
    };
    let w2 = get(wi);
    let w1 = get(wi + 1);
    let w0 = get(wi + 2);
    let m = m as u128;
    let p0 = m * w0 as u128;
    let p1 = m * w1 as u128;
    let p2 = m * w2 as u128;
    let l0 = p0 as u64;
    let t1 = (p0 >> 64) + (p1 as u64 as u128);
    let l1 = t1 as u64;
    let t2 = (t1 >> 64) + (p1 >> 64) + (p2 as u64 as u128);
    let l2 = t2 as u64;
    // Bits >= 192 of the product are multiples of 4 quadrants: dropped.
    let q = (l2 >> 62) as i32;
    let f: u128 = (((l2 & ((1u64 << 62) - 1)) as u128) << 66) | ((l1 as u128) << 2) | ((l0 >> 62) as u128);
    // Fraction in [0, 1) as f * 2^-128. Round the quadrant to nearest: r in [-1/2, 1/2].
    let fi = f as i128; // two's complement reinterpretation: f >= 2^127 means r = frac - 1
    let n = (q + (f >> 127) as i32) & 3;
    let r_negative = fi < 0;
    let mag = fi.unsigned_abs();
    let hi = mag as f64; // round to nearest
    let rem = mag.wrapping_sub(hi as u128) as i128; // small, exact in two's complement
    let lo = rem as f64;
    const SCALE: f64 = f64::from_bits((1023 - 128) << 52); // 2^-128
    let r_hi = hi * SCALE;
    let r_lo = lo * SCALE;
    // (r_hi + r_lo) * pi/2 in double-double.
    let (ph, pe) = two_prod(r_hi, PIO2_HI);
    let tail = pe + (r_hi * PIO2_LO + r_lo * PIO2_HI);
    let y0 = ph + tail;
    let y1 = tail - (y0 - ph);
    let flip = negative != r_negative;
    let (y0, y1) = if flip { (-y0, -y1) } else { (y0, y1) };
    let n = if negative { (4 - n) & 3 } else { n };
    (n, y0, y1)
}

// ---------------------------------------------------------------------------------------------
// sin / cos / tan kernels on [-pi/4, pi/4]
// ---------------------------------------------------------------------------------------------

const S1: f64 = -1.66666666666666324348e-01; // 0xBFC55555_55555549
const S2: f64 = 8.33333333332248946124e-03; // 0x3F811111_1110F8A6
const S3: f64 = -1.98412698298579493134e-04; // 0xBF2A01A0_19C161D5
const S4: f64 = 2.75573137070700676789e-06; // 0x3EC71DE3_57B1FE7D
const S5: f64 = -2.50507602534068634195e-08; // 0xBE5AE5E6_8A2B9CEB
const S6: f64 = 1.58969099521155010221e-10; // 0x3DE5D93A_5ACFD57C

/// sin(x + y) for |x| <= ~pi/4; `y` is the tail of `x` (ignored when `has_tail` is false).
#[inline]
fn k_sin(x: f64, y: f64, has_tail: bool) -> f64 {
    let z = x * x;
    let w = z * z;
    let r = S2 + z * (S3 + z * S4) + z * w * (S5 + z * S6);
    let v = z * x;
    if !has_tail { x + v * (S1 + z * r) } else { x - ((z * (0.5 * y - v * r) - y) - v * S1) }
}

const C1: f64 = 4.16666666666666019037e-02; // 0x3FA55555_5555554C
const C2: f64 = -1.38888888888741095749e-03; // 0xBF56C16C_16C15177
const C3: f64 = 2.48015872894767294178e-05; // 0x3EFA01A0_19CB1590
const C4: f64 = -2.75573143513906633035e-07; // 0xBE927E4F_809C52AD
const C5: f64 = 2.08757232129817482790e-09; // 0x3E21EE9E_BDB4B1C4
const C6: f64 = -1.13596475577881948265e-11; // 0xBDA8FAE9_BE8838D4

/// cos(x + y) for |x| <= ~pi/4.
#[inline]
fn k_cos(x: f64, y: f64) -> f64 {
    let z = x * x;
    let w = z * z;
    let r = z * (C1 + z * (C2 + z * C3)) + w * w * (C4 + z * (C5 + z * C6));
    let hz = 0.5 * z;
    let w = 1.0 - hz;
    w + (((1.0 - w) - hz) + (z * r - x * y))
}

const T: [f64; 13] = [
    3.33333333333334091986e-01,  // 0x3FD55555_55555563
    1.33333333333201242699e-01,  // 0x3FC11111_1110FE7A
    5.39682539762260521377e-02,  // 0x3FABA1BA_1BB341FE
    2.18694882948595424599e-02,  // 0x3F9664F4_8406D637
    8.86323982359930005737e-03,  // 0x3F8226E3_E96E8493
    3.59207910759131235356e-03,  // 0x3F6D6D22_C9560328
    1.45620945432529025516e-03,  // 0x3F57DBC8_FEE08315
    5.88041240820264096874e-04,  // 0x3F4344D8_F2F26501
    2.46463134818469906812e-04,  // 0x3F3026F7_1A8D1068
    7.81794442939557092300e-05,  // 0x3F147E88_A03792A6
    7.14072491382608190305e-05,  // 0x3F12B80F_32F0A7E9
    -1.85586374855275456654e-05, // 0xBEF375CB_DB605373
    2.59073051863633712884e-05,  // 0x3EFB2A70_74BF7AD4
];
const PIO4: f64 = core::f64::consts::FRAC_PI_4; // 7.85398163397448278999e-01 0x3FE921FB_54442D18
const PIO4_LO: f64 = 3.06161699786838301793e-17; // 0x3C81A626_33145C07

/// tan(x + y) (`odd == false`) or -1/tan(x + y) (`odd == true`) for |x| <= ~pi/4.
#[inline]
fn k_tan(mut x: f64, mut y: f64, odd: bool) -> f64 {
    let hx = hi_word(x);
    let big = (hx & 0x7fff_ffff) >= 0x3FE5_9428; // |x| >= 0.6744
    let mut sign = false;
    if big {
        sign = (hx >> 31) != 0;
        if sign {
            x = -x;
            y = -y;
        }
        x = (PIO4 - x) + (PIO4_LO - y);
        y = 0.0;
    }
    let z = x * x;
    let w = z * z;
    let r = T[1] + w * (T[3] + w * (T[5] + w * (T[7] + w * (T[9] + w * T[11]))));
    let v = z * (T[2] + w * (T[4] + w * (T[6] + w * (T[8] + w * (T[10] + w * T[12])))));
    let s = z * x;
    let r = y + z * (s * (r + v) + y) + s * T[0];
    let w = x + r;
    if big {
        let s = if odd { -1.0 } else { 1.0 };
        let v = s - 2.0 * (x + (r - w * w / (w + s)));
        return if sign { -v } else { v };
    }
    if !odd {
        return w;
    }
    // -1/(x + r) has up to 2 ulp error when computed directly, so compute it accurately.
    let w0 = zero_lo(w);
    let v = r - (w0 - x); // w0 + v = r + x
    let a = -1.0 / w;
    let a0 = zero_lo(a);
    a0 + a * (1.0 + a0 * w0 + a0 * v)
}

/// Deterministic sine.
pub fn sin(x: f64) -> f64 {
    let ix = hi_word(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        if ix < 0x3e50_0000 {
            return x; // |x| < 2^-26
        }
        return k_sin(x, 0.0, false);
    }
    if ix >= 0x7ff0_0000 {
        return NAN;
    }
    let (n, y0, y1) = rem_pio2(x);
    match n {
        0 => k_sin(y0, y1, true),
        1 => k_cos(y0, y1),
        2 => -k_sin(y0, y1, true),
        _ => -k_cos(y0, y1),
    }
}

/// Deterministic cosine.
pub fn cos(x: f64) -> f64 {
    let ix = hi_word(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        if ix < 0x3e46_a09e {
            return 1.0; // |x| < 2^-27 * sqrt(2)
        }
        return k_cos(x, 0.0);
    }
    if ix >= 0x7ff0_0000 {
        return NAN;
    }
    let (n, y0, y1) = rem_pio2(x);
    match n {
        0 => k_cos(y0, y1),
        1 => -k_sin(y0, y1, true),
        2 => -k_cos(y0, y1),
        _ => k_sin(y0, y1, true),
    }
}

/// Deterministic `(sin(x), cos(x))`, bit-identical to calling [`sin`] and [`cos`] separately
/// but sharing the argument reduction.
pub fn sin_cos(x: f64) -> (f64, f64) {
    let ix = hi_word(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        let s = if ix < 0x3e50_0000 { x } else { k_sin(x, 0.0, false) };
        let c = if ix < 0x3e46_a09e { 1.0 } else { k_cos(x, 0.0) };
        return (s, c);
    }
    if ix >= 0x7ff0_0000 {
        return (NAN, NAN);
    }
    let (n, y0, y1) = rem_pio2(x);
    let s = k_sin(y0, y1, true);
    let c = k_cos(y0, y1);
    match n {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// Deterministic tangent.
pub fn tan(x: f64) -> f64 {
    let ix = hi_word(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        if ix < 0x3e40_0000 {
            return x; // |x| < 2^-27
        }
        return k_tan(x, 0.0, false);
    }
    if ix >= 0x7ff0_0000 {
        return NAN;
    }
    let (n, y0, y1) = rem_pio2(x);
    k_tan(y0, y1, (n & 1) != 0)
}

// ---------------------------------------------------------------------------------------------
// atan / atan2 / asin / acos
// ---------------------------------------------------------------------------------------------

const ATAN_HI: [f64; 4] = [
    4.63647609000806093515e-01,   // atan(0.5)hi 0x3FDDAC67_0561BB4F
    core::f64::consts::FRAC_PI_4, // atan(1.0)hi 7.85398163397448278999e-01 0x3FE921FB_54442D18
    9.82793723247329054082e-01,   // atan(1.5)hi 0x3FEF730B_D281F69B
    core::f64::consts::FRAC_PI_2, // atan(inf)hi 1.57079632679489655800e+00 0x3FF921FB_54442D18
];
const ATAN_LO: [f64; 4] = [
    2.26987774529616870924e-17, // atan(0.5)lo 0x3C7A2B7F_222F65E2
    3.06161699786838301793e-17, // atan(1.0)lo 0x3C81A626_33145C07
    1.39033110312309984516e-17, // atan(1.5)lo 0x3C700788_7AF0CBBD
    6.12323399573676603587e-17, // atan(inf)lo 0x3C91A626_33145C07
];
const AT: [f64; 11] = [
    3.33333333333329318027e-01,  // 0x3FD55555_5555550D
    -1.99999999998764832476e-01, // 0xBFC99999_9998EBC4
    1.42857142725034663711e-01,  // 0x3FC24924_920083FF
    -1.11111104054623557880e-01, // 0xBFBC71C6_FE231671
    9.09088713343650656196e-02,  // 0x3FB745CD_C54C206E
    -7.69187620504482999495e-02, // 0xBFB3B0F2_AF749A6D
    6.66107313738753120669e-02,  // 0x3FB10D66_A0D03D51
    -5.83357013379057348645e-02, // 0xBFADDE2D_52DEFD9A
    4.97687799461593236017e-02,  // 0x3FA97B4B_24760DEB
    -3.65315727442169155270e-02, // 0xBFA2B444_2C6A6C2F
    1.62858201153657823623e-02,  // 0x3F90AD3A_E322DA11
];

/// Deterministic arctangent, result in `[-pi/2, pi/2]`.
pub fn atan(x: f64) -> f64 {
    let hx = hi_word(x);
    let sign = (hx >> 31) != 0;
    let ix = hx & 0x7fff_ffff;
    if ix >= 0x4410_0000 {
        // |x| >= 2^66
        if x.is_nan() {
            return NAN;
        }
        let z = ATAN_HI[3];
        return if sign { -z } else { z };
    }
    let id: i32;
    let mut x = x;
    if ix < 0x3fdc_0000 {
        // |x| < 0.4375
        if ix < 0x3e40_0000 {
            return x; // |x| < 2^-27
        }
        id = -1;
    } else {
        x = x.abs();
        if ix < 0x3ff3_0000 {
            // |x| < 1.1875
            if ix < 0x3fe6_0000 {
                // 7/16 <= |x| < 11/16
                id = 0;
                x = (2.0 * x - 1.0) / (2.0 + x);
            } else {
                // 11/16 <= |x| < 19/16
                id = 1;
                x = (x - 1.0) / (x + 1.0);
            }
        } else if ix < 0x4003_8000 {
            // |x| < 2.4375
            id = 2;
            x = (x - 1.5) / (1.0 + 1.5 * x);
        } else {
            // 2.4375 <= |x| < 2^66
            id = 3;
            x = -1.0 / x;
        }
    }
    let z = x * x;
    let w = z * z;
    let s1 = z * (AT[0] + w * (AT[2] + w * (AT[4] + w * (AT[6] + w * (AT[8] + w * AT[10])))));
    let s2 = w * (AT[1] + w * (AT[3] + w * (AT[5] + w * (AT[7] + w * AT[9]))));
    if id < 0 {
        return x - x * (s1 + s2);
    }
    let id = id as usize;
    let z = ATAN_HI[id] - (x * (s1 + s2) - ATAN_LO[id] - x);
    if sign { -z } else { z }
}

const PI: f64 = core::f64::consts::PI; // 3.1415926535897931160E+00 0x400921FB_54442D18
const PI_LO: f64 = 1.2246467991473531772E-16; // 0x3CA1A626_33145C07

/// Deterministic four-quadrant arctangent of `y / x`, result in `[-pi, pi]`.
pub fn atan2(y: f64, x: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return NAN;
    }
    let (hx, lx) = (hi_word(x), lo_word(x));
    let (hy, ly) = (hi_word(y), lo_word(y));
    if hx == 0x3ff0_0000 && lx == 0 {
        return atan(y); // x == 1.0
    }
    let m = ((hy >> 31) & 1) | ((hx >> 30) & 2); // 2*sign(x) + sign(y)
    let ix = hx & 0x7fff_ffff;
    let iy = hy & 0x7fff_ffff;

    if (iy | ly) == 0 {
        // y = +-0
        return match m {
            0 | 1 => y, // atan(+-0, +anything) = +-0
            2 => PI,    // atan(+0, -anything) = pi
            _ => -PI,   // atan(-0, -anything) = -pi
        };
    }
    if (ix | lx) == 0 {
        // x = +-0
        return if m & 1 != 0 { -PI / 2.0 } else { PI / 2.0 };
    }
    if ix == 0x7ff0_0000 {
        // x = +-inf
        if iy == 0x7ff0_0000 {
            return match m {
                0 => PI / 4.0,
                1 => -PI / 4.0,
                2 => 3.0 * PI / 4.0,
                _ => -3.0 * PI / 4.0,
            };
        }
        return match m {
            0 => 0.0,
            1 => -0.0,
            2 => PI,
            _ => -PI,
        };
    }
    // |y/x| > 2^64 (or y infinite)
    if ix + (64 << 20) < iy || iy == 0x7ff0_0000 {
        return if m & 1 != 0 { -PI / 2.0 } else { PI / 2.0 };
    }
    // z = atan(|y/x|) without spurious underflow
    let z = if (m & 2) != 0 && iy + (64 << 20) < ix { 0.0 } else { atan((y / x).abs()) };
    match m {
        0 => z,
        1 => -z,
        2 => PI - (z - PI_LO),
        _ => (z - PI_LO) - PI,
    }
}

const PS0: f64 = 1.66666666666666657415e-01; // 0x3FC55555_55555555
const PS1: f64 = -3.25565818622400915405e-01; // 0xBFD4D612_03EB6F7D
const PS2: f64 = 2.01212532134862925881e-01; // 0x3FC9C155_0E884455
const PS3: f64 = -4.00555345006794114027e-02; // 0xBFA48228_B5688F3B
const PS4: f64 = 7.91534994289814532176e-04; // 0x3F49EFE0_7501B288
const PS5: f64 = 3.47933107596021167570e-05; // 0x3F023DE1_0DFDF709
const QS1: f64 = -2.40339491173441421878e+00; // 0xC0033A27_1C8A2D4B
const QS2: f64 = 2.02094576023350569471e+00; // 0x40002AE5_9C598AC8
const QS3: f64 = -6.88283971605453293030e-01; // 0xBFE6066C_1B8D0159
const QS4: f64 = 7.70381505559019352791e-02; // 0x3FB3B8C5_B12E9282

#[inline]
fn asin_r(z: f64) -> f64 {
    let p = z * (PS0 + z * (PS1 + z * (PS2 + z * (PS3 + z * (PS4 + z * PS5)))));
    let q = 1.0 + z * (QS1 + z * (QS2 + z * (QS3 + z * QS4)));
    p / q
}

/// Deterministic arcsine, result in `[-pi/2, pi/2]`; NaN outside `[-1, 1]`.
pub fn asin(x: f64) -> f64 {
    let hx = hi_word(x);
    let ix = hx & 0x7fff_ffff;
    if ix >= 0x3ff0_0000 {
        // |x| >= 1 or NaN
        let lx = lo_word(x);
        if (ix - 0x3ff0_0000) | lx == 0 {
            return x * PIO2_HI; // asin(+-1) = +-pi/2
        }
        return NAN;
    }
    if ix < 0x3fe0_0000 {
        // |x| < 0.5
        if ix < 0x3e50_0000 {
            return x; // |x| < 2^-26
        }
        return x + x * asin_r(x * x);
    }
    // 0.5 <= |x| < 1
    let z = (1.0 - x.abs()) * 0.5;
    let s = z.sqrt();
    let r = asin_r(z);
    let res = if ix >= 0x3fef_3333 {
        // |x| > 0.975
        PIO2_HI - (2.0 * (s + s * r) - PIO2_LO)
    } else {
        let f = zero_lo(s);
        let c = (z - f * f) / (s + f);
        0.5 * PIO2_HI - (2.0 * s * r - (PIO2_LO - 2.0 * c) - (0.5 * PIO2_HI - 2.0 * f))
    };
    if (hx >> 31) != 0 { -res } else { res }
}

/// Deterministic arccosine, result in `[0, pi]`; NaN outside `[-1, 1]`.
pub fn acos(x: f64) -> f64 {
    let hx = hi_word(x);
    let ix = hx & 0x7fff_ffff;
    if ix >= 0x3ff0_0000 {
        let lx = lo_word(x);
        if (ix - 0x3ff0_0000) | lx == 0 {
            return if (hx >> 31) != 0 { 2.0 * PIO2_HI } else { 0.0 };
        }
        return NAN;
    }
    if ix < 0x3fe0_0000 {
        // |x| < 0.5
        if ix <= 0x3c60_0000 {
            return PIO2_HI; // |x| < 2^-57
        }
        return PIO2_HI - (x - (PIO2_LO - x * asin_r(x * x)));
    }
    if (hx >> 31) != 0 {
        // x < -0.5
        let z = (1.0 + x) * 0.5;
        let s = z.sqrt();
        let w = asin_r(z) * s - PIO2_LO;
        return 2.0 * (PIO2_HI - (s + w));
    }
    // x > 0.5
    let z = (1.0 - x) * 0.5;
    let s = z.sqrt();
    let df = zero_lo(s);
    let c = (z - df * df) / (s + df);
    let w = asin_r(z) * s + c;
    2.0 * (df + w)
}

// ---------------------------------------------------------------------------------------------
// exp / exp2
// ---------------------------------------------------------------------------------------------

const LN2_HI: f64 = 6.93147180369123816490e-01; // 0x3FE62E42_FEE00000
const LN2_LO: f64 = 1.90821492927058770002e-10; // 0x3DEA39EF_35793C76
const INVLN2: f64 = core::f64::consts::LOG2_E; // 1.44269504088896338700e+00 0x3FF71547_652B82FE
const P1: f64 = 1.66666666666666019037e-01; // 0x3FC55555_5555553E
const P2: f64 = -2.77777777770155933842e-03; // 0xBF66C16C_16BEBD93
const P3: f64 = 6.61375632143793436117e-05; // 0x3F11566A_AF25DE2C
const P4: f64 = -1.65339022054652515390e-06; // 0xBEBBBD41_C5D26BF1
const P5: f64 = 4.13813679705723846039e-08; // 0x3E663769_72BEA4D0
/// ln 2 rounded to double, and the tail `ln 2 - LN2` (for exp2's double-double reduction).
const LN2: f64 = core::f64::consts::LN_2; // 6.93147180559945286227e-01 0x3FE62E42_FEFA39EF
const LN2_TAIL: f64 = 2.319046813846299558e-17; // 0x3C7ABC9E_3B39803F

/// `e^(hi - lo) * 2^k` for `|hi - lo| <= 0.5 ln 2` (FDLIBM exp core).
#[inline]
fn exp_core(hi: f64, lo: f64, k: i32) -> f64 {
    let x = hi - lo;
    let xx = x * x;
    let c = x - xx * (P1 + xx * (P2 + xx * (P3 + xx * (P4 + xx * P5))));
    let y = 1.0 + (x * c / (2.0 - c) - lo + hi);
    if k == 0 { y } else { scalbn(y, k) }
}

/// Deterministic `e^x`.
pub fn exp(x: f64) -> f64 {
    let hxs = hi_word(x);
    let sign = (hxs >> 31) as usize;
    let hx = hxs & 0x7fff_ffff;
    if hx >= 0x4086_232b {
        // |x| >= 708.39 or NaN
        if x.is_nan() {
            return NAN;
        }
        if x > 709.782712893383973096 {
            return INF;
        }
        if x < -745.13321910194110842 {
            return 0.0;
        }
    }
    let (hi, lo, k);
    if hx > 0x3fd6_2e42 {
        // |x| > 0.5 ln2
        k = if hx >= 0x3ff0_a2b2 {
            // |x| >= 1.5 ln2
            const HALF: [f64; 2] = [0.5, -0.5];
            (INVLN2 * x + HALF[sign]) as i32
        } else {
            1 - 2 * sign as i32
        };
        hi = x - k as f64 * LN2_HI; // exact: k has <= 11 bits, LN2_HI has 32
        lo = k as f64 * LN2_LO;
    } else if hx > 0x3e30_0000 {
        // |x| > 2^-28
        k = 0;
        hi = x;
        lo = 0.0;
    } else {
        return 1.0 + x;
    }
    exp_core(hi, lo, k)
}

/// Deterministic `2^x`. Exact for integer `x` in the representable range.
pub fn exp2(x: f64) -> f64 {
    if x.is_nan() {
        return NAN;
    }
    if x >= 1024.0 {
        return INF;
    }
    if x <= -1075.0 {
        return 0.0;
    }
    let kf = x + TOINT - TOINT; // nearest integer
    let t = x - kf; // exact, |t| <= 0.5
    let (p, e) = two_prod(t, LN2);
    // t * ln2 = p + e + t * LN2_TAIL (to ~2^-106 relative)
    exp_core(p, -(e + t * LN2_TAIL), kf as i32)
}

// ---------------------------------------------------------------------------------------------
// ln / log2
// ---------------------------------------------------------------------------------------------

const LG1: f64 = 6.666666666666735130e-01; // 0x3FE55555_55555593
const LG2: f64 = 3.999999999940941908e-01; // 0x3FD99999_9997FA04
const LG3: f64 = 2.857142874366239149e-01; // 0x3FD24924_94229359
const LG4: f64 = 2.222219843214978396e-01; // 0x3FCC71C5_1D8E78AF
const LG5: f64 = 1.818357216161805012e-01; // 0x3FC74664_96CB03DE
const LG6: f64 = 1.531383769920937332e-01; // 0x3FC39A09_D078C69F
const LG7: f64 = 1.479819860511658591e-01; // 0x3FC2F112_DF3E5244

/// Shared reduction for ln/log2: returns `Ok((k, f, hfsq, s, r))` with `x = 2^k * (1 + f)`,
/// `1 + f` in `[sqrt(2)/2, sqrt(2))`, or `Err(result)` for special inputs.
#[inline]
fn log_reduce(x: f64) -> Result<(i32, f64, f64, f64, f64), f64> {
    let mut bits = x.to_bits();
    let mut hx = (bits >> 32) as u32;
    let mut k: i32 = 0;
    if hx < 0x0010_0000 || (hx >> 31) != 0 {
        if bits << 1 == 0 {
            return Err(-INF); // log(+-0) = -inf
        }
        if (hx >> 31) != 0 {
            return Err(NAN); // log(negative or -NaN) = NaN
        }
        // Subnormal: scale up.
        k -= 54;
        bits = (x * f64::from_bits(0x4350_0000_0000_0000)).to_bits(); // * 2^54
        hx = (bits >> 32) as u32;
    } else if hx >= 0x7ff0_0000 {
        return Err(if x.is_nan() { NAN } else { x });
    } else if hx == 0x3ff0_0000 && (bits << 32) == 0 {
        return Err(0.0);
    }
    // Reduce x into [sqrt(2)/2, sqrt(2)].
    hx += 0x3ff0_0000 - 0x3fe6_a09e;
    k += (hx >> 20) as i32 - 0x3ff;
    hx = (hx & 0x000f_ffff) + 0x3fe6_a09e;
    bits = ((hx as u64) << 32) | (bits & 0xffff_ffff);
    let xr = f64::from_bits(bits);
    let f = xr - 1.0;
    let hfsq = 0.5 * f * f;
    let s = f / (2.0 + f);
    let z = s * s;
    let w = z * z;
    let t1 = w * (LG2 + w * (LG4 + w * LG6));
    let t2 = z * (LG1 + w * (LG3 + w * (LG5 + w * LG7)));
    Ok((k, f, hfsq, s, t2 + t1))
}

/// Deterministic natural logarithm.
pub fn ln(x: f64) -> f64 {
    match log_reduce(x) {
        Err(v) => v,
        Ok((k, f, hfsq, s, r)) => {
            let dk = k as f64;
            s * (hfsq + r) + dk * LN2_LO - hfsq + f + dk * LN2_HI
        }
    }
}

const IVLN2HI: f64 = 1.44269504072144627571e+00; // 0x3FF71547_65200000
const IVLN2LO: f64 = 1.67517131648865118353e-10; // 0x3DE705FC_2EEFA200

/// Deterministic base-2 logarithm. Exact for exact powers of two.
pub fn log2(x: f64) -> f64 {
    match log_reduce(x) {
        Err(v) => v,
        Ok((k, f, hfsq, s, r)) => {
            // hi + lo = f - hfsq + s*(hfsq + r) ~ log(1 + f)
            let hi = zero_lo(f - hfsq);
            let lo = f - hi - hfsq + s * (hfsq + r);
            let mut val_hi = hi * IVLN2HI;
            let mut val_lo = (lo + hi) * IVLN2LO + lo * IVLN2HI;
            let y = k as f64;
            let w = y + val_hi;
            val_lo += (y - w) + val_hi;
            val_hi = w;
            val_lo + val_hi
        }
    }
}

// ---------------------------------------------------------------------------------------------
// pow
// ---------------------------------------------------------------------------------------------

const BP: [f64; 2] = [1.0, 1.5];
const DP_H: [f64; 2] = [0.0, 5.84962487220764160156e-01]; // 0x3FE2B803_40000000
const DP_L: [f64; 2] = [0.0, 1.35003920212974897128e-08]; // 0x3E4CFDEB_43CFD006
const TWO53: f64 = 9007199254740992.0;
const L1: f64 = 5.99999999999994648725e-01; // 0x3FE33333_33333303
const L2: f64 = 4.28571428578550184252e-01; // 0x3FDB6DB6_DB6FABFF
const L3: f64 = 3.33333329818377432918e-01; // 0x3FD55555_518F264D
const L4: f64 = 2.72728123808534006489e-01; // 0x3FD17460_A91D4101
const L5: f64 = 2.30660745775561754067e-01; // 0x3FCD864A_93C9DB65
const L6: f64 = 2.06975017800338417784e-01; // 0x3FCA7E28_4A454EEF
const LG2_H: f64 = 6.93147182464599609375e-01; // 0x3FE62E43_00000000
const LG2_L: f64 = -1.90465429995776804525e-09; // 0xBE205C61_0CA86C39
const OVT: f64 = 8.0085662595372944372e-17; // -(1024 - log2(ovfl + 0.5 ulp))
const CP: f64 = 9.61796693925975554329e-01; // 0x3FEEC709_DC3A03FD = 2/(3 ln2)
const CP_H: f64 = 9.61796700954437255859e-01; // 0x3FEEC709_E0000000
const CP_L: f64 = -7.02846165095275826516e-09; // 0xBE3E2FE0_145B01F5
const IVLN2: f64 = core::f64::consts::LOG2_E; // 1.44269504088896338700e+00 0x3FF71547_652B82FE
/// `1/ln2 - IVLN2` (derived with exact arithmetic; replaces FDLIBM's ivln2_h/ivln2_l split).
const IVLN2_TAIL: f64 = 2.0355273740931033e-17; // 0x3C7777D0_FFDA0D24

/// Deterministic `x^y` with C99 Annex F special cases. In particular `pow(1, y) == 1` and
/// `pow(x, ±0) == 1` for every `x`/`y` including every NaN (signalling NaNs are not
/// distinguished; glibc returns NaN for those two cases when the NaN is signalling).
pub fn pow(x: f64, y: f64) -> f64 {
    let hx = hi_word(x) as i32;
    let lx = lo_word(x);
    let hy = hi_word(y) as i32;
    let ly = lo_word(y);
    let mut ix = hx & 0x7fff_ffff;
    let iy = hy & 0x7fff_ffff;

    // x^+-0 = 1, even for NaN x.
    if (iy as u32 | ly) == 0 {
        return 1.0;
    }
    // 1^y = 1, even for NaN y.
    if hx == 0x3ff0_0000 && lx == 0 {
        return 1.0;
    }
    if ix > 0x7ff0_0000
        || (ix == 0x7ff0_0000 && lx != 0)
        || iy > 0x7ff0_0000
        || (iy == 0x7ff0_0000 && ly != 0)
    {
        return NAN;
    }

    // yisint = 0: y not an integer; 1: odd integer; 2: even integer (only computed for x < 0).
    let mut yisint = 0;
    if hx < 0 {
        if iy >= 0x4340_0000 {
            yisint = 2; // |y| >= 2^53: even integer
        } else if iy >= 0x3ff0_0000 {
            let k = (iy >> 20) - 0x3ff;
            if k > 20 {
                let j = ly >> (52 - k);
                if (j << (52 - k)) == ly {
                    yisint = 2 - (j & 1) as i32;
                }
            } else if ly == 0 {
                let j = iy >> (20 - k);
                if (j << (20 - k)) == iy {
                    yisint = 2 - (j & 1);
                }
            }
        }
    }

    // Special values of y.
    if ly == 0 {
        if iy == 0x7ff0_0000 {
            // y = +-inf
            if ((ix - 0x3ff0_0000) as u32 | lx) == 0 {
                return 1.0; // (-1)^+-inf = 1
            } else if ix >= 0x3ff0_0000 {
                return if hy >= 0 { y } else { 0.0 }; // (|x| > 1)^+-inf = inf, 0
            } else {
                return if hy < 0 { -y } else { 0.0 }; // (|x| < 1)^-,+inf = inf, 0
            }
        }
        if iy == 0x3ff0_0000 {
            return if hy < 0 { 1.0 / x } else { x }; // y = +-1
        }
        if hy == 0x4000_0000 {
            return x * x; // y = 2
        }
        if hy == 0x3fe0_0000 && hx >= 0 {
            return x.sqrt(); // y = 0.5, x >= +0
        }
    }

    let mut ax = x.abs();
    // Special values of x: +-0, +-inf, +-1.
    if lx == 0 && (ix == 0x7ff0_0000 || ix == 0 || ix == 0x3ff0_0000) {
        let mut z = ax;
        if hy < 0 {
            z = 1.0 / z;
        }
        if hx < 0 {
            if ((ix - 0x3ff0_0000) | yisint) == 0 {
                z = NAN; // (-1)^non-integer
            } else if yisint == 1 {
                z = -z; // (x < 0)^odd = -(|x|^odd)
            }
        }
        return z;
    }

    let n0: i32 = ((hx as u32) >> 31) as i32 - 1; // 0 if x < 0, -1 otherwise
    if (n0 | yisint) == 0 {
        return NAN; // (x < 0)^non-integer
    }
    let s = if (n0 | (yisint - 1)) == 0 { -1.0 } else { 1.0 }; // (-x)^odd

    // log2(|x|) as t1 + t2.
    let (t1, t2);
    if iy > 0x41e0_0000 {
        // |y| > 2^31
        if iy > 0x43f0_0000 {
            // |y| > 2^64: must over/underflow
            if ix <= 0x3fef_ffff {
                return if hy < 0 { INF } else { 0.0 };
            }
            if ix >= 0x3ff0_0000 {
                return if hy > 0 { INF } else { 0.0 };
            }
        }
        // Over/underflow if x is not close to one.
        if ix < 0x3fef_ffff {
            return if hy < 0 { s * INF } else { s * 0.0 };
        }
        if ix > 0x3ff0_0000 {
            return if hy > 0 { s * INF } else { s * 0.0 };
        }
        // |1 - x| <= 2^-20: log(x) by t - t^2/2 + t^3/3 - t^4/4 (truncation < 2^-80 relative).
        // FDLIBM computes `u = ivln2_h * t` and assumes it exact, but ivln2_h has 24 significant
        // bits and t up to 33, so u rounds (measured: up to 448 ulp for y ~ 6e9). Here
        // t / ln2 is formed exactly with a Dekker product plus the tail of 1/ln2.
        let t = ax - 1.0; // exact
        let w = (t * t) * (0.5 - t * (0.3333333333333333333333 - t * 0.25));
        let (u, ue) = two_prod(t, IVLN2);
        let v = ue + (t * IVLN2_TAIL - w * IVLN2);
        t1 = zero_lo(u + v);
        t2 = (u - t1) + v; // u - t1 is exact (Sterbenz)
    } else {
        let mut n: i32 = 0;
        if ix < 0x0010_0000 {
            // Subnormal x.
            ax *= TWO53;
            n -= 53;
            ix = hi_word(ax) as i32;
        }
        n += (ix >> 20) - 0x3ff;
        let j = ix & 0x000f_ffff;
        ix = j | 0x3ff0_0000; // normalize
        let k: usize;
        if j <= 0x3988E {
            k = 0; // |x| < sqrt(3/2)
        } else if j < 0xBB67A {
            k = 1; // |x| < sqrt(3)
        } else {
            k = 0;
            n += 1;
            ix -= 0x0010_0000;
        }
        ax = with_hi(ax, ix as u32);

        // ss = s_h + s_l = (x - 1)/(x + 1) or (x - 1.5)/(x + 1.5)
        let u = ax - BP[k];
        let v = 1.0 / (ax + BP[k]);
        let ss = u * v;
        let s_h = zero_lo(ss);
        // t_h = ax + bp[k], high part
        let t_h = from_words((((ix >> 1) | 0x2000_0000) + 0x0008_0000 + ((k as i32) << 18)) as u32, 0);
        let t_l = ax - (t_h - BP[k]);
        let s_l = v * ((u - s_h * t_h) - s_h * t_l);
        // log(ax)
        let mut s2 = ss * ss;
        let mut r = s2 * s2 * (L1 + s2 * (L2 + s2 * (L3 + s2 * (L4 + s2 * (L5 + s2 * L6)))));
        r += s_l * (s_h + ss);
        s2 = s_h * s_h;
        let t_h = zero_lo(3.0 + s2 + r);
        let t_l = r - ((t_h - 3.0) - s2);
        // u + v = ss * (1 + ...)
        let u = s_h * t_h;
        let v = s_l * t_h + t_l * ss;
        // 2/(3 log2) * (ss + ...)
        let p_h = zero_lo(u + v);
        let p_l = v - (p_h - u);
        let z_h = CP_H * p_h; // CP_H + CP_L = 2/(3 log2)
        let z_l = CP_L * p_h + p_l * CP + DP_L[k];
        // log2(ax) = (ss + ...) * 2/(3 log2) = n + dp_h + z_h + z_l
        let t = n as f64;
        t1 = zero_lo(((z_h + z_l) + DP_H[k]) + t);
        t2 = z_l - (((t1 - t) - DP_H[k]) - z_h);
    }

    // Split y into y1 + y2 and compute (y1 + y2) * (t1 + t2).
    let y1 = zero_lo(y);
    let p_l = (y - y1) * t1 + y * t2;
    let mut p_h = y1 * t1;
    let z = p_l + p_h;
    let j = hi_word(z) as i32;
    let i = lo_word(z);
    if j >= 0x4090_0000 {
        // z >= 1024
        if ((j - 0x4090_0000) as u32 | i) != 0 || p_l + OVT > z - p_h {
            return s * INF; // overflow
        }
    } else if (j & 0x7fff_ffff) >= 0x4090_cc00 {
        // z <= -1075
        if ((j as u32).wrapping_sub(0xc090_cc00) | i) != 0 || p_l <= z - p_h {
            return s * 0.0; // underflow
        }
    }

    // 2^(p_h + p_l)
    let i = j & 0x7fff_ffff;
    let mut k = (i >> 20) - 0x3ff;
    let mut n: i32 = 0;
    if i > 0x3fe0_0000 {
        // |z| > 0.5: n = [z + 0.5]
        n = j + (0x0010_0000 >> (k + 1));
        k = ((n & 0x7fff_ffff) >> 20) - 0x3ff; // new k for n
        let t = from_words((n & !(0x000f_ffff >> k)) as u32, 0);
        n = ((n & 0x000f_ffff) | 0x0010_0000) >> (20 - k);
        if j < 0 {
            n = -n;
        }
        p_h -= t;
    }
    let t = zero_lo(p_l + p_h);
    let u = t * LG2_H;
    let v = (p_l - (t - p_h)) * LN2 + t * LG2_L;
    let z = u + v;
    let w = v - (z - u);
    let t = z * z;
    let t1 = z - t * (P1 + t * (P2 + t * (P3 + t * (P4 + t * P5))));
    let r = (z * t1) / (t1 - 2.0) - (w + z * w);
    let z = 1.0 - (r - z);
    let j = (hi_word(z) as i32) + (n << 20);
    let z = if (j >> 20) <= 0 { scalbn(z, n) } else { with_hi(z, j as u32) };
    s * z
}

/// Correctly rounded square root (IEEE-754 `squareRoot`), NaN canonicalized (decided from the
/// input bits; see `dmath::f32::sqrt`).
#[inline]
pub fn sqrt(x: f64) -> f64 {
    let b = x.to_bits();
    if b > 0x7ff0_0000_0000_0000 && b != 0x8000_0000_0000_0000 { NAN } else { x.sqrt() }
}

#[cfg(test)]
mod constant_bits {
    use super::*;

    /// The constants taken from `core::f64::consts` must be exactly the FDLIBM bit patterns.
    #[test]
    fn std_constants_match_fdlibm_bits() {
        assert_eq!(INVPIO2.to_bits(), 0x3FE4_5F30_6DC9_C883);
        assert_eq!(PIO2_HI.to_bits(), 0x3FF9_21FB_5444_2D18);
        assert_eq!(PIO4.to_bits(), 0x3FE9_21FB_5444_2D18);
        assert_eq!(ATAN_HI[1].to_bits(), 0x3FE9_21FB_5444_2D18);
        assert_eq!(ATAN_HI[3].to_bits(), 0x3FF9_21FB_5444_2D18);
        assert_eq!(PI.to_bits(), 0x4009_21FB_5444_2D18);
        assert_eq!(INVLN2.to_bits(), 0x3FF7_1547_652B_82FE);
        assert_eq!(LN2.to_bits(), 0x3FE6_2E42_FEFA_39EF);
        assert_eq!(IVLN2.to_bits(), 0x3FF7_1547_652B_82FE);
    }
}
