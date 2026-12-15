//! Results in item order, each item exactly once, chunk boundaries, borrowing, drops.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use vx_jobs::{Chunking, JobConfig, JobSystem, Spin};

use crate::common::{TimedBarrier, Tracked, busy, eventually, mix};

const LENGTHS: [usize; 10] = [0, 1, 2, 63, 64, 65, 127, 128, 129, 5000];

#[test]
fn for_each_ordered_returns_results_in_item_order() {
    for workers in 0..=8 {
        let jobs = JobSystem::new(workers);
        for n in LENGTHS {
            let items: Vec<u64> = (0..n as u64).collect();
            let expected: Vec<u64> = items.iter().map(|&x| mix(x) ^ busy(x as usize, 0)).collect();
            for chunking in [Chunking::Auto, Chunking::Len(1), Chunking::Len(7), Chunking::Len(10_000)] {
                // Variable per-item cost scrambles which thread finishes first.
                let got = jobs.for_each_ordered_with(&items, chunking, |i, &x| {
                    assert_eq!(i as u64, x);
                    busy(i, 200);
                    mix(x) ^ busy(x as usize, 0)
                });
                assert_eq!(got, expected, "workers {workers}, n {n}, {chunking:?}");
            }
        }
    }
}

#[test]
fn every_item_is_visited_exactly_once() {
    for workers in [0, 1, 2, 4, 8] {
        let jobs = JobSystem::with_config(JobConfig::new(workers).with_schedule_fuzz(Some(workers as u64)));
        let n = 10_007;
        let hits: Vec<AtomicUsize> = (0..n).map(|_| AtomicUsize::new(0)).collect();
        let items: Vec<usize> = (0..n).collect();
        let _ = jobs.for_each_ordered(&items, |&i| hits[i].fetch_add(1, Ordering::Relaxed));
        assert!(hits.iter().all(|h| h.load(Ordering::Relaxed) == 1));

        let mut values = vec![0u32; n];
        jobs.for_each_mut(&mut values, |v| *v += 1);
        assert!(values.iter().all(|&v| v == 1));
        jobs.for_each_mut_with(&mut values, Chunking::Len(3), |i, v| *v += i as u32);
        assert!(values.iter().enumerate().all(|(i, &v)| v == 1 + i as u32));

        let mapped = jobs.map_indices(n, Chunking::Len(100), |i| i * 2);
        assert_eq!(mapped, (0..n).map(|i| i * 2).collect::<Vec<_>>());
    }
}

#[test]
fn chunk_boundaries_are_static() {
    for workers in [0, 3] {
        let jobs = JobSystem::new(workers);
        for (len, chunk_len) in [(0usize, 5usize), (1, 5), (10, 5), (11, 5), (11, 0), (100, 7), (100, 1000)] {
            let seen = Mutex::new(Vec::new());
            let mut items = vec![0u8; len];
            jobs.for_each_chunk_mut(&mut items, chunk_len, |start, chunk| {
                chunk.fill(1);
                seen.lock().unwrap().push((start, chunk.len()));
            });
            let mut seen = seen.into_inner().unwrap();
            seen.sort_unstable();
            let step = chunk_len.max(1);
            let expected: Vec<(usize, usize)> =
                (0..len).step_by(step).map(|s| (s, step.min(len - s))).collect();
            assert_eq!(seen, expected, "len {len}, chunk_len {chunk_len}");
            assert!(items.iter().all(|&x| x == 1));
        }
    }
}

#[test]
fn closures_borrow_from_the_callers_stack() {
    let jobs = JobSystem::new(3);
    let table: Vec<u32> = (0..1000).collect();
    let local_scale = 3u32;
    let idx: Vec<usize> = (0..1000).rev().collect();
    let got = jobs.for_each_ordered(&idx, |&i| table[i] * local_scale);
    assert_eq!(got[0], 999 * 3);
    assert_eq!(got[999], 0);
    // Mutable borrows of distinct items of a stack array.
    let mut grid = [[0u16; 16]; 64];
    jobs.for_each_mut_with(&mut grid, Chunking::Len(1), |row, cells| {
        for (c, cell) in cells.iter_mut().enumerate() {
            *cell = (row * 16 + c) as u16;
        }
    });
    assert_eq!(grid[63][15], 1023);
}

#[test]
fn owned_results_are_dropped_exactly_once() {
    let live = Arc::new(AtomicUsize::new(0));
    for workers in [0, 2, 5] {
        let jobs = JobSystem::new(workers);
        let items: Vec<usize> = (0..3000).collect();
        let out = jobs.for_each_ordered(&items, |&i| (Tracked::new(i, &live), format!("item {i}")));
        assert_eq!(live.load(Ordering::Relaxed), 3000);
        assert!(out.iter().enumerate().all(|(i, (t, s))| t.value == i && *s == format!("item {i}")));
        drop(out);
        assert_eq!(live.load(Ordering::Relaxed), 0);
    }
}

#[test]
fn zero_sized_results_and_items() {
    let jobs = JobSystem::new(2);
    let units = vec![(); 1000];
    let out: Vec<()> = jobs.for_each_ordered(&units, |_| ());
    assert_eq!(out.len(), 1000);
    let mut units = units;
    jobs.for_each_mut(&mut units, |_| ());
}

#[test]
fn caller_and_all_workers_run_concurrently() {
    // Every one of the workers + 1 single-item chunks waits until all of them are running, so
    // this only completes if the caller and every worker each took a chunk. The barrier panics
    // (instead of hanging) if that does not happen within the timeout.
    for spin in [Spin::None, Spin::Iterations(1000), vx_jobs::DEFAULT_SPIN] {
        for workers in [1, 2, 3, 4, 8] {
            let jobs = JobSystem::with_config(JobConfig::new(workers).with_spin(spin));
            for _ in 0..5 {
                let barrier = TimedBarrier::new(workers + 1);
                let items = vec![0u8; workers + 1];
                let threads = jobs.for_each_ordered_with(&items, Chunking::Len(1), |_, _| {
                    barrier.wait(Duration::from_secs(30));
                    std::thread::current().id()
                });
                let mut distinct = threads.clone();
                distinct.sort_by_key(|t| format!("{t:?}"));
                distinct.dedup();
                assert_eq!(distinct.len(), workers + 1, "spin {spin:?}, workers {workers}");
            }
            assert_eq!(jobs.stats().parallel_calls, 5);
            // A worker adds its chunk count after its last chunk completed, which can be after
            // the call returned: the counters are only eventually consistent.
            eventually(Duration::from_secs(10), || {
                let stats = jobs.stats();
                stats.chunks_by_workers + stats.chunks_by_callers == 5 * (workers as u64 + 1)
            });
        }
    }
}

#[test]
fn inline_mode_runs_in_item_order_on_the_caller() {
    let jobs = JobSystem::new(0);
    let order = Mutex::new(Vec::new());
    let me = std::thread::current().id();
    let items: Vec<usize> = (0..500).collect();
    let _ = jobs.for_each_ordered(&items, |&i| {
        assert_eq!(std::thread::current().id(), me);
        order.lock().unwrap().push(i);
    });
    assert_eq!(order.into_inner().unwrap(), items);
    assert_eq!(jobs.stats().parallel_calls, 0);
    assert_eq!(jobs.stats().inline_calls, 1);
}
