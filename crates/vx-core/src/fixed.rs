//! Fixed-point numbers: [`Fx32`] (Q16.16 in an `i32`) and [`Fx64`] (Q32.32 in an `i64`).
//!
//! # Semantics
//!
//! * **Representation.** `value = raw / 2^FRAC_BITS`; ordering, equality and hashing are those of
//!   the raw integer, which matches numeric order.
//! * **Rounding.** `*`, `/`, [`Fx32::from_ratio`], [`Fx32::sqrt`], [`Fx32::from_f64`] and the
//!   Fx64 → Fx32 conversion round the exact result to the nearest representable value, **ties to
//!   even** (unbiased: repeated operations do not drift in one direction). `+`, `-` and negation
//!   are exact. Every operation is pure integer arithmetic, so results are bit-identical on every
//!   platform.
//! * **Overflow in plain operators** (`+ - * /`, unary `-`, [`Fx32::abs`], [`Fx32::from_int`], ...)
//!   panics when `debug_assertions` are enabled and wraps (two's complement, modulo `2^32` or
//!   `2^64` of the correctly rounded result) otherwise. Use the `checked_*`, `saturating_*` or
//!   `wrapping_*` variants when overflow is expected.
//! * **Division by zero** panics in every build and every variant except `checked_div`, which
//!   returns `None`.
//!
//! # Example
//!
//! ```
//! use vx_core::Fx32;
//! let a = Fx32::from_int(3);
//! let b = Fx32::from_ratio(1, 4);
//! assert_eq!(a * b, Fx32::from_ratio(3, 4));
//! assert_eq!((a / Fx32::from_int(2)).to_f64(), 1.5);
//! assert_eq!(Fx32::from_int(2).sqrt().to_string(), "1.414215087890625");
//! ```

use core::fmt;
use core::iter::Sum;
use core::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

/// Called when a plain operator overflows: panics with debug assertions, otherwise returns the
/// wrapped value.
#[inline(always)]
#[track_caller]
fn on_overflow<T>(wrapped: T, op: &'static str) -> T {
    if cfg!(debug_assertions) {
        panic!("fixed-point overflow in {op}");
    }
    wrapped
}

