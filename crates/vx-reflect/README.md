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
| `f32` | number (finite, and smaller in magnitude than `F32_OVERFLOW`) | `number` with `exclusiveMinimum`/`exclusiveMaximum` set to ±`F32_OVERFLOW` |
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
  are all errors. No value is silently coerced or truncated.
* Missing record fields take the declared default. A field with no `= expr` uses
  `Default::default()`.
* A nested record given partially takes its own defaults for its missing fields. Defaults do
  not depend on context.
* Every error carries the path of the offending value. For example, ``at `lights.2.pos.1`:
  expected number, found string``. Unknown fields are reported at the field's own path, and the
  message lists the accepted field names.

### Writing and round trips

* `T::from_json(&x.to_json()) == x` for all values of the implemented types with finite
  floats. The same holds through text (`vx_json::to_string` followed by `parse`): integers stay
  integers and float bits are preserved. This is tested with random records.
* Output is deterministic. Records write fields in declaration order, `BTreeMap` writes in key
  order and schema `$defs` are sorted by name.

### `f32` accuracy

* `f32::to_json` writes the shortest decimal that converts back exactly (see
  `vx_json::Number::from_f32`).
* `f32::from_json` rounds the parsed `f64` to `f32`. Converting a decimal to `f64` and then
  to `f32` can differ from converting it straight to `f32` only when the `f64` is exactly
  halfway between two `f32` values. In that case `from_json` picks the neighbour whose shortest
  decimal parses to that same `f64`, if exactly one does. As a result:
  * The shortest decimal of every finite `f32` (as Rust's `{}`/`{:?}` print it) reads back as
    that `f32`. The ignored test `f32_shortest_decimal_exhaustive` checks this for all
    4,278,190,080 finite values. Its 2026-12-15 run passed and found exactly two values where
    the correction was needed because plain `as f32` gives the neighbour: ±7.038531e-26 (bits
    `0x15AE43FD` and `0x95AE43FD`). A regular test covers both.
  * A decimal that is not an `f32`'s shortest form but whose nearest `f64` is exactly an `f32`
    midpoint is resolved ties-to-even. It can therefore be one ulp from correctly rounded
    decimal-to-`f32` conversion. An example, asserted in the tests, is
    `1.00000005960464477539062501`: correct rounding gives `1.0000001`, and this crate gives
    `1.0`. The decimal has to lie within half an `f64` ulp of an `f32` midpoint, so this case
    is rare, but it has not been ruled out for short decimals.
* Integers are converted to `f32` with a single rounding.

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
  shortest decimal. The double-rounding midpoints are tested. Also covered: strings,
  `Option`, `Box`, `Vec`, arrays, `BTreeMap` and glam types (with component paths), and
  `Value` as an escape hatch. `f32_shortest_decimal_exhaustive` is `#[ignore]`d. Run it with
  `cargo test -p vx-reflect --release --test primitives -- --ignored --nocapture`. Its
  2026-12-15 run passed in 122 s on the shared 4-core machine.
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
  does. More than 500 corrupted documents end up on each side.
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
