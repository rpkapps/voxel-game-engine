//! Deterministic transcendental functions for `f32` and `f64`.
//!
//! `std`'s `f64::sin`, `f32::exp`, `powf`, ... call the platform's libm (or LLVM intrinsics that
//! may be constant-folded at compile time), so their results can differ between operating
//! systems, libm versions and optimization levels. The functions here use only `+ - * /`,
//! `sqrt` and integer bit manipulation (no libm, no `mul_add`), so they return bit-identical
//! results on every conforming platform and build.
//!
//! # API
//!
//! * [`f64`](mod@self::f64): `sin cos sin_cos tan atan atan2 asin acos exp exp2 ln log2 pow sqrt`
//!   for `f64`.
//! * [`f32`](mod@self::f32): the same set for `f32` (evaluated through the `f64` code, see below).
//! * Generic free functions [`sin`], [`atan2`], ... and the sealed trait [`DFloat`]
//!   (`x.dsin()`, ...) that dispatch to the two modules.
//!
//! # Accuracy (measured, see `crates/vx-core/README.md` for the commands)
//!
//! | | max error vs. reference | where |
//! |---|---|---|
//! | `f64` sin cos tan atan asin acos atan2 exp exp2 ln log2 pow | **≤ 1 ulp** vs glibc 2.39 | 400 000 random samples for each of 56 function/domain pairs, plus special values |
//! | `f64` sin cos tan | ≤ 1 ulp vs exact; 899 of 921 correctly rounded | exact rational arithmetic in Python (optional test) |
//! | `f64` sqrt | correctly rounded (hardware IEEE `squareRoot`) | — |
//! | `f32` sin cos tan atan asin acos exp exp2 ln log2 sqrt | **≤ 0.5 ulp** vs glibc `f64`, identical to `(glibc f64 result) as f32` | **all 2^32 inputs** (ignored test `exhaustive_f32_unary`) |
//! | `f32` atan2 pow | ≤ 0.5 ulp vs glibc `f64`, 0 differences from `(glibc f64) as f32` | 400 000 random samples for each of 15 function/domain pairs |
//!
//! The f32 target of the task (≤ 2 ulp) is therefore met with a wide margin. glibc is used as
//! the reference because it is accurate to < 1 ulp on all these functions; where it is not
//! (glibc 2.39 `cos`/`tan` at the Kahan–McDonald argument `6381956970095103 · 2^797` are off by
//! ~8 ulp), the dmath result was checked against exact arithmetic instead (test
//! `known_glibc_inaccuracies`).
//!
//! Why `f32` is (almost always) correctly rounded: an `f64` result within 1 ulp(f64)
//! = 2^-29 ulp(f32) of the exact value rounds to an `f32` within 0.5 + 2^-29 ulp, and to the
//! correctly rounded `f32` unless the exact value lies within 2^-29 ulp(f32) of a rounding
//! midpoint. The 1-ulp `f64` bound is measured, not proven, so this is an expectation that the
//! exhaustive test confirms for the unary functions.
//!
//! # Domain
//!
//! No input range is excluded: every finite value, ±0, ±∞ and NaN is in the domain, and the
//! sweeps above sample every range. The bounds are verified on **every** input only for the
//! `f32` unary functions (exhaustive test); for the `f64` functions and `f32` `atan2`/`pow` they
//! are measured on samples, so a rare input with a larger error is not excluded. In particular
//! sin/cos/tan are accurate for huge arguments up to `f64::MAX`: arguments with
//! `|x| ≥ 2^20·π/2` are reduced modulo π/2 by an integer Payne–Hanek reduction with a
//! 192-bit window of 2/π (reduced argument correct to at least 66 bits relative, including the
//! worst case over all doubles, which is near 2^-61 rad; see `f64::rem_pio2_large`); smaller
//! arguments use FDLIBM's three-step Cody–Waite reduction (up to 151 bits of π/2). Special
//! values follow C99 Annex F (`pow(1, NaN) == 1`, `pow(NaN, 0) == 1`, `atan2(±0, -0) == ±π`,
//! `exp(-inf) == 0`, ...); results that are ±0, ±∞ or NaN match std exactly (tested), except
//! that NaN results are canonical (below) and signalling NaNs are not distinguished from quiet
//! ones.
//!
//! # Determinism conditions
//!
//! Results are bit-identical on any target where `f64` arithmetic is IEEE-754 binary64 with
//! round-to-nearest-even, without extended intermediate precision, and without flush-to-zero /
//! denormals-are-zero modes. By IEEE-754 and Rust semantics this is the case on the mainstream
//! 64-bit targets (x86-64 with SSE2, AArch64, RISC-V 64, wasm32); Rust never contracts
//! `a * b + c` into a fused multiply-add on its own. It is **not** the case on 32-bit x86
//! targets without SSE2 (x87 double rounding) or if foreign code enables FTZ/DAZ in the
//! floating-point control register. Only x86-64 Linux was tested: the golden bit-pattern tests
//! (`golden_vectors`) pass in debug and release builds and with `-C target-cpu=native` on an
//! AVX-512/FMA machine (objdump found no FMA instruction in that test binary).
//!
//! NaN results are the canonical quiet NaNs (`f64::NAN` = `0x7FF8_0000_0000_0000`,
//! `f32::NAN` = `0x7FC0_0000`), decided by explicit checks on the inputs or results rather than
//! by NaN propagation through arithmetic. Rust does not guarantee NaN bit patterns produced by
//! arithmetic; the canonicalization is verified by tests (including NaN inputs with sign and
//! payload bits) in debug and release builds. `sqrt` decides the NaN case from the input bits
//! because LLVM was observed to fold a NaN check placed on the result.
//!
//! # Method
//!
//! The `f64` algorithms and polynomial coefficients are FDLIBM 5.3's (via the musl port; licence
//! notice in [`f64`](mod@self::f64)), with two changes: the huge-argument trig reduction is
//! new (above), and `pow`'s `|y| > 2^31`, `x ≈ 1` path computes `log2(x)` with an exact
//! two-product instead of FDLIBM's `ivln2_h * t`, which is inexact because `ivln2_h` has 24
//! significant bits, not the 21 the algorithm needs (measured: 448 ulp before, ≤ 1 ulp after).
//! Every `f32` function widens its arguments to `f64` (exact), evaluates the `f64` algorithm
//! and rounds once.
//!
//! # Performance
//!
//! Not benchmarked here. The `f32` functions cost about as much as the `f64` ones (they are the
//! `f64` ones plus two conversions); there is no SIMD version. An informal timing helper is
//! available: `cargo test -p vx-core --release -- --ignored --nocapture timing_dmath`.

mod api;
pub mod f32;
pub mod f64;
#[cfg(test)]
mod tests;

pub use api::{DFloat, acos, asin, atan, atan2, cos, exp, exp2, ln, log2, pow, sin, sin_cos, sqrt, tan};
