//! Low-overhead observability: spans, counters, gauges, histograms and instant events, exported
//! as Chrome trace-event JSON and as a JSON metrics snapshot.
//!
//! Tracing is **observability only**: nothing recorded here may influence simulation state
//! (timestamps are wall-clock and differ between runs).
//!
//! # Cost model
//!
//! Every recording entry point first reads one global flag with a relaxed atomic load
//! ([`is_enabled`]). When tracing is disabled (the default) that load and a branch are the whole
//! cost: no clock read, no thread-local access, no allocation. When enabled, a span reads the
//! monotonic clock twice and appends a 40-byte event to a per-thread buffer under an
//! uncontended per-thread mutex; counters, gauges and histograms update per-thread maps keyed by
//! name. Measured costs are in the crate README.
//!
//! # Example
//!
//! ```
//! vx_trace::set_enabled(true);
//! {
//!     vx_trace::span!("frame");
//!     vx_trace::counter_add("voxels.edited", 128);
//!     vx_trace::histogram_record("mesh.ns", 52_000);
//!     vx_trace::gauge_set("queue.len", 3.0);
//!     vx_trace::instant("checkpoint");
//! } // the span ends here
//! vx_trace::set_enabled(false);
//!
//! let trace = vx_trace::take_trace();
//! let json = vx_json::to_string(&trace.to_chrome_json()).unwrap();
//! assert!(json.starts_with("{\"traceEvents\":["));
//! let metrics = vx_trace::metrics_snapshot();
//! assert!(metrics.counters["voxels.edited"] >= 128);
//! ```

mod histogram;

pub use histogram::{BUCKETS, Histogram};

use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasherDefault, Hasher};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;
use vx_json::{Map, Value};

static ENABLED: AtomicBool = AtomicBool::new(false);
static EPOCH: OnceLock<Instant> = OnceLock::new();
static NEXT_TID: AtomicU64 = AtomicU64::new(1);
static GAUGE_SEQ: AtomicU64 = AtomicU64::new(0);
static MAX_EVENTS: AtomicUsize = AtomicUsize::new(DEFAULT_MAX_EVENTS_PER_THREAD);
static REGISTRY: Mutex<Vec<Arc<ThreadSlot>>> = Mutex::new(Vec::new());

/// Default for [`set_max_events_per_thread`]: 2^20 events (40 MiB) per thread.
pub const DEFAULT_MAX_EVENTS_PER_THREAD: usize = 1 << 20;

/// Whether recording is on. One relaxed atomic load.
#[inline(always)]
pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Turn recording on or off for all threads. Spans already started keep recording when they
/// end; spans started while disabled never record.
pub fn set_enabled(on: bool) {
    if on {
        let _ = epoch();
    }
    ENABLED.store(on, Ordering::Relaxed);
}

/// Limit the number of buffered events per thread (default [`DEFAULT_MAX_EVENTS_PER_THREAD`]).
/// Further events are counted in `dropped_events` instead of being stored.
pub fn set_max_events_per_thread(max: usize) {
    MAX_EVENTS.store(max, Ordering::Relaxed);
}

fn epoch() -> Instant {
    *EPOCH.get_or_init(Instant::now)
}

/// Nanoseconds since the trace epoch (the first time tracing was enabled or a timestamp taken).
pub fn now_ns() -> u64 {
    let ns = Instant::now().saturating_duration_since(epoch()).as_nanos();
    u64::try_from(ns).unwrap_or(u64::MAX - 1)
}

/// FNV-1a: fast hashing of short static metric names (names are trusted, not attacker input).
struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

type NameMap<V> = HashMap<&'static str, V, BuildHasherDefault<Fnv>>;

/// A recorded timeline event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// Event name.
    pub name: &'static str,
    /// Start time in nanoseconds since the trace epoch.
    pub ts_ns: u64,
    /// What happened.
    pub kind: EventKind,
}

/// The kind of a timeline event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventKind {
    /// A completed span (Chrome phase `X`).
    Span {
        /// Duration in nanoseconds.
        dur_ns: u64,
    },
    /// A point in time (Chrome phase `i`, thread scope).
    Instant,
    /// A gauge sample (Chrome phase `C`).
    Gauge {
        /// The value that was set.
        value: f64,
    },
}

#[derive(Clone, Copy)]
struct GaugeSample {
    seq: u64,
    value: f64,
}

#[derive(Default)]
struct LocalState {
    events: Vec<Event>,
    dropped_events: u64,
    dropped_non_finite: u64,
    counters: NameMap<u64>,
    gauges: NameMap<GaugeSample>,
    histograms: NameMap<Histogram>,
}

impl LocalState {
    fn metrics_empty(&self) -> bool {
        self.counters.is_empty()
            && self.gauges.is_empty()
            && self.histograms.is_empty()
            && self.dropped_events == 0
            && self.dropped_non_finite == 0
    }

