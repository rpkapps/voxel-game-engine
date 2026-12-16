//! Debug CPU preview of the fixture worlds: the first images of the engine's own worlds, drawn
//! through vx-raycast's CPU twin of traversal (mode A, cross-checked against mode V).
//!
//! THIS IS NOT THE RENDERER. The engine's renderer is the GPU path (M3, ADR 0024's milestone
//! plan) and its look is ADR 0023's (M3 to M5). This example draws a deliberately simple DEBUG
//! LOOK (`render.rs`): one flat colour per provisional material id, the entry face's normal, one
//! sun with a hard shadow ray, a hemispherical ambient term, a sky gradient and mild haze. No
//! ambient occlusion, global illumination, smooth surfaces or art direction.
//!
//! ```text
//! preview --world <W-TG | W-RUB-M1 | W-CITY | W-LIT-FORT | W-LIT-CLIFF | W-LIT-FACADE |
//!                  synthetic:floor-box>
//!         --out DIR [--views all | NAME,NAME,...] [--size WxH] [--ss 1..4] [--check-every N]
//!         [--workers N] [--sun AZIMUTH,ELEVATION]
//! ```
//!
//! Defaults: `--views all`, `--size 1280x720`, `--ss 2` (n × n samples per pixel; 2 × 2),
//! `--check-every 4` (every sample of the pixels with `(px + py) % 4 == 0` is also cast in mode V,
//! primary and shadow rays), `--sun 240,35`, `--workers` `vx_jobs::recommended_workers()` (worker
//! threads besides the calling thread, as in `vx_jobs::JobSystem::new`). W-TG-L is refused (6.6 GB
//! peak, 34 min to build). The W-LIT scenes read their assets from `VX_W_LIT_DIR`
//! (`tools/m1/fetch-w-lit.sh`).
//!
//! The views keep their vertical field of view (the fixtures': 59.08°), so the horizontal one
//! follows the aspect ratio: 90.42° at 1280 × 720, 90° at B-AADF-1's 960 × 544. With
//! `--size 960x544 --ss 1` the primary rays of the fixture views and of the box views (a port of
//! the harness's) are B-AADF-1's: the stage C harness's `ViewSpec::aadf_camera` builds the same
//! `PinholeCamera` (tested for the fixture views).
//!
//! For each view it writes `DIR/<world>__<view>.png` and a JSON sidecar `DIR/<world>__<view>.json`
//! (command, git commit, world, view, sun, resolution, samples, hit/miss and shadow counts, the
//! mode V cross-check counts and mismatch examples, the CPU from /proc/cpuinfo, the PNG's
//! SHA-256, the peak RSS so far, and wall times labelled as context only), and prints one JSON
//! line per image. The exit status is 1 if any image has a mode A/V mismatch, a shadow self-hit
//! or a rejected ray (the images are still written), 2 on a usage or input error.

mod render;
mod scenes;
#[cfg(test)]
mod tests;

use render::{Frame, MODE, REFERENCE, Settings, Sun, encode_png, render};
use scenes::{PreviewView, Scene, WorldArg};
use std::path::{Path, PathBuf};
use std::time::Instant;
use vx_bench::json::{Json, ObjBuilder};
use vx_jobs::JobSystem;
use vx_raycast::{Mode, Tracer, VoxelHit};

/// Schema of the sidecar JSON.
const SCHEMA: &str = "vx-raycast-preview/1";
/// The label of every wall time in the sidecars (AGENTS.md §3: VM timings are not results).
const WALL_LABEL: &str = "context only, not a result (shared cloud VM; AGENTS.md §3)";
/// What the images are.
const WHAT: &str = "debug CPU preview (examples/preview): a deliberately simple debug look, \
                    not the engine's renderer (GPU, M3) and not its art direction (ADR 0023)";
/// The camera convention.
const CAMERA: &str = "vx_raycast::PinholeCamera: right-handed, y up, yaw 0 = +z, yaw 90 = +x, \
                      pitch < 0 looks down; pixel (0, 0) top left; image right = fwd x up \
                      (-x at yaw 0)";
/// What the cross-check compares.
const COMPARED: &str = "voxel, entry face and the bits of t (VoxelHit equality), or both misses";
/// Where the sidecar's peak RSS comes from.
const PEAK_RSS_SOURCE: &str = "VmHWM of /proc/self/status when this sidecar was written: the \
                               process's peak so far (world build, mode A side structure and \
                               every render before this sidecar); null where there is no /proc";
/// The defect message.
const DEFECTS: &str = "preview: DEFECTS FOUND (mode A/V mismatches, shadow self-hits or \
                       rejected rays); see the JSON sidecars";

