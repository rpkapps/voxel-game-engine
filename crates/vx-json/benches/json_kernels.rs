//! vx-json kernel benchmarks for the vx-bench harness (`docs/benchmarks/0005-m0-icount-ll-pins.md`):
//! strict parsing and compact writing of a generated document of about 256 KiB.
//!
//! The document is built in code and written with vx-json's compact writer. It mixes the value
//! kinds of engine configuration and tool output: objects, arrays, integers, floats, booleans,
//! nulls and strings with escapes and non-ASCII text. **Every object has at most
//! [`vx_json::INDEX_THRESHOLD`] (8) members:** larger objects build a hash index keyed by std's
//! `RandomState`, whose probe counts differ from process to process, so their instruction counts
//! would not be a deterministic function of the binary.
//!
//! These kernels allocate. With glibc's default allocator, the instruction count of an iteration
//! depends slightly on the allocator's free-list state left by earlier iterations, so icount can
//! report `ir_exact: false` for them; the record named above measures this and its cause.
//!
//! Always pass `--out` (default output is `docs/benchmarks/results/<id>.jsonl`):
//!
//! ```text
//! <binary> --mode icount --icount-iters 8 --ll 9m,16m,32m --out <file.jsonl>
//! ```

use vx_bench::{Params, Runner, black_box};
use vx_json::{INDEX_THRESHOLD, Map, Value};

// Required by alloc mode; disabled (two relaxed atomic loads per allocator call) otherwise.
#[global_allocator]
static ALLOC: vx_bench::alloc::CountingAlloc = vx_bench::alloc::CountingAlloc::new();

/// Number of entity objects in the generated document (chosen for about 256 KiB of text).
const ENTITIES: usize = 970;
/// Accepted size range of the compact text, checked when the document is generated.
const SIZE_RANGE: std::ops::RangeInclusive<usize> = (240 << 10)..=(272 << 10);

/// Base parameters of every benchmark in this file. `GLIBC_TUNABLES` changes glibc's allocator and
/// with it the instruction counts of allocating code, so when it is set it is recorded as a
/// parameter: the gate then never matches such a record with one measured without it.
fn base_params() -> Params {
    match std::env::var("GLIBC_TUNABLES") {
        Ok(v) => Params::new().str("env_glibc_tunables", &v),
        Err(_) => Params::new(),
    }
}

/// SplitMix64 (a local generator, as in this crate's tests; no dependency on vx-core).
struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// A float in `[-scale, scale)` with 53 random bits, so the writer needs up to 17 digits.
    fn float(&mut self, scale: f64) -> f64 {
        ((self.next() >> 11) as f64 * (1.0 / (1u64 << 53) as f64) * 2.0 - 1.0) * scale
    }
}

const MATERIALS: [&str; 6] = ["stone", "oak", "brick", "slate", "glass", "iron"];
const WORDS: [&str; 12] =
    ["tower", "wall", "gate", "path", "roof", "arch", "stair", "bridge", "well", "keep", "moat", "yard"];

/// An object from `(key, value)` pairs; asserts the member-count bound described in the module docs.
fn obj(members: Vec<(&str, Value)>) -> Value {
    assert!(members.len() <= INDEX_THRESHOLD, "objects must stay at or below INDEX_THRESHOLD members");
    let mut m = Map::new();
    for (k, v) in members {
        m.insert(k, v);
    }
    Value::Object(m)
}

fn entity(rng: &mut SplitMix, id: u64) -> Value {
    let w = |rng: &mut SplitMix| WORDS[rng.below(WORDS.len() as u64) as usize];
    let mut name = format!("{} {} #{id}", w(rng), w(rng));
    match id % 16 {
        // Strings with escapes and non-ASCII text.
        3 => name.push_str(" \"old\" \\ north\tside"),
        7 => name.push_str(" — château über Brücke"),
        11 => name.push_str(" \u{1F3F0} keep\n"),
        _ => {}
    }
    let pos: Vec<Value> = (0..3).map(|_| Value::from(rng.float(4096.0))).collect();
    let tags: Vec<Value> = (0..rng.below(4)).map(|_| Value::from(w(rng))).collect();
    let parent = if id == 0 || rng.below(4) == 0 { Value::Null } else { Value::from(rng.below(id)) };
    let material = obj(vec![
        ("name", Value::from(MATERIALS[rng.below(MATERIALS.len() as u64) as usize])),
        ("hp", Value::from(rng.below(1000) as i64 - 100)),
        ("density", Value::from(rng.float(10.0).abs())),
        ("flammable", Value::from(rng.below(2) == 0)),
    ]);
    obj(vec![
        ("id", Value::from(id)),
        ("name", Value::from(name)),
        ("pos", Value::from(pos)),
        ("rot", Value::from(vec![Value::from(rng.float(3.2)), Value::from(1.0), Value::from(0.0)])),
        ("tags", Value::from(tags)),
        ("parent", parent),
        ("active", Value::from(rng.below(3) != 0)),
        ("material", material),
    ])
}

/// The generated document and its compact text.
fn document() -> (Value, String) {
    let mut rng = SplitMix(0x5EED_0005_0000_0002);
    let entities: Vec<Value> = (0..ENTITIES as u64).map(|id| entity(&mut rng, id)).collect();
    let doc = obj(vec![
        ("format", Value::from("vx-bench/json-kernel")),
        ("version", Value::from(1)),
        ("seed", Value::from(u64::MAX - 12345)),
        ("entities", Value::from(entities)),
    ]);
    let text = vx_json::to_string(&doc).expect("finite document");
    assert!(SIZE_RANGE.contains(&text.len()), "document size {} outside {SIZE_RANGE:?}", text.len());
    // Round trip: the strict parser reads the text back to an identical value.
    let back = vx_json::parse(&text).expect("generated text parses");
    assert!(back.is_identical(&doc), "round trip changed the document");
    (doc, text)
}

fn register(r: &mut Runner) {
    let params = || base_params().uint("entities", ENTITIES as u64).str("text", "compact, about 256 KiB");
    r.bench("json/parse/256KiB", params().str("note", "strict parse; dropping the value is measured"), |b| {
        let (_, text) = document();
        b.iter(|| vx_json::parse(black_box(&text)).expect("valid"));
    });
    r.bench(
        "json/write/256KiB",
        params().str("note", "compact writer; dropping the string is measured"),
        |b| {
            let (doc, text) = document();
            assert_eq!(vx_json::to_string(&doc).expect("finite"), text);
            b.iter(|| vx_json::to_string(black_box(&doc)).expect("finite"));
        },
    );
}

fn main() {
    // `cargo test --benches` and `cargo test --all-targets` build bench targets in the test profile
    // and run them without arguments; vx-bench would then run every benchmark in wall mode and append
    // the results to docs/benchmarks/results/. A debug build run without arguments measures nothing.
    // Release builds (`cargo bench`, docs/benchmarks/0005-m0-icount-ll-pins.md) do not contain this
    // check: it is placed after every panic location of this file, so their code is unchanged.
    #[cfg(debug_assertions)]
    if std::env::args_os().len() <= 1 {
        eprintln!("json_kernels: debug build run without arguments (as `cargo test` does): nothing measured");
        eprintln!(
            "  run `cargo bench -p vx-json --bench json_kernels -- --out <file.jsonl>` or pass options"
        );
        return;
    }
    vx_bench::main(register);
}
