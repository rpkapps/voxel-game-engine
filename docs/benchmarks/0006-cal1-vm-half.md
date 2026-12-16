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
| Goldens against an independent reference | **checked in review**: an independent Python re-implementation (`tools/m0/gate5-cal1.sh reference`) gives the same input fingerprint and first checksum for all 8 kernels |
| Goldens in other build variants | **checked in review**: test profile (opt-level 1), release x86-64-v3, and two AVX-512 release builds (one with 16-wide `zmm` f32 code) give all 8 goldens ("Build variants") |
| icount (cachegrind, LL 32 MiB, N = 16), run twice | **recorded**: both runs identical in every field. The review re-ran `counters` on the implementer's commit (every counter identical) and on the review commit (per-iteration values identical; raw totals shifted by a constant, see "Results: icount") |
| alloc mode | **recorded**: 0 allocations in every measured loop (both review re-runs identical) |
| Wall time on this VM | **recorded in the review session** (06:17:38–06:23:42 UTC, commit `4a4f6ff`): 48 records, full protocol, `check-wall` ok, every record started at 1-minute load 0.33–1.07 ("Results: wall"). Earlier attempts refused with exit 3 at load 8.89 and 8.54 |
| Wall path of `tools/m0/gate5-cal1.sh` | tested on the loaded VM with a test hook: 3 full-protocol passes, then the final check rejected the session by the load rule (exit 4) and nothing was recorded (repeated in review with the revised script: same outcome) |
| Wall time on the owner's PC | not measured; instructions below (owner run) |
| Wall time on the LOW and MID reference PCs | not measured (M8) |
| Conversion factor | defined below as a **proposal for the M8 ADR**; not computed, because no PC half exists yet |
| Independent review (AGENTS.md rule 8) | done: every recorded command re-run, planted record faults and mutated kernels tried against every check, 11 problems found and fixed in the script, the kernel file or this text ("Review") |

M0 exit gate 5 ("the VM half of CAL-1 is recorded", SYN §6) is therefore **met**, with the
limitations below: one VM session, run by the reviewer (no second agent has checked the wall
records yet), on a VM shared with other agents. The hardware half is M8.

**Date:** 2026-12-16. Wall attempt started 04:36:39 UTC (refused); counter runs
04:36:58–04:41:33 UTC. Review re-runs 05:44–06:10 UTC ("Review"). Wall half recorded
06:17:38–06:23:42 UTC.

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

**Git commits of the measured binaries:** counters `84fe9c87628e6ca2cec640998e4f05239848328f`
(`dirty: false` in all 48 icount and alloc records); wall `4a4f6ff1a2a538a6f9127b0595ca5d0a3a29536e`
(`dirty: false` in all 48 wall records). The kernel code is the same in both: the only source
change between them is in `cal1.rs` outside the measured loops (`--goldens`, tests); the rest is
the script, this document and result files. The counters re-run on `cb17e94`, whose sources
equal those of `4a4f6ff`, gives identical per-iteration counts ("Results: icount"). The review's
re-run files carry their own commits (`4ec435c`, `cb17e94`).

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
only by the tests. `cal1 --goldens` prints the computed and golden values; it runs 3 iterations
before the post-checks (review fix: with 1 iteration, a kernel that goes wrong only after its first
call passed `--goldens`). The 17 unit tests include a comparison of every kernel with a simple
reference (per-voxel popcount, a naive chase, the closed-form stream sum, a dense RLE decoder, a
scalar f32 loop in the same evaluation order, a dense 128³ voxel world). They run in the test
profile (opt-level 1) and in release (opt-level 3), so both optimisation levels reproduce the
goldens. `tools/m0/gate5-cal1.sh reference` (added in review) recomputes every input fingerprint
and first checksum with an independent Python re-implementation (standard library only; dense
per-voxel definitions for popcount, RLE and voxel-edit; f32 rounding emulated exactly) and
compares them with `cal1 --goldens`: 8/8 equal.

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
  same order and passes at opt-level 1 and 3 (AVX2 code in the release build), and in both
  AVX-512 builds below.
- **Build variants** (review; commands in the appendix). `cal1 --goldens` gives 8/8 `ok` and the
  17 unit tests pass (release) in each build:
  - x86-64-v3 (the measured build): f32 on 8-wide `ymm`, popcount through `vpshufb`.
  - `-C target-cpu=native` (rustc resolves it to `emeraldrapids`, 13 `avx512*` target features;
    `built_with_avx512: true`): the popcount kernel uses `zmm` registers and `vpopcntq`
    (75 `zmm` lines, 39 `vpopcnt`), but LLVM's 256-bit preference for this CPU keeps the f32
    kernels on `ymm` (0 `zmm` in `axpy` and `dot16`).
  - The same plus `-C target-feature=-prefer-256-bit` (rustc warns that this is an unstable LLVM
    feature): `axpy` has 4 `vmulps` and 4 `vaddps` on `zmm`, `dot16` 9 and 9, no `vfmadd`. So
    16-wide f32 code also reproduces the f32 goldens bit for bit.

  These builds are equivalence checks only. AVX-512 builds are never timed or counted for
  CAL-1 (`factor` and the record checks refuse them, ADR 0004 §2).
