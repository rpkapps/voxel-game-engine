//! Many tiny jobs, all spin settings (including immediate parking, which exercises the
//! sleep/wake paths hardest), concurrent callers, and mixed workloads.

use std::sync::atomic::{AtomicU64, Ordering};

use vx_jobs::{Chunking, JobConfig, JobSystem, Spin};

use crate::common::mix;

fn spins() -> [Spin; 3] {
    [Spin::None, Spin::Iterations(64), vx_jobs::DEFAULT_SPIN]
}

#[test]
fn many_tiny_calls() {
    for spin in spins() {
        for workers in [1, 2, 4, 8] {
            let jobs = JobSystem::with_config(JobConfig::new(workers).with_spin(spin));
            let mut check = 0u64;
            let mut expected = 0u64;
            for round in 0..3000u64 {
                let n = (mix(round) % 65) as usize;
                let items: Vec<u64> = (0..n as u64).map(|i| i + round).collect();
                let out = jobs.for_each_ordered_with(&items, Chunking::Len(1), |_, &x| x * 3);
                check = check.wrapping_mul(31).wrapping_add(out.iter().sum::<u64>());
                expected = expected.wrapping_mul(31).wrapping_add(items.iter().map(|x| x * 3).sum::<u64>());
            }
            assert_eq!(check, expected, "spin {spin:?}, workers {workers}");
        }
    }
}

#[test]
fn concurrent_callers_with_mixed_work() {
    for spin in spins() {
        let jobs = JobSystem::with_config(JobConfig::new(3).with_spin(spin));
        let total = AtomicU64::new(0);
        std::thread::scope(|s| {
            for t in 0..4u64 {
                let (jobs, total) = (&jobs, &total);
                s.spawn(move || {
                    for round in 0..300u64 {
                        let seed = mix(t << 32 | round);
                        let n = (seed % 200) as usize;
                        match seed % 4 {
                            0 => {
                                let items: Vec<u64> = (0..n as u64).collect();
                                let out = jobs.for_each_ordered(&items, |x| x + 1);
                                assert!(out.iter().enumerate().all(|(i, &x)| x == i as u64 + 1));
                            }
                            1 => {
                                let mut v = vec![1u64; n];
                                jobs.for_each_mut(&mut v, |x| *x *= 5);
                                assert!(v.iter().all(|&x| x == 5));
                            }
                            2 => {
                                let items: Vec<u64> = (0..n as u64).collect();
                                let sum = jobs.map_reduce_ordered(&items, |x| *x, || 0, |a, b| a + b);
                                assert_eq!(sum, (n as u64) * (n as u64).saturating_sub(1) / 2);
                            }
                            _ => {
                                let mut due = jobs.launch_fixed(round, move || seed);
                                if round % 3 == 0 {
                                    let nested = jobs.for_each_ordered(&[1u64, 2, 3], |&x| {
                                        jobs.map_reduce_ordered(&[x; 10], |y| *y, || 0, |a, b| a + b)
                                    });
                                    assert_eq!(nested, vec![10, 20, 30]);
                                }
                                assert_eq!(due.take_at(round), Some(seed));
                            }
                        }
                        total.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        assert_eq!(total.load(Ordering::Relaxed), 1200);
    }
}

#[test]
fn fuzzed_schedules_under_load() {
    for seed in 0..4u64 {
        let jobs = JobSystem::with_config(
            JobConfig::new(3).with_spin(Spin::Iterations(16)).with_schedule_fuzz(Some(seed)),
        );
        let items: Vec<f32> = (0..50_000u64).map(|i| (mix(i) % 10_000) as f32 * 1e-3 - 5.0).collect();
        let reference = JobSystem::new(0).map_reduce_ordered(&items, |x| *x, || 0.0f32, |a, b| a + b);
        for _ in 0..20 {
            let got = jobs.map_reduce_ordered(&items, |x| *x, || 0.0f32, |a, b| a + b);
            assert_eq!(got.to_bits(), reference.to_bits(), "seed {seed}");
        }
    }
}
