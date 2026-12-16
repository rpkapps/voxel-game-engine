//! `Reflect` for primitives, standard containers and `vx_json::Value`.

use crate::{Reflect, parse_index};
use crate::{ReflectError, ReflectErrorKind, SchemaRegistry};
use std::collections::BTreeMap;
use vx_json::{Map, Number, Value, json};

fn wrong_type(expected: &'static str, found: &Value) -> ReflectError {
    ReflectError::new(ReflectErrorKind::WrongType { expected, found: found.type_name() })
}

fn out_of_range(ty: &'static str, value: impl ToString) -> ReflectError {
    ReflectError::new(ReflectErrorKind::OutOfRange { ty, value: value.to_string() })
}

/// 2^127 as f64 (exact).
const TWO_POW_127: f64 = 170_141_183_460_469_231_731_687_303_715_884_105_728.0;

/// An integral JSON number as `i128`. Floats are accepted when they are finite, have no
/// fractional part and lie in `i128` range (JSON Schema's definition of "integer").
fn integer(v: &Value, ty: &'static str) -> Result<i128, ReflectError> {
    let Value::Number(n) = v else { return Err(wrong_type("integer", v)) };
    if let Some(i) = n.as_i128() {
        return Ok(i);
    }
    let x = n.as_f64();
    if !x.is_finite() {
        return Err(ReflectError::new(ReflectErrorKind::NonFinite));
    }
    if x.fract() != 0.0 {
        return Err(ReflectError::new(ReflectErrorKind::NotAnInteger));
    }
    if !(-TWO_POW_127..TWO_POW_127).contains(&x) {
        return Err(out_of_range(ty, n));
    }
    Ok(x as i128)
}

macro_rules! impl_int {
    ($($t:ty),*) => {$(
        impl Reflect for $t {
            fn to_json(&self) -> Value {
                Value::from(*self)
            }
            fn from_json(v: &Value) -> Result<Self, ReflectError> {
                let i = integer(v, stringify!($t))?;
                <$t>::try_from(i).map_err(|_| out_of_range(stringify!($t), i))
            }
            fn json_schema(_: &mut SchemaRegistry) -> Value {
                json!({"type": "integer", "minimum": <$t>::MIN, "maximum": <$t>::MAX})
            }
        }
    )*};
}
impl_int!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

/// Pattern for 128-bit integers written as strings.
const DECIMAL_PATTERN: &str = "^-?(0|[1-9][0-9]*)$";

fn is_decimal(s: &str) -> bool {
    let digits = s.strip_prefix('-').unwrap_or(s);
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'))
}

/// 128-bit integers: the schema bounds the number form exactly (`-2^127 <= n < 2^127`), but
/// cannot bound the string form, so a decimal string outside the range passes the schema and is
/// rejected by `from_json`.
impl Reflect for i128 {
    /// A JSON integer when the value fits in `i64`, otherwise a decimal string.
    fn to_json(&self) -> Value {
        match i64::try_from(*self) {
            Ok(i) => Value::from(i),
            Err(_) => Value::from(self.to_string()),
        }
    }
    /// Accepts a JSON integer (or integral float) or a decimal string (`-?(0|[1-9][0-9]*)`).
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        match v {
            Value::String(s) if is_decimal(s) => s.parse().map_err(|_| out_of_range("i128", s)),
            Value::String(s) => Err(ReflectError::custom(format!("{s:?} is not a decimal integer"))),
            _ => integer(v, "i128"),
        }
    }
    fn json_schema(_: &mut SchemaRegistry) -> Value {
        json!({"anyOf": [
            {"type": "integer", "minimum": -TWO_POW_127, "exclusiveMaximum": TWO_POW_127},
            {"type": "string", "pattern": DECIMAL_PATTERN}
        ]})
    }
}

