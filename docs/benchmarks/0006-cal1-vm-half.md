# B-0006: CAL-1, the VM half (M0 exit gate 5)

**Question:** CAL-1 (ACCEPTANCE §1.6, ADR 0004 §6, SYN §3.2) runs one suite of single-threaded
kernels on this VM and on tier PCs. The per-kernel time ratios give a per-tier conversion factor
with a range, which turns core-ms measured here into tier units. This record covers the VM half:
the suite, its correctness checks, the counter records, the wall protocol, the factor definition,
and instructions for the owner's hardware run.

**Status (read first):**

| part | state |
|---|---|
| Kernel suite (`crates/vx-bench/examples/cal1.rs`): 8 kernels, goldens, reference tests | done |
| icount (cachegrind, LL 32 MiB, N = 16), run twice | **recorded**: both runs identical in every field |
| alloc mode | **recorded**: 0 allocations in every measured loop |
| Wall time on this VM | **not measured (VM loaded)**: the script refused with exit 3 at 1-minute load 8.89 |
| Wall path of `tools/m0/gate5-cal1.sh` | tested on the loaded VM with a test hook: 3 full-protocol passes, then the final check rejected the session by the load rule (exit 4) and nothing was recorded |
| Wall time on the owner's PC | not measured; instructions below (owner run) |
| Wall time on the LOW and MID reference PCs | not measured (M8) |
| Conversion factor | defined below as a **proposal for the M8 ADR**; not computed, because no wall half exists yet |

M0 exit gate 5 is therefore **partially done**: the VM wall half still has to be run with
`tools/m0/gate5-cal1.sh` when the VM is idle.

**Date:** 2026-12-16. Wall attempt started 04:36:39 UTC (refused); counter runs
04:36:58–04:41:33 UTC.

**Machine:** cloud VM (`systemd-detect-virt`: docker; cpuinfo `hypervisor` flag set).
- CPU: 4 vCPU Intel Xeon @ 2.10 GHz (family/model/stepping **6/207/2**), 1 thread per core,
  AVX-512. `lscpu`: L1d 48 KiB, L2 2 MiB per core; L3 260 MiB (1 instance). `/proc/cpuinfo`
  cache size 266240 KB.
- 15.71 GiB RAM. Linux 6.18.44, clocksource `tsc`, transparent huge pages `madvise`.
- **The VM host CPU changed between sessions.** B-0002 (2026-12-15) recorded 6/173/1 @ 2.30 GHz
  with 504 MiB of L3; ACCEPTANCE §1.6 quotes that machine. A CAL-1 factor is valid only for VM
  measurements on the host CPU it was measured on (see "Conversion factor").

**Toolchain:** rustc 1.97.0 (2d8144b78 2026-07-07), release profile (opt-level 3, thin LTO,
codegen-units 1), `target-cpu=x86-64-v3` (AVX2, FMA, BMI2; no AVX-512 target features),
valgrind-3.22.0, Python 3.13.18 (standard library only, for the checks).

**Git commit of the measured binary:** `84fe9c87628e6ca2cec640998e4f05239848328f`,
`dirty: false` in all 48 records.

**Scope:** single-threaded CPU kernels only. Multi-core scaling (B-PAR-1), GPU timings and frame
times are out of scope. CAL-1's factor converts times; it does not validate any budget by
itself.

## The kernels

Every kernel builds its input from a fixed seed (SplitMix64 from `vx_bench::rng`, seeds
`0xCA11_0001`–`0xCA11_0008`) with a fixed size. Each kernel:

1. checks the **fingerprint of its input** against a compiled-in golden before it is measured;
2. checks the **checksum of its first iteration** against a compiled-in golden;
3. checks invariants **after** the measurement: the state equals its initial state, or the state
   predicted in closed form from the number of iterations run, or the outputs of a simple
   reference implementation run during setup;
4. panics on any mismatch. The child process then fails and vx-bench records nothing.

So equal checksums across runs, modes, builds and machines are enforced by every invocation, not
only by the tests. `cal1 --goldens` prints the computed and golden values. The 16 unit tests
compare every kernel with a simple reference (per-voxel popcount, a naive chase, the closed-form
stream sum, a dense RLE decoder, a scalar f32 loop in the same evaluation order, a dense
128³ voxel world). They run in the test profile (opt-level 1) and in release (opt-level 3), so
both optimisation levels reproduce the goldens.

