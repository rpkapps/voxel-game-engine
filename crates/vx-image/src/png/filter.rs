//! PNG scanline filters (filter method 0): encoding, adaptive selection and decoding.
//!
//! Encoding filters read only original (unfiltered) bytes, so every filter is a data-parallel
//! loop that the compiler can vectorise. Decoding Sub, Average and Paeth carry a dependency on
//! the previous reconstructed pixel and run byte by byte.

use crate::Error;

/// One of the five PNG filter types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterType {
    /// No prediction.
    None = 0,
    /// Predict from the pixel to the left.
    Sub = 1,
    /// Predict from the pixel above.
    Up = 2,
    /// Predict from the mean of left and above.
    Average = 3,
    /// Paeth predictor (left, above or upper-left, whichever is closest to left + above -
    /// upper-left).
    Paeth = 4,
}

impl FilterType {
    /// All five filter types in code order.
    pub const ALL: [FilterType; 5] =
        [FilterType::None, FilterType::Sub, FilterType::Up, FilterType::Average, FilterType::Paeth];
}

/// How the encoder chooses a filter for each row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FilterStrategy {
    /// Per row, the filter whose output has the smallest sum of absolute values (bytes read as
    /// signed), ties going to the lower filter code. Indexed images and images with bit depth
    /// below 8 always use filter None, as the PNG specification recommends.
    #[default]
    Adaptive,
    /// The same filter for every row.
    Fixed(FilterType),
}

/// Paeth predictor (PNG specification 9.4).
#[inline(always)]
pub(crate) fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (ia, ib, ic) = (i16::from(a), i16::from(b), i16::from(c));
    let pa = (ib - ic).abs(); // |p - a| with p = a + b - c
    let pb = (ia - ic).abs(); // |p - b|
    let pc = (ia + ib - 2 * ic).abs(); // |p - c|
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Writes `filter(row)` into `out` (`out.len() == row.len() == prior.len()`).
pub(crate) fn apply(f: FilterType, row: &[u8], prior: &[u8], bpp: usize, out: &mut [u8]) {
    let n = row.len();
    debug_assert!(prior.len() == n && out.len() == n && bpp >= 1);
    let k = bpp.min(n);
    match f {
        FilterType::None => out.copy_from_slice(row),
        FilterType::Sub => {
            out[..k].copy_from_slice(&row[..k]);
            for ((o, &x), &a) in out[k..].iter_mut().zip(&row[k..]).zip(&row[..n - k]) {
                *o = x.wrapping_sub(a);
            }
        }
        FilterType::Up => {
            for ((o, &x), &b) in out.iter_mut().zip(row).zip(prior) {
                *o = x.wrapping_sub(b);
            }
        }
        FilterType::Average => {
            for i in 0..k {
                out[i] = row[i].wrapping_sub(prior[i] >> 1);
            }
            for (((o, &x), &a), &b) in out[k..].iter_mut().zip(&row[k..]).zip(&row[..n - k]).zip(&prior[k..])
            {
                *o = x.wrapping_sub(((u16::from(a) + u16::from(b)) >> 1) as u8);
            }
        }
        FilterType::Paeth => {
            for i in 0..k {
                out[i] = row[i].wrapping_sub(prior[i]);
            }
            for ((((o, &x), &a), &b), &c) in
                out[k..].iter_mut().zip(&row[k..]).zip(&row[..n - k]).zip(&prior[k..]).zip(&prior[..n - k])
            {
                *o = x.wrapping_sub(paeth(a, b, c));
            }
        }
    }
}

/// Sum of absolute values of the bytes read as `i8` (the adaptive-filter cost).
fn signed_abs_sum(v: &[u8]) -> u64 {
    // Per 2^16-byte chunk the u32 sum is at most 2^16 * 128 = 2^23.
    v.chunks(1 << 16)
        .map(|c| u64::from(c.iter().map(|&b| u32::from((b as i8).unsigned_abs())).sum::<u32>()))
        .sum()
}

/// Per-row filter selection with reusable scratch buffers.
pub(crate) struct RowFilter {
    strategy: FilterStrategy,
    bpp: usize,
    scratch: [Vec<u8>; 4],
}

impl RowFilter {
    pub(crate) fn new(strategy: FilterStrategy, bpp: usize) -> Self {
        RowFilter { strategy, bpp, scratch: Default::default() }
    }

