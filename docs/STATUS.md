# Implementation status

Honest status of every subsystem (AGENTS.md rule 2). Updated by every agent that changes code.

Legend: **done** = implemented, tested, reviewed · **partial** = works with listed gaps ·
**skeleton** = empty crate, no functionality · **missing** = not started.

## Phase

Research and architecture are complete: research reports and critiques are in `docs/research/`, and
ADRs 0001–0024, 0026, 0028 and 0030 are in `docs/adr/` (0025 and 0027 are reserved, in preparation).
ADR 0020 (the M1 voxel contract, revision 8) and ADR 0021 (presentation epochs, revision 7;
revisions 1–6 verified by two independent checks and two re-check rounds, revision 7 by an
independent review) are in force for M1 and may be revised in place until the M1 freeze. ADR 0023
(art direction) is at revision 4 and ADR 0024 (flagship demo) at revision 3: their owner scope is
Accepted as owner
instruction, and their engineering decisions are Proposed until the independent verification and
their gates. Revision 3's integration review found 3 medium and 7 low defects and a check of the
fixes 2 medium and 9 low; all are fixed except one kept by decision (two committed data lists of
200,497 and 201,235 B: the research rule's 200 KB limit is read as KiB). After revision 3 the owner
ruled that a subtle eye-level depth of field is allowed (AGENTS.md §1); ADR 0023 revision 4 applies
it (its §5), with the study of the owner's four reference images (shaders, colours, fidelity of
trees and models), done as research note R-OI (`docs/research/art/owner-reference-images.md`); the
images are never committed. Under the lead's ruling R-F12 the study's committed outputs keep
aggregate numbers only, with no masks, boxes, traces or other reference-frame geometry
(`docs/research/prototypes/art-refimg/README.md`). The lead extended R-F12 to third-party frames on
2026-12-16: the video and store-screenshot studies' committed outputs, scripts and notes keep only
aggregate or relative frame data, and 26 scripts read their frame coordinates from a file outside
the repository (`docs/research/prototypes/art-video/README.md`, `art-stats/README.md`). An
independent review of that change found ten items: nine are fixed and the fixes (6f8c55f) were
checked independently; the lead decided the tenth (RV-8): the cone and spire outlines keep only
their angles, while the relative paths of the cursor and of dragged UI elements, and the audio
feature lists (the 0.1 s envelope rows included), stay.
Revision 4 is not yet independently verified. The owner's questions from that study (ADR 0023 Open
items 12: eye-level blur strength and its ceiling, background softening behind the character, vista
sharpness, the night and accent hues, day mid-tones, aerial perspective at eye level, leaf-scale
foliage against memory, oversizing, roof-tile size, tower courses, tile jitter, water, the winter
hero path) are pending; the defaults are in force (eye-level frame cap 0.003 of the screen height,
far asymptote 0.001). AGENTS.md rule 10 (the visual quality bar, ADR 0023 A2, text in its §20.2) and
G-G8's wording await the owner's confirmation. M0 (foundations) has met its exit gates on this Linux
VM, each gate independently reviewed: gate 1 (workspace tests and clippy) passes; gate 2, the dmath,
RNG and hash goldens, is exact across the x86-64, x86-64-v3, x86-64-v4 (AVX-512) and native builds
(B-0003); gate 3, vx-jobs, gives 1 bit pattern, equal to the sequential reference, over 1,000
processes (B-0004); gate 4, icount with the ADR 0019 L18 cache pins, is recorded (B-0005); gate 5,
CAL-1's VM half, is recorded, including wall times taken while the VM was idle (B-0006, 1-minute
load 0.33–1.07); gate 6, the ADRs, is met. Open for M0: B-COMP-2 (needs an idle VM; the EN-1, EN-2
and EN-5 budgets stay provisional), the owner's Windows runs of gates 2, 3 and 5, and the follow-ups
listed in B-0003 to B-0006. M1 stage A is done: vx-voxel and vx-lod are reviewed and merged (gate 1
passes on the merged tree); stage B (vx-raycast and vx-fixtures) is reviewed and merged; stage C is
recorded (see "M1 stage C" below); W-LIT and B-REP-LIT are recorded on three CC0 exterior scenes
(B-0011) and on an interior and a Bistro exterior region from `mmp/pbrt-v4-scenes` (B-0013; see
"W-LIT and B-REP-LIT" below): ADR 0030 rules that W-LIT-BATH meets the interior part of gate 3
(L61), and the comparison with published numbers stays open (ADR 0028 L53, ADR 0030 L64); vx-epoch
(ADR 0021, M1 scope) is implemented in two stages, each independently reviewed, and merged
(321686a). ADR 0021 revision 7 (3b6f844; independent review 776246e) answers
ADR 0024's requests AR-01 to AR-05 (`docs/adr/README.md`, "Amendment requests to ADRs in
preparation"): `BuildFx` is `EventKind` 0x0100; the later parts' tags are reserved (`0x41` events,
`0x42` bodies, `0x45` environment, `0x46` field slices, `0x50` attribute planes), each later part
framed with its own layout version, so no M1 stream or digest changes; AR-04's line needs no format
change and comes with the first reset path, before the M4b+ track's item 14; α is the presentation
clock. vx-epoch implements revision 7, and B-0012 records B-EPOCH-1's M1 stage (counters and
instruction counts; no wall time). Before the M1 freeze, ADR 0025 must answer requests AR-06 to
AR-08, AR-12, AR-13 and AR-15. On `88705f4` (2026-12-16; the independent check's merge, the same
tree as the merge `7498c7e`), `CARGO_BUILD_JOBS=2 cargo test --workspace` gives 1004 passed, 0
failed, 27 ignored (the sum of its 92 "test result" lines), and the workspace also passes `cargo
check` and `cargo clippy` for `x86_64-pc-windows-gnu` (the owner's machine runs Windows, AGENTS.md
§3); no Windows test run has been done. ADR 0024 sets the flagship demo's scope (an owner
instruction) and plan: milestone M3b, a playable building prototype, follows M3; M4b, an explorable
destructible sandbox, follows M3b and M4; a non-gating M4b+ track and the owner review point RV-1
follow; M9 is the full demo. Its §23.2 maps the owner's 20 features
(`tools/progress/features.json`). vx-platform (M3b) needs only vx-core and may start now.

