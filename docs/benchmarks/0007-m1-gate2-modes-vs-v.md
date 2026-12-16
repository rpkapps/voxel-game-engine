# B-0007: M1 gate 2: every traversal mode equals mode V on 2²⁰ rays per view (with B-ORACLE-1)

**Gate:** M1 exit gate (2) of SYNTHESIS §6, in the form ADR 0020 gives it (Follow-ups: "1024 × 1024
= 2²⁰ rays per view, every mode against mode V"; Verification, `vx-raycast`: "every mode equal to
mode V on 2²⁰ rays per view on every fixture, plus the adversarial set", and "mode V against the
guarded f64 oracle, with mismatches only on tied rays"). SYNTHESIS §6 words the gate against T1;
mode V is the reference since ADR 0020 §11, and T1 is one of the modes compared with it, so 0
mismatches against V also means 0 mismatches against T1. ADR 0005 Verification (2) and ADR 0008
Verification (B-ORACLE-1, M1 gate 2) cite the same gate. The workloads are the four M1 fixtures of
ADR 0020's Follow-ups: W-TG, W-RUB-M1 (W-RUB without the DS4 debris, ADR 0020's amendment of
SYNTHESIS §6 M1 gates 2 and 4), W-CITY and W-TG-L.

**Evidence class:** (a) counters only (ADR 0004 §1): per-ray equality of the hit (voxel, face and
the bits of `t`), mismatch, tie and invalid-ray counts. No timing is used for any conclusion.

**Verdict:** **Gate 2: pass** on all four fixtures. Modes T1, B, C and A return mode V's hit (voxel,
face and the bits of `t`) on every one of the 4 × 2²⁰ = 4,194,304 view rays per fixture and on the
100,000 adversarial casts per fixture (10,000 rays × 10 `t_max` values): 17,177,216 rays per mode in
all, 0 mismatches, 0 rays rejected by validation. **B-ORACLE-1, CPU part: pass.** Mode V against the
guarded f64 oracle has 0 mismatches on untied rays over the same 4,294,304 rays per fixture; the
mismatches it has are all on tied rays (W-TG 229, W-RUB-M1 186, W-CITY 380, W-TG-L 345), as
B-ORACLE-1 allows. Because every mode equals V ray for ray, every mode also has 0 untied mismatches
against the oracle on these rays. The lavapipe half of B-ORACLE-1 is M3.

