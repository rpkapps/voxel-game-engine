//! Clean shutdown on drop: idle, right after a burst, while busy, and from inside a job.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use vx_jobs::{JobConfig, JobSystem, Spin};

use crate::common::{Tracked, eventually};

#[test]
fn create_and_drop_idle_pools() {
    for workers in 0..=8 {
        for spin in [Spin::None, vx_jobs::DEFAULT_SPIN] {
            for _ in 0..20 {
                drop(JobSystem::with_config(JobConfig::new(workers).with_spin(spin)));
            }
        }
    }
    // Dropped after the workers have certainly parked.
    let jobs = JobSystem::new(4);
    thread::sleep(Duration::from_millis(20));
    drop(jobs);
}

#[test]
fn drop_right_after_a_burst() {
    for workers in [1, 2, 4, 8] {
        for _ in 0..50 {
            let jobs = JobSystem::new(workers);
            let items: Vec<u32> = (0..256).collect();
            assert_eq!(jobs.for_each_ordered(&items, |x| x + 1)[255], 256);
            drop(jobs); // workers are still spinning or just woke up
        }
    }
}

#[test]
fn drop_waits_for_running_jobs() {
    let jobs = JobSystem::new(2);
    let finished = Arc::new(AtomicBool::new(false));
    let (started_tx, started) = mpsc::channel::<()>();
    let flag = Arc::clone(&finished);
    jobs.spawn_background(move || {
        started_tx.send(()).unwrap();
        thread::sleep(Duration::from_millis(50));
        flag.store(true, Ordering::Release);
    })
    .detach();
    started.recv().unwrap();
    drop(jobs);
    assert!(finished.load(Ordering::Acquire), "drop must join the worker after its job finished");
}

#[test]
fn queued_jobs_without_handles_are_discarded_or_run_exactly_once() {
    let live = Arc::new(AtomicUsize::new(0));
    let ran = Arc::new(AtomicUsize::new(0));
    let jobs = JobSystem::with_config(JobConfig::new(1).with_background_threads(1));
    let (release, gate) = mpsc::channel::<()>();
    let (started_tx, started) = mpsc::channel::<()>();
    jobs.spawn_background(move || {
        started_tx.send(()).unwrap();
        gate.recv().unwrap();
    })
    .detach();
    started.recv().unwrap();
    for i in 0..10 {
        let captured = Tracked::new(i, &live);
        let ran = Arc::clone(&ran);
        jobs.spawn_background(move || {
            let _keep = captured;
            ran.fetch_add(1, Ordering::Relaxed);
        })
        .detach();
    }
    assert_eq!(live.load(Ordering::Relaxed), 10);
    let releaser = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        release.send(()).unwrap();
    });
    drop(jobs); // blocks until the gate job is released
    releaser.join().unwrap();
    // Normally all ten are discarded (shutdown was requested before the gate opened); in any case
    // every closure was either run or dropped, exactly once.
    assert_eq!(live.load(Ordering::Relaxed), 0);
    assert!(ran.load(Ordering::Relaxed) <= 10);
}

#[test]
fn drop_from_inside_a_job_does_not_deadlock() {
    let jobs = Arc::new(JobSystem::new(2));
    let (done_tx, done) = mpsc::channel::<()>();
    let holder = Arc::new(Mutex::new(Some(Arc::clone(&jobs))));
    let holder2 = Arc::clone(&holder);
    let (go_tx, go) = mpsc::channel::<()>();
    jobs.spawn_background(move || {
        go.recv().unwrap();
        // Drops what is by then the last reference, on a worker thread.
        let last = holder2.lock().unwrap().take();
        drop(last);
        done_tx.send(()).unwrap();
    })
    .detach();
    drop(jobs); // the job's holder keeps the pool alive
    go_tx.send(()).unwrap();
    done.recv_timeout(Duration::from_secs(30)).expect("drop inside a job must return");
    eventually(Duration::from_secs(10), || Arc::strong_count(&holder) == 1);
}

#[test]
fn drop_with_pending_fixed_jobs_keeps_handles_usable() {
    let jobs = JobSystem::with_config(JobConfig::new(3).with_background_threads(0));
    let mut dues: Vec<_> = (0..100u64).map(|i| jobs.launch_fixed(i, move || i * i)).collect();
    drop(jobs);
    for (i, due) in dues.iter_mut().enumerate() {
        let i = i as u64;
        assert_eq!(due.take_at(i), Some(i * i));
    }
}

#[test]
fn absurd_worker_count_is_an_error_not_a_panic() {
    // The handle table for this many threads cannot even be sized: `try_with_config` must
    // report it instead of panicking (capacity overflow) or aborting (allocation failure).
    for workers in [usize::MAX, usize::MAX / 2] {
        let err = JobSystem::try_with_config(JobConfig::new(workers)).expect_err("must fail");
        assert_eq!(err.kind(), std::io::ErrorKind::OutOfMemory, "workers {workers}");
    }
    // The pool is unaffected for sane counts.
    let jobs = JobSystem::try_with_config(JobConfig::new(2)).unwrap();
    assert_eq!(jobs.for_each_ordered(&[1u8, 2, 3], |x| x * 2), vec![2, 4, 6]);
}
