//! vx-jobs measurements. Run: `cargo bench -p vx-jobs --bench jobs` (add `-- --quick` for a short
//! smoke run). Prints one JSON object per line. Wall-clock numbers depend on machine load; the
//! README records the numbers of one run together with the machine and the command.

use std::hint::black_box;
use std::time::{Duration, Instant};

use vx_jobs::{Chunking, JobConfig, JobSystem, Spin};

fn sorted(mut v: Vec<f64>) -> Vec<f64> {
    v.sort_by(|a, b| a.total_cmp(b));
    v
}

/// Nearest-rank percentile of a sorted, non-empty slice.
fn pct(sorted: &[f64], p: f64) -> f64 {
    let rank = ((p / 100.0) * sorted.len() as f64).ceil().max(1.0) as usize;
    sorted[rank.min(sorted.len()) - 1]
}

fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name"))
                .map(|l| l.split(':').nth(1).unwrap_or("").trim().to_string())
        })
        .unwrap_or_else(|| "unknown".to_string())
}

/// Back-to-back calls: workers are still spinning from the previous call.
fn overhead_hot(jobs: &JobSystem, chunking: Chunking, samples: usize, calls: usize) -> Vec<f64> {
    let items = [0u32; 64];
    for _ in 0..calls {
        black_box(jobs.for_each_ordered_with(black_box(&items), chunking, |_, x| {
            black_box(x);
        }));
    }
    let mut per_call_ns = Vec::with_capacity(samples);
    for _ in 0..samples {
        let t = Instant::now();
        for _ in 0..calls {
            black_box(jobs.for_each_ordered_with(black_box(&items), chunking, |_, x| {
                black_box(x);
            }));
        }
        per_call_ns.push(t.elapsed().as_nanos() as f64 / calls as f64);
    }
    sorted(per_call_ns)
}

/// Isolated calls after an idle gap longer than the spin window: workers are parked.
fn overhead_cold(jobs: &JobSystem, calls: usize) -> Vec<f64> {
    let items = [0u32; 64];
    let mut ns = Vec::with_capacity(calls);
    for _ in 0..calls {
        std::thread::sleep(Duration::from_micros(300));
        let t = Instant::now();
        black_box(jobs.for_each_ordered(black_box(&items), |x| {
            black_box(x);
        }));
        ns.push(t.elapsed().as_nanos() as f64);
    }
    sorted(ns)
}

/// Latency-bound integer work (~5 cycles per iteration).
fn heavy(x: u64, iters: u32) -> u64 {
    let mut h = x;
    for _ in 0..iters {
        h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29) ^ 0x5851_F42D_4C95_7F2D;
    }
    h
}

