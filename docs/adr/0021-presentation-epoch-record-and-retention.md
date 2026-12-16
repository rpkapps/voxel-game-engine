# ADR 0021: Presentation epochs: record, byte ownership, retention and coalescing

- **Status:** Proposed. In force for the M1 implementation of `vx-epoch`; revisable in place until
  the M1 freeze (like ADR 0020). Every revision is listed under "Revision history". At the freeze
  (SYN §6 M1 gate 5) it becomes Accepted; later changes need a superseding ADR (AGENTS.md rule 5,
  ADR 0003 §2). Its amendments of other documents are in force now ("Supersedes / Related").
- **Date:** 2026-12-16 (revision 7)
- **Decides:** what ADR 0006 §6, ADR 0020 §8 and the TODOs of ARCHITECTURE §5.3 and §6.4 leave to
  this ADR:
  - the epoch record, its types and its M1 subset (§1, §2);
  - the place and the extension rule of the later parts, and the ids the M1 freeze reserves for
    them: events (audio events and `BuildFx` records), bodies, environment state (sun and
    weather), field slices and attribute planes; light-change regions are derived, not stored
    (§3);
  - who owns the bytes a lagging consumer needs, with memory and CPU costs (§4);
  - production at T9 (§5); publication, retention with a minimum window, the memory budget and
    overload (§6);
  - how render, lighting, the audio worker, the real-time audio thread and VXP take epochs, and
    120 Hz interpolation (§7);
  - coalescing as a pure, associative merge that equals applying the epochs in order (§8);
  - the atomicity invariants behind B-ATOM-1 and DE-6 (§9);
  - determinism, the digest, the decoder and the inspection form (§10);
  - slice-group epochs and far edits (ADR 0010 §3, §4) (§11);
  - ARCHITECTURE §6.4's TODO: `EventKind` lives in `vx-epoch` (§3);
  - ADR 0020's open `GpuDelta`: there is none; the renderer derives its GPU work from the
    transition it froze (§7.4).
  - It leaves open, each with a milestone and a deciding benchmark, the items of §12.
- **Contract crate:** `vx-epoch` (L1). Its dependencies stay `vx-core` and `vx-voxel`
  (ARCHITECTURE §3). This ADR adds `apply_seq`, the trait `epoch_view::PresentationView` and the
  type `LogicalEntry` to `vx-voxel` (§5). `vx-voxel` names no `vx-epoch` type.
