//! Conservative triangle voxelisation at 2.5 cm and solidification, for the W-LIT scenes
//! (`crate::lit`). Dev, test and benchmark use only.
//!
//! # Placement
//!
//! A scene's triangles (metres, glTF axes, +Y up, from `crate::gltf`) map to voxel coordinates
//! axis by axis, without rotation or mirroring:
//!
//! `q_k = 40 · p_k − (F_k − 2)` with `F_k = ⌊min over the scene's triangle vertices of 40 · p_k⌋`
//!
//! (each product and the difference rounded to f64; `F_k − 2` is exact). So the scene's minimum
//! corner lies in voxel [`PLACEMENT_OFFSET`] = 2 of every axis (`2 ≤ q_k < 3` at the minimum), and
//! the **domain** is the box of voxels `0 ..= D_k − 1` with `D_k = ⌊max q_k⌋ + 2`. Voxel `i`
//! covers `[i, i + 1]`. Every triangle point has `2 ≤ q_k ≤ max q_k < D_k − 1`, so the voxel
//! layers 0 and `D_k − 1` of every axis touch no triangle: the domain is the scene's bounding box
//! padded by at least one empty voxel on every side.
//!
//! [`place_offset`] moves the scene by a placement offset `o_k` of 0 or ½ voxel per axis
//! before rounding, `q_k = 40 · p_k − (F_k − 2 − o_k)` (`F_k − 2 − o_k` is still exact): with
//! ½, a plane that lies on a voxel face at offset 0 lies in a voxel's middle instead. It exists
//! to measure how the results depend on the placement (record 0011, "Second review"); the
//! fixtures use offset 0.
//!
//! # The voxel rule (conservative)
//!
//! Voxel `(i, j, k)` is a **shell voxel** of a triangle iff [`tri_box_overlap`] says the closed
//! triangle and the closed cube `[i, i + 1] × [j, j + 1] × [k, k + 1]` intersect (centre
//! `(i + 0.5, j + 0.5, k + 0.5)`, half-size 0.5), as computed in f64 below. Touching counts:
//! a triangle lying exactly in a voxel face plane (all three vertices on the same integer
//! coordinate) marks the voxels on both sides of it, and this is exact in f64 (see below).
//! Other contacts that touch, or come within about 2⁻³⁰ voxel of touching (an edge through a
//! voxel edge or corner, a plane that close to a voxel face), are decided by the f64 arithmetic
//! below and may go either way. Degenerate triangles (segments, points) are tested as the
//! segments or points they are. A shell voxel's material is the **smallest** `MaterialId` among
//! the triangles that mark it (independent of the triangle order).
//!
//! The test ([`TriSat`]) is the separating-axis test of Akenine-Möller 2001 ("Fast 3D
//! Triangle-Box Overlap Testing"), evaluated relative to the box centre. Per triangle, once, in
//! f64 in the order written in [`TriSat::new`]: the edges `e0 = v1 − v0`, `e1 = v2 − v1`,
//! `e2 = v0 − v2`; the 9 axes `u_k × e_j` (box axes `u_x, u_y, u_z`) and the normal `e0 × e1`;
//! and the triangle's coordinate range per box axis. Per box (centre `c`, half-sizes `h`), in
//! [`TriSat::overlaps`]: a box axis `k` separates iff the coordinate range lies strictly beyond
//! `c_k ± h_k`; then `d_i = v_i − c` (each component rounded to f64) and, per axis `a` in the
//! order above, `p_i = a_x d_ix + a_y d_iy + a_z d_iz` (left to right) and
//! `r = h_x |a_x| + h_y |a_y| + h_z |a_z|`; the axis separates iff `min p_i > r` or
//! `max p_i < −r`. The voxel is marked iff no axis separates. A zero axis (a degenerate edge or
//! normal) never separates. No fused multiply-add (Rust never contracts).
//!
//! Why relative to the box: for a triangle in the plane `z = K` (integer) and a voxel of layer
//! `K − 1` or `K`, `d_iz = ∓0.5` exactly and every axis that is not in the plane has zero x and y
//! components, so `p_i = ∓0.5 a_z` and `r = 0.5 |a_z|` are exact and the contact is never
//! separated. Projecting the absolute vertices (`a · v_i` against `a · c ± r`, an earlier
//! version) rounds `a_z K` and `a_z (K ± 0.5)` independently and dropped such voxels: on
//! W-LIT-FORT one face-plane triangle marked neither side at its centroid (review of record
//! 0011, `tests::face_plane_triangles_mark_both_sides`).
//!
//! [`voxelize`] finds the marked voxels of each triangle by recursive bisection of its voxel
//! bounding box, pruning boxes that the same test (with each half-size enlarged by 1/64 voxel)
//! separates from the triangle; single voxels get the exact voxel rule. Pruning never drops a
//! marked voxel: a pruning box contains each of its voxels with a margin of 1/64 voxel on every
//! side, so its exact projections overlap by at least `|a|₁ / 64`, while the f64 errors of `d_i`,
//! `p_i` and `r` at coordinates below 2¹⁵ are below `2⁻³⁰ |a|₁`. `tests` compare it with
//! [`voxelize_brute_force`] (every voxel against every triangle).
//!
//! # Solidification
//!
//! After voxelisation, [`fill_outside`] marks the empty voxels that are 6-connected to the
//! domain's boundary faces (every empty voxel on a boundary face is reachable from outside the
//! padded box). Every other empty voxel (an enclosed cavity) becomes solid with the scene's one
//! **interior material**. An open shell (a mesh with holes) is not filled: its inside is
//! reachable from outside.
//!
//! # Regions (the pbrt scenes, `crate::lit_pbrt`)
//!
//! A scene too large for the budget can be voxelised over a **column region** ([`ColumnRegion`],
//! [`place_region`]): the whole scene is placed as above (shift `s_k`, its voxel coordinates
//! `q_k`), the anchor's voxel column is `a_k = ⌊40 · anchor_k − s_k⌋` (x and z), and the region
//! keeps columns `a_k − half ..= a_k + half − 1` of x and z. Its domain is those columns plus one
//! empty pad layer on each side, and in y the layers the kept triangles can touch plus one pad
//! layer each side: with `lo_k` the first kept layer (`a_k − half` in x and z; in y the smallest
//! `⌈min q_y⌉ − 1` over the kept triangles) the region's shift is `s'_k = s_k + (lo_k − 1)`
//! (exact), its coordinates `q'_k = 40 · p_k − s'_k` (one rounding, as `q_k`), and its domain
//! `D'_x = D'_z = 2 · half + 2`, `D'_y = (largest ⌊max q_y⌋) − lo_y + 3`. A triangle is kept iff
//! in `q'` its voxel range `⌈min⌉ − 1 ..= ⌊max⌋`, clipped to `1 ..= D' − 2`, is not empty in both
//! x and z (exactly the triangles that can mark a voxel of the region).
//!
//! Every build marks only voxels `1 ..= D_k − 2` of each axis ("the clip"). For a whole scene
//! that changes nothing (no triangle touches layers 0 and `D_k − 1`, above); in a region it cuts
//! the kept triangles at the region's sides, so the pad layers stay empty and seed the outside.
//! A closed mesh crossing a region side is cut open there, and its inside joins the outside: the
//! region's sides are not solidified.
//!
//! # Air seeds and the interior rule (the pbrt scenes)
//!
//! [`BuildOptions::air_seed_m`] adds the voxel `⌊40 · p_k − s_k⌋` (the build's own shift) as a
//! second seed of [`fill_outside_seeded`]: the empty voxels 6-connected to it are outside too
//! (the air of a closed room around the scene's camera). The seed must lie in `1 ..= D_k − 2`
//! and must not be a shell voxel ([`VoxError::BadSeed`]).
//! [`BuildOptions::interior_from_shell`] chooses the interior material from the scene instead of
//! the caller: the fixture material with the most shell voxels that have a cavity 6-neighbour
//! (an empty voxel that is not outside), ties to the smaller id; with no cavity it keeps the
//! caller's.
//!
//! # Memory
//!
//! [`place`] caps the domain at [`MAX_DOMAIN_EDGE`] voxels per axis (the extent limit), which
//! still admits domains of 2⁴⁵ voxels, whose bit grids alone would be terabytes. So
//! [`VoxelScene::build`] also keeps a memory budget, [`MAX_BUILD_BYTES`] (4 GiB): before it
//! allocates anything that depends on the domain it refuses, with [`VoxError::OverBudget`], a
//! scene whose domain-dependent bytes ([`build_bytes`]: bit grids, brick slots, column tops,
//! the fill's row bookkeeping and the placed triangles) exceed the budget, and it stops
//! voxelising with the same error as soon as the touched bricks
//! ([`BYTES_PER_TOUCHED_BRICK`] each) would take the total over it. The bound sums every
//! allocation whether or not they are alive at the same time, with vector growth counted at its
//! worst (a capacity at most twice the length, at least 4), so the process's peak stays below
//! it; it counts requested bytes, not the allocator's overhead, and not the input mesh or the
//! world built from the scene afterwards. By this bound the three W-LIT scenes need at most
//! 22% of the budget (W-LIT-FORT 915,840,077 B; `tests::the_w_lit_scenes_fit_the_budget`).
//! [`VoxelScene::build_with`] takes another budget (tests).

use vx_voxel::MaterialId;

use crate::gltf::TriangleMesh;

/// Voxels per metre (2.5 cm voxels).
pub const VOXELS_PER_METRE: f64 = 40.0;

/// The voxel index of the scene's minimum corner on every axis.
pub const PLACEMENT_OFFSET: i64 = 2;

/// The half-size enlargement of the pruning boxes, in voxels.
pub const PRUNE_MARGIN: f64 = 1.0 / 64.0;

/// Largest domain edge in voxels (an extent has at most 2¹⁵ voxels per axis, ADR 0020).
pub const MAX_DOMAIN_EDGE: i64 = 1 << 15;

/// The memory budget of [`VoxelScene::build`] in bytes, 4 GiB (module documentation, "Memory").
pub const MAX_BUILD_BYTES: u64 = 1 << 32;

/// The bytes [`VoxelScene::build`] requests per touched 8³ brick at most: the brick (512
/// materials, 1 KiB), its pointer in the brick vector with growth (16 B) and its origin in
/// [`SurfaceGrid::for_each`] (24 B).
pub const BYTES_PER_TOUCHED_BRICK: u64 = (core::mem::size_of::<[MaterialId; 512]>() + 16 + 24) as u64;

/// The bisection stack of [`voxelize`]: at most `3 · 64 + 1` boxes of 48 B on any domain (each
/// split halves an axis; a depth-first stack holds one pending box per level plus two), 256
/// with growth.
const STACK_BYTES: u64 = 256 * 48;

/// Why voxelising a scene failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoxError {
    /// The air seed is outside `1 ..= D_k − 2` or on a shell voxel (its voxel).
    BadSeed([i64; 3]),
    /// The scene has no triangle.
    NoTriangles,
    /// The domain would exceed [`MAX_DOMAIN_EDGE`] voxels on an axis (the domain size).
    TooLarge([i64; 3]),
    /// A triangle's glTF material index has no entry in the material table.
    UnmappedMaterial(Option<u32>),
    /// Building the scene would request more bytes than the memory budget allows (module
    /// documentation, "Memory"): the domain, a lower bound of the bytes it needs, the budget.
    OverBudget {
        /// The domain size in voxels.
        domain: [usize; 3],
        /// The build needs at least this many bytes ([`build_bytes`] plus the touched bricks).
        needs_at_least: u64,
        /// The budget ([`MAX_BUILD_BYTES`] for [`VoxelScene::build`]).
        budget: u64,
    },
}

impl core::fmt::Display for VoxError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            VoxError::NoTriangles => f.write_str("the scene has no triangle"),
            VoxError::BadSeed(v) => write!(f, "air seed voxel {v:?} is outside the domain or on the shell"),
            VoxError::TooLarge(d) => write!(f, "domain {d:?} exceeds {MAX_DOMAIN_EDGE} voxels on an axis"),
            VoxError::UnmappedMaterial(m) => write!(f, "glTF material {m:?} has no fixture material"),
            VoxError::OverBudget { domain, needs_at_least, budget } => write!(
                f,
                "a domain of {domain:?} voxels needs at least {needs_at_least} bytes, over the budget of \
                 {budget} bytes"
            ),
        }
    }
}

