# ADR 0009: LOD0 production

- **Status:** Proposed — **interim position in force until B-STR-2, B-GEN-X and B-COLD-1 decide
  O3 by the rule below** (M2 exit gate 2). SYNTHESIS states no default for O3; the interim
  position is derived from SYN §2.3 and §5.3 and needs the lead's confirmation (README, open
  questions). Confirmed as the interim default by ADR 0019 L1; ADR 0019 L8 excludes the LOW-only
  speed cap (§1, §2 item 5), and ADR 0022 L34 records that L1's confirmation does not include it.
- **Date:** 2026-12-15
- **Decides:** O3 (SYN §2.3) rule and interim position.

## Context

- This is the largest CPU risk and the item most likely to move the schedule (SYN §6, §7 risk 1).
- 05's chunk-local generator (terrain + grass) produces LOD0 at 318–347 m²/s per core (1 thread);
  LOD3 at 89,031–108,754 m²/s [MEAS r05 §4.2]. Output hashes are identical for 1, 2, 4 threads and
  reversed order; 0 / 9,437,184 voxels differ in the seam test [MEAS r05].
- A MID sprint (8 m/s) brings in ≈ 1,100 m² of LOD0 per second: 3.2–3.5 cores for LOD0 and
  4.3–4.6 cores for all levels [EST r05 from measured rates].
- A LOW sprint needs ≈ 35–39 core-ms per tick for streaming and generation against an 8 core-ms
  target [EST c-skep H2: 550 m²/s LOD0 intake ÷ 318–347 m²/s per core, × 1.31–1.34 for coarser
  levels].
- CPU sums per tick at measured demand: ≈ 57–61 (LOW) and ≈ 116–121 (MID) core-ms, against
  available 37.5 / 87.5 [ESTIMATE SYN §5.3]. All core-ms are this-VM units until CAL-1 (ADR 0004).
  These sums count all of audio inside C. ADR 0022 L32 counts only its worker jobs, which gives
  ≈ 50–54 (LOW) and ≈ 103–108 (MID) [DERIVED ADR 0022], still over capacity (ACCEPTANCE §4.1).
- Only terrain was measured; real content costs more per m² by an unknown factor; the SIMD gain
  (4–8×) is an estimate [EST r05; c-skep H5].
- A never-visited MID destination takes ≈ 27–61 s to generate on this 4-core VM, failing S3 by an
  order of magnitude [EST r05 §4.7, from measured rates; SYN tags this MEAS].
- N1 hidden-brick deferral cut mixed bricks by 53% and chunk bytes by 44% on terrain [MEAS r05].
- Disk for a full bake: ≈ 5–11 GB/km² at 2.5 cm [EST r05 §4.4]; LOD ≥ 3 ≈ 27 MB/km² [EST r05 §4.7].
- The simulation window and the render LOD0 disc both drive LOD0 generation; how much LOD0
  physics touches is unmeasured [c-skep H5].

## Options considered

| Option | For | Against |
|---|---|---|
| (a) CPU generation with cache, velocity prefetch, adaptive LOD0 radius (05 N2), SIMD, N1, pre-generation (05 N6) | One authority; disk scales with edits only | 4.3–4.8× short at LOW [EST c-skep H2] unless the generator gets much faster |
| (b) Baked LOD0 for authored areas | No generation cost on the hot path | ≈ 5–11 GB/km² [EST r05]; does not help arbitrary terrain |
| (c) Integer-exact dual generator: GPU makes render-only LOD0 bit-identical to the CPU's; CPU materialises only what simulation or edits touch (c-skep §6, extending 05 N4) | Attacks the gap directly | Two implementations of every generator op; GPU time competes with the frame |

## Decision

### 1. Rule (pre-registered, SYN §2.3)

- If B-STR-2 ≥ 550 m²/s per LOW core (content mix, LOW units via CAL-1): choose (a).
- Else, if B-GEN-X is bit-exact and the area touched by simulation is ≤ 25% of the render LOD0
  intake: choose (c).
- Else choose (b) for authored regions, plus a speed cap on LOW. (ADR 0019 L8: a tier-specific
  speed cap is excluded by R1. If O3 cannot meet ST-1 on LOW, a new ADR either changes the
  generator or sets a world-wide speed limit in the `SimProfile` for all tiers. ADR 0022 L34
  records this as an amendment of rule (b): LOW gets no speed cap of its own.)
- In every case the save format stays seed + journal (D5, ADR 0017).

B-STR-2 content mix (c-skep H5): 50% terrain, 30% forest, 15% built-up, 5% ruins, with 2×
vertical content.

### 2. Interim position (until the rule decides)

1. Build the chunk-local deterministic generator in `vx-gen` (05 §6.2, §6.8), because every option
   needs it (D5): a pure function of (seed, gen_hash, world plan, key); counter-based hashing; the
   gather pattern for cross-chunk features; i64 lattice indices.
2. Write occupancy and material decisions in integer arithmetic only, so that (c) remains possible
   without a rewrite (05 N4: "use the integer-only noise path for occupancy").
3. Coarse levels (LOD ≥ 1) are generated directly, not downsampled from LOD0 (05).
4. Generation runs below tick priority; when it cannot keep up, render quality drops (coarser LOD0
   ring, 05 N2), never simulation correctness (SYN §5.3 rule). Simulation-window chunks are
   generated first (ADR 0007).
5. LOW gets a traversal speed cap as the last resort (SYN §5.3 rule). Excluded by ADR 0019 L8:
   LOW may meet ST-1 only by degrading presentation (coarser LOD at the streaming frontier, slower
   lighting refresh); the last resort is a world-wide `SimProfile` speed limit through a new ADR.
6. S3 for never-visited arbitrary destinations is a stated risk, not met (05 §4.7).

## Consequences

**Positive**

- Work on `vx-gen` starts now without waiting for O3.
- Save files stay small whatever O3 decides.

**Negative**

- Until O3 is decided, the LOW CPU budget does not close (SYN §0).
- Option (c) would add a WGSL twin of the generator under ADR 0002's Class I rules.

**Follow-ups**

- Record the chunks physics and edits touch during DS and ST replays (B-GEN-X CPU part).
- If (b) is chosen, add the baked-region format to ADR 0017.

## Verification

- **B-STR-2 / B-GEN-X / B-COLD-1** (SYN §3.2; M2 exit gate 2), in LOW units via CAL-1.
- M2 exit gate (1): generator determinism, 0 mismatches between serial and parallel runs and
  between the two build targets.
- B-TICK with the streaming load present (ADR 0004).

## Supersedes / Related

- Related: 0004 (CAL-1), 0007 (windows), 0017 (seed + journal), 0018 (job priorities).
