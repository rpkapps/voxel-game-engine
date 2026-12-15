//! Conversions between stored samples and floating point.
//!
//! # Scaling
//!
//! Integer samples map to floats by dividing by `2^(container_bits - 1)`:
//!
//! | format | float value                    | range               |
//! |--------|--------------------------------|---------------------|
//! | `U8`   | `(v - 128) / 128`              | `-1.0 ..= 127/128`  |
//! | `I16`  | `v / 32768`                    | `-1.0 ..= 32767/32768` |
//! | `I24`  | `v / 8388608`                  | `-1.0 ..= (2^23-1)/2^23` |
//! | `I32`  | `v / 2147483648`               | `-1.0 ..= (2^31-1)/2^31` |
//!
//! This is the common "divide by 2^(n-1)" convention: `-1.0` is representable, `+1.0` is not
//! (it clips to the largest code), and zero maps to zero exactly. Because scaling uses the
//! container size, samples with fewer valid bits (stored left-justified) need no special case.
//!
//! [`to_f64`] is exact for every format. [`to_f32`] is exact for `U8`, `I16`, `I24` and `F32`;
//! `I32` values with more than 24 significant bits and `F64` values round to the nearest `f32`
//! (`F64` values beyond the `f32` range become infinite).
//!
//! # Quantization
//!
//! [`quantize`] converts floats to a stored format. For an integer target with `valid_bits = b`
//! (at most the container size `c`) each sample `x` becomes
//!
//! ```text
//! q = round(x * 2^(b-1) + d)       // d = 0, or TPDF dither in (-1, 1) LSB
//! q = clamp(q, -2^(b-1), 2^(b-1) - 1)
//! stored = q << (c - b)            // left-justified; U8 then adds 128
//! ```
//!
//! computed in `f64` (exact for every `f32` input), rounding to nearest with ties away from
//! zero. Values that clamp, including infinities, are counted in [`QuantizeStats::clipped`]; NaN
//! becomes 0 (no dither) and is counted in [`QuantizeStats::nan`]. Float targets copy (`F32`)
//! or widen exactly (`F64`) with no dither, clipping or NaN handling.
//!
//! TPDF dither is the difference of two independent uniform values in `[0, 1)` LSB, giving a
//! triangular distribution on `(-1, 1)` LSB with variance 1/6 LSB^2. It is deterministic: the
//! `n`-th sample (in interleaved order) uses the `n`-th output of a SplitMix64 generator
//! started from the seed, the high 32 bits as the first uniform and the low 32 bits as the
//! second, each divided by 2^32. The same seed and input give the same output on every
//! platform.

use crate::{Error, SampleFormat, Samples};

/// Dither applied by [`quantize`] to integer targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Dither {
    /// Plain rounding.
    #[default]
    None,
    /// Triangular-PDF dither of +-1 LSB from a seeded SplitMix64 generator (see the module
    /// documentation for the exact sequence).
    Tpdf {
        /// Generator seed.
        seed: u64,
    },
}

/// Counts reported by [`quantize`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct QuantizeStats {
    /// Samples that were outside the representable range after scaling (and dither) and were
    /// clamped to the minimum or maximum code. Includes infinities.
    pub clipped: usize,
    /// NaN inputs, written as 0.
    pub nan: usize,
}

/// Converts samples to `f32` with the scaling in the module documentation.
pub fn to_f32(samples: &Samples) -> Vec<f32> {
    match samples {
        Samples::U8(v) => v.iter().map(|&s| (f32::from(s) - 128.0) / 128.0).collect(),
        Samples::I16(v) => v.iter().map(|&s| f32::from(s) / 32768.0).collect(),
        // |s| < 2^23 fits the f32 significand exactly; the division is by a power of two.
        Samples::I24(v) => v.iter().map(|&s| s as f32 / 8_388_608.0).collect(),
        Samples::I32(v) => v.iter().map(|&s| (f64::from(s) / 2_147_483_648.0) as f32).collect(),
        Samples::F32(v) => v.clone(),
        Samples::F64(v) => v.iter().map(|&s| s as f32).collect(),
    }
}

