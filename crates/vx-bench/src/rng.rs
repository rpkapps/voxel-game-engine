//! SplitMix64: the fixed-seed generator used by the bootstrap so that reported confidence
//! intervals are bit-reproducible (report 07 §6.3).
//!
//! Reference: Steele, Lea, Flood, "Fast splittable pseudorandom number generators", OOPSLA 2014;
//! the constants are those of `java.util.SplittableRandom` / Vigna's `splitmix64.c`.

/// SplitMix64 generator state.
#[derive(Clone, Debug)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// A generator seeded with `seed`.
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform integer in `[0, n)` without modulo bias (Lemire's multiply-and-reject,
    /// "Fast random integer generation in an interval", ACM TOMACS 2019).
    ///
    /// # Panics
    /// Panics if `n == 0`.
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "SplitMix64::below(0)");
        let mut m = u128::from(self.next_u64()) * u128::from(n);
        let mut low = m as u64;
        if low < n {
            let threshold = n.wrapping_neg() % n;
            while low < threshold {
                m = u128::from(self.next_u64()) * u128::from(n);
                low = m as u64;
            }
        }
        (m >> 64) as u64
    }

    /// Uniform index in `[0, n)` for slice indexing.
    pub fn index(&mut self, n: usize) -> usize {
        self.below(n as u64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_sequence_seed_0() {
        // Independently computed with a 6-line Python implementation of splitmix64.c
        // (arbitrary-precision ints masked to 64 bits); see README "Test coverage".
        let mut r = SplitMix64::new(0);
        assert_eq!(r.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(r.next_u64(), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(r.next_u64(), 0x06C4_5D18_8009_454F);
        assert_eq!(r.next_u64(), 0xF88B_B8A8_724C_81EC);
    }

    #[test]
    fn below_is_in_range_and_roughly_uniform() {
        let mut r = SplitMix64::new(42);
        let mut counts = [0u32; 7];
        for _ in 0..70_000 {
            let v = r.below(7);
            counts[v as usize] += 1;
        }
        // Expected 10_000 each; binomial sd ~ 93. Allow 6 sd.
        for c in counts {
            assert!((9_440..=10_560).contains(&c), "{counts:?}");
        }
        assert_eq!(SplitMix64::new(1).below(1), 0);
    }

    #[test]
    fn below_handles_huge_bounds() {
        let mut r = SplitMix64::new(7);
        let n = (1u64 << 63) + 12345;
        for _ in 0..1000 {
            assert!(r.below(n) < n);
        }
        for _ in 0..1000 {
            let _ = r.below(u64::MAX);
        }
    }
}
