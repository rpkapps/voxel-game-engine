# vx-reflect

Declarative records for engine settings, assets and tool protocols. One `macro_rules!`
declaration gives a struct its defaults, strict JSON reading and writing, a JSON Schema 2020-12
description (with doc comments, units and defaults) and path-based get/set access, which
editors and the control protocol use. No proc macros are used. The crate depends on `vx-json`
and `glam`.

## API overview

```rust
use vx_reflect::{enum_str, json, record, Reflect, SchemaRegistry};
use glam::Vec3;

enum_str! {
    /// Light kind.
    pub enum LightKind { Point = "point", Spot = "spot" }
}

record! {
    /// A light source.
    pub struct Light {
        pub kind: LightKind,
        /// World-space position.
        #[unit = "m"]
        pub pos: Vec3 = Vec3::new(0.0, 2.0, 0.0),
        #[unit = "lm"]
        pub flux: f32 = 800.0,
    }
}

let mut light = Light::from_json(&json!({"kind": "spot", "pos": [1.0, 2.0, 3.0]})).unwrap();
assert_eq!(light.flux, 800.0);                       // missing field: declared default
light.set_path("pos.y", &json!(5.0)).unwrap();
assert_eq!(light.get_path("pos").unwrap(), json!([1.0, 5.0, 3.0]));
let err = Light::from_json(&json!({"pos": [1.0, "x", 3.0]})).unwrap_err();
assert_eq!(err.to_string(), "at `pos.1`: expected number, found string");
let schema = SchemaRegistry::new().root_schema::<Light>();
assert_eq!(schema.pointer("/$defs/Light/properties/flux/x-unit"), Some(&json!("lm")));
```

| Item | What it is |
|---|---|
| `trait Reflect` | `to_json`, `from_json`, `json_schema(&mut SchemaRegistry)` (required). Path access is provided: `get_path`/`set_path` (dotted, `"a.b.2.c"`), `get_pointer`/`set_pointer` (RFC 6901) and `get_path_segments`/`set_path_segments`. |
| `record!` | Declares a struct with per-field defaults (`= expr`), doc comments, `#[unit = "..."]` and passthrough attributes. Generates `Default`, `Reflect`, `Debug`, `Clone`, `PartialEq`, `Name::FIELD_NAMES` and `Name::OPEN`. `#[open]` on the struct makes unknown JSON fields ignored rather than rejected. |
| `enum_str!` | A unit-variant enum serialised as a string, with an optional `Variant = "name"`. Generates `Reflect`, `Default` (the first variant), `Display`, `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Hash`, `PartialOrd`, `Ord`, `VARIANTS`, `NAMES`, `as_str` and `from_name`. Duplicate names are a compile-time error. |
| `SchemaRegistry` | Collects named definitions: `define::<T>(name, build)`, `schema_of::<T>()`, `get`, `names`, `len`, `is_empty`, `defs`, `root_schema::<T>()` (a full document with `$schema` and `$defs`) and `document()`. |
| `schema_for::<T>()`, `def_ref(name)`, `doc_description(lines)`, `SCHEMA_DIALECT` | Schema helpers. |
| `ReflectError`, `ReflectErrorKind` | An error kind plus the path where it happened: `kind()`, `segments()`, `path()` (dotted), `pointer()` (RFC 6901). `Display` gives ``at `a.b`: <message>`` or `at root: <message>`. |
| `F32_OVERFLOW` | `2^128 - 2^103`, the smallest magnitude that rounds to an infinite `f32`. |
| `split_path` | The dotted-path splitter used by `get_path`/`set_path`. |
| Re-exports | `vx_json`, `Value`, `Map`, `Number`, `json!`. |

### Implemented types and their JSON form

