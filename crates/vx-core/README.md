# vx-core

The engine's foundation crate. It holds small, dependency-light building blocks that every other
crate needs and that must be **deterministic** (AGENTS.md rule 4): deterministic transcendental
math, fixed-point numbers, a counter-based RNG, stable hashing, generational handles and pools,
bit sets and Morton codes. It also re-exports `glam`.

* Dependencies: `glam` only (workspace entry; this crate enables its `i32`, `u32` and `i64`
  features for `IVec3`, `UVec3` and `I64Vec3`). Dev-dependency: `vx-bench`, for the kernel
  benchmarks in `benches/core_kernels.rs`.
* `#![forbid(unsafe_code)]`: the crate contains no `unsafe`.
* Every public item has a doc comment (`#![warn(missing_docs)]`, clean under clippy `-D warnings`).

## API overview

| module | main items |
|---|---|
| `dmath` | `dmath::f64::{sin, cos, sin_cos, tan, atan, atan2, asin, acos, exp, exp2, ln, log2, pow, sqrt}`, the same in `dmath::f32`, generic free functions `dmath::sin(x)` etc. and the sealed trait `DFloat` (`x.dsin()`, ...) |
| `fixed` | `Fx32` (Q16.16 in `i32`), `Fx64` (Q32.32 in `i64`) |
| `rng` | `rng64(seed, tick, stream, index) -> u64`, `philox4x32_10`, `Rng` |
| `hash` | `xxh64`, streaming `Xxh64`, `StableHasher`, `stable_hash`, `FxHasher`, `FxBuildHasher`, `FxHashMap`, `FxHashSet` |
| `handle` | `Handle<T>` (`index: u32`, `generation: u32`) |
| `pool` | `Pool<T>` (generational slot map), `Arena<T>` + `ArenaIndex<T>` (typed bump arena) |
| `bits` | `BitSet` (growable), `Bits512` (8×8×8 brick), `Bits64` (4×4×4 brick / 64-bit helpers), `select_u64` |
| `morton` | `encode3`/`decode3` (21 bits per axis), `encode3_uvec`, `encode3_i32` (signed, biased), `encode2`/`decode2` (32 bits per axis), `spread_bits3/2`, `compact_bits3/2` |
| re-exports | `vx_core::glam`, `Vec2`, `Vec3`, `Vec4`, `IVec3`, `UVec3`, `I64Vec3`, `Quat`, `Mat3`, `Mat4`, plus the main types above at the crate root |

### dmath

Bit-reproducible replacements for the std float functions, which call the platform libm.
Only `+ - * /`, `sqrt` and bit manipulation are used (no libm, no `mul_add`). The `f64`
algorithms are FDLIBM 5.3 (via musl) with a new integer Payne–Hanek reduction for huge trig
arguments and a fix to `pow`; the `f32` functions evaluate the `f64` code and round once. NaN
results are canonical. See the module documentation (`src/dmath/mod.rs`) for the full
statement of method, domain and determinism conditions.

### fixed

`Fx32` / `Fx64` provide `+ - * /` and unary `-` operators (plus the `*Assign` forms and `Sum`),
`checked_*`, `saturating_*` and `wrapping_*` variants of add/sub/mul/div/neg/abs, `abs`,
`signum`, `floor`/`ceil`/`trunc`/`round`/`fract`, `to_int_floor`/`to_int_trunc`/`to_int_round`,
`sqrt`/`checked_sqrt` (std integer `isqrt` of the widened raw value, rounded to nearest), `lerp`, `from_int`,
`from_ratio`, `from_f32`/`from_f64`/`checked_from_f64`, `to_f32`/`to_f64`, `Fx32 <-> Fx64`
conversions, constants (`ZERO ONE NEG_ONE HALF DELTA MIN MAX PI TAU FRAC_PI_2 FRAC_PI_4 E
SQRT_2 LN_2`), exact `Display` (`{:.N}` rounds the exact value half to even at the last printed
digit; a negative value that rounds to zero prints without `-`) and `Debug`. `Ord`
(derived from the raw integer, which is numeric order) supplies `min`, `max` and `clamp`.

* `*`, `/`, `from_ratio`, `sqrt`, `from_f64`/`from_f32` and `Fx64 -> Fx32` round to nearest,
  **ties to even**; `+`, `-`, negation are exact.