impl Reflect for u128 {
    /// A JSON integer when the value fits in `u64`, otherwise a decimal string.
    fn to_json(&self) -> Value {
        match u64::try_from(*self) {
            Ok(i) => Value::from(i),
            Err(_) => Value::from(self.to_string()),
        }
    }
    /// Accepts a non-negative JSON integer (or integral float) or a decimal string.
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        match v {
            Value::String(s) if is_decimal(s) => s.parse().map_err(|_| out_of_range("u128", s)),
            Value::String(s) => Err(ReflectError::custom(format!("{s:?} is not a decimal integer"))),
            Value::Number(n) if n.is_float() => {
                let x = n.as_f64();
                if x.is_finite() && x.fract() == 0.0 && (0.0..2.0 * TWO_POW_127).contains(&x) {
                    Ok(x as u128)
                } else if x.is_finite() && x.fract() != 0.0 {
                    Err(ReflectError::new(ReflectErrorKind::NotAnInteger))
                } else if !x.is_finite() {
                    Err(ReflectError::new(ReflectErrorKind::NonFinite))
                } else {
                    Err(out_of_range("u128", n))
                }
            }
            _ => {
                let i = integer(v, "u128")?;
                u128::try_from(i).map_err(|_| out_of_range("u128", i))
            }
        }
    }
    fn json_schema(_: &mut SchemaRegistry) -> Value {
        json!({"anyOf": [
            {"type": "integer", "minimum": 0, "exclusiveMaximum": 2.0 * TWO_POW_127},
            {"type": "string", "pattern": "^(0|[1-9][0-9]*)$"}
        ]})
    }
}

impl Reflect for f64 {
    /// Non-finite values produce a non-finite JSON number, which `vx_json`'s writer rejects.
    fn to_json(&self) -> Value {
        Value::from(*self)
    }
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        let Value::Number(n) = v else { return Err(wrong_type("number", v)) };
        let x = n.as_f64();
        if x.is_finite() { Ok(x) } else { Err(ReflectError::new(ReflectErrorKind::NonFinite)) }
    }
    fn json_schema(_: &mut SchemaRegistry) -> Value {
        json!({"type": "number"})
    }
}

/// The smallest magnitude that overflows to infinity when rounded to `f32`:
/// `2^128 - 2^103` (`f32::MAX` plus half an ulp; ties round to even, which overflows).
pub const F32_OVERFLOW: f64 = 340_282_356_779_733_661_637_539_395_458_142_568_448.0;

/// Round a parsed `f64` (itself the correctly rounded value of some decimal text) to `f32`.
/// The result equals the correctly rounded `f32` of `x`'s shortest round-trip decimal (Rust's
/// `{:e}`), which makes it correctly rounded for every decimal text with at most 15
/// significant digits.
///
/// Rounding decimal -> `f64` -> `f32` can differ from rounding decimal -> `f32` directly only
/// when the `f64` lands exactly on the midpoint between two adjacent `f32` values: midpoints
/// are representable in `f64` and rounding is monotone, so any other `f64` lies strictly on the
/// same side of every midpoint as the decimal did, and `as f32` agrees with direct conversion.
/// At a midpoint the side of the original decimal is lost, and `as f32` would break the tie to
/// even. Instead the shortest decimal that parses to `x` is converted straight to `f32`. Two
/// different decimals with at most 15 significant digits differ by more than 1e-15 times the
/// smaller one, while all decimals that parse to `x` lie in an interval no wider than 2^-52
/// times `|x|`, so a text with at most 15 significant digits is the only such decimal that
/// parses to `x`, and the shortest one is that text. Examples: `7.038531e-26` (the shortest
/// decimal of the `f32` with bits `0x15AE43FD`) and `4.37236101e-35` both have their nearest
/// `f64` exactly at a midpoint where ties-to-even picks the wrong neighbour (review findings;
/// `tests/primitives.rs` checks a seeded sample of midpoints with 1 to 15 digits, and an
/// ignored exhaustive test checks every decimal with at most 9 significant digits at every
/// midpoint). Longer decimals at a midpoint resolve to the side of the shortest decimal, which
/// can be one ulp from correctly rounded.
pub(crate) fn f64_to_f32(x: f64) -> f32 {
    let y = x as f32;
    if !y.is_finite() || f64::from(y) == x {
        return y;
    }
    let other = if f64::from(y) < x { y.next_up() } else { y.next_down() };
    // Exact: adjacent f32 values sum exactly in f64 and halving is exact (no f64 underflow).
    let mid = (f64::from(y) + f64::from(other)) / 2.0;
    if x != mid || !other.is_finite() {
        return y;
    }
    // `{:e}` prints the shortest decimal that parses back to `x`; `str::parse::<f32>` rounds
    // it correctly. Parsing that text cannot fail, so the fallback is never taken.
    format!("{x:e}").parse::<f32>().unwrap_or(y)
}

