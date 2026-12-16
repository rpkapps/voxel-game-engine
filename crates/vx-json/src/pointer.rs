//! RFC 6901 JSON Pointer: `get`, `get_mut` and `set`.
//!
//! A pointer is `""` (the whole document) or a sequence of `/`-prefixed reference tokens in
//! which `~1` stands for `/` and `~0` for `~`. Array elements are addressed by decimal indexes
//! without leading zeros; `-` addresses the (nonexistent) element after the last one and is only
//! meaningful for [`set`], where it appends.

use crate::Value;
use std::fmt;

/// What went wrong while resolving a pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerErrorKind {
    /// The pointer is not `""` and does not start with `/`, or contains `~` not followed by `0`
    /// or `1`.
    Syntax,
    /// An object key that is not present, or an array index past the end.
    NotFound,
    /// A token used on an array that is not a valid index (`01`, `x`, `-` when reading).
    InvalidIndex,
    /// A token applied to a value that is neither an array nor an object.
    NotAContainer,
}

/// A pointer resolution failure. `at` is the prefix of the pointer up to and including the token
/// that failed (the whole pointer for syntax errors).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointerError {
    /// What went wrong.
    pub kind: PointerErrorKind,
    /// The pointer prefix that failed.
    pub at: String,
}

impl fmt::Display for PointerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            PointerErrorKind::Syntax => "invalid JSON Pointer syntax",
            PointerErrorKind::NotFound => "no value",
            PointerErrorKind::InvalidIndex => "invalid array index",
            PointerErrorKind::NotAContainer => "cannot index into a scalar value",
        };
        write!(f, "{what} at JSON Pointer {:?}", self.at)
    }
}

impl std::error::Error for PointerError {}

/// Escape one reference token (`~` → `~0`, `/` → `~1`).
pub fn escape_token(token: &str) -> String {
    if !token.contains(['~', '/']) {
        return token.to_string();
    }
    let mut out = String::with_capacity(token.len() + 2);
    for c in token.chars() {
        match c {
            '~' => out.push_str("~0"),
            '/' => out.push_str("~1"),
            _ => out.push(c),
        }
    }
    out
}

/// Build a pointer from unescaped tokens.
pub fn format_pointer<S: AsRef<str>>(tokens: &[S]) -> String {
    let mut out = String::new();
    for t in tokens {
        out.push('/');
        out.push_str(&escape_token(t.as_ref()));
    }
    out
}

/// Split a pointer into unescaped tokens, each with the byte length of the pointer prefix that
/// ends with it.
fn tokenize(ptr: &str) -> Result<Vec<(String, usize)>, PointerError> {
    let syntax = || PointerError { kind: PointerErrorKind::Syntax, at: ptr.to_string() };
    if ptr.is_empty() {
        return Ok(Vec::new());
    }
    let Some(rest) = ptr.strip_prefix('/') else { return Err(syntax()) };
    let mut out = Vec::new();
    let mut end = 0;
    for raw in rest.split('/') {
        end += 1 + raw.len();
        let mut token = String::with_capacity(raw.len());
        let mut chars = raw.chars();
        while let Some(c) = chars.next() {
            if c == '~' {
                match chars.next() {
                    Some('0') => token.push('~'),
                    Some('1') => token.push('/'),
                    _ => return Err(syntax()),
                }
            } else {
                token.push(c);
            }
        }
        out.push((token, end));
    }
    Ok(out)
}

/// Split a pointer into its unescaped reference tokens.
pub fn parse_pointer(ptr: &str) -> Result<Vec<String>, PointerError> {
    Ok(tokenize(ptr)?.into_iter().map(|(t, _)| t).collect())
}

/// Parse an array index token: `0` or a decimal without leading zeros. A well-formed index too
/// large for `usize` saturates to `usize::MAX`, which is past the end of every array, so it is
/// reported as [`PointerErrorKind::NotFound`] rather than as a syntax problem.
fn parse_index(token: &str) -> Option<usize> {
    let bytes = token.as_bytes();
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) || (bytes.len() > 1 && bytes[0] == b'0') {
        return None;
    }
    Some(token.parse().unwrap_or(usize::MAX))
}

