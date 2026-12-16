//! Compact, pretty and canonical JSON writing.

use crate::Value;
use crate::pointer::escape_token;
use std::fmt;

/// Writer configuration. The default is compact output in insertion order with raw UTF-8.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WriteOptions {
    /// Indent nested values by two spaces per level, one member per line, `": "` after keys.
    /// Empty arrays and objects are written as `[]` and `{}`. No trailing newline.
    pub pretty: bool,
    /// Write object members sorted by key (byte-wise, which is Unicode code point order) instead
    /// of insertion order.
    pub sort_keys: bool,
    /// Escape every character outside printable ASCII (U+0020..U+007E) as `\uXXXX` (surrogate
    /// pairs above U+FFFF), so the output is pure ASCII. This matches Python's
    /// `json.dumps(..., ensure_ascii=True)`.
    pub ascii_only: bool,
}

impl WriteOptions {
    /// Compact output, insertion order.
    pub const fn compact() -> WriteOptions {
        WriteOptions { pretty: false, sort_keys: false, ascii_only: false }
    }

    /// Two-space indented output, insertion order.
    pub const fn pretty() -> WriteOptions {
        WriteOptions { pretty: true, sort_keys: false, ascii_only: false }
    }

    /// Canonical output: compact with sorted keys. Equal values (as defined by `==` on
    /// [`Value`], except that `0.0` and `-0.0` are written differently) produce identical text.
    pub const fn canonical() -> WriteOptions {
        WriteOptions { pretty: false, sort_keys: true, ascii_only: false }
    }
}

/// A value that JSON cannot represent.
#[derive(Clone, Debug, PartialEq)]
pub enum WriteError {
    /// A NaN or infinite float. `path` is the JSON Pointer of the number.
    NonFiniteNumber {
        /// JSON Pointer of the offending number.
        path: String,
        /// The offending value.
        value: f64,
    },
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::NonFiniteNumber { path, value } => {
                write!(f, "cannot write non-finite number {value} at path {path:?}")
            }
        }
    }
}

impl std::error::Error for WriteError {}

/// Internal failure that collects path components (innermost first) while unwinding.
struct Fail {
    rev_path: Vec<String>,
    value: f64,
}

/// Append `v` to `out`. On error `out` is restored to its original length.
pub fn write_to(v: &Value, options: &WriteOptions, out: &mut String) -> Result<(), WriteError> {
    let start = out.len();
    let mut w = Writer { out, opts: options };
    match w.value(v, 0) {
        Ok(()) => Ok(()),
        Err(fail) => {
            out.truncate(start);
            let mut path = String::new();
            for c in fail.rev_path.iter().rev() {
                path.push('/');
                path.push_str(c);
            }
            Err(WriteError::NonFiniteNumber { path, value: fail.value })
        }
    }
}

/// Write `v` with `options`.
pub fn to_string_with(v: &Value, options: &WriteOptions) -> Result<String, WriteError> {
    let mut s = String::new();
    write_to(v, options, &mut s)?;
    Ok(s)
}

/// Compact JSON in insertion order.
pub fn to_string(v: &Value) -> Result<String, WriteError> {
    to_string_with(v, &WriteOptions::compact())
}

/// Two-space indented JSON in insertion order.
pub fn to_string_pretty(v: &Value) -> Result<String, WriteError> {
    to_string_with(v, &WriteOptions::pretty())
}

/// Compact JSON with sorted keys.
pub fn to_string_canonical(v: &Value) -> Result<String, WriteError> {
    to_string_with(v, &WriteOptions::canonical())
}

struct Writer<'a> {
    out: &'a mut String,
    opts: &'a WriteOptions,
}

const HEX: &[u8; 16] = b"0123456789abcdef";

fn push_u_escape(out: &mut String, unit: u16) {
    out.push_str("\\u");
    for shift in [12, 8, 4, 0] {
        out.push(HEX[usize::from((unit >> shift) & 0xF)] as char);
    }
}

/// Append `s` as a JSON string literal.
pub(crate) fn write_string(out: &mut String, s: &str, ascii_only: bool) {
    out.push('"');
    if ascii_only {
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\u{8}' => out.push_str("\\b"),
                '\u{c}' => out.push_str("\\f"),
                ' '..='~' => out.push(c),
                _ => {
                    let mut units = [0u16; 2];
                    for unit in c.encode_utf16(&mut units) {
                        push_u_escape(out, *unit);
                    }
                }
            }
        }
    } else {
        let bytes = s.as_bytes();
        let mut start = 0;
        for (i, &b) in bytes.iter().enumerate() {
            let escape = match b {
                b'"' => "\\\"",
                b'\\' => "\\\\",
                b'\n' => "\\n",
                b'\r' => "\\r",
                b'\t' => "\\t",
                0x08 => "\\b",
                0x0C => "\\f",
                0x00..=0x1F => "",
                _ => continue,
            };
            // All escaped bytes are ASCII, so `start..i` lies on char boundaries.
            out.push_str(&s[start..i]);
            if escape.is_empty() {
                push_u_escape(out, u16::from(b));
            } else {
                out.push_str(escape);
            }
            start = i + 1;
        }
        out.push_str(&s[start..]);
    }
    out.push('"');
}