- **Codegen of the measured x86-64-v3 binary** (`objdump -d -C`; command in the appendix;
  re-derived in review from the binaries built at `4ec435c` and at the review commit `cb17e94`,
  with the same counts):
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
  pass `check-wall`: 48 records, full protocol, ABAB, pinned to CPU 3, one host CPU and one
  parameter set per kernel, every record from the commit the binary was built from with a clean
  tree, and every record started at load ≤ 1.5 (from vx-bench's own `/proc/loadavg` reading).
  Otherwise the file is moved out of `docs/benchmarks/results`.
- vx-bench stamps each record with the git state of the working tree **when it runs**, not with
  the commit the binary was built from. The script therefore notes `HEAD` before it builds and
  requires every record to carry exactly that commit (review fix: a commit made during a run, or
  a stale binary run on a newer clean tree, was accepted before). The counter runs use the same
  rule.
- **The benchmark's own load:** passes run back to back, so every record after the first starts
  while the previous kernel's process has just been running. On an idle VM this alone holds the
  1-minute load near 1.0, which leaves about 0.5 for everything else before the session is
  discarded. A run is therefore only worth starting when nothing else is running. (The recorded
  session confirms it: the load rose from 0.33 to 1.07 and stayed near 1.0; "Results: wall".)

### Commands (exact, from the repository root)

```sh
tools/m0/gate5-cal1.sh             # wall half: exit status 3 twice (VM loaded), then exit status 0 at 06:17:38 UTC
tools/m0/gate5-cal1.sh counters    # icount twice + alloc: exit status 0
tools/m0/gate5-cal1.sh reference   # review: goldens vs the independent Python reference: exit status 0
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
  every record; arms A and B identical; ir_exact everywhere: ok` (the script of `84fe9c8`; the
  review's stricter version is under "Review re-runs" below).
- jq, independently: `id`, `arm`, `command`, `harness`, `counters`, `per_iter`, `per_iter_check`,
  `ab`, `params` and `git` are identical between run 1 and run 2 in all 16 records.
- Within each run, `per_iter` and `per_iter_check` are equal between arms in 8/8 pairs. Every
  arm-B A/A ratio is exactly 1.0. Arm B's raw N.Ir total exceeds arm A's by exactly 3 in every
  pair (arm-dependent start-up code, as in B-0002; the N/2N/3N subtraction cancels it).
- All 32 records: commit `84fe9c8…`, `dirty: false`, cpu_id 6/207/2, LL `33554432,16,64`,
  N = 16. The 1-minute load was 8.52–12.5 (icount does not depend on load).

**Review re-runs** (`tools/m0/gate5-cal1.sh counters`, recorded files moved aside during each
run and restored afterwards; comparison commands in the appendix):
- On commit `4ec435c` (the implementer's last commit; same kernel code as `84fe9c8`), 05:45:02–
  05:49:05 UTC, 1-minute load 7.63–10.5: exit status 0. Compared with the recorded files, every
  `counters` total, `per_iter`, `per_iter_check`, `ab`, `params`, `toolchain`, `machine` and
  `harness` field (apart from the executable path) is identical in all 32 icount and 16 alloc
  records. Files: `0006-cal1-icount-rerun.jsonl`, `0006-cal1-alloc-rerun.jsonl`.
- On the review commit `cb17e94`, 06:01:28–06:05:33 UTC, 1-minute load 4.47–6.51: exit status 0,
  with the review's stricter check:
  `check-icount: … 16 records each; command, git, machine, toolchain, params, harness, counters,
  per_iter, per_iter_check, ab identical in every record; per_iter and per_iter_check equal
  between arms A and B; ir_exact everywhere: ok`. Against the recorded files, `per_iter`,
  `per_iter_check`, `ab`, `params`, `toolchain`, `machine` and `harness` (apart from the
  executable path) are identical in all 32 icount and 16 alloc records. The raw Ir totals are
  lower by exactly 174 at N, 2N and 3N in every icount record (the other raw counters also shift
  by a per-record constant, 0 for some). Between
  `4ec435c` and `cb17e94` only `cal1.rs` outside the measured loops (the `--goldens` path and the
  tests) and the script changed, so the binary differs; the review did not trace which per-process
  code accounts for the 174 instructions. The N/2N/3N subtraction cancels any such constant by
  design, and the per-iteration values are equal. Files: `0006-cal1-icount-review.jsonl`,
  `0006-cal1-alloc-review.jsonl`. All review records carry their own commit with `dirty: false`.

## Results: alloc

16 records (8 kernels × 2 arms). `allocs`, `deallocs`, `reallocs`, `bytes_allocated`,
`bytes_freed` and `peak_live_bytes_above_start` are 0 in every record (`check-alloc: … ok`).
The measured loops do not allocate, so allocator speed does not enter the factor.

## Results: wall

**The recorded session** (`tools/m0/gate5-cal1.sh` on the clean tree at `4a4f6ff`, started
06:17:38 UTC, exit status 0 at 06:23:42 UTC; run during the review, see "Review"):
- `/proc/loadavg` was `0.71 1.39 3.65` at the start: the 5- and 15-minute averages show the
  earlier load of other agents' work decaying. The idle check saw the 1-minute load at 0.71 at
  t = 0 s and 0.33 at t = 60 s. Passes 1, 2 and 3 started at 1-minute load 0.33, 0.90 and 0.98.
- The script printed
  `check-wall: docs/benchmarks/results/0006-cal1-wall.jsonl: 48 records (8 kernels x 2 arms x 3
  passes), protocol full, one host CPU and parameter set, commit 4a4f6ff…: ok` and wrote
  `0006-cal1-wall.jsonl` and `0006-cal1-wall-cpuid.json`.
- All 48 records: commit `4a4f6ff…`, `dirty: false`, release, opt-level 3, `x86-64-v3`, no
  `avx512*` target feature, full protocol, ABAB, 5 invocations per record with one median each,
  `pinned_cpu` 3 (`cpus_allowed` 3), `SCHED_OTHER nice=0`, cpu_id 6/207/2, record timestamps
  06:18:38–06:23:31 UTC.
- vx-bench's own 1-minute load readings: 0.33–1.07 at the record starts and 0.44–1.07 at the
  ends. The load rose from 0.33 to about 1.0 during the run and stayed there, which is the
  benchmark's own single busy CPU ("Method"). Aggregate steal over each record: 8–26 ticks
  (USER_HZ 100, so 0.08–0.26 s of the 4 vCPUs' time per record).
- `--cpuid`: GenuineIntel, 6/207/2, not hybrid, runtime features include `avx512f`, build
  `x86-64-v3` with `built_with_avx512: false`.

Per kernel, from `tools/m0/gate5-cal1.sh summary docs/benchmarks/results/0006-cal1-wall.jsonl`
(30 per-invocation medians per kernel: 3 passes × 2 arms × 5 invocations; t is their median, in
ns per iteration):

| kernel | t (ns/iter) | min | max | max/min | A/A ratio B/A per pass | A/A CIs excluding 1 |
|---|---|---|---|---|---|---|
| `cal1/popcount` | 13769.7 | 13632.4 | 16185.0 | 1.187 | 0.9959, 1.0049, 0.9971 | 0/3 |
| `cal1/chase-4m` | 1552527.2 | 1481095.5 | 1680389.0 | 1.135 | 0.9748, 0.9538, 1.0054 | 0/3 |
| `cal1/chase-64m` | 8763252.5 | 8532915.5 | 10099095.0 | 1.184 | 1.0023, 0.9917, 0.9995 | 0/3 |
| `cal1/stream-256m` | 27407456.2 | 26534541.5 | 30581752.5 | 1.153 | 1.0232, 1.0069, 0.9695 | 0/3 |
| `cal1/branchy-rle` | 589468.2 | 576323.5 | 810904.3 | 1.407 | 0.9942, 0.9932, 1.0325 | 0/3 |
| `cal1/f32-l1` | 8079.5 | 7936.8 | 9745.9 | 1.228 | 0.9986, 1.0308, 1.0062 | 0/3 |
| `cal1/f32-l2` | 14702.2 | 14597.1 | 17531.2 | 1.201 | 1.0111, 0.9722, 1.0105 | 0/3 |
| `cal1/voxel-edit` | 22024.9 | 21701.4 | 24046.1 | 1.108 | 1.0037, 1.0091, 0.9954 | 0/3 |

Checks (appendix):
- An independent recomputation from the records' `per_invocation_medians` gives the same t, min
  and max for all 8 kernels, and each pass's A/A ratio equals median(B) / median(A) of that
  pass's invocation medians. All 24 A/A 95 % CIs (vx-bench's hierarchical bootstrap, 2,000
  resamples) include 1.
- The pass medians (10 invocation medians each) of a kernel differ by at most 3.4 % (`f32-l1`);
  `chase-64m` 0.5 %, `stream-256m` 2.5 %, `chase-4m` 2.8 %. This is within one session; it says
  nothing about drift between sessions (B-0002, "Limitations").
- The largest max/min values come from single slow invocations: for `branchy-rle` one invocation
  median of 810904.3 against 683918.2 for the next slowest (19 % above it); `popcount`,
  `chase-64m`, `f32-l1` and `voxel-edit` also have one invocation 7–13 % above the next
  slowest. The 1-minute load cannot show short bursts of other work, so such outliers are
  expected; t, the median of 30, is robust to a few of them.

These are the VM-side inputs to CAL-1 (ns per kernel, ACCEPTANCE §1.6); they become a factor
only with a PC half. `chase-4m`, `chase-64m` and `stream-256m` are memory-bound: their VM times
are inputs to the factor's range, never gating evidence (ADR 0004 §1).

**Earlier attempts and tests (not results):**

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
  directory. The timings of both runs are **not recorded**. A run that passes the load rule
  needed an idle VM; it is the recorded session above.

- **Review repeats** (timings **not recorded**):
  - `tools/m0/gate5-cal1.sh` on the clean tree at `4ec435c`, 05:44:45–05:44:57 UTC: refused at
    the first idle sample, `the 1-minute load is 8.54 (> 1.5)`, exit status 3, nothing written.
  - The hooked full wall path (as in run 2 above) with the review's script at `cb17e94`,
    06:01:35–06:07:39 UTC, while the review's `counters` re-run used other CPUs: 48 records, ABAB,
    5 invocations per arm, `pinned_cpu` 3, cpu_id 6/207/2, every record `cb17e94` with
    `dirty: false`. `check-wall` passed every structural check, including the new commit pin, and
    rejected the session with exit 4 by the load rule (record-start loads 4.48–6.51). The file was
    moved to the scratch `TMPDIR`; `docs/benchmarks/results` was unchanged. Run by hand on the
    same file, the check exits 1 when told that the build commit was `4ec435c` (commit pin) and 4
    when told `cb17e94`.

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

This applies only where t_VM is itself admissible evidence: class (b) of ADR 0004 §1 and
ACCEPTANCE §1.5, i.e. an idle-VM wall time of ALU-bound work. ADR 0004 §1 says memory-bound wall
time never gates, and the factor does not change that. A row whose workload is memory-bound
cannot be judged from VM wall time through any factor; it stays "unvalidated (CAL-1)" until it is
measured on tier hardware (class c). The memory-bound kernels are in the suite so that the range
shows how far such work can diverge, not to license converting memory-bound VM times (review
addition).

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
  - per-class factors;
  - per-kernel confidence intervals from ADR 0004 §5's hierarchical bootstrap instead of the
    min/max envelope;
  - **between-session drift** (review addition). B-0002 measured, on this VM's previous host CPU
    at 1-minute load 3.4–5.9, the 10 record medians (5 runs × 2 arms) of one binary spanning
    1.27× (64 MiB pointer chase) and 1.42× (16 MiB stream) over about 5 minutes, against 1.005×
    for an ALU kernel. One session, even with 3 passes, cannot show that drift, and a PC run
    cannot be interleaved with the VM run. The ADR should therefore require at least two VM
    sessions on different days and widen each f(k) by the spread between them, at least for
    `chase-4m`, `chase-64m` and `stream-256m`.

**Validity conditions** (the script enforces 1–3 and 6; the strict mode is the default; the
review added the checks marked "review"):
1. Same kernels and parameters on both machines. The `params`, including both goldens, must be
   equal for every kernel, so a PC run of a different suite version is rejected. **Review:** the
   benchmark sources must also be identical between the VM commit and the PC commit
   (`git diff --quiet VM PC -- crates/vx-bench/src crates/vx-bench/build.rs
   crates/vx-bench/Cargo.toml crates/vx-bench/examples/cal1.rs Cargo.toml Cargo.lock
   rust-toolchain.toml .cargo`); both commits must exist in the repository that runs `factor`.
2. Release, x86-64-v3, no AVX-512 target features on both machines, and (**review**) the same
   `rustc` version, profile and opt-level. Full protocol on both. Every VM record must carry a
   1-minute load reading of ≤ 1.5 at its start and name its host CPU (**review**: a VM record
   without a load reading or with an unknown cpu_id, such as a Windows file passed as the VM half,
   was accepted before). On the PC a missing load reading, as on Windows, is accepted, and the
   owner checklist covers the PC.
3. All VM records come from **one host cpu_id**. The factor applies only to VM measurements made
   on that cpu_id. When the VM's host CPU changes, as it did between B-0002 and this record
   (6/173/1 → 6/207/2), the VM half is re-run before converting new measurements. Each
   vx-bench record carries `machine.cpu_id`, so tooling can check this.
4. Single-threaded times only. Multi-core budgets also need B-PAR-1's scaling.
5. A tier factor comes from that tier's reference PC (ACCEPTANCE §1.2). The owner's PC is not a
   tier reference machine (AGENTS.md §3), so its factor is an **owner-PC factor**. It is useful
   to rehearse the hardware half and to check the Windows path, but it is not the LOW or MID
   factor of M8.
6. **Review:** each machine's records form one complete session: one clean commit (`dirty:
   false`, so `git` must be on `PATH`), one machine, ABAB, and per kernel 3 records per arm with
   30 per-invocation medians in total. Before the review, `factor` accepted a dirty PC build, a
   different compiler, a PC session with one pass of a kernel, and non-ABAB records.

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
- `git` fields need `git` on `PATH`. `factor` (strict) rejects records without a clean commit, so
  `git` must be on `PATH` for the owner run;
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
- Use a pushed commit whose benchmark sources (vx-bench, the Cargo files, `rust-toolchain.toml`,
  `.cargo`) are the same as those of the VM wall run (`4a4f6ff`); the commit that adds this
  record, or any later one that leaves those files unchanged, qualifies. `factor` checks this with
  `git diff` and refuses a mismatch or a commit it does not have.
- `git status --porcelain` should print nothing. The records carry `git.dirty`, and `factor`
  refuses dirty records. Files under `docs\benchmarks\results` do not count as changes, which is
  why the outputs go there.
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
- `tools/m0/gate5-cal1.sh factor docs/benchmarks/results/0006-cal1-wall.jsonl owner-cal1-wall.jsonl`
  gives the owner-PC factor, range and envelope against the VM half recorded here.
- The result goes into a new benchmark record with the owner's machine description. The owner's
  files are committed unchanged under `docs/benchmarks/results/`.

## Interpretation

1. **The suite is deterministic and self-checking.**
   - Instruction counts and all simulated cache events are identical between the two runs and
     between the A/A arms. N/2N/3N is exactly linear in Ir for every kernel.
   - Each kernel's input fingerprint and first checksum matched the goldens in every invocation
     (otherwise the record would not exist).
   - Every A/A Ir ratio is exactly 1.0, so this session adds no spread to the A/A history. This
     is not a fence of 0: the regression gate still applies ADR 0004 §4's floor of 0.5 % for Ir,
     and one session is not the A/A history that B-STAT-1 asks for. (The implementer's text said
     "the A/A Ir fence for this suite is 0"; corrected in review.)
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
4. **The VM wall half is one clean session.** Every record started below the load limit, the
   A/A ratios are 0.954–1.033 with all 24 CIs including 1, and a kernel's pass medians agree
   within 3.4 %. One session cannot show the drift between sessions that B-0002 found for
   memory-bound kernels ("Limitations").
5. **No conversion factor exists yet** (no PC half). Every core-ms threshold in ACCEPTANCE stays
   "unvalidated (CAL-1)".

## Review (AGENTS.md rule 8)

An independent reviewer re-ran the work on 2026-12-16, 05:44–06:10 UTC, on this VM under load
(1-minute load 4.5–10.5 from other agents). Base: the implementer's commit `4ec435c`. Fixes:
`cb17e94` (script and kernel file) and `4a4f6ff` (this section, the VM-side checks of `factor`, a
script comment, the review result files). No wall time in items 1–6 is a result: every timed run
there was on a loaded VM or used a reduced protocol. The exception is item 7, the wall half
itself, which the reviewer recorded at 06:17–06:23 UTC once the VM had become idle; it is in a
later commit of its own.

**1. Recorded commands, re-run from a clean tree** (details under "Results"):
- `tools/m0/gate5-cal1.sh`: exit 3 (load 8.54), as recorded; at 06:17 UTC exit 0 (item 7).
- `tools/m0/gate5-cal1.sh counters`, twice: exit 0 on `4ec435c` and on `cb17e94`; every recorded
  per-iteration value reproduced.
- `tools/m0/gate5-cal1.sh smoke DIR` into a scratch directory, 05:49:45–05:49:54 UTC: exit 0
  (`--goldens` 8/8, reduced-protocol `check-wall` ok, `selftest-factor` ok).
- The hooked full wall path with the revised script: exit 4, nothing recorded.
- The appendix commands reproduce every value and check in "Results: icount" and "Results:
  alloc", the kernel parameters and goldens, and the codegen counts (binaries of `4ec435c` and
  `cb17e94`).
- The machine description matches `lscpu`, `/proc/cpuinfo`, `/proc/meminfo`,
  `systemd-detect-virt`, the THP setting and the clocksource.
- `cargo test -p vx-bench`, debug and release: pass (16 `cal1` tests on `4ec435c`, 17 on
  `cb17e94`).

**2. Goldens.** `tools/m0/gate5-cal1.sh reference` (new) rebuilds every kernel input and first
iteration in Python from the specification (SplitMix64 seeds, Fisher–Yates cycle, dense per-voxel
popcount and face counts, an RLE decoder that expands every column, f32 rounding emulated with
`struct`, a dense 128³ voxel world for the edits) and compares with `cal1 --goldens`: 8/8 equal
(05:56:58–05:57:42 and 06:08:32–06:09:09 UTC); it also prints the RLE stream size (94,664 bytes,
61,795 tokens, 15,734 air-to-solid events). A planted change of one golden in the `--goldens` output
(the f32-l1 checksum `…65` → `…64`) makes it exit 1. The reference is independent of the Rust code,
not of the kernel definitions: it checks that `cal1.rs` computes what it specifies. The other build
variants are under "Build variants".

**3. Planted record faults.** Each check was given real records with one field changed, or the
review's synthetic sessions built from them (5 invocations per record, 48 records). "Missed"
means the check accepted the planted fault before the review.

| check | faults detected before the review | faults missed before the review (all detected after `cb17e94`) |
|---|---|---|
| `check-icount` | per-iteration Ir + 1 in run 2; arm-B D1mr + 1; a raw counter + 1; a changed `per_iter_check` | `params` changed between runs; `git` and `command` were not compared (found by reading; planted after the fix: detected); `per_iter_check` differing between arms A and B |
| `check-wall` | missing or duplicate record; another pinned CPU; `dirty: true`; load 1.51 and a missing load (exit 4); reduced protocol; non-ABAB order; `built_with_avx512`; `target_cpu` `native`; one invocation dropped; the dev profile | records from two host cpu_ids; records from two commits; one record with other `params` |
| `check-alloc` | a non-zero allocation counter | records from a commit other than the build commit |
| `factor` (strict) | reduced-protocol VM records; VM load 2.0; AVX-512 PC records; different `params`; a missing kernel; VM records from two cpu_ids | dirty PC records; another `rustc`; a PC session with one pass; non-ABAB PC records; different benchmark sources; a VM record without a load reading; VM records with an unknown cpu_id |

After `cb17e94`, every check also requires each record's commit to equal the `HEAD` noted before the
build (planted: another commit is rejected by all three record checks). `factor` accepts PC records
from another commit whose benchmark sources are identical (tried: `84fe9c8` against `4ec435c`) and
rejects one whose sources differ (`2f48f7d`) or that the repository does not have. `--smoke` still
accepts the smoke records. The hooked wall session of `cb17e94` passes `check-wall` completely once
its load readings are overwritten with 0.5, and `factor` of that file against itself gives 1.0 with
range [1.0, 1.0]; with its real load readings `factor` refuses it. With the final script, `factor`
also refuses that file as the VM half when one record's load reading is removed or the cpu_id is
`unknown`, and still accepts it as the PC half with no load readings and an unknown CPU (as from
Windows). On synthetic VM and PC sets (made-up times, not measurements), an independent Python
re-derivation of the factor, range and envelope gave the script's values exactly: 0.525,
[0.3, 0.75] and [0.2639, 0.8495].

**4. Mutated kernels** (real binaries built on temporary branches, deleted afterwards; the tree
was clean again after each):
- **A, run-dependent work:** popcount's `run` does 1,024 extra `black_box` steps only when an
  environment variable is set. Both icount runs are internally exact (`ir_exact: true`, 133,665
  and 132,456 Ir/iter), but `check-icount` exits 1 because the runs differ, and the regression
  gate (`vx-bench-gate`) against the recorded popcount record fails both (Ir ratios 1.037 and
  1.028 against 128,835). This mutant also showed the provenance gap: its records, made after
  switching back to the clean tree, carried commit `4ec435c` with `dirty: false` (fixed by the
  commit pin).
- **B, masking bug:** popcount's +x face mask keeps one bit too many. `--goldens` exits 1; wall
  and icount mode refuse in the child (first checksum differs), exit 2, no file written.
- **C, a kernel that stops working after its first call:** the stream kernel skips its writes
  after call 1. Wall mode refuses (post-check: the sum after 13 calls is wrong), but
  `--goldens`, which ran one call, reported `ok`. Fixed: `--goldens` runs 3 calls before
  `verify`. The new test `goldens_check_more_than_the_first_call` uses a test kernel that goes
  wrong from its second call; with `GOLDEN_CALLS = 1` the test fails.
- **D, an allocation in a measured loop:** a `Vec::with_capacity(16)` in the RLE kernel's `run`.
  The `branchy-rle` alloc records show 1 allocation per iteration (10 allocations, 640 bytes, in
  10 iterations, both arms), and `check-alloc` exits 1.

**5. Build variants and vector width.** The kernel file claimed that the f32 goldens do not
depend on the vector width, but no AVX-512 build had been run. Now checked (see "Build variants"),
including a build with 16-wide `zmm` f32 arithmetic.

**6. Text against ADR 0004 and the gate definition.** Corrected: the pass/fail rule for
converted rows now applies only to class (b) ALU-bound VM evidence (ADR 0004 §1); the missing
limitation on between-session drift of memory-bound kernels (B-0002) is added; "the A/A Ir fence
for this suite is 0" is corrected (ADR 0004 §4's 0.5 % floor applies, and one session is not an
A/A history); validity conditions 1, 2 and 6 now say what `factor` enforces; the owner run needs
`git` on `PATH` and a commit with the same benchmark sources. Until item 7, the gate stayed
**partially done**, because the VM wall half had not been measured.

**7. The wall half.** After the review commits, the 1-minute load fell to 0.71 (06:17 UTC), and
the reviewer ran `tools/m0/gate5-cal1.sh` on the clean tree at `4a4f6ff`. It passed its idle
check and all three passes and `check-wall` accepted the file, including the commit pin and the
load rule (record starts 0.33–1.07). The records were then checked independently (provenance,
load, recomputed statistics; appendix). This is the only wall result in this record. The
reviewer measured it, so no second agent has checked it yet; it is in its own commit so that it
can be dropped without touching the review fixes.

**Problems found** (all fixed in `cb17e94` or `4a4f6ff`; the VM-side load and cpu_id checks of
`factor` came in `4a4f6ff`):

| # | problem | severity | fix |
|---|---|---|---|
| 1 | Record checks did not tie records to the build commit: vx-bench stamps the working tree's git state when it runs, so a commit during a run or a stale binary on a clean tree passed | medium | commit pin in all three checks |
| 2 | `check-wall` accepted sessions mixing host cpu_ids, commits or parameter sets | medium | one CPU, one commit, one parameter set per kernel |
| 3 | `check-icount` did not compare `params`, `git`, `command` between runs, or `per_iter_check` between arms | low | compared |
| 4 | strict `factor` accepted dirty PC records, another compiler, incomplete or non-ABAB sessions, different benchmark sources, and VM records without a load reading or host CPU | medium | checked (validity conditions 1, 2, 6) |
| 5 | `--goldens` ran one call, so a kernel wrong from its second call passed | low | 3 calls and a test |
| 6 | The pass/fail rule could be read as converting memory-bound VM wall times, which ADR 0004 §1 excludes | medium | text |
| 7 | Between-session drift of memory-bound kernels (B-0002) was not listed as a limitation | medium | text and an option for the M8 ADR |
| 8 | "A/A Ir fence 0" overstated what one session shows | low | text |
| 9 | The vector-width claim had not been checked in an AVX-512 build | low | two AVX-512 builds checked |
| 10 | The goldens had no independent reference outside the Rust tests | low | `reference` subcommand |
| 11 | The benchmark's own load (about 1.0) leaves about 0.5 of the 1.5 limit; not stated | low | text ("Method") |

Open and outside this record's files: ACCEPTANCE §1.6 still describes the previous VM host CPU;
vx-bench could stamp the build commit at compile time; on Windows a record's `stderr_tail`
holds only the last invocation's output.

## Limitations and not measured

- **One VM wall session**, recorded by the reviewer and not yet checked by a second agent. The
  load rule uses the 1-minute load average, which cannot show short bursts of other work on the
  shared VM; the single slow invocations in "Results: wall" may come from such bursts.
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
- The goldens were checked on x86-64 Linux only: x86-64-v3 builds at opt-level 1 and 3 and two
  AVX-512 release builds on this VM (review). They have not been run on Windows or on another
  CPU. This is a CAL-1 check, not M0 gate 2 (B-DET-2 covers the engine's build variants).
- **Memory-bound wall time on this VM drifts between runs** (B-0002, previous host CPU, under
  load: 1.27× for a 64 MiB chase and 1.42× for a 16 MiB stream within about 5 minutes; ACCEPTANCE
  §1.5 limits class-b evidence to ALU-bound work). In the recorded idle session the pass medians
  of `chase-4m`, `chase-64m` and `stream-256m` agree within 2.8 %, but one session cannot show
  drift between sessions, so their f(k) will be less certain than the envelope suggests
  ("Conversion factor", options for the ADR).

## Raw data

- `results/0006-cal1-icount.jsonl`: 32 records. Lines 1–16 are run 1, lines 17–32 run 2, each
  8 kernels × arms A, B. Raw cachegrind totals at N, 2N and 3N are in `counters`.
- `results/0006-cal1-alloc.jsonl`: 16 records.
- Review re-runs of `counters` (same layout; "Results: icount"):
  `results/0006-cal1-icount-rerun.jsonl` and `results/0006-cal1-alloc-rerun.jsonl` (commit
  `4ec435c`), `results/0006-cal1-icount-review.jsonl` and `results/0006-cal1-alloc-review.jsonl`
  (commit `cb17e94`).
- `results/0006-cal1-wall.jsonl`: 48 wall records (3 passes × 8 kernels × arms A, B, in that
  order); each record's `summary.per_invocation_medians` holds its 5 invocation medians.
- `results/0006-cal1-wall-cpuid.json`: `cal1 --cpuid` of the wall run.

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

Review commands (run from the repository root on a clean tree; "Review" lists their results):

```sh
# goldens against the independent Python reference (exit status 0, 8/8 equal)
tools/m0/gate5-cal1.sh reference

# build variants: AVX-512 builds for equivalence only (never timed or counted)
for v in "avx512:-C target-cpu=native" "avx512-zmm:-C target-cpu=native -C target-feature=-prefer-256-bit"; do
  d=${v%%:*}; f=${v#*:}
  RUSTFLAGS="$f -C link-arg=-fuse-ld=lld" cargo build --release --locked -p vx-bench --example cal1 --target-dir target/$d
  target/$d/release/examples/cal1 --goldens | jq -r '[.id, .ok, .verify] | @tsv'; echo "goldens exit ${PIPESTATUS[0]}"
  target/$d/release/examples/cal1 --cpuid | jq -c '{built_with_avx512, build_target_cpu}'
  RUSTFLAGS="$f -C link-arg=-fuse-ld=lld" cargo test --release --locked -p vx-bench --example cal1 --target-dir target/$d
  objdump -d -C --no-show-raw-insn target/$d/release/examples/cal1 > cal1.dis
  for s in '<cal1::axpy>:' '<cal1::dot16>:' '<<cal1::Popcount as cal1::Kernel>::run>:'; do
    awk -v s="$s" 'index($0, s) && />:$/ {p=1; next} p && />:$/ {p=0} p' cal1.dis > f.txt
    echo "$d $s zmm $(grep -c zmm f.txt) vmulps-zmm $(grep -cE 'vmulps.*zmm' f.txt) vaddps-zmm $(grep -cE 'vaddps.*zmm' f.txt) vfmadd $(grep -c vfmadd f.txt) vpopcnt $(grep -c vpopcnt f.txt)"
  done
done
rustc --print cfg -C target-cpu=native | grep -c 'target_feature="avx512'   # 13
rustc --print target-cpus | grep native                                     # emeraldrapids
rm cal1.dis f.txt

# counters re-run without touching the recorded files (results/ does not count as a change);
# named -rerun on 4ec435c and -review on cb17e94
K=$(mktemp -d)
mv docs/benchmarks/results/0006-cal1-icount.jsonl docs/benchmarks/results/0006-cal1-alloc.jsonl $K/
tools/m0/gate5-cal1.sh counters; echo "exit $?"
mv docs/benchmarks/results/0006-cal1-icount.jsonl docs/benchmarks/results/0006-cal1-icount-review.jsonl
mv docs/benchmarks/results/0006-cal1-alloc.jsonl docs/benchmarks/results/0006-cal1-alloc-review.jsonl
mv $K/0006-cal1-icount.jsonl $K/0006-cal1-alloc.jsonl docs/benchmarks/results/

# re-runs against the recorded files
D=docs/benchmarks/results/0006-cal1
key='{id, arm, per_iter, per_iter_check, ab, params, toolchain, machine, harness: (.harness | del(.exe, .child_command))}'
for k in icount alloc; do for v in rerun review; do
  diff <(jq -c "$key" $D-$k.jsonl) <(jq -c "$key" $D-$k-$v.jsonl) > /dev/null && echo "$k $v: equal in all $(wc -l < $D-$k-$v.jsonl) records"
  jq -s -c --arg v $v '{run: $v, n: length, commits: (map(.git.commit + " dirty=" + (.git.dirty|tostring)) | unique), load_1min: ([.[].env.load_start[0], .[].env.load_end[0]] | [min, max]), first: (map(.date_utc) | min), last: (map(.date_utc) | max)}' $D-$k-$v.jsonl
done; done
for v in rerun review; do
  jq -n -c --arg v $v --slurpfile a $D-icount.jsonl --slurpfile b $D-icount-$v.jsonl '{run: $v, ir_offsets: ([range(0; $a|length) as $i | ($b[$i].counters["N.Ir"] - $a[$i].counters["N.Ir"]), ($b[$i].counters["2N.Ir"] - $a[$i].counters["2N.Ir"]), ($b[$i].counters["3N.Ir"] - $a[$i].counters["3N.Ir"])] | unique), records_with_all_counters_equal: ([range(0; $a|length) as $i | select($b[$i].counters == $a[$i].counters)] | length)}'
done   # rerun: [0], 32; review: [-174], 0

# the full wall path on the loaded VM through the test hook (expected: exit 4, nothing recorded)
T=$(mktemp -d); echo "0.10 0.10 0.10 1/100 1" > $T/fake-loadavg
CAL1_LOADAVG=$T/fake-loadavg TMPDIR=$T tools/m0/gate5-cal1.sh wall; echo "exit $?"
# the script's record checks run on their own: the first Python block of the script
awk "/<<'PY'/{n++; if (n == 1) {f=1; next}} /^PY\$/{f=0} f" tools/m0/gate5-cal1.sh > $T/checks.py
W=$(find $T -name 0006-cal1-wall.jsonl); ids=$(target/x86-64-v3/release/examples/cal1 --list | sed 's/  (A\/B)$//' | paste -sd, -)
python3 -I $T/checks.py check-wall $W "$ids" 3 full 3 $(git rev-parse HEAD); echo "exit $?"   # 4 (load rule)
python3 -I $T/checks.py check-wall $W "$ids" 3 full 3 4ec435c15b0774615c03630e9da8ce6b08a40450; echo "exit $?"   # 1 (commit pin)
jq -c '.env.load_start[0] = 0.5' $W > $T/lowload.jsonl
python3 -I $T/checks.py check-wall $T/lowload.jsonl "$ids" 3 full 3 $(git rev-parse HEAD); echo "exit $?"   # 0
python3 -I $T/checks.py factor $T/lowload.jsonl $T/lowload.jsonl 3 5 "" | jq -c '{factor, range}'   # 1.0, [1.0, 1.0]
```

The planted record faults and the mutated kernels of "Review" were one-off edits of copies of
these files and of `cal1.rs` on temporary branches; they are described there and not kept.

Wall half (the table in "Results: wall" and its checks):

```sh
W=docs/benchmarks/results/0006-cal1-wall.jsonl
# per-kernel table (the script's summary; human table on stderr, JSON on stdout)
tools/m0/gate5-cal1.sh summary $W > /dev/null
# provenance, protocol, load and steal
jq -s -c '{n: length, commits: (map(.git.commit + " dirty=" + (.git.dirty|tostring)) | unique), cpu: (map(.machine.cpu + " " + .machine.cpu_id) | unique), pinned: (map(.env.pinned_cpu) | unique), allowed: (map(.env.cpus_allowed|tostring) | unique), sched: (map(.env.sched) | unique), protocol: (map(.harness.protocol) | unique), interleaving: (map(.harness.interleaving) | unique), invocations: (map(.harness.invocations) | unique), medians_per_record: (map(.summary.per_invocation_medians | length) | unique), build: (map(.toolchain.target_cpu + " " + .toolchain.profile + " opt-level " + .toolchain.opt_level) | unique), avx512_features: (map(.toolchain.target_features | map(select(startswith("avx512"))) | length) | unique), load_start_1min: ([.[].env.load_start[0]] | [min, max]), load_end_1min: ([.[].env.load_end[0]] | [min, max]), steal_ticks: ([.[].env.steal_ticks] | [min, max]), first: (map(.date_utc) | min), last: (map(.date_utc) | max), arms: (map(.arm) | join(""))}' $W
# independent recomputation: t, min, max per kernel; A/A ratio per pass; pass medians; largest invocation medians
python3 -I - $W <<'PYEOF'
import json, statistics, sys
by = {}
for line in open(sys.argv[1]):
    r = json.loads(line)
    by.setdefault(r["id"], []).append(r)
for k, rs in by.items():
    meds = sorted(m for r in rs for m in r["summary"]["per_invocation_medians"])
    passes = [rs[i:i + 2] for i in range(0, len(rs), 2)]
    aa = [(round(statistics.median(b["summary"]["per_invocation_medians"]) / statistics.median(a["summary"]["per_invocation_medians"]), 4), b["ab"]["ratio"], b["ab"]["ci_excludes_1"]) for a, b in passes]
    pm = [statistics.median(a["summary"]["per_invocation_medians"] + b["summary"]["per_invocation_medians"]) for a, b in passes]
    print(k, len(meds), round(statistics.median(meds), 1), round(meds[0], 1), round(meds[-1], 1), aa,
          "pass max/min", round(max(pm) / min(pm), 4), "top 3", [round(m, 1) for m in meds[-3:]])
PYEOF
cat docs/benchmarks/results/0006-cal1-wall-cpuid.json
```
