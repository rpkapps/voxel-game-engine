//! Accept/reject cases in the style of JSONTestSuite (y_ = must accept, n_ = must reject,
//! i_ = implementation-defined, with this crate's documented choice). Written for this crate;
//! names follow the JSONTestSuite conventions where a case corresponds to one there.

use vx_json::{ParseErrorKind, ParseOptions, Value, parse, parse_lenient, parse_with};

const MUST_ACCEPT: &[&str] = &[
    "[[]   ]",
    "[\"\"]",
    "[]",
    "[\"a\"]",
    "[false]",
    "[null, 1, \"1\", {}]",
    "[null]",
    "[1\n]",
    " [1]",
    "[1,null,null,null,2]",
    "[2] ",
    "[123e65]",
    "[0e+1]",
    "[0e1]",
    "[ 4]",
    "[-0.000000000000000000000000000000000000000000000000000000000000000000000000000001]\n",
    "[20e1]",
    "[-0]",
    "[-123]",
    "[-1]",
    "[1E22]",
    "[1E-2]",
    "[1E+2]",
    "[123e45]",
    "[123.456e78]",
    "[1e-2]",
    "[1e+2]",
    "[123]",
    "[123.456789]",
    "{\"asd\":\"sdf\", \"dfg\":\"fgh\"}",
    "{\"asd\":\"sdf\"}",
    "{}",
    "{\"\":0}",
    "{\"foo\\u0000bar\": 42}",
    "{ \"min\": -1.0e+28, \"max\": 1.0e+28 }",
    "{\"x\":[{\"id\": \"xxx\"}], \"id\": \"xxx\"}",
    "{\"a\":[]}",
    "{\"title\":\"\\u041f\\u043e\\u043b\\u0442\\u043e\\u0440\\u0430 \\u0417\\u0435\\u043c\\u043b\\u0435\\u043a\\u043e\\u043f\\u0430\" }",
    "{\n\"a\": \"b\"\n}",
    "[\"\\u0060\\u012a\\u12AB\"]",
    "[\"\\uD801\\udc37\"]",
    "[\"\\ud83d\\ude39\\ud83d\\udc8d\"]",
    "[\"\\\"\\\\\\/\\b\\f\\n\\r\\t\"]",
    "[\"\\\\u0000\"]",
    "[\"\\\"\"]",
    "[\"a/*b*/c/*d//e\"]",
    "[\"\\\\a\"]",
    "[\"\\\\n\"]",
    "[\"\\u0012\"]",
    "[\"\\uFFFF\"]",
    "[\"asd\"]",
    "[ \"asd\"]",
    "[\"\\uDBFF\\uDFFF\"]",
    "[\"new\\u00A0line\"]",
    "[\"\\u0000\"]",
    "[\"\\u002c\"]",
    "[\"π\"]",
    "[\"\u{1bfff}\"]",
    "[\"asd \"]",
    "\" \"",
    "[\"\\uD834\\uDd1e\"]",
    "[\"\\u0821\"]",
    "[\"\\u0123\"]",
    "[\"\u{2028}\"]",
    "[\"\u{2029}\"]",
    "[\"\\u0061\\u30af\\u30EA\\u30b9\"]",
    "[\"new\\u000Aline\"]",
    "[\"\u{7f}\"]",
    "[\"\\uA66D\"]",
    "[\"\\u005C\"]",
    "[\"⍂㈴⍂\"]",
    "[\"\\uDBFF\\uDFFE\"]",
    "[\"\\uD83F\\uDFFE\"]",
    "[\"\\u200B\"]",
    "[\"\\u2064\"]",
    "[\"\\uFDD0\"]",
    "[\"\\uFFFE\"]",
    "[\"\\u0022\"]",
    "[\"€𝄞\"]",
    "[\"aa\"]",
    "false",
    "42",
    "-0.1",
    "null",
    "\"asd\"",
    "true",
    "\"\"",
    "[\"a\"]\n",
    "[true]",
    " [] ",
    "\t\r\n 1 \t\r\n",
    "[1E+0]",
    "[1.5e-400]",
    "[0]",
    "[-0.0e-0]",
];

