//! JSON Schema (draft 2020-12) generation with named definitions.

use crate::Reflect;
use std::any::TypeId;
use std::collections::BTreeMap;
use vx_json::pointer::escape_token;
use vx_json::{Map, Value};

/// The `$schema` URI written into schema documents.
pub const SCHEMA_DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

/// Collects named schemas (records and `enum_str!` enums) as `$defs`, referenced with `$ref`.
///
/// [`Reflect::json_schema`] returns an inline schema for anonymous types (`Vec<T>`, numbers, …)
/// and `{"$ref": "#/$defs/Name"}` for named types, whose definition is stored here. Definitions
/// are kept sorted by name, so generated documents are deterministic. Recursive types are
/// supported: a type that is already being defined is referenced without being rebuilt.
///
/// Names must be unique per type: defining a name that is already used by a *different* Rust
/// type panics (a programming error, detected by type identity).
#[derive(Debug, Default)]
pub struct SchemaRegistry {
    defs: BTreeMap<String, (TypeId, Option<Value>)>,
}

/// The `$ref` value for a definition name.
pub fn def_ref(name: &str) -> Value {
    let mut m = Map::new();
    m.insert("$ref", Value::from(format!("#/$defs/{}", escape_token(name))));
    Value::Object(m)
}

impl SchemaRegistry {
    /// An empty registry.
    pub fn new() -> SchemaRegistry {
        SchemaRegistry::default()
    }

    /// Define `name` for type `T` with the schema built by `build` (called at most once per
    /// registry), and return `{"$ref": "#/$defs/<name>"}`.
    ///
    /// # Panics
    ///
    /// If `name` is already defined for a different type.
    pub fn define<T: 'static>(
        &mut self,
        name: &str,
        build: impl FnOnce(&mut SchemaRegistry) -> Value,
    ) -> Value {
        let id = TypeId::of::<T>();
        match self.defs.get(name) {
            Some((existing, _)) => {
                assert!(
                    *existing == id,
                    "vx_reflect::SchemaRegistry: schema name `{name}` is used by two different types"
                );
            }
            None => {
                self.defs.insert(name.to_string(), (id, None));
                let schema = build(self);
                if let Some(entry) = self.defs.get_mut(name) {
                    entry.1 = Some(schema);
                }
            }
        }
        def_ref(name)
    }

    /// The schema of `T` (inline or a `$ref`), registering any named types it uses.
    pub fn schema_of<T: Reflect>(&mut self) -> Value {
        T::json_schema(self)
    }

    /// The definition stored under `name`.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.defs.get(name).and_then(|(_, s)| s.as_ref())
    }

    /// Defined names, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.defs.keys().map(String::as_str)
    }

    /// Number of definitions.
    pub fn len(&self) -> usize {
        self.defs.len()
    }

    /// `true` if nothing is defined.
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    /// All definitions as a JSON object (name → schema), sorted by name.
    pub fn defs(&self) -> Value {
        let mut m = Map::with_capacity(self.defs.len());
        for (name, (_, schema)) in &self.defs {
            m.insert(name.clone(), schema.clone().unwrap_or(Value::Bool(true)));
        }
        Value::Object(m)
    }

    /// A standalone schema document for `T`: its schema with `"$schema"` and every definition
    /// collected so far under `"$defs"` (omitted when empty).
    pub fn root_schema<T: Reflect>(&mut self) -> Value {
        let schema = T::json_schema(self);
        let mut doc = Map::new();
        doc.insert("$schema", Value::from(SCHEMA_DIALECT));
        if let Value::Object(m) = schema {
            for (k, v) in m {
                doc.insert(k, v);
            }
        }
        if !self.defs.is_empty() {
            doc.insert("$defs", self.defs());
        }
        Value::Object(doc)
    }

    /// A document holding only the definitions: `{"$schema": …, "$defs": {…}}`. Individual
    /// types are then addressed as `<document URI>#/$defs/<name>`.
    pub fn document(&self) -> Value {
        let mut doc = Map::new();
        doc.insert("$schema", Value::from(SCHEMA_DIALECT));
        doc.insert("$defs", self.defs());
        Value::Object(doc)
    }
}

/// A standalone JSON Schema document for `T` (see [`SchemaRegistry::root_schema`]).
pub fn schema_for<T: Reflect>() -> Value {
    SchemaRegistry::new().root_schema::<T>()
}

/// Turn doc-comment lines (as produced by `///`, each usually starting with one space) into a
/// description: one leading space removed per line, lines joined with `\n`, outer blank lines
/// and trailing whitespace trimmed. `None` if nothing remains.
pub fn doc_description(lines: &[&str]) -> Option<String> {
    let text =
        lines.iter().map(|l| l.strip_prefix(' ').unwrap_or(l).trim_end()).collect::<Vec<_>>().join("\n");
    let text = text.trim_matches('\n');
    if text.trim().is_empty() { None } else { Some(text.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptions() {
        assert_eq!(doc_description(&[" Hello.", " World. "]), Some("Hello.\nWorld.".to_string()));
        assert_eq!(doc_description(&["", " a", "", "  indented", ""]), Some("a\n\n indented".to_string()));
        assert_eq!(doc_description(&[" ", ""]), None);
        assert_eq!(doc_description(&[]), None);
    }

    struct A;
    struct B;

    #[test]
    fn define_once_and_reference() {
        let mut reg = SchemaRegistry::new();
        let mut calls = 0;
        let r1 = reg.define::<A>("A", |_| {
            calls += 1;
            Value::Bool(true)
        });
        let r2 = reg.define::<A>("A", |_| unreachable!());
        assert_eq!(r1, r2);
        assert_eq!(calls, 1);
        assert_eq!(r1.get("$ref").and_then(Value::as_str), Some("#/$defs/A"));
        assert_eq!(reg.names().collect::<Vec<_>>(), ["A"]);
    }

    #[test]
    #[should_panic(expected = "used by two different types")]
    fn name_collision_panics() {
        let mut reg = SchemaRegistry::new();
        reg.define::<A>("Same", |_| Value::Null);
        reg.define::<B>("Same", |_| Value::Null);
    }
}
