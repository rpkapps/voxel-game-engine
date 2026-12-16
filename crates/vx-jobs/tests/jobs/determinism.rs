//! Bit-identical reductions for any worker count, chunking, schedule and repetition.

use vx_jobs::{Chunking, JobConfig, JobSystem, REDUCE_BLOCK_LEN};

use crate::common::{mix, random_f32, reference_reduce};

const SUM_LEN: usize = 1 << 24;

fn add(a: f32, b: f32) -> f32 {
    a + b
}

#[test]
fn f32_sum_of_16m_elements_is_bit_identical_for_workers_0_to_8() {
    let data: Vec<f32> = (0..SUM_LEN as u64).map(|i| random_f32(1, i)).collect();
    let reference = reference_reduce(&data, &add).unwrap();

    // The data is order-sensitive: a naive left fold rounds differently. (If this ever held, the
    // comparisons below would not prove anything about the combine order.)
    let naive = data.iter().fold(0.0f32, |a, &b| a + b);
    assert_ne!(naive.to_bits(), reference.to_bits());

    // Accuracy: first-order error bound of the blocked pairwise scheme, with a 2x margin.
    let exact: f64 = data.iter().map(|&x| x as f64).sum();
    let abs_sum: f64 = data.iter().map(|&x| (x as f64).abs()).sum();
    let depth = (REDUCE_BLOCK_LEN - 1) as f64 + (SUM_LEN / REDUCE_BLOCK_LEN).ilog2() as f64;
    let bound = 2.0 * depth * (f32::EPSILON as f64 / 2.0) * abs_sum;
    assert!(
        (reference as f64 - exact).abs() <= bound,
        "error {} > bound {bound}",
        (reference as f64 - exact).abs()
    );

    let mut patterns = std::collections::BTreeSet::new();
    for workers in 0..=8 {
        let jobs = JobSystem::new(workers);
        for run in 0..3 {
            let sum = jobs.map_reduce_ordered(&data, |x| *x, || 0.0, add);
            patterns.insert(sum.to_bits());
            assert_eq!(sum.to_bits(), reference.to_bits(), "workers {workers}, run {run}");
        }
    }
    assert_eq!(patterns.len(), 1);

    // Chunking only changes the schedule.
    for workers in [0, 3] {
        let jobs = JobSystem::new(workers);
        for chunking in [
            Chunking::Len(1),
            Chunking::Len(REDUCE_BLOCK_LEN - 1),
            Chunking::Len(REDUCE_BLOCK_LEN),
            Chunking::Len(1000),
            Chunking::Len(1 << 20),
            Chunking::Len(usize::MAX),
        ] {
            let sum = jobs.map_reduce_ordered_with(&data, chunking, |_, x| *x, || 0.0, add);
            assert_eq!(sum.to_bits(), reference.to_bits(), "workers {workers}, {chunking:?}");
        }
    }

    // Schedule fuzzing (random chunk claim order) changes nothing either.
    for (workers, seed) in [(0, 1), (2, 2), (4, 3)] {
        let jobs = JobSystem::with_config(JobConfig::new(workers).with_schedule_fuzz(Some(seed)));
        let sum = jobs.map_reduce_ordered(&data, |x| *x, || 0.0, add);
        assert_eq!(sum.to_bits(), reference.to_bits(), "fuzz workers {workers}, seed {seed}");
    }
}

/// Item counts around block and group boundaries.
fn interesting_lengths() -> Vec<usize> {
    let b = REDUCE_BLOCK_LEN;
    let mut v = vec![0, 1, 2, 3, 7, b - 1, b, b + 1, 2 * b - 1, 2 * b, 2 * b + 1, 3 * b + 17, 1000];
    v.extend([4095, 4096, 4097, 20 * b + 3, 65535, 65536, 65537, 100_003, 1_000_003]);
    v
}

