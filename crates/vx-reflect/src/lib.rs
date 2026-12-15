//! Declarative records: defaults, JSON I/O, JSON Schema and field paths from one `macro_rules!`
//! declaration.
//!
//! The [`Reflect`] trait converts a type to and from [`vx_json::Value`], describes it with a
//! JSON Schema 2020-12 fragment and reads or writes values inside it by field path. [`record!`]
//! declares a struct with per-field defaults, doc comments and units and implements everything;
//! [`enum_str!`] does the same for enums serialised as strings. No proc macros are used.
//!
//! Implemented for: `bool`; `i8`..`i128`, `u8`..`u128`, `isize`, `usize`; `f32`, `f64`
//! (non-finite values rejected when reading); `String`; `Vec<T>`; `Option<T>` (`null` is
//! `None`); `Box<T>`; `[T; N]`; `BTreeMap<String, T>`; [`vx_json::Value`] (any JSON); and glam
//! `Vec2`, `Vec3`, `Vec4`, `IVec3`, `UVec3`, `Quat` (as `[x, y, z(, w)]` arrays).
//!
//! # Example
//!
//! ```
//! use vx_reflect::{enum_str, json, record, Reflect, SchemaRegistry};
//! use glam::Vec3;
//!
//! enum_str! {
//!     /// Light kind.
//!     pub enum LightKind { Point = "point", Spot = "spot" }
//! }
//!
//! record! {
//!     /// A light source.
//!     pub struct Light {
//!         pub kind: LightKind,
//!         /// World-space position.
//!         #[unit = "m"]
//!         pub pos: Vec3 = Vec3::new(0.0, 2.0, 0.0),
//!         #[unit = "lm"]
//!         pub flux: f32 = 800.0,
//!     }
//! }
//!
//! let mut light = Light::from_json(&json!({"kind": "spot", "pos": [1.0, 2.0, 3.0]})).unwrap();
//! assert_eq!(light.flux, 800.0); // missing field: default
//! light.set_path("pos.y", &json!(5.0)).unwrap();
//! assert_eq!(light.get_path("pos").unwrap(), json!([1.0, 5.0, 3.0]));
//!
//! let err = Light::from_json(&json!({"pos": [1.0, "x", 3.0]})).unwrap_err();
//! assert_eq!(err.to_string(), "at `pos.1`: expected number, found string");
//!
//! let schema = SchemaRegistry::new().root_schema::<Light>();
//! assert_eq!(schema.pointer("/$defs/Light/properties/flux/x-unit"), Some(&json!("lm")));
//! ```
//!
//! # Paths
//!
//! [`Reflect::get_path`] and [`Reflect::set_path`] take dotted paths: `"a.b.2.c"` is field `a`,
//! then field (or map key) `b`, then element 2, then field `c`. The empty path is the value
//! itself. glam components are `x`/`y`/`z`/`w` or `0`..`3`. `Option` is transparent (the path
//! continues into `Some`). Map keys containing `.` cannot be expressed in dotted paths; use the
//! JSON Pointer forms [`Reflect::get_pointer`] / [`Reflect::set_pointer`] for those.
//!
//! # Determinism
//!
//! Output depends only on the values: records write fields in declaration order, maps in key
//! order, schema definitions sorted by name.

mod error;
mod glam_impls;
mod impls;
mod macros;
#[doc(hidden)]
pub mod __private {
    pub use crate::private::*;
}
mod private;
mod schema;

pub use error::{ReflectError, ReflectErrorKind};
pub use impls::F32_OVERFLOW;
pub use schema::{SCHEMA_DIALECT, SchemaRegistry, def_ref, doc_description, schema_for};
pub use vx_json;
pub use vx_json::{Map, Number, Value, json};

/// Conversion to and from JSON, JSON Schema and path access.
///
/// Implement it with [`record!`] or [`enum_str!`]; implement it by hand for other types. Only
/// the first three methods are required: the path methods default to treating the type as a
/// scalar (empty path only).
pub trait Reflect: Sized {
    /// This value as JSON.
    fn to_json(&self) -> Value;

    /// Parse strictly from JSON: wrong types, out-of-range or non-finite numbers and (for
    /// records that are not open) unknown fields are errors carrying the path of the offending
    /// value. Missing record fields take their defaults.
    fn from_json(value: &Value) -> Result<Self, ReflectError>;