    fn push(&mut self, event: Event) {
        if self.events.len() < MAX_EVENTS.load(Ordering::Relaxed) {
            self.events.push(event);
        } else {
            self.dropped_events += 1;
        }
    }
}

struct ThreadSlot {
    tid: u64,
    name: String,
    state: Mutex<LocalState>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Recording code never panics while holding a lock, but stay usable if a panic happened.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn register_thread() -> Arc<ThreadSlot> {
    let tid = NEXT_TID.fetch_add(1, Ordering::Relaxed);
    let name = std::thread::current().name().map_or_else(|| format!("thread-{tid}"), str::to_string);
    let slot = Arc::new(ThreadSlot { tid, name, state: Mutex::new(LocalState::default()) });
    lock(&REGISTRY).push(Arc::clone(&slot));
    slot
}

thread_local! {
    static SLOT: Arc<ThreadSlot> = register_thread();
}

/// Run `f` on this thread's state. Does nothing during thread-local destruction.
fn with_state(f: impl FnOnce(&mut LocalState)) {
    let _ = SLOT.try_with(|slot| f(&mut lock(&slot.state)));
}

const INACTIVE: u64 = u64::MAX;

/// RAII guard for a span: the span covers the guard's lifetime. Usually created by [`span!`].
///
/// The guard is neither `Send` nor `Sync`: a span is recorded on the thread that drops its
/// guard, so a guard moved to another thread would put the span on the wrong thread's timeline
/// (with a start time taken on the first thread). Moving one is a compile error:
///
/// ```compile_fail,E0277
/// let guard = vx_trace::SpanGuard::enter("moved");
/// std::thread::spawn(move || drop(guard));
/// ```
#[derive(Debug)]
#[must_use = "a span ends when its guard is dropped; bind it to a named variable"]
pub struct SpanGuard {
    name: &'static str,
    start_ns: u64,
    /// Makes the guard `!Send` and `!Sync` (see above).
    _thread_bound: PhantomData<*const ()>,
}

impl SpanGuard {
    /// Start a span. When tracing is disabled this costs one relaxed atomic load and the guard
    /// is inert.
    #[inline(always)]
    pub fn enter(name: &'static str) -> SpanGuard {
        if is_enabled() {
            SpanGuard { name, start_ns: now_ns(), _thread_bound: PhantomData }
        } else {
            SpanGuard { name, start_ns: INACTIVE, _thread_bound: PhantomData }
        }
    }

    /// `true` if this span will be recorded when dropped.
    pub fn is_active(&self) -> bool {
        self.start_ns != INACTIVE
    }
}

impl Drop for SpanGuard {
    #[inline(always)]
    fn drop(&mut self) {
        if self.start_ns != INACTIVE {
            finish_span(self.name, self.start_ns);
        }
    }
}

#[inline(never)]
fn finish_span(name: &'static str, start_ns: u64) {
    let dur_ns = now_ns().saturating_sub(start_ns);
    with_state(|s| s.push(Event { name, ts_ns: start_ns, kind: EventKind::Span { dur_ns } }));
}

/// Record a span covering the rest of the enclosing block:
/// `vx_trace::span!("mesh.build");`. The name must be a `&'static str`. Expands to a `let`
/// statement, so it is used as a statement, not as an expression.
#[macro_export]
macro_rules! span {
    ($name:expr) => {
        let _vx_trace_span_guard = $crate::SpanGuard::enter($name);
    };
}

/// Record an instant event (Chrome phase `i`).
#[inline(always)]
pub fn instant(name: &'static str) {
    if is_enabled() {
        record_instant(name);
    }
}

#[inline(never)]
fn record_instant(name: &'static str) {
    let ts_ns = now_ns();
    with_state(|s| s.push(Event { name, ts_ns, kind: EventKind::Instant }));
}

/// Add `delta` to the counter `name` (saturating at `u64::MAX`). Counters are summed over all
/// threads in [`metrics_snapshot`]; they do not appear on the timeline.
#[inline(always)]
pub fn counter_add(name: &'static str, delta: u64) {
    if is_enabled() {
        record_counter(name, delta);
    }
}

#[inline(never)]
fn record_counter(name: &'static str, delta: u64) {
    with_state(|s| {
        let c = s.counters.entry(name).or_insert(0);
        *c = c.saturating_add(delta);
    });
}

/// Set the gauge `name` to `value`. The snapshot reports the most recent value set on any
/// thread; each set also appears on the timeline as a Chrome counter (`C`) event. Non-finite
/// values are not recorded; they are counted in `dropped_non_finite`.
#[inline(always)]
pub fn gauge_set(name: &'static str, value: f64) {
    if is_enabled() {
        record_gauge(name, value);
    }
}

#[inline(never)]
fn record_gauge(name: &'static str, value: f64) {
    if !value.is_finite() {
        with_state(|s| s.dropped_non_finite += 1);
        return;
    }
    let ts_ns = now_ns();
    let seq = GAUGE_SEQ.fetch_add(1, Ordering::Relaxed);
    with_state(|s| {
        s.gauges.insert(name, GaugeSample { seq, value });
        s.push(Event { name, ts_ns, kind: EventKind::Gauge { value } });
    });
}

/// Record `value` in the histogram `name` (see [`Histogram`]).
#[inline(always)]
pub fn histogram_record(name: &'static str, value: u64) {
    if is_enabled() {
        record_histogram(name, value);
    }
}

#[inline(never)]
fn record_histogram(name: &'static str, value: u64) {
    with_state(|s| s.histograms.entry(name).or_default().record(value));
}

fn all_slots() -> Vec<Arc<ThreadSlot>> {
    lock(&REGISTRY).clone()
}

/// Forget threads that have exited and hold nothing left to report.
fn prune() {
    let mut reg = lock(&REGISTRY);
    reg.retain(|slot| {
        // Only the registry holds a dead thread's slot, and nothing can clone it again.
        if Arc::strong_count(slot) > 1 {
            return true;
        }
        let s = lock(&slot.state);
        !(s.events.is_empty() && s.metrics_empty())
    });
}

/// The events of one thread.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadTrace {
    /// Small sequential id assigned when the thread first recorded something (Chrome `tid`).
    pub tid: u64,
    /// The thread's name, or `thread-<tid>`.
    pub name: String,
    /// Events sorted by start time (ties: longer spans first, so parents precede children).
    pub events: Vec<Event>,
}