Each kernel is registered as an A/A pair: `bench_ab` with the same function for both arms. In
wall mode the arms are interleaved ABAB, so every session carries its own noise check.

| id | one iteration | working set | stresses | input fingerprint | first checksum |
|---|---|---|---|---|---|
| `cal1/popcount` | 1,024 brick masks of 512 bits (8 × `u64`): solid voxels, exposed +x/+y/+z faces, overlap with a second mask set | 128 KiB | popcount, shifts, masks; L2 | `0xb48201d3e9785f85` | `0x07cd84760283e114` |
| `cal1/chase-4m` | 65,536 dependent loads through one random cycle (Fisher–Yates) of 2^20 `u32` | 4 MiB | load latency, TLB | `0x683024273c3e8de3` | `0x0000000000026da6` |
| `cal1/chase-64m` | the same over 2^24 `u32` | 64 MiB | load latency beyond a LOW CPU's L3, TLB | `0x01b08ee7a952b43c` | `0x00000000001bc345` |
| `cal1/stream-256m` | read-modify-write sweep `x += K` with a running sum over 2^25 `u64` | 256 MiB | memory bandwidth (read and write) | `0x24cdea5554cb6e67` | `0x1a33020b27000000` |
| `cal1/branchy-rle` | decode 4,096 run-length-encoded voxel columns of height 256 (1- and 2-byte tokens): material histogram, column tops, air-to-solid events | 162 KiB | data-dependent branches, scalar integer code | `0x6c52f63dcb5d4e37` | `0x0be73197f2ea735b` |
| `cal1/f32-l1` | 64 passes of `z = a·x + y` and `Σ z·w` over 1,024 `f32`, 16 fixed lanes, fixed reduction tree | 16 KiB | auto-vectorised f32 mul/add; L1 | `0x6767a1ffb9fbf923` | `0x000000004511cf65` |
| `cal1/f32-l2` | 8 passes over 8,192 `f32` (same element count) | 128 KiB | the same from L2 | `0x57d0cfe5273041a1` | `0x00000000c42d5696` |
| `cal1/voxel-edit` | 16 sphere carve/fill edits (r = 3–10) on a 128³ world of 4,096 bricks found through an open-addressing hash table, then undo from a log | 424 KiB (352 KiB world and table + up to 72 KiB undo log) | mixed: hashing and probing, integer sqrt, branches, mask ops, popcount | `0xf851f1c526408133` | `0x1af65fda1ca9ee06` |

Notes:
- The working sets are the `working_set_bytes` parameter of each record. The chase kernels also
  keep the visiting order (4 and 64 MiB) for their post-checks; the measured loop does not read
  it.
- The f32 kernels fix the evaluation order (16 lanes, then a fixed tree; ADR 0002 §3), and Rust
  never contracts `a * b + c` into FMA, so their checksums do not depend on the vector width. The
  test `f32_kernels_match_scalar_reference_bit_for_bit` compares them with a scalar loop in the
  same order and passes at opt-level 1 and 3 (AVX2 code in the release build). An AVX-512 build
  was not run (see Limitations).
- **Codegen of the measured x86-64-v3 binary** (`objdump -d -C`; command in the appendix):
  - `cal1::axpy`: 4 `vmulps` and 4 `vaddps` on `ymm`; `cal1::dot16`: 10 `vmulps` and 10 `vaddps`
    on `ymm`; no `vfmadd` in either.
  - Popcount kernel: 92 `vpshufb` (vectorised popcount) and 10 scalar `popcnt`.
  - RLE kernel: 16 jump instructions and no `cmov`, so its data-dependent choices are real
    branches.
  - Voxel-edit kernel: 8 `popcnt` and no `sqrt` instruction (the square root is integer
    `isqrt`).
  - No `zmm` register anywhere in these functions.
- **Size against this VM's caches:** 256 MiB is about this host's L3 (260 MiB), so on this VM
  `stream-256m` is not clearly beyond the last-level cache. On the tier PCs (9–16 MB of L3 on LOW
  [RECALLED c-skep H1]) it is far beyond. The ratio for this kernel therefore also contains a
  cache-size effect. `chase-64m` is beyond the L3 of the tier PCs but not of this VM.