- **Inputs:** two independent drafts, A ("simplest correct contract first") and B ("the
  lifecycle's worst cases"), and an executable model of this decision (Verification, "Model").
  "Options considered" gives the judgement per question. Revision 2 resolves two adversarial
  reviews of revision 1, "contract" (21 findings) and "lifecycle" (9 findings). Revision 3
  resolves the items that two independent checks of revision 2 left open. Revision 4 resolves
  two checks of the committed revision 3, "content" and "integration", and applies the lead's
  rulings on them. Revision 5 resolves the re-check of revision 4, and revision 6 the two low
  findings of the re-check of revision 5. Revision 7 answers ADR 0024's amendment requests AR-01
  to AR-05 and applies the errata of `vx-epoch`'s implementation and its two independent reviews.
  "Revision history" lists what changed.

## Context

Tags follow the ADR README. `[DERIVED ADR 0021]` marks arithmetic done here from tagged inputs.
`[MEAS ADR 0021]` marks a check run for this ADR; its command is given next to it. The scripts
and their recorded outputs are committed with this ADR under
`docs/research/prototypes/proto-adr0021/` (Follow-ups). `[ALLOC ADR 0021]` marks a budget this
ADR allocates: a number to judge against, not a prediction. The ADR README lists that tag form
from this ADR on (amendments table).

**What is fixed.**

- D10, ADR 0006 §6: each tick publishes one immutable epoch. Render, lighting and audio consume
  whole epochs. The renderer switches to an epoch only when all its uploads are resident, so a
  budget overflow delays the whole epoch. Extraction and bake deltas outrank streaming. Rendering
  may interpolate E(N−1)..E(N) at 120 Hz. Data flows simulation → epoch → presentation only
  (ADR 0002 §1).
- ADR 0020 §8: each `vx-voxel` apply returns an opaque `PresentationDelta` with Morton-sorted
  lists `changed` (key, id, generation, `block_mask`), `retired`, `allocated` (also in
  `changed`), `exposure_changed` (the conservative rule) and `changed_entries` (logical entry
  changed; a Node at both ends is never listed). An accessor documented "for `vx-epoch` only",
  enforced by a source-scan test, is the only way in.
- ADR 0020 §6: a commit pass retires ids, then allocates lowest-free ids; a retired id can be
  reused in the same pass. Generations are `u16`: allocation sets old + 1, and a brick with a net
  content change gets + 1 once per apply. A pair (id, generation) recurs after 65,536 changes.
- ADR 0020 §4, §6: a Uniform chunk's brick at N2 index i has id B + i. Edits never create a
  Uniform entry; only the world builder writes one, on a fresh allocator. Uniform → Node keeps
  the ids B + i.
- ADR 0018 §3: T9 publishes E(N). Several steps of one tick apply edits: T3 edits, T4 extraction
  and bake (ADR 0015 §5), T6 granular write-back (ADR 0013 §2). From M4 on, one tick can hold
  several applies. ADR 0018 §5: VXP requests are served between ticks.
- ADR 0018 §2 and PF-3: the platform/main thread runs input, tick orchestration, interpolation
  and GPU submission in ≤ 4 ms per frame; there is no separate render thread. ME-5 bounds its
  heap allocations per frame.
- ADR 0016 §5 and AU-8: the real-time audio callback never locks, allocates or frees; its
  handoffs are SPSC rings and triple buffers. ADR 0016 §1, §3 and AU-7: the audio render is a
  pure function of the event stream, the listener path and the tier configuration, with
  event-time geometry, and real-time and offline renders are identical.
- AGENTS.md rule 4, R1 and DT-6: nothing in the simulation depends on presentation; hash lanes
  are equal with no camera, another camera path and interleaved `render.capture` calls.
  ADR 0002 §2, ADR 0004 §3 and PH-4: overload responses read only deterministic work meters, and
  CI asserts every meter ≤ cap every tick.

**Why a lagging consumer is normal.**

- Upload caps are 8 / 16 / 32 MB per frame (ADR 0011 §5).
- A 10-building block (B-FRAME-1) needs ≈ 48–127 MB of uploads: 6–16 frames on LOW, 3–8 on MID
  and 2–4 on HIGH [EST c-dest F3].
- The simulation keeps publishing during those frames. A consumer that read the live world when it
  finally processed epoch N would see a later tick than the one it shows: ghost or hole voxels
  (c-dest F3).
- A consumer that keeps up on average can still miss tick intervals: PF-1 allows a 2T frame at
  its maximum, and a slow tick is followed by catch-up ticks that publish within milliseconds
  (fixed 60 Hz ticks, ADR 0018 §3).

**Sizes and speeds.**

- DE-3 converges ≤ 64 k bricks within ≤ 30 ticks (ADR 0019 L13): 64,000 ÷ 30 ≈ 2,133 bricks per
  tick [DERIVED ADR 0021]. ADR 0022 L39 costs that edit work at 2.1–3.8 LOW core-ms per tick
  [DERIVED ADR 0022 from ESTIMATE c-eng E3].
- A mixed brick's B8P payload is ≈ 87–133 B [MEAS r01]. The largest canonical payload is
  1,092 B: 4 B header, 64 B `occ`, 1,024 B of indices (ADR 0020 §3) [DERIVED ADR 0021].
- 03's test building has 27,648 non-empty bricks [MEAS r03].
- A CPU memcpy runs at ≈ 10 GB/s: 16 MB ≈ 1.6 ms [EST c-gpu F4].
- A dirty chunk re-encodes 16–87 KB where its changed brick needs ≈ 0.1 KB [EST c-dest F2].
- Record sizes of §2 [MEAS ADR 0021]: `BrickKey` 16 B, a `retired` pair 20 B, `Changed` 36 B,
  `Kept` 28 B, `LogicalEntry` 8 B, an `entries` pair 24 B. Command, run in
  `docs/research/prototypes/proto-adr0021/`:
  `rustc --edition 2021 -O sizes.rs -o sizes && ./sizes`, where `sizes.rs` declares §2's types
  with `std` only and prints `size_of`; rustc 1.97.0, `x86_64-unknown-linux-gnu`, the container
  of AGENTS.md §3, 2026-12-16. The script reads nothing from the repository; revision 1 ran it at
  commit `ffdd4b8` and revision 2 re-ran it at commit `2f48f7d` with the same output.
- Two lists besides `changed` can be large [MEAS ADR 0021; scripts from the lifecycle review,
  re-run]:
  - A Uniform → Node conversion lists every unchanged non-empty brick of the chunk as `kept`
    `REPRESENTATION` (up to 511 × 28 B ≈ 14.3 KB per chunk). For a long tunnel through Uniform
    ground (ADR 0020 §7 capsule membership), radii 0.1 / 0.25 / 0.5 / 1 m give 20.3 / 6.9 / 1.8 /
    6.3 such records per changed brick: 1.21 / 0.41 / 0.11 / 0.38 MB per tick at 2,133 changed
    bricks. Command: `python3 -I representation_records.py` (0.02 s).
  - A chunk that turns non-empty rewrites every Empty entry whose AADF box (ADR 0020 §5) contains
    it, at 24 B each. On W-TG's extent (64 × 8 × 64 chunks) over flat ground of 2–3 chunk layers
    (a stand-in; W-TG's height field is not modelled), one chunk rewrites 4,804–5,765 entries
    (115–138 KB) and a 4-chunk wall 5,266–6,320 (126–152 KB); emptying a ground chunk rewrites
    none. A ±15-chunk box holds at most 7,688 entries (184.5 KB). Command:
    `python3 -I aadf_entries.py` (5.8 s).
- A consumer pull clones `Arc`s under the log's mutex. Hold time per pull [MEAS ADR 0021], four
  runs of 10⁶ uncontended pulls on one thread:
  - 1 epoch: p50 81–82 ns, p99 101–110 ns, p99.9 136–176 ns, mean 123–152 ns;
  - 64 epochs: p50 514–517 ns, p99 522–712 ns, p99.9 4.0–4.7 µs, mean 683–841 ns;
  - max 4.1–13.4 ms: the holder preempted. The container's load average was ≈ 16–17 on 4 cores
    from other work during the runs, so the tails are upper values here; preemption on the
    owner's machine is not measured.
  - Command: `rustc --edition 2021 -O -C target-cpu=x86-64-v3 lockhold.rs -o lockhold &&
    ./lockhold`, rustc 1.97.0, 2026-12-16; the script reads nothing from the repository.

**Memory and layering.**

- Before this ADR, ARCHITECTURE §8.3 had no row for epochs, and the RAM reserve was 1.05 / 2.15 /
  3.1 GB on LOW / MID / HIGH [ALLOC SYN §5.4].
- `vx-epoch` is a contract crate (ADR 0003 §2). Its planned dependents are `vx-world`, `vx-sim`,
  `vx-light`, `vx-render`, `vx-audio-synth`, `vx-audio-prop` and `vx-audio` (ARCHITECTURE §3), and
  by this ADR `vx-test`, `vxe` and `vx-ctl` (§10.4). None exists yet, so a change today rebuilds
  no other crate. A 12-crate cascade took ≈ 1 s on synthetic code [MEAS r06]; the real cost is
  not measured (B-ARCH-3).
- `vx-voxel` already depends only on `vx-core`, and `vx-epoch` on `vx-voxel`. A type that both
  `vx-voxel`'s view and the epoch record use must therefore live in `vx-voxel` (ADR 0003 §2
  rule 1, ADR 0019 L3: the crate graph is acyclic).

## Options considered

The drafts were judged question by question against the accepted ADRs. Every number of either
draft was checked against its source; the table notes where a draft's number was wrong or
unsourced and what replaced it. Q9–Q12 are revision 2's questions, raised by the reviews;
Q13–Q14 are revision 3's, raised by the checks of revision 2; Q15–Q17 are revision 7's, raised
by ADR 0024's amendment requests and by `vx-epoch`'s implementation and its reviews.

**Q1. The record**

| Option | Evidence | Verdict |
|---|---|---|
| A: `bricks` (with `allocated`), `retired`, `exposure`; images list every brick, Uniform chunks included | Explicit Uniform bricks cost 512 × 36 B ≈ 18 KB per Uniform chunk per image [DERIVED ADR 0021]. A needs them because its transitions say nothing about the unchanged bricks of a Uniform chunk that turns Node | Rejected as a whole; `from: Option<u64>`, the typed `LogicalEntry`, the `apply_seq` guard and the access scan are kept |
| B: `changed` (with `born`), `retired`, `kept` (EXPOSURE, REPRESENTATION); images imply Uniform chunks' bricks | `born` makes a re-born key visible after any merge, and `born ⇒ mask 0xFF` makes folded images equal real images byte for byte (P5). B's flaw: its kept entries carry content, and an exposure-kept brick inside a still-Uniform chunk breaks P5 when merged onto an image | **Chosen, with two fixes:** EXPOSURE carries no content; normalization onto an image drops bricks of Uniform chunks (§8.3). The model found no counterexample (Verification) |

**Q2. Ownership of the bytes a lagging consumer needs**

| Option | Evidence | Verdict |
|---|---|---|
| (a) Consumers read the live world | Torn: the world is at a later tick (c-dest F3); a concurrent read needs a lock the simulation would wait on | Rejected |
| (b) **Each epoch owns a copy of the content at `to` of every brick it lists** (A), read once at T9 (B) | ≈ 0.26–0.36 MB per tick of `changed` records and payloads at the DE-3 rate; the payload copy is ≈ 0.5–1.4% of the edit work it accompanies (§4) [DERIVED ADR 0021]. A's own figures used 87–230 B; 230 B is 02's GPU record, not a B8P payload (c-dest F3), so this ADR uses 87–133 B [MEAS r01] | **Chosen** |
| (c) Reference-counted immutable payload blocks shared by the store and the epochs (B's `PayloadRef`) | Saves (b)'s copy. Costs a counted block per mixed brick in every store: ≥ 16 B with a plain `Arc` [RECALLED: two `usize` counters], 12–18% on 87–133 B [DERIVED ADR 0021]. A stalled consumer pins superseded blocks in the simulation's RAM; B needs a superseded-bytes counter, a retarget protocol and an uncapped pending form to bound it. A last drop on a consumer frees simulation-pool memory there | Rejected for M1–M6; a pre-registered re-check (§4) |
| (d) Versioned store keeping old versions until every consumer passes them | (c)'s coupling plus per-consumer cursors in the store | Rejected |
| (e) Whole-chunk content per touched chunk | 16–87 KB per dirty chunk against ≈ 0.1 KB [EST c-dest F2] | Rejected |

**Q3. Publication and retention**

| Option | Evidence | Verdict |
|---|---|---|
| Triple buffer (06 §6.3) | Keeps the newest value only: lossless for state, lossy for deltas | Rejected for deltas; body poses are state and merge "later wins" (§3) |
| B: a linked chain with per-consumer cursors; nodes after the oldest cursor retained; consumers fold | Memory follows the slowest cursor: if no presentation thread runs, the chain grows at the epoch rate (B's own "Assumption", §6.4). Bounding it needed C_sup = 64 MiB, retargets and a "not capped" pending form | Rejected; its consumer classes, binary-counter folding, pose pair and SPSC audio ring are kept |
| **A: one bounded shared log; the producer only `try_lock`s during a tick; consumers pull and fold; a consumer past retention restarts from an image** | Producer cost O(1) per tick beyond building the epoch; memory bounded whatever consumers do (§6; the model's stall sweep, Verification) | **Chosen**, with the stash given its own budget (A left it at "64 epochs", unbounded in bytes), a minimum window (Q9) and a flush (Q10) |
| Lock-free ring with atomic pointers | Needs `unsafe`, a reclamation scheme and Miri | Rejected: a mutex the producer only `try_lock`s never blocks it |

**Q4. The merge**

| Option | Evidence | Verdict |
|---|---|---|
| A: per-key table over (r, e, x) with a composability check | Correct on A's exhaustive check, but three interacting fields | Rejected as the formulation |
| **B: per-key fragments (start, end, gen, content, born, chg, mask, flags); each field a monoid; one adjacency check** | Shorter rules. The model shows B's two extra rules (mask reset at a new lifetime, flags cleared by a change) give identical results on every pair and triple, so this ADR drops them (§8.2). Per-key rules cannot see one id at two keys; the merge adds an id check (§8.6 P1) | **Chosen**, proved with A's exhaustive method and a two-key extension (V4) |

**Other questions**

| Question | Options | Verdict |
|---|---|---|
| Q6 inspection form | A: `to_json` in `vx-epoch`, adding a `vx-json` dependency; B: a read API in `vx-epoch`, JSON written by `vx-ctl` (M7) | **B**: the contract crate keeps two dependencies; JSON is needed only from M7 |
| Q7 slice-group epochs | (a) hold a bulk edit back until its last slice; (b) **each tick's epoch carries the slices applied that tick** | **(b)**, both drafts: (a) breaks DE-3's ≤ 2 frames and would show a detached body before its cut (DE-5 (i)) |
| Light-change regions (04 §6.7) | stored list of `EditRegion`s; **derived by `vx-light`** | **Derived**, both drafts: one source of truth |
| Id reuse hold-back (ADR 0020 §6, "while frames are in flight") | a hold-back timed by presentation; **none: C4 orders the writes** | **None**, both drafts: a frame-timed hold-back would make ids depend on presentation |
| Audio event loss | B: unbounded pending log for a stalled worker; A: events past retention are lost and counted | **A's**, with B's offline consumer that loses nothing: events are lost only after `Lagged`, which a worker fewer than W ticks (≈ 133 ms) behind never gets (§6 rule 3); the loss then reaches up to the restart image's tick and is counted and logged as a defect (§7.5) |
| Q5 atomicity | A: invariants I1–I7 on what a consumer shows; B: record invariants R1–R4 and consumer rules C1–C8 | **Both**: A's invariants (§9) with B's consumer protocol (§7.2), each mapped to a test |
| Q8 verification | A: V1–V18 with "catches" notes; B: P1–P5 and B-EPOCH-1 with stall scripts | **Merged** (Verification); B-EPOCH-1 from B; the model's checks as evidence |

**Revision 2 questions**

| Question | Options | Evidence | Verdict |
|---|---|---|---|
| Q9 One large epoch (lifecycle review) | (a) revision 1: byte budgets, the newest epoch always kept; (b) larger budgets; (c) **the newest W epochs are never evicted or dropped for bytes** | With (a), one epoch above 24 MiB evicts every older one, and the next tick evicts it: a consumer that misses one pull resyncs, and a stashed large epoch is dropped as soon as one more is stashed. The model's sweep (Verification) finds resyncs for W = 1, 2 and 4 and none for W = 8. (b) cannot help: one tick's epoch can exceed any fixed budget (§6 rule 4) | **(c), W = 8** (§6 rule 3) |
| Q10 A stashed epoch when ticks stop (both reviews) | (a) revision 1: published only by the next `publish`; (b) **`flush()` with `try_lock` once per platform-loop iteration, `settle()` with a blocking lock after the last tick and in offline runs; offline consumers may take E(N) from `finish_tick`** | With (a) the last epoch of a run, or the epoch before a pause, can stay invisible indefinitely, and an offline consumer that reads the log can deadlock with its runner. The model's stop and pause checks pass with (b) (Verification) | **(b)** (§6 rule 2, §7.1) |
| Q11 Audio geometry and events (both reviews) | (a) revision 1: geometry coalesces, events stream, the worker stops pulling while the ring is full; (b) separate cursors, geometry ahead of events; (c) **one cursor in lockstep; a fold only over event-free epochs; hold and resume on a full ring; drops only when the worker falls behind by more than a horizon** (revision 3 sets the criterion, Q14) | (a) and (b) let an event meet the geometry of another tick (AU-7; ADR 0016 §1, §3). (a) also lets a real-time stall push geometry out of retention: in the model the revision 1 worker resyncs under a 5 s real-time stall and (c) does not; (c) drops 458 records where revision 1 loses 465 events (Verification) | **(c)** (§7.5) |
| Q12 Resync uploads (lifecycle review) | (a) re-upload the whole image; (b) **skip bricks with equal (key, id, generation) when fewer than 65,536 applies separate the two states** | Each apply raises an id's generation at most once (ADR 0020 §6). The model checks the rule and finds equal triples with different content beyond the bound (Verification) | **(b)**, with (a) as the fallback (C6) |

**Revision 3 questions**

| Question | Options | Evidence | Verdict |
|---|---|---|---|
| Q13 An image request while no tick runs (both checks) | (a) revision 2: only `finish_tick` serves a request; (b) a separate `serve_image(&view)` that the driver calls after tick-free iterations and after `settle`; (c) **`flush(&view)` and `settle(&view)` serve a pending request after they publish, as `finish_tick` does** | With (a) a consumer that meets `Lagged` during a pause or after the last tick never restarts, and V14 cannot finish: in the model, three such cases stay unserved for 1,000 tick-free iterations. (c) serves each at the first or second tick-free `flush` (Verification, "Images while no tick runs"). (b) would too, but adds a call the driver must not forget; (c) needs none, because the driver already calls `flush` every iteration. (b) and (c) both build on the platform loop: with (c), `flush` serves every request that `finish_tick` did not, also in the tick-free iterations of a running simulation (at 120 Hz, about every second frame), so with T9 off the main thread image builds move onto it (PF-3, §6 rule 2) | **(c)** (§6 rules 2 and 5) |
| Q14 When the audio worker drops records (lifecycle check) | (a) revision 2: after H jobs in which the real-time thread drained nothing, an empty ring included; (b) the same, counted only while the ring holds records, or a cursor more than H ticks behind; (c) **only a cursor more than H ticks behind the newest published epoch, with the ring full** | (a) drops bursts after quiet periods although the real-time thread is healthy, and a slow real-time thread never trips it, so the worker resyncs from an image. In the model (Verification, "Audio horizon"), (b) and (c) both drop nothing in the burst cases and resync in no case. (c) has one criterion, which bounds the worker's lag, and with the pulled `Arc`s kept, its retention; it needs no drain counter | **(c)** (§7.5) |

**Revision 7 questions**

| Question | Options | Evidence | Verdict |
|---|---|---|---|
| Q15 How later parts enter the frozen format (AR-01 to AR-03) | (a) revision 6's §10.2 item 5: each later part raises the format number; (b) reserve tags now, frame each later part with its own layout version, and let a decoder skip a part it does not know; (c) **reserve tags now, frame each part with a layout version, write a part only if non-empty, and reject (never skip) a part whose layout the decoder lacks** | (a) changes every stream and digest of M1 (V11's goldens, recorded fakes) when the first later part arrives, and AR-02 asks for it only because revision 6 said so. (b) would return an epoch without the skipped part, which re-encodes to other bytes with another digest (V12) and lets a consumer apply one part of a transition without the others (I2). With (c) a voxel-only epoch keeps its bytes, and a stream with a later part exists only where its layout does. The model frames its events and bodies this way: 60 real epochs round-trip, 9 reserved-part streams and 251 trailing-byte streams are rejected, and a control shows that skipping changes the stream and the digest (Verification, "Model") | **(c)** (§3 "Reserved at the M1 freeze", §10.2 item 5, §10.3) |
| Q16 Transitions that disagree with the representation (review finding F3; implementation deviation 2) | (a) revision 6: the `Mirror` admits them, and P1 and P3 fail for them; (b) restrict P1 and P3 to transitions consistent with the image's representation, in words; (c) **make the consistency a precondition of applying (§8.5 steps 2 and 6, I4) and have normalization refuse what would break VR9 (`MergeError::Representation`)** | No world produces these transitions (`vx-voxel` retires every brick of a chunk it empties and lists every brick of a chunk that leaves Uniform), so (c) refuses nothing the producer emits: every test on the producer's epochs passes unchanged, and the exhaustive check's one-key states gain an anchor brick that keeps their chunk Node, with unchanged counts (V4). With (a), for a Node chunk set Empty without retiring its bricks and for a chunk made Node with no brick, `merge` returned an image that fails VR9 in release builds and panicked in debug builds; for the other cases it returned a valid image or `MissingContent` (§8.6 P1). (b) leaves the reference consumer admitting states no consumer can reach. Under (c) the crate's perturbation test finds 0 panics, and every admitted case satisfies P1 and P3 (`review_independent`); the model's 12 directed transitions: 8 refused, 3 admitted with P1 and P3, and revision 4's consumer, as a control, admits all 8 and fails P1 or P3 for each | **(c)** (§8.3, §8.5, §8.6 P1, §9 I4) |
| Q17 A waiting image whose continuation the queue evicts (review finding R-1) | (a) revision 6: only a stash drop loses the continuation, and the model asserts that nothing else does; (b) keep the continuation by sizing the stash below the queue; (c) **drop the image, set the flag again, count it, and build the next image in the same call** | The stash reaches the queue together with the new epoch, so 64 stashed epochs and E(t + 1) exceed the queue's count, and the stash's newest W are kept whatever their bytes: the assertion is reachable with the M1 budgets, and the crate's release build lost the request (the image went to the slot and was dropped in the same drain, with the flag cleared). (b) cannot help: the count alone overflows. The model's (e) check: with (c) the T9 that gets the lock drops I(101), sets the flag and builds I(166); revision 4's put loses the request (Verification, "Model") | **(c)** (§6 rule 5) |

## Decision

### 1. Terms

- **S(t)** is the simulation state after tick t. S(0) is the state built before tick 1.
- A **transition** goes from the state at `from` to the state at `to`. Every value of type
  `Epoch` is one:
  - the **tick epoch** E(N) goes from N − 1 to N; T9 of tick N publishes it;
  - an **image** I(N) goes from the empty world (`from = None`) to N;
  - a **fold** F(a..b) of E(a), …, E(b) goes from a − 1 to b. The fold of I(a − 1), E(a), …,
    E(b) is an image at b.
- A **consumer** turns transitions into its own state. `Mirror` (§8.5) is the reference
  consumer.
- "Key" means `BrickKey` or `ChunkKey` (ADR 0020 §1). Lists are sorted by key in ADR 0020 §1's
  Morton order.
- A brick's **lifetime** at a key runs from the allocation of its id to its retirement
  (ADR 0020 §6). A key can hold several lifetimes inside one transition.
- The **extent** is the world's chunk-aligned LOD-0 extent, `vx_voxel::Extent` (ADR 0020 §4).

### 2. The record (M1)

```rust
pub struct Epoch {                 // immutable once built; Send + Sync; shared as Arc<Epoch>
    from: Option<u64>,             // None: an image, from the empty world
    to: u64,
    voxel: VoxelPart,              // the only part in M1 (§3)
}
pub struct VoxelPart {             // each list strictly increasing by key
    retired: Vec<(BrickKey, BrickId)>,
    changed: Vec<Changed>,
    kept: Vec<Kept>,
    entries: Vec<(ChunkKey, LogicalEntry)>,
    payloads: Vec<u8>,             // canonical B8P payloads of `changed`, in record order
}
pub struct Changed { key: BrickKey, id: BrickId, generation: u16, mask: u8, born: bool,
                     content: BrickContent }
pub struct Kept { key: BrickKey, id: BrickId, generation: u16, flags: u8,
                  uniform: Option<MaterialId> }       // Some iff flags has REPRESENTATION
pub enum BrickContent { Uniform(MaterialId), Payload { offset: u32, len: u32 } }
pub enum LogicalEntry {            // defined in vx-voxel (§5), re-exported by vx-epoch
    Empty { aadf: [u8; 6] },       // +x, −x, +y, −y, +z, −z (ADR 0020 §4); each 0..=15
    Uniform { material: MaterialId, base: BrickId },
    Node,                          // the node reference is store-internal and absent
}
pub const EXPOSURE: u8 = 1;
pub const REPRESENTATION: u8 = 2;
```

`LogicalEntry` is `vx_voxel::LogicalEntry` (§5), re-exported; the other types are `vx-epoch`'s.
Fields are private; consumers read them through `EpochRead` (§10.4). The generation field is
`generation`, because `gen` is a reserved keyword in Rust 2024 (revision 7).

**Meaning, per key K, over the transition:**

- **`retired`** holds (K, x) iff K held brick x at `from` and that lifetime ended in the
  transition: K is empty at `to`, or K was emptied and filled again (then K is also in `changed`
  with `born`).
- **`changed`** holds K iff K is non-empty at `to` and its content changed or its lifetime began
  in the transition (`born`).
  - `id`, `generation` and `content` are those at `to`.
  - Bit i of `mask` is set iff N2 block i changed during the brick's current lifetime inside the
    transition. It is the OR over applies, not a net diff (§8.2).
  - `born` implies `mask = 0xFF`: a new lifetime has no history. For allocated bricks this
    replaces `PresentationDelta`'s mask, in the epoch only.
- **`kept`** holds K iff K is non-empty at `to`, is not in `changed`, kept its content, and needs
  attention anyway. It carries the unchanged id and generation.
  - `EXPOSURE`: ADR 0020 §8's exposure rule fired for K. No content is carried.
  - `REPRESENTATION`: K's chunk went from Uniform to Node in the transition. `uniform` carries the
    brick's material, because a consumer that held the chunk as a Uniform entry has no brick to
    keep. Such a brick is uniform by ADR 0020 §4 (only the world builder writes Uniform entries).
- **`entries`** holds every chunk whose logical entry was written in the transition (ADR 0020
  `changed_entries`), with its logical entry at `to`. It is a union over the transition, not a
  net diff.
- **Content.** `Uniform(m)` is a full single-material brick with m ≠ 0. `Payload` points into
  `payloads`: the canonical B8P payload of ADR 0020 §3, without granule padding. Consumers pad
  when they upload.

**Images.**

- Every chunk of the extent is in `entries`.
- Every non-empty brick of every Node chunk is in `changed` with `born = true` and
  `mask = 0xFF`.
- The bricks of a Uniform chunk are implied by its entry: ids base + n2 and generation 1. In M1
  generation 1 holds because only the world builder writes Uniform entries, on a fresh allocator,
  and allocation sets 0 + 1 (ADR 0020 §6). M2 revises this if streamed Uniform chunks carry other
  generations (§12).
- `retired` and `kept` are empty.

**Validation.** `Epoch::validate(&self, extent: &Extent)` checks the rules VR1–VR10 below. The
producer, the log and `Mirror` hold the extent. The producer runs it on every epoch and image it
builds, in debug builds and in every test; `Mirror::apply` runs it on every epoch it applies and
`from_canonical_bytes` on every epoch it decodes, in every build (§8.5, §10.3). `merge` and
`fold`, normalization included, have no extent: in debug builds and tests they check their result
against the rules that need none (VR1–VR8, VR9 without "every chunk of the extent", VR10 without
"inside the extent"). `merge` checks VR6 in every build, because it defines `MergeError::Id`
(§8.6 P1).

- **VR1** Each list is strictly increasing by key.
- **VR2** No key is in both `changed` and `kept`, or in both `retired` and `kept`.
- **VR3** A key in both `retired` and `changed` has `born = true`.
- **VR4** `born` implies `mask = 0xFF`; otherwise `mask ≠ 0`.
- **VR5** `kept.flags` is 1, 2 or 3; `uniform` is `Some` iff flags has `REPRESENTATION`.
- **VR6** Ids in `changed` and `kept` together are pairwise distinct; ids in `retired` are
  pairwise distinct. An id may be in `retired` and in `changed` (reuse inside the window). In an
  image, the id blocks base + n2 (n2 < 512) that its Uniform entries imply are pairwise disjoint
  and hold no id of `changed` (revision 7): a consumer holds those ids as bricks (§8.5 step 1).
- **VR7** No id is `u32::MAX`, including the ids a Uniform entry implies: its base is at most
  `MAX_UNIFORM_BASE` (ADR 0020 §4, whose entry decoder rejects any other base). Payloads pass ADR
  0020 §3's decoder (canonical encodings only) and are not a full single-material brick, which is
  `Uniform`. Payload ranges cover `payloads` in record order, with no gap and no overlap. No
  material is 0.
- **VR8** Every `aadf` value is ≤ 15.
- **VR9** `from = None` implies the image shape above, with `changed` keys only in Node chunks
  and at least one in every Node chunk (ADR 0020 §5: a Node left without a non-empty brick
  becomes Empty). Otherwise `from < to`.
- **VR10** (M1) No `Uniform` entry appears in a transition whose `from` is `Some`: edits never
  create one (ADR 0020 §4). Every key has `lod = 0` and lies inside the extent.

**M1 subset.** M1 implements exactly this record, images, the producer (§5), the log without
resets (§6), merge, fold and normalization (§8), `Mirror` (§8.5), the canonical stream, digest
and decoder (§10.2, §10.3), the read API (§10.3) and the access scan (§10.4). M1 code has no
field, type, method or placeholder for §3's later parts. It has the ids the freeze reserves for
them, as constants in `vx_epoch::reserved`, and the decoder's rule for a stream that carries one
(§3, §10.3).

### 3. Later parts and the extension rule

| Part | Tag | Producer → consumers | Merge class (rule 3 below) | Milestone | In M1 code |
|---|---|---|---|---|---|
| voxel (§2) | `0x56` | `vx-voxel` (M1), `vx-world` (M2) → render, light, audio geometry | keyed state with lifetimes | M1 | yes |
| events: audio events and `BuildFx` records | `0x41` | `vx-rigid`, `vx-struct`, `vx-fields` via `vx-sim` (audio events); the builder via `vx-sim` (`BuildFx`, ADR 0024 §8.1) → `vx-audio`, render effects | stream: concatenation in tick order | `BuildFx` M3b; audio events: M4 produces, M6 consumes | the tag and `BuildFx`'s `EventKind`, as constants |
| bodies | `0x42` | `vx-rigid`, `vx-struct`, `vx-anim` via `vx-sim` → render, light | keyed state with lifetimes; poses later-wins | M4 | the tag |
| environment: `SunState`, `WeatherState` | `0x45` | `vx-sim` (ADR 0023 §1.1, §6) → render, light, audio | later-wins state | layout by M4b (ADR 0024 freeze item F4) | the tag |
| field slices | `0x46` | `vx-fields` → render, light | keyed state, later-wins per (field, tile); dirty ranges OR | M4, layout with O12 (ADR 0013) | the tag |
| attribute planes: soot, age, wetness, wear, reserved growth | `0x50` | `vx-sim` (ADR 0023 §7.1) → render | keyed state, later-wins per (plane, brick) | layout by M4 (ADR 0024 freeze item F5) | the tag |
| light-change regions | — | — | derived, never stored | M5 | never a part |

**Extension rule.**

1. A part exists in code only from the milestone that produces it: no `Option` that is always
   `None`, no empty `Vec`, no `// STUB:`. Its reserved tag, and the `EventKind` of `BuildFx`,
   exist from M1 as constants (below); they are ids, not parts. STATUS.md lists each missing
   part with its milestone (AGENTS.md rule 2).
2. A part enters the record by a revision of this ADR before the M1 freeze, or by a superseding
   ADR after it. That text states the part's types, merge class and composition, why the merge is
   associative and equals sequential application, its canonical body (§10.2 item 5), its bytes
   per tick with evidence tags, its size while a consumer lags, how consumers apply it, and its
   tests (Verification V3–V5 for the part).
3. The merge classes are: **keyed state with lifetimes** (§8.2's fragment algebra);
   **later-wins state**; **stream** (concatenation in tick order; never dropped, never
   deduplicated). A part whose merge fits none of these needs its own algebra and the same
   proofs; a part whose merge is not associative is rejected.
4. Every part changes only at a transition boundary, with every other part (§9 I2).
5. Each part is written under its reserved tag in §10.2 item 5's frame, with its own layout
   version. A new part or a new layout never raises the format number (revision 7; below).

**Reserved at the M1 freeze** (revision 7; ADR 0024's freeze items F2, F4 and F5, requested as
AR-01 to AR-03). After the freeze this ADR changes only by a superseding ADR (rule 2), so what the
frozen format must carry for later parts is fixed now; their layouts come later without changing
any existing stream.

- **Tags.** The table's tags are frozen: `0x41` events, `0x42` bodies, `0x45` environment,
  `0x46` field slices, `0x50` attribute planes (ASCII `A`, `B`, `E`, `F`, `P`; the voxel part's
  is `0x56`, `V`). The model's model-only parts already used `0x41` and `0x42`. A tag is never
  reused for another part; a part not in the table takes a new tag by a superseding ADR.
- **Frame.** Later parts follow the voxel part in ascending tag order, each as its tag (`u8`),
  its layout version (`u8`, from 1), the byte length of its body (`u32`) and the body, whose
  layout the part's own ADR defines (rule 2). A part is written only if it carries something;
  an absent part is the identity of its merge class (no event; no body, field or plane change;
  no environment change), and a present part that carries nothing (an empty body, or a body
  that lists no record) is not canonical, which the part's layout ADR makes its decoder reject.
  So an epoch with the voxel part alone is written exactly as before revision 7, and its digest
  never changes when later parts get layouts: every stream and digest of M1, V11's goldens
  included, stays valid.
- **Versions.** A change of a part's layout raises its layout version, never the format number
  and never the tag; a decoder rejects a layout version it does not implement. Format 1 is §10.2's
  header and voxel part followed by this frame.
- **Before a layout exists.** A decoder that does not implement a reserved part's layout rejects
  a stream that carries it (`DecodeError::ReservedPart { tag }`), and never skips the part: the
  epoch it would return lacks the part, so it would re-encode to other bytes with another digest
  (V12), and a consumer would apply a transition without its other parts (I2). M1's decoder
  implements no later part. Every stream that exists before a layout is voxel-only, so no later
  layout changes its bytes, its digest or its decoding; a stream with a later part first exists
  in the milestone that produces it, whose decoder reads it.
- **`EventKind`** (AR-01, F2) is a `u16` in every event record. 0 is never a kind; 0x0001–0x00FF
  are ADR 0016 §1's simulation events, assigned at M4 by the ADR that gives audio event records
  their layout (the event part's layout, with `BuildFx` records, comes by M3b); 0x0100–0x01FF
  are construction and presentation records. `BuildFx` is **0x0100**, frozen now. Every event
  record carries its kind and a payload version (`u8`), so a change of `BuildFx`'s fields (ADR
  0024 §8.1, by M3b) raises that version, never the id. `BuildFx` records are stream records: a
  merge concatenates them in tick order and never drops or deduplicates one (ADR 0024's
  coalescing into ranges beyond 4,096 per tick is how the producer encodes one tick, not a
  merge). An image carries no events, so a consumer that restarts from an image misses the
  `BuildFx` records of the ticks it lost, as the audio worker misses their audio events (§7.5);
  the M3b layout states what render effects do then.
- **Environment** (AR-02, F4) is the part that the weather rule below gives weather, and it also
  carries `SunState` (ADR 0023 §1.1 and §6: `vx-sim`'s `SunState` and `WeatherState` with their
  journaled commands). Merge class: later-wins state; a merge keeps y's value where y carries the
  part, else x's; an image carries the state at `to`. The layout comes by M4b through a superseding
  ADR. AR-02's "raises the format number" is met by the part's layout version instead, so that no
  existing stream or digest changes.
- **Attribute planes** (AR-03, F5): deltas of ADR 0023 §7.1's planes (soot, age, wetness, wear
  and the reserved growth plane), keyed per (plane, brick key), later-wins per key. The layout
  ADR (by M4, with ADR 0025's plane block layout, AR-11) also states how a plane delta composes
  with the voxel part's lifetimes (a key retired and born again in one window starts from the
  plane's initial value), its bytes per tick, and the retention re-size (§12 item 5).

**Rules for the later parts, binding now.**

- **Types.** Every type a part names is defined in `vx-epoch`, `vx-voxel` or `vx-core`,
  `vx-epoch`'s only dependencies. `BodyId`, `EventId`, `SimTime` and `ContactFeature` are
  `vx-epoch` types. The pose type is `vx-voxel`'s if `BakeFragment { pose }` (ARCHITECTURE §5.1)
  defines one there, else `vx-epoch`'s, so one value never has two types. `vx-sim` converts the
  producers' own types at T9. The M4 revision states how `BodyId` relates to `FragmentId`
  (ADR 0006 §1, ARCHITECTURE §5.1).
- **Bodies.** Keyed by `BodyId`, which is never reused within a session, like `EntityId`
  (ADR 0018 §4). An epoch carries, per body alive at `to`, its pose at `to` − 1 and at `to`; a
  body born in the transition carries its geometry and has its spawn pose twice. Bodies that
  died list their id. A merge keeps the later pose pair; a body born and removed inside a window
  leaves nothing. Extraction and bake reach the world part and the body part in the same tick
  (I7). The geometry layout (per-body `VoxelPart` or another form) is M4's.
- **Field slices.** Keyed per (field, tile), later-wins values with dirty ranges ORed. Sizes from
  c-gpu M10 (fire ≈ 1.25 MB per frame at 10 k burning bricks, fluid ≈ 0.8 MB per 30 Hz tick
  [EST c-gpu M10]) would dominate epoch bytes; the M4 revision re-sizes retention with them
  (§12).
- **Events.** `EventKind` and the event records, audio events and `BuildFx` records, live in
  `vx-epoch`; this closes ARCHITECTURE §6.4's TODO. Records are fixed-size and `Copy`, so the audio
  worker converts them into `vx-audio`'s ring records without allocating (§7.5). Producers other
  than `vx-sim` do not depend on `vx-epoch`; `vx-sim` converts their events at T9. Within a tick,
  events keep the producers' deterministic order (ADR 0016 §1); the `EventId` rule is M4's. A merge
  concatenates events in tick order and never drops, reorders or deduplicates one. An image carries
  no events.
- **Weather** rides the epoch, in the environment part, iff the simulation computes it from
  simulation state or reads it (fire spread, wetness, wind on bodies). If it is a pure function of
  (world seed, tick, recorded `SimProfile`), presentation computes it from the transition's `to`,
  and the environment part does not carry it. ADR 0019 L26 assigns G-G6 (weather and clouds) to M5;
  whoever specifies weather then applies this rule through rule 2. This closes ARCHITECTURE §5.3's
  weather TODO.
- **Light-change regions** are derived by `vx-light` from the transition `vx-render` switches to
  (§7 C7): from `changed`, `retired` and `kept`, and later from the body and field parts. Its
  grouping rule (c-dest F6, 04 §6.5) is lighting policy for M5. This amends ADR 0006 §6 and
  ARCHITECTURE §5.3, which list them as stored.
- **Not parts:** the camera, `LodPolicy`, residency, frame numbers, any wall-clock or
  presentation time (α, §7.3), and bulk-edit progress (§11). Simulation state that measures time,
  such as `SunState`'s time of day, is not excluded: it rides the environment part (revision 7).
  Material-table reloads reach presentation through `vx-material`.

### 4. Ownership of the bytes and costs

1. **Every `Epoch` owns its bytes.** It holds no reference into the simulation's store and no
   block shared with it. Consumers share an epoch through `Arc<Epoch>`.
2. The content of a `changed` record is the brick's content at `to`: `Uniform(m)` or its canonical
   B8P payload, so equal contents give equal bytes.
3. The producer reads ids, generations, content and entries once, at T9, after the tick's last
   apply (§5). Content therefore belongs to the state the record describes, however late a
   consumer reads it, and intermediate versions within a tick are never copied.
4. A merge copies the payloads of the surviving `changed` records into its own arena, in record
   order. Superseded payloads are not copied. The result owns its bytes.
5. An M1 epoch is at most six heap blocks (the `Arc` and five lists), whatever its record count,
   so dropping one costs O(1) frees on the dropping thread.
6. **Costs** (estimates; none is measured; B-EPOCH-1 measures them):
   - At the DE-3 rate: 2,133 × (36 B + 87–133 B) ≈ 0.26–0.36 MB per tick of `changed` records
     and payloads [DERIVED ADR 0021]. All-raw payloads would give 2,133 × (36 B + 1,092 B)
     ≈ 2.4 MB [DERIVED ADR 0021].
   - Two lists add to that (Context): a tunnel cut through Uniform ground at the DE-3 rate adds
     0.11–1.21 MB of `kept` `REPRESENTATION` records per tick, and a chunk that turns non-empty
     adds ≈ 115–138 KB of `entries`, a 4-chunk wall ≈ 126–152 KB, on W-TG-like flat ground
     [MEAS ADR 0021]. B-EPOCH-1 records bytes per list.
   - Copying the payloads (2,133 × 87–133 B ≈ 0.19–0.28 MB) at ≈ 10 GB/s [EST c-gpu F4] takes
     ≈ 0.019–0.028 ms: ≈ 0.5–1.4% of the 2.1–3.8 core-ms edit work [DERIVED ADR 0021 from
     DERIVED ADR 0022].
   - Removing 03's building in one tick: 27,648 × 20 B ≈ 0.55 MB of `retired` pairs
     [DERIVED ADR 0021]. If its fragments (M4) carry the same bricks as B8P records, they add
     27,648 × (36 B + 87–133 B) ≈ 3.4–4.7 MB, ≈ 0.24–0.37 ms of payload copy [DERIVED ADR 0021].
   - A transition that lists as `changed` all 276,480 bricks of 10 of 03's buildings (B-FRAME-1,
     c-dest F3): ≈ 10 MB of records plus 24–37 MB of payloads [DERIVED ADR 0021].
   - An image holds the payloads of every non-empty brick of its Node chunks plus 36 B per such
     brick, and 24 B per chunk. W-TG (4096 × 512 × 4096 voxels, SYN §3.1) has 32,768 chunks of
     64³ voxels (ADR 0020 §1): ≈ 0.79 MB of entries [DERIVED ADR 0021]. W-CITY holds 64 of 03's
     buildings (SYN §3.1), so ≥ 1,769,472 non-empty bricks and ≥ 63.7 MB of records
     (1,769,472 × 36 B) before any payload [DERIVED ADR 0021]. Image bytes and build time are
     not measured; B-EPOCH-1 records them.
   - The renderer copies a frozen transition's payloads into the staging ring at upload time:
     ≈ 0.8 / 1.6 / 3.2 ms of one worker per full 8 / 16 / 32 MB frame [DERIVED ADR 0021 from
     EST c-gpu F4]. These copies and the merges run as background jobs, not on the main thread
     (§7.4). A renderer that keeps up applies one epoch at a time, and then the staging copy is
     the only copy after T9. A lagging renderer also copies each surviving payload once per
     merge: O(log L) times for a lag of L ticks with binary-counter folding (§8.8). B-EPOCH-1
     measures both. This amends ADR 0011 §5's "Decoders and the edit path write directly into a
     staging ring" (amendments table).
7. **Pre-registered re-check.** If B-EPOCH-1's M2 stage, run through `vx-world` on DS1, DS3, DS5
   and DS6 (the scenarios M2 can run; DS2 and DS4 need M4's bodies), shows the producer's time
   per tick above 5% of the apply time it accompanies, a new ADR evaluates option (c) on that
   evidence.

### 5. Production at T9

`EpochProducer` lives in `vx-epoch`. The simulation owns it (`vx-sim` from M4; tests and
benchmarks in M1). It never sees a camera, a time, a thread id or a consumer cursor.

1. `EpochProducer::new(&view, tick0, log)` builds I(tick0) and puts it in the log's image slot.
   In M1, tick0 = 0. It keeps `view.extent()`.
2. `add_apply(&delta, &view)` is called after each apply, in apply order (T3, T4, T6). It:
   - checks `delta.apply_seq() = last + 1 = view.apply_seq()`, and panics otherwise (an apply was
     skipped, reordered or reported late);
   - turns the delta into per-key fragments (§8.4) and composes them into the tick's accumulator
     with §8.2's rule; it reads no content;
   - records the delta's `changed_entries`.
3. `finish_tick(tick, &view) -> Arc<Epoch>`:
   - checks `view.apply_seq() = last` (no unreported apply) and `tick = previous + 1`;
   - reads, for every key whose fragment ends with a brick, its id, generation and (if changed)
     content through the view, and checks the id against the fragment's;
   - reads the logical entry of every recorded chunk;
   - gives `REPRESENTATION` (with the brick's material) to every non-empty brick of a recorded
     chunk that ends as a Node and is not in `changed`. Such a chunk was Empty or Uniform at the
     start of one of the tick's applies (ADR 0020 §8 never lists a Node at both ends); an Empty
     start makes all its bricks `born`, so only a Uniform start leaves unlisted bricks, and they
     are uniform;
   - encodes E(tick), empty if the tick had no apply, runs `validate` in debug builds, and
     publishes it (§6 rule 2);
   - then serves an image request by §6 rule 5.

   Between ticks, `flush(&view)` and `settle(&view)` (§6 rule 2) each check
   `view.apply_seq() = last` (no apply since the last `finish_tick`), publish, and serve an image
   request the same way.
4. It returns a deterministic work meter per tick for E(tick) only: records, payload bytes,
   applies. `vx-sim` records it from M4 (ADR 0010 §3: derived work is metered). Image builds,
   stash publishes and drops, gap clears and the consumers' resyncs depend on consumer timing.
   `EpochProducer::stats()` and `EpochLog::stats()` report them as presentation counters (plain
   `u64` fields: `images_built`, `stash_publishes`, `stash_drops`, `flush_publishes`,
   `gap_clears` and the like). Their owner records them in the stats registry (ARCHITECTURE §6.6)
   under `epoch.*`. They are never part of a `WorkMeter`, a hash lane, a replay or an overload
   input (ADR 0002 §2, ADR 0004 §3, PH-4).
5. Allocations: the accumulator and scratch lists are producer-owned and reused; a steady-state
   tick allocates only the new epoch's blocks (at most six), counted against ME-5 (Verification
   V17).
6. `vx-epoch` contains no `unsafe` code. It uses `std`'s `Arc`, `Mutex` and atomics.
7. **Without a log** (revision 7: the stage-A API, which stays). `EpochProducer::unlogged(&view,
   tick0)` is a producer without a log, for tests and offline consumers that take E(N) from
   `finish_tick`'s return value (§7.1). It builds no image; its `finish_tick` publishes nothing;
   its `flush` and `settle` only check that no apply ran since the last `finish_tick`.
   `image(&view)`, on any producer, builds I(t) for the last finished tick t, runs `validate` in
   debug builds and counts the build (item 4); it panics if an apply ran since the last
   `finish_tick`, reported or not. `flush` and `settle` return whether they published stashed
   epochs or a waiting image.

This needs these additions to `vx-voxel` (amending ADR 0020 §8):

- `PresentationDelta` gains `apply_seq: u64`, the world's apply counter after the apply. A built
  world has counter 0; every apply adds 1, including one that changes nothing.
- `LogicalEntry` (§2's enum) is defined in `vx-voxel`, beside ADR 0020 §4's entry encoding, and
  `vx-epoch` re-exports it. It is `vx_voxel::EntryValue` without the node reference:
  `LogicalEntry::from_value(EntryValue) -> Option<LogicalEntry>` drops `node_ref` and returns
  `None` for `NotResident`, which no M1 store produces.
- `PresentationView`, a trait in `vx-voxel`'s module `epoch_view`, documented "for `vx-epoch` only".
  `lib.rs` does not re-export it (no `pub use`, no glob), so `use vx_voxel::*` cannot bring it into
  scope, and `vx-epoch` does not re-export `PresentationView` or `epoch_view` either (its API names
  the bound by path), so `use vx_epoch::*` cannot; a crate that calls its methods must name
  `PresentationView` or `epoch_view`. ADR 0020 §8's source scan fails if a file outside its
  allow-list names either. Its methods `entry`, `extent` and `brick` share their names with
  `VoxelGridView::{entry, extent}` and `VoxelQuery::brick`, which `VoxelWorld` also implements:
  where both traits are in scope a method call is ambiguous (E0034), so callers name the trait
  (`PresentationView::brick(&world, key)`). The names stay (revision 7): renaming them would change
  no behaviour, and the trait's callers are `vx-epoch` and tests. V16 also fails if any file under
  `crates/` contains a `pub use` whose path names `PresentationView` or `epoch_view`. `VoxelWorld`
  implements it in M1 and `vx-world`'s store from M2 (§12 item 3). Methods:
  - `apply_seq() -> u64` and `extent() -> Extent`;
  - `entry(ChunkKey) -> LogicalEntry`;
  - `brick(BrickKey) -> Option<(BrickId, u16, NodeBrick<'_>)>`, with `vx-voxel`'s existing
    `NodeBrick` (a payload's canonical bytes are `BrickPayload::bytes()`); a Uniform chunk's
    brick n2 gives (B + n2, its generation, `NodeBrick::Uniform(m)`);
  - iteration over the chunks in Morton order, and over each chunk's non-empty bricks, for
    images. The producer emits a chunk's bricks in Morton order of `BrickKey`, which is not N2
    order (ADR 0020 §1), through a fixed 512-entry permutation that a test checks against a sort.
- `vx-voxel` names no `vx-epoch` type, so the crate graph stays acyclic (ADR 0003 §2 rule 1,
  ADR 0019 L3).

### 6. Publication, retention and overload

`EpochLog` lives in `vx-epoch`. The producer and its consumers share it through `Arc`.

1. **State.** A queue of retained tick epochs, contiguous in ticks, and one image slot, behind one
   `std::sync::Mutex`. An `AtomicBool` outside the mutex holds image requests. Consumers hold the
   lock only to clone `Arc`s; they reserve capacity first, so nothing allocates or frees under the
   lock. In Context's runs a pull held it for 0.12–0.84 µs on average and at most 4.7 µs at
   p99.9, over 1 to 64 epochs; the maximum, 4.1–13.4 ms, came from a preempted holder
   [MEAS ADR 0021].
2. **The producer never waits during a tick.**
   - `publish` (T9) uses `try_lock`. If the lock is free, it appends the stash (below), then the
     new epoch, evicts (rule 3), releases the lock and only then drops the evicted epochs.
   - If the lock is held, the epoch goes to a producer-private **stash** and is published, in
     order, by the next `publish` or `flush` that gets the lock. An image that finds the lock
     held waits there too (rule 5).
   - `EpochProducer::flush(&view)` takes the lock with `try_lock` and never waits. If it gets
     the lock, it publishes the stash the same way and then serves a pending image request by
     rule 5; if not, it does nothing, and the next iteration's `flush` tries again. The
     simulation's driver (`vx-sim` on the platform loop; tests in M1) calls it once per
     platform-loop iteration, after that iteration's ticks, also when no tick ran (a paused
     simulation, the end of a run). A stashed epoch therefore waits at most one iteration after
     the lock is free, and a request made while no tick runs is served (rule 5).
   - `EpochProducer::settle(&view)` publishes the stash with a blocking `lock`, then serves a
     pending image request by rule 5. It is called only after the last tick of a run (the end of
     a headless or offline run, shutdown) and, in an offline run, after every tick (§7.1). A
     holder only clones `Arc`s, so the wait is one pull; and no tick is running, so waiting
     cannot influence the simulation.
   - If `vx-sim` runs T9 on the main thread (tick orchestration, ADR 0018 §2), the renderer's
     pulls there never meet it, and `finish_tick` counts against PF-3 (≤ 4 ms per frame on LOW
     and MID, ≤ 3 ms on HIGH and on MID at 120 Hz): its payload copy alone is ≈ 0.02–0.03 ms at
     the DE-3 rate and ≈ 2.4–3.7 ms on a B-FRAME-1 tick [DERIVED ADR 0021 from EST c-gpu F4],
     plus building the records (not measured; B-EPOCH-1) and any image build.
     Otherwise render pulls can also send E(N) to the stash, which `flush` publishes. M4's tick
     contract places T9 (§12 item 4). `flush` runs on the platform loop, so an image it builds
     counts against PF-3 as well.
   - A poisoned lock is used as is: the queue holds only `Arc`s, and no consumer step can leave it
     half-changed.
3. **Retention** [ALLOC ADR 0021]. Epoch bytes are counted as list lengths × record sizes plus
   payload bytes; the producer builds lists at their exact capacity.
   - **Queue:** at most 64 epochs. Older epochs are evicted, oldest first, while the queue holds
     more than 24 MiB, but its newest **W = 8** epochs (≈ 133 ms at 60 Hz) are never evicted for
     bytes. One large epoch therefore cannot shrink the window below W ticks.
   - **Stash:** at most 64 epochs. Older epochs are dropped, oldest first, while it holds more
     than 8 MiB, but its newest W epochs are never dropped for bytes. After a drop the next
     successful `publish` or `flush` finds a gap, clears the queue, and every consumer sees
     `Lagged`. Drops are counted (§5 item 4).
   - Why W = 8: a consumer that keeps up can still miss tick intervals (Context). With revision
     1's rule (W = 1), one epoch above 24 MiB made a consumer that missed a single pull resync.
     The model's sweep (Verification) follows a large epoch with a 2T frame, with a 50 ms tick
     and its catch-up ticks, with both, or with a lock held across two ticks: W = 1, 2 and 4 each
     resync in some of these cases, W = 8 in none. B-EPOCH-1 checks W on DS4 and B-FRAME-1 (§12
     item 5).
   - 64 epochs are ≈ 1.07 s at 60 Hz. The count binds while the mean epoch is at most
     24 MiB ÷ 64 = 384 KiB [DERIVED ADR 0021]: true for `changed` records alone at the DE-3 rate
     (0.26–0.36 MB, §4). A tunnel through Uniform ground at that rate adds up to 1.21 MB of `kept`
     records per tick (§4); the bytes then bind at ≈ 16–17 epochs ≈ 0.27 s [DERIVED ADR 0021:
     25.17 MB ÷ 1.47–1.57 MB]. 8 MiB holds ≈ 5 such epochs, or ≈ 23–32 epochs of `changed`
     records alone [DERIVED ADR 0021: 8.39 MB ÷ 1.47–1.57 MB; ÷ 0.36–0.26 MB], and the stash
     never keeps fewer than W. B-EPOCH-1 reports which limit binds.
   - 32 MiB is ≈ 3.2% of LOW's 1.05 GB RAM reserve, 1.6% of MID's and 1.1% of HIGH's
     [DERIVED ADR 0021], the reserves of SYN §5.4 that ARCHITECTURE §8.3 now lowers by it. The
     value is the same on every tier: epochs do not depend on the tier's renderer, and only
     consumer speed differs.
4. **The memory bound.**
   - The queue holds at most 24 MiB, or its newest W epochs if they alone hold more; the stash
     likewise with 8 MiB. While `publish` or `flush` runs, the epochs it evicts stay alive until
     it releases the lock.
   - One epoch's size is bounded only by one tick's applies: by the `SimProfile` edit budget
     (ADR 0010, open) and, from M4, by extraction and bake, which I7 keeps whole. Eight
     consecutive ticks of B-FRAME-1's size (34–47 MB each, §4) would hold 272–376 MB in the queue
     [DERIVED ADR 0021]. The largest epoch is open (§12 item 5); B-EPOCH-1 records it.
   - Plus the image slot and at most one image waiting in the stash (rule 5): each world-sized,
     outside the 32 MiB. B-EPOCH-1 measures them in M1; their budget is open (§12 item 1).
   - Plus what each consumer holds: its pulled `Arc`s and its own transitions (§7). A transition
     lists each key at most once per list and never a key in both `changed` and `kept` (VR1, VR2),
     so its size is bounded by the keys it touches, not by the ticks it spans.
   - Nothing else grows. If no consumer pulls at all, the log stays within its bound; this is the
     property draft B's chain lacked.
5. **Images.** `request_image()` sets the flag. The producer serves it after it publishes: at the
   end of `finish_tick`, where the image is I(tick), and of `flush(&view)` and `settle(&view)`,
   where it is I(t) for the last finished tick t, the state the view holds between ticks. It
   serves the request only if what it published reached the queue, so that the stash is empty,
   and no image waits in the stash:
   - if the slot's image is still continued by the queue (the queue is empty, which happens only
     until the first tick epoch reaches it, or its oldest retained `from` ≤ the image's `to`), it
     clears the flag and builds nothing: the slot serves the request;
   - else it clears the flag, builds the image and puts it in the slot with `try_lock` (`settle`:
     with `lock`). If a consumer took the lock meanwhile, the image waits in the stash, and the
     next `publish`, `flush` or `settle` moves it to the slot.
   - While the stash holds epochs or an image, the flag stays set and nothing is built. So at
     most one image waits, and a lock held across ticks costs no repeated builds, except the one
     extra build of the next bullet's second case.
   - If the epoch that continues a waiting image is lost, the image is dropped too, the flag set
     again and the drop counted (`waiting_images_dropped`, item 4). It is lost in two ways: the
     stash drops it (rule 3), or the queue evicts it when the stash reaches the queue (revision
     7, review finding R-1). The second happens because the stash arrives together with the new
     epoch at T9, so up to 64 + 1 epochs arrive at once, and the stash's newest W are kept
     whatever their bytes: the queue's count or byte rule can then evict the stash's oldest
     epoch, the image's continuation. The next image is built by the first `finish_tick`,
     `flush` or `settle` that finds the stash empty; in the second case that is the same call,
     whose drain emptied the stash, so a lock released after the stash overflowed the queue's
     count or bytes costs one extra build.
   - So a request is served by the first `finish_tick`, `flush` or `settle` that gets the lock
     and empties the stash, whether or not ticks run: during a pause and after the last tick of a
     run, the next `flush` serves it (C6).
   - The slot keeps I(t) while the queue still continues it; then it is dropped. Building an
     image costs O(world) on the thread that calls `finish_tick`, `flush` or `settle`: tick or
     frame time, never simulation state (§10.1). Image builds and deferred requests are counted
     (§5 item 4).
6. **Consumer calls.**
   - `pull_since(last_to, &mut Vec<Arc<Epoch>>) -> Result<(), Lagged>` appends, in order, every
     retained epoch with `to > last_to`. If the oldest retained epoch's `from` is greater than
     `last_to`, it appends nothing and returns `Lagged { oldest_from }`.
   - `get(to)` returns one retained epoch; `image()` returns the slot's image while the queue
     continues it (rule 5; an empty queue continues it); `request_image()`; `stats()` (§5
     item 4).
   - Inspection (revision 7): `retained()`, the oldest retained `from` and the newest `to`, or
     none while the queue is empty; `slot_tick()`, the tick of the image `image()` would return,
     without counting a hit or a miss; `image_requested()`, the flag; `retention()`, rule 3's
     values. `hold_lock()` holds the lock until its guard drops and exposes nothing: a hook for
     tests, benchmarks and stall scripts (V13, V18, B-EPOCH-1), which no consumer needs.
7. **Overload.**
   - *Simulation overload:* ticks run late, so epochs are published late. Their contents do not
     change.
   - *Consumer overload* (uploads over budget): the consumer folds (§7 C3). What it shows lags the
     simulation; DE-3 measures that latency. There is no ghost and no hole (§9).
   - *Consumer stall beyond retention:* `Lagged`. Atomic consumers restart from an image (C6);
     the audio worker restarts from an image and counts the events it could not hand on (§7.5);
     VXP reports the oldest retained tick. Any resync fails a B-ATOM-1 or DE-6 run.
   - *Lock held at T9:* E(N) waits in the stash until the next `flush`, normally in the same
     platform-loop iteration (rule 2); counted.
   - *Lock held across ticks:* the stash; a stash drop is a gap, as above.
8. **Resets.** A snapshot load (M2) or a replay rewind (M7) starts a new line: the producer
   publishes an image at the new tick and the log reports `Reset` to consumers on the old line.
   M1 has no reset path, so M1 code has no line field; the first reset path adds it (§12
   item 13). Revision 7 (AR-04) fixes what the frozen format needs for it, which is nothing:
   - The line is a property of the log and of publication, never of an epoch's value, its
     canonical bytes or its digest. Two lines can hold epochs with equal `to`; an epoch's
     content and digest are fixed by the state and the applies (§10.1), whatever line carries
     it, so no field of the M1 format changes when lines exist.
   - The superseding ADR that adds the first reset path (M2's snapshot load, or player replay's
     re-simulation and restore, ADR 0024 §14.1 and XC-7, if that comes first; at the latest
     before the M4b+ track's item 14, AR-04's deadline) adds the line to the log, the `Reset`
     outcome to the consumer calls and a producer reset; the reset publishes the new line's
     image in the slot and clears the queue and the stash of the old line's epochs.
   - A consumer never merges or folds epochs of two lines: on `Reset` it drops its pending and
     frozen transitions as on `Lagged` (C6), keeps showing its old state, and restarts from the
     new line's image. Within a line `to` only increases (VR9 and §6 rule 1 hold per line), so
     §8's proofs and P1–P6 need no change.
   - The renderer's presentation clock (§7.3) restarts with the new line's first switch.

### 7. Consumers

#### 7.1 Classes

| Consumer | Thread | Class | Takes | Milestone |
|---|---|---|---|---|
| Render and lighting, one cursor | platform/main thread, between ticks (ADR 0018 §2); merges and staging copies run as background jobs (§7.4) | atomic, coalescing | all parts | M3, M5 |
| Audio worker: acoustic geometry and events, one cursor | audio worker jobs (ADR 0016 §5) | atomic for geometry, stream for events, in lockstep (§7.5) | voxel part, audio events | M6 |
| Real-time audio thread | real-time thread | reads `vx-audio`'s ring only, never an epoch (C8) | — | M6 |
| VXP inspection | VXP server, between ticks (ADR 0018 §5) | lossy reader of the log | all | M7 |
| Recorders, tests, offline audio render | the runner's thread | offline | all | M1 (tests) |

- **Atomic** consumers never lose a change: they coalesce, and past retention they restart from
  an image.
- **Stream** consumers take every epoch in order and never fold away content.
- **Offline** consumers set the pace of a headless or offline run. They take E(N) from
  `finish_tick`'s return value on the runner's thread, or read the log after the runner has
  called `settle` (§6 rule 2); either way they never wait on a stashed epoch. That changes
  wall-clock pacing only, never simulation state. A real-time session has none.

#### 7.2 Protocol

- **C1 Start from an image.** A consumer's state is always apply(∅, I(t), T1, …, Tk): I(t) is the
  image it last started from, and each Ti starts where the previous one ended. A start image is
  a restart image's equal: if `Lagged` drops it before it was used (a stream consumer that has
  not handed it on, §7.5), the consumer restarts from the next image as in C6.
- **C2 Pull every cycle.** A consumer pulls at least once per render frame, audio job or VXP
  request. It folds what it pulled in any bracketing (§8.6 P2), for example as a stack of runs
  merged like a binary counter (O(log L) merges per entry for a lag of L ticks).
- **C3 Freeze, then accumulate.** A consumer that prepares a transition before it shows it (the
  renderer: uploads) freezes F, the fold of what it has pulled. Epochs pulled while F is
  prepared go into the next transition; nothing is added to a frozen F. The shown lag is at most
  two transitions, and sustained load cannot starve the switch.
- **C4 Switch everything at once.** The renderer switches all parts together, at a frame
  boundary, only when every upload of F is resident (ADR 0006 §6). Within F it applies `retired`
  before `changed` and `kept`. It writes id-indexed state (generations, id tables, history) for
  F's ids only at F's switch: until then an id may still belong to another brick of the shown
  state (§8.7). Extraction and bake bytes outrank streaming bytes (ADR 0006 §6).
- **C5 Meaning of the lists.** `changed` replaces the brick's content and invalidates derived data
  by `mask`; it implies exposure work for the whole brick, as ADR 0020 §8's `exposure_changed`
  excludes changed bricks. `born` starts a lifetime with no history. `kept` updates
  neighbourhood data (`EXPOSURE`) or representation (`REPRESENTATION`). A consumer never skips a
  listed brick because its generation equals a stored one: generations recur.
- **C6 Restart on `Lagged`** (atomic consumers). Drop the frozen and pending transitions. Take
  the slot's image if `image()` returns one, else request one and wait: the next `finish_tick`,
  `flush` or `settle` that empties the stash serves it, also while no tick runs (§6 rule 5).
  Restart from it. The renderer keeps showing its old state until the image's uploads are
  resident (I1, C4).
  - It may skip uploading a brick whose key, id and generation are equal in the image and in the
    shown state, if fewer than 65,536 applies ran between the shown tick and the image's tick:
    each apply raises an id's generation at most once (ADR 0020 §6), so such a brick has equal
    content.
  - Epochs carry no apply count. The consumer bounds it by (image tick − shown tick) × A_max,
    where A_max, a parameter of the consumer, is the most applies one tick may run. The engine's
    value is fixed with `vx-sim`'s tick contract (M4; ADR 0018 §3 has three apply steps, T3, T4
    and T6; §12 item 4). Until then, or if the bound reaches 65,536, every brick of the image
    counts as changed (C5). A test whose ticks run at most k applies sets A_max = k (V15).
- **C7 One tick per frame.** `vx-light` uses the transition `vx-render` switches to, in the same
  frame. It never pulls on its own, so lighting and geometry never disagree.
- **C8 The real-time audio thread holds no epoch memory.** It calls nothing in `vx-epoch` and
  never holds an `Arc<Epoch>`, because dropping the last one there would free memory. It reads
  only `vx-audio`'s own ring records (§7.5).

#### 7.3 Interpolation at 120 Hz

- Voxels and entries never interpolate; they change at the switch.
- From M4, a frame draws a body iff it is in the shown transition at `to`, and interpolates
  between the transition's pose pair (§3) with α clamped to [0, 1]. α comes from presentation's
  own clock, which never reaches the simulation. No epoch is retained for interpolation.
- **α is the presentation clock** (revision 7, AR-05). Presentation time is t = (N − 1 + α) / 60 s,
  where N is the `to` of the shown transition, so t reaches N / 60 s, the simulation time of S(N),
  at α = 1. Presentation-only animation (ADR 0024's placement and removal animations, the camera
  swoop, grass and tree wind, particles) is a function of t and of epoch content, as are the
  cosmetic seeds ADR 0024 §8.1 derives from t, so it is deterministic for a given sequence of shown
  transitions and α values. Slow motion and replay scale the rate at which α advances (a time scale
  on α, ADR 0024 §14.1); they never change the tick rate or what a tick contains. α and t never
  reach the simulation, an epoch, a digest, a work meter or a hash lane, and nothing in this ADR's
  record depends on them. α's exact definition within a frame (frame start or display time, its
  clamp after a coalesced switch) is the renderer's (M3).
- At 120 Hz a consumer pulls every frame. A new tick epoch arrives on average every second frame
  (60 Hz ticks, D2). After a stash or a late tick with its catch-up ticks, several can arrive in
  one frame, and the consumer folds them (C2).
- After a coalesced switch, body motion jumps once over the skipped ticks: up to 16 ticks
  ≈ 267 ms on LOW during a B-FRAME-1 backlog [DERIVED ADR 0021 from EST c-dest F3].

#### 7.4 Render and lighting

- The renderer follows C1–C7. The main thread only pulls, freezes and switches (ADR 0018 §2).
  Merges and payload copies into the staging ring run as background jobs that hold `Arc`s, never
  the log's lock, outside PF-3's main-thread budget and ME-5's main-thread allocations.
- The renderer derives its GPU work (pool placement, copy-on-write into the GPU pool, deferred
  frees, table patches) from the transition it froze. The simulation's store never produces a GPU
  delta and never chooses GPU placement: ARCHITECTURE §5.1's `gpu_delta` and ADR 0020's open
  `GpuDelta` have no place.
- Its memory is a frozen and a pending transition plus their staged copies. Their budget, and the
  GPU pool headroom for a frozen transition and for a resync (an image uploaded while the old
  state is shown), are the renderer's (M3, §12 item 4).

#### 7.5 Audio

The audio worker (never the real-time thread) is one consumer with one cursor. It keeps the
acoustic geometry and hands the events on, in lockstep:

- **Lockstep.** For each E(N) in tick order it applies E(N)'s voxel part to its geometry, then
  hands E(N)'s events on. Every event meets the geometry of its own tick, as in an offline render
  (AU-7; ADR 0016 §1, §3). It may fold a run E(a..b) and apply it at once only if none of E(a),
  …, E(b − 1) carries events.
- **Handing on.** It converts each `vx-epoch` event record into `vx-audio`'s own ring record and
  copies it into a fixed-capacity SPSC ring created at start-up (ADR 0016 §5), one record at a
  time, in tick order and the producers' order within a tick.
- **A full ring.** The worker keeps E(N)'s `Arc`, the index of its next record and the `Arc`s of
  the later epochs its pulls returned (C2), leaves its geometry at N, and resumes at its next
  job. A burst larger than the ring's free space, after a quiet period or not, is thus delivered
  whole over several jobs while the worker stays within the horizon below.
  - Only while the ring is full and the worker's cursor N is more than a horizon of H ticks
    behind the newest published epoch (the newest its pulls have returned; it pulls every job,
    C2) does it drop the records that do not fit, and go on. An empty ring, or one with free
    space, never causes a drop: an idle real-time thread is not a stalled one. Drops are counted
    and logged as a defect: this is c-aud §8.5's emergency path (real-time overload), and such
    events are more than H ticks late and have missed AU-6 anyway.
  - H is shorter than W ticks. Because the worker keeps every `Arc` its pulls return, a stopped
    or a slow real-time thread delays it by at most H ticks after each job and never by itself
    pushes it out of retention; a worker that re-pulls from its cursor would also need H plus the
    most ticks between two of its jobs to be at most W. The same rule drops what does not fit
    when the worker's own jobs ran late. The M6 ADR sets H and the ring's capacity, which is at
    least the per-tick event cap so that a draining ring never limits throughput (§12 item 8).
- **Exactly once, in order.** Every event of every epoch reaches the ring exactly once, in order,
  except events dropped past the horizon and events lost to `Lagged`. On `Lagged` the worker
  restarts from an image I(t) (C6) and continues with E(t + 1). The events of ticks up to t that
  it had not handed on are lost, counted (`audio_events_lost`) and logged as a defect, like a
  deadline miss (ADR 0016 §5). This holds literally (revision 7): epochs it pulled but had not
  handed on when `Lagged` came are dropped with the rest, although it still holds them, and the
  lost range runs from the first tick not handed on through t. A start image (C1) dropped before
  it was handed on is lost the same way: the first item handed on is then a restart image whose
  lost range starts at the start image's successor. A held restart image dropped by a second
  `Lagged` passes its range on to the next image, and the lost ticks are counted once. `Lagged`
  needs a lag of at least W ticks (≈ 133 ms, §6 rule 3), but the lost events reach up to the
  restart image's tick, so the newest of them can be recent and still within AU-6's "≤ 2 audio
  buffers after its epoch"; the count is reported with the ticks lost. Offline renders (06's
  `audio.render_wav`) use an offline consumer and lose nothing.
- **Publication delay.** E(N) is published at T9 of tick N, unless a consumer holds the log's
  lock at that instant. Then the next `flush` publishes it, normally in the same platform-loop
  iteration and at most one iteration after the lock is free (§6 rule 2). Stash publishes are
  counted (§5 item 4), and M6's G-SCHED run reports them against AU-6.

#### 7.6 VXP (M7)

VXP reads retained epochs with `get` and `pull_since`, between ticks (ADR 0018 §5), and folds
ranges on request. Older ticks are reproduced by replay, because epochs are deterministic
(§10.1). VXP keeps no window of its own, so it pins nothing beyond a request.

### 8. Coalescing

#### 8.1 The merge

- `merge(x, y) -> Result<Epoch, MergeError>` is a pure function. It requires
  `y.from = Some(x.to)`: epochs are contiguous, and an image is never on the right.
- The result has `from = x.from` and `to = y.to`. When `x` is an image, the result is normalized
  (§8.3) and is an image.
- `fold(&[Arc<Epoch>])` is the left fold of `merge`. Any bracketing gives the same bytes (P2).
  The fold of one epoch is a copy of it; the fold of none panics (revision 7).

#### 8.2 Composition per brick key

An epoch describes each listed brick key K by a **fragment**:

- `start`: the id at `from`, or none. It is the `retired` id if K is in `retired`; else the id if
  K is in `changed` without `born`, or in `kept`; else none.
- `end`: the id at `to` if K is in `changed` or `kept`; else none.
- `generation` from K's `changed` or `kept` entry. `content` from `changed`; from `uniform` for
  `REPRESENTATION`; else "unchanged".
- `born` and `mask` from `changed`; `chg` is true iff K is in `changed`; `flags` from `kept`. All
  are false or 0 where K has no such entry.

A merge keeps x's fragment for keys only x lists and y's for keys only y lists. For keys both
list:

| Field | Result | Rule |
|---|---|---|
| check | `x.end = y.start`, else `MergeError::Lifetime` | adjacency per key |
| `start` | `x.start` | first writer |
| `end`, `generation` | y's | last writer |
| `content` | y's, or x's if y's is "unchanged" | last writer that wrote |
| `born` | `x.born ∨ y.born` | OR |
| `chg` | `x.chg ∨ y.chg` | OR |
| `mask` | `x.mask ∣ y.mask` | OR |
| `flags` | `x.flags ∣ y.flags` | OR |

- A new lifetime needs no special case: `born` carries 0xFF (VR4), so the OR is 0xFF. Flags of a
  changed key are never encoded (below). Draft B also reset the mask at a new lifetime and cleared
  flags on a change; the model shows both rules change no result (Verification).
- If y's `end` is none, the result's `end`, `generation` and `content` are none.

**Encoding** the merged fragment:

- K is in `retired` with `start` iff `start` is some and (`end` is none or `born`);
- K is in `changed` iff `end` is some and `chg`;
- K is in `kept` iff `end` is some, not `chg`, and `flags ≠ 0` (with `uniform` iff
  `REPRESENTATION`);
- K is dropped iff `start` and `end` are both none: a brick that lived and died inside the
  window, which no consumer saw. Its id appears nowhere.
- No other case occurs: a fragment with an `end`, no change and no flag comes from no list.

**Entries:** the union of both lists, with y's value where y lists the chunk (last writer).

**Payloads:** copied from the operand whose `content` survives, in record order.

**Ids across keys:** the encoded result must satisfy VR6, else `MergeError::Id` (§8.6 P1).

#### 8.3 Normalization onto an image

When `x.from = None`, the merged fragments become an image:

- fragments whose `end` is none are dropped;
- a brick whose chunk's entry at `to` is Uniform is dropped, after a check that its id is
  base + n2, its generation is 1 and its content, if known, is `Uniform(material)`; this covers
  `EXPOSURE` entries of bricks inside a still-Uniform chunk;
- every other live brick becomes `changed` with `born = true` and `mask = 0xFF`; one without
  content is an error;
- a live brick of a chunk whose entry at `to` is Empty, or a Node entry at `to` with no live
  brick, is `MergeError::Representation { chunk }` (revision 7): the result would break VR9.
  With §8.5's preconditions no admitted pair reaches it (P1); before revision 7 normalization
  kept such a brick as a born `changed` record outside a Node chunk, or kept a Node entry
  with no brick, both images that fail VR9;
- `retired` and `kept` are empty, and (from M4) events are dropped and every body is born.

#### 8.4 Within a tick

`add_apply` turns each `PresentationDelta` into fragments: `retired` (K, x) gives start x, end
none; an allocated brick gives start none, end id, `born`, `chg`, mask 0xFF; another changed
brick gives start id, end id, `chg` and its `block_mask`; `exposure_changed` gives start id, end
id, `EXPOSURE`. It composes them with §8.2's rule. Generations and content are read at T9 (§5).

#### 8.5 The reference consumer

`vx_epoch::epoch_reference::Mirror` is public, for tests and inspection; like `EpochRead`, it is
re-exported nowhere (§10.4). It holds the extent and a full copy of the presented world: entries
by chunk; bricks by key as (id, generation, content); `dirty` by key as (start id, born, chg,
mask, flags); and `to`. `apply(T)` first runs `T.validate(extent)` in every build (§2), then
the steps below. Each step's requirement failing is an error (`MirrorError`), after which the
mirror's state is unspecified: a caller that needs it applies to a clone.

1. If `T.from = None`: clear everything, set the entries, and create each Uniform chunk's bricks
   (ids base + n2, generation 1) as born. Otherwise require `to = T.from`.
2. If `T.from` is some (revision 7): every listed chunk whose entry is Uniform leaves Uniform
   (VR10), and each brick it holds must be listed in `retired`, in `changed`, or in `kept` with
   `REPRESENTATION` (`MirrorError::Representation`). Then set every listed entry.
3. For each `retired` (K, x): require K holds x; remove it; set `dirty[K]` to
   (start, false, false, 0, 0), where start is K's recorded start if `dirty` has K, else x.
4. For each `changed` record: if `born`, require K empty, insert, and set `dirty[K]` to
   (start, true, true, 0xFF, 0), keeping K's recorded start (none if K was empty at the last
   `ack`); else require K holds the same id x; if `dirty` does not hold K, it starts as
   (x, false, false, 0, 0); replace generation and content, set chg, OR the mask (0xFF if born
   earlier in the window), and clear the flags.
