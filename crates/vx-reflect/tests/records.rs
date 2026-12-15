//! record! and enum_str!: defaults, strict parsing, error paths, path access.

mod common;

use common::Rng;
use glam::Vec3;
use std::collections::BTreeMap;
use vx_json::{parse, to_string};
use vx_reflect::{Reflect, ReflectErrorKind, Value, enum_str, json, record};

enum_str! {
    /// Material class.
    pub enum Material {
        /// Rock.
        Stone = "stone",
        Wood = "wood",
        Glass,
    }
}

record! {
    /// Inner settings.
    #[derive(Copy)]
    pub struct Inner {
        /// Resolution.
        pub res: u32 = 1024,
        /// Depth bias.
        #[unit = "m"]
        pub bias: f32 = 0.05
    }
}

record! {
    /// Outer config.
    pub struct Outer {
        /// Name of the thing.
        pub name: String = "default".to_string(),
        pub inner: Inner = Inner { res: 2048, bias: 0.1 },
        /// Velocity.
        #[unit = "m/s"]
        pub vel: Vec3 = Vec3::ZERO,
        pub list: Vec<Inner>,
        pub opt: Option<Inner>,
        pub map: BTreeMap<String, Inner>,
        pub mat: Material,
        pub arr: [u8; 3] = [1, 2, 3],
        pub r#type: u8 = 7,
        #[allow(dead_code)]
        count: i64 = -1,
        pub any: Value,
    }
}

record! {
    /// Ignores unknown fields.
    #[open]
    pub struct Loose {
        pub a: i32 = 1,
    }
}

record! {
    pub struct Empty {}
}

record! {
    #[derive(Copy, Eq, Hash)]
    struct Unitless { a: u8, b: bool }
}

impl Outer {
    fn count(&self) -> i64 {
        self.count
    }
}

fn random_inner(rng: &mut Rng) -> Inner {
    Inner { res: rng.next_u64() as u32, bias: rng.f32() }
}

fn random_outer(rng: &mut Rng) -> Outer {
    let mut o = Outer {
        name: rng.string(),
        inner: random_inner(rng),
        vel: Vec3::new(rng.f32(), rng.f32(), rng.f32()),
        list: (0..rng.below(4)).map(|_| random_inner(rng)).collect(),
        opt: if rng.chance(1, 2) { Some(random_inner(rng)) } else { None },
        map: (0..rng.below(4)).map(|_| (rng.string(), random_inner(rng))).collect(),
        mat: Material::VARIANTS[rng.below(3) as usize],
        arr: [rng.next_u64() as u8, rng.next_u64() as u8, rng.next_u64() as u8],
        r#type: rng.next_u64() as u8,
        any: json!({"k": [rng.below(100), rng.string()]}),
        ..Outer::default()
    };
    o.count = rng.next_u64() as i64;
    o
}

