//! Shared helpers of the integration tests: test worlds built with `vx_voxel::VoxelWorld`, random
//! rays, a view that marks chunks "not resident", and the brute-force canonical stepper.
#![allow(dead_code)] // each test binary uses a different subset

use vx_core::{I64Vec3, IVec3, Rng, Vec3};
use vx_raycast::{Bounds, FRAC_MAX, PreparedRay, Ray};
use vx_voxel::{
    BrickPayload, ChunkEntry, ChunkKey, EditOp, Extent, MatFilter, MaterialId, NodeView, Shape,
    VoxelGridView, VoxelWorld, WorldSource,
};

/// A deterministic 64-bit mix (splitmix64 finaliser).
pub fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A hash of a seed and three coordinates.
pub fn hash3(seed: u64, x: i32, y: i32, z: i32) -> u64 {
    mix(mix(mix(seed ^ (x as u32 as u64)) ^ ((y as u32 as u64) << 21)) ^ ((z as u32 as u64) << 42))
}

/// Uniform in [0, 1) from a hash.
pub fn unit(h: u64) -> f64 {
    (h >> 11) as f64 / (1u64 << 53) as f64
}

pub fn extent(min: [i32; 3], size: [u32; 3]) -> Extent {
    Extent::from_chunks(IVec3::from_array(min), size).expect("valid test extent")
}

/// The extents the tests use: one chunk; non-cubic with a negative corner; elongated.
pub fn test_extents() -> Vec<Extent> {
    vec![extent([0, 0, 0], [1, 1, 1]), extent([-2, -1, 1], [3, 2, 2]), extent([1, -1, -3], [4, 1, 2])]
}

/// Content: each voxel solid with probability `p`, materials 1..=3.
pub struct Random {
    pub seed: u64,
    pub p: f64,
}

impl WorldSource for Random {
    fn material(&self, q: IVec3) -> MaterialId {
        let h = hash3(self.seed, q.x, q.y, q.z);
        if unit(h) < self.p { 1 + (h & 3) as u16 % 3 } else { 0 }
    }
}

/// Content: a 3D checkerboard (every brick mixed, every 4³ block and 2³ cell occupied).
pub fn checker(q: IVec3) -> MaterialId {
    ((q.x + q.y + q.z) & 1) as MaterialId
}

/// Content: a height field (Empty chunks above, Uniform below, Nodes at the surface).
pub struct Terrain {
    pub seed: u64,
    pub base: i32,
    pub amp: i32,
}

impl Terrain {
    fn height(&self, x: i32, z: i32) -> i32 {
        // Smooth-ish integer terrain: sum of two coarse lattices plus a little noise.
        let a = (hash3(self.seed, x >> 4, 0, z >> 4) % (self.amp as u64 + 1)) as i32;
        let b = (hash3(self.seed ^ 7, x >> 2, 1, z >> 2) % 4) as i32;
        self.base + a / 2 + b
    }
}

impl WorldSource for Terrain {
    fn material(&self, q: IVec3) -> MaterialId {
        let h = self.height(q.x, q.z);
        if q.y < h - 6 {
            1
        } else if q.y < h {
            2 + (q.x & 1) as u16
        } else {
            0
        }
    }

    fn chunk_hint(&self, c: ChunkKey) -> Option<MaterialId> {
        let y0 = c.y * 64;
        if y0 >= self.base + self.amp / 2 + 4 {
            Some(0)
        } else if y0 + 64 <= self.base - 6 {
            Some(1)
        } else {
            None
        }
    }
}

/// Content with every chunk and brick kind: Empty and Uniform chunks; Node chunks whose 32³
/// groups are partly empty; bricks that are empty, inline-uniform, full with mixed materials,
/// sparse, single-voxel, checkerboard, half-filled or dense.
pub struct Mixed {
    pub seed: u64,
}

impl Mixed {
    fn chunk_kind(&self, c: IVec3) -> u64 {
        hash3(self.seed, c.x, c.y, c.z) % 10
    }
}

impl WorldSource for Mixed {
    fn material(&self, q: IVec3) -> MaterialId {
        let c: IVec3 = q >> 6;
        let ck = hash3(self.seed, c.x, c.y, c.z);
        let groups = (ck >> 8) as u8 | 1; // eligible 32³ groups (at least one)
        let g: IVec3 = q >> 5;
        let gi = (g.x & 1) + 2 * (g.y & 1) + 4 * (g.z & 1);
        if groups & (1 << gi) == 0 {
            return 0;
        }
        let b: IVec3 = q >> 3;
        let bh = hash3(self.seed ^ 0xB, b.x, b.y, b.z);
        let l: IVec3 = q & IVec3::splat(7);
        let vh = hash3(self.seed ^ 0xC, q.x, q.y, q.z);
        match bh % 16 {
            0 => 1 + (bh >> 8) as u16 % 5,           // inline-uniform brick
            1 => 1 + (vh % 4) as u16,                // full, mixed materials
            2 | 3 => u16::from(unit(vh) < 0.03) * 2, // sparse
            4 => {
                u16::from(
                    l == IVec3::new(((bh >> 8) & 7) as i32, ((bh >> 11) & 7) as i32, ((bh >> 14) & 7) as i32),
                ) * 3
            }
            5 => ((l.x + l.y + l.z) & 1) as u16 * 4, // checkerboard
            6 => u16::from(l.y < 4),                 // half-filled
            7 => u16::from(unit(vh) < 0.5) * 5,      // dense
            _ => 0,                                  // empty brick
        }
    }