* Plain operators panic on overflow when `debug_assertions` are on ("fixed-point overflow in
  ..."), and wrap otherwise (the wrapped value is the correctly rounded result modulo 2^32 /
  2^64). Division by zero panics in every build and variant except `checked_div` (`None`).

### rng

`rng64` is a pure function of `(seed, tick, stream, index)` built on Philox4x32-10 (counter
`[index_lo, index_hi, stream, tick_lo]`, key `[seed_lo, seed_hi ^ tick_hi]`, output the low 64
bits of the block). `Rng::new(seed, tick, stream)` draws indices 0, 1, 2, ... (seekable with
`set_index`) and offers `next_u32` (upper half of one draw), `next_u64`, `next_f64` /
`next_f32` in `[0, 1)` (top 53 / 24 bits times 2^-53 / 2^-24: exact, equiprobable values),
`next_bool`, `chance(p)`, Lemire-unbiased `below_u32`/`below_u64`, `range_i32`/`range_i64`/
`range_u64`, `range_f32`/`range_f64` (half-open; a draw that rounds to `hi` is redrawn),
Box–Muller `normal_pair_f64`/`normal_f64`/`gaussian_f64`/`normal_pair_f32`/`normal_f32` (via
`dmath`), `unit_vec2`, `unit_vec3` (Archimedes), Fisher–Yates `shuffle`, and `choose`.

### hash

* `xxh64(data, seed)` and streaming `Xxh64`, implemented from the xxHash specification.
* `StableHasher`: a `std::hash::Hasher` whose result is XXH64 (seed 0 unless `with_seed`) of the
  written bytes, with every integer written as **fixed-width little-endian**; `usize`/`isize`
  are always written as 8 bytes (`u64`/`i64`). The encoding of primitive writes is therefore
  identical on 32/64-bit and little/big-endian targets. **Exception:** std hashes slices and
  arrays of integers (`[u32]`, `Vec<u64>`, `[u64; N]`, ...) with a single `Hasher::write` of
  their native-endian, native-width memory, which no `Hasher` can re-encode; hash such fields
  element by element. `BitSet` and `Bits512` do (their `Hash` impls call `write_u64` per word).
* `FxHasher`: FxHash word step `h = (h.rotate_left(5) ^ word) * 0x517cc1b727220a95` plus a
  folded-multiply finish (`hi ^ lo` of `h * 0x9E3779B97F4A7C15` as a 128-bit product) so that
  the low bits used for bucket selection depend on all input bits. No random state.
  `FxHashMap`/`FxHashSet` are `std` maps using it. **Their iteration order must not influence
  simulation state**; iterate a `BTreeMap` or sort keys when order matters.

### handle / pool

* `Handle<T>` is `Copy + Eq + Ord + Hash + Debug + Send + Sync` for every `T` (hand-written impls,
  `PhantomData<fn() -> T>`); order is by index then generation; `to_bits`/`from_bits` pack it
  into a `u64` (`generation << 32 | index`).
* `Pool<T>`: `insert` reuses the **lowest** free slot index (min-heap of free indices) or
  appends a slot; `remove` takes the value and increments the slot generation; `get`, `get_mut`,
  `contains`, `Index`/`IndexMut` (panic on stale) validate the generation; `iter`, `iter_mut`,
  `handles` visit live values in increasing index order; `len`, `is_empty`, `slot_count`,
  `handle_at`, `clear` (generations bumped like `remove`, storage kept; if a value's `Drop`
  panics, the pool stays consistent and the values not yet reached stay live). A slot whose
  value had generation `u32::MAX` is **retired** on removal and never reused, so stale handles
  can never become valid again (`retired_count`).
* `Arena<T>`: append-only `alloc -> ArenaIndex<T>` (indices 0, 1, 2, ...), `get`, `get_mut`,
  `Index`/`IndexMut`, `iter`, `iter_mut`, `as_slice`, `len`, `clear` (indices restart at 0;
  they are not generational).

### bits

