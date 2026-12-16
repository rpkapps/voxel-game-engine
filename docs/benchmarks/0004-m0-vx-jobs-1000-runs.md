# B-0004: M0 exit gate 3, `vx-jobs` ordered combines over 1,000 process runs

**Gate** (`docs/research/SYNTHESIS.md` §6, M0 row, item 3): "The `vx-jobs` ordered-combine test
gives 1 bit pattern over 1,000 runs with 1–7 workers and schedule fuzzing."

**Verdict: pass** on this machine. Over 1,000 separate processes:
- there was 1 distinct result digest;
- it equals the digest that the same binary computes from the inline reference (`workers = 0`, item
  order) in every run;
- the inline reference equals an independent sequential implementation that does not use
  `vx-jobs`;
- the parallel path really ran: every run published parallel calls, and in each of the 56
  configurations with workers, worker threads ran chunks in at least 572 of the 1,000 runs.

A negative control (an intentionally unordered `f32` accumulation), run 100 times with identical
arguments, gave 100 distinct digests. Only thread timing differed between those processes, so the
harness does detect scheduling nondeterminism. Scope: Linux only, one CPU model, one build for
the gate (see Limitations). Windows has not been run.

This record was reviewed independently (AGENTS.md rule 8). The review re-ran every recorded
command, found that the original verdict logic could pass vacuously and could hang, fixed the
harness, and re-recorded the gate at the fixed commit. See "Review history"; all 3,000 gate
processes of the three runs gave the same digest.

**Evidence class:** (a) counters (ADR 0004 §1). The results are bit patterns, hashes and counts,
which do not depend on machine load. No timing is reported as a result; the wall times below are
labelled indicative.

**Date:** 2026-12-16. Recorded gate script 04:25:06–04:33:59 UTC. Supplementary checks:
build variants 04:25:50–04:27:10 UTC (Appendix C), verdict-logic mutations 04:28:06–04:31:02 UTC
(Appendix D), library mutations 04:35:35–04:36:37 UTC (Appendix B).

**Machine:** cloud VM (`systemd-detect-virt`: docker; `hypervisor` in the cpuinfo flags).
- CPU: 4 logical CPUs, `/proc/cpuinfo` model name "Intel(R) Xeon(R) Processor @ 2.10GHz", `avx512f`
  in the flags. B-0002 recorded 2.30 GHz on 2026-12-15; the VM may now run on a different host.
- 16,473,156 KiB RAM.
- Linux 6.18.44-fc-v2641.

**Toolchain:**
- rustc 1.97.0 (2d8144b78 2026-07-07), cargo 1.97.0 (c980f4866 2026-06-30).
- Release profile: thin LTO, `codegen-units = 1`, `panic = "abort"`.
- `RUSTFLAGS="-C link-arg=-fuse-ld=lld -C target-cpu=x86-64-v3"` (`target_cpu` = `x86-64-v3` in the
  summary). These are the `.cargo/config.toml` flags. The script sets them explicitly so that an
  inherited `RUSTFLAGS` cannot change them.
- Target features compiled into the binary (as reported by its `--selftest`): `avx2`, `fma`, `bmi2`
  on; `avx512f` off. The review's disassembly of the gate binary (Appendix C) found 0
  EVEX-encoded instructions, 0 `zmm` operands and 0 FMA instructions.

**Git commit of the measured binary:** `5c4f7cd1072217e0018561ce0d97f81dac62c956`. That commit
holds the review's version of the example and the script. At script start, `git status` showed 0
uncommitted changes under `crates/`, `Cargo.toml`, `Cargo.lock`, `.cargo/`, `rust-toolchain.toml`
and `tools/m0/` (`git.source_changes_at_start` in the summary). The result files and this document
were added by the next commit. `crates/vx-jobs/src/` is unchanged since `c3bece9`, the commit of
the implementer's run.

**Scope:** one session, 1,000 gate processes and 100 control processes.
- x86-64-v3 release build for the gate. An `x86-64-v4` (AVX-512) build and a dev-profile build
  were run 100 and 20 times as a supplementary cross-check (Appendix C), not 1,000 times.
- No Windows run (see Limitations).

## Read first: the VM was loaded, and that was intended

Other agents compiled and tested on the same 4 vCPUs throughout. The review's own supplementary
checks (Appendices C and D) also ran during the gate runs.

| when | 1-minute / 5-minute / 15-minute load average |
|---|---|
| script start | 4.03 / 4.90 / 7.02 |
| before the gate runs | 4.18 / 4.92 / 7.02 |
| after the gate runs | 4.82 / 6.26 / 7.02 |
| after the control runs | 5.17 / 6.15 / 6.95 |

The 1-minute load when each process started was:
- 4.07 / 7.23 / 9.66 (min / median / max) over the 1,000 gate processes;
- 4.53 / 4.91 / 5.17 over the 100 control processes.

Steal time (`/proc/stat`, all CPUs, USER_HZ = 100): 2137 ticks during the gate runs and 183 during
the control runs.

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
  integers. The review also listed the seeds of runs 0..999 with `--list-configs --run K`: 32,000
  seeds, 32,000 distinct (Appendix E). With fuzzing on, `vx-jobs` claims the chunks of every fork-join call,
  nested calls included, in a pseudo-random order derived from the seed and a per-call counter.
- **Idle spin mode:** `K % 3` selects the default 30 µs, `Spin::None` (the park/wake path) or
  `Spin::Iterations(64)`. The spin mode is the same for all 60 configurations of a run.

| section | `vx-jobs` calls | sizes | why the result depends on order |
|---|---|---|---|
| (a) | `map_reduce_ordered_with`, `f32` add | prefixes of 2^20, 4099 and 1000 values | Sign random, magnitude uniform over 48 binades in [2^-24, 2^24). The bits depend on the association order (Table 4). |
| (a) | `map_reduce_ordered_with`, `u64` combine `a * 0x100000001B3 + b`, map `x ^ index` | 65,539 and 1000 values | Neither associative nor commutative: any change of the tree changes the result. |
| (b) | `for_each_ordered_with` into `Vec<u32>` (`f32` bits of `x * 0.75 + i`) | 65,536 | Hashed in item order. Swapping items 0 and 1 changes the digest (`--selftest`). |
| (b) | `map_indices` into owned `Vec<Vec<u32>>` | 5000 | Takes the output path for results that need drop. |
| (b) | `for_each_mut_with`, then `for_each_chunk_mut` | 65,536 `u64`, fixed chunk length 777 | The second call chains values within each chunk. |
| (c) | ordered map of 32 items, each running an inner `f32` reduction (4096) and an inner ordered map (1024) | nested, 2 levels | |
| (c) | `f32` reduction of 64 items whose map is a parallel `f32` reduction (2048) | nested, 2 levels | |
| (c) | ordered map (8) of ordered maps (8) of `f32` reductions (2048) | nested, 3 levels | |

