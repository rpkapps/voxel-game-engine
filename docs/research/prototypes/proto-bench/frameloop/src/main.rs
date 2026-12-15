// Throwaway: fixed-work 60 Hz frame loop on this VM. How heavy are the tails that the VM alone
// adds to a perfectly constant workload? (Tells us whether frame-time tails can be judged here.)
use std::hint::black_box;
use std::time::{Duration, Instant};
fn work(iters: u64) -> u64 {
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
fn q(s: &[f64], p: f64) -> f64 {
    let h = (s.len() - 1) as f64 * p;
    let lo = h.floor() as usize;
    s[lo] + (h - lo as f64) * (s[h.ceil() as usize] - s[lo])
}
fn main() {
    let frames: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(2000);
    let iters: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(1_700_000); // ~4 ms
    let period = Duration::from_nanos(16_666_667);
    let mut t_next = Instant::now() + period;
    let mut w = Vec::with_capacity(frames);
    let mut sink = 0u64;
    for _ in 0..frames {
        let t0 = Instant::now();
        sink ^= work(black_box(iters));
        w.push(t0.elapsed().as_secs_f64() * 1e3);
        let now = Instant::now();
        if now < t_next {
            std::thread::sleep(t_next - now);
        }
        t_next += period;
    }
    black_box(sink);
    let mut s = w.clone();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p50 = q(&s, 0.5);
    let over = |k: f64| w.iter().filter(|&&x| x > k * p50).count();
    println!(
        "{{\"frames\":{},\"work_p50_ms\":{:.3},\"p99_ms\":{:.3},\"p99_9_ms\":{:.3},\"max_ms\":{:.3},\"p99_over_p50\":{:.3},\"n_over_1.25x\":{},\"n_over_1.5x\":{},\"n_over_2x\":{}}}",
        frames, p50, q(&s, 0.99), q(&s, 0.999), s[s.len() - 1], q(&s, 0.99) / p50, over(1.25), over(1.5), over(2.0)
    );
}
