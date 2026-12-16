# ADR 0018: Engine runtime: job system, tick pipeline, entity store, VXP

- **Status:** Accepted
- **Date:** 2026-12-15
- **Decides:** D3 (job system; determinism rules are in ADR 0002), D6 (entity store), D9 (VXP,
  replays, hash lanes); the tick pipeline of SYN §5.1; the thread plan.
- **Crates:** `vx-jobs`, `vx-entity`, `vx-reflect`, `vx-sim`, `vx-ctl`, `vxctl`, `vx-mcp`, `vxe`.

## Context

- **Ordered combine** [MEAS r06 P2]: a 2²⁴-element f32 sum with fixed 16 K-element chunks and an
  ordered pairwise tree gave 1 bit pattern over 1–4 threads × 10 runs (6.6 ms on 4 threads);
  rayon's `par_iter().sum()` gave 21 bit patterns in 40 runs (6.9 ms); rayon `par_chunks` with the
  ordered tree gave 1 pattern (6.7 ms).
- **Dispatch of 64 empty tasks on 4 threads** [MEAS r06]: own condvar pool 58–63 µs; rayon
  46–54 µs; a pure spinning pool 5,361 µs on the oversubscribed host. Up to 50 phases × 46–63 µs =
  2.3–3.2 core-ms per tick is unbudgeted fork-join overhead [EST c-skep H2]. c-skep M1 lists these
  dispatch costs as needing re-measurement.
- **Multi-threaded Ir is not bit-identical** (0.07–0.7% variation) [MEAS c-eng X3]; icount gates
  need an inline mode (ADR 0004).
- **Workers.** 06 uses W = cores − 2 (2 workers on a 4-core LOW machine); 07 and SYN §5.3 compute
  capacity as (cores − 1) × 16.67 × 0.75 (37.5 core-ms on LOW); a 4-way phase on 4 vCPUs with one
  shared core took 2.2–2.4× the single-thread time [MEAS r07]. Three reports use three
  denominators (c-eng E9).
- **ECS cost** [MEAS r06]: bevy_ecs 0.20 80 crates, 36.9 s clean; hecs 5 crates, 2.2 s. Entities
  number 10²–10⁴ while voxels number 10⁹–10¹⁰; 06 found no system needing archetype queries.
- **Blocking on late fixed-latency jobs** turns overload into hitches (c-skep M3); choosing the due
  tick per machine breaks cross-machine determinism (c-eng E1).

## Options considered

| Question | Options | Evidence | Chosen |
|---|---|---|---|
| Parallelism on simulation paths | rayon; **own pool, static decomposition, dynamic scheduling, ordered combine** | 21 vs 1 bit patterns at equal speed [MEAS r06] | **Own pool** (D3) |
| Long jobs | "apply when ready"; **fixed-latency jobs with a due tick** (06 N2) | rule 4 | **Fixed latency** |
| Entities | bevy_ecs; hecs; **typed tables** | 80 / 5 / 0 crates [MEAS r06] | **Typed tables** (D6) |
| Control surface | ad-hoc CLI; MCP only; **VXP JSON-RPC, MCP as a thin shim** | 06 §6.5 | **VXP** (D9) |
| Worker count | cores − 1; **cores − 2** | 06 §6.3; straggler 2.2–2.4× [MEAS r07] | **W = cores − 2** (SYN §5.1), see Follow-ups |

## Decision

### 1. Job system (`vx-jobs`)

- Work items (chunks, structures, islands) are listed in key (Morton) order; any worker may run any
  item; each result goes to its item's slot; slots are combined in index order
  (`for_each_ordered`). Results are independent of worker count (ADR 0002 §3).
- Fixed-size blocks and an ordered tree for float reductions; no `std::simd` in Class I code.
- **Fixed-latency jobs** (`launch_fixed(due, …)`): the result becomes visible exactly at tick
  `due`. The due tick is computed from `SimProfile` values and the job's deterministic work
  estimate, never from measured time (R1; c-skep M3 (a)). If the job is not done at `due`, the tick
  blocks, the `sim_stall_ms` meter records it and the frame counts as a hitch.
- **Inline mode** (W = 0: items run on the caller in item order, no spinning) for icount gates;
  spin limits are counted in iterations (c-eng E12).
- **Schedule fuzzing** in test builds: steal order, worker count and claim order randomised from a
  fuzz seed; replays must hash identically (07 N4).
- At most 50 fork-join phases per tick (06 §3.3); work/span recorded per job (ADR 0004 §8).
- Priorities: tick work first; a background queue below tick priority for streaming, generation,
  L3 refresh and GI cache work; streaming jobs are ≤ one chunk or region (≈ 2 ms per LOD0 chunk
  [MEAS r05]) so preemption at task boundaries is ≤ 2 ms (05 §6.9).

### 2. Threads

- Platform/main thread: input, tick orchestration, interpolation, GPU submission; ≤ 4 ms per frame
  (≤ 3 ms at 120 Hz), PF-3 (SYN §5.3). Amended by ADR 0021 §6 rules 2 and 5, §7.4: it calls
  `flush(&view)` once per platform-loop iteration, after that iteration's ticks and also when no
  tick ran; `flush` publishes the stash and serves a pending image request, and an image built
  there counts against PF-3. It runs the render consumer, whose merges and copies are jobs.
- W = cores − 2 workers (SYN §5.1, 06 §6.3).
- 2–4 blocking I/O threads that never compute (05 §6.9).
- One real-time audio thread owned by `vx-audio` (ADR 0016).

### 3. Tick pipeline (`vx-sim`, SYN §5.1)

Fixed 60 Hz; each tick is a function of (previous state, `TickInput`, `SimProfile`):

