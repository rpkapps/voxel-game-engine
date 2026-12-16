//! Behaviour and thread-safety tests. Tracing state is process-global, so every test holds
//! `GLOBAL` and starts from a clean state.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use vx_json::Value;
use vx_trace::{EventKind, SpanGuard};

static GLOBAL: Mutex<()> = Mutex::new(());

fn fresh() -> MutexGuard<'static, ()> {
    let g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
    vx_trace::set_enabled(false);
    vx_trace::set_max_events_per_thread(vx_trace::DEFAULT_MAX_EVENTS_PER_THREAD);
    let _ = vx_trace::take_trace();
    vx_trace::reset_metrics();
    g
}

fn spin(ns: u64) {
    let start = vx_trace::now_ns();
    while vx_trace::now_ns() - start < ns {
        std::hint::spin_loop();
    }
}

#[test]
fn disabled_records_nothing() {
    let _g = fresh();
    {
        vx_trace::span!("ignored");
        let guard = SpanGuard::enter("ignored2");
        assert!(!guard.is_active());
        vx_trace::counter_add("c", 1);
        vx_trace::gauge_set("g", 1.0);
        vx_trace::histogram_record("h", 1);
        vx_trace::instant("i");
    }
    assert_eq!(vx_trace::take_trace().event_count(), 0);
    assert_eq!(vx_trace::metrics_snapshot(), vx_trace::MetricsSnapshot::default());
}

#[test]
fn spans_nest_and_export_as_chrome_json() {
    let _g = fresh();
    vx_trace::set_enabled(true);
    {
        vx_trace::span!("outer");
        spin(20_000);
        {
            vx_trace::span!("inner");
            spin(20_000);
            vx_trace::instant("mark");
        }
        vx_trace::gauge_set("level", 2.5);
        spin(20_000);
    }
    vx_trace::set_enabled(false);
    let trace = vx_trace::take_trace();
    assert_eq!(trace.threads.len(), 1);
    let t = &trace.threads[0];
    let names: Vec<&str> = t.events.iter().map(|e| e.name).collect();
    assert_eq!(names, ["outer", "inner", "mark", "level"], "sorted by start time");
    let span = |i: usize| match t.events[i].kind {
        EventKind::Span { dur_ns } => (t.events[i].ts_ns, t.events[i].ts_ns + dur_ns),
        other => panic!("not a span: {other:?}"),
    };
    let (outer, inner) = (span(0), span(1));
    assert!(outer.0 <= inner.0 && inner.1 <= outer.1, "inner {inner:?} inside outer {outer:?}");
    assert!(inner.1 - inner.0 >= 20_000 && outer.1 - outer.0 >= 60_000);
    assert!(inner.0 <= t.events[2].ts_ns && t.events[2].ts_ns <= inner.1);
    assert_eq!(t.events[3].kind, EventKind::Gauge { value: 2.5 });

    let json = trace.to_chrome_json();
    let text = vx_json::to_string(&json).unwrap();
    let parsed = vx_json::parse(&text).unwrap();
    let events = parsed.get("traceEvents").and_then(Value::as_array).unwrap();
    assert_eq!(events.len(), 5);
    let meta = &events[0];
    assert_eq!(meta.get("ph"), Some(&Value::from("M")));
    assert_eq!(meta.get("name"), Some(&Value::from("thread_name")));
    let phases: Vec<&str> = events.iter().map(|e| e.get("ph").and_then(Value::as_str).unwrap()).collect();
    assert_eq!(phases, ["M", "X", "X", "i", "C"]);
    for e in events {
        assert_eq!(e.get("pid").and_then(Value::as_u64), Some(u64::from(std::process::id())));
        assert_eq!(e.get("tid").and_then(Value::as_u64), Some(t.tid));
    }
    let x = &events[1];
    let ts_us = x.get("ts").and_then(Value::as_f64).unwrap();
    let dur_us = x.get("dur").and_then(Value::as_f64).unwrap();
    assert!((ts_us * 1000.0 - outer.0 as f64).abs() < 0.5, "ts in microseconds");
    assert!((dur_us * 1000.0 - (outer.1 - outer.0) as f64).abs() < 0.5);
    assert_eq!(events[3].get("s"), Some(&Value::from("t")));
    assert_eq!(events[4].pointer("/args/value"), Some(&Value::from(2.5)));
    assert_eq!(parsed.pointer("/otherData/dropped_events"), Some(&Value::from(0)));
    // Draining empties the buffers.
    assert_eq!(vx_trace::take_trace().event_count(), 0);
}

