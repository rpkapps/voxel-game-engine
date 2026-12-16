# B-0004: M0 exit gate 3, `vx-jobs` ordered combines over 1,000 process runs

**Gate** (`docs/research/SYNTHESIS.md` §6, M0 row, item 3): "The `vx-jobs` ordered-combine test
gives 1 bit pattern over 1,000 runs with 1–7 workers and schedule fuzzing."

**Verdict: pass** on this machine. Over 1,000 separate processes:
- there was 1 distinct result digest;
- it equals the digest that the same binary computes from the inline reference (`workers = 0`, item
  order) in every run;
- the inline reference equals an independent sequential implementation that does not use
  `vx-jobs`.

A negative control (an intentionally unordered `f32` accumulation) gave 100 distinct digests in
100 runs, so the harness does detect nondeterminism. Scope: Linux only, one CPU model, one build
(see Limitations). Windows has not been run.

**Evidence class:** (a) counters (ADR 0004 §1). The results are bit patterns, hashes and counts,
which do not depend on machine load. No timing is reported as a result; the wall times below are
labelled indicative.

**Date:** 2026-12-16. Gate script 02:28:56–02:37:43 UTC; mutation checks 02:38:06–02:39:18 UTC.

**Machine:** cloud VM (`systemd-detect-virt`: docker).
- CPU: 4 logical CPUs, `/proc/cpuinfo` model name "Intel(R) Xeon(R) Processor @ 2.10GHz", `avx512f`
  in the flags. B-0002 recorded 2.30 GHz on 2026-12-15; the VM may now run on a different host.
- 16,473,156 KiB RAM.
- Linux 6.18.44-fc-v2641.

**Toolchain:**
- rustc 1.97.0 (2d8144b78 2026-07-07), cargo 1.97.0 (c980f4866 2026-06-30).
- Release profile: thin LTO, `codegen-units = 1`, `panic = "abort"`.
- `RUSTFLAGS="-C link-arg=-fuse-ld=lld -C target-cpu=x86-64-v3"`. These are the
  `.cargo/config.toml` flags. The script sets them explicitly so that an inherited `RUSTFLAGS`
  cannot change them.
- Target features compiled into the binary (as reported by its `--selftest`): `avx2`, `fma`, `bmi2`
  on; `avx512f` off.

**Git commit of the measured binary:** `c3bece9fc76cc802acb6893e6564f937fc966aba`. That commit adds
the example and the script. At script start, `git status` showed 0 uncommitted changes under
`crates/`, `Cargo.toml`, `Cargo.lock`, `.cargo/`, `rust-toolchain.toml` and `tools/m0/`
(`git.source_changes_at_start` in the summary). The result files and this document were added by
the next commit.

**Scope:** one session, 1,000 gate processes and 100 control processes.
- x86-64-v3 build only. The AVX-512 build variant was not run (gate (2) compares build variants
  for the `vx-core` goldens).
- No Windows run (see Limitations).

## Read first: the VM was loaded, and that was intended

Other agents compiled and tested on the same 4 vCPUs throughout.

| when | 1-minute / 5-minute / 15-minute load average |
|---|---|
| script start | 3.87 / 3.42 / 3.93 |
| before the gate runs | 4.28 / 3.51 / 3.96 |
| after the gate runs | 7.56 / 5.92 / 4.80 |
| after the control runs | 10.24 / 7.15 / 5.32 |

The 1-minute load when each run started was:
- 3.27 / 4.69 / 8.62 (min / median / max) over the 1,000 gate runs;
- 7.56 / 9.41 / 10.54 over the 100 control runs.

For this gate the load is welcome. It perturbs thread scheduling, and the results must not depend
on scheduling. By ADR 0004 §5 every wall-clock number from these runs would be discarded, so none
is reported as a result.

## Method

### What one process run computes

`crates/vx-jobs/examples/determinism_runs.rs --run K` computes one fixed workload many times:
- once with an **independent sequential implementation**. It uses plain loops, and the documented
  reduction shape written from the recursive definition in `src/reduce.rs`'s module docs. It does
  not call `vx-jobs`.
- once with the **inline reference**: `JobSystem::new(0)`, no schedule fuzzing, `Chunking::Auto`,
  so items run on the caller in item order;
- once in each of **60 configurations**, each with a fresh `JobSystem`:
  - `workers` 1..=7 × chunking {`Auto`, `Len(1)`, `Len(1000)`, `Len(65536)`} × schedule fuzzing
    {off, on}, which is 56 configurations;
  - plus `workers = 0` with fuzzing on, for each chunking (4 more).

  With 4 vCPUs, `workers` ≥ 4 oversubscribes the CPU (up to 8 threads).