macro_rules! fixed_type {
    (
        $(#[$meta:meta])*
        $name:ident, raw = $raw:ty, wide = $wide:ty, uwide = $uwide:ty, frac = $frac:expr
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(transparent)]
        pub struct $name($raw);

        impl $name {
            /// Number of fractional bits.
            pub const FRAC_BITS: u32 = $frac;
            /// 0.
            pub const ZERO: Self = Self(0);
            /// 1.
            pub const ONE: Self = Self(1 << $frac);
            /// -1.
            pub const NEG_ONE: Self = Self(-(1 << $frac));
            /// 0.5.
            pub const HALF: Self = Self(1 << ($frac - 1));
            /// The smallest positive value, `2^-FRAC_BITS`.
            pub const DELTA: Self = Self(1);
            /// The most negative value.
            pub const MIN: Self = Self(<$raw>::MIN);
            /// The largest value.
            pub const MAX: Self = Self(<$raw>::MAX);

            const FRAC_MASK: $raw = (1 << $frac) - 1;

            /// Creates a value from its raw two's-complement representation.
            #[inline]
            pub const fn from_raw(raw: $raw) -> Self {
                Self(raw)
            }

            /// The raw representation (`value * 2^FRAC_BITS`).
            #[inline]
            pub const fn to_raw(self) -> $raw {
                self.0
            }

            #[inline]
            const fn narrow(w: $wide) -> Option<$raw> {
                if w < <$raw>::MIN as $wide || w > <$raw>::MAX as $wide { None } else { Some(w as $raw) }
            }

            #[inline]
            const fn saturate(w: $wide) -> Self {
                if w < <$raw>::MIN as $wide {
                    Self::MIN
                } else if w > <$raw>::MAX as $wide {
                    Self::MAX
                } else {
                    Self(w as $raw)
                }
            }

            /// Exact product shifted right by FRAC_BITS, rounded half to even.
            #[inline]
            const fn mul_wide(a: $raw, b: $raw) -> $wide {
                let p = a as $wide * b as $wide;
                let q = p >> $frac; // floor
                let rem = p & ((1 << $frac) - 1);
                let half: $wide = 1 << ($frac - 1);
                if rem > half || (rem == half && (q & 1) == 1) { q + 1 } else { q }
            }

            /// `n / d` rounded half to even (`d != 0`).
            #[inline]
            const fn div_round(n: $wide, d: $wide) -> $wide {
                let un = n.unsigned_abs();
                let ud = d.unsigned_abs();
                let mut q = un / ud;
                let twice_r = (un % ud) * 2;
                if twice_r > ud || (twice_r == ud && (q & 1) == 1) {
                    q += 1;
                }
                let q = q as $wide;
                if (n < 0) != (d < 0) { -q } else { q }
            }

            /// `self * 2^FRAC_BITS / rhs`, rounded half to even. Panics if `rhs` is zero.
            #[inline]
            #[track_caller]
            const fn div_wide(a: $raw, b: $raw) -> $wide {
                if b == 0 {
                    panic!("fixed-point division by zero");
                }
                Self::div_round((a as $wide) << $frac, b as $wide)
            }

            /// `v` as a fixed-point value. Overflow: panics with debug assertions, else wraps.
            #[inline]
            #[track_caller]
            pub const fn from_int(v: i32) -> Self {
                let w = (v as $wide) << $frac;
                match Self::narrow(w) {
                    Some(r) => Self(r),
                    None => {
                        if cfg!(debug_assertions) {
                            panic!("fixed-point overflow in from_int");
                        }
                        Self(w as $raw)
                    }
                }
            }

            /// `v` as a fixed-point value, or `None` if out of range.
            #[inline]
            pub const fn checked_from_int(v: i32) -> Option<Self> {
                match Self::narrow((v as $wide) << $frac) {
                    Some(r) => Some(Self(r)),
                    None => None,
                }
            }

            /// `v` clamped to `[MIN, MAX]`.
            #[inline]
            pub const fn saturating_from_int(v: i32) -> Self {
                Self::saturate((v as $wide) << $frac)
            }

            /// `num / den` rounded half to even. Panics if `den == 0`; overflow follows the
            /// plain-operator policy (debug panic, release wrap).
            #[inline]
            #[track_caller]
            pub const fn from_ratio(num: i32, den: i32) -> Self {
                if den == 0 {
                    panic!("fixed-point division by zero");
                }
                let w = Self::div_round((num as $wide) << $frac, den as $wide);
                match Self::narrow(w) {
                    Some(r) => Self(r),
                    None => {
                        if cfg!(debug_assertions) {
                            panic!("fixed-point overflow in from_ratio");
                        }
                        Self(w as $raw)
                    }
                }
            }

            /// Nearest value to `v` (ties to even). Saturates at `MIN`/`MAX`; NaN maps to zero
            /// (the same conventions as Rust's float-to-integer `as` casts).
            #[inline]
            pub fn from_f64(v: f64) -> Self {
                // Scaling by a power of two is exact; round_ties_even is exact.
                Self((v * (1u64 << $frac) as f64).round_ties_even() as $raw)
            }

            /// Nearest value to `v` (ties to even), or `None` for NaN or out-of-range input.
            #[inline]
            pub fn checked_from_f64(v: f64) -> Option<Self> {
                let r = (v * (1u64 << $frac) as f64).round_ties_even();
                if r >= <$raw>::MIN as f64 && r < -(<$raw>::MIN as f64) { Some(Self(r as $raw)) } else { None }
            }

            /// Nearest value to `v` (ties to even); see [`Self::from_f64`].
            #[inline]
            pub fn from_f32(v: f32) -> Self {
                Self::from_f64(v as f64)
            }

            /// The value as `f32`, correctly rounded (single rounding).
            #[inline]
            pub fn to_f32(self) -> f32 {
                Self::raw_to_f32(self.0)
            }

            /// The value as `f64` (exact for [`Fx32`]; correctly rounded for [`Fx64`]).
            #[inline]
            pub fn to_f64(self) -> f64 {
                // int -> float rounds once; the power-of-two scaling is exact.
                self.0 as f64 * (1.0 / (1u64 << $frac) as f64)
            }

            /// Checked addition.
            #[inline]
            pub const fn checked_add(self, rhs: Self) -> Option<Self> {
                match self.0.checked_add(rhs.0) {
                    Some(v) => Some(Self(v)),
                    None => None,
                }
            }

            /// Checked subtraction.
            #[inline]
            pub const fn checked_sub(self, rhs: Self) -> Option<Self> {
                match self.0.checked_sub(rhs.0) {
                    Some(v) => Some(Self(v)),
                    None => None,
                }
            }

            /// Checked multiplication (rounded half to even).
            #[inline]
            pub const fn checked_mul(self, rhs: Self) -> Option<Self> {
                match Self::narrow(Self::mul_wide(self.0, rhs.0)) {
                    Some(v) => Some(Self(v)),
                    None => None,
                }
            }

            /// Checked division (rounded half to even); `None` on division by zero or overflow.
            #[inline]
            pub const fn checked_div(self, rhs: Self) -> Option<Self> {
                if rhs.0 == 0 {
                    return None;
                }
                match Self::narrow(Self::div_wide(self.0, rhs.0)) {
                    Some(v) => Some(Self(v)),
                    None => None,
                }
            }

            /// Checked negation (`None` for `MIN`).
            #[inline]
            pub const fn checked_neg(self) -> Option<Self> {
                match self.0.checked_neg() {
                    Some(v) => Some(Self(v)),
                    None => None,
                }
            }

            /// Checked absolute value (`None` for `MIN`).
            #[inline]
            pub const fn checked_abs(self) -> Option<Self> {
                match self.0.checked_abs() {
                    Some(v) => Some(Self(v)),
                    None => None,
                }
            }

            /// Saturating addition.
            #[inline]
            pub const fn saturating_add(self, rhs: Self) -> Self {
                Self(self.0.saturating_add(rhs.0))
            }

            /// Saturating subtraction.
            #[inline]
            pub const fn saturating_sub(self, rhs: Self) -> Self {
                Self(self.0.saturating_sub(rhs.0))
            }

            /// Saturating multiplication (rounded half to even, then clamped).
            #[inline]
            pub const fn saturating_mul(self, rhs: Self) -> Self {
                Self::saturate(Self::mul_wide(self.0, rhs.0))
            }

            /// Saturating division (rounded half to even, then clamped). Panics if `rhs` is zero.
            #[inline]
            #[track_caller]
            pub const fn saturating_div(self, rhs: Self) -> Self {
                Self::saturate(Self::div_wide(self.0, rhs.0))
            }

            /// Saturating negation (`-MIN` is `MAX`).
            #[inline]
            pub const fn saturating_neg(self) -> Self {
                Self(self.0.saturating_neg())
            }

            /// Saturating absolute value (`MIN.abs()` is `MAX`).
            #[inline]
            pub const fn saturating_abs(self) -> Self {
                Self(self.0.saturating_abs())
            }

            /// Wrapping addition.
            #[inline]
            pub const fn wrapping_add(self, rhs: Self) -> Self {
                Self(self.0.wrapping_add(rhs.0))
            }

            /// Wrapping subtraction.
            #[inline]
            pub const fn wrapping_sub(self, rhs: Self) -> Self {
                Self(self.0.wrapping_sub(rhs.0))
            }

            /// Wrapping multiplication: the correctly rounded product modulo `2^bits`.
            #[inline]
            pub const fn wrapping_mul(self, rhs: Self) -> Self {
                Self(Self::mul_wide(self.0, rhs.0) as $raw)
            }

            /// Wrapping division: the correctly rounded quotient modulo `2^bits`. Panics if `rhs`
            /// is zero.
            #[inline]
            #[track_caller]
            pub const fn wrapping_div(self, rhs: Self) -> Self {
                Self(Self::div_wide(self.0, rhs.0) as $raw)
            }

            /// Wrapping negation.
            #[inline]
            pub const fn wrapping_neg(self) -> Self {
                Self(self.0.wrapping_neg())
            }

            /// Wrapping absolute value.
            #[inline]
            pub const fn wrapping_abs(self) -> Self {
                Self(self.0.wrapping_abs())
            }

            /// Absolute value. `MIN.abs()` overflows (debug panic, release wrap to `MIN`).
            #[inline]
            #[track_caller]
            pub const fn abs(self) -> Self {
                match self.0.checked_abs() {
                    Some(v) => Self(v),
                    None => {
                        if cfg!(debug_assertions) {
                            panic!("fixed-point overflow in abs");
                        }
                        self
                    }
                }
            }

            /// -1, 0 or 1 according to the sign.
            #[inline]
            pub const fn signum(self) -> Self {
                Self::from_int(self.0.signum() as i32)
            }

            /// `true` if strictly negative.
            #[inline]
            pub const fn is_negative(self) -> bool {
                self.0 < 0
            }

            /// `true` if strictly positive.
            #[inline]
            pub const fn is_positive(self) -> bool {
                self.0 > 0
            }

            /// Largest integer value `<= self`.
            #[inline]
            pub const fn floor(self) -> Self {
                Self(self.0 & !Self::FRAC_MASK)
            }

            /// Smallest integer value `>= self`. Overflows (plain-operator policy) above the
            /// largest representable integer.
            #[inline]
            #[track_caller]
            pub fn ceil(self) -> Self {
                let f = self.floor();
                if f.0 == self.0 { f } else { f + Self::ONE }
            }

            /// Integer part, rounding toward zero.
            #[inline]
            #[track_caller]
            pub fn trunc(self) -> Self {
                if self.0 < 0 { self.ceil() } else { self.floor() }
            }

            /// Nearest integer value, ties to even. Overflows (plain-operator policy) when the
            /// result is not representable (only for values above `MAX - 0.5`).
            #[inline]
            #[track_caller]
            pub fn round(self) -> Self {
                let f = self.floor();
                let frac = self.0 - f.0;
                let odd = ((f.0 >> $frac) & 1) == 1;
                if frac > Self::HALF.0 || (frac == Self::HALF.0 && odd) { f + Self::ONE } else { f }
            }

            /// Fractional part, `self - self.floor()`, always in `[0, 1)`.
            #[inline]
            pub const fn fract(self) -> Self {
                Self(self.0 & Self::FRAC_MASK)
            }

            /// `floor(self)` as an integer.
            #[inline]
            pub const fn to_int_floor(self) -> i32 {
                (self.0 >> $frac) as i32
            }

            /// `self` rounded toward zero, as an integer.
            #[inline]
            pub const fn to_int_trunc(self) -> i32 {
                let f = self.0 >> $frac;
                (if self.0 < 0 && (self.0 & Self::FRAC_MASK) != 0 { f + 1 } else { f }) as i32
            }

            /// `self` rounded to the nearest integer, ties to even. Returns `i64` because
            /// rounding values just below `MAX` up gives one more than the largest integer part.
            #[inline]
            pub const fn to_int_round(self) -> i64 {
                let f = (self.0 >> $frac) as i64;
                let frac = self.0 & Self::FRAC_MASK;
                let half = Self::HALF.0;
                if frac > half || (frac == half && (f & 1) == 1) { f + 1 } else { f }
            }

            /// Square root rounded to nearest, or `None` for negative input.
            #[inline]
            pub fn checked_sqrt(self) -> Option<Self> {
                if self.0 < 0 {
                    return None;
                }
                let n = (self.0 as $uwide) << $frac;
                let s = n.isqrt(); // floor(sqrt(n))
                // sqrt(n) rounds up iff n >= (s + 1/2)^2 = s^2 + s + 1/4, i.e. n - s^2 > s
                // (ties are impossible for integer n).
                let s = if n - s * s > s { s + 1 } else { s };
                Some(Self(s as $raw))
            }

            /// Square root rounded to nearest. Panics on negative input (in every build).
            #[inline]
            #[track_caller]
            pub fn sqrt(self) -> Self {
                match self.checked_sqrt() {
                    Some(v) => v,
                    None => panic!("square root of a negative fixed-point value"),
                }
            }

            /// Linear interpolation `self + (other - self) * t` (plain-operator overflow policy).
            #[inline]
            #[track_caller]
            pub fn lerp(self, other: Self, t: Self) -> Self {
                self + (other - self) * t
            }
        }

        impl Add for $name {
            type Output = Self;
            #[inline]
            #[track_caller]
            fn add(self, rhs: Self) -> Self {
                match self.checked_add(rhs) {
                    Some(v) => v,
                    None => on_overflow(self.wrapping_add(rhs), "add"),
                }
            }
        }

        impl Sub for $name {
            type Output = Self;
            #[inline]
            #[track_caller]
            fn sub(self, rhs: Self) -> Self {
                match self.checked_sub(rhs) {
                    Some(v) => v,
                    None => on_overflow(self.wrapping_sub(rhs), "sub"),
                }
            }
        }

        impl Mul for $name {
            type Output = Self;
            #[inline]
            #[track_caller]
            fn mul(self, rhs: Self) -> Self {
                let w = Self::mul_wide(self.0, rhs.0);
                match Self::narrow(w) {
                    Some(v) => Self(v),
                    None => on_overflow(Self(w as $raw), "mul"),
                }
            }
        }

        impl Div for $name {
            type Output = Self;
            #[inline]
            #[track_caller]
            fn div(self, rhs: Self) -> Self {
                let w = Self::div_wide(self.0, rhs.0);
                match Self::narrow(w) {
                    Some(v) => Self(v),
                    None => on_overflow(Self(w as $raw), "div"),
                }
            }
        }

        impl Neg for $name {
            type Output = Self;
            #[inline]
            #[track_caller]
            fn neg(self) -> Self {
                match self.checked_neg() {
                    Some(v) => v,
                    None => on_overflow(self, "neg"),
                }
            }
        }

        impl AddAssign for $name {
            #[inline]
            #[track_caller]
            fn add_assign(&mut self, rhs: Self) {
                *self = *self + rhs;
            }
        }

        impl SubAssign for $name {
            #[inline]
            #[track_caller]
            fn sub_assign(&mut self, rhs: Self) {
                *self = *self - rhs;
            }
        }

        impl MulAssign for $name {
            #[inline]
            #[track_caller]
            fn mul_assign(&mut self, rhs: Self) {
                *self = *self * rhs;
            }
        }

        impl DivAssign for $name {
            #[inline]
            #[track_caller]
            fn div_assign(&mut self, rhs: Self) {
                *self = *self / rhs;
            }
        }

        impl Sum for $name {
            /// Sums in iteration order with the plain-operator overflow policy.
            fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
                iter.fold(Self::ZERO, |a, b| a + b)
            }
        }

        impl<'a> Sum<&'a $name> for $name {
            fn sum<I: Iterator<Item = &'a Self>>(iter: I) -> Self {
                iter.fold(Self::ZERO, |a, b| a + *b)
            }
        }

        /// Exact decimal expansion (every binary fraction has a finite decimal expansion).
        /// With a precision (`{:.3}`) the exact value is rounded half to even at the last printed
        /// digit (`{:.0}`: to the nearest integer, ties to even). A negative value that rounds to
        /// zero is printed without a minus sign (`0.00`, where `f64` formatting gives `-0.00`).
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let neg = self.0 < 0;
                let mag = self.0.unsigned_abs() as $uwide;
                let mut int = (mag >> $frac) as u128;
                // frac / 2^F == frac * 5^F / 10^F: exact F-digit decimal fraction.
                let mut digits = (mag & ((1 << $frac) - 1)) as u128 * 5u128.pow($frac);
                let mut ndig: usize = $frac;
                let mut pad_zeros = 0;
                if let Some(p) = f.precision() {
                    if p < ndig {
                        let unit = 10u128.pow((ndig - p) as u32);
                        let mut q = digits / unit;
                        let r = digits % unit;
                        // The last kept digit is the last fractional digit, or with `{:.0}` the
                        // last digit of the integer part (whose parity decides the tie).
                        let last_odd = if p == 0 { int & 1 == 1 } else { q & 1 == 1 };
                        if r * 2 > unit || (r * 2 == unit && last_odd) {
                            q += 1;
                        }
                        if q == 10u128.pow(p as u32) {
                            q = 0;
                            int += 1;
                        }
                        digits = q;
                        ndig = p;
                    } else {
                        pad_zeros = p - ndig;
                    }
                }
                let negative = neg && (int != 0 || digits != 0);
                let mut s = String::with_capacity(48 + pad_zeros);
                s.push_str(&int.to_string());
                let mut frac_str = if ndig == 0 { String::new() } else { format!("{:0width$}", digits, width = ndig) };
                if f.precision().is_none() {
                    while frac_str.ends_with('0') {
                        frac_str.pop();
                    }
                }
                frac_str.extend(core::iter::repeat_n('0', pad_zeros));
                if !frac_str.is_empty() {
                    s.push('.');
                    s.push_str(&frac_str);
                }
                // pad_integral applies sign, width, fill and `0` flags but not the precision
                // (which `pad` would treat as a truncation).
                f.pad_integral(!negative, "", &s)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), self)
            }
        }
    };
}

