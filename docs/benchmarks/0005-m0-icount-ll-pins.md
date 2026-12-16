# B-0005: M0 exit gate (4): vx-bench icount with the cachegrind LL pinned to 9 / 16 / 32 MiB

**Question:** does the `vx-bench` icount mode, with the cachegrind LL pinned to the three
geometries of ADR 0019 L18, give reproducible per-iteration instruction counts and simulated cache
misses for the M0 foundation kernels? This is M0 exit gate (4) (`docs/research/SYNTHESIS.md` §6,
M0 row): "The `vx-bench` icount mode, with LL pinned to 9 / 16 / 32 MiB, has a record in
`docs/benchmarks`."

**Answer:** yes. Two complete runs of 24 kernels x 3 pins gave identical per-iteration values for
every cachegrind event in all 72 records, and `vx-bench-gate --gate-misses` run 1 vs run 2 gives
`pass` with all 216 comparisons `unchanged`. 20 of 24 kernels are also exactly linear over
N / 2N / 3N iterations (`ir_exact`); the other 4 allocate, and their deviation (at most 169 ppm)
disappears when glibc's tcache and fastbins are disabled.

**Evidence class:** (a) counters (ADR 0004 §1). **No wall-clock number is reported.** Wall mode was
run only as a smoke test, and its output was discarded.

