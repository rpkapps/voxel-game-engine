// Throwaway prototype: deterministic parallel reduction (static decomposition, dynamic scheduling,
// fixed-order combine) vs rayon's adaptive reduce; plus job dispatch overhead of a tiny std-only pool.
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

fn hash(mut x: u64) -> u64 {
    x ^= x >> 33; x = x.wrapping_mul(0xff51afd7ed558ccd); x ^= x >> 33;
    x = x.wrapping_mul(0xc4ceb9fe1a85ec53); x ^= x >> 33; x
}

// ---------- minimal persistent pool: one "parallel_for over chunk indices" at a time ----------
type Job = Arc<dyn Fn(usize) + Send + Sync>;
struct Shared { epoch: u64, job: Option<(Job, usize)>, done_workers: usize, quit: bool }
struct Pool { n: usize, st: Arc<(Mutex<Shared>, Condvar, Condvar)>, next: Arc<AtomicUsize>, hs: Vec<std::thread::JoinHandle<()>> }
impl Pool {
    fn new(n: usize) -> Pool {
        let st = Arc::new((Mutex::new(Shared { epoch: 0, job: None, done_workers: 0, quit: false }), Condvar::new(), Condvar::new()));
        let next = Arc::new(AtomicUsize::new(0));
        let mut hs = Vec::new();
        for _ in 1..n { // caller thread is worker 0
            let (st, next) = (st.clone(), next.clone());
            hs.push(std::thread::spawn(move || {
                let mut seen = 0u64;
                loop {
                    let (job, cnt) = {
                        let mut g = st.0.lock().unwrap();
                        while g.epoch == seen && !g.quit { g = st.1.wait(g).unwrap(); }
                        if g.quit { return; }
                        seen = g.epoch;
                        g.job.clone().unwrap()
                    };
                    loop { let i = next.fetch_add(1, Ordering::Relaxed); if i >= cnt { break; } job(i); }
                    let mut g = st.0.lock().unwrap();
                    g.done_workers += 1;
                    if g.done_workers == n - 1 { st.2.notify_one(); }
                }
            }));
        }
        Pool { n, st, next, hs }
    }
    /// run f(i) for i in 0..cnt; which thread runs which i is dynamic, results must go to slot i.
    fn parallel_for(&self, cnt: usize, f: Job) {
        self.next.store(0, Ordering::Relaxed);
        if self.n > 1 {
            let mut g = self.st.0.lock().unwrap();
            g.job = Some((f.clone(), cnt)); g.done_workers = 0; g.epoch += 1;
            self.st.1.notify_all();
        }
        loop { let i = self.next.fetch_add(1, Ordering::Relaxed); if i >= cnt { break; } f(i); }
        if self.n > 1 {
            let mut g = self.st.0.lock().unwrap();
            while g.done_workers < self.n - 1 { g = self.st.2.wait(g).unwrap(); }
            g.job = None;
        }
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.st.0.lock().unwrap().quit = true; self.st.1.notify_all();
        for h in self.hs.drain(..) { h.join().unwrap(); }
    }
}

const CHUNK: usize = 1 << 14;
fn chunk_sum(x: &[f32]) -> f32 { let mut s = 0.0f32; for &v in x { s += v; } s }
fn tree_sum(v: &[f32]) -> f32 { // fixed pairwise tree in index order
    if v.len() == 1 { return v[0]; }
    let m = v.len().next_power_of_two() / 2;
    tree_sum(&v[..m]) + tree_sum(&v[m..])
}

