//! Shared helpers of the `vx-epoch` integration tests: small worlds, random edit streams, a
//! driver that runs the producer, and an independent writer of ADR 0021 §10.2's stream (written
//! from the ADR text, sharing no code with the crate).

#![allow(dead_code)]

use std::sync::Arc;

use vx_core::{I64Vec3, IVec3, Rng};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::{BrickContent, Epoch, EpochProducer, LogicalEntry, TickMeter};
use vx_voxel::epoch_view::PresentationView;
use vx_voxel::{
    ApplyOptions, BrickKey, ChunkKey, EditOp, Extent, MatFilter, MatSet, MaterialId, Shape, VoxelWorld,
};

// ------------------------------------------------------------------------------------------------
// Worlds.

/// A small world (3 × 2 × 3 chunks, x and z from −1) with every entry kind: Uniform ground
/// chunks (materials 1 and 4), layered Node ground chunks with mixed bricks, a tower above the
/// ground and empty sky.
pub fn small_world() -> VoxelWorld {
    let e = Extent::from_chunks(IVec3::new(-1, 0, -1), [3, 2, 3]).unwrap();
    VoxelWorld::build(e, &ground).unwrap()
}

/// The content of [`small_world`].
pub fn ground(p: IVec3) -> MaterialId {
    let (cx, cz) = (p.x.div_euclid(64), p.z.div_euclid(64));
    if p.y < 64 {
        match (cx, cz) {
            // Uniform chunks.
            (-1, -1) | (1, 1) | (1, -1) => 1,
            (-1, 1) => 4,
            // Layered chunks: inline uniform bricks plus mixed bricks at y = 40 and a pattern.
            (0, 0) => {
                if p.y < 40 {
                    2
                } else if p.y == 40 && (p.x + p.z).rem_euclid(3) == 0 {
                    5
                } else if p.y < 60 {
                    3
                } else {
                    0
                }
            }
            _ => {
                if p.y < 50 + (p.x.rem_euclid(7)) {
                    1 + (p.z.rem_euclid(2)) as MaterialId
                } else {
                    0
                }
            }
        }
    } else if (0..10).contains(&p.x) && (0..10).contains(&p.z) && p.y < 90 {
        6
    } else {
        0
    }
}

// ------------------------------------------------------------------------------------------------
// Random edit streams.

pub fn bx(lo: IVec3, hi: IVec3) -> Shape {
    Shape::voxel_box(lo, hi).unwrap()
}

pub fn fill(lo: IVec3, hi: IVec3, m: MaterialId) -> EditOp {
    EditOp::fill(bx(lo, hi), m, MatFilter::Any).unwrap()
}

pub fn carve(lo: IVec3, hi: IVec3) -> EditOp {
    EditOp::carve(bx(lo, hi), MatFilter::Any)
}

