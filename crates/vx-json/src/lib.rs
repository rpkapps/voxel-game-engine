//! JSON value, strict and lenient parser, compact/pretty/canonical writer and JSON Pointer.
//!
//! std-only. The engine's configuration files, tool output and control protocol all use this
//! crate (see `docs/research/06-engine-architecture-tooling.md` §6.4).
//!
//! # Data model
//!
//! [`Value`] is `Null`, `Bool`, `Number`, `String`, `Array(Vec<Value>)` or `Object(Map)`.
//! [`Map`] keeps keys in insertion order. [`Number`] is either an exact integer
//! (`i64::MIN..=u64::MAX`) or an `f64`.
//!
//! # Number round-trip rules
//!
//! * Parsing: a number token without fraction and exponent is an **integer** if it fits in
//!   `i64` or `u64` (`-0` is the integer 0). Any other token is a **float**: tokens with a
//!   fraction or exponent, and integer tokens outside `i64::MIN..=u64::MAX` (rounded to the
//!   nearest `f64`, so they lose precision). Conversion is correctly rounded (Rust's `f64`
//!   parser). Magnitudes that overflow `f64` (`1e400`) are an error; underflow rounds to zero.
//! * Writing: integers are written as decimal integers. Floats are written with the shortest
//!   digits that parse back to the same `f64`, always containing `.` or `e`: positional when
//!   `1e-7 <= |x| < 1e21` or `x == 0` (`1.0`, `-0.0`, `0.001`), exponent form otherwise
//!   (`1e21`, `2.5e-8`). NaN and infinities are a [`WriteError`].
//! * Therefore `parse(&to_string(v)?)` returns a value [identical](Value::is_identical) to `v`
//!   for every finite `v` nested no deeper than the parser's depth limit (128 by default; deeper
//!   values, which can be built in code, need [`parse_with`] and a larger
//!   [`ParseOptions::max_depth`]): same kinds, same integers, same float bits (including
//!   `-0.0`), same key order. This is checked by property tests and against Python's `json`
//!   module.
//!
//! # Parsing
//!
//! [`parse`] is strict RFC 8259 (plus two choices the RFC leaves open: duplicate keys and a
//! byte order mark are rejected): no comments, trailing commas, duplicate keys, byte order mark,
//! leading zeros, `NaN`/`Infinity`, lone surrogates, invalid UTF-8 or unescaped control
//! characters. [`parse_lenient`] accepts `//` and `/* */` comments, trailing commas, duplicate
//! keys (last wins) and a leading BOM, but is otherwise identical. Both limit nesting to 128
//! levels by default ([`ParseOptions::max_depth`]). Errors ([`ParseError`]) carry the line,
//! column, byte offset and JSON Pointer path of the failure.
//!
//! # Example
//!
//! ```
//! use vx_json::{json, parse_lenient, to_string_pretty};
//! let v = parse_lenient("{ // tuning\n \"speed\": 1.5, \"tags\": [\"a\",], }").unwrap();
//! assert_eq!(v, json!({"speed": 1.5, "tags": ["a"]}));
//! assert_eq!(v.pointer("/tags/0").and_then(|t| t.as_str()), Some("a"));
//! assert_eq!(to_string_pretty(&v).unwrap(), "{\n  \"speed\": 1.5,\n  \"tags\": [\n    \"a\"\n  ]\n}");
//! ```

mod macros;
mod map;
mod number;
mod parse;
pub mod pointer;
mod value;
mod write;

pub use map::{INDEX_THRESHOLD, Iter, IterMut, Map};
pub use number::Number;
pub use parse::{
    DEFAULT_MAX_DEPTH, ParseError, ParseErrorKind, ParseOptions, parse, parse_lenient, parse_with,
};
pub use pointer::{PointerError, PointerErrorKind};
pub use value::Value;
pub use write::{
    WriteError, WriteOptions, to_string, to_string_canonical, to_string_pretty, to_string_with, write_to,
};
