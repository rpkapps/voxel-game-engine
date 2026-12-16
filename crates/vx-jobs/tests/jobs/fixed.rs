//! Fixed-latency (`Due`) and low-priority (`Background`) job semantics.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use vx_jobs::{JobConfig, JobSystem};

use crate::common::{Tracked, eventually, mix};

#[test]
fn take_before_due_returns_none_without_blocking() {
    for workers in [1, 3] {
        let jobs = JobSystem::new(workers);
        let (release, gate) = mpsc::channel::<()>();
        // The job cannot finish until we send. If `take_at(now < due)` blocked (or ran the job),
        // the job would give up after the timeout and `take_at` would return `Some(Err(..))`.
        let mut due = jobs.launch_fixed(100, move || gate.recv_timeout(Duration::from_secs(10)).map(|()| 7));
        for now in [0, 50, 99] {
            assert_eq!(due.take_at(now), None);
        }
        assert!(!due.is_taken());
        release.send(()).unwrap();
        assert_eq!(due.take_at(100), Some(Ok(7)));
        assert!(due.is_taken());
    }
}

#[test]
fn take_at_due_blocks_until_the_result_exists() {
    let jobs = JobSystem::new(2);
    let (started_tx, started) = mpsc::channel::<()>();
    let (release, gate) = mpsc::channel::<()>();
    let released = Arc::new(AtomicBool::new(false));
    let mut due = jobs.launch_fixed(5, move || {
        started_tx.send(()).unwrap();
        gate.recv().unwrap();
        "done"
    });
    started.recv().unwrap(); // the job is running on a worker and cannot finish until released
    let flag = Arc::clone(&released);
    let releaser = thread::spawn(move || {
        // Long enough that this thread is blocked in `take_at` before the job can finish (the
        // `fixed_waited` check below relies on that; the result check does not).
        thread::sleep(Duration::from_millis(200));
        flag.store(true, Ordering::Release);
        release.send(()).unwrap();
    });
    assert_eq!(due.take_at(7), Some("done"));
    // Independent of scheduling: the job only returns after the release.
    assert!(released.load(Ordering::Acquire), "take_at returned before the running job finished");
    assert_eq!(jobs.stats().fixed_waited, 1);
    releaser.join().unwrap();
}

#[test]
fn results_become_visible_at_the_predetermined_tick() {
    // A tick loop launching jobs of random duration with a fixed latency of 3 ticks. The tick
    // at which each result is applied (and the resulting state) must not depend on the worker
    // count or on how long the jobs took.
    let run = |workers: usize| -> (Vec<(u64, u64, u64)>, u64) {
        let jobs = JobSystem::new(workers);
        let mut pending = Vec::new();
        let mut applied = Vec::new();
        let mut state = 0u64;
        for tick in 0..60u64 {
            for (launched, due) in pending.iter_mut() {
                if let Some(value) = vx_jobs::Due::take_at(due, tick) {
                    applied.push((*launched, tick, value));
                    state = state.wrapping_mul(31).wrapping_add(value);
                }
            }
            pending.retain(|(_, due): &(u64, vx_jobs::Due<u64>)| !due.is_taken());
            let sleep_us = mix(tick) % 2000;
            pending.push((
                tick,
                jobs.launch_fixed(tick + 3, move || {
                    thread::sleep(Duration::from_micros(sleep_us));
                    mix(tick + 1000)
                }),
            ));
            // Simulated tick work of varying length.
            thread::sleep(Duration::from_micros(mix(tick + 7) % 500));
        }
        (applied, state)
    };
    let (baseline, state) = run(0);
    assert_eq!(baseline.len(), 57);
    assert!(
        baseline
            .iter()
            .all(|&(launched, applied, value)| applied == launched + 3 && value == mix(launched + 1000))
    );
    for workers in [1, 2, 4] {
        assert_eq!(run(workers), (baseline.clone(), state), "workers {workers}");
    }
}

#[test]
fn unstarted_job_runs_on_the_taker() {
    // No worker may run background jobs, so the taker must run the job itself.
    let jobs = JobSystem::with_config(JobConfig::new(2).with_background_threads(0));
    let me = thread::current().id();
    let mut due = jobs.launch_fixed(1, move || thread::current().id());
    assert_eq!(due.take_at(1), Some(me));
    assert_eq!(jobs.stats().fixed_run_by_taker, 1);
    let bg = jobs.spawn_background(move || thread::current().id());
    assert_eq!(bg.wait(), me);
    assert_eq!(jobs.stats().background_run_by_waiter, 1);
}

