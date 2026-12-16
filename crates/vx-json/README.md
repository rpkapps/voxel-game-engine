# vx-json

A std-only JSON library: the `Value` data model, a strict RFC 8259 parser and a lenient
variant, a compact/pretty/canonical writer, RFC 6901 JSON Pointer and a `json!` builder macro.
The engine's configuration files, tool output and control protocol use it
(`docs/research/06-engine-architecture-tooling.md` §6.4). `vx-reflect` and `vx-trace` are
built on it.

## API overview

| Item | What it is |
|---|---|
| `Value` | `Null`, `Bool(bool)`, `Number(Number)`, `String(String)`, `Array(Vec<Value>)`, `Object(Map)`. Accessors (`as_*`, `get`, `at`, `take`, ...), `is_identical`, `sort_keys_recursive`, `From` impls for scalars, strings, `Vec<Value>`, `Map`, `Option<T>`. |
| `Number` | An exact integer (`i64`, or `u64` above `i64::MAX`) or an `f64`. `from_i64/u64/f64/f32`, `as_i64/u64/i128/f64`, `as_float`, `is_integer`, `is_float`, `is_finite`, `is_identical`. |
| `Map` | Insertion-ordered object: `get`, `get_mut`, `insert` (an existing key keeps its position), `remove`, `remove_index`, `retain`, `sort_keys`, `iter`, `keys`, `values`, `eq_ordered`. |
| `parse(&str)`, `parse_lenient(&str)`, `parse_with(&[u8], &ParseOptions)` | Parsers. `ParseOptions` has `allow_comments`, `allow_trailing_commas`, `allow_duplicate_keys`, `allow_bom` and `max_depth`. |
| `ParseError { kind, line, column, offset, path }` | `kind: ParseErrorKind` (23 variants). `line` and `column` are 1-based, with the column counted in Unicode scalar values. `offset` is a byte offset. `path` is a JSON Pointer. |
| `to_string`, `to_string_pretty`, `to_string_canonical`, `to_string_with`, `write_to` | Writers. `WriteOptions { pretty, sort_keys, ascii_only }`. `WriteError::NonFiniteNumber { path, value }`. |
| `pointer::{get, get_mut, set, parse_pointer, format_pointer, escape_token}`, `Value::pointer`, `pointer_mut`, `pointer_set` | RFC 6901 JSON Pointer. `PointerError { kind, at }`. |
| `json!` | A `macro_rules!` builder: `json!({"a": [1, 2.5, null], "b": x})`. |

```rust
use vx_json::{json, parse_lenient, to_string_pretty};
let v = parse_lenient("{ // tuning\n \"speed\": 1.5, \"tags\": [\"a\",], }").unwrap();
assert_eq!(v, json!({"speed": 1.5, "tags": ["a"]}));
assert_eq!(v.pointer("/tags/0").and_then(|t| t.as_str()), Some("a"));
```

## Guarantees

### Number semantics and round trip

* **Parsing.** A number token with no fraction and no exponent becomes an integer if it fits in
  `i64`. Otherwise it becomes a `u64` if it fits there. `-0` is the integer 0. Every other
  token becomes an `f64`, correctly rounded by Rust's float parser. That includes tokens with
  `.` or `e`, and integer tokens outside `i64::MIN..=u64::MAX`, which lose precision. A
  magnitude that overflows `f64`, such as `1e400`, is an error (`NumberOutOfRange`). Underflow
  rounds to zero.
* **Writing.** Integers are written as decimal integers. Floats are written with the shortest
  digits that parse back to the same `f64`, and the text always contains `.` or `e`. The
  output is positional when `1e-7 <= |x| < 1e21` or `x == 0` (`1.0`, `-0.0`, `0.001`). It uses
  exponent form otherwise (`1e21`, `2.5e-8`). An integer-valued float such as `3.0` is written
  as `3.0`, so it parses back as a float, not an integer. NaN and infinities are a
  `WriteError` that carries the JSON Pointer path of the offending value. On error, `write_to`
  restores the output buffer to its original length.