    fn chunk_hint(&self, c: ChunkKey) -> Option<MaterialId> {
        match self.chunk_kind(IVec3::new(c.x, c.y, c.z)) {
            0..=3 => Some(0),
            4 => Some(7),
            _ => None,
        }
    }
}

pub fn build(extent: Extent, source: &dyn WorldSource) -> VoxelWorld {
    VoxelWorld::build(extent, source).expect("test world builds")
}

/// A named test world.
pub struct TestWorld {
    pub name: String,
    pub world: VoxelWorld,
}

/// The single-voxel world: voxel `p` solid.
pub fn single_voxel(extent: Extent, p: IVec3) -> VoxelWorld {
    build(extent, &move |q: IVec3| u16::from(q == p))
}

/// The worlds the mode-equality tests run on, for one extent: empty, full (Uniform), single
/// voxel, sparse, dense, checkerboard, mixed, terrain, and terrain after edits.
pub fn worlds(extent: Extent, seed: u64) -> Vec<TestWorld> {
    let lo = extent.min_voxel();
    let hi = extent.max_voxel();
    let mid = (lo + hi) / 2;
    let mut out = vec![
        TestWorld { name: "empty".into(), world: VoxelWorld::new(extent) },
        TestWorld { name: "full".into(), world: build(extent, &|_q: IVec3| 1u16) },
        TestWorld { name: "single".into(), world: single_voxel(extent, mid + IVec3::new(3, -2, 5)) },
        TestWorld { name: "sparse".into(), world: build(extent, &Random { seed, p: 0.0005 }) },
        TestWorld { name: "dense".into(), world: build(extent, &Random { seed: seed ^ 1, p: 0.35 }) },
        TestWorld { name: "checker".into(), world: build(extent, &checker) },
        TestWorld { name: "mixed".into(), world: build(extent, &Mixed { seed }) },
    ];
    let terrain = Terrain { seed, base: (lo.y + hi.y) / 2, amp: 40 };
    out.push(TestWorld { name: "terrain".into(), world: build(extent, &terrain) });
    let mut edited = build(extent, &terrain);
    let mut rng = Rng::new(seed, 0, 0xED17);
    let mut ops = Vec::new();
    for _ in 0..6 {
        let c = I64Vec3::new(
            rng.range_i64(lo.x as i64, hi.x as i64 + 1),
            rng.range_i64(lo.y as i64, hi.y as i64 + 1),
            rng.range_i64(lo.z as i64, hi.z as i64 + 1),
        );
        let r = rng.range_i64(3 * 256, 20 * 256);
        ops.push(EditOp::carve(Shape::sphere(c * 256, r).unwrap(), MatFilter::Any));
        let m = IVec3::new(c.x as i32, c.y as i32, c.z as i32);
        let s =
            IVec3::new(rng.range_i64(1, 30) as i32, rng.range_i64(1, 30) as i32, rng.range_i64(1, 30) as i32);
        ops.push(EditOp::fill(Shape::voxel_box(m, m + s).unwrap(), 6, MatFilter::Any).unwrap());
    }
    edited.apply(1, &ops);
    out.push(TestWorld { name: "edited".into(), world: edited });
    out
}

/// A view that reports the listed chunks as "not resident" (kind 3) and otherwise forwards to
/// the world.
pub struct NotResidentView<'a> {
    pub world: &'a VoxelWorld,
    pub keys: Vec<ChunkKey>,
}

impl VoxelGridView for NotResidentView<'_> {
    fn extent(&self) -> Extent {
        VoxelGridView::extent(self.world)
    }
    fn entry(&self, chunk: ChunkKey) -> Option<ChunkEntry> {
        if self.keys.contains(&chunk) { Some(ChunkEntry::NOT_RESIDENT) } else { self.world.entry(chunk) }
    }
    fn node(&self, node_ref: u32) -> NodeView<'_> {
        self.world.node(node_ref)
    }
    fn payload(&self, node_ref: u32, brick_ref: u32) -> BrickPayload<'_> {
        self.world.payload(node_ref, brick_ref)
    }
}

/// A "special" direction component: zeros, subnormals and values around the guard.
pub fn special(rng: &mut Rng) -> f32 {
    let m = [
        0.0,
        f32::from_bits(1),
        f32::MIN_POSITIVE,
        1e-30,
        1e-9,
        5e-9,
        f32::from_bits(1e-8f32.to_bits() - 1),
        1e-8,
    ][rng.below_u32(8) as usize];
    if rng.next_bool() { m } else { -m }
}

