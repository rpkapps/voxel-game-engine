//! Float formatting properties: round trip, kind preservation and shortest digits.

mod common;

use common::Rng;
use vx_json::{Number, Value, parse, to_string};

/// The significant digits of a decimal string (sign, point, exponent and zero padding removed).
fn significant_digits(text: &str) -> String {
    let mantissa = text.split(['e', 'E']).next().unwrap_or("");
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_start_matches('0').trim_end_matches('0');
    if digits.is_empty() { "0".to_string() } else { digits.to_string() }
}

fn check_f64(x: f64) {
    let text = to_string(&Value::from(x)).unwrap();
    assert!(text.contains('.') || text.contains('e'), "{x:?} written as {text}");
    let back = parse(&text).unwrap();
    let n = back.as_number().unwrap();
    assert!(n.is_float(), "{text} did not parse as a float");
    assert_eq!(n.as_f64().to_bits(), x.to_bits(), "{x:?} -> {text}");
    // Same significant digits as Rust's shortest exponent formatting.
    assert_eq!(significant_digits(&text), significant_digits(&format!("{x:e}")), "{x:?} -> {text}");
}

#[test]
fn random_f64_bit_patterns_round_trip_with_shortest_digits() {
    let mut rng = Rng(0xF10A7);
    let mut checked = 0;
    while checked < 200_000 {
        let x = f64::from_bits(rng.next_u64());
        if x.is_finite() {
            check_f64(x);
            checked += 1;
        }
    }
}

#[test]
fn boundary_floats() {
    let mut cases = vec![0.0, -0.0, 1.0, -1.0, 1e21, 1e-7, 5e-324, f64::MAX, f64::MIN, f64::MIN_POSITIVE];
    // Around the positional/exponent switch points and powers of ten.
    for e in -330..=310 {
        let p = format!("1e{e}").parse::<f64>().unwrap();
        if p.is_finite() && p != 0.0 {
            cases.extend([p, -p, f64::from_bits(p.to_bits() + 1), f64::from_bits(p.to_bits() - 1)]);
        }
    }
    // Integers as floats, including the 2^53 boundary.
    for i in 0..64 {
        let p = (1u64 << i) as f64;
        cases.extend([p, p + 1.0, p - 1.0, -p]);
    }
    for x in cases {
        check_f64(x);
    }
}

#[test]
fn integers_stay_integers() {
    let mut rng = Rng(0x1A7);
    for _ in 0..100_000 {
        let i = rng.next_u64() as i64;
        let u = rng.next_u64();
        for v in [Value::from(i), Value::from(u)] {
            let text = to_string(&v).unwrap();
            assert!(!text.contains(['.', 'e']));
            assert!(parse(&text).unwrap().is_identical(&v));
        }
    }
}

#[test]
fn f32_round_trip_sampled() {
    let mut rng = Rng(0xF32);
    for i in 0..1_000_000 {
        // Include a known double-rounding case and its neighbours.
        let x = if i < 3 { f32::from_bits(363_742_204 + i) } else { f32::from_bits(rng.next_u64() as u32) };
        if !x.is_finite() {
            continue;
        }
        let n = Number::from_f32(x);
        assert_eq!((n.as_f64() as f32).to_bits(), x.to_bits(), "{x:?}");
        let text = to_string(&Value::from(n)).unwrap();
        let back = parse(&text).unwrap().as_f64().unwrap() as f32;
        assert_eq!(back.to_bits(), x.to_bits(), "{x:?} -> {text}");
    }
}

/// Exhaustive check of every finite f32 (about 4.3e9 values; 18 to 27 minutes wall clock in
/// release mode on a shared 4-core machine, see the README). Also counts how many values the naive
/// "shortest decimal -> f64 -> f32" path gets wrong (double rounding), which is why
/// `Number::from_f32` verifies its result. The 2026-12-15 run counted 2 (+-7.038531e-26).
/// Run with `cargo test -p vx-json --release --test number_props -- --ignored --nocapture`.
#[test]
#[ignore]
fn f32_round_trip_exhaustive() {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    let chunk = (1u64 << 32).div_ceil(threads);
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            std::thread::spawn(move || {
                let (mut checked, mut naive_wrong, mut long_form) = (0u64, 0u64, 0u64);
                let end = ((t + 1) * chunk).min(1 << 32);
                for bits in t * chunk..end {
                    let x = f32::from_bits(bits as u32);
                    if !x.is_finite() {
                        continue;
                    }
                    let n = Number::from_f32(x);
                    assert_eq!((n.as_f64() as f32).to_bits(), x.to_bits(), "{x:?}");
                    let naive = x.to_string().parse::<f64>().unwrap();
                    if (naive as f32).to_bits() != x.to_bits() {
                        naive_wrong += 1;
                    }
                    if n.as_float() != Some(naive) {
                        long_form += 1;
                    }
                    checked += 1;
                }
                (checked, naive_wrong, long_form)
            })
        })
        .collect();
    let (mut total, mut naive_wrong, mut long_form) = (0, 0, 0);
    for h in handles {
        let (c, w, l) = h.join().unwrap();
        total += c;
        naive_wrong += w;
        long_form += l;
    }
    // 2^32 minus 2 * 2^23 non-finite patterns (exponent all ones).
    assert_eq!(total, (1u64 << 32) - (1u64 << 24));
    assert_eq!(naive_wrong, long_form);
    println!("checked {total} finite f32 values; naive double rounding wrong for {naive_wrong}");
}