#[test]
fn spans_started_while_disabled_never_record_and_vice_versa() {
    let _g = fresh();
    let inert = SpanGuard::enter("inert");
    vx_trace::set_enabled(true);
    drop(inert);
    let live = SpanGuard::enter("live");
    vx_trace::set_enabled(false);
    drop(live);
    let trace = vx_trace::take_trace();
    let names: Vec<&str> = trace.threads.iter().flat_map(|t| t.events.iter().map(|e| e.name)).collect();
    assert_eq!(names, ["live"]);
}

#[test]
fn many_threads_aggregate_exactly() {
    let _g = fresh();
    vx_trace::set_enabled(true);
    const THREADS: u64 = 8;
    const ITERS: u64 = 10_000;
    let handles: Vec<_> = (0..THREADS)
        .map(|t| {
            std::thread::Builder::new()
                .name(format!("worker-{t}"))
                .spawn(move || {
                    for i in 0..ITERS {
                        vx_trace::counter_add("ops", 1);
                        vx_trace::counter_add("weighted", t);
                        vx_trace::histogram_record("value", i);
                        if i % 10 == 0 {
                            vx_trace::span!("work");
                            vx_trace::instant("tick");
                        }
                    }
                })
                .unwrap()
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    vx_trace::set_enabled(false);
    let m = vx_trace::metrics_snapshot();
    assert_eq!(m.counters["ops"], THREADS * ITERS);
    assert_eq!(m.counters["weighted"], ITERS * (0..THREADS).sum::<u64>());
    let h = &m.histograms["value"];
    assert_eq!(h.count(), THREADS * ITERS);
    assert_eq!(h.sum(), u128::from(THREADS * ITERS * (ITERS - 1) / 2));
    assert_eq!((h.min(), h.max()), (Some(0), Some(ITERS - 1)));
    let trace = vx_trace::take_trace();
    assert_eq!(trace.threads.len(), THREADS as usize, "exited threads are still reported");
    let mut tids: Vec<u64> = trace.threads.iter().map(|t| t.tid).collect();
    tids.dedup();
    assert_eq!(tids.len(), THREADS as usize, "distinct, sorted tids");
    for t in &trace.threads {
        assert!(t.name.starts_with("worker-"));
        let spans = t.events.iter().filter(|e| matches!(e.kind, EventKind::Span { .. })).count();
        let instants = t.events.iter().filter(|e| e.kind == EventKind::Instant).count();
        assert_eq!((spans, instants), (ITERS as usize / 10, ITERS as usize / 10));
        assert!(t.events.windows(2).all(|w| w[0].ts_ns <= w[1].ts_ns));
    }
    let json = vx_json::to_string(&trace.to_chrome_json()).unwrap();
    let events = vx_json::parse(&json).unwrap();
    let n = events.get("traceEvents").and_then(Value::as_array).map(Vec::len).unwrap();
    assert_eq!(n, THREADS as usize * (1 + 2 * ITERS as usize / 10));
    // Exited threads with nothing left are forgotten after the metrics are reset.
    vx_trace::reset_metrics();
    assert_eq!(vx_trace::metrics_snapshot(), vx_trace::MetricsSnapshot::default());
}

#[test]
fn draining_while_threads_record_loses_nothing() {
    let _g = fresh();
    vx_trace::set_enabled(true);
    let stop = Arc::new(AtomicBool::new(false));
    let recorded = Arc::new(AtomicU64::new(0));
    let started = Arc::new(AtomicU64::new(0));
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let (stop, recorded, started) = (Arc::clone(&stop), Arc::clone(&recorded), Arc::clone(&started));
            std::thread::spawn(move || {
                let mut n = 0;
                loop {
                    {
                        vx_trace::span!("busy");
                    }
                    n += 1;
                    if n == 1 {
                        started.fetch_add(1, Ordering::Relaxed);
                    }
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                }
                // Every span has ended (its guard dropped) before this point.
                recorded.fetch_add(n, Ordering::Relaxed);
            })
        })
        .collect();
    // Review fix: on a loaded machine the workers could still be unscheduled when the drain
    // loop below finished, so nothing was recorded and `drained > 0` failed. Wait until every
    // worker has recorded at least one span, so draining overlaps recording.
    while started.load(Ordering::Relaxed) < 4 {
        std::thread::yield_now();
    }
    // Every span is either drained exactly once or counted as dropped (a buffer can fill up if
    // this thread is descheduled for long on a loaded machine).
    let (mut drained, mut dropped) = (0u64, 0u64);
    for _ in 0..200 {
        let t = vx_trace::take_trace();
        drained += t.event_count() as u64;
        dropped += t.dropped_events;
        std::thread::yield_now();
    }
    stop.store(true, Ordering::Relaxed);
    for h in handles {
        h.join().unwrap();
    }
    vx_trace::set_enabled(false);
    let last = vx_trace::take_trace();
    drained += last.event_count() as u64;
    dropped += last.dropped_events;
    assert_eq!(drained + dropped, recorded.load(Ordering::Relaxed));
    assert!(drained > 0);
}