**M1 stage C** is recorded in B-0007, B-0008 and B-0009. Run 1 was at `50225e6`, on a loaded VM,
so it gives counters only and no timings. An independent audit re-ran W-TG, W-RUB-M1 and W-CITY
at the same commit and reproduced every deterministic value; its corrections are in `b79ddf7`.
ADR 0026 records the lead's rulings on the results (L42–L47).

- Gate 2 passes on W-TG, W-RUB-M1, W-CITY and W-TG-L: 0 mismatches of T1, B, C and A against V
  over 4 × 2²⁰ view rays and 100,000 adversarial casts per mode and fixture. B-ORACLE-1's CPU
  half passes: 0 untied mismatches.
- B-AADF-1's steps and eff lane-steps are recorded: A/B eff is 0.593–0.826 for primary rays and
  0.650–0.870 for sun rays. ADR 0008's proxy waits for B-ISA (M3); B stays the default, and M1
  gate 4 is met by B-0008 with ADR 0008 §3 (L45). DS5: A's exact repair equals a rebuild, at
  210–332× B's slab tests and 104–364× B's SAT cell writes per blast. No core-ms is measured: the
  timed part (traversal, B's upkeep, A's repair) moves to M3 with B-ISA, as a dedicated benchmark
  on an idle machine (L45).
- B-REP-1 fails ACCEPTANCE ME-3 on W-TG, W-RUB-M1 and W-TG-L (resident 4.016–5.495 B per surface
  voxel and 20.05–21.22 B per column, against 3.0 and 16) and passes on W-CITY (2.593 and 10.23).
  Table A's 1.5× rule, judged per surface voxel, fails on W-CITY and W-TG-L (above; the same
  under ADR 0028 L52's two-sided reading); per column every fixture is within 1.5×. The FAILs
  stand, and ADR 0027 (reserved) re-derives the budgets (L42).
- B-FMT-1's checks pass; no aid is adopted at M1 (L46). `cell_mask_in_blocks` and
  `node_masks_interleaved` are dropped as dominated; `occ_aligned_8` and
  `cell_mask_replacing_blocks` are layout candidates for ADR 0027, with their instruction cost
  from B-ISA (M3); exposed-only compaction waits for the per-edit re-encode cost with neighbour
  exposure (c-gpu F1); the brick summary and the coverage byte wait for B-FAR (M3).
- B-ID-1's CPU half passes with 0 unstable ids and supports per-brick identity (L47). Its
  allowed-area rule cannot fail under carve-only edits and is untested until insert traces exist
  (M4/M5).