All data comes from fixed seeds and does not depend on `K`. Only the schedule-related settings
depend on `K`:
- **Fuzz seed:** `splitmix64(0x6761_7465_332d_667a ^ K << 16 ^ workers << 8 ^ chunking_index)`.
  The seeds are distinct for every (run, workers, chunking): `K`, `workers` and the chunking index
  occupy separate bits of the input, and this SplitMix64 mixing function is a bijection on 64-bit
  integers. With fuzzing on, `vx-jobs` claims the chunks of every fork-join call, nested calls
  included, in a pseudo-random order derived from the seed and a per-call counter.
- **Idle spin mode:** `K % 3` selects the default 30 µs, `Spin::None` (the park/wake path) or
  `Spin::Iterations(64)`. The spin mode is the same for all 60 configurations of a run.

| section | `vx-jobs` calls | sizes | why the result depends on order |
|---|---|---|---|
| (a) | `map_reduce_ordered_with`, `f32` add | prefixes of 2^20, 4099 and 1000 values | Sign random, magnitude uniform over 48 binades in [2^-24, 2^24). The bits depend on the association order (Table 3). |
| (a) | `map_reduce_ordered_with`, `u64` combine `a * 0x100000001B3 + b`, map `x ^ index` | 65,539 and 1000 values | Neither associative nor commutative: any change of the tree changes the result. |
| (b) | `for_each_ordered_with` into `Vec<u32>` (`f32` bits of `x * 0.75 + i`) | 65,536 | Hashed in item order. Swapping items 0 and 1 changes the digest (`--selftest`). |
| (b) | `map_indices` into owned `Vec<Vec<u32>>` | 5000 | Takes the output path for results that need drop. |
| (b) | `for_each_mut_with`, then `for_each_chunk_mut` | 65,536 `u64`, fixed chunk length 777 | The second call chains values within each chunk. |
| (c) | ordered map of 32 items, each running an inner `f32` reduction (4096) and an inner ordered map (1024) | nested, 2 levels | |
| (c) | `f32` reduction of 64 items whose map is a parallel `f32` reduction (2048) | nested, 2 levels | |
| (c) | ordered map (8) of ordered maps (8) of `f32` reductions (2048) | nested, 3 levels | |

Both reduction paths are covered. Per `crates/vx-jobs/src/pool.rs` at `c3bece9`, a reduction takes
the two-phase path iff `workers > 0` and `blocks < 4 · (workers + 1)`, with `REDUCE_BLOCK_LEN` =
256. Hence:

| values | blocks | path |
|---|---|---|
| 2^20 | 4096 | fused, at every worker count |
| 4099 | 17 | fused at 1–3 workers, two-phase at 4–7 |
| 1000 | 4 | two-phase at every worker count |
| 4096 (nested) | 16 | two-phase at 4–7 workers |
| 2048 (nested) | 8 | two-phase at 2–7 workers |

`Len(65536)` turns several calls into a single chunk, which runs inline even with workers.

### Digests

Each computation feeds all its result bit patterns into XXH64 with seed 0, in a fixed order, with a
tag and length before each section. This gives one 64-bit digest per configuration.

The run's `digest` is XXH64 of the 60 configuration digests, 8 bytes little-endian each, in
configuration order (`--list-configs` prints the order). `expected` is the same hash of 60 copies
of the inline `reference` digest.

The example has its own XXH64, because `vx-jobs` has no dependencies, not even on `vx-core`. It is
checked by `--selftest`:
- against the 8 published sanity vectors that `vx-core`'s hash tests use (lengths 0, 1, 14 and 222,
  seeds 0 and 2654435761);
- with the input fed whole and in pieces of 1, 3, 7, 31, 32 and 33 bytes.

Output is one JSON line per process. Three fields differ between runs by design:
- `run`;
- `sched`, the spin mode;
- `diag`, the `JobStats` counters, which are timing-dependent.

Every other field must be identical in every run.

### Gate rule (implemented in the script's analysis)

Gate 3 passes iff all of the following hold:
1. All 1,000 processes exit with status 0 and print a record.
2. There is exactly 1 distinct `digest` over the 1,000 runs.
3. In every run, `digest` equals `expected`, and `expected` is the same in all runs. So the one
   pattern is the inline reference's.
4. In every run, the inline `reference` equals the `independent` digest.
5. All 60,000 configuration digests equal the run's `reference`. This follows from 2–3 up to hash
   collisions, but is checked directly.