impl Reflect for f32 {
    /// Written with the shortest digits that convert back exactly (see `Number::from_f32`).
    /// Non-finite values produce a non-finite JSON number, which `vx_json`'s writer rejects.
    fn to_json(&self) -> Value {
        Value::Number(Number::from_f32(*self))
    }
    /// Numbers that overflow `f32` when rounded (magnitude at least [`F32_OVERFLOW`]) are out
    /// of range. Integers in the `i64`/`u64` range convert with one rounding; integer text
    /// outside it is a float in `vx_json`. Floats are rounded from the parsed `f64`;
    /// text written by [`Reflect::to_json`] and the shortest decimal of any `f32` read back
    /// exactly, and every decimal with at most 15 significant digits is rounded correctly. A
    /// longer decimal whose nearest `f64` is exactly halfway between two `f32` values can be
    /// one ulp off correctly rounded decimal-to-`f32` conversion (see the crate README).
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        let Value::Number(n) = v else { return Err(wrong_type("number", v)) };
        let x = n.as_f64();
        if !x.is_finite() {
            return Err(ReflectError::new(ReflectErrorKind::NonFinite));
        }
        let y = if let Some(i) = n.as_i64() {
            i as f32
        } else if let Some(u) = n.as_u64() {
            u as f32
        } else {
            f64_to_f32(x)
        };
        if y.is_finite() { Ok(y) } else { Err(out_of_range("f32", n)) }
    }
    /// `{"type": "number", "exclusiveMinimum": -F32_OVERFLOW, "exclusiveMaximum": F32_OVERFLOW}`.
    fn json_schema(_: &mut SchemaRegistry) -> Value {
        json!({"type": "number", "exclusiveMinimum": -F32_OVERFLOW, "exclusiveMaximum": F32_OVERFLOW})
    }
}

impl Reflect for bool {
    fn to_json(&self) -> Value {
        Value::Bool(*self)
    }
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        v.as_bool().ok_or_else(|| wrong_type("boolean", v))
    }
    fn json_schema(_: &mut SchemaRegistry) -> Value {
        json!({"type": "boolean"})
    }
}

impl Reflect for String {
    fn to_json(&self) -> Value {
        Value::String(self.clone())
    }
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        v.as_str().map(str::to_string).ok_or_else(|| wrong_type("string", v))
    }
    fn json_schema(_: &mut SchemaRegistry) -> Value {
        json!({"type": "string"})
    }
}

/// Resolve an index segment against a sequence of length `len`.
fn index_segment(seg: &str, len: usize) -> Result<usize, ReflectError> {
    let i =
        parse_index(seg).ok_or_else(|| ReflectError::new(ReflectErrorKind::InvalidIndex).in_segment(seg))?;
    if i < len {
        Ok(i)
    } else {
        Err(ReflectError::new(ReflectErrorKind::IndexOutOfRange { index: i, len }).in_segment(seg))
    }
}

fn elements_from_json<T: Reflect>(v: &Value) -> Result<Vec<T>, ReflectError> {
    let Value::Array(items) = v else { return Err(wrong_type("array", v)) };
    items.iter().enumerate().map(|(i, item)| T::from_json(item).map_err(|e| e.in_index(i))).collect()
}

fn slice_get_path<T: Reflect>(items: &[T], path: &[&str]) -> Result<Value, ReflectError> {
    match path.split_first() {
        None => Ok(Value::Array(items.iter().map(Reflect::to_json).collect())),
        Some((first, rest)) => {
            let i = index_segment(first, items.len())?;
            items[i].get_path_segments(rest).map_err(|e| e.in_segment(first))
        }
    }
}

/// Set an element path (the empty path is handled by the caller).
fn slice_set_path<T: Reflect>(
    items: &mut [T],
    first: &str,
    rest: &[&str],
    value: &Value,
) -> Result<(), ReflectError> {
    let i = index_segment(first, items.len())?;
    items[i].set_path_segments(rest, value).map_err(|e| e.in_segment(first))
}