* `BitSet` (`Vec<u64>`): `set` (auto-grows), `clear`, `toggle`, `test` (false beyond storage),
  `count`, `is_empty`, `clear_all`, `iter_ones`, `union_with`/`intersect_with`/
  `difference_with`/`symmetric_difference_with`, `union`, `intersection`, `is_subset`,
  `FromIterator`/`Extend`. Equality and `Hash` ignore trailing zero words. `BitSet` and
  `Bits512` hash their words with one `write_u64` each (not as a raw byte slice), so their
  `StableHasher` hash is endian-independent.
* `Bits512` (`[u64; 8]`), layout **`i = x + 8·y + 64·z`**: word `z` is a z-slice, byte `y` of it
  an x-row, bit `x` a voxel. `get/set/clear/assign/toggle`, `*_xyz`, `index`, `coords`,
  `count`, `is_empty`, `is_full`, `rank(i)` (set bits below `i`), `select(k)` (index of the
  k-th set bit), `iter_ones`, `& | ^ !` and assign forms.
* `Bits64` (`u64`), 4×4×4 layout `i = x + 4·y + 16·z`: `get/set/clear`, `with`/`without`,
  `get_xyz`/`set_xyz`, `index`, `coords`, `count`, `is_empty`, `rank`, `select`, `first_one`,
  `iter_ones`, `& | ^ !` and assign forms (no `toggle`, `assign`, `clear_xyz` or `is_full`).
  `select_u64(word, k)` is the underlying word-level select.

### morton

3D: bit `b` of `x`, `y`, `z` goes to code bit `3b`, `3b+1`, `3b+2`; inputs are **masked to 21
bits** (higher bits are discarded, never spill into other axes). `encode3_i32` adds a `2^20`
bias (exact and order-preserving per axis for `-2^20 ..= 2^20 - 1`, wrapping otherwise). 2D:
bit `b` of `x`, `y` goes to bit `2b`, `2b+1`. All functions are branch-free `const fn`s.

## Guarantees

### Determinism

* `fixed`, `rng` (integer outputs), `hash`, `pool`, `bits`, `morton`: pure integer code, so
  bit-identical on every platform and build profile. `rng64`, `xxh64`, `StableHasher` and
  `FxHasher` outputs are pinned by golden tests.
* `dmath` and the float outputs of `Rng`: bit-identical wherever `f32`/`f64` arithmetic is
  IEEE-754 with round-to-nearest-even, no extended precision and no flush-to-zero (all
  mainstream 64-bit targets; not x87-only 32-bit x86). Tested on x86-64 Linux only: golden
  bit patterns pass in debug, release and `-C target-cpu=native` builds (an AVX-512/FMA
  machine; objdump found no FMA instruction in that test binary).
* `Pool` slot assignment and all iteration orders depend only on the operation sequence.
* `FxHashMap`/`FxHashSet` iteration order is reproducible for one build but is an artifact of
  the hash function and std's table; it must not drive simulation state.

### Accuracy (dmath)

All numbers below were produced by the tests named in the last column on the development
machine (x86-64, glibc 2.39, Rust 1.97). "ulp" for `f64` is the distance in representable
doubles to glibc's result; for `f32` the error is measured in `f32` ulps against glibc's `f64`
result (which is itself accurate to < 1 ulp of `f64`).

