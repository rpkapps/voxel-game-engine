//! The JSON document model.

use crate::{Map, Number};

/// A JSON value.
///
/// Equality is JSON-semantic: numbers compare as described on [`Number`] (an integer never
/// equals a float), and objects compare order-insensitively (see [`Map`]). Use
/// [`Value::is_identical`] for a strict comparison that also checks object order and float bits.
///
/// Dropping, cloning, comparing or writing a value recurses once per nesting level, so values
/// nested many thousands of levels deep (which the parser refuses by default, see
/// [`crate::ParseOptions::max_depth`]) can overflow the thread's stack.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Value {
    /// `null`.
    #[default]
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number (exact integer or `f64`).
    Number(Number),
    /// A string.
    String(String),
    /// An array.
    Array(Vec<Value>),
    /// An object with insertion-ordered keys.
    Object(Map),
}

impl Value {
    /// The JSON type name: `"null"`, `"boolean"`, `"number"`, `"string"`, `"array"` or
    /// `"object"`.
    pub const fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    }

    /// `true` for `null`.
    pub const fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// The boolean, if this is one.
    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// The number, if this is one.
    pub const fn as_number(&self) -> Option<&Number> {
        match self {
            Value::Number(n) => Some(n),
            _ => None,
        }
    }

    /// The value as `i64` if it is an integer number in range (floats return `None`).
    pub const fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Number(n) => n.as_i64(),
            _ => None,
        }
    }

    /// The value as `u64` if it is a non-negative integer number (floats return `None`).
    pub const fn as_u64(&self) -> Option<u64> {
        match self {
            Value::Number(n) => n.as_u64(),
            _ => None,
        }
    }

    /// Any number as `f64` (integers beyond 2^53 are rounded).
    pub const fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(n.as_f64()),
            _ => None,
        }
    }

    /// The string, if this is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    /// The array, if this is one.
    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// The array, mutably, if this is one.
    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// The object, if this is one.
    pub fn as_object(&self) -> Option<&Map> {
        match self {
            Value::Object(m) => Some(m),
            _ => None,
        }
    }

    /// The object, mutably, if this is one.
    pub fn as_object_mut(&mut self) -> Option<&mut Map> {
        match self {
            Value::Object(m) => Some(m),
            _ => None,
        }
    }

    /// Member `key` of an object (`None` for other types or a missing key).
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_object().and_then(|m| m.get(key))
    }

    /// Member `key` of an object, mutably.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.as_object_mut().and_then(|m| m.get_mut(key))
    }

    /// Element `i` of an array (`None` for other types or out of range).
    pub fn at(&self, i: usize) -> Option<&Value> {
        self.as_array().and_then(|a| a.get(i))
    }

    /// Element `i` of an array, mutably.
    pub fn at_mut(&mut self, i: usize) -> Option<&mut Value> {
        self.as_array_mut().and_then(|a| a.get_mut(i))
    }

    /// Replace `self` with `Null` and return the previous value.
    pub fn take(&mut self) -> Value {
        std::mem::take(self)
    }

    /// Strict structural identity: like `==`, but objects must have the same key order and
    /// floats the same bit pattern ([`Number::is_identical`]).
    pub fn is_identical(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => a.is_identical(b),
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Array(a), Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.is_identical(y))
            }
            (Value::Object(a), Value::Object(b)) => {
                a.len() == b.len()
                    && a.iter().zip(b.iter()).all(|((ka, va), (kb, vb))| ka == kb && va.is_identical(vb))
            }
            _ => false,
        }
    }

    /// Sort the keys of every object in this value, recursively (code point order).
    pub fn sort_keys_recursive(&mut self) {
        match self {
            Value::Array(a) => a.iter_mut().for_each(Value::sort_keys_recursive),
            Value::Object(m) => {
                m.sort_keys();
                m.values_mut().for_each(Value::sort_keys_recursive);
            }
            _ => {}
        }
    }
}

impl From<bool> for Value {
    fn from(v: bool) -> Value {
        Value::Bool(v)
    }
}

macro_rules! from_number {
    ($($t:ty),*) => {$(
        impl From<$t> for Value {
            fn from(v: $t) -> Value { Value::Number(Number::from(v)) }
        }
    )*};
}
from_number!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64);

impl From<Number> for Value {
    fn from(v: Number) -> Value {
        Value::Number(v)
    }
}

impl From<&str> for Value {
    fn from(v: &str) -> Value {
        Value::String(v.to_string())
    }
}

impl From<String> for Value {
    fn from(v: String) -> Value {
        Value::String(v)
    }
}

impl From<&String> for Value {
    fn from(v: &String) -> Value {
        Value::String(v.clone())
    }
}

impl From<Map> for Value {
    fn from(v: Map) -> Value {
        Value::Object(v)
    }
}

impl From<Vec<Value>> for Value {
    fn from(v: Vec<Value>) -> Value {
        Value::Array(v)
    }
}

impl From<()> for Value {
    fn from(_: ()) -> Value {
        Value::Null
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    /// `None` becomes `null`.
    fn from(v: Option<T>) -> Value {
        v.map_or(Value::Null, Into::into)
    }
}

impl FromIterator<Value> for Value {
    fn from_iter<I: IntoIterator<Item = Value>>(iter: I) -> Value {
        Value::Array(iter.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessors() {
        let mut m = Map::new();
        m.insert("a", Value::from(vec![Value::from(1), Value::from("x")]));
        let mut v = Value::Object(m);
        assert_eq!(v.type_name(), "object");
        assert_eq!(v.get("a").and_then(|a| a.at(1)).and_then(Value::as_str), Some("x"));
        assert_eq!(v.get("a").and_then(|a| a.at(0)).and_then(Value::as_i64), Some(1));
        assert!(v.get("b").is_none());
        *v.get_mut("a").and_then(|a| a.at_mut(0)).unwrap() = Value::from(2.5);
        assert_eq!(v.get("a").and_then(|a| a.at(0)).and_then(Value::as_f64), Some(2.5));
        assert_eq!(v.get("a").and_then(|a| a.at(0)).and_then(Value::as_i64), None);
        assert_eq!(Value::from(Option::<i32>::None), Value::Null);
        assert_eq!(Value::from(Some("s")), Value::from("s"));
        assert_eq!(Value::Null.take(), Value::Null);
    }

    #[test]
    fn identity_vs_equality() {
        let a = Value::from(0.0);
        let b = Value::from(-0.0);
        assert_eq!(a, b);
        assert!(!a.is_identical(&b));
        let x: Map = [("a", Value::Null), ("b", Value::Null)].into_iter().collect();
        let y: Map = [("b", Value::Null), ("a", Value::Null)].into_iter().collect();
        assert_eq!(Value::Object(x.clone()), Value::Object(y.clone()));
        assert!(!Value::Object(x).is_identical(&Value::Object(y)));
    }
}
