//! JSON Schema output: exact shape, registry behaviour, and agreement between the schema (checked
//! by an independent minimal validator) and `from_json` on valid and corrupted documents.

mod common;

use common::{Rng, validate};
use glam::{IVec3, Quat, Vec2};
use std::collections::BTreeMap;
use vx_json::{parse, to_string_pretty};
use vx_reflect::{Reflect, SchemaRegistry, Value, enum_str, json, record, schema_for};

enum_str! {
    /// Weather state.
    pub enum Weather {
        /// No precipitation.
        Clear = "clear",
        Rain = "rain",
    }
}

record! {
    /// Shadow settings.
    ///
    /// Second paragraph.
    pub struct Shadow {
        /// Map resolution.
        #[unit = "px"]
        pub res: u16 = 2048,
        pub soft: bool,
    }
}

record! {
    /// Everything at once.
    pub struct Scene {
        /// Sun direction.
        pub sun: Vec2 = Vec2::new(0.0, 1.0),
        pub shadow: Shadow,
        pub cascades: Vec<Shadow>,
        pub weather: Weather = Weather::Rain,
        pub fog: Option<f32>,
        #[unit = "K"]
        pub temps: BTreeMap<String, f64>,
        pub cell: IVec3,
        pub rot: Quat = Quat::IDENTITY,
        pub extra: Value,
        pub counts: [u64; 2],
        pub big: i128,
    }
}

record! {
    #[open]
    pub struct OpenThing {
        pub a: i8,
    }
}

#[test]
fn record_schema_shape_is_exact() {
    let mut reg = SchemaRegistry::new();
    assert_eq!(Shadow::json_schema(&mut reg), json!({"$ref": "#/$defs/Shadow"}));
    let expected = parse(
        r#"{
          "title": "Shadow",
          "description": "Shadow settings.\n\nSecond paragraph.",
          "type": "object",
          "properties": {
            "res": {"type": "integer", "minimum": 0, "maximum": 65535, "description": "Map resolution.",
                    "x-unit": "px", "default": 2048},
            "soft": {"type": "boolean", "default": false}
          },
          "additionalProperties": false
        }"#,
    )
    .unwrap();
    assert!(
        reg.get("Shadow").unwrap().is_identical(&expected),
        "{}",
        to_string_pretty(reg.get("Shadow").unwrap()).unwrap()
    );
}

#[test]
fn enum_schema_shape_is_exact() {
    let mut reg = SchemaRegistry::new();
    assert_eq!(Weather::json_schema(&mut reg), json!({"$ref": "#/$defs/Weather"}));
    let expected = json!({
        "title": "Weather",
        "description": "Weather state.",
        "type": "string",
        "enum": ["clear", "rain"],
        "x-enum-descriptions": {"clear": "No precipitation."}
    });
    assert!(reg.get("Weather").unwrap().is_identical(&expected));
}

#[test]
fn nested_properties_reference_definitions_with_annotations() {
    let doc = schema_for::<Scene>();
    assert_eq!(doc.get("$schema"), Some(&json!("https://json-schema.org/draft/2020-12/schema")));
    assert_eq!(doc.get("$ref"), Some(&json!("#/$defs/Scene")));
    let defs = doc.get("$defs").and_then(Value::as_object).unwrap();
    assert_eq!(defs.keys().collect::<Vec<_>>(), ["Scene", "Shadow", "Weather"]);
    let p = |name: &str| doc.pointer(&format!("/$defs/Scene/properties/{name}")).unwrap().clone();
    assert_eq!(p("shadow"), json!({"$ref": "#/$defs/Shadow", "default": {"res": 2048, "soft": false}}));
    assert_eq!(p("cascades"), json!({"type": "array", "items": {"$ref": "#/$defs/Shadow"}, "default": []}));
    assert_eq!(p("weather"), json!({"$ref": "#/$defs/Weather", "default": "rain"}));
    assert_eq!(
        p("fog"),
        json!({"anyOf": [
        {"type": "number", "exclusiveMinimum": -vx_reflect::F32_OVERFLOW, "exclusiveMaximum": vx_reflect::F32_OVERFLOW},
        {"type": "null"}
    ], "default": null})
    );
    assert_eq!(
        p("temps"),
        json!({"type": "object", "additionalProperties": {"type": "number"}, "x-unit": "K", "default": {}})
    );
    assert_eq!(p("sun").get("description"), Some(&json!("Sun direction.")));
    assert_eq!(p("sun").get("minItems"), Some(&json!(2)));
    assert_eq!(p("rot").get("default"), Some(&json!([0.0, 0.0, 0.0, 1.0])));
    assert_eq!(p("extra"), json!({"default": null}));
    assert_eq!(
        p("counts").get("items"),
        Some(&json!({"type": "integer", "minimum": 0, "maximum": u64::MAX}))
    );
    assert_eq!(p("cell").pointer("/items/minimum"), Some(&json!(i32::MIN)));
    // Open records omit additionalProperties.
    let open = schema_for::<OpenThing>();
    assert!(open.pointer("/$defs/OpenThing/additionalProperties").is_none());
    // Output is deterministic.
    assert_eq!(vx_json::to_string(&schema_for::<Scene>()).unwrap(), vx_json::to_string(&doc).unwrap());
}

record! {
    pub struct Tree {
        pub kids: Vec<Tree>,
        pub alt: Option<Box<Tree>>,
    }
}

