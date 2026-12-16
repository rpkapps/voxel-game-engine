//! Examples from RFC 8259 (JSON) section 13 and RFC 6901 (JSON Pointer) section 5.

use vx_json::{Value, json, parse, pointer, to_string, to_string_pretty};

const RFC8259_OBJECT: &str = r#"{
        "Image": {
            "Width":  800,
            "Height": 600,
            "Title":  "View from 15th Floor",
            "Thumbnail": {
                "Url":    "http://www.example.com/image/481989943",
                "Height": 125,
                "Width":  100
            },
            "Animated" : false,
            "IDs": [116, 943, 234, 38793]
          }
      }"#;

const RFC8259_ARRAY: &str = r#"[
        {
           "precision": "zip",
           "Latitude":  37.7668,
           "Longitude": -122.3959,
           "Address":   "",
           "City":      "SAN FRANCISCO",
           "State":     "CA",
           "Zip":       "94107",
           "Country":   "US"
        },
        {
           "precision": "zip",
           "Latitude":  37.371991,
           "Longitude": -122.026020,
           "Address":   "",
           "City":      "SUNNYVALE",
           "State":     "CA",
           "Zip":       "94085",
           "Country":   "US"
        }
      ]"#;

#[test]
fn rfc8259_object_example() {
    let v = parse(RFC8259_OBJECT).unwrap();
    let image = v.get("Image").unwrap();
    assert_eq!(image.get("Width"), Some(&Value::from(800)));
    assert_eq!(image.get("Title").and_then(Value::as_str), Some("View from 15th Floor"));
    assert_eq!(
        v.pointer("/Image/Thumbnail/Url").and_then(Value::as_str),
        Some("http://www.example.com/image/481989943")
    );
    assert_eq!(v.pointer("/Image/IDs/3"), Some(&Value::from(38793)));
    assert_eq!(v.pointer("/Image/Animated"), Some(&Value::Bool(false)));
    let keys: Vec<&str> = image.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["Width", "Height", "Title", "Thumbnail", "Animated", "IDs"]);
    assert_eq!(
        to_string(&v).unwrap(),
        r#"{"Image":{"Width":800,"Height":600,"Title":"View from 15th Floor","Thumbnail":{"Url":"http://www.example.com/image/481989943","Height":125,"Width":100},"Animated":false,"IDs":[116,943,234,38793]}}"#
    );
}

#[test]
fn rfc8259_array_example() {
    let v = parse(RFC8259_ARRAY).unwrap();
    assert_eq!(v.pointer("/0/Latitude"), Some(&Value::from(37.7668)));
    assert_eq!(v.pointer("/1/Longitude"), Some(&Value::from(-122.02602)));
    assert_eq!(v.pointer("/1/City").and_then(Value::as_str), Some("SUNNYVALE"));
    // -122.026020 is written back in shortest form.
    assert!(to_string(&v).unwrap().contains("\"Longitude\":-122.02602,"));
    let pretty = to_string_pretty(&v).unwrap();
    assert!(pretty.starts_with("[\n  {\n    \"precision\": \"zip\",\n    \"Latitude\": 37.7668,"));
    assert!(parse(&pretty).unwrap().is_identical(&v));
}

#[test]
fn rfc8259_scalar_texts() {
    assert_eq!(parse("\"Hello world!\""), Ok(Value::from("Hello world!")));
    assert_eq!(parse("42"), Ok(Value::from(42)));
    assert_eq!(parse("true"), Ok(Value::Bool(true)));
}

#[test]
fn rfc6901_examples() {
    let doc = parse(
        r#"{
          "foo": ["bar", "baz"],
          "": 0,
          "a/b": 1,
          "c%d": 2,
          "e^f": 3,
          "g|h": 4,
          "i\\j": 5,
          "k\"l": 6,
          " ": 7,
          "m~n": 8
        }"#,
    )
    .unwrap();
    assert_eq!(pointer::get(&doc, "").unwrap(), &doc);
    assert_eq!(pointer::get(&doc, "/foo").unwrap(), &json!(["bar", "baz"]));
    let cases = [
        ("/foo/0", json!("bar")),
        ("/", json!(0)),
        ("/a~1b", json!(1)),
        ("/c%d", json!(2)),
        ("/e^f", json!(3)),
        ("/g|h", json!(4)),
        ("/i\\j", json!(5)),
        ("/k\"l", json!(6)),
        ("/ ", json!(7)),
        ("/m~0n", json!(8)),
    ];
    for (ptr, expected) in cases {
        assert_eq!(pointer::get(&doc, ptr).unwrap(), &expected, "{ptr}");
    }
}
