//! Shared helpers for the integration tests. Independent of the crate's internals.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use vx_jobs::REDUCE_BLOCK_LEN;

/// SplitMix64 finaliser: a counter-based generator (no sequential state).
pub fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Pseudo-random f32 built from bits (no libm): random sign, magnitude in [2^-10, 2^11).
pub fn random_f32(seed: u64, i: u64) -> f32 {
    let h = mix(seed ^ mix(i));
    let sign = ((h & 1) as u32) << 31;
    let exponent = (127 - 10 + ((h >> 1) % 21) as u32) << 23;
    let mantissa = ((h >> 8) as u32) & 0x007F_FFFF;
    f32::from_bits(sign | exponent | mantissa)
}

/// Reference implementation of the documented `map_reduce_ordered` shape, written directly from
/// the recursive definition (independent of the crate's streaming evaluation).
pub fn reference_reduce<R: Clone>(values: &[R], combine: &impl Fn(R, R) -> R) -> Option<R> {
    if values.is_empty() {
        return None;
    }
    let blocks: Vec<R> =
        values.chunks(REDUCE_BLOCK_LEN).map(|c| c[1..].iter().cloned().fold(c[0].clone(), combine)).collect();
    fn rec<R: Clone>(b: &[R], lo: usize, hi: usize, size: usize, combine: &impl Fn(R, R) -> R) -> R {
        if size == 1 {
            return b[lo].clone();
        }
        let mid = lo + size / 2;
        if mid >= hi {
            return rec(b, lo, hi, size / 2, combine);
        }
        combine(rec(b, lo, mid, size / 2, combine), rec(b, mid, hi, size / 2, combine))
    }
    Some(rec(&blocks, 0, blocks.len(), blocks.len().next_power_of_two(), combine))
}

/// Busy work whose cost varies per item, so threads finish chunks out of order.
pub fn busy(i: usize, max_iters: u64) -> u64 {
    let iters = mix(i as u64) % (max_iters + 1);
    let mut h = i as u64;
    for _ in 0..iters {
        h = mix(h);
    }
    std::hint::black_box(h)
}

/// A barrier that panics instead of hanging when not all parties arrive in time.
pub struct TimedBarrier {
    state: Mutex<(usize, usize)>,
    cv: Condvar,
    parties: usize,
}

impl TimedBarrier {
    pub fn new(parties: usize) -> Self {
        TimedBarrier { state: Mutex::new((0, 0)), cv: Condvar::new(), parties }
    }

    pub fn wait(&self, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        let mut st = self.state.lock().unwrap();
        let generation = st.1;
        st.0 += 1;
        if st.0 == self.parties {
            st.0 = 0;
            st.1 += 1;
            self.cv.notify_all();
            return;
        }
        while st.1 == generation {
            let now = Instant::now();
            assert!(now < deadline, "TimedBarrier: only {} of {} parties arrived", st.0, self.parties);
            st = self.cv.wait_timeout(st, deadline - now).unwrap().0;
        }
    }
}

/// A value that counts its live instances in a shared counter.
#[derive(Debug)]
pub struct Tracked {
    pub value: usize,
    live: Arc<AtomicUsize>,
}

impl Tracked {
    pub fn new(value: usize, live: &Arc<AtomicUsize>) -> Self {
        live.fetch_add(1, Ordering::Relaxed);
        Tracked { value, live: Arc::clone(live) }
    }
}

impl Drop for Tracked {
    fn drop(&mut self) {
        self.live.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Polls `cond` until it holds, failing the test after `timeout`.
pub fn eventually(timeout: Duration, mut cond: impl FnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    while !cond() {
        assert!(Instant::now() < deadline, "condition not reached within {timeout:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The panic message of a caught panic payload.
pub fn message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else {
        "<non-string payload>".to_string()
    }
}
