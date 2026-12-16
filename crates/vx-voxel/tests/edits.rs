//! ADR 0020 §7: shapes, validation limits, AABBs, clipping, work estimate, touched chunks, filters
//! and the per-chunk primitive, each against the independent code of `tests/common`.

#![allow(clippy::needless_range_loop)]

mod common;

use common::{DenseRef, OpGen, chunk_morton, ref_aabb, ref_inside, terrain};
use vx_core::{I64Vec3, IVec3, Rng};
use vx_voxel::{
    ChunkKey, EditOp, EditOpError, Extent, MatFilter, MatSet, Shape, ShapeError, VoxelWorld,
    apply_op_to_chunk, ceil_div, floor_div,
};

const R_MAX: i64 = 1 << 28;
const SPAN_MAX: i64 = 1 << 28;
const BOX_MAX: i32 = 1 << 20;

fn v(x: i64, y: i64, z: i64) -> I64Vec3 {
    I64Vec3::new(x, y, z)
}

/// Checks `contains` against the reference membership (inside the reference AABB) at `p`.
fn same_membership(s: &Shape, p: IVec3) -> bool {
    let (lo, hi) = ref_aabb(s);
    let a = p.to_array();
    let in_box = (0..3).all(|i| lo[i] <= a[i] as i64 && a[i] as i64 <= hi[i]);
    let want = in_box && ref_inside(s, a);
    assert_eq!(s.contains(p), want, "{s:?} at {p:?}");
    want
}

#[test]
fn sphere_radius_limits_with_membership_at_the_limit() {
    assert_eq!(Shape::sphere(v(0, 0, 0), -1), Err(ShapeError::NegativeRadius));
    assert_eq!(Shape::sphere(v(0, 0, 0), R_MAX + 1), Err(ShapeError::RadiusTooLarge));
    assert!(Shape::sphere(v(0, 0, 0), 0).is_ok());
    let s = Shape::sphere(v(0, 0, 0), R_MAX).unwrap();
    // q = 256p + 128: |q| ≤ 2²⁸ ⇔ −2²⁰ ≤ p ≤ 2²⁰ − 1 on an axis.
    let b = s.aabb();
    assert_eq!((b.lo.x, b.hi.x), (-BOX_MAX, BOX_MAX - 1));
    for axis in 0..3 {
        let e = |k: i32| {
            let mut a = [0; 3];
            a[axis] = k;
            IVec3::from(a)
        };
        assert!(same_membership(&s, e(BOX_MAX - 1)));
        assert!(!same_membership(&s, e(BOX_MAX)));
        assert!(same_membership(&s, e(-BOX_MAX)));
        assert!(!same_membership(&s, e(-BOX_MAX - 1)));
    }
    // Diagonal points around the boundary (3(256p + 128)² vs 2⁵⁶): p = 605,395 is the last inside.
    let mut inside = 0;
    for p in 605_390..605_400 {
        inside += same_membership(&s, IVec3::splat(p)) as i32;
        same_membership(&s, IVec3::splat(-p - 1));
        same_membership(&s, IVec3::new(p, -p, p));
    }
    assert!(inside > 0 && inside < 10);
    // Off-grid centre with the largest radius at a far position: still exact.
    let s = Shape::sphere(v(1_000_000 * 256 + 77, -3, 1 << 30), R_MAX).unwrap();
    let b = s.aabb();
    for p in [b.lo, b.hi, b.lo - IVec3::ONE, b.hi + IVec3::ONE, (b.lo + b.hi) / 2] {
        same_membership(&s, p);
        same_membership(&s, IVec3::new(p.x, (b.lo.y + b.hi.y) / 2, (b.lo.z + b.hi.z) / 2));
    }
}