* **Round trip.** For every finite `v` nested at most 128 levels deep (the default depth
  limit; deeper values built in code need `parse_with` with a larger `max_depth`),
  `parse(&to_string_with(&v, opts)?)` is
  `is_identical` to `v` under all writer options except `sort_keys`, which reorders members.
  Identical means same kinds, same integers, same float bits (including `-0.0`) and the same
  key order. This is checked by property tests and against Python's `json` module.
* **Equality.** An integer is never equal to a float (`1 != 1.0`). Float equality follows
  `f64` (`0.0 == -0.0`, `NaN != NaN`). Object equality ignores member order. Use
  `Map::eq_ordered` or `Value::is_identical` for strict comparison.
* **`f32` values.** `Number::from_f32(x)` stores the `f64` nearest to the shortest decimal for
  `x`, so `0.1f32` is written as `0.1`. When that decimal rounds through `f64` to the
  neighbouring `f32`, it stores `f64::from(x)` exactly instead, which is written with up to 17
  digits. Therefore `from_f32(x).as_f64() as f32 == x` holds for every finite `x`. The ignored
  test `f32_round_trip_exhaustive` checks this for all 4,278,190,080 finite `f32` values.
  Its run on 2026-12-15 counted exactly 2 values where the shortest decimal double-rounds:
  ±7.038531e-26 (bits `0x15AE43FD` and `0x95AE43FD`). vx-reflect's exhaustive test lists the
  same two. The run took 1073 s wall clock in release mode on the shared 4-core machine,
  which other jobs were using at the same time; the 30 CPU minutes first reported for it were
  not reproduced. Two independent re-runs during review passed with the same count of 2, on
  the same machine while other review jobs, exhaustive tests and builds were running: on
  2026-12-15 (release test binary built from commit 581d990) in 1575 s wall clock, its process
  having used 48 CPU minutes after 22 minutes; on 2026-12-16 (4,278,190,080 values checked) in
  1603 s wall clock and 43 CPU minutes, at a load average between about 3 and 12.
  `vx-reflect`'s `f32::from_json` also reads the shortest decimal of these two values
  correctly.

### Parser

