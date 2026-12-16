# ADR 0012: Structural solver staging

- **Status:** Accepted (D27, D28 staging). The L2 solver (O4) is **Proposed — interim position
  (§3) in force until B-ST-1, B-ST-5 and B-ST-6 decide by the rule below** (M4 exit gate 2).
  §2's single L2 queue and quota are amended in part by ADR 0024 §9: verify-then-place L2 jobs run
  in a separate verification queue with quota Q_v (Proposed until B-BUILD-3, M4b).
  SYNTHESIS states no default for O4; the interim position needs the lead's confirmation.
  Confirmed as the interim default by ADR 0019 L1.
- **Date:** 2026-12-15
- **Decides:** D27, D28; O4 rule and interim position.
- **Crate:** `vx-struct`.

## Context

- **Connectivity** on 03's building (12.49 M voxels, 27,648 bricks, 57.7 k bonds) [MEAS r03 §4.2]:
  graph connectivity 2.3–3.5 ms vs 219–256 ms for a scalar voxel BFS; scenario C (1,417,728 voxels,
  53 t) detached in 2.7–4.0 ms vs 215–382 ms; bit-parallel brick labelling 0.56–0.61 µs per brick;
  relabelling 44 dirty bricks 0.012 ms; full BCG build 57–74 ms (unoptimised).
- **RBSM accuracy** on a cantilever: −7.5% to +6% against Euler–Bernoulli [MEAS r03, via c-skep §6].
- **Cheap LODs are unconservative** [MEAS r03 §4.3]: 40 cm / 80 cm nodes under-predict peak
  tension by 50–55% / 69–77%; frozen-boundary local solves by 8–56%. Stress must come from the
  fine graph solved globally per connected structure.
- **Iterations to 10⁻²** on the building: block-Jacobi 798; two-level additive 377; two-level
  multiplicative 196; warm start saves only 6.6–7.6% [MEAS r03]. Peak stresses at 10⁻² and 10⁻⁴
  differ by < 0.2% [MEAS r03].
- **Throughput gap.** At ≈ 1.3 ms per two-level iteration [EST r03] and 03's quotas
  (1.6 / 3.2 / 8 core-ms per tick), one event on one building takes 2.7 s on LOW, and under DS5
  the shortfall is 25× / 13× / 5× (LOW / MID / HIGH): with a residual gate no L2 failure commits
  during a sustained storm [EST c-eng E2; c-skep H3]. The 6 ns/edge input is unmeasured (25–40
  ns/edge measured in scalar f64), and the ≈ 12.3 MB matrix streams from DRAM on a LOW CPU:
  0.7–1.0 ms per matvec against 0.35 ms projected [EST c-skep H3].
- **R1.** 03 prioritised by distance to camera and set per-tier quotas; both make the outcome
  depend on tier and camera (c-eng E1).

## Options considered

| L2 candidate | Evidence | Status |
|---|---|---|
| 03's two-level PCG | 196–377 iterations vs 798 BJ; warm start 6.6–7.6% [MEAS r03] | candidate |
| Sparse LDLᵀ factorisation with rank updates (factor once per structure, rank-6 up/downdates per bond removal) | amortised over damage events; suits DS5 storms (c-eng E2 promotes it to primary candidate) | candidate |
| L1.5 statics first, L2 only for statically indeterminate residuals (c-skep §6) | µs per candidate cut [EST c-skep]; indeterminate frames and arches still need L2 | candidate |
| Coarse-node or local-subdomain solve as a replacement | −8% to −77% stress error [MEAS r03] | **Rejected** |
| AMG | "tens of iterations" [RECALLED r03] | may enter B-ST-5 (c-eng E2 lists it) |

## Decision

### 1. BCG (D27)

- The brick-component graph is the connectivity unit: nodes are brick components, bonds carry
  face integrals; mass and moments are exact integer sums (03 N2).
- Incremental L0 runs on every edit slice (ADR 0010): relabel dirty bricks, patch incident bonds,
  bounded BFS from seeds to anchors. Detached components become fragments in the same tick.
- A flood that reaches a non-resident chunk generates it; it never treats it as anchored
  (c-dest F4).

### 2. Staging (D28)