#[test]
fn capsule_span_limits_with_membership_at_the_limit() {
    for axis in 0..3 {
        for sign in [1i64, -1] {
            let mut d = [0i64; 3];
            d[axis] = sign * SPAN_MAX;
            assert!(Shape::capsule(v(0, 0, 0), I64Vec3::from(d), 0).is_ok());
            d[axis] = sign * (SPAN_MAX + 1);
            assert_eq!(
                Shape::capsule(v(0, 0, 0), I64Vec3::from(d), 0),
                Err(ShapeError::CapsuleTooLong { axis })
            );
        }
    }
    assert_eq!(Shape::capsule(v(0, 0, 0), v(1, 1, 1), -1), Err(ShapeError::NegativeRadius));
    assert_eq!(Shape::capsule(v(0, 0, 0), v(1, 1, 1), R_MAX + 1), Err(ShapeError::RadiusTooLarge));
    // Every limit at once: span 2²⁸ on all three axes and r = 2²⁸ — |u_i| reaches 2²⁹ + 256 at
    // the AABB corners, the largest the i128 bound of §7 allows.
    let c = Shape::capsule(v(0, 0, 0), v(SPAN_MAX, -SPAN_MAX, SPAN_MAX), R_MAX).unwrap();
    let b = c.aabb();
    assert_eq!((b.lo.x, b.hi.x), (-BOX_MAX, 2 * BOX_MAX - 1));
    assert_eq!((b.lo.y, b.hi.y), (-2 * BOX_MAX, BOX_MAX - 1));
    let corners = [b.lo, b.hi, IVec3::new(b.lo.x, b.hi.y, b.lo.z), IVec3::new(b.hi.x, b.lo.y, b.hi.z)];
    for p in corners {
        same_membership(&c, p);
    }
    // Along the axis: the far cap ends where |q − b| = 2²⁸.
    let c = Shape::capsule(v(0, 0, 0), v(SPAN_MAX, 0, 0), R_MAX).unwrap();
    assert!(same_membership(&c, IVec3::new(2 * BOX_MAX - 1, 0, 0)));
    assert!(!same_membership(&c, IVec3::new(2 * BOX_MAX, 0, 0)));
    assert!(same_membership(&c, IVec3::new(BOX_MAX / 2, BOX_MAX - 1, 0)));
    assert!(!same_membership(&c, IVec3::new(BOX_MAX / 2, BOX_MAX, 0)));
    // A sweep of points across the cylinder/cap boundaries.
    let mut rng = Rng::new(0xCA95, 0, 0);
    for _ in 0..2000 {
        let p = IVec3::new(
            rng.range_i32(b.lo.x - 2, b.hi.x + 3),
            rng.range_i32(b.lo.y - 2, b.hi.y + 3),
            rng.range_i32(-3, 4),
        );
        same_membership(&c, p);
    }
}

#[test]
fn box_size_limits_with_membership_at_the_limit() {
    for axis in 0..3 {
        let mut hi = [1; 3];
        hi[axis] = BOX_MAX;
        let b = Shape::voxel_box(IVec3::ZERO, IVec3::from(hi)).unwrap();
        let mut p = [0; 3];
        p[axis] = BOX_MAX - 1;
        assert!(same_membership(&b, IVec3::from(p)));
        p[axis] = BOX_MAX;
        assert!(!same_membership(&b, IVec3::from(p)));
        p[axis] = -1;
        assert!(!same_membership(&b, IVec3::from(p)));
        hi[axis] = BOX_MAX + 1;
        assert_eq!(Shape::voxel_box(IVec3::ZERO, IVec3::from(hi)), Err(ShapeError::BoxTooLarge { axis }));
        hi[axis] = 0;
        assert_eq!(Shape::voxel_box(IVec3::ZERO, IVec3::from(hi)), Err(ShapeError::EmptyBox { axis }));
        hi[axis] = -5;
        assert_eq!(Shape::voxel_box(IVec3::ZERO, IVec3::from(hi)), Err(ShapeError::EmptyBox { axis }));
    }
    // At the ends of i32.
    let b = Shape::voxel_box(IVec3::splat(i32::MIN), IVec3::splat(i32::MIN + BOX_MAX)).unwrap();
    assert!(same_membership(&b, IVec3::splat(i32::MIN)));
    let b = Shape::voxel_box(IVec3::splat(i32::MAX - BOX_MAX), IVec3::splat(i32::MAX)).unwrap();
    assert!(same_membership(&b, IVec3::splat(i32::MAX - 1)));
    assert!(!same_membership(&b, IVec3::splat(i32::MAX)));
}