## Method

**icount** (ADR 0004 §4, ADR 0019 L18): `valgrind --tool=cachegrind --cache-sim=yes`, I1 and
D1 `32768,8,64`, LL pinned to the 32 MiB preset `33554432,16,64`, and the iteration count pinned
to N = 16. Runs at N, 2N and 3N give per-iteration values (`per_iter` = window N..2N) and a check
window (`per_iter_check` = 2N..3N). The whole run was done twice. The script compares the two
runs field by field.

**alloc:** in-process with the counting allocator; 10 iterations after 1 warm-up iteration.

**Wall** (when the VM is idle; ADR 0004 §5):
- the script first requires the 1-minute load to stay ≤ 1.5 for 60 s, sampled every 5 s, and
  exits with status 3 otherwise;
- full protocol: warm-up ≥ 1 s and ≥ 10 iterations, 30 samples of ≥ 1 ms, 5 invocations per arm,
  ABAB interleaving;
- 3 passes over all 8 kernels, each pinned with `taskset -c 3`;
- per kernel: 3 passes × 2 arms × 5 invocations = 30 per-invocation medians;
- the load is re-checked before each pass (exit 4 if it exceeds 1.5). The finished file must
  pass `check-wall`: 48 records, full protocol, ABAB, clean committed build, pinned to CPU 3, and
  every record started at load ≤ 1.5 (from vx-bench's own `/proc/loadavg` reading). Otherwise the
  file is moved out of `docs/benchmarks/results`.

### Commands (exact, from the repository root)

```sh
tools/m0/gate5-cal1.sh             # wall half: refused, exit status 3 (VM loaded)
tools/m0/gate5-cal1.sh counters    # icount twice + alloc: exit status 0
```

`tools/m0/gate5-cal1.sh counters` ran these commands:

```sh
RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld" \
    cargo build --release --locked -p vx-bench --example cal1 --target-dir target/x86-64-v3
# twice, appending to the same file
target/x86-64-v3/release/examples/cal1 --mode icount --ll 32m --icount-iters 16 --out docs/benchmarks/results/0006-cal1-icount.jsonl
target/x86-64-v3/release/examples/cal1 --mode alloc --out docs/benchmarks/results/0006-cal1-alloc.jsonl
```

Then it compared lines 1–16 (run 1) with lines 17–32 (run 2), and checked the alloc counters.
`tools/m0/gate5-cal1.sh` (wall) would run, after its idle check:

```sh
# 3 times
taskset -c 3 target/x86-64-v3/release/examples/cal1 --mode wall --invocations 5 --out docs/benchmarks/results/0006-cal1-wall.jsonl
taskset -c 3 target/x86-64-v3/release/examples/cal1 --cpuid docs/benchmarks/results/0006-cal1-wall-cpuid.json
```

## Results: icount

Per-iteration values of arm A in run 1. Arm B is identical in all 8 pairs, and run 2 is identical
to run 1.

| kernel | Ir/iter | Dr/iter | Dw/iter | L1 misses/iter (I1mr+D1mr+D1mw) | LL misses/iter, window N..2N | LL misses/iter, window 2N..3N | Ir exact (N/2N/3N linear) |
|---|---|---|---|---|---|---|---|
| `cal1/popcount` | 128835.0 | 20751.0 | 4106.0 | 2054 | 0 | 0 | true |
| `cal1/chase-4m` | 221194.0 | 65538.0 | 3.0 | 65058.375 | 0 | 0 | true |
| `cal1/chase-64m` | 221194.0 | 65538.0 | 3.0 | 65508.0625 | 34191.625 | 34211.75 | true |
| `cal1/stream-256m` | 31457317.0 | 8388610.0 | 8388611.0 | 4194307 | 4194307 | 4194307 | true |
| `cal1/branchy-rle` | 1649301.0 | 168780.0 | 28040.0 | 2598 | 0 | 0 | true |
| `cal1/f32-l1` | 65179.0 | 34185.0 | 8712.0 | 0 | 0 | 0 | true |
| `cal1/f32-l2` | 60139.0 | 32953.0 | 8264.0 | 20561 | 0 | 0 | true |
| `cal1/voxel-edit` | 335792.0 | 30066.0 | 12290.0 | 786 | 0 | 0 | true |

Checks (script output and the independent jq checks in the appendix):
- `check-icount: … 16 records each; harness, counters, per_iter, per_iter_check, ab identical in
  every record; arms A and B identical; ir_exact everywhere: ok`.
- jq, independently: `id`, `arm`, `command`, `harness`, `counters`, `per_iter`, `per_iter_check`,
  `ab`, `params` and `git` are identical between run 1 and run 2 in all 16 records.
- Within each run, `per_iter` and `per_iter_check` are equal between arms in 8/8 pairs. Every
  arm-B A/A ratio is exactly 1.0. Arm B's raw N.Ir total exceeds arm A's by exactly 3 in every
  pair (arm-dependent start-up code, as in B-0002; the N/2N/3N subtraction cancels it).
- All 32 records: commit `84fe9c8…`, `dirty: false`, cpu_id 6/207/2, LL `33554432,16,64`,
  N = 16. The 1-minute load was 8.52–12.5 (icount does not depend on load).

## Results: alloc

16 records (8 kernels × 2 arms). `allocs`, `deallocs`, `reallocs`, `bytes_allocated`,
`bytes_freed` and `peak_live_bytes_above_start` are 0 in every record (`check-alloc: … ok`).
The measured loops do not allocate, so allocator speed does not enter the factor.

## Results: wall — not measured (VM loaded)

- `tools/m0/gate5-cal1.sh` at 04:36:39 UTC, on the clean tree at commit `84fe9c8`:
  `/proc/loadavg` was `8.48 6.32 6.82` before the build. After the build, the idle check refused
  at its first sample:
  `refusing to run: the 1-minute load is 8.89 (> 1.5) after 0 s of the 60 s idle check
  (ADR 0004 §5)`. Exit status 3. Nothing was written.
- The load came from other processes on the same 4 vCPUs: other agents' test binaries and
  `rustc` (`ps` at 04:43 UTC).
- **Smoke run (not a result):** `tools/m0/gate5-cal1.sh smoke DIR` ran at 04:38 UTC on commit
  `84fe9c8` at 1-minute load 8.45–8.77. It used a reduced protocol (warm-up 100 ms, 5 samples,
  2 invocations per arm) into a scratch directory outside the repository. It showed that the
  wall path works end to end:
  - `--goldens`: 8/8 ok;
  - `--cpuid`: 6/207/2;
  - `check-wall` with the reduced protocol, 16 records, `pinned_cpu` 3: ok;
  - `summary` ran;
  - `selftest-factor`: a file against itself gives exactly 1.0, against a 2× copy 2.0, inverse
    0.5.

  Its timings are **not recorded** here, because they come from a reduced protocol on a loaded
  VM.
- The script's other refusals, run at about 04:45 UTC with the script of commit `84fe9c8` (the
  smoke records above as input where one is needed):
  - exit 2 for uncommitted changes (`wall`, with this document not yet committed), for an
    existing output file (`counters` after the counter runs), for a run from a subdirectory, for
    a smoke directory under `docs/benchmarks/results` (nothing was created there), and for an
    unknown subcommand, an extra argument and an unknown `factor` flag;
  - `factor` in strict mode on the reduced-protocol smoke records: exit 1 (`reduced protocol`);
    with `--smoke`: exit 0.