5. For each `kept` (K, x, g, f): require K holds x with generation g, and for `REPRESENTATION`
   content `Uniform(m)`; if `dirty` does not hold K, it starts as (x, false, false, 0, 0); OR f
   into `dirty[K]` unless chg.
6. Require ids unique over all bricks. If `T.from` is some (revision 7), require every chunk T
   touches (a listed entry, or the chunk of a listed brick) to agree with its entry at `to`: an
   Empty chunk holds no brick; a Uniform chunk has no brick in `retired` or `changed`; a Node
   chunk holds at least one brick (ADR 0020 §5) (`MirrorError::Representation`). An image has
   this shape by VR9. Drop `dirty` entries of keys with no start that are empty at `to`.
7. Set `to = T.to`.

`effect()` returns `dirty` and, for each key, whether it holds a brick at `to`. A key empty at
`to` carries only its start; its other fields are 0. `ack()` clears `dirty`. `content_hash()`
writes ADR 0020 §8's stream from the mirror's bricks, so it can be compared with
`VoxelWorld::content_hash()`.

#### 8.6 Properties

1. **P1 Closure.** If some state admits applying x, then y, `merge(x, y)` succeeds and is valid
   (§2's VR1–VR10). Per-key rules cannot see ids across keys: x = changed (K1, 7, born) and
   y = changed (K2, 7, born) are each valid and would merge into a record that fails VR6. `merge`
   therefore checks VR6 on its result and returns `MergeError::Id`; no state applies that x,
   then y. "Admits" includes steps 2 and 6 of §8.5 (revision 7, review finding F3). Without
   them a consumer admitted, after an image, transitions that disagree with the image's
   representation, which no world produces and for which no merge equals the state the
   consumer reaches: (a) a Uniform chunk made Node with some of its bricks unlisted, (b) or
   listed with `EXPOSURE` only; (c) a Uniform or Node chunk set Empty without retiring its
   bricks; (d) a chunk made Node with no brick. The merge answered (a) with a smaller valid
   image, (b) with `MissingContent`, (c) with a valid image without the bricks for a Uniform
   chunk and an image that fails VR9 for a Node chunk, and (d) with an image that fails VR9
   (in debug builds `merge`'s self-check panicked on both).
2. **P2 Associativity.** `merge(merge(x, y), z)` and `merge(x, merge(y, z))` have identical
   canonical bytes whenever both are defined. If one side is an error, no state lets a consumer
   apply x, y and z in turn. Reason: each fragment field combines by a monoid (first writer, last
   writer, OR); a dropped fragment acts as identity, because the adjacency check forces any later
   toucher to start from none; encoding is a function of the fragment; normalization commutes
   with composition from the left.
3. **P3 Sequential equivalence.** `apply(apply(s, x), y)` equals `apply(s, merge(x, y))` in state
   and in `effect()`, for every state s on which the left side is defined.
4. **P4 Sound errors.** If `merge(x, y)` is an error, no state lets a consumer apply x, then y.
5. **P5 Image coherence.** `fold(I(a), E(a+1), …, E(b))` equals I(b) byte for byte.
6. **P6 Multi-apply equivalence.** E(N) equals the fold of the tick's per-apply transitions, each
   with content read right after its apply.
7. It is not commutative and has no inverses.

- Later-wins state merges and stream concatenation are associative; the empty stream is the
  identity.

#### 8.7 Ids and generations inside a window

- K emptied at tick 10 (id 7 retired) while K′ is filled at tick 10 with id 7 (lowest free) gives
  `retired (K, 7)` and `changed (K′, 7, born)` in E(10..12). C4 makes the renderer drop K's
  id-indexed state before it writes K′'s, and only at the switch.
- K emptied at tick 10 and filled at tick 11 with id 7 again gives `retired (K, 7)` and
  `changed (K, 7, born, 0xFF)`. A merge that kept only "changed (K, 7)" would keep history for a
  brick that was destroyed and rebuilt; the OR on `born` forbids that.
- The merge never compares generations. A brick changed 65,536 times in one window, so that its
  generation equals the stored one, is still listed and still invalidated (C5).

#### 8.8 Cost

- A merge is a merge of sorted lists: O(|x| + |y|) records plus the surviving payload bytes, and
  the id check of VR6 on the result.
- Binary-counter folding costs O(log L) merges per entry for a lag of L ticks.
- Throughput is not measured (B-EPOCH-1).

### 9. Atomicity invariants (B-ATOM-1, DE-6)

- **I1 Whole transitions.** A consumer shows only apply(∅, I(t), T1, …, Tk): a state S(t) for a
  t it has fully applied (C1). It never shows part of a transition.
- **I2 One tick for every part.** Voxels, entries and, from M4, bodies and fields shown in a frame
  come from the same `to`; lighting follows through C7.
- **I3 Valid records.** `validate(extent)` holds for every published epoch and image and for
  every fold a `Mirror` applies; every fold satisfies the extent-free rules (§2).
- **I4 Apply preconditions.** Every `retired`, `kept` and non-born `changed` entry names the id K
  holds; every born record finds K empty after the transition's retirements; ids are unique;
  every chunk the transition touches agrees with its entry, and a chunk leaving Uniform lists
  each brick it held (§8.5 steps 2 and 6, revision 7). The mirror checks this on every apply;
  real consumers check it in debug builds.
- **I5 Coherence.** P5, and `Mirror::content_hash()` equals the world's `content_hash()` at every
  `to`.
- **I6 Matter in one place** (M4). In S(t) every solid voxel is in the world or in exactly one
  body: the extraction and bake invariant, under PH-1. With I1 and I2 it gives 0 ghost and
  0 hole voxels per frame.
- **I7 Fragment ops are not split from their bodies** (§11).
- **I8 Immutability.** The canonical bytes of a published epoch never change.

A ghost or a hole on screen is a violation of I1, I2, I6 or I7. B-ATOM-1's CPU oracle checks I1,
I2 and I6 in every frame on DS4 and B-FRAME-1 at the per-tier upload caps; DE-6 requires 0 ghost
and 0 hole voxels. M1 has no bodies; it tests I1, I3–I5 and I8 with simulated consumers
(Verification V14, V15) and the model.

### 10. Determinism, digest and inspection

#### 10.1 Determinism

- E(N) is a function of tick N's applies (and, from M4, of the tick's other outputs). It reads no
  camera, `LodPolicy`, residency state, frame number, time, thread id, consumer cursor, address or
  reference count.
- I(N) is a function of S(N). Images are built when requested, which depends on consumers, but
  they are separate values; the sequence E(1), E(2), … does not depend on them.
- A fold is a pure function of the epochs folded. Which epochs a consumer folds depends on its
  timing; the result for a given range does not.
- The simulation reads nothing from the log. The producer reads only the image-request flag. That
  flag, the stash, `flush` and `settle` change the producer's work and the log, never simulation
  state, any E(N) or the work meter; they are counted as presentation counters (§5 item 4).
- Id allocation never depends on presentation. This withdraws ADR 0020 §6's "holding reuse back
  while frames are in flight ... comes with M3". A hold-back, if ever needed, is counted in ticks
  and fixed by contract. The renderer needs none: C4 orders the writes, and history is keyed by
  (id, generation) (ADR 0006 §1). Overwriting per-id GPU data that an earlier frame still reads is
  the renderer's own hazard, handled by the staging ring and queue order (ADR 0011 §5); M3
  verifies it.

#### 10.2 Canonical stream and digest

`digest()` is the XXH64 `StableHasher` of `vx_core`, seed 0, over this byte stream, written with
`StableHasher::write` only, integers little-endian (as ADR 0020 §8):

1. `u16` format = 1.
2. `from`: byte `0x00`, or byte `0x01` and a `u64`. Then `to`: `u64`.
3. Part tag `0x56` (voxel), then four sections, each a `u32` count and its items in order:
   - `retired`: key (`lod` as 1 byte, then x, y, z as `i32`: 13 B), id `u32`;
   - `changed`: key, id `u32`, generation `u16`, mask `u8`, born `u8` (0 or 1), content;
   - `kept`: key, id `u32`, generation `u16`, flags `u8`, then the material as `u16` iff
     `REPRESENTATION`;
   - `entries`: chunk key (13 B), then the logical entry as `u64`: ADR 0020 §4's bits with the
     Node reference zeroed.
4. Content: byte `0x01` and the material as `u16`; or byte `0x02`, the payload length as `u32`,
   and the payload bytes.
5. Later parts follow the voxel part, each in §3's frame: its reserved tag (`u8`), its layout
   version (`u8`), its body's length (`u32`) and the body, written only if the part carries
   something, in ascending tag order. They never raise the format number (revision 7; before,
   this item had each later part raise it, which would have changed every stream and digest of
   M1 when the first later part arrived). A voxel-only epoch's stream ends after item 3.

The digest is a function of the epoch's value, so two bracketings of one fold have one digest.

#### 10.3 Decoder and inspection form

- `vx-epoch` exposes a read-only API (`EpochRead`, §10.4) over every list, plus
  `canonical_bytes()` and `digest()`. It keeps its two dependencies.
- `Epoch::from_canonical_bytes(&[u8], &Extent) -> Result<Epoch, DecodeError>` parses §10.2's
  stream and runs `validate`. Its errors (revision 7): `Truncated` (the stream ends inside an
  item); `TrailingBytes` (bytes after the voxel part that do not start a reserved part);
  `ReservedPart { tag }` (a later part under a tag §3 reserves, whose layout the build does not
  implement: rejected, never skipped; M1 implements none); `UnknownFormat`; `UnknownTag` (a
  `from` flag other than 0 or 1, a first part tag other than `0x56`, a content tag other than 1
  or 2); `BadBool` (a `born` byte other than 0 or 1); `InvalidEntry` (an entry word that ADR
  0020 §4's decoder rejects, the "not resident" kind, or a Node with a non-zero reference); and
  `Invalid` (VR1–VR10, with the rule). A changed byte that yields another valid epoch
  decodes to that epoch; the digest, not the decoder, detects such changes. It is the only
  constructor besides the producer, merge and fold. Recorded epochs (SYN §4.3's fakes) are
  canonical streams.
- The JSON form is written by `vx-ctl` (M7) with `vx-json`'s canonical writer:
  - `{"format": 1, "from": a or null, "to": b, "digest": "0x…", "voxel": {...}}`;
  - `"voxel"` holds `"retired"`, `"changed"`, `"kept"` and `"entries"`, keys as
    `[lod, x, y, z]`;
  - content is `{"uniform": m}` or `{"payload": {"len": n, "xxh64": "0x…"}}`; payload bytes are
    served separately as hex;
  - an entry is `{"empty": [six values]}`, `{"uniform": m, "base": b}` or `{"node": true}`.
- A `vx-ctl` test rebuilds the canonical stream from the JSON and the separately served payload
  bytes, and checks the digest (M7). `vx-ctl` then gains the edge to `vx-epoch` (ARCHITECTURE §3,
  at M7).
- B-DET-2 and DT-6 compare per-tick digests, recorded by an offline consumer, next to the hash
  lanes across worker counts, camera paths and `render.capture` calls (ADR 0018 §6). The
  recorder lives in `vx-test`, which gains the edge to `vx-epoch` when the recorder is built (by
  M4).

#### 10.4 Who may read contents

Ids and generations must not reach simulation code (ADR 0006 §1, ADR 0020 §8), but simulation
code holds `Epoch` values to publish them.

- Every read of an epoch's contents (lists, records, canonical bytes, digest) goes through the
  trait `EpochRead`, defined in the module `vx_epoch::epoch_read` and re-exported nowhere (no
  `pub use`, no glob, no prelude), so `use vx_epoch::*` cannot bring it into scope: a crate that
  calls its methods must name `EpochRead` or `epoch_read`. `Mirror` (§8.5) is in the module
  `vx_epoch::epoch_reference`, likewise re-exported nowhere.
- A source-scan test, built like ADR 0020 §8's, fails if any `.rs` file under `crates/` names
  `EpochRead`, `epoch_read` or `epoch_reference`, unless the file is in an allow-listed crate:
  `vx-epoch`, `vx-render`, `vx-light`, `vx-audio-synth`, `vx-audio-prop`, `vx-audio`, `vx-ctl`,
  `vx-test`, `vxe`. A new crate is denied until it is listed. The names are bare, as for
  `epoch_view` (§5), so `use vx_epoch::*; use epoch_reference::Mirror;` is caught too. The
  scanning test excludes its own file and lives in `vx-epoch` until `vx-test` exists. V16 also
  fails if any file under `crates/`, `vx-epoch`'s included, contains a `pub use` whose path names
  `EpochRead`, `epoch_read` or `epoch_reference`: a `pub use epoch_read::EpochRead as _` at
  `vx-epoch`'s root would bring the trait into scope through `use vx_epoch::*` without naming it.
  A text check cannot see every path (`use self::epoch_read as er; pub use er::*;` names none of
  the three), so V16 also includes compile-fail doctests in `vx-epoch`: `use vx_epoch::*;` and a
  call of an `EpochRead` method on an `Epoch` must not compile, and neither must
  `use vx_voxel::*; use vx_epoch::*;` and a call of a `PresentationView` method on a `VoxelWorld`.
  Each sits beside a doctest that compiles with the explicit import. V16 also fails on any glob
  `pub use` (`pub use ...::*`) in `vx-epoch` or `vx-voxel`.
- Stable rustdoc does not check a compile-fail doctest's error code (revision 7: with Rust 1.97,
  a block marked E0599 passed with E0425 on stable and failed on `nightly-2026-12-01`), so a
  compile-fail block could pass for the wrong reason. V16 therefore also checks that each
  compile-fail block equals its compiling twin except for its `use` lines, and the doctests
  also run on the pinned nightly (`cargo +nightly-2026-12-01 test -p vx-epoch --doc`).
- The scans read text, so code that reaches the compiler without being a scanned `.rs` file
  would escape them (revision 7, review finding F2). Both scans (this one and ADR 0020 §8's)
  flag as an offender every `include!` and every `#[path]` attribute, `cfg_attr` forms
  included, whose argument is not one string literal naming a regular `.rs` file of the same
  crate (`include_str!` brings in no code), and every symlink under `crates/`, which they do not
  follow; in the name scan the last applies only outside the allow-listed crates.
- B-EPOCH-1 is a benchmark of `vx-epoch` itself (its bench and example are `vx-epoch` targets),
  so `vx-bench` is not listed and gains no edge to it. `vx-epoch`'s normal dependencies stay
  `vx-core` and `vx-voxel`
  (§10.3); its dev-dependencies are `vx-bench` (the benchmark harness and V17's counting
  allocator), `vx-fixtures` (V1 on fixture sub-extents) and `vx-jobs` (the threaded tests),
  all workspace crates (revision 7). `vx-test` (by M4), `vxe` (M3) and `vx-ctl` (M7) gain their
  edges to `vx-epoch` in ARCHITECTURE §3 when they first use it (ADR 0019 L3).
- The producer API (`EpochProducer`, `EpochLog::new`, `flush`, `settle`) exposes no contents.
  `publish` (§6 rule 2) is crate-internal (revision 7): `finish_tick` publishes the epoch it
  returns, so no caller can publish an epoch twice, out of order or from another producer.

### 11. Slice-group epochs and far edits (ADR 0010 §3, §4)

- ADR 0010 §3's "slice-group epoch" is the ordinary tick epoch: E(N) contains every slice applied
  in tick N, across all admitted ops, as one transition. No epoch withholds an applied slice, and
  the record has no slice field.
- Each slice leaves a consistent simulation state with an exact ledger (ADR 0010 §3). Showing it
  shows the progressive cut gameplay sees. DE-3 needs the first change on screen within 2 frames,
  and a slice that detaches a part makes a body at most one tick later (DE-5 (i)); holding the
  slice back would show the body before its cut.
- Bulk-edit progress is simulation state, served by VXP from `vx-world` (M7).
- **I7:** an `ExtractFragment` or `BakeFragment` op is applied whole in the tick that creates or
  removes its body, so the world change and the body change are in one epoch. Slicing never
  separates them. This binds `vx-world` and `vx-struct` (M4); B-ATOM-1 checks it.
- **Far edits** (ADR 0010 §4) land at their due tick as an apply of that tick, so they appear in
  E(due) like any other apply; nothing is published at admission. Chunks that a far edit
  generates first are newly resident chunks (§12 item 1).
- Derived LOD > 0 updates (M2) ride the epoch of the tick that applies them. If M2 applies them
  later than their LOD-0 cause, the M2 ADR states the bound in ticks, and B-ATOM-1 covers the
  transition band.
- Size: at DE-3's rate a slice group lists ≈ 2,133 changed bricks, ≈ 0.26–0.36 MB of `changed`
  records and payloads, plus up to 1.21 MB of `kept` records when it carves Uniform ground and up
  to ≈ 152 KB of entries when chunks turn non-empty (§4).

### 12. Open items

| # | Item | Milestone | Decided by |
|---|---|---|---|
| 1 | Images of newly resident chunks (simulation windows, render rings, far edits' generated chunks): stamped with the tick of their content, ordered against epochs; region images instead of world-sized ones within PF-8 (no memory scales with world size); the memory budget of the slot and the waiting image | M2 (`vx-world`), M3 (`vx-render`) | B-EPOCH-1 (image bytes, build ms), B-RES, B-ATOM-1, PF-8 |
| 2 | Ids and generations of streamed chunks, including Uniform chunks with generation ≠ 1 (§2 images); whether residency may allocate ids without breaking digest reproducibility | M2 | the `vx-world` ADR; B-DET-2, B-FAR-DET-1 |
| 3 | `vx-world`'s store producing `PresentationDelta` and implementing `PresentationView` | M2 | a revision of ADR 0020 §8 (its allow-list gains `vx-world` for the `PresentationDelta` accessor and `PresentationView`); §10.4's allow-list is unchanged, because `vx-world` never reads epoch contents |
| 4 | The renderer's CPU memory for frozen and pending transitions and staged copies; its GPU pool headroom for a frozen transition and for a resync (an image uploaded while the old state is shown, C6); A_max, the most applies per tick, which C6's upload skip needs; the thread that runs T9, and with it whether `finish_tick` counts against PF-3 (§6 rule 2) | M3; A_max and T9's thread with `vx-sim` (M4) | B-ATOM-1 and B-COW-1 on B-FRAME-1; the M4 tick contract |
| 5 | Retention defaults (64 epochs; 24 + 8 MiB; W = 8) and the largest epoch of one tick. One B-FRAME-1 tick (34–47 MB, §4) exceeds the 24 MiB queue; W keeps a consumer up to W − 1 ticks behind out of `Lagged`, and W such ticks in a row hold W of them | M3; re-sized at M4 with field slices and fragment bodies | B-ATOM-1 on B-FRAME-1 at the per-tier caps: 0 resyncs; B-EPOCH-1 under stall scripts, on DS4 and B-FRAME-1 |
| 6 | DE-3 during a backlog: an edit made during a B-FRAME-1 backlog on LOW appears only after it (6–16 frames [EST c-dest F3]), so DE-3's ≤ 2 frames cannot hold for it. Proposed condition: DE-3 measured with no concurrent backlog, plus a reported, not gated, latency under B-FRAME-1 | M3 | the lead (ACCEPTANCE §7 item 19); B-ATOM-1 |
| 7 | The layouts of the later parts (§3), with their types (§3 "Types"): `BuildFx` records; bodies; field slices; audio events; environment; attribute planes. Their tags and `BuildFx`'s `EventKind` are reserved (revision 7) | M3b; M4; M4 (O12); M4/M6; by M4b; by M4 | superseding ADRs (§3 rule 2) |
| 8 | Audio event records, `EventId` order, the per-tick event cap, the audio worker's horizon H (< W ticks; at least the catch-up ticks that can follow the slowest tick the M4 tick contract allows, less one (Consequences), so that a worker whose jobs run on time does not drop after a slow tick; that contract must allow at most W − 1 catch-up ticks, or W is re-sized (item 5), because the epochs of the slow tick and of its catch-up ticks must stay retained until the worker's next job, and when bytes bind the queue keeps only its newest W (§6 rule 3)) and the ticks between its jobs, and the ring's capacity (≥ the per-tick cap) (§7.5); the audio worker's held epochs and geometry, budgeted against AU-8 once measured | M4 (produce), M6 (consume) | G-SCHED, G-LOD-DET; the M6 audio ADR |
| 9 | Partial switching under a backlog (bodies ahead of voxels, regional switches) | M3; M8 | B-ATOM-1, B-EPOCH-1, DE-3 data |
| 10 | Switch-frame table-patch cost on real GPUs (C4) | M3; M8 | B-ATOM-1 (counts), B6 (ms) |
| 11 | A coarser pending form (changed chunks instead of bricks) if per-brick transitions are too large under long stalls; or `REPRESENTATION` derived by each consumer from its own `from` state (the chunk's Uniform entry) instead of listed per brick | M3 | B-EPOCH-1 under stall scripts and on carving Uniform ground |
| 12 | Reference-counted payloads (option (c)) | M2 | B-EPOCH-1, the rule of §4 item 7 |
| 13 | Resets and lines (§6 rule 8; revision 7 fixes that the format needs nothing) | M2 (load); before the M4b+ track's item 14 (player replay, ADR 0024 §14.1, AR-04); M7 (rewind) | the superseding ADR of §6 rule 8; B-PERSIST-1; M7 gate 1 |
| 14 | VXP methods for epochs, their JSON Schema and the `vx-ctl` → `vx-epoch` edge | M7 | the M7 VXP contract (ADR 0018 §5); M7 gate 1 |

**B-EPOCH-1** (new; CPU, runs here). Stages: on W-TG, W-CITY and W-RUB-M1 with random and
scripted bulk edits (M1); through `vx-world` on DS1, DS3, DS5 and DS6 (M2, for §4 item 7); then
with LOW-cap upload emulation (M3); then DS4, DS5 and B-FRAME-1 (M4). Workloads include carving
Uniform ground and building in open air (§4). Consumer scripts: keeping up; a 6–16-frame
backlog; a 10 s stall; random pull and fold schedules; a large epoch followed by a 2T frame or by
a slow tick with catch-up ticks. It records: build time and bytes per tick, per list; ns per
record and per payload byte for build and merge; image bytes and build ms; the largest epoch;
peak log bytes and which retention limit binds; stash publishes and drops; resyncs; consumer-held
bytes. Checks: atomic consumers lose 0 entries; I1 at every switch; the log within §6's bound; no
consumer fewer than W ticks behind gets `Lagged`.

## Consequences

**Positive**

- An epoch is a self-contained value. A lagging consumer never needs the live world, so it cannot
  show a torn state.
- One type serves tick epochs, folds and images, and one merge serves multi-apply ticks, lag and
  images. Its rules are four monoids, one adjacency check and one id check.
- The simulation never waits for presentation during a tick, nothing in an epoch depends on
  presentation, and the log's memory is bounded even if no consumer runs.
- A large epoch cannot force a resync on a consumer fewer than W ticks behind.
- Every audio event meets the geometry of its own tick, in real time as offline (AU-7), and a
  stalled or slow real-time thread costs counted events, not an image build.
- Superseded intermediate payloads are never uploaded: a fold keeps only the latest content.
- Consumers can be built and tested against recorded epochs, decoded from canonical streams
  (SYN §4.3's fakes).

**Negative**

- Every changed brick's payload is copied once more at T9: ≈ 0.5–1.4% of the edit work at the
  DE-3 rate [DERIVED ADR 0021], not measured. A lagging renderer copies surviving payloads once
  per merge on top of that.
- Images are world-sized, and a resync builds one on the thread that calls `finish_tick`,
  `flush` or `settle` (the main thread for `flush`): a hitch, counted and failed by the
  benchmarks. Their budget is open (§12 item 1). Until A_max is fixed (M4), a resync re-uploads
  the whole image.
- 32 MiB of RAM goes to the log on every tier, from the reserve. The minimum window lets the log
  exceed it by up to W large epochs in each of the queue and the stash; the largest epoch is open
  (§12 item 5).
- A lock held across ticks can overflow the stash and force every consumer to resync. A lock
  held at T9 delays E(N) until the first `flush` after the lock is free, normally in the same
  platform-loop iteration (counted).
- Under overload, destruction appears late on screen, as ADR 0006 already accepts; DE-3 cannot
  hold for edits made during a backlog (§12 item 6). Body motion jumps once after a backlog.
- An audio worker that falls past retention loses events, and one that falls more than H ticks
  behind with a full ring (a stopped or slow real-time thread, its own late jobs, or more than
  H + 1 catch-up ticks after a slow tick) drops them (both counted); only offline consumers are
  lossless. Lockstep also means the worker cannot coalesce geometry over epochs that carry
  events.
- M2 must revise ADR 0020 §8 so that `vx-world` can produce presentation deltas and implement
  `PresentationView`.

**Follow-ups**

- Update STATUS.md (`vx-epoch` parts not implemented, by milestone; `vx-voxel`'s §5 additions
  missing), which the lead maintains. The amendments below are applied (Supersedes / Related);
  they add B-EPOCH-1 to the benchmark plan (ADR 0019 L4).
- Done on commit: the model, the measurement scripts and their recorded outputs are committed
  under `docs/research/prototypes/proto-adr0021/` (AGENTS.md §4; the prototypes README keeps
  "source code, scripts and raw outputs"), with the scripts' sha256 (Verification), so that every
  [MEAS ADR 0021] number can be traced and its command re-run: `epoch_model.py`, `sizes.rs`,
  `lockhold.rs`, `aadf_entries.py`, `representation_records.py`, `full_run.txt`,
  `sizes_out.txt`, `lockhold_out.txt`, `aadf_entries_out.txt` and `representation_out.txt`, with
  `SHA256SUMS` and a README that maps each figure to its output line.
- Raised against ADR 0020 §8 as the ADR README's open question 25: ids also leave `vx-voxel`
  through its public GPU and disk forms (`ChunkEntry::value()`, `ChunkNode::brick_ids()` through
  `VoxelWorld::chunk_node()`, the bytes of `VoxelWorld::chunk_blob()`), which the source scan
  does not cover. `crates/vx-voxel/README.md` lists this as a limitation; whether to close it
  before simulation crates exist (M2) is ADR 0020's question.

## Verification

**`vx-epoch` (M1).** Each item names a plausible bug it would catch.

- **V1 Image coherence (P5).** On random edit streams over small worlds and over sub-extents of
  W-TG, W-CITY and W-RUB-M1: after every tick, `fold(I(0), E(1), …, E(N))` and
  `merge(I(N − 1), E(N))` equal I(N) byte for byte. Streams include same-pass id reuse, Uniform →
  Node, Uniform → Empty, Node → Empty → Node, net-zero applies, and exposure neighbours inside
  untouched Uniform chunks. W-TG, W-CITY and W-RUB-M1 hold no Uniform chunk (`vx-fixtures`'
  statistics), so those cases occur on the small worlds only (revision 7). *Catches:* content
  read at the wrong time, stale generations or entries, a missing `REPRESENTATION`, a retirement
  not cancelled, bricks emitted in N2 order.
- **V2 Content.** The mirror's `content_hash()` equals `VoxelWorld::content_hash()` after every
  tick of V1. *Catches:* wrong payload bytes, a wrong Uniform material.
- **V3 Sequential equivalence (P3)** on consecutive real epochs, including `effect()` for keys
  retired in the window (§8.5 step 3). A key first touched by a non-born change or a `kept`
  record in x and retired in y gives the same `effect()` both ways (steps 4, 5). *Catches:* masks
  not ORed, exposure kept beside a change, retirements applied after allocations, a mirror that
  does not record a retirement or gives such a key no start.
- **V4 Exhaustive per-key test.** Every single-key transition that one to three applies can
  produce (ids {1, 2}, generations {1, 2}, three contents, masks {0x01, 0x02}, Uniform and Node
  starts), every pair and triple, every one-key mirror state: P2, P3 with `effect()`, P4, and
  closure. **Two-key extension:** one chunk with two brick keys and one shared lowest-free id
  pool, from every start state (empty, uniform or mixed content per key; ids and generations
  permuted; a Uniform chunk), every sequence of three applies that each set each key to empty,
  uniform or mixed content or leave it; P2, P3 with `effect()` and VR6 on every window of two and
  three applies, P6 on the three-apply tick, with generations modulo 2 and 4. The P1
  counterexample (§8.6) returns `MergeError::Id`. Negative controls: each mutated rule of the
  model's list must fail these checks, among them revision 1's mirror (a retirement not
  recorded in `dirty`) and a merge that drops `retired (K1, x)` when x is born at K2.
  *Catches:* any slip in §8.2's table or encoding; a cross-key merge bug.
- **V5 Associativity on real epochs.** Left fold, right fold, random bracketings and the binary
  counter give identical bytes and digests.
- **V6 Same-pass reuse.** One apply retires id x at K1 and allocates x at K2; the next retires K2
  and reallocates x at K1. Folds of 1, 2 and 3 epochs; the mirror never holds one id at two keys.
- **V7 Multi-apply ticks (P6).** E(N) built from k applies equals the fold of the k per-apply
  transitions.
- **V8 Producer guards** (negative tests): a skipped apply, reordered applies, `add_apply` after a
  later apply, `finish_tick`, `flush` or `settle` with an unreported apply, a tick that is not
  previous + 1. Each panics.
- **V9 Validation:** one rejection test per rule VR1–VR10, with and without the extent, among
  them revision 7's cases: an image whose Uniform entries imply overlapping id blocks or an id
  of `changed` (VR6), a Uniform base above `MAX_UNIFORM_BASE` (VR7), and an image's Node chunk
  without a brick (VR9); `merge` on the P1 counterexample returns `MergeError::Id`.
- **V10 Merge errors:** non-contiguous ticks, an image on the right, each lifetime violation, one
  id at two keys, a brick of a Uniform chunk that disagrees with its entry during normalization;
  and revision 7's representation rules: review finding F3's cases (a)–(d) after an image, a
  Node chunk set Empty with a live brick, a chunk leaving Uniform with an unlisted brick, a
  Uniform chunk with a rewritten brick, and an implied id reused, each with its control. The
  `Mirror` refuses each case (`Representation`, or `IdTwice` for the reused id), and the merge
  answers each with a valid image or an error (`Representation`, `MissingContent`,
  `UniformMismatch`, `Id`), never an invalid image or a panic. *Catches:* a consumer that keeps
  a brick the transition does not mention; a merge that returns an image breaking VR9.
- **V11 Digest.** For a fixed epoch over ADR 0020's two-chunk golden world, the byte stream is
  compared with bytes written by hand from §10.2, then its seed-0 XXH64 with a pinned value.
  Per-tick digests are equal when `vx-voxel`'s chunk order is permuted (ADR 0020 §7's test).
- **V12 Round trip.** Every epoch, image and fold of V1 round-trips through `canonical_bytes()`
  and `from_canonical_bytes` to an equal epoch with the same digest, and every list round-trips
  through `EpochRead`. Truncated streams, streams with trailing bytes and streams whose epoch
  breaks a VR rule are rejected. A later part framed under any reserved tag (§3) after a real
  epoch's voxel part is rejected with `ReservedPart`, never skipped, and every other trailing
  byte with `TrailingBytes` (revision 7).
- **V13 Log.** While a test thread holds the lock, the producer publishes 100 epochs and every
  `publish` returns; after release and one `flush` they appear in order, or after a counted gap with
  `Lagged` and the exact `oldest_from` if the stash overflowed. `settle` publishes while another
  thread holds the lock briefly. A stash left at the last tick, or before a pause, is published by
  the next `flush`. Retention by count and by bytes; one epoch above 24 MiB between small ones
  leaves a consumer up to W − 1 ticks behind without `Lagged`; a stashed epoch above 8 MiB followed
  by one more stashed epoch is not dropped. The image rules of §6 rule 5: no build at a stashed tick
  or by a `flush` under a held lock; an image that finds the lock held waits alone; a request served
  by a continued slot; a waiting image dropped with its continuation, the flag set again, and the
  next image built by the `flush` that empties the stash; a waiting image whose continuation the
  queue evicts when the stash reaches it, by count and by bytes, dropped and counted, the flag set
  again, and the next image built by the same call (revision 7). A request made while no tick runs,
  one deferred at the last tick before a pause, and one made after the last tick of a run are each
  served by the next `flush` that gets the lock. A consumer that starts before the first tick, while
  no tick runs, takes I(0) from the slot, and no image is built.
- **V14 Stress.** One producer thread and three consumer threads (atomic, stream, lossy) with
  random delays and stalls, some beyond retention and some through the last tick. After the
  producer stops, `settle` runs, then `flush` after every round of consumer steps, until each
  consumer has drained; a consumer that meets `Lagged` after the last tick restarts from the
  image `flush` serves. Every atomic consumer's mirror then equals I(S_n). The stream consumer
  has received every published tick epoch exactly once, in order of `to`, except its counted
  gaps (`Lagged`), which it reports with their tick ranges. Resyncs occur only in runs with
  stalls beyond retention. From M4 the same check runs on the audio-event part.
- **V15 Simulated renderer (M1's form of B-ATOM-1).** A consumer with a byte budget per frame
  follows C1–C6 on W-TG with DS1-like blasts; its simulated ticks run at most 3 applies. In every
  frame from its first switch on its mirror equals S(t) for its own t; before that switch I(0)'s
  uploads are in flight and it shows nothing (revision 7). It runs twice: with A_max unset, where
  every resync re-uploads the whole image (C6); and with A_max = 3, where the resyncs skip at least
  one brick and every brick skipped by C6 has the content of the image.
- **V16 Access:** the source-scan test of §10.4, the checks of §5 and §10.4 that no
  `pub use` under `crates/` names `PresentationView`, `epoch_view`, `EpochRead`, `epoch_read` or
  `epoch_reference`, the check that `vx-epoch` and `vx-voxel` have no glob `pub use`, and
  §10.4's compile-fail doctests, which catch a re-export the text checks miss.
- **V17 Allocation:** in steady state `publish` and `flush` allocate nothing and `finish_tick`
  allocates the new epoch's blocks only, at most six (counting allocator), reported against
  ME-5. Release builds count gross: exactly the blocks, no reallocation, no free. Debug builds,
  where `finish_tick`'s validation allocates and frees temporaries, count net (allocations
  minus frees) (revision 7).
- **V18 Determinism:** per-tick digests and per-tick work meters are equal with no consumers,
  with V14's consumers, with a lock held across ticks, and with image requests.
- **V19 B-EPOCH-1** (`vx-epoch`'s own benchmark, recorded in `docs/benchmarks/` with command,
  machine, commit and date). The M1 stage's deterministic counters and instruction counts are
  in `docs/benchmarks/0012-b-epoch-1-m1.md` (revision 7); it records no wall time.
- An independent reviewer checks the crate against this ADR (AGENTS.md rule 8).

**Model** (this ADR's evidence for §6–§8; not engine code). `epoch_model.py`, Python standard
library only. Revision 5's file, for this ADR's revision 7, has sha256
`e2bcc14a60ddd36b542cf4b91d1eaf7d327f9f155ff65c76881eebb435fc9fdd`. It is revision 4's file
(sha256 `7603eb200bf2bc65c6bacef79b2d6bc0fdc4ecd70e60c78ee63e4c6e1b08f1c1`, kept unchanged) with
revision 7's rules and their checks: §3's part frame and the decoder's rejection of a reserved
part (its events and bodies are framed this way), §8.5's representation preconditions and §8.3's
`representation` error, VR6's implied ids, VR9's `from < to` (revision 4 accepted `from ≤ to`)
and Node chunk with a brick, and §6 rule 5's queue-eviction case (R-1, where revision 4 asserted
that it cannot happen); its exhaustive per-key states sit next to an anchor brick in a Node
chunk, as step 6 requires; and the corrected wording of its audio worker. Every line of its full
run equals revision 4's apart from elapsed times, and it adds four lines. Revision 4's file was
revision 3's (sha256 `faed66425fd03aa0467f66b9532492da06c79c7ef2aa5418c9500e3fb2ad588b`) with
revision 4's rule (an empty queue continues the slot's image, §6 rule 5), its check and one more
printed line. Revision 3's file was revision 2's (sha256
`b237d301e8d6cc1b10e09314a5c863e3f943b197a9e7b989c496d8f5c9714697`) with revision 3's rules and
checks, and revision 2's was revision 1's (sha256
`d83f89c06485bd49d4845aa2e57c7ae2c051ba65986f5773f0a5f18104bf0774`) with revision 2's rules.
Revisions 5 and 6 of this ADR changed no rule the model implements and kept revision 4's file.
Command: `python3 -I epoch_model.py` (full run; `--quick` for shorter runs), in
`docs/research/prototypes/proto-adr0021/`, which also keeps revisions 1 to 4's files and
full-run outputs under `history/` (its README maps each figure to its output). Python 3.13.18,
the container of AGENTS.md §3, 2026-12-16. Results [MEAS ADR 0021]:

- **Scale.** 32 chunks of 2³ bricks of 2³ voxels; one voxel stands for one N2 block, so the
  8-bit mask is one bit per voxel. ADR 0020's apply rules at that scale: net diffs,
  representation decided once per apply, the retire-then-lowest-free commit pass, generations
  modulo 2¹⁶ (and 4 in one run), the conservative exposure rule, Empty entries with AADF-like
  values, 1–3 applies per tick (T3, T4, T6), sliced bulk edits, and model-only bodies (pose pair)
  and audio events. Byte counts use §2's measured record sizes. The log follows §6 (W = 8;
  `flush` and `settle` publish and serve image requests, and an empty queue continues the slot's
  image, rule 5); the audio worker follows §7.5 with H = 2 ticks (it drops only while the ring
  is full and its cursor is more than 2 ticks behind the newest epoch, which it reads from the
  log); after a full ring it re-pulls from its cursor instead of keeping the pulled `Arc`s, so
  its retention needs H plus the ticks between its jobs to be at most W (§7.5); renderers follow
  C6 with the upload skip checked against the true apply count. After the last tick of every run
  with consumers, `settle()` and then `flush()` run, once per round of consumer steps, until
  every consumer is at S(n) (V14). The model is single-threaded: consumers and lock holds are
  interleaved by a seeded schedule. It checks the algebra, the protocol and the bounds, not
  Rust's memory model (V13, V14 do).
- **Digest.** Its XXH64 reproduces `vx-core`'s 8 published vectors; §10.2's stream is hashed with
  it.
- **Exhaustive per-key check (V4).** 87 distinct single-key transitions; 7,569 pairs, of which
  4,264 are merge errors, all sound; 13,781 sequential-equivalence checks (state and effect);
  658,503 triples: 656,607 have identical bytes in both bracketings, and in the other 1,896 one
  side errs and no state applies all three. Draft B's mask reset and flag clearing give identical
  results on every pair and triple.
- **Negative controls**, each caught: mask replaced instead of ORed; `born` not ORed; kept flags
  replaced instead of ORed; earlier content kept over later content; no lifetime check;
  retirement dropped when a key is re-born; revision 1's mirror (a retirement not recorded in
  `dirty`).
- **Ids across keys (V4, §8.6 P1).** The P1 counterexample is refused with `MergeError::Id`, and
  no state applies x, then y. Two-key check, for generations modulo 2 and 4 each: 50 start states
  × 4,096 sequences of three applies = 204,800 sequences (36,450 distinct); P2, P3 with
  `effect()` and VR6 on 109,350 windows; P6 on 36,450 three-apply ticks. 17,146 applies reuse a
  retired id in the same apply, 14,068 windows retire an id at one key that is born at the other,
  and the ticks hold 4,420 `REPRESENTATION` and 3,722 `EXPOSURE` records. Negative control: a
  merge that drops `retired (K1, x)` when x is born at K2 is caught.
- **Reference run** (seed 7, 2,400 ticks, 2 frames per tick; log of 64 epochs and 48 + 16 KiB,
  §6's 3 : 1 split scaled down, W = 8). Consumers: two renderers (600 and 300 B upload budget per
  frame; binary-counter and left folds; the first stalls 300 frames = 2.5 s); the audio worker
  (a 200-tick job stall, a 200-tick real-time stall, random late jobs of 1–30 ticks, a ring of
  4,096 records); VXP range reads; an offline recorder fed by `finish_tick`'s return value; a
  4-tick lock storm, a lock held at 3% of T9s and of flushes, and taken between T9's publish and
  an image's put at 25% of ticks; `flush` once per frame.
  - (a) Atomicity: every renderer switch (2,235 and 1,885) and every audio-geometry step (1,806
    single epochs, 146 folds of up to 5 event-free epochs) shows a state equal to S(t); the
    recorder reaches S(N) at every tick; P5 holds at all 2,400 ticks; P6 at 1,878 ticks with up
    to 3 applies.
  - (b) Sequential equivalence: 1,020 folds of up to 5 epochs equal one-by-one application, in
    state and effect.
  - (c) Associativity: 253 VXP ranges in three bracketings, and 400 runs on real epochs (every
    adjacent triple, four bracketings, the binary counter).
  - Decoder (V12): 4,800 round trips (every E(N) and every fresh I(N)) and every VXP fold decode
    to the same bytes.
  - (f) Audio: 3,510 events handed on exactly once, in order, each with the worker's geometry at
    its own tick (asserted per event); 418 lost in 3 counted gaps (262 ticks), from the job stall
    and the late jobs against the model's byte-bound log; 0 dropped. Most events in one tick: 7.
  - Stash: 62 epochs went to the stash; 59 flushes published it. Resyncs: renderer 1 (its
    stall), audio 3; images built: 4. After the renderer's resync, 6 of the image's 235 bricks
    had equal (key, id, generation) within the apply bound, all with equal content (C6).
- **(e) Determinism.** Per-tick digests, per-tick work meters and world projections are
  identical to the reference run in every variant:
  - no consumers; another consumer seed; a 5 s renderer stall;
  - a 90-tick lock storm on a tight log (16 epochs, 6 KiB): 82 stash drops, 1 gap, 1 + 46
    resyncs, 47 images built, 3 requests deferred, 1,706 events lost in 46 counted gaps;
  - an offline run: `settle()` after every tick, and a reader of the log is at S(N) after all
    2,400 ticks; without `settle()` it would have waited on a stashed epoch at 75 ticks;
  - a renderer stall and an audio job stall that both last past the last tick: both consumers
    meet `Lagged` after it; after the last tick's T9, `flush` and `settle` build one image and
    serve one request with the continued slot; and every consumer is at S(2,400) after 609
    tick-free iterations. Control:
    with revision 2's producer (only `finish_tick` serves) the run fails with "a consumer did
    not drain after the last tick";
  - a ring of 14 records (2 × the most events in one tick): with jobs on time, no hold and no
    drop; with random late jobs of 1–30 ticks, 55 holds, 781 records dropped while the worker
    was more than 2 ticks behind, and 1 resync from a late job (revision 2's worker: 114 holds,
    no drop, 1 resync);
  - a ring of 3 records, below the most events in one tick, which §12 item 8 rules out: with
    jobs on time, 189 epochs with more events than the ring delivered whole over several jobs,
    3 records dropped and 0 resyncs; with late jobs, 1,311 dropped and 2 resyncs (revision 2's
    worker: 12 resyncs and 932 events lost);
  - a 5 s real-time stall with a ring of 14: with jobs on time, 458 records dropped and 0
    resyncs; with late jobs, 1,117 dropped and 3 resyncs from the late jobs. Control, revision
    1's worker (it waits while the ring is full), jobs on time: 465 events lost and 1 resync from
    an image.
- **(d) Memory under a stall.** One 1,500-tick run for each renderer stall of 0, 1, 2.5, 5 and
  10 s; §6 rule 4's bound is asserted at every publish. The queue peaks at 49,152 B (its
  budget), queue and stash together at 55,456 B, and all live epoch bytes at 51,449–61,092 B.
  The renderer resyncs once for stalls ≥ 2.5 s; what it holds peaks at 7,292–15,294 B, below
  the 17,408 B extent bound of one transition, checked every frame.
