//! Reflect implementations for primitives, containers, glam types and Value.

use glam::{IVec3, Quat, UVec3, Vec2, Vec3, Vec4};
use std::collections::BTreeMap;
use vx_json::{parse, to_string};
use vx_reflect::{Reflect, ReflectErrorKind, Value, json};

/// to_json -> text -> parse -> from_json returns the original value.
fn round_trip<T: Reflect + PartialEq + std::fmt::Debug>(v: &T) {
    let text = to_string(&v.to_json()).unwrap();
    let back = T::from_json(&parse(&text).unwrap()).unwrap_or_else(|e| panic!("{e}: {text}"));
    assert_eq!(&back, v, "{text}");
}

fn kind<T: Reflect + std::fmt::Debug>(v: Value) -> ReflectErrorKind {
    T::from_json(&v).unwrap_err().kind().clone()
}

#[test]
fn integers_full_range_and_bounds() {
    macro_rules! check {
        ($($t:ty),*) => {$(
            for x in [<$t>::MIN, <$t>::MAX, 0 as $t, 1 as $t] {
                round_trip(&x);
            }
            // One past each end is out of range (where representable as a JSON integer).
            if let Some(below) = (<$t>::MIN as i128).checked_sub(1) {
                if below >= i64::MIN as i128 {
                    assert!(matches!(kind::<$t>(json!(below as i64)), ReflectErrorKind::OutOfRange { .. }));
                }
            }
            let above = <$t>::MAX as i128 + 1;
            if above <= u64::MAX as i128 {
                assert!(matches!(kind::<$t>(json!(above as u64)), ReflectErrorKind::OutOfRange { .. }));
            }
        )*};
    }
    check!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);
    assert_eq!(u64::from_json(&json!(u64::MAX)).unwrap(), u64::MAX);
    assert_eq!(i64::from_json(&json!(i64::MIN)).unwrap(), i64::MIN);
}

#[test]
fn integers_accept_integral_floats_only() {
    assert_eq!(u8::from_json(&json!(3.0)).unwrap(), 3);
    assert_eq!(i32::from_json(&json!(-0.0)).unwrap(), 0);
    assert_eq!(i64::from_json(&json!(-9223372036854775808.0)).unwrap(), i64::MIN);
    assert_eq!(
        kind::<i64>(json!(9223372036854775808.0)),
        ReflectErrorKind::OutOfRange { ty: "i64", value: "9223372036854775808".into() }
    );
    assert_eq!(kind::<u8>(json!(2.5)), ReflectErrorKind::NotAnInteger);
    assert_eq!(kind::<u8>(json!(f64::NAN)), ReflectErrorKind::NonFinite);
    assert_eq!(kind::<u8>(json!("3")), ReflectErrorKind::WrongType { expected: "integer", found: "string" });
    assert_eq!(kind::<u8>(json!(-1)), ReflectErrorKind::OutOfRange { ty: "u8", value: "-1".into() });
    assert!(matches!(kind::<u64>(json!(1e300)), ReflectErrorKind::OutOfRange { .. }));
}

#[test]
fn wide_integers_use_strings_beyond_64_bits() {
    for x in [i128::MIN, i128::MAX, i64::MIN as i128 - 1, i64::MAX as i128 + 1, 0, -5] {
        round_trip(&x);
    }
    for x in [u128::MAX, u64::MAX as u128 + 1, 0, 7] {
        round_trip(&x);
    }
    assert_eq!(i128::MAX.to_json(), json!("170141183460469231731687303715884105727"));
    assert_eq!(5i128.to_json(), json!(5));
    assert_eq!(u128::from_json(&json!(u64::MAX)).unwrap(), u64::MAX as u128);
    assert_eq!(u128::from_json(&json!(3.0e20)).unwrap(), 300_000_000_000_000_000_000);
    assert!(i128::from_json(&json!("01")).is_err());
    assert!(i128::from_json(&json!("+1")).is_err());
    assert!(i128::from_json(&json!("1.0")).is_err());
    assert!(i128::from_json(&json!("170141183460469231731687303715884105728")).is_err());
    assert!(u128::from_json(&json!("-1")).is_err());
    assert!(u128::from_json(&json!(-1)).is_err());
    assert!(u128::from_json(&json!(-1.0)).is_err());
}

