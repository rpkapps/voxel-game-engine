# B-0003: M0 gate 2: `dmath`, RNG and hash goldens across build variants

**Gate:** M0 exit gate (2) of SYNTHESIS §6: "the `dmath`, RNG and hash goldens are exact across the
`x86-64-v3` and AVX-512 builds" (also ADR 0002 §7 and Verification, ADR 0004 §2, ADR 0019 L20).
This record is the vx-core part of DT-1 (ACCEPTANCE §DT-1), whose full form (per-tick state hashes of
DS1–DS10 replays) is the M4 gate B-DET-2 / B-SIMD-DET and is **not** covered here.

**Evidence class:** (a) counters only (ADR 0004 §1): test counts, bit patterns, digests and
instruction counts. No wall-clock number is reported; none was used for any conclusion.

**Verdict: pass.** All five gate builds pass every vx-core test (and the exhaustive `f32` sweep in
(a) and (c)), print byte-identical golden dumps (649 890 lines, total digest `222027F9F3F50A6B`)
and golden tables, the AVX-512 builds contain and execute EVEX code in vx-core functions, no build
has an FMA instruction in vx-core or the example, and the negative control is detected. One
machine and one toolchain only; Windows was not run (see Limitations).

**Date:** 2026-12-16. Script run 02:35:34Z to 03:57:14Z (UTC); the post-hoc checks (Appendix B)
ran afterwards on the same outputs.

**Machine:** the cloud dev container (AGENTS.md §3): Intel Xeon @ 2.10GHz, family/model/stepping
6/207/2 (rustc: `emeraldrapids`), flags incl. `fma avx2 bmi2 avx512f avx512dq avx512bw avx512vl
avx512_fp16`; 4 vCPUs, 16 473 156 kB RAM; Linux 6.18.44-fc-v2641 (docker); glibc 2.39
(Ubuntu 2.39-0ubuntu8.12). Shared with other agents' jobs during the run (load averages under
Results); load affects timing only, and no timing is used.

**Toolchain:** rustc 1.97.0 (2d8144b78 2026-07-07), LLVM 22.1.6, cargo 1.97.0 (c980f4866
2026-06-30); linker clang 18.1.3 with LLD 18.1.3 (`.cargo/config.toml`); GNU objdump 2.42,
jq 1.7, valgrind 3.22.0, GNU gdb 15.1, Python 3.13.18.

**Git commit of the measured code:** `8b6af53ae356c45bb7654db671aef4f54fd24309` (adds
`golden_dump.rs` and the script). The tree was clean when the run started and when it ended
(`"dirty": false` in the JSON); this document and its results files were added in the next
commit.

**Scope:** one machine, one OS (Linux, glibc 2.39), one toolchain (rustc 1.97.0, LLVM 22.1.6), five
build variants of the same source plus a negative control. Windows/MSVC, other CPUs and other
toolchain versions are not covered; see Limitations.

## Inventory: golden and pinned-value tests

### vx-core (all run in every build variant below)

"Pinned" means the test compares with constants written in the source (bit patterns, digests or
known-answer vectors), so the same test passing in two builds shows that both builds produce those
values. "Reference" means the test compares with an independent computation at run time.

| test | module | kind | what it pins or checks |
|---|---|---|---|
| `golden_vectors` | `dmath` | pinned | `f64` and `f32` bit patterns of 10 unary functions on 13–18 inputs each (`GOLDEN_UNARY`); `pow` and `atan2`, `f64` and `f32`, on 16 pairs; FNV-1a digests of 20 000 outputs per unary function and width (`GOLDEN_DIGEST64`, `GOLDEN_DIGEST32`) |
| `golden_digests_binary` | `dmath` | pinned | digests of 24 000 `pow` and `atan2` results each, `f64` and `f32` (`GOLDEN_DIGEST2`) |
| `known_glibc_inaccuracies` | `dmath` | pinned | exact bits of `cos` at the Kahan–McDonald argument; `sin` = 1.0 there |
| `two_over_pi_table_matches_fdlibm` | `dmath` | pinned | the 1536-bit 2/π table against FDLIBM's `ipio2` |
| `std_constants_match_fdlibm_bits` | `dmath::f64` | pinned | bit patterns of the constants shared with `core::f64::consts` |
| `exact_results` | `dmath` | pinned (exact math) | `exp2(k)`, `log2(2^k)` for every `k`, exact integer powers |
| `special_values_unary_f64`, `special_values_unary_f32`, `special_values_binary` | `dmath` | reference (std) | ±0, ±∞ and NaN results equal std's bit for bit (NaN canonical); others within the bounds |
| `accuracy_f64_*`, `accuracy_f32_all`, `symmetry_and_sin_cos_consistency`, `large_reduction_matches_medium_reduction` | `dmath` | reference (std, glibc) | error bounds and internal consistency (not bit pins) |
| `golden_vectors_are_sane`, `golden_digest_inputs_are_sane` | `dmath` | reference (std) | the pinned values are within the documented error bounds |
| `trig_exact_cross_check_python`, `two_over_pi_table_matches_python_machin` | `dmath` | reference (python3 exact arithmetic) | optional: they call `python3` and return early without it; python3 3.13.18 is installed here |
| `exhaustive_f32_unary` (ignored) | `dmath` | reference (glibc) | every one of the 2^32 inputs of 11 `f32` unary functions equals `(glibc f64 result) as f32` |
| `print_golden_vectors` (ignored) | `dmath` | printer | prints the pinned tables and digests; used here as a cross-build diff |
| `philox_known_answers` | `rng` | pinned | Random123 known-answer vectors of Philox4x32-10 |
| `rng64_input_mapping` | `rng` | reference | the counter/key mapping of `rng64` |
| `rng64_golden` | `rng` | pinned | 7 `rng64` values and a 4-draw `Rng` sequence |
| `derived_outputs_golden` | `rng` | pinned | FNV-1a digest of 2000 rounds of every derived output (floats, ranges, normals, unit vectors, shuffle, choose) |
| `xxh64_published_vectors` | `hash` | pinned | published XXH64 sanity vectors, one-shot and streaming |
| `stable_hash_golden` | `hash` | pinned | one `StableHasher` digest (`0x75A4_B8DE_0222_A9EE`) of a fixed write sequence |
| `fx_hasher_golden_and_deterministic` | `hash` | pinned | `FxHasher` outputs equal the documented formula |
| `std_integer_slices_hash_as_raw_bytes` | `hash` | pinned | std hashes integer slices as raw native-endian bytes (the documented caveat) |
| `known_values` | `morton` | pinned | Morton codes of fixed coordinates |
| `fixed` tests (`mul_div_match_reference_*`, `ties_round_to_even`, `display_*`, ...) | `fixed` | reference (exact `i128`) | every rounding against an exact integer reference; debug overflow panics, release wrapping |
| `bits`, `pool`, `handle`, other `morton`, `hash` and `rng` tests | — | reference models, statistics | not bit pins |

### Other crates' determinism tests

None of these is part of gate 2. The script runs the ones marked "run" in every variant as a
supplementary check (step 6 below).

| crate | test | kind | run |
|---|---|---|---|
| vx-image | `crc32::tests::known_vectors`, `adler32::tests::known_vectors` | pinned (published check values) | run |
| vx-image | `tests/fixtures.rs` `manifest_fixtures_decode_as_expected` | pinned: CRC-32 of the decoded samples of 60 valid PNGs, 60 zlib streams and 7 Netpbm files, generated with CPython 3.13 / zlib 1.3; 20 invalid PNGs rejected | run |
| vx-image | `malformed_fixtures_fail_for_the_intended_reason` | pinned error kinds | run |
| vx-image | `deflate::tests::empty_input_matches_zlib_encoding` | pinned bytes (`03 00`, `01 00 00 FF FF`) | run |
| vx-image | `deflate::tests::compression_is_deterministic_and_levels_clamp`, `png_roundtrip::encoding_is_deterministic` | in-run (`a == b` within one process); encoder output bytes are **not** pinned | run |
| vx-wav | `convert::tests::splitmix_reference_values` | pinned (3 SplitMix64 outputs) | run |
| vx-wav | `convert::tests::dither_sequence_matches_documentation` | reference (the documented dither formula, recomputed in the test) | run |
| vx-wav | `roundtrip::canonical_16_bit_stereo_header` | pinned (56 bytes of a WAVE file) | run |
| vx-wav | `convert::tests::tpdf_dither_is_deterministic_and_triangular`, `roundtrip::writer_is_deterministic` | in-run | run |
| vx-jobs | `tests/jobs/determinism.rs` (7 tests: an `f32` sum of 2^24 elements identical for 0–8 workers, six chunk lengths and schedule fuzzing; an `f64` sum and an ordered map for 0–8 workers; item order, index passing, combine count) | in-run against a sequential reference; the reduction results are **not** pinned, so they do not compare builds with each other | run |
| vx-image, vx-wav, vx-json, vx-bench | `python_crosscheck`, `stats_reference` | reference (python3) | not run here |
| vx-json | `number::tests::float_text`, `f32_uses_shortest_decimal` | pinned text of std's shortest float formatting | not run here |

