# vx-trace

Low-overhead observability for the engine. It provides RAII spans, counters, gauges,
histograms and instant events, recorded into per-thread buffers. The data can be exported as
Chrome trace-event JSON, which `chrome://tracing` and Perfetto can load, and as a JSON metrics
snapshot built with `vx-json`.

Tracing is observability only. Nothing recorded here may feed back into simulation state:
timestamps come from the wall clock and differ between runs.

## API overview

```rust
vx_trace::set_enabled(true);
{
    vx_trace::span!("frame");                       // ends at the end of the block
    vx_trace::counter_add("voxels.edited", 128);
    vx_trace::histogram_record("mesh.ns", 52_000);
    vx_trace::gauge_set("queue.len", 3.0);
    vx_trace::instant("checkpoint");
}
vx_trace::set_enabled(false);
let chrome = vx_trace::take_trace().to_chrome_json();      // vx_json::Value
let metrics = vx_trace::metrics_snapshot().to_json();      // vx_json::Value
```

| Item | What it does |
|---|---|
| `is_enabled()`, `set_enabled(bool)` | The global switch: one relaxed `AtomicBool` load. Recording is off by default. |
| `span!("name")`, `SpanGuard::enter(name)` | A span that covers the guard's lifetime and becomes a Chrome `X` event. A span started while recording is enabled is recorded when it ends, even if recording was disabled in between. A span started while disabled is never recorded. The guard is neither `Send` nor `Sync` (a `compile_fail` doctest checks this), so a span always ends on the thread whose timeline it belongs to. |
| `instant(name)` | A thread-scoped Chrome `i` event. |
| `counter_add(name, u64)` | A saturating per-thread counter, summed over threads in the snapshot. Counters do not appear on the timeline. |
| `gauge_set(name, f64)` | Records the latest value, which the snapshot reports as the value most recently set on any thread, ordered by a global sequence number. Each set also becomes a Chrome `C` event. Non-finite values are counted in `dropped_non_finite` instead of being recorded. |
| `histogram_record(name, u64)` | Records a value in a `Histogram`: 65 fixed log2 buckets (bucket 0 = {0}, bucket k = [2^(k-1), 2^k - 1]), with exact `count`, `u128` `sum`, `min`, `max`, `mean`, `quantile_upper_bound` and `merge`. |
| `take_trace() -> Trace` | Drains the buffered events of all threads, including threads that have exited. `Trace { pid, threads: Vec<ThreadTrace { tid, name, events }>, dropped_events }`, with `event_count()` and `to_chrome_json()`. |
| `metrics_snapshot() -> MetricsSnapshot` | Aggregates counters, gauges and histograms over all threads without resetting them. `to_json()` gives `{"counters", "gauges", "histograms", "dropped_events", "dropped_non_finite"}` with keys sorted. |
| `reset_metrics()` | Clears counters, gauges, histograms and drop statistics. Buffered events are kept. |
| `set_max_events_per_thread(n)` | Caps each thread's buffer (default `DEFAULT_MAX_EVENTS_PER_THREAD` = 2^20 events, 40 MiB). Events beyond the cap are counted as dropped. |
| `now_ns()` | Monotonic nanoseconds since the trace epoch. |

### Chrome trace format

```text
{"traceEvents":[
  {"name":"thread_name","ph":"M","pid":P,"tid":T,"args":{"name":"worker-0"}},
  {"name":"frame","ph":"X","ts":12.5,"dur":3.25,"pid":P,"tid":T},
  {"name":"checkpoint","ph":"i","s":"t","ts":14.0,"pid":P,"tid":T},
  {"name":"queue.len","ph":"C","ts":15.0,"pid":P,"tid":T,"args":{"value":3.0}}],
 "displayTimeUnit":"ns","otherData":{"dropped_events":0}}
```

* `ts` and `dur` are microseconds since the trace epoch, written as fractional numbers with
  nanosecond resolution. They are exact up to 2^53 ns, about 104 days.
* `pid` is the OS process id. `tid` is a small sequential id assigned when a thread first
  records something, and each thread gets a `thread_name` metadata event.
* Within each thread, events are sorted by start time. On equal start times, the longer span
  comes first, so parents precede their children.

## Guarantees

* **Disabled cost.** Every recording entry point is `#[inline(always)]` and starts with
  `if is_enabled()`. When recording is disabled, nothing else runs: no clock read, no
  thread-local access, no allocation and no call. I checked this by inspecting the assembly
  of a scratch crate built with `--release` against this crate:
  * `counter_add` compiles to `movzbl` of the flag, then `testb`, then `je`, then `ret`.
  * `span!` compiles to the same flag load and branch at entry. Its guard stores a sentinel,
    and one more compare-and-branch runs at scope exit.

  The timing test below measures these paths at the same cost as the bare loop.
