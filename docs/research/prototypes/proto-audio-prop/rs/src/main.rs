mod rng; mod fdn; mod grid; mod acoustic_rays; mod airgraph; mod voice; mod fdtd;
use std::hint::black_box;
use std::time::Instant;
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let what = args.get(1).map(|s| s.as_str()).unwrap_or("all");
    let outdir = std::env::var("OUTDIR").unwrap_or_else(|_| ".".into());
    if what == "fdn" || what == "all" { run_fdn(&outdir); }
    if what == "ray" || what == "all" { run_ray(); }
    if what == "flood" || what == "all" { run_flood(); }
    if what == "voice" || what == "all" { run_voice(); }
    if what == "fdtd" || what == "all" { run_fdtd(); }
}

fn run_fdn(outdir: &str) {
    let fs = 48000.0;
    let all_prime = fdn::DELAYS.iter().all(|&d| fdn::is_prime(d));
    let sum: usize = fdn::DELAYS.iter().sum();
    println!("{{\"fdn_delays_all_prime\":{},\"fdn_delay_sum\":{},\"min_ms\":{:.2},\"max_ms\":{:.2}}}", all_prime, sum, fdn::DELAYS[0] as f64 / 48.0, fdn::DELAYS[15] as f64 / 48.0);
    for (name, t60, diff) in [("hall", [2.5, 2.0, 1.0], true), ("hall_nodiff", [2.5, 2.0, 1.0], false), ("room", [0.6, 0.5, 0.35], true)] {
        let mut f = fdn::Fdn::new(fs, t60, 500.0, 2828.0, diff);
        let n = (fs * 3.5) as usize; let mut ir = Vec::with_capacity(n);
        for i in 0..n { ir.push(f.tick(if i == 0 { 1.0 } else { 0.0 })); }
        let mut file = std::fs::File::create(format!("{}/fdn_{}.f32", outdir, name)).unwrap();
        for v in &ir { file.write_all(&v.to_le_bytes()).unwrap(); }
        // determinism: render twice, compare bits
        let mut f2 = fdn::Fdn::new(fs, t60, 500.0, 2828.0, diff);
        let same = (0..n).all(|i| f2.tick(if i == 0 { 1.0 } else { 0.0 }).to_bits() == ir[i].to_bits());
        println!("{{\"fdn_ir\":\"{}\",\"t60_target\":[{},{},{}],\"bit_identical_rerun\":{}}}", name, t60[0], t60[1], t60[2], same);
    }
    // graphic-EQ variant: octave T60 targets
    for (name, t60) in [("geq_hall", [2.5, 2.5, 2.5, 2.5, 2.25, 2.0, 2.0, 1.0, 1.0, 1.0]), ("geq_room", [0.6, 0.6, 0.6, 0.6, 0.55, 0.5, 0.5, 0.35, 0.35, 0.35]), ("geq_stonehall", [3.2, 3.4, 3.6, 3.5, 3.3, 3.0, 2.6, 1.9, 1.1, 0.5])] {
        let (mut f, err) = fdn::FdnGeq::new(fs, &t60, std::env::var("GEQ_Q").ok().and_then(|v| v.parse().ok()).unwrap_or(0.7));
        let n = (fs * 4.5) as usize; let mut file = std::fs::File::create(format!("{}/fdn_{}.f32", outdir, name)).unwrap();
        for i in 0..n { let y = f.tick(if i == 0 { 1.0 } else { 0.0 }); file.write_all(&y.to_le_bytes()).unwrap(); }
        println!("{{\"fdn_ir\":\"{}\",\"t60_oct\":{:?},\"max_design_rel_err_at_centres\":{:.4}}}", name, t60, err);
    }
    let (mut fg, _) = fdn::FdnGeq::new(fs, &[2.5, 2.5, 2.5, 2.5, 2.25, 2.0, 2.0, 1.0, 1.0, 1.0], 1.0);
    { let mut r = rng::Pcg32::new(1, 1); let n = 480000; let input: Vec<f32> = (0..n).map(|_| r.f64() as f32 - 0.5).collect();
      let mut best = f64::MAX;
      for _ in 0..5 { let t = Instant::now(); let mut acc = 0f32; for &x in &input { acc += fg.tick(x); } black_box(acc); best = best.min(t.elapsed().as_secs_f64()); }
      println!("{{\"fdn16_geq10_ns_per_sample\":{:.2},\"core_fraction_at_48k\":{:.4}}}", best / n as f64 * 1e9, best / 10.0); }
    // timing: 10 s of noise through the hall FDN
    let mut f = fdn::Fdn::new(fs, [2.5, 2.0, 1.0], 500.0, 2828.0, true);
    let mut r = rng::Pcg32::new(1, 1); let n = 480000; let input: Vec<f32> = (0..n).map(|_| r.f64() as f32 - 0.5).collect();
    let mut best = f64::MAX;
    for _ in 0..5 { let t = Instant::now(); let mut acc = 0f32; for &x in &input { acc += f.tick(x); } black_box(acc); best = best.min(t.elapsed().as_secs_f64()); }
    println!("{{\"fdn16_ns_per_sample\":{:.2},\"fdn16_core_fraction_at_48k\":{:.4}}}", best / n as f64 * 1e9, best / 10.0);
}