- **The full wall path, tested on the loaded VM (not a result).** The test hook `CAL1_LOADAVG`
  pointed the script's own idle and per-pass checks at a file reading load 0.10, so the script
  went past its idle check on the real, loaded VM. Both runs used `TMPDIR` in a scratch directory:
  - Run 1, 04:46:56–04:53:25 UTC, commit `1ef0a76`. The script ran 3 full-protocol passes: 48
    records, ABAB, 5 invocations per arm, `pinned_cpu` 3. `check-wall` rejected them with exit 1
    (`not a clean committed build`). This document was edited in the worktree during the run, so
    the records carry `dirty: true`. The file was moved out of `docs/benchmarks/results`.
  - Run 2, 05:01:58–05:08:23 UTC, commit `cbff47e`, tree unchanged during the run. The script
    wrote 48 records: full protocol, ABAB, 5 invocations per arm, `dirty: false`, `pinned_cpu` 3,
    cpu_id 6/207/2. `check-wall` passed every structural check and then rejected the session with
    exit 4: `the load rule (ADR 0004 §5) rejects this session`, because vx-bench's own
    `/proc/loadavg` readings at the record starts were 8.24–10.7. The file was moved out of
    `docs/benchmarks/results`.

  So the hook cannot make a loaded run pass, and a rejected run leaves nothing in the results
  directory. The timings of both runs are **not recorded**. What remains untested is a run that
  passes the load rule, which needs an idle VM.

