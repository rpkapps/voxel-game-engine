# B-0005: M0 exit gate (4): vx-bench icount with the cachegrind LL pinned to 9 / 16 / 32 MiB

**Question:** does the `vx-bench` icount mode, with the cachegrind LL pinned to the three
geometries of ADR 0019 L18, give reproducible per-iteration instruction counts and simulated cache
misses for the M0 foundation kernels? This is M0 exit gate (4) (`docs/research/SYNTHESIS.md` §6,
M0 row): "The `vx-bench` icount mode, with LL pinned to 9 / 16 / 32 MiB, has a record in
`docs/benchmarks`."

**Answer:** yes, within one environment. Two complete runs of 24 kernels x 3 pins gave identical
per-iteration values for every cachegrind event in all 72 records, and `vx-bench-gate --gate-misses`
run 1 vs run 2 gives `pass` with all 216 comparisons `unchanged`. 20 of 24 kernels are also exactly
linear over N / 2N / 3N iterations (`ir_exact`); the other 4 allocate, and their deviation (at most
169 ppm) disappears when glibc's tcache and fastbins are disabled.

**Independent review (section R below):** a fresh build in another checkout produced byte-identical
binaries and reproduced all of the above in its own environment. Across the two environments,
Ir/iter of the 17 vx-core kernels was identical and every Ir/iter of runs 1 and 2 was within
2.5 ppm, but simulated misses were not portable: per-iteration misses (and Ir of allocating
kernels) change with the command line, the environment and the executable path of the process,
and `vx-bench-gate --gate-misses` committed run 1 vs the review's run 1 **fails**
(`core/dmath/f64/exp`, 100 vs 107 L1 misses per iteration). The review could not reproduce the
committed miss counts even with command-line lengths matched (R3). The miss counts are baselines
only for runs in the same environment.

**Note of 2026-12-16 (after the review):** vx-bench, `vx-bench-gate` and `tools/m0/gate4-icount.sh`
changed after this record (errata 14(a)–(e), commits `7b3e351` and `074daee`). Statements that the
changes make obsolete are marked "superseded 2026-12-16" and are updated in the section "Note of
2026-12-16: vx-bench errata 14(a)–(e)" at the end; every measured number and the committed JSONL are
unchanged.

**Evidence class:** (a) counters (ADR 0004 §1). **No wall-clock number is reported.** Wall mode was
run only as a smoke test, and its output was discarded.