impl Writer<'_> {
    fn newline(&mut self, depth: usize) {
        self.out.push('\n');
        for _ in 0..depth {
            self.out.push_str("  ");
        }
    }

    fn value(&mut self, v: &Value, depth: usize) -> Result<(), Fail> {
        match v {
            Value::Null => self.out.push_str("null"),
            Value::Bool(true) => self.out.push_str("true"),
            Value::Bool(false) => self.out.push_str("false"),
            Value::Number(n) => {
                if !n.write_to(self.out) {
                    return Err(Fail { rev_path: Vec::new(), value: n.as_f64() });
                }
            }
            Value::String(s) => write_string(self.out, s, self.opts.ascii_only),
            Value::Array(items) => {
                if items.is_empty() {
                    self.out.push_str("[]");
                    return Ok(());
                }
                self.out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        self.out.push(',');
                    }
                    if self.opts.pretty {
                        self.newline(depth + 1);
                    }
                    if let Err(mut fail) = self.value(item, depth + 1) {
                        fail.rev_path.push(i.to_string());
                        return Err(fail);
                    }
                }
                if self.opts.pretty {
                    self.newline(depth);
                }
                self.out.push(']');
            }
            Value::Object(map) => {
                if map.is_empty() {
                    self.out.push_str("{}");
                    return Ok(());
                }
                let mut entries: Vec<(&str, &Value)> = map.iter().collect();
                if self.opts.sort_keys {
                    entries.sort_unstable_by(|a, b| a.0.cmp(b.0));
                }
                self.out.push('{');
                for (i, (key, item)) in entries.into_iter().enumerate() {
                    if i > 0 {
                        self.out.push(',');
                    }
                    if self.opts.pretty {
                        self.newline(depth + 1);
                    }
                    write_string(self.out, key, self.opts.ascii_only);
                    self.out.push_str(if self.opts.pretty { ": " } else { ":" });
                    if let Err(mut fail) = self.value(item, depth + 1) {
                        fail.rev_path.push(escape_token(key));
                        return Err(fail);
                    }
                }
                if self.opts.pretty {
                    self.newline(depth);
                }
                self.out.push('}');
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Map, parse};

    #[test]
    fn compact_and_pretty() {
        let v = parse(r#"{"b": [1, 2.5, {}, []], "a": {"x": null, "y": "s\n\"q\""}}"#).unwrap();
        assert_eq!(to_string(&v).unwrap(), r#"{"b":[1,2.5,{},[]],"a":{"x":null,"y":"s\n\"q\""}}"#);
        assert_eq!(to_string_canonical(&v).unwrap(), r#"{"a":{"x":null,"y":"s\n\"q\""},"b":[1,2.5,{},[]]}"#);
        let expected = "{\n  \"b\": [\n    1,\n    2.5,\n    {},\n    []\n  ],\n  \"a\": {\n    \"x\": null,\n    \"y\": \"s\\n\\\"q\\\"\"\n  }\n}";
        assert_eq!(to_string_pretty(&v).unwrap(), expected);
    }

    #[test]
    fn string_escapes() {
        let mut s = String::new();
        write_string(&mut s, "a\u{1}\u{1f}\u{7f}é😀/\u{8}\u{c}", false);
        assert_eq!(s, "\"a\\u0001\\u001f\u{7f}é😀/\\b\\f\"");
        s.clear();
        write_string(&mut s, "a\u{1}\u{7f}é😀", true);
        assert_eq!(s, "\"a\\u0001\\u007f\\u00e9\\ud83d\\ude00\"");
    }

    #[test]
    fn non_finite_is_an_error_with_path() {
        let mut m = Map::new();
        m.insert("ok", Value::from(1));
        m.insert("a/b", Value::from(vec![Value::from(1.0), Value::from(f64::NAN)]));
        let v = Value::Object(m);
        let e = to_string(&v).unwrap_err();
        match &e {
            WriteError::NonFiniteNumber { path, value } => {
                assert_eq!(path, "/a~1b/1");
                assert!(value.is_nan());
            }
        }
        assert_eq!(e.to_string(), "cannot write non-finite number NaN at path \"/a~1b/1\"");
        let mut out = String::from("keep");
        assert!(write_to(&v, &WriteOptions::pretty(), &mut out).is_err());
        assert_eq!(out, "keep");
        assert!(to_string(&Value::from(f64::NEG_INFINITY)).is_err());
    }
}
