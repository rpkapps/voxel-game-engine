# ADR 0008: Traversal acceleration

- **Status:** Proposed — default **B (B8P masks + chunk-level AADF)** in force until B-ISA and
  B-AADF-1's timed run with A's work-meter cap (both M3) and B2-INS (real GPU, M8) decide by the
  rule in §Decision. B-AADF-1's M1 CPU evidence (§3) keeps B (ADR 0026 L45). The trace-first
  choice (D15) is Accepted.
- **Date:** 2026-12-15; amended 2026-12-16 (§3 and the dated corrections; ADR 0026 L45)
- **Decides:** O1 (SYN §2.1) default and rule; D15 (trace-first, no near-field meshing).

## Context

- **Trace-first (D15).** Greedy meshing merges only 1.25–2.6× at centimetre scale; brick-level AADF
  traversal (T4) takes 18–28 steps per ray against 122–203 for a plain brick DDA (T1), with
  bit-exact hits [MEAS r02]. On a destruction world T1 needs 151–216 mean primary steps and T4
  24–28 [MEAS SYN §2.1].
- **Two acceleration positions.**
  - **A (02, c-gpu):** AADFs per 32³ sector (6 × 5 bits, cap 31) and per brick (6 × 2 bits,
    cap 3), plus a 2³-voxel cell mask; exact incremental SAT repair spread over ≤ 2 ticks.
  - **B (01, c-dest):** chunk-level distance plus 01's mask hierarchy (32³ group mask, brick mask,
    4³-block mask, voxels). Masks are always exact; no distance field below chunk level.
- **AADF fragility under destruction** [MEAS c-dest §2.1]: a 10 m rubble pile resets 40.7% of
  empty sectors under NAADF's policy (19.5% under exact reset); a single debris brick invalidates
  a median 892 (max 9,752) sector AADFs; until repaired, site-facing primary rays cost 2.3–2.8×
  the steps (1.9–2.0× effective) and shadow rays 1.5–1.6×. An exact SAT repair takes 0.79 ms +
  22.6 ms on one scalar core and matches a full rebuild. NAADF's lazy rebuild lasts ≈ 93 frames
  [READ via c-dest]. Moving bodies registered in AADFs re-trigger resets every frame (c-dest F1).
- **Measurement made for SYN** [MEAS SYN §2.1] (W1 = 4096 × 512 × 4096 voxels + 10 m pile;
  960 × 544 rays; "eff" = lane-steps over SIMD32 utilisation; 56 configurations, 0 hit mismatches
  against T1):

  | View | A steady (S_rebuilt) | **B: chunk AADF + masks** | chunk Chebyshev + masks | A after NAADF reset | A after exact reset |
  |---|---|---|---|---|---|
  | grazing 20 m, primary | 40.1 | 52.7 (1.31×) | 60.7 (1.51×) | 74.5 (1.86×) | 68.5 (1.71×) |
  | aerial 7.5 m, primary | 43.5 | 53.8 (1.24×) | 57.4 (1.32×) | 87.8 (2.02×) | 83.1 (1.91×) |
  | near, looking away, primary | 30.9 | 37.7 (1.22×) | 39.2 (1.27×) | 37.3 (1.21×) | 32.5 (1.05×) |
  | far, primary | 33.9 | 46.5 (1.37×) | 52.8 (1.56×) | 36.7 (1.08×) | 34.4 (1.01×) |
  | grazing, sun shadow | 11.9 | 14.4 (1.21×) | 15.8 (1.33×) | 20.8 (1.75×) | 20.4 (1.71×) |
  | aerial, sun shadow | 19.9 | 24.6 (1.24×) | 26.7 (1.34×) | 33.2 (1.67×) | 32.1 (1.61×) |

  Steady state: A needs 18–27% fewer lane-steps than B; chunk AADF beats chunk Chebyshev by
  4–13%; until repaired, A's sectors are 1.7–2.0× worse than masks over the edited site. Steps are
  a CPU proxy: an AADF step reads 4 B of distance data and has a longer exit computation, a mask
  step is a bit test. The world is synthetic. W1 has 64 × 8 × 64 = 32,768 chunks.
  The aerial primary row read "25 m" until 2026-12-16: the prototype names the view "25 m" but
  clamps its eye to y = 511, 299 voxels (7.5 m) above the top of the ground voxel in W1 (ADR 0026
  L45; `crates/vx-fixtures/src/views.rs`).