fn step<'v>(v: &'v Value, token: &str, at: &str) -> Result<&'v Value, PointerError> {
    let fail = |kind| PointerError { kind, at: at.to_string() };
    match v {
        Value::Object(m) => m.get(token).ok_or_else(|| fail(PointerErrorKind::NotFound)),
        Value::Array(a) => {
            if token == "-" {
                return Err(fail(PointerErrorKind::NotFound));
            }
            let i = parse_index(token).ok_or_else(|| fail(PointerErrorKind::InvalidIndex))?;
            a.get(i).ok_or_else(|| fail(PointerErrorKind::NotFound))
        }
        _ => Err(fail(PointerErrorKind::NotAContainer)),
    }
}

fn step_mut<'v>(v: &'v mut Value, token: &str, at: &str) -> Result<&'v mut Value, PointerError> {
    let fail = |kind| PointerError { kind, at: at.to_string() };
    match v {
        Value::Object(m) => m.get_mut(token).ok_or_else(|| fail(PointerErrorKind::NotFound)),
        Value::Array(a) => {
            if token == "-" {
                return Err(fail(PointerErrorKind::NotFound));
            }
            let i = parse_index(token).ok_or_else(|| fail(PointerErrorKind::InvalidIndex))?;
            a.get_mut(i).ok_or_else(|| fail(PointerErrorKind::NotFound))
        }
        _ => Err(fail(PointerErrorKind::NotAContainer)),
    }
}

/// The value at `ptr`.
pub fn get<'v>(root: &'v Value, ptr: &str) -> Result<&'v Value, PointerError> {
    let mut v = root;
    for (token, end) in tokenize(ptr)? {
        v = step(v, &token, &ptr[..end])?;
    }
    Ok(v)
}

/// The value at `ptr`, mutably.
pub fn get_mut<'v>(root: &'v mut Value, ptr: &str) -> Result<&'v mut Value, PointerError> {
    let mut v = root;
    for (token, end) in tokenize(ptr)? {
        v = step_mut(v, &token, &ptr[..end])?;
    }
    Ok(v)
}

/// Store `value` at `ptr` and return the value it replaced, if any.
///
/// * `""` replaces the whole document.
/// * In an object, a missing key is added at the end; an existing key is replaced in place.
/// * In an array, an index below the length replaces that element; the length itself or `-`
///   appends. Larger indexes are [`PointerErrorKind::NotFound`].
/// * The parent of the target must exist; intermediate containers are never created.
pub fn set(root: &mut Value, ptr: &str, value: Value) -> Result<Option<Value>, PointerError> {
    let tokens = tokenize(ptr)?;
    let Some(((last, last_end), parents)) = tokens.split_last() else {
        return Ok(Some(std::mem::replace(root, value)));
    };
    let mut v = root;
    for (token, end) in parents {
        v = step_mut(v, token, &ptr[..*end])?;
    }
    let fail = |kind| PointerError { kind, at: ptr[..*last_end].to_string() };
    match v {
        Value::Object(m) => Ok(m.insert(last.clone(), value)),
        Value::Array(a) => {
            let i = if last == "-" {
                a.len()
            } else {
                parse_index(last).ok_or_else(|| fail(PointerErrorKind::InvalidIndex))?
            };
            match i.cmp(&a.len()) {
                std::cmp::Ordering::Less => Ok(Some(std::mem::replace(&mut a[i], value))),
                std::cmp::Ordering::Equal => {
                    a.push(value);
                    Ok(None)
                }
                std::cmp::Ordering::Greater => Err(fail(PointerErrorKind::NotFound)),
            }
        }
        _ => Err(fail(PointerErrorKind::NotAContainer)),
    }
}

impl Value {
    /// The value at JSON Pointer `ptr`, or `None` if the pointer is invalid or does not resolve.
    /// See [`crate::pointer::get`] for the error-reporting form.
    pub fn pointer(&self, ptr: &str) -> Option<&Value> {
        get(self, ptr).ok()
    }

    /// Mutable form of [`Value::pointer`].
    pub fn pointer_mut(&mut self, ptr: &str) -> Option<&mut Value> {
        get_mut(self, ptr).ok()
    }

