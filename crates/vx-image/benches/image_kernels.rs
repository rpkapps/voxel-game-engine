//! vx-image kernel benchmarks for the vx-bench harness (`docs/benchmarks/0005-m0-icount-ll-pins.md`):
//! PNG encode and decode of a generated 256x256 RGBA8 image, and raw DEFLATE compression and
//! decompression of 1 MiB of generated mixed data.
//!
//! Inputs are generated with integer arithmetic only, so they are identical on every platform.
//! Each benchmark checks a lossless round trip of its data once, before `iter` (outside the
//! measurement).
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
use vx_image::deflate::{self, Strategy};
use vx_image::png::{self, ColorType, EncodeOptions, FilterStrategy};

// Required by alloc mode; disabled (two relaxed atomic loads per allocator call) otherwise.
#[global_allocator]
static ALLOC: vx_bench::alloc::CountingAlloc = vx_bench::alloc::CountingAlloc::new();

const W: u32 = 256;
const H: u32 = 256;
/// Size of the mixed DEFLATE input.
const MIXED_LEN: usize = 1 << 20;
/// DEFLATE level of the "level 6" benchmarks (zlib's default level).
const LEVEL: u8 = 6;

/// Base parameters of every benchmark in this file. `GLIBC_TUNABLES` changes glibc's allocator and
/// with it the instruction counts of allocating code, so when it is set it is recorded as a
/// parameter: the gate then never matches such a record with one measured without it.
fn base_params() -> Params {
    match std::env::var("GLIBC_TUNABLES") {
        Ok(v) => Params::new().str("env_glibc_tunables", &v),
        Err(_) => Params::new(),
    }
}