fn main() {
    let n = 1usize << 24;
    let data: Arc<Vec<f32>> = Arc::new((0..n as u64).map(|i| {
        let h = hash(i);
        let mag = 10f32.powi((h % 7) as i32 - 3);
        (((h >> 11) as f64 / (1u64 << 53) as f64) as f32 - 0.5) * mag
    }).collect());
    let t = Instant::now(); let s_seq = chunk_sum(&data); let t_seq = t.elapsed().as_secs_f64();
    println!("sequential naive f32 sum: {:e} ({:.2} ms)", s_seq, t_seq * 1e3);
    let nchunks = n / CHUNK;
    let mut det_results = BTreeSet::new();
    for threads in 1..=4 {
        let pool = Pool::new(threads);
        let slots: Arc<Vec<AtomicUsize>> = Arc::new((0..nchunks).map(|_| AtomicUsize::new(0)).collect());
        let mut best = f64::MAX; let mut r = 0f32;
        for _ in 0..10 {
            let (d, sl) = (data.clone(), slots.clone());
            let t = Instant::now();
            pool.parallel_for(nchunks, Arc::new(move |i| {
                let s = chunk_sum(&d[i * CHUNK..(i + 1) * CHUNK]);
                sl[i].store(s.to_bits() as usize, Ordering::Relaxed);
            }));
            let v: Vec<f32> = slots.iter().map(|a| f32::from_bits(a.load(Ordering::Relaxed) as u32)).collect();
            r = tree_sum(&v);
            best = best.min(t.elapsed().as_secs_f64());
            det_results.insert(r.to_bits());
        }
        println!("deterministic pool, {threads} threads: {:e} best {:.2} ms", r, best * 1e3);
    }
    println!("deterministic: distinct bit patterns over 4 thread counts x 10 runs = {}", det_results.len());

    let mut ray_results = BTreeSet::new(); let mut rayd_results = BTreeSet::new();
    for threads in 1..=4 {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
        let (mut best, mut bestd) = (f64::MAX, f64::MAX);
        for _ in 0..10 {
            let t = Instant::now();
            let s: f32 = pool.install(|| data.par_iter().sum());
            best = best.min(t.elapsed().as_secs_f64());
            ray_results.insert(s.to_bits());
            let t = Instant::now();
            let v: Vec<f32> = pool.install(|| data.par_chunks(CHUNK).map(chunk_sum).collect());
            let sd = tree_sum(&v);
            bestd = bestd.min(t.elapsed().as_secs_f64());
            rayd_results.insert(sd.to_bits());
        }
        println!("rayon {threads} threads: par_iter().sum() best {:.2} ms; par_chunks+ordered tree best {:.2} ms", best * 1e3, bestd * 1e3);
    }
    println!("rayon par_iter().sum(): distinct bit patterns over 4 thread counts x 10 runs = {}", ray_results.len());
    println!("rayon par_chunks+ordered tree: distinct bit patterns = {} (same value as own pool: {})", rayd_results.len(), rayd_results == det_results);

    spin_bench();
    // dispatch overhead: empty parallel_for with 64 tasks, 20k dispatches
    for threads in [1usize, 4] {
        let pool = Pool::new(threads);
        let f: Job = Arc::new(|_i| {});
        let t = Instant::now();
        for _ in 0..20000 { pool.parallel_for(64, f.clone()); }
        let own = t.elapsed().as_secs_f64() / 20000.0;
        let rp = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
        let t = Instant::now();
        for _ in 0..20000 { rp.install(|| (0..64).into_par_iter().for_each(|_| {})); }
        let ray = t.elapsed().as_secs_f64() / 20000.0;
        println!("dispatch of 64 empty tasks, {threads} threads: own condvar pool {:.2} us, rayon {:.2} us", own * 1e6, ray * 1e6);
    }
}

// ---------- spinning variant: workers busy-wait on an epoch counter (no parking) ----------
pub mod spin {
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    pub type Job = Arc<dyn Fn(usize) + Send + Sync>;
    pub struct SpinPool { n: usize, epoch: Arc<AtomicU64>, done: Arc<AtomicUsize>, next: Arc<AtomicUsize>, cnt: Arc<AtomicUsize>, job: Arc<Mutex<Option<Job>>>, quit: Arc<AtomicBool>, hs: Vec<std::thread::JoinHandle<()>> }
    impl SpinPool {
        pub fn new(n: usize) -> Self {
            let (epoch, done, next, cnt) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
            let job: Arc<Mutex<Option<Job>>> = Arc::new(Mutex::new(None));
            let quit = Arc::new(AtomicBool::new(false));
            let mut hs = Vec::new();
            for _ in 1..n {
                let (epoch, done, next, cnt, job, quit) = (epoch.clone(), done.clone(), next.clone(), cnt.clone(), job.clone(), quit.clone());
                hs.push(std::thread::spawn(move || {
                    let mut seen = 0;
                    loop {
                        while epoch.load(Ordering::Acquire) == seen { if quit.load(Ordering::Relaxed) { return; } std::hint::spin_loop(); }
                        seen = epoch.load(Ordering::Acquire);
                        let f = job.lock().unwrap().clone().unwrap();
                        let c = cnt.load(Ordering::Acquire);
                        loop { let i = next.fetch_add(1, Ordering::Relaxed); if i >= c { break; } f(i); }
                        done.fetch_add(1, Ordering::AcqRel);
                    }
                }));
            }
            SpinPool { n, epoch, done, next, cnt, job, quit, hs }
        }
        pub fn parallel_for(&self, c: usize, f: Job) {
            *self.job.lock().unwrap() = Some(f.clone());
            self.next.store(0, Ordering::Relaxed); self.cnt.store(c, Ordering::Release); self.done.store(0, Ordering::Release);
            self.epoch.fetch_add(1, Ordering::AcqRel);
            loop { let i = self.next.fetch_add(1, Ordering::Relaxed); if i >= c { break; } f(i); }
            while self.done.load(Ordering::Acquire) < self.n - 1 { std::hint::spin_loop(); }
        }
    }
    impl Drop for SpinPool { fn drop(&mut self) { self.quit.store(true, Ordering::Relaxed); for h in self.hs.drain(..) { h.join().unwrap(); } } }
}
pub fn spin_bench() {
    for threads in [1usize, 2, 4] {
        let p = spin::SpinPool::new(threads);
        let f: spin::Job = std::sync::Arc::new(|_i| {});
        let t = std::time::Instant::now();
        for _ in 0..20000 { p.parallel_for(64, f.clone()); }
        println!("spin pool dispatch of 64 empty tasks, {threads} threads: {:.2} us", t.elapsed().as_secs_f64() / 20000.0 * 1e6);
    }
}
