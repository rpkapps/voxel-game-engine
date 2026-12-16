# B-0002: A/A noise calibration of this VM (vx-bench wall and icount modes)

**Question:** how much does a measurement differ from itself on this VM? The same kernel is
benchmarked as arm A and arm B (an A/A experiment), so every difference between the arms is noise.
This calibration informs the gate thresholds of ADR 0004 §4–5 and report 07 N6.

**Date:** 2026-12-15, 23:20–23:28 UTC.

**Machine:** cloud VM (`systemd-detect-virt`: docker; cpuinfo `hypervisor` flag set).
- CPU: 4 vCPU Intel Xeon @ 2.30 GHz (family/model/stepping 6/173/1), AVX-512.
  `/proc/cpuinfo` cache size 516096 KB; `lscpu` reports L2 8 MiB (4 instances) and L3 504 MiB.
- 15.71 GiB RAM.
- Linux 6.18.44, clocksource `tsc`, no cpufreq control.

**Toolchain:** rustc 1.97.0 (2d8144b78 2026-07-07), release profile, opt-level 3,
`target-cpu=x86-64-v3` (no AVX-512 target features), valgrind-3.22.0.

**Git commit of the measured binary:** `6557f2c71b621d2140938269e7499d3e4ccfaa34`, `dirty: false`.
Every record carries this. The analysis below uses `vx-bench-gate` built from the commit that adds
this document. That commit adds one gate rule (icount miss metrics are incomparable across
different N; see the icount findings) and does not change how records are produced.

**Scope:** this is a **single-session** calibration of 3 kernels. Report 07 B-STAT-1 asks for 20
nightly A/A runs of about 30 kernels. That has **not been done**, and the fences below are not a
substitute for it.

## Read first: the VM was loaded

Other agents were running on the same 4 vCPUs. The 1-minute load average was **3.39–5.91** during
the wall runs and 2.98–3.27 during the icount runs. Steal was 4–17 ticks (USER_HZ = 100, summed
over all CPUs) per kernel measurement of about 20 s.

ADR 0004 §5 says to discard wall runs that start above load 1.5. By that rule, every wall run here
would be discarded: the gate reports all of them as *inconclusive*.

The wall numbers below therefore describe the noise of this VM **under contention**. They are not
the noise floor of a quiet VM, which was **not measured**. Icount results do not depend on load.

## Method

Benchmark binary: `crates/vx-bench/examples/aa_calibration.rs`. Each kernel is registered with
`bench_ab(id, params, f, f)`, passing the **same function** for both arms.

| id | kernel | bound by |
|---|---|---|
| `aa/alu` | dependent xorshift64 + popcount chain, 100 000 rounds | core (no memory traffic) |
| `aa/chase` | 20 000 dependent loads through a 64 MiB `u32` table forming one full-period LCG cycle (`next = 1664525·i + 7271263 mod 2^24`). The position carries over between iterations. | load latency |
| `aa/stream` | read-modify-write sweep over a 16 MiB `u64` buffer | L2/L3 bandwidth |

**Wall:** full protocol (warm-up 1 s and ≥ 10 iterations, 30 samples batched to ≥ 1 ms), with
**P = 10 invocations per arm**, interleaved ABAB. The CIs are the hierarchical percentile
bootstrap (B = 2000, seed `0x7678_2d62_656e_6368`). Five repetitions (runs) of the whole binary:
- runs 1–3 pinned with `taskset -c 3` (records: `env.cpus_allowed = "3"`);
- runs 4–5 unpinned (`"0-3"`).

The recorded `command` field holds the benchmark binary's own command line; `taskset` is visible
only through `cpus_allowed`.

**Icount:** `valgrind --tool=cachegrind --cache-sim=yes`, with I1/D1 = `32768,8,64`. Two runs used
a fixed N = 32 with all five LL presets. One run used the default auto-calibrated N with the
default 32 MiB LL.

### Commands (exact, from the worktree root)