The record counts only if, in addition:
- `--selftest` passes;
- the negative control gives more than one distinct digest.

Without these, a pass could be vacuous.

### Negative control (clearly a control, not part of the gate)

`--run K --control` appends one computation to the workload:
- `map_indices` over 256 chunk indices;
- each computes the left-fold sum of 4096 values (2^20 in total);
- each adds that sum to one shared `AtomicU32` holding `f32` bits, by compare-and-swap, in
  completion order.

This closure has shared mutable state, which breaks the determinism contract on purpose.

The control's 256-item call is split into chunks by the configuration's chunking:

| chunking | chunks | effect |
|---|---|---|
| `auto` | 128 | parallel; the order of additions can vary |
| `len_1` | 256 | parallel; the order of additions can vary |
| `len_1000` | 1 | runs inline in item order and cannot vary |
| `len_65536` | 1 | runs inline in item order and cannot vary |

### Commands (exact, from the repository root)

```sh
tools/m0/gate3-jobs-1000.sh
```

The script is the whole procedure:
- It records the commit, the source changes and the load average.
- It builds:

  ```sh
  RUSTFLAGS="-C link-arg=-fuse-ld=lld -C target-cpu=x86-64-v3" \
      cargo build --release -p vx-jobs --example determinism_runs --target-dir target/m0-gate3
  ```

- It runs the binary `target/m0-gate3/release/examples/determinism_runs` as separate processes:
  - `--selftest` and `--list-configs`;
  - `--run i` for `i` = 0..999;
  - `--run i --control` for `i` = 0..99.

  Before each run it reads the 1-minute load average from `/proc/loadavg`.
- It runs the embedded `python3` analysis. The analysis writes the result files and exits 1 unless
  the gate passes, the control detects nondeterminism and the selftest passes.

The script exited with status 0. Its raw output (`target/m0-gate3/raw/`, 1.57 MB for the gate
runs) is not committed. What is committed is listed under Raw data.

Tables 1–5 are the verbatim output of the analysis script in Appendix A, run on the committed
result files. The notes under Tables 2 and 3 restate values that the same script prints. Table 6
is the output of Appendix B.

## Results

### Table 1: gate runs

| quantity | value |
|---|---|
| process runs (exit status 0) | 1000 (1000) |
| distinct run digests | 1 |
| run digest: number of runs | `ba1830b684d2cbe2`: 1000 |
| distinct `expected` values (from the inline reference) | `ba1830b684d2cbe2` |
| runs with digest = expected | 1000 |
| distinct inline reference digests | `4cc1c83122511939` |
| runs with inline reference = independent implementation | 1000 |
| configuration results (runs x 60) | 60000 |
| distinct configuration digests | 1 |
| configuration results equal to the inline reference | 60000 |
| distinct output lines without `run`, `sched`, `diag` | 1 |
| runs per idle spin mode | `default_30us`: 334, `iterations_64`: 333, `none`: 333 |
| gate verdict | pass |

### Table 2: the schedules really were parallel and varied

These are `JobStats` counters, summed over the 56 configurations with workers of each run. They
depend on timing, which is why they are not part of the digest.

| quantity, per gate run | min / median / max |
|---|---|
| 1-minute load average when the run started | 3.27 / 4.69 / 8.62 |
| configurations with workers (of 56) in which worker threads ran at least one chunk | 23 / 55.0 / 56 (all runs: 49942 of 56000) |
| share of published chunks run by worker threads | 0.0494 / 0.1971 / 0.2449 |
| worker parks | 344 / 3160.5 / 5222 |

Not in the table, from `runs.tsv` and the raw output (commands in Appendix A):
- `chunks_by_workers` took **1000 different values in the 1000 runs**, so no two runs had the same
  schedule.
- `parallel_calls` (8764) and `inline_calls` (3108) were the same in every run. Whether a call is
  published depends only on the worker count and the static decomposition, not on timing.
- "Chunks run by worker threads" counts only chunks that a worker ran for *another* thread's call.
  A nested call made on a worker counts that worker as its caller. The share therefore understates
  how much work ran off the main thread.

### Table 3: the 2^20-value sum depends on the association order (`--selftest`)

