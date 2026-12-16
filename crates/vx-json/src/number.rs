//! JSON numbers that keep integers exact.

use std::fmt;

/// Internal representation. Invariant: `UInt` only holds values greater than `i64::MAX`, so every
/// integer has exactly one representation.
#[derive(Clone, Copy, Debug)]
enum Repr {
    Int(i64),
    UInt(u64),
    Float(f64),
}

/// A JSON number.
///
/// A number is either an **integer** (exact, in the range `i64::MIN..=u64::MAX`) or a **float**
/// (an `f64`). The two kinds are distinct values: `Number::from(1)` and `Number::from(1.0)` are
/// not equal, and they are written differently (`1` and `1.0`), so a written document parses back
/// to the same kinds (see the crate documentation for the exact rules).
///
/// A float may hold any `f64`, including NaN and the infinities, so conversions from `f64` are
/// total and lossless. JSON cannot represent non-finite numbers: the writer rejects them with
/// [`crate::WriteError`], and the parser never produces them.
///
/// Equality: integers compare by value; floats compare with IEEE `==` (so `-0.0 == 0.0` and NaN is
/// not equal to itself); an integer never equals a float. Use [`Number::is_identical`] for a
/// bitwise comparison.
#[derive(Clone, Copy)]
pub struct Number(Repr);

impl Number {
    /// An integer number from an `i64`.
    pub const fn from_i64(v: i64) -> Number {
        Number(Repr::Int(v))
    }

    /// An integer number from a `u64`.
    pub const fn from_u64(v: u64) -> Number {
        if v <= i64::MAX as u64 { Number(Repr::Int(v as i64)) } else { Number(Repr::UInt(v)) }
    }

    /// A float number. Non-finite values are stored as given (the writer rejects them).
    pub const fn from_f64(v: f64) -> Number {
        Number(Repr::Float(v))
    }

    /// A float number from an `f32` that is written with few digits and converts back exactly.
    ///
    /// The result is the `f64` nearest to the shortest decimal representation of `v` (so `0.1f32`
    /// becomes `0.1`, not `0.10000000149011612`) **if** that `f64` converts back to `v` with
    /// `as f32`. For a small number of `f32` values the decimal -> `f64` -> `f32` path rounds
    /// twice and lands on the neighbouring `f32` (for example `7.038531e-26`); those values are
    /// stored exactly (`f64::from(v)`), which is written with up to 17 digits. Either way
    /// `Number::from_f32(v).as_f64() as f32 == v` for every finite `v` (checked exhaustively by an
    /// ignored test in `tests/number_props.rs`). Non-finite values map to the corresponding
    /// non-finite `f64`.
    pub fn from_f32(v: f32) -> Number {
        if !v.is_finite() {
            return Number(Repr::Float(f64::from(v)));
        }
        // Display for f32 prints the shortest decimal that round-trips to `v` as an f32; it never
        // produces an exponent or a non-number, so parsing it as f64 cannot fail.
        let shortest = v.to_string().parse::<f64>().unwrap_or(f64::from(v));
        if (shortest as f32).to_bits() == v.to_bits() {
            Number(Repr::Float(shortest))
        } else {
            Number(Repr::Float(f64::from(v)))
        }
    }

    /// `true` if this is an integer (written without fraction or exponent).
    pub const fn is_integer(&self) -> bool {
        !matches!(self.0, Repr::Float(_))
    }

    /// `true` if this is a float.
    pub const fn is_float(&self) -> bool {
        matches!(self.0, Repr::Float(_))
    }

    /// The value as `i64` if it is an integer in `i64` range. Floats return `None`.
    pub const fn as_i64(&self) -> Option<i64> {
        match self.0 {
            Repr::Int(v) => Some(v),
            _ => None,
        }
    }