impl std::error::Error for VoxError {}

/// A triangle in voxel coordinates with its fixture material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoxTri {
    /// Vertices (voxel units).
    pub v: [[f64; 3]; 3],
    /// Material of the voxels it marks.
    pub material: MaterialId,
}

#[inline]
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `⌊x⌋` by exact conversion (the crate avoids `f64::floor`, `tests/review.rs`): exact for
/// finite `|x| < 2^63`; `x as i64` truncates toward zero, and one is subtracted when that lies
/// above `x`.
#[inline]
fn floor_i64(x: f64) -> i64 {
    let t = x as i64;
    if (t as f64) > x { t - 1 } else { t }
}

/// `⌈x⌉` as `−⌊−x⌋`.
#[inline]
fn ceil_i64(x: f64) -> i64 {
    -floor_i64(-x)
}

/// Placement coordinates (voxels) must stay below this magnitude, far beyond any domain.
const COORD_LIMIT: f64 = (1u64 << 50) as f64;

#[inline]
fn min3(a: f64, b: f64, c: f64) -> f64 {
    a.min(b).min(c)
}

#[inline]
fn max3(a: f64, b: f64, c: f64) -> f64 {
    a.max(b).max(c)
}

/// The separating-axis data of one triangle: its vertices, its 10 non-box candidate axes and its
/// coordinate range per box axis, computed once (module documentation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriSat {
    /// The vertices (voxel coordinates).
    v: [[f64; 3]; 3],
    /// The 9 axes `u_k × e_j` (j outer, k = x, y, z inner), then the normal `e0 × e1`.
    axes: [[f64; 3]; 10],
    /// Minimum vertex coordinate per box axis.
    bmin: [f64; 3],
    /// Maximum vertex coordinate per box axis.
    bmax: [f64; 3],
}

#[inline]
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl TriSat {
    /// The axes and coordinate ranges of the triangle `v`.
    pub fn new(v: &[[f64; 3]; 3]) -> TriSat {
        let e = [sub(v[1], v[0]), sub(v[2], v[1]), sub(v[0], v[2])];
        let mut axes = [[0.0; 3]; 10];
        for (j, ej) in e.iter().enumerate() {
            // u_x × e = (0, −e.z, e.y), u_y × e = (e.z, 0, −e.x), u_z × e = (−e.y, e.x, 0).
            axes[3 * j] = [0.0, -ej[2], ej[1]];
            axes[3 * j + 1] = [ej[2], 0.0, -ej[0]];
            axes[3 * j + 2] = [-ej[1], ej[0], 0.0];
        }
        let (a, b) = (e[0], e[1]);
        axes[9] = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let bmin = [0, 1, 2].map(|k| min3(v[0][k], v[1][k], v[2][k]));
        let bmax = [0, 1, 2].map(|k| max3(v[0][k], v[1][k], v[2][k]));
        TriSat { v: *v, axes, bmin, bmax }
    }

    /// Whether no axis separates the triangle from the closed box with centre `c` and
    /// half-sizes `h`: a box axis `k` separates iff `bmin_k > c_k + h_k` or `bmax_k < c_k − h_k`;
    /// with `d_i = v_i − c`, an axis `a` separates iff `min a · d_i > r` or `max a · d_i < −r`,
    /// `r = h_x |a_x| + h_y |a_y| + h_z |a_z|` (module documentation).
    pub fn overlaps(&self, c: [f64; 3], h: [f64; 3]) -> bool {
        for k in 0..3 {
            if self.bmin[k] > c[k] + h[k] || self.bmax[k] < c[k] - h[k] {
                return false;
            }
        }
        let d = self.v.map(|q| sub(q, c));
        for a in &self.axes {
            let p = d.map(|q| dot(*a, q));
            let r = h[0] * a[0].abs() + h[1] * a[1].abs() + h[2] * a[2].abs();
            if min3(p[0], p[1], p[2]) > r || max3(p[0], p[1], p[2]) < -r {
                return false;
            }
        }
        true
    }

    /// The voxel rule: whether the triangle marks voxel `p` (centre `p + 0.5`, half-size 0.5).
    #[inline]
    pub fn overlaps_voxel(&self, p: [usize; 3]) -> bool {
        self.overlaps([p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5], [0.5; 3])
    }
}

/// Whether the closed triangle `t` and the closed axis-aligned box with centre `c` and
/// half-sizes `h` intersect, as [`TriSat::overlaps`] computes it.
pub fn tri_box_overlap(t: &[[f64; 3]; 3], c: [f64; 3], h: [f64; 3]) -> bool {
    TriSat::new(t).overlaps(c, h)
}

/// The voxel rule: whether triangle `t` marks voxel `p` (module documentation).
#[inline]
pub fn voxel_overlaps(t: &[[f64; 3]; 3], p: [usize; 3]) -> bool {
    TriSat::new(t).overlaps_voxel(p)
}

/// The placement of a scene in voxel space (module documentation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// `F_k − 2 − o_k` (`o_k` the placement offset, 0 for [`place`]): subtracted from `40 · p_k`.
    pub shift: [f64; 3],
    /// Domain size `D_k` in voxels.
    pub domain: [usize; 3],
    /// Scene bounding box in metres (minimum and maximum over the triangle vertices; the whole
    /// scene's for a region).
    pub bounds_m: [[f64; 3]; 2],
    /// Set for a column region ([`place_region`]).
    pub region: Option<RegionPlacement>,
}

/// A square of voxel columns of a scene's placement (module documentation, "Regions").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnRegion {
    /// The anchor point in metres (x and z are used).
    pub anchor_m: [f64; 3],
    /// Half the side in columns: columns `a − half ..= a + half − 1` of x and z (at least 1).
    pub half: i64,
}

/// Where a region lies in its scene's whole placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionPlacement {
    /// The whole scene's shift `s_k`.
    pub full_shift: [f64; 3],
    /// The whole scene's domain.
    pub full_domain: [usize; 3],
    /// The anchor's column `(a_x, a_z)` in the whole placement.
    pub anchor: [i64; 2],
    /// `lo_k`: the whole-placement voxel of the region's domain voxel 1, per axis.
    pub lo: [i64; 3],
    /// Triangles kept.
    pub triangles: usize,
}

/// Places `mesh` in voxel space and converts its triangles with `material_of` (glTF material
/// index → fixture material, `None` if unmapped).
pub fn place(
    mesh: &TriangleMesh,
    material_of: impl Fn(Option<u32>) -> Option<MaterialId>,
) -> Result<(Placement, Vec<VoxTri>), VoxError> {
    place_offset(mesh, material_of, [0.0; 3])
}

/// [`place`] with the placement offset `offset` voxels per axis (module documentation); each
/// must be 0 or 0.5.
pub fn place_offset(
    mesh: &TriangleMesh,
    material_of: impl Fn(Option<u32>) -> Option<MaterialId>,
    offset: [f64; 3],
) -> Result<(Placement, Vec<VoxTri>), VoxError> {
    let (shift, d, bounds_m) = whole_placement(mesh, offset)?;
    let q = |p: &[f64; 3]| [0, 1, 2].map(|k| p[k] * VOXELS_PER_METRE - shift[k]);
    let mut tris = Vec::with_capacity(mesh.triangles.len());
    for t in &mesh.triangles {
        let material = material_of(t.material).ok_or(VoxError::UnmappedMaterial(t.material))?;
        tris.push(VoxTri { v: t.v.map(|i| q(&mesh.positions[i as usize])), material });
    }
    let placement = Placement { shift, domain: d.map(|x| x as usize), bounds_m, region: None };
    Ok((placement, tris))
}

/// Shift, domain and bounds in metres.
type WholePlacement = ([f64; 3], [i64; 3], [[f64; 3]; 2]);

/// The whole scene's shift, domain and bounds in metres ([`place_offset`]).
fn whole_placement(mesh: &TriangleMesh, offset: [f64; 3]) -> Result<WholePlacement, VoxError> {
    assert!(offset.iter().all(|&o| o == 0.0 || o == 0.5), "placement offset {offset:?}: 0 or 0.5 per axis");
    if mesh.triangles.is_empty() {
        return Err(VoxError::NoTriangles);
    }
    let mut used = vec![false; mesh.positions.len()];
    for t in &mesh.triangles {
        for &v in &t.v {
            used[v as usize] = true;
        }
    }
    let (mut lo_m, mut hi_m) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for (p, _) in mesh.positions.iter().zip(&used).filter(|x| *x.1) {
        for k in 0..3 {
            lo_m[k] = lo_m[k].min(p[k]);
            hi_m[k] = hi_m[k].max(p[k]);
            let s = p[k] * VOXELS_PER_METRE;
            lo[k] = lo[k].min(s);
            hi[k] = hi[k].max(s);
        }
    }
    if (0..3).any(|k| !(lo[k].abs() < COORD_LIMIT && hi[k].abs() < COORD_LIMIT)) {
        return Err(VoxError::TooLarge([0, 1, 2].map(|k| (hi[k] - lo[k]) as i64)));
    }
    // Exact: |lo| < 2^50, so ⌊lo⌋ − 2 is an integer-valued f64 and ⌊lo⌋ − 2 − ½ is exact.
    let shift = [0, 1, 2].map(|k| (floor_i64(lo[k]) - PLACEMENT_OFFSET) as f64 - offset[k]);
    let qmax = [0, 1, 2].map(|k| hi[k] - shift[k]);
    let d = qmax.map(|m| floor_i64(m) + 2);
    if d.iter().any(|&x| x > MAX_DOMAIN_EDGE) {
        return Err(VoxError::TooLarge(d));
    }
    Ok((shift, d, [lo_m, hi_m]))
}

/// The voxel range `⌈mn⌉ − 1 ..= ⌊mx⌋` a closed interval `[mn, mx]` touches, clipped to
/// `lo ..= hi` (`None` if empty).
#[inline]
fn touch_range(mn: f64, mx: f64, lo: i64, hi: i64) -> Option<(i64, i64)> {
    let l = (ceil_i64(mn) - 1).max(lo);
    let h = floor_i64(mx).min(hi);
    (l <= h).then_some((l, h))
}

/// Places the column `region` of `mesh` (module documentation, "Regions"): the kept triangles in
/// the region's coordinates and the region's placement.
pub fn place_region(
    mesh: &TriangleMesh,
    material_of: impl Fn(Option<u32>) -> Option<MaterialId>,
    offset: [f64; 3],
    region: ColumnRegion,
) -> Result<(Placement, Vec<VoxTri>), VoxError> {
    let (shift, d_full, bounds_m) = whole_placement(mesh, offset)?;
    let side = region.half.checked_mul(2).and_then(|s| s.checked_add(2));
    let side = match side {
        Some(s) if region.half >= 1 && s <= MAX_DOMAIN_EDGE => s,
        _ => return Err(VoxError::TooLarge([region.half, 0, region.half])),
    };
    let a = [0, 2].map(|k| region.anchor_m[k] * VOXELS_PER_METRE - shift[k]);
    if !a.iter().all(|x| x.abs() < COORD_LIMIT) {
        return Err(VoxError::TooLarge([0; 3]));
    }
    let anchor = a.map(floor_i64);
    let (lo_x, lo_z) = (anchor[0] - region.half, anchor[1] - region.half);
    let (sx, sz) = (shift[0] + (lo_x - 1) as f64, shift[2] + (lo_z - 1) as f64);
    let p = |i: u32| &mesh.positions[i as usize];
    let kept = |v: [u32; 3]| {
        let xs = v.map(|i| p(i)[0] * VOXELS_PER_METRE - sx);
        let zs = v.map(|i| p(i)[2] * VOXELS_PER_METRE - sz);
        touch_range(min3(xs[0], xs[1], xs[2]), max3(xs[0], xs[1], xs[2]), 1, side - 2).is_some()
            && touch_range(min3(zs[0], zs[1], zs[2]), max3(zs[0], zs[1], zs[2]), 1, side - 2).is_some()
    };
    // Pass 1: materials of every triangle, the kept count and their y layers (whole placement).
    let (mut count, mut y_lo, mut y_hi) = (0usize, i64::MAX, i64::MIN);
    for t in &mesh.triangles {
        material_of(t.material).ok_or(VoxError::UnmappedMaterial(t.material))?;
        if !kept(t.v) {
            continue;
        }
        count += 1;
        let ys = t.v.map(|i| p(i)[1] * VOXELS_PER_METRE - shift[1]);
        y_lo = y_lo.min(ceil_i64(min3(ys[0], ys[1], ys[2])) - 1);
        y_hi = y_hi.max(floor_i64(max3(ys[0], ys[1], ys[2])));
    }
    if count == 0 {
        return Err(VoxError::NoTriangles);
    }
    let dy = y_hi - y_lo + 3;
    if dy > MAX_DOMAIN_EDGE {
        return Err(VoxError::TooLarge([side, dy, side]));
    }
    let s = [sx, shift[1] + (y_lo - 1) as f64, sz];
    let mut tris = Vec::with_capacity(count);
    for t in &mesh.triangles {
        if kept(t.v) {
            let material = material_of(t.material).expect("checked in pass 1");
            tris.push(VoxTri {
                v: t.v.map(|i| [0, 1, 2].map(|k| p(i)[k] * VOXELS_PER_METRE - s[k])),
                material,
            });
        }
    }
    let info = RegionPlacement {
        full_shift: shift,
        full_domain: d_full.map(|x| x as usize),
        anchor,
        lo: [lo_x, y_lo, lo_z],
        triangles: count,
    };
    let domain = [side as usize, dy as usize, side as usize];
    Ok((Placement { shift: s, domain, bounds_m, region: Some(info) }, tris))
}