| Rust type | JSON | Schema |
|---|---|---|
| `bool` | boolean | `{"type":"boolean"}` |
| `i8`..`i64`, `u8`..`u64`, `isize`, `usize` | integer. An integral float such as `3.0` is accepted, which matches JSON Schema's definition of integer. | `integer` with exact `minimum`/`maximum` |
| `i128`, `u128` | An integer when it fits in 64 bits, otherwise a decimal string. Both forms are accepted. | `anyOf` of an exactly bounded integer and a decimal-string `pattern` |
| `f64` | number (finite only) | `{"type":"number"}` |
| `f32` | number (finite, and its nearest `f64` smaller in magnitude than `F32_OVERFLOW`) | `number` with `exclusiveMinimum`/`exclusiveMaximum` set to ±`F32_OVERFLOW` |
| `String` | string | `{"type":"string"}` |
| `Vec<T>` | array | `{"type":"array","items":...}` |
| `[T; N]` | an array of exactly N elements | `items`, `minItems` = `maxItems` = N |
| `Option<T>` | `null` for `None` | `anyOf` of the T schema and `{"type":"null"}` |
| `Box<T>` | as T | as T |
| `BTreeMap<String, T>` | object, keys in sorted order | `{"type":"object","additionalProperties":...}` |
| `vx_json::Value` | any JSON value | `{}` |
| glam `Vec2`, `Vec3`, `Vec4`, `IVec3`, `UVec3`, `Quat` | `[x, y(, z(, w))]` | a fixed-length array of the element schema, plus `description` |
| `record!` types | object, fields in declaration order | `{"$ref":"#/$defs/Name"}`. The definition has `title`, `description`, `type: object`, `properties` (each with `description`, `x-unit` and `default`), and `additionalProperties: false` unless the record is open. |
| `enum_str!` types | string | `{"$ref":...}`. The definition has `title`, `description`, `type: string`, `enum`, and `x-enum-descriptions` if any variant is documented. |

## Guarantees

### Strict reading

* Wrong JSON types, non-integral numbers for integers, out-of-range values, non-finite
  numbers, wrong array lengths, unknown enum names and unknown record fields (unless `#[open]`)
  are all errors. Nothing is truncated or wrapped. The only conversions are the numeric ones
  JSON implies: an integral float such as `3.0` is accepted as an integer, and a JSON integer
  or float read into `f32`/`f64` is rounded to the nearest representable value (for example
  `16777217` becomes `16777216.0_f32`, and integers above 2^53 lose precision in `f64`).
* Missing record fields take the declared default. A field with no `= expr` uses
  `Default::default()`.
* A nested record given partially takes its own defaults for its missing fields. Defaults do
  not depend on context.
* Every error carries the path of the offending value. For example, ``at `lights.2.pos.1`:
  expected number, found string``. Unknown fields are reported at the field's own path, and the
  message lists the accepted field names.

### Writing and round trips

* `T::from_json(&x.to_json()) == x` for all values of the implemented types with finite
  floats, except `Some(None)` in an `Option<Option<T>>`, which reads back as `None` (see
  Known limitations). The same holds through text (`vx_json::to_string` followed by `parse`)
  as long as the JSON is nested no deeper than the parser's depth limit (128 by default):
  integers stay integers and float bits are preserved. This is tested with random records.
* Output is deterministic. Records write fields in declaration order, `BTreeMap` writes in key
  order and schema `$defs` are sorted by name.

### `f32` accuracy

* `f32::to_json` writes the shortest decimal that converts back exactly (see
  `vx_json::Number::from_f32`).
