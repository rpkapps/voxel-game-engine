//! Optional cross-check against Python's `json` module (an independent implementation).
//! Every test here prints a notice and passes if `python3` is not available.

mod common;

use common::{Rng, random_value};
use std::path::PathBuf;
use std::process::Command;
use vx_json::{
    ParseOptions, Value, WriteOptions, parse, parse_with, to_string, to_string_pretty, to_string_with,
};

const SCRIPT: &str = r#"
import json, random, struct, sys

def rand_str(rng):
    out = []
    for _ in range(rng.randrange(0, 12)):
        r = rng.random()
        if r < 0.5:
            out.append(rng.choice('abcXYZ019 "\\/\n\r\t\b\f\x00\x1f\x7f~{}[],:'))
        else:
            while True:
                cp = rng.randrange(0, 0x110000)
                if not (0xD800 <= cp <= 0xDFFF):
                    break
            out.append(chr(cp))
    return ''.join(out)

def rand_float(rng):
    if rng.random() < 0.3:
        return rng.choice([0.0, -0.0, 1.0, 1e21, 1e-7, 5e-324, 1.7976931348623157e308, 0.1, 1e16, 1e-5, 123.0])
    while True:
        f = struct.unpack('<d', rng.getrandbits(64).to_bytes(8, 'little'))[0]
        if f == f and abs(f) != float('inf'):
            return f

def rand_value(rng, depth):
    k = rng.randrange(0, 7 if depth > 0 else 5)
    if k == 0: return None
    if k == 1: return rng.random() < 0.5
    if k == 2:
        if rng.random() < 0.5:
            return rng.choice([rng.randrange(-2**63, 2**64), rng.randrange(-100, 100), -2**63, 2**64 - 1, 2**63])
        return rand_float(rng)
    if k in (3, 4): return rand_str(rng)
    if k == 5: return [rand_value(rng, depth - 1) for _ in range(rng.randrange(0, 5))]
    d = {}
    for _ in range(rng.randrange(0, 12)):
        d[rand_str(rng)] = rand_value(rng, depth - 1)
    return d

def styles(obj):
    yield json.dumps(obj)
    yield json.dumps(obj, ensure_ascii=False)
    yield json.dumps(obj, indent=2, ensure_ascii=False)
    yield json.dumps(obj, indent='\t', separators=(' ,', ' : '))
    yield json.dumps(obj, separators=(',', ':'))

def same(a, b):
    if type(a) is not type(b): return False
    if isinstance(a, float): return struct.pack('<d', a) == struct.pack('<d', b)
    if isinstance(a, list): return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    if isinstance(a, dict): return list(a) == list(b) and all(same(a[k], b[k]) for k in a)
    return a == b

mode = sys.argv[1]
if mode == 'redump':
    # Read documents written by Rust, write [ascii compact, ascii indent=2, raw indent=2] per line.
    with open(sys.argv[2], encoding='utf-8', newline='\n') as f, open(sys.argv[3], 'w', encoding='utf-8', newline='\n') as g:
        for line in f:
            obj = json.loads(line)
            g.write(json.dumps([
                json.dumps(obj, ensure_ascii=True, separators=(',', ':')),
                json.dumps(obj, ensure_ascii=True, indent=2),
                json.dumps(obj, ensure_ascii=False, indent=2),
            ]) + '\n')
elif mode == 'generate':
    rng = random.Random(int(sys.argv[2]))
    with open(sys.argv[3], 'w', encoding='utf-8', newline='\n') as g:
        for _ in range(int(sys.argv[4])):
            g.write(json.dumps(list(styles(rand_value(rng, 4)))) + '\n')