fn stats(v: &[f64]) -> (f64, f64) { let n = v.len() as f64; let m = v.iter().sum::<f64>() / n; let s = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt(); (m, s) }

fn run_ray() {
    use acoustic_rays::*;
    // 1) correctness of two-level DDA vs brute-force marching on random rays in the benchmark building
    let g = building(256, 256, 128, 5);
    let mut r = rng::Pcg32::new(42, 1); let mut mism = 0; let mut tested = 0;
    while tested < 3000 {
        let o = [r.f64() * 256.0, r.f64() * 256.0, r.f64() * 128.0];
        if g.solid(o[0] as i32, o[1] as i32, o[2] as i32) { continue; }
        let d = sample_sphere(&mut r); tested += 1;
        let a = g.trace(o, d, 400.0).map(|h| h.cell); let b = grid::trace_reference(&g, o, d, 400.0);
        if a != b { mism += 1; }
    }
    println!("{{\"dda_vs_reference_rays\":{},\"mismatches\":{}}}", tested, mism);
    // 2) T60 validation in box rooms (10 x 8 x 4 m), 10 cm voxels
    let lis = [3.1, 2.7, 1.7];
    let cases: Vec<(&str, f64, f64, f64, Option<[f64; 4]>)> = vec![
        ("uniform_a0.10", 0.10, 0.10, 0.10, None), ("uniform_a0.30", 0.30, 0.30, 0.30, None),
        ("floor0.6_ceil0.3_walls0.05", 0.6, 0.3, 0.05, None), ("walls0.05_hole2x2m", 0.05, 0.05, 0.05, Some([3.0, 5.0, 1.0, 3.0])),
    ];
    let (lx, ly, lz) = (10.0, 8.0, 4.0); let v = lx * ly * lz; let sarea = 2.0 * (lx * ly + lx * lz + ly * lz);
    for (name, af, ac, aw, hole) in cases {
        let s = box_room(lx, ly, lz, 0.1, af, ac, aw, hole);
        let a_area = (lx * ly * (af + ac) + 2.0 * (lx * lz + ly * lz) * aw + if hole.is_some() { 4.0 * (1.0 - aw) } else { 0.0 }) / sarea;
        let sab = 0.161 * v / (sarea * a_area); let eyr = 0.161 * v / (-sarea * (1.0 - a_area).ln());
        let t0 = Instant::now(); let truth = ray_decay_t60(&s, lis, 20000, 99); let tt = t0.elapsed().as_secs_f64();
        print!("{{\"case\":\"{}\",\"alpha_area_avg\":{:.4},\"sabine\":{:.3},\"eyring\":{:.3},\"ray_decay_truth\":{:.3},\"truth_time_s\":{:.2}", name, a_area, sab, eyr, truth, tt);
        for &nr in &[64usize, 256, 1024, 4096] {
            let mut ests = vec![]; let mut mfps = vec![];
            for trial in 0..60 { let st = trace_listener(&s, lis, nr, 4, 1000 + trial); ests.push(t60_from_stats(&st)); mfps.push(st.sum_len / st.n_len as f64); }
            let (m, sd) = stats(&ests); let (mm, _) = stats(&mfps);
            print!(",\"N{}\":{{\"mean\":{:.3},\"rel_sd\":{:.3},\"bias_vs_truth\":{:.3},\"mfp\":{:.3}}}", nr, m, sd / m, m / truth - 1.0, mm);
        }
        println!(",\"mfp_analytic_4V_S\":{:.3}}}", 4.0 * v / sarea);
    }
    // 3) throughput in a larger building (51.2 x 51.2 x 12.8 m at 10 cm = 33.5 M voxels, 4 MB occupancy)
    let g = building(512, 512, 128, 9);
    let s = Scene { g, vox: 0.1, kind: SceneKind::Uniform(0.1) };
    let mut starts = vec![]; let mut r = rng::Pcg32::new(7, 7);
    while starts.len() < 64 { let o = [r.f64() * 51.2, r.f64() * 51.2, r.f64() * 12.8]; if !s.g.solid((o[0] / 0.1) as i32, (o[1] / 0.1) as i32, (o[2] / 0.1) as i32) { starts.push(o); } }
    let t = Instant::now(); let mut segs = 0u64;
    for (i, &o) in starts.iter().enumerate() { segs += trace_listener(&s, o, 1024, 4, i as u64).segments; }
    let dt = t.elapsed().as_secs_f64();
    println!("{{\"ray_bench_world_m\":[51.2,51.2,12.8],\"occupancy_MB\":{:.1},\"segments\":{},\"seg_per_s_1thread\":{:.3e},\"us_per_segment\":{:.3}}}", s.g.bricks.len() as f64 * 8.0 / 1e6, segs, segs as f64 / dt, dt / segs as f64 * 1e6);
    let t = Instant::now();
    let total: u64 = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..4).map(|k| { let s = &s; let st = &starts; sc.spawn(move || { let mut c = 0; for (i, &o) in st.iter().enumerate().skip(k).step_by(4) { c += trace_listener(s, o, 1024, 4, i as u64).segments; } c }) }).collect();
        hs.into_iter().map(|h| h.join().unwrap()).sum()
    });
    let dt = t.elapsed().as_secs_f64();
    println!("{{\"seg_per_s_4threads\":{:.3e}}}", total as f64 / dt);
}