## Conversion factor (proposal for the M8 ADR)

Not adopted. It is implemented as `tools/m0/gate5-cal1.sh factor VM_WALL.jsonl PC_WALL.jsonl`,
and the M8 ADR decides.

**Definitions.** For a machine M (the VM or a PC) and a kernel k, the wall records hold
per-invocation medians m(M, k, i) in ns per iteration. Arms A and B run the same function, so
they are pooled. A full session has 30 per kernel (3 passes × 2 arms × 5 invocations).

- t(M, k) = median over i of m(M, k, i). This is ADR 0004 §5's point estimate, the median of
  per-invocation medians, pooled over the passes.
- f(k) = t(PC, k) / t(VM, k), the per-kernel ratio. f(k) < 1 means the PC is faster.
- **Factor F = median of f(k) over the 8 kernels** (the mean of the 4th and 5th smallest).
- **Range [min f(k), max f(k)]:** the spread across bottleneck types. This is the "range" of
  ACCEPTANCE §1.6.
- **Envelope:** [min over k of min_i m(PC) / max_i m(VM), max over k of max_i m(PC) / min_i m(VM)].
  It adds invocation-to-invocation noise on both machines and is reported as an outer bound.

**Direction:** t_tier ≈ F · t_VM (ACCEPTANCE §1.6: "a time multiplied by the LOW factor is in LOW
units").

**Proposed use for a row marked "unvalidated (CAL-1)"** with a threshold T and a VM measurement
t_VM:
- pass if max f(k) · t_VM ≤ T;
- fail if min f(k) · t_VM > T;
- otherwise inconclusive until measured on the tier hardware.

A row may use a single kernel's f(k) instead of the range only with evidence that its bottleneck
matches that kernel, for example an icount profile dominated by dependent misses for
`chase-64m`. That is an option for the ADR, not part of this proposal.

**Why the median and the min–max range:**
- The kernels have deliberately different bottlenecks.
- One kernel can move a mean a lot; `stream-256m`, for example, also measures the L3 size
  difference noted above. The median moves less.
- The range keeps the extremes visible, and the pass/fail rule uses them, so the median never
  hides a slow class of work.
- Options for the ADR to weigh:
  - the geometric mean (SPEC-style);
  - a weighted mean with weights from the engine's measured instruction mix (no evidence for
    such weights exists yet);
  - per-class factors.

**Validity conditions** (the script enforces 1–3; the strict mode is the default):
1. Same kernels and parameters on both machines. The `params`, including both goldens, must be
   equal for every kernel, so a PC run of a different suite version is rejected.
2. Release, x86-64-v3, no AVX-512 target features on both machines. Full protocol on both. The
   VM records must start at 1-minute load ≤ 1.5. A missing load reading, as on Windows, is
   accepted, and the owner checklist covers the PC.
3. All VM records come from **one host cpu_id**. The factor applies only to VM measurements made
   on that cpu_id. When the VM's host CPU changes, as it did between B-0002 and this record
   (6/173/1 → 6/207/2), the VM half is re-run before converting new measurements. Each
   vx-bench record carries `machine.cpu_id`, so tooling can check this.
4. Single-threaded times only. Multi-core budgets also need B-PAR-1's scaling.
5. A tier factor comes from that tier's reference PC (ACCEPTANCE §1.2). The owner's PC is not a
   tier reference machine (AGENTS.md §3), so its factor is an **owner-PC factor**. It is useful
   to rehearse the hardware half and to check the Windows path, but it is not the LOW or MID
   factor of M8.

## Owner run: the hardware half on Windows 11 (i7-13700K)