const MUST_REJECT: &[&str] = &[
    "[1 true]",
    "[\"\": 1]",
    "[\"\"],",
    "[,1]",
    "[1,,2]",
    "[\"x\",,]",
    "[\"x\"]]",
    "[\"\",]",
    "[\"x\"",
    "[x",
    "[3[4]]",
    "[1:2]",
    "[,]",
    "[-]",
    "[   , \"\"]",
    "[\"a\",\n4\n,1,",
    "[1,]",
    "[1,,]",
    "[\"\u{b}a\"\\f\"]",
    "[*]",
    "[\"\"",
    "[1,",
    "[1,\n1\n,1",
    "[{}",
    "[\"a\nb\"]",
    "[++1234]",
    "[+1]",
    "[+Inf]",
    "[-01]",
    "[-1.0.]",
    "[-2.]",
    "[-NaN]",
    "[.-1]",
    "[.2e-3]",
    "[0.1.2]",
    "[0.3e+]",
    "[0.3e]",
    "[0.e1]",
    "[0E+]",
    "[0E]",
    "[0e+]",
    "[0e]",
    "[1.0e+]",
    "[1.0e-]",
    "[1.0e]",
    "[1 000.0]",
    "[1eE2]",
    "[2.e+3]",
    "[2.e-3]",
    "[2.e3]",
    "[9.e+]",
    "[Inf]",
    "[NaN]",
    "[Infinity]",
    "[-Infinity]",
    "[\u{ff11}]",
    "[-foo]",
    "[- 1]",
    "[-012]",
    "[-.123]",
    "[-1x]",
    "[1ea]",
    "[1.]",
    "[.123]",
    "[1.2a-3]",
    "[1.8011670033376514H-308]",
    "[012]",
    "[0x1]",
    "[0x42]",
    "{\"x\", null}",
    "{\"x\"::\"b\"}",
    "{\u{1f1e8}\u{1f1ed}}",
    "{\"a\":\"a\" 123}",
    "{key: 'value'}",
    "{\"a\" b}",
    "{:\"b\"}",
    "{\"a\" \"b\"}",
    "{\"a\":",
    "{\"a\"",
    "{1:1}",
    "{9999E9999:1}",
    "{null:null,null:null}",
    "{\"id\":0,,,,,}",
    "{'a':0}",
    "{\"id\":0,}",
    "{\"a\":\"b\"}/**/",
    "{\"a\":\"b\"}/**//",
    "{\"a\":\"b\"}//",
    "{\"a\":\"b\"}/",
    "{\"a\":\"b\",,\"c\":\"d\"}",
    "{a: \"b\"}",
    "{\"a\":\"a",
    "{ \"foo\" : \"bar\", \"a\" }",
    "{\"a\":\"b\"}#",
    " ",
    "",
    "[\"\\uD800\\\"]",
    "[\"\\uD800\\u\"]",
    "[\"\\uD800\\u1\"]",
    "[\"\\uD800\\u1x\"]",
    "[é]",
    "[\"\u{0}\"]",
    "[\"\\\u{0}\"]",
    "[\"\\x00\"]",
    "[\"\\\\\\\"]",
    "[\"\t\"]",
    "[\"\\🌀\"]",
    "\"\\",
    "[\"\\u000\"]",
    "[\"\\uqqqq\"]",
    "abc",
    "[True]",
    "[nul]",
    "[tru]",
    "[fals]",
    "\"",
    "'single quote'",
    "2@",
    "{}}",
    "]",
    "[1]x",
    "[\"asd]",
    "<.>",
    "[<null>]",
    "[1]]",
    "a\u{e5}",
    "[\"a\" \"b\"]",
    "[1e1000]",
    "[-1e1000]",
    "[123123e100000]",
    "[-123123e100000]",
    "[\"\\uDADA\"]",
    "[\"\\uDFAA\"]",
    "[\"\\ud800abc\"]",
    "[\"\\uDd1ea\"]",
    "[\"\\uD800\\uD800\\n\"]",
    "[\"\\uD888\\u1234\"]",
    "\u{feff}{}",
    "[\u{c}]",
    "[\u{a0}1]",
    "[1,\u{a0}2]",
    "1 2",
    "{\"a\":1 \"b\":2}",
    "{\"a\":1}{\"b\":2}",
    "[] []",
    "/*c*/1",
    "1//c",
    "{\"a\":1,\"a\":2}",
    "{\"a\":{},\"b\":1,\"a\":[]}",
];

/// Invalid UTF-8 and other byte-level cases (JSONTestSuite n_string_invalid_utf8 etc.).
const MUST_REJECT_BYTES: &[&[u8]] = &[
    b"[\"\xff\"]",
    b"[\"\xe0\xff\"]",
    b"[\"\xed\xa0\x80\"]",
    b"[\"\xc0\xaf\"]",
    b"[\"\xf4\xbf\xbf\xbf\"]",
    b"[\"\x81\"]",
    b"[\"\xe9\"]",
    b"[\"\xf0\x9f\x98\"]",
    b"[\xff]",
    b"[a\xe5]",
    b"[1e\xe5]",
    b"\xef\xbb{}",
    b"\x00",
    b"[\x00]",
    b"\"\xc3\x28\"",
    b"{\"\xff\":1}",
    // UTF-16 encodings are not accepted.
    b"\xff\xfe[\x002\x00]\x00",
    b"\xfe\xff\x00[\x002\x00]",
];