#[test]
fn floats_reject_non_finite_and_round_trip_exactly() {
    for x in [0.0f64, -0.0, 0.1, 1e300, -5e-324, f64::MAX, 3.0] {
        round_trip(&x);
        assert_eq!(f64::from_json(&x.to_json()).unwrap().to_bits(), x.to_bits());
    }
    for x in [0.0f32, -0.0, 0.1, 1e30, f32::MAX, f32::MIN_POSITIVE, 1e-45, f32::from_bits(363_742_205)] {
        let text = to_string(&x.to_json()).unwrap();
        let back = f32::from_json(&parse(&text).unwrap()).unwrap();
        assert_eq!(back.to_bits(), x.to_bits(), "{x:?} via {text}");
    }
    assert_eq!(to_string(&0.1f32.to_json()).unwrap(), "0.1");
    assert_eq!(f32::from_json(&json!(3)).unwrap(), 3.0);
    assert_eq!(f32::from_json(&json!(16777217)).unwrap(), 16777216.0);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(kind::<f64>(json!(bad)), ReflectErrorKind::NonFinite);
        assert_eq!(kind::<f32>(json!(bad)), ReflectErrorKind::NonFinite);
    }
    assert!(matches!(kind::<f32>(json!(1e39)), ReflectErrorKind::OutOfRange { .. }));
    assert_eq!(f32::from_json(&json!(f64::from(f32::MAX))).unwrap(), f32::MAX);
    // The overflow threshold is exact: the f64 just below it rounds to f32::MAX.
    use vx_reflect::F32_OVERFLOW;
    assert_eq!(F32_OVERFLOW, 2f64.powi(128) - 2f64.powi(103));
    assert!(matches!(kind::<f32>(json!(F32_OVERFLOW)), ReflectErrorKind::OutOfRange { .. }));
    assert!(matches!(kind::<f32>(json!(-F32_OVERFLOW)), ReflectErrorKind::OutOfRange { .. }));
    let below = f64::from_bits(F32_OVERFLOW.to_bits() - 1);
    assert_eq!(f32::from_json(&json!(below)).unwrap(), f32::MAX);
    assert_eq!(f32::from_json(&json!(-below)).unwrap(), f32::MIN);
    assert_eq!(f32::from_json(&parse("3.4028235e38").unwrap()).unwrap(), f32::MAX);
    assert_eq!(
        kind::<f64>(json!(true)),
        ReflectErrorKind::WrongType { expected: "number", found: "boolean" }
    );
    // A non-finite value is representable in a Value but refused by the writer, with its path.
    let err = to_string(&json!({"a": [f32::NAN.to_json()]})).unwrap_err();
    assert!(err.to_string().contains("/a/0"));
}

#[test]
fn f32_random_round_trip_through_text() {
    let mut state = 0x1234_5678u32;
    for _ in 0..200_000 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let x = f32::from_bits(state);
        if !x.is_finite() {
            continue;
        }
        let back = f32::from_json(&parse(&to_string(&x.to_json()).unwrap()).unwrap()).unwrap();
        assert_eq!(back.to_bits(), x.to_bits());
        // The shortest decimal (as Rust's `{:?}` prints it) also reads back exactly.
        let back = f32::from_json(&parse(&format!("{x:?}")).unwrap()).unwrap();
        assert_eq!(back.to_bits(), x.to_bits(), "{x:?}");
    }
}

