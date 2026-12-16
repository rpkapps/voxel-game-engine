//! M1 stage C harness: builds one world once and runs every stage C measurement on it, writing
//! one JSON record per measurement (ADR 0004 fields) plus `summary.json`.
//!
//! ```text
//! m1_stage_c --world <W-TG | W-RUB-M1 | W-CITY | W-TG-L | FIXTURE@x,y,z+sx,sy,sz | W-LIT-FORT |
//!                     W-LIT-CLIFF | W-LIT-FACADE | synthetic:tiny|hills>
//!            --out DIR [--workers N] [--adversarial N] [--adv-seed S] [--gate2-side N]
//!            [--aadf-size WxH] [--ds5-blasts N] [--ds5-seed S] [--no-view-oracle]
//!            [--only gate2,aadf,rep,fmt,id,ds5] [--only budget [--budget-check-every N]
//!            [--budget-regen-stride N]]
//! m1_stage_c --icount-mode <V|T1|B|C|A> --icount-rays N --world W   (instruction-count probe)
//! ```
//!
//! Records go to `DIR/<world>/`; a world whose `summary.json` says `"complete": true` is skipped
//! (resumable). Only a full run with the gate parameters is complete: a subset (`--only`) or
//! reduced parameters (see [`reduced_parameters`]) is not, and its passes print as
//! "pass (reduced parameters: not a gate result)". Order: gate 2 and B-ORACLE-1, B-AADF-1 (steps), B-REP-1, B-ID-1 memory, B-FMT-1
//! (read-only), then the edits: B-ID-1's blasts, then the DS5 storm.
//! `--only budget` (ADR 0027's counters, [`budget`]) runs alone and only when named: it replays
//! B-ID-1's blasts and runs its own DS5 storm, so it cannot share a process with `id` or `ds5`.
//! Metric definitions: `tools/m1/README.md` and each module's documentation.

mod aadf;
mod budget;
mod budget_dedup;
#[cfg(test)]
mod budget_ref;
#[cfg(test)]
mod budget_review;
mod budget_storm;
mod fmt;
mod gate2;
mod ids;
mod record;
mod rep;
mod repair;
#[cfg(test)]
mod review;
mod surface;
mod views;
mod worlds;

use record::{Measurement, RunInfo, context, verdict, write_json};
use std::path::PathBuf;
use vx_bench::json::{Json, ObjBuilder};
use vx_core::IVec3;
use vx_jobs::JobSystem;
use vx_raycast::{ADVERSARIAL_T_MAX, Mode, Tracer, adversarial_rays, compare_oracle_with};
use worlds::WorldArg;

/// Parsed options.
struct Opts {
    world: WorldArg,
    out: PathBuf,
    workers: usize,
    adversarial: usize,
    adv_seed: u64,
    gate2_side: u32,
    aadf_size: (u32, u32),
    ds5_blasts: u64,
    ds5_seed: u64,
    view_oracle: bool,
    only: Vec<String>,
    budget_check_every: u64,
    budget_regen_stride: u64,
    icount: Option<(Mode, usize)>,
}

/// The budget storm's region check period (ADR 0027 brief §3.7: every 100 blasts).
const BUDGET_CHECK_EVERY: u64 = 100;
/// The stride (in extent chunk indices) of the build-time regeneration sample.
const BUDGET_REGEN_STRIDE: u64 = 61;

fn usage(msg: &str) -> ! {
    eprintln!("m1_stage_c: {msg}");
    eprintln!("usage: m1_stage_c --world W --out DIR [options]   (see the source header)");
    std::process::exit(2);
}

