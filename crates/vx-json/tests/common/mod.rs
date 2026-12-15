//! Shared test helpers: a small deterministic PRNG and a random JSON value generator.
#![allow(dead_code)]

use vx_json::{Map, Value};

/// SplitMix64: tiny, deterministic, good enough for test-case generation.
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
}

/// Characters that exercise every escaping path.
const CHAR_POOL: &[char] = &[
    'a',
    'b',
    'z',
    'A',
    '0',
    '9',
    ' ',
    '"',
    '\\',
    '/',
    '\n',
    '\r',
    '\t',
    '\u{8}',
    '\u{c}',
    '\u{0}',
    '\u{1}',
    '\u{1f}',
    '\u{7f}',
    '\u{80}',
    'é',
    'ß',
    'π',
    '\u{2028}',
    '\u{2029}',
    '\u{feff}',
    '€',
    '\u{fffe}',
    '\u{ffff}',
    '\u{d7ff}',
    '\u{e000}',
    '😀',
    '𝄞',
    '\u{10ffff}',
    '\u{10000}',
    '{',
    '}',
    '[',
    ']',
    ',',
    ':',
    '~',
];

pub fn random_string(rng: &mut Rng) -> String {
    let len = match rng.below(10) {
        0 => 0,
        1..=7 => 1 + rng.below(8),
        _ => 8 + rng.below(40),
    };
    (0..len)
        .map(|_| {
            if rng.chance(1, 8) {
                // Any Unicode scalar value.
                loop {
                    if let Some(c) = char::from_u32(rng.below(0x11_0000) as u32) {
                        break c;
                    }
                }
            } else {
                CHAR_POOL[rng.below(CHAR_POOL.len() as u64) as usize]
            }
        })
        .collect()
}

pub fn random_integer(rng: &mut Rng) -> Value {
    match rng.below(8) {
        0 => Value::from(rng.below(10) as i64 - 5),
        1 => Value::from(rng.next_u64() as i64),
        2 => Value::from(rng.next_u64()),
        3 => Value::from(i64::MIN),
        4 => Value::from(i64::MAX),
        5 => Value::from(u64::MAX),
        6 => Value::from((i64::MAX as u64) + 1 + rng.below(1000)),
        _ => Value::from(rng.below(1_000_000) as i64),
    }
}

pub fn random_float(rng: &mut Rng) -> f64 {
    const SPECIAL: &[f64] = &[
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.1,
        0.5,
        3.0,
        1e20,
        1e21,
        f64::from_bits(1e21f64.to_bits() - 1),
        1e-7,
        f64::from_bits(1e-7f64.to_bits() - 1),
        1e-6,
        5e-324,
        -5e-324,
        2.2250738585072014e-308,
        f64::MAX,
        f64::MIN,
        f64::EPSILON,
        9007199254740992.0,
        18446744073709551616.0,
        123456789.125,
        0.30000000000000004,
        1.7976931348623157e308,
        // Largest subnormal; 2^53 + 2 (the next f64 above 2^53).
        f64::from_bits(0x000F_FFFF_FFFF_FFFF),
        9007199254740994.0,
    ];
    match rng.below(4) {
        0 => SPECIAL[rng.below(SPECIAL.len() as u64) as usize],
        1 => {
            // A "nice" decimal like 12.375 or -0.001.
            let mantissa = rng.below(2_000_001) as f64 - 1_000_000.0;
            let scale = 10f64.powi(rng.below(12) as i32 - 6);
            mantissa * scale
        }
        _ => loop {
            let f = f64::from_bits(rng.next_u64());
            if f.is_finite() {
                break f;
            }
        },
    }
}

/// A random value; `floats` controls whether float numbers may appear.
pub fn random_value(rng: &mut Rng, depth: u32, floats: bool) -> Value {
    let kinds = if depth == 0 { 5 } else { 7 };
    match rng.below(kinds) {
        0 => Value::Null,
        1 => Value::Bool(rng.chance(1, 2)),
        2 => {
            if floats && rng.chance(1, 2) {
                Value::from(random_float(rng))
            } else {
                random_integer(rng)
            }
        }
        3 | 4 => Value::String(random_string(rng)),
        5 => {
            let n = rng.below(6);
            Value::Array((0..n).map(|_| random_value(rng, depth - 1, floats)).collect())
        }
        _ => {
            let n = if rng.chance(1, 6) { 9 + rng.below(20) } else { rng.below(6) };
            let mut m = Map::new();
            for _ in 0..n {
                let key = if rng.chance(1, 4) { format!("k{}", rng.below(30)) } else { random_string(rng) };
                m.insert(key, random_value(rng, depth - 1, floats));
            }
            Value::Object(m)
        }
    }
}

/// Recursively sorted copy (what a canonical write/parse round trip must produce).
pub fn sorted(v: &Value) -> Value {
    let mut v = v.clone();
    v.sort_keys_recursive();
    v
}