/// Brick edge of [`SurfaceGrid`] storage.
const B: usize = 8;
const NONE: u32 = u32::MAX;

/// The shell voxels of a scene: materials stored per touched 8³ brick (index `x + 8y + 64z`,
/// brick-local), 0 elsewhere.
#[derive(Clone, Debug)]
pub struct SurfaceGrid {
    dims: [usize; 3],
    bdims: [usize; 3],
    slot: Vec<u32>,
    #[allow(clippy::vec_box)] // growth moves pointers, not 1 KiB bricks (peak memory)
    bricks: Vec<Box<[MaterialId; 512]>>,
}

impl SurfaceGrid {
    /// An empty grid over a domain of `dims` voxels.
    pub fn new(dims: [usize; 3]) -> SurfaceGrid {
        let bdims = dims.map(|d| d.div_ceil(B));
        SurfaceGrid { dims, bdims, slot: vec![NONE; bdims[0] * bdims[1] * bdims[2]], bricks: Vec::new() }
    }

    /// The domain size.
    pub fn dims(&self) -> [usize; 3] {
        self.dims
    }

    #[inline]
    fn brick_of(&self, p: [usize; 3]) -> usize {
        p[0] / B + self.bdims[0] * (p[1] / B + self.bdims[1] * (p[2] / B))
    }

    #[inline]
    fn local(p: [usize; 3]) -> usize {
        p[0] % B + B * (p[1] % B) + B * B * (p[2] % B)
    }

    /// Marks `p` with `m` (keeps the smaller material if already marked).
    pub fn mark(&mut self, p: [usize; 3], m: MaterialId) {
        let marked = self.try_mark(p, m, usize::MAX);
        debug_assert!(marked);
    }

    /// [`SurfaceGrid::mark`], unless that needs a new brick and `max_bricks` bricks exist
    /// already: then nothing changes and the result is `false`.
    fn try_mark(&mut self, p: [usize; 3], m: MaterialId, max_bricks: usize) -> bool {
        debug_assert!(m != 0 && (0..3).all(|k| p[k] < self.dims[k]));
        let b = self.brick_of(p);
        if self.slot[b] == NONE {
            if self.bricks.len() >= max_bricks {
                return false;
            }
            // Slot values are u32 and NONE is u32::MAX (2³² KiB of bricks never fit memory).
            assert!(self.bricks.len() < NONE as usize, "too many bricks for u32 slots");
            self.slot[b] = self.bricks.len() as u32;
            self.bricks.push(Box::new([0; 512]));
        }
        let v = &mut self.bricks[self.slot[b] as usize][Self::local(p)];
        if *v == 0 || m < *v {
            *v = m;
        }
        true
    }

    /// The shell material of `p` (0: not a shell voxel; `p` must lie in the domain).
    #[inline]
    pub fn get(&self, p: [usize; 3]) -> MaterialId {
        match self.slot[self.brick_of(p)] {
            NONE => 0,
            s => self.bricks[s as usize][Self::local(p)],
        }
    }

    /// Bricks holding a shell voxel.
    pub fn touched_bricks(&self) -> usize {
        self.bricks.len()
    }

    /// Calls `f(p, m)` for every shell voxel, in brick slot order (first touch), then local
    /// order.
    pub fn for_each(&self, mut f: impl FnMut([usize; 3], MaterialId)) {
        let mut origin = vec![[0usize; 3]; self.bricks.len()];
        for (b, &s) in self.slot.iter().enumerate() {
            if s != NONE {
                let (bx, r) = (b % self.bdims[0], b / self.bdims[0]);
                origin[s as usize] = [B * bx, B * (r % self.bdims[1]), B * (r / self.bdims[1])];
            }
        }
        for (s, brick) in self.bricks.iter().enumerate() {
            for (i, &m) in brick.iter().enumerate() {
                if m != 0 {
                    let o = origin[s];
                    f([o[0] + i % B, o[1] + (i / B) % B, o[2] + i / (B * B)], m);
                }
            }
        }
    }

    /// Shell voxels.
    pub fn count(&self) -> u64 {
        self.bricks.iter().map(|b| b.iter().filter(|&&m| m != 0).count() as u64).sum()
    }
}

/// Marks the shell voxels of every triangle (module documentation). Voxels outside `dims` are
/// never marked.
pub fn voxelize(tris: &[VoxTri], dims: [usize; 3]) -> SurfaceGrid {
    voxelize_within(tris, dims, usize::MAX).expect("no brick limit")
}

/// [`voxelize`], or `None` as soon as the shell voxels would touch more than `max_bricks` 8³
/// bricks of the domain grid (the memory budget, module documentation).
pub fn voxelize_within(tris: &[VoxTri], dims: [usize; 3], max_bricks: usize) -> Option<SurfaceGrid> {
    voxelize_clipped(tris, dims, 0, max_bricks)
}

/// [`voxelize_within`] marking only voxels `pad ..= D_k − 1 − pad` of each axis ([`VoxelScene`]
/// uses `pad` 1: module documentation, "Regions").
pub fn voxelize_clipped(
    tris: &[VoxTri],
    dims: [usize; 3],
    pad: usize,
    max_bricks: usize,
) -> Option<SurfaceGrid> {
    let mut g = SurfaceGrid::new(dims);
    let mut stack: Vec<([usize; 3], [usize; 3])> = Vec::new();
    for t in tris {
        let mut lo = [0usize; 3];
        let mut hi = [0usize; 3];
        let mut empty = false;
        for k in 0..3 {
            let mn = min3(t.v[0][k], t.v[1][k], t.v[2][k]);
            let mx = max3(t.v[0][k], t.v[1][k], t.v[2][k]);
            // Voxel i = [i, i + 1] meets [mn, mx] iff ceil(mn) − 1 <= i <= floor(mx).
            match touch_range(mn, mx, pad as i64, dims[k] as i64 - 1 - pad as i64) {
                None => {
                    empty = true;
                    break;
                }
                Some((l, h)) => {
                    lo[k] = l as usize;
                    hi[k] = h as usize;
                }
            }
        }
        if empty {
            continue;
        }
        let sat = TriSat::new(&t.v);
        stack.clear();
        stack.push((lo, hi));
        while let Some((lo, hi)) = stack.pop() {
            if lo == hi {
                if sat.overlaps_voxel(lo) && !g.try_mark(lo, t.material, max_bricks) {
                    return None;
                }
                continue;
            }
            let c = [0, 1, 2].map(|k| (lo[k] + hi[k] + 1) as f64 * 0.5);
            let h = [0, 1, 2].map(|k| (hi[k] - lo[k] + 1) as f64 * 0.5 + PRUNE_MARGIN);
            if !sat.overlaps(c, h) {
                continue;
            }
            // Split the longest axis (lowest axis on ties).
            let len = [0, 1, 2].map(|k| hi[k] - lo[k]);
            let a = if len[0] >= len[1] && len[0] >= len[2] {
                0
            } else if len[1] >= len[2] {
                1
            } else {
                2
            };
            let mid = lo[a] + (hi[a] - lo[a]).div_ceil(2);
            let (mut hi1, mut lo2) = (hi, lo);
            hi1[a] = mid - 1;
            lo2[a] = mid;
            stack.push((lo2, hi));
            stack.push((lo, hi1));
        }
    }
    Some(g)
}

/// An upper bound of the bytes [`VoxelScene::build`] requests for a domain of `dims` voxels
/// and `triangles` placed triangles, apart from the touched bricks
/// ([`BYTES_PER_TOUCHED_BRICK`] each): the placed triangles, the brick slots of
/// [`SurfaceGrid`], the two bit grids of [`RowBits`] (the shell and the outside), the row
/// buffers, flags and stack of [`fill_outside`], the column tops, and fixed small amounts
/// (module documentation, "Memory"). Saturates at `u64::MAX`.
pub fn build_bytes(dims: [usize; 3], triangles: usize) -> u64 {
    let [nx, ny, nz] = dims.map(|d| d as u64);
    let words = nx.div_ceil(64);
    let rows = ny.saturating_mul(nz);
    let bricks =
        nx.div_ceil(B as u64).saturating_mul(ny.div_ceil(B as u64)).saturating_mul(nz.div_ceil(B as u64));
    let terms = [
        (triangles as u64).saturating_mul(core::mem::size_of::<VoxTri>() as u64), // `place`'s copy
        bricks.saturating_mul(4),                                                 // brick slots
        words.saturating_mul(rows).saturating_mul(16),                            // two bit grids
        words.saturating_mul(32), // fill_outside's f, s and reach; the column tops' `done`
        rows.saturating_mul(17),  // fill_outside: a flag per row, at most one stack entry per row
        nx.saturating_mul(nz).saturating_mul(4), // column tops
        32 + 32 + STACK_BYTES,    // minimum capacities of the row stack and the brick vector
    ];
    terms.iter().fold(0, |a: u64, &t| a.saturating_add(t))
}

/// The reference: every voxel of `dims` against every triangle with [`voxel_overlaps`],
/// smallest material wins. For tests on small domains.
pub fn voxelize_brute_force(tris: &[VoxTri], dims: [usize; 3]) -> Vec<MaterialId> {
    let mut out = vec![0; dims[0] * dims[1] * dims[2]];
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let o = &mut out[x + dims[0] * (y + dims[1] * z)];
                for t in tris {
                    if voxel_overlaps(&t.v, [x, y, z]) && (*o == 0 || t.material < *o) {
                        *o = t.material;
                    }
                }
            }
        }
    }
    out
}

/// A bit per voxel of a box, stored as rows along x: row `z · dims[1] + y`, `wpr` words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowBits {
    dims: [usize; 3],
    wpr: usize,
    words: Vec<u64>,
}

impl RowBits {
    /// All zero over `dims`.
    pub fn new(dims: [usize; 3]) -> RowBits {
        let wpr = dims[0].div_ceil(64);
        RowBits { dims, wpr, words: vec![0; wpr * dims[1] * dims[2]] }
    }

    /// The box size.
    pub fn dims(&self) -> [usize; 3] {
        self.dims
    }

    #[inline]
    fn row(&self, y: usize, z: usize) -> usize {
        (z * self.dims[1] + y) * self.wpr
    }

    /// Bit `p`.
    #[inline]
    pub fn get(&self, p: [usize; 3]) -> bool {
        self.words[self.row(p[1], p[2]) + p[0] / 64] >> (p[0] % 64) & 1 != 0
    }

    /// Sets bit `p`.
    #[inline]
    pub fn set(&mut self, p: [usize; 3]) {
        let i = self.row(p[1], p[2]) + p[0] / 64;
        self.words[i] |= 1 << (p[0] % 64);
    }

