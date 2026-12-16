//! B-EPOCH-1's M1 stage as `vx-bench` benchmarks (ADR 0021 V19, §12): the producer's work per
//! tick (`add_apply` and `finish_tick` with publication, against the applies alone), merge, a
//! binary-counter fold, image build, `pull_since` and an idle `flush`, on a synthetic world
//! (Uniform ground, a layered surface, towers) with a cyclic edit workload, so every iteration
//! runs in steady state. The scenario runner with consumer scripts and fixture worlds is the
//! example `b_epoch_1` (`cargo run --release -p vx-epoch --example b_epoch_1`).
//!
//! Each benchmark's params carry its deterministic counters (records, payload bytes, epoch and
//! image bytes, merges), computed by a separate deterministic run in the setup, so a record
//! carries the work next to its time or instruction count.
//!
//! Run: `cargo bench -p vx-epoch --bench b_epoch_1 -- --out <file>` (`--mode icount` for
//! instruction counts, `--mode alloc` for allocation counts). `--out` (or `VX_BENCH_OUT`) is
//! required to measure: vx-bench has no default; a relative path resolves in `crates/vx-epoch/`.

use std::sync::Arc;

use vx_bench::{Bencher, Params, Runner, black_box};
use vx_core::IVec3;
use vx_epoch::consumer::BinaryCounterFold;
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::{Epoch, EpochLog, EpochProducer, merge};
use vx_voxel::{ChunkKey, EditOp, Extent, MatFilter, MaterialId, Shape, VoxelWorld, WorldSource};

/// Uniform ground below y = 64, a layered surface up to y ≈ 94, towers up to y ≈ 142.
struct Synthetic;

impl WorldSource for Synthetic {
    fn material(&self, p: IVec3) -> MaterialId {
        if p.y < 64 {
            return 1;
        }
        let tri = |v: i32, q: i32| (v.rem_euclid(q) - q / 2).abs();
        let h = 72 + tri(p.x, 96) / 4 + tri(p.z + 17, 80) / 4;
        let tower = p.x.rem_euclid(160) < 12 && p.z.rem_euclid(160) < 12 && p.y < h + 48;
        if p.y < h - 3 {
            2
        } else if p.y < h || tower {
            3 + (p.x / 8 + p.z / 8).rem_euclid(3) as MaterialId
        } else {
            0
        }
    }

    fn chunk_hint(&self, c: ChunkKey) -> Option<MaterialId> {
        if c.y == 0 {
            Some(1)
        } else if c.y >= 3 {
            Some(0)
        } else {
            None
        }
    }
}

/// 4 × 4 × 4 chunks: 256 × 256 × 256 voxels.
fn world() -> VoxelWorld {
    VoxelWorld::build(Extent::from_chunks(IVec3::new(-2, 0, -2), [4, 4, 4]).expect("extent"), &Synthetic)
        .expect("bench world builds")
}

fn bx(lo: [i32; 3], hi: [i32; 3]) -> Shape {
    Shape::voxel_box(IVec3::new(lo[0], lo[1], lo[2]), IVec3::new(hi[0], hi[1], hi[2])).expect("box")
}

/// The applies of tick `t`: a 3-tick cycle (fill with material 5, fill with 6, carve) of a
/// 40 × 30 × 40 box across four surface chunks, a 24 × 12 × 24 box in the Uniform ground (its
/// first carve converts the chunk) and a box in open air; period 3, so from the second cycle on
/// every tick repeats an earlier one's sizes.
fn tick_ops(t: u64) -> Vec<Vec<EditOp>> {
    let surface = bx([-20, 60, -20], [20, 90, 20]);
    let ground = bx([30, 20, 30], [54, 32, 54]);
    let air = bx([-60, 150, -60], [-30, 170, -30]);
    let all = |f: &dyn Fn(Shape) -> EditOp| vec![vec![f(surface)], vec![f(ground)], vec![f(air)]];
    match t % 3 {
        0 => all(&|s| EditOp::fill(s, 5, MatFilter::Any).expect("fill")),
        1 => all(&|s| EditOp::fill(s, 6, MatFilter::Any).expect("fill")),
        _ => all(&|s| EditOp::carve(s, MatFilter::Any)),
    }
}

/// A world with its logged producer, advanced tick by tick.
struct Sim {
    w: VoxelWorld,
    p: EpochProducer,
    t: u64,
}

impl Sim {
    fn new() -> Sim {
        let w = world();
        let p = EpochProducer::new(&w, 0, EpochLog::new());
        Sim { w, p, t: 0 }
    }

    fn step(&mut self) -> Arc<Epoch> {
        self.t += 1;
        for ops in tick_ops(self.t) {
            let r = self.w.apply(self.t, &ops);
            self.p.add_apply(&r.delta, &self.w);
        }
        self.p.finish_tick(self.t, &self.w)
    }
}

/// The world alone, advanced with the same applies (the tick benchmark's baseline).
struct Bare {
    w: VoxelWorld,
    t: u64,
}