#[test]
fn aabb_must_fit_in_i32() {
    let max = i32::MAX as i64;
    let min = i32::MIN as i64;
    // r = 0 centred on voxel (MAX, 0, 0) (Q8 centre 256p + 128): AABB [MAX, MAX] fits, and that
    // voxel is inside.
    let s = Shape::sphere(v(256 * max + 128, 128, 128), 0).unwrap();
    assert_eq!((s.aabb().lo.x, s.aabb().hi.x), (i32::MAX, i32::MAX));
    assert!(same_membership(&s, IVec3::new(i32::MAX, 0, 0)));
    // One voxel further: out of range.
    assert_eq!(Shape::sphere(v(256 * max + 128 + 256, 0, 0), 0), Err(ShapeError::AabbOutOfRange));
    // Growing the radius by one Q8 unit past the edge: hi = floor((c + 1 − 128) / 256) = MAX
    // still; by 256 it becomes MAX + 1.
    assert!(Shape::sphere(v(256 * max + 128, 0, 0), 255).is_ok());
    assert_eq!(Shape::sphere(v(256 * max + 128, 0, 0), 256), Err(ShapeError::AabbOutOfRange));
    // The negative end.
    let s = Shape::sphere(v(128, 256 * min + 128, 128), 0).unwrap();
    assert_eq!((s.aabb().lo.y, s.aabb().hi.y), (i32::MIN, i32::MIN));
    assert!(same_membership(&s, IVec3::new(0, i32::MIN, 0)));
    assert_eq!(Shape::sphere(v(0, 256 * min + 128 - 256, 0), 0), Err(ShapeError::AabbOutOfRange));
    assert_eq!(Shape::sphere(v(0, 0, 256 * min + 128), 256), Err(ShapeError::AabbOutOfRange));
    // Capsules: through either endpoint.
    let a = v(256 * max + 128, 0, 0);
    assert!(Shape::capsule(a, a - v(SPAN_MAX, 0, 0), 0).is_ok());
    assert_eq!(Shape::capsule(a - v(SPAN_MAX, 0, 0), a, 256), Err(ShapeError::AabbOutOfRange));
    assert_eq!(
        Shape::capsule(v(0, 0, 0), v(0, 0, 256 * min - 256), 0),
        Err(ShapeError::CapsuleTooLong { axis: 2 })
    );
    // Centres far beyond i32 voxels are rejected, not wrapped.
    assert_eq!(Shape::sphere(v(i64::MAX, 0, 0), 5), Err(ShapeError::AabbOutOfRange));
    assert_eq!(Shape::sphere(v(i64::MIN, 0, 0), R_MAX), Err(ShapeError::AabbOutOfRange));
}

#[test]
fn ceil_and_floor_div_on_negatives_and_extremes() {
    let cases_ceil = [
        (-257, -1),
        (-256, -1),
        (-255, 0),
        (-1, 0),
        (0, 0),
        (1, 1),
        (255, 1),
        (256, 1),
        (257, 2),
        (i64::MIN, i64::MIN / 256),
        (i64::MIN + 1, i64::MIN / 256 + 1),
        (i64::MAX, i64::MAX / 256 + 1),
    ];
    for (a, want) in cases_ceil {
        assert_eq!(ceil_div(a, 256), want, "ceil_div({a}, 256)");
    }
    let cases_floor = [
        (-257, -2),
        (-256, -1),
        (-255, -1),
        (-1, -1),
        (0, 0),
        (255, 0),
        (256, 1),
        (i64::MIN, i64::MIN / 256),
        (i64::MIN + 1, i64::MIN / 256),
        (i64::MAX, i64::MAX / 256),
    ];
    for (a, want) in cases_floor {
        assert_eq!(floor_div(a, 256), want, "floor_div({a}, 256)");
    }
    // Against the definition: ceil = the smallest k with k·b ≥ a; floor = the largest with k·b ≤ a.
    for a in -2000i64..2000 {
        for b in [1i64, 2, 3, 7, 256] {
            let c = ceil_div(a, b);
            assert!(c * b >= a && (c - 1) * b < a);
            let f = floor_div(a, b);
            assert!(f * b <= a && (f + 1) * b > a);
        }
    }
    assert!(std::panic::catch_unwind(|| ceil_div(1, 0)).is_err());
    assert!(std::panic::catch_unwind(|| floor_div(1, -1)).is_err());
}