fixed_type!(
    /// Signed Q16.16 fixed-point number: 16 integer bits (range `[-32768, 32768)`), 16
    /// fractional bits (resolution `2^-16 ≈ 1.53e-5`). See the [module docs](self) for rounding
    /// and overflow semantics.
    Fx32, raw = i32, wide = i64, uwide = u64, frac = 16
);

fixed_type!(
    /// Signed Q32.32 fixed-point number: 32 integer bits (range `[-2^31, 2^31)`), 32 fractional
    /// bits (resolution `2^-32 ≈ 2.33e-10`). See the [module docs](self) for rounding and
    /// overflow semantics.
    Fx64, raw = i64, wide = i128, uwide = u128, frac = 32
);

impl Fx32 {
    /// π rounded to nearest.
    pub const PI: Self = Self(205887);
    /// 2π rounded to nearest.
    pub const TAU: Self = Self(411775);
    /// π/2 rounded to nearest.
    pub const FRAC_PI_2: Self = Self(102944);
    /// π/4 rounded to nearest.
    pub const FRAC_PI_4: Self = Self(51472);
    /// e rounded to nearest.
    pub const E: Self = Self(178145);
    /// √2 rounded to nearest.
    pub const SQRT_2: Self = Self(92682);
    /// ln 2 rounded to nearest.
    pub const LN_2: Self = Self(45426);