#[test]
fn non_associative_combine_matches_reference_shape() {
    // `a * K + b` is neither associative nor commutative: any deviation from the documented
    // shape or order changes the result.
    let combine = |a: u64, b: u64| a.wrapping_mul(0x0000_0100_0000_01B3).wrapping_add(b);
    let fuzzed = JobSystem::with_config(JobConfig::new(3).with_schedule_fuzz(Some(77)));
    for n in interesting_lengths() {
        let items: Vec<u64> = (0..n as u64).map(mix).collect();
        let expected = reference_reduce(&items, &combine).unwrap_or(12345);
        for workers in [0, 1, 2, 3, 4, 8] {
            let jobs = JobSystem::new(workers);
            for chunking in [Chunking::Auto, Chunking::Len(1), Chunking::Len(300), Chunking::Len(5000)] {
                let got = jobs.map_reduce_ordered_with(&items, chunking, |_, x| *x, || 12345, combine);
                assert_eq!(got, expected, "n {n}, workers {workers}, {chunking:?}");
            }
        }
        assert_eq!(fuzzed.map_reduce_ordered(&items, |x| *x, || 12345, combine), expected, "fuzzed n {n}");
    }
}

#[test]
fn concatenation_preserves_item_order() {
    // Associative but not commutative: the result must be the items in order.
    for n in [0usize, 1, 5, 300, 2000, 5000] {
        let items: Vec<u32> = (0..n as u32).collect();
        for workers in [0, 1, 3, 6] {
            let jobs = JobSystem::new(workers);
            let got = jobs.map_reduce_ordered(
                &items,
                |x| vec![*x],
                Vec::new,
                |mut a, b| {
                    a.extend(b);
                    a
                },
            );
            assert_eq!(got, items, "n {n}, workers {workers}");
        }
    }
}

#[test]
fn identity_is_used_only_for_empty_input() {
    let jobs = JobSystem::new(2);
    let empty: [f32; 0] = [];
    assert_eq!(jobs.map_reduce_ordered(&empty, |x| *x, || 99.0, add), 99.0);
    // -0.0 + 0.0 would be +0.0: a non-empty reduction must not mix the identity in.
    assert_eq!(jobs.map_reduce_ordered(&[-0.0f32], |x| *x, || 0.0, add).to_bits(), (-0.0f32).to_bits());
    let calls = std::sync::atomic::AtomicUsize::new(0);
    let _ = jobs.map_reduce_ordered(
        &[1u8; 1000],
        |x| *x as u32,
        || {
            calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            0
        },
        |a, b| a + b,
    );
    assert_eq!(calls.into_inner(), 0);
}

#[test]
fn map_receives_item_indices() {
    let items = vec![(); 70_000];
    for workers in [0, 3] {
        let jobs = JobSystem::new(workers);
        let sum = jobs.map_reduce_ordered_with(&items, Chunking::Auto, |i, _| i as u64, || 0, |a, b| a + b);
        assert_eq!(sum, 70_000 * 69_999 / 2);
    }
}

#[test]
fn f64_and_ordered_map_are_identical_across_worker_counts() {
    let data: Vec<f64> = (0..300_000u64).map(|i| random_f32(5, i) as f64 * 1e-3).collect();
    let expected_sum = reference_reduce(&data, &|a: f64, b: f64| a + b).unwrap();
    let expected_map: Vec<u64> = data.iter().map(|x| (x * 3.0).to_bits()).collect();
    for workers in 0..=8 {
        let jobs = JobSystem::new(workers);
        let s = jobs.map_reduce_ordered(&data, |x| *x, || 0.0, |a, b| a + b);
        assert_eq!(s.to_bits(), expected_sum.to_bits(), "workers {workers}");
        assert_eq!(jobs.for_each_ordered(&data, |x| (x * 3.0).to_bits()), expected_map);
    }
}

#[test]
fn combine_is_called_exactly_n_minus_1_times() {
    // Documented in the README: `n - 1` combines on both reduce paths, for any worker count and
    // chunking (one per block-fold step and one per tree node).
    use std::sync::atomic::{AtomicUsize, Ordering};
    for workers in [0, 1, 3, 8] {
        let jobs = JobSystem::new(workers);
        for n in interesting_lengths() {
            let items = vec![1u64; n];
            for chunking in [Chunking::Auto, Chunking::Len(1), Chunking::Len(5000)] {
                let calls = AtomicUsize::new(0);
                let sum = jobs.map_reduce_ordered_with(
                    &items,
                    chunking,
                    |_, x| *x,
                    || 0,
                    |a, b| {
                        calls.fetch_add(1, Ordering::Relaxed);
                        a + b
                    },
                );
                assert_eq!(sum, n as u64);
                assert_eq!(calls.into_inner(), n.saturating_sub(1), "workers {workers}, n {n}, {chunking:?}");
            }
        }
    }
}