* **Strict mode (`parse`).** Follows the RFC 8259 grammar exactly, and also rejects two things
  the RFC leaves to the implementation: duplicate object names (the RFC says names SHOULD be
  unique; JSONTestSuite's `y_object_duplicated_key` expects acceptance) and a leading byte
  order mark (which the RFC lets parsers ignore). It rejects comments, trailing commas,
  duplicate keys, a byte order mark, leading zeros, `+1`, `.123`, `1.`, `NaN` and `Infinity`,
  unescaped control characters, invalid escapes, lone surrogate escapes (including two high
  surrogates in a row), invalid UTF-8 (overlong forms, encoded surrogates, values above
  U+10FFFF, truncated sequences) and trailing data. Surrogate pairs in `\u` escapes are
  combined.
* **Lenient mode (`parse_lenient`).** Additionally accepts `//` and `/* */` comments, trailing
  commas, duplicate keys (the last one wins, at the first one's position) and a leading UTF-8
  BOM. Everything strict mode accepts, lenient mode accepts with an identical value. This is
  tested on 20,000 mutated documents.
* **Depth limit.** Nesting depth is limited to `DEFAULT_MAX_DEPTH = 128`, which is
  configurable. The parser is iterative with an explicit stack, so the limit is not bounded by
  the thread's stack size.
* **Errors.** Every error reports where it happened and which value it was in. For example,
  the invalid literal in `{\n  "a": [1, 2, tru]\n}` is reported at line 2, column 15, byte
  offset 16, path `/a/2` (a unit test checks this).
* **Complexity.** Parsing is O(n) time in the input length. Extra memory is O(depth) besides
  the resulting value.

### Map

* Entries are kept in a `Vec<(String, Value)>` in insertion order. Iteration, writing and
  `get_index` always follow that order.
* Lookup in maps with at most `INDEX_THRESHOLD = 8` entries is a linear scan. Larger maps also
  keep an open-addressing hash index: linear probing, load factor at most 1/2, and a hasher
  randomly keyed per index (std `RandomState`) so that adversarial keys cannot force quadratic
  behaviour. With the index, `get`/`contains_key`/`insert` take expected O(1), amortised for
  `insert`.
* `remove` and `remove_index` are O(n): they shift entries to keep the order and rebuild the
  index.
* `retain` is panic-safe: if its predicate panics, the map stays consistent (the index is
  dropped before the predicate runs and rebuilt afterwards). A unit test checks this.
* The random hash key affects only lookup speed, never any observable result. Lookup work, and
  so the instruction count, does vary from process to process: B-0005 (review finding R4) parsed
  a document with a 32-member object four times and got four different Ir per iteration.

### Writer

* Compact output, or pretty output with two-space indentation and `": "` after keys. Empty
  containers are written as `[]` and `{}`. There is no trailing newline.
* `sort_keys` orders members by byte order, which is Unicode code point order.
* `ascii_only` escapes everything outside U+0020..U+007E as `\uXXXX`, using surrogate pairs
  above U+FFFF.
* Strings escape `"`, `\` and control characters. `\b \f \n \r \t` use their short forms;
  other control characters use `\u00XX` with lowercase hex. With `ascii_only`, the output is
  byte-identical to Python's `json.dumps(..., ensure_ascii=True)` for documents without floats
  (tested).
* Writing is O(output size), plus O(k log k) per object of k members when `sort_keys` is on.

### JSON Pointer

* `get` and `get_mut` follow RFC 6901, including `~0`/`~1` unescaping. Array indexes must be
  decimal without leading zeros (otherwise `InvalidIndex`). A well-formed index past the end,
  including one too large for `usize`, is `NotFound`. `-` is accepted only by `set`.
* `set` replaces an existing value, adds a missing key to an existing object, or appends to an
  array at index `len` or `-`. It never creates missing parents. Errors name the failing prefix
  (`at`).

### Determinism

Output depends only on the input value and the options. No step depends on hashing, time or
thread scheduling.

## Test coverage

* **Unit tests (`src/`).** Number formatting edge cases, including the double-rounding
  regression, `Map` behaviour checked against a reference `Vec` model under random operations,
  `Map` consistency after a panicking `retain` predicate, `Value` accessors, parser error
  kinds, locations and paths, writer escapes and error paths, pointer edge cases (including an
  index too large for `usize`, which is `NotFound`) and the `json!` macro (including a
  caller-scope `static object`, which the macro's internal binding used to collide with).
* **`tests/suite.rs`.** JSONTestSuite-style cases written for this crate: 95 documents that
  must be accepted, 149 that must be rejected and 18 invalid-byte documents, mostly invalid
  UTF-8. It also checks the error offsets for invalid UTF-8, each implementation-defined choice
  (big integers, underflow and overflow, BOM, deep nesting, duplicate keys) and that lenient
  mode is a superset of strict mode.
* **`tests/rfc.rs`.** The examples in RFC 8259 §13 and RFC 6901 §5.
* **`tests/roundtrip.rs`.** 3,000 random documents each round-trip identically under five
  writer configurations. Canonical text does not depend on insertion order. 20,000 randomly
  mutated documents never cause a panic, and every one that strict mode accepts, lenient mode
  accepts with the same value. Random ASCII garbage never causes a panic. A value one level
  deeper than the default depth limit is written but needs a larger `max_depth` to parse back.
  The PRNG is a local SplitMix64.
* **`tests/number_props.rs`.** 200,000 random `f64` bit patterns round-trip and are written
  with the shortest digits, cross-checked against Rust's `{:e}` digits. Also covered:
  boundary floats (subnormals, `f64::MAX`, the `1e-7`/`1e21` format switch), integers at the
  `i64`/`u64` limits, and 1,000,000 random `f32` bit patterns (non-finite ones skipped).
  `f32_round_trip_exhaustive` is `#[ignore]`d and checks every finite `f32`. Run it with
  `cargo test -p vx-json --release --test number_props -- --ignored --nocapture`.
* **`tests/python_crosscheck.rs`.** These tests are optional: they skip with a notice if
  `python3` is absent. Python's `json` module re-dumps 400 float-free documents, and its output
  must equal ours byte for byte in three styles: ASCII compact, ASCII indent 2 and raw
  indent 2. A further 400 documents with floats are re-dumped by Python and must parse back to
  identical values. Python also generates 300 documents in five dump styles. We parse them,
  re-write them, and Python checks that it reads back exactly its original objects. Finally,
  a differential test feeds 60,000 randomly mutated documents (byte edits plus spliced tokens
  such as lone surrogate escapes, BOMs, invalid UTF-8, `NaN`, `1e400`, leading zeros and
  comments) to both parsers. Python's `json` is wrapped to apply the same RFC 8259 rules
  (strict UTF-8, no BOM, no `NaN`/`Infinity`, no duplicate keys, no lone surrogates, `f64`
  overflow rejected). Every accept/reject verdict must agree and every accepted value must be
  identical. This is the independent check of the *rejection* decisions; injecting a parser
  bug (accepting a lone `\udc00` escape, or leading zeros) makes it fail. A one-off run of
  the same comparison on 997,081 mutated documents during the 2026-12-15 review found no
  disagreement (103,151 accepted, 893,930 rejected).
* **Doctests.** The examples in the crate documentation and the `json!` documentation.

## Benchmarks

`benches/json_kernels.rs` (`harness = false`, with `vx-bench` as dev-dependency) registers 2 kernels
on a generated document of about 256 KiB: `json/parse/256KiB` (strict parse) and `json/write/256KiB`
(compact write). Every object of the document has at most `INDEX_THRESHOLD` (8) members, so no hash
index is built and lookup work does not depend on std's per-process `RandomState` key. The counts
still depend on more than the binary: Ir on glibc's allocator (its configuration and free-list
state) and on the heap layout (with byte-identical binaries, B-0005 R2 measured `json/parse/256KiB`
at 25,007,447.25 and 25,007,419.75 Ir/iter), and the simulated misses also on the command line,
environment and executable path (B-0005 interpretation 3, R2, R3). vx-bench writes records only
where `--out` (or `VX_BENCH_OUT`) says; run without arguments, as `cargo test --benches` does, the
binary measures and writes nothing. cargo runs a bench binary in its crate's directory, so a
relative `--out` path resolves there, inside the repository; the example below, run from the
repository root, writes under `target/`.

```sh
cargo bench -p vx-json --bench json_kernels -- --mode icount --icount-iters 8 --ll 9m,16m,32m \
    --out "$PWD/target/icount.jsonl"
```

B-0005 (`docs/benchmarks/0005-m0-icount-ll-pins.md`) records their instruction counts and
simulated cache misses per iteration at the 9, 16 and 32 MiB LL pins with N = 8, and their
exact allocation counts. With glibc's default allocator `json/parse/256KiB` is not exactly
linear over N, 2N and 3N iterations (`ir_exact: false`); B-0005 traces this to glibc's tcache
and fastbins. `json/write/256KiB` is exact.

## Known limitations

* `Drop`, `Clone`, `==`, `is_identical` and the writer are recursive. Values nested much
  deeper than the default parse limit of 128 can overflow the stack in these operations. Such
  values can come from `parse_with` with a very large `max_depth`, or from building them in
  code. The parser itself is not recursive.
* `sort_keys` output is not RFC 8785 (JCS) canonical JSON. Keys are sorted by code point, not
  by UTF-16 code unit, and floats are formatted as described above, not as ECMAScript does.
  It is canonical only within this crate.
* Integers outside `i64::MIN..=u64::MAX` are parsed as the nearest `f64` and lose precision.
  There is no arbitrary-precision number mode.
* The `json!` macro is a token-tree muncher. Very large literals can hit the compiler's
  default `recursion_limit` of 128, which the calling crate can raise.
* Parse errors report only the first error. There is no error recovery.
* Not implemented: streaming or incremental parsing, serde-style typed (de)serialisation (that
  is `vx-reflect`'s job), JSON5 features beyond comments and trailing commas (unquoted keys,
  single quotes, hex numbers), JSON Patch and Merge Patch, and RFC 8785 canonicalisation.
* No wall-time benchmark has been run, so no throughput numbers are claimed. Only instruction
  counts, simulated misses and allocation counts are recorded (B-0005, see Benchmarks).