Both reduction paths are covered. Per `crates/vx-jobs/src/pool.rs` at `5c4f7cd` (unchanged since
`c3bece9`), a reduction takes the two-phase path iff `workers > 0` and
`blocks < 4 · (workers + 1)`, with `REDUCE_BLOCK_LEN` = 256. Hence:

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
  seeds 0 and 2654435761; the review compared the table with `crates/vx-core/src/hash.rs`);
- with the input fed whole and in pieces of 1, 3, 7, 31, 32 and 33 bytes.

Output is one JSON line per process. Three fields differ between runs by design:
- `run`;
- `sched`, the spin mode;
- `diag`, the `JobStats` counters, which are timing-dependent. `diag.worker_chunks` holds the
  chunks run by worker threads per configuration. Worker chunk counts are lower bounds: `stats()`
  is read when the workload returns, and a worker adds its count only after it marked its chunks
  finished, which lets the call return. `parallel_calls`, `inline_calls` and
  `chunks_by_callers` are counted by the calling thread before its call returns and are exact.

Every other field must be identical in every run. The digests do not include `diag`.

### Gate rule (implemented in the script's analysis)

Gate 3 passes iff all of the following hold (named `checks` in the summary):
1. All 1,000 processes exit with status 0 and print a record. Each process runs under
   `timeout 600`, so a process that hangs counts as a failed run (exit status 124).
2. There is exactly 1 distinct `digest` over the 1,000 runs.
3. In every run, `digest` equals `expected`, and `expected` is the same in all runs. So the one
   pattern is the inline reference's.
4. In every run, the inline `reference` equals the `independent` digest.
5. All 60,000 configuration digests equal the run's `reference`. This follows from 2–3 up to hash
   collisions, but is checked directly.
6. Every run published parallel calls (`diag.parallel_calls` > 0).
7. In each of the 56 configurations with workers, worker threads ran at least one chunk in at
   least one run.

Conditions 6 and 7 make sure that the 1 bit pattern comes from parallel execution. Without them, a
`vx-jobs` that never runs anything in parallel would pass (Table 7, mutant P).

The record counts only if, in addition:
- `--selftest` passes;
- the negative control gives more than one distinct digest.

### Negative control (clearly a control, not part of the gate)

`--run 0 --control` appends one computation to the workload:
- `map_indices` over 256 chunk indices;
- each computes the left-fold sum of 4096 values (2^20 in total);
- each adds that sum to one shared `AtomicU32` holding `f32` bits, by compare-and-swap, in
  completion order.

This closure has shared mutable state, which breaks the determinism contract on purpose.

All 100 control processes get the same arguments (`--run 0 --control`). Their fuzz seeds and spin
mode (the default 30 µs) are therefore identical, and any difference between them comes from thread
timing alone. The control passes iff at least 2 processes printed a record, all had the same
arguments, and there is more than 1 distinct digest.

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
- It records the commit, the source changes, the load average and the steal time.
- It builds:

  ```sh
  RUSTFLAGS="-C link-arg=-fuse-ld=lld -C target-cpu=x86-64-v3" \
      cargo build --release -p vx-jobs --example determinism_runs --target-dir target/m0-gate3
  ```

- It runs the binary `target/m0-gate3/release/examples/determinism_runs` as separate processes:
  - `--selftest` and `--list-configs`;
  - `--run i` for `i` = 0..999;
  - `--run 0 --control`, 100 times.

  Each process runs under `timeout 600`. Before each process the script reads the 1-minute load
  average from `/proc/loadavg`.
- It runs the embedded `python3` analysis. The analysis writes the result files and exits 1 unless
  the gate passes, the control detects nondeterminism and the selftest passes.

The script exited with status 0. Its raw output (`target/m0-gate3/raw/`) is not committed. What is
committed is listed under Raw data.

Tables 1–6 are the verbatim output of the analysis commands in Appendix A, run on the committed
result files. The notes under the tables restate values that the same commands print. Table 7 is
the output of Appendices B and D, Table 8 of Appendix C, and Table 9 of Appendix E.

## Results

### Table 1: gate runs

| quantity | value |
|---|---|
| process runs (exit status 0) | 1000 (1000) |
| run indices | 1000 distinct, 0..999 |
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
| check `every_process_exited_0_with_a_record` | True |
| check `exactly_1_distinct_run_digest` | True |
| check `digest_equals_expected_in_every_run` | True |
| check `expected_identical_in_every_run` | True |
| check `reference_equals_independent_in_every_run` | True |
| check `every_config_digest_equals_reference` | True |
| check `parallel_calls_published_in_every_run` | True |
| check `workers_ran_chunks_in_every_config_with_workers` | True |
| gate verdict | pass |

### Table 2: the schedules really were parallel and varied

These are `JobStats` counters, summed over the 56 configurations with workers of each run. They
depend on timing, which is why they are not part of the digest.

| quantity, per gate run | min / median / max |
|---|---|
| 1-minute load average when the run started | 4.07 / 7.23 / 9.66 |
| configurations with workers (of 56) in which worker threads ran at least one chunk | 22 / 47.0 / 56 (all runs: 45015 of 56000) |
| share of published chunks run by worker threads | 0.0414 / 0.16355 / 0.2373 |
| worker parks | 336 / 2148.5 / 5218 |

Notes (printed by Appendix A):
- `parallel_calls` was 8764 and `inline_calls` 3108 in every run. Whether a call is published
  depends only on the worker count and the static decomposition, not on timing.
- `chunks_by_workers` took 999 different values in the 1,000 runs. Different counts imply
  different schedules; equal counts do not imply equal schedules.
- In 10,985 of the 56,000 configuration runs, worker threads ran no chunk at all (by the lower-bound
  counts). Table 3 shows which configurations these were.
- "Chunks run by worker threads" counts only chunks that a worker ran for *another* thread's call.
  A nested call made on a worker counts that worker as its caller. The share therefore understates
  how much work ran off the main thread.
- The share is not mainly a load effect. By the 1-minute load when the run started, the median
  share was 0.1864 (299 runs at load 4–6), 0.1668 (393 runs at 6–8) and 0.1438 (308 runs at 8 or
  more). In the review's re-run of the unchanged script (Table 9), the 50 runs that started at
  load below 2.5 had a median share of 0.2064 and a maximum of 0.2225 (Appendix E). The cause was
  not investigated. Likely contributors are that the caller starts on its batch at once while
  sleeping workers need a kernel wake-up (about 10–13 µs on this VM per the `vx-jobs` README), and
  that many chunks are short.

### Table 3: gate runs (of 1,000) in which worker threads ran at least one chunk of the configuration