impl<T: Reflect> Reflect for Vec<T> {
    fn to_json(&self) -> Value {
        Value::Array(self.iter().map(Reflect::to_json).collect())
    }
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        elements_from_json(v)
    }
    fn json_schema(registry: &mut SchemaRegistry) -> Value {
        json!({"type": "array", "items": T::json_schema(registry)})
    }
    fn get_path_segments(&self, path: &[&str]) -> Result<Value, ReflectError> {
        slice_get_path(self, path)
    }
    fn set_path_segments(&mut self, path: &[&str], value: &Value) -> Result<(), ReflectError> {
        match path.split_first() {
            None => {
                *self = Self::from_json(value)?;
                Ok(())
            }
            Some((first, rest)) => slice_set_path(self, first, rest, value),
        }
    }
}

impl<T: Reflect, const N: usize> Reflect for [T; N] {
    fn to_json(&self) -> Value {
        Value::Array(self.iter().map(Reflect::to_json).collect())
    }
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        if let Value::Array(items) = v
            && items.len() != N
        {
            return Err(ReflectError::new(ReflectErrorKind::WrongLength { expected: N, found: items.len() }));
        }
        let items: Vec<T> = elements_from_json(v)?;
        // The length was checked above.
        items.try_into().map_err(|_| ReflectError::custom("internal: array length mismatch"))
    }
    fn json_schema(registry: &mut SchemaRegistry) -> Value {
        json!({"type": "array", "items": T::json_schema(registry), "minItems": N, "maxItems": N})
    }
    fn get_path_segments(&self, path: &[&str]) -> Result<Value, ReflectError> {
        slice_get_path(self, path)
    }
    fn set_path_segments(&mut self, path: &[&str], value: &Value) -> Result<(), ReflectError> {
        match path.split_first() {
            None => {
                *self = Self::from_json(value)?;
                Ok(())
            }
            Some((first, rest)) => slice_set_path(self, first, rest, value),
        }
    }
}

impl<T: Reflect> Reflect for Option<T> {
    /// `None` is `null`. (`Option<Option<T>>` cannot distinguish `Some(None)` from `None`.)
    fn to_json(&self) -> Value {
        self.as_ref().map_or(Value::Null, Reflect::to_json)
    }
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        if v.is_null() { Ok(None) } else { T::from_json(v).map(Some) }
    }
    fn json_schema(registry: &mut SchemaRegistry) -> Value {
        json!({"anyOf": [T::json_schema(registry), {"type": "null"}]})
    }
    /// Transparent: the path continues into the contained value; `None` with a non-empty path is
    /// [`ReflectErrorKind::ThroughNone`].
    fn get_path_segments(&self, path: &[&str]) -> Result<Value, ReflectError> {
        match (self, path.is_empty()) {
            (_, true) => Ok(self.to_json()),
            (Some(inner), false) => inner.get_path_segments(path),
            (None, false) => Err(ReflectError::new(ReflectErrorKind::ThroughNone)),
        }
    }
    fn set_path_segments(&mut self, path: &[&str], value: &Value) -> Result<(), ReflectError> {
        if path.is_empty() {
            *self = Self::from_json(value)?;
            return Ok(());
        }
        match self {
            Some(inner) => inner.set_path_segments(path, value),
            None => Err(ReflectError::new(ReflectErrorKind::ThroughNone)),
        }
    }
}

impl<T: Reflect> Reflect for Box<T> {
    fn to_json(&self) -> Value {
        (**self).to_json()
    }
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        T::from_json(v).map(Box::new)
    }
    fn json_schema(registry: &mut SchemaRegistry) -> Value {
        T::json_schema(registry)
    }
    fn get_path_segments(&self, path: &[&str]) -> Result<Value, ReflectError> {
        (**self).get_path_segments(path)
    }
    fn set_path_segments(&mut self, path: &[&str], value: &Value) -> Result<(), ReflectError> {
        (**self).set_path_segments(path, value)
    }
}