fn run_flood() {
    use airgraph::*;
    // accuracy scenes (12.8 x 12.8 x 3.2 m, 10 cm voxels), closed domain
    for (name, hole) in [("wall_end_edge", false), ("small_hole_0.4m", true)] {
        let mut g = grid::Grid::new(128, 128, 32);
        if !hole { g.fill_box([64, 0, 0], [66, 80, 32], true); } else { g.fill_box([64, 0, 0], [66, 128, 32], true); g.fill_box([64, 60, 14], [66, 64, 18], false); }
        let ag = AirGraph::build(&g);
        let src = [32.0, 40.0, 16.0]; let lis = [96.0, 40.0, 16.0];
        let truth = if !hole { (32f64 * 32.0 + 40.0 * 40.0).sqrt() + 2.0 + (30f64 * 30.0 + 40.0 * 40.0).sqrt() } else { (32f64 * 32.0 + 20.0 * 20.0).sqrt() + 2.0 + (30f64 * 30.0 + 20.0 * 20.0).sqrt() };
        let ls = ag.node_at(&g, lis).unwrap(); let sn = ag.node_at(&g, src).unwrap();
        let mut dist = vec![]; let mut par = vec![]; ag.dijkstra(ls, &mut dist, &mut par);
        let mut pts = vec![src]; let mut u = sn;
        loop { let c = ag.centroid[u as usize]; pts.push([c[0] as f64, c[1] as f64, c[2] as f64]); if u == ls { break; } u = par[u as usize]; }
        pts.push(lis);
        let raw = path_len(&pts);
        let (p0, q0) = string_pull(&g, &pts, 0); let (p1, q1) = string_pull(&g, &pts, 4);
        println!("{{\"scene\":\"{}\",\"truth_m\":{:.3},\"graph_path_m\":{:.3},\"err_graph\":{:.3},\"pulled_m\":{:.3},\"err_pulled\":{:.4},\"relaxed_m\":{:.3},\"err_relaxed\":{:.4},\"los_queries\":[{},{}],\"path_nodes\":{},\"nodes\":{}}}",
            name, truth / 10.0, raw / 10.0, raw / truth - 1.0, path_len(&p0) / 10.0, path_len(&p0) / truth - 1.0, path_len(&p1) / 10.0, path_len(&p1) / truth - 1.0, q0, q1, pts.len(), ag.centroid.len());
    }
    // performance: building 51.2 x 51.2 x 12.8 m
    let g = acoustic_rays::building(512, 512, 128, 9);
    let t = Instant::now(); let ag = AirGraph::build(&g); let tb = t.elapsed().as_secs_f64();
    let mut r = rng::Pcg32::new(3, 3); let mut lis = [0.0; 3];
    loop { lis = [r.f64() * 512.0, r.f64() * 512.0, r.f64() * 128.0]; if ag.node_at(&g, lis).is_some() { break; } }
    let ls = ag.node_at(&g, lis).unwrap(); let mut dist = vec![]; let mut par = vec![];
    let mut best = f64::MAX; for _ in 0..5 { let t = Instant::now(); ag.dijkstra(ls, &mut dist, &mut par); best = best.min(t.elapsed().as_secs_f64()); }
    let reach = dist.iter().filter(|&&d| d != u32::MAX).count();
    // incremental: recompute components of 1000 coarse cells (simulates local edits)
    let mut labels = vec![0u16; (CS * CS * CS) as usize]; let mut stack = vec![];
    let t = Instant::now(); let mut cnt = 0usize;
    for k in 0..1000 { let c = (k * 37) as i32; let (x, y, z) = (c % ag.cx, (c / ag.cx) % ag.cy, (c / (ag.cx * ag.cy)) % ag.cz); cnt += cell_comp_count(&g, x, y, z, &mut labels, &mut stack); }
    let tc = t.elapsed().as_secs_f64() / 1000.0;
    // string-pull cost for 32 random reachable sources
    let t = Instant::now(); let mut q = 0; let mut np = 0;
    let mut sources = 0;
    while sources < 32 {
        let s = [r.f64() * 512.0, r.f64() * 512.0, r.f64() * 128.0]; let Some(sn) = ag.node_at(&g, s) else { continue }; if dist[sn as usize] == u32::MAX { continue; }
        let mut pts = vec![s]; let mut u = sn;
        loop { let c = ag.centroid[u as usize]; pts.push([c[0] as f64, c[1] as f64, c[2] as f64]); if u == ls { break; } u = par[u as usize]; }
        pts.push(lis); np += pts.len(); let (_, qq) = string_pull(&g, &pts, 2); q += qq; sources += 1;
    }
    let tsp = t.elapsed().as_secs_f64();
    println!("{{\"airgraph_world_m\":[51.2,51.2,12.8],\"coarse_cell_m\":0.8,\"build_full_s\":{:.3},\"nodes\":{},\"edges\":{},\"dijkstra_ms\":{:.2},\"reachable\":{},\"cell_recompute_us\":{:.2},\"_cnt\":{},\"stringpull_32src_ms\":{:.2},\"avg_path_nodes\":{:.1},\"los_queries\":{}}}",
        tb, ag.centroid.len(), ag.adj.len() / 2, best * 1e3, reach, tc * 1e6, cnt, tsp * 1e3, np as f64 / 32.0, q);
}
fn cell_comp_count(g: &grid::Grid, x: i32, y: i32, z: i32, labels: &mut [u16], stack: &mut Vec<(i32, i32, i32)>) -> usize {
    airgraph::cell_components_pub(g, x, y, z, labels, stack)
}