/// `7.038531e-26` is the shortest decimal of the f32 with bits 0x15AE43FD, but its nearest f64
/// is exactly halfway between that f32 and the next one, and `as f32` ties to the wrong one.
/// The exhaustive test in vx-json (`f32_round_trip_exhaustive`) counted exactly two such f32
/// values; these are they (the count is sign-symmetric).
#[test]
fn f32_shortest_decimals_at_f64_midpoints_read_back_exactly() {
    for bits in [0x15AE_43FDu32, 0x95AE_43FD] {
        let c = f32::from_bits(bits);
        let text = format!("{c:?}");
        let v = parse(&text).unwrap();
        // Double rounding through f64 gives the neighbour...
        assert_ne!((v.as_f64().unwrap() as f32).to_bits(), bits, "{text}");
        // ...but from_json recovers the f32 the text denotes.
        assert_eq!(f32::from_json(&v).unwrap().to_bits(), bits, "{text}");
        let long = c.to_string(); // positional form, same digits
        assert_eq!(f32::from_json(&parse(&long).unwrap()).unwrap().to_bits(), bits, "{long}");
    }
    // Exact midpoints with a short decimal keep ties-to-even, as correct rounding does.
    assert_eq!(f32::from_json(&parse("16777217.0").unwrap()).unwrap(), 16_777_216.0);
    assert_eq!(f32::from_json(&parse("16777219.0").unwrap()).unwrap(), 16_777_220.0);
    assert_eq!(f32::from_json(&parse("-16777219.0").unwrap()).unwrap(), -16_777_220.0);
    // The midpoint between 0 and the smallest subnormal (2^-150) has the shortest f64 decimal
    // 7.006492321624085e-46, which lies below it, so it reads as zero.
    let half_min = f64::from(f32::from_bits(1)) / 2.0;
    assert_eq!(format!("{half_min:e}"), "7.006492321624085e-46");
    assert_eq!(f32::from_json(&json!(half_min)).unwrap().to_bits(), 0);
    // A long decimal just above the midpoint 1 + 2^-24 rounds to it in f64. Its shortest f64
    // decimal 1.0000000596046448 is also above the midpoint, so the result is correct.
    let text = "1.00000005960464477539062501";
    assert_eq!(text.parse::<f32>().unwrap(), 1.000_000_1);
    assert_eq!(f32::from_json(&parse(text).unwrap()).unwrap(), 1.000_000_1);
    // Documented limitation: a 17-digit decimal just below that midpoint also rounds to it in
    // f64 and then follows the shortest decimal up, one ulp above correctly rounded.
    let text = "1.0000000596046447";
    assert_eq!(text.parse::<f32>().unwrap(), 1.0);
    assert_eq!(f32::from_json(&parse(text).unwrap()).unwrap(), 1.000_000_1);
    // Documented limitation: the exact decimal expansion of the midpoint next to
    // 7.038531e-26 (88 significant digits) ties to even when rounded correctly, but it reads
    // as the neighbour that `7.038531e-26` denotes.
    for (sign, bits) in [("", 0x15AE_43FDu32), ("-", 0x95AE_43FD)] {
        let exact = format!(
            "{sign}7.0385310000000002228169245060967777876943622661354282854517805390059947967529296875e-26"
        );
        let mid = (f64::from(f32::from_bits(bits)) + f64::from(f32::from_bits(bits + 1))) / 2.0;
        assert_eq!(parse(&exact).unwrap().as_f64().unwrap().to_bits(), mid.to_bits(), "{exact}");
        assert_eq!(exact.parse::<f32>().unwrap().to_bits(), bits + 1, "{exact}");
        assert_eq!(f32::from_json(&parse(&exact).unwrap()).unwrap().to_bits(), bits, "{exact}");
    }
    // Integer text outside the i64/u64 range is a float in vx_json, so it goes through the
    // f64 as well. 2^65 + 2^41 is an f32 midpoint, its shortest f64 decimal
    // 3.689349034644236e19 lies above it, and 2^65 + 2^41 - 1 and + 1 both round to it in f64.
    let mid = (1u128 << 65) + (1 << 41);
    assert_eq!(format!("{:e}", mid as f64), "3.689349034644236e19");
    let above = (mid + 1).to_string();
    assert_eq!(above.parse::<f32>().unwrap().to_bits(), 0x6000_0001);
    assert_eq!(f32::from_json(&parse(&above).unwrap()).unwrap().to_bits(), 0x6000_0001);
    // Documented limitation: the 20-digit integer just below reads one ulp high.
    let below = (mid - 1).to_string();
    assert_eq!(below.parse::<f32>().unwrap().to_bits(), 0x6000_0000);
    assert_eq!(f32::from_json(&parse(&below).unwrap()).unwrap().to_bits(), 0x6000_0001);
}

/// The positive decimals with at most 9 significant digits whose nearest f64 is exactly an f32
/// midpoint and whose correctly rounded f32 is not the one ties-to-even picks, except
/// `7.038531e-26` (tested above): 50 values, found by enumerating all f32 midpoints during the
/// 2026-12-15 review (see `f32_short_decimals_at_f32_midpoints_exhaustive`). Rounding the f64
/// with `as f32` reads all of them one ulp off, and so did the earlier rule that only
/// corrected shortest decimals of `f32` values.
const SHORT_DECIMALS_AT_MIDPOINTS: [&str; 50] = [
    "437236101e-43",
    "874472202e-43",
    "465689995e-41",
    "93137999e-40",
    "186275998e-40",
    "372551996e-40",
    "745103992e-40",
    "728956279e-39",
    "772016847e-39",
    "793547131e-39",
    "411906365e-36",
    "82381273e-35",
    "164762546e-35",
    "329525092e-35",
    "659050184e-35",
    "879816375e-35",
    "175963275e-34",
    "35192655e-33",
    "483086909e-34",
    "966173818e-34",
    "14077062e-32",
    "28154124e-32",
    "56308248e-32",
    "835013459e-33",
    "112616496e-32",
    "225232992e-32",
    "450465984e-32",
    "900931968e-32",
    "320424033e-28",
    "640848066e-28",
    "988611533e-28",
    "272314533e-25",
    "544629066e-25",
    "830628079e-23",
    "890866267e-23",
    "967498269e-19",
    "585052973e13",
    "949766107e15",
    "804624287e18",
    "896981543e20",
    "537664439e25",
    "703099651e25",
    "868534863e25",
    "206794015e26",
    "41358803e27",
    "82717606e27",
    "165435212e27",
    "330870424e27",
    "661740848e27",
    "616997587e28",
];