/// One random apply's ops over `extent` (voxel coordinates), mixing: small fills and carves
/// near the surface, a same-apply brick carve plus a brick fill (id reuse), whole-chunk carves
/// (Uniform → Empty, Node → Empty), boundary edits next to Uniform chunks (exposure inside them),
/// spheres, net-zero batches and empty batches.
pub fn random_ops(rng: &mut Rng, extent: &Extent) -> Vec<EditOp> {
    let lo = extent.min_voxel();
    let hi = extent.max_voxel();
    let rand_point = |rng: &mut Rng, ylo: i32, yhi: i32| {
        IVec3::new(rng.range_i32(lo.x, hi.x + 1), rng.range_i32(ylo, yhi), rng.range_i32(lo.z, hi.z + 1))
    };
    let n = rng.range_i32(0, 4);
    let mut ops = Vec::new();
    for _ in 0..n {
        let kind = rng.below_u32(10);
        match kind {
            0 | 1 => {
                // Small box near the surface.
                let p = rand_point(rng, 30, 100);
                let s = IVec3::new(rng.range_i32(1, 12), rng.range_i32(1, 12), rng.range_i32(1, 12));
                if rng.next_bool() {
                    ops.push(fill(p, p + s, 1 + rng.below_u32(7) as MaterialId));
                } else {
                    ops.push(carve(p, p + s));
                }
            }
            2 => {
                // Same-apply id reuse: carve one whole brick, fill another (empty) brick.
                let a = rand_point(rng, 0, 64);
                let a = IVec3::new(a.x & !7, a.y & !7, a.z & !7);
                ops.push(carve(a, a + IVec3::splat(8)));
                let b = rand_point(rng, 64, 120);
                let b = IVec3::new(b.x & !7, b.y & !7, b.z & !7);
                ops.push(fill(b, b + IVec3::splat(8), 1 + rng.below_u32(7) as MaterialId));
            }
            3 => {
                // A whole ground chunk carved (Uniform → Empty, Node → Empty), half the draws of
                // this kind.
                if rng.next_bool() {
                    let c = rand_point(rng, 0, 64);
                    let c = IVec3::new(c.x & !63, 0, c.z & !63);
                    ops.push(carve(c, c + IVec3::splat(64)));
                }
            }
            4 => {
                // Boundary edit: a thin slab against a chunk face (exposure into the neighbour).
                let p = rand_point(rng, 0, 64);
                let x = (p.x & !63) + if rng.next_bool() { 0 } else { 63 };
                let s = IVec3::new(1, rng.range_i32(1, 16), rng.range_i32(1, 16));
                let q = IVec3::new(x, p.y, p.z);
                if rng.next_bool() {
                    ops.push(carve(q, q + s));
                } else {
                    ops.push(fill(q, q + s, 1 + rng.below_u32(7) as MaterialId));
                }
            }
            5 => {
                // Sphere.
                let p = rand_point(rng, 20, 100);
                let r = rng.range_i64(256, 10 * 256);
                let s = Shape::sphere(I64Vec3::new(p.x as i64 * 256, p.y as i64 * 256, p.z as i64 * 256), r)
                    .unwrap();
                if rng.next_bool() {
                    ops.push(EditOp::carve(s, MatFilter::Any));
                } else {
                    ops.push(EditOp::fill(s, 1 + rng.below_u32(7) as MaterialId, MatFilter::Any).unwrap());
                }
            }
            6 => {
                // Net zero: refill material m only where it already is.
                let p = rand_point(rng, 0, 100);
                let m = 1 + rng.below_u32(6) as MaterialId;
                let op =
                    EditOp::fill(bx(p, p + IVec3::splat(9)), m, MatFilter::Only(MatSet::new([m]))).unwrap();
                ops.push(op);
            }
            7 => {
                // Fill into the sky (Empty → Node), sometimes across a chunk boundary.
                let p = rand_point(rng, 60, 128);
                let s = IVec3::new(rng.range_i32(1, 20), rng.range_i32(1, 6), rng.range_i32(1, 20));
                ops.push(fill(p, p + s, 1 + rng.below_u32(7) as MaterialId));
            }
            _ => {
                // Material change inside the ground (no occupancy change).
                let p = rand_point(rng, 0, 50);
                let s = IVec3::new(rng.range_i32(1, 9), rng.range_i32(1, 9), rng.range_i32(1, 9));
                ops.push(
                    EditOp::fill(
                        bx(p, p + s),
                        1 + rng.below_u32(7) as MaterialId,
                        MatFilter::Except(MatSet::new([0])),
                    )
                    .unwrap(),
                );
            }
        }
    }
    ops
}

// ------------------------------------------------------------------------------------------------
// The driver.

/// Everything a run of the producer yields.
pub struct Run {
    pub extent: Extent,
    /// I(0), …, I(N) (empty unless `images`).
    pub images: Vec<Arc<Epoch>>,
    /// E(1), …, E(N).
    pub epochs: Vec<Arc<Epoch>>,
    /// The world's content hash at 0, …, N.
    pub hashes: Vec<u64>,
    /// Work meters of ticks 1, …, N.
    pub meters: Vec<TickMeter>,
    /// Per tick 1..=N: the per-apply transitions (a second producer that finishes one tick per
    /// apply, its content read right after each apply).
    pub per_apply: Vec<Vec<Arc<Epoch>>>,
    /// Per tick: the applies' deltas had retired ids reused by allocations in the same apply.
    pub same_apply_reuse: usize,
    /// Applies whose delta lists nothing (net-zero or empty batches).
    pub empty_applies: usize,
}

/// Options of [`drive`].
#[derive(Clone, Copy)]
pub struct DriveOpts {
    pub seed: u64,
    pub ticks: u64,
    /// Build I(N) after every tick.
    pub images: bool,
    /// Run the per-apply producer.
    pub per_apply: bool,
    pub apply: ApplyOptions,
}