    /// Set bits.
    pub fn count_ones(&self) -> u64 {
        self.words.iter().map(|w| w.count_ones() as u64).sum()
    }

    /// The mask of valid bits of word `k` of a row.
    #[inline]
    fn valid(&self, k: usize) -> u64 {
        let r = self.dims[0] % 64;
        if k + 1 == self.wpr && r != 0 { (1u64 << r) - 1 } else { !0 }
    }
}

/// The bits of `f` that lie in a run (maximal block of consecutive set bits, across words) of
/// `f` containing a bit of `s`; `s ⊆ f` (a multi-word row, bit `x` = word `x / 64`, bit `x % 64`).
pub fn run_fill(f: &[u64], s: &[u64], out: &mut [u64]) {
    // Upward: f + s carries from each seed through the rest of its run (and one bit beyond,
    // which `& f` drops); carries never cross a zero of f.
    let mut carry = false;
    for k in 0..f.len() {
        let (a, c1) = f[k].overflowing_add(s[k]);
        let (a, c2) = a.overflowing_add(carry as u64);
        carry = c1 || c2;
        out[k] = ((a ^ f[k]) & f[k]) | s[k];
    }
    // Downward: the same on the bit-reversed row.
    let n = f.len();
    let mut carry = false;
    for j in 0..n {
        let k = n - 1 - j;
        let (fr, sr) = (f[k].reverse_bits(), s[k].reverse_bits());
        let (a, c1) = fr.overflowing_add(sr);
        let (a, c2) = a.overflowing_add(carry as u64);
        carry = c1 || c2;
        out[k] |= (((a ^ fr) & fr) | sr).reverse_bits();
    }
}

/// The empty voxels (not in `solid`) 6-connected to the box's boundary faces (module
/// documentation): every empty voxel on a boundary face is a seed.
pub fn fill_outside(solid: &RowBits) -> RowBits {
    fill_outside_seeded(solid, &[])
}

/// [`fill_outside`] with extra seeds: the empty voxels 6-connected to the boundary faces or to
/// an empty voxel of `seeds` (each inside the box; a solid seed seeds nothing).
pub fn fill_outside_seeded(solid: &RowBits, seeds: &[[usize; 3]]) -> RowBits {
    let [nx, ny, nz] = solid.dims;
    let mut seed_rows: std::collections::BTreeMap<usize, Vec<usize>> = std::collections::BTreeMap::new();
    for p in seeds {
        assert!((0..3).all(|k| p[k] < solid.dims[k]), "seed {p:?} outside {:?}", solid.dims);
        seed_rows.entry(p[2] * ny + p[1]).or_default().push(p[0]);
    }
    let w = solid.wpr;
    let mut out = RowBits::new(solid.dims);
    if nx == 0 || ny == 0 || nz == 0 {
        return out;
    }
    let rows = ny * nz;
    let free = |r: usize, f: &mut [u64]| {
        for (k, v) in f.iter_mut().enumerate() {
            *v = !solid.words[r * w + k] & solid.valid(k);
        }
    };
    let (mut f, mut s, mut reach) = (vec![0u64; w], vec![0u64; w], vec![0u64; w]);
    let mut queued = vec![false; rows];
    let mut stack = Vec::new();
    let neighbours = |r: usize| {
        let (y, z) = (r % ny, r / ny);
        [
            (y > 0).then(|| r - 1),
            (y + 1 < ny).then(|| r + 1),
            (z > 0).then(|| r - ny),
            (z + 1 < nz).then(|| r + ny),
        ]
    };
    // Boundary seeds.
    for r in 0..rows {
        let (y, z) = (r % ny, r / ny);
        free(r, &mut f);
        if y == 0 || y + 1 == ny || z == 0 || z + 1 == nz {
            s.copy_from_slice(&f);
        } else {
            s.iter_mut().for_each(|v| *v = 0);
            s[0] |= f[0] & 1;
            s[(nx - 1) / 64] |= f[(nx - 1) / 64] & (1 << ((nx - 1) % 64));
        }
        for &x in seed_rows.get(&r).into_iter().flatten() {
            s[x / 64] |= f[x / 64] & (1 << (x % 64));
        }
        if s.iter().all(|&v| v == 0) {
            continue;
        }
        run_fill(&f, &s, &mut reach);
        out.words[r * w..(r + 1) * w].copy_from_slice(&reach);
        for n in neighbours(r).into_iter().flatten() {
            if !queued[n] {
                queued[n] = true;
                stack.push(n);
            }
        }
    }
    // Propagate between rows until nothing changes.
    while let Some(r) = stack.pop() {
        queued[r] = false;
        free(r, &mut f);
        let nb = neighbours(r);
        for k in 0..w {
            let mut v = out.words[r * w + k];
            for n in nb.iter().flatten() {
                v |= out.words[n * w + k];
            }
            s[k] = v & f[k];
        }
        run_fill(&f, &s, &mut reach);
        if reach[..] != out.words[r * w..(r + 1) * w] {
            out.words[r * w..(r + 1) * w].copy_from_slice(&reach);
            for n in nb.into_iter().flatten() {
                if !queued[n] {
                    queued[n] = true;
                    stack.push(n);
                }
            }
        }
    }
    out
}

/// The reference: breadth-first search over voxels from every empty boundary voxel. For tests
/// on small boxes.
pub fn fill_outside_brute_force(dims: [usize; 3], solid: impl Fn([usize; 3]) -> bool) -> Vec<bool> {
    fill_outside_brute_force_seeded(dims, solid, &[])
}

/// [`fill_outside_brute_force`] with extra seeds (as [`fill_outside_seeded`]).
pub fn fill_outside_brute_force_seeded(
    dims: [usize; 3],
    solid: impl Fn([usize; 3]) -> bool,
    seeds: &[[usize; 3]],
) -> Vec<bool> {
    let idx = |p: [usize; 3]| p[0] + dims[0] * (p[1] + dims[1] * p[2]);
    let mut out = vec![false; dims[0] * dims[1] * dims[2]];
    let mut q = std::collections::VecDeque::new();
    for &p in seeds {
        if !solid(p) && !out[idx(p)] {
            out[idx(p)] = true;
            q.push_back(p);
        }
    }
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let p = [x, y, z];
                let boundary = (0..3).any(|k| p[k] == 0 || p[k] + 1 == dims[k]);
                if boundary && !solid(p) {
                    out[idx(p)] = true;
                    q.push_back(p);
                }
            }
        }
    }
    while let Some(p) = q.pop_front() {
        for k in 0..3 {
            for d in [-1i64, 1] {
                let c = p[k] as i64 + d;
                if c < 0 || c >= dims[k] as i64 {
                    continue;
                }
                let mut n = p;
                n[k] = c as usize;
                if !solid(n) && !out[idx(n)] {
                    out[idx(n)] = true;
                    q.push_back(n);
                }
            }
        }
    }
    out
}

/// Options of [`VoxelScene::build_with`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuildOptions {
    /// The placement offset in voxels per axis, 0 or 0.5 ([`place_offset`]); default 0.
    pub offset: [f64; 3],
    /// The memory budget in bytes (module documentation, "Memory"); default
    /// [`MAX_BUILD_BYTES`].
    pub budget: u64,
    /// Voxelise only this column region ([`place_region`]); default `None` (the whole scene).
    pub region: Option<ColumnRegion>,
    /// A point in the air (metres) whose voxel seeds the outside too (module documentation, "Air
    /// seeds"); default `None`.
    pub air_seed_m: Option<[f64; 3]>,
    /// Choose the interior material from the shell around the cavities (module documentation);
    /// default `false` (the caller's).
    pub interior_from_shell: bool,
}

impl Default for BuildOptions {
    fn default() -> Self {
        BuildOptions {
            offset: [0.0; 3],
            budget: MAX_BUILD_BYTES,
            region: None,
            air_seed_m: None,
            interior_from_shell: false,
        }
    }
}

/// A voxelised and solidified scene over its domain.
#[derive(Debug)]
pub struct VoxelScene {
    placement: Placement,
    surface: SurfaceGrid,
    outside: RowBits,
    interior: MaterialId,
    /// Per column `x + D_x · z`: the largest occupied `y`, or −1.
    top: Vec<i32>,
    shell_voxels: u64,
    occupied_voxels: u64,
    seed: Option<[usize; 3]>,
    interior_votes: Vec<(MaterialId, u64)>,
}

impl VoxelScene {
    /// Places, voxelises and solidifies `mesh` (module documentation), mapping glTF material
    /// indices with `material_of` and filling enclosed cavities with `interior`, within the
    /// memory budget [`MAX_BUILD_BYTES`].
    pub fn build(
        mesh: &TriangleMesh,
        material_of: impl Fn(Option<u32>) -> Option<MaterialId>,
        interior: MaterialId,
    ) -> Result<VoxelScene, VoxError> {
        VoxelScene::build_with(mesh, material_of, interior, BuildOptions::default())
    }

    /// [`VoxelScene::build`] with other [`BuildOptions`]: the placement offset
    /// ([`place_offset`]) and the memory budget `budget` bytes (module documentation, "Memory":
    /// [`VoxError::OverBudget`] if [`build_bytes`] exceeds it, before anything that depends on
    /// the domain is allocated, or if [`build_bytes`] and the touched bricks would).
    pub fn build_with(
        mesh: &TriangleMesh,
        material_of: impl Fn(Option<u32>) -> Option<MaterialId>,
        interior: MaterialId,
        options: BuildOptions,
    ) -> Result<VoxelScene, VoxError> {
        assert!(interior != 0, "the interior material must be non-empty");
        let budget = options.budget;
        let (placement, tris) = match options.region {
            None => place_offset(mesh, material_of, options.offset)?,
            Some(r) => place_region(mesh, material_of, options.offset, r)?,
        };
        let dims = placement.domain;
        let fixed = build_bytes(dims, tris.len());
        if fixed > budget {
            return Err(VoxError::OverBudget { domain: dims, needs_at_least: fixed, budget });
        }
        let max_bricks = (budget - fixed) / BYTES_PER_TOUCHED_BRICK;
        let Some(surface) =
            voxelize_clipped(&tris, dims, 1, usize::try_from(max_bricks).unwrap_or(usize::MAX))
        else {
            let bricks = (max_bricks + 1).saturating_mul(BYTES_PER_TOUCHED_BRICK);
            let needs_at_least = fixed.saturating_add(bricks);
            return Err(VoxError::OverBudget { domain: dims, needs_at_least, budget });
        };
        drop(tris);
        let mut solid = RowBits::new(dims);
        surface.for_each(|p, _| solid.set(p));
        let shell_voxels = solid.count_ones();
        let seed = match options.air_seed_m {
            None => None,
            Some(m) => {
                let v = [0, 1, 2].map(|k| m[k] * VOXELS_PER_METRE - placement.shift[k]);
                let v = v.map(|x| if x.abs() < COORD_LIMIT { floor_i64(x) } else { i64::MIN });
                if (0..3).any(|k| v[k] < 1 || v[k] > dims[k] as i64 - 2) || solid.get(v.map(|x| x as usize)) {
                    return Err(VoxError::BadSeed(v));
                }
                Some(v.map(|x| x as usize))
            }
        };
        let outside = fill_outside_seeded(&solid, seed.as_slice());
        drop(solid);
        let mut interior = interior;
        let mut interior_votes = Vec::new();
        if options.interior_from_shell {
            let mut votes: std::collections::BTreeMap<MaterialId, u64> = std::collections::BTreeMap::new();
            surface.for_each(|p, m| {
                for k in 0..3 {
                    for up in [false, true] {
                        let mut n = p;
                        if up && p[k] + 1 < dims[k] {
                            n[k] += 1;
                        } else if !up && p[k] > 0 {
                            n[k] -= 1;
                        } else {
                            continue;
                        }
                        if surface.get(n) == 0 && !outside.get(n) {
                            *votes.entry(m).or_insert(0) += 1;
                            return;
                        }
                    }
                }
            });
            // Most votes; ties to the smaller id (the map iterates ids in increasing order).
            if let Some((&m, _)) =
                votes.iter().fold(None, |best: Option<(&MaterialId, &u64)>, e| match best {
                    Some(b) if b.1 >= e.1 => Some(b),
                    _ => Some(e),
                })
            {
                interior = m;
            }
            interior_votes = votes.into_iter().collect();
        }
        let occupied_voxels = (dims[0] * dims[1] * dims[2]) as u64 - outside.count_ones();
        // Column tops: scan each z from the top row down.
        let (nx, ny, nz) = (dims[0], dims[1], dims[2]);
        let w = outside.wpr;
        let mut top = vec![-1i32; nx * nz];
        let mut done = vec![0u64; w];
        for z in 0..nz {
            done.iter_mut().for_each(|d| *d = 0);
            for y in (0..ny).rev() {
                let r = outside.row(y, z);
                for (k, d) in done.iter_mut().enumerate() {
                    let mut new = !outside.words[r + k] & outside.valid(k) & !*d;
                    *d |= new;
                    while new != 0 {
                        let x = 64 * k + new.trailing_zeros() as usize;
                        new &= new - 1;
                        top[x + nx * z] = y as i32;
                    }
                }
            }
        }
        Ok(VoxelScene {
            placement,
            surface,
            outside,
            interior,
            top,
            shell_voxels,
            occupied_voxels,
            seed,
            interior_votes,
        })
    }