impl<T: Reflect> Reflect for BTreeMap<String, T> {
    /// An object with keys in sorted order.
    fn to_json(&self) -> Value {
        let mut m = Map::with_capacity(self.len());
        for (k, v) in self {
            m.insert(k.clone(), v.to_json());
        }
        Value::Object(m)
    }
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        let Value::Object(m) = v else { return Err(wrong_type("object", v)) };
        m.iter()
            .map(|(k, item)| Ok((k.to_string(), T::from_json(item).map_err(|e| e.in_segment(k))?)))
            .collect()
    }
    fn json_schema(registry: &mut SchemaRegistry) -> Value {
        json!({"type": "object", "additionalProperties": T::json_schema(registry)})
    }
    fn get_path_segments(&self, path: &[&str]) -> Result<Value, ReflectError> {
        match path.split_first() {
            None => Ok(self.to_json()),
            Some((first, rest)) => match self.get(*first) {
                Some(item) => item.get_path_segments(rest).map_err(|e| e.in_segment(first)),
                None => Err(ReflectError::new(ReflectErrorKind::MissingKey).in_segment(first)),
            },
        }
    }
    /// A missing key is inserted when it is the last path segment.
    fn set_path_segments(&mut self, path: &[&str], value: &Value) -> Result<(), ReflectError> {
        match path.split_first() {
            None => {
                *self = Self::from_json(value)?;
                Ok(())
            }
            Some((first, rest)) => match self.get_mut(*first) {
                Some(item) => item.set_path_segments(rest, value).map_err(|e| e.in_segment(first)),
                None if rest.is_empty() => {
                    let item = T::from_json(value).map_err(|e| e.in_segment(first))?;
                    self.insert(first.to_string(), item);
                    Ok(())
                }
                None => Err(ReflectError::new(ReflectErrorKind::MissingKey).in_segment(first)),
            },
        }
    }
}

impl Reflect for Value {
    /// Any JSON value, stored as is (an "escape hatch" for free-form data).
    fn to_json(&self) -> Value {
        self.clone()
    }
    fn from_json(v: &Value) -> Result<Self, ReflectError> {
        Ok(v.clone())
    }
    fn json_schema(_: &mut SchemaRegistry) -> Value {
        Value::Object(Map::new())
    }
    /// Segments address object members and array indexes.
    fn get_path_segments(&self, path: &[&str]) -> Result<Value, ReflectError> {
        let mut v = self;
        for (depth, seg) in path.iter().enumerate() {
            v = value_step(v, seg).map_err(|e| prefix(e, &path[..depth]))?;
        }
        Ok(v.clone())
    }
    /// Replaces an existing member or element; a missing object key is added when it is the
    /// last segment.
    fn set_path_segments(&mut self, path: &[&str], value: &Value) -> Result<(), ReflectError> {
        let Some((last, parents)) = path.split_last() else {
            *self = value.clone();
            return Ok(());
        };
        let mut v = self;
        for (depth, seg) in parents.iter().enumerate() {
            v = value_step_mut(v, seg).map_err(|e| prefix(e, &path[..depth]))?;
        }
        let fail = |e: ReflectError| prefix(e, parents);
        match v {
            Value::Object(m) => {
                m.insert(*last, value.clone());
                Ok(())
            }
            Value::Array(a) => {
                let i = index_segment(last, a.len()).map_err(fail)?;
                a[i] = value.clone();
                Ok(())
            }
            _ => Err(fail(ReflectError::new(ReflectErrorKind::NotAContainer).in_segment(last))),
        }
    }
}

fn prefix(mut e: ReflectError, outer: &[&str]) -> ReflectError {
    for seg in outer.iter().rev() {
        e = e.in_segment(seg);
    }
    e
}

fn value_step<'v>(v: &'v Value, seg: &str) -> Result<&'v Value, ReflectError> {
    match v {
        Value::Object(m) => {
            m.get(seg).ok_or_else(|| ReflectError::new(ReflectErrorKind::MissingKey).in_segment(seg))
        }
        Value::Array(a) => index_segment(seg, a.len()).map(|i| &a[i]),
        _ => Err(ReflectError::new(ReflectErrorKind::NotAContainer).in_segment(seg)),
    }
}

fn value_step_mut<'v>(v: &'v mut Value, seg: &str) -> Result<&'v mut Value, ReflectError> {
    match v {
        Value::Object(m) => {
            m.get_mut(seg).ok_or_else(|| ReflectError::new(ReflectErrorKind::MissingKey).in_segment(seg))
        }
        Value::Array(a) => {
            let i = index_segment(seg, a.len())?;
            Ok(&mut a[i])
        }
        _ => Err(ReflectError::new(ReflectErrorKind::NotAContainer).in_segment(seg)),
    }
}
