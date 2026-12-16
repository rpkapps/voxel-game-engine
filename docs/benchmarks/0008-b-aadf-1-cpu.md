# B-0008: B-AADF-1 on the CPU: steps and eff lane-steps per traversal mode, and DS5 repair work

**Question:** M1 exit gate (4) of SYNTHESIS §6: B-AADF-1 on the CPU as the input to ADR 0008's O1
decision (traversal acceleration; provisional until B2-INS). How many steps per ray (mean, p99, max)
and effective SIMD32 lane-steps per ray do the traversal modes need for primary and sun rays at 960
× 544 over the four views of each M1 fixture and over the adversarial set, and what does DS5-style
repair cost in deterministic units for B (chunk AADF upkeep) and A (exact SAT repair)? Modes B, C
and A are the subject (ADR 0008's candidates B, A and SYNTHESIS §2.1's Chebyshev variant C); T1 and
V are context.

**Evidence class:** (a) counters (ADR 0004 §1): steps, lane-steps, slab tests, SAT cells, entries.
Timings: not measured (the VM was loaded; "Read first").

**Verdict:** B-AADF-1's CPU counters are recorded for all four fixtures (every mode's hits equal
mode V's on every primary and sun ray: pass). Pooled over each fixture's four views, A needs
0.593–0.826× B's eff lane-steps per primary ray and 0.650–0.870× per sun ray; C needs 1.102–1.366×
(primary). So ADR 0008's proxy (A's steps × instructions ≤ 0.85 × B's) holds only if A's
instructions per step are at most 0.977–1.433× B's (per fixture and ray kind, Table 3); B-ISA (M3)
measures that, so **O1 is not decided here and B stays the default** (ADR 0008 §2). Under the DS5
storm A's exact repair matches a rebuild exactly (pass) but costs 210–332× B's slab tests and
104–364× B's SAT cell writes per blast (mean); whether it fits ≤ 2 ticks is **not measured** (no
timing on this loaded VM).

**Date:** 2026-12-16. Record run (run 1): 08:17:09 to 09:29:28 UTC.

**Machine, toolchain, commit:** as B-0007: the cloud dev container (Intel Xeon @ 2.10 GHz, 6/207/2,
4 vCPUs, KVM, 16,473,156 kB RAM, Linux 6.18.44-fc-v2641, glibc 2.39); rustc 1.97.0 (2d8144b78
2026-07-07), LLVM 22.1.6, release, `target-cpu = x86-64-v3`; Valgrind 3.22.0 for the instruction
counts; commit `50225e67717c7e0165684d5bb46de7cdc99051fd`, `dirty: false` in every record.

## Read first: the VM was loaded, so there is no timing result