**Date:** 2026-12-16. Record run (run 1): 08:17:09 to 09:29:28 UTC (all four fixtures; see "Run
history" for the stopped run 0).

**Machine:** the cloud dev container (AGENTS.md §3): Intel Xeon Processor @ 2.10 GHz,
family/model/stepping 6/207/2, 4 vCPUs (KVM; `systemd-detect-virt`: docker), flags incl. `popcnt
avx2 bmi2 fma avx512f avx512bw avx512vl`; L2 8 MiB (4 instances), L3 260 MiB (`lscpu`); 16,473,156
kB RAM (15.71 GiB); Linux 6.18.44-fc-v2641; glibc 2.39. Each record's `machine` field holds the same
description.

**Toolchain:** rustc 1.97.0 (2d8144b78 2026-07-07), LLVM 22.1.6, cargo 1.97.0 (c980f4866
2026-06-30); release profile, opt-level 3, target `x86_64-unknown-linux-gnu`, `target-cpu =
x86-64-v3` (`.cargo/config.toml`; every record's `toolchain.target_cpu`), linker clang with LLD.
Tables: Python 3.13.18.

**Git commit of the measured code:** `50225e67717c7e0165684d5bb46de7cdc99051fd`, `dirty: false` in
every record of run 1 (the dirty check ignores `docs/benchmarks/results`). That commit is the
reviewed harness (`139ab9f`) plus two harness fixes found while filing these records (Run history);
neither touches gate 2 or B-ORACLE-1. This document, the tables script and the raw results were
added in a later commit.

## Read first: the VM was loaded

Other agents' jobs shared the 4 vCPUs. The 1-minute load average was 1.64–5.84 at the start and end
of the run 1 records (table "Run environment"), above ADR 0004's idle limit of 1.5. This record uses
no timing: every result is a counter, and counters do not depend on load or on the worker count (the
harness README; `vx-jobs` returns block results in index order). The wall and CPU times in the raw
records are labelled "not measured" by the harness and are not results.

## Method

Program: example `m1_stage_c` of `vx-raycast` (`crates/vx-raycast/examples/m1_stage_c/`, metric
definitions in `tools/m1/README.md`), one process per fixture: it builds the fixture once with the
canonical seed 0 and runs every stage C measurement on it in one pass (gate 2 and B-ORACLE-1 first,
interleaved).

- **View rays.** Each fixture's four views (`vx-fixtures` `views`; eyes, yaws and pitches in the
  fixture README and in every record's `world.views`). Per view a `PinholeCamera` of 1024 × 1024 =
  2²⁰ pixels with a 90° × 90° field of view at the view's eye, yaw and pitch (the 960 × 544 images
  of B-AADF-1 have a 90° horizontal field of view, so this frustum contains theirs), `t_max = +∞`;
  directions are normalised in f64 and rounded to f32 with |d| ≤ 1, so every ray is valid. 4 × 2²⁰ =
  4,194,304 view rays per fixture.
- **Adversarial rays.** `vx_raycast::adversarial_rays(extent, 0x5EED0007, 10000)`: 10,000 rays,
  1,000 of each of the 10 classes of ADR 0002 §5 and ADR 0020 Verification (integer and half-integer
  origins, axis-aligned and 45° directions, ±0.0 and ±subnormal components, components below 1e-8,
  `frac` near 1, origins on chunk, brick and extent boundaries, origins outside the extent up to 2²³
  voxels away), each cast with every value of `ADVERSARIAL_T_MAX`: 0, −0.0, the smallest subnormal,
  0.5, 1, 7.5, 64, 1500, `f32::MAX` and +∞. 100,000 casts per fixture and mode.
- **Equality.** Per ray, modes T1, B, C and A against mode V (the canonical one-voxel-per-step
  sequence, ADR 0020 §11): both miss, or the same hit voxel, face and bits of `t` (`VoxelHit`'s
  equality). C's and A's side structures are built once per world (`Tracer::new`).
- **Gate 2 verdict** (`gate2::gate2_verdict`, the harness README): pass only with 0 mismatches over
  all rays, at least one view, ≥ 2²⁰ rays per view, the adversarial set at all 10 `t_max` values
  with ≥ 10 rays, every mode compared and no ray rejected by validation. Unit tests plant a wrong
  hit and every one-field fault (`t` one ulp off, `t`'s sign bit, face, voxel, hit → miss, miss →
  hit) in each mode at the first, a middle and the last block, and each fails the verdict.
- **B-ORACLE-1 (CPU part).** `compare_oracle_with`: mode V against the guarded f64 oracle (ADR 0020
  §11) on the same view rays and on the adversarial set at every `t_max`. A ray is tied when any
  decision up to the stopping one is within ε = 2⁻²⁰·max(|t|, 1). Verdict: 0 mismatches on untied
  rays.

### Commands (exact, from the worktree root)

```sh
git merge --no-edit worktree-wf_39789a75-357-2   # the stage C harness, fast-forward to 139ab9f
# commit 50225e6 (harness fixes, see Run history); tree clean
mkdir -p /tmp/claude-0/s/285910156668/scratchpad/locks
STAGE_C_LOCK=/tmp/claude-0/s/285910156668/scratchpad/locks/big-fixture.lock CARGO_BUILD_JOBS=2 \
  tools/m1/stage-c.sh docs/benchmarks/results/0007-0009-m1-stage-c --icount
# the driver runs: cargo build --release -p vx-raycast --example m1_stage_c, then per fixture
#   target/release/examples/m1_stage_c --world <W-TG|W-RUB-M1|W-CITY|W-TG-L> --out <absolute OUT>
# (W-CITY and W-TG-L under flock "$STAGE_C_LOCK"; each record's "command" holds its line)
# tables (every table below is this script's verbatim output):
python3 tools/m1/stage-c-tables.py docs/benchmarks/results/0007-0009-m1-stage-c <section>
```

The sections used here are `gate2`, `adversarial`, `oracle` and `env`.

## Results

### Table 1: view rays (2²⁰ per view), mismatches against mode V

Mean steps per ray are context (the 90° × 90° frustum; B-0008 reports the B-AADF-1 statistics).

| fixture | view | rays | invalid | hits (V) | mismatches T1 / B / C / A | mean steps V / T1 / B / C / A (context) |
|---|---|---|---|---|---|---|
| W-TG | grazing_1.7m | 1,048,576 | 0 | 573,151 | 0 / 0 / 0 / 0 | 980.64 / 140.27 / 25.82 / 31.46 / 18.99 |
| W-TG | down45_3m | 1,048,576 | 0 | 937,939 | 0 / 0 / 0 / 0 | 1282.91 / 184.37 / 33.05 / 38.56 / 27.14 |
| W-TG | aerial_25m | 1,048,576 | 0 | 669,534 | 0 / 0 / 0 / 0 | 974.83 / 137.39 / 24.50 / 27.79 / 18.97 |
| W-TG | rubble_1.7m | 1,048,576 | 0 | 651,710 | 0 / 0 / 0 / 0 | 733.20 / 106.21 / 18.60 / 22.87 / 15.95 |
| W-RUB-M1 | site_grazing_20m | 1,048,576 | 0 | 566,219 | 0 / 0 / 0 / 0 | 970.86 / 141.24 / 27.38 / 33.16 / 20.39 |
| W-RUB-M1 | site_aerial_25m | 1,048,576 | 0 | 710,852 | 0 / 0 / 0 / 0 | 1040.02 / 146.51 / 24.17 / 26.35 / 18.99 |
| W-RUB-M1 | near_site_look_away | 1,048,576 | 0 | 737,342 | 0 / 0 / 0 / 0 | 396.13 / 68.99 / 27.96 / 29.50 / 22.43 |
| W-RUB-M1 | far_from_site | 1,048,576 | 0 | 556,424 | 0 / 0 / 0 / 0 | 821.97 / 119.89 / 28.16 / 32.67 / 19.74 |
| W-CITY | street_1.7m | 1,048,576 | 0 | 600,576 | 0 / 0 / 0 / 0 | 1891.63 / 240.01 / 8.60 / 16.95 / 4.72 |
| W-CITY | aerial_23m | 1,048,576 | 0 | 776,120 | 0 / 0 / 0 / 0 | 3034.14 / 384.03 / 12.41 / 17.14 / 8.13 |
| W-CITY | long_street_1.7m | 1,048,576 | 0 | 736,547 | 0 / 0 / 0 / 0 | 1510.92 / 193.39 / 10.25 / 15.61 / 6.23 |
| W-CITY | window_1.7m | 1,048,576 | 0 | 1,009,924 | 0 / 0 / 0 / 0 | 388.15 / 50.91 / 9.96 / 10.88 / 4.51 |
| W-TG-L | grazing_1.7m | 1,048,576 | 0 | 581,944 | 0 / 0 / 0 / 0 | 2298.10 / 305.27 / 27.42 / 34.56 / 20.43 |
| W-TG-L | down45_3m | 1,048,576 | 0 | 1,037,870 | 0 / 0 / 0 / 0 | 1850.08 / 259.31 / 39.69 / 47.80 / 31.96 |
| W-TG-L | aerial_25m | 1,048,576 | 0 | 686,063 | 0 / 0 / 0 / 0 | 2972.23 / 389.14 / 28.23 / 32.83 / 22.04 |
| W-TG-L | rubble_1.7m | 1,048,576 | 0 | 652,484 | 0 / 0 / 0 / 0 | 1680.97 / 224.69 / 19.38 / 24.75 / 16.74 |

| fixture | gate 2 verdict | mismatches | failed because | reduced because |
|---|---|---|---|---|
| W-TG | pass | 0 | - | - |
| W-RUB-M1 | pass | 0 | - | - |
| W-CITY | pass | 0 | - | - |
| W-TG-L | pass | 0 | - | - |

### Table 2: adversarial set (10,000 rays per `t_max`), mismatches against mode V

| fixture | t_max | rays | invalid | hits (V) | mismatches T1 / B / C / A |
|---|---|---|---|---|---|
| W-TG | 0e0 | 10,000 | 0 | 2,850 | 0 / 0 / 0 / 0 |
| W-TG | -0e0 | 10,000 | 0 | 2,850 | 0 / 0 / 0 / 0 |
| W-TG | 1e-45 | 10,000 | 0 | 2,850 | 0 / 0 / 0 / 0 |
| W-TG | 5e-1 | 10,000 | 0 | 2,869 | 0 / 0 / 0 / 0 |
| W-TG | 1e0 | 10,000 | 0 | 2,878 | 0 / 0 / 0 / 0 |
| W-TG | 7.5e0 | 10,000 | 0 | 3,030 | 0 / 0 / 0 / 0 |
| W-TG | 6.4e1 | 10,000 | 0 | 3,270 | 0 / 0 / 0 / 0 |
| W-TG | 1.5e3 | 10,000 | 0 | 4,932 | 0 / 0 / 0 / 0 |
| W-TG | 3.4028235e38 | 10,000 | 0 | 5,695 | 0 / 0 / 0 / 0 |
| W-TG | inf | 10,000 | 0 | 5,695 | 0 / 0 / 0 / 0 |
| W-RUB-M1 | 0e0 | 10,000 | 0 | 2,859 | 0 / 0 / 0 / 0 |
| W-RUB-M1 | -0e0 | 10,000 | 0 | 2,859 | 0 / 0 / 0 / 0 |
| W-RUB-M1 | 1e-45 | 10,000 | 0 | 2,859 | 0 / 0 / 0 / 0 |
| W-RUB-M1 | 5e-1 | 10,000 | 0 | 2,878 | 0 / 0 / 0 / 0 |
| W-RUB-M1 | 1e0 | 10,000 | 0 | 2,887 | 0 / 0 / 0 / 0 |
| W-RUB-M1 | 7.5e0 | 10,000 | 0 | 3,039 | 0 / 0 / 0 / 0 |
| W-RUB-M1 | 6.4e1 | 10,000 | 0 | 3,280 | 0 / 0 / 0 / 0 |
| W-RUB-M1 | 1.5e3 | 10,000 | 0 | 4,950 | 0 / 0 / 0 / 0 |
| W-RUB-M1 | 3.4028235e38 | 10,000 | 0 | 5,706 | 0 / 0 / 0 / 0 |
| W-RUB-M1 | inf | 10,000 | 0 | 5,706 | 0 / 0 / 0 / 0 |
| W-CITY | 0e0 | 10,000 | 0 | 666 | 0 / 0 / 0 / 0 |
| W-CITY | -0e0 | 10,000 | 0 | 666 | 0 / 0 / 0 / 0 |
| W-CITY | 1e-45 | 10,000 | 0 | 666 | 0 / 0 / 0 / 0 |
| W-CITY | 5e-1 | 10,000 | 0 | 677 | 0 / 0 / 0 / 0 |
| W-CITY | 1e0 | 10,000 | 0 | 682 | 0 / 0 / 0 / 0 |
| W-CITY | 7.5e0 | 10,000 | 0 | 743 | 0 / 0 / 0 / 0 |
| W-CITY | 6.4e1 | 10,000 | 0 | 950 | 0 / 0 / 0 / 0 |
| W-CITY | 1.5e3 | 10,000 | 0 | 3,074 | 0 / 0 / 0 / 0 |
| W-CITY | 3.4028235e38 | 10,000 | 0 | 4,090 | 0 / 0 / 0 / 0 |
| W-CITY | inf | 10,000 | 0 | 4,090 | 0 / 0 / 0 / 0 |
| W-TG-L | 0e0 | 10,000 | 0 | 1,489 | 0 / 0 / 0 / 0 |
| W-TG-L | -0e0 | 10,000 | 0 | 1,489 | 0 / 0 / 0 / 0 |
| W-TG-L | 1e-45 | 10,000 | 0 | 1,489 | 0 / 0 / 0 / 0 |
| W-TG-L | 5e-1 | 10,000 | 0 | 1,502 | 0 / 0 / 0 / 0 |
| W-TG-L | 1e0 | 10,000 | 0 | 1,516 | 0 / 0 / 0 / 0 |
| W-TG-L | 7.5e0 | 10,000 | 0 | 1,592 | 0 / 0 / 0 / 0 |
| W-TG-L | 6.4e1 | 10,000 | 0 | 1,730 | 0 / 0 / 0 / 0 |
| W-TG-L | 1.5e3 | 10,000 | 0 | 3,473 | 0 / 0 / 0 / 0 |
| W-TG-L | 3.4028235e38 | 10,000 | 0 | 4,561 | 0 / 0 / 0 / 0 |
| W-TG-L | inf | 10,000 | 0 | 4,561 | 0 / 0 / 0 / 0 |

### Table 3: B-ORACLE-1, mode V against the guarded f64 oracle

A ray is tied when any decision up to and including the one at which the oracle stops is within ε(t)
= 2⁻²⁰·max(|t|, 1) (`crates/vx-raycast/src/oracle.rs`). A tied mismatch may differ in voxel, face or
`t`, or be a hit against a miss: W-TG-L's down45_3m view and its adversarial set at `t_max` 7.5 each
have at least one (mode V's and the oracle's hit counts differ by one). At `t_max` = 1e-45 every ray
is tied, because the first `t_entry ≤ t_max` test (at t = 0) is within ε(0) = 2⁻²⁰.

| fixture | ray set | rays | invalid | hits V / oracle | tied rays | mismatches tied | mismatches untied |
|---|---|---|---|---|---|---|---|
| W-TG | grazing_1.7m | 1,048,576 | 0 | 573,151 / 573,151 | 214,753 | 3 | 0 |
| W-TG | down45_3m | 1,048,576 | 0 | 937,939 / 937,939 | 301,511 | 39 | 0 |
| W-TG | aerial_25m | 1,048,576 | 0 | 669,534 / 669,534 | 209,112 | 26 | 0 |
| W-TG | rubble_1.7m | 1,048,576 | 0 | 651,710 / 651,710 | 161,162 | 16 | 0 |
| W-TG | adversarial, t_max 0e0 | 10,000 | 0 | 2,850 / 2,850 | 2,211 | 0 | 0 |
| W-TG | adversarial, t_max -0e0 | 10,000 | 0 | 2,850 / 2,850 | 2,211 | 0 | 0 |
| W-TG | adversarial, t_max 1e-45 | 10,000 | 0 | 2,850 / 2,850 | 10,000 | 0 | 0 |
| W-TG | adversarial, t_max 5e-1 | 10,000 | 0 | 2,869 / 2,869 | 2,723 | 0 | 0 |
| W-TG | adversarial, t_max 1e0 | 10,000 | 0 | 2,878 / 2,878 | 2,716 | 0 | 0 |
| W-TG | adversarial, t_max 7.5e0 | 10,000 | 0 | 3,030 / 3,030 | 2,899 | 0 | 0 |
| W-TG | adversarial, t_max 6.4e1 | 10,000 | 0 | 3,270 / 3,270 | 2,756 | 5 | 0 |
| W-TG | adversarial, t_max 1.5e3 | 10,000 | 0 | 4,932 / 4,932 | 2,903 | 36 | 0 |
| W-TG | adversarial, t_max 3.4028235e38 | 10,000 | 0 | 5,695 / 5,695 | 2,935 | 52 | 0 |
| W-TG | adversarial, t_max inf | 10,000 | 0 | 5,695 / 5,695 | 2,935 | 52 | 0 |
| W-RUB-M1 | site_grazing_20m | 1,048,576 | 0 | 566,219 / 566,219 | 244,441 | 13 | 0 |
| W-RUB-M1 | site_aerial_25m | 1,048,576 | 0 | 710,852 / 710,852 | 257,514 | 17 | 0 |
| W-RUB-M1 | near_site_look_away | 1,048,576 | 0 | 737,342 / 737,342 | 68,249 | 1 | 0 |
| W-RUB-M1 | far_from_site | 1,048,576 | 0 | 556,424 / 556,424 | 178,737 | 10 | 0 |
| W-RUB-M1 | adversarial, t_max 0e0 | 10,000 | 0 | 2,859 / 2,859 | 2,204 | 0 | 0 |
| W-RUB-M1 | adversarial, t_max -0e0 | 10,000 | 0 | 2,859 / 2,859 | 2,204 | 0 | 0 |
| W-RUB-M1 | adversarial, t_max 1e-45 | 10,000 | 0 | 2,859 / 2,859 | 10,000 | 0 | 0 |
| W-RUB-M1 | adversarial, t_max 5e-1 | 10,000 | 0 | 2,878 / 2,878 | 2,716 | 0 | 0 |
| W-RUB-M1 | adversarial, t_max 1e0 | 10,000 | 0 | 2,887 / 2,887 | 2,708 | 0 | 0 |
| W-RUB-M1 | adversarial, t_max 7.5e0 | 10,000 | 0 | 3,039 / 3,039 | 2,892 | 0 | 0 |
| W-RUB-M1 | adversarial, t_max 6.4e1 | 10,000 | 0 | 3,280 / 3,280 | 2,748 | 5 | 0 |
| W-RUB-M1 | adversarial, t_max 1.5e3 | 10,000 | 0 | 4,950 / 4,950 | 2,894 | 36 | 0 |
| W-RUB-M1 | adversarial, t_max 3.4028235e38 | 10,000 | 0 | 5,706 / 5,706 | 2,928 | 52 | 0 |
| W-RUB-M1 | adversarial, t_max inf | 10,000 | 0 | 5,706 / 5,706 | 2,928 | 52 | 0 |
| W-CITY | street_1.7m | 1,048,576 | 0 | 600,576 / 600,576 | 582,903 | 22 | 0 |
| W-CITY | aerial_23m | 1,048,576 | 0 | 776,120 / 776,120 | 633,451 | 76 | 0 |
| W-CITY | long_street_1.7m | 1,048,576 | 0 | 736,547 / 736,547 | 389,415 | 11 | 0 |
| W-CITY | window_1.7m | 1,048,576 | 0 | 1,009,924 / 1,009,924 | 52,147 | 0 | 0 |
| W-CITY | adversarial, t_max 0e0 | 10,000 | 0 | 666 / 666 | 3,006 | 0 | 0 |
| W-CITY | adversarial, t_max -0e0 | 10,000 | 0 | 666 / 666 | 3,006 | 0 | 0 |
| W-CITY | adversarial, t_max 1e-45 | 10,000 | 0 | 666 / 666 | 10,000 | 0 | 0 |
| W-CITY | adversarial, t_max 5e-1 | 10,000 | 0 | 677 / 677 | 3,641 | 0 | 0 |
| W-CITY | adversarial, t_max 1e0 | 10,000 | 0 | 682 / 682 | 3,702 | 0 | 0 |
| W-CITY | adversarial, t_max 7.5e0 | 10,000 | 0 | 743 / 743 | 3,937 | 1 | 0 |
| W-CITY | adversarial, t_max 6.4e1 | 10,000 | 0 | 950 / 950 | 3,792 | 6 | 0 |
| W-CITY | adversarial, t_max 1.5e3 | 10,000 | 0 | 3,074 / 3,074 | 4,412 | 72 | 0 |
| W-CITY | adversarial, t_max 3.4028235e38 | 10,000 | 0 | 4,090 / 4,090 | 4,361 | 96 | 0 |
| W-CITY | adversarial, t_max inf | 10,000 | 0 | 4,090 / 4,090 | 4,361 | 96 | 0 |
| W-TG-L | grazing_1.7m | 1,048,576 | 0 | 581,944 / 581,944 | 464,131 | 5 | 0 |
| W-TG-L | down45_3m | 1,048,576 | 0 | 1,037,870 / 1,037,869 | 309,701 | 59 | 0 |
| W-TG-L | aerial_25m | 1,048,576 | 0 | 686,063 / 686,063 | 534,496 | 76 | 0 |
| W-TG-L | rubble_1.7m | 1,048,576 | 0 | 652,484 / 652,484 | 376,950 | 17 | 0 |
| W-TG-L | adversarial, t_max 0e0 | 10,000 | 0 | 1,489 / 1,489 | 2,701 | 0 | 0 |
| W-TG-L | adversarial, t_max -0e0 | 10,000 | 0 | 1,489 / 1,489 | 2,701 | 0 | 0 |
| W-TG-L | adversarial, t_max 1e-45 | 10,000 | 0 | 1,489 / 1,489 | 10,000 | 0 | 0 |
| W-TG-L | adversarial, t_max 5e-1 | 10,000 | 0 | 1,502 / 1,502 | 3,297 | 0 | 0 |
| W-TG-L | adversarial, t_max 1e0 | 10,000 | 0 | 1,516 / 1,516 | 3,336 | 0 | 0 |
| W-TG-L | adversarial, t_max 7.5e0 | 10,000 | 0 | 1,592 / 1,593 | 3,556 | 2 | 0 |
| W-TG-L | adversarial, t_max 6.4e1 | 10,000 | 0 | 1,730 / 1,730 | 3,419 | 5 | 0 |
| W-TG-L | adversarial, t_max 1.5e3 | 10,000 | 0 | 3,473 / 3,473 | 4,029 | 45 | 0 |
| W-TG-L | adversarial, t_max 3.4028235e38 | 10,000 | 0 | 4,561 / 4,561 | 4,035 | 68 | 0 |
| W-TG-L | adversarial, t_max inf | 10,000 | 0 | 4,561 / 4,561 | 4,035 | 68 | 0 |

| fixture | B-ORACLE-1 verdict | rays compared | mismatches tied | mismatches untied |
|---|---|---|---|---|
| W-TG | pass | 4,294,304 | 229 | 0 |
| W-RUB-M1 | pass | 4,294,304 | 186 | 0 |
| W-CITY | pass | 4,294,304 | 380 | 0 |
| W-TG-L | pass | 4,294,304 | 345 | 0 |

### Run environment

Timing status is "not measured" wherever the 1-minute load exceeded 1.5 at the start or the end of a
measurement (ADR 0004 §5); the wall and CPU seconds are the durations of one invocation on a shared
VM, kept as run context only. `gate2_modes` and `b_oracle_1` time the same interleaved pass.

| fixture | record | start (UTC) | end (UTC) | 1-min load start / end | steal ticks | timing status | wall s | CPU s | git commit | dirty |
|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | world | 2026-12-16T08:17:09Z | 2026-12-16T08:18:30Z | 1.64 / 2.05 | 180 | not measured | 80.9 | 119.4 | 50225e67717c | false |
| W-TG | tracer_build | 2026-12-16T08:18:30Z | 2026-12-16T08:18:32Z | 2.05 / 2.04 | 2 | not measured | 1.8 | 1.8 | 50225e67717c | false |
| W-TG | gate2_modes | 2026-12-16T08:18:32Z | 2026-12-16T08:22:02Z | 2.04 / 3.39 | 455 | not measured | 209.4 | 596.1 | 50225e67717c | false |
| W-TG | b_oracle_1 | 2026-12-16T08:18:32Z | 2026-12-16T08:22:02Z | 2.04 / 3.39 | 455 | not measured | 209.4 | 596.1 | 50225e67717c | false |
| W-TG | b_aadf_1_steps | 2026-12-16T08:22:02Z | 2026-12-16T08:23:04Z | 3.39 / 3.71 | 145 | not measured | 62.8 | 171.4 | 50225e67717c | false |
| W-TG | surface_pass | 2026-12-16T08:23:04Z | 2026-12-16T08:23:05Z | 3.71 / 3.71 | 2 | not measured | 0.5 | 1.2 | 50225e67717c | false |
| W-TG | b_rep_1 | 2026-12-16T08:23:05Z | 2026-12-16T08:23:05Z | 3.71 / 3.71 | 0 | not measured | 0.0 | 0.0 | 50225e67717c | false |
| W-TG | b_fmt_1 | 2026-12-16T08:23:05Z | 2026-12-16T08:23:57Z | 3.71 / 4.57 | 225 | not measured | 52.3 | 100.1 | 50225e67717c | false |
| W-TG | b_id_1 | 2026-12-16T08:23:57Z | 2026-12-16T08:24:26Z | 4.57 / 4.43 | 113 | not measured | 29.1 | 48.3 | 50225e67717c | false |
| W-TG | b_aadf_1_ds5_repair | 2026-12-16T08:24:26Z | 2026-12-16T08:25:02Z | 4.43 / 3.86 | 100 | not measured | 35.6 | 35.2 | 50225e67717c | false |
| W-RUB-M1 | world | 2026-12-16T08:25:02Z | 2026-12-16T08:26:29Z | 3.86 / 3.49 | 245 | not measured | 86.8 | 117.5 | 50225e67717c | false |
| W-RUB-M1 | tracer_build | 2026-12-16T08:26:29Z | 2026-12-16T08:26:30Z | 3.49 / 3.49 | 3 | not measured | 1.5 | 1.5 | 50225e67717c | false |
| W-RUB-M1 | gate2_modes | 2026-12-16T08:26:30Z | 2026-12-16T08:30:18Z | 3.49 / 4.25 | 899 | not measured | 228.1 | 471.1 | 50225e67717c | false |
| W-RUB-M1 | b_oracle_1 | 2026-12-16T08:26:30Z | 2026-12-16T08:30:18Z | 3.49 / 4.25 | 899 | not measured | 228.1 | 471.1 | 50225e67717c | false |
| W-RUB-M1 | b_aadf_1_steps | 2026-12-16T08:30:18Z | 2026-12-16T08:31:37Z | 4.25 / 5.43 | 260 | not measured | 78.6 | 157.6 | 50225e67717c | false |
| W-RUB-M1 | surface_pass | 2026-12-16T08:31:37Z | 2026-12-16T08:31:38Z | 5.43 / 5.43 | 6 | not measured | 1.2 | 1.4 | 50225e67717c | false |
| W-RUB-M1 | b_rep_1 | 2026-12-16T08:31:38Z | 2026-12-16T08:31:38Z | 5.43 / 5.43 | 0 | not measured | 0.0 | 0.0 | 50225e67717c | false |
| W-RUB-M1 | b_fmt_1 | 2026-12-16T08:31:38Z | 2026-12-16T08:32:37Z | 5.43 / 5.36 | 260 | not measured | 58.5 | 97.2 | 50225e67717c | false |
| W-RUB-M1 | b_id_1 | 2026-12-16T08:32:37Z | 2026-12-16T08:33:01Z | 5.36 / 4.91 | 88 | not measured | 24.6 | 46.0 | 50225e67717c | false |
| W-RUB-M1 | b_aadf_1_ds5_repair | 2026-12-16T08:33:01Z | 2026-12-16T08:33:34Z | 4.91 / 3.76 | 104 | not measured | 32.7 | 32.4 | 50225e67717c | false |
| W-CITY | world | 2026-12-16T08:33:34Z | 2026-12-16T08:38:20Z | 3.76 / 1.76 | 681 | not measured | 285.4 | 431.0 | 50225e67717c | false |
| W-CITY | tracer_build | 2026-12-16T08:38:20Z | 2026-12-16T08:38:29Z | 1.76 / 1.64 | 17 | not measured | 9.3 | 9.2 | 50225e67717c | false |
| W-CITY | gate2_modes | 2026-12-16T08:38:29Z | 2026-12-16T08:43:23Z | 1.64 / 2.84 | 844 | not measured | 294.0 | 840.7 | 50225e67717c | false |
| W-CITY | b_oracle_1 | 2026-12-16T08:38:29Z | 2026-12-16T08:43:23Z | 1.64 / 2.84 | 844 | not measured | 294.0 | 840.7 | 50225e67717c | false |
| W-CITY | b_aadf_1_steps | 2026-12-16T08:43:23Z | 2026-12-16T08:45:28Z | 2.84 / 3.75 | 234 | not measured | 124.7 | 350.9 | 50225e67717c | false |
| W-CITY | surface_pass | 2026-12-16T08:45:28Z | 2026-12-16T08:45:30Z | 3.75 / 3.75 | 2 | not measured | 1.8 | 4.5 | 50225e67717c | false |
| W-CITY | b_rep_1 | 2026-12-16T08:45:30Z | 2026-12-16T08:45:30Z | 3.75 / 3.75 | 0 | not measured | 0.0 | 0.0 | 50225e67717c | false |
| W-CITY | b_fmt_1 | 2026-12-16T08:45:30Z | 2026-12-16T08:45:59Z | 3.75 / 3.64 | 43 | not measured | 29.0 | 75.5 | 50225e67717c | false |
| W-CITY | b_id_1 | 2026-12-16T08:45:59Z | 2026-12-16T08:46:15Z | 3.64 / 3.57 | 35 | not measured | 16.7 | 35.5 | 50225e67717c | false |
| W-CITY | b_aadf_1_ds5_repair | 2026-12-16T08:46:15Z | 2026-12-16T08:47:59Z | 3.57 / 1.91 | 154 | not measured | 103.9 | 103.4 | 50225e67717c | false |
| W-TG-L | world | 2026-12-16T08:47:59Z | 2026-12-16T09:12:26Z | 1.91 / 2.3 | 3554 | not measured | 1466.6 | 1867.8 | 50225e67717c | false |
| W-TG-L | tracer_build | 2026-12-16T09:12:26Z | 2026-12-16T09:12:55Z | 2.3 / 2.18 | 58 | not measured | 29.3 | 29.1 | 50225e67717c | false |
| W-TG-L | gate2_modes | 2026-12-16T09:12:55Z | 2026-12-16T09:21:34Z | 2.18 / 5.49 | 1098 | not measured | 518.8 | 1112.9 | 50225e67717c | false |
| W-TG-L | b_oracle_1 | 2026-12-16T09:12:55Z | 2026-12-16T09:21:34Z | 2.18 / 5.49 | 1098 | not measured | 518.8 | 1112.9 | 50225e67717c | false |
| W-TG-L | b_aadf_1_steps | 2026-12-16T09:21:34Z | 2026-12-16T09:24:38Z | 5.49 / 5.78 | 345 | not measured | 184.3 | 379.1 | 50225e67717c | false |
| W-TG-L | surface_pass | 2026-12-16T09:24:39Z | 2026-12-16T09:24:57Z | 5.78 / 5.84 | 20 | not measured | 18.7 | 25.0 | 50225e67717c | false |
| W-TG-L | b_rep_1 | 2026-12-16T09:24:57Z | 2026-12-16T09:24:57Z | 5.84 / 5.84 | 0 | not measured | 0.1 | 0.1 | 50225e67717c | false |
| W-TG-L | b_fmt_1 | 2026-12-16T09:24:57Z | 2026-12-16T09:26:36Z | 5.84 / 5.67 | 226 | not measured | 99.0 | 141.4 | 50225e67717c | false |
| W-TG-L | b_id_1 | 2026-12-16T09:26:36Z | 2026-12-16T09:27:00Z | 5.67 / 5.11 | 78 | not measured | 23.4 | 50.1 | 50225e67717c | false |
| W-TG-L | b_aadf_1_ds5_repair | 2026-12-16T09:27:00Z | 2026-12-16T09:29:28Z | 5.11 / 4.12 | 505 | not measured | 148.4 | 146.3 | 50225e67717c | false |

| fixture | complete | reduced parameters | peak RSS (VmHWM, B) | content hash | extent (chunks) | workers | argv |
|---|---|---|---|---|---|---|---|
| W-TG | true | 0 | 858,345,472 | `71eac97154cf844e` | 64 x 8 x 64 | 2 | `--world W-TG --out /home/user/voxel-game-engine/.claude/worktrees/wf_39789a75-357-3/docs/benchmarks/results/0007-0009-m1-stage-c` |
| W-RUB-M1 | true | 0 | 877,932,544 | `78767b6d92cbefd8` | 64 x 8 x 64 | 2 | `--world W-RUB-M1 --out /home/user/voxel-game-engine/.claude/worktrees/wf_39789a75-357-3/docs/benchmarks/results/0007-0009-m1-stage-c` |
| W-CITY | true | 0 | 1,744,404,480 | `200e492d85ba8b6d` | 160 x 16 x 160 | 2 | `--world W-CITY --out /home/user/voxel-game-engine/.claude/worktrees/wf_39789a75-357-3/docs/benchmarks/results/0007-0009-m1-stage-c` |
| W-TG-L | true | 0 | 7,975,792,640 | `5abe9104b92b20cf` | 256 x 16 x 256 | 2 | `--world W-TG-L --out /home/user/voxel-game-engine/.claude/worktrees/wf_39789a75-357-3/docs/benchmarks/results/0007-0009-m1-stage-c` |

## Verdicts per gate criterion

| Criterion (source) | Fixture | Verdict | Evidence |
|---|---|---|---|
| Gate 2: every mode equals V on ≥ 2²⁰ rays per view and the adversarial set (SYNTHESIS §6 M1 (2); ADR 0020 Follow-ups) | W-TG | pass | 0 mismatches over 4,194,304 view rays (4 × 2²⁰) and 100,000 adversarial casts per mode; 0 invalid rays; Tables 1–2 |
| Gate 2: every mode equals V on ≥ 2²⁰ rays per view and the adversarial set (SYNTHESIS §6 M1 (2); ADR 0020 Follow-ups) | W-RUB-M1 | pass | 0 mismatches over 4,194,304 view rays (4 × 2²⁰) and 100,000 adversarial casts per mode; 0 invalid rays; Tables 1–2 |
| Gate 2: every mode equals V on ≥ 2²⁰ rays per view and the adversarial set (SYNTHESIS §6 M1 (2); ADR 0020 Follow-ups) | W-CITY | pass | 0 mismatches over 4,194,304 view rays (4 × 2²⁰) and 100,000 adversarial casts per mode; 0 invalid rays; Tables 1–2 |
| Gate 2: every mode equals V on ≥ 2²⁰ rays per view and the adversarial set (SYNTHESIS §6 M1 (2); ADR 0020 Follow-ups) | W-TG-L | pass | 0 mismatches over 4,194,304 view rays (4 × 2²⁰) and 100,000 adversarial casts per mode; 0 invalid rays; Tables 1–2 |
| B-ORACLE-1 (CPU): V vs guarded f64 oracle, mismatches only on tied rays (ADR 0020 §11, ADR 0008 Verification) | W-TG | pass | 4,294,304 rays: 0 untied, 229 tied mismatches; Table 3 |
| B-ORACLE-1 (CPU): V vs guarded f64 oracle, mismatches only on tied rays (ADR 0020 §11, ADR 0008 Verification) | W-RUB-M1 | pass | 4,294,304 rays: 0 untied, 186 tied mismatches; Table 3 |
| B-ORACLE-1 (CPU): V vs guarded f64 oracle, mismatches only on tied rays (ADR 0020 §11, ADR 0008 Verification) | W-CITY | pass | 4,294,304 rays: 0 untied, 380 tied mismatches; Table 3 |
| B-ORACLE-1 (CPU): V vs guarded f64 oracle, mismatches only on tied rays (ADR 0020 §11, ADR 0008 Verification) | W-TG-L | pass | 4,294,304 rays: 0 untied, 345 tied mismatches; Table 3 |

## Run history

- **Run 0** (commit `139ab9f`, 07:54:38–08:11:01 UTC): W-TG and W-RUB-M1 completed; the driver was
  stopped before W-CITY because two harness errors were found while preparing these records:
  B-FMT-1's cell walk without a block level recorded no `occ` reads (its bytes per ray were too
  low), and B-REP-1's Table A context read Table A's KiB per m² as bytes per column. Commit
  `50225e6` fixes both, with tests that fail without the fixes. Run 0 is not used for any result;
  its raw files are kept in `results/0007-0009-m1-stage-c/run0-139ab9f/` for the comparison below.