This is for the owner's test machine (AGENTS.md §3): Intel Core i7-13700K (8 P-cores + 8 E-cores,
AVX2, no AVX-512), Windows 11, built from source with the owner's Rust installation. It uses
`cmd.exe` and needs no PowerShell, `taskset` or `/proc`.

**What works on Windows** (checked by reading the code and by
`cargo check --workspace --all-targets --target x86_64-pc-windows-gnu` here; **the Windows binary
has not been linked or run here**, because this container has no Windows linker or Wine):
- wall mode re-executes the benchmark binary (`std::env::current_exe`) as child processes and
  passes results back through stdout; its only Linux-specific reads are the machine and
  environment fields below, which degrade;
- `.cargo/config.toml` builds the Windows targets with `target-cpu=x86-64-v3`, so the records
  carry `target_cpu: x86-64-v3` (needed by `factor`);
- vx-bench's machine and environment fields are read from `/proc`. On Windows they degrade to
  `"unknown"`, 0, empty or `null` (`cpu`, `cpu_id`, `cores`, `flags`, `ram_gb`, the load
  averages, `steal_ticks`, `pinned_cpu`, `cpus_allowed`), and `systemd-detect-virt` reads as
  unavailable. Nothing fails.
  `cal1 --cpuid` fills the gap: it reads the CPU with the CPUID instruction (vendor, brand,
  family/model/stepping, hybrid flag, core type of the CPU it runs on, runtime features);
- `git` fields need `git` on `PATH`;
- icount mode needs valgrind and exits with an error on Windows; it is not needed there.

**Steps** (from the repository root, in `cmd.exe`, with no other heavy programs running and the
PC on its usual power plan; a desktop on AC power):

```bat
git rev-parse HEAD
git status --porcelain
set RUSTFLAGS=
cargo build --release --locked -p vx-bench --example cal1
target\release\examples\cal1.exe --goldens
echo %ERRORLEVEL%
start "" /b /wait /affinity 4 target\release\examples\cal1.exe --cpuid docs\benchmarks\results\owner-cal1-cpuid.json
for /L %i in (1,1,3) do start "" /b /wait /affinity 4 target\release\examples\cal1.exe --mode wall --invocations 5 --out docs\benchmarks\results\owner-cal1-wall.jsonl
find /c /v "" docs\benchmarks\results\owner-cal1-wall.jsonl
powercfg /getactivescheme
```

Notes:
- `git status --porcelain` should print nothing. The records carry `git.dirty`. Files under
  `docs\benchmarks\results` do not count as changes, which is why the outputs go there.
- `set RUSTFLAGS=` clears any `RUSTFLAGS`, which would replace the x86-64-v3 flags of
  `.cargo/config.toml`.
- `--goldens` must print 8 lines with `"ok":true`, and `echo %ERRORLEVEL%` must print 0. If not,
  stop and send the output: the PC computes different results and no timing is valid.
- `start "" /b /wait /affinity 4` runs the program in the same window, waits for it, and pins it
  to logical CPU 2 (affinity mask 0x4). Windows documents that child processes inherit the
  process affinity mask, so the measuring child processes run on that CPU too (not tested
  here).
- On the i7-13700K, Windows usually numbers the P-core threads 0–15 (not verified here). Check
  the `--cpuid` output: `core_type_of_this_cpu` must say `performance core`.
  - If it says `efficiency core`, use another mask (for example `/affinity 1` for CPU 0) and say
    which.
  - Each wall record's `stderr_tail` also contains `cal1: CPUID core type at child start: …` from
    the last measuring process of that arm.
- The `for` line runs 3 passes (type it as is at the prompt; in a `.bat` file write `%%i`). The
  `find` line must report **48** lines (8 kernels × 2 arms × 3 passes). Fewer means a pass
  failed; scroll back for the error.
- How long it takes: on this VM, under load, the 3 passes of test run 2 above took about
  5 minutes (record timestamps 05:02:58–05:08:12 UTC). This is an operational note, not a
  benchmark result. Expect minutes, not hours.

**What to send back:**
1. `docs\benchmarks\results\owner-cal1-wall.jsonl` (48 lines);
2. `docs\benchmarks\results\owner-cal1-cpuid.json`;
3. the printed output of `git rev-parse HEAD`, `git status --porcelain`, `--goldens` and
   `powercfg /getactivescheme`;