fn main() {
    let quick = std::env::args().any(|a| a == "--quick");
    let (samples, calls, cold_calls, rounds) = if quick { (5, 200, 50, 2) } else { (31, 2000, 2000, 9) };
    println!(
        "{{\"bench\":\"meta\",\"cpu\":\"{}\",\"available_parallelism\":{},\"quick\":{quick}}}",
        cpu_model(),
        std::thread::available_parallelism().map_or(0, |n| n.get())
    );

    // 1. Overhead of an empty for_each_ordered over 64 items.
    for workers in [0usize, 1, 2, 3, 4] {
        for (spin_name, spin) in [("30us", vx_jobs::DEFAULT_SPIN), ("none", Spin::None)] {
            let jobs = JobSystem::with_config(JobConfig::new(workers).with_spin(spin));
            for (chunk_name, chunking) in
                [("auto(64 chunks)", Chunking::Auto), ("len16(4 chunks)", Chunking::Len(16))]
            {
                let s = overhead_hot(&jobs, chunking, samples, calls);
                println!(
                    "{{\"bench\":\"empty64_hot\",\"workers\":{workers},\"spin\":\"{spin_name}\",\"chunking\":\"{chunk_name}\",\"samples\":{},\"calls_per_sample\":{calls},\"ns_per_call_median\":{:.0},\"min\":{:.0},\"max\":{:.0}}}",
                    s.len(),
                    pct(&s, 50.0),
                    s[0],
                    s[s.len() - 1]
                );
            }
            let c = overhead_cold(&jobs, cold_calls);
            println!(
                "{{\"bench\":\"empty64_after_idle_300us\",\"workers\":{workers},\"spin\":\"{spin_name}\",\"calls\":{},\"ns_p50\":{:.0},\"ns_p90\":{:.0},\"ns_p99\":{:.0},\"ns_max\":{:.0}}}",
                c.len(),
                pct(&c, 50.0),
                pct(&c, 90.0),
                pct(&c, 99.0),
                c[c.len() - 1]
            );
        }
    }

    // 2. Compute-bound map: speedup over the inline baseline. Configurations are interleaved
    //    round by round so that slow drifts of the host affect all of them alike.
    let items: Vec<u64> = (0..2048).collect();
    let iters = if quick { 2_000 } else { 20_000 };
    let expected = JobSystem::new(0).for_each_ordered(&items, |&x| heavy(x, iters));
    let worker_counts = [0usize, 1, 2, 3, 4];
    let pools: Vec<JobSystem> = worker_counts.iter().map(|&w| JobSystem::new(w)).collect();
    let mut times: Vec<Vec<f64>> = vec![Vec::new(); pools.len()];
    for _ in 0..rounds {
        for (k, jobs) in pools.iter().enumerate() {
            let t = Instant::now();
            let out = jobs.for_each_ordered(black_box(&items), |&x| heavy(x, iters));
            times[k].push(t.elapsed().as_secs_f64() * 1e3);
            assert!(out == expected, "result mismatch");
        }
    }
    let base = pct(&sorted(times[0].clone()), 50.0);
    for (k, &workers) in worker_counts.iter().enumerate() {
        let t = sorted(times[k].clone());
        let med = pct(&t, 50.0);
        println!(
            "{{\"bench\":\"compute_map_2048x{iters}\",\"workers\":{workers},\"threads\":{},\"runs\":{},\"ms_median\":{med:.2},\"ms_min\":{:.2},\"ms_max\":{:.2},\"speedup_vs_inline\":{:.2}}}",
            workers + 1,
            t.len(),
            t[0],
            t[t.len() - 1],
            base / med
        );
    }

    // 3. 16M-element f32 sum (memory-bound): ordered reduction vs a naive sequential fold.
    let n = if quick { 1 << 20 } else { 1 << 24 };
    let data: Vec<f32> =
        (0..n as u32).map(|i| ((i.wrapping_mul(2_654_435_761) >> 8) as f32) * 1e-6 - 8.0).collect();
    let mut naive = Vec::new();
    let mut bits = None;
    let mut sums: Vec<Vec<f64>> = vec![Vec::new(); pools.len()];
    for _ in 0..rounds {
        let t = Instant::now();
        black_box(black_box(&data).iter().fold(0.0f32, |a, &b| a + b));
        naive.push(t.elapsed().as_secs_f64() * 1e3);
        for (k, jobs) in pools.iter().enumerate() {
            let t = Instant::now();
            let s = jobs.map_reduce_ordered(black_box(&data), |x| *x, || 0.0f32, |a, b| a + b);
            sums[k].push(t.elapsed().as_secs_f64() * 1e3);
            assert_eq!(*bits.get_or_insert(s.to_bits()), s.to_bits(), "sum not bit-identical");
        }
    }
    let naive = sorted(naive);
    println!(
        "{{\"bench\":\"sum_f32_{n}_naive_fold\",\"ms_median\":{:.2},\"ms_min\":{:.2}}}",
        pct(&naive, 50.0),
        naive[0]
    );
    for (k, &workers) in worker_counts.iter().enumerate() {
        let t = sorted(sums[k].clone());
        println!(
            "{{\"bench\":\"sum_f32_{n}_map_reduce_ordered\",\"workers\":{workers},\"ms_median\":{:.2},\"ms_min\":{:.2},\"ms_max\":{:.2}}}",
            pct(&t, 50.0),
            t[0],
            t[t.len() - 1]
        );
    }
}
