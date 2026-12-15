//! Generic front-end over the `f32` and `f64` implementations.

mod sealed {
    pub trait Sealed {}
    impl Sealed for f32 {}
    impl Sealed for f64 {}
}

/// Floating-point types with deterministic transcendental functions (`f32` and `f64`).
///
/// The method names carry a `d` prefix because inherent methods such as `f32::sin` always win
/// method resolution: `x.sin()` would silently call the platform libm. Prefer the free functions
/// ([`sin`], [`atan2`], ...) which cannot be confused with the std methods.
///
/// This trait is sealed: it cannot be implemented outside this crate.
pub trait DFloat: sealed::Sealed + Copy {
    /// Deterministic sine.
    fn dsin(self) -> Self;
    /// Deterministic cosine.
    fn dcos(self) -> Self;
    /// Deterministic `(sin, cos)`; bit-identical to [`DFloat::dsin`] and [`DFloat::dcos`].
    fn dsin_cos(self) -> (Self, Self);
    /// Deterministic tangent.
    fn dtan(self) -> Self;
    /// Deterministic arctangent.
    fn datan(self) -> Self;
    /// Deterministic `atan2(self, x)` (self is `y`).
    fn datan2(self, x: Self) -> Self;
    /// Deterministic arcsine.
    fn dasin(self) -> Self;
    /// Deterministic arccosine.
    fn dacos(self) -> Self;
    /// Deterministic `e^self`.
    fn dexp(self) -> Self;
    /// Deterministic `2^self`.
    fn dexp2(self) -> Self;
    /// Deterministic natural logarithm.
    fn dln(self) -> Self;
    /// Deterministic base-2 logarithm.
    fn dlog2(self) -> Self;
    /// Deterministic `self^y`.
    fn dpow(self, y: Self) -> Self;
    /// Correctly rounded square root with canonical NaN.
    fn dsqrt(self) -> Self;
}

macro_rules! impl_dfloat {
    ($t:ty, $m:ident) => {
        impl DFloat for $t {
            #[inline]
            fn dsin(self) -> Self {
                super::$m::sin(self)
            }
            #[inline]
            fn dcos(self) -> Self {
                super::$m::cos(self)
            }
            #[inline]
            fn dsin_cos(self) -> (Self, Self) {
                super::$m::sin_cos(self)
            }
            #[inline]
            fn dtan(self) -> Self {
                super::$m::tan(self)
            }
            #[inline]
            fn datan(self) -> Self {
                super::$m::atan(self)
            }
            #[inline]
            fn datan2(self, x: Self) -> Self {
                super::$m::atan2(self, x)
            }
            #[inline]
            fn dasin(self) -> Self {
                super::$m::asin(self)
            }
            #[inline]
            fn dacos(self) -> Self {
                super::$m::acos(self)
            }
            #[inline]
            fn dexp(self) -> Self {
                super::$m::exp(self)
            }
            #[inline]
            fn dexp2(self) -> Self {
                super::$m::exp2(self)
            }
            #[inline]
            fn dln(self) -> Self {
                super::$m::ln(self)
            }
            #[inline]
            fn dlog2(self) -> Self {
                super::$m::log2(self)
            }
            #[inline]
            fn dpow(self, y: Self) -> Self {
                super::$m::pow(self, y)
            }
            #[inline]
            fn dsqrt(self) -> Self {
                super::$m::sqrt(self)
            }
        }
    };
}

impl_dfloat!(f32, f32);
impl_dfloat!(f64, f64);

/// Deterministic sine.
#[inline]
pub fn sin<T: DFloat>(x: T) -> T {
    x.dsin()
}
/// Deterministic cosine.
#[inline]
pub fn cos<T: DFloat>(x: T) -> T {
    x.dcos()
}
/// Deterministic `(sin(x), cos(x))`, bit-identical to separate [`sin`] and [`cos`] calls.
#[inline]
pub fn sin_cos<T: DFloat>(x: T) -> (T, T) {
    x.dsin_cos()
}
/// Deterministic tangent.
#[inline]
pub fn tan<T: DFloat>(x: T) -> T {
    x.dtan()
}
/// Deterministic arctangent, result in `[-pi/2, pi/2]`.
#[inline]
pub fn atan<T: DFloat>(x: T) -> T {
    x.datan()
}
/// Deterministic four-quadrant arctangent of `y / x`, result in `[-pi, pi]`.
#[inline]
pub fn atan2<T: DFloat>(y: T, x: T) -> T {
    y.datan2(x)
}
/// Deterministic arcsine, result in `[-pi/2, pi/2]`, NaN outside `[-1, 1]`.
#[inline]
pub fn asin<T: DFloat>(x: T) -> T {
    x.dasin()
}
/// Deterministic arccosine, result in `[0, pi]`, NaN outside `[-1, 1]`.
#[inline]
pub fn acos<T: DFloat>(x: T) -> T {
    x.dacos()
}
/// Deterministic `e^x`.
#[inline]
pub fn exp<T: DFloat>(x: T) -> T {
    x.dexp()
}
/// Deterministic `2^x` (exact for integer `x` whose result is representable).
#[inline]
pub fn exp2<T: DFloat>(x: T) -> T {
    x.dexp2()
}
/// Deterministic natural logarithm.
#[inline]
pub fn ln<T: DFloat>(x: T) -> T {
    x.dln()
}
/// Deterministic base-2 logarithm (exact for exact powers of two).
#[inline]
pub fn log2<T: DFloat>(x: T) -> T {
    x.dlog2()
}
/// Deterministic `x^y` with C99 Annex F special cases.
#[inline]
pub fn pow<T: DFloat>(x: T, y: T) -> T {
    x.dpow(y)
}
/// Correctly rounded square root (delegates to the IEEE-754 hardware instruction), canonical NaN.
#[inline]
pub fn sqrt<T: DFloat>(x: T) -> T {
    x.dsqrt()
}