fn parse(args: &[String]) -> Opts {
    let mut o = Opts {
        world: WorldArg::Synthetic("tiny".into()),
        out: PathBuf::new(),
        workers: vx_jobs::recommended_workers(),
        adversarial: ADVERSARIAL_DEFAULT,
        adv_seed: 0x5EED_0007,
        gate2_side: views::GATE2_SIDE,
        aadf_size: (views::AADF_W, views::AADF_H),
        ds5_blasts: repair::DS5_BLASTS,
        ds5_seed: 0x5EED_0D55,
        view_oracle: true,
        only: Vec::new(),
        budget_check_every: BUDGET_CHECK_EVERY,
        budget_regen_stride: BUDGET_REGEN_STRIDE,
        icount: None,
    };
    let mut world = None;
    let mut icount_mode = None;
    let mut icount_rays = None;
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().unwrap_or_else(|| usage(&format!("{a} needs a value")));
        let num = |v: String| v.parse::<u64>().unwrap_or_else(|_| usage(&format!("{a}: not a number: {v}")));
        match a.as_str() {
            "--world" => world = Some(WorldArg::parse(&val()).unwrap_or_else(|e| usage(&e))),
            "--out" => o.out = PathBuf::from(val()),
            "--workers" => o.workers = num(val()) as usize,
            "--adversarial" => o.adversarial = num(val()) as usize,
            "--adv-seed" => o.adv_seed = num(val()),
            "--gate2-side" => o.gate2_side = num(val()) as u32,
            "--aadf-size" => {
                let v = val();
                let (w, h) = v.split_once('x').unwrap_or_else(|| usage("--aadf-size WxH"));
                o.aadf_size = (num(w.to_string()) as u32, num(h.to_string()) as u32);
            }
            "--ds5-blasts" => o.ds5_blasts = num(val()),
            "--ds5-seed" => o.ds5_seed = num(val()),
            "--no-view-oracle" => o.view_oracle = false,
            "--only" => o.only = val().split(',').map(str::to_string).collect(),
            "--budget-check-every" => o.budget_check_every = num(val()).max(1),
            "--budget-regen-stride" => o.budget_regen_stride = num(val()).max(1),
            "--icount-mode" => {
                let v = val();
                icount_mode =
                    Some(Mode::ALL.into_iter().find(|m| m.name() == v).unwrap_or_else(|| usage("bad mode")));
            }
            "--icount-rays" => icount_rays = Some(num(val()) as usize),
            _ => usage(&format!("unknown argument {a}")),
        }
    }
    o.world = world.unwrap_or_else(|| usage("--world is required"));
    if o.only.iter().any(|w| w == "budget") && o.only.len() > 1 {
        usage("--only budget runs alone (it edits the world: B-ID-1's blasts and its own storm)");
    }
    if let Some(m) = icount_mode {
        o.icount = Some((m, icount_rays.unwrap_or_else(|| usage("--icount-rays is required"))));
    } else if o.out.as_os_str().is_empty() {
        usage("--out is required");
    }
    o
}

/// The verdict printed for a pass under reduced parameters.
const REDUCED_PASS: &str = "pass (reduced parameters: not a gate result)";

/// The options that differ from the gate run's (SYNTHESIS §5.4 M1 exit (2): 2²⁰ rays per view;
/// the harness's documented defaults for the rest). Seeds are not reductions.
fn reduced_parameters(o: &Opts) -> Vec<String> {
    let mut r = Vec::new();
    if u64::from(o.gate2_side).pow(2) < gate2::GATE2_RAYS_PER_VIEW {
        r.push(format!("--gate2-side {} (< {})", o.gate2_side, views::GATE2_SIDE));
    }
    if o.adversarial < ADVERSARIAL_DEFAULT {
        r.push(format!("--adversarial {} (< {ADVERSARIAL_DEFAULT})", o.adversarial));
    }
    if !o.view_oracle {
        r.push("--no-view-oracle (B-ORACLE-1 on the adversarial set only)".to_string());
    }
    if o.aadf_size != (views::AADF_W, views::AADF_H) {
        r.push(format!(
            "--aadf-size {}x{} (not {}x{})",
            o.aadf_size.0,
            o.aadf_size.1,
            views::AADF_W,
            views::AADF_H
        ));
    }
    if o.ds5_blasts < repair::DS5_BLASTS {
        r.push(format!("--ds5-blasts {} (< {})", o.ds5_blasts, repair::DS5_BLASTS));
    }
    if o.budget_check_every > BUDGET_CHECK_EVERY {
        r.push(format!("--budget-check-every {} (> {BUDGET_CHECK_EVERY})", o.budget_check_every));
    }
    if o.budget_regen_stride > BUDGET_REGEN_STRIDE {
        r.push(format!("--budget-regen-stride {} (> {BUDGET_REGEN_STRIDE})", o.budget_regen_stride));
    }
    r
}