| Step | Work |
|---|---|
| T1 | commands (sorted by source, seq), gameplay, scripts, AI; focus points update `vx-lod` windows |
| T2 | edit admission and slicing; far edits → fixed-latency jobs (ADR 0010) |
| T3 | `vx-world` apply: brick COW, masks, chunk distance field, mass ledger, `EditReport` |
| T4 | `vx-struct`: BCG L0 → L1 → L1.5 → L2 jobs → fractures → bake → new bodies (ADR 0012, 0015) |
| T5 | `vx-rigid`: TGS-Soft, point shells, CCD, contact events |
| T6 | `vx-fields`: granular, water, fire; ledger check |
| T7 | `vx-nav` repairs, `vx-anim` poses |
| T8 | state-hash lanes, replay ring, work meters |
| T9 | publish epoch E(N) (ADR 0006) |

Amended by ADR 0021 §5, §6: T9 is `finish_tick` (read content once, build E(N), publish without
waiting, serve an image request); `settle` runs only after the last tick and in offline runs.

Commands are journaled before they take effect (ADR 0017). RNG is counter-based:
`rng(seed, tick, stream, index)` (06 §6.3).

### 4. Entity store (`vx-entity`, D6; 06 §6.2)

- `EntityId { index: u32, generation: u32 }`, never reused within a session's replay.
- One `Table<T>` per entity kind: dense ids and rows in spawn order with swap-remove, plus an
  index→row slot map; `SideTable<C>` sparse sets iterated in dense order. No archetype moves, no
  change detection.
- Records are declared with `vx_reflect::record!` (`macro_rules!`): defaults, strict JSON I/O,
  JSON Schema 2020-12 with units, field-path access. Binary snapshot encoding is explicit and
  versioned (declaration order, little-endian integers, floats as raw bits) (06 §6.4).

### 5. VXP control protocol (`vx-ctl`, D9; 06 §6.5)

- JSON-RPC 2.0, one object per line on stdio; a socket transport with the same framing. Logs on
  stderr.
- Requests are served between ticks against the last completed tick's state. Every mutating call
  becomes a `Command` stamped with the tick it applies at (tick + 1) and is recorded, so every
  agent session is a replay (06 N3).
- Namespaces: `rpc`, `engine`, `sim`, `world`, `entity`, `render`, `perf`, `replay`, `snapshot`,
  `config`, `gen`, `nav`, `audio`, `test` (06 §6.5 table).
- `render.capture` and other presentation calls never change simulation state (B-DET-2 (i),
  ADR 0007).
- Errors: JSON-RPC codes plus engine codes in −32000…−32099, each with `data.path`.
- VXP is compiled out of release builds unless the game opts in. MCP is an optional thin shim
  (`vx-mcp`); `vxctl` is the CLI client.

### 6. Hash lanes and replay (06 N5, N4)

- The state hash is a vector: one 64-bit lane per subsystem and one per 64³ chunk group, updated
  incrementally from dirty lists. A divergence is located to one tick and one subsystem by
  bisection.
- Replays store input streams with per-tick lanes and are verified at 1, 2 and 4 threads in debug
  and release (06 §6.6). Every fixed bug adds a replay.
- Counterfactual hot restart (snapshot at t − N, rebuild, replay, diff lanes) is a tooling feature.

## Consequences

**Positive**

- Bit-identical simulation for any worker count; agent sessions are portable regression tests.
- Entity code imposes no cost on voxel code; no proc macros in L0–L2.

**Negative**

- Own job system, entity store and protocol to maintain.
- Blocking on a late fixed-latency job is a visible hitch by design.
- W = cores − 2 leaves 2 workers on LOW (c-eng E9).

**Follow-ups**

- One capacity formula for ACCEPTANCE.md (c-eng E9): SYN §5.1 uses W = cores − 2 workers, while
  SYN §5.3 computes capacity as (cores − 1) × 16.67 × 0.75; B-TICK uses W = 2. The lead must
  reconcile them (open, README). Settled by ADR 0019 L6: the thread plan stays (W = cores − 2);
  the main/sim thread executes tick jobs alongside the workers, so `vx-jobs` must let the
  submitting thread help execute its batch until the batch completes. Tick capacity is
  C = (W + 1) × 16.67 ms × u = (cores − 1) × 16.67 ms × u, with u = 0.75 until B-PAR-1 measures
  it; the audio real-time thread is outside C.
- Re-measure dispatch costs with `vx-bench` (c-skep M1); B-ARCH-5 (entity store vs hecs vs
  bevy_ecs).

## Verification

- M0 exit gate (3): `vx-jobs` ordered-combine test gives 1 bit pattern over 1,000 runs with 1–7
  workers and schedule fuzzing.
- **B-DET-2 / B-SIMD-DET** (ADR 0002); **B-TICK** (ADR 0004).
- M7 exit gates: (1) a VXP JSONL session replays DS4 with identical state hashes; (2) hash-lane
  bisection locates an injected divergence to the exact tick and subsystem; (3) every acceptance
  criterion with Here = c runs in CI with work meters asserted.

## Supersedes / Related

- Supersedes 06 N2's "tick waits; due tick per job class" where it conflicts with R1 (due ticks
  from work estimates) and 06 §6.6's ±1% Ir gate (ADR 0004).
- Related: 0002, 0003, 0004, 0010 (far edits), 0012 (L2 jobs), 0016 (audio thread), 0017
  (journal, snapshots).
- Amended by ADR 0026 (L49: M0 gate 3's wording in Verification).
- Amended by addition by ADR 0025 (§3 and §6: material `SetConfig` rows staged in T1 and applied
  atomically, in force from the next tick, and a material hash lane at T8, rules 45–47; §5 read by
  rule 51: a presentation-table change is a presentation call recorded in the presentation log);
  accepted as amendments by addition by ADR 0029 (L57).
