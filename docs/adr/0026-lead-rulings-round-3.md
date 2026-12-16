# ADR 0026: Lead rulings, round 3: M1 stage C and the M0/M1 errata

- **Status:** Accepted (lead rulings, 2026-12-16). The independent review of AGENTS.md rule 8
  checks the items listed under "Verification".
- **Date:** 2026-12-16
- **Decides:** how the M1 stage C records B-0007, B-0008 and B-0009 are read against ACCEPTANCE
  ME-3 and ADRs 0005, 0006 and 0008; corrections and clarifications of the accepted ADRs 0002,
  0003, 0004, 0005, 0006 and 0018 found after the M0 gates and M1 stages B and C. Rulings continue
  ADR 0022's numbering: L42–L51. Reserves ADR 0027.

## Context

M1 stage C ran the M1 exit measurements on the four fixtures W-TG, W-RUB-M1, W-CITY and W-TG-L
(run 1 at `50225e6`, on a loaded VM, so counters only) and filed B-0007 (gate 2 and B-ORACLE-1's
CPU half), B-0008 (B-AADF-1 on the CPU) and B-0009 (B-REP-1, B-FMT-1 and B-ID-1). An independent
audit re-ran W-TG, W-RUB-M1 and W-CITY at the same commit, reproduced every deterministic value
and corrected the records (`b79ddf7`). The records leave four questions to the lead: which byte
accounting and which unit ME-3 and ADR 0005's 1.5× rule use, which window "VRAM at the LOD0
window" means, what B-0008 decides for ADR 0008, and what B-FMT-1 and B-ID-1 decide for ADRs 0005
and 0006. Reviews of the M0 records and of stage B found wording in accepted ADRs that their
records contradict (M0 gate 3, the `BenchResult` scope, the layer of `vx-fixtures`, gate 2's
reference). Accepted ADRs are not rewritten, so this ADR records the rulings and corrections and
each amended ADR points here. Tags follow the ADR README.

## Options considered

For each item: (a) keep the text as written; (b) correct or clarify it to the cited record or
code; (c) redefine a pre-registered rule after its experiment has run; (d) defer to the benchmark
that can measure it. (a) is rejected wherever a record contradicts the text. (c) is rejected: the
ADR README forbids changing a rule after its run, so the measured failures stand (L42). (d) is
chosen where only a later benchmark can decide (L45–L47).

## Decision

- **L42. ME-3's accounting and unit; ADR 0005's 1.5× rule.**
  - ACCEPTANCE ME-3 is judged on accounting R, the resident store: chunk entries plus node blobs
    (ADR 0020 §4; B-0009 "Byte accountings"). Both of its rules must hold: ≤ 3.0 B per surface
    voxel and ≤ 16 B per 2.5 cm column.
  - ADR 0005's "within 1.5× of 01 Table A" rule (also ME-3's gate) is judged on accounting T per
    surface voxel against the matching Table A scene (terrain; buildings for W-CITY), as B-0009
    judged it. Per column is context.
  - The rule is not redefined after the fact. B-0009's FAILs stand [MEAS B-0009 Table 1]:
    - ME-3 fails on W-TG (4.187 B per surface voxel; 20.89 B per column), W-RUB-M1 (4.016;
      21.22) and W-TG-L (5.495; 20.05), and passes on W-CITY (2.593; 10.23);
    - the 1.5× rule fails on W-CITY (2.063×) and W-TG-L (1.622×) and passes on W-TG (1.244×) and
      W-RUB-M1 (1.195×). Per column T is within 1.5× on every fixture (1.110–1.250×); that is
      context, not a pass.
  - This invokes ADR 0005's branch "re-derive the VRAM budgets" (ADR 0005 Follow-ups; SYN §3.2).
    ME-3's thresholds are not changed here.