The 1-minute load average was 1.64–5.84 at the start and end of the run 1 records (B-0007's "Run
environment" table lists every record), above ADR 0004 §5's idle limit of 1.5. Every B-AADF-1
core-ms figure (traversal and repair) is therefore **not measured**. An idle VM alone would not
supply them either: the harness times each record as a whole (one wall and CPU time for all five
modes' primary and sun rays together, and one for the whole DS5 storm: A's initial build, B's
applies with their AADF upkeep, A's repairs and the final rebuild check), never per mode or per
blast; core-ms per mode and per repair need a separate timed benchmark in ADR 0004 §5's wall mode (N
≥ 30 samples, P ≥ 5 invocations) on an idle VM. The deterministic counters below do not depend on
load or on the worker count: on W-TG and W-RUB-M1 run 0 (commit `139ab9f`, another process)
reproduced them bit for bit, and the auditor's re-run on W-TG, W-RUB-M1 and W-CITY reproduced them
again (B-0007's "Run history"); W-TG-L's counters come from run 1 alone.

## Method

Program and run: as B-0007 (`tools/m1/stage-c.sh ... --icount`, one process per fixture, one build
of each fixture with seed 0; every number below comes from that pass). Definitions:
`crates/vx-raycast/examples/m1_stage_c/aadf.rs` and `repair.rs`, and `tools/m1/README.md`.

- **Modes** (ADR 0020 §11, `vx_raycast::Mode`): V (the canonical voxel DDA, one voxel per step; the
  reference), T1 (brick DDA), B (ADR 0008's default: chunk AADF of six 4-bit distances capped at 15
  + 32³ group, brick and 4³ block masks), C (chunk Chebyshev cube + the same masks) and A (32³
  sector AADF capped at 31 + brick AADF capped at 3 + 2³ cell mask; the "steady" state, side
  structures built for the world as it is).
- **Steps** = outer + inner (`Steps::total`, the prototypes' convention).
- **Images:** each view's `PinholeCamera` at 960 × 544 with the view's vertical field of view
  2·atan(tan 45° · 544 / 960) = 59.0776° (90° horizontal; `vx-fixtures` `views`), `t_max = +∞`.
- **Sun rays:** direction normalize(0.35, 0.8, 0.25), rounded to f32 with |d| ≤ 1:
  (0.38533732295036316, 0.8807709813117981, 0.2752409279346466) (every record's
  `params.sun_dir_f32`). For each pixel whose mode V primary ray hits at `t`, one sun ray from
  `origin + dir · (t − 0.05)` (f64, then `Ray::from_point`), `t_max = +∞`, as in `aadf_vs_masks`.
  Pixels without a primary hit have an idle sun lane (0 steps). Sun statistics are given over all
  lanes (idle = 0, the prototype's convention, which the eff values use) and over the cast sun rays
  only.
- **Grouping into 32-lane waves (exact):** a wave is one 8 × 4 pixel tile (8 columns × 4 rows) of
  the row-major 960 × 544 image; the image is exactly 120 × 136 = 16,320 tiles, so every wave is
  full (522,240 pixels per view). The same tile is the wave for the pixel's sun ray. A wave costs 32
  × (its largest step count) lane-steps, because its lanes run in lockstep until the slowest lane
  finishes. `eff lane-steps per ray = Σ_waves 32 · max / N` with N counting every lane, idle ones
  included; `utilisation = Σ steps / Σ_waves 32 · max`; so `eff = mean / utilisation`. Adversarial
  set (no image): consecutive groups of 32 rays in generator order (`t_max = +∞`), invalid rays as
  idle lanes, 10,000 = 312 full groups and one of 16 lanes that costs 32 × its max.
- **Why this grouping:** (1) it is the wave of the planned kernel on 32-wide hardware: SYNTHESIS D22
  fixes `vx_trace`'s workgroups at 64 threads as 8 × 8 pixels; with a row-major local invocation
  index (x + 8y) and consecutive indices packed into a subgroup (the usual mapping; the API does not
  guarantee it), such a workgroup is two 32-lane waves of 8 × 4 pixels on wave32 hardware (NVIDIA;
  RDNA in wave32 mode); the RTX 4080 of the owner's machine runs 32-lane warps; (2) it is the
  grouping of every earlier number that B-AADF-1 is compared with: `aadf_vs_masks`' `stats()`
  (SYNTHESIS §2.1's O1 table, which ADR 0008 adopted) and report 02 §4.2's `trace_bench` both use 8
  × 4 tiles, so the figures here are comparable with them (Table 6 checks that); (3) a compact
  screen tile keeps neighbouring, coherent rays in one wave, which is what makes the divergence cost
  (eff / mean) realistic for a pixel-dispatched kernel. Polaris (the LOW reference card) runs wave64
  only (ADR 0008: "Polaris supports subgroup size 64 only"); there the wave is the whole 8 × 8
  workgroup, which c-skep §2.2 measured at 5–11% more lane-steps than wave32. Wave64 is not measured
  here. The order of pixels inside a tile does not matter (a wave's cost depends only on its set of
  lanes).
- **Adversarial set:** as B-0007 (`adversarial_rays(extent, 0x5EED0007, 10000)`), `t_max = +∞`.
- **Consistency:** every mode's primary and sun hits are compared with mode V's on the same rays
  (verdict `pass` only with 0 mismatches), so the steps are steps of correct traversals.
- **DS5-style repair cost (deterministic units).** DS5 (report 07 §2.1): 10 blasts per second for 60
  s, r = 1 m: 600 sphere carves of radius 40 voxels (`MatFilter::Any`), one `VoxelWorld::apply` each
  (at 60 Hz a blast every 6 ticks). Blast i hits the topmost non-empty voxel of a column drawn
  uniformly (`Rng::new(0x5EED0D55, i, 0)`) from the 1024 × 1024 square at the extent's centre; a
  column without a voxel is skipped (the blast is not redrawn: Table 5's "skipped"). The storm runs
  last in the process, on the fixture as B-0009's B-ID-1 left it (15–16 carves of r = 1 m at the
  voxels seen by view pixels; B-0009 Table 7), not on the fixture as built; A's structures are
  built from that world (`SectorAccel::build`) before the first blast. Per blast:
  - **B:** the `WorkMeter` of the apply (vx-voxel; the chunk AADF upkeep of ADR 0020 §5:
    `aadf_slab_tests`, `aadf_entries_recomputed`, `sat_cells_updated`, plus the edit's own
    counters).
  - **A:** the exact incremental repair of `SectorAccel` (32³ sectors: occupancy, sector SAT update
    from the lowest changed sector corner, every Empty sector entry within ±31 sectors of a sector
    that became empty regrown with cap 31; 8³ bricks of occupied sectors: every Empty brick within
    ±3 of a brick that became empty regrown with cap 3 on its sector's local SAT window; one cell
    mask per changed brick with payload and the rank-ordered cell mask array of every node whose
    brick set changed), counted in SAT cells written, entries regrown and slab tests. After the
    storm the repaired structures are compared with `SectorAccel::build` on the edited world
    (verdict `pass` only with 0 mismatches). This is one exact repair rule; a narrower rule could do
    less work, so A's counts are the cost of this rule, not a lower bound for A.
  - Carving never makes a brick or sector non-empty, so DS5 exercises only the "became empty" rules
    (the "became non-empty" rules have unit tests).
- **Instruction counts (context only):** `valgrind --tool=cachegrind --cache-sim=no` on the probe
  `--world synthetic:hills --icount-mode M --icount-rays 20000` minus the same with 0 rays (every
  ⌊2,088,960 / 20,000⌋ = 104th ray of the four 960 × 544 box views' images, one thread, `t_max =
  +∞`): x86-64 instructions per ray and per step of the CPU twin. Both runs build the world, the
  tracer and all 2,088,960 camera rays, so the difference is the 20,000 casts and their loop. These
  are not B-ISA's GPU instructions per step (M3) and decide nothing.

### Commands (exact, from the worktree root)

```sh
STAGE_C_LOCK=/tmp/claude-0/s/285910156668/scratchpad/locks/big-fixture.lock CARGO_BUILD_JOBS=2 \
  tools/m1/stage-c.sh docs/benchmarks/results/0007-0009-m1-stage-c --icount
# per fixture: target/release/examples/m1_stage_c --world <F> --out <absolute OUT>
# instruction counts (the driver's --icount block), per mode M in V T1 B C A and N in 0, 20000:
#   valgrind --tool=cachegrind --cache-sim=no --cachegrind-out-file=/dev/null \
#     target/release/examples/m1_stage_c --world synthetic:hills --icount-mode M --icount-rays N
python3 tools/m1/stage-c-tables.py docs/benchmarks/results/0007-0009-m1-stage-c <section>
```

Sections: `aadf-primary`, `aadf-sun`, `aadf-pooled`, `aadf-adversarial`, `aadf-reference`, `ds5`,
`icount`.

## Results

### Table 1: primary rays, steps per ray (all 522,240 lanes per view)

| fixture | view | V: mean / p99 / max | T1: mean / p99 / max | B: mean / p99 / max | C: mean / p99 / max | A: mean / p99 / max |
|---|---|---|---|---|---|---|
| W-TG | grazing_1.7m | 1338.54 / 5289 / 5785 | 187.61 / 668 / 1287 | 29.36 / 143 / 614 | 37.52 / 160 / 643 | 21.85 / 97 / 517 |
| W-TG | down45_3m | 891.31 / 2090 / 2291 | 136.76 / 309 / 449 | 34.67 / 95 / 251 | 38.76 / 100 / 252 | 28.73 / 81 / 209 |
| W-TG | aerial_25m | 1468.37 / 6541 / 7772 | 202.94 / 824 / 1197 | 31.17 / 123 / 384 | 36.53 / 140 / 425 | 23.62 / 90 / 315 |
| W-TG | rubble_1.7m | 852.97 / 4402 / 5627 | 121.56 / 569 / 824 | 19.80 / 95 / 268 | 25.43 / 114 / 296 | 16.70 / 72 / 224 |
| W-RUB-M1 | site_grazing_20m | 1270.39 / 3880 / 4259 | 183.38 / 496 / 1222 | 34.48 / 163 / 740 | 42.41 / 174 / 749 | 25.36 / 113 / 684 |
| W-RUB-M1 | site_aerial_25m | 1550.86 / 3805 / 4178 | 215.68 / 484 / 640 | 31.63 / 97 / 247 | 35.16 / 106 / 252 | 24.49 / 71 / 206 |
| W-RUB-M1 | near_site_look_away | 376.63 / 1512 / 1637 | 68.37 / 203 / 323 | 30.41 / 96 / 205 | 31.89 / 98 / 205 | 24.41 / 78 / 162 |
| W-RUB-M1 | far_from_site | 1051.47 / 4283 / 7214 | 150.87 / 546 / 1015 | 32.47 / 125 / 425 | 38.65 / 128 / 435 | 22.44 / 89 / 315 |
| W-CITY | street_1.7m | 2288.86 / 6482 / 7768 | 291.09 / 814 / 1389 | 11.77 / 142 / 577 | 23.38 / 157 / 610 | 6.36 / 77 / 443 |
| W-CITY | aerial_23m | 4362.09 / 15940 / 18465 | 551.61 / 1993 / 2352 | 16.72 / 78 / 225 | 24.41 / 96 / 262 | 10.46 / 58 / 148 |
| W-CITY | long_street_1.7m | 1629.79 / 9135 / 15934 | 211.34 / 1148 / 2021 | 15.77 / 152 / 851 | 22.95 / 159 / 900 | 9.11 / 116 / 621 |
| W-CITY | window_1.7m | 441.76 / 5868 / 10159 | 58.76 / 737 / 1563 | 11.52 / 83 / 481 | 12.81 / 86 / 510 | 5.74 / 55 / 359 |
| W-TG-L | grazing_1.7m | 3027.58 / 21598 / 30867 | 399.32 / 2702 / 4034 | 31.64 / 156 / 640 | 41.98 / 185 / 674 | 23.85 / 104 / 517 |
| W-TG-L | down45_3m | 891.31 / 2090 / 2291 | 136.76 / 309 / 449 | 34.67 / 95 / 251 | 38.76 / 100 / 252 | 28.73 / 81 / 209 |
| W-TG-L | aerial_25m | 4657.02 / 26201 / 32703 | 605.14 / 3280 / 4119 | 36.79 / 143 / 523 | 44.47 / 172 / 575 | 28.54 / 106 / 501 |
| W-TG-L | rubble_1.7m | 1818.82 / 14380 / 31017 | 242.32 / 1812 / 3949 | 20.66 / 102 / 363 | 27.37 / 131 / 422 | 17.58 / 75 / 265 |

| fixture | view | V: eff (util) | T1: eff (util) | B: eff (util) | C: eff (util) | A: eff (util) | A / B eff | C / B eff |
|---|---|---|---|---|---|---|---|---|
| W-TG | grazing_1.7m | 1387.48 (0.965) | 207.06 (0.906) | 45.88 (0.640) | 54.23 (0.692) | 35.55 (0.614) | 0.775 | 1.182 |
| W-TG | down45_3m | 910.28 (0.979) | 157.37 (0.869) | 50.31 (0.689) | 54.40 (0.712) | 44.34 (0.648) | 0.881 | 1.081 |
| W-TG | aerial_25m | 1515.13 (0.969) | 224.60 (0.904) | 51.59 (0.604) | 57.11 (0.640) | 40.91 (0.577) | 0.793 | 1.107 |
| W-TG | rubble_1.7m | 892.68 (0.956) | 133.04 (0.914) | 26.62 (0.744) | 32.45 (0.784) | 23.21 (0.720) | 0.872 | 1.219 |
| W-RUB-M1 | site_grazing_20m | 1301.08 (0.976) | 201.68 (0.909) | 52.67 (0.655) | 60.72 (0.699) | 40.15 (0.632) | 0.762 | 1.153 |
| W-RUB-M1 | site_aerial_25m | 1572.97 (0.986) | 234.78 (0.919) | 53.81 (0.588) | 57.39 (0.613) | 43.49 (0.563) | 0.808 | 1.066 |
| W-RUB-M1 | near_site_look_away | 386.51 (0.974) | 74.85 (0.913) | 37.72 (0.806) | 39.22 (0.813) | 30.92 (0.790) | 0.820 | 1.040 |
| W-RUB-M1 | far_from_site | 1089.11 (0.965) | 165.72 (0.910) | 46.47 (0.699) | 52.81 (0.732) | 33.87 (0.663) | 0.729 | 1.137 |
| W-CITY | street_1.7m | 2341.53 (0.978) | 300.61 (0.968) | 16.06 (0.733) | 27.92 (0.837) | 9.00 (0.707) | 0.560 | 1.739 |
| W-CITY | aerial_23m | 4497.59 (0.970) | 574.03 (0.961) | 27.48 (0.609) | 35.70 (0.684) | 17.64 (0.593) | 0.642 | 1.299 |
| W-CITY | long_street_1.7m | 1709.93 (0.953) | 225.48 (0.937) | 21.85 (0.722) | 29.30 (0.784) | 13.16 (0.693) | 0.602 | 1.340 |
| W-CITY | window_1.7m | 490.89 (0.900) | 66.28 (0.887) | 13.88 (0.830) | 15.37 (0.833) | 7.23 (0.794) | 0.521 | 1.107 |
| W-TG-L | grazing_1.7m | 3178.42 (0.953) | 432.26 (0.924) | 49.28 (0.642) | 60.07 (0.699) | 38.52 (0.619) | 0.782 | 1.219 |
| W-TG-L | down45_3m | 910.28 (0.979) | 157.37 (0.869) | 50.31 (0.689) | 54.40 (0.712) | 44.34 (0.648) | 0.881 | 1.081 |
| W-TG-L | aerial_25m | 4823.99 (0.965) | 650.43 (0.930) | 67.95 (0.541) | 76.04 (0.585) | 54.16 (0.527) | 0.797 | 1.119 |
| W-TG-L | rubble_1.7m | 1935.47 (0.940) | 263.39 (0.920) | 27.65 (0.747) | 34.70 (0.789) | 24.25 (0.725) | 0.877 | 1.255 |

### Table 2: sun rays

| fixture | view | sun rays cast / pixels | T1: mean all lanes / mean cast / p99 cast / max | B: mean all lanes / mean cast / p99 cast / max | C: mean all lanes / mean cast / p99 cast / max | A: mean all lanes / mean cast / p99 cast / max |
|---|---|---|---|---|---|---|
| W-TG | grazing_1.7m | 304,064 / 522,240 | 12.30 / 21.13 / 97 / 241 | 4.50 / 7.73 / 31 / 200 | 4.85 / 8.33 / 34 / 201 | 4.17 / 7.15 / 26 / 159 |
| W-TG | down45_3m | 522,240 / 522,240 | 31.05 / 31.05 / 105 / 384 | 10.00 / 10.00 / 36 / 272 | 10.97 / 10.97 / 39 / 272 | 8.96 / 8.96 / 32 / 233 |
| W-TG | aerial_25m | 388,777 / 522,240 | 10.37 / 13.93 / 102 / 303 | 5.97 / 8.02 / 50 / 260 | 6.20 / 8.33 / 51 / 262 | 5.30 / 7.12 / 39 / 189 |
| W-TG | rubble_1.7m | 373,104 / 522,240 | 9.38 / 13.14 / 97 / 223 | 4.89 / 6.85 / 32 / 150 | 5.10 / 7.14 / 34 / 151 | 4.85 / 6.79 / 29 / 146 |
| W-RUB-M1 | site_grazing_20m | 297,979 / 522,240 | 15.97 / 27.99 / 106 / 359 | 5.16 / 9.05 / 35 / 240 | 5.59 / 9.80 / 38 / 242 | 4.47 / 7.83 / 29 / 207 |
| W-RUB-M1 | site_aerial_25m | 425,062 / 522,240 | 16.54 / 20.33 / 108 / 260 | 6.53 / 8.02 / 37 / 181 | 6.94 / 8.53 / 40 / 182 | 5.81 / 7.14 / 29 / 156 |
| W-RUB-M1 | near_site_look_away | 413,127 / 522,240 | 9.54 / 12.06 / 136 / 215 | 7.60 / 9.61 / 81 / 190 | 7.73 / 9.77 / 82 / 191 | 6.83 / 8.64 / 64 / 145 |
| W-RUB-M1 | far_from_site | 289,363 / 522,240 | 12.79 / 23.08 / 105 / 236 | 5.50 / 9.93 / 49 / 163 | 5.85 / 10.56 / 51 / 166 | 4.70 / 8.49 / 38 / 126 |
| W-CITY | street_1.7m | 328,156 / 522,240 | 122.19 / 194.45 / 221 / 244 | 3.00 / 4.78 / 22 / 47 | 6.00 / 9.54 / 26 / 51 | 1.72 / 2.74 / 17 / 39 |
| W-CITY | aerial_23m | 482,458 / 522,240 | 105.33 / 114.02 / 222 / 248 | 5.49 / 5.94 / 31 / 75 | 7.95 / 8.60 / 36 / 78 | 3.49 / 3.78 / 22 / 60 |
| W-CITY | long_street_1.7m | 427,079 / 522,240 | 109.51 / 133.91 / 221 / 248 | 3.77 / 4.61 / 21 / 55 | 6.58 / 8.04 / 27 / 65 | 2.27 / 2.78 / 15 / 44 |
| W-CITY | window_1.7m | 507,221 / 522,240 | 8.04 / 8.28 / 210 / 246 | 3.75 / 3.86 / 27 / 57 | 3.86 / 3.97 / 28 / 58 | 2.83 / 2.92 / 17 / 40 |
| W-TG-L | grazing_1.7m | 311,774 / 522,240 | 26.43 / 44.27 / 209 / 353 | 4.68 / 7.83 / 32 / 200 | 5.19 / 8.69 / 36 / 204 | 4.34 / 7.28 / 27 / 159 |
| W-TG-L | down45_3m | 522,240 / 522,240 | 71.47 / 71.47 / 217 / 496 | 10.16 / 10.16 / 37 / 272 | 11.66 / 11.66 / 41 / 275 | 9.19 / 9.19 / 32 / 233 |
| W-TG-L | aerial_25m | 403,305 / 522,240 | 24.89 / 32.23 / 215 / 458 | 6.03 / 7.81 / 42 / 264 | 6.48 / 8.39 / 45 / 267 | 5.44 / 7.04 / 33 / 213 |
| W-TG-L | rubble_1.7m | 373,789 / 522,240 | 17.53 / 24.50 / 209 / 335 | 4.95 / 6.91 / 32 / 150 | 5.26 / 7.34 / 36 / 154 | 4.91 / 6.87 / 30 / 146 |

| fixture | view | V: eff (util) | T1: eff (util) | B: eff (util) | C: eff (util) | A: eff (util) | A / B eff | C / B eff |
|---|---|---|---|---|---|---|---|---|
| W-TG | grazing_1.7m | 263.96 (0.271) | 43.71 (0.281) | 13.20 (0.341) | 14.47 (0.335) | 11.62 (0.358) | 0.880 | 1.096 |
| W-TG | down45_3m | 507.03 (0.367) | 86.03 (0.361) | 26.69 (0.375) | 29.19 (0.376) | 23.24 (0.386) | 0.871 | 1.093 |
| W-TG | aerial_25m | 349.36 (0.147) | 64.40 (0.161) | 28.62 (0.209) | 30.17 (0.206) | 22.68 (0.234) | 0.793 | 1.054 |
| W-TG | rubble_1.7m | 135.75 (0.310) | 26.77 (0.351) | 10.62 (0.461) | 11.24 (0.454) | 10.33 (0.469) | 0.972 | 1.058 |
| W-RUB-M1 | site_grazing_20m | 334.35 (0.298) | 52.21 (0.306) | 14.37 (0.359) | 15.80 (0.354) | 11.88 (0.376) | 0.827 | 1.100 |
| W-RUB-M1 | site_aerial_25m | 501.61 (0.193) | 80.63 (0.205) | 24.62 (0.265) | 26.71 (0.260) | 19.92 (0.292) | 0.809 | 1.085 |
| W-RUB-M1 | near_site_look_away | 126.95 (0.258) | 32.47 (0.294) | 21.98 (0.346) | 22.49 (0.344) | 18.56 (0.368) | 0.844 | 1.023 |
| W-RUB-M1 | far_from_site | 270.64 (0.270) | 45.42 (0.282) | 16.77 (0.328) | 18.06 (0.324) | 13.45 (0.350) | 0.802 | 1.077 |
| W-CITY | street_1.7m | 1002.55 (0.971) | 126.49 (0.966) | 4.00 (0.750) | 7.06 (0.849) | 2.47 (0.696) | 0.617 | 1.763 |
| W-CITY | aerial_23m | 1027.33 (0.805) | 134.16 (0.785) | 12.21 (0.450) | 15.53 (0.512) | 7.85 (0.445) | 0.643 | 1.272 |
| W-CITY | long_street_1.7m | 955.48 (0.908) | 121.80 (0.899) | 5.62 (0.671) | 8.80 (0.748) | 3.49 (0.650) | 0.622 | 1.566 |
| W-CITY | window_1.7m | 66.30 (0.716) | 10.90 (0.738) | 4.78 (0.784) | 4.96 (0.778) | 3.49 (0.812) | 0.730 | 1.038 |
| W-TG-L | grazing_1.7m | 695.45 (0.265) | 97.99 (0.270) | 13.94 (0.335) | 15.84 (0.327) | 12.29 (0.354) | 0.881 | 1.136 |
| W-TG-L | down45_3m | 1341.82 (0.380) | 190.36 (0.375) | 27.14 (0.374) | 30.93 (0.377) | 23.87 (0.385) | 0.880 | 1.140 |
| W-TG-L | aerial_25m | 1025.76 (0.162) | 147.81 (0.168) | 26.42 (0.228) | 29.13 (0.222) | 21.45 (0.254) | 0.812 | 1.103 |
| W-TG-L | rubble_1.7m | 360.65 (0.297) | 54.92 (0.319) | 10.78 (0.459) | 11.79 (0.446) | 10.50 (0.468) | 0.975 | 1.094 |

### Table 3: pooled over each fixture's four views (2,088,960 lanes), with the O1 proxy threshold

"A's proxy threshold" is the largest ratio of A's to B's instructions per step at which ADR 0008's
proxy (A's steps × instructions ≤ 0.85 × B's) would hold for that ray kind and fixture: IPS_A /
IPS_B ≤ 0.85 · eff_B / eff_A. B-ISA (M3) measures the instructions per step.

| fixture | rays | mode | primary mean / p99 / max | primary eff (util) | sun eff (util) | primary eff / B | sun eff / B | A's proxy threshold: IPS_A / IPS_B <= |
|---|---|---|---|---|---|---|---|---|
| W-TG | 2,088,960 | V | 1137.80 / 5407 / 7772 | 1176.39 (0.967) | 314.03 (0.279) | 26.982 | 15.872 | - |
| W-TG | 2,088,960 | T1 | 162.22 / 690 / 1287 | 180.52 (0.899) | 55.23 (0.286) | 4.140 | 2.791 | - |
| W-TG | 2,088,960 | B | 28.75 / 116 / 614 | 43.60 (0.659) | 19.78 (0.320) | 1.000 | 1.000 | - |
| W-TG | 2,088,960 | C | 34.56 / 130 / 643 | 49.55 (0.698) | 21.27 (0.319) | 1.136 | 1.075 | - |
| W-TG | 2,088,960 | A | 22.72 / 86 / 517 | 36.00 (0.631) | 16.97 (0.343) | 0.826 | 0.858 | 1.029 (primary), 0.991 (sun) |
| W-RUB-M1 | 2,088,960 | V | 1062.34 / 3818 / 7214 | 1087.42 (0.977) | 308.39 (0.245) | 22.813 | 15.870 | - |
| W-RUB-M1 | 2,088,960 | T1 | 154.58 / 486 / 1222 | 169.26 (0.913) | 52.68 (0.260) | 3.551 | 2.711 | - |
| W-RUB-M1 | 2,088,960 | B | 32.25 / 122 / 740 | 47.67 (0.676) | 19.43 (0.319) | 1.000 | 1.000 | - |
| W-RUB-M1 | 2,088,960 | C | 37.03 / 128 / 749 | 52.53 (0.705) | 20.76 (0.314) | 1.102 | 1.069 | - |
| W-RUB-M1 | 2,088,960 | A | 24.18 / 88 / 684 | 37.11 (0.652) | 15.95 (0.342) | 0.778 | 0.821 | 1.092 (primary), 1.036 (sun) |
| W-CITY | 2,088,960 | V | 2180.63 / 12571 / 18465 | 2259.98 (0.965) | 762.91 (0.890) | 114.038 | 114.692 | - |
| W-CITY | 2,088,960 | T1 | 278.20 / 1573 / 2352 | 291.60 (0.954) | 98.34 (0.877) | 14.714 | 14.784 | - |
| W-CITY | 2,088,960 | B | 13.95 / 117 / 851 | 19.82 (0.704) | 6.65 (0.602) | 1.000 | 1.000 | - |
| W-CITY | 2,088,960 | C | 20.89 / 128 / 900 | 27.07 (0.772) | 9.09 (0.671) | 1.366 | 1.366 | - |
| W-CITY | 2,088,960 | A | 7.92 / 79 / 621 | 11.76 (0.673) | 4.33 (0.596) | 0.593 | 0.650 | 1.433 (primary), 1.307 (sun) |
| W-TG-L | 2,088,960 | V | 2598.68 / 21294 / 32703 | 2712.04 (0.958) | 855.92 (0.282) | 55.579 | 43.738 | - |
| W-TG-L | 2,088,960 | T1 | 345.89 / 2676 / 4119 | 375.86 (0.920) | 122.77 (0.286) | 7.703 | 6.274 | - |
| W-TG-L | 2,088,960 | B | 30.94 / 127 / 640 | 48.80 (0.634) | 19.57 (0.330) | 1.000 | 1.000 | - |
| W-TG-L | 2,088,960 | C | 38.14 / 152 / 674 | 56.30 (0.677) | 21.92 (0.326) | 1.154 | 1.120 | - |
| W-TG-L | 2,088,960 | A | 24.67 / 93 / 517 | 40.32 (0.612) | 17.03 (0.351) | 0.826 | 0.870 | 1.029 (primary), 0.977 (sun) |

### Table 4: adversarial set (10,000 rays, `t_max = +∞`)

| fixture | mode | rays (invalid) | steps mean / p99 / max | eff (util), waves of 32 consecutive |
|---|---|---|---|---|
| W-TG | V | 10,000 (0) | 89167.42 / 3471150 / 16781543 | 2438121.57 (0.037) |
| W-TG | T1 | 10,000 (0) | 70.62 / 574 / 1036 | 513.61 (0.137) |
| W-TG | B | 10,000 (0) | 10.54 / 91 / 560 | 84.61 (0.125) |
| W-TG | C | 10,000 (0) | 12.87 / 102 / 560 | 92.21 (0.140) |
| W-TG | A | 10,000 (0) | 8.05 / 62 / 455 | 59.11 (0.136) |
| W-RUB-M1 | V | 10,000 (0) | 89163.25 / 3471150 / 16781543 | 2438117.82 (0.037) |
| W-RUB-M1 | T1 | 10,000 (0) | 69.99 / 571 / 1036 | 511.93 (0.137) |
| W-RUB-M1 | B | 10,000 (0) | 10.32 / 90 / 525 | 81.25 (0.127) |
| W-RUB-M1 | C | 10,000 (0) | 12.66 / 100 / 525 | 89.19 (0.142) |
| W-RUB-M1 | A | 10,000 (0) | 7.95 / 61 / 459 | 57.58 (0.138) |
| W-CITY | V | 10,000 (0) | 90735.49 / 3480917 / 16788149 | 2445321.37 (0.037) |
| W-CITY | T1 | 10,000 (0) | 246.09 / 1632 / 6842 | 1469.35 (0.167) |
| W-CITY | B | 10,000 (0) | 9.24 / 88 / 4955 | 122.17 (0.076) |
| W-CITY | C | 10,000 (0) | 14.74 / 139 / 4962 | 151.99 (0.097) |
| W-CITY | A | 10,000 (0) | 5.79 / 38 / 3899 | 69.02 (0.084) |
| W-TG-L | V | 10,000 (0) | 91496.61 / 3490390 / 16794988 | 2451850.78 (0.037) |
| W-TG-L | T1 | 10,000 (0) | 327.86 / 2656 / 4095 | 2318.56 (0.141) |
| W-TG-L | B | 10,000 (0) | 13.74 / 97 / 606 | 91.97 (0.149) |
| W-TG-L | C | 10,000 (0) | 19.24 / 135 / 606 | 124.36 (0.155) |
| W-TG-L | A | 10,000 (0) | 11.13 / 66 / 727 | 67.69 (0.164) |

### Table 5: DS5-style repair work per blast

| fixture | blasts applied / skipped | voxels removed | A repair == rebuild (sectors, bricks compared; mismatches) | verdict |
|---|---|---|---|---|
| W-TG | 593 / 7 | 67,642,807 | 262,144, 142,937; 0, 0 | pass |
| W-RUB-M1 | 593 / 7 | 67,421,236 | 262,144, 143,146; 0, 0 | pass |
| W-CITY | 497 / 103 | 53,939,061 | 3,276,800, 178,570; 0, 0 | pass |
| W-TG-L | 596 / 4 | 77,536,981 | 8,388,608, 135,845; 0, 0 | pass |

| fixture | mode | counter (per blast) | sum | mean | p99 | max |
|---|---|---|---|---|---|---|
| W-TG | B | ops | 593 | 1.00 | 1 | 1 |
| W-TG | B | chunk_ops | 6,423 | 10.83 | 18 | 27 |
| W-TG | B | voxels_tested | 134,120,991 | 226173.68 | 396,179 | 398,176 |
| W-TG | B | bricks_materialized | 470,599 | 793.59 | 1,128 | 1,186 |
| W-TG | B | bricks_encoded | 266,839 | 449.98 | 606 | 672 |
| W-TG | B | aadf_slab_tests | 8,044,287 | 13565.41 | 306,269 | 314,658 |
| W-TG | B | aadf_entries_recomputed | 116,031 | 195.67 | 4,346 | 4,475 |
| W-TG | B | sat_cells_updated | 145,297 | 245.02 | 6,630 | 7,600 |
| W-TG | A | sectors_became_empty | 975 | 1.64 | 5 | 6 |
| W-TG | A | sectors_became_nonempty | 0 | 0.00 | 0 | 0 |
| W-TG | A | sector_sat_cells | 24,533,176 | 41371.29 | 76,076 | 86,268 |
| W-TG | A | sector_entries | 19,936,108 | 33619.07 | 41,317 | 42,031 |
| W-TG | A | sector_slab_tests | 2,547,813,169 | 4296480.89 | 5,443,911 | 5,498,553 |
| W-TG | A | bricks_became_empty | 139,896 | 235.91 | 328 | 358 |
| W-TG | A | bricks_became_nonempty | 0 | 0.00 | 0 | 0 |
| W-TG | A | brick_sat_cells | 25,948,208 | 43757.52 | 63,888 | 73,205 |
| W-TG | A | brick_entries | 401,687 | 677.38 | 1,063 | 1,187 |
| W-TG | A | brick_slab_tests | 8,462,358 | 14270.42 | 22,390 | 24,692 |
| W-TG | A | cell_masks | 126,943 | 214.07 | 328 | 336 |
| W-TG | A | cell_mask_rank_rewrites | 995,360 | 1678.52 | 3,416 | 3,625 |
| W-RUB-M1 | B | ops | 593 | 1.00 | 1 | 1 |
| W-RUB-M1 | B | chunk_ops | 6,419 | 10.82 | 18 | 27 |
| W-RUB-M1 | B | voxels_tested | 133,612,536 | 225316.25 | 396,567 | 398,176 |
| W-RUB-M1 | B | bricks_materialized | 470,126 | 792.79 | 1,117 | 1,186 |
| W-RUB-M1 | B | bricks_encoded | 266,744 | 449.82 | 606 | 672 |
| W-RUB-M1 | B | aadf_slab_tests | 7,634,469 | 12874.32 | 300,716 | 307,617 |
| W-RUB-M1 | B | aadf_entries_recomputed | 111,372 | 187.81 | 4,320 | 4,474 |
| W-RUB-M1 | B | sat_cells_updated | 138,267 | 233.17 | 6,612 | 7,600 |
| W-RUB-M1 | A | sectors_became_empty | 969 | 1.63 | 5 | 7 |
| W-RUB-M1 | A | sectors_became_nonempty | 0 | 0.00 | 0 | 0 |
| W-RUB-M1 | A | sector_sat_cells | 24,350,458 | 41063.17 | 72,960 | 84,000 |
| W-RUB-M1 | A | sector_entries | 19,744,141 | 33295.35 | 40,949 | 41,705 |
| W-RUB-M1 | A | sector_slab_tests | 2,459,812,624 | 4148082.00 | 5,234,908 | 5,306,568 |
| W-RUB-M1 | A | bricks_became_empty | 139,979 | 236.05 | 328 | 358 |
| W-RUB-M1 | A | bricks_became_nonempty | 0 | 0.00 | 0 | 0 |
| W-RUB-M1 | A | brick_sat_cells | 25,989,832 | 43827.71 | 65,219 | 73,205 |
| W-RUB-M1 | A | brick_entries | 402,513 | 678.77 | 1,063 | 1,187 |
| W-RUB-M1 | A | brick_slab_tests | 8,478,130 | 14297.02 | 22,390 | 24,692 |
| W-RUB-M1 | A | cell_masks | 126,765 | 213.77 | 327 | 332 |
| W-RUB-M1 | A | cell_mask_rank_rewrites | 993,063 | 1674.64 | 3,350 | 3,625 |
| W-CITY | B | ops | 497 | 1.00 | 1 | 1 |
| W-CITY | B | chunk_ops | 4,567 | 9.19 | 18 | 18 |
| W-CITY | B | voxels_tested | 98,874,381 | 198942.42 | 353,487 | 366,626 |
| W-CITY | B | bricks_materialized | 299,033 | 601.68 | 993 | 1,095 |
| W-CITY | B | bricks_encoded | 176,989 | 356.11 | 574 | 585 |
| W-CITY | B | aadf_slab_tests | 32,312,114 | 65014.31 | 1,105,508 | 1,114,770 |
| W-CITY | B | aadf_entries_recomputed | 390,676 | 786.07 | 13,300 | 13,475 |
| W-CITY | B | sat_cells_updated | 2,791,350 | 5616.40 | 105,825 | 110,925 |
| W-CITY | A | sectors_became_empty | 582 | 1.17 | 4 | 6 |
| W-CITY | A | sectors_became_nonempty | 0 | 0.00 | 0 | 0 |
| W-CITY | A | sector_sat_cells | 276,410,726 | 556158.40 | 938,525 | 963,072 |
| W-CITY | A | sector_entries | 40,352,375 | 81191.90 | 118,883 | 119,964 |
| W-CITY | A | sector_slab_tests | 6,767,640,237 | 13616982.37 | 20,021,695 | 20,153,381 |
| W-CITY | A | bricks_became_empty | 92,627 | 186.37 | 300 | 303 |
| W-CITY | A | bricks_became_nonempty | 0 | 0.00 | 0 | 0 |
| W-CITY | A | brick_sat_cells | 14,990,448 | 30161.87 | 50,578 | 58,443 |
| W-CITY | A | brick_entries | 282,755 | 568.92 | 994 | 1,113 |
| W-CITY | A | brick_slab_tests | 5,855,830 | 11782.35 | 20,626 | 22,773 |
| W-CITY | A | cell_masks | 84,362 | 169.74 | 307 | 317 |
| W-CITY | A | cell_mask_rank_rewrites | 590,543 | 1188.22 | 2,416 | 2,509 |
| W-TG-L | B | ops | 596 | 1.00 | 1 | 1 |
| W-TG-L | B | chunk_ops | 6,624 | 11.11 | 27 | 27 |
| W-TG-L | B | voxels_tested | 152,396,174 | 255698.28 | 396,379 | 398,176 |
| W-TG-L | B | bricks_materialized | 475,731 | 798.21 | 1,124 | 1,155 |
| W-TG-L | B | bricks_encoded | 275,179 | 461.71 | 598 | 601 |
| W-TG-L | B | aadf_slab_tests | 24,492,754 | 41095.22 | 945,123 | 967,902 |
| W-TG-L | B | aadf_entries_recomputed | 315,703 | 529.70 | 12,155 | 12,511 |
| W-TG-L | B | sat_cells_updated | 5,383,868 | 9033.34 | 218,694 | 247,590 |
| W-TG-L | A | sectors_became_empty | 950 | 1.59 | 5 | 9 |
| W-TG-L | A | sectors_became_nonempty | 0 | 0.00 | 0 | 0 |
| W-TG-L | A | sector_sat_cells | 929,612,753 | 1559752.94 | 2,145,440 | 2,234,480 |
| W-TG-L | A | sector_entries | 52,264,526 | 87692.16 | 108,956 | 111,008 |
| W-TG-L | A | sector_slab_tests | 8,115,757,664 | 13617043.06 | 16,887,681 | 17,175,961 |
| W-TG-L | A | bricks_became_empty | 141,111 | 236.76 | 304 | 319 |
| W-TG-L | A | bricks_became_nonempty | 0 | 0.00 | 0 | 0 |
| W-TG-L | A | brick_sat_cells | 24,706,627 | 41454.07 | 63,888 | 75,867 |
| W-TG-L | A | brick_entries | 391,983 | 657.69 | 1,076 | 1,188 |
| W-TG-L | A | brick_slab_tests | 8,247,303 | 13837.76 | 22,386 | 24,976 |
| W-TG-L | A | cell_masks | 134,068 | 224.95 | 329 | 337 |
| W-TG-L | A | cell_mask_rank_rewrites | 987,477 | 1656.84 | 3,293 | 3,503 |

### Table 6: cross-check with the prototypes (same grouping)

W-RUB-M1 is SYNTHESIS §2.1's W1 (the same generator; SYNTHESIS's A column is A steady, `S_rebuilt`).
W-TG is report 02 §4.2's W0; report 02 printed util to two decimals and computed its eff from the
rounded util, hence its eff column.

| W-RUB-M1 view | rays | SYNTHESIS §2.1 A / B / C | here A / B / C | largest |here − SYN| |
|---|---|---|---|---|
| site_grazing_20m | primary | 40.1 / 52.7 / 60.7 | 40.15 / 52.67 / 60.72 | 0.047 |
| site_aerial_25m | primary | 43.5 / 53.8 / 57.4 | 43.49 / 53.81 / 57.39 | 0.013 |
| near_site_look_away | primary | 30.9 / 37.7 / 39.2 | 30.92 / 37.72 / 39.22 | 0.022 |
| far_from_site | primary | 33.9 / 46.5 / 52.8 | 33.87 / 46.47 / 52.81 | 0.034 |
| site_grazing_20m | sun | 11.9 / 14.4 / 15.8 | 11.88 / 14.37 / 15.80 | 0.035 |
| site_aerial_25m | sun | 19.9 / 24.6 / 26.7 | 19.92 / 24.62 / 26.71 | 0.023 |

| W-TG view | report 02 §4.2 T1: mean / util / eff | here T1: mean / util / eff |
|---|---|---|
| grazing_1.7m | 187.6 / 0.91 / 206 | 187.61 / 0.906 / 207.06 |
| down45_3m | 136.8 / 0.87 / 157 | 136.76 / 0.869 / 157.37 |
| aerial_25m | 202.9 / 0.9 / 225 | 202.94 / 0.904 / 224.60 |
| rubble_1.7m | 121.6 / 0.91 / 134 | 121.56 / 0.914 / 133.04 |

### Table 7: Valgrind instruction counts on synthetic:hills (context only, not B-ISA)

synthetic:hills is `benches/raycast.rs`'s 8 × 2 × 8-chunk height field with towers; on so small a
world B and C take the same steps, so their rows differ only by mode dispatch (2 instructions per
ray). The counts are x86-64 instructions of the scalar CPU twin. The auditor re-measured mode B with
run 2's binary (same commit; B-0007's "Run history") and got the same 358,512,946 instructions and
474,697 steps (`run2-audit-50225e6/icount-B-check.txt`); the other modes were not re-measured.

| mode | world | rays | steps | Ir (20,000-ray run minus 0-ray run) | Ir per ray | Ir per step |
|---|---|---|---|---|---|---|
| V | synthetic:hills | 20,000 | 4,730,249 | 1,232,586,666 | 61629.33 | 260.575 |
| T1 | synthetic:hills | 20,000 | 837,585 | 701,991,739 | 35099.59 | 838.114 |
| B | synthetic:hills | 20,000 | 474,697 | 358,512,946 | 17925.65 | 755.246 |
| C | synthetic:hills | 20,000 | 474,697 | 358,552,946 | 17927.65 | 755.33 |
| A | synthetic:hills | 20,000 | 303,143 | 228,782,865 | 11439.14 | 754.703 |

## Verdicts per criterion

| Criterion (source) | Verdict | Evidence |
|---|---|---|
| Steps are counted on correct traversals: every mode's primary and sun hits equal mode V's (harness consistency check) | pass on W-TG, W-RUB-M1, W-CITY and W-TG-L | `b_aadf_1_steps.json` verdicts: 0 mismatches |
| Steps per ray (mean, p99, max) and eff lane-steps, primary and sun, 960 × 544, 4 views per fixture, modes B, C, A (T1, V context) (ADR 0020 Follow-ups) | recorded | Tables 1–3 |
| Adversarial set, same statistics | recorded | Table 4 |
| ADR 0008 §2 proxy: A only if steps × instructions per step ≤ 0.85 × B | **not decided** (instructions per step are B-ISA, M3) | W-TG: A/B eff 0.826 (primary), 0.858 (sun), so IPS_A/IPS_B ≤ 1.029 / 0.991; W-RUB-M1: A/B eff 0.778 (primary), 0.821 (sun), so IPS_A/IPS_B ≤ 1.092 / 1.036; W-CITY: A/B eff 0.593 (primary), 0.650 (sun), so IPS_A/IPS_B ≤ 1.433 / 1.307; W-TG-L: A/B eff 0.826 (primary), 0.870 (sun), so IPS_A/IPS_B ≤ 1.029 / 0.977 (Table 3) |
| ADR 0008 §2 (2): under DS5, A's exact repair completes within ≤ 2 ticks while its work meter stays under cap | **not measured** (no timing; no cap for A's repair is defined in M1) | Counted work only (Table 5): A's repair equals `SectorAccel::build` after the storm (pass); per blast (mean) A does W-TG 4,310,751 slab tests and 85,129 SAT cell writes vs B's 13,565 and 245; W-RUB-M1 4,162,379 slab tests and 84,891 SAT cell writes vs B's 12,874 and 233; W-CITY 13,628,765 slab tests and 586,320 SAT cell writes vs B's 65,014 and 5,616; W-TG-L 13,630,881 slab tests and 1,601,207 SAT cell writes vs B's 41,095 and 9,033; time per unit not measured |
| B-AADF-1 core-ms (traversal and DS5 repair) | **not measured** | 1-minute load above 1.5 (ADR 0004 §5) |
| B-ISA instructions per step | moved to M3 | Valgrind x86-64 instruction counts of the CPU twin in Table 7 are context only |

## Not measured

- **B-ISA instructions per step** (GPU ISA on Polaris, M3) and therefore ADR 0008's proxy itself;
  Table 7's x86-64 counts of the CPU twin are not a substitute (different ISA, scalar code).
- **Core-ms** of traversal and of DS5 repair (B's upkeep and A's repair), and hence "repair ≤ 2
  ticks": the VM was loaded (load 1.64–5.84), and the harness's per-record wall and CPU times
  (context only) cover all modes together and the whole storm, so they could not give per-mode or
  per-repair core-ms even on an idle VM ("Read first").
- **A after a reset** ("A steady and reset", SYNTHESIS §3.2's B-AADF-1 row; SYNTHESIS §2.1 measured
  1.7–2.0× worse than masks until repaired): the harness measures A steady (side structures built
  for the world as it is) and A's exact repair, not traversal over stale or reset structures.
- **Steps after DS5**: the storm's world is not re-traced (the step tables are for the fixtures as
  built).
- **Wave64** (Polaris) grouping, other resolutions (c-skep §2.2), other seeds, camera paths
  (SC1–SC5), W-RUB with DS4 debris (M4) and W-LIT.
- **The "became non-empty" repair rules** under a real workload: DS5 only carves (unit tests cover
  them).

## What this decides and what it does not

- **Decides:** nothing about O1 yet. The step data are the CPU input that gate 4 asks for: with
  these numbers, A passes ADR 0008's proxy only if B-ISA finds A's instructions per step within the
  per-fixture bounds of Table 3; B stays the default until then (ADR 0008 §2: "Otherwise B stays").
  The bounds differ by content: W-TG 0.991; W-RUB-M1 1.036; W-CITY 1.307; W-TG-L 0.977 (the tighter
  of primary and sun). ADR 0008 notes that steps are only a CPU proxy ("an AADF step reads 4 B of
  distance data and has a longer exit computation, a mask step is a bit test"); A's and B's steps
  are different mixes of the two, so their per-step costs can differ either way, and only B-ISA can
  say by how much.
- **Repair:** A's exact repair is correct (equals a rebuild), and its counted work per 1 m blast is
  104–364 times B's AADF upkeep (slab tests and SAT cell writes, the same `Sat` operations in both);
  A's slab tests come almost all from the sector level (every Empty sector entry within ±31 sectors
  of a sector that became empty is regrown with cap 31), and its SAT writes from the sector SAT
  (rewritten from the lowest changed sector corner) and the bricks' local windows. ADR 0008 plans
  this repair "spread over ≤ 2 ticks". Whether that fits ≤ 2 ticks at 60 Hz needs core-ms of the
  repair alone, from a timed benchmark on an idle VM (this harness times only the whole storm) or
  the M3/M8 GPU and CPU timings, and a work-meter cap for A's repair, which M1 does not define; it is
  not decided here. A narrower repair rule could cost less; this record measures the rule as
  implemented.
- **Reproduces the prototypes:** on W-RUB-M1 the harness reproduces SYNTHESIS §2.1's A/B/C eff
  values (largest difference in Table 6), and on W-TG report 02 §4.2's T1 column, so the M1
  traversal code and the prototypes agree on these counters.
- **Does not decide:** GPU time (B2-INS, M8, finalises O1), wave64 costs, or anything on W-LIT.

## Raw data

`results/0007-0009-m1-stage-c/<fixture>/b_aadf_1_steps.json` (per view, per mode: primary and sun
step statistics over all lanes and over cast rays, wave costs, hit mismatches against V; pooled over
views; adversarial), `b_aadf_1_ds5_repair.json` (per blast counter statistics: sum, mean, p99, max;
the repair-vs-rebuild comparison) and `results/0007-0009-m1-stage-c/icount.json`.
