//! Small end-to-end tests of the real pool, sized to run under Miri (data-race detector, Stacked
//! Borrows, leak check) in minutes:
//! `cargo +nightly-2026-12-01 miri test -p vx-jobs --test jobs -- miri_smoke`.
//! They also run in the normal test suite. The `raw::` unit tests cover the protocol with a test
//! context; these cover the pool's worker threads publishing, helping, parking and shutting down
//! around it, with output writes and disjoint `&mut` chunks on several threads at once.

use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use vx_jobs::{Chunking, JobConfig, JobSystem, REDUCE_BLOCK_LEN, Spin};

use crate::common::{Tracked, message, reference_reduce};

/// Short spinning keeps Miri's interpreted busy-waiting cheap; `Spin::None` exercises parking.
fn pools() -> Vec<JobSystem> {
    vec![
        JobSystem::with_config(JobConfig::new(2).with_spin(Spin::Iterations(8))),
        JobSystem::with_config(JobConfig::new(3).with_spin(Spin::None).with_schedule_fuzz(Some(5))),
    ]
}

#[test]
fn ordered_map_mut_chunks_and_reduce() {
    for jobs in pools() {
        let items: Vec<u32> = (0..40).collect();
        let live = Arc::new(AtomicUsize::new(0));
        let out =
            jobs.for_each_ordered_with(&items, Chunking::Len(3), |i, &x| (Tracked::new(i, &live), x * 2));
        assert!(out.iter().enumerate().all(|(i, (t, x))| t.value == i && *x == 2 * i as u32));
        drop(out);
        assert_eq!(live.load(Ordering::Relaxed), 0);

        let mut values = vec![1u64; 37];
        jobs.for_each_mut_with(&mut values, Chunking::Len(4), |i, v| *v += i as u64);
        assert!(values.iter().enumerate().all(|(i, &v)| v == 1 + i as u64));
        jobs.for_each_chunk_mut(&mut values, 5, |start, chunk| {
            for (k, v) in chunk.iter_mut().enumerate() {
                *v = (start + k) as u64 * 10;
            }
        });
        assert!(values.iter().enumerate().all(|(i, &v)| v == 10 * i as u64));

        // Both reduce paths: two-phase (few blocks) and grouped (>= 4 blocks per thread).
        let combine = |a: u64, b: u64| a.wrapping_mul(31).wrapping_add(b);
        for n in [0usize, 5, 3 * REDUCE_BLOCK_LEN + 1, 16 * REDUCE_BLOCK_LEN + 3] {
            let items: Vec<u64> = (0..n as u64).collect();
            let expected = reference_reduce(&items, &combine).unwrap_or(7);
            let got = jobs.map_reduce_ordered_with(
                &items,
                Chunking::Len(REDUCE_BLOCK_LEN),
                |_, x| *x,
                || 7,
                combine,
            );
            assert_eq!(got, expected, "n {n}");
        }
    }
}

#[test]
fn nested_calls_and_panics() {
    for jobs in pools() {
        let outer: Vec<usize> = (0..4).collect();
        let got = jobs.for_each_ordered_with(&outer, Chunking::Len(1), |_, &o| {
            let inner: Vec<usize> = (0..6).collect();
            jobs.for_each_ordered_with(&inner, Chunking::Len(1), |_, &i| o * 10 + i).iter().sum::<usize>()
        });
        assert_eq!(got, vec![15, 75, 135, 195]);

        let live = Arc::new(AtomicUsize::new(0));
        let caught = panic::catch_unwind(AssertUnwindSafe(|| {
            jobs.for_each_ordered_with(&outer, Chunking::Len(1), |_, &o| {
                let inner: Vec<usize> = (0..6).collect();
                jobs.for_each_ordered_with(&inner, Chunking::Len(2), |_, &i| {
                    assert!(!(o >= 2 && i == 3), "inner {o}/{i}");
                    Tracked::new(i, &live)
                })
            })
        }));
        assert_eq!(message(&*caught.unwrap_err()), "inner 2/3");
        assert_eq!(live.load(Ordering::Relaxed), 0, "every produced value dropped exactly once");
        assert_eq!(jobs.for_each_ordered(&[1u8, 2], |x| x + 1), vec![2, 3]);
    }
}

#[test]
fn fixed_background_and_shutdown() {
    for jobs in pools() {
        let mut dues: Vec<_> = (0..6u64).map(|i| jobs.launch_fixed(i, move || vec![i; 3])).collect();
        let bg = jobs.spawn_background(|| String::from("bg"));
        let cancelled = jobs.spawn_background(|| 1u8);
        drop(cancelled);
        for (i, due) in dues.iter_mut().enumerate() {
            assert_eq!(due.take_at(i as u64), Some(vec![i as u64; 3]));
        }
        assert_eq!(bg.wait(), "bg");
        // Dropped while a background job may still be queued or running.
        let shared = Arc::new(AtomicUsize::new(0));
        let flag = Arc::clone(&shared);
        jobs.spawn_background(move || flag.fetch_add(1, Ordering::Relaxed)).detach();
        let mut late = jobs.launch_fixed(9, || 9u32);
        drop(jobs);
        assert_eq!(late.take_at(9), Some(9));
        assert!(shared.load(Ordering::Relaxed) <= 1);
    }
}