impl Bare {
    fn step(&mut self) -> u64 {
        self.t += 1;
        let mut acc = 0;
        for ops in tick_ops(self.t) {
            acc += self.w.apply(self.t, &ops).delta.apply_seq();
        }
        acc
    }
}

fn records(e: &Epoch) -> u64 {
    let v = e.voxel();
    (v.retired().len() + v.changed().len() + v.kept().len() + v.entries().len()) as u64
}

fn register(r: &mut Runner) {
    // Deterministic counters: one warm-up cycle, then one measured cycle of 3 ticks.
    let mut probe = Sim::new();
    for _ in 0..6 {
        probe.step();
    }
    let cycle: Vec<Arc<Epoch>> = (0..3).map(|_| probe.step()).collect();
    let rec: u64 = cycle.iter().map(|e| records(e)).sum();
    let pay: u64 = cycle.iter().map(|e| e.voxel().payloads().len() as u64).sum();
    let bytes: u64 = cycle.iter().map(|e| e.byte_size()).sum();
    let tick_params = Params::new()
        .str("world", "synthetic 256x256x256 voxels, Uniform ground, 3-tick edit cycle, 3 applies per tick")
        .uint("ticks_per_iter", 3)
        .uint("records_per_iter", rec)
        .uint("payload_bytes_per_iter", pay)
        .uint("epoch_bytes_per_iter", bytes);
    {
        // One iteration is one whole cycle (3 ticks), so every iteration does the same work.
        let mut bare = Bare { w: world(), t: 0 };
        let mut sim = Sim::new();
        for _ in 0..6 {
            bare.step();
            sim.step();
        }
        r.bench_ab(
            "b_epoch_1/cycle_apply_vs_apply_add_apply_finish_tick",
            tick_params,
            |b: &mut Bencher| b.iter(|| bare.step() + bare.step() + bare.step()),
            |b: &mut Bencher| b.iter(|| [sim.step(), sim.step(), sim.step()]),
        );
    }

    // Merge of two consecutive tick epochs, and a binary-counter fold of 16.
    let mut s = Sim::new();
    for _ in 0..6 {
        s.step();
    }
    let es: Vec<Arc<Epoch>> = (0..16).map(|_| s.step()).collect();
    let m = merge(&es[0], &es[1]).expect("consecutive epochs merge");
    r.bench(
        "b_epoch_1/merge_pair",
        Params::new()
            .uint("records_in", records(&es[0]) + records(&es[1]))
            .uint(
                "payload_bytes_in",
                (es[0].voxel().payloads().len() + es[1].voxel().payloads().len()) as u64,
            )
            .uint("records_out", records(&m))
            .uint("payload_bytes_out", m.voxel().payloads().len() as u64),
        |b: &mut Bencher| b.iter(|| merge(black_box(&es[0]), black_box(&es[1])).expect("merge")),
    );
    let mut f = BinaryCounterFold::new();
    for e in &es {
        f.push(e.clone()).expect("fold");
    }
    let merges = f.merges();
    let folded = f.take().expect("fold").expect("non-empty");
    r.bench(
        "b_epoch_1/binary_counter_fold_16",
        Params::new()
            .uint("epochs", 16)
            .uint("merges", merges)
            .uint("records_in", es.iter().map(|e| records(e)).sum())
            .uint("records_out", records(&folded))
            .uint("payload_bytes_out", folded.voxel().payloads().len() as u64),
        |b: &mut Bencher| {
            b.iter(|| {
                let mut f = BinaryCounterFold::new();
                for e in &es {
                    f.push(e.clone()).expect("fold");
                }
                f.take().expect("fold")
            })
        },
    );

    // Image build of the world after the cycles above.
    let img = EpochProducer::unlogged(&s.w, s.t).image(&s.w);
    r.bench(
        "b_epoch_1/image_build",
        Params::new()
            .uint("image_bytes", img.byte_size())
            .uint("changed_records", img.voxel().changed().len() as u64)
            .uint("entries", img.voxel().entries().len() as u64)
            .uint("payload_bytes", img.voxel().payloads().len() as u64),
        |b: &mut Bencher| b.iter(|| EpochProducer::unlogged(&s.w, s.t).image(&s.w)),
    );

    // pull_since of 16 epochs from a full queue (64 retained), and an idle flush.
    let mut q = Sim::new();
    for _ in 0..70 {
        q.step();
    }
    let log = q.p.log().expect("logged").clone();
    let newest = log.retained().expect("retained").1;
    let mut buf = Vec::with_capacity(64);
    r.bench("b_epoch_1/pull_since_16_of_64", Params::new().uint("epochs", 16), |b: &mut Bencher| {
        b.iter(|| {
            buf.clear();
            log.pull_since(newest - 16, &mut buf).expect("retained");
            buf.len()
        })
    });
    r.bench("b_epoch_1/flush_idle", Params::new(), |b: &mut Bencher| b.iter(|| q.p.flush(&q.w)));
}

fn main() {
    vx_bench::main(register);
}