## Method

### The golden dump

`crates/vx-core/examples/golden_dump.rs` (uses only vx-core and std) prints one line per input,
all values as upper-case hex bit patterns, in this order (line counts from the dump itself):

| section | content | data lines |
|---|---|---|
| `dmath.f64.unary` | `sin cos sin_cos tan atan asin acos exp exp2 ln log2 sqrt` on 131 072 inputs: specials (±0, ±∞, NaNs with payloads, signalling NaN, subnormal extremes, `MAX`, π multiples, the Kahan–McDonald argument), ±16 ulps around each of the 34 high-word thresholds that `dmath::f64` compares against (reduction switch 2^20·π/2, kernel cut-offs, exp/exp2/pow overflow and underflow), ±64 ulps around exact thresholds (709.78…, −708.39…, −745.13…, 1024, −1074, −1075, π/4, ...), `k·π/2` ± 2 ulps for k ≤ 2048, `2^j·π/2` for j ≤ 1000, every one of the 2048 exponents with 5 mantissas and both signs; then random inputs from vx-core's `Rng` (raw bit patterns, log-uniform over all finite values, log-uniform in `2^-30..2^30`, uniform in `[-10,10]`, `[-1,1]`, `[-800,800]`, `[-2e6,2e6]`, near 1, subnormal) | 131 072 |
| `dmath.f32.unary` | the same 13 outputs for `f32`: specials, the `f64` thresholds rounded to `f32` ± 8 ulps, `f32` result thresholds ± 64 ulps, `k·π/2` for k ≤ 4096, every exponent with 8 mantissas, random fill | 131 072 |
| `dmath.f64.binary` | `atan2(a, b)`, `pow(a, b)` on 131 072 pairs: the 48 × 48 special grid, `pow`'s `|y|` thresholds 2^31, 2^63, 2^64 with `x` within 3 ulps of 1, random pairs (raw bits, in-range `pow` results for every exponent, `x ≈ 1` with `|y| > 2^31`, negative `x` with integer `y`, uniform in `[-10,10]²`, close magnitudes, tiny and subnormal pairs, huge `|y|` with `x` within 1024 ulps of 1) | 131 072 |
| `dmath.f32.binary` | the same for `f32` (62 × 62 special grid) | 131 072 |
| `dmath.f64.generic`, `dmath.f32.generic` | the `DFloat` methods and the generic free functions (`dmath::atan2`, `dmath::pow`) on 2048 inputs each | 2 × 2048 |
| `rng.philox4x32_10` | the 3 Random123 known-answer inputs and 1024 random counter/key pairs | 1027 |
| `rng.rng64` | `rng64` on a 6 × 6 × 4 × 5 grid of seeds, ticks (incl. 2^32 and `u64::MAX`), streams and indices, plus 4096 consecutive indices | 4816 |
| `rng.derived` | 70 output kinds (`next_*`, `chance` for 9 values of `p`, `below_u32`/`below_u64` incl. rejection-heavy bounds, `range_*` incl. `i32::MIN..i32::MAX` and 1-ulp float ranges, normals, Gaussians, unit vectors, `shuffle`, `choose`) × 128 draws × 8 keys, each with the draw index afterwards (pins how many raw draws rejection sampling consumed); index wrap-around at `u64::MAX` | 71 736 |
| `hash.xxh64`, `hash.xxh64.streaming` | XXH64 of every length 0–256 and larger lengths up to 1 MiB, 5 seeds, aligned and offset slices; streaming with 11 chunk sizes and `reset` | 4508 |
| `hash.stable`, `hash.fx` | `StableHasher` (also seeded) and `FxHasher`: every integer `write_*` with edge and random values, `write` of 22 byte lengths, one hasher across all writes and a fresh one per write; `stable_hash` of std composite types; `FxBuildHasher::hash_one` | 380 |
| `fixed.fx32.*`, `fixed.fx64.*`, `fixed.cross` | 94 × 94 operand pairs: `checked_*`, `wrapping_*`, `saturating_*` add/sub/mul/div and the plain operators where the checked form succeeds; 2142 values: negation, `abs`, `signum`, rounding functions, integer conversions, `sqrt`, float conversions, `Display`, `{:.3}`, `Debug`; `from_int`, `from_ratio`, `from_f64`/`from_f32` (incl. ties and range edges), `lerp`, `Sum`, constants; `Fx32 ↔ Fx64` | 27 502 |
| `morton.*`, `bits` | `encode3`/`decode3`/`encode3_uvec` (edges, single bits, 4096 random triples), `encode3_i32`/`decode3_i32`, `encode2`/`decode2`, `spread`/`compact`, `select_u64`, `Bits64`, `Bits512` rank/select | 11 427 |

Each section ends with an `end <section> lines=<n> xxh64=<digest>` line; each `dmath` table also has a
`column <section> <function> xxh64=<digest>` line per output column, and the last line is
`total lines=649889 bytes=73870743 xxh64=<digest of everything before it>`. These digest lines
(`results/0003-golden-dump-digests.txt`) let a run elsewhere be compared without the 74 MB dump.
Inputs are printed on every line, so a difference in input generation would also show up.
Fixed-point plain operators panic on overflow in debug builds; the dump applies them only where
the checked form succeeds, so debug and release builds print the same text.

### Build variants

Each variant has its own `--target-dir` under `target/gate2/`. `RUSTFLAGS` in the environment
replaces the `rustflags` of `.cargo/config.toml` (not its `linker = "clang"`, which every variant
uses), so the script unsets it for (a) and (b) and passes `-C link-arg=-fuse-ld=lld` (from
`.cargo/config.toml`) in the others: the variants differ only in the target CPU, the profile, and
for (x) the contraction flag.

| id | profile | flags | role |
|---|---|---|---|
| a | release | `.cargo/config.toml`: `-C link-arg=-fuse-ld=lld -C target-cpu=x86-64-v3` | the baseline (R2); the reference for every comparison |
| b | dev (debug: opt-level 1, debug assertions, overflow checks) | `.cargo/config.toml` | x86-64-v3 debug |
| c | release | `-C target-cpu=x86-64-v4 -C link-arg=-fuse-ld=lld` | AVX-512 (F, CD, BW, DQ, VL) |
| d | release | `-C target-cpu=native -C link-arg=-fuse-ld=lld` | this host (`emeraldrapids`: AVX-512 incl. FP16) |
| e | release | `-C target-cpu=x86-64 -C link-arg=-fuse-ld=lld` | baseline x86-64 (SSE2; no SSE4.1, POPCNT, AVX) |
| x | release | `-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld -C llvm-args=-fp-contract=fast` | **negative control**: LLVM fuses `a * b + c` into FMA. Must be detected; not part of the gate |

### Steps per variant (`tools/m0/gate2-goldens.sh`)

1. `cargo test --locked --no-fail-fast -p vx-core [--release] -- --include-ignored --skip timing_ --skip exhaustive_f32_unary`:
   every unit test and doctest, plus the ignored golden-table printer. Skipped: the three
   `timing_*` helpers (wall-clock prints, not tests) and the exhaustive sweep (step 2).