```sh
RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld" \
    cargo build --release -p vx-bench --example aa_calibration --target-dir target/x86-64-v3
# wall run 1 (pinned), runs 2-3 (pinned), runs 4-5 (unpinned)
taskset -c 3 target/x86-64-v3/release/examples/aa_calibration --mode wall --invocations 10 --out docs/benchmarks/results/0002-aa-wall.jsonl
for i in 2 3; do taskset -c 3 target/x86-64-v3/release/examples/aa_calibration --mode wall --invocations 10 --out docs/benchmarks/results/0002-aa-wall.jsonl; done
for i in 1 2; do target/x86-64-v3/release/examples/aa_calibration --mode wall --invocations 10 --out docs/benchmarks/results/0002-aa-wall.jsonl; done
# icount: two runs with fixed N, then one with auto-calibrated N
for i in 1 2; do target/x86-64-v3/release/examples/aa_calibration --mode icount --icount-iters 32 --ll 32m,9m,16m,8m,96m --out docs/benchmarks/results/0002-aa-icount.jsonl; done
target/x86-64-v3/release/examples/aa_calibration --mode icount --out docs/benchmarks/results/0002-aa-icount.jsonl
# gate binary used for the analysis (built from the commit adding this document)
RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld" \
    cargo build --release -p vx-bench --bin vx-bench-gate --target-dir target/x86-64-v3
```

Every table below is the verbatim output of the analysis script in the appendix, run on the
committed JSONL.

## Results: wall mode

### Table 1: A/A within one session (arm B vs arm A, ABAB-interleaved)

| run | CPUs | kernel | 1-min load at start | invocations x samples (per arm) | ratio B/A | 95 % CI | CI excludes 1 |
|---|---|---|---|---|---|---|---|
| 1 | 3 | aa/alu | 3.76 | 10 x 30 | 0.9983 | [0.9931, 1.0016] | no |
| 1 | 3 | aa/chase | 4.33 | 10 x 30 | 1.0608 | [0.9261, 1.157] | no |
| 1 | 3 | aa/stream | 4.9 | 10 x 30 | 0.9891 | [0.8206, 1.2182] | no |
| 2 | 3 | aa/alu | 5.2 | 10 x 30 | 0.999 | [0.9907, 1.0042] | no |
| 2 | 3 | aa/chase | 5.43 | 10 x 30 | 0.9842 | [0.8698, 1.1382] | no |
| 2 | 3 | aa/stream | 5.62 | 10 x 30 | 1.0024 | [0.7594, 1.5038] | no |
| 3 | 3 | aa/alu | 5.73 | 10 x 30 | 1.0011 | [0.9895, 1.0121] | no |
| 3 | 3 | aa/chase | 5.81 | 10 x 30 | 1.0026 | [0.8437, 1.073] | no |
| 3 | 3 | aa/stream | 5.88 | 10 x 30 | 1.0043 | [0.9837, 1.0442] | no |
| 4 | 0-3 | aa/alu | 5.91 | 10 x 30 | 1.004 | [0.9978, 1.0214] | no |
| 4 | 0-3 | aa/chase | 5.44 | 10 x 30 | 1.0042 | [0.8894, 1.1229] | no |
| 4 | 0-3 | aa/stream | 4.6 | 10 x 30 | 0.9948 | [0.9701, 1.0421] | no |
| 5 | 0-3 | aa/alu | 4.15 | 10 x 30 | 0.9989 | [0.9767, 1.0128] | no |
| 5 | 0-3 | aa/chase | 3.75 | 10 x 30 | 0.9263 | [0.7863, 1.2105] | no |
| 5 | 0-3 | aa/stream | 3.54 | 10 x 30 | 1.0385 | [0.7789, 1.2078] | no |

### Table 2: per kernel, over the 10 arm records (5 runs x 2 arms)

| kernel | record medians (µs/iter) | max/min of record medians | max/min of per-invocation medians within a record | MAD/median (%) | A/A ratio range | A/A CI width (hi − lo) | A/A CIs excluding 1 |
|---|---|---|---|---|---|---|---|
| aa/alu | 160.71-161.51 | 1.005 | 1.008-1.085 | 0.6-1.1 | 0.9983-1.004 | 0.009-0.036 | 0/5 |
| aa/chase | 3150.81-4001.97 | 1.27 | 1.352-1.455 | 2.6-12.1 | 0.9263-1.0608 | 0.229-0.424 | 0/5 |
| aa/stream | 698.54-992.32 | 1.421 | 1.198-2.002 | 2.2-8.4 | 0.9891-1.0385 | 0.061-0.744 | 0/5 |

### Table 3: the gate between consecutive runs (not interleaved, minutes apart, same binary)