#[test]
fn gauges_report_the_latest_value_and_reject_non_finite() {
    let _g = fresh();
    vx_trace::set_enabled(true);
    vx_trace::gauge_set("g", 1.0);
    std::thread::spawn(|| vx_trace::gauge_set("g", 2.0)).join().unwrap();
    vx_trace::gauge_set("other", -4.5);
    vx_trace::gauge_set("g", f64::NAN);
    vx_trace::gauge_set("g", f64::INFINITY);
    let m = vx_trace::metrics_snapshot();
    assert_eq!(m.gauges["g"], 2.0);
    assert_eq!(m.gauges["other"], -4.5);
    assert_eq!(m.dropped_non_finite, 2);
    vx_trace::gauge_set("g", 3.0);
    assert_eq!(vx_trace::metrics_snapshot().gauges["g"], 3.0);
    vx_trace::set_enabled(false);
    // Non-finite values never reach the timeline, so the trace always serialises.
    let trace = vx_trace::take_trace();
    assert_eq!(trace.event_count(), 4);
    assert!(vx_json::to_string(&trace.to_chrome_json()).is_ok());
}

#[test]
fn full_buffers_drop_and_count() {
    let _g = fresh();
    vx_trace::set_max_events_per_thread(10);
    vx_trace::set_enabled(true);
    for _ in 0..15 {
        vx_trace::instant("x");
    }
    vx_trace::set_enabled(false);
    assert_eq!(vx_trace::metrics_snapshot().dropped_events, 5);
    let trace = vx_trace::take_trace();
    assert_eq!((trace.event_count(), trace.dropped_events), (10, 5));
    let json = trace.to_chrome_json();
    assert_eq!(json.pointer("/otherData/dropped_events"), Some(&Value::from(5)));
    vx_trace::set_max_events_per_thread(vx_trace::DEFAULT_MAX_EVENTS_PER_THREAD);
    assert_eq!(vx_trace::take_trace().dropped_events, 0, "reported once");
}

/// Review finding: `reset_metrics` used to clear the per-thread drop count, so a later
/// `take_trace` reported 0 dropped events for a trace that was in fact missing events.
#[test]
fn reset_metrics_keeps_drop_counts_for_the_trace() {
    let _g = fresh();
    vx_trace::set_max_events_per_thread(2);
    vx_trace::set_enabled(true);
    for _ in 0..5 {
        vx_trace::instant("x");
    }
    // An exited thread whose only data is a drop count must not be forgotten either.
    std::thread::spawn(|| {
        for _ in 0..4 {
            vx_trace::instant("y");
        }
    })
    .join()
    .unwrap();
    vx_trace::gauge_set("g", f64::NAN);
    vx_trace::counter_add("c", 1);
    vx_trace::set_enabled(false);
    vx_trace::reset_metrics();
    let m = vx_trace::metrics_snapshot();
    assert!(m.counters.is_empty());
    assert_eq!((m.dropped_events, m.dropped_non_finite), (3 + 2, 0));
    vx_trace::set_max_events_per_thread(vx_trace::DEFAULT_MAX_EVENTS_PER_THREAD);
    let trace = vx_trace::take_trace();
    assert_eq!((trace.event_count(), trace.dropped_events), (2 + 2, 3 + 2));
    assert_eq!(vx_trace::metrics_snapshot().dropped_events, 0, "reported once, by take_trace");
}