impl DriveOpts {
    pub fn new(seed: u64, ticks: u64) -> DriveOpts {
        DriveOpts { seed, ticks, images: true, per_apply: true, apply: ApplyOptions::default() }
    }
}

/// Runs a random edit stream on [`small_world`]: per tick 0–3 applies of [`random_ops`]; the
/// producer reports every apply and finishes every tick. Every epoch and image is validated.
pub fn drive(o: DriveOpts) -> Run {
    drive_world(small_world(), o)
}

/// [`drive`] on a given world.
pub fn drive_world(mut w: VoxelWorld, o: DriveOpts) -> Run {
    let extent = w.extent();
    let mut p = EpochProducer::unlogged(&w, 0);
    let mut q = EpochProducer::unlogged(&w, 0);
    let mut run = Run {
        extent,
        images: Vec::new(),
        epochs: Vec::new(),
        hashes: vec![w.content_hash()],
        meters: Vec::new(),
        per_apply: Vec::new(),
        same_apply_reuse: 0,
        empty_applies: 0,
    };
    if o.images {
        let i0 = p.image(&w);
        i0.validate(&extent).unwrap();
        run.images.push(i0);
    }
    for tick in 1..=o.ticks {
        let mut rng = Rng::new(o.seed, tick, 0);
        let applies = rng.range_i32(0, 4);
        let mut pa = Vec::new();
        for _ in 0..applies {
            let ops = random_ops(&mut rng, &extent);
            let r = w.apply_with(tick, &ops, &o.apply);
            let parts = r.delta.for_vx_epoch_only();
            let ret: Vec<u32> = parts.retired.iter().map(|x| x.1.0).collect();
            if parts.allocated.iter().any(|a| ret.contains(&a.1.0)) {
                run.same_apply_reuse += 1;
            }
            if parts.changed.is_empty()
                && parts.retired.is_empty()
                && parts.exposure_changed.is_empty()
                && parts.changed_entries.is_empty()
            {
                run.empty_applies += 1;
            }
            p.add_apply(&r.delta, &w);
            if o.per_apply {
                q.add_apply(&r.delta, &w);
                let t = q.tick() + 1;
                let e = q.finish_tick(t, &w);
                e.validate(&extent).unwrap();
                pa.push(e);
            }
        }
        let e = p.finish_tick(tick, &w);
        e.validate(&extent).unwrap();
        assert_eq!(e.from(), Some(tick - 1));
        assert_eq!(e.to(), tick);
        run.meters.push(p.work_meter());
        run.epochs.push(e);
        run.per_apply.push(pa);
        run.hashes.push(w.content_hash());
        if o.images {
            let img = p.image(&w);
            img.validate(&extent).unwrap();
            assert_eq!(img.from(), None);
            assert_eq!(img.to(), tick);
            run.images.push(img);
        }
    }
    run
}

/// The epochs [I(0), E(1), …, E(n)].
pub fn image_and_epochs(run: &Run, n: usize) -> Vec<Arc<Epoch>> {
    let mut v = vec![run.images[0].clone()];
    v.extend(run.epochs[..n].iter().cloned());
    v
}

// ------------------------------------------------------------------------------------------------
// An independent writer of ADR 0021 §10.2's stream.

/// Content of a `changed` record for [`Stream`].
#[derive(Clone, Debug)]
pub enum C {
    U(MaterialId),
    P(Vec<u8>),
}

/// A `changed` record for [`Stream`]: key, id, generation, mask, born byte, content.
pub type ChangedRec = (BrickKey, u32, u16, u8, u8, C);
/// A `kept` record for [`Stream`]: key, id, generation, flags, material (written iff flags & 2).
pub type KeptRec = (BrickKey, u32, u16, u8, Option<MaterialId>);

/// §10.2's stream, built field by field from the ADR text.
#[derive(Clone, Debug, Default)]
pub struct Stream {
    pub from: Option<u64>,
    pub to: u64,
    pub retired: Vec<(BrickKey, u32)>,
    pub changed: Vec<ChangedRec>,
    pub kept: Vec<KeptRec>,
    /// (chunk key, entry u64).
    pub entries: Vec<(ChunkKey, u64)>,
}

fn key13(out: &mut Vec<u8>, lod: u8, x: i32, y: i32, z: i32) {
    out.push(lod);
    out.extend_from_slice(&x.to_le_bytes());
    out.extend_from_slice(&y.to_le_bytes());
    out.extend_from_slice(&z.to_le_bytes());
}