- **Wave width.** Wave64 costs 5–11% more lane-steps than wave32 [MEAS c-skep §2.2]; Polaris
  supports subgroup size 64 only [MEAS c-skep §2.1].

## Options considered

| Option | Steady steps | Under destruction | Repair | Verdict |
|---|---|---|---|---|
| A: sector + brick AADF, exact SAT repair ≤ 2 ticks | best (−18–27% vs B) | 1.7–2.0× worse until repaired | 22.6 ms one core for the pile [MEAS c-dest] | Candidate; must win by the rule |
| **B: masks + chunk AADF** | 1.22–1.37× A | never degrades | per-chunk, trivially cheap | **Default** |
| 01 original: masks + chunk Chebyshev | 1.27–1.56× A | never degrades | trivially cheap | Dominated by B (4–13%) |
| Meshing / raster near field | merges only 1.25–2.6× [MEAS r02] | destruction raises raster cost (02 §1) | re-meshing | Rejected (D15) |

## Decision

### 1. Default B (SYN §2.1)

- Traversal: top-level toroidal chunk table per LOD → chunk entry (empty with per-direction chunk
  distances, uniform, or chunk node) → chunk node masks (non-empty and full brick masks) → brick
  4³-block words → voxel bits (ADR 0005). A full-brick bit is a hit without payload fetch.
- Chunk-level AADF: per-direction empty distances in chunks, capped at 15 (as in the SYN
  prototype), recomputed for affected chunk entries in the tick of the edit.
- The sector AADF (A) stays behind a format flag so that A can be layered on later (its data is a
  superset of B's).
- Dynamic bodies are never registered in world distance fields (c-dest §6 item 3; ADR 0015).
- Traversal is a Class F kernel with a CPU twin in `vx-raycast` (ADR 0002 §5, ADR 0011).

### 2. Decision rule (pre-registered, SYN §2.1)

Adopt A only if both hold:

1. A's steady-state p50 primary GPU time on SC1–SC5 is ≤ 0.85× B's on LOW and on MID;
2. under DS5, A's exact repair completes within ≤ 2 ticks while its work meter stays under cap.

Otherwise B stays. Until real GPU data exists, the proxy is (steps × VALU instructions per step
from B-ISA on Polaris): A must be ≤ 0.85× B.

### 3. M1 CPU evidence (2026-12-16; ADR 0026 L45)

B-AADF-1's CPU counters on the four M1 fixtures (960 × 544 rays, four views per fixture, run 1 at
`50225e6`) decide nothing against B. B stays the default and O1 stays provisional:

- **Gate 2:** T1, B, C and A equal mode V (voxel, face and the bits of t) on 17,177,216 rays per
  mode, 0 mismatches; mode V has 0 untied mismatches against the guarded f64 oracle
  (B-ORACLE-1's CPU half) [MEAS B-0007].
- **Steps** (pooled over each fixture's four views) [MEAS B-0008 Table 3]:

  | Fixture | A/B eff, primary | A/B eff, sun | bound on IPS_A / IPS_B (primary / sun) |
  |---|---|---|---|
  | W-TG | 0.826 | 0.858 | 1.029 / 0.991 |
  | W-RUB-M1 | 0.778 | 0.821 | 1.092 / 1.036 |
  | W-CITY | 0.593 | 0.650 | 1.433 / 1.307 |
  | W-TG-L | 0.826 | 0.870 | 1.029 / 0.977 |

  IPS is instructions per step (B-ISA, M3); A passes the proxy only if IPS_A / IPS_B is at most
  the bound (0.85 × eff_B / eff_A). C needs 1.102–1.366× B's eff lane-steps per primary ray, so
  chunk AADF still beats chunk Chebyshev. On W-RUB-M1 (the prototype's world W1) the harness
  reproduces SYN §2.1's A, B and C eff values (B-0008 Table 6).
- **DS5 repair** (600 drawn sphere carves of radius 40 voxels; counted work, mean per applied
  blast) [MEAS B-0008 Table 5]. A blast whose drawn column holds no voxel is skipped, not redrawn
  (W-TG and W-RUB-M1 7, W-CITY 103, W-TG-L 4), and the storm runs on each fixture as B-ID-1 left
  it (B-0009 Table 7), not as built. A's exact repair equals a rebuild on every fixture, but it
  costs 104–364× B's SAT cell writes and 210–332× B's slab tests:

  | Fixture | A slab tests | A SAT cell writes | B slab tests | B SAT cell writes |
  |---|---|---|---|---|
  | W-TG | 4,310,751 | 85,129 | 13,565 | 245 |
  | W-RUB-M1 | 4,162,379 | 84,891 | 12,874 | 233 |
  | W-CITY | 13,628,765 | 586,320 | 65,014 | 5,616 |
  | W-TG-L | 13,630,881 | 1,601,207 | 41,095 | 9,033 |

- **Not measured:** core-ms of traversal per mode, of B's upkeep and of A's repair (the VM was
  loaded, and the harness times whole records), so rule (2)'s "≤ 2 ticks" is open; A after a
  reset; steps after DS5. The timed part moves to M3 with B-ISA, as a dedicated benchmark in ADR
  0004 §5 wall mode on an idle machine, with a work-meter cap for A's repair defined there.
- M1 gate 4 is met by B-0008 plus this section.

## Consequences

**Positive**

- No transient degradation after inserts (bake-back, granular write-back, construction).
- Simplest repair path; no SAT upkeep in the default.

**Negative**

- B pays 1.22–1.37× A's steady lane-steps on the measured views [MEAS SYN §2.1]; whether this
  matters depends on per-step cost (B-ISA) and GPU timing (B2-INS).
- Two code paths exist if A is later layered on.

**Follow-ups**

- Fix the 8-byte chunk-entry encoding for six per-direction distances (ADR 0005 follow-up).
  Settled by ADR 0019 L15: six 4-bit distances capped at 15 in the 8-byte entry; `vx-voxel` fixes
  the exact bit layout in M1 and tests the CPU traversal twin against a brute-force reference.
- Re-run on W-TG-L and W-CITY (horizon views; c-skep L3) and on literature scenes (B-REP-LIT).
  W-TG-L and W-CITY are done (B-0008). Literature scenes: W-LIT exists (B-0011, three exterior
  scenes, no interior yet; ADR 0028 L53), but B-AADF-1 has not been run on it: B-0011 ran B-REP-1
  and B-FMT-1 only (2026-12-16).

## Verification

- **B-AADF-1** (SYN §3.2, M1 exit gate 4): steps, eff lane-steps, B-ISA instructions per step,
  repair core-ms after DS5 events, on W-TG, W-RUB, W-CITY, W-TG-L. Corrected 2026-12-16 (ADR 0026
  L45): the steps, eff lane-steps and counted repair work are recorded in B-0008 (§3; W-RUB is
  W-RUB-M1); B-ISA instructions per step and the timed part (core-ms of traversal per mode, B's
  upkeep and A's repair, with a work-meter cap for A's repair) are M3.
- **B-ISA**: no spills and ≥ 5 waves per SIMD on Polaris for `vx_trace` (M3 gate 2).
- **B-ORACLE-1**: 0 hit mismatches outside oracle ties for every traversal mode (M1 gate 2,
  M3 gate 1). The CPU half passes on the four M1 fixtures [MEAS B-0007]; the lavapipe half is M3.
- **B2-INS** (SYN §3.3, M8) finalises O1.

## Supersedes / Related

- Supersedes 02 P1 (NAADF-style reset + lazy rebuild) and 02 P5's entity lists in world AADFs.
- Related: 0004 (B-ISA), 0005 (chunk entry), 0011 (kernel rules), 0015 (bodies in rays, O5),
  0020 (mode V and the M1 traversal rule), 0026 (L45: the M1 evidence in §3).