#[test]
fn defaults_are_the_declared_expressions() {
    let o = Outer::default();
    assert_eq!(o.name, "default");
    assert_eq!(o.inner, Inner { res: 2048, bias: 0.1 });
    assert_eq!((o.vel, o.list.len(), o.opt, o.map.len()), (Vec3::ZERO, 0, None, 0));
    assert_eq!(
        (o.mat, o.arr, o.r#type, o.count(), o.any.clone()),
        (Material::Stone, [1, 2, 3], 7, -1, Value::Null)
    );
    assert_eq!(Inner::default(), Inner { res: 1024, bias: 0.05 });
    assert_eq!(
        Outer::FIELD_NAMES,
        ["name", "inner", "vel", "list", "opt", "map", "mat", "arr", "type", "count", "any"]
    );
    const { assert!(!Outer::OPEN && Loose::OPEN) };
    // Missing fields everywhere: the result is the default.
    assert_eq!(Outer::from_json(&json!({})).unwrap(), Outer::default());
    assert_eq!(Empty::from_json(&json!({})).unwrap(), Empty {});
    assert_eq!(Empty {}.to_json(), json!({}));
}

#[test]
fn random_records_round_trip_through_text() {
    let mut rng = Rng(77);
    for _ in 0..2000 {
        let o = random_outer(&mut rng);
        let text = to_string(&o.to_json()).unwrap();
        let back = Outer::from_json(&parse(&text).unwrap()).unwrap_or_else(|e| panic!("{e}\n{text}"));
        // PartialEq on f32 fields is IEEE; compare bit patterns through the JSON text as well.
        assert_eq!(back, o, "{text}");
        assert_eq!(to_string(&back.to_json()).unwrap(), text);
    }
}

#[test]
fn json_layout_follows_declaration_order() {
    let text = to_string(&Outer::default().to_json()).unwrap();
    assert_eq!(
        text,
        r#"{"name":"default","inner":{"res":2048,"bias":0.1},"vel":[0.0,0.0,0.0],"list":[],"opt":null,"map":{},"mat":"stone","arr":[1,2,3],"type":7,"count":-1,"any":null}"#
    );
}

#[test]
fn partial_nested_records_use_their_own_defaults() {
    let o = Outer::from_json(&json!({"inner": {"res": 5}})).unwrap();
    // `bias` comes from Inner's declaration (0.05), not from Outer's default for `inner` (0.1).
    assert_eq!(o.inner, Inner { res: 5, bias: 0.05 });
    let o = Outer::from_json(&json!({"list": [{}, {"bias": 1.5}]})).unwrap();
    assert_eq!(o.list, vec![Inner::default(), Inner { res: 1024, bias: 1.5 }]);
}

#[test]
fn unknown_fields_are_errors_with_paths() {
    let cases = [
        (json!({"nmae": "x"}), "nmae"),
        (json!({"inner": {"rez": 1}}), "inner.rez"),
        (json!({"list": [{}, {"x": 1}]}), "list.1.x"),
        (json!({"map": {"k.1": {"bad": 1}}}), "map.k.1.bad"),
        (json!({"opt": {"zz": 1}}), "opt.zz"),
    ];
    for (doc, path) in cases {
        let e = Outer::from_json(&doc).unwrap_err();
        assert!(matches!(e.kind(), ReflectErrorKind::UnknownField { .. }), "{e}");
        assert_eq!(e.path(), path);
    }
    let e = Outer::from_json(&json!({"inner": {"rez": 1}})).unwrap_err();
    assert_eq!(e.to_string(), "at `inner.rez`: unknown field (expected one of: res, bias)");
    let e = Outer::from_json(&json!({"map": {"k.1": {"bad": 1}}})).unwrap_err();
    assert_eq!(e.pointer(), "/map/k.1/bad");
    // The first unknown field in document order is reported.
    let e = Inner::from_json(&json!({"res": 1, "b": 0, "a": 0})).unwrap_err();
    assert_eq!(e.path(), "b");
    // Open records ignore unknown fields.
    assert_eq!(Loose::from_json(&json!({"a": 5, "zzz": [1]})).unwrap(), Loose { a: 5 });
    assert_eq!(Loose::from_json(&json!({"a": "x"})).unwrap_err().path(), "a");
}

#[test]
fn type_errors_carry_paths_and_messages() {
    let cases: &[(Value, &str)] = &[
        (json!([]), "at root: expected object, found array"),
        (json!({"vel": [1, 2, "a"]}), "at `vel.2`: expected number, found string"),
        (
            json!({"mat": "metal"}),
            "at `mat`: unknown variant \"metal\" (expected one of: stone, wood, Glass)",
        ),
        (json!({"mat": 3}), "at `mat`: expected string, found number"),
        (json!({"arr": [1, 2]}), "at `arr`: expected 3 elements, found 2"),
        (json!({"count": 1.5}), "at `count`: expected an integer, found a number with a fractional part"),
        (json!({"type": 256}), "at `type`: value 256 is out of range for u8"),
        (json!({"list": [{"res": -1}]}), "at `list.0.res`: value -1 is out of range for u32"),
        (json!({"name": null}), "at `name`: expected string, found null"),
        (json!({"inner": {"bias": f64::NAN}}), "at `inner.bias`: NaN and infinite numbers are not allowed"),
    ];
    for (doc, message) in cases {
        assert_eq!(Outer::from_json(doc).unwrap_err().to_string(), *message);
    }
}

#[test]
fn enum_str_behaviour() {
    assert_eq!(Material::default(), Material::Stone);
    assert_eq!(Material::NAMES, ["stone", "wood", "Glass"]);
    assert_eq!(Material::VARIANTS, [Material::Stone, Material::Wood, Material::Glass]);
    assert_eq!(Material::Glass.as_str(), "Glass");
    assert_eq!(Material::Wood.to_string(), "wood");
    assert_eq!(Material::from_name("wood"), Some(Material::Wood));
    assert_eq!(Material::from_name("Wood"), None);
    for m in Material::VARIANTS {
        assert_eq!(Material::from_json(&m.to_json()).unwrap(), *m);
    }
    assert_eq!(Material::Stone.get_path("").unwrap(), json!("stone"));
    assert_eq!(Material::Stone.get_path("x").unwrap_err().kind(), &ReflectErrorKind::NotAContainer);
}

#[test]
fn get_path_reads_nested_values() {
    let o = Outer {
        list: vec![Inner { res: 1, bias: 0.5 }, Inner { res: 2, bias: 0.25 }],
        map: [("a.b".into(), Inner { res: 9, bias: 1.0 }), ("k".into(), Inner { res: 8, bias: 2.0 })].into(),
        vel: Vec3::new(1.0, 2.0, 3.0),
        opt: Some(Inner { res: 3, bias: 0.0 }),
        any: json!({"deep": [10, 20]}),
        ..Outer::default()
    };
    let cases = [
        ("", o.to_json()),
        ("name", json!("default")),
        ("inner", json!({"res": 2048, "bias": 0.1})),
        ("inner.res", json!(2048)),
        ("list.1.bias", json!(0.25)),
        ("map.k.res", json!(8)),
        ("vel.y", json!(2.0)),
        ("vel.2", json!(3.0)),
        ("opt.res", json!(3)),
        ("arr.2", json!(3)),
        ("type", json!(7)),
        ("any.deep.1", json!(20)),
        ("mat", json!("stone")),
    ];
    for (path, expected) in cases {
        assert_eq!(o.get_path(path).unwrap(), expected, "{path}");
    }
    assert_eq!(o.get_pointer("/map/a.b/res").unwrap(), json!(9));
    assert_eq!(o.get_pointer("").unwrap(), o.to_json());
}

#[test]
fn path_errors_name_the_failing_segment() {
    let mut o = Outer::default();
    o.list.push(Inner::default());
    let cases: &[(&str, &str, ReflectErrorKind)] = &[
        ("nope", "nope", ReflectErrorKind::UnknownField { expected: Outer::FIELD_NAMES }),
        ("inner.nope", "inner.nope", ReflectErrorKind::UnknownField { expected: Inner::FIELD_NAMES }),
        ("list.5", "list.5", ReflectErrorKind::IndexOutOfRange { index: 5, len: 1 }),
        ("list.01", "list.01", ReflectErrorKind::InvalidIndex),
        ("list.-1", "list.-1", ReflectErrorKind::InvalidIndex),
        ("name.x", "name.x", ReflectErrorKind::NotAContainer),
        ("opt.res", "opt", ReflectErrorKind::ThroughNone),
        ("map.missing.res", "map.missing", ReflectErrorKind::MissingKey),
        ("vel.q", "vel.q", ReflectErrorKind::UnknownField { expected: &["x", "y", "z"] }),
        ("vel.3", "vel.3", ReflectErrorKind::IndexOutOfRange { index: 3, len: 3 }),
        ("inner..res", "inner", ReflectErrorKind::EmptySegment),
        ("inner.res.", "inner.res", ReflectErrorKind::EmptySegment),
    ];
    for (path, at, kind) in cases {
        let e = o.get_path(path).unwrap_err();
        assert_eq!((e.path().as_str(), e.kind()), (*at, kind), "{path}");
        let mut copy = o.clone();
        let e = copy.set_path(path, &json!(1)).unwrap_err();
        assert_eq!((e.path().as_str(), e.kind()), (*at, kind), "set {path}");
        assert_eq!(copy, o);
    }
    assert_eq!(o.get_pointer("inner").unwrap_err().kind(), &ReflectErrorKind::InvalidPointer);
}

#[test]
fn set_path_writes_and_is_atomic() {
    let mut o = Outer::default();
    o.set_path("inner.res", &json!(7)).unwrap();
    o.set_path("vel.z", &json!(-1.5)).unwrap();
    o.set_path("vel.0", &json!(2)).unwrap();
    o.set_path("list", &json!([{"res": 1}])).unwrap();
    o.set_path("list.0.bias", &json!(0.75)).unwrap();
    o.set_path("map.new", &json!({"res": 4})).unwrap();
    o.set_path("map.new.bias", &json!(3.0)).unwrap();
    o.set_path("opt", &json!({"res": 6})).unwrap();
    o.set_path("opt.bias", &json!(0.5)).unwrap();
    o.set_path("arr.1", &json!(200)).unwrap();
    o.set_path("type", &json!(0)).unwrap();
    o.set_path("mat", &json!("wood")).unwrap();
    o.set_path("any", &json!({"x": []})).unwrap();
    o.set_path("any.x", &json!([1])).unwrap();
    o.set_pointer("/map/a.b", &json!({})).unwrap();
    assert_eq!(o.inner.res, 7);
    assert_eq!(o.vel, Vec3::new(2.0, 0.0, -1.5));
    assert_eq!(o.list, vec![Inner { res: 1, bias: 0.75 }]);
    assert_eq!(o.map["new"], Inner { res: 4, bias: 3.0 });
    assert_eq!(o.map["a.b"], Inner::default());
    assert_eq!(o.opt, Some(Inner { res: 6, bias: 0.5 }));
    assert_eq!((o.arr, o.r#type, o.mat), ([1, 200, 3], 0, Material::Wood));
    assert_eq!(o.any, json!({"x": [1]}));

    // Failed writes leave the value untouched, and report the path.
    let before = o.clone();
    for (path, value, at) in [
        ("inner", json!({"res": "bad"}), "inner.res"),
        ("inner.res", json!(-1), "inner.res"),
        ("list", json!([{}, {"bias": "x"}]), "list.1.bias"),
        ("vel", json!([1, 2]), "vel"),
        ("mat", json!("metal"), "mat"),
        ("", json!({"name": 1}), "name"),
        ("opt", json!({"q": 1}), "opt.q"),
    ] {
        let e = o.set_path(path, &value).unwrap_err();
        assert_eq!(e.path(), at, "{path}: {e}");
        assert_eq!(o, before);
    }
    // Replacing the whole value.
    o.set_path("", &json!({"name": "fresh"})).unwrap();
    assert_eq!(o, Outer { name: "fresh".into(), ..Outer::default() });
}

#[test]
fn passthrough_attributes_and_local_declarations() {
    record! {
        /// Declared inside a function.
        struct Local { x: u8 = 3 }
    }
    enum_str! { enum LocalEnum { A, B = "bee" } }
    assert_eq!(Local::default().x, 3);
    assert_eq!(LocalEnum::B.to_json(), json!("bee"));
    let u = Unitless { a: 1, b: true };
    let copy = u; // Copy
    let mut set = std::collections::HashSet::new();
    set.insert(copy); // Eq + Hash
    assert!(set.contains(&u));
    assert_eq!(Unitless::from_json(&json!({"b": true})).unwrap(), Unitless { a: 0, b: true });
}

record! {
    /// A tree node (recursive through Vec and Box).
    pub struct Node {
        pub value: i32,
        pub children: Vec<Node>,
        pub next: Option<Box<Node>>,
    }
}

#[test]
fn recursive_records() {
    let n = Node::from_json(&json!({
        "value": 1,
        "children": [{"value": 2}, {"value": 3, "children": [{"value": 4}]}],
        "next": {"value": 5}
    }))
    .unwrap();
    assert_eq!(n.get_path("children.1.children.0.value").unwrap(), json!(4));
    assert_eq!(n.get_path("next.value").unwrap(), json!(5));
    let e = Node::from_json(&json!({"children": [{"children": [{"value": "x"}]}]})).unwrap_err();
    assert_eq!(e.path(), "children.0.children.0.value");
    assert_eq!(Node::from_json(&n.to_json()).unwrap(), n);
}