elif mode == 'verdict':
    # Python's json module wrapped to enforce RFC 8259 exactly as vx-json's strict parser
    # documents it: strict UTF-8, no BOM, no NaN/Infinity, no duplicate keys, no lone
    # surrogates, numbers that overflow f64 rejected, integers beyond i64/u64 become floats.
    # Input: length-prefixed (u32 little endian) byte strings. Output, one line per input:
    # 'R' (reject) or 'A' + the value as ASCII compact JSON.
    class Reject(Exception):
        pass
    def no_dups(pairs):
        d = {}
        for k, v in pairs:
            if k in d:
                raise Reject()
            d[k] = v
        return d
    def bad_const(s):
        raise Reject()
    def pfloat(s):
        f = float(s)
        if f in (float('inf'), float('-inf')):
            raise Reject()
        return f
    def pint(s):
        i = int(s)
        if -2**63 <= i <= 2**64 - 1:
            return i
        try:
            return float(i)
        except OverflowError:
            raise Reject()
    def has_surrogate(o):
        if isinstance(o, str):
            return any(0xD800 <= ord(c) <= 0xDFFF for c in o)
        if isinstance(o, list):
            return any(has_surrogate(x) for x in o)
        if isinstance(o, dict):
            return any(has_surrogate(k) or has_surrogate(v) for k, v in o.items())
        return False
    REJ = object()
    def verdict(b):
        try:
            s = b.decode('utf-8', 'strict')
        except UnicodeDecodeError:
            return REJ
        if s.startswith(chr(0xFEFF)):
            return REJ
        try:
            o = json.loads(s, object_pairs_hook=no_dups, parse_constant=bad_const,
                           parse_float=pfloat, parse_int=pint)
        except (Reject, ValueError, RecursionError):
            return REJ
        return REJ if has_surrogate(o) else o
    with open(sys.argv[2], 'rb') as f:
        data = f.read()
    out = []
    pos = 0
    while pos < len(data):
        n = int.from_bytes(data[pos:pos + 4], 'little')
        b = data[pos + 4:pos + 4 + n]
        pos += 4 + n
        o = verdict(b)
        out.append('R' if o is REJ else 'A' + json.dumps(o, ensure_ascii=True, separators=(',', ':')))
    with open(sys.argv[3], 'w', encoding='ascii', newline='\n') as g:
        g.write('\n'.join(out) + '\n')
    print('judged', len(out), 'inputs')
elif mode == 'check':
    rng = random.Random(int(sys.argv[2]))
    bad = 0
    total = 0
    with open(sys.argv[3], encoding='utf-8', newline='\n') as f:
        lines = f.read().split('\n')
    for i in range(int(sys.argv[4])):
        expected = rand_value(rng, 4)
        for j in range(5):
            total += 1
            got = json.loads(lines[i * 5 + j])
            if not same(expected, got):
                bad += 1
                if bad < 5:
                    print('mismatch', i, j, repr(expected)[:200], repr(got)[:200])
    print('checked', total, 'mismatches', bad)
    sys.exit(1 if bad else 0)
"#;

fn python() -> Option<Command> {
    let ok = Command::new("python3")
        .args(["-I", "-c", "import json, random, struct"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        println!("python3 with the json module is not available: skipping cross-check");
        return None;
    }
    let mut cmd = Command::new("python3");
    cmd.args(["-I", "-c", SCRIPT]);
    Some(cmd)
}

fn tmp(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("vx-json-{}-{name}", std::process::id()))
}

