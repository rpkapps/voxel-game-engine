# ADR 0008: Traversal acceleration

- **Status:** Proposed — default **B (B8P masks + chunk-level AADF)** in force until B-AADF-1
  (CPU, M1) and B2-INS (real GPU, M8) decide by the rule in §Decision. The trace-first choice
  (D15) is Accepted.
- **Date:** 2026-12-15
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
  | aerial 25 m, primary | 43.5 | 53.8 (1.24×) | 57.4 (1.32×) | 87.8 (2.02×) | 83.1 (1.91×) |
  | near, looking away, primary | 30.9 | 37.7 (1.22×) | 39.2 (1.27×) | 37.3 (1.21×) | 32.5 (1.05×) |
  | far, primary | 33.9 | 46.5 (1.37×) | 52.8 (1.56×) | 36.7 (1.08×) | 34.4 (1.01×) |
  | grazing, sun shadow | 11.9 | 14.4 (1.21×) | 15.8 (1.33×) | 20.8 (1.75×) | 20.4 (1.71×) |
  | aerial, sun shadow | 19.9 | 24.6 (1.24×) | 26.7 (1.34×) | 33.2 (1.67×) | 32.1 (1.61×) |

  Steady state: A needs 18–27% fewer lane-steps than B; chunk AADF beats chunk Chebyshev by
  4–13%; until repaired, A's sectors are 1.7–2.0× worse than masks over the edited site. Steps are
  a CPU proxy: an AADF step reads 4 B of distance data and has a longer exit computation, a mask
  step is a bit test. The world is synthetic. W1 has 64 × 8 × 64 = 32,768 chunks.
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

## Verification

- **B-AADF-1** (SYN §3.2, M1 exit gate 4): steps, eff lane-steps, B-ISA instructions per step,
  repair core-ms after DS5 events, on W-TG, W-RUB, W-CITY, W-TG-L.
- **B-ISA**: no spills and ≥ 5 waves per SIMD on Polaris for `vx_trace` (M3 gate 2).
- **B-ORACLE-1**: 0 hit mismatches outside oracle ties for every traversal mode (M1 gate 2,
  M3 gate 1).
- **B2-INS** (SYN §3.3, M8) finalises O1.

## Supersedes / Related

- Supersedes 02 P1 (NAADF-style reset + lazy rebuild) and 02 P5's entity lists in world AADFs.
- Related: 0004 (B-ISA), 0005 (chunk entry), 0011 (kernel rules), 0015 (bodies in rays, O5).