    /// Store `value` at JSON Pointer `ptr`; see [`crate::pointer::set`].
    pub fn pointer_set(&mut self, ptr: &str, value: Value) -> Result<Option<Value>, PointerError> {
        set(self, ptr, value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn tokens_and_escaping() {
        assert_eq!(parse_pointer("").unwrap(), Vec::<String>::new());
        assert_eq!(parse_pointer("/").unwrap(), vec![""]);
        assert_eq!(parse_pointer("/a~1b/m~0n/~01").unwrap(), vec!["a/b", "m~n", "~1"]);
        assert_eq!(parse_pointer("a").unwrap_err().kind, PointerErrorKind::Syntax);
        assert_eq!(parse_pointer("/~2").unwrap_err().kind, PointerErrorKind::Syntax);
        assert_eq!(parse_pointer("/~").unwrap_err().kind, PointerErrorKind::Syntax);
        assert_eq!(format_pointer(&["a/b", "m~n", ""]), "/a~1b/m~0n/");
        for t in ["", "a", "~", "/", "~1", "a/~b"] {
            assert_eq!(parse_pointer(&format_pointer(&[t])).unwrap(), vec![t]);
        }
    }

    #[test]
    fn errors_report_failing_prefix() {
        let doc = parse(r#"{"a": [1, {"b": 2}], "s": "x"}"#).unwrap();
        let e = get(&doc, "/a/1/c/d").unwrap_err();
        assert_eq!((e.kind, e.at.as_str()), (PointerErrorKind::NotFound, "/a/1/c"));
        let e = get(&doc, "/a/01").unwrap_err();
        assert_eq!((e.kind, e.at.as_str()), (PointerErrorKind::InvalidIndex, "/a/01"));
        let e = get(&doc, "/a/-").unwrap_err();
        assert_eq!(e.kind, PointerErrorKind::NotFound);
        let e = get(&doc, "/a/2").unwrap_err();
        assert_eq!(e.kind, PointerErrorKind::NotFound);
        // A well-formed index too large for usize names a nonexistent element (RFC 6901 §4);
        // it is not a syntax problem.
        let huge = "/a/99999999999999999999999";
        assert_eq!(get(&doc, huge).unwrap_err().kind, PointerErrorKind::NotFound);
        let mut copy = doc.clone();
        assert_eq!(get_mut(&mut copy, huge).unwrap_err().kind, PointerErrorKind::NotFound);
        assert_eq!(set(&mut copy, huge, Value::Null).unwrap_err().kind, PointerErrorKind::NotFound);
        assert_eq!(get(&doc, "/a/1x").unwrap_err().kind, PointerErrorKind::InvalidIndex);
        let e = get(&doc, "/s/0").unwrap_err();
        assert_eq!((e.kind, e.at.as_str()), (PointerErrorKind::NotAContainer, "/s/0"));
        assert_eq!(e.to_string(), "cannot index into a scalar value at JSON Pointer \"/s/0\"");
    }

    #[test]
    fn set_semantics() {
        let mut doc = parse(r#"{"a": [1, 2]}"#).unwrap();
        assert_eq!(set(&mut doc, "/a/0", Value::from(10)), Ok(Some(Value::from(1))));
        assert_eq!(set(&mut doc, "/a/-", Value::from(3)), Ok(None));
        assert_eq!(set(&mut doc, "/a/3", Value::from(4)), Ok(None));
        assert_eq!(set(&mut doc, "/a/5", Value::from(6)).unwrap_err().kind, PointerErrorKind::NotFound);
        assert_eq!(set(&mut doc, "/b", Value::from(true)), Ok(None));
        assert_eq!(set(&mut doc, "/c/d", Value::Null).unwrap_err().kind, PointerErrorKind::NotFound);
        assert_eq!(set(&mut doc, "/b/x", Value::Null).unwrap_err().kind, PointerErrorKind::NotAContainer);
        assert_eq!(doc, parse(r#"{"a": [10, 2, 3, 4], "b": true}"#).unwrap());
        *get_mut(&mut doc, "/a/1").unwrap() = Value::from("two");
        assert_eq!(doc.pointer("/a/1"), Some(&Value::from("two")));
        let old = set(&mut doc, "", Value::Null).unwrap();
        assert!(old.is_some());
        assert_eq!(doc, Value::Null);
    }
}
