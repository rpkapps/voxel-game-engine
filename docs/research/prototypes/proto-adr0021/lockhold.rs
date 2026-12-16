// Uncontended hold time of one consumer pull under ADR 0021 draft section 6:
// lock a Mutex<VecDeque<Arc<Epoch>>>, clone the Arcs with to > last_to into a pre-reserved Vec,
// unlock. Measured for 1 and 64 epochs pulled. Single thread; OS preemption is not measured.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Instant;

struct Epoch { to: u64, _payload: Vec<u8> }

fn main() {
    let q: Mutex<VecDeque<Arc<Epoch>>> = Mutex::new(VecDeque::with_capacity(129));
    {
        let mut g = q.lock().unwrap();
        for t in 1..=64u64 { g.push_back(Arc::new(Epoch { to: t, _payload: vec![0u8; 1024] })); }
    }
    let mut out: Vec<Arc<Epoch>> = Vec::with_capacity(64);
    for &(label, last_to) in &[("pull 1 epoch", 63u64), ("pull 64 epochs", 0u64)] {
        let n = 1_000_000usize;
        let mut ns: Vec<u64> = Vec::with_capacity(n);
        for _ in 0..n {
            out.clear(); // drops happen outside the timed section below
            let t0 = Instant::now();
            {
                let g = q.lock().unwrap();
                for e in g.iter() { if e.to > last_to { out.push(e.clone()); } }
            }
            ns.push(t0.elapsed().as_nanos() as u64);
        }
        ns.sort_unstable();
        let mean = ns.iter().sum::<u64>() as f64 / n as f64;
        println!("{label}: n={n} mean={mean:.0} ns p50={} p99={} p99.9={} max={} ns",
                 ns[n / 2], ns[n * 99 / 100], ns[n * 999 / 1000], ns[n - 1]);
    }
}
