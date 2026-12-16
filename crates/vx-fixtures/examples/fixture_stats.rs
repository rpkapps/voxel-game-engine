//! Builds one fixture world and prints its statistics as JSON (inputs to B-REP-1 and B-ID-1:
//! counts of the representation, not benchmark results).
//!
//! ```text
//! cargo run --release -p vx-fixtures --example fixture_stats -- <W-TG|W-RUB-M1|W-CITY|W-TG-L>
//!     [--seed N] [--workers N] [--surface] [--compact]
//! cargo run --release -p vx-fixtures --example fixture_stats -- <W-LIT-FORT|W-LIT-CLIFF|W-LIT-FACADE>
//!     [--assets DIR] [--offset X,Y,Z] [--workers N] [--surface] [--compact]
//! ```
//!
//! * `--assets DIR`: the W-LIT asset directory (`tools/m1/fetch-w-lit.sh DIR`); default
//!   `$VX_W_LIT_DIR`. The W-LIT scenes have no seed; their output adds a `w_lit` object (files,
//!   SHA-256, material table, placement, shell and interior voxel counts).
//! * `--offset X,Y,Z` (W-LIT only): the placement offset in voxels per axis, each 0 or 0.5
//!   (`vx_fixtures::voxelize::place_offset`; default 0, the fixtures' placement), to measure the
//!   placement's effect (record 0011). Printed as `w_lit.placement_offset_voxels`.
//! * `--workers N`: job-system worker threads besides the calling thread (default: available
//!   parallelism − 1). The content never depends on it.
//! * `--surface`: also run `VoxelWorld::stats()` for the surface-voxel count (slow: visits every
//!   non-empty voxel's neighbours).
//! * `--compact`: one-line JSON instead of pretty-printed.
//!
//! The peak resident set size is `VmHWM` of `/proc/self/status` (Linux; "not measured"
//! elsewhere) over the whole process, so run one fixture per process.

use std::process::{Command, ExitCode};
use std::time::Instant;

use vx_fixtures::lit::{LitFixture, LitScene};
use vx_fixtures::stats::{WorldCounts, current_rss_bytes, peak_rss_bytes};
use vx_fixtures::{Fixture, FixtureId};
use vx_jobs::JobSystem;
use vx_json::{Map, Value};