- **L43. ADR 0027 reserved.** Number 0027 is reserved for "Resident and VRAM budgets re-derived
  from B-0009" (in preparation). It decides N1 hidden-brick deferral, brick dedup, the `occ`
  alignment and cell-mask layout candidates (L46), the exposed-only id policy (L47) and the
  budgets, from B-0009 and from the corrections to report 05 §4.6 (README, "Known corrections to
  research reports").

- **L44. B-REP-1's LOD 0 window.** SYN §3.2's "VRAM at the LOD0 window" is ring 0 of
  `vx_lod::ClipmapRings` for each tier preset around the eye: ADR 0007 makes the render LOD 0
  window a `LodPolicy` value. It is not the simulation window (`SimWindow`, a RAM residency
  window, ADR 0020 §12). B-0009 Table 3 measures it so (R = 24 / 45 / 88 chunks for the
  provisional LOW / MID / HIGH presets) and prints the simulation window as context.

- **L45. ADR 0008 (Proposed): the M1 CPU evidence.** Mode B stays the default; O1 stays
  provisional. ADR 0008 is amended in place with this evidence:
  - Gate 2 passes: T1, B, C and A equal mode V on 17,177,216 rays per mode [MEAS B-0007].
  - A needs 0.593–0.826× B's eff lane-steps per primary ray and 0.650–0.870× per sun ray, so ADR
    0008's proxy holds for A only if IPS_A / IPS_B (instructions per step) ≤ 0.977–1.433, per
    fixture and ray kind [MEAS B-0008 Table 3].
  - A's exact DS5 repair equals a rebuild on all four fixtures, but per blast (mean) it costs
    104–364× B's SAT cell writes and 210–332× B's slab tests (counted work) [MEAS B-0008
    Table 5].
  - The timed part of B-AADF-1 (core-ms of traversal per mode, B's upkeep and A's repair) cannot
    come from the stage C harness, which times whole records (B-0008 "Read first"). It moves to
    M3 with B-ISA, as a dedicated benchmark in ADR 0004 §5 wall mode on an idle machine, with a
    work-meter cap for A's repair defined there.
  - M1 gate 4 ("B-AADF-1 on CPU plus ADR 0008", SYN §6) is satisfied by B-0008 plus ADR 0008
    §3, the evidence note.
  - B-ISA is M3 (ADR 0020's amendments table), not M1.
  - ADR 0008's table row "aerial 25 m" (SYN §2.1; world W1, which `vx-fixtures` rebuilds as
    W-RUB-M1): the prototypes clamp the eye to y = 511, so the "25 m" aerial eye is 299 voxels
    (7.5 m) above the top of the ground voxel in W1 and 332 voxels (8.3 m) in W-TG; only W-TG-L's
    (y = 1023) is 21.1 m above it (`crates/vx-fixtures/src/views.rs`).

- **L46. ADR 0005 §5 aids (B-FMT-1's M1 form, B-0009 Tables 4–6).** No aid is adopted at M1.
  - `cell_mask_in_blocks` (the cell mask inside the 4³-block level) and `node_masks_interleaved`
    (c-gpu L3) are dropped: each is dominated on every M1 counter, the first by
    `cell_mask_replacing_blocks` (same storage; more steps, bytes and loads per ray and higher
    eff lane-steps), the second by `off` (same storage and steps; +0.943 to +1.623 B per primary
    ray) [MEAS B-0009 Tables 4–5]. Reopening either needs new evidence and a new ADR.
  - `occ_aligned_8` (ADR 0020 §3's candidate) and `cell_mask_replacing_blocks` are layout
    candidates for ADR 0027; their instruction cost comes from B-ISA (M3).
  - Exposed-only compaction (−3.11% to −2.25% of pool bytes [MEAS B-0009 Table 5]) waits for the
    per-edit re-encode cost with neighbour exposure (c-gpu F1 item 3; not measured in B-0009).
  - The brick summary (02 N5) and the coverage byte are far-LOD aids: B-FAR keeps or drops them
    at M3, with B-ISA's instruction costs (B-FAR's M2 runs count rings for ADR 0023 §12). At
    LOD 0 the brick summary's effect on W-TG equals the 8-byte `occ` alignment's (on the other
    three fixtures too, B-0009 Table 4).

- **L47. ADR 0006: B-ID-1's CPU half.** It supports per-brick identity: 0 unstable ids of
  unchanged bricks on every fixture, and the whole-chunk scheme rejects 1.64–2.58× as many pixels
  [MEAS B-0009 Table 7]. The allowed-area rule (ADR 0006 Verification, c-gpu F2) cannot fail under
  carve-only edits (B-0009 "Check strength"), so it stays an open check until insert traces exist
  (M4/M5). The GPU half is M3. ADR 0006 §1's placement status is unchanged (B-COW-1 remains).

- **L48. ADR 0004 §9: which records emit `BenchResult` JSONL.**
  - Correctness and counter records (B-0003, B-0007 to B-0009) need not emit `BenchResult`
    JSONL; they carry ADR 0004 §9's provenance in their own JSON records (B-0003 R8; B-0009
    "Filing").
  - `BenchResult` JSONL is required for every result that `vx-bench-gate` gates.
  - `vx-bench-gate --gate-misses` needs a baseline measured in the same environment as the
    candidate: the same command line, environment and executable path. Byte-identical binaries
    from two checkouts gave 100 and 107 L1 misses per iteration on `core/dmath/f64/exp`
    [MEAS B-0005].

- **L49. M0 gate 3's wording.** It reads: "The `vx-jobs` ordered-combine test gives 1 bit pattern
  over 1,000 runs with 1–7 workers and schedule fuzzing, equal to the sequential reference, with
  work actually run in parallel." The old wording passes a repeatable wrong combine order (mutant
  A) and a job system that runs nothing in parallel (mutant P) [MEAS B-0004 Table 7]. B-0004's
  verdict checks both additions (conditions 3, 4, 6 and 7), so M0 gate 3 stays met. This applies to
  ADR 0002 and ADR 0018 Verification, in place to ACCEPTANCE DT-9, and to SYN §6 through the
  README's corrections table.