    /// The air seed's voxel, if one was given.
    pub fn seed(&self) -> Option<[usize; 3]> {
        self.seed
    }

    /// With [`BuildOptions::interior_from_shell`]: per fixture material, the shell voxels with a
    /// cavity 6-neighbour (increasing ids); empty otherwise.
    pub fn interior_votes(&self) -> &[(MaterialId, u64)] {
        &self.interior_votes
    }

    /// The placement (shift, domain, bounds).
    pub fn placement(&self) -> &Placement {
        &self.placement
    }

    /// The domain size in voxels.
    pub fn dims(&self) -> [usize; 3] {
        self.placement.domain
    }

    /// The interior material.
    pub fn interior(&self) -> MaterialId {
        self.interior
    }

    /// Shell voxels (marked by the voxeliser).
    pub fn shell_voxels(&self) -> u64 {
        self.shell_voxels
    }

    /// Occupied voxels (shell and filled interior).
    pub fn occupied_voxels(&self) -> u64 {
        self.occupied_voxels
    }

    /// Interior voxels filled by solidification.
    pub fn interior_voxels(&self) -> u64 {
        self.occupied_voxels - self.shell_voxels
    }

    /// 8³ bricks of the domain grid holding a shell voxel.
    pub fn shell_bricks(&self) -> usize {
        self.surface.touched_bricks()
    }

    /// The material of voxel `(x, y, z)` (0 outside the domain).
    #[inline]
    pub fn material(&self, x: i64, y: i64, z: i64) -> MaterialId {
        let d = self.placement.domain;
        if x < 0 || y < 0 || z < 0 || x >= d[0] as i64 || y >= d[1] as i64 || z >= d[2] as i64 {
            return 0;
        }
        let p = [x as usize, y as usize, z as usize];
        if self.outside.get(p) {
            return 0;
        }
        match self.surface.get(p) {
            0 => self.interior,
            m => m,
        }
    }

    /// The largest occupied `y` of column `(x, z)` (`None` if the column is empty or outside the
    /// domain).
    pub fn column_top(&self, x: i64, z: i64) -> Option<i32> {
        let d = self.placement.domain;
        if x < 0 || z < 0 || x >= d[0] as i64 || z >= d[2] as i64 {
            return None;
        }
        let t = self.top[x as usize + d[0] * z as usize];
        (t >= 0).then_some(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lit::LitFixture;
    use vx_core::Rng;

    #[test]
    fn exact_floor_and_ceil() {
        let mut vals =
            vec![0.0, -0.0, 0.5, 1.0, 1.5, -0.5, -1.0, -1.5, 1e15 + 0.5, -1e15 - 0.5, 4503599627370497.0];
        let mut rng = Rng::new(0x00f1_0012, 0, 0);
        for _ in 0..20_000 {
            vals.push(rng.range_f64(-1e6, 1e6));
            vals.push(rng.range_i32(-50, 50) as f64 * 0.25);
        }
        for v in vals {
            assert_eq!(floor_i64(v), v.floor() as i64, "{v}");
            assert_eq!(ceil_i64(v), v.ceil() as i64, "{v}");
        }
    }

    #[test]
    fn huge_coordinates_are_refused() {
        let mesh = TriangleMesh {
            positions: vec![[0.0, 0.0, 0.0], [1e30, 0.0, 0.0], [0.0, 1.0, 0.0]],
            triangles: vec![crate::gltf::Triangle { v: [0, 1, 2], material: Some(0) }],
        };
        assert!(matches!(place(&mesh, |_| Some(1)), Err(VoxError::TooLarge(_))));
        let mesh = TriangleMesh { positions: vec![[0.0; 3], [900.0, 0.0, 0.0], [0.0, 1.0, 0.0]], ..mesh };
        assert!(matches!(place(&mesh, |_| Some(1)), Err(VoxError::TooLarge([36004, _, _]))));
    }

    fn tri(v: [[f64; 3]; 3], material: MaterialId) -> VoxTri {
        VoxTri { v, material }
    }

    fn dense(g: &SurfaceGrid) -> Vec<MaterialId> {
        let d = g.dims();
        let mut out = vec![0; d[0] * d[1] * d[2]];
        for z in 0..d[2] {
            for y in 0..d[1] {
                for x in 0..d[0] {
                    out[x + d[0] * (y + d[1] * z)] = g.get([x, y, z]);
                }
            }
        }
        out
    }

    fn check(tris: &[VoxTri], dims: [usize; 3]) -> Vec<MaterialId> {
        let fast = voxelize(tris, dims);
        let slow = voxelize_brute_force(tris, dims);
        assert_eq!(dense(&fast), slow, "voxelize differs from the brute-force reference: {tris:?}");
        let mut n = 0;
        fast.for_each(|p, m| {
            assert_eq!(slow[p[0] + dims[0] * (p[1] + dims[1] * p[2])], m);
            n += 1;
        });
        assert_eq!(n, fast.count());
        assert_eq!(n as usize, slow.iter().filter(|&&m| m != 0).count());
        slow
    }

    /// Hand-checked cases of the closed-box rule.
    #[test]
    fn faces_edges_and_corners_count_as_touching() {
        let dims = [6, 6, 6];
        let at = |v: &[MaterialId], p: [usize; 3]| v[p[0] + 6 * (p[1] + 6 * p[2])];
        // A triangle in the plane z = 3 (a voxel face) covering x, y in [1.25, 2.75] (dyadic, so
        // f64 is exact): marks the voxels on both sides, z = 2 and z = 3, and nothing else.
        let t = tri([[1.25, 1.25, 3.0], [2.75, 1.25, 3.0], [1.25, 2.75, 3.0]], 5);
        let v = check(&[t], dims);
        for z in 0..6 {
            for y in 0..6 {
                for x in 0..6 {
                    let inside = (1..=2).contains(&x) && (1..=2).contains(&y) && (2..=3).contains(&z);
                    // (2, 2): the hypotenuse x + y = 4 passes through the corner (2, 2), so the
                    // voxels at x = y = 2 touch it.
                    assert_eq!(at(&v, [x, y, z]) == 5, inside, "{x} {y} {z}");
                }
            }
        }
        // A triangle in z = 3.5 (inside voxel layer 3): only layer 3.
        let t = tri([[1.25, 1.25, 3.5], [2.75, 1.25, 3.5], [1.25, 2.75, 3.5]], 5);
        let v = check(&[t], dims);
        assert_eq!(v.iter().filter(|&&m| m != 0).count(), 4);
        assert!(at(&v, [1, 1, 3]) == 5 && at(&v, [2, 2, 3]) == 5);
        // A point exactly on the corner (3, 3, 3): the 8 voxels sharing it.
        let p = [3.0, 3.0, 3.0];
        let v = check(&[tri([p, p, p], 2)], dims);
        assert_eq!(v.iter().filter(|&&m| m != 0).count(), 8);
        // A segment along the edge x = 2, y = 2 from z = 1.5 to z = 3.5: 4 voxels per layer for
        // layers 1, 2, 3.
        let v = check(&[tri([[2.0, 2.0, 1.5], [2.0, 2.0, 3.5], [2.0, 2.0, 2.5]], 2)], dims);
        assert_eq!(v.iter().filter(|&&m| m != 0).count(), 12);
        // Overlapping triangles: the smaller material wins wherever both mark a voxel.
        let a = tri([[0.5, 0.5, 2.5], [4.5, 0.5, 2.5], [0.5, 4.5, 2.5]], 9);
        let b = tri([[0.5, 0.5, 2.5], [4.5, 0.5, 2.5], [4.5, 4.5, 2.5]], 3);
        let v = check(&[a, b], dims);
        assert_eq!(at(&v, [1, 0, 2]), 3);
        assert_eq!(at(&v, [0, 3, 2]), 9);
        let v2 = check(&[b, a], dims);
        assert_eq!(v, v2, "order-independent");
    }

    /// Random triangles of every kind against the brute-force reference: general, thin
    /// (slivers), degenerate (collinear, repeated vertices, points), axis-aligned on voxel faces
    /// and edges, on dyadic coordinates (exact in f64) and arbitrary ones, partly outside.
    #[test]
    fn voxelize_equals_brute_force() {
        fn point(rng: &mut Rng, case: usize) -> [f64; 3] {
            match case % 3 {
                0 => [0, 1, 2].map(|_| rng.range_f64(-1.0, 10.0)),
                // Dyadic: multiples of 1/4, including integers (voxel faces).
                1 => [0, 1, 2].map(|_| rng.range_i32(-2, 40) as f64 * 0.25),
                _ => [0, 1, 2].map(|_| rng.range_i32(0, 9) as f64),
            }
        }
        let mut rng = Rng::new(0x0076_6f78, 0, 0);
        let dims = [9, 7, 8];
        for case in 0..300 {
            let mut tris = Vec::new();
            for _ in 0..1 + rng.below_u32(4) {
                let (a, b, mut c) = (point(&mut rng, case), point(&mut rng, case), point(&mut rng, case));
                match rng.below_u32(6) {
                    0 => c = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * 0.5), // collinear
                    1 => c = b,                                             // repeated vertex
                    2 => {
                        // a sliver: c just off the segment ab
                        c = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * 0.3);
                        c[1] += 1e-9;
                    }
                    3 => {
                        // in a voxel face plane
                        let k = rng.below_u32(3) as usize;
                        let v = rng.range_i32(0, 8) as f64;
                        let mut t = [a, b, c];
                        t.iter_mut().for_each(|q| q[k] = v);
                        tris.push(tri(t, 1 + rng.below_u32(3) as MaterialId));
                        continue;
                    }
                    _ => {}
                }
                tris.push(tri([a, b, c], 1 + rng.below_u32(3) as MaterialId));
            }
            check(&tris, dims);
        }
    }

    /// A triangle lying exactly in a voxel face plane `x_k = K` touches the voxels of layers
    /// `K − 1` and `K` over its footprint, so both must be marked (the module's exactness
    /// claim). Random non-dyadic in-plane coordinates give long-mantissa axes; the earlier
    /// absolute-coordinate projections dropped one or both layers on a few percent of these
    /// triangles (review of record 0011: one W-LIT-FORT triangle marked neither).
    #[test]
    fn face_plane_triangles_mark_both_sides() {
        let mut rng = Rng::new(0x6661_6365, 0, 0);
        let dims = [48, 48, 48];
        let mut checked = 0;
        for case in 0..3000 {
            let k = case % 3;
            let plane = rng.range_i32(3, 44) as f64;
            let (u, w) = ((k + 1) % 3, (k + 2) % 3);
            let mut v = [[0.0; 3]; 3];
            for q in &mut v {
                q[k] = plane;
                q[u] = rng.range_f64(1.0, 46.0);
                q[w] = rng.range_f64(1.0, 46.0);
            }
            let t = tri(v, 1);
            // The centroid's cell: its footprint meets the triangle's interior.
            let cen = [0, 1, 2].map(|m| (v[0][m] + v[1][m] + v[2][m]) / 3.0);
            let cell = cen.map(|x| floor_i64(x) as usize);
            if [u, w].iter().any(|&m| cen[m] == cell[m] as f64) {
                continue;
            }
            let g = voxelize(&[t], dims);
            for layer in [plane as usize - 1, plane as usize] {
                let mut p = cell;
                p[k] = layer;
                assert!(TriSat::new(&v).overlaps_voxel(p), "case {case}: {v:?} layer {layer}");
                assert_eq!(g.get(p), 1, "case {case}: {v:?} layer {layer}");
            }
            // Nothing beyond the two layers.
            g.for_each(|p, _| assert!(p[k] + 1 == plane as usize || p[k] == plane as usize, "{p:?}"));
            checked += 1;
        }
        assert!(checked > 2900, "{checked}");
    }