| functions | measured max error | sample | test |
|---|---|---|---|
| `f64` sin, cos, tan | 1 ulp vs glibc | 400 000 random inputs × 7 domains each: `[-π/4, π/4]`, `[-10, 10]`, `[-1e5, 1e5]`, `[-2e6, 2e6]`, log-uniform `2^-40..2^30`, log-uniform `2^20..2^1023`, near `kπ/2` | `accuracy_f64_trig` |
| `f64` sin, cos, tan | ≤ 1 ulp vs **exact**; 899/921 results correctly rounded (glibc: 917/921, one 8 ulp off) | 307 hard/huge inputs, exact rational arithmetic with a 3000-bit π | `trig_exact_cross_check_python` (optional, needs python3) |
| `f64` atan, asin, acos, atan2 | 1 ulp vs glibc | 400 000 × 12 function/domain pairs (full range, near ±1, tiny, close magnitudes and subnormal pairs for atan2) | `accuracy_f64_inverse_trig` |
| `f64` exp, exp2, ln, log2, pow | 1 ulp vs glibc | 400 000 × 23 function/domain pairs incl. subnormal inputs and results, near-overflow/underflow results, `x` of every exponent with an in-range result, `x ≈ 1` with `|y|` up to about 2^62 and `|y|` around the 2^31 path switch, negative `x` with integer `y` | `accuracy_f64_exp_log_pow` |
| `f64` sqrt | correctly rounded | hardware IEEE `squareRoot` | — |
| `f32` sin, cos, tan, atan, asin, acos, exp, exp2, ln, log2, sqrt | ≤ 0.5 ulp; result identical to `(glibc f64 result) as f32` for **every one of the 2^32 inputs** | exhaustive | `exhaustive_f32_unary` (ignored; 975 s measured on the 4-core dev container with other jobs running) |
| `f32` atan2, pow | ≤ 0.5 ulp; 0 results different from `(glibc f64) as f32` | 400 000 × 15 function/domain pairs | `accuracy_f32_all` |
| all, special values | ±0, ±∞, NaN results equal std's exactly (NaN canonical); other results within the bounds above | ±0, ±∞, NaNs with payloads, subnormals, `MAX`, overflow/underflow thresholds, π/2 multiples, Kahan–McDonald argument, full `pow`/`atan2` grid of 32×32 specials | `special_values_*`, `exact_results` |

The `f32` target (≤ 2 ulp) is met with margin. Domain: all inputs, including trig arguments up
to `f64::MAX` (reduction: Cody–Waite with up to 151 bits of π/2 for `|x| < 2^20·π/2`, integer
Payne–Hanek with a 192-bit window of 2/π above; reduced argument correct to ≥ 66 bits
relative, worst case included). The bounds are verified on every input only for the `f32`
unary functions; the other rows are sampled, so a rare input with a larger error is not
excluded. glibc 2.39 is off by ~8 ulp for `cos`/`tan` at the Kahan–McDonald input
`6381956970095103·2^797`; there dmath was checked against exact arithmetic and the result is
pinned in `known_glibc_inaccuracies`.

Constant provenance: the 88 FDLIBM coefficients were checked for consistency between their
decimal and hex forms; every derivable constant (π/2 splits, 2/π, π/4 hi/lo, atan(0.5) and
atan(1.5) hi/lo, ln 2 splits, 1/ln 2 and its tail, log2(1.5) splits, 2/(3 ln 2) splits) was
re-derived with exact integer/rational arithmetic in Python and matches; the 1536-bit 2/π
table matches FDLIBM's `ipio2` (`two_over_pi_table_matches_fdlibm`) and an independent
Machin-formula computation (`two_over_pi_table_matches_python_machin`, optional). Constants
equal to `core::f64::consts` values use those and are bit-checked
(`std_constants_match_fdlibm_bits`).

### Complexity

| operation | cost |
|---|---|
| dmath functions | O(1); huge trig arguments add one 192-bit × 53-bit integer product |
| fixed `+ - *` | O(1) integer ops (`*` via a double-width product); `/` one double-width division; `sqrt` O(1) (`isqrt` on `u64`/`u128`) |
| `rng64` | 10 Philox rounds (each 2 32×32→64 multiplies); Lemire ranges reject with probability < n/2^32 (or 2^64) |
| `xxh64` | O(len), 32-byte stripes |
| `Pool::insert` / `remove` | O(log f) (f = free slots) + amortized O(1) append |
| `Pool::get` / `get_mut` / `contains` | O(1) |
| `Pool::iter`, `clear` | O(slots ever created) (+ O(n log f) for `clear`) |
| `BitSet` ops | O(words); `set` may grow to `index / 64 + 1` words |
| `Bits512::rank` / `select` | ≤ 8 word popcounts (+ ≤ 16 steps inside a word) |
| Morton encode/decode | O(1), 5–6 shift/mask steps per axis |

## Test coverage

`cargo test -p vx-core` runs 89 unit tests and 2 doctests in a debug build. A release build runs
83 unit tests: the 7 tests of debug-only overflow panics are replaced by 1 test of release
wrapping. 5 further tests are `#[ignore]`d (exhaustive f32 sweep, golden-table printer, timing
helpers).

