//! Fixed log2-bucket histogram.

use vx_json::{Map, Value};

/// Number of buckets: bucket 0 holds the value 0, bucket `k` (1..=64) holds `2^(k-1)..=2^k - 1`.
pub const BUCKETS: usize = 65;

/// A histogram of `u64` values (nanoseconds, bytes, counts, ...) with fixed power-of-two
/// buckets plus exact count, sum, minimum and maximum.
///
/// Recording is O(1) (one `leading_zeros`); merging is O(65). Bucket boundaries never change,
/// so histograms from different threads or runs merge exactly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Histogram {
    counts: [u64; BUCKETS],
    count: u64,
    sum: u128,
    min: u64,
    max: u64,
}

impl Default for Histogram {
    fn default() -> Histogram {
        Histogram::new()
    }
}

impl Histogram {
    /// An empty histogram.
    pub const fn new() -> Histogram {
        Histogram { counts: [0; BUCKETS], count: 0, sum: 0, min: u64::MAX, max: 0 }
    }

    /// The bucket that holds `value`.
    pub const fn bucket_index(value: u64) -> usize {
        (64 - value.leading_zeros()) as usize
    }

    /// The inclusive value range `(lo, hi)` of bucket `index` (`index < BUCKETS`).
    pub const fn bucket_range(index: usize) -> (u64, u64) {
        match index {
            0 => (0, 0),
            64 => (1 << 63, u64::MAX),
            i => (1 << (i - 1), (1 << i) - 1),
        }
    }

    /// Add one value.
    pub fn record(&mut self, value: u64) {
        self.counts[Self::bucket_index(value)] += 1;
        self.count += 1;
        self.sum += u128::from(value);
        self.min = self.min.min(value);
        self.max = self.max.max(value);
    }

    /// Add all values recorded in `other`.
    pub fn merge(&mut self, other: &Histogram) {
        for (a, b) in self.counts.iter_mut().zip(other.counts.iter()) {
            *a += b;
        }
        self.count += other.count;
        self.sum += other.sum;
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
    }

    /// Number of recorded values.
    pub const fn count(&self) -> u64 {
        self.count
    }

    /// Exact sum of recorded values.
    pub const fn sum(&self) -> u128 {
        self.sum
    }

    /// Smallest recorded value (`None` if empty).
    pub const fn min(&self) -> Option<u64> {
        if self.count == 0 { None } else { Some(self.min) }
    }

    /// Largest recorded value (`None` if empty).
    pub const fn max(&self) -> Option<u64> {
        if self.count == 0 { None } else { Some(self.max) }
    }

    /// Arithmetic mean (`None` if empty).
    pub fn mean(&self) -> Option<f64> {
        if self.count == 0 { None } else { Some(self.sum as f64 / self.count as f64) }
    }

    /// Per-bucket counts.
    pub const fn bucket_counts(&self) -> &[u64; BUCKETS] {
        &self.counts
    }

    /// An upper bound for the `q`-quantile (`0 <= q <= 1`): the smallest bucket upper limit (or
    /// the maximum, if smaller) such that at least `ceil(q * count)` values (at least one) are at
    /// or below it. The true quantile lies in the same power-of-two bucket, so the bound is at
    /// most about twice the true value. `None` if empty.
    pub fn quantile_upper_bound(&self, q: f64) -> Option<u64> {
        if self.count == 0 {
            return None;
        }
        let q = if q.is_nan() { 1.0 } else { q.clamp(0.0, 1.0) };
        let rank = ((q * self.count as f64).ceil() as u64).clamp(1, self.count);
        let mut seen = 0;
        for (i, &c) in self.counts.iter().enumerate() {
            seen += c;
            if seen >= rank {
                return Some(Self::bucket_range(i).1.min(self.max));
            }
        }
        Some(self.max)
    }