`vx-bench-gate --baseline run k --candidate run k+1` (24 comparisons: 4 run pairs x 3 kernels
x 2 arms):

- **Default settings:** all 24 comparisons are *inconclusive*, because every run started above
  load 1.5. Verdict: pass (with the gate of that commit; see "Later gate changes" below).
- **Load rule disabled** (`--max-load 100`), threshold = 3 % floor only: **5 of 24** comparisons
  are flagged as changes, although the code is identical:

  | runs | kernel, arm | status | ratio | 95 % CI |
  |---|---|---|---|---|
  | 1 → 2 (both pinned) | aa/chase B | improvement | 0.8406 | [0.7778, 0.9646] |
  | 3 → 4 (pinned → unpinned) | aa/chase A | regression | 1.2649 | [1.0134, 1.2956] |
  | 3 → 4 | aa/chase B | regression | 1.2669 | [1.1056, 1.3012] |
  | 3 → 4 | aa/stream A | improvement | 0.7598 | [0.737, 0.7764] |
  | 3 → 4 | aa/stream B | improvement | 0.7526 | [0.7227, 0.7839] |

  The run 3 → 4 verdict is therefore *fail*. All 8 ALU comparisons are *unchanged*.
- **With `--history 0002-aa-wall.jsonl`** (A/A fences; load rule disabled): all 24 comparisons
  are *unchanged*. The fences (Q3 + 1.5·IQR of the 13 historical changes per kernel: 8
  consecutive-run changes and 5 A/A ratios) are:

  | kernel | fence | effective threshold |
  |---|---|---|
  | `aa/alu` | 0.0041 | 3 % (the floor applies) |
  | `aa/chase` | 0.3473 | 34.7 % |
  | `aa/stream` | 0.6283 | 62.8 % |

  These fences are **in-sample**: they were computed from the same runs they are then applied
  to.
- **Later gate changes (2026-12-16).** The verdicts above come from the gate built from commit
  `18dccb1`. Two later rules change some of them. A gating comparison that could not be judged
  now fails the gate (unless `--allow-unjudged`; a run in which nothing was judged fails
  regardless). A wall comparison is *unchanged* only when its whole CI lies within
  1 ± threshold; otherwise it is *inconclusive* ("underpowered"). With the current gate, on the
  committed JSONL and with the appendix's commands:
  - default settings: all 4 run pairs **fail** (all 24 comparisons *inconclusive*), also with
    `--allow-unjudged`;
  - `--max-load 100`: all 4 pairs **fail**. Pairs 1 → 2, 2 → 3 and 4 → 5 have 3, 4 and 4
    underpowered comparisons; 3 → 4 has the same 2 regressions and 2 improvements as above. Over
    the 24 comparisons: 2 regressions, 3 improvements, 8 *unchanged*, 11 *inconclusive*;
  - `--max-load 100 --history 0002-aa-wall.jsonl`: all 24 *unchanged*; all 4 pairs **pass**, as
    before.

## Results: icount mode

### Table 4: per-iteration counts, arm A

Arm B is identical in all 33 A/B pairs.