2. In (a) and (c), the gate's two builds: `cargo test --locked -p vx-core --release --lib -- --ignored --exact dmath::tests::exhaustive_f32_unary --nocapture`.
   It was not run in (b), (d), (e), to bound the length of the run (one sweep evaluates
   11 × 2^32 inputs).
3. `print_golden_vectors` with `--nocapture`; its printed tables are compared with (a)'s.
4. `cargo build --locked -p vx-core --example golden_dump [--release]`, then
   `golden_dump --out <file>`; the file is compared with (a)'s with `cmp` and SHA-256.
5. `objdump -d -C --insn-width=15` of the dump binary and of the vx-core unit-test binary. Every
   instruction is attributed to its enclosing function symbol: group `vx_core` (the demangled
   name contains `vx_core`), `example` (contains `golden_dump`; vx-core code inlined into the
   example is counted here) or `other` (std, core, alloc, glam). Encoding from the first opcode
   byte after `67`/segment prefixes: `c4`/`c5` VEX, `62` EVEX (in 64-bit mode both are
   unambiguous). Also counted: operands `%zmm*`, `%k0`–`%k7` and `%xmm16`–`%zmm31` (registers that
   only EVEX can encode), and FMA mnemonics `vf[n]m{add,sub,addsub,subadd}*`.
   `objdump -p` lists the shared libraries the dump binary needs and `objdump -T` its imported
   symbols (checked for libm functions).
6. Supplementary (not gate 2): `cargo test --locked --no-fail-fast -p vx-image -p vx-wav -p vx-jobs [--release] -- <filters>`
   for the tests marked "run" in the inventory above.

**Gate 2 passes** iff in (a)–(e) every vx-core test passes (and the exhaustive sweep where run),
the dumps and printed golden tables are byte-identical to (a)'s, (c) and (d) contain EVEX code in
the `vx_core` and `example` groups while (a) and (b) contain none and (e) contains neither VEX nor
EVEX code there, no variant has an FMA instruction in those groups (dump and test binaries), the
dump binary does not link libm, and the control (x) is detected (its dump differs from (a)'s and
its FMA count is above 0). The script evaluates these checks itself (`checks` in the JSON).

## Commands (exact)

From the repository root, on a clean tree at the commit above:

```sh
tools/m0/gate2-goldens.sh > target/gate2-summary.json 2> target/gate2-progress.log
cp target/gate2-summary.json docs/benchmarks/results/0003-gate2-summary.json
cp target/gate2/run/a.digests docs/benchmarks/results/0003-golden-dump-digests.txt
sh appendix-a.sh     # Appendix A saved as a file: every table and quoted line of the script's results
bash appendix-b.sh   # Appendix B saved as a file: post-hoc checks P0-P5 on the outputs in target/gate2
```

The script printed only its progress lines on stderr and exited with status 0. Appendix A reads
only the committed JSON; Appendix B reads the dumps and binaries that the script left in
`target/gate2/` (74 MB per dump; not committed).

## Results

### Checks (script output)

```json
{"verdict":"pass","checks":{"tests_pass":true,"exhaustive_pass":true,"dumps_identical":true,"golden_tables_identical":true,"avx512_code_in_c_and_d":true,"no_avx512_in_a_and_b":true,"no_vex_or_evex_in_e":true,"no_fma_in_vx_core_or_example":true,"dump_binary_without_libm":true,"control_ran":true,"control_detected":true,"all_gate_variants_ran":true},"supplementary_other_crates":{"pass":true,"note":"not part of the gate-2 verdict"},"git":{"commit":"8b6af53ae356c45bb7654db671aef4f54fd24309","dirty":false},"settings":{"variants":"a b c d e x","exhaustive_in":"a c"}}
```

`checks` are the gate criteria above, evaluated by the script; `verdict` is `pass` only if all of
them hold and the control was detected. `exhaustive_pass` covers the variants where the sweep ran,
(a) and (c).

### Table 1: vx-core tests, exhaustive sweep and golden tables

Target features as the dump binary reports them: `cfg!(target_feature)` for a fixed list of 11
features, so (d) shows the same list as (c); the further features that `native` enables on this
CPU are not in the list.
Test counts include the 2 doctests and the ignored `print_golden_vectors`; 4 tests are filtered
out in every variant (3 `timing_*` helpers and the exhaustive sweep, which runs separately).
(b) runs 92 tests: the 7 `fixed::tests::debug_overflow_panics::*` tests exist only with debug
assertions and `fixed::tests::release_overflow_wraps` only without them (86 + 7 − 1).

| variant | profile | target features | passed | failed | test binaries | exhaustive `f32` sweep | golden-table lines | tables identical to (a) |
|---|---|---|---|---|---|---|---|---|
| a | release | +sse2 +sse4.1 +popcnt +avx +avx2 +fma +bmi2 | 86 | 0 | 2 | 11 of 11 functions: 0 results differ (exit 0) | 38 | (reference) |
| b | debug | +sse2 +sse4.1 +popcnt +avx +avx2 +fma +bmi2 | 92 | 0 | 2 | not run | 38 | yes |
| c | release | +sse2 +sse4.1 +popcnt +avx +avx2 +fma +bmi2 +avx512f +avx512vl +avx512dq +avx512bw | 86 | 0 | 2 | 11 of 11 functions: 0 results differ (exit 0) | 38 | yes |
| d | release | +sse2 +sse4.1 +popcnt +avx +avx2 +fma +bmi2 +avx512f +avx512vl +avx512dq +avx512bw | 86 | 0 | 2 | not run | 38 | yes |
| e | release | +sse2 | 86 | 0 | 2 | not run | 38 | yes |
| x | release | +sse2 +sse4.1 +popcnt +avx +avx2 +fma +bmi2 | 83 | 3 | 2 | not run | 38 | **no** |

The exhaustive sweep's lines in (a) (the wall time each line ends with is removed by the script):

```text
exhaustive f32 sin  : max_err=0.500000000 ulp at x=9.830398e3 (0x46199998); results != (f64 std as f32): 0; err > 0.5 ulp: 0
exhaustive f32 cos  : max_err=0.500000000 ulp at x=3.4521943e15 (0x59443C0A); results != (f64 std as f32): 0; err > 0.5 ulp: 0
exhaustive f32 tan  : max_err=0.500000000 ulp at x=3.6490214e19 (0x5FFD33A4); results != (f64 std as f32): 0; err > 0.5 ulp: 0
exhaustive f32 atan : max_err=0.500000000 ulp at x=6.9052e-2 (0x3D8D6B23); results != (f64 std as f32): 0; err > 0.5 ulp: 0
exhaustive f32 asin : max_err=0.500000000 ulp at x=5.3213656e-1 (0x3F083A1A); results != (f64 std as f32): 0; err > 0.5 ulp: 0
exhaustive f32 acos : max_err=0.500000000 ulp at x=1.5893255e-8 (0x328885A3); results != (f64 std as f32): 0; err > 0.5 ulp: 0
exhaustive f32 exp  : max_err=0.499999998 ulp at x=-1.456709e1 (0xC16912CD); results != (f64 std as f32): 0; err > 0.5 ulp: 0
exhaustive f32 exp2 : max_err=0.500000000 ulp at x=2.9695758e-3 (0x3B429D37); results != (f64 std as f32): 0; err > 0.5 ulp: 0
exhaustive f32 ln   : max_err=0.500000000 ulp at x=3.079322e-20 (0x1F116AB8); results != (f64 std as f32): 0; err > 0.5 ulp: 0
exhaustive f32 log2 : max_err=0.499999994 ulp at x=3.134363e-1 (0x3EA07AB9); results != (f64 std as f32): 0; err > 0.5 ulp: 0
exhaustive f32 sqrt : max_err=0.499999993 ulp at x=4.701977e-38 (0x017FFFFF); results != (f64 std as f32): 0; err > 0.5 ulp: 0
variants with the sweep: 2; all printed the same lines: true
```

`max_err` is the largest error in ulps against glibc's `f64` result; "results != (f64 std as f32)"
counts inputs whose `f32` result differs from glibc's correctly rounded-to-`f32` `f64` result.

### Table 2: golden dumps