    /// JSON form: `{"count", "sum", "min", "max", "mean", "buckets": [{"lo", "hi", "count"}]}`.
    /// Only non-empty buckets are listed, in increasing order. `min`, `max` and `mean` are `null`
    /// when empty. `sum` is an integer when it fits in `u64`, otherwise the nearest float.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("count", Value::from(self.count));
        let sum = match u64::try_from(self.sum) {
            Ok(s) => Value::from(s),
            Err(_) => Value::from(self.sum as f64),
        };
        m.insert("sum", sum);
        m.insert("min", Value::from(self.min()));
        m.insert("max", Value::from(self.max()));
        m.insert("mean", Value::from(self.mean()));
        let buckets = self
            .counts
            .iter()
            .enumerate()
            .filter(|(_, c)| **c > 0)
            .map(|(i, &c)| {
                let (lo, hi) = Self::bucket_range(i);
                let mut b = Map::new();
                b.insert("lo", Value::from(lo));
                b.insert("hi", Value::from(hi));
                b.insert("count", Value::from(c));
                Value::Object(b)
            })
            .collect();
        m.insert("buckets", buckets);
        Value::Object(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_partition_the_u64_range() {
        assert_eq!(Histogram::bucket_index(0), 0);
        assert_eq!(Histogram::bucket_index(1), 1);
        assert_eq!(Histogram::bucket_index(2), 2);
        assert_eq!(Histogram::bucket_index(3), 2);
        assert_eq!(Histogram::bucket_index(4), 3);
        assert_eq!(Histogram::bucket_index(u64::MAX), 64);
        let mut next = 0u64;
        for i in 0..BUCKETS {
            let (lo, hi) = Histogram::bucket_range(i);
            assert_eq!(lo, next);
            assert!(hi >= lo);
            assert_eq!(Histogram::bucket_index(lo), i);
            assert_eq!(Histogram::bucket_index(hi), i);
            next = hi.wrapping_add(1);
        }
        assert_eq!(next, 0, "the last bucket ends at u64::MAX");
    }

    #[test]
    fn statistics_are_exact() {
        let mut h = Histogram::new();
        assert_eq!((h.min(), h.max(), h.mean(), h.quantile_upper_bound(0.5)), (None, None, None, None));
        for v in [5, 0, 1000, u64::MAX] {
            h.record(v);
        }
        assert_eq!(h.count(), 4);
        assert_eq!(h.sum(), 1005 + u128::from(u64::MAX));
        assert_eq!((h.min(), h.max()), (Some(0), Some(u64::MAX)));
        let json = h.to_json();
        assert_eq!(json.get("count"), Some(&Value::from(4)));
        assert!(json.get("sum").and_then(Value::as_number).is_some_and(|n| n.is_float()));
        assert_eq!(json.get("buckets").and_then(Value::as_array).map(Vec::len), Some(4));
    }

    #[test]
    fn quantile_bounds_against_sorted_reference() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        for round in 0..200 {
            let mut h = Histogram::new();
            let mut values = Vec::new();
            for _ in 0..1 + round * 7 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                let v = state >> (state % 64);
                h.record(v);
                values.push(v);
            }
            values.sort_unstable();
            for q in [0.0, 0.01, 0.25, 0.5, 0.9, 0.99, 1.0] {
                let rank = ((q * values.len() as f64).ceil() as usize).clamp(1, values.len());
                let truth = values[rank - 1];
                let bound = h.quantile_upper_bound(q).unwrap();
                assert!(bound >= truth, "q {q}: bound {bound} < true {truth}");
                assert_eq!(Histogram::bucket_index(bound), Histogram::bucket_index(truth), "same bucket");
            }
            assert_eq!(h.quantile_upper_bound(1.0), values.last().copied());
        }
    }

    #[test]
    fn merge_equals_recording_everything_in_one() {
        let (mut a, mut b, mut all) = (Histogram::new(), Histogram::new(), Histogram::new());
        for v in 0..1000u64 {
            let x = v * v * 31;
            if v % 3 == 0 {
                a.record(x)
            } else {
                b.record(x)
            }
            all.record(x);
        }
        a.merge(&b);
        assert_eq!(a, all);
        let mut empty = Histogram::new();
        empty.merge(&Histogram::new());
        assert_eq!(empty, Histogram::new());
    }
}