* **Thread safety.** Each thread records into its own `Mutex`-protected slot, which is only
  contended while `take_trace`, `metrics_snapshot` or `reset_metrics` is reading it. Data from
  exited threads is kept until it has been drained or reset. Tests check that 8 threads × 10,000
  operations aggregate exactly, and that when draining runs concurrently with recording, every
  event is drained once or counted as dropped.
* **Exactness.** Counters saturate at `u64::MAX`. Histogram sums are exact, using `u128`.
  Histogram merging is exact because the bucket boundaries are fixed. Dropped events and
  rejected non-finite gauge values are counted, never lost silently. The one exception is the
  case listed under limitations.
* **Determinism of output.** Snapshot JSON has sorted keys, and trace threads are ordered by
  `tid`. The recorded timestamps themselves are not deterministic.
* **Complexity.** A span, instant or gauge costs O(1) amortised: a `Vec` push. A counter or
  histogram update is one hash-map lookup keyed by the static name string, using FNV-1a.
  `take_trace` takes O(e log e) per thread to sort its e events. `metrics_snapshot` is linear in
  the number of (thread, metric) pairs.

## Measured cost

Command: `cargo test -p vx-trace --release --test trace -- --ignored --nocapture timing`.
Machine: 4-core Intel Xeon @ 2.30 GHz (AVX-512), Linux 6.18, rustc 1.97.0, workspace release
profile (thin LTO, codegen-units 1). Measured on 2026-12-15 on the working tree based on
commit 0c23055. Each figure is the best of 5 repetitions, with 20,000,000 iterations for the
disabled paths and 2,000,000 for the enabled ones (400,000 for spans). The test was run 3
times. The machine was shared with other build jobs (load average about 5.4), so the
enabled-path numbers in particular carry noise. The table gives the range over the 3 runs in
ns per operation:

| Operation | ns/op |
|---|---|
| empty loop (baseline) | 0.29 – 0.68 |
| `is_enabled()` alone | 0.50 – 0.81 |
| disabled `span!` | 0.39 – 0.68 |
| disabled `counter_add` | 0.70 – 0.77 |
| disabled `histogram_record` | 0.62 – 0.83 |
| enabled `span!` (two clock reads + buffered event) | 80.6 – 109.7 |
| enabled `counter_add` | 14.7 – 20.3 |
| enabled `histogram_record` | 15.4 – 20.4 |
| `now_ns()` (monotonic clock read) | 25.9 – 35.2 |

The disabled paths cannot be told apart from the baseline loop at this resolution, which is
below about 2 CPU cycles. An enabled span is dominated by its two clock reads plus the
per-thread mutex and buffer push.

## Test coverage

`tests/trace.rs` holds behaviour and thread-safety tests. They share process-global state, so
they are serialised by a test mutex.

* While recording is disabled, no event, counter or histogram is recorded.
* Nested spans have correct start, duration and parent-before-child order. The exported Chrome
  JSON is parsed back and checked field by field (`ph`, `ts`, `dur`, `s`, `pid`, `tid`,
  `thread_name` metadata).
* Spans that start while recording is disabled are never recorded. Spans that start while it
  is enabled are recorded even if recording is disabled before they end.
* 8 named threads × 10,000 iterations give exact counter, histogram (count, sum, min, max) and
  event totals. Exited threads are still reported. Distinct sorted `tid`s.
* Calling `take_trace` 200 times while 4 threads record spans: drained plus dropped events
  equal the number of spans recorded.
* Gauges report the globally latest value. Non-finite values are rejected and counted.
* Full buffers drop and count events.
* The snapshot JSON has an exact text form.
* `timing` (`#[ignore]`) prints the measurements above.
* Unit tests in `src/histogram.rs` cover bucket boundaries at every power of two, merging,
  quantile bounds, the `u128` sum beyond `u64` and the JSON form.

## Known limitations

* Names must be `&'static str`. Dynamic names and per-event arguments (Chrome `args` on
  spans) are not supported.
* Events recorded while a thread's thread-local storage is being destroyed (from other
  thread-local destructors at thread exit) are discarded without being counted.
* Counters are not exported to the timeline. Only gauges produce Chrome `C` events.
* Each thread buffers at most `set_max_events_per_thread` events, 2^20 by default, between
  drains. Beyond that, events are dropped and counted.
* Every enabled record takes the thread's own mutex. The mutex is uncontended in steady state,
  but the cost is in the enabled numbers above. There is no lock-free ring buffer.
* Timestamps come from the wall clock (`std::time::Instant`). They are not deterministic and
  must never influence simulation.
* Histogram quantiles are bucket upper bounds: within a factor of 2 of the true value, and
  never above `max`.
* Not implemented: async or flow events (`ph` `b`/`e`/`s`/`f`), span arguments, sampling,
  streaming export while recording, binary or Perfetto protobuf output, and per-category
  enable flags.
