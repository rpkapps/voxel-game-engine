//! Panics inside jobs propagate to the caller, deterministically, without leaks or deadlocks,
//! and the pool stays usable.

use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use vx_jobs::{Chunking, JobConfig, JobSystem, Spin};

use crate::common::{TimedBarrier, Tracked, busy, message};

fn configs() -> Vec<JobConfig> {
    let mut v: Vec<JobConfig> = (0..=4).map(JobConfig::new).collect();
    v.push(JobConfig::new(3).with_schedule_fuzz(Some(1)));
    v.push(JobConfig::new(0).with_schedule_fuzz(Some(2)));
    v.push(JobConfig::new(2).with_spin(Spin::None));
    v
}

/// Asserts the pool still works and every worker still takes part.
fn assert_usable(jobs: &JobSystem) {
    let items: Vec<u32> = (0..1000).collect();
    assert_eq!(jobs.for_each_ordered(&items, |x| x * 2)[999], 1998);
    let n = jobs.workers() + 1;
    let barrier = TimedBarrier::new(n);
    let _ = jobs
        .for_each_ordered_with(&vec![0u8; n], Chunking::Len(1), |_, _| barrier.wait(Duration::from_secs(30)));
}

#[test]
fn for_each_ordered_propagates_the_lowest_index_panic() {
    for config in configs() {
        let jobs = JobSystem::with_config(config.clone());
        let items: Vec<usize> = (0..1000).collect();
        for _ in 0..3 {
            let caught = panic::catch_unwind(AssertUnwindSafe(|| {
                jobs.for_each_ordered_with(&items, Chunking::Len(10), |i, _| {
                    busy(i, 300);
                    if i == 700 || i == 301 || i == 950 {
                        panic!("item {i}");
                    }
                    i
                })
            }));
            let payload = caught.expect_err("must panic");
            assert_eq!(message(&*payload), "item 301", "{config:?}");
        }
        assert_usable(&jobs);
    }
}

#[test]
fn results_are_dropped_exactly_once_after_a_panic() {
    for config in configs() {
        let live = Arc::new(AtomicUsize::new(0));
        let jobs = JobSystem::with_config(config);
        let items: Vec<usize> = (0..2000).collect();
        let caught = panic::catch_unwind(AssertUnwindSafe(|| {
            jobs.for_each_ordered_with(&items, Chunking::Len(7), |i, _| {
                let t = Tracked::new(i, &live);
                if i == 1234 {
                    panic!("boom");
                }
                t
            })
        }));
        assert!(caught.is_err());
        assert_eq!(live.load(Ordering::Relaxed), 0);
        assert_usable(&jobs);
    }
}

#[test]
fn non_string_payloads_survive() {
    let jobs = JobSystem::new(2);
    let caught = panic::catch_unwind(AssertUnwindSafe(|| {
        jobs.for_each_mut(&mut [0u8; 300], |_| panic::panic_any(42u32));
    }));
    assert_eq!(caught.unwrap_err().downcast_ref::<u32>(), Some(&42));
    assert_usable(&jobs);
}

#[test]
fn for_each_mut_and_map_reduce_propagate() {
    for config in configs() {
        let jobs = JobSystem::with_config(config.clone());
        let mut values = vec![0u32; 5000];
        let caught = panic::catch_unwind(AssertUnwindSafe(|| {
            jobs.for_each_mut_with(&mut values, Chunking::Len(16), |i, v| {
                assert!(i != 4000 && i != 2500, "mut {i}");
                *v = 1;
            })
        }));
        assert_eq!(message(&*caught.unwrap_err()), "mut 2500", "{config:?}");

        // Panicking map: lowest index wins, on both reduce paths (small and large inputs).
        for n in [100usize, 200_000] {
            let items: Vec<u64> = (0..n as u64).collect();
            let bad = [n as u64 / 2, n as u64 / 3];
            let caught = panic::catch_unwind(AssertUnwindSafe(|| {
                jobs.map_reduce_ordered(
                    &items,
                    |&x| {
                        assert!(!bad.contains(&x), "map {x}");
                        x
                    },
                    || 0,
                    |a, b| a + b,
                )
            }));
            assert_eq!(message(&*caught.unwrap_err()), format!("map {}", n / 3), "{config:?}, n {n}");
        }

        // Panicking combine: some panic propagates (which one is unspecified).
        let items: Vec<u64> = (0..50_000).collect();
        let caught = panic::catch_unwind(AssertUnwindSafe(|| {
            jobs.map_reduce_ordered(
                &items,
                |&x| x,
                || 0,
                |a, b| {
                    assert!(a + b < 1_000_000, "combine overflow");
                    a + b
                },
            )
        }));
        assert_eq!(message(&*caught.unwrap_err()), "combine overflow");
        assert_usable(&jobs);
    }
}

#[test]
fn nested_panic_propagates_through_both_levels() {
    for workers in [0, 1, 3] {
        let jobs = JobSystem::new(workers);
        let outer: Vec<usize> = (0..8).collect();
        let caught = panic::catch_unwind(AssertUnwindSafe(|| {
            jobs.for_each_ordered_with(&outer, Chunking::Len(1), |o, _| {
                let inner: Vec<usize> = (0..500).collect();
                jobs.for_each_ordered(&inner, |&i| {
                    assert!(!(o == 5 && i == 77), "inner {o}/{i}");
                    i
                })
                .len()
            })
        }));
        assert_eq!(message(&*caught.unwrap_err()), "inner 5/77");
        assert_usable(&jobs);
    }
}

#[test]
fn fixed_and_background_job_panics_surface_at_take() {
    for workers in [0, 1, 3] {
        let jobs = JobSystem::new(workers);
        let mut due = jobs.launch_fixed(10, || -> u32 { panic!("fixed job") });
        assert_eq!(due.take_at(9), None);
        let caught = panic::catch_unwind(AssertUnwindSafe(|| due.take_at(10)));
        assert_eq!(message(&*caught.unwrap_err()), "fixed job");
        assert!(due.is_taken());

        let bg = jobs.spawn_background(|| -> u32 { panic!("background job") });
        let caught = panic::catch_unwind(AssertUnwindSafe(|| bg.wait()));
        assert_eq!(message(&*caught.unwrap_err()), "background job");
        assert_usable(&jobs);
    }
}

#[test]
fn many_panics_do_not_wedge_the_pool() {
    let jobs = JobSystem::new(4);
    let items: Vec<usize> = (0..64).collect();
    for round in 0..300 {
        let caught = panic::catch_unwind(AssertUnwindSafe(|| {
            jobs.for_each_ordered_with(&items, Chunking::Len(1), |i, _| {
                assert!(i != round % 64, "round {round}");
            })
        }));
        assert_eq!(message(&*caught.unwrap_err()), format!("round {round}"));
    }
    assert_usable(&jobs);
}