| variant | lines | bytes | total xxh64 (last line) | SHA-256 of the dump | identical to (a) |
|---|---|---|---|---|---|
| a | 649890 | 73870800 | `222027F9F3F50A6B` | `12b59aab439108e44f74d2c76ae052f3a389ac436539d5fb72fa16e5a106c6dc` | (reference) |
| b | 649890 | 73870800 | `222027F9F3F50A6B` | `12b59aab439108e44f74d2c76ae052f3a389ac436539d5fb72fa16e5a106c6dc` | yes |
| c | 649890 | 73870800 | `222027F9F3F50A6B` | `12b59aab439108e44f74d2c76ae052f3a389ac436539d5fb72fa16e5a106c6dc` | yes |
| d | 649890 | 73870800 | `222027F9F3F50A6B` | `12b59aab439108e44f74d2c76ae052f3a389ac436539d5fb72fa16e5a106c6dc` | yes |
| e | 649890 | 73870800 | `222027F9F3F50A6B` | `12b59aab439108e44f74d2c76ae052f3a389ac436539d5fb72fa16e5a106c6dc` | yes |
| x | 649890 | 73870800 | `D460870CDA13FB65` | `7ce4414bf3da469d90b3d44da9923ba3e608d69b7c1d5978a0b897934a2a609d` | **no**: 84997 lines differ |

The 85 digest lines that `golden_dump --out` prints on stdout (the dump's `column`, `end` and
`total` lines) are the same in (a)–(e) (Appendix B, P0):

```text
b: stdout digest lines identical to (a)
c: stdout digest lines identical to (a)
d: stdout digest lines identical to (a)
e: stdout digest lines identical to (a)
committed digest file identical to (a)'s stdout
(a)'s stdout digest lines are the dump's column, end and total lines
```

### Table 3: instructions in the dump binary, per function group

`vx_core`: functions whose demangled name contains `vx_core`; `example`: `golden_dump`
(vx-core code inlined into the example counts here); `other`: everything else (std, core, alloc,
glam). zmm, k-mask and 16–31 count instructions with a `%zmm` operand, a `%k0`–`%k7` operand
or an `%xmm16`–`%zmm31` operand (all three need EVEX).

| variant | vx_core insns | VEX | EVEX | zmm | k-mask | 16–31 | FMA | example insns | VEX | EVEX | zmm | k-mask | 16–31 | FMA | other insns / VEX / EVEX / FMA |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| a | 6669 | 1586 | 0 | 0 | 0 | 0 | 0 | 26099 | 3010 | 0 | 0 | 0 | 0 | 0 | 71568 / 72 / 0 / 0 |
| b | 8512 | 1422 | 0 | 0 | 0 | 0 | 0 | 25320 | 2580 | 0 | 0 | 0 | 0 | 0 | 76248 / 89 / 0 / 0 |
| c | 6702 | 1494 | 79 | 0 | 48 | 0 | 0 | 25861 | 2749 | 280 | 44 | 86 | 136 | 0 | 71554 / 49 / 19 / 0 |
| d | 6706 | 1482 | 82 | 0 | 48 | 0 | 0 | 25665 | 2757 | 273 | 35 | 86 | 137 | 0 | 70889 / 2252 / 864 / 0 |
| e | 7183 | 0 | 0 | 0 | 0 | 0 | 0 | 26784 | 0 | 0 | 0 | 0 | 0 | 0 | 72635 / 0 / 0 / 0 |
| x | 6533 | 1400 | 0 | 0 | 0 | 0 | 245 | 26097 | 2984 | 0 | 0 | 0 | 0 | 44 | 71568 / 72 / 0 / 0 |

### Table 3b: instructions in the vx-core unit-test binary

The `example` group is empty here.

| variant | vx_core insns | VEX | EVEX | zmm | k-mask | 16–31 | FMA | other insns / VEX / EVEX / FMA |
|---|---|---|---|---|---|---|---|---|
| a | 66132 | 14107 | 0 | 0 | 0 | 0 | 0 | 173241 / 386 / 0 / 0 |
| b | 60124 | 6088 | 0 | 0 | 0 | 0 | 0 | 174281 / 161 / 0 / 0 |
| c | 63950 | 10154 | 2578 | 754 | 572 | 1204 | 0 | 173271 / 299 / 84 / 0 |
| d | 64213 | 10272 | 2669 | 755 | 572 | 1298 | 0 | 171956 / 5356 / 2431 / 0 |
| e | 65399 | 0 | 0 | 0 | 0 | 0 | 0 | 173139 / 0 / 0 / 0 |
| x | 65805 | 13769 | 0 | 0 | 0 | 0 | 508 | 173241 / 386 / 0 / 0 |

### Table 4: EVEX mnemonics in the `vx_core` and `example` groups of the dump binary

| variant | distinct mnemonics | most frequent 12 (count) |
|---|---|---|
| c | 50 | `vpternlogq` 52, `vpbroadcastq` 42, `vmovsd` 34, `vpmullq` 29, `vmovss` 18, `vpsrlq` 18, `vpmuludq` 16, `vxorpd` 15, `vprolq` 10, `vpandq` 9, `vcmpunordpd` 7, `vmovapd` 7 |
| d | 46 | `vpternlogq` 52, `vpbroadcastq` 42, `vmovsd` 34, `vpmullq` 29, `vmovss` 18, `vpsrlq` 18, `vpmuludq` 16, `vxorpd` 15, `vprolq` 10, `vcmpunordpd` 7, `vmovapd` 7, `vmovaps` 7 |

`vpmullq` (64-bit multiply, AVX-512DQ) and `vpternlogq` (three-input logic) have no AVX2
equivalent. The EVEX `vmovsd`/`vmovss` are masked moves (`{%k1}`, Appendix B P3): with AVX-512,
scalar float selects compile to a compare into a mask register and a masked move.

### Control (x): forced FMA contraction

```text
dump: 84997 lines differ from (a); sections: dmath.f64.unary, dmath.f32.unary, dmath.f64.binary, dmath.f32.binary, dmath.f64.generic, rng.derived, fixed.fx32.convert, fixed.fx64.convert; first difference: target/gate2/run/a.dump target/gate2/run/x.dump differ: char 5716, line 26; golden tables identical: false
tests: 83 passed, 3 failed (2 binaries): dmath::tests::golden_digests_binary, dmath::tests::golden_vectors, rng::tests::derived_outputs_golden
FMA instructions (dump binary): vx_core 245, example 44; (test binary): vx_core 508
functions with the most FMA instructions (dump binary): `vx_core::dmath::f64::cos` 32, `vx_core::dmath::f64::sin` 32, `vx_core::dmath::f64::tan` 27, `vx_core::dmath::f64::pow` 25, `vx_core::dmath::f64::sin_cos` 25, `vx_core::dmath::f64::acos` 22, `vx_core::dmath::f64::asin` 21, `vx_core::dmath::f64::atan` 13, `golden_dump::dmath_sections` 10, `vx_core::dmath::f64::exp2` 10
```

The dump differs partly because the example's own input generation contracts too
(`Rng::range_f64`: `lo + (hi - lo) * u`), which the printed inputs show. Lines whose inputs are
identical in (a) and (x) separate that from `dmath` itself (Appendix B, P2):

```text
dmath.f64.unary: lines with the same inputs 118496, outputs differ in 1966; lines with different inputs 12576
dmath.f32.unary: lines with the same inputs 114708, outputs differ in 0; lines with different inputs 16364
dmath.f64.binary: lines with the same inputs 105693, outputs differ in 115; lines with different inputs 25379
dmath.f32.binary: lines with the same inputs 105861, outputs differ in 0; lines with different inputs 25211
dmath.f64.generic: lines with the same inputs 2048, outputs differ in 69; lines with different inputs 0
dmath.f32.generic: lines with the same inputs 2048, outputs differ in 0; lines with different inputs 0
```

### Table 5: supplementary tests of other crates (not part of the gate)

| variant | passed | failed | test binaries | exit |
|---|---|---|---|---|
| a | 19 | 0 | 16 | 0 |
| b | 19 | 0 | 16 | 0 |
| c | 19 | 0 | 16 | 0 |
| d | 19 | 0 | 16 | 0 |
| e | 19 | 0 | 16 | 0 |
| x | 19 | 0 | 16 | 0 |