| workers | `auto`, fuzz off | `auto`, fuzz on | `len_1`, fuzz off | `len_1`, fuzz on | `len_1000`, fuzz off | `len_1000`, fuzz on | `len_65536`, fuzz off | `len_65536`, fuzz on |
|---|---|---|---|---|---|---|---|---|
| 1 | 852 | 758 | 974 | 991 | 738 | 687 | 598 | 572 |
| 2 | 740 | 711 | 999 | 1000 | 761 | 760 | 633 | 594 |
| 3 | 761 | 766 | 999 | 1000 | 767 | 782 | 666 | 637 |
| 4 | 786 | 776 | 1000 | 1000 | 812 | 794 | 686 | 662 |
| 5 | 759 | 779 | 1000 | 1000 | 814 | 806 | 684 | 689 |
| 6 | 786 | 806 | 1000 | 1000 | 825 | 806 | 692 | 671 |
| 7 | 775 | 796 | 1000 | 1000 | 832 | 829 | 707 | 697 |

Every configuration with workers had worker participation in at least 572 runs, so each of them
contributed parallel schedules to the 1 bit pattern. `len_1` (one item per chunk, the most claims
per call) had worker participation in almost every run.

### Table 4: the 2^20-value sum depends on the association order (`--selftest`)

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

### Table 5: negative control (deliberately unordered; not part of the gate)

| quantity | value |
|---|---|
| process runs (exit status 0) | 100 (100) |
| run indices | 1 distinct, 0..0 |
| distinct run digests | 100 |
| runs whose digest differs from `expected` | 100 |
| configurations differing from the inline reference, per run (min / median / max) | 18 / 23.0 / 27 |
| configurations that gave more than one digest | 28 of 60 |
| of these, without fuzzing | 14 of 28 |
| 1-minute load average when the run started (min / median / max) | 4.53 / 4.91 / 5.17 |
| check `at_least_2_processes_with_a_record` | True |
| check `identical_arguments_in_every_process` | True |
| check `more_than_1_distinct_run_digest` | True |
| control verdict | detected nondeterminism |

### Table 6: control per configuration (distinct digests / runs equal to the inline reference, of 100)

| workers | `auto`, fuzz off | `auto`, fuzz on | `len_1`, fuzz off | `len_1`, fuzz on | `len_1000`, fuzz off | `len_1000`, fuzz on | `len_65536`, fuzz off | `len_65536`, fuzz on |
|---|---|---|---|---|---|---|---|---|
| 1 | 6 / 49 | 6 / 76 | 6 / 78 | 4 / 0 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 2 | 9 / 13 | 4 / 4 | 6 / 72 | 4 / 8 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 3 | 9 / 9 | 8 / 13 | 5 / 74 | 6 / 11 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 4 | 11 / 7 | 6 / 1 | 7 / 70 | 10 / 1 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 5 | 10 / 18 | 8 / 2 | 7 / 54 | 9 / 8 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 6 | 9 / 10 | 10 / 10 | 7 / 54 | 10 / 1 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 7 | 9 / 11 | 10 / 5 | 9 / 42 | 6 / 11 | 1 / 100 | 1 / 100 | 1 / 100 | 1 / 100 |
| 0 | - | 1 / 0 | - | 1 / 0 | - | 1 / 100 | - | 1 / 100 |

How to read the table:
- **`auto` and `len_1` with workers:** thread timing alone changed the control's bits. All 28 such
  configurations, with fuzzing off and on, gave 4 to 11 distinct values over the 100 identical
  invocations.
- **`len_1000` and `len_65536`:** the control's call is a single inline chunk (see Method), so 1
  value equal to the reference is the expected outcome there. It does not show insensitivity.
- **`workers = 0` with fuzzing:** the order is a deterministic function of the seed, and the seed is
  the same in every control process, so these give 1 value. For `auto` and `len_1` it differs
  from the reference, because fuzzing permutes the order of the additions.

### Table 7: mutation checks (throwaway copies of `vx-jobs`, not committed)

Four bugs were planted, one at a time, in copies of `crates/vx-jobs` and `tools/m0` at `5c4f7cd` in
a temporary directory. Commands are in Appendices B and D.

Library bugs in `JobSystem::map_reduce_ordered_with` (fused path), 30 processes `--run i`
(`i` = 0..29) each, analysed by Appendix B's own script:

| mutation | runs | distinct run digests | digest = expected | reference = independent | configurations equal to the reference, per run | distinct configuration digests |
|---|---|---|---|---|---|---|
| A: group partials combined by a left fold instead of the documented tree (repeatable, wrong) | 30 | 1 | 0 | 0 | 1–1 | 12 |
| B: group partials collected in completion order (scheduling-dependent) | 30 | 30 | 0 | 30 | 15–30 | 873 |

Bugs that the verdict logic must catch, run through the gate script itself (Appendix D):

| mutation | script | gate processes | gate verdict | failed checks | control | overall verdict |
|---|---|---|---|---|---|---|
| P: no call is ever published; everything runs inline on the caller (right results, no parallelism) | as of `c3bece9` | 30 (digest `ba1830b684d2cbe2`, 0 configurations with worker chunks) | pass | none | 30 distinct digests in 30 processes with `--run 0..29`: "detected nondeterminism" | **pass** |
| P | this commit | 30 (digest `ba1830b684d2cbe2`, 0 configurations with worker chunks) | fail | `parallel_calls_published_in_every_run`, `workers_ran_chunks_in_every_config_with_workers` | 1 digest in 30 processes with `--run 0`: "did NOT detect nondeterminism" | fail |
| H: helpers never report the chunks they finished, so the caller waits forever (lost completion) | this commit, `PROCESS_TIMEOUT=20` | 3, all killed by `timeout` (exit status 124) | fail | all 8 | 2 processes, both killed | fail |