    /// A closed cube shell whose faces lie on voxel face planes, with each face fanned around a
    /// non-dyadic point: every face marks both layers (no gap), so the inside is filled exactly.
    #[test]
    fn closed_shell_on_face_planes_is_watertight() {
        let mut rng = Rng::new(0x7761_7465, 0, 0);
        let (lo, hi) = (4.0, 13.0);
        for _ in 0..200 {
            let mut tris = Vec::new();
            for k in 0..3 {
                let (u, w) = ((k + 1) % 3, (k + 2) % 3);
                for side in [lo, hi] {
                    let mut c = [0.0; 3];
                    c[k] = side;
                    c[u] = rng.range_f64(lo + 0.1, hi - 0.1);
                    c[w] = rng.range_f64(lo + 0.1, hi - 0.1);
                    let corner = |a: f64, b: f64| {
                        let mut q = [0.0; 3];
                        q[k] = side;
                        q[u] = a;
                        q[w] = b;
                        q
                    };
                    let ring = [corner(lo, lo), corner(hi, lo), corner(hi, hi), corner(lo, hi)];
                    for j in 0..4 {
                        tris.push(tri([c, ring[j], ring[(j + 1) % 4]], 2));
                    }
                }
            }
            let dims = [17, 17, 17];
            let g = voxelize(&tris, dims);
            let mut solid = RowBits::new(dims);
            g.for_each(|p, _| solid.set(p));
            // Faces at 4 and 13 mark layers 3, 4 and 12, 13: the shell is [3, 13]³ minus [5, 11]³.
            let n = |a: u64, b: u64| a * a * a - b * b * b;
            assert_eq!(solid.count_ones(), n(11, 7), "{tris:?}");
            let outside = fill_outside(&solid);
            let total = (dims[0] * dims[1] * dims[2]) as u64;
            assert_eq!(total - outside.count_ones() - solid.count_ones(), 7 * 7 * 7);
        }
    }

    /// A large triangle crossing a 64³ box: the bisection visits far fewer voxels than the box
    /// and still matches the reference.
    #[test]
    fn large_triangle_matches_reference() {
        let t = tri([[0.3, 1.7, 2.2], [61.9, 10.1, 30.0], [5.5, 60.25, 62.0]], 4);
        let v = check(&[t], [64, 64, 64]);
        let n = v.iter().filter(|&&m| m != 0).count();
        assert!(n > 2000 && n < 20_000, "{n}");
    }

    #[test]
    fn run_fill_equals_bitwise_reference() {
        let mut rng = Rng::new(0x72_756e, 0, 0);
        for _ in 0..2000 {
            let w = 1 + rng.below_u32(4) as usize;
            let density = rng.range_f64(0.2, 0.98);
            let f: Vec<u64> =
                (0..w).map(|_| (0..64).fold(0u64, |a, b| a | ((rng.chance(density) as u64) << b))).collect();
            let s: Vec<u64> =
                f.iter().map(|&x| x & rng.next_u64() & rng.next_u64() & rng.next_u64()).collect();
            let mut out = vec![0; w];
            run_fill(&f, &s, &mut out);
            let bit = |v: &[u64], i: usize| v[i / 64] >> (i % 64) & 1 != 0;
            let n = 64 * w;
            for i in 0..n {
                // In a run with a seed: walk both ways within f.
                let mut expect = false;
                if bit(&f, i) {
                    let mut j = i;
                    loop {
                        expect |= bit(&s, j);
                        if j == 0 || !bit(&f, j - 1) {
                            break;
                        }
                        j -= 1;
                    }
                    let mut j = i;
                    while j + 1 < n && bit(&f, j + 1) {
                        j += 1;
                        expect |= bit(&s, j);
                    }
                }
                assert_eq!(bit(&out, i), expect, "bit {i}");
            }
        }
    }