```text
same test names in every variant: true
adler32::tests::known_vectors, canonical_16_bit_stereo_header, convert::tests::dither_sequence_matches_documentation, convert::tests::splitmix_reference_values, convert::tests::tpdf_dither_is_deterministic_and_triangular, crc32::tests::known_vectors, deflate::tests::compression_is_deterministic_and_levels_clamp, deflate::tests::empty_input_matches_zlib_encoding, determinism::combine_is_called_exactly_n_minus_1_times, determinism::concatenation_preserves_item_order, determinism::f32_sum_of_16m_elements_is_bit_identical_for_workers_0_to_8, determinism::f64_and_ordered_map_are_identical_across_worker_counts, determinism::identity_is_used_only_for_empty_input, determinism::map_receives_item_indices, determinism::non_associative_combine_matches_reference_shape, encoding_is_deterministic, malformed_fixtures_fail_for_the_intended_reason, manifest_fixtures_decode_as_expected, writer_is_deterministic
```

### Table 6: shared libraries of the dump binary

| variant | NEEDED | libm functions imported |
|---|---|---|
| a | libgcc_s.so.1, libc.so.6 | 0 |
| b | libgcc_s.so.1, libc.so.6, ld-linux-x86-64.so.2 | 0 |
| c | libgcc_s.so.1, libc.so.6 | 0 |
| d | libgcc_s.so.1, libc.so.6 | 0 |
| e | libgcc_s.so.1, libc.so.6 | 0 |
| x | libgcc_s.so.1, libc.so.6 | 0 |

### Post-hoc checks (Appendix B)

P1, an independent XXH64 implementation in Python (checked against the reference
implementation's published values for `""`, `"a"`, `"abc"`), recomputes the digest lines of (a)'s
dump:

```text
total xxh64=222027F9F3F50A6B python xxh64=222027F9F3F50A6B match
sections 24 matching 24 ; dmath columns 60 matching 60
```

P3–P5 on the AVX-512 dump binaries: EVEX instructions per function and the masked scalar moves
(`vx_core` and `example` groups); the `other` functions with
the most VEX and EVEX instructions; how many EVEX instructions of the `vx_core` and `example`
groups execute during a dump run (one temporary gdb breakpoint per instruction; the run under gdb
printed the same total digest); and where valgrind 3.22, which does not implement AVX-512, stops.

```text
c: EVEX instructions per function, most first: golden_dump::rng_sections 74; golden_dump::hash_sections 69; <vx_core::hash::Xxh64>::update 30; golden_dump::dmath_sections 26; golden_dump::morton_bits_sections 20; <alloc::vec::Vec<(f32, f32)> as alloc::vec::spec_from_ite... 18; golden_dump::table::<(f32, f32), f32, 15, golden_dump::sh... 14; <alloc::vec::Vec<(f64, f64)> as alloc::vec::spec_from_ite... 13; vx_core::dmath::f64::pow 9; vx_core::dmath::f64::tan 9; golden_dump::f32_unary_inputs 8; golden_dump::f64_binary_inputs 8
c: EVEX vmovss/vmovsd instructions: 52, with a mask register operand: 52
c: VEX and EVEX instructions in functions of the other group, most first: <str>::replace::<char> 24; <alloc::string::String as core::fmt::Write>::write_char 11; <std::io::default_write_fmt::Adapter<std::fs::File> as co... 11; <std::io::default_write_fmt::Adapter<std::io::stdio::Stdo... 11; core::num::imp::int_sqrt::u64 6; alloc::str::join_generic_copy::<str, u8, &str> 2
c example: 279 of 280 EVEX instructions executed at least once; not executed in: <alloc::vec::Vec<alloc::string::String> as alloc::vec::sp...;
c vx_core: 76 of 79 EVEX instructions executed at least once; not executed in: <vx_core::rng::Rng>::normal_pair_f32; <vx_core::rng::Rng>::normal_pair_f64; <vx_core::bits::Bits512>::rank;
c under gdb: total lines=649889 bytes=73870743 xxh64=222027F9F3F50A6B; 359 breakpoints set; [Inferior 1 exited normally]
c under valgrind: vex amd64->IR: unhandled instruction bytes: 0x62 0xF3 0xED 0x8 0x25 0xC1 0xE4 0x48 0x8B 0x44; at 0x13EF06: golden_dump::f64_unary_inputs; 1 SIGILL
d: EVEX instructions per function, most first: golden_dump::rng_sections 74; golden_dump::hash_sections 70; <vx_core::hash::Xxh64>::update 30; golden_dump::dmath_sections 26; <alloc::vec::Vec<(f32, f32)> as alloc::vec::spec_from_ite... 18; golden_dump::table::<(f32, f32), f32, 15, golden_dump::sh... 14; <alloc::vec::Vec<(f64, f64)> as alloc::vec::spec_from_ite... 13; golden_dump::morton_bits_sections 11; vx_core::dmath::f64::pow 9; vx_core::dmath::f64::tan 9; golden_dump::f32_unary_inputs 8; golden_dump::f64_binary_inputs 8
d: EVEX vmovss/vmovsd instructions: 52, with a mask register operand: 52
d: VEX and EVEX instructions in functions of the other group, most first: core::str::count::do_count_chars 308; <std::backtrace_rs::symbolize::gimli::Cache>::with_global... 179; <gimli::read::dwarf::Unit<gimli::read::endian_slice::Endi... 117; <std::backtrace_rs::symbolize::gimli::Context>::new 105; <core::str::pattern::StrSearcher>::new 99; <std::io::buffered::linewritershim::LineWriterShim<std::i... 85
d example: 271 of 273 EVEX instructions executed at least once; not executed in: <alloc::vec::Vec<alloc::string::String> as alloc::vec::sp...; <alloc::vec::Vec<alloc::string::String> as alloc::vec::sp...;
d vx_core: 78 of 82 EVEX instructions executed at least once; not executed in: <vx_core::rng::Rng>::normal_pair_f32; <vx_core::rng::Rng>::normal_pair_f64; <vx_core::bits::Bits512>::rank; <vx_core::bits::Bits512>::rank;
d under gdb: total lines=649889 bytes=73870743 xxh64=222027F9F3F50A6B; 355 breakpoints set; [Inferior 1 exited normally]
d under valgrind: vex amd64->IR: unhandled instruction bytes: 0x62 0xF1 0x7C 0x48 0x11 0x85 0x58 0xFF 0xFF 0xFF; at 0x17C7B4: std::rt::lang_start_internal; 1 SIGILL
```

### Machine, toolchain and load (script output)

```text
{"cpu":"Intel(R) Xeon(R) Processor @ 2.10GHz","family_model_stepping":"6/207/2","relevant_flags":"fma sse4_1 popcnt avx avx2 bmi2 avx512f avx512dq avx512bw avx512vl avx512_fp16","cpus":4,"memory":"16473156 kB","kernel":"Linux 6.18.44-fc-v2641","libc":"ldd (Ubuntu GLIBC 2.39-0ubuntu8.12) 2.39","virtualization":"docker"}
{"rustc":"rustc 1.97.0 (2d8144b78 2026-07-07)","llvm":"22.1.6","cargo":"cargo 1.97.0 (c980f4866 2026-06-30)","objdump":"GNU objdump (GNU Binutils for Ubuntu) 2.42","jq":"jq-1.7"}
load (1/5/15 min) at start 8.33 5.72 4.68, at end 18.10 17.89 16.89; 1-min load at the start of each variant: a 8.33, b 12.45, c 14.91, d 15.99, e 14.64, x 15.36; run 2026-12-16T02:35:34Z to 2026-12-16T03:57:14Z
```

## Interpretation

* **The gate's claim holds on this machine and toolchain.** The x86-64-v3 release build (a), its
  debug build (b), the AVX-512 build (c), the `native` build (d, Emerald Rapids) and the baseline
  x86-64 build (e, SSE2 only) print the same 649 890-line dump, byte for byte, and the same golden
  tables; every vx-core test passes in all five, so all five also reproduce the bit patterns pinned
  in the source (`dmath` goldens and digests, Philox and XXH64 published vectors, `rng64`,
  derived-output and `StableHasher` goldens, Morton values).
* **The builds are different code, and the AVX-512 code runs.** (c) and (d) contain 79 and 82 EVEX
  instructions in vx-core functions (`Xxh64::update`, `dmath::f64::pow`, `tan`, `atan`, `asin`,
  `log2`, ...) and 280 and 273 in the example; (a) and (b) contain none, and (e) has neither VEX
  nor EVEX code there (Tables 3, 3b, 4). Under gdb, 76 of (c)'s 79 vx-core EVEX instructions and
  279 of its 280 example ones executed during a dump run (78 of 82 and 271 of 273 in (d)); the
  ones that did not are in `Rng::normal_pair_*`, `Bits512::rank` and a `Vec<String>` collection.
  Equal dumps therefore come from different instruction sequences computing the same values.
* **No FMA in any gate build**, in vx-core functions, in the example or in the `other` group (dump
  and unit-test binaries), although x86-64-v3, v4 and `native` all have FMA: Rust does not
  contract `a * b + c` and `dmath` calls no `mul_add`. There was no FMA to explain.
* **The check is sensitive.** Forcing contraction (x) puts 245 FMA instructions into vx-core
  functions of the dump binary (`dmath::f64::{cos, sin, tan, pow, sin_cos, acos, asin, atan, ...}`)
  and 508 into the test binary. The dump changes in 84 997 lines. On identical inputs, `f64`
  `dmath` results change in 1966 of 118 496 unary lines (a line holds 13 outputs), 115 of 105 693
  binary lines and 69 of 2048 generic lines, and three pinned vx-core tests fail
  (`golden_vectors`, `golden_digests_binary`, `derived_outputs_golden`). A build that changed
  `dmath` results this way fails the gate.
  The `f32` results did not change on any identical input (0 of 114 708, 105 861 and 2048 lines):
  `f32` functions evaluate in `f64` and round once at the end, and in these samples the fused
  intermediate roundings never moved the final `f32` result.
* **Exhaustive `f32`:** (a) and (c) both return `(glibc f64 result) as f32` for every one of the
  2^32 inputs of the 11 `f32` unary functions, and printed identical sweep lines. NaN results are
  NaN in both; the sweep does not compare NaN payloads (`dmath` returns the canonical NaN, which
  the dump checks on its samples). Both runs used the same glibc on the same CPU, so the reference
  was the same: the two builds' results of these functions are identical for every input.
* **(d)'s `other` group** holds 2252 VEX and 864 EVEX instructions in the dump binary, against 49
  and 19 in (c). In (d), std functions alone hold more than (c)'s whole `other` group:
  `core::str::count::do_count_chars` 308, the backtrace symbolizer's `Cache::with_global` 179,
  `StrSearcher::new` 99 (P3), and valgrind stops (d) in `std::rt::lang_start_internal` (P5). So in
  (d) some of std's code was compiled for the host's features; why this happens with `native` and
  not with `x86-64-v4` was not investigated. It changes no value in the dump (Table 2).
* **Other crates:** the 19 selected pinned-value and determinism tests of vx-image, vx-wav and
  vx-jobs pass in all six builds, the control included (Table 5).

## Limitations and not measured

* **One machine, OS and toolchain.** Linux (glibc 2.39) on one Emerald Rapids VM, rustc 1.97.0 /
  LLVM 22.1.6, target `x86_64-unknown-linux-gnu`. Other CPUs, other rustc/LLVM versions and other
  targets were not run. A compiler upgrade needs a re-run (one command; the committed digest lines
  are the reference).
* **Windows / MSVC: not run.** There is no Windows host here and no way to run Windows binaries
  (no wine); the workspace is only checked to compile for `x86_64-pc-windows-gnu`. The owner's
  machine (i7-13700K: AVX2 and FMA, no AVX-512) runs x86-64-v3 code, the same target CPU as (a),
  but a Windows build is a different target (ABI, linker, std build), so (a)'s result does not
  carry over by itself. An owner run would add the same comparison for `x86_64-pc-windows-msvc`
  on Raptor Lake hardware. In PowerShell, from the repository root:
  `cargo run --release -p vx-core --example golden_dump -- --out golden-dump.txt > digests.txt`,
  then `Compare-Object (Get-Content digests.txt) (Get-Content docs\benchmarks\results\0003-golden-dump-digests.txt)`,
  which prints nothing when all 85 digest lines are equal (`Get-Content` reads the UTF-16 file that
  PowerShell 5's `>` writes, and ignores line-ending differences; not tried here, as there is no
  Windows host). The last line,
  `total lines=649889 bytes=73870743 xxh64=222027F9F3F50A6B`, decides; section and column digests
  locate a difference. `cargo test -p vx-core` and `cargo test --release -p vx-core` there check the
  pinned goldens too. The `accuracy_*` and `special_values_*` tests compare with the platform's
  libm (UCRT on Windows): an accuracy reference, not a determinism one, and the sweep's "equals
  glibc" result does not carry over to UCRT.
* **Sampled, not exhaustive, except `f32` unary.** The `f64` functions and the binary `f32`
  functions (`pow`, `atan2`) are covered by 131 072 inputs or pairs each plus the pinned tests.
  The exhaustive sweep ran only in (a) and (c), and only for the 11 `f32` unary functions (not
  `sin_cos`, not the binary ones).
* **Instruction counts are static; execution coverage is partial.** objdump shows which
  instructions the binaries contain; the gdb check (P4) shows that most EVEX instructions in the
  dump binaries execute at least once, not how often, and covers the dump binaries only, not the
  test binaries. No dynamic instruction counts were measured.
* **`native` means this host.** Variant (d) built elsewhere is different code.
* **Not the replay gates.** Per-tick state hashes of replays (B-DET-2, B-SIMD-DET, the full
  ACCEPTANCE DT-1) are M4 work and not measured here.
* **Other crates' encoder and reduction outputs are not pinned.** vx-image's encoder output bytes
  and vx-jobs' reduction results are compared only within one process (`a == b`, or against a
  sequential reference), so these tests do not show that two builds produce the same encoder bytes
  or reduction sums. Not measured.