- **L50. ADR 0003 §1–§2: `vx-fixtures` and `vx-raycast`** (edges from each `Cargo.toml`).
  - `vx-fixtures` is L3 (tooling) test support, beside `vx-bench`, for dev, test and bench use
    only. Its `[dependencies]` are `vx-core` and `vx-json` (L0) and `vx-voxel` and `vx-jobs` (L1).
    Only `[dev-dependencies]`, examples, benches and tools may depend on it; no crate lists it
    under `[dependencies]`.
  - `vx-raycast` (L1): `[dependencies]` `vx-core` (L0), `vx-voxel` and `vx-jobs` (intra-layer
    edges; ADR 0019 L3 allows them when acyclic and listed in ARCHITECTURE.md);
    `[dev-dependencies]` `vx-bench` (L3), `vx-fixtures` (L3) and `vx-lod` (L1), for its benches
    and the stage C harness. SYN §4.2 lists only `vx-core` and `vx-voxel`.
  - Rule 1 ("dependencies point down") governs `[dependencies]`. Tests, benches and examples may
    use the L3 test support crates as dev-dependencies (rule 7: "benches use `vx-bench`"), as
    `vx-core`, `vx-json` and `vx-image` already use `vx-bench`.

- **L51. Gate 2's reference in accepted texts.** ADR 0005 Verification (2) ("every traversal mode
  matches T1") reads: every traversal mode equals mode V exactly (voxel, face and the bits of t)
  on 2²⁰ rays per view, plus the adversarial set. ADR 0020 §11 made V the reference; T1 is one of
  the modes compared with it, so 0 mismatches against V implies 0 against T1 (B-0007).

## Consequences

- M1 gates 2 and 4 are met (B-0007; B-0008 with L45). The M1 exit stays open on B-REP-LIT
  (gate 3; W-LIT does not exist) and on ADR 0027 (L42, L43). Gate 5's freeze is unchanged by this
  ADR.