* `f32::from_json` rounds the parsed `f64` to `f32`. Converting a decimal to `f64` and then
  to `f32` can differ from converting it straight to `f32` only when the `f64` is exactly
  halfway between two `f32` values. In that case `from_json` converts the `f64`'s shortest
  round-trip decimal (Rust's `{:e}`) straight to `f32`. So for every finite `f64` in range the
  result equals the correctly rounded `f32` of that shortest decimal. As a result:
  * Every decimal whose value can be written with at most 15 significant digits reads as
    correctly rounded decimal-to-`f32` conversion, up to the sign of zero: the integer token
    `-0` is the integer 0 in `vx_json` and reads as `+0.0` (`-0.0` reads as `-0.0`). Two such
    decimals differ by more than 1e-15 times the smaller one, and all decimals that parse to one `f64` lie in an interval
    no wider than 2^-52 times its magnitude, so such a text is the `f64`'s shortest decimal.
    This covers the shortest decimal of every `f32` and integers outside the `i64`/`u64`
    range (which `vx_json` parses as floats) with at most 15 significant digits. Text written
    by `to_json` also reads back exactly: it is either an `f32`'s shortest decimal or, for
    the two values below, the exact value of the `f32`.
  * Tests: the ignored test `f32_shortest_decimal_exhaustive` reads back the shortest decimal
    of all 4,278,190,080 finite `f32` values. Plain `as f32` gets two of them wrong:
    ±7.038531e-26 (bits `0x15AE43FD` and `0x95AE43FD`). The ignored test
    `f32_short_decimals_at_f32_midpoints_exhaustive` enumerates all 2,139,095,039 positive
    `f32` midpoints and checks all 72,881,414 decimals with at most 9 significant digits
    whose nearest `f64` is one of them. The ignored test
    `f32_nine_digit_decimals_at_midpoints_exhaustive` checks the same decimals and their
    negations by a second enumeration (the 9-digit decimal nearest to each midpoint). Plain
    `as f32` (ties-to-even) gets 51 of them wrong (and their negatives), for example
    `4.37236101e-35` and `9.3137999e-33`. The ignored test
    `f32_fifteen_digit_decimals_at_midpoints_exhaustive` extends this to 15 significant
    digits: for every positive midpoint it takes the 15-digit decimal nearest to it and, when
    that decimal's nearest `f64` is the midpoint, checks `from_json` in both signs. 413,313,177
    midpoints qualify and all are read correctly; ties-to-even `as f32` would get 51,447,549
    of them wrong (by significant digits: 7: 1, 8: 8, 9: 42, 10: 414, 11: 4,348, 12: 43,701,
    13: 441,885, 14: 4,532,632, 15: 46,424,518). A regular test checks five 10- and 11-digit
    decimals of this kind in both signs.
  * Review findings: an earlier rule only fixed the shortest decimals of `f32` values and
    misread the other 50 by one ulp. Two independent reviews found them (2026-12-15 and
    2026-12-16). The first replaced the rule with the shortest-decimal rule above, the
    second with a rule limited to 9 significant digits. The merged code keeps the
    shortest-decimal rule, which also covers 10 to 15 digits, and the tests of both reviews.
    Regular tests check all 50 and their negatives (seven of these 100 signed decimals again
    in a separate test), and a 200,000-case test compares `from_json` with the shortest-decimal
    reference and with `str::parse::<f32>` for decimals of 1 to 15 significant digits near
    midpoints.
  * A decimal with 16 or more significant digits whose nearest `f64` is exactly an `f32`
    midpoint follows the side of the `f64`'s shortest decimal. It can therefore be one ulp
    from correctly rounded decimal-to-`f32` conversion. Two examples are asserted in the
    tests. `1.0000000596046447` correctly rounds to `1.0`, and this crate gives `1.0000001`.
    The 88-digit exact expansion of the midpoint next to `7.038531e-26` correctly ties to the
    even neighbour, and this crate gives `7.038531e-26`. The original text is not available
    after `vx_json` parsing, so this cannot be fixed here.
  * Near the overflow threshold the same applies to the range check, which also looks at the
    parsed `f64`: a decimal just below `F32_OVERFLOW` whose nearest `f64` is `F32_OVERFLOW`
    itself is rejected as out of range, although `str::parse::<f32>` gives `f32::MAX`. All
    such decimals have at least 17 significant digits (the nearest 16-digit decimals are more
    than half an `f64` ulp away), for example `3.4028235677973366e38`, which is how Rust prints
    the `f64` `F32_OVERFLOW`. The schema's `exclusiveMaximum` agrees when compared as an `f64`.
* Integers in the `i64`/`u64` range are converted to `f32` with a single rounding. Larger
  integer literals are stored by `vx_json` as the nearest `f64` and follow the rules above.

### Paths

* `get_path` and `set_path` take dotted paths. A segment names a record field, a map key, an
  array index (decimal, no leading zeros) or a glam component (`x`/`y`/`z`/`w` or an index).
  The empty path is the whole value. `Option` is transparent: the path continues into `Some`,
  and `None` with a non-empty path is the error `ThroughNone`.
* `set_path` parses the new value with the target's own `from_json`, so all strictness rules
  apply. On error the value is left unchanged, which is tested.
* `set_path` on a `BTreeMap` or a `Value` object inserts a missing key only at the last
  segment. Array elements can only be replaced: there is no append or insert by path.
* `get_pointer` and `set_pointer` accept RFC 6901 pointers, so map keys containing `.` can be
  addressed.

### Complexity

* `to_json`, `from_json` and the path operations are linear in the size of the value or path.
  The one exception is the unknown-field check, which is O(members × fields) per record.
  Field lookup by name is a linear scan over a record's fields.
* Each named type's schema is built at most once per registry. Recursive types are handled:
  a type whose definition is in progress is referenced, not rebuilt.

## Test coverage

* **`tests/primitives.rs`.** Integer bounds for every width, including the 128-bit string
  forms. Integral floats are accepted and fractional ones rejected. Non-finite and
  out-of-range floats are rejected, including the exact `F32_OVERFLOW` threshold. 200,000
  random `f32` bit patterns round-trip through text, both as `to_json` output and as Rust's
  shortest decimal. The double-rounding midpoints are tested (see `f32` accuracy above), and
  200,000 random `f64` values near `f32` midpoints match the shortest-decimal reference.
  Also covered: strings, `Option`, `Box`, `Vec`, arrays, `BTreeMap` and glam types (with
  component paths), and `Value` as an escape hatch. `f32_shortest_decimal_exhaustive`,
  `f32_short_decimals_at_f32_midpoints_exhaustive`,
  `f32_nine_digit_decimals_at_midpoints_exhaustive` and
  `f32_fifteen_digit_decimals_at_midpoints_exhaustive` are `#[ignore]`d. Run them with
  `cargo test -p vx-reflect --release --test primitives -- --ignored --nocapture`.
  All timings are wall clock in release mode on the shared 4-core machine, usually while
  other jobs were running, so they are not benchmarks.
  * `f32_shortest_decimal_exhaustive` passed in 122 s on 2026-12-15 with the original
    midpoint rule. An independent re-run during review (same day, commit 581d990) passed in
    115 s and reported the same two corrected values. With the first review's
    shortest-decimal rule it passed in 112 s and reported the same two values. The second
    review's runs, while other exhaustive tests were running (load averages between about 7
    and 16), took 550 s before its fix and 455 s after it.
  * `f32_short_decimals_at_f32_midpoints_exhaustive` passed in 114 s on 2026-12-15 (4
    threads, with the shortest-decimal rule). With the original rule it fails at the first
    of the 50 decimals listed in the tests.
  * `f32_nine_digit_decimals_at_midpoints_exhaustive` passed in 253 s on 2026-12-16 with the
    second review's 9-digit rule (load average about 12).
  * On the merged code (commit d304e6c, 2026-12-16 01:51-02:06 UTC) the first three ignored
    tests passed in one run of 894 s (load average 4.2 at the start, 8.1 at the end) and
    printed the counts above: 72,881,414 nine-digit decimals all correct, ties-to-even wrong
    for 51, and the two corrected `f32` values `0x15ae43fd` and `0x95ae43fd`.
  * `f32_fifteen_digit_decimals_at_midpoints_exhaustive` passed in 318 s on 2026-12-16
    (02:19-02:25 UTC, commit 3d9fe62 plus this test, load average 0.5 at the start and 2.7 at
    the end). An earlier scratch version of the same scan, written by the merge review, gave
    the same counts.
