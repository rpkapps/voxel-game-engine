//! Deterministic `f32` transcendental functions.
//!
//! Every function widens its argument(s) to `f64` (exact), evaluates the deterministic `f64`
//! algorithm from [`super::f64`] and rounds the result to `f32` once. The `f64` result is
//! within about 1 ulp(f64) = 2^-29 ulp(f32) of the true value, so the `f32` result is the
//! correctly rounded value except when the true value lies within ~2^-29 ulp of a rounding
//! midpoint (then it may be the other neighbour): the error is at most 0.5 + 2^-28 ulp.
//!
//! NaN results are the canonical `f32::NAN` (bits `0x7FC0_0000`).

use super::f64 as d;

#[inline(always)]
fn narrow(v: f64) -> f32 {
    if v.is_nan() { f32::NAN } else { v as f32 }
}

/// Deterministic sine.
#[inline]
pub fn sin(x: f32) -> f32 {
    narrow(d::sin(x as f64))
}

/// Deterministic cosine.
#[inline]
pub fn cos(x: f32) -> f32 {
    narrow(d::cos(x as f64))
}

/// Deterministic `(sin(x), cos(x))`, bit-identical to [`sin`] and [`cos`].
#[inline]
pub fn sin_cos(x: f32) -> (f32, f32) {
    let (s, c) = d::sin_cos(x as f64);
    (narrow(s), narrow(c))
}

/// Deterministic tangent.
#[inline]
pub fn tan(x: f32) -> f32 {
    narrow(d::tan(x as f64))
}

/// Deterministic arctangent.
#[inline]
pub fn atan(x: f32) -> f32 {
    narrow(d::atan(x as f64))
}

/// Deterministic four-quadrant arctangent of `y / x`.
#[inline]
pub fn atan2(y: f32, x: f32) -> f32 {
    narrow(d::atan2(y as f64, x as f64))
}

/// Deterministic arcsine.
#[inline]
pub fn asin(x: f32) -> f32 {
    narrow(d::asin(x as f64))
}

/// Deterministic arccosine.
#[inline]
pub fn acos(x: f32) -> f32 {
    narrow(d::acos(x as f64))
}

/// Deterministic `e^x`.
#[inline]
pub fn exp(x: f32) -> f32 {
    narrow(d::exp(x as f64))
}

/// Deterministic `2^x`.
#[inline]
pub fn exp2(x: f32) -> f32 {
    narrow(d::exp2(x as f64))
}

/// Deterministic natural logarithm.
#[inline]
pub fn ln(x: f32) -> f32 {
    narrow(d::ln(x as f64))
}

/// Deterministic base-2 logarithm.
#[inline]
pub fn log2(x: f32) -> f32 {
    narrow(d::log2(x as f64))
}

/// Deterministic `x^y`.
#[inline]
pub fn pow(x: f32, y: f32) -> f32 {
    narrow(d::pow(x as f64, y as f64))
}

/// Correctly rounded square root (IEEE-754 `squareRoot`), NaN canonicalized.
///
/// The NaN case is decided from the input bits (NaN, or negative and not `-0.0`): testing the
/// output of `sqrt` for NaN can be optimised away, because the language leaves the payload of a
/// generated NaN unspecified (observed: x86-64 release builds returned `0xFFC0_0000`).
#[inline]
pub fn sqrt(x: f32) -> f32 {
    let b = x.to_bits();
    if b > 0x7f80_0000 && b != 0x8000_0000 { f32::NAN } else { x.sqrt() }
}