/// The harness's default adversarial set size.
const ADVERSARIAL_DEFAULT: usize = 10_000;

fn wants(o: &Opts, what: &str) -> bool {
    o.only.is_empty() || o.only.iter().any(|w| w == what)
}

/// The view eyes as voxels (`eye_<view>`), as B-REP-1's window rows use them.
fn eyes(vs: &[views::ViewSpec]) -> Vec<(String, IVec3)> {
    vs.iter()
        .map(|v| {
            let p = v.eye.map(|c| c.floor() as i32);
            (format!("eye_{}", v.name), IVec3::new(p[0], p[1], p[2]))
        })
        .collect()
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '_' })
        .collect()
}

/// The instruction-count probe: traces `n` rays spread evenly over the four views' 960 × 544
/// images (every k-th ray of the concatenated row-major images) in one mode on one thread and
/// prints the step total. Run it under Valgrind with `n` and with 0 and subtract: both runs build
/// the world, the tracer and every camera ray, so the difference is the instructions of the `n`
/// casts and their loop (context for B-ISA, M3).
fn icount(o: &Opts, mode: Mode, n: usize) {
    let jobs = JobSystem::new(0);
    let built = worlds::build(&o.world, &jobs);
    let tracer = Tracer::with_modes(&built.world, &[mode]);
    let all: Vec<_> = built.views.iter().flat_map(|v| v.aadf_camera().rays()).collect();
    let stride = (all.len() / n.max(1)).max(1);
    let mut steps = 0u64;
    let mut hits = 0u64;
    let mut cast = 0u64;
    for r in all.iter().step_by(stride).take(n) {
        cast += 1;
        if let Ok(t) = tracer.cast_counted(mode, r, f32::INFINITY) {
            steps += t.steps.total();
            hits += u64::from(t.hit.is_some());
        }
    }
    println!("{{\"mode\":\"{}\",\"rays\":{cast},\"steps\":{steps},\"hits\":{hits}}}", mode.name());
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let o = parse(&argv);
    if let Some((mode, n)) = o.icount {
        icount(&o, mode, n);
        return;
    }
    let name = o.world.name();
    let dir = o.out.join(sanitize(&name));
    let summary_path = dir.join("summary.json");
    if let Some(j) = std::fs::read_to_string(&summary_path).ok().and_then(|s| vx_bench::json::parse(&s).ok())
        && j.get("complete").and_then(Json::as_bool) == Some(true)
    {
        eprintln!("m1_stage_c: {name}: complete result exists in {}, skipped", dir.display());
        for g in j.get("gates").and_then(Json::as_array).unwrap_or(&[]) {
            let f = |k: &str| g.get(k).and_then(Json::as_str).unwrap_or("?").to_string();
            println!("{name}\t{}\t{} (stored)", f("gate"), f("verdict"));
        }
        return;
    }
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("cannot create {}: {e}", dir.display()));
    let jobs = JobSystem::new(o.workers);
    let src_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let git = vx_bench::machine::git_info(&src_dir).to_json();

    // World.
    let m = Measurement::start("world", "build");
    let mut built = worlds::build(&o.world, &jobs);
    let e = built.world.extent();
    let world_json = ObjBuilder::new()
        .put("name", Json::str(name.clone()))
        .put("seed", built.seed.map_or(Json::Null, Json::u64))
        .put(
            "extent_min_chunk",
            Json::Arr(e.min_chunk().to_array().iter().map(|&x| Json::i64(x as i64)).collect()),
        )
        .put("extent_size_chunks", Json::Arr(e.size_chunks().iter().map(|&x| Json::u64(x as u64)).collect()))
        .put("content_hash", Json::str(format!("{:016x}", built.world.content_hash())))
        .put("views", Json::Arr(built.views.iter().map(|v| v.to_json()).collect()))
        .put("w_lit", built.lit.clone().unwrap_or(Json::Null))
        .build();
    let reduced = reduced_parameters(&o);
    let run = RunInfo { dir: dir.clone(), argv: argv.clone(), world_json, git, reduced: reduced.clone() };
    let rss = || vx_fixtures::stats::peak_rss_bytes().map_or(Json::Null, Json::u64);
    m.finish(
        &run,
        ObjBuilder::new().put("workers", Json::u64(o.workers as u64)).build(),
        ObjBuilder::new().put("peak_rss_bytes", rss()).build(),
        context("world build (generation time is context, not a gate)"),
    );
    eprintln!("m1_stage_c: {name}: world built");

    let mut gates: Vec<(String, String)> = Vec::new();
    let pass = |p: bool| if p { "pass".to_string() } else { "FAIL".to_string() };

    // Gate 2 and B-ORACLE-1, then B-AADF-1 (steps).
    if wants(&o, "gate2") || wants(&o, "aadf") {
        let m = Measurement::start("tracer_build", "side structures");
        let tracer = Tracer::new(&built.world);
        m.finish(
            &run,
            Json::Null,
            ObjBuilder::new().put("peak_rss_bytes", rss()).build(),
            context("Tracer::new (C and A side structures)"),
        );
        let adv = adversarial_rays(&e, o.adv_seed, o.adversarial);
        let mut adv_inf = None;
        if wants(&o, "gate2") {
            let m = Measurement::start("gate2_modes", "M1 gate 2");
            let mo = Measurement::start("b_oracle_1", "B-ORACLE-1");
            let mut view_rows = Vec::new();
            let mut oracle_rows = Vec::new();
            let mut view_tallies = Vec::new();
            let mut adv_tallies = Vec::new();
            let (mut untied, mut tied, mut oracle_rays) = (0u64, 0u64, 0u64);
            for v in &built.views {
                let mut cam = v.gate2_camera();
                (cam.width, cam.height) = (o.gate2_side, o.gate2_side);
                let rays = cam.rays();
                let c = gate2::compare(&tracer, &jobs, &rays, f32::INFINITY);
                view_tallies.push(c.tally());
                view_rows.push(
                    ObjBuilder::new()
                        .put("view", Json::str(v.name.clone()))
                        .put("result", c.to_json())
                        .build(),
                );
                eprintln!(
                    "m1_stage_c: {name}: gate 2 view {} done ({} mismatches)",
                    v.name,
                    c.total_mismatches()
                );
                if o.view_oracle {
                    let r = compare_oracle_with(&built.world, &jobs, &rays, f32::INFINITY);
                    untied += r.mismatches_untied;
                    tied += r.mismatches_tied;
                    oracle_rays += r.rays - r.invalid;
                    oracle_rows.push(
                        ObjBuilder::new()
                            .put("view", Json::str(v.name.clone()))
                            .put("result", gate2::oracle_json(&r))
                            .build(),
                    );
                }
            }
            let mut adv_rows = Vec::new();
            for t in ADVERSARIAL_T_MAX {
                let c = gate2::compare(&tracer, &jobs, &adv, t);
                adv_tallies.push((t, c.tally()));
                adv_rows.push(
                    ObjBuilder::new()
                        .put("t_max", Json::str(format!("{t:e}")))
                        .put("result", c.to_json())
                        .build(),
                );
                let r = compare_oracle_with(&built.world, &jobs, &adv, t);
                untied += r.mismatches_untied;
                tied += r.mismatches_tied;
                oracle_rays += r.rays - r.invalid;
                oracle_rows.push(
                    ObjBuilder::new()
                        .put("adversarial_t_max", Json::str(format!("{t:e}")))
                        .put("result", gate2::oracle_json(&r))
                        .build(),
                );
                if t == f32::INFINITY {
                    adv_inf = Some(c);
                }
            }
            eprintln!("m1_stage_c: {name}: gate 2 adversarial done");
            let g2 = gate2::gate2_verdict(&view_tallies, &adv_tallies);
            let params = ObjBuilder::new()
                .put(
                    "view_rays",
                    Json::str(format!("{0} x {0} per view, 90 deg x 90 deg, t_max = +inf", o.gate2_side)),
                )
                .put("adversarial_rays", Json::u64(o.adversarial as u64))
                .put("adversarial_seed", Json::u64(o.adv_seed))
                .put(
                    "adversarial_t_max",
                    Json::Arr(ADVERSARIAL_T_MAX.iter().map(|t| Json::str(format!("{t:e}"))).collect()),
                )
                .put("workers", Json::u64(o.workers as u64))
                .put("timing_note", Json::str("gate 2 and B-ORACLE-1 run interleaved in one pass; both records' timing covers the whole pass"))
                .build();
            m.finish(
                &run,
                params.clone(),
                ObjBuilder::new()
                    .put("views", Json::Arr(view_rows))
                    .put("adversarial", Json::Arr(adv_rows))
                    .build(),
                ObjBuilder::new()
                    .put(
                        "verdict",
                        Json::str(if g2.pass() {
                            "pass"
                        } else if g2.defects.is_empty() {
                            "not a gate result (reduced parameters)"
                        } else {
                            "fail"
                        }),
                    )
                    .put("rule", Json::str("every mode (T1, B, C, A) returns mode V's hit (voxel, face, t bits) on every ray: >= 2^20 rays per view, the adversarial set at every t_max, no ray rejected by validation, 0 mismatches"))
                    .put(
                        "detail",
                        ObjBuilder::new()
                            .put("mismatches", Json::u64(g2.mismatches))
                            .put("failed_because", Json::Arr(g2.defects.iter().map(|w| Json::str(w.clone())).collect()))
                            .put("reduced_because", Json::Arr(g2.reduced.iter().map(|w| Json::str(w.clone())).collect()))
                            .build(),
                    )
                    .build(),
            );
            gates.push(("gate 2 (modes == V)".into(), g2.label(REDUCED_PASS)));
            mo.finish(
                &run,
                params,
                ObjBuilder::new()
                    .put("rays_compared", Json::u64(oracle_rays))
                    .put("mismatches_tied", Json::u64(tied))
                    .put("mismatches_untied", Json::u64(untied))
                    .put("rows", Json::Arr(oracle_rows))
                    .build(),
                verdict(
                    untied == 0 && oracle_rays > 0,
                    "B-ORACLE-1: mode V differs from the guarded f64 oracle only on tied rays",
                    Json::u64(untied),
                ),
            );
            gates.push(("B-ORACLE-1".into(), pass(untied == 0 && oracle_rays > 0)));
        }
        if wants(&o, "aadf") {
            let m = Measurement::start("b_aadf_1_steps", "B-AADF-1");
            let vs = aadf::measure(&tracer, &jobs, &built.views, o.aadf_size);
            let mism: u64 = vs.iter().map(|v| v.mismatches.iter().sum::<u64>()).sum();
            let adv_c = adv_inf.unwrap_or_else(|| gate2::compare(&tracer, &jobs, &adv, f32::INFINITY));
            let sun = views::sun_dir();
            m.finish(
                &run,
                ObjBuilder::new()
                    .put("image", Json::str(format!("{} x {}", o.aadf_size.0, o.aadf_size.1)))
                    .put("sun_dir_f64", Json::str("normalize(0.35, 0.8, 0.25)"))
                    .put(
                        "sun_dir_f32",
                        Json::Arr(sun.to_array().iter().map(|&x| Json::f64(x as f64)).collect()),
                    )
                    .put("waves", Json::str("SIMD32: 8 x 4 pixel tiles; adversarial: 32 consecutive rays"))
                    .put("adversarial_rays", Json::u64(o.adversarial as u64))
                    .put("adversarial_seed", Json::u64(o.adv_seed))
                    .build(),
                ObjBuilder::new()
                    .put("views", aadf::views_json(&vs))
                    .put("adversarial_t_max_inf", aadf::adversarial_json(&adv_c))
                    .build(),
                verdict(
                    mism == 0,
                    "steps are reported only for hits equal to mode V's (consistency check)",
                    Json::u64(mism),
                ),
            );
            gates.push(("B-AADF-1 steps (hits == V)".into(), pass(mism == 0)));
            eprintln!("m1_stage_c: {name}: B-AADF-1 steps done");
        }
    }

    // Read-only representation measurements.
    // The surface and count pass is shared by B-REP-1, B-FMT-1 and B-ID-1, so it gets its own
    // record (and its own timing): the later records' timing excludes it.
    let need_surf = wants(&o, "rep") || wants(&o, "fmt") || wants(&o, "id");
    let (surf, counts) = if need_surf {
        let m = Measurement::start("surface_pass", "B-REP-1, B-FMT-1, B-ID-1 inputs");
        let surf = surface::all_chunks(&built.world, &jobs);
        let counts = rep::Counts::of(&built.world);
        let t = rep::surface_totals(&surf);
        m.finish(
            &run,
            Json::Null,
            ObjBuilder::new()
                .put("surface_voxels", Json::u64(t.surface))
                .put("surface_voxels_outside_solid", Json::u64(t.surface_outside_solid))
                .put("chunks", Json::u64(counts.chunks))
                .build(),
            context("surface voxels per chunk and storage counts (shared pass; timing context)"),
        );
        (Some(surf), Some(counts))
    } else {
        (None, None)
    };
    let totals = surf.as_ref().map(|s| rep::surface_totals(s));
    if wants(&o, "rep") {
        let m = Measurement::start("b_rep_1", "B-REP-1");
        let (c, s) = (counts.as_ref().expect("counts"), totals.as_ref().expect("surface"));
        let windows = rep::lod0_windows_json(&built.world, &eyes(&built.views));
        // The W-LIT scenes do not cover their extent: bytes per occupied column as well.
        let occupied =
            matches!(o.world, WorldArg::Lit(_)).then(|| surface::occupied_columns(&built.world, &jobs));
        let (counters, verdicts) = rep::rep_json(c, s, o.world.table_a_scene(), windows, occupied);
        // The driver flags failures by "FAIL", as `pass` writes them.
        let ok = |k: &str| {
            verdicts
                .get(k)
                .and_then(|v| v.get("verdict"))
                .and_then(Json::as_str)
                .map(|v| if v == "fail" { "FAIL".to_string() } else { v.to_string() })
        };
        for k in ["table_a_1_5x", "me3_bytes_per_surface_voxel", "me3_bytes_per_column"] {
            gates.push((format!("B-REP-1 {k}"), ok(k).unwrap_or_default()));
        }
        m.finish(&run, Json::Null, counters, verdicts);
        eprintln!("m1_stage_c: {name}: B-REP-1 done");
    }
    let id_memory = (wants(&o, "id"))
        .then(|| rep::id_json(counts.as_ref().expect("counts"), totals.as_ref().expect("surface")));
    if wants(&o, "fmt") {
        let m = Measurement::start("b_fmt_1", "B-FMT-1 (M1 form)");
        let surf = surf.as_deref().expect("surface");
        let tracer = Tracer::with_modes(&built.world, &[Mode::V, Mode::B]);
        let st = fmt::storage(&built.world, surf);
        let pools: Vec<fmt::Pool> =
            fmt::CONFIGS.iter().map(|c| fmt::Pool::new(&built.world, surf, c.layout)).collect();
        let mut acc = fmt::FmtResult::empty();
        acc.layout_mismatches = fmt::check_base_layout(&built.world, |ci| {
            built.world.chunk_node(e.chunk_at(ci)).map_or(0, |n| n.blob().len() as u64)
        });
        for v in &built.views {
            let mut cam = v.aadf_camera();
            (cam.width, cam.height) = o.aadf_size;
            fmt::measure_view(&tracer, &jobs, &pools, surf, &cam, &mut acc);
        }
        let bad = acc.b_mismatches
            + acc.layout_mismatches
            + acc.configs.iter().map(|c| c.hit_mismatches).sum::<u64>();
        m.finish(
            &run,
            ObjBuilder::new()
                .put("image", Json::str(format!("{} x {} per view, primary and sun rays", o.aadf_size.0, o.aadf_size.1)))
                .put("bytes_per_ray_method", Json::str("c-gpu E5: distinct 32-byte sectors per 8 x 4 tile wave, no reuse between waves; hit shading excluded"))
                .build(),
            acc.to_json(&st),
            verdict(bad == 0, "consistency: base walk == Tracer mode B (hits and steps); aids keep the hits; modelled base layout == real blobs", Json::u64(bad)),
        );
        gates.push(("B-FMT-1 consistency".into(), pass(bad == 0)));
        eprintln!("m1_stage_c: {name}: B-FMT-1 done");
    }
    drop(surf);

    // ADR 0027's budget counters (only when named; alone, see the header).
    if o.only.iter().any(|w| w == "budget") {
        let m = Measurement::start("budget", "ADR 0027 budget counters");
        let cam = |v: &views::ViewSpec| {
            let mut c = v.aadf_camera();
            (c.width, c.height) = o.aadf_size;
            c
        };
        let bo = budget::Opts {
            ds5_seed: o.ds5_seed,
            ds5_blasts: o.ds5_blasts,
            ds5_tick0: 2_000_000,
            check_every: o.budget_check_every,
            id_cams: built.views.iter().map(cam).collect(),
            id_tick0: 1_000_000,
            ray_cams: built.views.iter().map(|v| (v.name.clone(), cam(v))).collect(),
            fixture: built.fixture,
            lossless_stride: o.budget_regen_stride as usize,
            hash: budget::xxh,
            log: format!("m1_stage_c: {name}: budget"),
        };
        let (params, counters, verdict, ok) = budget::run(&mut built.world, &jobs, &eyes(&built.views), &bo);
        m.finish(&run, params, counters, verdict);
        gates.push(("budget consistency".into(), pass(ok)));
        eprintln!("m1_stage_c: {name}: budget done");
    }

    // Edits: B-ID-1's blasts, then DS5.
    if wants(&o, "id") {
        let m = Measurement::start("b_id_1", "B-ID-1 (M1 form)");
        let cams: Vec<_> = built
            .views
            .iter()
            .map(|v| {
                let mut c = v.aadf_camera();
                (c.width, c.height) = o.aadf_size;
                c
            })
            .collect();
        let t = ids::run(&mut built.world, &jobs, &cams, 1_000_000);
        let ok = t.rejected_outside == 0 && t.unstable_ids == 0 && t.blasts > 0;
        m.finish(
            &run,
            ObjBuilder::new()
                .put("blasts", Json::str("per view up to 4 carves of radius 40 voxels (1 m) at the voxels seen by pixels (W/2,H/2), (W/4,H/2), (3W/4,H/2), (W/2,3H/4); mode B renders before and after"))
                .put("deferred_to_gpu", Json::str("reprojection under camera motion, VSRC tiles reset, upload bytes and allocator operations per frame (c-gpu F2), M3"))
                .put("deferred_edit_traces", Json::str("c-gpu F2's sustained simulation edits are not exercised: fire at 15 Hz on 2,000 bricks, granular write-back at 30 Hz and fragment bake-back (inserts) need M4/M5 simulation; only carves (1 m blasts) run here"))
                .put("check_strength", Json::str("carves only remove voxels, so a pixel whose brick is unchanged sees the same voxel afterwards: a rejected pixel's before-brick is a changed brick unless an id is unstable, and rejected_outside = 0 then holds by construction; unstable_ids (unchanged bricks keep their id) is the discriminating check, and insert traces (deferred_edit_traces) are needed to test the allowed area itself"))
                .build(),
            ObjBuilder::new()
                .put("memory", id_memory.clone().unwrap_or(Json::Null))
                .put("history_rejection_static_camera", t.to_json())
                .build(),
            verdict(ok, "history-rejected pixels lie within the screen area of the changed bricks plus one brick; ids of unchanged bricks are stable", t.to_json()),
        );
        gates.push(("B-ID-1 CPU part".into(), pass(ok)));
        eprintln!("m1_stage_c: {name}: B-ID-1 done");
    }
    if wants(&o, "ds5") {
        let m = Measurement::start("b_aadf_1_ds5_repair", "B-AADF-1 (DS5 repair)");
        let d = repair::run(&mut built.world, o.ds5_seed, o.ds5_blasts, 2_000_000);
        let ok = d.check.1 == 0 && d.check.3 == 0 && d.applied > 0;
        m.finish(
            &run,
            ObjBuilder::new()
                .put("blasts", Json::u64(o.ds5_blasts))
                .put("radius_voxels", Json::u64(repair::DS5_RADIUS as u64))
                .put("square_voxels", Json::u64(repair::DS5_SQUARE as u64))
                .put("seed", Json::u64(o.ds5_seed))
                .put("note", Json::str("carve-only: exercises the became-empty repair rules; core-ms of the repair are not separated from the apply (timing is the whole storm)"))
                .build(),
            d.to_json(),
            verdict(ok, "mode A's exact repair equals SectorAccel::build after the storm", Json::u64(d.check.1 + d.check.3)),
        );
        gates.push(("DS5 repair == rebuild".into(), pass(ok)));
        eprintln!("m1_stage_c: {name}: DS5 done");
    }

    // A run with reduced parameters is never "complete" (the driver would skip the world and
    // print its stored verdicts as if they were the gate's) and its passes say so.
    if !reduced.is_empty() {
        for (_, v) in gates.iter_mut() {
            if v == "pass" {
                *v = REDUCED_PASS.to_string();
            }
        }
    }
    let summary = ObjBuilder::new()
        .put("schema", Json::str(record::SCHEMA))
        .put("world", Json::str(name.clone()))
        .put("complete", Json::Bool(o.only.is_empty() && reduced.is_empty()))
        .put("budget_complete", Json::Bool(o.only == ["budget"] && reduced.is_empty()))
        .put("only", Json::Arr(o.only.iter().map(|s| Json::str(s.clone())).collect()))
        .put("reduced_parameters", Json::Arr(reduced.iter().map(|s| Json::str(s.clone())).collect()))
        .put("date", Json::str(vx_bench::machine::now_utc()))
        .put("peak_rss_bytes", rss())
        .put(
            "gates",
            Json::Arr(
                gates
                    .iter()
                    .map(|(g, v)| {
                        ObjBuilder::new()
                            .put("gate", Json::str(g.clone()))
                            .put("verdict", Json::str(v.clone()))
                            .build()
                    })
                    .collect(),
            ),
        )
        .build();
    write_json(&summary_path, &summary);
    for (g, v) in &gates {
        println!("{name}\t{g}\t{v}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(extra: &[&str]) -> Opts {
        let mut a: Vec<String> = ["m1_stage_c", "--world", "W-TG", "--out", "x"].map(String::from).to_vec();
        a.extend(extra.iter().map(|s| s.to_string()));
        parse(&a)
    }

    /// The defaults are the gate run; every reduction is named, so the run is not "complete"
    /// and its passes are marked.
    #[test]
    fn reduced_parameters_are_named() {
        assert!(reduced_parameters(&opts(&[])).is_empty());
        assert!(
            reduced_parameters(&opts(&["--adv-seed", "5", "--ds5-seed", "9", "--workers", "1"])).is_empty()
        );
        // More checks or a denser sample are not reductions.
        assert!(
            reduced_parameters(&opts(&["--budget-check-every", "10", "--budget-regen-stride", "1"]))
                .is_empty()
        );
        for (args, n) in [
            (&["--gate2-side", "1023"][..], 1),
            (&["--adversarial", "100"][..], 1),
            (&["--no-view-oracle"][..], 1),
            (&["--aadf-size", "96x54"][..], 1),
            (&["--ds5-blasts", "10"][..], 1),
            (&["--budget-check-every", "200"][..], 1),
            (&["--budget-regen-stride", "1000"][..], 1),
            (&["--gate2-side", "64", "--ds5-blasts", "1", "--no-view-oracle"][..], 3),
        ] {
            assert_eq!(reduced_parameters(&opts(args)).len(), n, "{args:?}");
        }
        assert!(!REDUCED_PASS.contains("FAIL") && REDUCED_PASS != "pass");
    }
}
