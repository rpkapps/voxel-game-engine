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
    // Exact midpoints that are not any f32's shortest decimal keep ties-to-even.
    assert_eq!(f32::from_json(&parse("16777217.0").unwrap()).unwrap(), 16_777_216.0);
    assert_eq!(f32::from_json(&parse("16777219.0").unwrap()).unwrap(), 16_777_220.0);
    assert_eq!(f32::from_json(&parse("-16777219.0").unwrap()).unwrap(), -16_777_220.0);
    // Midpoint between 0 and the smallest subnormal (2^-150) ties to zero.
    let half_min = f64::from(f32::from_bits(1)) / 2.0;
    assert_eq!(f32::from_json(&json!(half_min)).unwrap().to_bits(), 0);
    // Documented limitation: a long decimal just above a midpoint rounds to the midpoint in f64,
    // and the tie then goes to even, one ulp below correctly rounded decimal-to-f32.
    let text = "1.00000005960464477539062501";
    assert_eq!(text.parse::<f32>().unwrap(), 1.000_000_1);
    assert_eq!(f32::from_json(&parse(text).unwrap()).unwrap(), 1.0);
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