    fn rowbits(dims: [usize; 3], solid: &dyn Fn([usize; 3]) -> bool) -> RowBits {
        let mut r = RowBits::new(dims);
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    if solid([x, y, z]) {
                        r.set([x, y, z]);
                    }
                }
            }
        }
        r
    }

    fn check_fill(dims: [usize; 3], solid: &dyn Fn([usize; 3]) -> bool) -> Vec<bool> {
        let fast = fill_outside(&rowbits(dims, solid));
        let slow = fill_outside_brute_force(dims, solid);
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    assert_eq!(fast.get([x, y, z]), slow[x + dims[0] * (y + dims[1] * z)], "{x} {y} {z}");
                }
            }
        }
        slow
    }

    #[test]
    fn fill_on_closed_and_open_shells() {
        // A closed one-voxel-thick box shell [2, 9]³ in a 70 × 12 × 12 box (two words per row):
        // its inside (3..=8)³ is not reachable.
        let dims = [70, 12, 12];
        let shell =
            |p: [usize; 3]| (0..3).all(|k| (2..=9).contains(&p[k])) && (0..3).any(|k| p[k] == 2 || p[k] == 9);
        let out = check_fill(dims, &shell);
        let idx = |p: [usize; 3]| p[0] + 70 * (p[1] + 12 * p[2]);
        assert!(!out[idx([5, 5, 5])] && out[idx([1, 5, 5])] && out[idx([69, 11, 11])]);
        let inside = (3..=8).flat_map(|z| (3..=8).flat_map(move |y| (3..=8).map(move |x| [x, y, z])));
        assert!(inside.clone().all(|p| !out[idx(p)]));
        // The same shell with one voxel missing (an open shell): the inside is reachable.
        let open = |p: [usize; 3]| shell(p) && p != [9, 5, 5];
        let out = check_fill(dims, &open);
        assert!(inside.clone().all(|p| out[idx(p)]));
        // Removing an edge voxel of the shell opens no 6-connected path: still closed.
        let edge = |p: [usize; 3]| shell(p) && p != [9, 9, 5];
        let out = check_fill(dims, &edge);
        assert!(inside.clone().all(|p| !out[idx(p)]) && out[idx([9, 9, 5])]);
        // A shell spanning the word boundary at x = 64, and one touching the box boundary.
        let wide = |p: [usize; 3]| {
            (60..=68).contains(&p[0])
                && (1..=10).contains(&p[1])
                && (1..=10).contains(&p[2])
                && (p[0] == 60 || p[0] == 68 || p[1] == 1 || p[1] == 10 || p[2] == 1 || p[2] == 10)
        };
        let out = check_fill(dims, &wide);
        assert!(!out[idx([64, 5, 5])] && !out[idx([63, 5, 5])]);
        let touching = |p: [usize; 3]| p[0] == 0 || (p[0] == 3 && p[1] < 11);
        check_fill(dims, &touching);
    }

    #[test]
    fn fill_equals_brute_force_on_random_grids() {
        let mut rng = Rng::new(0x66_696c, 0, 0);
        for case in 0..60 {
            let dims = [
                1 + rng.below_u32(140) as usize,
                1 + rng.below_u32(9) as usize,
                1 + rng.below_u32(9) as usize,
            ];
            let density = [0.1, 0.3, 0.5, 0.7][case % 4];
            let seed = rng.next_u64();
            let solid = move |p: [usize; 3]| {
                let h = vx_core::rng64(seed, 0, 0, (p[0] + 1000 * (p[1] + 1000 * p[2])) as u64);
                (h % 1000) as f64 / 1000.0 < density
            };
            check_fill(dims, &solid);
        }
    }

    /// Extra seeds: the row-run fill equals the voxel BFS on random grids with random seeds
    /// (solid seeds seed nothing).
    #[test]
    fn seeded_fill_equals_brute_force() {
        let mut rng = Rng::new(0x7365_6564, 0, 0);
        for case in 0..80 {
            let dims = [
                1 + rng.below_u32(130) as usize,
                1 + rng.below_u32(9) as usize,
                1 + rng.below_u32(9) as usize,
            ];
            let density = [0.3, 0.5, 0.6, 0.7][case % 4];
            let seed = rng.next_u64();
            let solid = move |p: [usize; 3]| {
                let h = vx_core::rng64(seed, 0, 0, (p[0] + 1000 * (p[1] + 1000 * p[2])) as u64);
                (h % 1000) as f64 / 1000.0 < density
            };
            let seeds: Vec<[usize; 3]> = (0..rng.below_u32(4))
                .map(|_| [0, 1, 2].map(|k| rng.below_u32(dims[k] as u32) as usize))
                .collect();
            let mut bits = RowBits::new(dims);
            for z in 0..dims[2] {
                for y in 0..dims[1] {
                    for x in 0..dims[0] {
                        if solid([x, y, z]) {
                            bits.set([x, y, z]);
                        }
                    }
                }
            }
            let fast = fill_outside_seeded(&bits, &seeds);
            let slow = fill_outside_brute_force_seeded(dims, solid, &seeds);
            for z in 0..dims[2] {
                for y in 0..dims[1] {
                    for x in 0..dims[0] {
                        let i = x + dims[0] * (y + dims[1] * z);
                        assert_eq!(
                            fast.get([x, y, z]),
                            slow[i],
                            "case {case} {dims:?} {seeds:?} at {x} {y} {z}"
                        );
                    }
                }
            }
        }
    }

    /// Appends a closed axis-aligned box (12 triangles) of glTF material `m`.
    fn push_box(mesh: &mut TriangleMesh, lo: [f64; 3], hi: [f64; 3], m: u32) {
        let b = mesh.positions.len() as u32;
        for i in 0..8 {
            let pick = |k: usize| if i >> k & 1 == 1 { hi[k] } else { lo[k] };
            mesh.positions.push([pick(0), pick(1), pick(2)]);
        }
        for f in [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]] {
            for t in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
                mesh.triangles.push(crate::gltf::Triangle { v: t.map(|x| b + x), material: Some(m) });
            }
        }
    }

    /// The region test scene (metres, multiples of 1/8 so 40 · p is exact): box A crosses the
    /// region's +x side, box B is closed inside it, a tall tower lies outside it, and a slanted
    /// triangle above both crosses every side.
    fn region_scene() -> TriangleMesh {
        let mut m = TriangleMesh { positions: Vec::new(), triangles: Vec::new() };
        push_box(&mut m, [0.125, 0.125, 0.125], [0.625, 0.375, 0.375], 0);
        push_box(&mut m, [0.25, 0.5, 0.25], [0.375, 0.625, 0.375], 1);
        push_box(&mut m, [1.5, 0.0, 1.5], [1.625, 4.0, 1.625], 2);
        let b = m.positions.len() as u32;
        m.positions.extend([[0.0, 0.75, 0.0], [0.875, 1.0, 0.125], [0.125, 0.875, 0.875]]);
        m.triangles.push(crate::gltf::Triangle { v: [b, b + 1, b + 2], material: Some(3) });
        m
    }

    const REGION_MATS: [MaterialId; 4] = [5, 3, 7, 4];

    fn region_map(m: Option<u32>) -> Option<MaterialId> {
        m.and_then(|i| REGION_MATS.get(i as usize).copied())
    }

    /// The expected scene by brute force: every triangle in the region's coordinates
    /// `40 · p − shift` against every voxel of `1 ..= D − 2`, then the voxel BFS from the
    /// boundary and `seeds`. Returns (shell materials, outside flags).
    fn brute_scene(
        mesh: &TriangleMesh,
        shift: [f64; 3],
        dims: [usize; 3],
        seeds: &[[usize; 3]],
    ) -> (Vec<MaterialId>, Vec<bool>) {
        let tris: Vec<VoxTri> = mesh
            .triangles
            .iter()
            .map(|t| {
                let v = t.v.map(|i| [0, 1, 2].map(|k| mesh.positions[i as usize][k] * 40.0 - shift[k]));
                tri(v, region_map(t.material).unwrap())
            })
            .collect();
        let mut shell = voxelize_brute_force(&tris, dims);
        let idx = |p: [usize; 3]| p[0] + dims[0] * (p[1] + dims[1] * p[2]);
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let p = [x, y, z];
                    if (0..3).any(|k| p[k] == 0 || p[k] + 1 == dims[k]) {
                        shell[idx(p)] = 0;
                    }
                }
            }
        }
        let outside = fill_outside_brute_force_seeded(dims, |p| shell[idx(p)] != 0, seeds);
        (shell, outside)
    }

    fn assert_scene_equals(v: &VoxelScene, shell: &[MaterialId], outside: &[bool], interior: MaterialId) {
        let d = v.dims();
        let mut occupied = 0;
        for z in 0..d[2] {
            for y in 0..d[1] {
                for x in 0..d[0] {
                    let i = x + d[0] * (y + d[1] * z);
                    let want = if shell[i] != 0 {
                        shell[i]
                    } else if outside[i] {
                        0
                    } else {
                        interior
                    };
                    occupied += (want != 0) as u64;
                    assert_eq!(v.material(x as i64, y as i64, z as i64), want, "at {x} {y} {z}");
                }
            }
        }
        assert_eq!(v.occupied_voxels(), occupied);
        assert_eq!(v.shell_voxels(), shell.iter().filter(|&&m| m != 0).count() as u64);
    }

    /// The region rule (module documentation, "Regions"), hand-derived for `region_scene`:
    /// whole placement `q = 40 p + 2` (minimum 0 on every axis), anchor (0.25, 0.25) m in column
    /// 12, so columns 4 ..= 19 and `s'_x = s'_z = −2 + 3 = 1`; kept: box A but its +x face (at
    /// `q'_x = 24`, beyond column 16), box B and the slanted triangle (10 + 12 + 1 = 23), not the
    /// tower (x from 59 in `q'`); their y layers in `q` are 6 ..= 42, so
    /// `s'_y = −2 + 5 = 3` and `D'_y = 39` (the tower would make it 164). Then every voxel equals
    /// the brute-force reference: the clip keeps the pad layers empty (box A and the slanted
    /// triangle cross the sides), box A is cut open by the +x side (not filled), box B is filled.
    #[test]
    fn a_region_is_the_documented_window_of_the_whole_placement() {
        let mesh = region_scene();
        let region = ColumnRegion { anchor_m: [0.25, 0.0, 0.25], half: 8 };
        let (p, tris) = place_region(&mesh, region_map, [0.0; 3], region).unwrap();
        assert_eq!(p.shift, [1.0, 3.0, 1.0]);
        assert_eq!(p.domain, [18, 39, 18]);
        let r = p.region.unwrap();
        assert_eq!((r.anchor, r.lo, r.triangles, tris.len()), ([12, 12], [4, 6, 4], 23, 23));
        assert_eq!((r.full_shift, r.full_domain), ([-2.0; 3], [69, 164, 69]));
        assert!(tris.iter().all(|t| t.material != 7), "the tower is not kept");
        let options = BuildOptions { region: Some(region), ..BuildOptions::default() };
        let v = VoxelScene::build_with(&mesh, region_map, 9, options).unwrap();
        let (shell, outside) = brute_scene(&mesh, p.shift, p.domain, &[]);
        assert_scene_equals(&v, &shell, &outside, 9);
        // The cut: shell voxels on the last region layer, none on the pad layer.
        let d = p.domain;
        let on_layer = |x: usize| {
            (0..d[2])
                .flat_map(|z| (0..d[1]).map(move |y| (y, z)))
                .filter(|&(y, z)| shell[x + d[0] * (y + d[1] * z)] != 0)
                .count()
        };
        assert!(on_layer(d[0] - 2) > 0 && on_layer(d[0] - 1) == 0 && on_layer(0) == 0);
        // Box B's inside is filled; box A's inside (open at the side) is not.
        assert!(v.interior_voxels() > 0);
        assert_eq!(v.material(11, 10, 11), 0, "inside box A (q' = 12, 10, 12)");
        assert_eq!(v.material(12, 19, 12), 9, "inside box B (q' = 13, 20, 13)");
        // The same scene without a region keeps the whole placement and fills box A.
        let whole = VoxelScene::build_with(&mesh, region_map, 9, BuildOptions::default()).unwrap();
        assert_eq!((whole.placement().shift, whole.dims()), ([-2.0; 3], [69, 164, 69]));
        assert_eq!(whole.material(14, 14, 14), 9, "inside box A in the whole placement");
        // A region outside the scene has no triangle; a zero or huge half is refused.
        let far = ColumnRegion { anchor_m: [10.0, 0.0, 10.0], half: 8 };
        assert_eq!(place_region(&mesh, region_map, [0.0; 3], far).unwrap_err(), VoxError::NoTriangles);
        for half in [0, MAX_DOMAIN_EDGE / 2, i64::MAX] {
            let r = ColumnRegion { anchor_m: [0.25, 0.0, 0.25], half };
            assert!(
                matches!(place_region(&mesh, region_map, [0.0; 3], r), Err(VoxError::TooLarge(_))),
                "{half}"
            );
        }
    }

    /// The air seed joins box B's inside to the outside; seeds on the shell or outside
    /// `1 ..= D − 2` are refused.
    #[test]
    fn an_air_seed_empties_its_cavity() {
        let mesh = region_scene();
        // Box B's inside in the whole placement: q = 40 p + 2, so p = 0.3125 m is q = 14.5.
        let inside_b = [0.3125, 0.5625, 0.3125];
        let options = BuildOptions { air_seed_m: Some(inside_b), ..BuildOptions::default() };
        let v = VoxelScene::build_with(&mesh, region_map, 9, options).unwrap();
        assert_eq!(v.seed(), Some([14, 24, 14]));
        let (shell, outside) = brute_scene(&mesh, v.placement().shift, v.dims(), &[[14, 24, 14]]);
        assert_scene_equals(&v, &shell, &outside, 9);
        assert_eq!(v.material(14, 24, 14), 0);
        let plain = VoxelScene::build_with(&mesh, region_map, 9, BuildOptions::default()).unwrap();
        assert_eq!(plain.material(14, 24, 14), 9);
        assert!(plain.interior_voxels() > v.interior_voxels());
        // On box B's face (q = 12 marks layers 11 and 12), and outside the domain.
        for (m, want) in [([0.25, 0.5625, 0.3125], [12, 24, 14]), ([-1.0, 0.5, 0.5], [-38, 22, 22])] {
            let options = BuildOptions { air_seed_m: Some(m), ..BuildOptions::default() };
            assert_eq!(
                VoxelScene::build_with(&mesh, region_map, 9, options).unwrap_err(),
                VoxError::BadSeed(want)
            );
        }
    }

    /// The interior rule: most shell voxels next to a cavity wins, ties go to the smaller id.
    #[test]
    fn the_interior_comes_from_the_shell_around_the_cavities() {
        let mut mesh = TriangleMesh { positions: Vec::new(), triangles: Vec::new() };
        // Two equal closed boxes 1 m apart (an exact 40-voxel translation): a tie, 3 < 7.
        push_box(&mut mesh, [0.125, 0.125, 0.125], [0.5, 0.5, 0.5], 2);
        push_box(&mut mesh, [1.125, 0.125, 0.125], [1.5, 0.5, 0.5], 1);
        let options = BuildOptions { interior_from_shell: true, ..BuildOptions::default() };
        let v = VoxelScene::build_with(&mesh, region_map, 9, options).unwrap();
        assert_eq!(v.interior_votes().len(), 2);
        assert_eq!(v.interior_votes()[0].1, v.interior_votes()[1].1);
        assert_eq!((v.interior_votes()[0].0, v.interior()), (3, 3));
        // A larger box of the larger id wins.
        push_box(&mut mesh, [2.125, 0.125, 0.125], [2.75, 0.75, 0.75], 0);
        let v = VoxelScene::build_with(&mesh, region_map, 9, options).unwrap();
        assert_eq!(v.interior(), 5);
        // Votes count shell voxels with at least one cavity neighbour, by brute force.
        let (shell, outside) = brute_scene(&mesh, v.placement().shift, v.dims(), &[]);
        let d = v.dims();
        let idx = |p: [usize; 3]| p[0] + d[0] * (p[1] + d[1] * p[2]);
        let mut votes = std::collections::BTreeMap::new();
        for z in 1..d[2] - 1 {
            for y in 1..d[1] - 1 {
                for x in 1..d[0] - 1 {
                    let p = [x, y, z];
                    if shell[idx(p)] == 0 {
                        continue;
                    }
                    let n = [
                        [x - 1, y, z],
                        [x + 1, y, z],
                        [x, y - 1, z],
                        [x, y + 1, z],
                        [x, y, z - 1],
                        [x, y, z + 1],
                    ];
                    if n.iter().any(|&q| shell[idx(q)] == 0 && !outside[idx(q)]) {
                        *votes.entry(shell[idx(p)]).or_insert(0u64) += 1;
                    }
                }
            }
        }
        assert_eq!(v.interior_votes(), votes.into_iter().collect::<Vec<_>>().as_slice());
        assert_scene_equals(&v, &shell, &outside, 5);
        // Without cavities the caller's material stays.
        let mut open = TriangleMesh { positions: Vec::new(), triangles: Vec::new() };
        push_box(&mut open, [0.125, 0.125, 0.125], [0.5, 0.5, 0.5], 0);
        open.triangles.truncate(10);
        let v = VoxelScene::build_with(&open, region_map, 9, options).unwrap();
        assert_eq!((v.interior(), v.interior_voxels(), v.interior_votes().len()), (9, 0, 0));
    }

    /// A closed cube mesh at an arbitrary offset is filled with the interior material inside,
    /// keeps its shell materials, and its column tops are right; an open cube is not filled.
    #[test]
    fn scene_build_fills_closed_meshes() {
        use crate::gltf::{Triangle, TriangleMesh};
        let cube = |open: bool| {
            let s = 0.375; // 15 voxels; dyadic coordinates, so the placement is exact
            let o = [1.03125, -2.0, 0.375];
            let positions: Vec<[f64; 3]> = (0..8)
                .map(|i| {
                    [
                        o[0] + s * (i & 1) as f64,
                        o[1] + s * ((i >> 1) & 1) as f64,
                        o[2] + s * ((i >> 2) & 1) as f64,
                    ]
                })
                .collect();
            let q = |a, b, c, d, m| {
                [Triangle { v: [a, b, c], material: m }, Triangle { v: [a, c, d], material: m }]
            };
            let mut triangles = Vec::new();
            for f in [
                q(0, 4, 6, 2, Some(0)),
                q(1, 3, 7, 5, Some(0)),
                q(0, 2, 3, 1, Some(1)),
                q(4, 5, 7, 6, Some(0)),
                q(0, 1, 5, 4, Some(1)),
            ] {
                triangles.extend(f);
            }
            if !open {
                triangles.extend(q(2, 6, 7, 3, Some(1)));
            }
            TriangleMesh { positions, triangles }
        };
        let map = |m: Option<u32>| m.map(|m| [7 as MaterialId, 4][m as usize]);
        let closed = VoxelScene::build(&cube(false), map, 12).unwrap();
        let p = closed.placement();
        // x: 40 · 1.03125 = 41.25, F = 41, shift 39: faces at x = 2.25 and 17.25 (inside voxel
        // layers 2 and 17); domain 17 + 2 = 19. y: 40 · −2 = −80, shift −82: faces at y = 2 and
        // 17 (voxel faces: layers 1, 2 and 16, 17 are shell). z: 15, shift 13: faces at 2 and 17.
        assert_eq!(p.shift, [39.0, -82.0, 13.0]);
        assert_eq!(p.domain, [19, 19, 19]);
        let d = p.domain;
        let mut interior = 0;
        for z in 0..d[2] as i64 {
            for y in 0..d[1] as i64 {
                for x in 0..d[0] as i64 {
                    let m = closed.material(x, y, z);
                    if m == 12 {
                        interior += 1;
                        assert!((3..=16).contains(&x) && (3..=15).contains(&y) && (3..=15).contains(&z));
                    }
                }
            }
        }
        assert_eq!(interior, closed.interior_voxels());
        // Voxels inside the cube touching no face: x 3..=16, y 3..=15, z 3..=15.
        assert_eq!(interior, 14 * 13 * 13);
        assert_eq!(closed.material(10, 10, 10), 12);
        assert_eq!(closed.material(2, 10, 10), 7, "x = 2.25 face: material 0 -> 7");
        assert_eq!(closed.material(10, 1, 10), 4, "the y = 2 face marks layer 1 too");
        assert_eq!(closed.material(10, 2, 10), 4, "y = 2 face (bottom): material 1 -> 4");
        assert_eq!(closed.material(0, 0, 0), 0);
        assert_eq!(closed.material(-1, 5, 5), 0);
        assert_eq!(closed.column_top(10, 10), Some(17));
        assert_eq!(closed.column_top(0, 10), None);
        let open = VoxelScene::build(&cube(true), map, 12).unwrap();
        assert_eq!(open.interior_voxels(), 0);
        assert_eq!(open.material(10, 10, 10), 0);
        // Unmapped material and no triangles are errors.
        let e = VoxelScene::build(&cube(false), |m| (m == Some(0)).then_some(1), 12).unwrap_err();
        assert_eq!(e, VoxError::UnmappedMaterial(Some(1)));
        assert_eq!(VoxelScene::build(&TriangleMesh::default(), map, 12).unwrap_err(), VoxError::NoTriangles);
    }

    fn mesh(positions: Vec<[f64; 3]>, faces: &[[u32; 3]]) -> TriangleMesh {
        let triangles = faces.iter().map(|&v| crate::gltf::Triangle { v, material: Some(0) }).collect();
        TriangleMesh { positions, triangles }
    }

    /// Review of record 0011, R4: a domain within [`MAX_DOMAIN_EDGE`] per axis whose bit grids
    /// or column tops do not fit the budget is refused with a typed error before anything that
    /// depends on the domain is allocated (before the budget, the 4 TB bit-grid allocation
    /// aborted the process).
    #[test]
    fn build_refuses_domains_over_the_budget_before_allocating() {
        let one = |_: Option<u32>| Some(1);
        // 800 m on every axis: 32,004 voxels per axis; two bit grids of 4.1 TB.
        let cube = mesh(vec![[0.0; 3], [800.0, 0.0, 0.0], [0.0, 800.0, 800.0]], &[[0, 1, 2]]);
        assert_eq!(place(&cube, one).unwrap().0.domain, [32004; 3]);
        let need = build_bytes([32004; 3], 1);
        assert!(need > 8_000_000_000_000, "{need}");
        let e = VoxelScene::build(&cube, one, 1).unwrap_err();
        assert_eq!(
            e,
            VoxError::OverBudget { domain: [32004; 3], needs_at_least: need, budget: MAX_BUILD_BYTES }
        );
        // A flat 800 m square: 32,004 × 4 × 32,004 voxels; column tops of 4.1 GB and bit grids of
        // 1.0 GB.
        let flat = mesh(vec![[0.0; 3], [800.0, 0.0, 0.0], [0.0, 0.0, 800.0]], &[[0, 1, 2]]);
        let need = build_bytes([32004, 4, 32004], 1);
        assert!(need > 5_000_000_000, "{need}");
        assert!(matches!(
            LitFixture::from_mesh(&flat, &[("m", 1)], 1),
            Err(crate::lit::LitError::Vox(VoxError::OverBudget { domain: [32004, 4, 32004], .. }))
        ));
        // Monotone in every input; saturates instead of overflowing.
        assert_eq!(build_bytes([usize::MAX; 3], usize::MAX), u64::MAX);
        let base = build_bytes([100, 50, 70], 1000);
        for d in [[101, 50, 70], [100, 51, 70], [100, 50, 71]] {
            assert!(build_bytes(d, 1000) >= base);
        }
        assert_eq!(build_bytes([100, 50, 70], 1001), base + core::mem::size_of::<VoxTri>() as u64);
    }

    /// The touched bricks count against the budget: a budget of exactly [`build_bytes`] plus the
    /// scene's touched bricks builds the same scene as [`VoxelScene::build`]; one byte less
    /// stops voxelising with the typed error; less than [`build_bytes`] is refused at once.
    #[test]
    fn the_brick_budget_is_exact() {
        let budget = |budget: u64| BuildOptions { budget, ..BuildOptions::default() };
        let mut rng = Rng::new(0x6275_6467, 0, 0);
        let one = |_: Option<u32>| Some(3);
        for case in 0..20 {
            let positions: Vec<[f64; 3]> =
                (0..12).map(|_| [0, 1, 2].map(|_| rng.range_f64(-0.5, 1.5 + case as f64 * 0.05))).collect();
            let faces: Vec<[u32; 3]> = (0..4).map(|t| [3 * t, 3 * t + 1, 3 * t + 2]).collect();
            let m = mesh(positions, &faces);
            let full = VoxelScene::build(&m, one, 7).unwrap();
            let dims = full.dims();
            let fixed = build_bytes(dims, 4);
            let touched = full.shell_bricks() as u64;
            assert!(touched > 1, "case {case}");
            let exact = fixed + touched * BYTES_PER_TOUCHED_BRICK;
            let ok = VoxelScene::build_with(&m, one, 7, budget(exact)).unwrap();
            assert_eq!(
                (ok.shell_voxels(), ok.occupied_voxels()),
                (full.shell_voxels(), full.occupied_voxels())
            );
            for z in 0..dims[2] as i64 {
                for y in 0..dims[1] as i64 {
                    for x in 0..dims[0] as i64 {
                        assert_eq!(ok.material(x, y, z), full.material(x, y, z));
                    }
                }
            }
            let e = VoxelScene::build_with(&m, one, 7, budget(exact - 1)).unwrap_err();
            assert_eq!(e, VoxError::OverBudget { domain: dims, needs_at_least: exact, budget: exact - 1 });
            let e = VoxelScene::build_with(&m, one, 7, budget(fixed - 1)).unwrap_err();
            assert_eq!(e, VoxError::OverBudget { domain: dims, needs_at_least: fixed, budget: fixed - 1 });
            // With room for no brick at all, the first shell voxel stops it.
            let e = VoxelScene::build_with(&m, one, 7, budget(fixed)).unwrap_err();
            let needs_at_least = fixed + BYTES_PER_TOUCHED_BRICK;
            assert_eq!(e, VoxError::OverBudget { domain: dims, needs_at_least, budget: fixed });
            assert!(voxelize_within(&place(&m, one).unwrap().1, dims, touched as usize - 1).is_none());
        }
    }

    /// [`build_bytes`] and [`BYTES_PER_TOUCHED_BRICK`] cover the allocations that outlive the
    /// build, at their actual capacities (the formulas match the structures).
    #[test]
    fn build_bytes_covers_the_retained_allocations() {
        let mut rng = Rng::new(0x6279_7465, 0, 0);
        for _ in 0..20 {
            let positions: Vec<[f64; 3]> =
                (0..30).map(|_| [0, 1, 2].map(|_| rng.range_f64(-1.0, 3.0))).collect();
            let faces: Vec<[u32; 3]> = (0..10).map(|t| [3 * t, 3 * t + 1, 3 * t + 2]).collect();
            let s = VoxelScene::build(&mesh(positions, &faces), |_| Some(2), 5).unwrap();
            let [nx, ny, nz] = s.dims();
            let (w, rows) = (nx.div_ceil(64), ny * nz);
            let nb = nx.div_ceil(8) * ny.div_ceil(8) * nz.div_ceil(8);
            assert_eq!(s.outside.words.capacity(), w * rows, "a bit grid (the shell's is the same size)");
            assert_eq!(s.top.capacity(), nx * nz);
            assert_eq!(s.surface.slot.capacity(), nb);
            let bricks = s.surface.bricks.len();
            assert!(8 * s.surface.bricks.capacity() <= 16 * bricks + 32);
            let retained = 2 * 8 * s.outside.words.capacity()
                + 4 * s.top.capacity()
                + 4 * s.surface.slot.capacity()
                + 8 * s.surface.bricks.capacity()
                + core::mem::size_of::<[MaterialId; 512]>() * bricks;
            let bound = build_bytes(s.dims(), 10) + bricks as u64 * BYTES_PER_TOUCHED_BRICK;
            assert!(retained as u64 <= bound, "{retained} > {bound}");
        }
    }

    /// The placement offset: ½ voxel moves a cube whose faces lie on voxel faces (2 layers each
    /// at offset 0) into voxel middles (1 layer each), shifts its domain by nothing or one voxel,
    /// and keeps the interior closed; 0 is [`place`]; other offsets are refused.
    #[test]
    fn half_voxel_offset_moves_face_planes_into_voxels() {
        let s = 0.25; // 10 voxels; dyadic, so the placement is exact
        let positions: Vec<[f64; 3]> = (0..8)
            .map(|i| [s * (i & 1) as f64, s * ((i >> 1) & 1) as f64, 1.0 + s * ((i >> 2) & 1) as f64])
            .collect();
        let quad = |a, b, c, d| [[a, b, c], [a, c, d]];
        let faces: Vec<[u32; 3]> = [
            quad(0, 4, 6, 2),
            quad(1, 3, 7, 5),
            quad(0, 2, 3, 1),
            quad(4, 5, 7, 6),
            quad(0, 1, 5, 4),
            quad(2, 6, 7, 3),
        ]
        .concat();
        let cube = mesh(positions, &faces);
        let one = |_: Option<u32>| Some(2);
        assert_eq!(place(&cube, one).unwrap(), place_offset(&cube, one, [0.0; 3]).unwrap());
        let at0 = VoxelScene::build(&cube, one, 9).unwrap();
        // Faces at q = 2 and 12: layers 1, 2 and 11, 12 are shell; domain 14.
        assert_eq!(at0.dims(), [14; 3]);
        assert_eq!(at0.shell_voxels(), 12 * 12 * 12 - 8 * 8 * 8);
        assert_eq!(at0.interior_voxels(), 8 * 8 * 8);
        let half = BuildOptions { offset: [0.5; 3], ..BuildOptions::default() };
        let at5 = VoxelScene::build_with(&cube, one, 9, half).unwrap();
        // Faces at q = 2.5 and 12.5: layers 2 and 12 only; domain ⌊12.5⌋ + 2 = 14.
        assert_eq!(at5.placement().shift, at0.placement().shift.map(|x| x - 0.5));
        assert_eq!(at5.dims(), [14; 3]);
        assert_eq!(at5.shell_voxels(), 11 * 11 * 11 - 9 * 9 * 9);
        assert_eq!(at5.interior_voxels(), 9 * 9 * 9);
        assert_eq!(at5.material(2, 7, 7), 2);
        assert_eq!(at5.material(1, 7, 7), 0);
        assert_eq!(at5.material(7, 7, 7), 9);
        // Per axis: only x moves.
        let x_only = BuildOptions { offset: [0.5, 0.0, 0.0], ..BuildOptions::default() };
        let atx = VoxelScene::build_with(&cube, one, 9, x_only).unwrap();
        assert_eq!(atx.shell_voxels(), 11 * 12 * 12 - 9 * 8 * 8);
        for bad in [0.25, 1.0, -0.5, f64::NAN] {
            let r = std::panic::catch_unwind(|| place_offset(&cube, one, [0.0, bad, 0.0]));
            assert!(r.is_err(), "{bad}");
        }
    }

    /// The pinned W-LIT scenes (record 0011, Table 1 and `fixture_stats`' shell bricks) build
    /// within a quarter of the budget.
    #[test]
    fn the_w_lit_scenes_fit_the_budget() {
        for (dims, triangles, bricks, want) in [
            ([1710, 551, 2859], 28_218, 155_597, 915_840_077),
            ([3475, 444, 974], 1_537_926, 88_888, 630_964_336),
            ([2066, 684, 271], 270_045, 23_467, 152_878_084),
        ] {
            let total = build_bytes(dims, triangles) + bricks * BYTES_PER_TOUCHED_BRICK;
            assert_eq!(total, want, "{dims:?}");
            assert!(total < MAX_BUILD_BYTES / 4);
        }
    }
}
