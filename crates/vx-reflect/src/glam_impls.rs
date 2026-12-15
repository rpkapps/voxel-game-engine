//! `Reflect` for glam vectors and quaternions, serialised as fixed-length arrays.
//!
//! Path segments address components by name (`x`, `y`, `z`, `w`) or by index (`0`..`N-1`).

use crate::{Reflect, ReflectError, ReflectErrorKind, SchemaRegistry, parse_index};
use glam::{IVec3, Quat, UVec3, Vec2, Vec3, Vec4};
use vx_json::Value;

static XYZW: [&str; 4] = ["x", "y", "z", "w"];

/// The component index for a path segment.
fn component(seg: &str, n: usize, names: &'static [&'static str]) -> Result<usize, ReflectError> {
    if let Some(i) = names.iter().position(|name| *name == seg) {
        return Ok(i);
    }
    match parse_index(seg) {
        Some(i) if i < n => Ok(i),
        Some(i) => {
            Err(ReflectError::new(ReflectErrorKind::IndexOutOfRange { index: i, len: n }).in_segment(seg))
        }
        None => Err(ReflectError::new(ReflectErrorKind::UnknownField { expected: names }).in_segment(seg)),
    }
}

macro_rules! impl_glam {
    ($t:ty, $elem:ty, $n:literal, $what:literal) => {
        impl Reflect for $t {
            fn to_json(&self) -> Value {
                self.to_array().to_json()
            }
            fn from_json(v: &Value) -> Result<Self, ReflectError> {
                <[$elem; $n]>::from_json(v).map(<$t>::from_array)
            }
            fn json_schema(registry: &mut SchemaRegistry) -> Value {
                let mut schema = <[$elem; $n]>::json_schema(registry);
                if let Some(m) = schema.as_object_mut() {
                    m.insert("description", Value::from($what));
                }
                schema
            }
            fn get_path_segments(&self, path: &[&str]) -> Result<Value, ReflectError> {
                match path.split_first() {
                    None => Ok(self.to_json()),
                    Some((first, rest)) => {
                        let i = component(first, $n, &XYZW[..$n])?;
                        self.to_array()[i].get_path_segments(rest).map_err(|e| e.in_segment(first))
                    }
                }
            }
            fn set_path_segments(&mut self, path: &[&str], value: &Value) -> Result<(), ReflectError> {
                match path.split_first() {
                    None => {
                        *self = Self::from_json(value)?;
                        Ok(())
                    }
                    Some((first, rest)) => {
                        let i = component(first, $n, &XYZW[..$n])?;
                        let mut a = self.to_array();
                        a[i].set_path_segments(rest, value).map_err(|e| e.in_segment(first))?;
                        *self = <$t>::from_array(a);
                        Ok(())
                    }
                }
            }
        }
    };
}

impl_glam!(Vec2, f32, 2, "2D vector [x, y]");
impl_glam!(Vec3, f32, 3, "3D vector [x, y, z]");
impl_glam!(Vec4, f32, 4, "4D vector [x, y, z, w]");
impl_glam!(IVec3, i32, 3, "3D integer vector [x, y, z]");
impl_glam!(UVec3, u32, 3, "3D unsigned integer vector [x, y, z]");
impl_glam!(Quat, f32, 4, "quaternion [x, y, z, w] (not required to be normalised)");