* **dmath**: random-sweep accuracy against std (f64: ≤ 1 ulp; f32: ≤ 0.5 + 1e-6 ulp and zero
  results that differ from `(std f64) as f32`), special values, exact results (`exp2(k)`,
  `log2(2^k)` for every `k`, exact integer powers), symmetry and `sin_cos` consistency, the
  large-argument reduction against the medium one where both apply, the 2/π table, golden
  bit patterns for f64 and f32 (per-input tables, FNV digests of 20 000 outputs per unary
  function, and digests of 24 000 `pow`/`atan2` results each, on inputs that include the
  32×32 special-value grid, in-range `pow` results for every exponent of `x` and the rewritten
  `|y| > 2^31` path), and optional exact cross-checks in Python. Debug builds use a quarter of
  the samples.
* **fixed**: `*` and `/` against an exact `i128` reference with explicit round-half-even, ties,
  checked/saturating/wrapping semantics at the boundaries, debug overflow panics for every plain
  operator, release wrapping, division by zero, `sqrt` rounding property, float/int
  conversions, rounding functions, constants vs `f64`, exact `Display`, and `{:.p}` for every
  precision against an exact integer reference (ties at the last printed digit included).
* **rng**: Random123 Philox known-answer vectors, input mapping, golden outputs, statistical
  battery (bit balance, chi-square on three bytes, serial correlation on full values and low
  bits) over index, tick, stream, seed and tick-high-word inputs, a test that the same battery
  **rejects** six deliberately broken generators, avalanche, unbiasedness of `below_*` (exact
  per-value counts and a 2^63+2^62 range), float ranges, normal moments, unit vectors, shuffle
  uniformity, and a golden digest of every derived output (floats, ranges, normals, vectors,
  shuffle, choose).
* **hash**: the published XXH64 sanity vectors, streaming vs one-shot for every split point,
  `StableHasher` encoding, golden values, FxHash low-bit spread (≥ 200 distinct low-10-bit
  values for 1024 keys `i << s`, every `s` in 0..=54; measured minimum 265), map behaviour, and
  a check that std still hashes integer slices as raw bytes (the documented caveat).
* **handle/pool**: trait availability without bounds on `T`, bit packing, ordering, lowest-index
  reuse, stale-handle detection, drop order, `clear` with a panicking `Drop`, generation
  exhaustion and slot retirement, and a randomized differential test (8 seeds × 20 000
  operations) against a naive linear-scan model.
* **bits**: `select_u64` against a naive select for 3 000+ words and all `k`; `BitSet`,
  `Bits512`, `Bits64` against `Vec<bool>` references (all operations, rank for every `i`,
  select for every `k`); layout; `Eq`/`Hash` independence from capacity; `Hash` impls write
  words with `write_u64` (recorded `Hasher` calls).
* **morton**: bit-by-bit reference encoders/decoders on 200 000+ random triples (full `u32`
  range, so masking is tested), edge patterns, all codes decoding and re-encoding, bijection
  and Z-order on a 32³ cube, signed encoding round trips and order.

Commands:

```sh
cargo test -p vx-core                    # debug
cargo test -p vx-core --release
# exhaustive f32 check (all 2^32 inputs per unary function; VX_EXHAUSTIVE=sin,cos limits it)
cargo test -p vx-core --release -- --ignored --nocapture exhaustive_f32_unary
# print measured accuracy tables
cargo test -p vx-core --release -- --nocapture accuracy_
# informal timings (not recorded benchmarks)
cargo test -p vx-core --release -- --ignored --nocapture timing_
```

`examples/golden_dump.rs` prints the goldens (`dmath`, every `Rng` output kind, `philox4x32_10`,
`rng64`, XXH64, `StableHasher`, `FxHasher`, fixed point, Morton codes, bit select) as hexadecimal
bit patterns, ending with the XXH64 digest of the dump. `tools/m0/gate2-goldens.sh` builds it in
the five gate variants and a negative control, and compares the dumps (M0 exit gate 2, B-0003,
`docs/benchmarks/0003-m0-cross-build-goldens.md`).

## Benchmarks