**Date:** 2026-12-16. Icount run 1 03:28–03:40 UTC, run 2 03:40–03:51, diagnostic 03:51–03:55,
alloc 03:55 (from the records' `date_utc`); `pid-check` after them.

**Machine:** cloud VM (`systemd-detect-virt`: docker; cpuinfo `hypervisor` flag set).
- CPU: 4 vCPU Intel(R) Xeon(R) Processor @ 2.10GHz (family/model/stepping 6/207/2), AVX-512
  (`avx512f/dq/cd/bw/vl`, `avx512_vnni`). `/proc/cpuinfo` cache size 266240 KB; `lscpu` reports
  L1d 192 KiB and L1i 128 KiB (4 instances each), L2 8 MiB (4 instances), L3 260 MiB. This is a
  different host from B-0002's (2.30 GHz, 6/173/1).
- 15.71 GiB RAM. Linux 6.18.44, clocksource `tsc`. glibc 2.39 (`Ubuntu GLIBC 2.39-0ubuntu8.12`).

**Toolchain:** rustc 1.97.0 (2d8144b78 2026-07-07), LLVM 22.1.6. Cargo's `bench` profile, which
inherits the workspace `release` profile (`lto = "thin"`, `codegen-units = 1`; the records show
opt-level 3 and `debug_assertions: false`), `-C target-cpu=x86-64-v3` (every record has
`target_cpu: x86-64-v3` and no AVX-512 target feature). valgrind-3.22.0. jq-1.7 for the analysis.

**Git commit of the measured binaries:** `f7f0bbd595283ed612a001eb45c7dd6e31d0a413`, with
`dirty: false` in every record (vx-bench's dirty check ignores `docs/benchmarks/results/`). That
commit adds the benchmarks and `tools/m0/gate4-icount.sh`. The commit that adds this document and
the JSONL changes one line of the script's `analyze` function (the relative difference of
non-exact records is printed as a difference and in ppm; the version in `f7f0bbd` rounded it to
10^-6 and printed `-0` for `png/encode/level6`) and one sentence of its header comment (the start-up
count "can change with" the number of digits of the PID; it was "depends on"). `run` and `pid-check` are unchanged, and the rest of the `analyze`
output was identical (checked with `diff`).

**Scope:** 24 kernels (17 vx-core, 2 vx-json, 5 vx-image) x 3 LL pins x 2 complete runs = 144
icount records, plus 7 diagnostic icount records and 24 alloc records. One session, one machine,
one build. These are M0 foundation kernels on generated inputs, not engine workloads: no voxel
kernel exists yet. The records are regression baselines, not a performance comparison.

## Read first

- **Ir is a regression tripwire, not a speed** (ADR 0004 §4). An instruction count does not see
  memory-level parallelism, prefetchers, SIMD width, the latencies of different instructions or
  the real cache hierarchy, so a kernel with fewer instructions can be slower. Table 1 is not a
  ranking: for example, it does not say whether `dmath::f32::sin` is faster or slower than
  `dmath::f64::sin` on any CPU. Ir answers one question: did the work of this kernel change?
- **Simulated misses are a model.** Cachegrind simulates I1 and D1 (32 KiB, 8-way, 64-byte lines)
  and one unified LL with the pinned geometry, with LRU replacement and no prefetching, from the
  addresses of this run. They are not the misses of this CPU or of a LOW-tier CPU, and they are
  comparable only between records with the same LL geometry and the same N (B-0002).
- **The VM was loaded.** Other agents were compiling and testing on the same 4 vCPUs: the
  1-minute load average was 14.07–18.96 during the two icount runs and up to 20.94 afterwards
  (records' `env.load_start` / `env.load_end`). Single-threaded instruction counts and simulated
  misses do not depend on load. ADR 0004 §5 would discard every wall run at this load.
- **`vx-bench-gate`'s `unchanged` is not "identical".** For icount it means within
  max(0.5%, fence) for Ir and max(2%, fence) for the miss metrics (`crates/vx-bench/src/gate.rs`).
  Exact identity is a separate check (`run 1 vs run 2, record by record` below).

## Method

### Kernels

Inputs are generated deterministically inside each benchmark's closure, before `iter`, so they are
outside the measurement. Setup checks each codec's round trip once (PNG decode of the encoded
image, DEFLATE decompress, JSON parse of the written text, Morton decode of the encoded keys). The
value an iteration returns goes through `black_box` and is dropped inside the measured loop, so
freeing a parsed JSON value or an output buffer is counted. Every kernel executes at least 10^5
instructions per iteration (the smallest is `core/dmath/f64/ln`, 113,702; Table 1).

| id | crate | one iteration | allocates |
|---|---|---|---|
| `core/xxh64/64KiB` | vx-core | `xxh64` over 64 KiB of random bytes, 4 times (seeds 0..4) | no |
| `core/xxh64/4MiB` | vx-core | `xxh64` over 4 MiB of random bytes | no |
| `core/xxh64/12MiB` | vx-core | `xxh64` over 12 MiB: a control larger than the 9 MiB pin and smaller than the 16 MiB pin | no |
| `core/stable-hasher/struct-stream` | vx-core | `StableHasher` over 4,096 `#[derive(Hash)]` records (u32, 3 x i32, u16, u8, u64) | no |
| `core/rng/u64` | vx-core | 2^16 `Rng::next_u64` draws (new generator per iteration) | no |
| `core/rng/f32` | vx-core | 2^16 `Rng::next_f32` draws | no |
| `core/dmath/f64/{sin,cos}` | vx-core | `dmath::f64::sin` / `cos` of 4,096 inputs uniform in [-100, 100) | no |
| `core/dmath/f64/exp` | vx-core | `dmath::f64::exp` of 4,096 inputs uniform in [-80, 80) | no |
| `core/dmath/f64/ln` | vx-core | `dmath::f64::ln` of 4,096 inputs log-uniform in [2^-20, 2^21) | no |
| `core/dmath/f32/{sin,cos,exp,ln}` | vx-core | the same four functions in `dmath::f32`, on the f64 inputs rounded to f32 | no |
| `core/morton/encode3` | vx-core | `morton::encode3` of 4,096 keys (21 bits per axis), 2 passes | no |
| `core/morton/decode3` | vx-core | `morton::decode3` of the 4,096 codes, 2 passes | no |
| `core/pool/churn` | vx-core | `Pool<u64>` with 4,096 live values: remove 2,048 in a fixed shuffled slot order, insert 2,048 (the lowest-free-index rule refills the same slots, so every iteration does the same operations) | no |
| `json/parse/256KiB` | vx-json | strict `parse` of a generated compact document of about 256 KiB (the generator asserts 240–272 KiB; 970 entities; every object at most 8 members), including dropping the value | yes |
| `json/write/256KiB` | vx-json | compact `to_string` of the same document, including dropping the string | yes |
| `png/encode/level6` | vx-image | `png::encode8` of a generated 256x256 RGBA8 image, DEFLATE level 6, default (lazy LZ77) strategy, adaptive filters | yes |
| `png/encode/default-options` | vx-image | the same with `EncodeOptions::default()` (level 6, RLE strategy, adaptive filters) | yes |
| `png/decode/level6` | vx-image | `png::decode` of the `png/encode/level6` output | yes |
| `deflate/compress/level6-1MiB` | vx-image | raw `deflate::compress` level 6 of 1 MiB of generated mixed data (text, 16-byte records, byte runs, random blocks) | yes |
| `deflate/decompress/level6-1MiB` | vx-image | `deflate::decompress` of its output | yes |

Sources: `crates/vx-core/benches/core_kernels.rs`, `crates/vx-json/benches/json_kernels.rs`,
`crates/vx-image/benches/image_kernels.rs` (each a `[[bench]]` with `harness = false` and
`vx-bench` as a dev-dependency). The JSON generator keeps every object at 8 members or fewer:
a `vx_json::Map` with more than `INDEX_THRESHOLD` (8) members builds a hash index keyed by std's
`RandomState`, whose probe counts differ from process to process, so its Ir would not be a
function of the binary alone.

### icount

- `--icount-iters 8` pins N in every record. For each pin vx-bench runs the measured loop 8, 16
  and 24 times in three cachegrind processes: `per_iter = (C(16) − C(8)) / 8` (iterations 9 to 16)
  and `per_iter_check = (C(24) − C(16)) / 8` (iterations 17 to 24), for each of the 9 cachegrind
  events. `ir_exact` is true when the two Ir differences are equal. Process start-up, input
  generation and harness code cancel in the differences when all three processes have the same
  start-up.
- `--ll 9m,16m,32m` gives one record per pin, with `--LL=9437184,9,64`, `--LL=16777216,16,64`
  and `--LL=33554432,16,64`: the options of ADR 0019 L18 (checked in every record's
  `harness.cache.LL`). I1 and D1 are `32768,8,64`.
- Runs 1 and 2 are two complete passes over the three binaries in one invocation of the script,
  with the same arguments (except the output file name, which has the same length) and the same
  environment.
- The counts include the iteration closure, a few instructions of loop overhead, the disabled
  check of vx-bench's counting allocator (installed for alloc mode: one relaxed atomic load per
  allocator call), and the glibc routines (`memcpy`, `malloc`, ...) that glibc selects for the CPU
  that valgrind presents, which is not the host CPU (valgrind 3.22 does not present AVX-512).