- ME-3 is a known failure on terrain content with M1's store until ADR 0027 decides.
- Applied in place with this ADR (edits, not decisions of it): ADR 0008's status, evidence note
  (§3) and corrections; ADR 0020 revision 6 (§11 clarifications and the implemented validation
  order, measured Follow-ups and Consequences); ACCEPTANCE's header, §1.6, W-CITY, ME-3 and its
  notes, GX-1, DT-9 and §7 item 24; ARCHITECTURE's header, §2, §3, §5.1, §6.3, §9 (O1), §10 and
  §11 item 6; AGENTS.md §3 and §4; STATUS.md; the ADR README (index, reserved numbers, O1 row,
  correction tables, roadmap amendments); `tools/progress/milestones.json`; one pointer in each
  amended ADR.

**Follow-ups**

- ADR 0027 (L43). B-REP-1 is re-run when ADR 0025's material schema lands; B-REP-LIT when W-LIT
  exists.
- M3: B-ISA, which gives the instruction costs of L46's layout candidates; B-AADF-1's timed
  benchmark with A's work-meter cap (L45); B-FAR's keep or drop of the far-LOD aids, the brick
  summary and the coverage byte (L46); the GPU halves of B-ORACLE-1 and B-ID-1.
- Exposed-only compaction (L46): the per-edit re-encode cost with neighbour exposure (c-gpu F1
  item 3); no milestone set.
- M4/M5: B-ID-1's allowed-area rule under insert traces (L47).
- Done (revision 2): `crates/vx-fixtures/README.md` says L3 test support (L50);
  `crates/vx-raycast/README.md` lists L50's edges and its "Not measured" points to B-0007, B-0008
  and B-0009; `crates/vx-voxel/README.md`'s performance notes cite B-0008 Table 5, B-0009 and L45
  instead of "benchmarks come with stage C".
- `crates/vx-fixtures/src/lib.rs`'s crate documentation and the comment in its `Cargo.toml`
  still say layer L1; its owner aligns them with L50.

## Verification

The independent review checks:

1. Every number in L42–L51 against its source: B-0009 Tables 1, 3, 4, 5 and 7; B-0008 Tables 3
   and 5; B-0007's totals; B-0004 Table 7 and its gate conditions; B-0005's review section.
2. That L42 changes no verdict of B-0009 and no ME-3 threshold.
3. L45's ratios, recomputed from B-0008 Table 5's means (A ÷ B per fixture), and L47's ratio,
   recomputed from B-0009 Table 7 (whole-chunk ÷ per-brick rejected pixels).
4. L50's edges against every `crates/*/Cargo.toml`, and L45's eye heights against
   `crates/vx-fixtures/src/views.rs`.
5. That each in-place edit listed under Consequences says what this ADR says, that ADR 0020
   revision 6 changes no rule except recording the implemented validation order in §11 (checked
   against `PreparedRay::new` in `crates/vx-raycast/src/ray.rs`), and that the accepted ADRs
   received only a pointer.

## Revision history

- **Revision 1 (2026-12-16).** First text.
- **Revision 2 (2026-12-16).** Errata to Follow-ups; no ruling changes. The M3 line said
  "B-FMT-1's keep or drop (L46)", but L46 already drops two aids, sends the two layout candidates
  to ADR 0027 with B-ISA's instruction costs and leaves exposed-only compaction without a
  milestone; only the far-LOD aids wait for B-FAR at M3. The line now says so, and exposed-only
  compaction has its own follow-up. The crate README follow-ups are marked done, and the
  remaining layer text in `vx-fixtures` is listed.

## Supersedes / Related

Supersedes nothing. Amends ADRs 0002, 0003, 0004, 0005, 0006 and 0018 (a pointer in each).
Related: 0007, 0008 (evidence note in place), 0019, 0020 (revision 6), 0022, 0027 (reserved).

Amended by ADR 0028 (L52: L42's "within 1.5×" is two-sided, both above and below 01 Table A;
L54: L42's per-column rule is judged on the filled-world fixtures, and the W-LIT scenes, which
have no ground, per surface voxel only).