fn hash32(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

/// A render-like 256x256 RGBA8 image: a vertical sky gradient, a sun disc, a checkered ground with
/// a distance gradient, three shaded boxes, +-2 LSB hash grain on the lower third (like a noisy
/// path-traced region) and an alpha channel that is opaque except for a soft vignette band.
fn image() -> Vec<u8> {
    let (w, h) = (W as i32, H as i32);
    let mut img = Vec::with_capacity((W * H * 4) as usize);
    let boxes: [(i32, i32, i32, i32, [i32; 3]); 3] = [
        (20, 120, 70, 60, [160, 110, 70]),
        (110, 100, 60, 90, [120, 130, 140]),
        (185, 130, 55, 50, [90, 140, 80]),
    ];
    for y in 0..h {
        for x in 0..w {
            let mut c = if y < 110 {
                // Sky: linear gradient, plus a sun disc of radius 14 at (200, 30).
                let t = y * 256 / 110;
                let mut s = [70 + (115 * t) / 256, 120 + (90 * t) / 256, 200 + (40 * t) / 256];
                let (dx, dy) = (x - 200, y - 30);
                if dx * dx + dy * dy < 14 * 14 {
                    s = [255, 244, 214];
                }
                s
            } else {
                // Ground: perspective-like checker, darker towards the bottom.
                let depth = y - 109;
                let tile = ((x * 16 / (depth + 16)) + (256 / depth)) & 1;
                let base = if tile == 0 { [96, 120, 70] } else { [84, 108, 62] };
                let shade = 180 + depth / 2;
                [base[0] * shade / 256, base[1] * shade / 256, base[2] * shade / 256]
            };
            for &(bx, by, bw, bh, col) in &boxes {
                if x >= bx && x < bx + bw && y >= by && y < by + bh {
                    // Lit from the left: brightness falls off across the box.
                    let shade = 256 - (x - bx) * 96 / bw;
                    c = [col[0] * shade / 256, col[1] * shade / 256, col[2] * shade / 256];
                }
            }
            if y >= 2 * h / 3 {
                for (k, v) in c.iter_mut().enumerate() {
                    let n = hash32((y as u32) << 18 ^ (x as u32) << 2 ^ k as u32) % 5;
                    *v += n as i32 - 2;
                }
            }
            let edge = x.min(y).min(w - 1 - x).min(h - 1 - y);
            let alpha = if edge < 12 { 140 + edge * 9 } else { 255 };
            img.extend(c.iter().map(|&v| v.clamp(0, 255) as u8));
            img.push(alpha as u8);
        }
    }
    img
}

/// 1 MiB of mixed data in 4 KiB blocks. The kind of each block is chosen by a hash of its index,
/// with weights 8 : 5 : 4 : 3 (the realised fractions over the 256 blocks differ slightly):
/// - text built from a 24-word vocabulary (LZ77-friendly);
/// - little-endian 16-byte records (id, position, material) with small deltas;
/// - runs of a few material bytes, like run-length-friendly voxel data;
/// - pseudo-random bytes (incompressible).
fn mixed() -> Vec<u8> {
    const WORDS: [&str; 24] = [
        "voxel", "brick", "tower", "stone", "the", "of", "and", "roof", "wall", "light", "shadow", "river",
        "castle", "bridge", "path", "moss", "oak", "slate", "window", "door", "arch", "garden", "lantern",
        "rubble",
    ];
    let mut out = Vec::with_capacity(MIXED_LEN);
    let mut block = 0u32;
    while out.len() < MIXED_LEN {
        let end = (out.len() + 4096).min(MIXED_LEN);
        let kind = hash32(block ^ 0xB10C) % 20;
        let mut i = 0u32;
        while out.len() < end {
            let r = hash32(block.wrapping_mul(0x1_0001) ^ i);
            match kind {
                0..=7 => {
                    out.extend_from_slice(WORDS[(r % 24) as usize].as_bytes());
                    out.push(if r.is_multiple_of(13) { b'.' } else { b' ' });
                }
                8..=12 => {
                    let id = block * 256 + i;
                    out.extend_from_slice(&id.to_le_bytes());
                    for axis in 0..3u32 {
                        let p = (id as i32 / 7 + (hash32(r ^ axis) % 9) as i32 - 4) as i16;
                        out.extend_from_slice(&p.to_le_bytes());
                    }
                    out.extend_from_slice(&[(r % 6) as u8, 0, (r >> 8) as u8 & 3, 0xFF, 0, 0]);
                }
                13..=16 => {
                    let run = 1 + (r % 64) as usize;
                    out.extend(std::iter::repeat_n(b"\x00\x01\x02\x07"[(r >> 8) as usize % 4], run));
                }
                _ => out.extend_from_slice(&r.to_le_bytes()),
            }
            i += 1;
        }
        out.truncate(end);
        block += 1;
    }
    out
}

fn register(r: &mut Runner) {
    let level6 =
        EncodeOptions { level: LEVEL, strategy: Strategy::Default, filter: FilterStrategy::Adaptive };
    let img_params =
        || base_params().uint("width", u64::from(W)).uint("height", u64::from(H)).str("color", "rgba8");
    // Encodes with the given options and checks that the PNG decodes back to the image.
    let encode_checked = |img: &[u8], opts: &EncodeOptions| {
        let file = png::encode8(W, H, ColorType::Rgba, img, opts).expect("encode");
        assert_eq!(png::decode(&file).expect("decode").to_rgba8().expect("rgba8"), img, "PNG round trip");
        file
    };

    r.bench(
        "png/encode/level6",
        img_params()
            .uint("level", u64::from(LEVEL))
            .str("strategy", "default (LZ77, lazy)")
            .str("filter", "adaptive"),
        |b| {
            let img = image();
            encode_checked(&img, &level6);
            b.iter(|| png::encode8(W, H, ColorType::Rgba, black_box(&img), &level6).expect("encode"));
        },
    );
    r.bench(
        "png/encode/default-options",
        img_params()
            .uint("level", u64::from(png::DEFAULT_LEVEL))
            .str("strategy", "rle")
            .str("filter", "adaptive"),
        |b| {
            let img = image();
            let opts = EncodeOptions::default();
            encode_checked(&img, &opts);
            b.iter(|| png::encode8(W, H, ColorType::Rgba, black_box(&img), &opts).expect("encode"));
        },
    );
    r.bench("png/decode/level6", img_params().str("input", "png/encode/level6 output"), |b| {
        let file = encode_checked(&image(), &level6);
        b.iter(|| png::decode(black_box(&file)).expect("decode"));
    });

    let mixed_params =
        || base_params().uint("bytes", MIXED_LEN as u64).str("data", "mixed: text/records/runs/random");
    r.bench("deflate/compress/level6-1MiB", mixed_params().uint("level", u64::from(LEVEL)), |b| {
        let data = mixed();
        let packed = deflate::compress(&data, LEVEL);
        assert_eq!(
            deflate::decompress(&packed, MIXED_LEN).expect("inflate").data,
            data,
            "DEFLATE round trip"
        );
        b.iter(|| deflate::compress(black_box(&data), LEVEL));
    });
    r.bench("deflate/decompress/level6-1MiB", mixed_params().uint("level", u64::from(LEVEL)), |b| {
        let data = mixed();
        let packed = deflate::compress(&data, LEVEL);
        assert_eq!(
            deflate::decompress(&packed, MIXED_LEN).expect("inflate").data,
            data,
            "DEFLATE round trip"
        );
        b.iter(|| deflate::decompress(black_box(&packed), MIXED_LEN).expect("inflate"));
    });
}

fn main() {
    // `cargo test --benches` and `cargo test --all-targets` build bench targets in the test profile
    // and run them without arguments; vx-bench would then run every benchmark in wall mode and append
    // the results to docs/benchmarks/results/. A debug build run without arguments measures nothing.
    // Release builds (`cargo bench`, docs/benchmarks/0005-m0-icount-ll-pins.md) do not contain this
    // check: it is placed after every panic location of this file, so their code is unchanged.
    #[cfg(debug_assertions)]
    if std::env::args_os().len() <= 1 {
        eprintln!(
            "image_kernels: debug build run without arguments (as `cargo test` does): nothing measured"
        );
        eprintln!(
            "  run `cargo bench -p vx-image --bench image_kernels -- --out <file.jsonl>` or pass options"
        );
        return;
    }
    vx_bench::main(register);
}