* **No wall-clock number** is reported or used. The exhaustive sweep prints a duration per
  function; the script removes it before the JSON (ADR 0004 §5). Other agents' jobs loaded the
  machine (1-min load 8.33 at the start, 18.10 at the end); load changes timings, not values.

## Raw data

* `results/0003-gate2-summary.json`: the script's complete JSON output (per-variant test counts,
  sweep lines, dump and table digests, instruction counts, libraries, comparisons, checks).
* `results/0003-golden-dump-digests.txt`: the 85 digest lines of (a)'s dump (60 `column`, 24
  `end`, 1 `total`), printed identically by (b)–(e): the reference for runs elsewhere.
* Not committed (regenerated by the commands above): the dumps, logs, binaries and post-hoc files
  under `target/gate2/`.

## Appendix A: tables from the JSON (`sh`, from the repository root)

Prints, in order, the lines quoted in Results: Table 1 rows (lines 1–6), the sweep lines and the
(a)/(c) comparison (7–18), Table 2 (19–24), Table 3 (25–30), Table 3b (31–36), Table 4 (37–38),
the control (39–42), Table 5 and its test list (43–50), Table 6 (51–56), the checks (57), machine,
toolchain and load (58–60).

```sh
S=docs/benchmarks/results/0003-gate2-summary.json
# Table 1: vx-core tests, exhaustive sweep and golden tables per variant.
jq -r '.comparisons_with_a as $c | .variants[] | .id as $id | ($c | map(select(.variant == $id)) | .[0]) as $k
  | "| \(.id) | \(.profile) | \(.build_info | sub("^.*target_features="; "") | split(",") | map(select(startswith("+"))) | join(" ")) | \(.tests.passed) | \(.tests.failed) | \(.tests.binaries) | \(if .exhaustive_f32 == null then "not run" else "\(.exhaustive_f32.lines | map(select(test("results != \\(f64 std as f32\\): 0;"))) | length) of \(.exhaustive_f32.lines | length) functions: 0 results differ (exit \(.exhaustive_f32.exit))" end) | \(.golden_tables.lines) | \(if .id == "a" then "(reference)" elif $k.golden_tables_identical_to_a then "yes" else "**no**" end) |"' $S
# Exhaustive sweep lines of (a), and whether (c) printed the same lines.
jq -r '.variants[] | select(.id == "a") | .exhaustive_f32.lines[]' $S
jq -r '[.variants[] | select(.exhaustive_f32 != null) | .exhaustive_f32.lines] | "variants with the sweep: \(length); all printed the same lines: \(unique | length == 1)"' $S
# Table 2: golden dumps.
jq -r '.comparisons_with_a as $c | .variants[] | .id as $id | ($c | map(select(.variant == $id)) | .[0]) as $k
  | "| \(.id) | \(.dump.lines) | \(.dump.bytes) | `\(.dump.total_line | sub("^.*xxh64="; ""))` | `\(.dump.sha256)` | \(if .id == "a" then "(reference)" elif $k.dump_identical_to_a then "yes" else "**no**: \($k.differing_lines_vs_a) lines differ" end) |"' $S
# Table 3: instruction counts of the dump binary.
jq -r '.variants[] | .objdump.dump_binary as $d
  | "| \(.id) | \($d.vx_core.insns) | \($d.vx_core.vex) | \($d.vx_core.evex) | \($d.vx_core.zmm) | \($d.vx_core.kmask) | \($d.vx_core.reg16_31) | \($d.vx_core.fma) | \($d.example.insns) | \($d.example.vex) | \($d.example.evex) | \($d.example.zmm) | \($d.example.kmask) | \($d.example.reg16_31) | \($d.example.fma) | \($d.other.insns) / \($d.other.vex) / \($d.other.evex) / \($d.other.fma) |"' $S
# Table 3b: instruction counts of the vx-core unit-test binary.
jq -r '.variants[] | .objdump.vx_core_test_binary as $d
  | "| \(.id) | \($d.vx_core.insns) | \($d.vx_core.vex) | \($d.vx_core.evex) | \($d.vx_core.zmm) | \($d.vx_core.kmask) | \($d.vx_core.reg16_31) | \($d.vx_core.fma) | \($d.other.insns) / \($d.other.vex) / \($d.other.evex) / \($d.other.fma) |"' $S
# Table 4: EVEX mnemonics in vx-core and example functions of the dump binary (most frequent 12).
jq -r '.variants[] | select(.objdump.dump_binary.evex_mnemonics_vx_core_and_example | length > 0)
  | "| \(.id) | \(.objdump.dump_binary.evex_mnemonics_vx_core_and_example | length) | \(.objdump.dump_binary.evex_mnemonics_vx_core_and_example | to_entries | .[:12] | map("`\(.key)` \(.value)") | join(", ")) |"' $S
# Control (x).
jq -r '.comparisons_with_a[] | select(.variant == "x") | "dump: \(.differing_lines_vs_a) lines differ from (a); sections: \(.differing_sections | join(", ")); first difference: \(.first_difference); golden tables identical: \(.golden_tables_identical_to_a)"' $S
jq -r '.variants[] | select(.id == "x") | "tests: \(.tests.passed) passed, \(.tests.failed) failed (\(.tests.binaries) binaries): \(.tests.failed_tests | join(", "))",
  "FMA instructions (dump binary): vx_core \(.objdump.dump_binary.vx_core.fma), example \(.objdump.dump_binary.example.fma); (test binary): vx_core \(.objdump.vx_core_test_binary.vx_core.fma)",
  "functions with the most FMA instructions (dump binary): \(.objdump.dump_binary.fma_functions | to_entries | .[:10] | map("`\(.key)` \(.value)") | join(", "))"' $S
# Table 5: supplementary tests of vx-image, vx-wav and vx-jobs.
jq -r '.variants[] | "| \(.id) | \(.supplementary_other_crates.passed) | \(.supplementary_other_crates.failed) | \(.supplementary_other_crates.binaries) | \(.supplementary_other_crates.exit) |"' $S
jq -r '[.variants[] | .supplementary_other_crates.passed_tests] | "same test names in every variant: \(unique | length == 1)", (.[0] | join(", "))' $S
# Linked libraries and libm imports of the dump binary.
jq -r '.variants[] | "| \(.id) | \(.dump_binary_needed_libraries | join(", ")) | \(.dump_binary_libm_imports | length) |"' $S
# Verdict, checks, git, machine, toolchain, load.
jq -c '{verdict, checks, supplementary_other_crates, git, settings}' $S
jq -c '.machine, .toolchain' $S
jq -r '"load (1/5/15 min) at start \(.load_1_5_15min.start), at end \(.load_1_5_15min.end); 1-min load at the start of each variant: \([.variants[] | "\(.id) \(.load_1min_at_start)"] | join(", ")); run \(.date_utc) to \(.end_date_utc)"' $S
```