/// The unclipped AABB equals the §7 formulas, and every voxel outside it is outside the shape
/// (checked by brute force over a margin around it).
#[test]
fn aabb_formula_and_coverage_by_brute_force() {
    let g = OpGen { vmin: [-40, -40, -40], vmax: [40, 40, 40] };
    let mut rng = Rng::new(0xAABB, 0, 0);
    for _ in 0..400 {
        let s = g.shape(&mut rng);
        let (lo, hi) = ref_aabb(&s);
        let b = s.aabb();
        if lo.iter().zip(&hi).any(|(l, h)| l > h) {
            assert!(b.is_empty(), "{s:?}");
        } else {
            assert_eq!([b.lo.x as i64, b.lo.y as i64, b.lo.z as i64], lo, "{s:?}");
            assert_eq!([b.hi.x as i64, b.hi.y as i64, b.hi.z as i64], hi, "{s:?}");
        }
        // Brute force over the AABB plus a margin of 2 (capped to keep the test cheap).
        let size: i64 = (0..3).map(|a| (hi[a] - lo[a] + 5).max(0)).product();
        if size > 300_000 {
            continue;
        }
        for z in lo[2] - 2..=hi[2] + 2 {
            for y in lo[1] - 2..=hi[1] + 2 {
                for x in lo[0] - 2..=hi[0] + 2 {
                    let p = [x as i32, y as i32, z as i32];
                    let inside_box = (0..3).all(|a| lo[a] <= p[a] as i64 && p[a] as i64 <= hi[a]);
                    if !inside_box {
                        assert!(!ref_inside(&s, p), "{s:?}: member {p:?} outside its AABB");
                    }
                    assert_eq!(s.contains(IVec3::from(p)), inside_box && ref_inside(&s, p), "{s:?} {p:?}");
                }
            }
        }
    }
}

/// Clipping, touched chunks (Morton order) and the work estimate against brute force.
#[test]
fn clipping_touched_chunks_and_work_estimate() {
    let mut rng = Rng::new(0x70C4, 0, 0);
    for case in 0..60 {
        let min = IVec3::new(rng.range_i32(-3, 2), rng.range_i32(-3, 2), rng.range_i32(-3, 2));
        let size = [1 + rng.below_u32(3), 1 + rng.below_u32(2), 1 + rng.below_u32(3)];
        let e = Extent::from_chunks(min, size).unwrap();
        let g = OpGen::for_extent(&e);
        for _ in 0..40 {
            let op = g.op(&mut rng);
            let (lo, hi) = ref_aabb(op.shape());
            let emin = e.min_voxel().to_array();
            let emax = e.max_voxel().to_array();
            let clo = [0, 1, 2].map(|a| lo[a].max(emin[a] as i64));
            let chi = [0, 1, 2].map(|a| hi[a].min(emax[a] as i64));
            let empty = (0..3).any(|a| clo[a] > chi[a]);
            match op.clipped_aabb(&e) {
                None => assert!(empty, "case {case}: {op:?}"),
                Some(b) => {
                    assert!(!empty);
                    assert_eq!(b.lo.to_array().map(|x| x as i64), clo);
                    assert_eq!(b.hi.to_array().map(|x| x as i64), chi);
                }
            }
            // Brute force: every brick / chunk of the extent that intersects the clipped box.
            let mut bricks = 0u64;
            let mut chunks: Vec<ChunkKey> = Vec::new();
            if !empty {
                let bmin = e.min_voxel() / 8;
                let bmax = (e.max_voxel() + IVec3::ONE) / 8;
                for bz in bmin.z..bmax.z {
                    for by in bmin.y..bmax.y {
                        for bx in bmin.x..bmax.x {
                            let blo = [bx, by, bz].map(|c| c as i64 * 8);
                            if (0..3).all(|a| blo[a] <= chi[a] && blo[a] + 7 >= clo[a]) {
                                bricks += 1;
                                let ck = ChunkKey::lod0(bx.div_euclid(8), by.div_euclid(8), bz.div_euclid(8));
                                if !chunks.contains(&ck) {
                                    chunks.push(ck);
                                }
                            }
                        }
                    }
                }
            }
            chunks.sort_by_key(chunk_morton);
            assert_eq!(op.work_estimate(&e), bricks, "case {case}: {op:?}");
            assert_eq!(op.touched_chunks(&e), chunks, "case {case}: {op:?}");
        }
    }
}

#[test]
fn matset_and_matfilter() {
    let s = MatSet::new([9, 3, 3, 0, 7, 9]);
    assert_eq!(s.as_slice(), &[0, 3, 7, 9]);
    assert!(s.contains(0) && s.contains(7) && !s.contains(8));
    assert_eq!(MatFilter::default(), MatFilter::Any);
    for m in 0..20u16 {
        assert!(MatFilter::Any.passes(m));
        assert_eq!(MatFilter::Only(s.clone()).passes(m), [0, 3, 7, 9].contains(&m));
        assert_eq!(MatFilter::Except(s.clone()).passes(m), ![0, 3, 7, 9].contains(&m));
    }
    let b = Shape::voxel_box(IVec3::ZERO, IVec3::ONE).unwrap();
    assert_eq!(EditOp::fill(b, 0, MatFilter::Any), Err(EditOpError::FillMaterialZero));
}