#[test]
fn f32_short_decimals_at_f64_midpoints_round_correctly() {
    for digits in SHORT_DECIMALS_AT_MIDPOINTS {
        for text in [digits.to_string(), format!("-{digits}")] {
            let correct: f32 = text.parse().unwrap();
            let v = parse(&text).unwrap();
            let x = v.as_f64().unwrap();
            // The nearest f64 is exactly halfway between `correct` and its neighbour...
            let other = if f64::from(correct).abs() < x.abs() {
                f32::from_bits(correct.to_bits() + 1)
            } else {
                f32::from_bits(correct.to_bits() - 1)
            };
            assert_eq!((f64::from(correct) + f64::from(other)) / 2.0, x, "{text}");
            // ...and ties-to-even picks the neighbour.
            assert_eq!((x as f32).to_bits(), other.to_bits(), "{text}");
            assert_eq!(f32::from_json(&v).unwrap().to_bits(), correct.to_bits(), "{text}");
        }
    }
}

/// Reference model: for any finite f64, `f32::from_json` equals the correctly rounded f32 of the
/// f64's shortest round-trip decimal, and for any decimal text with at most 15 significant
/// digits it equals correctly rounded decimal-to-f32 conversion. Inputs concentrate on f32
/// midpoints and decimals near them.
#[test]
fn f32_from_json_matches_reference_model() {
    let mut state = 0x5EED_F32Du64;
    let mut next = move || {
        // SplitMix64.
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let (mut midpoints, mut texts) = (0u32, 0u32);
    for _ in 0..200_000 {
        let r = next();
        let bits = (r as u32) % 0x7F7F_FFFF; // b and b + 1 are finite
        let (lo, hi) = (f32::from_bits(bits), f32::from_bits(bits + 1));
        let sign = if r >> 63 == 1 { -1.0 } else { 1.0 };
        let mid = sign * (f64::from(lo) + f64::from(hi)) / 2.0;
        let x = match (r >> 32) % 3 {
            0 => mid,
            1 => f64::from_bits(mid.to_bits().wrapping_add((r >> 40) % 3).wrapping_sub(1)),
            _ => sign * f64::from_bits(next() % 0x47EF_FFFF_E000_0000), // below F32_OVERFLOW
        };
        let reference: f32 = format!("{x:e}").parse().unwrap();
        let got = f32::from_json(&json!(x)).unwrap();
        assert_eq!(got.to_bits(), reference.to_bits(), "{x:e}");
        midpoints += u32::from(x == mid);
        // Short decimals near the midpoint: every precision from 1 to 15 significant digits.
        for p in 0..15 {
            let text = format!("{mid:.p$e}");
            let correct: f32 = text.parse().unwrap();
            let got = f32::from_json(&parse(&text).unwrap()).unwrap();
            assert_eq!(got.to_bits(), correct.to_bits(), "{text}");
            texts += 1;
        }
    }
    assert!(midpoints > 60_000, "{midpoints}");
    assert_eq!(texts, 3_000_000);
}

/// Every decimal with at most 9 significant digits whose nearest f64 is exactly the midpoint of
/// two adjacent positive finite f32 values (2,139,095,039 midpoints; negative values are
/// symmetric) reads as correctly rounded decimal-to-f32 conversion. Also checks that the
/// decimals where ties-to-even would be wrong are exactly `SHORT_DECIMALS_AT_MIDPOINTS` plus
/// `7.038531e-26`. Run with `cargo test -p vx-reflect --release --test primitives -- --ignored
/// --nocapture f32_short_decimals_at_f32_midpoints_exhaustive`.
#[test]
#[ignore]
fn f32_short_decimals_at_f32_midpoints_exhaustive() {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u32;
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            std::thread::spawn(move || {
                let (mut hits, mut tie_wrong) = (0u64, Vec::new());
                let mut b = t;
                while b < 0x7F7F_FFFF {
                    let lo = f64::from(f32::from_bits(b));
                    let m = (lo + f64::from(f32::from_bits(b + 1))) / 2.0;
                    let e10 = m.log10().floor() as i32;
                    for n in 1..=9u32 {
                        let (d_lo, d_hi) = (10u64.pow(n - 1), 10u64.pow(n));
                        // A decimal d * 10^q with n digits whose nearest f64 is m has its
                        // leading digit at 10^e10 give or take one.
                        for e in [e10 - 1, e10, e10 + 1] {
                            let q = e - n as i32 + 1;
                            // m / 10^q; its rounding error is far below 1e-4 for n <= 9.
                            let r = if q <= 0 { m * 10f64.powi(-q) } else { m / 10f64.powi(q) };
                            let rr = r.round();
                            if (r - rr).abs() > 1e-4 || rr < d_lo as f64 || rr >= d_hi as f64 {
                                continue;
                            }
                            for d in [rr as u64 - 1, rr as u64, rr as u64 + 1] {
                                // Trailing zeros: the same value is checked with fewer digits.
                                if d % 10 == 0 || d < d_lo || d >= d_hi {
                                    continue;
                                }
                                let text = format!("{d}e{q}");
                                let v = parse(&text).unwrap();
                                if v.as_f64().unwrap().to_bits() != m.to_bits() {
                                    continue;
                                }
                                let correct: f32 = text.parse().unwrap();
                                let got = f32::from_json(&v).unwrap();
                                assert_eq!(got.to_bits(), correct.to_bits(), "{text}");
                                hits += 1;
                                if (m as f32).to_bits() != correct.to_bits() {
                                    tie_wrong.push(text);
                                }
                            }
                        }
                    }
                    b += threads;
                }
                (hits, tie_wrong)
            })
        })
        .collect();
    let (mut hits, mut tie_wrong) = (0, Vec::new());
    for h in handles {
        let (c, w) = h.join().unwrap();
        hits += c;
        tie_wrong.extend(w);
    }
    tie_wrong.sort();
    let mut expected: Vec<String> = SHORT_DECIMALS_AT_MIDPOINTS.iter().map(|s| s.to_string()).collect();
    expected.push("7038531e-32".to_string());
    expected.sort();
    assert_eq!(tie_wrong, expected);
    println!("checked {hits} decimals at f32 midpoints; ties-to-even wrong for {}", tie_wrong.len());
}

