//! PNG encode benchmark on a synthetic 1280x720 RGBA8 frame.
//!
//! Run: `cargo run --release -p vx-image --example png_bench [-- --runs N]`
//!
//! It encodes two deterministic frames, "smooth" (a rasterised-look render: sky gradient, sun,
//! shaded voxel boxes, a perspective checkered ground with fog) and "grain" (the same frame plus
//! +-2 LSB per-channel hash noise, like a noisy path-traced frame), with every zlib level 0..=9
//! (strategy `Default`) and with the `Rle` and `HuffmanOnly` strategies (level 6). The default
//! [`EncodeOptions`] are level 6 with `Rle`. For each configuration it reports min and median
//! wall time over the runs (configurations are timed round-robin after one warm-up encode each)
//! and the PNG size, and checks that the PNG decodes back to the input. It also reports the
//! decode time of the default-options PNG.
//!
//! When `python3` is available it also compresses the *same* filtered scanline bytes (the
//! exact zlib input of our IDAT stream; the adaptive filter does not depend on the level) with
//! Python's `zlib.compress(data, 6)` and reports the sizes of our default and level-6 zlib
//! streams relative to it, plus Python's best-of-runs compress time. Output is one JSON object.

use std::process::Command;
use std::time::Instant;
use vx_image::deflate::Strategy;
use vx_image::png::{self, ColorType, EncodeOptions};
use vx_image::zlib;

const W: usize = 1280;
const H: usize = 720;

fn hash(x: u32, y: u32, c: u32) -> u32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ c.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h
}