fn run(mut cmd: Command, args: &[&str]) {
    let out = cmd.args(args).output().expect("python3 failed to start");
    assert!(
        out.status.success(),
        "python3 failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    println!("{}", String::from_utf8_lossy(&out.stdout).trim());
}

fn strings(line: &str) -> Vec<String> {
    match parse(line).unwrap() {
        Value::Array(items) => items.into_iter().map(|v| v.as_str().unwrap().to_string()).collect(),
        other => panic!("expected an array of strings, got {other:?}"),
    }
}

/// Without floats, Python's ASCII output must equal ours byte for byte.
#[test]
fn python_reproduces_our_text_exactly_for_float_free_documents() {
    let Some(py) = python() else { return };
    let (input, output) = (tmp("exact-in.jsonl"), tmp("exact-out.jsonl"));
    let mut rng = Rng(0xC0FFEE);
    let docs: Vec<Value> = (0..400).map(|_| random_value(&mut rng, 5, false)).collect();
    let text: String = docs.iter().map(|d| to_string(d).unwrap() + "\n").collect();
    std::fs::write(&input, text).unwrap();
    run(py, &["redump", input.to_str().unwrap(), output.to_str().unwrap()]);
    let result = std::fs::read_to_string(&output).unwrap();
    let ascii_compact = WriteOptions { ascii_only: true, ..WriteOptions::compact() };
    let ascii_pretty = WriteOptions { ascii_only: true, ..WriteOptions::pretty() };
    let mut n = 0;
    for (doc, line) in docs.iter().zip(result.lines()) {
        let s = strings(line);
        assert_eq!(s[0], to_string_with(doc, &ascii_compact).unwrap());
        assert_eq!(s[1], to_string_with(doc, &ascii_pretty).unwrap());
        assert_eq!(s[2], to_string_with(doc, &WriteOptions::pretty()).unwrap());
        n += 1;
    }
    assert_eq!(n, docs.len());
    let _ = std::fs::remove_file(input);
    let _ = std::fs::remove_file(output);
}

/// With floats, Python's re-dump (its own float repr) must parse back to identical values.
#[test]
fn python_round_trip_preserves_values_with_floats() {
    let Some(py) = python() else { return };
    let (input, output) = (tmp("float-in.jsonl"), tmp("float-out.jsonl"));
    let mut rng = Rng(0xF1047);
    let docs: Vec<Value> = (0..400).map(|_| random_value(&mut rng, 5, true)).collect();
    let text: String = docs.iter().map(|d| to_string(d).unwrap() + "\n").collect();
    std::fs::write(&input, text).unwrap();
    run(py, &["redump", input.to_str().unwrap(), output.to_str().unwrap()]);
    let result = std::fs::read_to_string(&output).unwrap();
    let mut n = 0;
    for (doc, line) in docs.iter().zip(result.lines()) {
        for text in strings(line) {
            let back = parse(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
            assert!(back.is_identical(doc), "python text {text}\nours {}", to_string(doc).unwrap());
        }
        n += 1;
    }
    assert_eq!(n, docs.len());
    let _ = std::fs::remove_file(input);
    let _ = std::fs::remove_file(output);
}

/// Documents generated by Python (independent generator, five dump styles) parse in Rust, and
/// Python reads our compact re-write back to exactly the original objects.
#[test]
fn python_generated_documents_survive_our_parse_and_write() {
    let Some(py) = python() else { return };
    let Some(py2) = python() else { return };
    let count = 300;
    let (generated, ours) = (tmp("gen.jsonl"), tmp("gen-ours.jsonl"));
    run(py, &["generate", "12345", generated.to_str().unwrap(), &count.to_string()]);
    let text = std::fs::read_to_string(&generated).unwrap();
    let mut out = String::new();
    let mut n = 0;
    for line in text.lines() {
        for doc in strings(line) {
            let v = parse(&doc).unwrap_or_else(|e| panic!("{e}: {doc}"));
            out.push_str(&to_string(&v).unwrap());
            out.push('\n');
            n += 1;
        }
    }
    assert_eq!(n, count * 5);
    std::fs::write(&ours, out).unwrap();
    run(py2, &["check", "12345", ours.to_str().unwrap(), &count.to_string()]);
    let _ = std::fs::remove_file(generated);
    let _ = std::fs::remove_file(ours);
}

/// Bytes and tokens that tend to produce interesting parser states when spliced into a document.
const BYTES: &[u8] =
    b"{}[],:\"\\/*-+.eE0123456789tfnu \n\t\r\x00\x1f\x7f\x80\xbf\xc3\xa9\xe2\xed\xa0\xf0\xf4\xff";
const TOKENS: &[&[u8]] = &[
    b"\\u",
    b"\\ud800",
    b"\\udc00",
    b"\\uD83D\\uDE00",
    b"\\uD83D",
    b"1e400",
    b"-0",
    b"0.",
    b".5",
    b"1e",
    b"NaN",
    b"Infinity",
    b"-Infinity",
    b"true",
    b"null",
    b"\xef\xbb\xbf",
    b"01",
    b"1E+2",
    b"\xed\xa0\x80",
    b"\xc0\xaf",
    b"\xf4\x90\x80\x80",
    b"18446744073709551616",
    b"-9223372036854775809",
    b"1e-400",
    b"[]",
    b"{}",
    b"\"a\":",
    b"\"a\":1,",
    b"//",
    b"/*",
];

fn mutate(rng: &mut Rng, text: &[u8]) -> Vec<u8> {
    let mut bytes = text.to_vec();
    for _ in 0..1 + rng.below(3) {
        let len = bytes.len() as u64;
        match rng.below(6) {
            0 if len > 0 => {
                bytes.remove(rng.below(len) as usize);
            }
            1 => bytes.insert(rng.below(len + 1) as usize, BYTES[rng.below(BYTES.len() as u64) as usize]),
            2 if len > 0 => bytes[rng.below(len) as usize] = BYTES[rng.below(BYTES.len() as u64) as usize],
            3 => {
                let at = rng.below(len + 1) as usize;
                let token = TOKENS[rng.below(TOKENS.len() as u64) as usize];
                bytes.splice(at..at, token.iter().copied());
            }
            4 if len > 1 => {
                let a = rng.below(len) as usize;
                let b = (a + 1 + rng.below(8) as usize).min(bytes.len());
                let chunk = bytes[a..b].to_vec();
                let at = rng.below(bytes.len() as u64 + 1) as usize;
                bytes.splice(at..at, chunk);
            }
            _ => bytes.truncate(rng.below(len + 1) as usize),
        }
    }
    bytes
}

/// Differential test of accept/reject decisions: Python's `json` module, wrapped to enforce the
/// RFC 8259 rules this crate documents, judges 60,000 randomly mutated documents (an independent
/// reference for the *rejections*, which the other tests check only for self-consistency).
/// Every verdict must agree, and every accepted document must give an identical value.
#[test]
fn python_agrees_on_accepting_and_rejecting_mutated_input() {
    let Some(py) = python() else { return };
    let (input, output) = (tmp("verdict-in.bin"), tmp("verdict-out.txt"));
    let mut rng = Rng(0xD1FF_0001);
    let docs: Vec<Vec<u8>> = (0..60_000)
        .map(|_| {
            let v = random_value(&mut rng, 3, true);
            let text = if rng.chance(1, 2) { to_string(&v) } else { to_string_pretty(&v) }.unwrap();
            mutate(&mut rng, text.as_bytes())
        })
        .collect();
    let mut blob = Vec::new();
    for d in &docs {
        blob.extend_from_slice(&u32::try_from(d.len()).unwrap().to_le_bytes());
        blob.extend_from_slice(d);
    }
    std::fs::write(&input, blob).unwrap();
    run(py, &["verdict", input.to_str().unwrap(), output.to_str().unwrap()]);
    let result = std::fs::read_to_string(&output).unwrap();
    let lines: Vec<&str> = result.lines().collect();
    assert_eq!(lines.len(), docs.len());
    let (mut accepted, mut rejected) = (0, 0);
    for (doc, line) in docs.iter().zip(&lines) {
        let ours = parse_with(doc, &ParseOptions::strict());
        let shown = String::from_utf8_lossy(doc);
        match (ours, line.strip_prefix('A')) {
            (Ok(v), Some(py_text)) => {
                accepted += 1;
                let theirs = parse(py_text).unwrap();
                assert!(theirs.is_identical(&v), "values differ for {shown:?}: ours {v:?}, python {py_text}");
            }
            (Err(_), None) => rejected += 1,
            (Ok(v), None) => panic!("we accept, python rejects {shown:?} (ours: {v:?})"),
            (Err(e), Some(py_text)) => panic!("we reject ({e}), python accepts {shown:?} as {py_text}"),
        }
    }
    println!("agreed on {accepted} accepted and {rejected} rejected documents");
    assert!(accepted > 3000 && rejected > 30_000, "accepted {accepted}, rejected {rejected}");
    let _ = std::fs::remove_file(input);
    let _ = std::fs::remove_file(output);
}