- **Diagnostic** (Table 2): the 7 allocating kernels again, at the 32 MiB pin only (Ir and L1 do
  not depend on the pin), with `GLIBC_TUNABLES=glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0`
  (glibc's per-thread cache and fastbins disabled). The benchmarks put `GLIBC_TUNABLES`, when it
  is set, into `params.env_glibc_tunables`, so `vx-bench-gate` never pairs these records with
  records measured without it.

### Why the script sets `VALGRIND_OPTS=--vgdb=no`

With valgrind's default (`--vgdb=yes`), the client's `/proc/self/maps` lists a vgdb shared-memory
file whose name contains the PID (`/tmp/vgdb-pipe-shared-mem-vgdb-<pid>-by-...`). glibc's
`pthread_getattr_np` parses `/proc/self/maps` at start-up, so the start-up instruction count can
depend on the length of the PID. When the three processes of one record straddle a change in PID
length (pid_max is 32768 here, so PIDs wrap from 5 digits to 3), start-up no longer cancels and a
per-iteration value moves by δ/N, where δ is the difference in start-up instructions. A trial run of an earlier version of the script
without this option (its output was not kept, so no numbers from it are given) showed such a
difference in one record between run 1 and run 2, and small differences in many raw totals. The
mechanism above is our diagnosis: a callgrind comparison (not recorded) showed
`pthread_getattr_np` reading `/proc/self/maps` at start-up and placed the difference in glibc's
`memchr` (`__memchr_avx2`). The recorded evidence is `tools/m0/gate4-icount.sh
pid-check`: the same measurement (`core/dmath/f32/exp`, N = 1, 32 MiB pin) in a fresh PID
namespace after starting 120, 1,100 or 10,100 processes, so that the client PIDs have 3, 4 and 5
digits, with valgrind's default and with `--vgdb=no`:

```text
binary: /home/user/voxel-game-engine/.claude/worktrees/wf_776f8973-0f3-3/target/x86-64-v3/release/deps/core_kernels-d2e6bb225931f15a
vgdb default, 120 processes started first: N.Ir 1355347, 2N.Ir 1625227, 3N.Ir 1895107, Ir/iter 269880.0
vgdb default, 1100 processes started first: N.Ir 1355347, 2N.Ir 1625227, 3N.Ir 1895107, Ir/iter 269880.0
vgdb default, 10100 processes started first: N.Ir 1355343, 2N.Ir 1625223, 3N.Ir 1895103, Ir/iter 269880.0
vgdb --vgdb=no, 120 processes started first: N.Ir 1352877, 2N.Ir 1622757, 3N.Ir 1892637, Ir/iter 269880.0
vgdb --vgdb=no, 1100 processes started first: N.Ir 1352877, 2N.Ir 1622757, 3N.Ir 1892637, Ir/iter 269880.0
vgdb --vgdb=no, 10100 processes started first: N.Ir 1352877, 2N.Ir 1622757, 3N.Ir 1892637, Ir/iter 269880.0
```

With the default, the 5-digit PIDs cost 4 instructions fewer in every process; the 3- and 4-digit
cases happen to be equal. With `--vgdb=no` all six raw totals are equal. `VALGRIND_OPTS` does not
appear in the records (`child_command` shows only the options vx-bench passes): this document and
the script are its provenance.

### alloc and wall

- `--mode alloc` (Table 3): in-process, 1 warm-up iteration then 10 measured iterations, counted
  by vx-bench's counting allocator. These are counts, not estimates.
- `--mode wall --warmup-ms 20 --samples 3 --invocations 1 --min-sample-ms 0 --out none --quiet`:
  every benchmark completed with exit status 0. This only shows that the wall path runs; no
  number was kept.

### Commands (exact, from the repository root)

```sh
tools/m0/gate4-icount.sh run        # at f7f0bbd: build, measure (below), then `analyze`
tools/m0/gate4-icount.sh pid-check  # the --vgdb=no evidence above, run after `run`
tools/m0/gate4-icount.sh analyze    # every check and table in "Results", from the JSONL only
```

`run` refuses to start if a result file exists. It unsets `GLIBC_TUNABLES` and every `MALLOC_*`
variable, exports `VALGRIND_OPTS=--vgdb=no`, and executes, in this order (`$CORE`, `$JSON` and
`$IMAGE` are the bench executables, whose names carry a cargo hash; every record's `command` field
holds its exact command line):

```sh
RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld" \
    cargo build --release -p vx-bench --bin vx-bench-gate --target-dir target/x86-64-v3
RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld" \
    cargo bench --no-run -p vx-core -p vx-json -p vx-image \
    --bench core_kernels --bench json_kernels --bench image_kernels \
    --target-dir target/x86-64-v3 --message-format=json-render-diagnostics
for exe in $CORE $JSON $IMAGE; do $exe --list; done
R=docs/benchmarks/results
for run in 1 2; do
    for exe in $CORE $JSON $IMAGE; do
        $exe --mode icount --icount-iters 8 --ll 9m,16m,32m --out $R/0005-icount-run$run.jsonl
    done
done
for exe in $JSON $IMAGE; do
    GLIBC_TUNABLES=glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0 \
        $exe --mode icount --icount-iters 8 --ll 32m --out $R/0005-icount-glibc-no-tcache-fastbins.jsonl
done
for exe in $CORE $JSON $IMAGE; do $exe --mode alloc --out $R/0005-alloc.jsonl; done
for exe in $CORE $JSON $IMAGE; do
    $exe --mode wall --warmup-ms 20 --samples 3 --invocations 1 --min-sample-ms 0 --out none --quiet
done
target/x86-64-v3/release/vx-bench-gate --baseline $R/0005-icount-run1.jsonl \
    --candidate $R/0005-icount-run2.jsonl --gate-misses        # inside `analyze`
```

`RUSTFLAGS` replaces the `rustflags` of `.cargo/config.toml`, so the script repeats both of its
flags; the `linker = "clang"` setting still comes from that file.

## Results

Everything in this section is the verbatim output of `tools/m0/gate4-icount.sh analyze` on the
committed JSONL; only the section headings are added.

### Checks

```text
== record counts
{"file":"0005-icount-run1.jsonl","records":72,"kernels":24}
{"file":"0005-icount-run2.jsonl","records":72,"kernels":24}
{"file":"0005-icount-glibc-no-tcache-fastbins.jsonl","records":7}
{"file":"0005-alloc.jsonl","records":24}
== provenance checks (each icount run separately)
{"file":"0005-icount-run1.jsonl","kind_icount":true,"every_kernel_exactly_the_3_pins":true,"l1_geometry":["32768,8,64"],"iters":[8],"target_cpu":["x86-64-v3"],"debug_assertions":[false],"valgrind":["valgrind-3.22.0"],"git_commit":["f7f0bbd595283ed612a001eb45c7dd6e31d0a413"],"git_dirty":[false]}
{"file":"0005-icount-run2.jsonl","kind_icount":true,"every_kernel_exactly_the_3_pins":true,"l1_geometry":["32768,8,64"],"iters":[8],"target_cpu":["x86-64-v3"],"debug_assertions":[false],"valgrind":["valgrind-3.22.0"],"git_commit":["f7f0bbd595283ed612a001eb45c7dd6e31d0a413"],"git_dirty":[false]}
== run 1 vs run 2, record by record
per-iteration values identical in all 72 records (every cachegrind event in per_iter and per_iter_check, summary, ir_exact)
raw counter totals (every event at N, 2N and 3N): 0 of 72 records differ
== vx-bench-gate --baseline run 1 --candidate run 2 --gate-misses
{"verdict":"pass","counts":{"regression":0,"improvement":0,"unchanged":216,"inconclusive":0,"incomparable":0,"invalid":0,"not_compared":0},"failure_reasons":[]}
{"statuses_by_metric":{"Ir":["unchanged"],"L1_misses":["unchanged"],"LL_misses":["unchanged"]}}
== across the three pins (run 1): Ir/iter and L1 misses/iter do not depend on the LL geometry
{"kernels":24,"ir_same_at_all_pins":24,"l1_same_at_all_pins":24}
== ir_exact (N/2N/3N linearity) per record, run 1
{"records":72,"ir_exact_true":60,"ir_exact_false":12}
  not exact: json/parse/256KiB at 9m,16m,32m  Ir/iter window N..2N 25007447.25, window 2N..3N 25011667.75, difference 4220.5 (168.77 ppm)
  not exact: png/encode/level6 at 9m,16m,32m  Ir/iter window N..2N 41289817.5, window 2N..3N 41289812.0, difference -5.5 (-0.133 ppm)
  not exact: png/encode/default-options at 9m,16m,32m  Ir/iter window N..2N 12756907.5, window 2N..3N 12757266.5, difference 359 (28.142 ppm)
  not exact: deflate/compress/level6-1MiB at 9m,16m,32m  Ir/iter window N..2N 294208337.0, window 2N..3N 294208734.625, difference 397.625 (1.352 ppm)
== miss counts: window N..2N vs window 2N..3N (run 1; per_iter vs per_iter_check)
{"records":72,"l1_equal":57,"ll_equal":66}
  differs: json/parse/256KiB 9m  L1 79046.375 vs 79380.375  LL 0 vs 0
  differs: json/parse/256KiB 16m  L1 79046.375 vs 79380.375  LL 0 vs 0
  differs: json/parse/256KiB 32m  L1 79046.375 vs 79380.375  LL 0 vs 0
  differs: json/write/256KiB 9m  L1 34987.375 vs 34987.25  LL 0 vs 0
  differs: json/write/256KiB 16m  L1 34987.375 vs 34987.25  LL 0 vs 0
  differs: json/write/256KiB 32m  L1 34987.375 vs 34987.25  LL 0 vs 0
  differs: png/encode/level6 9m  L1 956385.375 vs 956393  LL 0.125 vs 0
  differs: png/encode/level6 16m  L1 956385.375 vs 956393  LL 0.125 vs 0
  differs: png/encode/level6 32m  L1 956385.375 vs 956393  LL 0.125 vs 0
  differs: png/encode/default-options 9m  L1 35551.125 vs 35569.875  LL 0.25 vs 0.125
  differs: png/encode/default-options 16m  L1 35551.125 vs 35569.875  LL 0.25 vs 0.125
  differs: png/encode/default-options 32m  L1 35551.125 vs 35569.875  LL 0.25 vs 0.125
  differs: deflate/compress/level6-1MiB 9m  L1 6328087.5 vs 6328104.5  LL 0 vs 0
  differs: deflate/compress/level6-1MiB 16m  L1 6328087.5 vs 6328104.5  LL 0 vs 0
  differs: deflate/compress/level6-1MiB 32m  L1 6328087.5 vs 6328104.5  LL 0 vs 0
```

### Table 1: per-iteration counts (run 1; run 2 is identical), N = 8

L1 misses are I1mr + D1mr + D1mw; LL misses are ILmr + DLmr + DLmw (the gate's `L1_misses` and
`LL_misses`). Ir/iter and L1 misses/iter are the same at all three pins (checked above), so one
column each is shown (from the 32 MiB record).

| kernel | Ir/iter | Ir exact (N/2N/3N) | L1 misses/iter (I1mr+D1mr+D1mw) | LL misses/iter, 9 MiB pin | LL misses/iter, 16 MiB pin | LL misses/iter, 32 MiB pin |
|---|---|---|---|---|---|---|
| `core/xxh64/64KiB` | 196989.0 | yes | 4102 | 0 | 0 | 0 |
| `core/xxh64/4MiB` | 3145836.0 | yes | 65540 | 0 | 0 | 0 |
| `core/xxh64/12MiB` | 9437292.0 | yes | 196612 | 196612 | 0 | 0 |
| `core/stable-hasher/struct-stream` | 1857652.0 | yes | 2053 | 0 | 0 | 0 |
| `core/rng/u64` | 1552485.0 | yes | 0 | 0 | 0 | 0 |
| `core/rng/f32` | 1431647.0 | yes | 0 | 0 | 0 | 0 |
| `core/dmath/f64/sin` | 400648.0 | yes | 131 | 0 | 0 | 0 |
| `core/dmath/f64/cos` | 399472.0 | yes | 123 | 0 | 0 | 0 |
| `core/dmath/f64/exp` | 253493.0 | yes | 100 | 0 | 0 | 0 |
| `core/dmath/f64/ln` | 113702.0 | yes | 148 | 0 | 0 | 0 |
| `core/dmath/f32/sin` | 417035.0 | yes | 0 | 0 | 0 | 0 |
| `core/dmath/f32/cos` | 415859.0 | yes | 0 | 0 | 0 | 0 |
| `core/dmath/f32/exp` | 269880.0 | yes | 0 | 0 | 0 | 0 |
| `core/dmath/f32/ln` | 140844.0 | yes | 0 | 0 | 0 | 0 |
| `core/morton/encode3` | 145518.0 | yes | 1558 | 0 | 0 | 0 |
| `core/morton/decode3` | 131168.0 | yes | 232 | 0 | 0 | 0 |
| `core/pool/churn` | 441370.0 | yes | 5836 | 0 | 0 | 0 |
| `json/parse/256KiB` | 25007447.25 | no | 79046.375 | 0 | 0 | 0 |
| `json/write/256KiB` | 12034406.0 | yes | 34987.375 | 0 | 0 | 0 |
| `png/encode/level6` | 41289817.5 | no | 956385.375 | 0.125 | 0.125 | 0.125 |
| `png/encode/default-options` | 12756907.5 | no | 35551.125 | 0.25 | 0.25 | 0.25 |
| `png/decode/level6` | 13774018.0 | yes | 24339 | 0 | 0 | 0 |
| `deflate/compress/level6-1MiB` | 294208337.0 | no | 6328087.5 | 0 | 0 | 0 |
| `deflate/decompress/level6-1MiB` | 27964360.0 | yes | 30317 | 0 | 0 | 0 |

### Table 2: allocating kernels at the 32 MiB pin, glibc defaults (run 1) vs tcache and fastbins disabled

| kernel | Ir/iter, defaults | Ir exact, defaults | Ir/iter, no tcache/fastbins | Ir exact, no tcache/fastbins | params.env_glibc_tunables |
|---|---|---|---|---|---|
| `json/parse/256KiB` | 25007447.25 | no | 25740550.0 | yes | `glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0` |
| `json/write/256KiB` | 12034406.0 | yes | 12368060.0 | yes | `glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0` |
| `png/encode/level6` | 41289817.5 | no | 41216567.0 | yes | `glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0` |
| `png/encode/default-options` | 12756907.5 | no | 12768138.0 | yes | `glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0` |
| `png/decode/level6` | 13774018.0 | yes | 13778295.0 | yes | `glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0` |
| `deflate/compress/level6-1MiB` | 294208337.0 | no | 294190443.0 | yes | `glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0` |
| `deflate/decompress/level6-1MiB` | 27964360.0 | yes | 27939450.0 | yes | `glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0` |

### Table 3: alloc mode (10 measured iterations after 1 warm-up)

| kernel | allocs/iter | reallocs/iter | deallocs/iter | bytes allocated/iter | peak live bytes above start |
|---|---|---|---|---|---|
| `core/xxh64/64KiB` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/xxh64/4MiB` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/xxh64/12MiB` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/stable-hasher/struct-stream` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/rng/u64` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/rng/f32` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/dmath/f64/sin` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/dmath/f64/cos` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/dmath/f64/exp` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/dmath/f64/ln` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/dmath/f32/sin` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/dmath/f32/cos` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/dmath/f32/exp` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/dmath/f32/ln` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/morton/encode3` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/morton/decode3` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `core/pool/churn` | 0.0 | 0.0 | 0.0 | 0.0 | 0 |
| `json/parse/256KiB` | 19698.0 | 1157.0 | 19698.0 | 1417541.0 | 1163401 |
| `json/write/256KiB` | 1942.0 | 15.0 | 1942.0 | 803736.0 | 262528 |
| `png/encode/level6` | 38.0 | 20.0 | 38.0 | 922984.0 | 860768 |
| `png/encode/default-options` | 107.0 | 49.0 | 107.0 | 550096.0 | 465088 |
| `png/decode/level6` | 15.0 | 12.0 | 15.0 | 592738.0 | 525568 |
| `deflate/compress/level6-1MiB` | 289.0 | 280.0 | 289.0 | 1388793.0 | 998504 |
| `deflate/decompress/level6-1MiB` | 74.0 | 29.0 | 74.0 | 2138960.0 | 1060544 |

### Load and dates

```text
== load averages and dates (1-minute load at start and end of each record)
{"file":"0005-icount-run1.jsonl","load_1min":[14.99,18.96],"first":"2026-12-16T03:28:08Z","last":"2026-12-16T03:39:51Z","machine_cpu":["Intel(R) Xeon(R) Processor @ 2.10GHz"]}
{"file":"0005-icount-run2.jsonl","load_1min":[14.07,18.47],"first":"2026-12-16T03:40:44Z","last":"2026-12-16T03:50:53Z","machine_cpu":["Intel(R) Xeon(R) Processor @ 2.10GHz"]}
{"file":"0005-icount-glibc-no-tcache-fastbins.jsonl","load_1min":[16.56,20.94],"first":"2026-12-16T03:51:38Z","last":"2026-12-16T03:54:52Z","machine_cpu":["Intel(R) Xeon(R) Processor @ 2.10GHz"]}
{"file":"0005-alloc.jsonl","load_1min":[20.94,20.94],"first":"2026-12-16T03:55:14Z","last":"2026-12-16T03:55:16Z","machine_cpu":["Intel(R) Xeon(R) Processor @ 2.10GHz"]}
== all checks passed
```

## Interpretation

1. **Gate (4) is met.** The icount mode measures with all three L18 pins, the records are in
   `docs/benchmarks/results/`, and they reproduce exactly: all 9 cachegrind events of
   `per_iter` and `per_iter_check` are equal in all 72 records of the two runs. With
   `--vgdb=no` even the raw totals at N, 2N and 3N are equal (0 of 72 records differ).
   `vx-bench-gate --gate-misses` gives `pass` with 216 `unchanged` (72 records x Ir, L1 misses,
   LL misses).
2. **The pins change the model as intended.** The control `core/xxh64/12MiB` streams 12 MiB per
   iteration: 196,612 LL misses per iteration at the 9 MiB pin (the buffer is 196,608 64-byte
   lines; LRU on a stream larger than the cache misses every line), 0 at 16 and 32 MiB. Every
   other kernel's working set fits in 9 MiB: its LL misses are equal at all three pins, and 0
   except for the two PNG encoders (below 1 per iteration). These kernels therefore do not
   distinguish the pins; engine workloads with larger working sets (brick pools, from M1) are
   where the pins are expected to matter.
3. **Exactness and allocation.** All 17 vx-core kernels (no allocation in the loop, Table 3) and 3
   of the 7 allocating kernels are exactly linear over N / 2N / 3N. The other 4 differ between the
   two windows by −0.133 to 168.77 ppm. With glibc's tcache and fastbins disabled all 7 are exact
   (Table 2), which supports the explanation that glibc's free-list state carries over from one
   iteration to the next. The drift is still deterministic: runs 1 and 2 agree exactly. Disabling
   the caches also changes Ir/iter by up to +2.9% (`json/parse/256KiB`), so allocating kernels'
   Ir includes the allocator and depends on its configuration; records measured with
   `GLIBC_TUNABLES` carry it in `params`. For a non-exact record the gate widens its Ir threshold
   to at least the relative spread of the record's two windows (`summary.max / summary.min − 1`).
4. **Miss counts of allocating kernels also differ between the two windows.** The two
   windows differ in L1 misses for 5 kernels (for example `json/parse/256KiB`, 79,046.375 vs
   79,380.375; `json/write/256KiB` is `ir_exact` and still differs by 0.125) and in LL misses for
   2 (by one miss in 8 iterations). Runs 1 and 2 agree, so this does not affect the comparison
   here, but a later comparison of these kernels' misses should expect such steps: one extra LL
   miss turns 0 into 0.125 per iteration, which the gate reports as a regression from a zero
   baseline.
5. **What the numbers can be used for:** a baseline that a later change to `vx-core`, `vx-json` or
   `vx-image` can be compared against with `vx-bench-gate`, on a build with the same target CPU and
   the same N. They say nothing about speed.

## Not measured / limitations

- **No wall-clock time** of any kernel: not measured (load 14–21; ADR 0004 §5).
- One session, one machine, one binary. Repeatability on another host, another glibc or another
  valgrind version: not measured. Raw totals include process start-up, which reads the
  environment, the arguments and `/proc/self/maps`, so only the per-iteration differences are
  meant to be compared, and only between records with the same N.
- The simulated misses were not compared with hardware counters (`perf` was not used).
- glibc routines run in the variants that glibc selects for valgrind's virtual CPU, not the host's:
  a test program sees `is_x86_feature_detected!("avx512f")` true natively and false under
  valgrind 3.22 (`avx2` true in both).
- The pins discriminate only the 12 MiB control here; no engine workload exists yet.
- 4 allocating kernels are not `ir_exact` under glibc's default allocator (interpretation 3).
- vx-json objects with more than 8 members (hash-indexed, `RandomState`) are not benchmarked;
  their Ir is expected to vary between processes (not measured).
- Windows: the benchmarks compile for `x86_64-pc-windows-gnu` (`cargo check --workspace
  --all-targets`), but icount mode needs valgrind and was run on Linux only; alloc and wall modes
  were not run on Windows.
- The `--vgdb=no` diagnosis rests on the `pid-check` output above; the callgrind comparison and the
  trial run that led to it were not recorded.

## Raw data

- `results/0005-icount-run1.jsonl`, `results/0005-icount-run2.jsonl`: 72 records each, in run
  order (vx-core, vx-json, vx-image; for each kernel the 9m, 16m and 32m pins). The raw cachegrind
  totals of every event at N, 2N and 3N are in `counters`.
- `results/0005-icount-glibc-no-tcache-fastbins.jsonl`: 7 records (diagnostic, 32 MiB pin).
- `results/0005-alloc.jsonl`: 24 records.

## Appendix: analysis

The analysis is the `analyze` function of `tools/m0/gate4-icount.sh` (jq over the JSONL, plus
`vx-bench-gate` built from the same commit). It exits with status 1 when a provenance check fails,
when any per-iteration value differs between run 1 and run 2, or when the gate's verdict is not
`pass` with every comparison `unchanged`.

An independent check (`python3 -I verify.py docs/benchmarks/results`, script below, not part of
the repository) recomputes `per_iter`, `per_iter_check` and `ir_exact` from the raw `counters` of
all 151 icount records, checks each record's LL option against its preset, and compares the two
runs. Its output:

```text
records 72 per_iter+check identical 72 raw counters identical 72
ir_exact true 60 of 72
16777216,16,64 LL misses/iter 0.0 12MiB/64B = 196608
33554432,16,64 LL misses/iter 0.0 12MiB/64B = 196608
9437184,9,64 LL misses/iter 196612.0 12MiB/64B = 196608
min Ir/iter (113702.0, 'core/dmath/f64/ln')
diag exact True 7 {'glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0'}
alloc 24 iters {10}
env dirty {False} commits {'f7f0bbd595283ed612a001eb45c7dd6e31d0a413'}
valgrind {'valgrind-3.22.0'}
steal_ticks range 1 1324
BAD 0
```

```python
import json, sys
from fractions import Fraction as F
R = sys.argv[1]
def load(p): return [json.loads(l) for l in open(p)]
r1, r2 = load(R + "/0005-icount-run1.jsonl"), load(R + "/0005-icount-run2.jsonl")
diag, alloc = load(R + "/0005-icount-glibc-no-tcache-fastbins.jsonl"), load(R + "/0005-alloc.jsonl")
EV = ["Ir", "I1mr", "ILmr", "Dr", "D1mr", "DLmr", "Dw", "D1mw", "DLmw"]
PINS = {"9m": "9437184,9,64", "16m": "16777216,16,64", "32m": "33554432,16,64"}
bad = 0
def check(cond, msg):
    global bad
    if not cond:
        bad += 1; print("BAD:", msg)
for recs in (r1, r2, diag):
    for r in recs:
        n = r["harness"]["iters"]; c = r["counters"]
        check(r["harness"]["cache"]["LL"] == PINS[r["harness"]["cache"]["ll_preset"]], "pin " + r["id"])
        for e in EV:
            a, b, d = c["N." + e], c["2N." + e], c["3N." + e]
            check(F(b - a, n) == F(r["per_iter"][e]).limit_denominator(1000), f"per_iter {r['id']} {e}")
            check(F(d - b, n) == F(r["per_iter_check"][e]).limit_denominator(1000), f"check {r['id']} {e}")
        exact = (c["2N.Ir"] - c["N.Ir"]) == (c["3N.Ir"] - c["2N.Ir"])
        check(exact == r["harness"]["ir_exact"], "ir_exact " + r["id"])
key = lambda r: (r["id"], r["harness"]["cache"]["LL"])
m1 = {key(r): r for r in r1}; m2 = {key(r): r for r in r2}
check(len(m1) == 72 and set(m1) == set(m2), "keys")
same_pi = sum(m1[k]["per_iter"] == m2[k]["per_iter"] and m1[k]["per_iter_check"] == m2[k]["per_iter_check"] for k in m1)
same_raw = sum(m1[k]["counters"] == m2[k]["counters"] for k in m1)
print("records", len(m1), "per_iter+check identical", same_pi, "raw counters identical", same_raw)
print("ir_exact true", sum(r["harness"]["ir_exact"] for r in r1), "of", len(r1))
# 12 MiB control
for k, r in sorted(m1.items()):
    if r["id"] == "core/xxh64/12MiB":
        p = r["per_iter"]; print(k[1], "LL misses/iter", p["ILmr"] + p["DLmr"] + p["DLmw"], "12MiB/64B =", (12 << 20) // 64)
# minimum Ir per iteration
print("min Ir/iter", min((r["per_iter"]["Ir"], r["id"]) for r in r1))
print("diag exact", all(r["harness"]["ir_exact"] for r in diag), len(diag), set(r["params"].get("env_glibc_tunables") for r in diag))
print("alloc", len(alloc), "iters", set(r["harness"]["iters"] for r in alloc))
print("env dirty", set(r["git"]["dirty"] for r in r1 + r2 + diag + alloc), "commits", set(r["git"]["commit"] for r in r1 + r2 + diag + alloc))
print("valgrind", set(r["harness"]["valgrind"] for r in r1 + r2 + diag))
print("steal_ticks range", min(r["env"]["steal_ticks"] for r in r1 + r2), max(r["env"]["steal_ticks"] for r in r1 + r2))
print("BAD", bad)
```