| Stage | Method | Commits |
|---|---|---|
| L0 | connectivity (BFS on BCG) | detachment, same tick |
| L1 | integer push-relabel max-flow: sources node weights, sink anchors, bond capacities min(f_c·A, (c + μσ)·A) | min-cut bond failures |
| L1.5 | section statics: for a cut C, F = −m_S·g and M = Σ (r_i − c) × (−m_i·g) from exact moments; σ = N/A ± M·y/I (c-skep §6) | failures of statically determinate cuts |
| L2 | RBSM on the fine graph, per connected structure, as a fixed-latency job | only with a certificate: a residual bound under which the failure decision cannot change |
| L3 | full refresh at background priority (03 §6.4) | as L2 |

- Events are coalesced per structure (SYN D28); the coalescing rule is part of B-ST-6.
- Latency is a class in ticks per `SimProfile` under a stated event rate (DE-5 restated; c-eng
  E2). A slow L2 degrades latency, never frame time (SYN §7 risk 6).
- L2 quotas are `SimProfile` values in work units (iterations or matvecs per tick), identical on
  every tier (R1). 03's 1.6 / 3.2 / 8 core-ms per tick are capacity figures for sizing the
  profile. ADR 0019 L5: the default profile's L2 quota is sized at 1.6 LOW core-ms per tick until
  CAL-1 converts it into work units. N_L2 (DE-5 (ii)) stays TODO (B-ST-5); ADR 0022 L35 defers
  it to B-ST-5 (M4).
- Priority among structures: recent damage, then distance to the nearest focus point (ADR 0007),
  then structure id.
- Overload responses (03 §6.7 order: raise the fragment-size floor, coarsen fluid columns,
  stretch structural latency, shrink cosmetic counts, never drop a tick) are triggered only by
  deterministic work meters computed from simulation state, never by measured time (c-eng E1).
- Determinism: f32 or fixed-point L2 runs on one thread per structure or with ordered combines
  (ADR 0002 §3–4); Morton order everywhere.

### 3. O4 interim position (Proposed)

1. Build L0, L1 and L1.5 first; they are needed by every candidate.
2. Put L2 behind a `StructuralSolver` interface whose output carries the certificate and the
   latency class.
3. Implement the full-RBSM f64 solve (as prototyped in 03) as the reference oracle for "missed
   fractures" (AGENTS.md rule 3).
4. Implement candidates only as benchmark entries until the rule decides.

### 4. O4 rule (pre-registered, SYN §2.4)

Choose the cheapest method that meets all three:

1. ≤ 48 core-ms in LOW units to reach a 10⁻² residual on the 27.6 k-node building, with LL pinned
   at 9 MiB (B-ST-1);
2. a bounded backlog under DS5, converging ≤ 2 s after the last event (B-ST-6);
3. no missed fracture against the full RBSM reference on the DS4 suite.

## Consequences

**Positive**

- Detachment and determinate overhang failures (the dominant real failure mode, 03 §2 P3 per
  c-skep H3) respond within a tick, independent of L2.
- Storms degrade latency, not frame time.

**Negative**

- Collapse decisions of indeterminate structures can lag seconds under storms; game design must
  accept "creaking" latency (03).
- L1.5 cut selection is heuristic; deep beams break plane sections (c-skep §6).

**Follow-ups**

- B-ST-3 (03): f32 vs f64 error data, needed for the certificate margin (c-eng E2).
- B-ST-4 rule: L1 p99 ≤ 1 ms on a 10⁵-node BCG in LOW units (c-skep L2).
- The LL = 9 MiB pin needs a stated associativity (ADR 0004 follow-up). Settled by ADR 0019 L18:
  `--LL=9437184,9,64`.

## Verification

- **B-CONN-1** (SYN §3.2): incremental L0 ≤ 1 ms p99 per edit on 03's building, labels identical
  to a full rebuild (M4 gate 1).
- **B-ST-1 / B-ST-5 / B-ST-6** decide O4; this ADR is amended or superseded (M4 gate 2).
- **B-DET-2** over DS1–DS10 with 1, 2, 3 and 7 workers (M4 gate 4); **PH-1 = 0** over 10⁵ ticks
  (M4 gate 5); **B-TICK** (M4 gate 6).

## Supersedes / Related

- Supersedes 03 §6.4's camera-based priority and per-tier quotas as simulation inputs; 07 DE-5's
  seconds-per-tier latency.
- Related: 0002 (R1), 0004 (B-TICK, LL pin), 0010 (slices feed L0), 0015 (fracture, bodies,
  bake), 0018 (fixed-latency jobs).