/// Converts samples to `f64` with the scaling in the module documentation (exact).
pub fn to_f64(samples: &Samples) -> Vec<f64> {
    match samples {
        Samples::U8(v) => v.iter().map(|&s| (f64::from(s) - 128.0) / 128.0).collect(),
        Samples::I16(v) => v.iter().map(|&s| f64::from(s) / 32768.0).collect(),
        Samples::I24(v) => v.iter().map(|&s| f64::from(s) / 8_388_608.0).collect(),
        Samples::I32(v) => v.iter().map(|&s| f64::from(s) / 2_147_483_648.0).collect(),
        Samples::F32(v) => v.iter().map(|&s| f64::from(s)).collect(),
        Samples::F64(v) => v.clone(),
    }
}

/// SplitMix64 (Steele, Lea, Flood 2014), used for reproducible dither.
#[derive(Debug, Clone)]
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Triangular value in (-1, 1).
    fn tpdf(&mut self) -> f64 {
        let r = self.next();
        let a = (r >> 32) as f64 / 4_294_967_296.0;
        let b = (r & 0xFFFF_FFFF) as f64 / 4_294_967_296.0;
        a - b
    }
}

/// Converts floats to `format`, quantizing integer targets to `valid_bits` significant bits.
///
/// `valid_bits` must be in `1..=format.bits()` for integer targets and equal to
/// `format.bits()` for float targets; otherwise [`Error::InvalidInput`]. See the module
/// documentation for the exact arithmetic. Pass the same `valid_bits` to [`crate::Wav`] so
/// the header records it.
pub fn quantize(
    data: &[f32],
    format: SampleFormat,
    valid_bits: u16,
    dither: Dither,
) -> Result<(Samples, QuantizeStats), Error> {
    let container = format.bits();
    if format.is_float() {
        if valid_bits != container {
            return Err(Error::InvalidInput(
                "float targets need valid_bits equal to the container size".into(),
            ));
        }
        let samples = match format {
            SampleFormat::F32 => Samples::F32(data.to_vec()),
            _ => Samples::F64(data.iter().map(|&x| f64::from(x)).collect()),
        };
        return Ok((samples, QuantizeStats::default()));
    }
    if valid_bits == 0 || valid_bits > container {
        return Err(Error::InvalidInput(format!("valid_bits {valid_bits} not in 1..={container}")));
    }
    let shift = u32::from(container - valid_bits);
    let scale = f64::from(1u32 << (valid_bits - 1));
    let max = (1i64 << (valid_bits - 1)) - 1;
    let min = -(1i64 << (valid_bits - 1));
    let mut rng = match dither {
        Dither::None => None,
        Dither::Tpdf { seed } => Some(SplitMix64(seed)),
    };
    let mut stats = QuantizeStats::default();
    let mut q = |x: f32| -> i64 {
        if x.is_nan() {
            stats.nan += 1;
            if let Some(r) = rng.as_mut() {
                r.next(); // keep the sequence aligned with sample indices
            }
            return 0;
        }
        let d = rng.as_mut().map_or(0.0, SplitMix64::tpdf);
        let v = (f64::from(x) * scale + d).round();
        if v > max as f64 {
            stats.clipped += 1;
            max << shift
        } else if v < min as f64 {
            stats.clipped += 1;
            min << shift
        } else {
            (v as i64) << shift
        }
    };
    let samples = match format {
        SampleFormat::U8 => Samples::U8(data.iter().map(|&x| (q(x) + 128) as u8).collect()),
        SampleFormat::I16 => Samples::I16(data.iter().map(|&x| q(x) as i16).collect()),
        SampleFormat::I24 | SampleFormat::I32 => {
            let v: Vec<i32> = data.iter().map(|&x| q(x) as i32).collect();
            if format == SampleFormat::I24 { Samples::I24(v) } else { Samples::I32(v) }
        }
        SampleFormat::F32 | SampleFormat::F64 => unreachable!("float targets handled above"),
    };
    Ok((samples, stats))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix_reference_values() {
        // First outputs for seed 0 of the reference algorithm (splitmix64.c, Vigna), computed
        // independently with Python integer arithmetic.
        let mut r = SplitMix64(0);
        assert_eq!(r.next(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(r.next(), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(r.next(), 0x06C4_5D18_8009_454F);
    }

    #[test]
    fn integer_to_float_scaling() {
        assert_eq!(to_f32(&Samples::U8(vec![0, 128, 255])), vec![-1.0, 0.0, 127.0 / 128.0]);
        assert_eq!(
            to_f32(&Samples::I16(vec![-32768, 0, 16384, 32767])),
            vec![-1.0, 0.0, 0.5, 32767.0 / 32768.0]
        );
        assert_eq!(
            to_f64(&Samples::I24(vec![-(1 << 23), 1, (1 << 23) - 1])),
            vec![-1.0, 1.0 / 8_388_608.0, ((1 << 23) - 1) as f64 / 8_388_608.0]
        );
        assert_eq!(
            to_f64(&Samples::I32(vec![i32::MIN, i32::MAX])),
            vec![-1.0, f64::from(i32::MAX) / 2_147_483_648.0]
        );
    }

    #[test]
    fn quantize_inverts_scaling_exactly() {
        // Every 8- and 16-bit code, and a sweep of 24-bit codes, survive int -> f32 -> int.
        let u8s: Vec<u8> = (0..=255).collect();
        let (s, st) =
            quantize(&to_f32(&Samples::U8(u8s.clone())), SampleFormat::U8, 8, Dither::None).unwrap();
        assert_eq!(s, Samples::U8(u8s));
        assert_eq!(st, QuantizeStats::default());
        let i16s: Vec<i16> = (i16::MIN..=i16::MAX).collect();
        let (s, _) =
            quantize(&to_f32(&Samples::I16(i16s.clone())), SampleFormat::I16, 16, Dither::None).unwrap();
        assert_eq!(s, Samples::I16(i16s));
        let i24s: Vec<i32> = (-(1 << 23)..(1 << 23)).step_by(97).chain([(1 << 23) - 1]).collect();
        let (s, _) =
            quantize(&to_f32(&Samples::I24(i24s.clone())), SampleFormat::I24, 24, Dither::None).unwrap();
        assert_eq!(s, Samples::I24(i24s));
        // i32 codes that are exact in f32.
        let i32s: Vec<i32> = vec![i32::MIN, -(1 << 30), -256, 0, 256, 1 << 30, i32::MAX - 127];
        let (s, _) =
            quantize(&to_f32(&Samples::I32(i32s.clone())), SampleFormat::I32, 32, Dither::None).unwrap();
        assert_eq!(s, Samples::I32(i32s));
    }

    #[test]
    fn rounding_and_clipping() {
        let x = [
            0.5 / 32768.0,
            -0.5 / 32768.0,
            1.4 / 32768.0,
            1.0,
            -1.0,
            2.0,
            -2.0,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        let (s, st) = quantize(&x, SampleFormat::I16, 16, Dither::None).unwrap();
        assert_eq!(s, Samples::I16(vec![1, -1, 1, 32767, -32768, 32767, -32768, 32767, -32768]));
        // +1.0 (32768), 2.0, -2.0, +inf, -inf clip; -1.0 is exactly representable.
        assert_eq!(st, QuantizeStats { clipped: 5, nan: 0 });
        let (s, st) = quantize(&[f32::NAN, 0.25], SampleFormat::U8, 8, Dither::None).unwrap();
        assert_eq!(s, Samples::U8(vec![128, 160]));
        assert_eq!(st, QuantizeStats { clipped: 0, nan: 1 });
        let (s, st) = quantize(&[1.0, -1.0, 0.75], SampleFormat::I32, 32, Dither::None).unwrap();
        assert_eq!(s, Samples::I32(vec![i32::MAX, i32::MIN, 3 << 29]));
        assert_eq!(st.clipped, 1);
    }

    #[test]
    fn valid_bits_left_justify() {
        // 20 valid bits in a 24-bit container: steps of 16 codes.
        let (s, _) =
            quantize(&[0.5, -1.0, 1.0, 1.0 / 524_288.0], SampleFormat::I24, 20, Dither::None).unwrap();
        assert_eq!(s, Samples::I24(vec![1 << 22, -(1 << 23), ((1 << 19) - 1) << 4, 1 << 4]));
        // Scaling back by the container size recovers the value.
        assert_eq!(to_f32(&s)[0], 0.5);
        // 4 valid bits in U8: codes are multiples of 16 around 128.
        let (s, _) = quantize(&[0.0, 1.0, -1.0, 0.1], SampleFormat::U8, 4, Dither::None).unwrap();
        assert_eq!(s, Samples::U8(vec![128, 128 + 7 * 16, 0, 128 + 16]));
    }

    #[test]
    fn invalid_arguments() {
        assert!(quantize(&[0.0], SampleFormat::I16, 0, Dither::None).is_err());
        assert!(quantize(&[0.0], SampleFormat::I16, 17, Dither::None).is_err());
        assert!(quantize(&[0.0], SampleFormat::F32, 24, Dither::None).is_err());
        let (s, st) = quantize(&[f32::NAN, 3.0], SampleFormat::F64, 64, Dither::Tpdf { seed: 1 }).unwrap();
        match s {
            Samples::F64(v) => assert!(v[0].is_nan() && v[1] == 3.0),
            _ => panic!("wrong format"),
        }
        assert_eq!(st, QuantizeStats::default());
    }

    #[test]
    fn tpdf_dither_is_deterministic_and_triangular() {
        let n = 200_000;
        let x = vec![0.0f32; n];
        let (a, sa) = quantize(&x, SampleFormat::I16, 16, Dither::Tpdf { seed: 42 }).unwrap();
        let (b, _) = quantize(&x, SampleFormat::I16, 16, Dither::Tpdf { seed: 42 }).unwrap();
        let (c, _) = quantize(&x, SampleFormat::I16, 16, Dither::Tpdf { seed: 43 }).unwrap();
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(sa.clipped, 0);
        let Samples::I16(v) = a else { panic!() };
        // Rounding a triangular (-1, 1) value: P(+1) = P(-1) = 1/8, P(0) = 3/4.
        let count = |k: i16| v.iter().filter(|&&s| s == k).count() as f64 / n as f64;
        assert!(v.iter().all(|&s| (-1..=1).contains(&s)));
        assert!((count(0) - 0.75).abs() < 0.005, "P(0) = {}", count(0));
        assert!((count(1) - 0.125).abs() < 0.005, "P(1) = {}", count(1));
        assert!((count(-1) - 0.125).abs() < 0.005, "P(-1) = {}", count(-1));
    }

    #[test]
    fn tpdf_dither_is_unbiased_and_decorrelates() {
        // A constant at 0.3 LSB: plain rounding always gives 0; dithered output averages 0.3.
        let n = 400_000;
        let x = vec![0.3f32 / 32768.0; n];
        let (plain, _) = quantize(&x, SampleFormat::I16, 16, Dither::None).unwrap();
        assert_eq!(plain, Samples::I16(vec![0; n]));
        let (d, _) = quantize(&x, SampleFormat::I16, 16, Dither::Tpdf { seed: 7 }).unwrap();
        let Samples::I16(v) = d else { panic!() };
        let mean = v.iter().map(|&s| f64::from(s)).sum::<f64>() / n as f64;
        assert!((mean - 0.3).abs() < 0.005, "mean {mean}");
    }

    #[test]
    fn dither_sequence_matches_documentation() {
        // The n-th sample uses the n-th SplitMix64 output; NaN consumes one output too.
        let seed = 0x1234_5678_9ABC_DEF0;
        let x = [0.1f32, f32::NAN, -0.2, 0.7];
        let (s, st) = quantize(&x, SampleFormat::I16, 16, Dither::Tpdf { seed }).unwrap();
        let mut r = SplitMix64(seed);
        let expect: Vec<i16> = x
            .iter()
            .map(|&v| {
                let o = r.next();
                if v.is_nan() {
                    return 0;
                }
                let d = (o >> 32) as f64 / 4_294_967_296.0 - (o & 0xFFFF_FFFF) as f64 / 4_294_967_296.0;
                (f64::from(v) * 32768.0 + d).round() as i16
            })
            .collect();
        assert_eq!(s, Samples::I16(expect));
        assert_eq!(st.nan, 1);
    }

    #[test]
    fn dither_near_full_scale_clips_and_counts() {
        let x = vec![-1.0f32; 1000];
        let (s, st) = quantize(&x, SampleFormat::I16, 16, Dither::Tpdf { seed: 3 }).unwrap();
        let Samples::I16(v) = s else { panic!() };
        assert!(v.iter().all(|&s| s == -32768 || s == -32767));
        // Negative dither pushes below -32768 in about 1/8 of samples (rounding of the
        // triangular value to -1).
        assert!(st.clipped > 50 && st.clipped < 200, "clipped {}", st.clipped);
    }
}
