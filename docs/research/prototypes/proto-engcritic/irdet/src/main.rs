// Is cachegrind's instruction count (Ir) deterministic for a multi-threaded, ordered-combine job
// pool? Variants: "spin" = workers spin-wait (bounded, ~30 us of spinning) for work before parking,
// as report 06 proposes; "park" = workers block on a condvar only; "seq" = single thread.
use std::sync::atomic::{AtomicUsize, AtomicU64, Ordering::*};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

const ITEMS: usize = 256;
static mut WORK: usize = 20_000;
fn work(i: usize) -> u64 { let mut x = i as u64 ^ 0x9e3779b97f4a7c15; for _ in 0..unsafe { WORK } { x ^= x << 13; x ^= x >> 7; x ^= x << 17; } x }

struct Pool { gen: AtomicU64, next: AtomicUsize, done: AtomicUsize, res: Vec<AtomicU64>, m: Mutex<()>, cv: Condvar, spin: bool, quit: AtomicUsize }

fn worker(p: Arc<Pool>) {
    let mut seen = 0u64;
    loop {
        // wait for a new generation
        let t0 = Instant::now();
        loop {
            if p.quit.load(Acquire) == 1 { return; }
            let g = p.gen.load(Acquire);
            if g != seen { seen = g; break; }
            if p.spin && t0.elapsed().as_micros() < 30 { std::hint::spin_loop(); continue; }
            let guard = p.m.lock().unwrap();
            if p.gen.load(Acquire) == seen && p.quit.load(Acquire) == 0 { let _g = p.cv.wait_timeout(guard, std::time::Duration::from_millis(5)).unwrap(); }
        }
        loop {
            let i = p.next.fetch_add(1, AcqRel);
            if i >= ITEMS { break; }
            p.res[i].store(work(i), Release);
            p.done.fetch_add(1, AcqRel);
        }
    }
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or("park".into());
    let threads: usize = std::env::args().nth(2).map(|s| s.parse().unwrap()).unwrap_or(3);
    let ticks = 50;
    if let Some(w) = std::env::args().nth(3) { unsafe { WORK = w.parse().unwrap(); } }
    let mut acc = 0u64;
    if mode == "seq" {
        for t in 0..ticks { let mut h = t as u64; for i in 0..ITEMS { h = h.wrapping_mul(31).wrapping_add(work(i)); } acc ^= h; }
    } else {
        let p = Arc::new(Pool { gen: AtomicU64::new(0), next: AtomicUsize::new(ITEMS), done: AtomicUsize::new(0), res: (0..ITEMS).map(|_| AtomicU64::new(0)).collect(), m: Mutex::new(()), cv: Condvar::new(), spin: mode == "spin", quit: AtomicUsize::new(0) });
        let hs: Vec<_> = (0..threads).map(|_| { let p = p.clone(); std::thread::spawn(move || worker(p)) }).collect();
        for t in 0..ticks {
            p.done.store(0, Release); p.next.store(0, Release);
            p.gen.fetch_add(1, AcqRel);
            { let _g = p.m.lock().unwrap(); p.cv.notify_all(); }
            while p.done.load(Acquire) < ITEMS { std::hint::spin_loop(); std::thread::yield_now(); }
            let mut h = t as u64; for i in 0..ITEMS { h = h.wrapping_mul(31).wrapping_add(p.res[i].load(Acquire)); } // ordered combine
            acc ^= h;
        }
        p.quit.store(1, Release); { let _g = p.m.lock().unwrap(); p.cv.notify_all(); }
        for h in hs { h.join().unwrap(); }
    }
    println!("{mode} result {acc:016x}");
}