    /// Appends the filter-type byte and the filtered row to `out`.
    pub(crate) fn filter_row(&mut self, row: &[u8], prior: &[u8], out: &mut Vec<u8>) {
        match self.strategy {
            FilterStrategy::Fixed(f) => {
                out.push(f as u8);
                let start = out.len();
                out.resize(start + row.len(), 0);
                apply(f, row, prior, self.bpp, &mut out[start..]);
            }
            FilterStrategy::Adaptive => {
                let mut best = (signed_abs_sum(row), FilterType::None);
                for (s, f) in self.scratch.iter_mut().zip(&FilterType::ALL[1..]) {
                    s.resize(row.len(), 0);
                    apply(*f, row, prior, self.bpp, s);
                    let cost = signed_abs_sum(s);
                    if cost < best.0 {
                        best = (cost, *f);
                    }
                }
                out.push(best.1 as u8);
                match best.1 {
                    FilterType::None => out.extend_from_slice(row),
                    f => out.extend_from_slice(&self.scratch[f as usize - 1]),
                }
            }
        }
    }
}

/// Reverses the filter of one row in place. `prior` is the previous reconstructed row of the
/// same pass (all zeros for the first row).
pub(crate) fn unfilter(ftype: u8, row: &mut [u8], prior: &[u8], bpp: usize) -> Result<(), Error> {
    let n = row.len();
    debug_assert!(prior.len() == n && bpp >= 1);
    let k = bpp.min(n);
    match ftype {
        0 => {}
        1 => {
            for i in k..n {
                row[i] = row[i].wrapping_add(row[i - bpp]);
            }
        }
        2 => {
            for (x, &b) in row.iter_mut().zip(prior) {
                *x = x.wrapping_add(b);
            }
        }
        3 => {
            for i in 0..k {
                row[i] = row[i].wrapping_add(prior[i] >> 1);
            }
            for i in k..n {
                let avg = ((u16::from(row[i - bpp]) + u16::from(prior[i])) >> 1) as u8;
                row[i] = row[i].wrapping_add(avg);
            }
        }
        4 => {
            for i in 0..k {
                row[i] = row[i].wrapping_add(prior[i]);
            }
            for i in k..n {
                let p = paeth(row[i - bpp], prior[i], prior[i - bpp]);
                row[i] = row[i].wrapping_add(p);
            }
        }
        _ => return Err(Error::Png("invalid filter type")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Paeth exactly as written in the specification.
    fn paeth_spec(a: u8, b: u8, c: u8) -> u8 {
        let p = i32::from(a) + i32::from(b) - i32::from(c);
        let pa = (p - i32::from(a)).abs();
        let pb = (p - i32::from(b)).abs();
        let pc = (p - i32::from(c)).abs();
        if pa <= pb && pa <= pc {
            a
        } else if pb <= pc {
            b
        } else {
            c
        }
    }

    #[test]
    fn paeth_matches_spec_exhaustively() {
        // All 2^24 inputs (the name promises exhaustive; a strided loop skipped two thirds).
        for a in 0..=255u8 {
            for b in 0..=255u8 {
                for c in 0..=255u8 {
                    assert_eq!(paeth(a, b, c), paeth_spec(a, b, c), "{a} {b} {c}");
                }
            }
        }
    }

    #[test]
    fn every_filter_round_trips() {
        let mut s = 77u64;
        let mut rnd = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            (s >> 40) as u8
        };
        for bpp in 1..=8usize {
            for n in [0usize, 1, 2, bpp, bpp + 1, 37, 100] {
                let row: Vec<u8> = (0..n).map(|_| rnd()).collect();
                let prior: Vec<u8> = (0..n).map(|_| rnd()).collect();
                for f in FilterType::ALL {
                    let mut out = vec![0u8; n];
                    apply(f, &row, &prior, bpp, &mut out);
                    unfilter(f as u8, &mut out, &prior, bpp).unwrap();
                    assert_eq!(out, row, "filter {f:?} bpp {bpp} n {n}");
                }
            }
        }
        assert!(unfilter(5, &mut [1, 2], &[0, 0], 1).is_err());
    }

    #[test]
    fn adaptive_picks_minimum_cost() {
        // A horizontal ramp: Sub gives all 1s (cost n), others are worse.
        let row: Vec<u8> = (0..64).collect();
        let prior = vec![0u8; 64];
        let mut f = RowFilter::new(FilterStrategy::Adaptive, 1);
        let mut out = Vec::new();
        f.filter_row(&row, &prior, &mut out);
        assert_eq!(out[0], FilterType::Sub as u8);
        // A row equal to the prior row: Up gives zeros.
        let row2: Vec<u8> = (0..64).map(|i| (i * 7) as u8).collect();
        out.clear();
        f.filter_row(&row2, &row2, &mut out);
        assert_eq!(out[0], FilterType::Up as u8);
        assert!(out[1..].iter().all(|&b| b == 0));
        // All zeros: every filter costs 0, the tie goes to None.
        out.clear();
        f.filter_row(&[0; 16], &[0; 16], &mut out);
        assert_eq!(out[0], 0);
    }
}