/// The default settings.
const DEFAULTS: Settings = Settings {
    width: 1280,
    height: 720,
    ss: 2,          // 2 × 2 samples per pixel
    check_every: 4, // every sample of every fourth pixel also in mode V
    sun: Sun::DEFAULT,
    keep_samples: false,
};

/// Parsed options.
#[derive(Debug)]
struct Opts {
    world: WorldArg,
    out: PathBuf,
    views: Option<Vec<String>>,
    settings: Settings,
    workers: usize,
}

fn usage(msg: &str) -> ! {
    eprintln!("preview: {msg}");
    eprintln!("usage: preview --world W --out DIR [options]   (see the source header)");
    std::process::exit(2);
}

/// `v` parsed as a `T`, or a usage error naming option `a`.
fn number<T: std::str::FromStr>(a: &str, v: &str) -> T {
    v.trim().parse::<T>().unwrap_or_else(|_| usage(&format!("{a}: not a number: {v}")))
}

/// `v` split at `sep` into two parts, or a usage error `msg`.
fn pair<'v>(v: &'v str, sep: char, msg: &str) -> (&'v str, &'v str) {
    v.split_once(sep).unwrap_or_else(|| usage(msg))
}

fn parse(args: &[String]) -> Opts {
    let mut world = None;
    let mut out = None;
    let mut views = None;
    let mut s = DEFAULTS;
    let mut workers = vx_jobs::recommended_workers();
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().unwrap_or_else(|| usage(&format!("{a} needs a value")));
        match a.as_str() {
            "--world" => world = Some(WorldArg::parse(&val()).unwrap_or_else(|e| usage(&e))),
            "--out" => out = Some(PathBuf::from(val())),
            "--views" => {
                let v = val();
                views = (v != "all").then(|| v.split(',').map(str::to_string).collect());
            }
            "--size" => {
                let v = val();
                let (w, h) = pair(&v, 'x', "--size WxH");
                (s.width, s.height) = (number(a, w), number(a, h));
            }
            "--ss" => s.ss = number(a, &val()),
            "--check-every" => s.check_every = number(a, &val()),
            "--workers" => workers = number(a, &val()),
            "--sun" => {
                let v = val();
                let (az, el) = pair(&v, ',', "--sun AZIMUTH,ELEVATION");
                s.sun = Sun { azimuth_deg: number(a, az), elevation_deg: number(a, el) };
            }
            _ => usage(&format!("unknown argument {a}")),
        }
    }
    if s.width == 0 || s.height == 0 || !(1..=4).contains(&s.ss) {
        usage("--size needs positive sides and --ss 1 to 4");
    }
    let el = s.sun.elevation_deg;
    if !(el > 0.0 && el < 90.0) || !s.sun.azimuth_deg.is_finite() {
        usage("--sun needs a finite azimuth and an elevation in (0, 90) degrees");
    }
    Opts {
        world: world.unwrap_or_else(|| usage("--world is required")),
        out: out.unwrap_or_else(|| usage("--out is required")),
        views,
        settings: s,
        workers,
    }
}

/// A JSON array of integers.
fn ints(v: &[i32]) -> Json {
    Json::Arr(v.iter().map(|&x| Json::i64(i64::from(x))).collect())
}

/// A JSON array of f32 values.
fn floats(v: &[f32]) -> Json {
    Json::Arr(v.iter().map(|&x| Json::f64(f64::from(x))).collect())
}

/// A wall time with its label.
fn wall(seconds: f64) -> Json {
    ObjBuilder::new().put("value", Json::f64(seconds)).put("label", Json::str(WALL_LABEL)).build()
}

/// The CPU from /proc/cpuinfo (vx-bench's parser; "unknown" where there is none).
fn cpu_json() -> Json {
    let m = vx_bench::machine::machine();
    ObjBuilder::new()
        .put("source", Json::str("/proc/cpuinfo (vx_bench::machine)"))
        .put("model_name", Json::str(m.cpu))
        .put("cpu_id", Json::str(m.cpu_id))
        .put("logical_cpus", Json::u64(u64::from(m.cores)))
        .build()
}

fn hit_json(h: &Option<VoxelHit>) -> Json {
    match h {
        None => Json::Null,
        Some(h) => ObjBuilder::new()
            .put("voxel", ints(&h.voxel.to_array()))
            .put("face", Json::u64(u64::from(h.face)))
            .put("t_bits", Json::str(format!("{:#010x}", h.t.to_bits())))
            .put("t", Json::f64(f64::from(h.t)))
            .build(),
    }
}

/// Everything about one image that is not in the frame itself.
struct ImageInfo<'a> {
    world: WorldArg,
    seed: Option<u64>,
    view: &'a PreviewView,
    png_name: String,
    png_sha256: String,
    render_wall_s: f64,
}