/// Events drained from all threads by [`take_trace`].
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    /// Process id written as Chrome `pid`.
    pub pid: u32,
    /// Threads with at least one event, by `tid`.
    pub threads: Vec<ThreadTrace>,
    /// Events dropped because a thread buffer was full (since the previous `take_trace`).
    pub dropped_events: u64,
}

/// Drain all buffered events from all threads (including exited ones).
pub fn take_trace() -> Trace {
    let mut threads = Vec::new();
    let mut dropped_events = 0;
    for slot in all_slots() {
        let (mut events, dropped) = {
            let mut s = lock(&slot.state);
            (std::mem::take(&mut s.events), std::mem::take(&mut s.dropped_events))
        };
        dropped_events += dropped;
        if events.is_empty() {
            continue;
        }
        events.sort_by(|a, b| a.ts_ns.cmp(&b.ts_ns).then_with(|| span_dur(b).cmp(&span_dur(a))));
        threads.push(ThreadTrace { tid: slot.tid, name: slot.name.clone(), events });
    }
    threads.sort_by_key(|t| t.tid);
    prune();
    Trace { pid: std::process::id(), threads, dropped_events }
}

fn span_dur(e: &Event) -> u64 {
    match e.kind {
        EventKind::Span { dur_ns } => dur_ns,
        _ => 0,
    }
}

fn micros(ns: u64) -> Value {
    Value::from(ns as f64 / 1000.0)
}

impl Trace {
    /// Total number of events.
    pub fn event_count(&self) -> usize {
        self.threads.iter().map(|t| t.events.len()).sum()
    }