#[test]
#[should_panic(expected = "after the result was taken")]
fn taking_twice_panics() {
    let jobs = JobSystem::new(1);
    let mut due = jobs.launch_fixed(0, || 1);
    assert_eq!(due.take_at(0), Some(1));
    let _ = due.take_at(1);
}

#[test]
fn dropping_a_due_cancels_an_unstarted_job() {
    let jobs = JobSystem::with_config(JobConfig::new(2).with_background_threads(0));
    let live = Arc::new(AtomicUsize::new(0));
    let ran = Arc::new(AtomicBool::new(false));
    let (captured, ran2) = (Tracked::new(0, &live), Arc::clone(&ran));
    let due = jobs.launch_fixed(3, move || {
        let _keep = captured;
        ran2.store(true, Ordering::Relaxed);
    });
    assert_eq!(live.load(Ordering::Relaxed), 1);
    drop(due);
    assert_eq!(live.load(Ordering::Relaxed), 0, "the closure (and its captures) must be dropped");
    assert!(!ran.load(Ordering::Relaxed));
    assert_eq!(jobs.stats().cancelled, 1);
}

#[test]
fn inline_mode_runs_jobs_immediately() {
    let jobs = JobSystem::new(0);
    let flag = Arc::new(AtomicBool::new(false));
    let flag2 = Arc::clone(&flag);
    let mut due = jobs.launch_fixed(9, move || flag2.swap(true, Ordering::Relaxed));
    assert!(flag.load(Ordering::Relaxed), "workers = 0 runs the job during launch_fixed");
    assert_eq!(due.take_at(8), None);
    assert_eq!(due.take_at(9), Some(false));
    let mut bg = jobs.spawn_background(|| 5);
    assert!(bg.is_finished());
    assert_eq!(bg.try_take(), Some(5));
}

/// Occupies the only background-capable worker until released, so queue order can be observed.
fn gated(jobs: &JobSystem) -> (mpsc::Sender<()>, vx_jobs::Due<()>) {
    let (release, gate) = mpsc::channel::<()>();
    let (started_tx, started) = mpsc::channel::<()>();
    let due = jobs.launch_fixed(0, move || {
        started_tx.send(()).unwrap();
        gate.recv().unwrap();
    });
    started.recv().unwrap();
    (release, due)
}

#[test]
fn fixed_jobs_run_earliest_due_first_then_background_jobs() {
    let jobs = JobSystem::with_config(JobConfig::new(1).with_background_threads(1));
    let (release, mut gate) = gated(&jobs);
    let order = Arc::new(Mutex::new(Vec::new()));
    let log = |name: &'static str| {
        let order = Arc::clone(&order);
        move || order.lock().unwrap().push(name)
    };
    let low1 = jobs.spawn_background(log("low1"));
    let mut d5 = jobs.launch_fixed(5, log("due5"));
    let mut d3 = jobs.launch_fixed(3, log("due3"));
    let low2 = jobs.spawn_background(log("low2"));
    let mut d4a = jobs.launch_fixed(4, log("due4a"));
    let mut d4b = jobs.launch_fixed(4, log("due4b"));
    release.send(()).unwrap();
    gate.take_at(0).unwrap();
    // Wait for the worker to run everything (taking a result early could run it on the taker).
    eventually(Duration::from_secs(20), || order.lock().unwrap().len() == 6);
    assert_eq!(*order.lock().unwrap(), ["due3", "due4a", "due4b", "due5", "low1", "low2"]);
    for (due, t) in [(&mut d3, 3), (&mut d4a, 4), (&mut d4b, 4), (&mut d5, 5)] {
        assert_eq!(due.take_at(t), Some(()));
    }
    low1.wait();
    low2.wait();
}