| N | LL preset | kernel | N value | Ir/iter | L1 misses/iter (I1mr+D1mr+D1mw) | LL misses/iter, window N..2N | LL misses/iter, window 2N..3N | Ir exact |
|---|---|---|---|---|---|---|---|---|
| fixed | 32m (`33554432,16,64`) | aa/alu | 32 | 1250020.0 | 0 | 0 | 0 | true |
| fixed | 9m (`9437184,9,64`) | aa/alu | 32 | 1250020.0 | 0 | 0 | 0 | true |
| fixed | 16m (`16777216,16,64`) | aa/alu | 32 | 1250020.0 | 0 | 0 | 0 | true |
| fixed | 8m (`8388608,16,64`) | aa/alu | 32 | 1250020.0 | 0 | 0 | 0 | true |
| fixed | 96m (`100663296,12,64`) | aa/alu | 32 | 1250020.0 | 0 | 0 | 0 | true |
| fixed | 32m (`33554432,16,64`) | aa/chase | 32 | 66006.0 | 19991.21875 | 10325.09375 | 10348.625 | true |
| fixed | 9m (`9437184,9,64`) | aa/chase | 32 | 66006.0 | 19991.21875 | 17187.5625 | 17193.90625 | true |
| fixed | 16m (`16777216,16,64`) | aa/chase | 32 | 66006.0 | 19991.21875 | 15230.15625 | 15261.65625 | true |
| fixed | 8m (`8388608,16,64`) | aa/chase | 32 | 66006.0 | 19991.21875 | 17642.75 | 17643.53125 | true |
| fixed | 96m (`100663296,12,64`) | aa/chase | 32 | 66006.0 | 19991.21875 | 0 | 0 | true |
| fixed | 32m (`33554432,16,64`) | aa/stream | 32 | 5636127.0 | 262148 | 0 | 0 | true |
| fixed | 9m (`9437184,9,64`) | aa/stream | 32 | 5636127.0 | 262148 | 262146 | 262146 | true |
| fixed | 16m (`16777216,16,64`) | aa/stream | 32 | 5636127.0 | 262148 | 50 | 50 | true |
| fixed | 8m (`8388608,16,64`) | aa/stream | 32 | 5636127.0 | 262148 | 262148 | 262148 | true |
| fixed | 96m (`100663296,12,64`) | aa/stream | 32 | 5636127.0 | 262148 | 0 | 0 | true |
| auto | 32m (`33554432,16,64`) | aa/alu | 128 | 1250020.0 | 0 | 0 | 0 | true |
| auto | 32m (`33554432,16,64`) | aa/chase | 16 | 66006.0 | 19988.9375 | 10112.3125 | 10325.375 | true |
| auto | 32m (`33554432,16,64`) | aa/stream | 32 | 5636127.0 | 262148 | 0 | 0 | true |

### Checks (script output)

- **A vs B:** in every run, the per-iteration values of all cachegrind events (per_iter and
  per_iter_check) are identical between the arms: 15/15, 15/15 and 3/3 pairs. The A/A ratio is
  exactly 1.0 in all 33 B records.
- **Raw totals differ by exactly 3 instructions.** In every pair, the raw N.Ir totals of B and A
  differ by exactly +3. This is arm-dependent start-up code, and the N/2N/3N subtraction cancels
  it.
- **Run 1 vs run 2 (fixed N = 32):** `harness`, `counters` (raw totals of every event at N, 2N and
  3N), `per_iter`, `per_iter_check` and `ab` are identical in all 30 records.
  `vx-bench-gate --gate-misses` gives 90/90 *unchanged*.
- **Fixed N (run 1) vs auto N (run 3)** with the final gate: 10 *unchanged* (Ir, and misses where
  N matched) and 8 *incomparable* (misses with different N). Verdict: pass. *(Later gate
  changes: the current gate gives **fail** for this command (the appendix's, with
  `--gate-misses`) for two reasons. Run 3 covers only the 32m preset, so 24 of run 1's 30 keys
  have no candidate record, and the 8 incomparable miss comparisons are gating under
  `--gate-misses`. It passes with `--allow-missing --allow-unjudged`, or with `--allow-missing`
  and without `--gate-misses`. Checked on the committed JSONL with the current gate.)*

## Interpretation

1. **Instruction counts are noise-free here.** Ir/iter was identical:
   - between arms, across runs, across all five LL geometries, and between N = 16, 32 and 128;
   - and N/2N/3N was exactly linear in every record.

   The A/A Ir fence is 0. The 0.5 % Ir floor of ADR 0004 is therefore purely a policy margin
   against small code-layout effects in real changes, not a noise allowance.
2. **Simulated misses are deterministic for a fixed binary and N, but depend on N** when the
   kernel's state evolves across iterations. The chase's LL misses/iter were 10325.09 at N = 32 and
   10112.31 at N = 16 (2.1 %, above the 2 % miss floor). Its window 2N..3N value at N = 16
   (10325.375) is close to the N..2N value at N = 32, which is consistent with misses depending on
   the iteration window. Consequences:
   - miss baselines must pin `--icount-iters`;
   - the gate now marks miss comparisons with different N as *incomparable*. This was found by
     this calibration and is covered by the unit test
     `icount_misses_are_incomparable_across_iteration_counts`.

   Ir is not affected.
3. **The LL presets behave as expected.**
   - The 64 MiB chase misses in every LL below 64 MiB and never in the 96 MiB LL.
   - The 16 MiB stream buffer misses in 8/9 MiB LLs, almost never in 16 MiB (50 lines/iter), and
     never in 32/96 MiB.

   So simulated miss gating is only meaningful relative to a stated preset.
