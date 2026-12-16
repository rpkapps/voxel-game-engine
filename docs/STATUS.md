# Implementation status

Honest status of every subsystem (AGENTS.md rule 2). Updated by every agent that changes code.

Legend: **done** = implemented, tested, reviewed · **partial** = works with listed gaps ·
**skeleton** = empty crate, no functionality · **missing** = not started.

## Phase

Research and architecture are complete: research reports and critiques are in `docs/research/`, and
ADRs 0001–0022 are in `docs/adr/`. ADR 0020 (the M1 voxel contract, revision 5) and ADR 0021
(presentation epochs, revision 6; verified by two independent checks and two re-check rounds) are in
force for M1 and may be revised in place until the M1 freeze. ADR 0023 (art direction) and ADR 0024
(flagship demo) are in their third revision. M0 (foundations) has met its exit gates on this Linux
VM, each gate independently reviewed: gate 1 (workspace tests and clippy) passes; gate 2, the dmath,
RNG and hash goldens, is exact across the x86-64, x86-64-v3, x86-64-v4 (AVX-512) and native builds
(B-0003); gate 3, vx-jobs, gives 1 bit pattern, equal to the sequential reference, over 1,000
processes (B-0004); gate 4, icount with the ADR 0019 L18 cache pins, is recorded (B-0005); gate 5,
CAL-1's VM half, is recorded, including wall times taken while the VM was idle (B-0006, 1-minute
load 0.33–1.07); gate 6, the ADRs, is met. Open for M0: B-COMP-2 (needs an idle VM; the EN-1, EN-2
and EN-5 budgets stay provisional), the owner's Windows runs of gates 2, 3 and 5, and the follow-ups
listed in B-0003 to B-0006. M1 stage A is done: vx-voxel and vx-lod are reviewed and merged (gate 1
passes on the merged tree); stage B (vx-raycast and vx-fixtures) is reviewed and merged; stage C
(gate 2 on the fixtures, B-AADF-1, B-REP-1, B-FMT-1, B-ID-1) is running; vx-epoch (ADR 0021) is
being implemented (not merged). On the current tree, `cargo test --workspace` gives 778 passed, 0
failed, 23 ignored, and the workspace also passes `cargo check` and `cargo clippy` for
`x86_64-pc-windows-gnu` (the owner's machine runs Windows, AGENTS.md §3); no Windows test run has
been done.

## Crates

| Crate | Status | Notes |
|---|---|---|
| vx-core | done | Reviewed (impl cf043da, review fca6866; 3 medium bugs fixed). Goldens exact across five builds (B-0003); instruction counts of 17 kernels recorded (B-0005); no wall-time numbers are claimed; dmath lacks sinh/cosh/tanh, expm1/log1p, log10, cbrt, hypot; determinism tested on x86-64 Linux only, cross-build goldens (M0 gate 2) not yet run. See its README. |
| vx-json | done | Reviewed twice (impl 581d990, reviews c05579b and 5fcff03, merged in d304e6c). Drop/Clone/writer are recursive (very deep values can overflow the stack); `sort_keys` is not RFC 8785; no arbitrary-precision numbers. |
| vx-reflect | done | Reviewed twice (as vx-json). `record!` has no generics, rename, skip or flatten; open records drop unknown fields; `f32` from a decimal with 16 or more significant digits that lands exactly on an `f32` midpoint can be one ulp off (decimals with at most 15 digits round correctly). |
| vx-trace | done | Reviewed twice (as vx-json). Static names only; counters not exported to the timeline; per-thread buffer cap 2^20 events; wall-clock timestamps (never simulation inputs). |
| vx-image | done | Reviewed (impl 4a167fe, review c07bf2a). PNG (own zlib/DEFLATE), PPM/PGM, PFM. No APNG, colour-management chunks or streaming; DEFLATE levels 6–9 are far over the 30 ms target on noisy frames. See its README. |
| vx-wav | done | Reviewed (as vx-image). PCM and float WAVE. No RF64 (files over 4 GiB), compressed formats, metadata chunks or streaming. |
| vx-jobs | done | Reviewed (impl b9b75e0, review e8a7214 + ed2c6a3). M0 gate 3: 1 bit pattern over 1,000 processes, equal to the sequential reference (B-0004). No work stealing; every fork-join call allocates; fixed priorities; parked-worker wake costs about 10–13 µs on this VM. Miri covers part of the suite. The M0 1,000-run determinism gate has not been run. |
| vx-bench | done | Reviewed (impl 18dccb1, review 93a40b3). Used for B-0005 (icount, LL pins) and B-0006 (CAL-1 suite, `examples/cal1.rs`); open follow-ups from those reviews: pass `--vgdb=no` to Valgrind itself, record VALGRIND_OPTS/GLIBC_TUNABLES, refuse the default output path without `--out`, a floor for zero-baseline miss metrics. Wall, alloc, icount (cachegrind) and frames modes plus the regression gate. The review's open medium finding (the gate passed with only inconclusive comparisons) is fixed in 9f478a6. That fix's own independent review found three medium and four low problems; 3d9fe62 fixes all but one: a wall comparison whose CI reaches beyond 1 ± threshold is now inconclusive (underpowered) instead of unchanged, and records without load or with a missing alloc counter get notes. Open (low): wall comparisons always gate, while ADR 0004 §1 says memory-bound wall time never gates; this needs an evidence-class field in the record. Icount records with the ADR 0019 L18 cache pins (M0 gate 4) have not been made. No PresentMon ingestion, no frames gating, no hardware counters. |
| vx-voxel | partial | Reviewed (impl 909823a, review 671ef44, merged in 0a913b1). ADR 0020 rev 5 §1–§10: Morton keys, B8P codec, chunk entries and blobs, chunk AADF with upkeep, ids and generations, i128 edits, reports and `content_hash`, the LOD rule, queries; M1 gate 1 (0 mismatches against a dense reference over 10⁶ random ops) passed in review on 671ef44 and again on the merged tree 0a913b1 (`cargo test -p vx-voxel --release -- --include-ignored`, 2026-12-16, 115 tests passed, counters identical to the README). No benchmark numbers. NOT IMPLEMENTED (M1, ADR 0021 §5, in force since this crate merged): `PresentationDelta::apply_seq`, `LogicalEntry` with `from_value`, the trait `epoch_view::PresentationView` (implemented by `VoxelWorld`), and the source scan's coverage of `PresentationView` and `epoch_view`. NOT IMPLEMENTED (M4): fragment edit ops. Open (low, need an ADR or M2 work): `EditOp` has no per-op sequence number or tick (ADR 0010 §1); no partial-apply (Morton slice) API for M2 slicing; ids readable through the §4 GPU and disk forms; dense per-chunk arrays of about 13 B per extent chunk (computed, not measured). See its README. |
| vx-lod | done | Reviewed (impl 81f9568, review 7e119eb, merged in c8b1a9f). `LodPolicy` (validation, Annular rejected, exact hand-off), clipmap rings with hysteresis and toroidal slots, O(Δ) slabs, focus points and the square simulation window (ADR 0020 §12). No timings measured. No distance-to-LOD helper (ADR 0020 §12 does not fix the owner of a distance of exactly d_k). Open contract point: the slot rule implies a dense 2R+1 table in y too, 6.3 / 34.5 / 211.5 MiB at LOW / MID / HIGH [computed, not measured] against 05 §4.6's 29 MB; to be decided with vx-world (M2). Tier presets provisional until M8. |
| vx-raycast | done | Reviewed (impl f94ff13 + 0c524fc, review f4e73f7 on merge 69f4ff7; merged in 245d003). ADR 0020 rev 5 §11: validation by value before the flush, normative f32 arithmetic, mode V, exact skips with lexicographic counting, entry from outside, modes T1/B/C/A (C and A side structures rebuilt, not maintained), guarded f64 oracle, `compare_modes`/`compare_oracle` on vx-jobs, adversarial/random/camera ray sets, vx-bench `raycast/v_vs_b`. Review: an independent stepper equals every mode on 1,000,800 rays (0 mismatches); an independent oracle equals the crate's on 1,008,932 rays, with 0 untied V mismatches; side structures equal brute force; 20 mutants all caught (`cargo test --release -p vx-raycast -- --ignored`, 2026-12-16). Deterministic counts on the bench world: V 306.85 vs B 30.74 steps per ray; 695.4M vs 282.0M instructions per 12,288-ray pass (icount). No wall times measured. STUB: chunks that are not resident are an opaque stop (M2). Open: M1 gate 2 on the fixtures (2^20 rays per view, every mode vs V) is stage C; three ADR 0020 §11 clarifications (t_max not flushed, the oracle's t_max decisions at every visited voxel, the validation order) are pinned by tests and wait for an ADR 0020 note; no clipmap rings or gameplay-ray clamp (M2/M3). See its README. |
| vx-fixtures | partial | Reviewed (impl 441cfc1, review fixes 2398125 and record 79d8361; merged in ec6b1f9). M1 fixture worlds at LOD 0 built with `VoxelWorld::build`: W-TG and W-RUB-M1 are bit-identical ports of aadf_vs_masks `build_grid` (797,465 / 827,728 partial bricks, as the prototype measured); W-CITY is 8 x 8 copies of report 03's building (12,487,008 voxels in 27,648 bricks each) on flat ground with streets; W-TG-L is 16384 x 1024 x 16384. Full-world goldens pass (ignored tests, run in review on 2026-12-16). W-TG-L peaks at 6.6 GB (VmHWM 6,603,501,568 B, `fixture_stats W-TG-L`, 34 min on the shared VM) against ADR 0020's 1.3 GB estimate: node blobs alone are 5.37 GB, because no fixture chunk is Uniform (every solid chunk crosses a 24-voxel stratum band). Generation runs on about one core (`VoxelWorld::build` samples mixed chunks sequentially). Views are data for B-AADF-1 and carry no sun direction. Missing: W-LIT, coarser LODs, DS4 debris. Material ids are provisional (STUB, pending ADR 0025). Layer not yet listed in ADR 0003. |

## Not started

vx-epoch (M1, implementation in progress, not merged; ADR 0021: record, images, producer, log, merge
and fold, `Mirror`, canonical stream, digest, decoder, access scan; its body, field-slice,
audio-event and weather parts are M4–M6 by design, ADR 0021 §3). World storage beyond the M1
contract (vx-world, M2), world generation, renderer, lighting, physics/destruction, streaming,
audio, navigation, animation, control protocol (VXP), engine runner, flagship demo.

## Known risks

Risks recorded by ADRs. Each names the benchmark that decides it.

| Risk | Source | Decided by |
|---|---|---|
| AU-2 on MID and HIGH: the estimated audio real-time share (76.8% / 140.6% of a core [DERIVED ADR 0022]) exceeds AU-2's bound of half a core | ADR 0022 L32 | B-AUD-CPU (M6 gate 2) |
| GX-9 on LOW: at 20 m/s, first-time-seen VSRC tiles already use 85–103% of 04's combined 4k cap for new or dirty tiles [MEAS c-gpu E4]; GX-9 is judged at 40 m/s | ADR 0022 L37 | B-L14 (M5) |