/// Review finding: nine-digit decimals that are not the shortest form of any `f32` but whose
/// nearest `f64` is exactly an `f32` midpoint were rounded ties-to-even, one ulp away from the
/// correctly rounded result (`str::parse::<f32>`). The exhaustive scan below found 100 such
/// decimals (50 magnitudes, both signs); these are some of them, including both rounding
/// directions.
#[test]
fn nine_digit_decimals_at_f64_midpoints_round_like_parse_f32() {
    for text in [
        "4.37236101e-35",
        "-4.37236101e-35",
        "7.28956279e-31",
        "-7.28956279e-31",
        "7.93547131e-31",
        "4.65689995e-33",
        "-1.86275998e-32",
    ] {
        let v = parse(text).unwrap();
        let x = v.as_f64().unwrap();
        // Preconditions that make the case hard: the f64 is exactly an f32 midpoint...
        let y = x as f32;
        let other = if f64::from(y) < x { y.next_up() } else { y.next_down() };
        assert_eq!((f64::from(y) + f64::from(other)) / 2.0, x, "{text}");
        let correct = text.parse::<f32>().unwrap();
        // ...and plain `as f32` is wrong.
        assert_ne!(y.to_bits(), correct.to_bits(), "{text}");
        assert_eq!(f32::from_json(&v).unwrap().to_bits(), correct.to_bits(), "{text}");
    }
}

/// Documented edge cases from the merge review: the integer token `-0` is the integer 0 in
/// vx_json and reads as +0.0, while `-0.0` keeps its sign; a 17-digit decimal just below
/// F32_OVERFLOW whose nearest f64 is F32_OVERFLOW is out of range, while the nearest 16-digit
/// decimals below it read as f32::MAX.
#[test]
fn signed_zero_and_overflow_edge_documented() {
    assert_eq!(f32::from_json(&parse("-0").unwrap()).unwrap().to_bits(), 0);
    assert_eq!(f32::from_json(&parse("-0.0").unwrap()).unwrap().to_bits(), 0x8000_0000);
    assert_eq!(format!("{:e}", vx_reflect::F32_OVERFLOW), "3.4028235677973366e38");
    for text in ["3.4028235677973366e38", "-3.4028235677973366e38"] {
        assert_eq!(parse(text).unwrap().as_f64().unwrap().abs(), vx_reflect::F32_OVERFLOW);
        assert!(text.parse::<f32>().unwrap().is_finite(), "{text}");
        assert!(matches!(kind::<f32>(parse(text).unwrap()), ReflectErrorKind::OutOfRange { .. }), "{text}");
    }
    // 16 digits: the nearest f64 is below F32_OVERFLOW, so it reads as f32::MAX like parse does.
    let text = "3.402823567797336e38";
    assert!(parse(text).unwrap().as_f64().unwrap() < vx_reflect::F32_OVERFLOW);
    assert_eq!(f32::from_json(&parse(text).unwrap()).unwrap(), f32::MAX);
    assert_eq!(text.parse::<f32>().unwrap(), f32::MAX);
}