- **Generation wrap.** With generations modulo 4, so that pairs recur every 4 changes, all checks
  pass: 1,096 switches, 554 sequential-equivalence checks, 1 resync. Beyond C6's apply bound
  the resync found 38 equal (key, id, generation) triples, 10 of them with different content:
  the bound is needed (asserted: above 0).
- **Minimum window (Q9, §6 rule 3).** Engine-sized epochs on the model's log (64 epochs, 24 MiB
  queue, 8 MiB stash): ordinary epochs of 0.36 MB (§4), one large epoch E(N) of 26.2, 39.5 or
  52.5 MB (5 to 10 of 03's buildings removed in one tick, §4), catch-up ticks of 1.3 ms, and a
  consumer that pulls once per 60 Hz frame; 1,000 frame phases per case. Phases with a resync,
  the same for all three sizes:

  | After E(N) | W = 1 | W = 2 | W = 4 | W = 8 |
  |---|---|---|---|---|
  | nothing (on time) | 0 | 0 | 0 | 0 |
  | one 2T frame | 1,000 | 0 | 0 | 0 |
  | E(N) takes 50 ms; catch-up ticks follow | 922 | 844 | 0 | 0 |
  | both | 1,000 | 1,000 | 922 | 0 |
  | a lock held from just before E(N) to just after E(N + 1) | 1,000 | 1 | 0 | 0 |

  Control without a large epoch (W = 1, the worst case): 0.
- **Stop, pause, V13 and images.** E(50), stashed at the last tick, is published by the next
  `flush`. With the lock held at T9 and for three more frames, E(20) is visible at frame 4, the
  first frame with the lock free. 100 publishes under a held lock leave 39 epochs in the queue after
  one flush (61 stash drops) and `Lagged(oldest_from = 61)` for a consumer at 0, with the model's
  scaled budgets; with the M1 budgets (64 epochs, 24 + 8 MiB) the crate keeps 64 stashed epochs,
  drops 36, publishes E(37)–E(100) after one flush and returns `Lagged { oldest_from: 36 }`
  (`v13_100_publishes_under_a_held_lock_then_one_flush`; revision 7 says which budgets each figure
  uses). `settle()` publishes under contention. Rule 5 driven directly: a request at a stashed tick
  builds nothing, nor does a `flush` under the held lock; the next `flush` builds I(101), which
  finds the lock taken and waits alone, and a request meanwhile builds nothing; the `flush` that
  moves I(101) to the slot serves that request with the continued slot; a waiting image is dropped
  with its continuation after 3 stash drops, nothing is built while the stash holds epochs, and the
  `flush` that empties the stash builds the next image.
- **Images while no tick runs (Q13, V13, V14).** Three cases: a consumer that meets `Lagged`
  after `settle()` at the end of a 300-tick run; a request deferred at the last tick before a
  pause (E(101) stashed); a request made during a pause whose first `flush` meets a held lock.
  The first, first and second tick-free `flush` serve them, with one image each, equal to the
  image built from the world at that tick. Revision 2's producer serves none of them in 1,000
  tick-free iterations (asserted). A fourth case, revision 4's: a consumer that starts before
  tick 1 while no tick runs takes I(0) from the slot at the first paused iteration, with no
  image built, and follows ticks 1–3 from it. With revision 3's model, which read an empty queue
  as not continuing the slot, it takes no image in 100 paused iterations, and 100 images are
  built (asserted).
- **Audio horizon (Q14, §7.5).** A stub log whose epochs carry only events; one worker job and
  one real-time drain per tick unless stated; H = 2. Cases: (a) 20 events per tick, ring 64, a
  real-time stall at ticks 50–350 of 450; (b) 10 events after 19 quiet ticks, ring 3; (c) 5
  events after 5 quiet ticks, ring 3; (c′) two 3-event epochs in one job (a job every 2 ticks)
  after quiet ticks, ring 3; (c″) 1 event per tick, quiet ticks 21–25, then 5 events, ring 3;
  (e) 3 events per tick, ring 8, a real-time thread that drains at most 2 per tick. Records
  dropped / geometry resyncs:

  | Case | Revision 3 | The check's proposal | Revision 2 | Never dropping (revision 1) |
  |---|---|---|---|---|
  | (a) | 5,896 / 0 | 5,956 / 0 | 5,956 / 0 | 0 / 1 |
  | (b) | 0 / 0 | 0 / 0 | 7 / 0 | 0 / 0 |
  | (c) | 0 / 0 | 0 / 0 | 2 / 0 | 0 / 0 |
  | (c′) | 0 / 0 | 0 / 0 | 3 / 0 | 0 / 0 |
  | (c″) | 0 / 0 | 0 / 0 | 2 / 0 | 0 / 0 |
  | (e) | 585 / 0 | 585 / 0 | 0 / 3 | 0 / 3 |

  Revision 3's rule delivers every event of (b)–(c″) in order (asserted) and resyncs in no
  case. The check's proposal differs only in (a), where it also drops the 60 records that
  revision 3 holds while the worker is within the horizon.
- **Revision 2's checks would have caught the reviews' defects**, each through an assertion, so
  the run fails if it comes out otherwise: revision 1's retention (W = 1 has resyncs in every
  case but the on-time one); its stash without `flush` (the stop and pause checks; the offline
  reader's count of ticks it would have waited, which must be above 0); its mirror (the negative
  control); its audio worker (the per-event geometry assertion; the control run's resync); a
  merge without the id check (the P1 counterexample and the two-key control); and an upload skip
  without the apply bound (equal triples with different content beyond it, which must be above
  0).
- **Revision 3's checks would have caught the checkers' defects** in the same way: revision 2's
  producer (the three tick-free cases and the run with stalls past the last tick, which must
  fail to drain) and revision 2's horizon (drops in (b)–(c″) and resyncs in (e), which must be
  above 0). Revision 4's check catches revision 3's reading of an empty queue (no image taken
  and 100 built, asserted).