4. a note of anything else that was running, and the affinity mask if it was not 4.

**What the lead does with it:**
- `tools/m0/gate5-cal1.sh summary owner-cal1-wall.jsonl` describes the set.
- Once the VM wall half exists,
  `tools/m0/gate5-cal1.sh factor docs/benchmarks/results/0006-cal1-wall.jsonl owner-cal1-wall.jsonl`
  gives the owner-PC factor, range and envelope.
- The result goes into a new benchmark record with the owner's machine description. The owner's
  files are committed unchanged under `docs/benchmarks/results/`.

## Interpretation

1. **The suite is deterministic and self-checking.**
   - Instruction counts and all simulated cache events are identical between the two runs and
     between the A/A arms. N/2N/3N is exactly linear in Ir for every kernel.
   - Each kernel's input fingerprint and first checksum matched the goldens in every invocation
     (otherwise the record would not exist).
   - The A/A Ir fence for this suite is 0.
2. **The kernels stress what they claim** (simulated caches: 32 KiB L1, 32 MiB LL):
   - `chase-4m` has 65,058 L1 misses per iteration for 65,538 data reads (almost every load
     misses) and no LL misses.
   - `chase-64m` has 34,192 LL misses per iteration for its 65,536 dependent loads (52 %).
   - `stream-256m` misses both levels once per 64-byte line (4,194,307 ≈ 2^22 per iteration).
   - `f32-l1` has no L1 misses; `f32-l2` has 20,561 L1 misses per iteration and none in LL.
   - `popcount`, `branchy-rle` and `voxel-edit` have no LL misses (2,054, 2,598 and 786 L1
     misses per iteration).

   Cachegrind does not simulate prefetchers, branch prediction (not enabled here), SIMD width or
   memory-level parallelism (ADR 0004 §4), so these counts describe the working sets, not the
   speed.
3. **Miss counts are window-dependent for stateful kernels.** The `chase-64m` LL misses are
   34,191.625 in window N..2N and 34,211.75 in 2N..3N, because the chase position carries over
   between iterations (as in B-0002). Miss baselines for this suite are only comparable at
   N = 16; the gate already marks different N as incomparable.
4. **No conversion factor exists yet.** Every core-ms threshold in ACCEPTANCE stays
   "unvalidated (CAL-1)".

## Limitations and not measured

- **Wall time on this VM: not measured (VM loaded).** Without it no factor can be computed, even
  after the owner's run.
- The Windows path has not been built or run here (no Windows linker or Wine in the container).
  Only `cargo check` for `x86_64-pc-windows-gnu` passes.
- Single session, single day. The A/A history that B-STAT-1 asks for does not exist for these
  kernels.
- On this VM, 256 MiB ≈ L3 (260 MiB). Cache sizes, TLB sizes and page handling differ between
  the machines (this VM: transparent huge pages in `madvise` mode; Windows: 4 KiB pages unless
  large pages are requested), and the chase and stream ratios include those differences.
- The VM's vCPUs are 1 thread per core as seen by the guest; the host's SMT use is unknown. On
  the i7-13700K the pinned P-core thread shares its core with a sibling thread, and
  `start /affinity` restricts only the benchmark, so other processes may run on the sibling.
- No branch-misprediction counts (cachegrind `--branch-sim` was not enabled), and no hardware
  performance counters (not used).
- The goldens were checked on x86-64 only (x86-64-v3 builds at opt-level 1 and 3). The AVX-512
  build variant was not run for this suite (B-DET-2 covers build variants).

## Raw data

- `results/0006-cal1-icount.jsonl`: 32 records. Lines 1–16 are run 1, lines 17–32 run 2, each
  8 kernels × arms A, B. Raw cachegrind totals at N, 2N and 3N are in `counters`.
- `results/0006-cal1-alloc.jsonl`: 16 records.
- `results/0006-cal1-wall.jsonl` and `results/0006-cal1-wall-cpuid.json`: **do not exist yet**
  (wall half not measured).

## Appendix: analysis commands (run from the repository root; produced every table and check above)