    /// The value as `u64` if it is a non-negative integer. Floats return `None`.
    pub const fn as_u64(&self) -> Option<u64> {
        match self.0 {
            Repr::Int(v) if v >= 0 => Some(v as u64),
            Repr::UInt(v) => Some(v),
            _ => None,
        }
    }

    /// The value as `i128` if it is an integer. Floats return `None`.
    pub const fn as_i128(&self) -> Option<i128> {
        match self.0 {
            Repr::Int(v) => Some(v as i128),
            Repr::UInt(v) => Some(v as i128),
            Repr::Float(_) => None,
        }
    }

    /// The value as `f64`: exact for floats, rounded to nearest for integers beyond 2^53.
    pub const fn as_f64(&self) -> f64 {
        match self.0 {
            Repr::Int(v) => v as f64,
            Repr::UInt(v) => v as f64,
            Repr::Float(v) => v,
        }
    }

    /// The float value if this is a float, `None` for integers.
    pub const fn as_float(&self) -> Option<f64> {
        match self.0 {
            Repr::Float(v) => Some(v),
            _ => None,
        }
    }

    /// `true` unless this is a NaN or infinite float.
    pub const fn is_finite(&self) -> bool {
        match self.0 {
            Repr::Float(v) => v.is_finite(),
            _ => true,
        }
    }

    /// Bitwise identity: same kind and, for floats, the same bit pattern (so `-0.0` differs from
    /// `0.0` and a NaN is identical to a NaN with the same bits).
    pub fn is_identical(&self, other: &Number) -> bool {
        match (self.0, other.0) {
            (Repr::Int(a), Repr::Int(b)) => a == b,
            (Repr::UInt(a), Repr::UInt(b)) => a == b,
            (Repr::Float(a), Repr::Float(b)) => a.to_bits() == b.to_bits(),
            _ => false,
        }
    }

    /// Append the JSON text of this number to `out`. Returns `false` (and appends nothing) for a
    /// non-finite float.
    ///
    /// Integers are written in decimal. Finite floats are written with the shortest digits that
    /// parse back to the same `f64`: in positional form when `1e-7 <= |x| < 1e21` (or `x` is
    /// zero), with `.0` appended if the digits contain no `.`, and in exponent form (`1e21`,
    /// `1.5e-8`) otherwise. Every float therefore contains `.` or `e`, and parses back as a float.
    pub(crate) fn write_to(&self, out: &mut String) -> bool {
        use std::fmt::Write as _;
        match self.0 {
            Repr::Int(v) => {
                let _ = write!(out, "{v}");
            }
            Repr::UInt(v) => {
                let _ = write!(out, "{v}");
            }
            Repr::Float(v) => {
                if !v.is_finite() {
                    return false;
                }
                let a = v.abs();
                if a == 0.0 || (1e-7..1e21).contains(&a) {
                    let start = out.len();
                    let _ = write!(out, "{v}");
                    if !out[start..].contains('.') {
                        out.push_str(".0");
                    }
                } else {
                    let _ = write!(out, "{v:e}");
                }
            }
        }
        true
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Number) -> bool {
        match (self.0, other.0) {
            (Repr::Int(a), Repr::Int(b)) => a == b,
            (Repr::UInt(a), Repr::UInt(b)) => a == b,
            (Repr::Float(a), Repr::Float(b)) => a == b,
            _ => false,
        }
    }
}

impl fmt::Debug for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Repr::Int(v) => write!(f, "{v}"),
            Repr::UInt(v) => write!(f, "{v}"),
            Repr::Float(v) => write!(f, "{v:?}"),
        }
    }
}

impl fmt::Display for Number {
    /// JSON text for finite numbers; `NaN`, `inf` or `-inf` for non-finite floats (which are not
    /// valid JSON).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = String::new();
        if self.write_to(&mut s) { f.write_str(&s) } else { write!(f, "{}", self.as_f64()) }
    }
}