How each mutant is caught:
- **Mutant A** is perfectly repeatable: 1 digest over 30 processes. Only gate conditions 3 and 4
  catch it ("equals the inline reference", and "the reference equals the independent
  implementation"). A rule of "1 distinct digest over 1,000 runs" alone would have passed it.
- **Mutant B** is caught by condition 2.
- **Mutant P** passed the verdict logic as of `c3bece9`. It computes the right results, so
  conditions 1–5 hold. Its control also "detected nondeterminism", because with `--run i` the fuzz
  seeds differ between control processes: the fuzzed configurations alone make every control
  digest different, without any thread timing. Conditions 6 and 7 and the same-arguments control
  now catch it.
- **Mutant H** never finishes: none of its 5 processes finished within the 20 s limit, and the
  owner of a call waits until helpers report their chunks, which they never do. The script as of
  `c3bece9` runs each process without a time limit, so it would wait indefinitely and give no
  verdict (by reading its run loop; not run, because it would not terminate). The per-process
  timeout turns the hang into failed runs.

Appendix B was run unchanged from the implementer's record, now at `5c4f7cd`. Mutant A gave the
same output as in the implementer's run at `c3bece9`, as expected for a repeatable bug. Mutant B's
numbers depend on timing. The implementer's run recorded 11–26 configurations equal to the
reference per run and 923 distinct configuration digests; a review run at `724fca7` (same
`vx-jobs` code) recorded 14–30 and 872. All three runs gave 30 distinct digests in 30 runs.

### Table 8: build variants (supplementary; Appendix C)

| variant | EVEX-encoded instructions | `zmm` operands | `xmm16`–`ymm31` operands | opmask (`%k`) operands | FMA instructions | `--selftest` | processes | distinct digests | digest = expected | configurations equal to the reference |
|---|---|---|---|---|---|---|---|---|---|---|
| gate build: release, `x86-64-v3` | 0 | 0 | 0 | 0 | 0 | pass | 1,000 (Table 1) | 1 | 1000 | 60000 |
| release, `x86-64-v4` (`avx512f` on) | 206 | 26 | 8 | 48 | 0 | pass | 100 (`--run 0..99`) | 1 (`ba1830b684d2cbe2`) | 100 | 6000 of 6000 |
| dev profile (`opt-level = 1`, debug assertions, `panic = "unwind"`), `x86-64-v3` | 0 | 0 | 0 | 0 | 0 | pass | 20 (`--run 0..19`) | 1 (`ba1830b684d2cbe2`) | 20 | 1200 of 1200 |

- The `x86-64-v4` binary really contains AVX-512 code: 206 EVEX-encoded instructions, 26 of them
  with `zmm` operands. Which of them the workload executes was not analysed.
- Every variant's inline reference equals its independent implementation (`4cc1c83122511939`), and
  every process of every variant published parallel calls.
- No build contains an FMA instruction, as expected: Rust does not contract `a * b + c`
  (ADR 0002 §4).

### Table 9: review history (Appendix E)

| run | commit | start (UTC) | gate processes (exit 0) | distinct digests | digest | runs = expected | reference = independent | 1-minute load at gate process start | control processes | control `--run` | control distinct digests | verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| implementer | `c3bece9` | 02:28:56 | 1000 (1000) | 1 | `ba1830b684d2cbe2` | 1000 | 1000 | 3.27 / 4.69 / 8.62 | 100 (100) | 0..99 | 100 | pass |
| review re-run, unchanged script | `724fca7` | 04:12:03 | 1000 (1000) | 1 | `ba1830b684d2cbe2` | 1000 | 1000 | 1.72 / 6.31 / 8.93 | 100 (100) | 0..99 | 100 | pass |
| recorded (this record) | `5c4f7cd` | 04:25:06 | 1000 (1000) | 1 | `ba1830b684d2cbe2` | 1000 | 1000 | 4.07 / 7.23 / 9.66 | 100 (100) | 0 (all) | 100 | pass |

- `724fca7` merges the implementer's branch (`b42f0fe`) into the review's branch; the example and
  the script there are byte-identical to `c3bece9`'s. `5c4f7cd` changes only the example's `diag`
  output and the script (see Review history).
- The selftest output, the configuration list and the deterministic output line of the gate runs
  (all fields except `run`, `sched` and `diag`) are identical in all three runs.

## Interpretation

1. **Gate 3 passes on this VM.** 1,000 separate processes gave 1 bit pattern:
   - The run covered `workers` 1–7, four chunkings, schedule fuzzing off and on (32,000 distinct
     fuzz seeds), three idle-spin modes, nested calls up to three levels, and both reduction paths.
   - The 1-minute load was between 4.1 and 9.7.
   - The pattern is the inline reference's.
   - The inline reference is the documented shape, as computed by code that does not use
     `vx-jobs`.
   - All 60,000 configuration results matched it.
   - Together with the implementer's run and the review's re-run, 3,000 processes on three commits
     (with the same `vx-jobs` sources) gave the same digest `ba1830b684d2cbe2` (Table 9).
2. **The pass is not vacuous.**
   - The results depend on the combine order: other associations give other bits (Table 4), and
     the `u64` combine is not associative.
   - The schedules were parallel: every run published 8764 calls, and worker threads ran chunks of
     every configuration with workers in at least 572 runs (Table 3).
   - The schedules differed between runs (Table 2), and fuzzing changes the claim order (Table 4
     notes).
   - The same harness reports nondeterminism when it is present: the unordered control gave 100
     distinct digests in 100 identical invocations (Table 5), and a scheduling-dependent library
     bug gave 30 of 30 (Table 7, mutant B).
3. **Matching the inline reference is needed, not optional.** A wrong but repeatable reduction
   order (mutant A) gives a single digest. Gate 3's wording ("1 bit pattern") only rules out
   scheduling dependence. This record also checks the value, against the inline reference and the
   independent implementation.
4. **Checking that the parallel path ran is needed too.** A job system that silently runs
   everything inline (mutant P) gives the right single digest. The check of `c3bece9` passed it,
   and its control could not tell, because per-run fuzz seeds alone made the control digests
   differ.
5. **Coverage is uneven.** The calling thread ran most chunks: worker threads ran a median 16.4 %
   of published chunks (at least 4.1 % in every run), and in 10,985 of 56,000 configuration runs no
   worker chunk was counted. Workers ran less than a quarter of the chunks at every load
   observed, including below 2.5 in the review's re-run, so this is mostly a property of this
   workload on this VM; higher load lowered the share further (Table 2 notes). Schedules in which
   workers run most chunks are therefore less represented here.
6. **The digest is a golden for this workload.** `ba1830b684d2cbe2` (with reference
   `4cc1c83122511939`) is a function of the workload, the XXH64 framing and the reduction shape
   (`REDUCE_BLOCK_LEN`). A future run with another value means one of these changed. The gate
   itself does not compare against this golden; it compares each run with its own inline
   reference.

## Limitations

- **One OS, one CPU, one gate build.**
  - Linux 6.18 in a 4-vCPU VM, so `workers` ≥ 4 oversubscribe the CPU.
  - One CPU model, one compiler version.
  - The gate ran one build variant (x86-64-v3, release, `panic = "abort"`). The AVX-512
    (`x86-64-v4`) and dev-profile builds were run 100 and 20 times (Table 8), not 1,000 times and
    not through the gate script.
- **Dynamic testing sees only the schedules that happened.**
  - The load from other agents perturbed the schedules, but not adversarially, and it is not
    reproducible. Schedule fuzzing permutes which chunk is claimed next, not which thread claims
    it.
  - Worker threads ran a minority of the chunks (Interpretation 5).
  - The vx-jobs README records the Miri and ThreadSanitizer runs, which cover memory-model
    behaviour. They are not repeated here.
- **The contract has a precondition:** the closures must be pure. The workload's closures are
  pure. The control shows what happens when they are not, which is not a `vx-jobs` defect.
- **Hash comparison.** Results are compared by 64-bit XXH64 digests. A collision could in principle
  hide a difference (about 2^-64 per comparison).
- **Diagnostics are approximate.** Worker chunk counts are lower bounds (Method, Digests), so
  Tables 2 and 3 may undercount worker participation slightly. They are never part of a digest.
- **Wall times are indicative, shared VM, not a benchmark:** build and selftest 7 s, 1,000 gate
  runs 484 s, 100 control runs 42 s, 533 s in total until the analysis.
- **Windows thread scheduler: not covered.** The example is std-only and builds for Windows (the
  workspace's `cargo check --target x86_64-pc-windows-gnu` includes it). It has never been run
  there. `tools/m0/gate3-jobs-1000.sh` is Linux-only: bash, `/proc/loadavg`, `/proc/stat`,
  coreutils `timeout`, `python3`. An owner run on the Windows 11 test machine (i7-13700K,
  AGENTS.md §3) would add:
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

## Review history

The implementer recorded the gate at `c3bece9` (result files in commit `b42f0fe`). The independent
review (AGENTS.md rule 8):
1. merged that branch (`724fca7`) and re-ran from a clean target directory, unchanged:
   `RESULTS_DIR=<scratch> tools/m0/gate3-jobs-1000.sh` (the analysis then wrote to a scratch
   directory instead of `docs/benchmarks/results`; the summary and the per-run table are committed
   as `results/0004-gate3-rerun-724fca7-*`), Appendix A of the implementer's record, and its
   Appendix B. Every deterministic value matched: digests, `--selftest` output, the configuration
   list and mutant A. Timing-dependent values differed, as expected, without changing a
   conclusion. Every table line the implementer's Appendix A printed appeared verbatim in the
   implementer's record.
2. found:
   - the verdict passed a job system that runs nothing in parallel (mutant P), and the control's
     "more than 1 digest" could be met by per-run fuzz seeds alone, without any thread timing;
   - the script ran each process without a time limit, so a deadlock (mutant H) would leave it
     waiting indefinitely, with no verdict;
   - the record attributed the low worker share to load, which the re-run at low load does not
     support (Table 2 notes);
   - Appendix A of the implementer's record needed the uncommitted raw output for two of its
     claims (`parallel_calls`, `inline_calls`) and its final `cmp`, so it failed for any other
     reader; ADR 0004 §5 and §9 ask for steal time, `target_cpu`, exit statuses and the stderr
     tail, which were not recorded;
   - `JobStats::chunks_by_workers` is read before every worker has added its count (a lower
     bound), which the record did not say.
3. fixed them in `5c4f7cd` (checks 6 and 7, same-arguments control, per-process `timeout`,
   per-configuration worker counts, steal, `target_cpu`, exit statuses, stderr tail, call counts
   per run in `runs.tsv`), re-recorded the gate at that commit, and added the supplementary checks
   (Tables 7 and 8).

## Raw data

The four `0004-gate3-*` files without `rerun` in the name are written by the script's analysis:

- `results/0004-gate3-summary.json`: machine, toolchain, git, load averages, steal, indicative wall
  times, stderr size and tail, the full `--selftest` output, the configuration list, and the gate
  and control analyses with their named checks, including the per-configuration worker
  participation and the per-configuration control counts.
- `results/0004-gate3-runs.tsv`: one row per process (1,000 gate rows, then 100 control rows).
  Columns: mode, process index, run index, 1-minute load at start, exit status, digest,
  configurations matching the reference, spin mode, and the `JobStats` values: configurations with
  worker chunks, `parallel_calls`, `inline_calls`, `chunks_by_callers`, `chunks_by_workers`,
  `worker_parks`.
- `results/0004-gate3-distinct-lines.jsonl`: each distinct gate output line without `run`, `sched`
  and `diag`, with its count. There is 1 line, with all 60 configuration digests. It is
  byte-identical to the implementer's file (Appendix E).
- `results/0004-gate3-control.jsonl`: the 100 control output lines, byte-identical to the raw
  output (checked by the last command of Appendix A, right after the script ran).

Not written by this commit's script:
- `results/0004-gate3-rerun-724fca7-summary.json` and `results/0004-gate3-rerun-724fca7-runs.tsv`:
  the summary and per-run table of the review's re-run of the unchanged script (format of
  `c3bece9`: no steal, no checks, run index = process index, no call counts per run).
- The raw gate output (`target/m0-gate3/raw/`, including `diag.worker_chunks` per process) is not
  committed. The summary holds its per-configuration aggregates.

## Appendix A: analysis commands (run from the repository root; produced Tables 1–6)

```sh
python3 -I - <<'PY'
import json, struct
d = "docs/benchmarks/results"
s = json.load(open(f"{d}/0004-gate3-summary.json"))
g, c, t = s["gate_runs"], s["control_runs"], s["selftest"]
mmm = lambda x: "{min} / {median} / {max}".format(**x)
f32 = lambda bits: struct.unpack(">f", bytes.fromhex(bits))[0]
names = ["auto", "len_1", "len_1000", "len_65536"]
print("Header:", json.dumps({k: s[k] for k in ("verdict", "parameters", "git", "time_utc")}))
print("Machine:", json.dumps(s["machine"]))
print("Toolchain:", json.dumps(s["toolchain"]))
print("Load (1/5/15 min):", json.dumps(s["load_average_1_5_15"]))
print("Steal:", json.dumps(s["steal_ticks_all_cpus"]))
print("Wall seconds:", json.dumps(s["wall_seconds"]))
print("stderr:", json.dumps(s["stderr"]))
print("\nTable 1")
print("| quantity | value |\n|---|---|")
for k, v in [
    ("process runs (exit status 0)", f"{g['runs']} ({g['runs_exit_ok']})"),
    ("run indices", "{distinct} distinct, {min}..{max}".format(**g["run_indices"])),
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
] + [(f"check `{k}`", v) for k, v in g["checks"].items()] + [("gate verdict", g["verdict"])]:
    print(f"| {k} | {v} |")
print("\nTable 2")
dg = g["diag"]
print("| quantity, per gate run | min / median / max |\n|---|---|")
print(f"| 1-minute load average when the run started | {mmm(g['load1_at_run_start'])} |")
print(f"| configurations with workers (of 56) in which worker threads ran at least one chunk | {mmm(dg['parallel_configs_with_worker_chunks'])} (all runs: {dg['parallel_configs_with_worker_chunks_total']} of {dg['parallel_configs_total']}) |")
sh = dg["share_of_chunks_run_by_workers"]
print(f"| share of published chunks run by worker threads | {sh['min']} / {round(sh['median'], 5)} / {sh['max']} |")
print(f"| worker parks | {mmm(dg['worker_parks'])} |")
print(f"\nparallel_calls values: {dg['parallel_calls_values']}; inline_calls values: {dg['inline_calls_values']}; "
      f"distinct chunks_by_workers values: {dg['distinct_chunks_by_workers_values']} in {g['runs_exit_ok']} runs")
print("\nTable 3 (gate runs in which worker threads ran at least one chunk of the configuration)")
print("| workers | " + " | ".join(f"`{n}`, fuzz off | `{n}`, fuzz on" for n in names) + " |")
print("|---" * 9 + "|")
for w in range(1, 8):
    cells = []
    for n in names:
        for fz in (False, True):
            m = [x for x in dg["worker_participation"] if x["workers"] == w and x["chunking"] == n and x["fuzz"] == fz]
            cells.append(str(m[0]["runs_with_worker_chunks"]))
    print(f"| {w} | " + " | ".join(cells) + " |")
print("\nTable 4")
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
print("\nTable 5")
print("| quantity | value |\n|---|---|")
for k, v in [
    ("process runs (exit status 0)", f"{c['runs']} ({c['runs_exit_ok']})"),
    ("run indices", "{distinct} distinct, {min}..{max}".format(**c["run_indices"])),
    ("distinct run digests", c["distinct_digests"]),
    ("runs whose digest differs from `expected`", c["runs_differing_from_expected"]),
    ("configurations differing from the inline reference, per run (min / median / max)", mmm(c["configs_differing_from_reference_per_run"])),
    ("configurations that gave more than one digest", f"{c['configs_with_more_than_one_digest']} of {len(c['per_config'])}"),
    ("of these, without fuzzing", f"{c['unfuzzed_configs_with_more_than_one_digest']} of {c['unfuzzed_configs']}"),
    ("1-minute load average when the run started (min / median / max)", mmm(c["load1_at_run_start"])),
] + [(f"check `{k}`", v) for k, v in c["checks"].items()] + [("control verdict", c["verdict"])]:
    print(f"| {k} | {v} |")
print("\nTable 6")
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
# Notes under Table 2, from the committed per-run table: configurations without any worker chunk, and
# the share of published chunks run by worker threads by the 1-minute load when the run started.
python3 -I -c "
import csv, statistics
rows = [r for r in csv.DictReader(open('docs/benchmarks/results/0004-gate3-runs.tsv'), delimiter='\t') if r['mode'] == 'ordered']
print('gate runs', len(rows), 'configurations with workers but no worker chunk', sum(56 - int(r['parallel_configs_with_worker_chunks']) for r in rows))
share = lambda r: int(r['chunks_by_workers']) / (int(r['chunks_by_workers']) + int(r['chunks_by_callers']))
for lo, hi in [(0, 2), (2, 4), (4, 6), (6, 8), (8, 99)]:
    sel = [share(r) for r in rows if lo <= float(r['load1_start']) < hi]
    if sel:
        print(f'load1 in [{lo}, {hi}): {len(sel)} runs, worker share min / median / max {min(sel):.4f} / {statistics.median(sel):.4f} / {max(sel):.4f}')
"
# Only right after the script ran (the raw output is not committed): the committed control file is
# the raw control output.
cmp docs/benchmarks/results/0004-gate3-control.jsonl target/m0-gate3/raw/control.jsonl && echo identical
```

Output besides Tables 1–6 (the header lines repeat the summary values quoted under Machine,
Toolchain, the load table and Limitations):

```text
Steal: {"note": "/proc/stat aggregate cpu steal, USER_HZ ticks summed over all CPUs", "user_hz": 100, "during_gate_runs": 2137, "during_control_runs": 183}
stderr: {"bytes": 0, "tail": []}
parallel_calls values: [8764]; inline_calls values: [3108]; distinct chunks_by_workers values: 999 in 1000 runs
all 8 variants differ: True; distinct bit patterns incl. documented: 7 of 9; same sign and exponent in all: True
selftest: pass | failures: [] | XXH64 vectors passed: 8 of 8 | target features: {"avx2": true, "fma": true, "bmi2": true, "avx512f": false}
ordered map, swap of items 0 and 1 : d63c5e1fa3b374dc -> 1b8f6f5fcfc28efe
inline chunk order, first 12 of 64: {"none": "0,1,2,3,4,5,6,7,8,9,10,11", "seed_a": "48,54,18,23,30,4,5,55,8,36,53,28", "seed_b": "11,14,35,4,21,40,16,1,5,63,46,19"}
control computed sequentially, chunk order vs reversed: {"chunk_order_bits": "4f0270a6", "reversed_chunk_order_bits": "4f0270a8"}
workload digests: {"ordered_reference": "4cc1c83122511939", "ordered_independent": "4cc1c83122511939", "control_reference": "b743c3f43ad08319", "control_independent": "b743c3f43ad08319"}
gate runs 1000 configurations with workers but no worker chunk 10985
load1 in [4, 6): 299 runs, worker share min / median / max 0.0414 / 0.1864 / 0.2373
load1 in [6, 8): 393 runs, worker share min / median / max 0.0600 / 0.1668 / 0.2370
load1 in [8, 99): 308 runs, worker share min / median / max 0.0586 / 0.1438 / 0.2322
identical
```

## Appendix B: library mutation checks (run from the repository root; produced Table 7, A and B)

The implementer's commands, unchanged. The review ran them at `5c4f7cd`.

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

Output at `5c4f7cd` (2026-12-16 04:35:35–04:36:37 UTC; 1-minute load 4.04 at the start and 8.48 at
the end), besides the two diffs and a dead-code warning for the now-unused `reduce::tree` in
mutant A:

```text
{"mutation": "A", "runs": 30, "distinct_digests": 1, "runs_digest_equals_expected": 0, "runs_reference_equals_independent": 0, "configs_matching_reference_per_run_min_max": [1, 1], "distinct_config_digests": 12}
{"mutation": "B", "runs": 30, "distinct_digests": 30, "runs_digest_equals_expected": 0, "runs_reference_equals_independent": 30, "configs_matching_reference_per_run_min_max": [15, 30], "distinct_config_digests": 873}
```

The implementer's run at `c3bece9` printed the same line for A, and for B 30 distinct digests,
11–26 configurations equal to the reference per run and 923 distinct configuration digests. The
review's first run at `724fca7` printed the same line for A, and for B 30, 14–30 and 872.

## Appendix C: build variants (run from the repository root after the gate script; produced Table 8)

```sh
set -eu
O=target/m0-gate3-variants
mkdir -p "$O"
RUSTFLAGS="-C link-arg=-fuse-ld=lld -C target-cpu=x86-64-v4" \
    cargo build -q --release -p vx-jobs --example determinism_runs --target-dir target/m0-gate3-v4
RUSTFLAGS="-C link-arg=-fuse-ld=lld -C target-cpu=x86-64-v3" \
    cargo build -q -p vx-jobs --example determinism_runs --target-dir target/m0-gate3-dev
V3=target/m0-gate3/release/examples/determinism_runs
V4=target/m0-gate3-v4/release/examples/determinism_runs
DEV=target/m0-gate3-dev/debug/examples/determinism_runs
for v in v3 v4 dev; do
    case $v in v3) b=$V3 ;; v4) b=$V4 ;; dev) b=$DEV ;; esac
    objdump -d "$b" > "$O/$v.dis"
    "$b" --selftest > "$O/$v.selftest.json"
done
for i in $(seq 0 99); do "$V4" --run "$i"; done > "$O/v4.runs.jsonl"
for i in $(seq 0 19); do "$DEV" --run "$i"; done > "$O/dev.runs.jsonl"
python3 -I - "$O" <<'PY'
import json, re, sys
o = sys.argv[1]
insn = re.compile(r"^\s+[0-9a-f]+:\t((?:[0-9a-f]{2} )+)\s*\t(\S.*)$")
for v in ("v3", "v4", "dev"):
    n = evex = zmm = ymm = high = opmask = fma = 0
    for line in open(f"{o}/{v}.dis"):
        m = insn.match(line)
        if not m:
            continue
        n += 1
        text = m.group(2)
        evex += m.group(1).startswith("62 ")
        zmm += "%zmm" in text
        ymm += "%ymm" in text
        high += re.search(r"%[xyz]mm(1[6-9]|2[0-9]|3[01])\b", text) is not None
        opmask += re.search(r"%k[0-7]\b", text) is not None
        fma += text.startswith("vfmadd") or text.startswith("vfmsub") or text.startswith("vfnmadd")
    t = json.load(open(f"{o}/{v}.selftest.json"))
    out = {"variant": v, "instructions": n, "evex_encoded": evex, "zmm": zmm, "ymm": ymm, "xyzmm16_31": high,
           "opmask_k": opmask, "fma": fma, "selftest": t["selftest"], "target_features": t["target_features"],
           "ordered_reference": t["workload_digests"]["ordered_reference"],
           "ordered_independent": t["workload_digests"]["ordered_independent"]}
    if v != "v3":
        r = [json.loads(l) for l in open(f"{o}/{v}.runs.jsonl")]
        out.update({"runs": len(r), "run_indices": [r[0]["run"], r[-1]["run"]],
                    "distinct_digests": sorted({x["digest"] for x in r}),
                    "runs_digest_equals_expected": sum(x["digest"] == x["expected"] for x in r),
                    "runs_reference_equals_independent": sum(x["reference"] == x["independent"] for x in r),
                    "config_results_equal_reference": sum(x["configs_matching_reference"] for x in r),
                    "config_results": sum(x["configs"] for x in r),
                    "runs_with_parallel_calls": sum(x["diag"]["parallel_calls"] > 0 for x in r)})
    print(json.dumps(out))
PY
```

Output at `5c4f7cd` (2026-12-16 04:25:50–04:27:10 UTC, during the recorded gate runs; 1-minute load
5.30 at the start and 7.70 at the end). An instruction counts as EVEX-encoded if its first byte is
`0x62`, which in 64-bit mode is always the EVEX prefix:

```text
{"variant": "v3", "instructions": 94603, "evex_encoded": 0, "zmm": 0, "ymm": 1021, "xyzmm16_31": 0, "opmask_k": 0, "fma": 0, "selftest": "pass", "target_features": {"avx2": true, "fma": true, "bmi2": true, "avx512f": false}, "ordered_reference": "4cc1c83122511939", "ordered_independent": "4cc1c83122511939"}
{"variant": "v4", "instructions": 94209, "evex_encoded": 206, "zmm": 26, "ymm": 830, "xyzmm16_31": 8, "opmask_k": 48, "fma": 0, "selftest": "pass", "target_features": {"avx2": true, "fma": true, "bmi2": true, "avx512f": true}, "ordered_reference": "4cc1c83122511939", "ordered_independent": "4cc1c83122511939", "runs": 100, "run_indices": [0, 99], "distinct_digests": ["ba1830b684d2cbe2"], "runs_digest_equals_expected": 100, "runs_reference_equals_independent": 100, "config_results_equal_reference": 6000, "config_results": 6000, "runs_with_parallel_calls": 100}
{"variant": "dev", "instructions": 105721, "evex_encoded": 0, "zmm": 0, "ymm": 128, "xyzmm16_31": 0, "opmask_k": 0, "fma": 0, "selftest": "pass", "target_features": {"avx2": true, "fma": true, "bmi2": true, "avx512f": false}, "ordered_reference": "4cc1c83122511939", "ordered_independent": "4cc1c83122511939", "runs": 20, "run_indices": [0, 19], "distinct_digests": ["ba1830b684d2cbe2"], "runs_digest_equals_expected": 20, "runs_reference_equals_independent": 20, "config_results_equal_reference": 1200, "config_results": 1200, "runs_with_parallel_calls": 20}
```

## Appendix D: verdict-logic mutation checks (run from the repository root; produced Table 7, P and H)

```sh
set -eu
M=$(mktemp -d)
for m in P H; do
  mkdir -p "$M/$m/crates" "$M/$m/.cargo" "$M/$m/tools"
  cp Cargo.toml rust-toolchain.toml rustfmt.toml "$M/$m/"
  cp .cargo/config.toml "$M/$m/.cargo/"
  cp -r crates/vx-jobs "$M/$m/crates/"
  cp -r tools/m0 "$M/$m/tools/"
done
git show c3bece9:tools/m0/gate3-jobs-1000.sh > "$M/P/tools/m0/gate3-c3bece9.sh"
python3 -I - "$M" <<'PY'
import sys
M = sys.argv[1]
def mutate(path, old, new):
    s = open(path).read()
    assert s.count(old) == 1, old
    open(path, "w").write(s.replace(old, new))
# P: no call is ever published; every call runs inline on the caller (right results, no parallelism).
mutate(M + "/P/crates/vx-jobs/src/pool.rs",
       "    fn parallel(&self) -> bool {\n        self.workers > 0\n",
       "    fn parallel(&self) -> bool {\n        false\n")
# H: helpers never report the chunks they finished, so the owner waits forever (lost completion).
mutate(M + "/H/crates/vx-jobs/src/raw.rs",
       "    fn complete(&self, k: usize, is_owner: bool) {\n",
       "    fn complete(&self, k: usize, is_owner: bool) {\n        if !is_owner {\n            return;\n        }\n")
PY
for m in P H; do
  (cd "$M/$m" && git init -q && git add -A && git -c user.name=review -c user.email=review@invalid commit -qm "mutant $m")
done
# P with the script as of c3bece9 and with this commit's script; H with this commit's script.
(cd "$M/P" && RUNS=30 CONTROL_RUNS=30 RESULTS_DIR=res-c3bece9 bash tools/m0/gate3-c3bece9.sh > out-c3bece9.txt 2> /dev/null && s=0 || s=$?; echo "P, script of c3bece9: exit $s")
(cd "$M/P" && RUNS=30 CONTROL_RUNS=30 RESULTS_DIR=res bash tools/m0/gate3-jobs-1000.sh > out.txt 2> /dev/null && s=0 || s=$?; echo "P, this script: exit $s")
(cd "$M/H" && RUNS=3 CONTROL_RUNS=2 PROCESS_TIMEOUT=20 RESULTS_DIR=res bash tools/m0/gate3-jobs-1000.sh > out.txt 2> /dev/null && s=0 || s=$?; echo "H, this script: exit $s")
python3 -I - "$M" <<'PY'
import json, sys
M = sys.argv[1]
for case, d, res in (("P, script of c3bece9", "P", "res-c3bece9"), ("P, this script", "P", "res"), ("H, this script", "H", "res")):
    s = json.load(open(f"{M}/{d}/{res}/0004-gate3-summary.json"))
    g, c = s["gate_runs"], s["control_runs"]
    print(json.dumps({
        "case": case, "verdict": s["verdict"], "gate": g["verdict"],
        "gate_failed_checks": [k for k, v in g.get("checks", {}).items() if not v],
        "gate_runs": g["runs"], "gate_exit_statuses": g.get("exit_statuses"), "distinct_digests": g["distinct_digests"],
        "digests": list(g["digest_counts"]),
        "worker_chunk_configs": g["diag"]["parallel_configs_with_worker_chunks_total"],
        "control": c["verdict"], "control_distinct_digests": c["distinct_digests"], "control_runs": c["runs"],
        "control_run_indices": c.get("run_indices", "one per process (0.." + str(c["runs"] - 1) + ")")}))
PY
rm -rf "$M"
```

Output at `5c4f7cd` (2026-12-16 04:28:06–04:31:02 UTC; 1-minute load 7.23 at the start and 7.92 at
the end):

```text
P, script of c3bece9: exit 0
P, this script: exit 1
H, this script: exit 1
{"case": "P, script of c3bece9", "verdict": "pass", "gate": "pass", "gate_failed_checks": [], "gate_runs": 30, "gate_exit_statuses": null, "distinct_digests": 1, "digests": ["ba1830b684d2cbe2"], "worker_chunk_configs": 0, "control": "detected nondeterminism", "control_distinct_digests": 30, "control_runs": 30, "control_run_indices": "one per process (0..29)"}
{"case": "P, this script", "verdict": "fail", "gate": "fail", "gate_failed_checks": ["parallel_calls_published_in_every_run", "workers_ran_chunks_in_every_config_with_workers"], "gate_runs": 30, "gate_exit_statuses": {"0": 30}, "distinct_digests": 1, "digests": ["ba1830b684d2cbe2"], "worker_chunk_configs": 0, "control": "did NOT detect nondeterminism", "control_distinct_digests": 1, "control_runs": 30, "control_run_indices": {"distinct": 1, "min": 0, "max": 0}}
{"case": "H, this script", "verdict": "fail", "gate": "fail", "gate_failed_checks": ["every_process_exited_0_with_a_record", "exactly_1_distinct_run_digest", "digest_equals_expected_in_every_run", "expected_identical_in_every_run", "reference_equals_independent_in_every_run", "every_config_digest_equals_reference", "parallel_calls_published_in_every_run", "workers_ran_chunks_in_every_config_with_workers"], "gate_runs": 3, "gate_exit_statuses": {"124": 3}, "distinct_digests": 0, "digests": [], "worker_chunk_configs": 0, "control": "did NOT detect nondeterminism", "control_distinct_digests": 0, "control_runs": 2, "control_run_indices": {"distinct": 1, "min": 0, "max": 0}}
```

## Appendix E: review history and the low-load re-run (run from the repository root; produced Table 9 and the Table 2 note)

```sh
python3 -I - <<'PY'
import json, subprocess
d = "docs/benchmarks/results"
old = json.loads(subprocess.run(["git", "show", f"b42f0fe:{d}/0004-gate3-summary.json"],
                                capture_output=True, text=True, check=True).stdout)
runs = [("implementer", old), ("review re-run, unchanged script", json.load(open(f"{d}/0004-gate3-rerun-724fca7-summary.json"))),
        ("recorded (this record)", json.load(open(f"{d}/0004-gate3-summary.json")))]
print("| run | commit | start (UTC) | gate processes (exit 0) | distinct digests | digest | runs = expected | reference = independent | 1-minute load at gate process start | control processes | control `--run` | control distinct digests | verdict |")
print("|---" * 13 + "|")
for name, s in runs:
    g, c = s["gate_runs"], s["control_runs"]
    ctl = "0 (all)" if s["parameters"].get("CONTROL_RUN_INDEX") == 0 else "0..{}".format(c["runs"] - 1)
    print(f"| {name} | `{s['git']['commit'][:7]}` | {s['time_utc']['start'][11:19]} | {g['runs']} ({g['runs_exit_ok']}) | "
          f"{g['distinct_digests']} | `{', '.join(g['digest_counts'])}` | {g['runs_digest_equals_expected']} | "
          f"{g['runs_reference_equals_independent']} | {'{min} / {median} / {max}'.format(**g['load1_at_run_start'])} | "
          f"{c['runs']} ({c['runs_exit_ok']}) | {ctl} | {c['distinct_digests']} | {s['verdict']} |")
print("selftest output identical in all three:", len({json.dumps(s["selftest"], sort_keys=True) for _, s in runs}) == 1)
print("configuration list identical in all three:", len({json.dumps(s["configs"], sort_keys=True) for _, s in runs}) == 1)
print("sources unchanged at start:", [s["git"]["source_changes_at_start"] for _, s in runs])
PY
# The deterministic output line of the gate runs (all fields except run, sched and diag) is the same
# in the implementer's run and in this record.
git show b42f0fe:docs/benchmarks/results/0004-gate3-distinct-lines.jsonl | cmp - docs/benchmarks/results/0004-gate3-distinct-lines.jsonl && echo "distinct-lines file identical"
# The fuzz seeds of the 1,000 gate runs are distinct (needs the gate binary, built by the script).
for i in $(seq 0 999); do target/m0-gate3/release/examples/determinism_runs --list-configs --run "$i"; done |
  python3 -I -c "
import json, sys
seeds = [c['fuzz_seed'] for line in sys.stdin for c in json.loads(line) if c['fuzz']]
print('fuzz seeds', len(seeds), 'distinct', len(set(seeds)))
"
# Worker share at low load in the review's re-run of the unchanged script.
python3 -I -c "
import csv, statistics
rows = [r for r in csv.DictReader(open('docs/benchmarks/results/0004-gate3-rerun-724fca7-runs.tsv'), delimiter='\t') if r['mode'] == 'ordered']
share = lambda r: int(r['chunks_by_workers']) / (int(r['chunks_by_workers']) + int(r['chunks_by_callers']))
sel = [share(r) for r in rows if float(r['load1_start']) < 2.5]
print(f'{len(sel)} runs at 1-minute load below 2.5 (lowest {min(float(r[\"load1_start\"]) for r in rows)}): worker share min / median / max {min(sel):.4f} / {statistics.median(sel):.4f} / {max(sel):.4f}')
"
```

Output besides Table 9:

```text
selftest output identical in all three: True
configuration list identical in all three: True
sources unchanged at start: [0, 0, 0]
distinct-lines file identical
fuzz seeds 32000 distinct 32000
50 runs at 1-minute load below 2.5 (lowest 1.72): worker share min / median / max 0.0736 / 0.2064 / 0.2225
```