/// The sidecar's `view` object.
fn view_json(view: &PreviewView, s: &Settings) -> Json {
    let cam = &view.cam;
    ObjBuilder::new()
        .put("name", Json::str(view.name.clone()))
        .put("source", Json::str(view.source))
        .put("eye_voxels", Json::f64_array(&cam.eye))
        .put("yaw_deg", Json::f64(cam.yaw_deg))
        .put("pitch_deg", Json::f64(cam.pitch_deg))
        .put("vfov_deg", Json::f64(cam.vfov_deg))
        .put("hfov_deg", Json::f64(cam.hfov_deg(s.width, s.height)))
        .put("camera", Json::str(CAMERA))
        .build()
}

/// The sidecar's `cross_check` object.
fn cross_check_json(f: &Frame, check_every: u32) -> Json {
    let st = &f.stats;
    let examples = st.examples.iter().map(|e| {
        ObjBuilder::new()
            .put("pixel", Json::Arr(e.pixel.iter().map(|&x| Json::u64(u64::from(x))).collect()))
            .put("sample", Json::u64(u64::from(e.sample)))
            .put("ray", Json::str(e.ray.name()))
            .put("cell", ints(&e.cast.cell.to_array()))
            .put("frac", floats(&e.cast.frac.to_array()))
            .put("dir", floats(&e.cast.dir.to_array()))
            .put("mode_a", hit_json(&e.mode_a))
            .put("mode_v", hit_json(&e.mode_v))
            .build()
    });
    let subset = match check_every {
        0 => "none".to_string(),
        1 => "every sample of every pixel; primary and shadow rays".to_string(),
        n => format!(
            "every sample of the pixels with (px + py) % {n} == 0; primary and shadow \
             rays"
        ),
    };
    ObjBuilder::new()
        .put("mode", Json::str(MODE.name()))
        .put("reference", Json::str(REFERENCE.name()))
        .put("compared", Json::str(COMPARED))
        .put("subset", Json::str(subset))
        .put("primary_checked", Json::u64(st.primary_checked))
        .put("primary_mismatches", Json::u64(st.primary_mismatches))
        .put("shadow_checked", Json::u64(st.shadow_checked))
        .put("shadow_mismatches", Json::u64(st.shadow_mismatches))
        .put("examples", Json::Arr(examples.collect()))
        .build()
}

/// The sidecar record of one image.
fn sidecar(o: &Opts, run: &Json, info: &ImageInfo<'_>, f: &Frame) -> Json {
    let s = &o.settings;
    let st = &f.stats;
    let sun = ObjBuilder::new()
        .put("azimuth_deg", Json::f64(s.sun.azimuth_deg))
        .put("elevation_deg", Json::f64(s.sun.elevation_deg))
        .put("dir_to_sun_f32", floats(&s.sun.dir().to_array()))
        .put("note", Json::str("chosen by the preview (the fixture views carry no sun)"))
        .build();
    let counts = ObjBuilder::new()
        .put("primary_rays", Json::u64(st.primary_rays))
        .put("hits", Json::u64(st.hits))
        .put("misses", Json::u64(st.misses))
        .put("start_voxel_hits", Json::u64(st.start_voxel_hits))
        .put("unknown_material_hits", Json::u64(st.unknown_material_hits))
        .put("facing_away_from_sun", Json::u64(st.facing_away))
        .put("shadow_rays", Json::u64(st.shadow_rays))
        .put("shadowed", Json::u64(st.shadowed))
        .put("shadow_self_hits", Json::u64(st.shadow_self_hits))
        .put("invalid_rays", Json::u64(st.invalid_rays))
        .put("clipped_samples", Json::u64(st.clipped_samples))
        .build();
    let sampling = format!(
        "{0} x {0} ordered grid at the sub-pixel centres (PinholeCamera of {1} x {2}), box \
         filter in linear RGB, then 8-bit sRGB",
        s.ss,
        s.width * s.ss,
        s.height * s.ss
    );
    let resolution = Json::Arr(vec![Json::u64(u64::from(s.width)), Json::u64(u64::from(s.height))]);
    ObjBuilder::new()
        .put("schema", Json::str(SCHEMA))
        .put("what", Json::str(WHAT))
        .put("run", run.clone())
        .put("world", Json::str(info.world.name()))
        .put("seed", info.seed.map_or(Json::Null, Json::u64))
        .put("view", view_json(info.view, s))
        .put("sun", sun)
        .put("resolution", resolution)
        .put("samples_per_pixel", Json::u64(u64::from(s.ss * s.ss)))
        .put("sampling", Json::str(sampling))
        .put("traversal_mode", Json::str(MODE.name()))
        .put("t_max", Json::str("+inf (primary and shadow rays)"))
        .put("counts", counts)
        .put("cross_check", cross_check_json(f, s.check_every))
        .put("png", Json::str(info.png_name.clone()))
        .put("png_sha256", Json::str(info.png_sha256.clone()))
        .put("render_wall_s", wall(info.render_wall_s))
        .put("memory", memory_json())
        .build()
}