fn usage() -> ExitCode {
    eprintln!(
        "usage: fixture_stats <W-TG|W-RUB-M1|W-CITY|W-TG-L> [--seed N] [--workers N] [--surface] [--compact]\n       \
         fixture_stats <W-LIT-FORT|W-LIT-CLIFF|W-LIT-FACADE> [--assets DIR] [--offset X,Y,Z] [--workers N] \
         [--surface] [--compact]"
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut name = None;
    let mut seed = vx_fixtures::CANONICAL_SEED;
    let mut workers = std::thread::available_parallelism().map(|n| n.get().saturating_sub(1)).unwrap_or(0);
    let (mut surface, mut compact) = (false, false);
    let mut assets: Option<std::path::PathBuf> = None;
    let mut offset = [0.0f64; 3];
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" | "--workers" => {
                let Some(v) = args.get(i + 1).and_then(|v| v.parse::<u64>().ok()) else {
                    return usage();
                };
                if args[i] == "--seed" {
                    seed = v;
                } else {
                    workers = v as usize;
                }
                i += 1;
            }
            "--assets" => {
                let Some(v) = args.get(i + 1) else { return usage() };
                assets = Some(v.into());
                i += 1;
            }
            "--offset" => {
                let parsed: Option<Vec<f64>> =
                    args.get(i + 1).and_then(|v| v.split(',').map(|x| x.parse::<f64>().ok()).collect());
                match parsed.as_deref() {
                    Some(&[x, y, z]) if [x, y, z].iter().all(|&o| o == 0.0 || o == 0.5) => offset = [x, y, z],
                    _ => return usage(),
                }
                i += 1;
            }
            "--surface" => surface = true,
            "--compact" => compact = true,
            s if name.is_none() && !s.starts_with("--") => name = Some(s.to_string()),
            _ => return usage(),
        }
        i += 1;
    }
    let Some(name) = name else { return usage() };
    let jobs = JobSystem::new(workers);
    let (fixture, lit) = match (FixtureId::from_name(&name), LitScene::from_name(&name)) {
        (Some(_), _) if offset != [0.0; 3] => return usage(),
        (Some(id), _) => (Some(Fixture::new(id, seed)), None),
        (None, Some(scene)) => {
            let dir = match assets.map(Ok).unwrap_or_else(vx_fixtures::lit::asset_dir_from_env) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("fixture_stats: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let t = Instant::now();
            let options = vx_fixtures::voxelize::BuildOptions { offset, ..Default::default() };
            match LitFixture::load_with(scene, &dir, options) {
                Ok(f) => (None, Some((f, t.elapsed().as_secs_f64(), current_rss_bytes()))),
                Err(e) => {
                    eprintln!("fixture_stats: {scene}: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        (None, None) => return usage(),
    };

    let t = Instant::now();
    let built = match (&fixture, &lit) {
        (Some(f), _) => f.build(&jobs),
        (None, Some((f, _, _))) => f.build(&jobs),
        (None, None) => unreachable!("one of the two is set"),
    };
    let world = match built {
        Ok(w) => w,
        Err(e) => {
            eprintln!("fixture_stats: {e}");
            return ExitCode::FAILURE;
        }
    };
    let generation_s = t.elapsed().as_secs_f64();
    let rss_after_build = current_rss_bytes();

    let t = Instant::now();
    let counts = WorldCounts::of(&world);
    let counts_s = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let hash = world.content_hash();
    let hash_s = t.elapsed().as_secs_f64();
    let surface_voxels = if surface {
        let t = Instant::now();
        let s = world.stats();
        assert_eq!(s.payload_bytes, counts.payload_bytes, "stats agree");
        Some((s.surface_voxels, t.elapsed().as_secs_f64()))
    } else {
        None
    };

    let e = world.extent();
    let mut extent = Map::new();
    extent.insert(
        "min_voxel",
        Value::Array(e.min_voxel().to_array().iter().map(|&v| Value::from(v)).collect()),
    );
    let size: Vec<Value> = e.size_chunks().iter().map(|&s| Value::from(s as u64 * 64)).collect();
    extent.insert("size_voxels", Value::Array(size));
    extent.insert("size_chunks", Value::Array(e.size_chunks().iter().map(|&s| Value::from(s)).collect()));
    extent.insert("chunks", Value::from(e.chunk_count() as u64));

    let mut o = Map::new();
    o.insert("fixture", Value::from(name.to_ascii_uppercase()));
    if fixture.is_some() {
        o.insert("seed", Value::from(seed));
    }
    o.insert("extent", Value::Object(extent));
    if let Value::Object(m) = counts.to_json() {
        for (k, v) in m.iter() {
            o.insert(k, v.clone());
        }
    }
    o.insert("content_hash", Value::from(format!("{hash:016x}")));
    let mut timing = Map::new();
    if let Some((_, voxelise_s, _)) = &lit {
        timing.insert("load_and_voxelise_s", Value::from(round3(*voxelise_s)));
    }
    timing.insert("generation_s", Value::from(round3(generation_s)));
    timing.insert("counts_s", Value::from(round3(counts_s)));
    timing.insert("content_hash_s", Value::from(round3(hash_s)));
    timing.insert("workers", Value::from(workers as u64));
    timing.insert("threads", Value::from(workers as u64 + 1));
    o.insert("timing", Value::Object(timing));
    if let Some((s, secs)) = surface_voxels {
        o.insert("surface_voxels", Value::from(s));
        o.insert("surface_stats_s", Value::from(round3(secs)));
    }
    let mut mem = Map::new();
    mem.insert("peak_rss_bytes_vmhwm", opt_u64(peak_rss_bytes()));
    if let Some((_, _, rss)) = &lit {
        mem.insert("rss_after_voxelise_bytes", opt_u64(*rss));
    }
    mem.insert("rss_after_build_bytes", opt_u64(rss_after_build));
    o.insert("memory", Value::Object(mem));
    if let Some(f) = &fixture {
        o.insert("views", Value::Array(f.views().iter().map(view_json).collect()));
    }
    if let Some((f, _, _)) = &lit {
        o.insert("w_lit", lit_json(f));
    }
    o.insert("build", vx_fixtures::stats::build_info());
    o.insert("git_commit", Value::from(git_commit()));
    o.insert("date_utc", Value::from(date_utc()));
    o.insert("machine", machine());

    let v = Value::Object(o);
    let text = if compact { vx_json::to_string(&v) } else { vx_json::to_string_pretty(&v) };
    println!("{}", text.expect("finite numbers"));
    ExitCode::SUCCESS
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

fn opt_u64(v: Option<u64>) -> Value {
    v.map(Value::from).unwrap_or_else(|| Value::from("not measured"))
}

/// The W-LIT scene's provenance and voxelisation (counts, not timings).
fn lit_json(f: &LitFixture) -> Value {
    let scene = f.scene().expect("loaded from the pinned files");
    let spec = scene.spec();
    let mut m = Map::new();
    m.insert("asset", Value::from(spec.asset));
    m.insert("authors", Value::from(spec.authors));
    m.insert("source", Value::from("Poly Haven (polyhaven.com), glTF 1k, geometry only"));
    let files = [spec.gltf, spec.bin].map(|a| {
        let mut o = Map::new();
        o.insert("name", Value::from(a.name));
        o.insert("url", Value::from(LitScene::url(&a)));
        o.insert("bytes", Value::from(a.bytes));
        o.insert("sha256", Value::from(a.sha256));
        Value::Object(o)
    });
    m.insert("files", Value::Array(files.into_iter().collect()));
    m.insert("triangles", Value::from(f.triangles() as u64));
    let table = spec.materials.iter().enumerate().map(|(i, (gltf, id))| {
        let mut o = Map::new();
        o.insert("gltf_index", Value::from(i as u64));
        o.insert("gltf_name", Value::from(*gltf));
        o.insert("material", Value::from(*id as u64));
        o.insert("material_name", Value::from(vx_fixtures::materials::name(*id)));
        Value::Object(o)
    });
    m.insert("materials", Value::Array(table.collect()));
    let v = f.voxels();
    m.insert("interior_material", Value::from(v.interior() as u64));
    let p = v.placement();
    let arr = |a: [f64; 3]| Value::Array(a.iter().map(|&x| Value::from(x)).collect());
    m.insert("placement_offset_voxels", arr(f.placement_offset()));
    m.insert("shift_voxels", arr(p.shift));
    m.insert("domain_voxels", Value::Array(p.domain.iter().map(|&d| Value::from(d as u64)).collect()));
    m.insert("bounds_min_m", arr(p.bounds_m[0]));
    m.insert("bounds_max_m", arr(p.bounds_m[1]));
    m.insert("shell_voxels", Value::from(v.shell_voxels()));
    m.insert("interior_voxels", Value::from(v.interior_voxels()));
    m.insert("occupied_voxels", Value::from(v.occupied_voxels()));
    m.insert("shell_bricks_domain_grid", Value::from(v.shell_bricks() as u64));
    Value::Object(m)
}

fn view_json(v: &vx_fixtures::views::View) -> Value {
    let mut m = Map::new();
    m.insert("name", Value::from(v.name));
    m.insert("eye", Value::Array(v.eye.iter().map(|&c| Value::from(c)).collect()));
    m.insert("yaw_deg", Value::from(v.yaw_deg));
    m.insert("pitch_deg", Value::from(v.pitch_deg));
    m.insert("vfov_deg", Value::from(v.vfov_deg));
    m.insert("hfov_deg", Value::from(v.hfov_deg));
    m.insert("width", Value::from(v.width));
    m.insert("height", Value::from(v.height));
    Value::Object(m)
}

/// `git rev-parse HEAD`, with `-dirty` if the work tree has changes; "unknown" without git.
fn git_commit() -> String {
    let run = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    match run(&["rev-parse", "HEAD"]) {
        Some(head) => {
            let dirty =
                run(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
            if dirty { format!("{head}-dirty") } else { head }
        }
        None => "unknown".to_string(),
    }
}

/// The current UTC time as `YYYY-MM-DDTHH:MM:SSZ` (report metadata only).
fn date_utc() -> String {
    let secs =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem / 60 % 60, rem % 60)
}

/// CPU model, logical CPUs and load average (Linux `/proc`; partial elsewhere).
fn machine() -> Value {
    let mut m = Map::new();
    m.insert("os", Value::from(std::env::consts::OS));
    m.insert(
        "logical_cpus",
        Value::from(std::thread::available_parallelism().map(|n| n.get() as u64).unwrap_or(0)),
    );
    let cpu = std::fs::read_to_string("/proc/cpuinfo").ok().and_then(|s| {
        s.lines()
            .find(|l| l.starts_with("model name"))
            .map(|l| l.split(':').nth(1).unwrap_or("").trim().to_string())
    });
    m.insert("cpu", cpu.map(Value::from).unwrap_or_else(|| Value::from("not measured")));
    let load = std::fs::read_to_string("/proc/loadavg")
        .ok()
        .map(|s| s.split_whitespace().take(3).collect::<Vec<_>>().join(" "));
    m.insert("loadavg_at_end", load.map(Value::from).unwrap_or_else(|| Value::from("not measured")));
    Value::Object(m)
}