/// Carve and Fill semantics on single voxels of every start material class.
#[test]
fn carve_and_fill_semantics() {
    let e = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
    // Voxels (x, 0, 0) for x = 0..4 hold materials 0, 3, 5, 7.
    let src = |p: IVec3| if p.y == 0 && p.z == 0 && p.x < 4 { [0, 3, 5, 7][p.x as usize] } else { 0 };
    let row = Shape::voxel_box(IVec3::ZERO, IVec3::new(4, 1, 1)).unwrap();
    let read = |w: &VoxelWorld| -> Vec<u16> {
        (0..4).map(|x| vx_voxel::VoxelQuery::material(w, IVec3::new(x, 0, 0))).collect()
    };
    let cases: Vec<(EditOp, [u16; 4])> = vec![
        (EditOp::carve(row, MatFilter::Any), [0, 0, 0, 0]),
        (EditOp::carve(row, MatFilter::Only(MatSet::new([3, 7]))), [0, 0, 5, 0]),
        (EditOp::carve(row, MatFilter::Except(MatSet::new([3]))), [0, 3, 0, 0]),
        (EditOp::carve(row, MatFilter::Only(MatSet::new([0]))), [0, 3, 5, 7]),
        (EditOp::fill(row, 9, MatFilter::Any).unwrap(), [9, 9, 9, 9]),
        (EditOp::fill(row, 9, MatFilter::Only(MatSet::new([0]))).unwrap(), [9, 3, 5, 7]),
        (EditOp::fill(row, 9, MatFilter::Except(MatSet::new([0, 5]))).unwrap(), [0, 9, 5, 9]),
        (EditOp::fill(row, 5, MatFilter::Only(MatSet::new([5]))).unwrap(), [0, 3, 5, 7]),
    ];
    for (op, want) in cases {
        let mut w = VoxelWorld::build(e, &src).unwrap();
        w.apply(1, std::slice::from_ref(&op));
        assert_eq!(read(&w), want, "{op:?}");
    }
}

/// The per-chunk primitive on a scratch equals the reference for single ops, and evaluates
/// membership only inside the clipped AABB (also when the op straddles the extent).
#[test]
fn per_chunk_primitive_matches_reference() {
    let e = Extent::from_chunks(IVec3::new(-1, -1, 0), [2, 2, 1]).unwrap();
    let content = |p: [i32; 3]| terrain([p[0] + 3, p[1] + 20, p[2]]);
    let world = VoxelWorld::build(e, &|p: IVec3| content(p.to_array())).unwrap();
    let g = OpGen::for_extent(&e);
    let mut rng = Rng::new(0x9C, 0, 0);
    for case in 0..150 {
        let op = g.op(&mut rng);
        let mut reference = DenseRef::new(&e, &content);
        reference.apply_op(&op);
        let clipped = op.clipped_aabb(&e);
        for ck in op.touched_chunks(&e) {
            let mut sc = world.chunk_scratch(ck);
            apply_op_to_chunk(&op, &e, &mut sc);
            let cmin = ck.min_voxel();
            let b = clipped.unwrap();
            let lo = b.lo.max(cmin);
            let hi = b.hi.min(cmin + IVec3::splat(63));
            let vol = ((hi - lo + IVec3::ONE).x as u64)
                * ((hi - lo + IVec3::ONE).y as u64)
                * ((hi - lo + IVec3::ONE).z as u64);
            assert!(
                sc.voxels_tested() <= vol,
                "case {case}: tested {} > clipped volume {vol}",
                sc.voxels_tested()
            );
            for z in 0..64usize {
                for y in 0..64usize {
                    for x in (0..64usize).step_by(1 + (case % 3)) {
                        let p = cmin + IVec3::new(x as i32, y as i32, z as i32);
                        assert_eq!(
                            sc.material([x, y, z]),
                            reference.get(p.to_array()),
                            "case {case} {op:?} at {p:?}"
                        );
                    }
                }
            }
        }
        // A scratch of a chunk outside the extent is never changed.
        let outside = ChunkKey::lod0(5, 5, 5);
        let mut sc = vx_voxel::ChunkScratch::uniform(outside, 4);
        apply_op_to_chunk(&EditOp::carve(*op.shape(), MatFilter::Any), &e, &mut sc);
        assert_eq!(sc.voxels_tested(), 0);
        assert_eq!(sc.material([1, 2, 3]), 4);
    }
}