**Date:** 2026-12-16. Icount run 1 03:28–03:40 UTC, run 2 03:40–03:51, diagnostic 03:51–03:55,
alloc 03:55 (from the records' `date_utc`); `pid-check` after them. Independent review
04:44–05:35 UTC, same VM (section R).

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
- **Simulated misses depend on details of the process.** The same binary gave `core/dmath/f64/exp`
  98 to 107 L1 misses per iteration depending only on the length of its `--out` argument, one more
  environment variable or its executable path (R3), and a re-run from another checkout changed the
  L1 misses of 17 of 24 kernels (−6.1% to +7.0%) and the Ir of 5 allocating kernels (by at most 2.5
  ppm) (R2). Ir of non-allocating kernels did not change. Our explanation: the simulated caches are
  indexed by virtual address, and these details move the stack and the heap buffers. Compare misses
  only between runs made with the same command line, environment and executable path, such as runs 1
  and 2 of one `run`.
- **The VM was loaded.** Other agents were compiling and testing on the same 4 vCPUs: the
  1-minute load average was 14.07–18.96 during the two icount runs and up to 20.94 afterwards
  (records' `env.load_start` / `env.load_end`). Single-threaded instruction counts and simulated
  misses do not depend on load. ADR 0004 §5 would discard every wall run at this load.
- **`vx-bench-gate`'s `unchanged` is not "identical".** For icount it means within
  max(0.5%, fence) for Ir and max(2%, fence) for the miss metrics (`crates/vx-bench/src/gate.rs`;
  for the miss metrics superseded 2026-12-16: the bound is now at least 1 miss per window of N
  iterations, see the note). Exact identity is a separate check (`run 1 vs run 2, record by
  record` below).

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
  check of vx-bench's counting allocator (installed for alloc mode: two relaxed atomic loads per
  allocator call, `INSTALLED` and `ENABLED` in `crates/vx-bench/src/alloc.rs`), and the glibc
  routines (`memcpy`, `malloc`, ...) that glibc selects for the CPU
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
the script are its provenance. (Superseded 2026-12-16 for later records: vx-bench passes
`--vgdb=no` itself and records `VALGRIND_OPTS`; `pid-check` now measures something else. See the
note.)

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

The `pid-check` above is the script of `f7f0bbd`. Superseded 2026-12-16: since `7b3e351` the
subcommand runs valgrind directly on the core bench's `--help`, so it no longer reproduces the
output quoted in the previous section (see the note).

Added by the independent review (section R; none of them changes a file under `docs/`):

```sh
tools/m0/gate4-icount.sh compare DIR     # R2: a re-run made with GATE4_OUT=DIR vs this record
tools/m0/gate4-icount.sh selftest        # R4: planted differences in copies must fail `analyze`
tools/m0/gate4-icount.sh env-check       # R3: misses vs command line, environment, path
tools/m0/gate4-icount.sh mutation-check  # R4: mutated kernels, built in a temporary copy of HEAD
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
committed JSONL; only the section headings are added. It was regenerated by the review at `b1782da`,
whose `analyze` also checks the LL geometry that cachegrind reports in each record
(`ll_as_reported_by_cachegrind`); that field is the only difference from the output at `7bbb44a`.

### Checks

```text
== record counts
{"file":"0005-icount-run1.jsonl","records":72,"kernels":24}
{"file":"0005-icount-run2.jsonl","records":72,"kernels":24}
{"file":"0005-icount-glibc-no-tcache-fastbins.jsonl","records":7}
{"file":"0005-alloc.jsonl","records":24}
== provenance checks (each icount run separately)
{"file":"0005-icount-run1.jsonl","kind_icount":true,"every_kernel_exactly_the_3_pins":true,"ll_as_reported_by_cachegrind":true,"l1_geometry":["32768,8,64"],"iters":[8],"target_cpu":["x86-64-v3"],"debug_assertions":[false],"valgrind":["valgrind-3.22.0"],"git_commit":["f7f0bbd595283ed612a001eb45c7dd6e31d0a413"],"git_dirty":[false]}
{"file":"0005-icount-run2.jsonl","kind_icount":true,"every_kernel_exactly_the_3_pins":true,"ll_as_reported_by_cachegrind":true,"l1_geometry":["32768,8,64"],"iters":[8],"target_cpu":["x86-64-v3"],"debug_assertions":[false],"valgrind":["valgrind-3.22.0"],"git_commit":["f7f0bbd595283ed612a001eb45c7dd6e31d0a413"],"git_dirty":[false]}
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
   `docs/benchmarks/results/`, and they reproduce exactly in the same environment: all 9
   cachegrind events of `per_iter` and `per_iter_check` are equal in all 72 records of the two
   runs (and in the review's two runs, R1). With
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
   the caches also changes Ir/iter, by −0.18% (`png/encode/level6`) to +2.93%
   (`json/parse/256KiB`), so allocating kernels' Ir includes the allocator and depends on its
   configuration (and on the heap layout: R2); records measured with
   `GLIBC_TUNABLES` carry it in `params`. For a non-exact record the gate widens its Ir threshold
   to at least the relative spread of the record's two windows (`summary.max / summary.min − 1`).
4. **Miss counts of allocating kernels also differ between the two windows.** The two windows differ
   in L1 misses for 5 kernels (for example `json/parse/256KiB`, 79,046.375 vs 79,380.375;
   `json/write/256KiB` is `ir_exact` and still differs by 0.125; in the review's re-run its two
   windows were equal, R1) and in LL misses for 2 (by one miss in 8 iterations). Runs 1 and 2 agree,
   so this does not affect the comparison here, but a later comparison of these kernels' misses
   should expect such steps: one extra LL miss turns 0 into 0.125 per iteration, which the gate
   reports as a regression from a zero baseline. (Superseded 2026-12-16: the gate's absolute floor
   of 1 miss per window of N iterations judges 0 → 0.125 at N = 8 `unchanged` and 0 → 0.25 a
   regression; see the note.)
5. **What the numbers can be used for:** Ir/iter is a baseline that a later change to `vx-core`,
   `vx-json` or `vx-image` can be compared against with `vx-bench-gate`, on a build with the same
   target CPU and the same N: from another checkout the review reproduced the Ir/iter of all 17
   vx-core kernels, `json/write/256KiB` and `deflate/compress/level6-1MiB` exactly, and the other
   5 within 2.5 ppm, far inside the gate's 0.5% floor (R2). The miss counts are **not** a portable
   baseline: the same comparison with `--gate-misses` fails on `core/dmath/f64/exp` (+7% L1
   misses against a 2% floor) although the binaries were byte-identical. Before misses are compared
   (`--gate-misses`), re-measure the baseline with the same command line, environment and
   executable path as the candidate. The numbers say nothing about speed.

## Not measured / limitations

- **No wall-clock time** of any kernel: not measured (load 14–21; ADR 0004 §5).
- One machine and one binary; two sessions (the implementer's and the review's, section R).
  Repeatability on another host, another glibc or another valgrind version: not measured. Raw totals
  include process start-up, which reads the environment, the arguments and `/proc/self/maps`, so
  only the per-iteration differences are meant to be compared, and only between records with the
  same N. The differences remove start-up's instructions but not all of its effects: per-iteration
  misses (all kernels) and Ir (allocating kernels) also depend on the command line, the environment
  and the executable path (R2, R3). `vx-bench` does not record the client's environment, so a record
  cannot show whether two runs had the same one. (Partly superseded 2026-12-16: records made since
  then carry `VALGRIND_OPTS`, `GLIBC_TUNABLES` and the `MALLOC_*` variables, not the rest of the
  environment; this document's records carry none of them. See the note.)
- The simulated misses were not compared with hardware counters (`perf` was not used).
- glibc routines run in the variants that glibc selects for valgrind's virtual CPU, not the host's:
  a test program sees `is_x86_feature_detected!("avx512f")` true natively and false under
  valgrind 3.22 (`avx2` true in both).
- The pins discriminate only the 12 MiB control here; no engine workload exists yet.
- 4 allocating kernels are not `ir_exact` under glibc's default allocator (interpretation 3).
- vx-json objects with more than 8 members (hash-indexed, `RandomState`) are not benchmarked.
  The review measured the effect once (`mutation-check`, R4): with a 32-member top-level object,
  `json/parse/256KiB` gave different Ir/iter in two runs of the same binary.
- Windows: the benchmarks compile for `x86_64-pc-windows-gnu` (`cargo check --workspace
  --all-targets`), but icount mode needs valgrind and was run on Linux only; alloc and wall modes
  were not run on Windows.
- The `--vgdb=no` diagnosis rests on the `pid-check` output above; the callgrind comparison and the
  trial run that led to it were not recorded. The current `pid-check` (since `7b3e351`) measures
  the `--help` start-up path instead and shows the same pattern (see the note).
- `cargo test --release --benches` (or `--all-targets`) still runs these benches without arguments
  in wall mode and appends records under `docs/benchmarks/results/`: the review's guard (R6) only
  covers debug builds, so that release binaries stay unchanged. (Superseded 2026-12-16: without
  `--out` or `VX_BENCH_OUT`, vx-bench measures and writes nothing in any build; see the note.)

## Independent review

A second agent reviewed this record (AGENTS.md rule 8) on 2026-12-16, 04:44–05:35 UTC, on the same
VM, in another git worktree (`.claude/worktrees/wf_776f8973-0f3-6`; the implementer's was
`wf_776f8973-0f3-3`, a path of the same length) and from its own shell session. It merged `7bbb44a`,
re-ran every recorded command, planted differences, and checked the claims. Its fixes are in
`b1782da` (a guard in the three bench files, R6; checks and subcommands in
`tools/m0/gate4-icount.sh`) and in the commit that adds this section. Load averages are given per
step; none of the numbers below is a time.

### R1: clean re-run

At `23e3c70` (the merge of `7bbb44a`; `git diff f7f0bbd 23e3c70` is empty for `crates/vx-core`,
`crates/vx-json`, `crates/vx-image`, `crates/vx-bench`, `Cargo.toml`, `Cargo.lock`, `.cargo` and
`rust-toolchain.toml`), in the new worktree, whose `target/` did not exist (the build compiled every
crate), 04:44–05:04 UTC:

```sh
GATE4_OUT=/tmp/claude-0/s/285910156668/scratchpad/rerun1 tools/m0/gate4-icount.sh run
```

Exit status 0, ending with `== all checks passed`. The three bench executables were byte-identical
to the implementer's (`sha256sum` of both worktrees' `target/x86-64-v3/release/deps/` files):

```text
abe97a77b17ec72613edbf02d3b33b0215156a44ac6ebc43bf040130749e51c9  core_kernels-d2e6bb225931f15a
e71442da85af4b994550aacbb8223e7c04e27760310f4279fe82559562bc1bf0  json_kernels-6dfda71eee029b9d
ce25a16ab29e16bcb681794c149d7871bd48c46b0f2b7120b1d5b5ae14b30e4a  image_kernels-968f0a94fd4d7b72
```

The four files were copied unchanged to `results/0005-review-rerun/` and analysed at `b1782da`:

```sh
GATE4_OUT=docs/benchmarks/results/0005-review-rerun tools/m0/gate4-icount.sh analyze
```

Exit status 0. Its output without the tables (verbatim; the tables between the checks and the load
lines are the re-run's own and are not repeated here):

```text
== record counts
{"file":"0005-icount-run1.jsonl","records":72,"kernels":24}
{"file":"0005-icount-run2.jsonl","records":72,"kernels":24}
{"file":"0005-icount-glibc-no-tcache-fastbins.jsonl","records":7}
{"file":"0005-alloc.jsonl","records":24}
== provenance checks (each icount run separately)
{"file":"0005-icount-run1.jsonl","kind_icount":true,"every_kernel_exactly_the_3_pins":true,"ll_as_reported_by_cachegrind":true,"l1_geometry":["32768,8,64"],"iters":[8],"target_cpu":["x86-64-v3"],"debug_assertions":[false],"valgrind":["valgrind-3.22.0"],"git_commit":["23e3c70f50924f815f5aea66376c62943fb52a4f"],"git_dirty":[false]}
{"file":"0005-icount-run2.jsonl","kind_icount":true,"every_kernel_exactly_the_3_pins":true,"ll_as_reported_by_cachegrind":true,"l1_geometry":["32768,8,64"],"iters":[8],"target_cpu":["x86-64-v3"],"debug_assertions":[false],"valgrind":["valgrind-3.22.0"],"git_commit":["23e3c70f50924f815f5aea66376c62943fb52a4f"],"git_dirty":[false]}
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
  not exact: json/parse/256KiB at 9m,16m,32m  Ir/iter window N..2N 25007419.75, window 2N..3N 25011590.25, difference 4170.5 (166.771 ppm)
  not exact: png/encode/level6 at 9m,16m,32m  Ir/iter window N..2N 41289743.0, window 2N..3N 41289734.0, difference -9 (-0.218 ppm)
  not exact: png/encode/default-options at 9m,16m,32m  Ir/iter window N..2N 12756918.25, window 2N..3N 12757277.25, difference 359 (28.142 ppm)
  not exact: deflate/compress/level6-1MiB at 9m,16m,32m  Ir/iter window N..2N 294208337.0, window 2N..3N 294208734.625, difference 397.625 (1.352 ppm)
== miss counts: window N..2N vs window 2N..3N (run 1; per_iter vs per_iter_check)
{"records":72,"l1_equal":60,"ll_equal":66}
  differs: json/parse/256KiB 9m  L1 79011.875 vs 79341.625  LL 0 vs 0
  differs: json/parse/256KiB 16m  L1 79011.875 vs 79341.625  LL 0 vs 0
  differs: json/parse/256KiB 32m  L1 79011.875 vs 79341.625  LL 0 vs 0
  differs: png/encode/level6 9m  L1 957526.125 vs 957529.5  LL 0.125 vs 0
  differs: png/encode/level6 16m  L1 957526.125 vs 957529.5  LL 0.125 vs 0
  differs: png/encode/level6 32m  L1 957526.125 vs 957529.5  LL 0.125 vs 0
  differs: png/encode/default-options 9m  L1 35571.75 vs 35585.25  LL 0.25 vs 0.125
  differs: png/encode/default-options 16m  L1 35571.75 vs 35585.25  LL 0.25 vs 0.125
  differs: png/encode/default-options 32m  L1 35571.75 vs 35585.25  LL 0.25 vs 0.125
  differs: deflate/compress/level6-1MiB 9m  L1 6345283.125 vs 6345293.125  LL 0 vs 0
  differs: deflate/compress/level6-1MiB 16m  L1 6345283.125 vs 6345293.125  LL 0 vs 0
  differs: deflate/compress/level6-1MiB 32m  L1 6345283.125 vs 6345293.125  LL 0 vs 0
== load averages and dates (1-minute load at start and end of each record)
{"file":"0005-icount-run1.jsonl","load_1min":[8.12,13.79],"first":"2026-12-16T04:45:22Z","last":"2026-12-16T04:53:10Z","machine_cpu":["Intel(R) Xeon(R) Processor @ 2.10GHz"]}
{"file":"0005-icount-run2.jsonl","load_1min":[5.12,10.57],"first":"2026-12-16T04:53:53Z","last":"2026-12-16T05:01:14Z","machine_cpu":["Intel(R) Xeon(R) Processor @ 2.10GHz"]}
{"file":"0005-icount-glibc-no-tcache-fastbins.jsonl","load_1min":[5.59,9.62],"first":"2026-12-16T05:01:44Z","last":"2026-12-16T05:03:59Z","machine_cpu":["Intel(R) Xeon(R) Processor @ 2.10GHz"]}
{"file":"0005-alloc.jsonl","load_1min":[9.62,9.62],"first":"2026-12-16T05:04:14Z","last":"2026-12-16T05:04:15Z","machine_cpu":["Intel(R) Xeon(R) Processor @ 2.10GHz"]}
== all checks passed
```

Within the review's environment everything that this record claims for one environment holds:
runs 1 and 2 are identical in all 72 records, raw totals included; the gate gives 216
`unchanged`; Ir and L1 misses do not depend on the pin; 60 of 72 records are exact, with the same
4 non-exact kernels. `json/write/256KiB`'s two windows were equal here (interpretation 4).

### R2: committed record vs the review's re-run (two environments)

At `b1782da`, 05:22 UTC (runs no benchmark):

```sh
tools/m0/gate4-icount.sh compare docs/benchmarks/results/0005-review-rerun
```

```text
== re-run: docs/benchmarks/results/0005-review-rerun
{"records":144,"git_commit":["23e3c70f50924f815f5aea66376c62943fb52a4f"],"git_dirty":[false],"iters":[8],"exe":["/home/user/voxel-game-engine/.claude/worktrees/wf_776f8973-0f3-6/target/x86-64-v3/release/deps/core_kernels-d2e6bb225931f15a","/home/user/voxel-game-engine/.claude/worktrees/wf_776f8973-0f3-6/target/x86-64-v3/release/deps/image_kernels-968f0a94fd4d7b72","/home/user/voxel-game-engine/.claude/worktrees/wf_776f8973-0f3-6/target/x86-64-v3/release/deps/json_kernels-6dfda71eee029b9d"],"first":"2026-12-16T04:45:22Z","last":"2026-12-16T05:01:14Z"}
== record by record (all 9 events of per_iter and per_iter_check)
{"a":"re-run run 1","b":"re-run run 2","matched_records":72,"every_event_identical":72,"ir_identical":72,"l1_misses_identical":72,"ll_misses_identical":72,"raw_counters_identical":72}
{"a":"committed run 1","b":"re-run run 1","matched_records":72,"every_event_identical":21,"ir_identical":57,"l1_misses_identical":21,"ll_misses_identical":71,"raw_counters_identical":0}
== kernels that differ, committed run 1 -> re-run run 1 (Ir and L1 misses at the 32m pin, LL misses at every pin)
  core/xxh64/64KiB: L1 4102 -> 4111 (0.219%)
  core/xxh64/4MiB: L1 65540 -> 65542 (0.003%)
  core/xxh64/12MiB: L1 196612 -> 196614 (0.001%); LL 9m 196612 -> 196614
  core/stable-hasher/struct-stream: L1 2053 -> 2055 (0.097%)
  core/dmath/f64/sin: L1 131 -> 123 (-6.107%)
  core/dmath/f64/cos: L1 123 -> 122 (-0.813%)
  core/dmath/f64/exp: L1 100 -> 107 (7%)
  core/morton/encode3: L1 1558 -> 1556 (-0.128%)
  core/morton/decode3: L1 232 -> 228 (-1.724%)
  core/pool/churn: L1 5836 -> 5817 (-0.326%)
  json/parse/256KiB: Ir 25007447.25 -> 25007419.75 (-1.1 ppm); L1 79046.375 -> 79011.875 (-0.044%)
  json/write/256KiB: L1 34987.375 -> 35008 (0.059%)
  png/encode/level6: Ir 41289817.5 -> 41289743.0 (-1.804 ppm); L1 956385.375 -> 957526.125 (0.119%)
  png/encode/default-options: Ir 12756907.5 -> 12756918.25 (0.843 ppm); L1 35551.125 -> 35571.75 (0.058%)
  png/decode/level6: Ir 13774018.0 -> 13773984.0 (-2.468 ppm); L1 24339 -> 24268 (-0.292%)
  deflate/compress/level6-1MiB: L1 6328087.5 -> 6345283.125 (0.272%)
  deflate/decompress/level6-1MiB: Ir 27964360.0 -> 27964376.0 (0.572 ppm); L1 30317 -> 30243 (-0.244%)
== vx-bench-gate --baseline committed run 1 --candidate re-run run 1 (Ir gates; misses informational)
exit status 0
{"verdict":"pass","counts":{"regression":3,"improvement":3,"unchanged":210},"failure_reasons":[]}
      3 {"id":"core/dmath/f64/exp","metric":"L1_misses","gating":false,"status":"regression","base":100.0,"cand":107.0}
      3 {"id":"core/dmath/f64/sin","metric":"L1_misses","gating":false,"status":"improvement","base":131.0,"cand":123.0}
{"largest_abs_ratio_minus_1":{"Ir":2.468415534195856e-06,"L1_misses":0.07000000000000006,"LL_misses":1.0172319085288706e-05}}
== vx-bench-gate --baseline committed run 1 --candidate re-run run 1 --gate-misses
exit status 1
{"verdict":"fail","counts":{"regression":3,"improvement":3,"unchanged":210},"failure_reasons":["3 gating regression(s)"]}
      3 {"id":"core/dmath/f64/exp","metric":"L1_misses","gating":true,"status":"regression","base":100.0,"cand":107.0}
      3 {"id":"core/dmath/f64/sin","metric":"L1_misses","gating":true,"status":"improvement","base":131.0,"cand":123.0}
{"largest_abs_ratio_minus_1":{"Ir":2.468415534195856e-06,"L1_misses":0.07000000000000006,"LL_misses":1.0172319085288706e-05}}
```

The binaries were byte-identical (R1). The Ir/iter of the 17 vx-core kernels, `json/write/256KiB`
and `deflate/compress/level6-1MiB` is identical; the other 5 allocating kernels moved by
−2.468 to +0.843 ppm. With tcache and fastbins disabled (the diagnostic records) 5 of 7 kernels
moved, by −11.189 to +2.506 ppm, and all 7 stayed exact; the alloc records are identical (24 of 24;
appendix, `check.py`). Simulated misses changed in 17 of 24 kernels, by up to 7%, so
`--gate-misses` fails. What differed between the two runs: the `--out` argument (24 bytes longer
here, because of `GATE4_OUT`), the `GATE4_OUT` variable itself, and whatever else differs between
the two agents' process environments (vx-bench does not record the environment; partly superseded
2026-12-16, see the note).

### R3: what the miss counts depend on

`tools/m0/gate4-icount.sh env-check` (added in `b1782da`) runs one kernel six times, changing one
detail at a time. At `b1782da`, 05:25:18–05:25:28 UTC, 1-minute load 8.15 → 8.33:

```text
binary: /home/user/voxel-game-engine/.claude/worktrees/wf_776f8973-0f3-6/target/x86-64-v3/release/deps/core_kernels-d2e6bb225931f15a (core/dmath/f64/exp)
baseline                                   : Ir/iter 253493.0, L1 misses/iter 98 (window 2N..3N: 98), N.Ir 3090227
baseline again (output name of equal length): Ir/iter 253493.0, L1 misses/iter 98 (window 2N..3N: 98), N.Ir 3090227
--out path 32 bytes longer                 : Ir/iter 253493.0, L1 misses/iter 107 (window 2N..3N: 107), N.Ir 3090359
one more 500-byte environment variable     : Ir/iter 253493.0, L1 misses/iter 106 (window 2N..3N: 106), N.Ir 3091300
other working directory (and PWD)          : Ir/iter 253493.0, L1 misses/iter 98 (window 2N..3N: 98), N.Ir 3090254
the same executable copied to a short path : Ir/iter 253493.0, L1 misses/iter 99 (window 2N..3N: 99), N.Ir 3089833
```

Ir/iter is the same in all six; the L1 misses per iteration range from 98 to 107. Two
repetitions with identical inputs agree exactly, so the misses depend on these details of the
process, not on chance. Our explanation, not verified address by address: these details move the
stack and the heap buffers, and the simulated caches are indexed by address.

Two attempts to reproduce the committed `vx-core` miss counts from the review's worktree, with an
`--out` path of the committed length (46 bytes) and the same executable path length:

1. A direct call, 05:34:04–05:35:17 UTC, load 10.02 → 10.94 (an identical call at 05:26:49 gave
   the same result):

   ```sh
   CORE=$PWD/target/x86-64-v3/release/deps/core_kernels-d2e6bb225931f15a
   mkdir -p target/gate4-same-out16
   env -u GLIBC_TUNABLES VALGRIND_OPTS=--vgdb=no "$CORE" --mode icount --icount-iters 8 \
       --ll 9m,16m,32m --out target/gate4-same-out16/0005-icount-run1.jsonl
   ```

2. A replay of the way `run` starts the binary (bash, `set -euo pipefail`, the same environment
   changes, `"$CORE" ... --out <path>`), 05:31:56–05:33:19 UTC, load 13.59 → 11.56; the script is
   in the appendix (`replica.sh`); its output file was moved out of `docs/benchmarks/results/`
   afterwards.

`python3 -I cmp.py docs/benchmarks/results/0005-icount-run1.jsonl <output>` (appendix) for 1 and 2:

```text
1: {"records": 51, "every_event_identical": 21, "raw_counters_identical": 0, "ir_identical": 51, "ir_exact": 51, "l1_identical": 21, "ll_identical": 50}
  core/xxh64/64KiB: L1 misses/iter 4102.0 -> 4106.0
  core/xxh64/4MiB: L1 misses/iter 65540.0 -> 65541.0
  core/xxh64/12MiB 9m: LL misses/iter 196612.0 -> 196613.0
  core/xxh64/12MiB: L1 misses/iter 196612.0 -> 196613.0
  core/stable-hasher/struct-stream: L1 misses/iter 2053.0 -> 2054.0
  core/dmath/f64/sin: L1 misses/iter 131.0 -> 130.0
  core/dmath/f64/cos: L1 misses/iter 123.0 -> 122.0
  core/dmath/f64/exp: L1 misses/iter 100.0 -> 91.0
  core/dmath/f64/exp 32m: N.Ir 3089045 -> 3089310
  core/dmath/f64/ln: L1 misses/iter 148.0 -> 156.0
  core/morton/decode3: L1 misses/iter 232.0 -> 221.0
  core/pool/churn: L1 misses/iter 5836.0 -> 5833.0
2: {"records": 51, "every_event_identical": 24, "raw_counters_identical": 0, "ir_identical": 51, "ir_exact": 51, "l1_identical": 24, "ll_identical": 50}
  core/xxh64/64KiB: L1 misses/iter 4102.0 -> 4106.0
  core/xxh64/4MiB: L1 misses/iter 65540.0 -> 65541.0
  core/xxh64/12MiB 9m: LL misses/iter 196612.0 -> 196613.0
  core/xxh64/12MiB: L1 misses/iter 196612.0 -> 196613.0
  core/stable-hasher/struct-stream: L1 misses/iter 2053.0 -> 2054.0
  core/dmath/f64/sin: L1 misses/iter 131.0 -> 130.0
  core/dmath/f64/cos: L1 misses/iter 123.0 -> 122.0
  core/dmath/f64/exp: L1 misses/iter 100.0 -> 99.0
  core/dmath/f64/exp 32m: N.Ir 3089045 -> 3089076
  core/morton/decode3: L1 misses/iter 232.0 -> 221.0
  core/pool/churn: L1 misses/iter 5836.0 -> 5837.0
```

Ir/iter is identical in all 51 records both times, but the L1 misses of 10 and 9 of the 17
kernels and the start-up count (`N.Ir`) differ: the review's process environment differs from the
implementer's in ways that vx-bench does not record. The committed miss counts could not be
reproduced, and the record does not hold the information needed to do so. (Partly superseded
2026-12-16 for later records, which carry `VALGRIND_OPTS`, `GLIBC_TUNABLES` and `MALLOC_*`; the
rest of the environment, such as R3's extra 500-byte variable, is still not recorded. See the
note.)

### R4: do the checks detect real differences?

**Planted differences in the data.** `tools/m0/gate4-icount.sh selftest` (added in `b1782da`)
copies the committed JSONL, changes one value per case, and runs `analyze` on the copy. At
`b1782da`, 05:22 UTC (runs no benchmark):

```text
== case 1: control: no change
   analyze: exit 0 (expected 0)
   gate run 1 vs run 2 --gate-misses: exit 0 {"verdict":"pass","counts":{"unchanged":216}}
== case 2: Ir/iter +1 (core/rng/u64, 32m)
   analyze: exit 1 (expected 1)
     FAIL: per-iteration values of run 1 and run 2 differ in these records (id, LL):
       core/rng/u64 33554432,16,64
   gate run 1 vs run 2 --gate-misses: exit 0 {"verdict":"pass","counts":{"unchanged":216}}
== case 3: Ir/iter +1% (core/rng/u64, 32m)
   analyze: exit 1 (expected 1)
     FAIL: per-iteration values of run 1 and run 2 differ in these records (id, LL):
       core/rng/u64 33554432,16,64
     FAIL: gate verdict fail or a comparison other than unchanged
   gate run 1 vs run 2 --gate-misses: exit 1 {"verdict":"fail","counts":{"regression":1,"unchanged":215}}
== case 4: LL misses 0 -> 0.125 (core/xxh64/4MiB, 9m)
   analyze: exit 1 (expected 1)
     FAIL: per-iteration values of run 1 and run 2 differ in these records (id, LL):
       core/xxh64/4MiB 9437184,9,64
     FAIL: gate verdict fail or a comparison other than unchanged
   gate run 1 vs run 2 --gate-misses: exit 1 {"verdict":"fail","counts":{"regression":1,"unchanged":215}}
== case 5: per_iter_check.D1mr +1 only (core/pool/churn, 16m)
   analyze: exit 1 (expected 1)
     FAIL: per-iteration values of run 1 and run 2 differ in these records (id, LL):
       core/pool/churn 16777216,16,64
   gate run 1 vs run 2 --gate-misses: exit 0 {"verdict":"pass","counts":{"unchanged":216}}
== case 6: record missing (png/decode/level6, 16m)
   analyze: exit 1 (expected 1)
     FAIL: provenance of /tmp/tmp.HIcSQbsJOe/case6/0005-icount-run2.jsonl
     FAIL: per-iteration values of run 1 and run 2 differ in these records (id, LL):
       png/decode/level6 16777216,16,64
     FAIL: gate verdict fail or a comparison other than unchanged
   gate run 1 vs run 2 --gate-misses: exit 1 {"verdict":"fail","counts":{"unchanged":213}}
== case 7: git dirty in one record
   analyze: exit 1 (expected 1)
     FAIL: provenance of /tmp/tmp.HIcSQbsJOe/case7/0005-icount-run1.jsonl
   gate run 1 vs run 2 --gate-misses: exit 0 {"verdict":"pass","counts":{"unchanged":216}}
== case 8: a 9m record relabelled with the 32m pin (core/rng/f32)
   analyze: exit 1 (expected 1)
     FAIL: provenance of /tmp/tmp.HIcSQbsJOe/case8/0005-icount-run1.jsonl
     FAIL: per-iteration values of run 1 and run 2 differ in these records (id, LL):
       core/rng/f32 33554432,16,64
   gate run 1 vs run 2 --gate-misses: exit 0 {"verdict":"pass","counts":{"unchanged":213}}
== case 9: LL geometry reported by cachegrind differs from the pin (core/dmath/f32/ln, 16m)
   analyze: exit 1 (expected 1)
     FAIL: provenance of /tmp/tmp.HIcSQbsJOe/case9/0005-icount-run1.jsonl
   gate run 1 vs run 2 --gate-misses: exit 0 {"verdict":"pass","counts":{"unchanged":216}}
== case 10: N = 16 in one record (core/dmath/f64/sin, 32m)
   analyze: exit 1 (expected 1)
     FAIL: provenance of /tmp/tmp.HIcSQbsJOe/case10/0005-icount-run2.jsonl
     FAIL: runs 1 and 2 differ in git commit or N
     FAIL: per-iteration values of run 1 and run 2 differ in these records (id, LL):
       core/dmath/f64/sin 33554432,16,64
     FAIL: gate verdict fail or a comparison other than unchanged
   gate run 1 vs run 2 --gate-misses: exit 1 {"verdict":"fail","counts":{"unchanged":214,"incomparable":2}}
== case 11: ir_exact flipped (core/morton/decode3, 9m)
   analyze: exit 1 (expected 1)
     FAIL: per-iteration values of run 1 and run 2 differ in these records (id, LL):
       core/morton/decode3 9437184,9,64
   gate run 1 vs run 2 --gate-misses: exit 0 {"verdict":"pass","counts":{"unchanged":216}}
== selftest passed: analyze passed the unchanged copy and failed each of the 10 planted differences
```

`analyze` failed every planted difference and passed the unchanged copy. `vx-bench-gate` alone
passed 6 of the 10: a +1 Ir/iter change (below its 0.5% floor), a change only in the second window,
a dirty tree, a record relabelled from the 9 MiB to the 32 MiB pin (the gate accepted the duplicate
key and compared 213 pairs instead of 216), an LL geometry that cachegrind did not use, and a
flipped `ir_exact` (superseded 2026-12-16 for cases 4 and 8, whose gate lines changed; see the
note). Case 9 is caught only by the `ll_as_reported_by_cachegrind` check that the
review added: the script of `7bbb44a` passes the same copy (`git show
7bbb44a:tools/m0/gate4-icount.sh > old.sh`, then `GATE4_OUT=<copy> ./old.sh analyze`: exit
status 0, `== all checks passed`).

**Mutated code.** `tools/m0/gate4-icount.sh mutation-check` (added in `b1782da`) builds a copy of
`HEAD` with three source mutations in a temporary directory and measures it. At `b1782da`,
05:30:55–05:32:49 UTC, load 12.68 → 11.92 (compiler lines removed; the first two diff hunks are in
`crates/vx-core/benches/core_kernels.rs`, the third in `crates/vx-json/benches/json_kernels.rs`):

```text
== mutations (diff against HEAD)
@@ -164,7 +164,7 @@
             for &x in black_box(&xs) {
                 acc = acc.wrapping_add(f(x).to_bits());
             }
-            acc
+            acc ^ black_box(1u64)
         });
     });
 }
@@ -225,7 +225,7 @@
         let keys = morton_keys();
         b.iter(|| {
             let mut acc = 0u64;
-            for _ in 0..PASSES {
+            for _ in 0..PASSES + 1 {
                 for &(x, y, z) in black_box(&keys) {
                     acc = acc.wrapping_add(morton::encode3(x, y, z));
                 }
@@ -117,6 +117,12 @@
         ("seed", Value::from(u64::MAX - 12345)),
         ("entities", Value::from(entities)),
     ]);
+    let mut doc = doc;
+    if let Value::Object(m) = &mut doc {
+        for i in 0..24u64 {
+            m.insert(&format!("extra_member_{i}"), Value::from(i));
+        }
+    }
     let text = vx_json::to_string(&doc).expect("finite document");
     assert!(SIZE_RANGE.contains(&text.len()), "document size {} outside {SIZE_RANGE:?}", text.len());
     // Round trip: the strict parser reads the text back to an identical value.
== build (x86-64-v3, own target directory)
== icount N = 8 (working directory /tmp/vx-gate4-mutation.1DUWF1)
== committed run 1 -> mutated (Ir/iter at each pin; exact difference; gate status of Ir)
gate (Ir gates; --allow-missing because the candidate is a subset): {"verdict":"fail","counts":{"regression":12,"improvement":3,"unchanged":48},"failure_reasons":["3 gating regression(s)"]}
{"id":"core/rng/u64","pin":"9m","committed":1552485.0,"mutated":1552485.0,"difference":0,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/rng/u64","pin":"16m","committed":1552485.0,"mutated":1552485.0,"difference":0,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/rng/u64","pin":"32m","committed":1552485.0,"mutated":1552485.0,"difference":0,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/sin","pin":"9m","committed":400648.0,"mutated":400650.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/sin","pin":"16m","committed":400648.0,"mutated":400650.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/sin","pin":"32m","committed":400648.0,"mutated":400650.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/cos","pin":"9m","committed":399472.0,"mutated":399474.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/cos","pin":"16m","committed":399472.0,"mutated":399474.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/cos","pin":"32m","committed":399472.0,"mutated":399474.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/exp","pin":"9m","committed":253493.0,"mutated":253495.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/exp","pin":"16m","committed":253493.0,"mutated":253495.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/exp","pin":"32m","committed":253493.0,"mutated":253495.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/ln","pin":"9m","committed":113702.0,"mutated":113704.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/ln","pin":"16m","committed":113702.0,"mutated":113704.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/dmath/f64/ln","pin":"32m","committed":113702.0,"mutated":113704.0,"difference":2,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/morton/encode3","pin":"9m","committed":145518.0,"mutated":218274.0,"difference":72756,"mutated_ir_exact":true,"gate_ir":["regression"]}
{"id":"core/morton/encode3","pin":"16m","committed":145518.0,"mutated":218274.0,"difference":72756,"mutated_ir_exact":true,"gate_ir":["regression"]}
{"id":"core/morton/encode3","pin":"32m","committed":145518.0,"mutated":218274.0,"difference":72756,"mutated_ir_exact":true,"gate_ir":["regression"]}
{"id":"core/morton/decode3","pin":"9m","committed":131168.0,"mutated":131168.0,"difference":0,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/morton/decode3","pin":"16m","committed":131168.0,"mutated":131168.0,"difference":0,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
{"id":"core/morton/decode3","pin":"32m","committed":131168.0,"mutated":131168.0,"difference":0,"mutated_ir_exact":true,"gate_ir":["unchanged"]}
== json/parse with a 32-member top-level object, two runs (LL 32m)
{"run":"json-run1.jsonl","ir_exact":false,"per_iter_Ir":25009769.25,"per_iter_check_Ir":24984648.5}
{"run":"json-run2.jsonl","ir_exact":false,"per_iter_Ir":25009631.625,"per_iter_check_Ir":24984600.25}
== mutation check passed
```

A +50% change (`core/morton/encode3`, 145,518 → 218,274 Ir/iter) is a gate regression at every
pin. A +2 Ir/iter change of the four f64 dmath kernels is exact and visible in the records but below
the gate's floor (`unchanged`). Kernels that were not changed kept their exact Ir/iter, although the
binary, its path and its command line were different. With a 32-member top-level object (above
vx-json's 8-member index threshold, `RandomState`), `json/parse/256KiB` gave a different Ir/iter in
each of two runs of the same binary; an earlier run of `mutation-check` (output written at
05:21 UTC) gave 25,009,888.75 and 25,009,649.75, so four runs gave four values.

### R5: `pid-check`

`tools/m0/gate4-icount.sh pid-check` at `b1782da`, 05:25:39–05:26:10 UTC, load 8.52 → 9.61: the six
result lines are identical to the ones quoted in "Why the script sets `VALGRIND_OPTS=--vgdb=no`",
raw totals included; only the `binary:` line differs (`wf_776f8973-0f3-6`). This is the
subcommand as it was until `7b3e351`; the note of 2026-12-16 quotes the current one.

### R6: `cargo test --benches` ran the benchmarks and wrote records

The bench targets have `harness = false`. `cargo bench` passes `--bench` to them; `cargo test
--benches` and `cargo test --all-targets` build them in the test profile and run them with no
arguments, and vx-bench then runs every benchmark in wall mode and appends the results to
`docs/benchmarks/results/<id>.jsonl`. Observed at `23e3c70`: `cargo test -p vx-json --benches`
created `docs/benchmarks/results/json_parse_256KiB.jsonl` and `json_write_256KiB.jsonl` (deleted by
the reviewer; no number from them is used anywhere).

Fix (`b1782da`): each bench `main` returns early, with a message, in a build with
`debug_assertions` when it has no arguments. Checked:

- `cargo test -p vx-core -p vx-json -p vx-image --benches --target-dir target/hazard` prints, for
  each of the three, ``<name>: debug build run without arguments (as `cargo test` does): nothing
  measured``, and creates no file; a debug binary with arguments still runs (`--list`, and
  `--mode alloc --out none json/write`, exit status 0).
- The release binaries' code is unchanged: the guard comes after every panic location of each
  file. The binaries at `23e3c70` (`o/`, byte-identical to the measured ones) and at `b1782da`
  (`n/`) have the same size, ELF header and program headers; they differ only in the 8-byte
  build-id note and in the non-loaded `.symtab` / `.strtab` (plus one section-header byte for the
  `.strtab` size), and `nm` differs only in the ThinLTO suffix of one symbol (`python3 -I
  bindiff.py o/<x> n/<x>` and `diff <(nm o/<x> | sort) <(nm n/<x> | sort)`, appendix):

  ```text
  == core
  sizes 1141976 1141976
  section headers identical: False
  program headers identical: True ELF header identical: True
  differing bytes 37887 by section {'.note.gnu.build-id': 8, '.symtab': 479, '.strtab': 37399, 'section header table': 1}
  nm (symbol addresses, types, names without the .llvm.<hash> suffix): identical
  206c206
  < 0000000000010da2 r _RNvCsbtN8lh2S4Mt_12core_kernels5ALLOC.llvm.4939449227363453674
  ---
  > 0000000000010da2 r _RNvCsbtN8lh2S4Mt_12core_kernels5ALLOC.llvm.14581931961278065418
  == json
  sizes 1066880 1066880
  section headers identical: True
  program headers identical: True ELF header identical: True
  differing bytes 27 by section {'.note.gnu.build-id': 8, '.strtab': 19}
  nm (symbol addresses, types, names without the .llvm.<hash> suffix): identical
  208c208
  < 0000000000010c57 r _RNvCs8yBGgCN73gt_12json_kernels5ALLOC.llvm.15615990172263965718
  ---
  > 0000000000010c57 r _RNvCs8yBGgCN73gt_12json_kernels5ALLOC.llvm.16537884010447386585
  == image
  sizes 1134432 1134432
  section headers identical: False
  program headers identical: True ELF header identical: True
  differing bytes 35114 by section {'.note.gnu.build-id': 8, '.symtab': 465, '.strtab': 34640, 'section header table': 1}
  nm (symbol addresses, types, names without the .llvm.<hash> suffix): identical
  206c206
  < 00000000000113b9 r _RNvCseAPqk7kAHi4_13image_kernels5ALLOC.llvm.6688236300402945724
  ---
  > 00000000000113b9 r _RNvCseAPqk7kAHi4_13image_kernels5ALLOC.llvm.12039249480305514766
  ```

- Both builds, copied to paths of equal length and run with identical arguments
  (`<dir>/<x> --mode icount --icount-iters 8 --ll 9m --quiet --out <dir>/res/<o|n>-<x>.jsonl
  <filters>`, filters `core/dmath/f64 core/pool/churn core/xxh64/12MiB`, `json/parse` and
  `png/decode`, 05:08–05:09 UTC), gave identical raw counters in all 8 records.

Not fixed: `cargo test --release --benches` still runs them in wall mode (not run by the review;
a guard in release builds would change the measured binaries). See the limitations. (Superseded
2026-12-16: vx-bench itself now measures nothing without `--out`; see the note.)

### R7: other checks

- **AVX-512.** `objdump -d --no-show-raw-insn` (GNU Binutils 2.42) of the three measured
  executables, counted with `grep -c`:

  ```text
  core: lines 184759, %zmm 0, %k0-7 0, %xmm16-31/%ymm16-31 0, EVEX decorations {...} 0, %ymm 10060
  json: lines 171251, %zmm 0, %k0-7 0, %xmm16-31/%ymm16-31 0, EVEX decorations {...} 0, %ymm 1203
  image: lines 183294, %zmm 0, %k0-7 0, %xmm16-31/%ymm16-31 0, EVEX decorations {...} 0, %ymm 1616
  ```

  A test program (`fn main` printing `is_x86_feature_detected!` for `avx512f`, `avx2`, `bmi2` and
  `fma`; `rustc -O -C target-cpu=x86-64-v3 det.rs`) prints `avx512f=true avx2=true bmi2=true
  fma=true` natively and `avx512f=false avx2=true bmi2=true fma=true` under `valgrind --vgdb=no
  -q`. Every record has `target_cpu: x86-64-v3`, no `avx512*` target feature, opt-level 3 and
  `debug_assertions: false`.
- **Machine and toolchain lines** checked with `rustc -vV`, `ldd --version`, `systemd-detect-virt`,
  `/proc/cpuinfo`, `lscpu`, `/proc/meminfo`, `valgrind --version`, `jq --version` and
  `[profile.release]` of `Cargo.toml`: as stated above.
- **Tables 1–3 and the numbers in the prose:** `check.py` (appendix) recomputes `per_iter`,
  `per_iter_check` and `ir_exact` from the raw counters with exact fractions, checks the LL
  geometry that cachegrind reports, compares every table cell with the JSONL, and prints the
  numbers that the prose uses; it reports `BAD 0`.
- **ADR 0004 / evidence class:** no wall-clock number is given; wall mode ran with `--out none`.
- The description of the script change between `f7f0bbd` and `7bbb44a` (section "Git commit")
  matches `git diff f7f0bbd 7bbb44a -- tools/m0/gate4-icount.sh`.

### Findings

| # | finding | severity | status |
|---|---|---|---|
| 1 | Simulated misses (all kernels) and the Ir of allocating kernels depend on the command line, environment and executable path (R2, R3). The record called its numbers "a baseline that a later change … can be compared against" without that condition, and `--gate-misses` from another checkout fails on byte-identical binaries. | high | fixed in this document (answer, "Read first", interpretation 5, limitations); vx-bench change is a follow-up. **2026-12-16:** partly done: records carry `VALGRIND_OPTS`, `GLIBC_TUNABLES` and `MALLOC_*` (erratum 14(b)), not the rest of the environment; ADR 0026 L48 requires a `--gate-misses` baseline from the same command line, environment and executable path (see the note) |
| 2 | `cargo test --benches` / `--all-targets` ran every benchmark in wall mode and appended records to `docs/benchmarks/results/` (R6). | medium | fixed for debug builds (`b1782da`); release `cargo test` remains (limitations). **2026-12-16:** fixed in every build (erratum 14(c)): without `--out` or `VX_BENCH_OUT` vx-bench measures and writes nothing (see the note) |
| 3 | `analyze` did not check the LL geometry that cachegrind reports (selftest case 9 passed before). | low | fixed (`b1782da`) |
| 4 | `vx-bench-gate` accepts duplicate keys and ignores candidate-only keys (selftest case 8: 213 comparisons, `pass`). | low | not fixed (vx-bench, outside this record); `analyze` catches it. **2026-12-16:** repeated keys fixed (erratum 14(e): the gate exits 2; selftest case 8, see the note); candidate-only keys still do not affect the verdict (`new_in_candidate`) |
| 5 | The disabled allocator check is two relaxed atomic loads, not one. | low | fixed |
| 6 | Interpretation 3 gave the Ir change without tcache and fastbins as "up to +2.9%"; it ranges from −0.18% to +2.93%. | low | fixed |
| 7 | The `RandomState` claim for vx-json objects with more than 8 members was not measured. | low | fixed: measured (R4) |
| 8 | The gate alone does not see Ir changes below 0.5% (R4); the exact checks of `analyze` do. | low | no change needed (documented) |

## Note of 2026-12-16: vx-bench errata 14(a)–(e)

Added on 2026-12-16, after this record and its review. Commits `7b3e351` (errata 14(a)–(e)) and
`074daee` (their review fixes) changed vx-bench, `vx-bench-gate` and `tools/m0/gate4-icount.sh`.
Nothing above is deleted: statements that these changes make obsolete are marked "superseded
2026-12-16" where they stand, and this note gives the current state. Every measured number above
and every committed JSONL file are unchanged; those records were made before the changes and do
not carry the new `env` fields. Sources: `crates/vx-bench/README.md`, `src/cachegrind.rs`,
`src/machine.rs`, `src/runner.rs` and `src/gate.rs`, and the script's header.

- **14(a), vgdb.** vx-bench passes `--vgdb=no` to valgrind as its first option, which takes
  precedence over `VALGRIND_OPTS` and `.valgrindrc` (checked with valgrind 3.22, vx-bench
  README), and `child_command` shows it. `run`'s export of `VALGRIND_OPTS=--vgdb=no` is then
  redundant; the script keeps it so that `run` stays the command of this record.
- **14(b), environment.** Records carry `env.valgrind_opts` (`VALGRIND_OPTS`) and
  `env.glibc_tunables` (`GLIBC_TUNABLES`), each a string or null, and `env.malloc_vars` (every
  `MALLOC_*` variable). The rest of the process environment is still not recorded, although R3
  shows that one more 500-byte variable alone moved `core/dmath/f64/exp` from 98 to 106 L1 misses
  per iteration. So the limitation "`vx-bench` does not record the client's environment" and the
  remarks of R2 and R3 still hold for every other variable, and for every record of this
  document. ADR 0026 L48 rules that a `--gate-misses` baseline must come from the same command
  line, environment and executable path as the candidate.
- **14(c), output.** vx-bench has no default destination. A run without `--out` or
  `VX_BENCH_OUT` measures nothing: with no arguments at all, which is how `cargo test --benches`
  and `--all-targets` run bench targets in any profile, it prints a note on stderr and exits 0;
  with other arguments (`cargo bench` passes `--bench`) it exits 2 ("no output destination");
  `--list` and `--help` need no destination (unit test `no_output_destination_measures_nothing`
  for `--list`; `--help` returns before the check, `run_with_env` in `src/runner.rs`).
  This supersedes the limitation on `cargo test --release --benches`, R6's "Not fixed" and the
  "release `cargo test` remains" of finding 2, except when `VX_BENCH_OUT` is set in that
  environment, which counts as a destination. The debug-build guard of `b1782da` is kept and
  still returns first.
- **14(d), the absolute miss floor (as revised in `074daee`).** A change of L1 or LL misses
  counts when |cand − base| > max(T · |base|, K / N) per iteration, with T the relative threshold
  (`--floor-misses`, 2%, raised by the history fence and, for a record with `ir_exact: false`, to
  at least the spread of its two windows, `summary.max / summary.min − 1`, as for Ir in
  interpretation 3; `compare_icount` in `src/gate.rs`), K = `--floor-misses-abs` (default 1 miss
  per window) and N = `harness.iters`. A base ≤ 0 has no ratio, and its difference is judged in
  misses per window. At N = 8, 0 → 0.125 (one miss per window) is therefore `unchanged` and
  0 → 0.25 a regression (gate unit test `icount_misses_absolute_floor`). This supersedes the end
  of interpretation 4 and widens "Read first"'s `unchanged` for the miss metrics. Ir keeps its
  purely relative rule.
- **14(e), repeated keys.** `vx-bench-gate` refuses a record key that occurs twice across the
  baseline files or across the candidate files (exit 2, both places named); history files may
  repeat keys. This fixes the duplicate-key half of finding 4. The other half stands: keys that
  only the candidate has are listed in `new_in_candidate` and do not affect the verdict.
- **`pid-check`.** Since `7b3e351` the subcommand runs valgrind directly
  (`--tool=cachegrind --cache-sim=no`) on the core bench executable's `--help`, with `--vgdb=yes`
  (valgrind's default) and `--vgdb=no`, at client PIDs of 3, 4 and 5 digits, and prints
  whole-program `I refs`. These are not comparable with the N.Ir totals quoted in "Why the script
  sets `VALGRIND_OPTS=--vgdb=no`". The old version measured `core/dmath/f32/exp` through
  vx-bench, which now passes `--vgdb=no` itself, so with the current vx-bench it would show
  `--vgdb=no` twice; its output (quoted above, and R5) needs a checkout before `7b3e351` and was
  not re-run here. The current version, run on `01b033c` at 2026-12-16 12:40:08–12:42:19 UTC (it
  builds the benches first; 1-minute load 13.65 → 15.20), on this record's VM type (4 vCPU Intel
  Xeon @ 2.10GHz, family/model/stepping 6/207/2; glibc 2.39; valgrind-3.22.0; rustc 1.97.0,
  x86-64-v3):

  ```text
  binary: /home/user/voxel-game-engine/.claude/worktrees/wf_71a57545-118-1/target/x86-64-v3/release/deps/core_kernels-d2e6bb225931f15a --help
  --vgdb=yes, 120 processes started first: I refs 472,401
  --vgdb=yes, 1100 processes started first: I refs 472,401
  --vgdb=yes, 10100 processes started first: I refs 472,397
  --vgdb=no, 120 processes started first: I refs 470,108
  --vgdb=no, 1100 processes started first: I refs 470,108
  --vgdb=no, 10100 processes started first: I refs 470,108
  ```

  The pattern is the record's: with valgrind's default the 5-digit PIDs cost 4 instructions fewer
  and the 3- and 4-digit cases are equal; with `--vgdb=no` all three counts are equal. The
  whole-program totals depend on the caller's environment, as start-up counts do in R3; only the
  pattern is evidence. On `9df49ff` the same loop run by hand from another shell (same unshare and
  valgrind commands, `GLIBC_TUNABLES`, `VALGRIND_OPTS` and `MALLOC_*` unset, the same binary) gave
  652 fewer `I refs` in every line (471,749, 471,749, 471,745; 469,456 three times), with the same
  pattern (independent check of the follow-ups, 2026-12-16 14:02:37–14:03:03 UTC). A re-run on
  the same VM on `9f508f0` (`3f71bc0`, which added this note, merged into `3814937`; the working
  tree differed only in docs and in comments of crates these subcommands do not build), at
  2026-12-16 13:28:20–13:29:48 UTC (1-minute load 7.66 → 7.01), printed the same six `I refs`
  lines; only the worktree directory in the `binary:` line differs (`wf_71a57545-118-3`).
- **`selftest` re-run.** `tools/m0/gate4-icount.sh selftest` on `01b033c`, 2026-12-16
  12:39:05–12:39:41 UTC (it builds `vx-bench-gate` and runs no benchmark), ended with `== selftest
  passed: analyze passed the unchanged copy and failed each of the 10 planted differences`. Its
  output equals R4's apart from the temporary directory names and these lines of cases 4 and 8
  (case 8's first line is the gate's message on stderr, printed before the case header; the
  trailing space after `exit 2` is removed here):

  ```text
  == case 4: LL misses 0 -> 0.125 (core/xxh64/4MiB, 9m)
     analyze: exit 1 (expected 1)
       FAIL: per-iteration values of run 1 and run 2 differ in these records (id, LL):
         core/xxh64/4MiB 9437184,9,64
     gate run 1 vs run 2 --gate-misses: exit 0 {"verdict":"pass","counts":{"unchanged":216}}
  ```

  ```text
  vx-bench-gate: record key "core/rng/f32 | icount | - | {\"draws\":65536} | 33554432,16,64" occurs twice, at /tmp/tmp.ScS9x5cPmP/case8/0005-icount-run1.jsonl:16 and at /tmp/tmp.ScS9x5cPmP/case8/0005-icount-run1.jsonl:18: a result set holds one record per key (split several runs into one file each)
  == case 8: a 9m record relabelled with the 32m pin (core/rng/f32)
     analyze: exit 1 (expected 1)
       FAIL: provenance of /tmp/tmp.ScS9x5cPmP/case8/0005-icount-run1.jsonl
       FAIL: per-iteration values of run 1 and run 2 differ in these records (id, LL):
         core/rng/f32 33554432,16,64
       FAIL: gate verdict  or a comparison other than unchanged
     gate run 1 vs run 2 --gate-misses: exit 2
  ```

  In case 4 the gate now gives `pass` with 216 `unchanged` (R4: exit 1, one regression), and only
  `analyze`'s exact run 1 vs run 2 check fails the planted step. In case 8 the gate refuses the
  relabelled file (exit 2, no verdict; R4: exit 0, `pass` with 213 `unchanged`), so `analyze`
  prints an empty verdict in its FAIL line. The gate alone still passes 6 of the 10 planted
  differences (cases 2, 4, 5, 7, 9 and 11; R4: 2, 5, 7, 8, 9 and 11). A re-run on `9f508f0` at
  2026-12-16 13:27:53–13:28:20 UTC (1-minute load 6.48 → 7.66) ended with the same line, exit
  status 0, and differs from R4's output in exactly the case 4 and case 8 lines quoted above
  (apart from the temporary directory names).
- **The committed data under the current gate.** On the same tree, 2026-12-16 12:45:53–12:45:55
  UTC, `tools/m0/gate4-icount.sh analyze` ends with `== all checks passed`, and every line it
  prints is in "Results" apart from its three table titles, which the section headings replace;
  so run 1 vs run 2 with `--gate-misses` is still `pass` with 216 `unchanged`. And
  `tools/m0/gate4-icount.sh compare docs/benchmarks/results/0005-review-rerun` prints R2's quoted
  output line for line, so `--gate-misses` across the two environments still fails: for
  `core/dmath/f64/exp` (100 → 107 L1 misses per iteration, N = 8) the relative bound, 2% of 800
  misses per window, is above the floor of 1, and the ratio rule applies as before. Both
  subcommands gave the same results on `9f508f0` at 2026-12-16 13:30:13–13:30:14 UTC.

## Raw data

- `results/0005-icount-run1.jsonl`, `results/0005-icount-run2.jsonl`: 72 records each, in run
  order (vx-core, vx-json, vx-image; for each kernel the 9m, 16m and 32m pins). The raw cachegrind
  totals of every event at N, 2N and 3N are in `counters`.
- `results/0005-icount-glibc-no-tcache-fastbins.jsonl`: 7 records (diagnostic, 32 MiB pin).
- `results/0005-alloc.jsonl`: 24 records.
- `results/0005-review-rerun/`: the review's complete re-run (R1), the same four files made by
  `GATE4_OUT=<dir> tools/m0/gate4-icount.sh run` at `23e3c70` from another worktree, copied
  unchanged. They are a second baseline for the review's environment, not a replacement for the
  files above.

## Appendix: analysis

The analysis is the `analyze` function of `tools/m0/gate4-icount.sh` (jq over the JSONL, plus
`vx-bench-gate` built from the same commit). It exits with status 1 when a provenance check fails,
when any per-iteration value differs between run 1 and run 2, or when the gate's verdict is not
`pass` with every comparison `unchanged`.

A second check by the implementer (`python3 -I verify.py docs/benchmarks/results`, script below,
not part of the repository) recomputes `per_iter`, `per_iter_check` and `ir_exact` from the raw `counters` of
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

## Appendix: the review's scripts

These scripts are not part of the repository; they are reproduced here so that every number of
section R comes from a recorded command. Run them from the repository root with `python3 -I`
(Python 3.13) or bash.

`check.py`, run at `b1782da` with this document as committed (2026-12-16T05:37:25Z):
`python3 -I check.py docs/benchmarks/results docs/benchmarks/0005-m0-icount-ll-pins.md
docs/benchmarks/results/0005-review-rerun | grep -v '^   differs:'` (the omitted lines list, for
each of the 51 re-run records per run that differ from the committed run 1, the events that
differ; `compare` in R2 shows the same differences per kernel). Its output:

```text
run1 vs run2: per_iter+check+ir_exact identical 72/72, raw counters identical 72/72
Ir same at all pins 24/24, L1 same at all pins 24/24
ir_exact true 60 of 72
min Ir/iter (113702.0, 'core/dmath/f64/ln')
allocating kernels 7 ['json/parse/256KiB', 'json/write/256KiB', 'png/encode/level6', 'png/encode/default-options', 'png/decode/level6', 'deflate/compress/level6-1MiB', 'deflate/decompress/level6-1MiB']
non-exact kernels ['json/parse/256KiB', 'png/encode/level6', 'png/encode/default-options', 'deflate/compress/level6-1MiB'] all allocate: True
  json/parse/256KiB: diff 4220.5 = 168.770 ppm
  png/encode/level6: diff -5.5 = -0.133 ppm
  png/encode/default-options: diff 359.0 = 28.142 ppm
  deflate/compress/level6-1MiB: diff 397.625 = 1.352 ppm
diag Ir change: max +2.932% (json/parse/256KiB), min -0.177% (png/encode/level6)
L1 window differs: 5 ['deflate/compress/level6-1MiB', 'json/parse/256KiB', 'json/write/256KiB', 'png/encode/default-options', 'png/encode/level6']
LL window differs: 2 ['png/encode/default-options', 'png/encode/level6']
12MiB control LL/iter {'9m': 196612.0, '16m': 0.0, '32m': 0.0} lines 196608
load/date {'run1': (14.99, 18.96, '2026-12-16T03:28:08Z', '2026-12-16T03:39:51Z'), 'run2': (14.07, 18.47, '2026-12-16T03:40:44Z', '2026-12-16T03:50:53Z'), 'diag': (16.56, 20.94, '2026-12-16T03:51:38Z', '2026-12-16T03:54:52Z'), 'alloc': (20.94, 20.94, '2026-12-16T03:55:14Z', '2026-12-16T03:55:16Z')}
commits {'f7f0bbd595283ed612a001eb45c7dd6e31d0a413'} dirty {False}
rerun 0005-icount-run1.jsonl vs committed run1: per_iter+check identical 21/72, raw counters identical 0/72
rerun 0005-icount-run2.jsonl vs committed run1: per_iter+check identical 21/72, raw counters identical 0/72
rerun diag per_iter identical 0 / 7
   diag json/parse/256KiB: Ir/iter 25740550.0 -> 25740262.0 (-11.189 ppm), ir_exact True
   diag json/write/256KiB: Ir/iter 12368060.0 -> 12368060.0 (+0.000 ppm), ir_exact True
   diag png/encode/level6: Ir/iter 41216567.0 -> 41216562.0 (-0.121 ppm), ir_exact True
   diag png/encode/default-options: Ir/iter 12768138.0 -> 12768170.0 (+2.506 ppm), ir_exact True
   diag png/decode/level6: Ir/iter 13778295.0 -> 13778231.0 (-4.645 ppm), ir_exact True
   diag deflate/compress/level6-1MiB: Ir/iter 294190443.0 -> 294190341.0 (-0.347 ppm), ir_exact True
   diag deflate/decompress/level6-1MiB: Ir/iter 27939450.0 -> 27939450.0 (+0.000 ppm), ir_exact True
rerun alloc per_iter identical 24 / 24
BAD 0
```

```python
"""Independent reviewer check of B-0005 (docs/benchmarks/0005-m0-icount-ll-pins.md).

Usage: python3 -I check.py <results dir> <doc.md> [<rerun dir>]

Recomputes per_iter / per_iter_check / ir_exact from the raw counters with exact rationals,
checks each record's cachegrind-reported LL geometry against its preset, compares run 1 and run 2,
parses every cell of Tables 1-3 in the doc and compares it with the JSONL, and (optionally)
compares a re-run's per-iteration values with the committed ones.
"""
import json
import re
import sys
from fractions import Fraction as F

R, DOC = sys.argv[1], sys.argv[2]
RERUN = sys.argv[3] if len(sys.argv) > 3 else None
EV = ["Ir", "I1mr", "ILmr", "Dr", "D1mr", "DLmr", "Dw", "D1mw", "DLmw"]
PINS = {"9m": (9437184, 9), "16m": (16777216, 16), "32m": (33554432, 16)}
bad = 0


def check(cond, msg):
    global bad
    if not cond:
        bad += 1
        print("BAD:", msg)


def load(p):
    with open(p) as f:
        return [json.loads(line) for line in f if line.strip()]


def exact(v):
    # Stored values are f64 of (integer / N); N = 8, so they are exact binary fractions.
    return F(v)


r1 = load(R + "/0005-icount-run1.jsonl")
r2 = load(R + "/0005-icount-run2.jsonl")
dg = load(R + "/0005-icount-glibc-no-tcache-fastbins.jsonl")
al = load(R + "/0005-alloc.jsonl")

for name, recs in (("run1", r1), ("run2", r2), ("diag", dg)):
    for r in recs:
        h = r["harness"]
        n = h["iters"]
        c = r["counters"]
        preset = h["cache"]["ll_preset"]
        size, assoc = PINS[preset]
        ll_desc = [d for d in h["cache"]["simulated"] if d.startswith("LL cache:")]
        m = re.match(r"LL cache:\s+(\d+) B, 64 B, (\d+)-way associative", ll_desc[0]) if ll_desc else None
        check(m is not None and int(m.group(1)) == size and int(m.group(2)) == assoc,
              f"{name} {r['id']} {preset}: cachegrind desc {ll_desc}")
        check(f"--LL={size},{assoc},64" in h["child_command"], f"{name} {r['id']} child_command LL")
        check(h["cache"]["I1"] == "32768,8,64" and h["cache"]["D1"] == "32768,8,64", f"{name} L1 geometry")
        for e in EV:
            a, b, d = c["N." + e], c["2N." + e], c["3N." + e]
            check(F(b - a, n) == exact(r["per_iter"][e]), f"{name} per_iter {r['id']} {preset} {e}")
            check(F(d - b, n) == exact(r["per_iter_check"][e]), f"{name} check {r['id']} {preset} {e}")
        ex = (c["2N.Ir"] - c["N.Ir"]) == (c["3N.Ir"] - c["2N.Ir"])
        check(ex == h["ir_exact"], f"{name} ir_exact {r['id']} {preset}")
        check(r["toolchain"]["target_cpu"] == "x86-64-v3", "target_cpu")
        check(not any(f.startswith("avx512") for f in r["toolchain"]["target_features"]), "avx512 feature")
        check(r["toolchain"]["opt_level"] == "3" and r["toolchain"]["debug_assertions"] is False, "opt")
        check(r["kind"] == "icount" and r["exit_status"] == 0, "kind/exit")


def key(r):
    return (r["id"], r["harness"]["cache"]["ll_preset"])


m1 = {key(r): r for r in r1}
m2 = {key(r): r for r in r2}
check(len(r1) == 72 and len(m1) == 72 and set(m1) == set(m2), "72 unique keys in both runs")
ids = []
for r in r1:
    if r["id"] not in ids:
        ids.append(r["id"])
check(len(ids) == 24, "24 kernels")
same = sum(m1[k]["per_iter"] == m2[k]["per_iter"] and m1[k]["per_iter_check"] == m2[k]["per_iter_check"]
           and m1[k]["harness"]["ir_exact"] == m2[k]["harness"]["ir_exact"] for k in m1)
raw_same = sum(m1[k]["counters"] == m2[k]["counters"] for k in m1)
print(f"run1 vs run2: per_iter+check+ir_exact identical {same}/72, raw counters identical {raw_same}/72")


def l1(p):
    return p["I1mr"] + p["D1mr"] + p["D1mw"]


def ll(p):
    return p["ILmr"] + p["DLmr"] + p["DLmw"]


# Ir and L1 independent of the pin.
ir_same = sum(len({m1[(i, p)]["per_iter"]["Ir"] for p in PINS}) == 1 for i in ids)
l1_same = sum(len({l1(m1[(i, p)]["per_iter"]) for p in PINS}) == 1 for i in ids)
print(f"Ir same at all pins {ir_same}/24, L1 same at all pins {l1_same}/24")
print("ir_exact true", sum(r["harness"]["ir_exact"] for r in r1), "of 72")
print("min Ir/iter", min((r["per_iter"]["Ir"], r["id"]) for r in r1))

# ---- parse the doc's tables -------------------------------------------------------------------
doc = open(DOC).read()


def table_after(heading):
    i = doc.index(heading)
    rows = []
    started = False
    for line in doc[i:].splitlines()[1:]:
        if line.startswith("|"):
            started = True
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if cells[0].startswith("---") or cells[0] == "kernel":
                continue
            rows.append(cells)
        elif started:
            break
    return rows


def num(s):
    return float(s.replace(",", ""))


t1 = table_after("### Table 1")
check(len(t1) == 24, f"Table 1 has {len(t1)} rows")
for cells in t1:
    kid = cells[0].strip("`")
    r32, r9, r16 = m1[(kid, "32m")], m1[(kid, "9m")], m1[(kid, "16m")]
    exact_all = all(m1[(kid, p)]["harness"]["ir_exact"] for p in PINS)
    check(num(cells[1]) == r32["per_iter"]["Ir"], f"T1 Ir {kid}")
    check(cells[2] == ("yes" if exact_all else "no"), f"T1 exact {kid}")
    check(num(cells[3]) == l1(r32["per_iter"]), f"T1 L1 {kid}")
    check(num(cells[4]) == ll(r9["per_iter"]), f"T1 LL9 {kid}")
    check(num(cells[5]) == ll(r16["per_iter"]), f"T1 LL16 {kid}")
    check(num(cells[6]) == ll(r32["per_iter"]), f"T1 LL32 {kid}")

t2 = table_after("### Table 2")
md = {r["id"]: r for r in dg}
check(len(t2) == 7 and len(md) == 7, "Table 2 rows")
for cells in t2:
    kid = cells[0].strip("`")
    r, d = m1[(kid, "32m")], md[kid]
    check(num(cells[1]) == r["per_iter"]["Ir"], f"T2 Ir default {kid}")
    check(cells[2] == ("yes" if r["harness"]["ir_exact"] else "no"), f"T2 exact default {kid}")
    check(num(cells[3]) == d["per_iter"]["Ir"], f"T2 Ir diag {kid}")
    check(cells[4] == ("yes" if d["harness"]["ir_exact"] else "no"), f"T2 exact diag {kid}")
    check(cells[5].strip("`") == d["params"]["env_glibc_tunables"], f"T2 tunables {kid}")

t3 = table_after("### Table 3")
ma = {r["id"]: r for r in al}
check(len(t3) == 24 and len(ma) == 24, "Table 3 rows")
for cells in t3:
    kid = cells[0].strip("`")
    a = ma[kid]
    for col, k in zip(cells[1:5], ["allocs", "reallocs", "deallocs", "bytes_allocated"]):
        check(num(col) == a["per_iter"][k], f"T3 {k} {kid}")
    check(num(cells[5]) == a["counters"]["peak_live_bytes_above_start"], f"T3 peak {kid}")
    check(a["harness"]["iters"] == 10, "alloc iters 10")

# Prose claims.
allocating = [i for i in ids if ma[i]["per_iter"]["allocs"] > 0]
print("allocating kernels", len(allocating), allocating)
nonexact = [i for i in ids if not m1[(i, "32m")]["harness"]["ir_exact"]]
print("non-exact kernels", nonexact, "all allocate:", set(nonexact) <= set(allocating))
for i in nonexact:
    p = m1[(i, "32m")]
    a, b = F(p["per_iter"]["Ir"]), F(p["per_iter_check"]["Ir"])
    print(f"  {i}: diff {float(b - a)} = {float((b - a) / a * 10**6):.3f} ppm")
dmax = max(((md[i]["per_iter"]["Ir"] / m1[(i, "32m")]["per_iter"]["Ir"] - 1) * 100, i) for i in md)
dmin = min(((md[i]["per_iter"]["Ir"] / m1[(i, "32m")]["per_iter"]["Ir"] - 1) * 100, i) for i in md)
print(f"diag Ir change: max {dmax[0]:+.3f}% ({dmax[1]}), min {dmin[0]:+.3f}% ({dmin[1]})")
l1d = sorted({k[0] for k, r in m1.items() if l1(r["per_iter"]) != l1(r["per_iter_check"])})
lld = sorted({k[0] for k, r in m1.items() if ll(r["per_iter"]) != ll(r["per_iter_check"])})
print("L1 window differs:", len(l1d), l1d)
print("LL window differs:", len(lld), lld)
ctl = {p: ll(m1[("core/xxh64/12MiB", p)]["per_iter"]) for p in PINS}
print("12MiB control LL/iter", ctl, "lines", (12 << 20) // 64)
loads = {n: (min(min(r["env"]["load_start"][0], r["env"]["load_end"][0]) for r in rs),
             max(max(r["env"]["load_start"][0], r["env"]["load_end"][0]) for r in rs),
             min(r["date_utc"] for r in rs), max(r["date_utc"] for r in rs))
         for n, rs in (("run1", r1), ("run2", r2), ("diag", dg), ("alloc", al))}
print("load/date", loads)
print("commits", {r["git"]["commit"] for r in r1 + r2 + dg + al}, "dirty", {r["git"]["dirty"] for r in r1 + r2 + dg + al})

# ---- optional re-run comparison ---------------------------------------------------------------
if RERUN:
    for fname in ("0005-icount-run1.jsonl", "0005-icount-run2.jsonl"):
        rr = {key(r): r for r in load(RERUN + "/" + fname)}
        check(set(rr) == set(m1), f"rerun {fname} keys")
        pi = sum(rr[k]["per_iter"] == m1[k]["per_iter"] and rr[k]["per_iter_check"] == m1[k]["per_iter_check"]
                 for k in m1 if k in rr)
        raw = sum(rr[k]["counters"] == m1[k]["counters"] for k in m1 if k in rr)
        diffs = [k for k in m1 if k in rr and (rr[k]["per_iter"] != m1[k]["per_iter"]
                                               or rr[k]["per_iter_check"] != m1[k]["per_iter_check"])]
        print(f"rerun {fname} vs committed run1: per_iter+check identical {pi}/72, raw counters identical {raw}/72")
        for k in diffs:
            a, b = m1[k], rr[k]
            ev = [e for e in EV if a["per_iter"][e] != b["per_iter"][e] or a["per_iter_check"][e] != b["per_iter_check"][e]]
            print("   differs:", k, ev, {e: (a["per_iter"][e], b["per_iter"][e]) for e in ev})
    rd = {r["id"]: r for r in load(RERUN + "/0005-icount-glibc-no-tcache-fastbins.jsonl")}
    print("rerun diag per_iter identical", sum(rd[i]["per_iter"] == md[i]["per_iter"] and rd[i]["per_iter_check"] == md[i]["per_iter_check"] for i in md), "/ 7")
    for i in md:
        a, b = F(md[i]["per_iter"]["Ir"]), F(rd[i]["per_iter"]["Ir"])
        print(f"   diag {i}: Ir/iter {float(a)} -> {float(b)} ({float((b - a) / a * 10**6):+.3f} ppm), ir_exact {rd[i]['harness']['ir_exact']}")
    ra = {r["id"]: r for r in load(RERUN + "/0005-alloc.jsonl")}
    print("rerun alloc per_iter identical", sum(ra[i]["per_iter"] == ma[i]["per_iter"] and ra[i]["counters"]["peak_live_bytes_above_start"] == ma[i]["counters"]["peak_live_bytes_above_start"] for i in ma), "/ 24")

print("BAD", bad)
```

`cmp.py` (R3):

```python
"""Compare icount records of a later run with the committed run 1, record by record.

Usage: python3 -I cmp.py COMMITTED_RUN1.jsonl OTHER.jsonl
"""
import json
import sys


def load(p):
    with open(p) as f:
        return [json.loads(line) for line in f if line.strip()]


def l1(p):
    return p["I1mr"] + p["D1mr"] + p["D1mw"]


def ll(p):
    return p["ILmr"] + p["DLmr"] + p["DLmw"]


a = {(r["id"], r["harness"]["cache"]["LL"]): r for r in load(sys.argv[1])}
b = load(sys.argv[2])
pairs = [(a[(r["id"], r["harness"]["cache"]["LL"])], r) for r in b]
count = lambda f: sum(1 for x, y in pairs if f(x, y))
print(json.dumps({
    "records": len(pairs),
    "every_event_identical": count(lambda x, y: x["per_iter"] == y["per_iter"] and x["per_iter_check"] == y["per_iter_check"]),
    "raw_counters_identical": count(lambda x, y: x["counters"] == y["counters"]),
    "ir_identical": count(lambda x, y: x["per_iter"]["Ir"] == y["per_iter"]["Ir"]),
    "ir_exact": count(lambda x, y: y["harness"]["ir_exact"]),
    "l1_identical": count(lambda x, y: l1(x["per_iter"]) == l1(y["per_iter"])),
    "ll_identical": count(lambda x, y: ll(x["per_iter"]) == ll(y["per_iter"])),
}))
for x, y in pairs:
    pin = y["harness"]["cache"]["ll_preset"]
    if pin == "32m" and l1(x["per_iter"]) != l1(y["per_iter"]):
        print(f"  {y['id']}: L1 misses/iter {l1(x['per_iter'])} -> {l1(y['per_iter'])}")
    if ll(x["per_iter"]) != ll(y["per_iter"]):
        print(f"  {y['id']} {pin}: LL misses/iter {ll(x['per_iter'])} -> {ll(y['per_iter'])}")
    if y["id"] == "core/dmath/f64/exp" and pin == "32m":
        print(f"  core/dmath/f64/exp 32m: N.Ir {x['counters']['N.Ir']} -> {y['counters']['N.Ir']}")
```

`replica.sh` (R3, attempt 2):

```sh
#!/usr/bin/env bash
# Replays the core part of `tools/m0/gate4-icount.sh run` (run 1) the way the script starts the
# binary (bash, set -euo pipefail, measurement_env, "$exe" ... --out <path>), with an output path
# of the same length as the committed one (docs/benchmarks/results/0005-icount-run1.jsonl).
# Run from the repository root.
set -euo pipefail
unset GLIBC_TUNABLES
for v in $(env | sed -n 's/^\(MALLOC_[A-Za-z0-9_]*\)=.*/\1/p'); do
    unset "$v"
done
export VALGRIND_OPTS=--vgdb=no
CORE=$PWD/target/x86-64-v3/release/deps/core_kernels-d2e6bb225931f15a
OUT=docs/benchmarks/results/0005-icount-runX.jsonl
[ ! -e "$OUT" ] || { echo "$OUT exists" >&2; exit 1; }
"$CORE" --mode icount --icount-iters 8 --ll 9m,16m,32m --out "$OUT"
```

`bindiff.py` (R6), run in the directory that holds the copies `o/` and `n/` together with the
`nm` comparison:

```sh
for k in core json image; do
    echo "== $k"
    python3 -I bindiff.py o/$k n/$k
    diff <(nm o/$k | sed 's/\.llvm\.[0-9]*$//' | sort) <(nm n/$k | sed 's/\.llvm\.[0-9]*$//' | sort) > /dev/null &&
        echo "nm (symbol addresses, types, names without the .llvm.<hash> suffix): identical"
    diff <(nm o/$k | sort) <(nm n/$k | sort)
done
```

```python
"""Which ELF sections differ between two builds of one binary (byte offsets mapped to sections).

Usage: python3 -I bindiff.py OLD NEW
"""
import struct
import sys


def sections(data):
    # ELF64 little-endian: section header table offset, entry size, count, string table index.
    shoff, = struct.unpack_from("<Q", data, 0x28)
    shentsize, shnum, shstrndx = struct.unpack_from("<HHH", data, 0x3A)
    hdrs = [struct.unpack_from("<IIQQQQIIQQ", data, shoff + i * shentsize) for i in range(shnum)]
    stroff = hdrs[shstrndx][4]
    out = []
    for h in hdrs:
        name_off, typ, size, off = h[0], h[1], h[5], h[4]
        end = data.index(b"\0", stroff + name_off)
        name = data[stroff + name_off:end].decode()
        out.append((name, off, size if typ != 8 else 0))  # SHT_NOBITS occupies no file bytes
    return out, (shoff, shoff + shentsize * shnum)


a, b = open(sys.argv[1], "rb").read(), open(sys.argv[2], "rb").read()
print("sizes", len(a), len(b))
sa, ta = sections(a)
sb, tb = sections(b)
print("section headers identical:", sa == sb)
phoff, = struct.unpack_from("<Q", a, 0x20)
phentsize, phnum = struct.unpack_from("<HH", a, 0x36)
ph = slice(phoff, phoff + phentsize * phnum)
print("program headers identical:", a[ph] == b[ph], "ELF header identical:", a[:64] == b[:64])
diff = [i for i in range(min(len(a), len(b))) if a[i] != b[i]]
where = {}
for i in diff:
    name = next((n for n, o, s in sa if o <= i < o + s), "section header table" if ta[0] <= i < ta[1] else "outside sections")
    where[name] = where.get(name, 0) + 1
print("differing bytes", len(diff), "by section", where)
```

AVX-512 counts (R7), on copies of the measured executables:
`objdump -d --no-show-raw-insn o/$k > $k.dis`, then `grep -c '%zmm'`, `grep -cE '%k[0-7]'`,
`grep -cE '%[xy]mm(1[6-9]|2[0-9]|3[01])'`, `grep -cE '\{(%k|1to|[rs]n|rd|ru|rz|sae)'` and
`grep -c '%ymm'` on `$k.dis`.