`benches/core_kernels.rs` (`harness = false`, with `vx-bench` as dev-dependency) registers 17
kernels: `core/xxh64/{64KiB,4MiB,12MiB}`, `core/stable-hasher/struct-stream`,
`core/rng/{u64,f32}`, `core/dmath/{f64,f32}/{sin,cos,exp,ln}`, `core/morton/{encode3,decode3}`
and `core/pool/churn`. vx-bench writes records only where `--out` (or `VX_BENCH_OUT`) says; run
without arguments, as `cargo test --benches` does, the binary measures and writes nothing. cargo
runs a bench binary in its crate's directory, so a relative `--out` path resolves there, inside
the repository; the example below, run from the repository root, writes under `target/`.

```sh
cargo bench -p vx-core --bench core_kernels -- --list
cargo bench -p vx-core --bench core_kernels -- --mode icount --icount-iters 8 --ll 9m,16m,32m \
    --out "$PWD/target/icount.jsonl"
```

B-0005 (`docs/benchmarks/0005-m0-icount-ll-pins.md`, made with `tools/m0/gate4-icount.sh`)
records their instruction counts and simulated cache misses per iteration at the 9, 16 and
32 MiB LL pins with N = 8, and their exact allocation counts. Ir/iter of the 17 kernels was
identical in two environments; simulated misses were not (they depend on the process's command
line, environment and executable path), so they are baselines only within one environment.

## Known limitations and not implemented

* **No wall-time results.** Only instruction counts, simulated misses and allocation counts are
  recorded (B-0005, see Benchmarks); no wall-time numbers are claimed. The `f32` dmath functions
  run the `f64` algorithms (so they cost about as much as `f64`); there are no SIMD/vectorized
  versions and no faster reduced-accuracy variants.
* dmath provides only the listed functions: no `sinh`/`cosh`/`tanh`, `expm1`/`log1p`, `log10`,
  `cbrt`, `hypot`. `pow`/`atan2` were checked by sampling, not exhaustively.
* Determinism was tested only on x86-64 Linux: the goldens (`examples/golden_dump.rs`) are exact
  across five builds there, `x86-64-v3` release and debug, `x86-64-v4` (AVX-512), `native` and
  baseline `x86-64` (B-0003, `docs/benchmarks/0003-m0-cross-build-goldens.md`); Windows has not
  been run. x87-only 32-bit targets and FTZ/DAZ modes break the guarantees. Signalling NaNs are
  treated like quiet NaNs (`pow(1, sNaN) == 1`, where glibc returns NaN).
* NaN bit patterns are canonicalized by explicit checks; Rust itself does not guarantee NaN
  payloads from arithmetic, so this relies on the tested behaviour of the compiler (one such
  check had to be moved onto the input for `sqrt`).
* **glam is not deterministic for transcendentals**: glam functions such as
  `Quat::from_axis_angle`, `Mat4::from_rotation_*` and `Vec2::from_angle` call std `sin`/`cos`
  and must not be used on simulation paths (use `dmath` and build the value by hand). glam's
  `+ - * /` and `sqrt`-based operations (`dot`, `length`, `normalize`) are deterministic for a
  given target and build, but whether glam's SIMD and scalar code paths evaluate them in the
  same order on every architecture has not been verified here.
* `fixed`: no `Rem`, `FromStr`, trigonometric or exponential functions, and no other Q formats.
  `Display` is exact but not optimized.
* `rng64`: across *different* seeds, `(seed, tick)` and `(seed ^ (d << 32), tick ^ (d << 32))`
  map to the same Philox block (needs a tick difference ≥ 2^32). The upper 64 bits of each
  Philox block are discarded. The statistical tests are a smoke battery, not TestU01.
* `StableHasher` fixes only the encoding of primitive writes; what std's `Hash` impls of
  composite types write (length prefixes, `str` terminator) is a std implementation detail, and
  integer slices/arrays are written as raw native-endian bytes (see above). Write fields
  explicitly for persisted hashes. `FxHasher` is not DoS-resistant.
* `Pool`: slots are never freed back to the allocator (only `clear` + reuse), indices are
  limited to 2^32 slots, and a slot is retired after 2^32 values. `Arena` has no
  per-element removal and its indices are not generational.
* `Bits512`/`Bits64` provide no neighbour/shift helpers (face masks, dilation); `BitSet` has no
  `rank`/`select`.
* Morton codes: no 3D 32-bit variant, no LUT/BMI2 (`pdep`/`pext`) fast paths, no
  neighbour-arithmetic helpers.