- **Run 1** (commit `50225e6`): all four fixtures and the instruction counts; the record. The
  driver: started at 08:16:53 UTC (1-minute load 1.43) and ended at 09:30:52 UTC (load 5.52) after
  printing every fixture's verdict lines, the instruction counts and its verdict summary; it exited
  with status 1 because `verdicts.tsv` contains `FAIL` lines (B-REP-1's Table A and ME-3 criteria),
  which is how `stage-c.sh` reports a failed criterion, not a failed process (start and end times
  and `uptime` from the launch wrapper, which logged "driver exit 1": `run1-launch.sh` and
  `run1-start-end.txt` in the results directory).
- **Reproducibility check:** `tools/m1/stage-c-compare.py
  docs/benchmarks/results/0007-0009-m1-stage-c/run0-139ab9f
  docs/benchmarks/results/0007-0009-m1-stage-c <fixture>` (from the repository root) compares the
  `world`, `params`, `counters`, `verdicts` and `reduced_parameters` fields of the two runs' records
  leaf by leaf: 2,465 leaves for each of W-TG and W-RUB-M1. All are equal except 18 per fixture,
  each expected: the four bytes- and loads-per-ray values of `cell_mask_replacing_blocks` in
  `b_fmt_1.json` (the fixed walk now counts its `occ` reads; W-TG primary bytes per ray 27.54 →
  34.25), twelve Table A context leaves of `b_rep_1.json` (the unit fix: eight changed values and
  four `table_a_kib_per_m2` fields that only run 1 has; no verdict uses them) and `peak_rss_bytes`
  of `world.json` and `tracer_build.json` (process memory, not a deterministic counter). Every
  other step, hit, mismatch, tie, byte, id, pixel and repair counter reproduced exactly across two
  processes, two commits and different load.
- **Run 2** (the auditor's re-run, 2026-12-16 09:42:45–10:33:53 UTC): W-TG, W-RUB-M1 and W-CITY at
  commit `50225e6` in a clean detached worktree (`git status` listed 0 changes; between `50225e6`
  and the commit of these records the harness changed only by a doc comment in `main.rs`), with
  the command above and `--fixtures "W-TG W-RUB-M1 W-CITY"` without `--icount` (wrapper
  `launch.sh` in `results/0007-0009-m1-stage-c/run2-audit-50225e6/`, with its log, verdicts and
  records). Other agents' jobs loaded the VM: the 1-minute load was 3.00–34.64 at the start and
  end of the records, so run 2 is a counter check, not a timing. The driver exited with status 1
  for the same `FAIL` lines; every verdict line equals run 1's. `tools/m1/stage-c-compare.py
  docs/benchmarks/results/0007-0009-m1-stage-c
  docs/benchmarks/results/0007-0009-m1-stage-c/run2-audit-50225e6 <fixture>`: 2,469 leaves per
  fixture, all equal except `peak_rss_bytes` of `world.json` and `tracer_build.json`. The
  auditor's independent `run2-audit-50225e6/audit-compare.py` (every key of every record, `git`,
  `machine`, `toolchain` and `summary.json` included, except dates, command, environment, timing
  and the §9 fields): 3,092 leaves per fixture, all equal except the summary's date and three peak
  RSS values (both outputs in `compare.txt`). Mode B's Valgrind count, re-measured with run 2's
  binary, equals `icount.json`: 2,095,874,960 − 1,737,362,014 = 358,512,946 instructions for
  474,697 steps (`icount-B-check.txt`). W-TG-L was not re-run (it is re-run only if a value looks
  wrong, and none does): its content hashes and counts equal the `vx-fixtures` goldens, its
  `down45_3m` primary rows in B-AADF-1 equal W-TG's (inside the 4096² area W-TG-L's voxels equal
  W-TG's, `vx-fixtures` README, and that view looks down into it), and where its LOD 0 window and
  simulation window hold as many node chunks as W-TG's, their bytes exceed W-TG's by exactly 8 B
  per extra empty chunk entry in the extent.

## Not measured / not covered

- The lavapipe half of B-ORACLE-1 (SYNTHESIS §3.2: CPU twin vs lavapipe vs oracle; M3 gate 1) and
  the GPU kernel `vx_trace` (M3): no GPU code exists in M1.
- W-RUB with the DS4 debris (needs M4), W-LIT (does not exist), seeds other than the canonical seed
  0, and camera paths (SC1–SC5).
- Rays other than view rays and the adversarial set (for example sun rays: B-0008 checks every
  mode's sun-ray hits against mode V on its 960 × 544 images, a consistency check, not gate 2).
- Edited worlds: gate 2 runs on the freshly built fixtures (B-0008's DS5 storm and B-0009's B-ID-1
  blasts edit the world after gate 2). `vx-raycast` builds C's and A's side structures from a world
  (`ChunkCubes::build`, `SectorAccel::build`) and has no incremental update in M1; A's exact repair
  exists only in the harness (B-0008, DS5).
- Any timing (the VM was loaded; no timing is a gate 2 criterion).

## What this decides and what it does not

- **Decides:** M1 exit gate (2) is met on the M1 fixtures as declared by ADR 0020 (W-RUB-M1 standing
  in for W-RUB, whose DS4 debris needs M4): the CPU twin's four accelerated modes are exact against
  the canonical mode V, and V is exact against the f64 oracle outside ties. This is the CPU
  reference the M3 GPU kernel is to match (ADR 0020 §11).
- **Does not decide:** anything about the GPU (`vx_trace`, lavapipe, B-ORACLE-1's GPU half and M3
  gate 1); equality on W-RUB with debris, on W-LIT or on other seeds; equality after edits with
  maintained (not rebuilt) side structures; and any performance question (B-0008 holds the step
  counts; no timing is a result).

## Raw data

`results/0007-0009-m1-stage-c/<fixture>/` (one directory per fixture, ADR 0004 §9 fields in every
record):

- `gate2_modes.json`: per view and per adversarial `t_max`: rays, invalid rays, mode V hits, per
  mode mismatches (with up to a few examples) and step statistics; the verdict and its reasons.
- `b_oracle_1.json`: per view and per adversarial `t_max`: rays, hits of V and of the oracle, tied
  rays, tied and untied mismatches (with examples of untied ones).
- `world.json`, `tracer_build.json`: the build and the side-structure build (context).
- `summary.json`: every gate verdict of the fixture's process; `verdicts.tsv`: the driver's verdict
  lines; `run1.log`: the driver's log (stderr of every process).
- `exit_status`, `stderr_tail` and `artifact_exists` (ADR 0004 §9) are written by the harness as
  `null` (a record is written before its process exits) and were filled when filing (see B-0009's
  "Filing").
- `run0-139ab9f/` and `run2-audit-50225e6/`: run 0 (superseded) and the auditor's re-run (Run
  history); no result is taken from either.