#[test]
fn snapshot_json_shape() {
    let _g = fresh();
    vx_trace::set_enabled(true);
    vx_trace::counter_add("b.count", 2);
    vx_trace::counter_add("a.count", 1);
    vx_trace::counter_add("a.count", u64::MAX);
    vx_trace::histogram_record("lat", 3);
    vx_trace::histogram_record("lat", 1000);
    vx_trace::gauge_set("load", 0.75);
    vx_trace::set_enabled(false);
    let json = vx_trace::metrics_snapshot().to_json();
    let text = vx_json::to_string(&json).unwrap();
    assert_eq!(
        text,
        concat!(
            r#"{"counters":{"a.count":18446744073709551615,"b.count":2},"gauges":{"load":0.75},"#,
            r#""histograms":{"lat":{"count":2,"sum":1003,"min":3,"max":1000,"mean":501.5,"buckets":["#,
            r#"{"lo":2,"hi":3,"count":1},{"lo":512,"hi":1023,"count":1}]}},"#,
            r#""dropped_events":0,"dropped_non_finite":0}"#
        )
    );
}

/// Timing of the disabled and enabled paths. Not a pass/fail benchmark: it prints numbers.
/// Run: `cargo test -p vx-trace --release --test trace -- --ignored --nocapture timing`.
#[test]
#[ignore]
fn timing() {
    use std::hint::black_box;
    use std::time::Instant;
    let _g = fresh();
    const N: u64 = 20_000_000;
    fn per_op(n: u64, f: impl Fn(u64)) -> f64 {
        // Best of 5 runs to reduce scheduling noise.
        (0..5)
            .map(|_| {
                let t = Instant::now();
                for i in 0..n {
                    f(black_box(i));
                }
                t.elapsed().as_nanos() as f64 / n as f64
            })
            .fold(f64::INFINITY, f64::min)
    }
    let empty = per_op(N, |i| {
        black_box(i);
    });
    let flag = per_op(N, |i| {
        black_box(vx_trace::is_enabled());
        black_box(i);
    });
    let span_off = per_op(N, |i| {
        vx_trace::span!("off");
        black_box(i);
    });
    let counter_off = per_op(N, |i| vx_trace::counter_add("off", black_box(i)));
    let histogram_off = per_op(N, |i| vx_trace::histogram_record("off", black_box(i)));
    vx_trace::set_enabled(true);
    let n_on = 2_000_000;
    vx_trace::set_max_events_per_thread(usize::MAX);
    let span_on = per_op(n_on / 5, |i| {
        vx_trace::span!("on");
        black_box(i);
    });
    let _ = vx_trace::take_trace();
    let counter_on = per_op(n_on, |i| vx_trace::counter_add("on", black_box(i)));
    let histogram_on = per_op(n_on, |i| vx_trace::histogram_record("on", black_box(i)));
    let clock = per_op(n_on, |_| {
        black_box(vx_trace::now_ns());
    });
    vx_trace::set_enabled(false);
    let _ = vx_trace::take_trace();
    println!("ns/op: empty loop {empty:.2}, relaxed flag load {flag:.2}");
    println!(
        "disabled: span {span_off:.2}, counter_add {counter_off:.2}, histogram_record {histogram_off:.2}"
    );
    println!("enabled: span {span_on:.2}, counter_add {counter_on:.2}, histogram_record {histogram_on:.2}");
    println!("clock read (now_ns) {clock:.2}");
}

/// Backs the documented memory figures (40-byte events, 40 MiB for the default 2^20-event cap).
#[test]
#[cfg(target_pointer_width = "64")]
fn event_size_matches_the_documented_budget() {
    assert_eq!(std::mem::size_of::<vx_trace::Event>(), 40);
    assert_eq!(vx_trace::DEFAULT_MAX_EVENTS_PER_THREAD * 40, 40 << 20);
}