/// The process's peak resident set size so far (VmHWM), or null where there is no /proc.
fn memory_json() -> Json {
    let peak = vx_fixtures::stats::peak_rss_bytes();
    ObjBuilder::new()
        .put("peak_rss_bytes", peak.map_or(Json::Null, Json::u64))
        .put("source", Json::str(PEAK_RSS_SOURCE))
        .build()
}

/// Writes `bytes` to `path`, or exits with status 2.
fn write_file(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap_or_else(|e| {
        eprintln!("preview: cannot write {}: {e}", path.display());
        std::process::exit(2)
    });
}

/// The views named in `names` (all views if `None`), or a usage error.
fn select<'v>(
    world: WorldArg,
    views: &'v [PreviewView],
    names: &Option<Vec<String>>,
) -> Vec<&'v PreviewView> {
    let Some(names) = names else { return views.iter().collect() };
    let find = |n: &String| {
        views.iter().find(|v| &v.name == n).unwrap_or_else(|| {
            let all: Vec<&str> = views.iter().map(|v| v.name.as_str()).collect();
            usage(&format!("{} has no view {n:?} (views: {})", world.name(), all.join(", ")))
        })
    };
    names.iter().map(find).collect()
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let o = parse(&argv);
    std::fs::create_dir_all(&o.out)
        .unwrap_or_else(|e| usage(&format!("cannot create {}: {e}", o.out.display())));
    let jobs = JobSystem::new(o.workers);
    let t0 = Instant::now();
    let Scene { world, seed, views } = scenes::build(o.world, &jobs).unwrap_or_else(|e| {
        eprintln!("preview: {e}");
        std::process::exit(2)
    });
    let build_s = t0.elapsed().as_secs_f64();
    let t1 = Instant::now();
    let tracer = Tracer::with_modes(&world, &[Mode::A]);
    let tracer_s = t1.elapsed().as_secs_f64();
    let selected = select(o.world, &views, &o.views);
    let git = vx_bench::machine::git_info(Path::new(env!("CARGO_MANIFEST_DIR"))).to_json();
    let run = ObjBuilder::new()
        .put("command", Json::str(argv.join(" ")))
        .put("git", git)
        .put("date_utc", Json::str(vx_bench::machine::now_utc()))
        .put("cpu", cpu_json())
        .put("workers", Json::u64(o.workers as u64))
        .put("world_build_wall_s", wall(build_s))
        .put("mode_a_side_structure_build_wall_s", wall(tracer_s))
        .build();
    let mut defects = false;
    for view in selected {
        let t = Instant::now();
        let frame = render(&tracer, &view.cam, &o.settings, &jobs);
        let render_wall_s = t.elapsed().as_secs_f64();
        let png = encode_png(&frame);
        let stem = format!("{}__{}", o.world.name(), view.name);
        let png_name = format!("{stem}.png");
        write_file(&o.out.join(&png_name), &png);
        let png_sha256 = vx_fixtures::sha256::hex(&vx_fixtures::sha256::sha256(&png));
        let info = ImageInfo { world: o.world, seed, view, png_name, png_sha256, render_wall_s };
        let rec = sidecar(&o, &run, &info, &frame);
        write_file(&o.out.join(format!("{stem}.json")), (rec.to_pretty() + "\n").as_bytes());
        let st = &frame.stats;
        defects |= st.has_defects();
        let line = ObjBuilder::new()
            .put("png", Json::str(o.out.join(&info.png_name).display().to_string()))
            .put("hits", Json::u64(st.hits))
            .put("misses", Json::u64(st.misses))
            .put("shadowed", Json::u64(st.shadowed))
            .put("checked", Json::u64(st.primary_checked + st.shadow_checked))
            .put("mismatches", Json::u64(st.primary_mismatches + st.shadow_mismatches))
            .put("shadow_self_hits", Json::u64(st.shadow_self_hits))
            .put("invalid_rays", Json::u64(st.invalid_rays))
            .put("clipped_samples", Json::u64(st.clipped_samples))
            .build();
        println!("{}", line.to_compact());
    }
    if defects {
        eprintln!("{DEFECTS}");
        std::process::exit(1);
    }
}
