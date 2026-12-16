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

/// A panic payload whose destructor panics (`panic_any` accepts any `Send` value): with
/// `ExplodingPayload(0)` the destructor panics with a string, with `ExplodingPayload(k)` it panics
/// with `ExplodingPayload(k - 1)`.
struct ExplodingPayload(u32);

impl Drop for ExplodingPayload {
    fn drop(&mut self) {
        match self.0 {
            0 => panic!("payload destructor"),
            k => panic::panic_any(ExplodingPayload(k - 1)),
        }
    }
}

/// Runs `f` on a helper thread and fails (instead of hanging) if it does not return in time.
fn within<T: Send + 'static>(timeout: Duration, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(timeout).expect("call did not return: deadlock")
}

#[test]
fn panicking_payload_destructor_does_not_deadlock() {
    // Two chunks panic on different threads (the barrier guarantees it). Whichever is recorded
    // second, the higher-index payload loses and is dropped inside the claim loop of the thread
    // that recorded it; its destructor panics. That must neither strand the thread's claimed
    // chunks (the caller would wait forever) nor kill a worker, nor change the propagated panic.
    for workers in [1, 3] {
        let message_and_usable = within(Duration::from_secs(60), move || {
            let jobs = JobSystem::new(workers);
            let barrier = TimedBarrier::new(2);
            let caught = panic::catch_unwind(AssertUnwindSafe(|| {
                jobs.for_each_ordered_with(&[0u8, 1], Chunking::Len(1), |i, _| {
                    barrier.wait(Duration::from_secs(30));
                    if i == 0 {
                        panic!("chunk 0");
                    }
                    std::thread::sleep(Duration::from_millis(20));
                    panic::panic_any(ExplodingPayload(0))
                })
            }));
            let message = message(&*caught.expect_err("must panic"));
            assert_usable(&jobs);
            message
        });
        assert_eq!(message_and_usable, "chunk 0", "workers {workers}");
    }
}

#[test]
fn panicking_payload_destructor_inline_keeps_the_lowest_index_panic() {
    // Inline with a fuzzed claim order: when chunk 1 runs first, its payload is replaced by chunk
    // 0's and dropped. The propagated panic must still be chunk 0's (as in the parallel path).
    let jobs = JobSystem::with_config(JobConfig::new(0).with_schedule_fuzz(Some(3)));
    let mut chunk_1_ran_first = 0;
    for _ in 0..32 {
        let order = std::sync::Mutex::new(Vec::new());
        let caught = panic::catch_unwind(AssertUnwindSafe(|| {
            jobs.for_each_ordered_with(&[0u8, 1], Chunking::Len(1), |i, _| {
                order.lock().unwrap().push(i);
                if i == 0 {
                    panic!("chunk 0");
                }
                panic::panic_any(ExplodingPayload(0))
            })
        }));
        assert_eq!(message(&*caught.expect_err("must panic")), "chunk 0");
        if order.into_inner().unwrap()[0] == 1 {
            chunk_1_ran_first += 1;
        }
    }
    assert!(chunk_1_ran_first > 0, "the fuzzed order never ran chunk 1 first; the test proves nothing");
}

#[test]
fn panicking_payload_destructor_of_a_discarded_job_result_keeps_the_worker() {
    // A detached background job panics with an exploding payload: the worker holds the last
    // reference and drops the stored panic. That payload's destructor panics with a payload
    // whose destructor panics again.
    let jobs = JobSystem::with_config(JobConfig::new(1).with_background_threads(1));
    // Hold the only background-capable worker until the handles are detached, so the worker (not
    // this thread) drops the stored panics whatever the timing.
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let (started_tx, started) = std::sync::mpsc::channel::<()>();
    let mut held = jobs.launch_fixed(0, move || {
        started_tx.send(()).unwrap();
        gate.recv().unwrap();
    });
    started.recv().unwrap();
    for _ in 0..3 {
        jobs.spawn_background(|| panic::panic_any(ExplodingPayload(1))).detach();
    }
    release.send(()).unwrap();
    held.take_at(0).unwrap();
    let main = std::thread::current().id();
    let probe = jobs.spawn_background(|| std::thread::current().id());
    crate::common::eventually(Duration::from_secs(20), || probe.is_finished());
    assert_ne!(probe.wait(), main);
}