* **`tests/records.rs`.** Declared defaults. 2,000 random nested records round-trip through
  text. JSON field order follows declaration order. Partial nested records use their own
  defaults. Unknown fields and type errors are reported with exact messages and paths, and
  open records accept unknown fields. Also covered: `enum_str!` behaviour, `get_path` into
  nested records, vectors, maps, options and glam components, path error kinds and segments,
  `set_path` writes and atomicity on failure, passthrough attributes such as
  `#[derive(Copy)]` and raw identifiers, and recursive records through
  `Option<Box<Self>>`/`Vec<Self>`.
* **`tests/schema.rs`.** The exact JSON of record and enum schemas. Nested `$ref`s carry the
  `description`, `x-unit` and `default` annotations. Recursive types reference themselves. Two
  types with the same name panic. The registry document collects all definitions. In a
  schema-validation agreement test, 5,000 random scenes are each validated, then corrupted at
  random: a node is replaced by a value of another type, a wrong-length array or an edge-case
  number, or an object gains an unknown field or loses a field. A minimal
  JSON Schema 2020-12 validator in `tests/common` (written for these tests; it panics on any
  keyword it does not implement) must accept a corrupted document exactly when `from_json`
  does. More than 500 corrupted documents end up on each side. The corruptions include the
  exact integer limits of the field types and the `f32` overflow threshold.
  `python_jsonschema_validator_agrees_with_from_json` repeats the agreement check with an
  independent validator, Python's `jsonschema` package (optional: it skips with a notice when
  python3 or the package is missing). The generated document must pass
  `Draft202012Validator.check_schema` (the official 2020-12 metaschema), and the third-party
  validator must accept exactly the documents `from_json` accepts, over 4,000 valid and
  corrupted scenes. Weakening the `f32` bound in the schema makes it fail.
