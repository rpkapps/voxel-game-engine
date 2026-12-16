//! Property tests: random documents survive write -> parse unchanged, and the parser never
//! panics on mutated input.

mod common;

use common::{Rng, random_value, sorted};
use vx_json::{
    ParseOptions, Value, WriteOptions, parse, parse_lenient, parse_with, to_string, to_string_canonical,
    to_string_with,
};

const OPTION_SETS: &[WriteOptions] = &[
    WriteOptions { pretty: false, sort_keys: false, ascii_only: false },
    WriteOptions { pretty: true, sort_keys: false, ascii_only: false },
    WriteOptions { pretty: false, sort_keys: true, ascii_only: false },
    WriteOptions { pretty: true, sort_keys: true, ascii_only: true },
    WriteOptions { pretty: false, sort_keys: false, ascii_only: true },
];

#[test]
fn random_documents_round_trip_identically() {
    let mut rng = Rng(0x5EED_0001);
    for case in 0..3000 {
        let v = random_value(&mut rng, 5, true);
        for opts in OPTION_SETS {
            let text = to_string_with(&v, opts).unwrap();
            let back = parse(&text).unwrap_or_else(|e| panic!("case {case}: {e}\n{text}"));
            let expected = if opts.sort_keys { sorted(&v) } else { v.clone() };
            assert!(back.is_identical(&expected), "case {case} {opts:?}\n{text}");
            assert_eq!(back, v, "semantic equality must hold regardless of key order");
            // Writing again gives the same text (fixed point).
            assert_eq!(to_string_with(&back, opts).unwrap(), text);
            // Lenient parsing of valid strict JSON gives the same value.
            assert!(parse_lenient(&text).unwrap().is_identical(&back));
            if opts.ascii_only {
                assert!(text.bytes().all(|b| (0x20..0x7f).contains(&b) || b == b'\n'), "{text}");
            }
            if !opts.pretty {
                assert!(!text.contains('\n'));
            }
        }
    }
}

#[test]
fn canonical_text_is_independent_of_insertion_order() {
    let mut rng = Rng(0x5EED_0002);
    for _ in 0..500 {
        let v = random_value(&mut rng, 4, true);
        let mut shuffled = v.clone();
        reverse_all_objects(&mut shuffled);
        assert_eq!(v, shuffled);
        assert_eq!(to_string_canonical(&v).unwrap(), to_string_canonical(&shuffled).unwrap());
    }
}

fn reverse_all_objects(v: &mut Value) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(reverse_all_objects),
        Value::Object(m) => {
            let mut entries: Vec<(String, Value)> = std::mem::take(m).into_iter().collect();
            entries.reverse();
            for (k, mut item) in entries {
                reverse_all_objects(&mut item);
                m.insert(k, item);
            }
        }
        _ => {}
    }
}

/// Bytes that are likely to produce interesting parser states when inserted.
const INTERESTING: &[u8] = b"{}[],:\"\\/*-+.eE0123456789tfnu \n\t\x00\x1f\x7f\x80\xbf\xc3\xe2\xf0\xff";

fn mutate(rng: &mut Rng, text: &[u8]) -> Vec<u8> {
    let mut bytes = text.to_vec();
    for _ in 0..1 + rng.below(3) {
        let len = bytes.len() as u64;
        match rng.below(5) {
            0 if len > 0 => {
                bytes.remove(rng.below(len) as usize);
            }
            1 => {
                let b = INTERESTING[rng.below(INTERESTING.len() as u64) as usize];
                bytes.insert(rng.below(len + 1) as usize, b);
            }
            2 if len > 0 => {
                let i = rng.below(len) as usize;
                bytes[i] = INTERESTING[rng.below(INTERESTING.len() as u64) as usize];
            }
            3 if len > 1 => {
                let a = rng.below(len) as usize;
                let b = (a + 1 + rng.below(8) as usize).min(bytes.len());
                let chunk = bytes[a..b].to_vec();
                let at = rng.below(bytes.len() as u64 + 1) as usize;
                bytes.splice(at..at, chunk);
            }
            _ => {
                let cut = rng.below(len + 1) as usize;
                bytes.truncate(cut);
            }
        }
    }
    bytes
}

#[test]
fn mutated_input_never_panics_and_accepted_input_is_consistent() {
    let mut rng = Rng(0x5EED_0003);
    let strict = ParseOptions::strict();
    let lenient = ParseOptions::lenient();
    let mut accepted = 0;
    let mut rejected = 0;
    for _ in 0..20_000 {
        let v = random_value(&mut rng, 4, true);
        let text = if rng.chance(1, 2) { to_string(&v) } else { vx_json::to_string_pretty(&v) }.unwrap();
        let bytes = mutate(&mut rng, text.as_bytes());
        let s = parse_with(&bytes, &strict);
        let l = parse_with(&bytes, &lenient);
        match &s {
            Ok(sv) => {
                accepted += 1;
                // Strict is a subset of lenient, with the same result.
                assert!(
                    l.as_ref().is_ok_and(|lv| lv.is_identical(sv)),
                    "{:?}",
                    String::from_utf8_lossy(&bytes)
                );
                // Strict accepts only valid UTF-8.
                assert!(std::str::from_utf8(&bytes).is_ok());
                let again = parse(&to_string(sv).unwrap()).unwrap();
                assert!(again.is_identical(sv));
            }
            Err(e) => {
                rejected += 1;
                assert!(e.offset <= bytes.len());
                assert!(e.line >= 1 && e.column >= 1);
                assert!(e.path.is_empty() || e.path.starts_with('/'));
            }
        }
        if let Ok(lv) = &l {
            let again = parse(&to_string(lv).unwrap()).unwrap();
            assert!(again.is_identical(lv));
        }
    }
    // Both outcomes must be well represented for the test to mean anything.
    assert!(accepted > 1000 && rejected > 1000, "accepted {accepted}, rejected {rejected}");
}

#[test]
fn random_ascii_garbage_never_panics() {
    let mut rng = Rng(0x5EED_0004);
    for _ in 0..50_000 {
        let len = rng.below(24) as usize;
        let bytes: Vec<u8> =
            (0..len).map(|_| INTERESTING[rng.below(INTERESTING.len() as u64) as usize]).collect();
        let _ = parse_with(&bytes, &ParseOptions::strict());
        let _ = parse_with(&bytes, &ParseOptions::lenient());
    }
}

/// The documented boundary of the round-trip guarantee: a value built in code one level deeper
/// than the default depth limit writes fine but needs a larger `max_depth` to parse back.
#[test]
fn round_trip_is_bounded_by_the_depth_limit() {
    fn nested(depth: usize) -> Value {
        let mut v = Value::from(1);
        for i in 0..depth {
            v = if i % 2 == 0 {
                Value::Array(vec![v])
            } else {
                Value::Object([("k", v)].into_iter().collect())
            };
        }
        v
    }
    let at_limit = nested(vx_json::DEFAULT_MAX_DEPTH);
    assert!(parse(&to_string(&at_limit).unwrap()).unwrap().is_identical(&at_limit));
    let deeper = nested(vx_json::DEFAULT_MAX_DEPTH + 1);
    let text = to_string(&deeper).unwrap();
    assert_eq!(
        parse(&text).unwrap_err().kind,
        vx_json::ParseErrorKind::DepthLimitExceeded(vx_json::DEFAULT_MAX_DEPTH)
    );
    let opts = ParseOptions::strict().with_max_depth(vx_json::DEFAULT_MAX_DEPTH + 1);
    assert!(parse_with(text.as_bytes(), &opts).unwrap().is_identical(&deeper));
}
