//! Test helpers: a deterministic PRNG and a minimal JSON Schema 2020-12 validator covering
//! exactly the keywords vx-reflect emits (it panics on anything else, so a new keyword cannot
//! be silently ignored).
#![allow(dead_code)]

use std::cmp::Ordering;
use vx_reflect::{Number, Value};

pub struct Rng(pub u64);

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }
    pub fn chance(&mut self, num: u64, den: u64) -> bool {
        self.below(den) < num
    }
    pub fn f32(&mut self) -> f32 {
        match self.below(3) {
            0 => (self.below(2001) as f32 - 1000.0) / 8.0,
            _ => loop {
                let x = f32::from_bits(self.next_u64() as u32);
                if x.is_finite() {
                    break x;
                }
            },
        }
    }
    pub fn string(&mut self) -> String {
        const POOL: &[char] = &['a', 'Z', '0', ' ', '.', '"', '\\', '\n', 'é', '😀', '~', '/'];
        (0..self.below(6)).map(|_| POOL[self.below(POOL.len() as u64) as usize]).collect()
    }
}

/// Exact numeric comparison between JSON numbers (integers and floats).
fn cmp_numbers(a: &Number, b: &Number) -> Ordering {
    fn exact(n: &Number) -> Option<i128> {
        if let Some(i) = n.as_i128() {
            return Some(i);
        }
        let x = n.as_f64();
        if x.fract() == 0.0 && x.abs() < 1.7e38 { Some(x as i128) } else { None }
    }
    match (exact(a), exact(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        _ => a.as_f64().partial_cmp(&b.as_f64()).unwrap_or(Ordering::Equal),
    }
}

fn is_integer(n: &Number) -> bool {
    n.is_integer() || n.as_f64().fract() == 0.0
}

fn type_matches(t: &str, v: &Value) -> bool {
    match (t, v) {
        ("null", Value::Null) | ("boolean", Value::Bool(_)) | ("string", Value::String(_)) => true,
        ("array", Value::Array(_)) | ("object", Value::Object(_)) | ("number", Value::Number(_)) => true,
        ("integer", Value::Number(n)) => is_integer(n),
        _ => false,
    }
}

/// Only the two patterns vx-reflect emits are supported.
fn pattern_matches(pattern: &str, s: &str) -> bool {
    let digits = match pattern {
        "^-?(0|[1-9][0-9]*)$" => s.strip_prefix('-').unwrap_or(s),
        "^(0|[1-9][0-9]*)$" => s,
        other => panic!("validator: unsupported pattern {other}"),
    };
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'))
}

/// Validate `v` against `schema` (with `root` holding `$defs`). Returns the first failure.
pub fn validate(root: &Value, schema: &Value, v: &Value, at: &str) -> Result<(), String> {
    let m = match schema {
        Value::Bool(true) => return Ok(()),
        Value::Bool(false) => return Err(format!("{at}: false schema")),
        Value::Object(m) => m,
        other => panic!("validator: schema is not an object: {other:?}"),
    };
    for (k, s) in m.iter() {
        match k {
            "$schema" | "$defs" | "title" | "description" | "default" | "x-unit" | "x-enum-descriptions" => {}
            "$ref" => {
                let target = s.as_str().unwrap().strip_prefix('#').unwrap();
                let def = root.pointer(target).unwrap_or_else(|| panic!("validator: dangling $ref {target}"));
                validate(root, def, v, at)?;
            }
            "type" => {
                let ok = match s {
                    Value::String(t) => type_matches(t, v),
                    Value::Array(ts) => ts.iter().any(|t| type_matches(t.as_str().unwrap(), v)),
                    _ => panic!("validator: bad type keyword"),
                };
                if !ok {
                    return Err(format!("{at}: type {s:?} does not match {}", v.type_name()));
                }
            }
            "minimum" | "maximum" | "exclusiveMinimum" | "exclusiveMaximum" => {
                if let Value::Number(n) = v {
                    let bound = s.as_number().unwrap();
                    let ord = cmp_numbers(n, bound);
                    let bad = match k {
                        "minimum" => ord == Ordering::Less,
                        "maximum" => ord == Ordering::Greater,
                        "exclusiveMinimum" => ord != Ordering::Greater,
                        _ => ord != Ordering::Less,
                    };
                    if bad {
                        return Err(format!("{at}: {n:?} violates {k} {bound:?}"));
                    }
                }
            }
            "pattern" => {
                if let Value::String(text) = v
                    && !pattern_matches(s.as_str().unwrap(), text)
                {
                    return Err(format!("{at}: {text:?} does not match pattern"));
                }
            }
            "enum" => {
                if !s.as_array().unwrap().iter().any(|e| e == v) {
                    return Err(format!("{at}: {v:?} not in enum"));
                }
            }
            "anyOf" => {
                if !s.as_array().unwrap().iter().any(|sub| validate(root, sub, v, at).is_ok()) {
                    return Err(format!("{at}: no anyOf branch matches"));
                }
            }
            "allOf" => {
                for sub in s.as_array().unwrap() {
                    validate(root, sub, v, at)?;
                }
            }
            "items" => {
                if let Value::Array(items) = v {
                    for (i, item) in items.iter().enumerate() {
                        validate(root, s, item, &format!("{at}/{i}"))?;
                    }
                }
            }
            "minItems" | "maxItems" => {
                if let Value::Array(items) = v {
                    let n = s.as_u64().unwrap() as usize;
                    if (k == "minItems" && items.len() < n) || (k == "maxItems" && items.len() > n) {
                        return Err(format!("{at}: {k} {n} violated by length {}", items.len()));
                    }
                }
            }
            "properties" => {
                if let Value::Object(obj) = v {
                    for (name, sub) in s.as_object().unwrap().iter() {
                        if let Some(item) = obj.get(name) {
                            validate(root, sub, item, &format!("{at}/{name}"))?;
                        }
                    }
                }
            }
            "additionalProperties" => {
                if let Value::Object(obj) = v {
                    let props = m.get("properties").and_then(Value::as_object);
                    for (name, item) in obj.iter() {
                        if props.is_some_and(|p| p.contains_key(name)) {
                            continue;
                        }
                        validate(root, s, item, &format!("{at}/{name}"))?;
                    }
                }
            }
            other => panic!("validator: unsupported keyword {other}"),
        }
    }
    Ok(())
}