/// Merge-review finding: no test reached a decimal with 10 or 11 significant digits whose
/// nearest f64 is an f32 midpoint where ties-to-even picks the wrong neighbour, although the
/// shortest-decimal rule was kept because it also covers 10 to 15 digits (a 9-digit rule, or a
/// rule that only works up to 9 digits, misreads all of these). Found by the review's exhaustive
/// scan (see `f32_fifteen_digit_decimals_at_midpoints_exhaustive`).
#[test]
fn ten_and_eleven_digit_decimals_at_f64_midpoints_round_like_parse_f32() {
    for digits in
        ["1.490207984e-31", "3.185368809e-11", "3.264619651e-11", "1.1383406772e-31", "3.1536684722e-11"]
    {
        for text in [digits.to_string(), format!("-{digits}")] {
            let v = parse(&text).unwrap();
            let x = v.as_f64().unwrap();
            // The f64 is exactly an f32 midpoint...
            let y = x as f32;
            let other = if f64::from(y).abs() < x.abs() {
                f32::from_bits(y.to_bits() + 1)
            } else {
                f32::from_bits(y.to_bits() - 1)
            };
            assert_eq!((f64::from(y) + f64::from(other)) / 2.0, x, "{text}");
            // ...plain `as f32` is wrong, and so is a rule limited to 9 significant digits...
            let correct = text.parse::<f32>().unwrap();
            assert_ne!(y.to_bits(), correct.to_bits(), "{text}");
            let nine = format!("{x:.8e}");
            assert_ne!(nine.parse::<f64>().unwrap().to_bits(), x.to_bits(), "{text}: {nine}");
            // ...and from_json is correct.
            assert_eq!(f32::from_json(&v).unwrap().to_bits(), correct.to_bits(), "{text}");
        }
    }
}

/// The 15-digit claim, checked exhaustively: at most one decimal with 15 or fewer significant
/// digits rounds to a given f32 midpoint m in f64 (such decimals near m are more than about
/// 1e-15 * |m| apart, while f64 rounding moves a value by at most 2^-53 * |m|), and if one does,
/// it is the 15-digit decimal nearest to m, which `format!("{m:.14e}")` produces. So checking that
/// one decimal per midpoint, in both signs, covers every decimal with at most 15 significant
/// digits that lands on a midpoint. 2,139,095,039 positive midpoints; run with
/// `cargo test -p vx-reflect --release --test primitives -- --ignored --nocapture
/// f32_fifteen_digit_decimals_at_midpoints_exhaustive`.
#[test]
#[ignore]
fn f32_fifteen_digit_decimals_at_midpoints_exhaustive() {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    let end = 0x7F7F_FFFFu64;
    let chunk = end.div_ceil(threads);
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            std::thread::spawn(move || {
                // hits; positive decimals where ties-to-even is wrong, by significant-digit count.
                let (mut hits, mut tie_wrong) = (0u64, [0u64; 16]);
                let mut text = String::new();
                for bits in t * chunk..((t + 1) * chunk).min(end) {
                    let c = f32::from_bits(bits as u32);
                    let m = (f64::from(c) + f64::from(c.next_up())) / 2.0;
                    text.clear();
                    std::fmt::Write::write_fmt(&mut text, format_args!("{m:.14e}")).unwrap();
                    let x: f64 = text.parse().unwrap();
                    if x.to_bits() != m.to_bits() {
                        continue;
                    }
                    hits += 1;
                    let correct: f32 = text.parse().unwrap();
                    assert_eq!(
                        f32::from_json(&Value::from(x)).unwrap().to_bits(),
                        correct.to_bits(),
                        "{text}"
                    );
                    let neg = format!("-{text}");
                    let correct_neg: f32 = neg.parse().unwrap();
                    assert_eq!(
                        f32::from_json(&Value::from(-x)).unwrap().to_bits(),
                        correct_neg.to_bits(),
                        "{neg}"
                    );
                    if (m as f32).to_bits() != correct.to_bits() {
                        let mantissa = text.split('e').next().unwrap().replace('.', "");
                        tie_wrong[mantissa.trim_end_matches('0').len()] += 1;
                    }
                }
                (hits, tie_wrong)
            })
        })
        .collect();
    let (mut hits, mut tie_wrong) = (0u64, [0u64; 16]);
    for h in handles {
        let (c, w) = h.join().unwrap();
        hits += c;
        for (a, b) in tie_wrong.iter_mut().zip(w) {
            *a += b;
        }
    }
    // The 9-digit part must agree with the 9-digit exhaustive tests: 51 decimals.
    assert_eq!(tie_wrong[..=9].iter().sum::<u64>(), 51, "{tie_wrong:?}");
    println!(
        "{hits} positive midpoints have a <= 15-digit decimal rounding to them in f64; all correct in both signs; \
         ties-to-even wrong by digit count (index = digits): {tie_wrong:?}"
    );
}