/// ADR 0020 §4's bits of a logical entry with the Node reference zeroed, written by hand.
pub fn entry_u64(e: LogicalEntry) -> u64 {
    match e {
        LogicalEntry::Empty { aadf } => (0..6).map(|j| (aadf[j] as u64) << (8 + 4 * j)).sum(),
        LogicalEntry::Uniform { material, base } => 1 | (material as u64) << 16 | (base.0 as u64) << 32,
        LogicalEntry::Node => 2,
    }
}

impl Stream {
    pub fn bytes(&self) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&1u16.to_le_bytes());
        match self.from {
            None => b.push(0),
            Some(f) => {
                b.push(1);
                b.extend_from_slice(&f.to_le_bytes());
            }
        }
        b.extend_from_slice(&self.to.to_le_bytes());
        b.push(0x56);
        b.extend_from_slice(&(self.retired.len() as u32).to_le_bytes());
        for (k, id) in &self.retired {
            key13(&mut b, k.lod, k.x, k.y, k.z);
            b.extend_from_slice(&id.to_le_bytes());
        }
        b.extend_from_slice(&(self.changed.len() as u32).to_le_bytes());
        for (k, id, g, mask, born, c) in &self.changed {
            key13(&mut b, k.lod, k.x, k.y, k.z);
            b.extend_from_slice(&id.to_le_bytes());
            b.extend_from_slice(&g.to_le_bytes());
            b.push(*mask);
            b.push(*born);
            match c {
                C::U(m) => {
                    b.push(1);
                    b.extend_from_slice(&m.to_le_bytes());
                }
                C::P(p) => {
                    b.push(2);
                    b.extend_from_slice(&(p.len() as u32).to_le_bytes());
                    b.extend_from_slice(p);
                }
            }
        }
        b.extend_from_slice(&(self.kept.len() as u32).to_le_bytes());
        for (k, id, g, flags, m) in &self.kept {
            key13(&mut b, k.lod, k.x, k.y, k.z);
            b.extend_from_slice(&id.to_le_bytes());
            b.extend_from_slice(&g.to_le_bytes());
            b.push(*flags);
            if flags & 2 != 0 {
                b.extend_from_slice(&m.expect("material of a REPRESENTATION record").to_le_bytes());
            }
        }
        b.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        for (c, e) in &self.entries {
            key13(&mut b, c.lod, c.x, c.y, c.z);
            b.extend_from_slice(&e.to_le_bytes());
        }
        b
    }

    /// The stream of an epoch, rebuilt from its lists read through `EpochRead`.
    pub fn of(e: &Epoch) -> Stream {
        let v = e.voxel();
        Stream {
            from: e.from(),
            to: e.to(),
            retired: v.retired().iter().map(|&(k, id)| (k, id.0)).collect(),
            changed: v
                .changed()
                .iter()
                .map(|c| {
                    let content = match c.content() {
                        BrickContent::Uniform(m) => C::U(m),
                        BrickContent::Payload { .. } => C::P(v.payload(c).unwrap().to_vec()),
                    };
                    (c.key(), c.id().0, c.generation(), c.mask(), c.born() as u8, content)
                })
                .collect(),
            kept: v
                .kept()
                .iter()
                .map(|k| (k.key(), k.id().0, k.generation(), k.flags(), k.uniform()))
                .collect(),
            entries: v.entries().iter().map(|&(c, e)| (c, entry_u64(e))).collect(),
        }
    }

    /// Decodes the stream against `extent`.
    pub fn decode(&self, extent: &Extent) -> Result<Epoch, vx_epoch::DecodeError> {
        Epoch::from_canonical_bytes(&self.bytes(), extent)
    }
}

/// The canonical B8P payload of a brick whose voxels are all empty except N2 voxels
/// `voxels` with material `m` (a partial brick).
pub fn partial_payload(voxels: &[usize], m: MaterialId) -> Vec<u8> {
    let mut mats = [0 as MaterialId; 512];
    for &i in voxels {
        mats[i] = m;
    }
    match vx_voxel::encode_brick(&mats) {
        vx_voxel::EncodedBrick::Payload(p) => p,
        other => panic!("not a payload: {other:?}"),
    }
}

/// Apply-seq of a view (UFCS, so `VoxelGridView` in scope does not clash).
pub fn seq(w: &VoxelWorld) -> u64 {
    PresentationView::apply_seq(w)
}