4. **Wall time within one session (ABAB, P = 10 per arm) has no false positives in 15/15 A/A
   pairs, even under load 3.4–5.9.** Resolution differs strongly by kernel:
   - **ALU:** the A/A CI is at most 3.6 percentage points wide, and record medians agree within
     0.5 % across all 10 records. Under this load, ALU-bound changes of a few percent are
     resolvable.
   - **Memory-bound kernels:** CIs are up to 42 (chase) and 74 (stream) points wide. Only
     effects of tens of percent are resolvable.
5. **Wall time across sessions is not trustworthy for memory-bound kernels.**
   - The record medians of one binary span 1.27x (chase) and 1.42x (stream) over about 5 minutes
     (23:20–23:25 UTC), and the per-invocation medians within one record span up to 1.46x and
     2.0x.
   - The hierarchical bootstrap CI only covers invocation-to-invocation variation *within* a
     session, so between-session drift produced 5 false "significant" changes out of 24 with the
     floor-only rule. Four of these were in the pinned → unpinned pair, and one was between two
     pinned runs.
   - **Recommendations:** compare memory-bound wall times only ABAB within one session (in-binary
     `bench_ab`, or `--b-exe` for two builds). Apply A/A history fences (`--history`) to any
     cross-session comparison. Keep the ADR 0004 load rule.
6. These observations agree with report 07 §4.1(a), measured with a throwaway prototype:
   - ALU wall time is usable for effects of about 2 % or more;
   - pointer-chase medians spanned 1.70x across processes there. Here, per-invocation medians
     spanned up to 1.46x (chase) and 2.0x (stream).

## Not measured

- Wall noise on a quiet VM (load < 1.5).
- `chrt`/SCHED_FIFO variants.
- Multi-threaded kernels.
- More than one session or day; the 20-night B-STAT-1 series.
- Kernels other than these three, including branchy scalar and f32 SIMD from the CAL-1 suite.
- Alloc mode: its counters are exact by construction (`tests/alloc_counting.rs`), so it has no
  A/A noise to calibrate.
- Frame-time noise.

## Raw data

- `results/0002-aa-wall.jsonl`: 30 records, 5 runs x 3 kernels x arms A/B, in run order.
  Raw per-sample timings are in `raw.samples_ns`.
- `results/0002-aa-icount.jsonl`: 66 records. Lines 1–30 are run 1, lines 31–60 run 2, and lines
  61–66 the auto-N run. Raw cachegrind totals are in `counters`.

## Appendix: analysis script (run from the worktree root; produced every table above)