/// Deterministic render-like frame. `grain` adds +-2 LSB noise per channel.
fn frame(grain: bool) -> Vec<u8> {
    let mut img = vec![0u8; W * H * 4];
    let horizon = H as f32 * 0.45;
    let sky_top = [70.0f32, 120.0, 200.0];
    let sky_hor = [185.0f32, 210.0, 240.0];
    let fog = sky_hor;
    // Screen-space voxel boxes: (x, y, w, h, depth, base colour).
    let boxes: [(f32, f32, f32, f32, f32, [f32; 3]); 6] = [
        (150.0, 300.0, 180.0, 160.0, 50.0, [160.0, 110.0, 70.0]),
        (420.0, 360.0, 120.0, 120.0, 40.0, [120.0, 130.0, 140.0]),
        (640.0, 250.0, 260.0, 240.0, 70.0, [90.0, 140.0, 80.0]),
        (980.0, 330.0, 150.0, 170.0, 45.0, [170.0, 160.0, 120.0]),
        (60.0, 520.0, 220.0, 140.0, 60.0, [110.0, 80.0, 60.0]),
        (860.0, 540.0, 300.0, 130.0, 55.0, [140.0, 140.0, 150.0]),
    ];
    for y in 0..H {
        for x in 0..W {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut c = if fy < horizon {
                let t = fy / horizon;
                let mut s = [0.0f32; 3];
                for k in 0..3 {
                    s[k] = sky_top[k] + (sky_hor[k] - sky_top[k]) * t;
                }
                // Sun with a soft glow.
                let (dx, dy) = (fx - 1000.0, fy - 120.0);
                let d = (dx * dx + dy * dy).sqrt();
                let glow = if d < 40.0 { 1.0 } else { (40.0 / d).powi(2) };
                for v in s.iter_mut() {
                    *v += (255.0 - *v) * glow;
                }
                s
            } else {
                // Perspective ground plane with a checker of 1 m tiles and distance fog.
                let dy = fy - horizon + 1.0;
                let z = 600.0 / dy;
                let wx = (fx - W as f32 / 2.0) * z / 300.0;
                let tile = ((wx.floor() as i64 + z.floor() as i64) & 1) == 0;
                let base = if tile { [96.0f32, 120.0, 70.0] } else { [84.0f32, 108.0, 62.0] };
                let shade = 0.7 + 0.3 * (1.0 - (z / 60.0).min(1.0));
                let f = (z / 80.0).min(1.0);
                let mut s = [0.0f32; 3];
                for k in 0..3 {
                    s[k] = base[k] * shade * (1.0 - f) + fog[k] * f;
                }
                s
            };
            for &(bx, by, bw, bh, depth, col) in &boxes {
                // Front face, plus a top face and a right side face sheared by `depth`.
                let front = fx >= bx && fx < bx + bw && fy >= by && fy < by + bh;
                let top = fy >= by - depth && fy < by && {
                    let shift = by - fy;
                    fx >= bx + shift && fx < bx + bw + shift
                };
                let side = fx >= bx + bw && fx < bx + bw + depth && {
                    let shift = fx - (bx + bw);
                    fy >= by - shift && fy < by + bh - shift
                };
                let lit = if front {
                    // Lambert-ish vertical gradient on the front face.
                    Some(0.75 + 0.15 * (1.0 - (fy - by) / bh))
                } else if top {
                    Some(1.0)
                } else if side {
                    Some(0.55)
                } else {
                    None
                };
                if let Some(l) = lit {
                    for k in 0..3 {
                        c[k] = col[k] * l;
                    }
                }
            }
            let o = (y * W + x) * 4;
            for k in 0..3 {
                let mut v = c[k];
                if grain {
                    v += (hash(x as u32, y as u32, k as u32) % 5) as f32 - 2.0;
                }
                img[o + k] = v.round().clamp(0.0, 255.0) as u8;
            }
            img[o + 3] = 255;
        }
    }
    img
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// Concatenated IDAT payloads of a PNG.
fn idat_stream(png_bytes: &[u8]) -> Vec<u8> {
    let mut z = Vec::new();
    for c in png::chunks(png_bytes).expect("signature") {
        let c = c.expect("chunk");
        if c.kind == *b"IDAT" {
            z.extend_from_slice(c.data);
        }
    }
    z
}

fn python_zlib6(data: &[u8], runs: usize) -> Option<(usize, f64)> {
    let path = std::env::temp_dir().join(format!("vx_image_bench_{}.bin", std::process::id()));
    std::fs::write(&path, data).ok()?;
    let script = format!(
        "import sys, time, zlib\n\
         d = open(sys.argv[1], 'rb').read()\n\
         best = 1e9\n\
         for _ in range({runs}):\n\
         \x20   t = time.perf_counter(); c = zlib.compress(d, 6); best = min(best, time.perf_counter() - t)\n\
         print(len(c), best * 1000.0)\n"
    );
    let out = Command::new("python3").arg("-c").arg(&script).arg(&path).output().ok();
    let _ = std::fs::remove_file(&path);
    let out = out?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8(out.stdout).ok()?;
    let mut it = s.split_whitespace();
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

fn main() {
    let mut runs = 15usize;
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--runs") {
        runs = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(runs).max(1);
    }
    let cpu = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name"))
                .map(|l| l.split(':').nth(1).unwrap_or("").trim().to_string())
        })
        .unwrap_or_else(|| "unknown".into());
    println!("{{");
    println!("  \"benchmark\": \"vx-image png encode, {W}x{H} RGBA8, adaptive filter\",");
    println!("  \"cpu\": \"{cpu}\",");
    println!("  \"runs\": {runs},");
    println!("  \"raw_bytes\": {},", W * H * 4);
    println!("  \"default\": \"level {} {:?}\",", png::DEFAULT_LEVEL, png::DEFAULT_STRATEGY);
    println!("  \"frames\": [");
    let names = ["smooth", "grain"];
    for (fi, name) in names.iter().enumerate() {
        let img = frame(fi == 1);
        println!("    {{\"frame\": \"{name}\", \"levels\": [");
        let configs: Vec<(String, u8, Strategy)> = (0..=9u8)
            .map(|l| (format!("level {l}"), l, Strategy::Default))
            .chain([
                ("rle".to_string(), 6, Strategy::Rle),
                ("huffman-only".to_string(), 6, Strategy::HuffmanOnly),
            ])
            .collect();
        let opts: Vec<EncodeOptions> = configs
            .iter()
            .map(|&(_, level, strategy)| EncodeOptions { level, strategy, ..EncodeOptions::default() })
            .collect();
        let encode =
            |o: &EncodeOptions| png::encode8(W as u32, H as u32, ColorType::Rgba, &img, o).expect("encode");
        // Warm-up, then round-robin over the configurations so that transient machine noise
        // (this is a shared VM) spreads over all of them instead of biasing one.
        let mut outs: Vec<Vec<u8>> = opts.iter().map(&encode).collect();
        let mut times = vec![Vec::with_capacity(runs); configs.len()];
        for _ in 0..runs {
            for (ci, o) in opts.iter().enumerate() {
                let t = Instant::now();
                outs[ci] = encode(o);
                times[ci].push(t.elapsed().as_secs_f64() * 1000.0);
            }
        }
        for (ci, (cname, _, _)) in configs.iter().enumerate() {
            let out = &outs[ci];
            let dec = png::decode(out).expect("decode");
            assert_eq!(dec.samples, vx_image::Samples::U8(img.clone()), "round trip failed");
            let min = times[ci].iter().copied().fold(f64::INFINITY, f64::min);
            let med = median(&mut times[ci]);
            let comma = if ci + 1 < configs.len() { "," } else { "" };
            println!(
                "      {{\"config\": \"{cname}\", \"encode_ms_min\": {min:.2}, \"encode_ms_median\": {med:.2}, \"png_bytes\": {}, \"ratio_vs_raw\": {:.4}}}{comma}",
                out.len(),
                out.len() as f64 / (W * H * 4) as f64
            );
        }
        // Decode time of the default-options PNG.
        let ours = png::encode8(W as u32, H as u32, ColorType::Rgba, &img, &EncodeOptions::default())
            .expect("encode");
        let mut dt = Vec::with_capacity(runs);
        for _ in 0..runs {
            let t = Instant::now();
            let d = png::decode(&ours).expect("decode");
            dt.push(t.elapsed().as_secs_f64() * 1000.0);
            std::hint::black_box(d);
        }
        let dmin = dt.iter().copied().fold(f64::INFINITY, f64::min);
        let dmed = median(&mut dt);
        // Same zlib input as our default IDAT stream, compressed by Python's zlib level 6.
        let z = idat_stream(&ours);
        let filtered = zlib::decompress(&z).expect("our IDAT stream");
        let ours6 = zlib::compress(&filtered, 6);
        let py = python_zlib6(&filtered, runs.min(5));
        let comma = if fi + 1 < names.len() { "," } else { "" };
        let common = format!(
            "\"decode_default_ms_min\": {dmin:.2}, \"decode_default_ms_median\": {dmed:.2}, \"zlib_input_bytes\": {}, \"ours_default_zlib_bytes\": {}, \"ours_level6_zlib_bytes\": {}",
            filtered.len(),
            z.len(),
            ours6.len()
        );
        match py {
            Some((py_len, py_ms)) => println!(
                "    ], {common}, \"python_zlib6_bytes\": {py_len}, \"python_zlib6_ms_best\": {py_ms:.2}, \"ours_default_over_python6\": {:.4}, \"ours_level6_over_python6\": {:.4}}}{comma}",
                z.len() as f64 / py_len as f64,
                ours6.len() as f64 / py_len as f64
            ),
            None => {
                println!("    ], {common}, \"python_zlib6\": \"not measured (python3 unavailable)\"}}{comma}")
            }
        }
    }
    println!("  ]");
    println!("}}");
}
