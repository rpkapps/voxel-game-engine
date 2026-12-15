//! Parallel calls from inside jobs, and from several external threads at once, never deadlock.

use std::sync::Arc;
use std::time::Duration;

use vx_jobs::{Chunking, JobConfig, JobSystem, Spin};

use crate::common::{TimedBarrier, busy, mix};

#[test]
fn three_levels_of_nesting() {
    for workers in 0..=4 {
        let jobs = JobSystem::new(workers);
        let a: Vec<u64> = (0..6).collect();
        let got = jobs.for_each_ordered_with(&a, Chunking::Len(1), |_, &x| {
            let b: Vec<u64> = (0..20).map(|y| x * 100 + y).collect();
            jobs.for_each_ordered(&b, |&y| {
                let c: Vec<u64> = (0..50).map(|z| y * 1000 + z).collect();
                jobs.map_reduce_ordered(&c, |&z| mix(z) % 1000, || 0, |p, q| p + q)
            })
        });
        let expected: Vec<Vec<u64>> = a
            .iter()
            .map(|&x| {
                (0..20).map(|y| (0..50).map(|z| mix((x * 100 + y) * 1000 + z) % 1000).sum::<u64>()).collect()
            })
            .collect();
        assert_eq!(got, expected, "workers {workers}");
    }
}

#[test]
fn nested_calls_are_helped_by_idle_workers() {
    // The outer call has a single chunk, so the outer caller holds it while the inner call's
    // chunks all wait at a barrier: it only completes if workers help the nested call.
    for workers in [1, 2, 4] {
        let jobs = JobSystem::new(workers);
        let parties = workers + 1;
        let outer = jobs.for_each_ordered(&[()], |_| {
            let barrier = TimedBarrier::new(parties);
            jobs.for_each_ordered_with(&vec![0u8; parties], Chunking::Len(1), |i, _| {
                barrier.wait(Duration::from_secs(30));
                i
            })
        });
        assert_eq!(outer[0], (0..parties).collect::<Vec<_>>());
    }
}

#[test]
fn deep_recursive_parallelism() {
    // Parallel recursive sum: every level splits in two with a nested call.
    fn psum(jobs: &JobSystem, v: &[u64]) -> u64 {
        if v.len() <= 64 {
            return v.iter().sum();
        }
        let (l, r) = v.split_at(v.len() / 2);
        let halves = [l, r];
        jobs.for_each_ordered_with(&halves, Chunking::Len(1), |_, h| psum(jobs, h)).iter().sum()
    }
    let data: Vec<u64> = (0..100_000).map(|i| mix(i) % 1000).collect();
    let expected: u64 = data.iter().sum();
    for workers in [0, 1, 3, 8] {
        let jobs = JobSystem::with_config(JobConfig::new(workers).with_spin(Spin::Iterations(100)));
        assert_eq!(psum(&jobs, &data), expected, "workers {workers}");
    }
}

#[test]
fn nested_mut_and_reduce() {
    let jobs = JobSystem::new(3);
    let mut rows: Vec<Vec<f32>> =
        (0..40).map(|r| (0..3000).map(|c| (r * c) as f32 * 0.5).collect()).collect();
    jobs.for_each_mut(&mut rows, |row| {
        jobs.for_each_mut(row, |x| *x += 1.0);
    });
    let sums =
        jobs.for_each_ordered(&rows, |row| jobs.map_reduce_ordered(row, |x| *x, || 0.0f32, |a, b| a + b));
    let inline = JobSystem::new(0);
    let expected =
        inline.for_each_ordered(&rows, |row| inline.map_reduce_ordered(row, |x| *x, || 0.0f32, |a, b| a + b));
    assert_eq!(
        sums.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        expected.iter().map(|s| s.to_bits()).collect::<Vec<_>>()
    );
}

#[test]
fn parallel_calls_from_background_jobs() {
    let jobs = Arc::new(JobSystem::new(3));
    let mut dues = Vec::new();
    for k in 0..8u64 {
        let jobs2 = Arc::clone(&jobs);
        dues.push(jobs.launch_fixed(k, move || {
            let items: Vec<u64> = (0..10_000).map(|i| i + k).collect();
            jobs2.map_reduce_ordered(&items, |x| *x, || 0, |a, b| a + b)
        }));
    }
    let bg = {
        let jobs2 = Arc::clone(&jobs);
        jobs.spawn_background(move || jobs2.for_each_ordered(&[1u32, 2, 3], |x| x * 10))
    };
    for (k, mut due) in dues.into_iter().enumerate() {
        let k = k as u64;
        assert_eq!(due.take_at(k), Some((0..10_000u64).map(|i| i + k).sum()));
    }
    assert_eq!(bg.wait(), vec![10, 20, 30]);
}

#[test]
fn concurrent_external_callers_share_one_pool() {
    let jobs = JobSystem::new(3);
    std::thread::scope(|s| {
        for t in 0..4u64 {
            let jobs = &jobs;
            s.spawn(move || {
                for round in 0..200u64 {
                    let n = (mix(t * 1000 + round) % 300) as usize;
                    let items: Vec<u64> = (0..n as u64).collect();
                    let doubled = jobs.for_each_ordered(&items, |&x| {
                        busy(x as usize, 20);
                        x * 2 + t
                    });
                    assert_eq!(doubled, items.iter().map(|x| x * 2 + t).collect::<Vec<_>>());
                    let sum = jobs.map_reduce_ordered(&items, |x| *x, || 0, |a, b| a + b);
                    assert_eq!(sum, items.iter().sum::<u64>());
                }
            });
        }
    });
}
