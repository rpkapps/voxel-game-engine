// Throwaway: measures timing noise of a few kernel types on this VM, and implements the
// statistics a tiny custom harness would need (median, MAD, bootstrap CI of the median).
use std::hint::black_box;
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) * n as u64 >> 32) as usize
    }
}

fn kernel_alu(iters: u64) -> u64 {
    let mut x = 0x1234_5678_9abc_def0u64;
    let mut acc = 0u64;
    for i in 0..iters {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        acc = acc.wrapping_add(x.count_ones() as u64 ^ i);
    }
    acc
}

fn make_chase(n: usize, seed: u64) -> Vec<u32> {
    // Sattolo's algorithm: a single cycle through all n slots.
    let mut v: Vec<u32> = (0..n as u32).collect();
    let mut r = Rng(seed);
    for i in (1..n).rev() {
        let j = r.below(i);
        v.swap(i, j);
    }
    v
}

fn kernel_mem(chase: &[u32], steps: usize) -> u32 {
    let mut p = 0u32;
    for _ in 0..steps {
        p = chase[p as usize];
    }
    p
}

fn kernel_par(iters: u64, threads: usize) -> u64 {
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads).map(|t| s.spawn(move || kernel_alu(iters + t as u64))).collect();
        hs.into_iter().map(|h| h.join().unwrap()).fold(0, |a, b| a ^ b)
    })
}

fn kernel_stream(buf: &mut [u64]) -> u64 {
    // bandwidth-bound: read-modify-write over a large buffer
    let mut s = 0u64;
    for x in buf.iter_mut() {
        *x = x.wrapping_mul(3).wrapping_add(1);
        s = s.wrapping_add(*x);
    }
    s
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    // type-7 linear interpolation
    let h = (sorted.len() - 1) as f64 * q;
    let lo = h.floor() as usize;
    let hi = h.ceil() as usize;
    sorted[lo] + (h - lo as f64) * (sorted[hi] - sorted[lo])
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    quantile(&s, 0.5)
}

fn bootstrap_median_ci(v: &[f64], b: usize, seed: u64) -> (f64, f64) {
    let mut r = Rng(seed);
    let n = v.len();
    let mut meds = Vec::with_capacity(b);
    let mut tmp = vec![0.0; n];
    for _ in 0..b {
        for t in tmp.iter_mut() {
            *t = v[r.below(n)];
        }
        tmp.sort_by(|a, b| a.partial_cmp(b).unwrap());
        meds.push(quantile(&tmp, 0.5));
    }
    meds.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (quantile(&meds, 0.025), quantile(&meds, 0.975))
}

fn report(name: &str, samples: &[f64]) {
    let mut s = samples.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = s.len() as f64;
    let mean = s.iter().sum::<f64>() / n;
    let sd = (s.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (n - 1.0)).sqrt();
    let med = quantile(&s, 0.5);
    let devs: Vec<f64> = s.iter().map(|x| (x - med).abs()).collect();
    let mad = median(&devs);
    let (lo, hi) = bootstrap_median_ci(&s, 2000, 42);
    println!(
        "{{\"kernel\":\"{name}\",\"n\":{},\"min_us\":{:.1},\"p50_us\":{:.1},\"mean_us\":{:.1},\"p90_us\":{:.1},\"p99_us\":{:.1},\"max_us\":{:.1},\"cv_pct\":{:.2},\"mad_pct\":{:.2},\"ci95_med_pct\":{:.2},\"max_over_p50\":{:.2},\"min_over_p50\":{:.3}}}",
        s.len(),
        s[0],
        med,
        mean,
        quantile(&s, 0.9),
        quantile(&s, 0.99),
        s[s.len() - 1],
        100.0 * sd / mean,
        100.0 * mad / med,
        100.0 * (hi - lo) / 2.0 / med,
        s[s.len() - 1] / med,
        s[0] / med
    );
}

fn time_it<F: FnMut() -> u64>(mut f: F, warm: usize, n: usize) -> Vec<f64> {
    let mut sink = 0u64;
    for _ in 0..warm {
        sink ^= f();
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let t0 = Instant::now();
        sink ^= black_box(f());
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    black_box(sink);
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("all");
    let n: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(300);
    match mode {
        // fixed-work runs for valgrind instruction counting
        "alu_once" => {
            let it: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2_000_000); println!("{}", kernel_alu(black_box(it)));
            return;
        }
        "mem_once" => {
            let c = make_chase(1 << 24, 7);
            println!("{}", kernel_mem(&c, black_box(1_000_000)));
            return;
        }
        _ => {}
    }
    // timer overhead
    {
        let k = 1_000_000;
        let t0 = Instant::now();
        let mut acc = 0u128;
        for _ in 0..k {
            acc += black_box(Instant::now()).elapsed().as_nanos();
        }
        black_box(acc);
        let per = t0.elapsed().as_nanos() as f64 / k as f64 / 2.0;
        println!("{{\"timer_overhead_ns\":{per:.1}}}");
    }
    let chase = make_chase(1 << 26, 7); // 64 M entries * 4 B = 256 MiB
    let mut big = vec![1u64; 1 << 25]; // 256 MiB
    if mode == "all" || mode == "alu" {
        let s = time_it(|| kernel_alu(black_box(500_000)), 50, n);
        report("alu_0.5M", &s);
    }
    if mode == "all" || mode == "mem" {
        let s = time_it(|| kernel_mem(&chase, black_box(20_000)) as u64, 20, n);
        report("chase_256MiB_20k", &s);
    }
    if mode == "all" || mode == "stream" {
        let s = time_it(|| kernel_stream(&mut big), 3, n.min(100));
        report("stream_rmw_256MiB", &s);
    }
    if mode == "all" || mode == "par" {
        let s = time_it(|| kernel_par(black_box(500_000), 4), 20, n);
        report("par4_alu_0.5M", &s);
        let s = time_it(|| kernel_par(black_box(500_000), 3), 20, n);
        report("par3_alu_0.5M", &s);
    }
}