- **Revision 7's rules (revision 5 of the model).** (e) A waiting I(101) with 64 stashed
  epochs: the T9 that gets the lock evicts its continuation by count; the image is dropped, the
  flag set again and the drop counted, and the same `finish_tick` builds I(166). Control,
  revision 4's put: I(101) goes to the slot, the slot rule drops it in the same drain, the flag
  stays cleared and no image is built. Part frames: 60 real epochs round-trip (47 with events, 38
  with bodies, 8 voxel-only, whose streams end with the voxel part); rejected: an empty part (1),
  a bad part length (1), parts out of order (2), an unknown part version (1), a reserved part (9)
  and trailing bytes (251); control: skipping a reserved part changes the stream and the digest.
  Representation: 12 directed transitions after an image; 8 are refused by the preconditions
  (F3's (a)–(d) among them), the merge answering each with a valid image or an error, never an
  invalid image; 3 are admitted, each merged into the image of the state the consumer reaches;
  an implied id reused gives `IdTwice` and `MergeError::Id`. Control, revision 4's consumer: it
  admits all 8 refused ones, and P1 or P3 fails for each.
- Run time: 9 min 43 s (`time`, real; 7 min 3 s user), 2026-12-16 12:44–12:54 UTC, while the
  container's load average was ≈ 10.0–15.9 on 4 cores from other work, so the time is not
  representative. Revision 4's file took 6 min 49 s, revision 3's 5 min 36 s, revision 2's
  9 min 9 s and revision 1's 2 min 7 s, under other loads.
- **Measurement scripts** behind Context's [MEAS ADR 0021] numbers, sha256:
  - `sizes.rs`: `de524746dda24c79f5ae167de68b7983961850b3315bd5f21bbffeefd0417371`
  - `lockhold.rs`: `90385414538b953b4c19eec95949bd2aa7d11c201f95edddbc3dc6a61f8f8d6a`
  - `aadf_entries.py`: `1430885f03e1c82966733375b563c1e09a5a3791263f1abc2253ba7647e34c51`
  - `representation_records.py`:
    `bd9e3ba0a9a7ea8b0a5d89b661ed848bbdd60f5e921e5f9d36e1e5749a1607a4`

**Later gates.**

- B-ATOM-1 (M3; ADR 0019 L4): I1, I2 and, from M4, I6 per frame on DS4 and B-FRAME-1 at the
  per-tier caps; 0 ghost and 0 hole voxels (DE-6); 0 resyncs.
- B-DET-2 and DT-6 compare per-tick epoch digests and work meters next to the hash lanes.
- M6: the real-time audio render runs under a counting allocator with epochs flowing (AU-8). The
  audio worker is checked as §7.5 states it: every event is handed on with the geometry of its
  own tick; a burst larger than the ring's free space, after a quiet period or not, is delivered
  whole over several jobs while the worker stays within H ticks of the newest epoch; a real-time
  thread that stops for longer than retention, or drains more slowly than events arrive, makes
  the worker drop counted events and never resyncs the geometry.
  G-SCHED reports stash publishes against AU-6.

## Supersedes / Related

Amendments made by this ADR. The ADR is in force for M1, like ADR 0020, so its amendments take
effect now; they were applied in the commit that added it. A later revision of this ADR revises
its amendments, and the amended text, in the same commit. In ADRs 0006, 0010, 0011, 0013, 0014,
0016, 0018 and 0020 each amendment is a note "Amended by ADR 0021 §x: …" beside the text it
amends, which stays as written, except ADR 0020's forward references to this ADR, which now read
as done (its row below); ADR 0019 gets a sentence after its table, as ADR 0022 L38 did.
Elsewhere, quoted text is the replacement, with this ADR's section references written out as
"ADR 0021 §x" where the target needs them.

| Amended | Change |
|---|---|
| ADR 0006 §2 | A note at item 1: the renderer does items 1–4 (edit arena, staging, deferred frees, repack) when it uploads a frozen transition (§7.4, C3, C4); the simulation's store does its own copy-on-write and never chooses GPU placement |
| ADR 0006 §3, §6 | The epoch record is §2's voxel part plus §3's later parts. Light-change regions are derived, not stored. Ownership, retention and coalescing are §4–§8 |
| ADR 0010 §3 | A note: a "slice-group epoch" is the tick epoch (§11); fragment ops are not split from their bodies (I7); the derived work there is LOD parents and, if enabled, the SDF residual; upload staging is the renderer's (§4 item 6), and lighting invalidation is `vx-light`'s, from the transition `vx-render` switches to (§3, C7) |
| ADR 0010 §4 | A far edit's result appears in E(due), the epoch of the tick that applies it (§11) |
| ADR 0011 §2, §5 | Notes: at §2, the renderer freezes a transition and switches to it only when its uploads are resident (§7); at §5's first bullet, decoders and the renderer, from a frozen transition (§7.4), write into the staging ring |
| ADR 0013 §2 | Field slices are a keyed part (§3); the layout comes with O12 |
| ADR 0014 §2 | Light-change regions come from the transition `vx-render` switches to (C7) |
| ADR 0016 §1, §5 | Event records and `EventKind` live in `vx-epoch`; the audio worker converts them into `vx-audio`'s ring records. The real-time thread never holds an epoch (C8). The worker's guarantees are §7.5's; its lockstep keeps §3's event-time geometry |
| ADR 0018 §2, §3 | T9 is `finish_tick`: read content once, build E(N), publish without waiting, serve an image request. The platform loop calls `flush(&view)` once per iteration, after its ticks, also when no tick ran; `settle(&view)` runs only after the last tick and in offline runs; both publish the stash and then serve an image request (§6 rules 2 and 5), and an image that `flush` builds counts against PF-3. The render consumer runs on the main thread; its merges and copies are jobs (§7.4) |
| ADR 0019 L4 | A sentence after the benchmark table: "ADR 0021 §12 adds B-EPOCH-1, first run in M1, with stages in M2, M3 and M4." |
| ADR 0020 header, Follow-ups and "Related" | A note under "It leaves open": there is no `GpuDelta`; the renderer derives its GPU work from the transition it froze (§7.4). The forward references read as done: "It does **not** decide the `vx-epoch` record and its retention: ADR 0021 does, and M1 gate 5 waits for both."; the follow-up reads "ADR 0021: the `vx-epoch` record and retention (M1 gate 5)."; "0021 (to come)" reads "0021" |
| ADR 0020 §6 | "Holding reuse back while frames are in flight" is withdrawn; a hold-back, if any, is counted in ticks (§10.1) |
| ADR 0020 §8 | `PresentationDelta` gains `apply_seq`. `vx-voxel` gains the trait `vx_voxel::epoch_view::PresentationView`, re-exported neither at `vx-voxel`'s root nor by `vx-epoch` (with `extent()`, iteration over chunks in Morton order and over each chunk's non-empty bricks; `vx-epoch` orders a chunk's bricks by `BrickKey` Morton order, §5), for `vx-epoch` only: the source scan also fails if a file outside its allow-list names `PresentationView` or `epoch_view`. It gains the type `LogicalEntry` with `LogicalEntry::from_value` (§5) |
| ARCHITECTURE §1 | G-P5 row, crates column: adds `vx-render`, which owns the GPU pool allocator (§7.4; ARCHITECTURE §3 row below) |
| ARCHITECTURE §3 | `vx-epoch` row, contents: "**Contract.** Epoch record (voxel part; later parts by ADR 0021 §3, whose tags are reserved), `EpochLog`, `EpochProducer`, merge, `Mirror`, event records (`BuildFx` from M3b, audio events from M4)"; dependencies stay `vx-core`, `vx-voxel` (dev-dependencies `vx-bench`, `vx-fixtures`, `vx-jobs`, §10.4). `vx-world` row: "TLSF segments, brick copy-on-write and repack" reads "brick copy-on-write in its CPU store". `vx-render` row adds "GPU pool: the TLSF allocator in `vx-gpu`'s segments (ADR 0006 §4, D14), copy-on-write into the pool, deferred frees and repack (ADR 0006 §2 as amended by ADR 0021)". New edges, each listed when first used: `vx-test → vx-epoch` (the offline digest recorder, by M4), `vxe → vx-epoch` (M3), `vx-ctl → vx-epoch` (M7). `vx-test` row, milestone: "M7 (created earlier as needed: the source scans from M2, ADR 0020 §8; the offline digest recorder by M4, ADR 0021 §10.3)" |
| ARCHITECTURE §4 | T3 reads "vx-world apply: brick copy-on-write in the CPU store, masks, chunk distance field, mass ledger, EditReport". T9 reads "publish epoch E(N) (ADR 0021): voxel part; from M3b `BuildFx` records; from M4 bodies, field slices, audio events" (the `BuildFx` clause from revision 7). The audio column's header "[audio thread; constant latency]" reads "[audio worker jobs → SPSC ring → real-time audio thread (ADR 0021 §7.5, C8); constant latency]" |
| ARCHITECTURE §5.1 | `fn gpu_delta(&mut self) -> GpuDelta;` is removed, and `GpuDelta` leaves the TODO of concrete types: the renderer derives its GPU work from the transition it froze (§7.4) |
| ARCHITECTURE §5.3 | The contents table is replaced by §2–§3. The invariant "Bulk edits publish at slice-group epochs (ADR 0010)" reads "A slice-group epoch is the tick epoch (ADR 0021 §11)". Of the TODOs, ownership and retention (06 §6.3's triple buffer) and weather are closed by §4, §6 and §3; the field-slice layout (O12) stays a TODO. A list "Publication and consumers" summarizes §5–§8, among them: "`EpochLog`'s queue keeps at most 64 epochs and 24 MiB, and the producer's private stash at most 64 epochs and 8 MiB; the newest W = 8 epochs of each are never evicted or dropped for bytes [ALLOC ADR 0021]" |
| ARCHITECTURE §6.2 | "Derived work" row: "LOD parents and SDF residual run as metered jobs off the dirty list; upload staging is the renderer's, from the transition it freezes, and lighting invalidation is `vx-light`'s, from the transition the renderer switches to (ADR 0021 §3, §4 item 6, C3, C7)". "Output" row: "`EditReport` (§5.1); the apply's `PresentationDelta` (ADR 0020 §8), from which `EpochProducer` builds E(N) at T9 (§5.3; ADR 0021 §5)" |
| ARCHITECTURE §6.4 | "read through a read-only snapshot (09 §4.1)" reads "kept by the audio worker as an epoch consumer, in lockstep with the events (ADR 0021 §7.5)". The TODO "Whether `EventKind` lives in `vx-epoch`" is removed (§3) |
| ARCHITECTURE §6.6 | "Lighting input" row: the contract reads "`LightingFrameInput { camera, sun, atmosphere, weather, analytic_lights, transition: &Epoch, media, frame }`: `transition` is the one `vx-render` switches to in that frame, from which `vx-light` derives its light-change regions (`EditRegion`s; grouping is M5's)", and the source adds "ADR 0021 §3, C7" |
| ARCHITECTURE §8.3 | RAM table, a new row: "Epoch log (ADR 0021 §6): 24 MiB queue + 8 MiB stash \| 0.034 \| 0.034 \| 0.034 GB \| [ALLOC ADR 0021]; TODO (ADR 0021 §12 items 1, 4, 5 and 8): the newest 8 epochs of the queue and the newest 8 of the stash, which stay beyond 24 and 8 MiB (8 B-FRAME-1 ticks hold 272–376 MB [DERIVED ADR 0021]; ADR 0021 §6 rule 4), the image slot and the waiting image, and the epochs and transitions consumers hold (the renderer's and the audio worker's)"; the Reserve row becomes 1.016 / 2.116 / 3.066 GB, so the rows still sum to the caps |
| ARCHITECTURE §10 | Index row: "\| 0021 \| Presentation epochs: record, byte ownership, retention and coalescing (Proposed, in force for M1) \| D10 details: epoch record, ownership, retention, coalescing, consumers; §5.3 and §6.4 TODOs \| `[0021](adr/0021-presentation-epoch-record-and-retention.md)` \|" |
| ACCEPTANCE PF-3 | Metric: "Main-thread CPU per frame, p99 (input, tick orchestration, interpolation, `EpochProducer::flush` (with any image it builds) and the render consumer's pulls, freezes and switches (ADR 0021 §6 rule 2, §7.4), submission only; SYN §5.3)" |
| ACCEPTANCE DE-3, §7 | A note pointing to §12 item 6 (DE-3 during a backlog) and to a new open item for the lead, §7 item 19, which states it |
| ACCEPTANCE DE-6 | The oracle checks §9's invariants |
| ACCEPTANCE DT-6, B-DET-2 | Per-tick epoch digests and the producer's per-tick work meters are compared next to the hash lanes |
| ACCEPTANCE AU-6 | A note: an epoch stashed at T9 reaches the log at the first `flush` or `publish` after the lock is free, normally in the same platform-loop iteration; G-SCHED reports the count and the delay (§7.5) |
| ADR README, "Known corrections to SYNTHESIS" | A new row for SYN §6 M1 gate 5, which quotes the gate's text and corrects it: "the gate also freezes ADR 0020 and ADR 0021, the `vx-voxel` and `vx-epoch` contract details: both are in force for M1 and become Accepted at the freeze (their headers)". SYNTHESIS's body is not rewritten (ADR 0019 L30) |
| ADR README | Index row: "\| [0021](0021-presentation-epoch-record-and-retention.md) \| Presentation epochs: record, byte ownership, retention and coalescing \| Proposed; in force for M1, revisable until the M1 freeze \| Epoch record, byte ownership, retention, coalescing, consumers; ARCHITECTURE §5.3 and §6.4 TODOs; ADR 0020's `GpuDelta` \| M1 gate 5 \|". Tag table, a new row: "\| `[ALLOC ADR NNNN]` \| A budget that ADR allocates: a number benchmarks are judged against, not a prediction (introduced by ADR 0021) \|". Decision map: D10's Secondary column reads "0021". Open question 18's settlement adds "ADR 0021 §12 adds B-EPOCH-1 (M1; stages in M2, M3 and M4)." A new open question 25, "Ids outside the presentation delta" (Follow-ups) |
| `docs/research/prototypes/README.md` | Path mapping, a new row: "\| `proto-adr0021` \| ADR 0021 (epoch model and measurement scripts) \|" |

Related: 0002 (determinism, one-way flow), 0003 (contract crates), 0010 (slicing, far edits), 0011
(uploads), 0015 (bodies), 0016 (audio threads), 0017 (load), 0018 (T9, VXP, threads), 0019 (L3,
L4, L5, L13, L26), 0020 (`PresentationDelta`, ids), 0022 (L39). 06 §6.3's triple buffer is not
used for epochs, which are deltas (Q3); a later-wins state part may still use one. Research
reports are not rewritten, so 06 is not amended.

## Revision history

- **Revision 1 (2026-12-16).** First version, synthesized from drafts A and B and checked with
  the model.
- **Revision 2 (2026-12-16).** Resolves the 30 findings of two adversarial reviews of revision 1:
  "contract" (5 medium, 16 low) and "lifecycle" (1 high, 5 medium, 3 low). None is rejected;
  overlapping findings got one fix. The reviews' confirmations (the record, the merge algebra,
  the exhaustive per-key results, the bounded log, the determinism results) are kept.
  - §6 rules 3–4, Q9: the newest W = 8 epochs of the queue and of the stash are never evicted or
    dropped for bytes; the memory bound and §12 item 5 say what that costs; the §8.3 row lists
    the open budgets (lifecycle 0, contract 13).
  - §6 rule 2, §7.1, §7.5, Q10: `flush()` (`try_lock`, once per platform-loop iteration) and
    `settle()` (blocking, after the last tick and in offline runs); offline consumers take E(N)
    from `finish_tick` or read the log after `settle()`; "never held back" is replaced by a
    counted delay reported against AU-6 (contract 1, lifecycle 1).
  - §7.5, §7.1, C8, Q11: one audio worker in lockstep (geometry of E(N) before its events; folds
    only over event-free epochs); records converted into `vx-audio`'s ring records; a full ring
    holds the rest of E(N) and resumes; drops only after a real-time stall longer than the
    horizon H < W; restart from an image after `Lagged` (contract 2, lifecycle 3).
  - §8.5: what a retirement does to the mirror's `dirty`, and what `effect()` reports for a key
    empty at `to` (lifecycle 2).
  - C6, §7.4, §12 item 4, Q12: the upload skip for equal (key, id, generation) under an apply
    bound, A_max, and the GPU headroom of a resync (lifecycle 4).
  - Context, §4 item 6, §6 rule 3, §11: the sizes of `kept` `REPRESENTATION` records and of
    `entries`; the count binds only while the mean epoch is ≤ 384 KiB; §12 item 11 adds derived
    `REPRESENTATION` (lifecycle 5).
  - §8.6 P1, §8.2, §2, V4, V9, V10: `merge` checks VR6 and returns `MergeError::Id`; the two-key
    check (lifecycle 6).
  - §6 rule 5: an image is built only at a tick whose epoch reached the queue, so at most one
    image waits in the stash; a continued slot serves a request; a waiting image is dropped with
    its continuation (lifecycle 7).
  - §5 item 4, §10.1, V18: the work meter covers E(N) only; image and stash activity are
    presentation counters in `stats()`, never a work meter or an overload input (lifecycle 8,
    contract 11).
  - §2, §5: `LogicalEntry` and `BrickBytes` in `vx-voxel`; `PresentationView` is a trait with
    `extent()`; images emit bricks in Morton order through a checked permutation (contract 0,
    contract 10).
  - §2: the validation rules are VR1–VR10, distinct from Verification's V1–V19, and every
    reference names its list (contract 8); `validate` takes the extent, and `merge` checks the
    extent-free rules (contract 9).
  - §10.3, V12: `from_canonical_bytes` and the round trip (contract 17). §10.4: `vx-bench` leaves
    the allow-list; the edges of `vx-test`, `vxe` and `vx-ctl` (contract 12).
  - §3: the types of the later parts (contract 20) and the weather rule (contract 16). §11: far
    edits (contract 18). §7.3: several epochs can arrive in one frame (contract 19).
  - §4: the copies on the upload path of a lagging renderer (contract 5); W-CITY's ≥ 63.7 MB
    (contract 14); §4 item 7 and B-EPOCH-1's M2 stage on DS1, DS3, DS5 and DS6 (contract 7).
  - §7.1, §7.4: the renderer runs on the main thread, with merges and copies as jobs
    (contract 6). V14's M1 form checks tick epochs, not events (contract 3).
  - The amendments table adds ADR 0006 §2, ADR 0010 §3–§4, ADR 0011 §5's text, ADR 0018 §2,
    ADR 0020's header and "Related", ARCHITECTURE §5.1, §6.2, §6.4 and §10, the
    §5.3 TODOs, ACCEPTANCE AU-6, the ADR README and the prototypes README (contract 4). Context
    and Follow-ups commit every script behind a [MEAS ADR 0021] number (contract 15).
  - Verification, "Model": revision 2's model and its results; for each defect the reviews
    found, an assertion that its check detects revision 1's rule.
- **Revision 3 (2026-12-16).** Resolves the 22 items that two independent checks of revision 2
  left open: contract 4, 9 and 13 and lifecycle 0, 2 and 3, which revision 2 resolved in part,
  and 16 new defects (contract: 1 medium, 8 low; lifecycle: 2 medium, 5 low). None is rejected;
  where a check proposed two remedies for one defect, one rule now covers both.
  - Q13, §5, §6 rules 2 and 5, C6, V8, V13, V14: `flush(&view)` and `settle(&view)` serve a
    pending image request after they publish, as `finish_tick` does, so a consumer that meets
    `Lagged` during a pause or after the last tick of a run restarts. The contract check proposed
    a separate `serve_image`, the lifecycle check `flush` in tick-free iterations; the driver
    already calls `flush` every iteration, so no new call is needed.
  - Q14, §7.5, Consequences, Later gates: the audio worker drops records only while the ring is
    full and its cursor is more than H ticks behind the newest epoch, so a burst after a quiet
    period is held, not dropped, and a slow real-time thread cannot force a resync (lifecycle 3
    and its new defect). Of the check's two criteria this keeps the lag criterion, which alone
    bounds the worker's lag; the model runs both forms.
  - §7.5 and Options, "Audio event loss": events lost to `Lagged` reach up to the restart
    image's tick and can be recent (lifecycle 0).
  - §8.5 steps 4 and 5, V3: the start of a key first touched by a non-born change or a `kept`
    record (lifecycle 2; the model already did this).
  - §2, §9 I3: which actor runs `validate` with the extent (contract 9).
  - §5, header, ADR 0020 §8 row: `PresentationView` lives in `vx_voxel::epoch_view`, is not
    re-exported, and the scan covers its name; `brick()` returns `vx-voxel`'s existing
    `NodeBrick` instead of a new `BrickBytes`; `LogicalEntry::from_value` relates it to
    `EntryValue`; the row describes §5's iteration (contract).
  - §3: the pose type is `vx-voxel`'s if `BakeFragment` defines one (contract).
  - §6 rules 1–3, §4 item 6: the measured lock holds; T9's thread and PF-3, now §12 item 4; the
    stash's epoch counts; the `entries` sizes; ADR 0011 §5 quoted verbatim (lifecycle, contract).
  - C6, V15: A_max is a parameter of the consumer, and V15 runs with and without it (both
    checks).
  - §12 items 3, 4 and 8; the amendment rows for ADR 0010 §3, ARCHITECTURE §1, §3, §4, §6.2 and
    §8.3, and ACCEPTANCE AU-6 (contract 4 and 13, lifecycle).
  - Context, Follow-ups: the recorded outputs are committed with the scripts; a follow-up raises
    `vx-voxel`'s other public id paths against ADR 0020 §8 (contract).
  - Verification, "Model": revision 3's model and its results, with checks for both new rules
    and controls that fail on revision 2's rules.
  - On commit (same day, no rule changes): the prototype directory is `proto-adr0021`, as the
    prototypes README names directories; the model's earlier revisions and their outputs are kept
    in its `history/`; a quoted link in the amendments table is code-formatted; Context's sentence
    on the README's tag table reflects the applied amendment; the amendments were applied as
    notes (Supersedes / Related).
- **Revision 4 (2026-12-16).** Resolves two checks of the committed revision 3, "content"
  (12 findings) and "integration" (16 findings and one deferred item), and applies the lead's
  rulings on them. Three rules are made explicit (the first three items); no other rule changes:
  - §6 rules 5 and 6, V13: an empty queue, which occurs only until the first tick epoch reaches
    it, continues the slot's image, so a consumer that starts before tick 1 while no tick runs
    takes I(0) and nothing is built (content 1). The model checks it, with revision 3's reading
    as a control.
  - §7.5, Q14, §12 item 8, Consequences: the audio worker keeps the `Arc`s its pulls return, so a
    stopped or slow real-time thread cannot push it out of retention; a ring with free space
    never causes a drop; more than H + 1 catch-up ticks after a slow tick also cause drops, and
    the M6 ADR sizes H for them (content 2, 4, 6). The model's worker keeps revision 3's reading
    (it re-pulls from its cursor; Verification, "Scale"), so the kept-`Arc` rule is argued in
    §7.5 and checked at M6 (Later gates).
  - §5, V16 and the ADR 0020 §8 row and note: `vx-epoch` does not re-export `PresentationView`
    or `epoch_view`, and V16 checks that no `pub use` names them (content 3).
  - Q13: image builds move onto the platform loop (content 5). §6 rule 2 and the ADR 0018 §2
    note: PF-3's values, and an image that `flush` builds counts against PF-3 (content 11).
  - Verification: the run that stalls through the last tick prints the requests served after
    the last tick (content 7); the model is revision 4, re-run in full; revision 3's model and
    run are kept in `history/rev3/`.
  - Supersedes / Related: the amendments are in force now, and a revision of this ADR revises
    them in the same commit; amendments to ADRs are "Amended by ADR 0021 §x" notes, and the rows
    for ADR 0006 §2, ADR 0010 §3, ADR 0011 §2 and §5, ADR 0018 and ADR 0020 describe those notes
    (content 8, integration 1 and 6).
  - SYN §6 M1 gate 5 is corrected in the ADR README's "Known corrections to SYNTHESIS", because
    SYNTHESIS is never rewritten (ADR 0019 L30) (content 9, integration 3).
  - B-EPOCH-1 joins ADR 0019 L4, as a sentence after its table like ADR 0022 L38's B-L7, and the
    ADR README's open question 18 (integration 4); the id paths outside the delta are the ADR
    README's open question 25 (integration 16); DE-3 during a backlog is ACCEPTANCE §7 item 19
    (integration 15).
  - ARCHITECTURE §8.3: the reserve is 1.016 / 2.116 / 3.066 GB, so the rows sum to the caps, and
    the epoch-log TODO names the newest W epochs of both the queue and the stash (integration 2
    and 7). ARCHITECTURE §5.3's retention bullet and voxel row, §6.2's "Output" row, §6.6's
    lighting input and §3's `vx-test` milestone (content 10, integration 8, 10, 11 and 12).
    ACCEPTANCE PF-3 names the epoch work on the main thread (integration 9).
  - Context and Follow-ups describe what the commit did (content 12); the prototype README gives
    the wrappers that reproduce the recorded files' layout (integration 13);
    `crates/vx-voxel/README.md` lists §5's missing additions (integration 5).
  - Left to the lead, who maintains those files: STATUS.md (integration 5) and the progress board
    (integration 14). The planned `vx-epoch` edges stay a note in ARCHITECTURE §3 until each
    crate first uses `vx-epoch` (the deferred item).
- **Revision 5 (2026-12-16).** Resolves the re-check of revision 4: six new low findings
  (N1–N6) and integration 5, which revision 4 resolved in part. Two rules change (the first two
  items); the rest is wording, and the model is unchanged:
  - §10.4, §8.5, V16: `EpochRead` is defined in the module `vx_epoch::epoch_read` and `Mirror`
    in `vx_epoch::epoch_reference` (was `reference`), both re-exported nowhere, so
    `use vx_epoch::*` cannot bring the trait into scope. The source scan's names are bare
    (`EpochRead`, `epoch_read`, `epoch_reference`), so a glob import followed by a relative path
    is caught, and V16 fails on a `pub use` that names any of them (N5).
  - §12 item 8: H is at least the catch-up ticks after the slowest tick, less one, as
    Consequences states, and the M4 tick contract must allow at most W − 1 catch-up ticks, or W
    is re-sized: a slow tick and W catch-up ticks put W + 1 epochs before the worker's next job,
    one more than the queue keeps when bytes bind (§6 rule 3). The check proposed "at most W",
    which counts only the horizon (N3).
  - ACCEPTANCE PF-3 and its row name `EpochProducer::flush` (with any image it builds), not the
    epoch log's `flush` (N4). The Supersedes / Related preamble names ADR 0020's forward
    references as the exception to "stays as written" (N1). Revision 4's entry says that it
    makes three rules explicit and that the model does not keep the pulled `Arc`s (N2, and the
    lead's follow-up).
  - Not changed: the model's two texts that still say "a draining ring" wait for its next
    revision, which keeps revision 4's sha256 values valid; the prototype README records them
    (N6). STATUS.md stays with the lead (integration 5).
- **Revision 6 (2026-12-16, lead).** Resolves the two low findings of the re-check of revision 5;
  no rule the model implements changes:
  - §10.4 and V16: a text check cannot see a private alias followed by a glob re-export
    (`use self::epoch_read as er; pub use er::*;`), so V16 adds compile-fail doctests in
    `vx-epoch` for `EpochRead` and `PresentationView`, each beside a doctest that compiles with
    the explicit import, and fails on any glob `pub use` in `vx-epoch` or `vx-voxel` (R2-1).
  - Revision 4's entry counts three rules made explicit, not two, and revision 5's entry says so
    (R2-2).
  - STATUS.md lists `vx-epoch` as not started and `vx-voxel` as partial until §5's additions
    exist (integration 5).
- **Revision 7 (2026-12-16).** Answers ADR 0024's amendment requests AR-01 to AR-05 before the
  M1 freeze and applies the errata of `vx-epoch`'s implementation (stages A and B) and of their
  two independent reviews. Rules change in the first five items; the rest makes rules explicit
  or corrects wording:
  - §3, §10.2 item 5, §10.3, Q15: the M1 freeze reserves the later parts' tags (`0x41` events,
    `0x42` bodies, `0x45` environment, `0x46` field slices, `0x50` attribute planes) and frames
    each later part with its own layout version, written only if non-empty; no later part raises
    the format number, so no M1 stream or digest changes. A decoder rejects a reserved part whose
    layout it lacks (`DecodeError::ReservedPart`) and never skips it. `vx_epoch::reserved` holds
    the ids as constants. §3's "Not parts" names wall-clock and presentation time, so that
    `SunState`'s time of day, simulation state, may ride the environment part.
  - AR-01 (F2), accepted: `EventKind` is a `u16`; 0x0001–0x00FF are simulation events and
    0x0100–0x01FF construction and presentation records; `BuildFx` is 0x0100, with a payload
    version per record; `BuildFx` records are stream records, and images carry none. AR-02
    (F4), accepted with one change: the environment part (`SunState`, `WeatherState`, later-wins;
    layout by M4b) gets a layout version instead of raising the format number. AR-03 (F5),
    accepted: attribute-plane deltas keyed per (plane, brick), later-wins; the layout ADR states
    their composition with the voxel lifetimes, their bytes and the retention re-size. AR-04,
    accepted with a clarification (§6 rule 8, §12 item 13): the line belongs to the log and
    publication, never to an epoch's bytes or digest, so the frozen format needs nothing; the
    superseding ADR of the first reset path adds the line, `Reset` and the producer reset before
    the M4b+ track's item 14; consumers never merge epochs of two lines. AR-05, accepted (§7.3):
    α is the presentation clock, t = (N − 1 + α) / 60 with N the shown transition's `to`;
    slow motion is a time scale on α; α never reaches the simulation, an epoch, a digest, a work
    meter or a hash lane. ADR 0024 needs no revision: no request is declined, and AR-02's change
    meets its purpose.
  - §8.3, §8.5 steps 2 and 6, §8.6 P1, §9 I4, Q16 (review finding F3, implementation deviation
    2): a transition must agree with the representation the consumer holds (a chunk leaving
    Uniform lists each of its bricks; an Empty chunk holds no brick; a Uniform chunk's bricks are
    not rewritten; a Node chunk holds one), and normalization returns
    `MergeError::Representation` instead of an image that breaks VR9. The `Mirror` validates in
    every build and its state after an error is unspecified (deviation 5).
  - §6 rule 5, Q17 (review finding R-1, deviation 26): a waiting image whose continuation the
    queue evicts when the stash reaches it is dropped, the flag set again and the drop counted;
    the same call builds the next image, so such a lock costs one extra build. `settle` also
    moves a waiting image to the slot.
  - §2: VR6 covers the ids an image's Uniform entries imply (review note N1); VR9 requires a
    brick in every Node chunk of an image (review finding F1); VR7 names the Uniform base bound
    (deviation 3); the field `gen` is `generation` (deviation 1).
  - §5: the stage-A API (`unlogged`, `image`; deviation 4) is item 7; `flush` and `settle`
    return whether they published; callers name `PresentationView` by its trait path, because
    `entry`, `extent` and `brick` collide with `VoxelGridView` and `VoxelQuery` (E0034); the names
    stay.
  - §6 rule 6: the inspection calls `retained`, `slot_tick`, `image_requested`, `retention` and
    the test hook `hold_lock` (deviation 14). §7.2 C1 and §7.5: the literal reading of "not
    handed on are lost" at `Lagged`, also for a start image and a held restart image (deviation
    16, review finding R-2). §8.1: the fold of one epoch is a copy and of none panics
    (deviation 7). §10.3: the decoder's error categories (deviation 6). §10.4: `publish` is
    crate-internal (deviation 10); stable rustdoc ignores compile-fail error codes, so V16 adds
    the pairing check and the nightly doctest run; the scans flag `include!`, `#[path]` and
    symlinks (review finding F2); the dev-dependencies `vx-bench`, `vx-fixtures`, `vx-jobs`.
  - Verification: V1 (the fixtures hold no Uniform chunk), V9, V10, V12, V13 (the queue
    eviction case; which budgets the "Stop, pause, V13" figures use), V15 (from the first
    switch on; deviation 24), V17 (release gross, debug net; deviation 22), V19 (the M1 record,
    `docs/benchmarks/0012-b-epoch-1-m1.md`); the model is revision 5 (R-1's rule, the part
    frames, the representation rules, VR6, VR9 and `from < to`), re-run in full, and revision
    4's file and run are kept in `history/rev4/`.
  - Supersedes / Related: the ARCHITECTURE §3 row reads "event records (`BuildFx` from M3b,
    audio events from M4)" and lists the dev-dependencies; §4's T9 line adds "from M3b
    `BuildFx` records". The living documents (ARCHITECTURE,
    STATUS, the ADR README's amendment and freeze tables) are owned by the lead, who receives the
    proposed text with this revision.
  - Independent review of revision 7 (AGENTS.md rule 8), wording only: §3's simulation-event
    kinds are assigned with the audio events' layout at M4, while the event part's layout comes
    by M3b with `BuildFx`; a present part that carries nothing is not canonical; §8.6 P1 states
    what revision 6's merge gave for case (c) (a valid image for a Uniform chunk, a VR9 failure
    for a Node chunk); V10's merge errors include `UniformMismatch`, now asserted in
    `revision7.rs`.
  - Integration check, wording only: Q16's option (a) and §8.3's "before revision 7" clause
    now say which of those transitions gave an image that fails VR9, as §8.6 P1 does.