    /// Chrome trace-event JSON (the "JSON Object Format"), loadable in `chrome://tracing` and
    /// Perfetto:
    ///
    /// ```text
    /// {"traceEvents": [
    ///    {"name":"thread_name","ph":"M","pid":P,"tid":T,"args":{"name":"main"}},
    ///    {"name":"frame","ph":"X","ts":12.5,"dur":3.25,"pid":P,"tid":T},
    ///    {"name":"checkpoint","ph":"i","s":"t","ts":14.0,"pid":P,"tid":T},
    ///    {"name":"queue.len","ph":"C","ts":15.0,"pid":P,"tid":T,"args":{"value":3.0}}],
    ///  "displayTimeUnit":"ns","otherData":{"dropped_events":0}}
    /// ```
    ///
    /// `ts` and `dur` are microseconds (fractional, nanosecond resolution) since the trace epoch.
    pub fn to_chrome_json(&self) -> Value {
        let pid = Value::from(self.pid);
        let mut events = Vec::with_capacity(self.event_count() + self.threads.len());
        for t in &self.threads {
            let tid = Value::from(t.tid);
            let mut meta = Map::new();
            meta.insert("name", Value::from("thread_name"));
            meta.insert("ph", Value::from("M"));
            meta.insert("pid", pid.clone());
            meta.insert("tid", tid.clone());
            let mut args = Map::new();
            args.insert("name", Value::from(t.name.as_str()));
            meta.insert("args", Value::Object(args));
            events.push(Value::Object(meta));
            for e in &t.events {
                let mut m = Map::new();
                m.insert("name", Value::from(e.name));
                match e.kind {
                    EventKind::Span { dur_ns } => {
                        m.insert("ph", Value::from("X"));
                        m.insert("ts", micros(e.ts_ns));
                        m.insert("dur", micros(dur_ns));
                    }
                    EventKind::Instant => {
                        m.insert("ph", Value::from("i"));
                        m.insert("s", Value::from("t"));
                        m.insert("ts", micros(e.ts_ns));
                    }
                    EventKind::Gauge { .. } => {
                        m.insert("ph", Value::from("C"));
                        m.insert("ts", micros(e.ts_ns));
                    }
                }
                m.insert("pid", pid.clone());
                m.insert("tid", tid.clone());
                if let EventKind::Gauge { value } = e.kind {
                    let mut args = Map::new();
                    args.insert("value", Value::from(value));
                    m.insert("args", Value::Object(args));
                }
                events.push(Value::Object(m));
            }
        }
        let mut other = Map::new();
        other.insert("dropped_events", Value::from(self.dropped_events));
        let mut root = Map::new();
        root.insert("traceEvents", Value::Array(events));
        root.insert("displayTimeUnit", Value::from("ns"));
        root.insert("otherData", Value::Object(other));
        Value::Object(root)
    }
}

/// Aggregated metrics over all threads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MetricsSnapshot {
    /// Counter totals.
    pub counters: BTreeMap<&'static str, u64>,
    /// Most recent value of each gauge (by global set order).
    pub gauges: BTreeMap<&'static str, f64>,
    /// Histograms merged over threads.
    pub histograms: BTreeMap<&'static str, Histogram>,
    /// Events not buffered because a thread buffer was full and not yet reported by
    /// [`take_trace`] (which resets this count; [`reset_metrics`] does not).
    pub dropped_events: u64,
    /// Non-finite gauge values that were ignored (since the last [`reset_metrics`]).
    pub dropped_non_finite: u64,
}

/// Aggregate counters, gauges and histograms from all threads (including exited ones). Does not
/// reset anything.
pub fn metrics_snapshot() -> MetricsSnapshot {
    let mut snap = MetricsSnapshot::default();
    let mut latest: BTreeMap<&'static str, GaugeSample> = BTreeMap::new();
    for slot in all_slots() {
        let s = lock(&slot.state);
        for (&name, &c) in &s.counters {
            let total = snap.counters.entry(name).or_insert(0);
            *total = total.saturating_add(c);
        }
        for (&name, &g) in &s.gauges {
            let e = latest.entry(name).or_insert(g);
            if g.seq > e.seq {
                *e = g;
            }
        }
        for (&name, h) in &s.histograms {
            snap.histograms.entry(name).or_default().merge(h);
        }
        snap.dropped_events += s.dropped_events;
        snap.dropped_non_finite += s.dropped_non_finite;
    }
    snap.gauges = latest.into_iter().map(|(k, g)| (k, g.value)).collect();
    snap
}

/// Clear counters, gauges, histograms and the non-finite gauge count on all threads.
///
/// Buffered events and the count of events dropped from full buffers are kept: both belong to
/// the next [`take_trace`], which reports and resets them, so resetting metrics cannot make a
/// trace under-report the events dropped from it.
pub fn reset_metrics() {
    for slot in all_slots() {
        let mut s = lock(&slot.state);
        s.counters.clear();
        s.gauges.clear();
        s.histograms.clear();
        s.dropped_non_finite = 0;
    }
    prune();
}

impl MetricsSnapshot {
    /// JSON form, with metric names sorted inside each group:
    /// `{"counters": {name: n}, "gauges": {name: x}, "histograms": {name: {...}},
    /// "dropped_events": n, "dropped_non_finite": n}` (histograms as in [`Histogram::to_json`]).
    pub fn to_json(&self) -> Value {
        let mut counters = Map::new();
        for (&k, &v) in &self.counters {
            counters.insert(k, Value::from(v));
        }
        let mut gauges = Map::new();
        for (&k, &v) in &self.gauges {
            gauges.insert(k, Value::from(v));
        }
        let mut histograms = Map::new();
        for (&k, h) in &self.histograms {
            histograms.insert(k, h.to_json());
        }
        let mut m = Map::new();
        m.insert("counters", Value::Object(counters));
        m.insert("gauges", Value::Object(gauges));
        m.insert("histograms", Value::Object(histograms));
        m.insert("dropped_events", Value::from(self.dropped_events));
        m.insert("dropped_non_finite", Value::from(self.dropped_non_finite));
        Value::Object(m)
    }
}
