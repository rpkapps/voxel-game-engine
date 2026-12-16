//! Support functions called by the code that `record!` and `enum_str!` generate.
//! Not part of the public API; may change without notice.

use crate::schema::doc_description;
use crate::{ReflectError, ReflectErrorKind};
use vx_json::{Map, Value};

/// The JSON name of a field: the identifier with a `r#` raw prefix removed.
pub const fn field_name(ident: &'static str) -> &'static str {
    let bytes = ident.as_bytes();
    if bytes.len() > 2 && bytes[0] == b'r' && bytes[1] == b'#' {
        let (_, rest) = bytes.split_at(2);
        match core::str::from_utf8(rest) {
            Ok(name) => name,
            Err(_) => ident,
        }
    } else {
        ident
    }
}

const fn str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// `true` if no two names are equal (compile-time check for `enum_str!`).
pub const fn names_unique(names: &[&str]) -> bool {
    let mut i = 0;
    while i < names.len() {
        let mut j = i + 1;
        while j < names.len() {
            if str_eq(names[i], names[j]) {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

/// The object inside `v`, or a type error.
pub fn expect_object(v: &Value) -> Result<&Map, ReflectError> {
    v.as_object().ok_or_else(|| {
        ReflectError::new(ReflectErrorKind::WrongType { expected: "object", found: v.type_name() })
    })
}

/// The string inside `v`, or a type error.
pub fn expect_string(v: &Value) -> Result<&str, ReflectError> {
    v.as_str().ok_or_else(|| {
        ReflectError::new(ReflectErrorKind::WrongType { expected: "string", found: v.type_name() })
    })
}

/// The error for a field name (in JSON or in a path) that the record does not have.
pub fn unknown_field(name: &str, expected: &'static [&'static str]) -> ReflectError {
    ReflectError::new(ReflectErrorKind::UnknownField { expected }).in_segment(name)
}

/// The error for an unknown `enum_str!` name.
pub fn unknown_variant(found: &str, expected: &'static [&'static str]) -> ReflectError {
    ReflectError::new(ReflectErrorKind::UnknownVariant { found: found.to_string(), expected })
}

/// Reject the first member (in document order) that is not a field.
pub fn check_unknown_fields(map: &Map, fields: &'static [&'static str]) -> Result<(), ReflectError> {
    match map.keys().find(|k| !fields.contains(k)) {
        Some(k) => Err(unknown_field(k, fields)),
        None => Ok(()),
    }
}

/// A property schema: the type's schema with the field's annotations added.
pub fn field_schema(type_schema: Value, docs: &[&str], unit: Option<&str>, default: Value) -> Value {
    let mut m = match type_schema {
        Value::Object(m) => m,
        // `true` (or any non-object) schema: wrap so annotations can be attached.
        other => {
            let mut m = Map::new();
            if other != Value::Bool(true) {
                m.insert("allOf", Value::Array(vec![other]));
            }
            m
        }
    };
    if let Some(d) = doc_description(docs) {
        m.insert("description", Value::from(d));
    }
    if let Some(u) = unit {
        m.insert("x-unit", Value::from(u));
    }
    m.insert("default", default);
    Value::Object(m)
}

/// The schema of a record.
pub fn record_schema(name: &str, docs: &[&str], properties: Map, open: bool) -> Value {
    let mut m = Map::new();
    m.insert("title", Value::from(name));
    if let Some(d) = doc_description(docs) {
        m.insert("description", Value::from(d));
    }
    m.insert("type", Value::from("object"));
    m.insert("properties", Value::Object(properties));
    if !open {
        m.insert("additionalProperties", Value::Bool(false));
    }
    Value::Object(m)
}

/// The schema of an `enum_str!` enum.
pub fn enum_schema(name: &str, docs: &[&str], names: &[&str], variant_docs: &[&[&str]]) -> Value {
    let mut m = Map::new();
    m.insert("title", Value::from(name));
    if let Some(d) = doc_description(docs) {
        m.insert("description", Value::from(d));
    }
    m.insert("type", Value::from("string"));
    m.insert("enum", names.iter().map(|n| Value::from(*n)).collect());
    let mut described = Map::new();
    for (n, d) in names.iter().zip(variant_docs) {
        if let Some(d) = doc_description(d) {
            described.insert(*n, Value::from(d));
        }
    }
    if !described.is_empty() {
        m.insert("x-enum-descriptions", Value::Object(described));
    }
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_identifiers_and_uniqueness() {
        assert_eq!(field_name("r#type"), "type");
        assert_eq!(field_name("rate"), "rate");
        assert_eq!(field_name("r#"), "r#");
        assert!(names_unique(&["a", "b", "ab"]));
        assert!(!names_unique(&["a", "b", "a"]));
        assert!(names_unique(&[]));
    }
}