/// Every decimal with at most 9 significant digits reads back like `str::parse::<f32>`
/// (correct rounding). Only decimals whose nearest `f64` is exactly halfway between two adjacent
/// `f32` values can differ (elsewhere one rounding through `f64` is exact), and among decimals
/// with at most 9 significant digits only the one nearest to that midpoint can round to it, so
/// checking that decimal for every midpoint covers all of them. That is 2,139,095,039 positive
/// midpoints, each also checked negated; run with
/// `cargo test -p vx-reflect --release --test primitives -- --ignored --nocapture`.
#[test]
#[ignore]
fn f32_nine_digit_decimals_at_midpoints_exhaustive() {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    // Lower neighbours c of every positive adjacent pair (c, c.next_up()) with a finite upper
    // neighbour: bits 0 ..= 0x7F7F_FFFE. Negative midpoints are checked by symmetry of sign.
    let end = 0x7F7F_FFFFu64;
    let chunk = end.div_ceil(threads);
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            std::thread::spawn(move || {
                let (mut hits, mut text) = (0u64, String::new());
                for bits in t * chunk..((t + 1) * chunk).min(end) {
                    let c = f32::from_bits(bits as u32);
                    let m = (f64::from(c) + f64::from(c.next_up())) / 2.0;
                    text.clear();
                    std::fmt::Write::write_fmt(&mut text, format_args!("{m:.8e}")).unwrap();
                    let x: f64 = text.parse().unwrap();
                    if x.to_bits() != m.to_bits() {
                        continue;
                    }
                    hits += 1;
                    let correct: f32 = text.parse().unwrap();
                    assert_eq!(
                        f32::from_json(&Value::from(x)).unwrap().to_bits(),
                        correct.to_bits(),
                        "{text}"
                    );
                    let neg = format!("-{text}");
                    let correct: f32 = neg.parse().unwrap();
                    assert_eq!(
                        f32::from_json(&Value::from(-x)).unwrap().to_bits(),
                        correct.to_bits(),
                        "{neg}"
                    );
                }
                hits
            })
        })
        .collect();
    let hits: u64 = handles.into_iter().map(|h| h.join().unwrap()).sum();
    println!("{hits} positive midpoints have a <= 9-digit decimal rounding to them in f64; all correct");
}

/// Every finite f32's shortest decimal reads back exactly through `f32::from_json` (about 4.3e9
/// values; run with `cargo test -p vx-reflect --release --test primitives -- --ignored
/// --nocapture`).
#[test]
#[ignore]
fn f32_shortest_decimal_exhaustive() {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    let chunk = (1u64 << 32).div_ceil(threads);
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            std::thread::spawn(move || {
                let (mut checked, mut midpoints) = (0u64, Vec::new());
                let mut text = String::new();
                for bits in t * chunk..((t + 1) * chunk).min(1 << 32) {
                    let c = f32::from_bits(bits as u32);
                    if !c.is_finite() {
                        continue;
                    }
                    text.clear();
                    std::fmt::Write::write_fmt(&mut text, format_args!("{c:?}")).unwrap();
                    // `{:?}` always has `.` or `e`, so vx-json would parse it as this float.
                    let x: f64 = text.parse().unwrap();
                    let back = f32::from_json(&Value::from(x)).unwrap();
                    assert_eq!(back.to_bits(), c.to_bits(), "{text}");
                    if (x as f32).to_bits() != c.to_bits() {
                        midpoints.push(bits as u32);
                    }
                    checked += 1;
                }
                (checked, midpoints)
            })
        })
        .collect();
    let (mut total, mut fixed) = (0, Vec::new());
    for h in handles {
        let (c, m) = h.join().unwrap();
        total += c;
        fixed.extend(m);
    }
    assert_eq!(total, (1u64 << 32) - (1u64 << 24));
    println!("checked {total} finite f32 values; double rounding corrected for {fixed:#010x?}");
}