#[test]
fn recursive_types_reference_themselves() {
    let doc = schema_for::<Tree>();
    assert_eq!(doc.pointer("/$defs/Tree/properties/kids/items"), Some(&json!({"$ref": "#/$defs/Tree"})));
    assert_eq!(doc.pointer("/$defs/Tree/properties/alt/anyOf/0"), Some(&json!({"$ref": "#/$defs/Tree"})));
    let v = json!({"kids": [{"kids": [{}]}], "alt": {"kids": []}});
    validate(&doc, &doc, &v, "").unwrap();
    assert!(validate(&doc, &doc, &json!({"kids": [{"x": 1}]}), "").is_err());
}

mod other {
    vx_reflect::record! { pub struct Shadow { pub x: u8 } }
}

#[test]
#[should_panic(expected = "schema name `Shadow` is used by two different types")]
fn distinct_types_with_the_same_name_are_detected() {
    let mut reg = SchemaRegistry::new();
    reg.schema_of::<Shadow>();
    reg.schema_of::<other::Shadow>();
}

#[test]
fn registry_document_collects_everything() {
    let mut reg = SchemaRegistry::new();
    reg.schema_of::<Scene>();
    reg.schema_of::<Tree>();
    assert_eq!(reg.names().collect::<Vec<_>>(), ["Scene", "Shadow", "Tree", "Weather"]);
    let doc = reg.document();
    assert_eq!(doc.pointer("/$defs/Tree/title"), Some(&json!("Tree")));
    assert_eq!(reg.len(), 4);
}

fn random_scene(rng: &mut Rng) -> Scene {
    Scene {
        sun: Vec2::new(rng.f32(), rng.f32()),
        shadow: Shadow { res: rng.next_u64() as u16, soft: rng.chance(1, 2) },
        cascades: (0..rng.below(3)).map(|_| Shadow { res: rng.next_u64() as u16, soft: true }).collect(),
        weather: Weather::VARIANTS[rng.below(2) as usize],
        fog: if rng.chance(1, 2) { Some(rng.f32()) } else { None },
        temps: (0..rng.below(3)).map(|_| (rng.string(), rng.f32() as f64)).collect(),
        cell: IVec3::new(rng.next_u64() as i32, 0, -1),
        rot: Quat::from_xyzw(rng.f32(), 0.0, 0.0, 1.0),
        extra: json!([rng.below(5)]),
        counts: [rng.next_u64(), rng.below(3)],
        big: rng.next_u64() as i128 * 3,
    }
}

/// Replace one random node of `v` with a random JSON value (often of the wrong type).
fn corrupt(rng: &mut Rng, v: &mut Value) {
    let replacements = [
        json!(null),
        json!(true),
        json!(-1),
        json!(0.5),
        json!(1e300),
        json!(70000),
        json!("rain"),
        json!("snow"),
        json!([]),
        json!([1.0, 2.0]),
        json!([1.0, 2.0, 3.0]),
        json!({}),
        json!({"res": 1}),
        json!({"bogus": 1}),
        json!(u64::MAX),
        json!(-129),
        json!(3.4e39),
        json!("12"),
        json!(2147483648i64),
    ];
    // Choose a random path, then walk it mutably.
    let mut path = Vec::new();
    let mut probe: &Value = v;
    loop {
        let len = match probe {
            Value::Object(m) => m.len(),
            Value::Array(a) => a.len(),
            _ => 0,
        };
        if len == 0 || !rng.chance(2, 3) {
            break;
        }
        let i = rng.below(len as u64) as usize;
        path.push(i);
        probe = match probe {
            Value::Object(m) => m.get_index(i).unwrap().1,
            Value::Array(a) => &a[i],
            _ => unreachable!(),
        };
    }
    let mut node = v;
    for i in path {
        node = match node {
            Value::Object(m) => m.iter_mut().nth(i).unwrap().1,
            Value::Array(a) => &mut a[i],
            _ => unreachable!(),
        };
    }
    match (rng.below(3), &mut *node) {
        (0, Value::Object(m)) => {
            m.insert("unexpected", json!(1));
        }
        (1, Value::Object(m)) if !m.is_empty() => {
            let key = m.get_index(0).map(|(k, _)| k.to_string()).unwrap();
            m.remove(&key);
        }
        _ => *node = replacements[rng.below(replacements.len() as u64) as usize].clone(),
    }
}

#[test]
fn schema_and_from_json_agree() {
    let doc = schema_for::<Scene>();
    let mut rng = Rng(202_012);
    let (mut accepted, mut rejected) = (0, 0);
    for _ in 0..5000 {
        let scene = random_scene(&mut rng);
        let mut v = scene.to_json();
        validate(&doc, &doc, &v, "").unwrap_or_else(|e| panic!("valid instance rejected: {e}"));
        for _ in 0..1 + rng.below(2) {
            corrupt(&mut rng, &mut v);
        }
        let by_schema = validate(&doc, &doc, &v, "");
        let by_reflect = Scene::from_json(&v);
        assert_eq!(
            by_schema.is_ok(),
            by_reflect.is_ok(),
            "disagreement on {}\nschema: {by_schema:?}\nfrom_json: {:?}",
            vx_json::to_string(&v).unwrap(),
            by_reflect.err().map(|e| e.to_string())
        );
        if by_schema.is_ok() { accepted += 1 } else { rejected += 1 }
    }
    assert!(accepted > 500 && rejected > 500, "accepted {accepted}, rejected {rejected}");
}