```sh
I=docs/benchmarks/results/0006-cal1-icount.jsonl
A=docs/benchmarks/results/0006-cal1-alloc.jsonl
S=$(mktemp -d)
sed -n 1,16p $I > $S/r1.jsonl; sed -n 17,32p $I > $S/r2.jsonl
# icount table (run 1, arm A)
jq -r 'select(.arm == "A") | "| `\(.id)` | \(.per_iter.Ir) | \(.per_iter.Dr) | \(.per_iter.Dw) | \(.per_iter.I1mr + .per_iter.D1mr + .per_iter.D1mw) | \(.per_iter.ILmr + .per_iter.DLmr + .per_iter.DLmw) | \(.per_iter_check.ILmr + .per_iter_check.DLmr + .per_iter_check.DLmw) | \(.harness.ir_exact) |"' $S/r1.jsonl
# per run: kernels, A/B pairs with equal per_iter and per_iter_check, raw N.Ir difference B - A, A/A ratios
for f in r1 r2; do jq -s -c --arg f $f 'group_by(.id) | [$f, length, (map(select(.[0].per_iter == .[1].per_iter and .[0].per_iter_check == .[1].per_iter_check)) | length), ([.[] | (.[1].counters["N.Ir"] - .[0].counters["N.Ir"])] | unique), ([.[] | .[1].ab.ratio] | unique)]' $S/$f.jsonl; done
# run 1 vs run 2
diff <(jq -c '{id, arm, command, harness, counters, per_iter, per_iter_check, ab, params, git}' $S/r1.jsonl) <(jq -c '{id, arm, command, harness, counters, per_iter, per_iter_check, ab, params, git}' $S/r2.jsonl) > /dev/null && echo "run 1 vs run 2: id, arm, command, harness, counters, per_iter, per_iter_check, ab, params, git identical in all 16 records"
# provenance and load
jq -s -c '{kind: .[0].kind, n: length, commits: (map(.git.commit + " dirty=" + (.git.dirty|tostring)) | unique), cpu_id: (map(.machine.cpu_id)|unique), ll: (map(.harness.cache.LL)|unique), i1d1: (map(.harness.cache.I1 + " " + .harness.cache.D1)|unique), iters: (map(.harness.iters)|unique), load_1min: ([.[].env.load_start[0], .[].env.load_end[0]] | [min, max]), first: (map(.date_utc) | min), last: (map(.date_utc) | max)}' $I
# alloc: kernels with any non-zero counter (expected: none)
jq -s -c '{kind: .[0].kind, n: length, commits: (map(.git.commit + " dirty=" + (.git.dirty|tostring)) | unique), nonzero: [.[] | select(.counters | (.allocs + .deallocs + .reallocs + .bytes_allocated + .bytes_freed + .peak_live_bytes_above_start) != 0) | .id], first: (map(.date_utc) | min), last: (map(.date_utc) | max)}' $A
# kernel parameters, working sets and goldens
jq -r 'select(.arm == "A") | "\(.id) \(.params | tojson)"' $S/r1.jsonl
rm -r $S
# codegen counts in the measured binary (built by tools/m0/gate5-cal1.sh)
objdump -d -C --no-show-raw-insn target/x86-64-v3/release/examples/cal1 > cal1.dis
fn() { awk -v s="$1" 'index($0, s) && />:$/ {p=1; next} p && />:$/ {p=0} p' cal1.dis; }
for s in '<cal1::axpy>:' '<cal1::dot16>:' '<<cal1::Popcount as cal1::Kernel>::run>:' \
         '<<cal1::Rle as cal1::Kernel>::run>:' '<<cal1::VoxelEdit as cal1::Kernel>::run>:'; do
  echo "== $s"; fn "$s" > f.txt
  for pat in 'vmulps.*ymm' 'vaddps.*ymm' 'vfmadd' 'vpshufb' '\bpopcnt' 'cmov' '\bj[a-z]+ ' 'zmm' 'sqrt'; do
    echo "  $pat: $(grep -cE "$pat" f.txt)"; done
done
rm cal1.dis f.txt
```

Once the wall half exists: `tools/m0/gate5-cal1.sh summary docs/benchmarks/results/0006-cal1-wall.jsonl`
prints the per-kernel table (t, min, max, max/min, A/A ratios) and its JSON.