| association of the 2^20-value sum | bits | exact `f32` value | ULPs from documented |
|---|---|---|---|
| documented shape, independent implementation | `4f0270ac` | 2188422144 | 0 |
| documented shape, `vx-jobs` with `workers = 0` | `4f0270ac` | 2188422144 | 0 |
| left fold from 0.0 in item order | `4f02705f` | 2188402432 | -77 |
| left fold from 0.0 in reverse item order | `4f027047` | 2188396288 | -101 |
| pairwise tree over single values (block length 1) | `4f0270ae` | 2188422656 | +2 |
| blocks of 128, same tree | `4f0270ae` | 2188422656 | +2 |
| blocks of 512, same tree | `4f0270ae` | 2188422656 | +2 |
| blocks of 256, block values left-folded (no tree) | `4f0270be` | 2188426752 | +18 |
| chunks of 8192 (Auto chunk length) summed, partials left-folded | `4f0270a6` | 2188420608 | -6 |
| chunks of 1000 summed, partials left-folded | `4f0270a1` | 2188419328 | -11 |

- All 8 other associations give other bits than the documented shape. There are 7 distinct bit
  patterns among the 9 values.
- All values have the same sign and exponent, so the ULP column is the difference of the bit
  patterns.
- A pass is therefore not vacuous: a `vx-jobs` that combined in chunk order, or in any of these
  other orders, would have changed the digest.

The other `--selftest` checks also passed:
- **XXH64:** 8 of 8 published vectors.
- **Ordered map:** swapping items 0 and 1 changes its digest from `d63c5e1fa3b374dc` to
  `1b8f6f5fcfc28efe`.
- **Schedule fuzzing permutes the chunk order.** In inline mode the order is deterministic. The
  first 12 of 64 one-item chunks ran:

  | fuzz setting | chunk order (first 12 of 64) |
  |---|---|
  | off | 0,1,2,3,4,5,6,7,8,9,10,11 |
  | seed of (run 0, workers 0, `auto`) | 48,54,18,23,30,4,5,55,8,36,53,28 |
  | seed of (run 1, workers 0, `auto`) | 11,14,35,4,21,40,16,1,5,63,46,19 |

  Both fuzzed orders are checked to be permutations.
- **The control's result depends on the order of its additions:** `4f0270a6` in chunk order,
  `4f0270a8` in reversed chunk order.
- **The inline reference equals the independent implementation:**
  - ordered workload: `4cc1c83122511939`;
  - control workload: `b743c3f43ad08319`.

### Table 4: negative control (deliberately unordered; not part of the gate)

| quantity | value |
|---|---|
| process runs (exit status 0) | 100 (100) |
| distinct run digests | 100 |
| runs whose digest differs from `expected` | 100 |
| configurations differing from the inline reference, per run (min / median / max) | 14 / 19.0 / 26 |
| configurations without fuzzing (thread timing only) that gave more than one digest | 14 of 28 |
| 1-minute load average when the run started (min / median / max) | 7.56 / 9.41 / 10.54 |
| control verdict | detected nondeterminism |

### Table 5: control per configuration (distinct digests / runs equal to the inline reference, of 100)

| workers | `auto`, fuzz off | `auto`, fuzz on | `len_1`, fuzz off | `len_1`, fuzz on | `len_1000`, fuzz off | `len_1000`, fuzz on | `len_65536`, fuzz off | `len_65536`, fuzz on |
|---|---|---|---|---|---|---|---|---|
| 1 | 8 / 58 | 17 / 13 | 8 / 84 | 13 / 21 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 2 | 8 / 53 | 13 / 11 | 5 / 69 | 11 / 9 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 3 | 9 / 54 | 13 / 13 | 6 / 66 | 13 / 6 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 4 | 7 / 57 | 14 / 6 | 5 / 75 | 12 / 16 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 5 | 9 / 44 | 13 / 15 | 6 / 80 | 14 / 12 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 6 | 7 / 50 | 13 / 9 | 6 / 65 | 12 / 14 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 7 | 11 / 34 | 15 / 12 | 7 / 76 | 13 / 14 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 0 | - | 12 / 12 | - | 10 / 15 | - | 1 / 100 | - | 1 / 100 |

How to read the table:
- **Fuzz off, `auto` and `len_1`:** thread timing alone changed the control's bits. All 14 such
  configurations gave 5 to 11 distinct values.
- **`len_1000` and `len_65536`:** the control's call is a single inline chunk (see Method), so 1
  value equal to the reference is the expected outcome there. It does not show insensitivity.
- **`workers = 0` with fuzzing:** the order is a deterministic function of the seed, and the seed
  differs per run.

### Table 6: mutation checks (throwaway copies of `vx-jobs`, not committed)

Two library bugs were planted, one at a time, in copies of `crates/vx-jobs` at `c3bece9` in a
temporary directory. Each mutant ran 30 separate `--run i` processes (`i` = 0..29). Commands are in
Appendix B. Output:

| mutation in `JobSystem::map_reduce_ordered_with` (fused path) | runs | distinct run digests | digest = expected | reference = independent | configurations equal to the reference, per run | distinct configuration digests |
|---|---|---|---|---|---|---|
| A: group partials combined by a left fold instead of the documented tree (repeatable, wrong) | 30 | 1 | 0 | 0 | 1–1 | 12 |
| B: group partials collected in completion order (scheduling-dependent) | 30 | 30 | 0 | 30 | 11–26 | 923 |

How each mutant is caught:
- **Mutant A** is perfectly repeatable: 1 digest over 30 processes. Only gate conditions 3 and 4
  catch it ("equals the inline reference", and "the reference equals the independent
  implementation"). A rule of "1 distinct digest over 1,000 runs" alone would have passed it.
- **Mutant B** is caught by condition 2.

## Interpretation

1. **Gate 3 passes on this VM.** 1,000 separate processes gave 1 bit pattern:
   - The run covered `workers` 1–7, four chunkings, schedule fuzzing off and on (32,000 distinct
     fuzz seeds), three idle-spin modes, nested calls up to three levels, and both reduction paths.
   - The 1-minute load was between 3.3 and 8.6.
   - The pattern is the inline reference's.
   - The inline reference is the documented shape, as computed by code that does not use
     `vx-jobs`.
   - All 60,000 configuration results matched it.
2. **The pass is not vacuous.**
   - The results depend on the combine order: other associations give other bits (Table 3), and
     the `u64` combine is not associative.
   - The schedules were parallel and differed in every run (Table 2).
   - Fuzzing changes the claim order (Table 3 notes).
   - The same harness reports nondeterminism when it is present: the unordered control gave 100 of
     100 distinct digests (Table 4), and a scheduling-dependent library bug gave 30 of 30 (Table
     6, mutant B).
3. **Matching the inline reference is needed, not optional.** A wrong but repeatable reduction
   order (mutant A) gives a single digest. Gate 3's wording ("1 bit pattern") only rules out
   scheduling dependence. This record also checks the value, against the inline reference and the
   independent implementation.
4. **Coverage under load is uneven.** In this loaded VM the calling thread ran most chunks: worker
   threads ran a median 19.7 % of published chunks, and at least 4.9 % in every run. In 6,058 of
   56,000 configuration runs the workers ran no chunk at all. The counters are summed per run, not
   recorded per configuration, so which configurations these were was not analysed. Schedules in
   which workers run most chunks are therefore less represented here than they may be on an idle
   many-core machine.

## Limitations

- **One OS, one CPU, one build.**
  - Linux 6.18 in a 4-vCPU VM, so `workers` ≥ 4 oversubscribe the CPU.
  - One CPU model, one compiler version.
  - One build variant (x86-64-v3, release, `panic = "abort"`). The debug build and the AVX-512
    variant were not run through this harness. The `vx-jobs` integration tests cover debug and
    release, but not 1,000 processes.
- **Dynamic testing sees only the schedules that happened.**
  - The load from other agents perturbed the schedules, but not adversarially, and it is not
    reproducible. Schedule fuzzing permutes which chunk is claimed next, not which thread claims
    it.
  - The vx-jobs README records the Miri and ThreadSanitizer runs, which cover memory-model
    behaviour. They are not repeated here.
- **The contract has a precondition:** the closures must be pure. The workload's closures are
  pure. The control shows what happens when they are not, which is not a `vx-jobs` defect.
- **Hash comparison.** Results are compared by 64-bit XXH64 digests. A collision could in principle
  hide a difference (about 2^-64 per comparison).
- **Wall times are indicative, shared VM, not a benchmark:** build and selftest 6 s, 1,000 gate
  runs 444 s, 100 control runs 77 s, 527 s in total until the analysis.
- **Windows thread scheduler: not covered.** The example is std-only and builds for Windows (the
  workspace's `cargo check --target x86_64-pc-windows-gnu` includes it). It has never been run
  there. `tools/m0/gate3-jobs-1000.sh` is Linux-only: bash, `/proc/loadavg`, `python3`. An owner
  run on the Windows 11 test machine (i7-13700K, AGENTS.md §3) would add:
  - Windows' thread scheduler (quanta, priority boosts, wake-up latency), and std's Windows
    implementations of the mutex, condition variable and thread parking that `vx-jobs` is built on.
    These decide which thread claims which chunk, and when.
  - A hybrid CPU: 8 performance and 8 efficiency cores, 24 hardware threads. Threads run at
    different speeds, so completion orders differ from a symmetric VM. And 7 workers plus the
    caller fit on hardware threads without oversubscription, so more chunks run truly in
    parallel. This may shift the worker share in Table 2 upwards (an expectation, not measured).
  - A second compiler target (`x86_64-pc-windows-msvc` or `-gnu`) and a CPU without AVX-512. The
    x86-64-v3 baseline is the same.

  Running it needs a Windows driver: a PowerShell port of the loop and the analysis, or a
  std-only multi-process mode in the example. That is a follow-up; nothing here was tested on
  Windows.

## Raw data

All four files are written by the script's analysis:

- `results/0004-gate3-summary.json`: machine, toolchain, git, load averages, indicative wall
  times, the full `--selftest` output, the configuration list, and the gate and control
  analyses, including the per-configuration control counts.
- `results/0004-gate3-runs.tsv`: one row per process (1,000 gate rows, then 100 control rows).
  Columns: mode, run index, 1-minute load at start, exit status, digest, configurations matching
  the reference, spin mode, and the `JobStats` sums: configurations with worker chunks,
  `chunks_by_callers`, `chunks_by_workers`, `worker_parks`.
- `results/0004-gate3-distinct-lines.jsonl`: each distinct gate output line without `run`, `sched`
  and `diag`, with its count. There is 1 line, with all 60 configuration digests. Together with
  `runs.tsv` this holds every gate output field except `diag.parallel_configs` (always 56),
  `diag.parallel_calls` (always 8764) and `diag.inline_calls` (always 3108).
- `results/0004-gate3-control.jsonl`: the 100 control output lines, byte-identical to the raw
  output.

## Appendix A: analysis script (run from the repository root; produced every table above)

```sh
python3 -I - <<'PY'
import json, struct
d = "docs/benchmarks/results"
s = json.load(open(f"{d}/0004-gate3-summary.json"))
g, c, t = s["gate_runs"], s["control_runs"], s["selftest"]
mmm = lambda x: "{min} / {median} / {max}".format(**x)
f32 = lambda bits: struct.unpack(">f", bytes.fromhex(bits))[0]
print("Header:", json.dumps({k: s[k] for k in ("verdict", "parameters", "git", "time_utc")}))
print("Machine:", json.dumps(s["machine"]))
print("Toolchain:", json.dumps(s["toolchain"]))
print("Load (1/5/15 min):", json.dumps(s["load_average_1_5_15"]))
print("Wall seconds:", json.dumps(s["wall_seconds"]))
print("\nTable 1")
print("| quantity | value |\n|---|---|")
for k, v in [
    ("process runs (exit status 0)", f"{g['runs']} ({g['runs_exit_ok']})"),
    ("distinct run digests", g["distinct_digests"]),
    ("run digest: number of runs", ", ".join(f"`{k}`: {v}" for k, v in g["digest_counts"].items())),
    ("distinct `expected` values (from the inline reference)", ", ".join(f"`{x}`" for x in g["distinct_expected"])),
    ("runs with digest = expected", g["runs_digest_equals_expected"]),
    ("distinct inline reference digests", ", ".join(f"`{x}`" for x in g["distinct_reference"])),
    ("runs with inline reference = independent implementation", g["runs_reference_equals_independent"]),
    ("configuration results (runs x 60)", g["config_results"]),
    ("distinct configuration digests", g["distinct_config_digests"]),
    ("configuration results equal to the inline reference", g["config_results_equal_reference"]),
    ("distinct output lines without `run`, `sched`, `diag`", g["distinct_lines_excluding_run_sched_diag"]),
    ("runs per idle spin mode", ", ".join(f"`{k}`: {v}" for k, v in g["spin_modes"].items())),
    ("gate verdict", g["verdict"]),
]:
    print(f"| {k} | {v} |")
print("\nTable 2")
dg = g["diag"]
print("| quantity, per gate run | min / median / max |\n|---|---|")
print(f"| 1-minute load average when the run started | {mmm(g['load1_at_run_start'])} |")
print(f"| configurations with workers (of 56) in which worker threads ran at least one chunk | {mmm(dg['parallel_configs_with_worker_chunks'])} (all runs: {dg['parallel_configs_with_worker_chunks_total']} of {dg['parallel_configs_total']}) |")
print(f"| share of published chunks run by worker threads | {mmm(dg['share_of_chunks_run_by_workers'])} |")
print(f"| worker parks | {mmm(dg['worker_parks'])} |")
print("\nTable 3")
o = t["order_dependence"]
ref = int(o["documented_shape_bits"], 16)
print("| association of the 2^20-value sum | bits | exact `f32` value | ULPs from documented |\n|---|---|---|---|")
print(f"| documented shape, independent implementation | `{o['documented_shape_bits']}` | {f32(o['documented_shape_bits']):.0f} | 0 |")
print(f"| documented shape, `vx-jobs` with `workers = 0` | `{o['vx_jobs_inline_bits']}` | {f32(o['vx_jobs_inline_bits']):.0f} | {int(o['vx_jobs_inline_bits'], 16) - ref} |")
for v in o["variants"]:
    print(f"| {v['association']} | `{v['bits']}` | {f32(v['bits']):.0f} | {int(v['bits'], 16) - ref:+d} |")
print(f"\nall {len(o['variants'])} variants differ: {all(v['differs_from_documented'] for v in o['variants'])}; "
      f"distinct bit patterns incl. documented: {o['distinct_bit_patterns_incl_documented']} of {len(o['variants']) + 1}; "
      f"same sign and exponent in all: {len({b[:3] for b in [o['documented_shape_bits']] + [v['bits'] for v in o['variants']]}) == 1}")
print("selftest:", t["selftest"], "| failures:", t["failures"], "| XXH64 vectors passed:", t["xxh64_published_vectors_passed"], "of", t["xxh64_published_vectors"], "| target features:", json.dumps(t["target_features"]))
print("ordered map, swap of items", t["ordered_map_swap"]["swapped_index"], "and", t["ordered_map_swap"]["swapped_index"] + 1, ":", t["ordered_map_swap"]["digest_in_order"], "->", t["ordered_map_swap"]["digest_swapped"])
print("inline chunk order, first 12 of 64:", json.dumps(t["fuzz_chunk_order_inline_first12"]))
print("control computed sequentially, chunk order vs reversed:", json.dumps(t["control_sequential"]))
print("workload digests:", json.dumps(t["workload_digests"]))
print("\nTable 4")
print("| quantity | value |\n|---|---|")
for k, v in [
    ("process runs (exit status 0)", f"{c['runs']} ({c['runs_exit_ok']})"),
    ("distinct run digests", c["distinct_digests"]),
    ("runs whose digest differs from `expected`", c["runs_differing_from_expected"]),
    ("configurations differing from the inline reference, per run (min / median / max)", mmm(c["configs_differing_from_reference_per_run"])),
    ("configurations without fuzzing (thread timing only) that gave more than one digest", f"{c['unfuzzed_configs_with_more_than_one_digest']} of {c['unfuzzed_configs']}"),
    ("1-minute load average when the run started (min / median / max)", mmm(c["load1_at_run_start"])),
    ("control verdict", c["verdict"]),
]:
    print(f"| {k} | {v} |")
print("\nTable 5")
names = ["auto", "len_1", "len_1000", "len_65536"]
print("| workers | " + " | ".join(f"`{n}`, fuzz off | `{n}`, fuzz on" for n in names) + " |")
print("|---" * 9 + "|")
for w in [1, 2, 3, 4, 5, 6, 7, 0]:
    cells = []
    for n in names:
        for fz in (False, True):
            m = [x for x in c["per_config"] if x["workers"] == w and x["chunking"] == n and x["fuzz"] == fz]
            cells.append(f"{m[0]['distinct']} / {m[0]['equal_reference']}" if m else "-")
    print(f"| {w} | " + " | ".join(cells) + " |")
PY
# Table 2 notes: distinct per-run counter values (from the committed per-run table).
python3 -I -c "
import csv
rows = [r for r in csv.DictReader(open('docs/benchmarks/results/0004-gate3-runs.tsv'), delimiter='\t') if r['mode'] == 'ordered']
print('gate runs', len(rows), 'distinct chunks_by_workers', len({r['chunks_by_workers'] for r in rows}),
      'configurations with workers but no worker chunk', sum(56 - int(r['parallel_configs_with_worker_chunks']) for r in rows))
"
# Table 2 notes and Raw data: diag fields that are not in runs.tsv (raw output, not committed).
python3 -I -c "
import json
r = [json.loads(l) for l in open('target/m0-gate3/raw/runs.jsonl')]
print('parallel_configs', sorted({x['diag']['parallel_configs'] for x in r}), 'parallel_calls', sorted({x['diag']['parallel_calls'] for x in r}),
      'inline_calls', sorted({x['diag']['inline_calls'] for x in r}))
"
# The committed control file is the raw control output.
cmp docs/benchmarks/results/0004-gate3-control.jsonl target/m0-gate3/raw/control.jsonl && echo identical
```

## Appendix B: mutation checks (run from the repository root at `c3bece9`; produced Table 6)

```sh
set -eu
M=$(mktemp -d)
for m in A B; do
  mkdir -p "$M/$m/crates" "$M/$m/.cargo"
  cp Cargo.toml rust-toolchain.toml rustfmt.toml "$M/$m/"
  cp .cargo/config.toml "$M/$m/.cargo/"
  cp -r crates/vx-jobs "$M/$m/crates/"
done
python3 -I - "$M" <<'PY'
import sys
M = sys.argv[1]
# A: group partials left-folded instead of combined by the documented tree (repeatable, wrong).
p = M + "/A/crates/vx-jobs/src/pool.rs"
s = open(p).read()
old = "            reduce::tree(partials.into_iter().flatten(), &combine)\n"
assert s.count(old) == 1
open(p, "w").write(s.replace(old, "            partials.into_iter().flatten().reduce(|a, b| combine(a, b))\n"))
# B: group partials kept in completion order (scheduling-dependent).
p = M + "/B/crates/vx-jobs/src/pool.rs"
s = open(p).read()
head = "            let partials = self.map_indices(groups, Chunking::Len(1), |g| {\n"
body = ("                reduce::reduce_blocks(\n"
        "                    group.len(),\n"
        "                    |s, e| reduce::fold_mapped(&group[s..e], start + s, &map, &combine),\n"
        "                    &combine,\n"
        "                )\n"
        "            });\n")
assert s.count(head) == 1 and s.count(body) == 1
s = s.replace(head, "            let completed = Mutex::new(Vec::new());\n"
                    "            let _: Vec<()> = self.map_indices(groups, Chunking::Len(1), |g| {\n")
s = s.replace(body, body.replace("                reduce::reduce_blocks(", "                let p = reduce::reduce_blocks(")
                        .replace("                )\n            });\n",
                                 "                );\n"
                                 "                completed.lock().unwrap_or_else(PoisonError::into_inner).push(p);\n"
                                 "            });\n"
                                 "            let partials = completed.into_inner().unwrap_or_else(PoisonError::into_inner);\n"))
open(p, "w").write(s)
PY
for m in A B; do
  (cd "$M/$m" && RUSTFLAGS="-C link-arg=-fuse-ld=lld -C target-cpu=x86-64-v3" \
     cargo build --release -q -p vx-jobs --example determinism_runs)
  diff -u crates/vx-jobs/src/pool.rs "$M/$m/crates/vx-jobs/src/pool.rs" || true
  for i in $(seq 0 29); do "$M/$m/target/release/examples/determinism_runs" --run "$i"; done > "$M/$m.jsonl"
done
python3 -I - "$M" <<'PY'
import json, sys
for m in "AB":
    r = [json.loads(l) for l in open(f"{sys.argv[1]}/{m}.jsonl")]
    print(json.dumps({"mutation": m, "runs": len(r),
        "distinct_digests": len({x["digest"] for x in r}),
        "runs_digest_equals_expected": sum(x["digest"] == x["expected"] for x in r),
        "runs_reference_equals_independent": sum(x["reference"] == x["independent"] for x in r),
        "configs_matching_reference_per_run_min_max": [min(x["configs_matching_reference"] for x in r),
                                                       max(x["configs_matching_reference"] for x in r)],
        "distinct_config_digests": len({d for x in r for d in x["config_digests"]})}))
PY
rm -r "$M"
```

Output, besides the two diffs and a dead-code warning for the now-unused `reduce::tree` in mutant A.
The 1-minute load was 8.57 at the start and 11.84 at the end.

```text
{"mutation": "A", "runs": 30, "distinct_digests": 1, "runs_digest_equals_expected": 0, "runs_reference_equals_independent": 0, "configs_matching_reference_per_run_min_max": [1, 1], "distinct_config_digests": 12}
{"mutation": "B", "runs": 30, "distinct_digests": 30, "runs_digest_equals_expected": 0, "runs_reference_equals_independent": 30, "configs_matching_reference_per_run_min_max": [11, 26], "distinct_config_digests": 923}
```

An earlier run of the same two mutations gave the same results for A. That run differed in two
ways: it used the default `.cargo/config.toml` flags instead of explicit `RUSTFLAGS`, and it had a
`// MUTATION` marker comment on the changed lines. For B it gave 30 distinct digests, 0–6
configurations equal to the reference per run, and 1310 distinct configuration digests.