    #[inline]
    fn raw_to_f32(raw: i32) -> f32 {
        // Exact in f64, then a single rounding to f32.
        (raw as f64 * (1.0 / 65536.0)) as f32
    }

    /// Exact conversion to [`Fx64`].
    #[inline]
    pub const fn to_fx64(self) -> Fx64 {
        Fx64((self.0 as i64) << 16)
    }
}

impl Fx64 {
    /// π rounded to nearest.
    pub const PI: Self = Self(13493037705);
    /// 2π rounded to nearest.
    pub const TAU: Self = Self(26986075409);
    /// π/2 rounded to nearest.
    pub const FRAC_PI_2: Self = Self(6746518852);
    /// π/4 rounded to nearest.
    pub const FRAC_PI_4: Self = Self(3373259426);
    /// e rounded to nearest.
    pub const E: Self = Self(11674931555);
    /// √2 rounded to nearest.
    pub const SQRT_2: Self = Self(6074001000);
    /// ln 2 rounded to nearest.
    pub const LN_2: Self = Self(2977044472);

    #[inline]
    fn raw_to_f32(raw: i64) -> f32 {
        // i64 -> f32 rounds once (to nearest, ties to even); scaling by 2^-32 is exact.
        raw as f32 * (1.0 / 4294967296.0)
    }

    /// Nearest [`Fx32`] (ties to even), or `None` if out of range.
    #[inline]
    pub const fn checked_to_fx32(self) -> Option<Fx32> {
        let q = self.0 >> 16;
        let rem = self.0 & 0xFFFF;
        let q = if rem > 0x8000 || (rem == 0x8000 && (q & 1) == 1) { q + 1 } else { q };
        if q < i32::MIN as i64 || q > i32::MAX as i64 { None } else { Some(Fx32(q as i32)) }
    }

    /// Nearest [`Fx32`] (ties to even). Overflow: debug panic, release wrap.
    #[inline]
    #[track_caller]
    pub fn to_fx32(self) -> Fx32 {
        match self.checked_to_fx32() {
            Some(v) => v,
            None => {
                let q = self.0 >> 16;
                let rem = self.0 & 0xFFFF;
                let q = if rem > 0x8000 || (rem == 0x8000 && (q & 1) == 1) { q + 1 } else { q };
                on_overflow(Fx32(q as i32), "to_fx32")
            }
        }
    }
}