fn run_voice() {
    let fs = 48000.0f64; let block = 256; let seconds = 2.0; let nblocks = (fs * seconds / block as f64) as usize;
    let mut r = rng::Pcg32::new(5, 5); let input: Vec<f32> = (0..block).map(|_| r.f64() as f32 - 0.5).collect();
    let nv = 16; // voices processed per measurement
    let mut outl = vec![0f32; block]; let mut outr = vec![0f32; block]; let mut scratch = Vec::with_capacity(block + 512);
    let report = |name: &str, secs: f64| { let ns = secs / (nblocks * block * nv) as f64 * 1e9; println!("{{\"chain\":\"{}\",\"ns_per_voice_sample\":{:.2},\"voices_per_core_100pct\":{:.0}}}", name, ns, 1e9 / (ns * fs)); };
    // front-end only
    let mut vs: Vec<voice::Voice> = (0..nv).map(|i| voice::Voice::new(1, i as u32)).collect();
    let t = Instant::now(); for _ in 0..nblocks { for v in vs.iter_mut() { for &x in &input { outl[0] += v.front(x); } } } black_box(&outl); report("delay+3biquad+gain", t.elapsed().as_secs_f64());
    for taps in [32usize, 64, 128, 256] {
        for xf in [false, true] {
            let mut vs: Vec<voice::Voice> = (0..nv).map(|i| voice::Voice::new(taps, i as u32)).collect();
            let t = Instant::now();
            for _ in 0..nblocks { for v in vs.iter_mut() { voice::process_binaural_block(v, &input, &mut scratch, &mut outl, &mut outr, xf); } }
            black_box((&outl, &outr)); report(&format!("front+binauralFIR{}{}", taps, if xf { "+crossfade" } else { "" }), t.elapsed().as_secs_f64());
        }
    }
    for order in [1usize, 3] {
        let nch = (order + 1) * (order + 1); let gains: Vec<f32> = (0..nch).map(|c| 0.1 * c as f32).collect();
        let mut bus = vec![vec![0f32; block]; nch];
        let mut vs: Vec<voice::Voice> = (0..nv).map(|i| voice::Voice::new(1, i as u32)).collect();
        let t = Instant::now(); for _ in 0..nblocks { for v in vs.iter_mut() { voice::process_ambi(v, &input, &gains, &mut bus); } } black_box(&bus);
        report(&format!("front+ambisonic_encode_order{}", order), t.elapsed().as_secs_f64());
    }
}

fn run_fdtd() {
    let n = 192usize; let cells = n * n * n;
    let mut prev = vec![0f32; cells]; let mut cur = vec![0f32; cells]; cur[(n / 2) * n * n + (n / 2) * n + n / 2] = 1.0;
    for _ in 0..3 { fdtd::step_parallel(&mut prev, &cur, n, 4); std::mem::swap(&mut prev, &mut cur); } // warm-up: first-touch page faults
    for threads in [1usize, 2, 4, 1] {
        let steps = 20; let t = Instant::now();
        for _ in 0..steps { fdtd::step_parallel(&mut prev, &cur, n, threads); std::mem::swap(&mut prev, &mut cur); }
        let dt = t.elapsed().as_secs_f64();
        println!("{{\"fdtd_n\":{},\"threads\":{},\"Mcell_updates_per_s\":{:.1}}}", n, threads, (cells * steps) as f64 / dt / 1e6);
    }
    black_box(&cur);
}