/// A random `frac` component, often 0, −0.0, 0.5 or the largest f32 below 1.
pub fn frac(rng: &mut Rng) -> f32 {
    match rng.below_u32(8) {
        0 => 0.0,
        1 => -0.0,
        2 => 0.5,
        3 => FRAC_MAX,
        _ => rng.next_f32(),
    }
}

/// A random direction with components in [-1, 1]: random, unit, axis-aligned or 45°, sometimes
/// with special components.
pub fn dir(rng: &mut Rng) -> Vec3 {
    let mut d = match rng.below_u32(5) {
        0 | 1 => [0, 1, 2].map(|_| rng.range_f32(-1.0, 1.0)),
        2 => {
            let u = rng.unit_vec3();
            [u.x, u.y, u.z].map(|x| x.clamp(-1.0, 1.0))
        }
        3 => {
            let mut d = [0f32; 3];
            d[rng.below_u32(3) as usize] = if rng.next_bool() { 1.0 } else { -0.5 };
            d
        }
        _ => [0, 1, 2].map(|_| if rng.next_bool() { 0.75f32 } else { -0.75 }),
    };
    let k = rng.below_u32(3);
    for _ in 0..k {
        if rng.chance(0.4) {
            d[rng.below_u32(3) as usize] = special(rng);
        }
    }
    Vec3::from_array(d)
}

/// `n` random rays with origins in the extent widened by `margin` voxels.
pub fn random_rays(extent: &Extent, seed: u64, n: usize, margin: i32) -> Vec<Ray> {
    let lo = extent.min_voxel();
    let hi = extent.max_voxel();
    (0..n as u64)
        .map(|i| {
            let mut rng = Rng::new(seed, i, 0x7E57);
            let cell = IVec3::new(
                rng.range_i64((lo.x - margin) as i64, (hi.x + margin) as i64 + 1) as i32,
                rng.range_i64((lo.y - margin) as i64, (hi.y + margin) as i64 + 1) as i32,
                rng.range_i64((lo.z - margin) as i64, (hi.z + margin) as i64 + 1) as i32,
            );
            let f = Vec3::new(frac(&mut rng), frac(&mut rng), frac(&mut rng));
            Ray::new(cell, f, dir(&mut rng))
        })
        .collect()
}

/// What the brute-force walk reports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Walked {
    /// The first voxel of the walk outside the box (inside `bounds`), with its `t` and face.
    Exit([i64; 3], f32, u8),
    /// The walk left `bounds` (moving away) first.
    Left,
}

/// The canonical sequence by single steps (the definition: `argmin` over the three next
/// crossings), from `v` until the first voxel outside the box `[lo, hi]` or outside `bounds`.
pub fn walk_out_of_box(r: &PreparedRay, bounds: &Bounds, v: [i64; 3], lo: [i64; 3], hi: [i64; 3]) -> Walked {
    let mut v = v;
    loop {
        let c = [0, 1, 2].map(|a| r.cross(a, r.bound(a, v[a])));
        let a = vx_raycast::argmin(c);
        v[a] += r.step[a];
        let face = (2 * a) as u8 + u8::from(r.step[a] < 0);
        if !bounds.contains(v) {
            return Walked::Left;
        }
        if !(0..3).all(|b| lo[b] <= v[b] && v[b] <= hi[b]) {
            return Walked::Exit(v, c[a], face);
        }
    }
}

/// The canonical sequence by single steps from `cell` (outside `bounds`) to the first voxel
/// inside, or `None` if it is outside on some axis moving away first (mode V's Miss rule).
/// Also returns the number of steps taken and the number of single-axis crossing ties seen
/// (two consecutive crossings of one axis with equal `t`).
/// The first voxel inside: voxel, entry `t` and face (`0xFF`, `t = 0` if the origin is inside).
pub type Entered = Option<([i64; 3], f32, u8)>;

pub fn walk_in(r: &PreparedRay, bounds: &Bounds) -> (Entered, u64, u64) {
    let mut v = r.cell;
    let mut steps = 0u64;
    let mut ties = 0u64;
    let mut last = [f32::NAN; 3];
    if bounds.contains(v) {
        return (Some((v, 0.0, 0xFF)), 0, 0);
    }
    loop {
        if bounds.leaving(r, v) {
            return (None, steps, ties);
        }
        let c = [0, 1, 2].map(|a| r.cross(a, r.bound(a, v[a])));
        let a = vx_raycast::argmin(c);
        if c[a] == last[a] {
            ties += 1;
        }
        last[a] = c[a];
        v[a] += r.step[a];
        steps += 1;
        if bounds.contains(v) {
            let face = (2 * a) as u8 + u8::from(r.step[a] < 0);
            return (Some((v, c[a], face)), steps, ties);
        }
    }
}