macro_rules! from_signed {
    ($($t:ty),*) => {$(
        impl From<$t> for Number {
            fn from(v: $t) -> Number { Number::from_i64(v as i64) }
        }
    )*};
}
macro_rules! from_unsigned {
    ($($t:ty),*) => {$(
        impl From<$t> for Number {
            fn from(v: $t) -> Number { Number::from_u64(v as u64) }
        }
    )*};
}
from_signed!(i8, i16, i32, i64, isize);
from_unsigned!(u8, u16, u32, u64, usize);

impl From<f64> for Number {
    fn from(v: f64) -> Number {
        Number::from_f64(v)
    }
}

impl From<f32> for Number {
    fn from(v: f32) -> Number {
        Number::from_f32(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(n: Number) -> String {
        let mut s = String::new();
        assert!(n.write_to(&mut s));
        s
    }

    #[test]
    fn integer_normalisation() {
        assert!(Number::from_u64(5).is_identical(&Number::from_i64(5)));
        assert_eq!(Number::from_u64(u64::MAX).as_u64(), Some(u64::MAX));
        assert_eq!(Number::from_u64(u64::MAX).as_i64(), None);
        assert_eq!(Number::from_i64(-1).as_u64(), None);
        assert_eq!(Number::from_i64(i64::MIN).as_i128(), Some(i64::MIN as i128));
    }

    #[test]
    fn kinds_are_distinct() {
        assert_ne!(Number::from(1), Number::from(1.0));
        assert_eq!(Number::from(0.0), Number::from(-0.0));
        assert!(!Number::from(0.0).is_identical(&Number::from(-0.0)));
        assert_ne!(Number::from(f64::NAN), Number::from(f64::NAN));
        assert!(Number::from(f64::NAN).is_identical(&Number::from(f64::NAN)));
    }

    #[test]
    fn float_text() {
        assert_eq!(text(Number::from(1.0)), "1.0");
        assert_eq!(text(Number::from(-0.0)), "-0.0");
        assert_eq!(text(Number::from(0.0)), "0.0");
        assert_eq!(text(Number::from(0.1)), "0.1");
        assert_eq!(text(Number::from(1e20)), "100000000000000000000.0");
        assert_eq!(text(Number::from(1e21)), "1e21");
        assert_eq!(text(Number::from(1e-7)), "0.0000001");
        assert_eq!(text(Number::from(9.9e-8)), "9.9e-8");
        assert_eq!(text(Number::from(f64::MAX)), "1.7976931348623157e308");
        assert_eq!(text(Number::from(f64::MIN_POSITIVE)), "2.2250738585072014e-308");
        assert_eq!(text(Number::from(5e-324)), "5e-324");
        assert_eq!(text(Number::from(-123.456)), "-123.456");
        assert_eq!(text(Number::from(i64::MIN)), "-9223372036854775808");
        assert_eq!(text(Number::from(u64::MAX)), "18446744073709551615");
        let mut s = String::new();
        assert!(!Number::from(f64::INFINITY).write_to(&mut s));
        assert!(!Number::from(f64::NAN).write_to(&mut s));
        assert!(s.is_empty());
    }

    #[test]
    fn f32_uses_shortest_decimal() {
        assert_eq!(Number::from(0.1f32).as_float(), Some(0.1f64));
        assert_eq!(Number::from(0.1f32).as_f64() as f32, 0.1f32);
        assert_eq!(Number::from(f32::MAX).as_f64() as f32, f32::MAX);
        assert!(Number::from(f32::NAN).as_f64().is_nan());
        // A value where decimal -> f64 -> f32 double rounding fails (found by the exhaustive test).
        let x = f32::from_bits(363_742_205);
        assert_ne!((x.to_string().parse::<f64>().unwrap() as f32).to_bits(), x.to_bits());
        assert_eq!((Number::from(x).as_f64() as f32).to_bits(), x.to_bits());
        assert_eq!(Number::from(x).as_float(), Some(f64::from(x)));
    }
}