#[test]
fn strings_bools_options_boxes() {
    round_trip(&String::from("a\"b\\c\n😀"));
    round_trip(&true);
    round_trip(&Some(3u8));
    round_trip(&Option::<u8>::None);
    round_trip(&Box::new(5i32));
    assert_eq!(Option::<u8>::None.to_json(), Value::Null);
    assert_eq!(kind::<String>(json!(1)), ReflectErrorKind::WrongType { expected: "string", found: "number" });
    assert_eq!(kind::<bool>(json!(null)), ReflectErrorKind::WrongType { expected: "boolean", found: "null" });
    // Errors inside Some keep the inner kind.
    assert_eq!(
        kind::<Option<u8>>(json!(300)),
        ReflectErrorKind::OutOfRange { ty: "u8", value: "300".into() }
    );
}

#[test]
fn sequences_and_maps() {
    round_trip(&vec![1u16, 2, 3]);
    round_trip(&Vec::<String>::new());
    round_trip(&[[1i8, 2], [3, 4], [5, 6]]);
    let mut m = BTreeMap::new();
    m.insert("z".to_string(), vec![1.5f64]);
    m.insert("a.b".to_string(), vec![]);
    round_trip(&m);
    assert_eq!(to_string(&m.to_json()).unwrap(), r#"{"a.b":[],"z":[1.5]}"#);

    let e = Vec::<u8>::from_json(&json!([1, 2, "x"])).unwrap_err();
    assert_eq!(
        (e.path(), e.kind().clone()),
        ("2".to_string(), ReflectErrorKind::WrongType { expected: "integer", found: "string" })
    );
    let e = <[u8; 3]>::from_json(&json!([1, 2])).unwrap_err();
    assert_eq!(e.kind(), &ReflectErrorKind::WrongLength { expected: 3, found: 2 });
    let e = <[[u8; 2]; 2]>::from_json(&json!([[1, 2], [3, 256]])).unwrap_err();
    assert_eq!(e.to_string(), "at `1.1`: value 256 is out of range for u8");
    let e = BTreeMap::<String, u8>::from_json(&json!({"ok": 1, "bad": -1})).unwrap_err();
    assert_eq!(e.path(), "bad");
    assert_eq!(
        kind::<Vec<u8>>(json!({})),
        ReflectErrorKind::WrongType { expected: "array", found: "object" }
    );
}

#[test]
fn glam_types_as_arrays() {
    round_trip(&Vec2::new(1.0, -2.5));
    round_trip(&Vec3::new(0.1, 0.2, 0.3));
    round_trip(&Vec4::new(1.0, 2.0, 3.0, 4.0));
    round_trip(&IVec3::new(i32::MIN, 0, i32::MAX));
    round_trip(&UVec3::new(0, 1, u32::MAX));
    round_trip(&Quat::from_xyzw(0.0, 0.0, 0.70710677, 0.70710677));
    assert_eq!(Vec3::new(1.0, 2.0, 3.0).to_json(), json!([1.0, 2.0, 3.0]));
    assert_eq!(Quat::IDENTITY.to_json(), json!([0.0, 0.0, 0.0, 1.0]));
    assert_eq!(IVec3::new(1, -2, 3).to_json(), json!([1, -2, 3]));
    assert!(Vec3::from_json(&json!([1.0, 2.0])).is_err());
    assert!(UVec3::from_json(&json!([1, 2, -3])).is_err());
    let e = Vec2::from_json(&json!([1.0, null])).unwrap_err();
    assert_eq!(e.to_string(), "at `1`: expected number, found null");
}

#[test]
fn value_is_an_escape_hatch() {
    let v = json!({"any": [1, {"thing": null}]});
    round_trip(&v);
    assert_eq!(v.get_path("any.1.thing").unwrap(), Value::Null);
    let mut w = v.clone();
    w.set_path("any.1.new", &json!(true)).unwrap();
    assert_eq!(w.get_path("any.1").unwrap(), json!({"thing": null, "new": true}));
    let e = w.set_path("any.5", &json!(1)).unwrap_err();
    assert_eq!(
        (e.path(), e.kind().clone()),
        ("any.5".to_string(), ReflectErrorKind::IndexOutOfRange { index: 5, len: 2 })
    );
    let e = w.get_path("any.0.x").unwrap_err();
    assert_eq!((e.path(), e.kind().clone()), ("any.0.x".to_string(), ReflectErrorKind::NotAContainer));
}