    /// A JSON Schema 2020-12 fragment for this type. Named types (records, `enum_str!` enums)
    /// are added to `registry` and returned as `{"$ref": "#/$defs/Name"}`.
    fn json_schema(registry: &mut SchemaRegistry) -> Value;

    /// The JSON of the value at `path` (already split into segments).
    fn get_path_segments(&self, path: &[&str]) -> Result<Value, ReflectError> {
        match path.first() {
            None => Ok(self.to_json()),
            Some(seg) => Err(ReflectError::new(ReflectErrorKind::NotAContainer).in_segment(seg)),
        }
    }

    /// Replace the value at `path` (already split into segments) by parsing `value`.
    /// On error `self` is unchanged.
    fn set_path_segments(&mut self, path: &[&str], value: &Value) -> Result<(), ReflectError> {
        match path.first() {
            None => {
                *self = Self::from_json(value)?;
                Ok(())
            }
            Some(seg) => Err(ReflectError::new(ReflectErrorKind::NotAContainer).in_segment(seg)),
        }
    }

    /// The JSON of the value at dotted `path` (`""` for the whole value).
    fn get_path(&self, path: &str) -> Result<Value, ReflectError> {
        self.get_path_segments(&split_path(path)?)
    }

    /// Replace the value at dotted `path` by parsing `value`. On error `self` is unchanged.
    fn set_path(&mut self, path: &str, value: &Value) -> Result<(), ReflectError> {
        self.set_path_segments(&split_path(path)?, value)
    }

    /// The JSON of the value at RFC 6901 JSON Pointer `ptr`.
    fn get_pointer(&self, ptr: &str) -> Result<Value, ReflectError> {
        let tokens = pointer_tokens(ptr)?;
        let segs: Vec<&str> = tokens.iter().map(String::as_str).collect();
        self.get_path_segments(&segs)
    }

    /// Replace the value at RFC 6901 JSON Pointer `ptr`. On error `self` is unchanged.
    fn set_pointer(&mut self, ptr: &str, value: &Value) -> Result<(), ReflectError> {
        let tokens = pointer_tokens(ptr)?;
        let segs: Vec<&str> = tokens.iter().map(String::as_str).collect();
        self.set_path_segments(&segs, value)
    }
}

/// Split a dotted path into segments. `""` is the empty path; empty segments are an error.
pub fn split_path(path: &str) -> Result<Vec<&str>, ReflectError> {
    if path.is_empty() {
        return Ok(Vec::new());
    }
    let segs: Vec<&str> = path.split('.').collect();
    if let Some(i) = segs.iter().position(|s| s.is_empty()) {
        let mut e = ReflectError::new(ReflectErrorKind::EmptySegment);
        for s in segs[..i].iter().rev() {
            e = e.in_segment(s);
        }
        return Err(e);
    }
    Ok(segs)
}

fn pointer_tokens(ptr: &str) -> Result<Vec<String>, ReflectError> {
    vx_json::pointer::parse_pointer(ptr).map_err(|_| ReflectError::new(ReflectErrorKind::InvalidPointer))
}

/// Parse an index segment: `0` or a decimal without leading zeros.
pub(crate) fn parse_index(seg: &str) -> Option<usize> {
    let b = seg.as_bytes();
    if b.is_empty() || !b.iter().all(u8::is_ascii_digit) || (b.len() > 1 && b[0] == b'0') {
        return None;
    }
    seg.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_splitting() {
        assert_eq!(split_path("").unwrap(), Vec::<&str>::new());
        assert_eq!(split_path("a.b.2.c").unwrap(), ["a", "b", "2", "c"]);
        let e = split_path("a..b").unwrap_err();
        assert_eq!((e.kind(), e.path().as_str()), (&ReflectErrorKind::EmptySegment, "a"));
        assert!(split_path(".a").is_err());
        assert!(split_path("a.").is_err());
        assert_eq!(parse_index("0"), Some(0));
        assert_eq!(parse_index("12"), Some(12));
        assert_eq!(parse_index("012"), None);
        assert_eq!(parse_index("-1"), None);
        assert_eq!(parse_index("+1"), None);
        assert_eq!(parse_index(""), None);
    }
}