#[test]
fn accepts_valid_documents() {
    for text in MUST_ACCEPT {
        if let Err(e) = parse(text) {
            panic!("rejected valid JSON {text:?}: {e}");
        }
        assert!(parse_lenient(text).is_ok(), "lenient rejected {text:?}");
    }
}

#[test]
fn rejects_invalid_documents() {
    for text in MUST_REJECT {
        if let Ok(v) = parse(text) {
            panic!("accepted invalid JSON {text:?} as {v:?}");
        }
    }
    for bytes in MUST_REJECT_BYTES {
        for opts in [ParseOptions::strict(), ParseOptions::lenient()] {
            if let Ok(v) = parse_with(bytes, &opts) {
                panic!("accepted invalid bytes {bytes:?} as {v:?}");
            }
        }
    }
}

#[test]
fn invalid_utf8_reports_its_offset() {
    let e = parse_with(b"{\"ab\xffc\": 1}", &ParseOptions::strict()).unwrap_err();
    assert_eq!((e.kind, e.offset, e.path.as_str()), (ParseErrorKind::InvalidUtf8, 4, ""));
    let e = parse_with(b"[\"ok\", \"x\xc3\"]", &ParseOptions::strict()).unwrap_err();
    assert_eq!((e.kind, e.offset, e.path.as_str()), (ParseErrorKind::InvalidUtf8, 9, "/1"));
    let e = parse_with(b"// \xff\n1", &ParseOptions::lenient()).unwrap_err();
    assert_eq!((e.kind, e.offset), (ParseErrorKind::InvalidUtf8, 3));
}

#[test]
fn implementation_defined_choices() {
    // Integers beyond u64/i64 become the nearest f64.
    assert!(
        parse("[123123123123123123123123123123]").unwrap().at(0).is_some_and(|v| v
            .as_number()
            .is_some_and(|n| n.is_float() && n.as_f64() == 1.2312312312312312e29))
    );
    assert!(parse("100000000000000000000").unwrap().is_identical(&Value::from(1e20)));
    // Underflow rounds to (signed) zero; overflow is an error.
    assert!(parse("-1e-400").unwrap().is_identical(&Value::from(-0.0)));
    assert_eq!(parse("1e309").unwrap_err().kind, ParseErrorKind::NumberOutOfRange);
    // Strict rejects a BOM, lenient skips it.
    assert_eq!(parse_lenient("\u{feff}[1]").unwrap(), parse("[1]").unwrap());
    // Nesting beyond the default limit (128) is rejected; a higher limit accepts it.
    let deep = "[".repeat(500) + &"]".repeat(500);
    assert_eq!(parse(&deep).unwrap_err().kind, ParseErrorKind::DepthLimitExceeded(128));
    let limit_ok = "[".repeat(128) + &"]".repeat(128);
    assert!(parse(&limit_ok).is_ok());
    assert!(parse_with(deep.as_bytes(), &ParseOptions::strict().with_max_depth(500)).is_ok());
    // Duplicate keys: strict error, lenient keeps the last value at the first position.
    let v = parse_lenient("{\"a\":1,\"b\":2,\"a\":3}").unwrap();
    assert!(v.is_identical(&parse("{\"a\":3,\"b\":2}").unwrap()));
    // Escaped NUL and noncharacters are fine.
    assert_eq!(parse("\"\\u0000\\uFFFF\"").unwrap(), Value::from("\u{0}\u{ffff}"));
}

#[test]
fn lenient_is_a_superset_that_changes_nothing_else() {
    let cases = [
        ("[1, 2, /* three */ 3, ] // done", "[1,2,3]"),
        ("{\n  // comment\n  \"a\": 1, /* x */\n  \"b\": [true,],\n}", "{\"a\":1,\"b\":[true]}"),
        ("/**/1/**/", "1"),
        ("/* * / **/ \"s\"", "\"s\""),
    ];
    for (lenient, strict) in cases {
        assert!(parse_lenient(lenient).unwrap().is_identical(&parse(strict).unwrap()), "{lenient}");
        assert!(parse(lenient).is_err(), "{lenient}");
    }
    // Comment markers inside strings are string content in both modes.
    let text = "[\"// not a comment\", \"/* nor this */\"]";
    assert!(parse_lenient(text).unwrap().is_identical(&parse(text).unwrap()));
    assert_eq!(parse(text).unwrap().at(1).and_then(Value::as_str), Some("/* nor this */"));
    for bad in ["[1,,]", "[,]", "{,}", "{\"a\":1,,}", "/* unterminated", "[1 /* x ]", "01", "NaN", "[1,]]"] {
        assert!(parse_lenient(bad).is_err(), "{bad}");
    }
}