* **`tests/hygiene.rs`.** `record!`, `enum_str!` and `json!` expand and behave normally next
  to constants, a static and a unit struct named like the bindings in the generated code
  (`value`, `map`, `registry`, `path`, `f`, `object`, ...). Before the review fix these were
  plain names, which such items turned into patterns, so the expansion did not compile.
* **Unit tests and doctests.** Path splitting, error path accumulation, doc-comment
  normalisation, registry definition, name collisions and the crate and macro examples.

## Known limitations

* `record!` does not support generic or lifetime parameters, tuple structs or unit structs.
  JSON field names are always the Rust field names (a raw identifier `r#type` becomes
  `"type"`). There is no rename attribute, no `skip`, no `flatten` and no per-field custom
  serialiser.
* An open record (`#[open]`) drops unknown fields when reading. They are not preserved for
  writing.
* `enum_str!` only accepts unit variants and doc comments. Other attributes (such as
  `#[derive]` or `#[repr]`) are not supported, and enums with data are not supported.
* `Option<Option<T>>` cannot distinguish `Some(None)` from `None`: both are `null`.
* The schema bounds the number form of `i128` and `u128` exactly, but not the string form. A
  decimal string outside the range passes the schema and is then rejected by `from_json`.
* Dotted paths cannot address map keys that contain `.`. Use `get_pointer`/`set_pointer`.
  Paths are also not validated against the schema before use.
* `SchemaRegistry::define` panics if two different Rust types use the same schema name, for
  example records with the same name in different modules. This is detected by `TypeId`.
* `Quat` is read as four floats and is not normalised or validated.
* A record whose default contains a non-finite float produces a schema with a non-finite
  `default`, and `vx_json`'s writer refuses to write that schema.
* glam's `IVec3` and `UVec3` sit behind glam's `i32` and `u32` features. This crate enables
  them in its own `Cargo.toml` (`glam = { workspace = true, features = ["i32", "u32"] }`),
  because the workspace entry enables only `std`.
* Not implemented: `Reflect` for `HashMap`, `BTreeSet`, tuples, `char`, `Rc`/`Arc`, other glam
  types (`Vec3A`, `Mat3`, `Mat4`, `DVec*`, `IVec2/4`, `UVec2/4`), schema `$id` or URI
  handling, schema validation at runtime (the validator in `tests/common` is test-only), and
  migrations or versioning of records.
* No performance benchmark has been run.