```sh
W=docs/benchmarks/results/0002-aa-wall.jsonl
I=docs/benchmarks/results/0002-aa-icount.jsonl
G=target/x86-64-v3/release/vx-bench-gate
# Table 1: one row per (wall run, kernel); a run is 6 consecutive records (3 kernels x arms A, B).
jq -s -r 'to_entries | map(select(.value.arm == "B")) | .[] | (.key / 6 | floor + 1) as $run | .value as $b
  | "| \($run) | \($b.env.cpus_allowed) | \($b.id) | \($b.env.load_start[0]) | \($b.summary.per_invocation_medians | length) x \($b.summary.n / ($b.summary.per_invocation_medians | length)) | \($b.ab.ratio * 10000 | round / 10000) | [\($b.ab.ci95[0] * 10000 | round / 10000), \($b.ab.ci95[1] * 10000 | round / 10000)] | \(if $b.ab.ci_excludes_1 then "yes" else "no" end) |"' $W
# Table 2: per kernel over all 10 arm records (5 runs x 2 arms).
jq -s -r 'group_by(.id)[] | . as $g | ($g | map(.summary.median)) as $m | ($g | map(select(.arm == "B") | .ab)) as $ab
  | "| \($g[0].id) | \($m | min / 10 | round / 100)-\($m | max / 10 | round / 100) | \($m | max / min * 1000 | round / 1000) | \($g | map(.summary.per_invocation_medians | max / min) | min * 1000 | round / 1000)-\($g | map(.summary.per_invocation_medians | max / min) | max * 1000 | round / 1000) | \($g | map(.summary.mad / .summary.median) | min * 1000 | round / 10)-\($g | map(.summary.mad / .summary.median) | max * 1000 | round / 10) | \($ab | map(.ratio) | min * 10000 | round / 10000)-\($ab | map(.ratio) | max * 10000 | round / 10000) | \($ab | map(.ci95[1] - .ci95[0]) | min * 1000 | round / 1000)-\($ab | map(.ci95[1] - .ci95[0]) | max * 1000 | round / 1000) | \($ab | map(select(.ci_excludes_1)) | length)/\($ab | length) |"' $W
# Table 3: gate between consecutive wall runs.
S=$(mktemp -d)
for r in 1 2 3 4 5; do sed -n "$(( (r - 1) * 6 + 1 )),$(( r * 6 ))p" $W > $S/wall-run$r.jsonl; done
for p in "1 2" "2 3" "3 4" "4 5"; do
  set -- $p
  echo "run $1 -> run $2"
  $G --baseline $S/wall-run$1.jsonl --candidate $S/wall-run$2.jsonl | jq -c '[.verdict, .counts]'
  $G --baseline $S/wall-run$1.jsonl --candidate $S/wall-run$2.jsonl --max-load 100 \
    | jq -r '.comparisons[] | "  floor only:   \(.id) \(.arm) \(.status) ratio \(.ratio * 10000 | round / 10000) CI [\(.ci95[0] * 10000 | round / 10000), \(.ci95[1] * 10000 | round / 10000)]"'
  $G --baseline $S/wall-run$1.jsonl --candidate $S/wall-run$2.jsonl --max-load 100 --history $W \
    | jq -c '["  with history:", .verdict, [.comparisons[] | .status], ([.comparisons[] | {(.id): (.fence * 10000 | round / 10000)}] | add)]'
done
# Table 4: icount per-iteration values (arm A; arm B is identical, checked below).
jq -r 'select(.arm == "A") | "| \(if (.command | test("icount-iters")) then "fixed" else "auto" end) | \(.harness.cache.ll_preset) (`\(.harness.cache.LL)`) | \(.id) | \(.harness.iters) | \(.per_iter.Ir) | \(.per_iter.I1mr + .per_iter.D1mr + .per_iter.D1mw) | \(.per_iter.ILmr + .per_iter.DLmr + .per_iter.DLmw) | \(.per_iter_check.ILmr + .per_iter_check.DLmr + .per_iter_check.DLmw) | \(.harness.ir_exact) |"' $I | awk '!seen[$0]++'
# icount checks: A vs B per run; run 1 vs run 2; gate.
sed -n 1,30p $I > $S/ic-run1.jsonl; sed -n 31,60p $I > $S/ic-run2.jsonl; sed -n 61,66p $I > $S/ic-run3.jsonl
for f in ic-run1 ic-run2 ic-run3; do
  jq -s -c --arg f $f 'group_by(.harness.cache.LL + .id) | [$f, length, (map(select(.[0].per_iter == .[1].per_iter and .[0].per_iter_check == .[1].per_iter_check)) | length), ([.[] | (.[1].counters["N.Ir"] - .[0].counters["N.Ir"])] | unique)]' $S/$f.jsonl
done
diff <(jq -c '{id, arm, harness, counters, per_iter, per_iter_check, ab}' $S/ic-run1.jsonl) <(jq -c '{id, arm, harness, counters, per_iter, per_iter_check, ab}' $S/ic-run2.jsonl) > /dev/null && echo "icount run 1 and run 2: harness, counters, per_iter, ab identical in all 30 records"
jq -s -c '[.[] | select(.arm == "B") | .ab.ratio] | group_by(.) | map({ratio: .[0], n: length})' $I
$G --baseline $S/ic-run1.jsonl --candidate $S/ic-run2.jsonl --gate-misses | jq -c '[.verdict, .counts]'
$G --baseline $S/ic-run1.jsonl --candidate $S/ic-run3.jsonl --gate-misses | jq -c '[.verdict, .counts]'
# Load during the runs.
jq -s -c '{kind: .[0].kind, load_1min: ([.[].env.load_start[0], .[].env.load_end[0]] | [min, max]), steal_ticks_per_measurement: ([.[].env.steal_ticks] | [min, max]), first: (map(.date_utc) | min), last: (map(.date_utc) | max)}' $W
jq -s -c '{kind: .[0].kind, load_1min: ([.[].env.load_start[0], .[].env.load_end[0]] | [min, max]), first: (map(.date_utc) | min), last: (map(.date_utc) | max)}' $I
rm -r $S
```