**W-LIT and B-REP-LIT** are recorded in B-0011 and B-0013. B-0011's W-LIT is three CC0 exterior
scenes from Poly Haven (W-LIT-FORT, a masonry kit; W-LIT-CLIFF, a scanned cliff; W-LIT-FACADE, a
facade kit), geometry only, voxelised at 2.5 cm; none is an interior (B-0013 adds one, below). An
independent review fixed a voxel-rule defect and re-ran the record (`584cfa3`; the fort's and the
facade's numbers changed, no verdict did); a follow-up round (`b574a98`), checked independently,
changed no number and added Table 8. ADR 0028 records the lead's rulings (L52–L55):

- T per surface voxel is 1.347 / 1.230 / 1.066 B (fort / cliff / facade): 1.214× and 0.960×
  Table A's buildings scene on the fort and the facade, and 0.418× terrain_grass on the cliff,
  outside the two-sided 1.5× band, below (L52). The VRAM rows are already being re-derived (ADR
  0027, with B-0011 as an input); B-0009's verdicts are the same under the two-sided reading.
  The harness's `table_a_1_5x` is one-sided; the two-sided field `table_a_1_5x_two_sided` was
  added with B-0013 (`bd161eb`) and is the verdict from B-0013 on; on B-0009 and B-0011 the
  two-sided reading of the ratio is the verdict (L52).
- ME-3 is judged per surface voxel only on these scenes (R 1.548 / 1.425 / 1.223 B); their
  per-column values are context (11.81 / 3.81 / 48.05 B per occupied column) (L54). The W-LIT
  bytes are lower bounds for the same geometry (geometry-only materials, one interior material,
  the open cliff shell, planes doubled on voxel faces: without the doubling, at a ½-voxel offset,
  T per surface voxel is 17.6% higher on the facade and 1.8% on the fort, B-0011 Table 8), so
  they alone cannot show a budget sufficient (L55).
- Gate 3's B-REP-LIT is not met as specified: an openly licensed interior scene (ADR 0020) and a
  comparison with published numbers on standard scenes (c-skep M2) are missing (L53).

**B-0013** (`docs/benchmarks/0013-b-rep-lit-interior.md`; code `bd161eb` and `54e535b`, filed
`001587d`, reviewed and checked independently) adds two scenes from `mmp/pbrt-v4-scenes` at
`30cf4a0`, voxelised at 2.5 cm. ADR 0030 records the lead's rulings on it (L61–L64):

- W-LIT-BATH, the Contemporary Bathroom, an interior. Its licence is recorded as the repository
  states it: "CC Zero (Public Domain)", linking the Public Domain Mark 1.0, with no licence file;
  Blend Swap's original page was not fetched (its host is not reachable here). It meets the
  interior part of gate 3 (L61); the original page is checked if its host becomes reachable and
  before any redistribution (none is planned).
- W-LIT-BISTRO, a 51.2 m square region of the Amazon Lumberyard Bistro exterior (CC BY 4.0),
  read at 0.625 m per scene unit, its declared scale, inferred from the uniform 0.016 transform
  on 1,545 of 1,591 shapes and the centimetre reading of its meshes (L63; the first filing at
  1 m per scene unit stays as context).
- T per surface voxel is 1.164 B (1.048× buildings) and 1.421 B (1.280×; 1.186× in the first
  filing): both inside L52's two-sided band. ME-3 per surface voxel is 1.338 / 1.614 B (pass);
  per-column values are context (L54): the Bistro region occupies 0.690 of its columns and is
  not a filled-world fixture (L62). All are lower bounds (L55).
- Independent checks: triangle hashes are equal in Rust, the oracle and a second reader; exact
  sub-box checks and the whole-domain BFS give 0 mismatches. No comparable published number was
  found, so c-skep M2's comparison stays open (L64).

**Open for the M1 exit:**

- gate 3: B-REP-LIT is recorded and judged on three exterior scenes (B-0011) and on an interior
  and a Bistro region (B-0013). The interior part is met by W-LIT-BATH (ADR 0030 L61; licence as
  the repository states it); the comparison with published numbers stays open: none comparable
  was found (B-0013 "Literature"; ADR 0030 L64). When every other M1 exit gate is met, the lead
  rules again on that part, with the evidence at that time (ADR 0028 L53).
  Also ADR 0027 (resident and VRAM budgets re-derived from B-0009, with B-0011 as an input; ADR
  0028 L52); B-REP-1 is re-run when ADR 0025's material schema lands (B-0009);
- gate 5's freeze: ADR 0025 (the `vx-material` schema); ADR 0021 revision 7 (3b6f844, independent
  review 776246e) has answered AR-01 to AR-05, and vx-epoch is merged (321686a);