## Appendix B: post-hoc checks (`bash`, from the repository root, after the script)

Needs python3, gdb (with Python) and valgrind. Prints the lines quoted under Table 2 (P0, lines
1–6), "Control" (P2, lines 9–14) and "Post-hoc checks" (P1, lines 7–8; P3–P5, lines 15–28). The
shell reports the two valgrind runs' `Illegal instruction` on stderr; that is the expected outcome
(P5).

```bash
R=target/gate2/run
W=target/gate2/posthoc
mkdir -p "$W"
# P0: the digest lines on stdout: (b)-(e) equal (a)'s, the committed file equals (a)'s, and they
# are the dump's own column, end and total lines.
for v in b c d e; do
    if cmp -s "$R/a.digests" "$R/$v.digests"; then echo "$v: stdout digest lines identical to (a)"; else echo "$v: stdout digest lines DIFFER from (a)"; fi
done
if cmp -s "$R/a.digests" docs/benchmarks/results/0003-golden-dump-digests.txt; then echo "committed digest file identical to (a)'s stdout"; else echo "committed digest file DIFFERS"; fi
if grep -E '^(column|end|total) ' "$R/a.dump" | cmp -s - "$R/a.digests"; then echo "(a)'s stdout digest lines are the dump's column, end and total lines"; else echo "stdout digest lines are NOT the dump's lines"; fi
# P1: independent XXH64 (pure Python, written from the XXH64 specification) of the total, section
# and column digest lines of (a)'s dump.
python3 -I - "$R/a.dump" <<'PY'
import re, sys
P1, P2, P3, P4, P5 = 0x9E3779B185EBCA87, 0xC2B2AE3D27D4EB4F, 0x165667B19E3779F9, 0x85EBCA77C2B2AE63, 0x27D4EB2F165667C5
M = (1 << 64) - 1
def rotl(x, r): return ((x << r) | (x >> (64 - r))) & M
def rnd(a, x): return (rotl((a + x * P2) & M, 31) * P1) & M
def xxh64(d, seed=0):
    n, i = len(d), 0
    if n >= 32:
        v = [(seed + P1 + P2) & M, (seed + P2) & M, seed, (seed - P1) & M]
        while i + 32 <= n:
            for k in range(4):
                v[k] = rnd(v[k], int.from_bytes(d[i + 8 * k:i + 8 * k + 8], "little"))
            i += 32
        h = (rotl(v[0], 1) + rotl(v[1], 7) + rotl(v[2], 12) + rotl(v[3], 18)) & M
        for k in range(4):
            h = ((h ^ rnd(0, v[k])) * P1 + P4) & M
    else:
        h = (seed + P5) & M
    h = (h + n) & M
    while i + 8 <= n:
        h = (rotl(h ^ rnd(0, int.from_bytes(d[i:i + 8], "little")), 27) * P1 + P4) & M
        i += 8
    if i + 4 <= n:
        h = (rotl(h ^ (int.from_bytes(d[i:i + 4], "little") * P1 & M), 23) * P2 + P3) & M
        i += 4
    while i < n:
        h = (rotl(h ^ (d[i] * P5 & M), 11) * P1) & M
        i += 1
    h = ((h ^ (h >> 33)) * P2) & M
    h = ((h ^ (h >> 29)) * P3) & M
    return h ^ (h >> 32)
# Published values of the reference implementation.
assert xxh64(b"") == 0xEF46DB3751D8E999 and xxh64(b"a") == 0xD24EC4F1A98C6E5B and xxh64(b"abc") == 0x44BC2CF5AD770999
hx = lambda d: "xxh64=%016X" % xxh64(d)
data = open(sys.argv[1], "rb").read()
cut = data.rindex(b"total ")
body, last = data[:cut], data[cut:].decode().split()
assert last[1] == "lines=%d" % body.count(b"\n") and last[2] == "bytes=%d" % len(body)
print("total", last[3], "python", hx(body), "match" if last[3] == hx(body) else "MISMATCH")
lines = body.split(b"\n")
sec_n = sec_ok = col_n = col_ok = 0
for j, l in enumerate(lines):
    if l.startswith(b"section "):
        start, table = j + 1, None
        hdr = l.decode()
        if hdr.startswith("section dmath."):
            spec = hdr.split("columns=")[1]
            ninputs = 1 if spec.startswith("x,") else 2
            names = re.findall(r"[^,(]+(?:\([^)]*\))?", spec)[ninputs:]
    elif l.startswith(b"column "):
        _, sec, fn, dig = l.decode().split()
        if table is None:
            table = [x.split() for x in lines[start:j]]
        k = ninputs + names.index(fn)
        w = len(table[0][k]) // 2
        col_n += 1
        col_ok += dig == hx(b"".join(int(r[k], 16).to_bytes(w, "little") for r in table))
    elif l.startswith(b"end "):
        name, cnt, dig = l.decode().split()[1:]
        sec_n += 1
        sec_ok += dig == hx(b"".join(x + b"\n" for x in lines[start:j])) and cnt == "lines=%d" % (j - start)
print("sections", sec_n, "matching", sec_ok, "; dmath columns", col_n, "matching", col_ok)
PY
# P2: control (x) vs (a): dmath lines with the same inputs whose outputs differ.
sec() { awk -v s="$2" '$1 == "section" && $2 == s { p = 1; next } $1 == "end" && $2 == s { p = 0 } p && $1 != "column"' "$1"; }
for s in dmath.f64.unary dmath.f32.unary dmath.f64.binary dmath.f32.binary dmath.f64.generic dmath.f32.generic; do
    case $s in *unary) ni=1 ;; *) ni=2 ;; esac
    sec "$R/a.dump" "$s" > "$W/a.sec"
    sec "$R/x.dump" "$s" > "$W/x.sec"
    paste -d'|' "$W/a.sec" "$W/x.sec" | awk -F'|' -v s="$s" -v ni="$ni" '
        { split($1, A, " "); split($2, X, " "); same = 1
          for (i = 1; i <= ni; i++) if (A[i] != X[i]) same = 0
          if (same) { n++; if ($1 != $2) d++ } else ind++ }
        END { printf "%s: lines with the same inputs %d, outputs differ in %d; lines with different inputs %d\n", s, n, d + 0, ind + 0 }'
done
# P3: EVEX instructions per function (vx_core and example groups) of the dump binaries of (c), (d),
# and the functions of the other group (std, core, alloc) with the most VEX and EVEX instructions;
# P4: which of them execute during the dump: one temporary gdb breakpoint per EVEX instruction
# (each fires at most once and continues); P5: valgrind 3.22 (no AVX-512 support) stops at the
# first EVEX instruction that executes.
for v in c d; do
    bin=target/gate2/$v/release/examples/golden_dump
    objdump -d -C --insn-width=15 "$bin" | awk '
        /^[0-9a-f]+ <.*>:$/ { fn = $0; sub(/^[0-9a-f]+ </, "", fn); sub(/>:$/, "", fn)
                              grp = (fn ~ /vx_core/) ? "vx_core" : ((fn ~ /golden_dump/) ? "example" : "other"); next }
        grp != "other" && /^ *[0-9a-f]+:\t/ { split($0, f, "\t"); split(f[2], b, " "); i = 1
            while (b[i] ~ /^(26|2e|36|3e|64|65|67)$/) i++
            if (b[i] == "62") { a = $1; sub(/:$/, "", a); print a "\t" grp "\t" fn "\t" f[3] } }' > "$W/$v.evex-sites.tsv"
    echo "$v: EVEX instructions per function, most first: $(cut -f3 "$W/$v.evex-sites.tsv" | sort | uniq -c | sort -k1,1nr -k2 | head -n 12 \
        | awk '{ n = $1; $1 = ""; f = substr($0, 2); if (length(f) > 60) f = substr(f, 1, 57) "..."; printf "%s%s %d", sep, f, n; sep = "; " }')"
    echo "$v: EVEX vmovss/vmovsd instructions: $(awk -F'\t' '$4 ~ /^vmovs[sd] / { n++; if ($4 ~ /[{]%k[1-7][}]/) m++ }
        END { printf "%d, with a mask register operand: %d", n, m }' "$W/$v.evex-sites.tsv")"
    echo "$v: VEX and EVEX instructions in functions of the other group, most first: $(objdump -d -C --insn-width=15 "$bin" | awk '
        /^[0-9a-f]+ <.*>:$/ { fn = $0; sub(/^[0-9a-f]+ </, "", fn); sub(/>:$/, "", fn); keep = !(fn ~ /vx_core/ || fn ~ /golden_dump/); next }
        keep && /^ *[0-9a-f]+:\t/ { split($0, f, "\t"); split(f[2], b, " "); i = 1
            while (b[i] ~ /^(26|2e|36|3e|64|65|67)$/) i++
            if (b[i] == "62" || b[i] == "c4" || b[i] == "c5") n[fn]++ }
        END { for (k in n) printf "%d\t%s\n", n[k], k }' | sort -t "$(printf '\t')" -k1,1nr -k2 | head -n 6 \
        | awk -F'\t' '{ f = $2; if (length(f) > 60) f = substr(f, 1, 57) "..."; printf "%s%s %d", sep, f, $1; sep = "; " }')"
    cut -f1 "$W/$v.evex-sites.tsv" > "$W/$v.offsets"
    printf '%s\n' "set pagination off" "set confirm off" "starti --out /dev/null" "python" \
        "import gdb, os" \
        "path = os.path.realpath('$bin')" \
        "maps = [l.split() for l in gdb.execute('info proc mappings', to_string=True).splitlines()]" \
        "base = [int(p[0], 16) for p in maps if len(p) >= 5 and p[-1] == path and int(p[3], 16) == 0][0]" \
        "for off in open('$W/$v.offsets'):" \
        "    b = gdb.Breakpoint('*0x%x' % (base + int(off, 16)), temporary=True)" \
        "    b.silent = True" \
        "    b.commands = 'printf \"hit 0x%%lx\\\\n\", \$pc - 0x%x\\ncontinue' % base" \
        "end" "continue" > "$W/$v.gdb"
    gdb -batch -nx -x "$W/$v.gdb" "$bin" > "$W/$v.gdb.out" 2>&1 || true
    grep '^hit ' "$W/$v.gdb.out" | sed 's/^hit 0x//' | sort -u > "$W/$v.hit-offsets"
    awk -F'\t' -v v="$v" 'NR == FNR { hit[$1] = 1; next } { t[$2]++; if ($1 in hit) h[$2]++; else miss[$2] = miss[$2] " " (length($3) > 60 ? substr($3, 1, 57) "..." : $3) ";" }
        END { for (g in t) printf "%s %s: %d of %d EVEX instructions executed at least once; not executed in:%s\n", v, g, h[g], t[g], miss[g] }' \
        "$W/$v.hit-offsets" "$W/$v.evex-sites.tsv" | sort
    echo "$v under gdb: $(grep '^total ' "$W/$v.gdb.out"); $(grep -c '^Temporary breakpoint' "$W/$v.gdb.out") breakpoints set; $(grep '^\[Inferior' "$W/$v.gdb.out" | sed 's/ (process [0-9]*)//')"
    (valgrind --tool=none "$bin" --out /dev/null > "$W/$v.valgrind.out" 2>&1 || true)
    echo "$v under valgrind: $(grep -E 'unhandled instruction bytes' "$W/$v.valgrind.out"); $(grep -m 1 -E '^==[0-9]+==    at ' "$W/$v.valgrind.out" | sed 's/^==[0-9]*==    //; s/ (in .*//'); $(grep -c 'signal 4 (SIGILL)' "$W/$v.valgrind.out") SIGILL"
done
```