impl From<Fx32> for Fx64 {
    #[inline]
    fn from(v: Fx32) -> Self {
        v.to_fx64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Sm(u64);
    impl Sm {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
        /// Mixture of full-range, small and edge raw values.
        fn raw64(&mut self) -> i64 {
            match self.next() % 6 {
                0 => self.next() as i64,
                1 => (self.next() as i64) >> (self.next() % 63),
                2 => [i64::MIN, i64::MAX, 0, 1, -1, 1 << 32, -(1 << 32), 1 << 31, -(1 << 31)]
                    [(self.next() % 9) as usize],
                3 => ((self.next() % 2001) as i64 - 1000) << 32,
                4 => ((self.next() % 2001) as i64 - 1000) << 31,
                _ => (self.next() % 200_001) as i64 - 100_000,
            }
        }
        fn raw32(&mut self) -> i32 {
            match self.next() % 6 {
                0 => self.next() as i32,
                1 => (self.next() as i32) >> (self.next() % 31),
                2 => [i32::MIN, i32::MAX, 0, 1, -1, 1 << 16, -(1 << 16), 1 << 15, -(1 << 15)]
                    [(self.next() % 9) as usize],
                3 => ((self.next() % 201) as i32 - 100) << 16,
                4 => ((self.next() % 201) as i32 - 100) << 15,
                _ => (self.next() % 20_001) as i32 - 10_000,
            }
        }
    }

    /// Reference: `num / den` rounded half to even via Euclidean division (den != 0), in i128
    /// with an extra 2x headroom check. Independent of the magnitude-based implementation.
    fn ref_round_div(num: i128, den: i128) -> i128 {
        let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
        let q = num.div_euclid(den);
        let r = num.rem_euclid(den); // 0 <= r < den
        if 2 * r > den || (2 * r == den && q.rem_euclid(2) == 1) { q + 1 } else { q }
    }

    #[test]
    fn mul_div_match_reference_fx32() {
        let mut r = Sm(1);
        for _ in 0..200_000 {
            let (a, b) = (r.raw32(), r.raw32());
            let p = ref_round_div(a as i128 * b as i128, 1 << 16);
            let want = if p >= i32::MIN as i128 && p <= i32::MAX as i128 { Some(p as i32) } else { None };
            let (x, y) = (Fx32::from_raw(a), Fx32::from_raw(b));
            assert_eq!(x.checked_mul(y).map(Fx32::to_raw), want, "{a} * {b}");
            assert_eq!(x.wrapping_mul(y).to_raw(), p as i32);
            assert_eq!(x.saturating_mul(y).to_raw(), p.clamp(i32::MIN as i128, i32::MAX as i128) as i32);
            if b != 0 {
                let q = ref_round_div((a as i128) << 16, b as i128);
                let want = if q >= i32::MIN as i128 && q <= i32::MAX as i128 { Some(q as i32) } else { None };
                assert_eq!(x.checked_div(y).map(Fx32::to_raw), want, "{a} / {b}");
                assert_eq!(x.wrapping_div(y).to_raw(), q as i32);
                assert_eq!(x.saturating_div(y).to_raw(), q.clamp(i32::MIN as i128, i32::MAX as i128) as i32);
                if let Some(w) = want {
                    assert_eq!((x / y).to_raw(), w);
                }
            } else {
                assert_eq!(x.checked_div(y), None);
            }
            if let Some(w) = x.checked_mul(y) {
                assert_eq!(x * y, w);
            }
        }
    }

    #[test]
    fn mul_div_match_reference_fx64() {
        let mut r = Sm(2);
        for _ in 0..200_000 {
            let (a, b) = (r.raw64(), r.raw64());
            let p = ref_round_div(a as i128 * b as i128, 1 << 32);
            let want = if p >= i64::MIN as i128 && p <= i64::MAX as i128 { Some(p as i64) } else { None };
            let (x, y) = (Fx64::from_raw(a), Fx64::from_raw(b));
            assert_eq!(x.checked_mul(y).map(Fx64::to_raw), want, "{a} * {b}");
            assert_eq!(x.wrapping_mul(y).to_raw(), p as i64);
            assert_eq!(x.saturating_mul(y).to_raw(), p.clamp(i64::MIN as i128, i64::MAX as i128) as i64);
            if b != 0 {
                let q = ref_round_div((a as i128) << 32, b as i128);
                let want = if q >= i64::MIN as i128 && q <= i64::MAX as i128 { Some(q as i64) } else { None };
                assert_eq!(x.checked_div(y).map(Fx64::to_raw), want, "{a} / {b}");
                assert_eq!(x.wrapping_div(y).to_raw(), q as i64);
                assert_eq!(x.saturating_div(y).to_raw(), q.clamp(i64::MIN as i128, i64::MAX as i128) as i64);
            } else {
                assert_eq!(x.checked_div(y), None);
            }
        }
    }

    #[test]
    fn ties_round_to_even() {
        let h = Fx32::HALF;
        let d = |r: i32| Fx32::from_raw(r);
        // DELTA * 0.5 products: exact results k/2 * DELTA.
        assert_eq!((d(1) * h).to_raw(), 0); // 0.5 -> 0
        assert_eq!((d(3) * h).to_raw(), 2); // 1.5 -> 2
        assert_eq!((d(5) * h).to_raw(), 2); // 2.5 -> 2
        assert_eq!((d(-1) * h).to_raw(), 0); // -0.5 -> 0
        assert_eq!((d(-3) * h).to_raw(), -2); // -1.5 -> -2
        assert_eq!((d(-5) * h).to_raw(), -2); // -2.5 -> -2
        // Division ties: DELTA / 2.
        let two = Fx32::from_int(2);
        assert_eq!((d(1) / two).to_raw(), 0);
        assert_eq!((d(3) / two).to_raw(), 2);
        assert_eq!((d(-3) / two).to_raw(), -2);
        assert_eq!((d(-5) / two).to_raw(), -2);
        // Non-ties round to nearest.
        assert_eq!((d(1) / Fx32::from_int(3)).to_raw(), 0);
        assert_eq!((d(2) / Fx32::from_int(3)).to_raw(), 1);
        assert_eq!(Fx32::from_ratio(1, 3).to_raw(), 21845); // 21845.33
        assert_eq!(Fx32::from_ratio(2, 3).to_raw(), 43691); // 43690.67
        assert_eq!(Fx32::from_ratio(-2, 3).to_raw(), -43691);
        assert_eq!(Fx64::from_raw(3) * Fx64::HALF, Fx64::from_raw(2));
        assert_eq!(Fx64::from_raw(-5) * Fx64::HALF, Fx64::from_raw(-2));
        // from_f64 ties.
        assert_eq!(Fx32::from_f64(0.5 / 65536.0).to_raw(), 0);
        assert_eq!(Fx32::from_f64(1.5 / 65536.0).to_raw(), 2);
        assert_eq!(Fx32::from_f64(-2.5 / 65536.0).to_raw(), -2);
        // Fx64 -> Fx32 ties.
        assert_eq!(Fx64::from_raw(0x8000).checked_to_fx32(), Some(Fx32::from_raw(0)));
        assert_eq!(Fx64::from_raw(0x18000).checked_to_fx32(), Some(Fx32::from_raw(2)));
        assert_eq!(Fx64::from_raw(-0x18000).checked_to_fx32(), Some(Fx32::from_raw(-2)));
    }

    #[test]
    fn add_sub_neg_checked_saturating_wrapping() {
        let mut r = Sm(3);
        for _ in 0..100_000 {
            let (a, b) = (r.raw32(), r.raw32());
            let (x, y) = (Fx32::from_raw(a), Fx32::from_raw(b));
            assert_eq!(x.checked_add(y).map(Fx32::to_raw), a.checked_add(b));
            assert_eq!(x.checked_sub(y).map(Fx32::to_raw), a.checked_sub(b));
            assert_eq!(x.saturating_add(y).to_raw(), a.saturating_add(b));
            assert_eq!(x.wrapping_sub(y).to_raw(), a.wrapping_sub(b));
            assert_eq!(x.checked_neg().map(Fx32::to_raw), a.checked_neg());
            if let Some(s) = a.checked_add(b) {
                assert_eq!((x + y).to_raw(), s);
            }
            assert_eq!(x.cmp(&y), x.to_f64().partial_cmp(&y.to_f64()).unwrap());
        }
        assert_eq!(Fx32::MIN.saturating_neg(), Fx32::MAX);
        assert_eq!(Fx32::MIN.checked_abs(), None);
        assert_eq!(Fx32::MIN.saturating_abs(), Fx32::MAX);
        assert_eq!(Fx64::MIN.wrapping_abs(), Fx64::MIN);
    }

    #[cfg(debug_assertions)]
    mod debug_overflow_panics {
        use super::*;
        #[test]
        #[should_panic(expected = "overflow in add")]
        fn add() {
            let _ = Fx32::MAX + Fx32::DELTA;
        }
        #[test]
        #[should_panic(expected = "overflow in sub")]
        fn sub() {
            let _ = Fx64::MIN - Fx64::DELTA;
        }
        #[test]
        #[should_panic(expected = "overflow in mul")]
        fn mul() {
            let _ = Fx32::from_int(200) * Fx32::from_int(200);
        }
        #[test]
        #[should_panic(expected = "overflow in div")]
        fn div() {
            let _ = Fx32::from_int(30000) / Fx32::from_ratio(1, 100);
        }
        #[test]
        #[should_panic(expected = "overflow in neg")]
        fn neg() {
            let _ = -Fx32::MIN;
        }
        #[test]
        #[should_panic(expected = "overflow in abs")]
        fn abs() {
            let _ = Fx64::MIN.abs();
        }
        #[test]
        #[should_panic(expected = "overflow in from_int")]
        fn from_int() {
            let _ = Fx32::from_int(40000);
        }
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn release_overflow_wraps() {
        assert_eq!(Fx32::MAX + Fx32::DELTA, Fx32::MIN);
        assert_eq!(Fx64::MIN - Fx64::DELTA, Fx64::MAX);
        assert_eq!(
            Fx32::from_int(200) * Fx32::from_int(200),
            Fx32::from_int(200).wrapping_mul(Fx32::from_int(200))
        );
        assert_eq!(-Fx32::MIN, Fx32::MIN);
        assert_eq!(Fx32::from_int(40000).to_raw(), (40000i64 << 16) as i32);
    }

    #[test]
    #[should_panic(expected = "division by zero")]
    fn div_by_zero_panics() {
        let _ = Fx32::ONE / Fx32::ZERO;
    }

    #[test]
    #[should_panic(expected = "division by zero")]
    fn wrapping_div_by_zero_panics() {
        let _ = Fx64::ONE.wrapping_div(Fx64::ZERO);
    }

    #[test]
    fn sqrt_rounds_to_nearest() {
        let mut r = Sm(4);
        for i in 0..100_000 {
            let a = (r.raw32() & i32::MAX) as i64;
            let a = if i < 1000 { i as i64 } else { a };
            let s = Fx32::from_raw(a as i32).sqrt().to_raw() as u128;
            let n = (a as u128) << 16;
            // (s - 1/2)^2 <= n <= (s + 1/2)^2  <=>  (2s-1)^2 <= 4n <= (2s+1)^2
            let lo = if s == 0 { 0 } else { (2 * s - 1) * (2 * s - 1) };
            assert!(lo <= 4 * n && 4 * n <= (2 * s + 1) * (2 * s + 1), "sqrt raw {a} -> {s}");
            let b = r.raw64() & i64::MAX;
            let s = Fx64::from_raw(b).sqrt().to_raw() as u128;
            let n = (b as u128) << 32;
            let lo = if s == 0 { 0 } else { (2 * s - 1) * (2 * s - 1) };
            assert!(lo <= 4 * n && 4 * n <= (2 * s + 1) * (2 * s + 1), "sqrt raw {b} -> {s}");
        }
        assert_eq!(Fx32::from_int(4).sqrt(), Fx32::from_int(2));
        assert_eq!(Fx64::from_int(81).sqrt(), Fx64::from_int(9));
        assert_eq!(Fx32::from_int(-1).checked_sqrt(), None);
        assert_eq!(
            Fx64::MAX.checked_sqrt().map(|v| v.to_raw()),
            Some(((i64::MAX as u128) << 32).isqrt() as i64)
        );
    }

    #[test]
    #[should_panic(expected = "square root of a negative")]
    fn sqrt_negative_panics() {
        let _ = Fx32::NEG_ONE.sqrt();
    }

    #[test]
    fn float_conversions() {
        let mut r = Sm(5);
        for _ in 0..100_000 {
            let a = r.raw32();
            let x = Fx32::from_raw(a);
            assert_eq!(Fx32::from_f64(x.to_f64()), x);
            assert_eq!(x.to_f64(), a as f64 / 65536.0);
            assert_eq!(x.to_f32(), (a as f64 / 65536.0) as f32);
            let b = r.raw64();
            let y = Fx64::from_raw(b);
            assert_eq!(y.to_f32(), (b as f32) / 4294967296.0);
            // to_f64 is the correctly rounded value: within half an ulp of the exact rational.
            let f = y.to_f64();
            let back = (f * 4294967296.0) as i128; // exact: |f * 2^32| < 2^63, integer-valued
            let ulp = (f.abs() * f64::EPSILON * 4294967296.0).max(1.0);
            assert!(((back - b as i128) as f64).abs() <= ulp / 2.0, "{b}");
            assert_eq!(Fx64::from_f64(Fx32::from_raw(a).to_f64()), Fx32::from_raw(a).to_fx64());
        }
        assert_eq!(Fx32::from_f64(f64::NAN), Fx32::ZERO);
        assert_eq!(Fx32::from_f64(1e10), Fx32::MAX);
        assert_eq!(Fx32::from_f64(-1e10), Fx32::MIN);
        assert_eq!(Fx64::from_f64(f64::INFINITY), Fx64::MAX);
        assert_eq!(Fx32::checked_from_f64(32768.0), None);
        assert_eq!(Fx32::checked_from_f64(-32768.0), Some(Fx32::MIN));
        assert_eq!(Fx32::checked_from_f64(32767.99999), Some(Fx32::MAX));
        assert_eq!(Fx32::checked_from_f64(f64::NAN), None);
        assert_eq!(Fx64::checked_from_f64(2147483648.0), None);
        assert_eq!(Fx32::from_f32(0.75), Fx32::from_ratio(3, 4));
    }

    #[test]
    fn int_conversions_and_rounding_functions() {
        let mut r = Sm(6);
        for _ in 0..100_000 {
            let x = Fx32::from_raw(r.raw32());
            let f = x.to_f64(); // exact
            assert_eq!(x.floor().to_f64(), f.floor());
            assert_eq!(x.fract().to_f64(), f - f.floor());
            assert_eq!(x.to_int_floor() as f64, f.floor());
            assert_eq!(x.to_int_trunc() as f64, f.trunc());
            assert_eq!(x.to_int_round() as f64, f.round_ties_even());
            if f.ceil() < 32768.0 {
                assert_eq!(x.ceil().to_f64(), f.ceil());
                assert_eq!(x.trunc().to_f64(), f.trunc());
            }
            if f.round_ties_even() < 32768.0 {
                assert_eq!(x.round().to_f64(), f.round_ties_even());
            }
            let y = Fx64::from_raw(r.raw64());
            let exact_floor = y.to_raw() >> 32;
            assert_eq!(y.to_int_floor() as i64, exact_floor);
            assert_eq!(y.floor().to_raw(), exact_floor << 32);
        }
        assert_eq!(Fx32::checked_from_int(32767), Some(Fx32::from_raw(32767 << 16)));
        assert_eq!(Fx32::checked_from_int(32768), None);
        assert_eq!(Fx32::saturating_from_int(-40000), Fx32::MIN);
        assert_eq!(Fx64::from_int(i32::MIN).to_int_floor(), i32::MIN);
        assert_eq!(Fx32::MAX.to_int_round(), 32768);
        assert_eq!(Fx64::MAX.to_int_round(), 1 << 31);
        assert_eq!(Fx32::from_ratio(-5, 2).to_int_round(), -2);
        assert_eq!(Fx32::from_ratio(-7, 2).to_int_round(), -4);
        assert_eq!(Fx32::from_ratio(5, 2).round(), Fx32::from_int(2));
        assert_eq!(Fx32::from_int(-3).signum(), Fx32::NEG_ONE);
    }

    #[test]
    fn constants_match_f64() {
        use core::f64::consts as c;
        for (fx, v) in [
            (Fx32::PI, c::PI),
            (Fx32::TAU, c::TAU),
            (Fx32::FRAC_PI_2, c::FRAC_PI_2),
            (Fx32::FRAC_PI_4, c::FRAC_PI_4),
            (Fx32::E, c::E),
            (Fx32::SQRT_2, c::SQRT_2),
            (Fx32::LN_2, c::LN_2),
        ] {
            assert_eq!(fx, Fx32::from_f64(v));
        }
        for (fx, v) in [
            (Fx64::PI, c::PI),
            (Fx64::TAU, c::TAU),
            (Fx64::FRAC_PI_2, c::FRAC_PI_2),
            (Fx64::FRAC_PI_4, c::FRAC_PI_4),
            (Fx64::E, c::E),
            (Fx64::SQRT_2, c::SQRT_2),
            (Fx64::LN_2, c::LN_2),
        ] {
            assert_eq!(fx, Fx64::from_f64(v));
        }
    }

    /// Parses a decimal string exactly and returns `value * 2^frac` if it is an integer.
    fn exact_parse(s: &str, frac: u32) -> i128 {
        let neg = s.starts_with('-');
        let s = s.trim_start_matches('-');
        let (ip, fp) = s.split_once('.').unwrap_or((s, ""));
        let int: i128 = ip.parse().unwrap();
        let digits: i128 = if fp.is_empty() { 0 } else { fp.parse().unwrap() };
        // digits / 10^k * 2^frac == digits / 5^k * 2^(frac - k): exact iff 5^k divides digits.
        let k = fp.len() as u32;
        assert!(k <= frac, "{s} has too many digits");
        let five = 5i128.pow(k);
        assert_eq!(digits % five, 0, "{s} is not exact");
        let v = (int << frac) + ((digits / five) << (frac - k));
        if neg { -v } else { v }
    }

    #[test]
    fn display_is_exact() {
        let mut r = Sm(7);
        for _ in 0..50_000 {
            let a = r.raw32();
            assert_eq!(exact_parse(&Fx32::from_raw(a).to_string(), 16), a as i128);
            let b = r.raw64();
            assert_eq!(exact_parse(&Fx64::from_raw(b).to_string(), 32), b as i128);
        }
        assert_eq!(Fx32::from_ratio(3, 2).to_string(), "1.5");
        assert_eq!(Fx32::from_int(-7).to_string(), "-7");
        assert_eq!(Fx32::ZERO.to_string(), "0");
        assert_eq!(Fx32::DELTA.to_string(), "0.0000152587890625");
        assert_eq!(Fx32::MIN.to_string(), "-32768");
        assert_eq!(format!("{:.2}", Fx32::from_ratio(1, 8)), "0.12"); // 0.125 -> ties to even
        assert_eq!(format!("{:.2}", Fx32::from_ratio(3, 8)), "0.38"); // 0.375 -> 0.38
        assert_eq!(format!("{:.0}", Fx32::from_ratio(5, 2)), "2");
        // `{:.0}` ties go to the even integer (regression: 1.5 used to print "1").
        assert_eq!(format!("{:.0}", Fx32::from_ratio(3, 2)), "2");
        assert_eq!(format!("{:.0}", Fx32::from_ratio(7, 2)), "4");
        assert_eq!(format!("{:.0}", Fx32::from_ratio(-3, 2)), "-2");
        assert_eq!(format!("{:.0}", Fx64::from_ratio(3, 2)), "2");
        assert_eq!(format!("{:.0}", Fx32::HALF), "0");
        assert_eq!(format!("{:.1}", Fx32::from_ratio(-399, 4)), "-99.8"); // -99.75 -> -99.8
        assert_eq!(format!("{:.3}", Fx32::from_int(2)), "2.000");
        assert_eq!(format!("{:.20}", Fx32::DELTA), "0.00001525878906250000");
        assert_eq!(format!("{:.60}", Fx32::ONE).len(), 62);
        assert_eq!(format!("{:.1}", Fx32::MAX), "32768.0");
        assert_eq!(format!("{:>8}", Fx32::HALF), "     0.5");
        assert_eq!(format!("{:<6}|", Fx32::HALF), "0.5   |");
        assert_eq!(format!("{:08.2}", Fx32::from_ratio(-3, 2)), "-0001.50");
        assert_eq!(format!("{:+}", Fx32::ONE), "+1");
        assert_eq!(format!("{:.1}", Fx32::from_raw(-1)), "0.0"); // rounds to zero: no sign
        assert_eq!(format!("{:?}", Fx64::from_ratio(1, 4)), "Fx64(0.25)");
    }

    /// Reference for `{:.p}`: `|raw| / 2^frac` rounded half to even to `p` decimals, computed as
    /// `int + round(f * 5^p / 2^(frac - p)) / 10^p` (`f` the fraction bits), printed with a minus
    /// sign unless the rounded value is zero. Independent of the implementation, which divides
    /// the `frac`-digit expansion `f * 5^frac` by `10^(frac - p)`.
    fn ref_fmt(raw: i64, frac: u32, p: u32) -> String {
        let m = raw.unsigned_abs() as u128;
        let mut int = m >> frac;
        let f = m & ((1u128 << frac) - 1);
        let (q, width) = if p >= frac {
            (f * 5u128.pow(frac), frac) // exact: frac digits, zero-padded below
        } else {
            let s = frac - p;
            let t = f * 5u128.pow(p); // < 2^32 * 5^31 < 2^105
            let (mut q, r, half) = (t >> s, t & ((1u128 << s) - 1), 1u128 << (s - 1));
            // The digit that decides a tie is the last printed one: the last fractional digit,
            // or with p == 0 the last digit of the integer part.
            let odd = if p == 0 { int & 1 == 1 } else { q & 1 == 1 };
            if r > half || (r == half && odd) {
                q += 1;
            }
            if q == 10u128.pow(p) {
                q = 0;
                int += 1;
            }
            (q, p)
        };
        let mut s = String::new();
        if raw < 0 && (int != 0 || q != 0) {
            s.push('-');
        }
        s.push_str(&int.to_string());
        if p > 0 {
            s.push('.');
            s.push_str(&format!("{q:0width$}", width = width as usize));
            s.extend(std::iter::repeat_n('0', (p - width) as usize));
        }
        s
    }

    /// `{:.p}` for every precision `0..=frac + 3` against [`ref_fmt`]; where it fits in `i128`,
    /// [`ref_fmt`] itself is checked against plain round-half-even of `raw * 10^p / 2^frac`.
    /// (Regression: `{:.0}` rounded ties down, e.g. 1.5 printed "1".)
    #[test]
    fn display_precision_matches_reference() {
        let direct = |raw: i64, frac: u32, p: u32| -> Option<String> {
            let n = (raw as i128).checked_mul(10i128.checked_pow(p)?)?;
            let n = ref_round_div(n, 1i128 << frac);
            let (neg, m, unit) = (n < 0, n.unsigned_abs(), 10u128.pow(p));
            let body = if p == 0 {
                format!("{m}")
            } else {
                format!("{}.{:0w$}", m / unit, m % unit, w = p as usize)
            };
            Some(if neg { format!("-{body}") } else { body })
        };
        let mut r = Sm(8);
        let mut cases: Vec<(i32, i64)> = (-40..=40).map(|k| (k << 15, (k as i64) << 31)).collect(); // all n/2
        for _ in 0..20_000 {
            cases.push((r.raw32(), r.raw64()));
        }
        for (a, b) in cases {
            let x = Fx32::from_raw(a);
            for p in 0..=19u32 {
                let want = ref_fmt(a as i64, 16, p);
                if let Some(d) = direct(a as i64, 16, p) {
                    assert_eq!(want, d, "reference self-check, Fx32 raw {a} precision {p}");
                }
                assert_eq!(format!("{x:.p$}", p = p as usize), want, "Fx32 raw {a} precision {p}");
            }
            let y = Fx64::from_raw(b);
            for p in 0..=35u32 {
                let want = ref_fmt(b, 32, p);
                if let Some(d) = direct(b, 32, p) {
                    assert_eq!(want, d, "reference self-check, Fx64 raw {b} precision {p}");
                }
                assert_eq!(format!("{y:.p$}", p = p as usize), want, "Fx64 raw {b} precision {p}");
            }
        }
    }

    #[test]
    fn misc() {
        let v = [Fx32::from_int(1), Fx32::HALF, Fx32::from_ratio(1, 4)];
        assert_eq!(v.iter().sum::<Fx32>(), Fx32::from_ratio(7, 4));
        assert_eq!(v.into_iter().max(), Some(Fx32::ONE));
        assert_eq!(Fx32::ZERO.lerp(Fx32::from_int(10), Fx32::from_ratio(1, 4)), Fx32::from_ratio(5, 2));
        assert_eq!(Fx64::from(Fx32::from_ratio(3, 4)), Fx64::from_ratio(3, 4));
        assert_eq!(Fx64::from_int(40000).checked_to_fx32(), None);
        let mut a = Fx64::ONE;
        a += Fx64::HALF;
        a *= Fx64::from_int(4);
        a /= Fx64::from_int(3);
        a -= Fx64::ONE;
        assert_eq!(a, Fx64::ONE);
        assert!(Fx32::NEG_ONE.is_negative() && Fx32::ONE.is_positive());
    }
}