- `vx-fixtures`' crate documentation (`src/lib.rs`) and its `Cargo.toml` comment still say layer
  L1; ADR 0026 L50 makes it L3 test support (for its owner; ADR 0026 Follow-ups).

Done since the stage C integration: the code follow-ups of the M0 and M1 errata 13–15 are merged
(`7b3e351`, review fixes `074daee`, merge `01b033c`): the M0 gate 2 script's exit statuses,
vx-bench's Valgrind, environment, output-path and gate fixes, and the README updates of vx-core,
vx-json, vx-image and vx-jobs; B-0003's R9 and B-0005 carry dated notes on them. The READMEs of
`vx-voxel` (performance notes: B-0008 Table 5, B-0009, ADR 0026 L45), `vx-fixtures` (layer L3)
and `vx-raycast` (L50's edges; "Not measured" points to B-0007 to B-0009) agree with ADR 0026.

## Crates

| Crate | Status | Notes |
|---|---|---|
| vx-core | done | Reviewed (impl cf043da, review fca6866; 3 medium bugs fixed). Goldens exact across five builds (B-0003); instruction counts of 17 kernels recorded (B-0005); no wall-time numbers are claimed; dmath lacks sinh/cosh/tanh, expm1/log1p, log10, cbrt, hypot; determinism tested on x86-64 Linux only. See its README. |
| vx-json | done | Reviewed twice (impl 581d990, reviews c05579b and 5fcff03, merged in d304e6c). Drop/Clone/writer are recursive (very deep values can overflow the stack); `sort_keys` is not RFC 8785; no arbitrary-precision numbers. |
| vx-reflect | done | Reviewed twice (as vx-json). `record!` has no generics, rename, skip or flatten; open records drop unknown fields; `f32` from a decimal with 16 or more significant digits that lands exactly on an `f32` midpoint can be one ulp off (decimals with at most 15 digits round correctly). |
| vx-trace | done | Reviewed twice (as vx-json). Static names only; counters not exported to the timeline; per-thread buffer cap 2^20 events; wall-clock timestamps (never simulation inputs). |
| vx-image | done | Reviewed (impl 4a167fe, review c07bf2a). PNG (own zlib/DEFLATE), PPM/PGM, PFM. No APNG, colour-management chunks or streaming; DEFLATE levels 6–9 are far over the 30 ms target on noisy frames. See its README. |
| vx-wav | done | Reviewed (as vx-image). PCM and float WAVE. No RF64 (files over 4 GiB), compressed formats, metadata chunks or streaming. |
| vx-jobs | done | Reviewed (impl b9b75e0, review e8a7214 + ed2c6a3). M0 gate 3: 1 bit pattern over 1,000 processes, equal to the sequential reference (B-0004). No work stealing; every fork-join call allocates; fixed priorities; parked-worker wake costs about 10–13 µs on this VM. Miri covers part of the suite. |
| vx-bench | done | Reviewed (impl 18dccb1, review 93a40b3). Used for B-0005 (icount, LL pins) and B-0006 (CAL-1 suite, `examples/cal1.rs`). The four follow-ups from those reviews are done (errata 14(a)–(e) in 7b3e351, review fixes in 074daee; B-0005's note of 2026-12-16): Valgrind gets `--vgdb=no` as its first option; records carry `VALGRIND_OPTS`, `GLIBC_TUNABLES` and every `MALLOC_*` variable (not the rest of the environment); there is no default output path (without `--out` or `VX_BENCH_OUT` nothing is measured: exit 0 when run without arguments, as by `cargo test`, exit 2 for any other measuring run; `--list` and `--help` need no destination); and miss metrics have an absolute floor of 1 miss per measured window of N iterations (at N = 8, 0 → 0.125 is unchanged and 0 → 0.25 a regression). `vx-bench-gate` also refuses a record key repeated within the baseline or the candidate files (exit 2). The M0 gate 2 script now exits 0, 1 or 3 on its verdict (pass, fail, incomplete), 2 on a usage error and 4 when it stops early (B-0003 R9; `tools/m0/gate2-goldens-selftest.sh`, 7 cases). Wall, alloc, icount (cachegrind) and frames modes plus the regression gate. The review's open medium finding (the gate passed with only inconclusive comparisons) is fixed in 9f478a6. That fix's own independent review found three medium and four low problems; 3d9fe62 fixes all but one: a wall comparison whose CI reaches beyond 1 ± threshold is now inconclusive (underpowered) instead of unchanged, and records without load or with a missing alloc counter get notes. Open (low): wall comparisons always gate, while ADR 0004 §1 says memory-bound wall time never gates; this needs an evidence-class field in the record. No PresentMon ingestion, no frames gating, no hardware counters. |
| vx-voxel | partial | Reviewed (impl 909823a, review 671ef44, merged in 0a913b1). ADR 0020 rev 5 §1–§10: Morton keys, B8P codec, chunk entries and blobs, chunk AADF with upkeep, ids and generations, i128 edits, reports and `content_hash`, the LOD rule, queries; M1 gate 1 (0 mismatches against a dense reference over 10⁶ random ops) passed in review on 671ef44 and again on the merged tree 0a913b1 (`cargo test -p vx-voxel --release -- --include-ignored`, 2026-12-16, 115 tests passed, counters identical to the README). No timings; stage C's counters cover its resident store (B-0009) and its `WorkMeter` per DS5 blast (B-0008 Table 5); the timed part moves to M3 (ADR 0026 L45). ADR 0021 §5 additions implemented with vx-epoch stage A (ba10b64, reviewed in 1a69657, merged in 321686a): `PresentationDelta::apply_seq`, `LogicalEntry` with `from_value`, the trait `epoch_view::PresentationView` (implemented by `VoxelWorld`, not re-exported) and `N2_IN_MORTON_ORDER`, and the source scan's coverage of `PresentationView` and `epoch_view`. NOT IMPLEMENTED (M4): fragment edit ops. Open (low, need an ADR or M2 work): `EditOp` has no per-op sequence number or tick (ADR 0010 §1); no partial-apply (Morton slice) API for M2 slicing; ids readable through the §4 GPU and disk forms; dense per-chunk arrays of about 13 B per extent chunk (computed, not measured). See its README. |
| vx-epoch | partial | ADR 0021 rev 7, M1 scope. Stage A (impl ba10b64, review 1a69657) and stage B (impl 04afaf0 + da9d0c2, review 321686a) merged in 321686a; revision 7 in 3b6f844 (B-0012 in b136a56; independent review 776246e). Record with VR1–VR10 (revision 7: VR6 covers an image's implied ids, VR7 bounds a Uniform base, VR9 needs a brick in every Node chunk of an image), producer, fragment algebra, `merge` and `fold` with §8.3 normalization (`MergeError::Representation` instead of an image that breaks VR9), the reference consumer `Mirror` with §8.5's representation preconditions (steps 2 and 6, review finding F3), the §10.2 canonical stream with seed-0 XXH64 digest and a validating decoder that rejects a reserved later part (`DecodeError::ReservedPart`, never skipped), the reserved ids (`vx_epoch::reserved`: tags `0x41` events, `0x42` bodies, `0x45` environment, `0x46` field slices, `0x50` attribute planes; `BuildFx` = `EventKind` 0x0100), §10.4 access control (name, `pub use`, crate-graph, `include!`, `#[path]` and symlink scans; compile-fail doctests checked on the pinned nightly). The log (64 epochs / 24 + 8 MiB / W = 8, stash, flush, settle, `Lagged`, image slot and requests, Q13; R-1: a waiting image whose continuation the queue evicts is dropped, counted and requested again), publication, consumer helpers C1–C6 (atomic, stream, lossy reader, binary-counter fold, C6 upload skip) and the B-EPOCH-1 M1 runner. V1–V19 tested (129 tests, 5 doctests); V4's exhaustive counts equal the model's (revision 5); 9 of 9 revision-7 mutations caught. B-EPOCH-1 M1 counters and instruction counts recorded (B-0012); no wall times measured. NOT IMPLEMENTED: §6 rule 8 resets and lines (the superseding ADR of the first reset path: M2's snapshot load, or player replay, at the latest before the M4b+ track's item 14); the later parts' layouts (`BuildFx` M3b; bodies, field slices and audio events M4; attribute planes by M4; environment by M4b); C7 and C8 (no consumer crates yet); B-EPOCH-1's M2–M4 stages. See its README. |
| vx-lod | done | Reviewed (impl 81f9568, review 7e119eb, merged in c8b1a9f). `LodPolicy` (validation, Annular rejected, exact hand-off), clipmap rings with hysteresis and toroidal slots, O(Δ) slabs, focus points and the square simulation window (ADR 0020 §12). No timings measured. No distance-to-LOD helper (ADR 0020 §12 does not fix the owner of a distance of exactly d_k). Open contract point: the slot rule implies a dense 2R+1 table in y too, 6.3 / 34.5 / 211.5 MiB at LOW / MID / HIGH [computed, not measured] against 05 §4.6's 29 MB; to be decided with vx-world (M2). Tier presets provisional until M8. |
| vx-raycast | done | Reviewed (impl f94ff13 + 0c524fc, review f4e73f7 on merge 69f4ff7; merged in 245d003). ADR 0020 rev 5 §11: validation by value before the flush, normative f32 arithmetic, mode V, exact skips with lexicographic counting, entry from outside, modes T1/B/C/A (C and A side structures rebuilt, not maintained), guarded f64 oracle, `compare_modes`/`compare_oracle` on vx-jobs, adversarial/random/camera ray sets, vx-bench `raycast/v_vs_b`. Review: an independent stepper equals every mode on 1,000,800 rays (0 mismatches); an independent oracle equals the crate's on 1,008,932 rays, with 0 untied V mismatches; side structures equal brute force; 20 mutants all caught (`cargo test --release -p vx-raycast -- --ignored`, 2026-12-16). Deterministic counts on the bench world: V 306.85 vs B 30.74 steps per ray; 695.4M vs 282.0M instructions per 12,288-ray pass (icount). No wall times measured. STUB: chunks that are not resident are an opaque stop (M2). M1 gate 2 on the fixtures passes (B-0007). The three ADR 0020 §11 clarifications (t_max not flushed, the oracle's t_max decisions at every visited voxel, the validation order) are pinned by tests and are in ADR 0020 revision 6. Open: no clipmap rings or gameplay-ray clamp (M2/M3). A debug CPU preview exists (example `preview`): it draws the fixture worlds through mode A with a deliberately simple debug look (flat colour per provisional material id, entry-face normal, one sun with a hard shadow ray, hemispherical ambient, sky, haze), cross-checks mode A against mode V (every fourth pixel by default; its 31 renders, first at 81077b7 and again at c36fa38 after an independent review, checked every ray, 114,278,400 primary and 44,969,331 shadow rays, with 0 mismatches; counts and peak RSS in each image's JSON sidecar), and writes PNGs that are not committed; the review's fixes added tests that compare its shading with an independent restatement and show that the defect counters count (14 mutations caught), and a hue-keeping fit of bright samples to 1; it is not the renderer (GPU, M3) and not the art direction (ADR 0023). See its README. |
| vx-fixtures | partial | Reviewed (impl 441cfc1, review fixes 2398125 and record 79d8361; merged in ec6b1f9). M1 fixture worlds at LOD 0 built with `VoxelWorld::build`: W-TG and W-RUB-M1 are bit-identical ports of aadf_vs_masks `build_grid` (797,465 / 827,728 partial bricks, as the prototype measured); W-CITY is 8 x 8 copies of report 03's building (12,487,008 voxels in 27,648 bricks each) on flat ground with streets; W-TG-L is 16384 x 1024 x 16384. Full-world goldens pass (ignored tests, run in review on 2026-12-16). W-TG-L peaks at 6.6 GB (VmHWM 6,603,501,568 B, `fixture_stats W-TG-L`, 34 min on the shared VM) against ADR 0020's 1.3 GB estimate: node blobs alone are 5.37 GB, because no fixture chunk is Uniform (every solid chunk crosses a 24-voxel stratum band). Generation runs on about one core (`VoxelWorld::build` samples mixed chunks sequentially). Views are data for B-AADF-1 and carry no sun direction. W-LIT (B-0011; impl c7afd52, review fix 584cfa3, follow-up round b574a98, checked independently): three CC0 Poly Haven scenes (W-LIT-FORT, W-LIT-CLIFF, W-LIT-FACADE), geometry only, fetched and pinned by `tools/m1/fetch-w-lit.sh` (not committed); glTF reader cross-checked bit for bit against `tools/m1/w-lit-oracle.py`; voxel rule checked exactly against rational clipping on 24 sub-boxes; build budget 4 GiB (`MAX_BUILD_BYTES`); goldens are ignored tests that need the assets; placement offset 0 or ½ voxel for measurement only. W-LIT pbrt (B-0013; impl bd161eb, review fixes 3a19446, fix stage 54e535b, filed 001587d, checked independently): W-LIT-BATH (interior) and W-LIT-BISTRO (exterior region), from `mmp/pbrt-v4-scenes` at 30cf4a0, fetched and pinned by `tools/m1/fetch-w-lit-pbrt.sh` and `tools/m1/w-lit-pbrt.pins` (not committed); readers: std-only binary PLY, a pbrt-v4 subset and Loop subdivision, cross-checked bit for bit against `tools/m1/w-lit-pbrt-oracle.py`; the Bistro is read at 0.625 m per scene unit (ADR 0030 L63); goldens are ignored tests that need the assets. Missing: coarser LODs, DS4 debris. The stage C harness process (`m1_stage_c`, run 1) peaks at 7,975,792,640 B on W-TG-L and 1,744,404,480 B on W-CITY (`summary.json` in `docs/benchmarks/results/0007-0009-m1-stage-c/`). Material ids are provisional (STUB, pending ADR 0025). Layer: L3 test support (ADR 0026 L50), as its README says; its crate documentation (`src/lib.rs`) and `Cargo.toml` comment still say L1. |

## Not started

World storage beyond the M1 contract (vx-world, M2), world generation, renderer, lighting,
physics/destruction, streaming, audio, navigation, animation, control protocol (VXP), engine runner,
and the flagship demo (ADR 0024): window and input (vx-platform, M3b), building rules (vx-build,
M3b), the demo game crate (game-sandbox, M3b), the character controller (vx-character, M4b),
cosmetic effects (vx-fx, planned, the M4b+ track).

## Known risks

Risks recorded by ADRs. Each names the benchmark that decides it.

| Risk | Source | Decided by |
|---|---|---|
| M1 gate 3 stays open without a comparison with published numbers on standard scenes: B-0013's interior (W-LIT-BATH, licence as the repository states it) meets the interior part (ADR 0030 L61), and no comparable published number was found (B-0013 "Literature") | ADR 0028 L53; ADR 0030 L64 | a comparison with published numbers on standard scenes; otherwise the lead rules again when every other M1 exit gate is met |
| ME-3 fails on terrain content with M1's store: resident 4.016–5.495 B per surface voxel and 20.05–21.22 B per column on the W-TG family [MEAS B-0009]; LOD 0 ring 0 needs 2.09–2.49× the bytes per column with which report 05 sized its LOD 0 VRAM | ADR 0026 L42 | ADR 0027 (N1 deferral, dedup, layout candidates, budgets) |
| AU-2 on MID and HIGH: the estimated audio real-time share (76.8% / 140.6% of a core [DERIVED ADR 0022]) exceeds AU-2's bound of half a core | ADR 0022 L32 | B-AUD-CPU (M6 gate 2) |
| GX-9 on LOW: at 20 m/s, first-time-seen VSRC tiles already use 85–103% of 04's combined 4k cap for new or dirty tiles [MEAS c-gpu E4]; GX-9 is judged at 40 m/s | ADR 0022 L37 | B-L14 (M5) |
| O7 smoothing may not show the look's 2–4 cm bevels (0.8–1.6 voxels) within its pre-registered rule | ADR 0023 §8 | B-SMOOTH with style scenes (M5); AD-8 |
| Per-piece variation vs ME-3: a full masonry brick with 3–4 materials carries 2.2 B of payload per surface voxel before overhead, against 3.0 B [DERIVED ADR 0023] | ADR 0023 §7 | B-REP-MASONRY (M3b; complete by the M5 exit) |
| Default-look content may widen O3's LOW gap (generation needs 35–39 core-ms against 8 [EST c-skep H2]); its cost is not measured | ADR 0023 §7 | B-STR-2 (M2) and its re-run with vx-build content (M3b) |
| Vegetation stays chunky if B-VEG rejects all three candidates: (a) a shell layer, (b) instanced geometry and (c′) voxel leaf cards. (c′) is world state on every tier: at 200 trees per hectare (an assumed closed woodland), rings 0–2 of (c′) trees alone would take 46.5–51.3 % of LOW's world-geometry VRAM pool and add 11.0–12.7 B per 2.5 cm column [DERIVED R-OI §3.4]; whether ME-3's 16 B per column includes vegetation is not stated (AR-16) | ADR 0023 §9 (O14), Open items 13 | B-VEG (M5 counts and bytes, M8 ms); ADR 0027 (AR-16, before B-VEG) |
| The golden-hour default makes the most expensive shadow case common: sun rays at 3° cost 1.6–4.8× the lane-steps of 35° [MEAS c-gpu E2]; if shadow cost scales with them, LOW's sun-shadow row grows to 0.96–3.36 ms [DERIVED ADR 0023] | ADR 0023 §6 item 13 | B-L8 (M5 counts); B-L6 (M8) |
| PF-12: with r04's estimates, ADR 0023 §6.1's rows sum to 3.71–3.95 / 5.16–5.60 / 5.31–5.60 ms against 3.6 / 5.1 / 5.4 ms at noon [DERIVED ADR 0023]; the pre-registered degradation order (the low-sun fallbacks, then depth of field) may reduce LOW and MID | ADR 0023 §6.1 | B-L8 (M5 counts); B-L6 (M8) |
| Vistas to 10 km: three extra rings put MID and HIGH over their world pools on 05's base [DERIVED ADR 0023]; the view distance is per tier | ADR 0023 §12 | B-RES, B-FAR (M2 counts); the M8 tier-preset ADR |
| ME-6: the weathering planes take 0.375–0.500 B per surface voxel on dense one-face bricks [DERIVED ADR 0023] and may exceed ME-6's 0.5 B if their blocks are not sparse in practice | ADR 0023 §7.1 | ME-6 (M4) |
| Tiny Glade's GPC talk, the main primary source on its rendering, has not been watched (a bot check here) | ADR 0023, Open items | a human, before M5 names a DoF or GI method |
| Castles exceed DE-3's envelope: a castle of four towers and four walls touches 76,964 engine bricks, more than 64 k [DERIVED in ADR 0024 from DR §3e], so placement goes one element per `Place` op | ADR 0024 §6 | DE-3 meters on BS2 (M4b gate 7); B-BUILD-2 |
| Building generation cost is not measured; if it resembled r05's terrain generator it would be about 10× the apply cost [DERIVED in ADR 0024 from DR §3e; an analogy, not an estimate] | ADR 0024 §6 | B-BUILD-2 (M3b gate 9) |
| Morton-ordered slices can detach a half-built structure (ADR 0010 §2 with ADR 0012's per-slice L0) | ADR 0024 §8 | B-BUILD-4 (M4b gate 2) |
| Verify-then-place latency: if L2 cost scales linearly with nodes, at a verification quota of 1.6 LOW core-ms per tick about 19 ticks for a 10 m wall, 94 for a tower and 452 (7.5 s) for a castle glued into one structure [DERIVED in ADR 0024 §9]; c-skep H3 finds the L2 input optimistic by 2.0–2.9× on LOW | ADR 0024 §9 | B-BUILD-3 (M4b gate 1); B-ST-5 (M4) |
| No PF-4 headroom at the measured streaming demand (≈ 50–54 of 37.5 core-ms on LOW, ≈ 103–108 of 87.5 on MID, ARCHITECTURE §8.2): building's tick work then takes worker time from streaming | ADR 0024 §16 | O3 (B-STR-2, M2); ST-1 on BS2 and BS3 while building |
| A tower collapsing along its joints could produce about 1.7 k units, about 3.8× the default 450-body cap [DERIVED in ADR 0024 §10] | ADR 0024 §10 | PH-4 and B-BUILD-7 on BS2 (M4b) |
| LOD-0 overview views alias in M3b: a 2.5 cm voxel is sub-pixel beyond about 23 m at 1080p and a 60° vertical field of view [EST r06 §4.3] | ADR 0024 §16 | LOD > 0 (M2) and TAAU (M5); SB-5 on lavapipe |
| M3b, M4b and M9 close only with the owner's playtests (SB-16, SB-17, SB-19), which depend on the owner's availability | ADR 0024 §19–§21 | the owner |
| The M4b+ track holds about 25 feature items that gate only at M9 (gate 6), so M9 carries their risk | ADR 0024 §18 | the board's feature list (`tools/progress/features.json`); RV-1 |
| Several feature checks are TODO(threshold) until their experiments run (B-LOD-POP, B-WEAR-1, B-TOY-1, B-REPLAY-1; S2′ needs the recording programme) | ADR 0024 §23.2 | the named experiments |
| The feature list's new tick work (weather, wear, toys, replay) fits LOW only if O3 closes the streaming gap | ADR 0024 §16 | O3 (B-STR-2, M2); the PL-15 and PL-22 meters |