#[test]
fn background_handles_poll_detach_and_cancel() {
    let jobs = JobSystem::with_config(JobConfig::new(1).with_background_threads(1));
    let (release, mut gate) = gated(&jobs);

    let mut polled = jobs.spawn_background(|| 11);
    assert!(!polled.is_finished());
    assert_eq!(polled.try_take(), None);

    let detached_ran = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&detached_ran);
    jobs.spawn_background(move || flag.store(true, Ordering::Relaxed)).detach();

    let cancelled_ran = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancelled_ran);
    drop(jobs.spawn_background(move || flag.store(true, Ordering::Relaxed)));

    release.send(()).unwrap();
    gate.take_at(0).unwrap();
    eventually(Duration::from_secs(20), || polled.is_finished());
    assert_eq!(polled.try_take(), Some(11));
    eventually(Duration::from_secs(20), || detached_ran.load(Ordering::Relaxed));
    // The cancelled job was queued before the detached one and the queue is FIFO, so it would
    // have run by now if it had not been cancelled.
    assert!(!cancelled_ran.load(Ordering::Relaxed));
    assert_eq!(jobs.stats().cancelled, 1);
}

#[test]
fn due_outlives_the_job_system() {
    // Pending (never started) job: taking it after the pool is gone runs it on the taker.
    let jobs = JobSystem::with_config(JobConfig::new(2).with_background_threads(0));
    let mut due = jobs.launch_fixed(2, || 99);
    drop(jobs);
    assert_eq!(due.take_at(2), Some(99));

    // Running job: dropping the pool waits for it; the result stays with the handle.
    let jobs = JobSystem::new(1);
    let (started_tx, started) = mpsc::channel::<()>();
    let mut due = jobs.launch_fixed(2, move || {
        started_tx.send(()).unwrap();
        thread::sleep(Duration::from_millis(20));
        42
    });
    started.recv().unwrap();
    drop(jobs);
    assert_eq!(due.take_at(2), Some(42));
}

#[test]
fn handles_can_be_taken_on_other_threads() {
    let jobs = JobSystem::new(2);
    let mut due = jobs.launch_fixed(1, || vec![1, 2, 3]);
    let bg = jobs.spawn_background(|| String::from("bg"));
    let (a, b) = thread::scope(|s| s.spawn(move || (due.take_at(1), bg.wait())).join().unwrap());
    assert_eq!(a, Some(vec![1, 2, 3]));
    assert_eq!(b, "bg");
}

#[test]
fn many_fixed_jobs() {
    for workers in [0, 1, 3] {
        let jobs = JobSystem::new(workers);
        let mut dues: Vec<_> = (0..5000u64).map(|i| jobs.launch_fixed(i % 17, move || mix(i))).collect();
        for (i, due) in dues.iter_mut().enumerate() {
            assert_eq!(due.take_at(16), Some(mix(i as u64)));
        }
        assert_eq!(jobs.stats().fixed_launched, 5000);
    }
}

#[test]
fn zero_background_threads_means_nothing_is_queued() {
    let jobs = JobSystem::with_config(JobConfig::new(2).with_background_threads(0));
    let live = Arc::new(AtomicUsize::new(0));
    let ran = Arc::new(AtomicBool::new(false));
    let (captured, flag) = (Tracked::new(0, &live), Arc::clone(&ran));
    jobs.spawn_background(move || {
        let _keep = captured;
        flag.store(true, Ordering::Relaxed);
    })
    .detach();
    // Not queued: the handle held the only reference, so detaching dropped the job.
    assert_eq!(live.load(Ordering::Relaxed), 0);
    thread::sleep(Duration::from_millis(10));
    assert!(!ran.load(Ordering::Relaxed));
}

#[test]
fn panicking_result_destructor_does_not_kill_the_worker() {
    struct PanicOnDrop;
    impl Drop for PanicOnDrop {
        fn drop(&mut self) {
            panic!("result destructor");
        }
    }
    let jobs = JobSystem::with_config(JobConfig::new(1).with_background_threads(1));
    // The only background-capable worker is held until the handles are detached. Otherwise a job
    // could finish before `detach`, which would then drop the result on this thread.
    let (release, mut gate) = gated(&jobs);
    for _ in 0..3 {
        // Detached: the worker holds the last reference and drops the result itself.
        jobs.spawn_background(|| PanicOnDrop).detach();
    }
    release.send(()).unwrap();
    gate.take_at(0).unwrap();
    let main = thread::current().id();
    let probe = jobs.spawn_background(|| thread::current().id());
    // If the worker had died, nobody would run the probe and this would time out.
    eventually(Duration::from_secs(20), || probe.is_finished());
    assert_ne!(probe.wait(), main);
}
