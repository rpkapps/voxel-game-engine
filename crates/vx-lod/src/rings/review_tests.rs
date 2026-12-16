//! Independent-review tests for the rings (AGENTS.md rule 8). They were written by the reviewer,
//! not the implementer, to break the ring code at places the original tests did not reach: the
//! private slab difference on boxes of unequal size, asymmetric floor boundaries of the
//! hysteresis rule, an exact formula for delta sizes, parent-before-child ordering at a real
//! preset's size with the largest accepted hysteresis, the ADR 0020 walk at every LOD of a
//! 16-level set, the `MAX_RING_RADIUS` guard's edge, and the documented panics.

use super::*;
use crate::policy::{LodPolicyError, WindowShape};
use crate::presets::{PROVISIONAL_LOW, PROVISIONAL_TIER_PRESETS};
use std::collections::BTreeSet;
use vx_core::Rng;

type Set = BTreeSet<(i32, i32, i32)>;

fn set_of(b: &ChunkBox) -> Set {
    b.iter().map(|c| (c.x, c.y, c.z)).collect()
}

/// `v + d` per axis, saturating at the `i32` extremes.
fn step(v: IVec3, d: IVec3) -> IVec3 {
    IVec3::new(v.x.saturating_add(d.x), v.y.saturating_add(d.y), v.z.saturating_add(d.z))
}

fn random_offset(rng: &mut Rng, s: i32) -> IVec3 {
    IVec3::new(rng.range_i32(-s, s + 1), rng.range_i32(-s, s + 1), rng.range_i32(-s, s + 1))
}

/// A random box: per axis a min in `lo..hi` and `max − min` in `0..=4` (1 to 5 chunks), or −1
/// (an empty axis) one time in ten.
fn random_box(rng: &mut Rng, lo: i32, hi: i32) -> ChunkBox {
    let mut min = IVec3::ZERO;
    let mut max = IVec3::ZERO;
    for a in 0..3 {
        min[a] = rng.range_i32(lo, hi);
        let len = if rng.below_u32(10) == 0 { -1 } else { rng.range_i32(0, 5) };
        max[a] = min[a] + len;
    }
    ChunkBox::new(min, max)
}

/// `box_difference` against a naive set difference on boxes of arbitrary (unequal) sizes,
/// including empty boxes and nested boxes: the chunks are exactly `b \ a`, the slabs are
/// disjoint and non-empty, at most 6 in general and at most 3 for boxes of equal extents.
#[test]
fn box_difference_matches_naive_on_arbitrary_boxes() {
    let mut rng = Rng::new(0x5e1f, 0, 0);
    for i in 0..20_000 {
        let b = random_box(&mut rng, -4, 4);
        let a = if i % 3 == 0 {
            // Same extents as b, shifted: the ring case.
            let d = IVec3::new(rng.range_i32(-5, 6), rng.range_i32(-5, 6), rng.range_i32(-5, 6));
            ChunkBox::new(b.min + d, b.max + d)
        } else {
            random_box(&mut rng, -4, 4)
        };
        let diff = box_difference(b, a);
        let expected: Set = set_of(&b).difference(&set_of(&a)).copied().collect();
        let mut got = Set::new();
        for s in &diff {
            assert!(!s.is_empty(), "empty slab for b={b:?} a={a:?}");
            for c in s.iter() {
                assert!(got.insert((c.x, c.y, c.z)), "overlapping slabs for b={b:?} a={a:?}");
            }
        }
        assert_eq!(got, expected, "b={b:?} a={a:?}");
        assert!(diff.len() <= 6);
        if i % 3 == 0 {
            assert!(diff.len() <= 3, "equal extents give at most 3 slabs: {diff:?}");
        }
    }
}

/// `ChunkBox::contains_box` and `ChunkBox::intersects` against brute force (empty boxes too).
#[test]
fn contains_box_and_intersects_match_brute_force() {
    let mut rng = Rng::new(0xb0c5, 0, 0);
    for _ in 0..20_000 {
        let a = random_box(&mut rng, -3, 3);
        let b = random_box(&mut rng, -3, 3);
        let (sa, sb) = (set_of(&a), set_of(&b));
        assert_eq!(a.contains_box(&b), sb.is_subset(&sa), "a={a:?} b={b:?}");
        assert_eq!(a.intersects(&b), !sa.is_disjoint(&sb), "a={a:?} b={b:?}");
        assert_eq!(a.count(), sa.len() as u64);
        let p = IVec3::new(rng.range_i32(-4, 9), rng.range_i32(-4, 9), rng.range_i32(-4, 9));
        assert_eq!(a.contains(p), sa.contains(&(p.x, p.y, p.z)), "a={a:?} p={p}");
    }
}

/// The hysteresis rule at its exact voxel boundaries, on every axis, in both directions. Floor
/// division makes the boundaries asymmetric: from centre 0, voxel `64(h + 1) − 1` is chunk h (no
/// move) and `64(h + 1)` is chunk h + 1 (move); voxel `−64h` is chunk −h (no move) and
/// `−64h − 1` is chunk −h − 1 (move). The same at LOD 1 with 128-voxel chunks.
#[test]
fn hysteresis_boundaries_are_exact_floor_boundaries() {
    for h in [0u32, 1, 2, 5, 23] {
        let g = RingGeometry::from_parts_unchecked(h + 3, h);
        let hi = i32::try_from(h).unwrap();
        for lod in [0u8, 1] {
            let side = 64i32 << lod;
            for axis in 0..3 {
                let at = |v: i32| {
                    let mut p = IVec3::ZERO;
                    p[axis] = v;
                    p
                };
                // (view voxel on the axis, expected centre coordinate on the axis after one update)
                for (v, expected) in [
                    (side * (hi + 1) - 1, 0),
                    (side * (hi + 1), hi + 1),
                    (-side * hi, 0),
                    (-side * hi - 1, -hi - 1),
                ] {
                    let mut rings = ClipmapRings::with_geometry(g, 2, IVec3::ZERO).unwrap();
                    let u = rings.update(at(v));
                    assert_eq!(rings.centre(lod)[axis], expected, "h={h} lod={lod} axis={axis} v={v}");
                    assert_eq!(rings.centre(lod), at(expected));
                    let moved = u.levels().iter().any(|l| l.lod() == lod);
                    assert_eq!(moved, expected != 0, "h={h} lod={lod} axis={axis} v={v}");
                }
            }
        }
    }
}

/// For two cubes of side n whose centres differ by Δ, the overlap holds
/// `Π_a max(0, n − |Δ_a|)` chunks, so a moved level enters and leaves exactly
/// `n³ − Π_a max(0, n − |Δ_a|)` chunks each (equal counts: the rings have equal size). Checked on
/// every preset along random paths, plus: a second update with the same view moves nothing.
#[test]
fn delta_sizes_follow_the_overlap_formula_and_updates_are_idempotent() {
    let mut rng = Rng::new(0xd17a, 0, 0);
    let steps = if cfg!(debug_assertions) { 300 } else { 3000 };
    for preset in PROVISIONAL_TIER_PRESETS {
        let reach = preset.policy.validate().unwrap().reach_chunks();
        for h in [0, 1, reach + 1] {
            let policy = LodPolicy { hysteresis_chunks: h, ..preset.policy };
            let mut rings = ClipmapRings::new(&policy, preset.levels, IVec3::new(-3, 9, -27)).unwrap();
            let n = u64::from(rings.geometry().side_chunks());
            let mut view = IVec3::new(-3, 9, -27);
            for _ in 0..steps {
                let scale = match rng.below_u32(4) {
                    0 => 64,
                    1 => 64 * 8,
                    2 => 64 * i32::try_from(rings.radius()).unwrap() * 2,
                    _ => 1 << 26,
                };
                view = step(view, random_offset(&mut rng, scale));
                let before: Vec<IVec3> = (0..preset.levels).map(|k| rings.centre(k)).collect();
                let u = rings.update(view);
                for l in u.levels() {
                    let d = l.new_centre() - l.old_centre();
                    assert_eq!(before[usize::from(l.lod())], l.old_centre());
                    let overlap =
                        (0..3).fold(1u64, |acc, a| acc * n.saturating_sub(u64::from(d[a].unsigned_abs())));
                    let expected = n * n * n - overlap;
                    assert_eq!(l.entering_count(), expected, "preset {} h={h} d={d}", preset.name);
                    assert_eq!(l.leaving_count(), expected);
                    assert!(expected > 0);
                }
                assert!(rings.update(view).is_empty(), "a repeated view must not move anything");
            }
        }
    }
}

/// Parent-before-child at a real preset's size with the largest accepted hysteresis
/// (LOW: D = 22, h = D + 1 = 23, R = 46 = 2h, 7 levels), checked by ring containment instead of
/// resident sets so that whole rings can be replaced:
/// - `requests()` is coarse to fine; each requested chunk is new to its ring and its parent lies
///   in the new ring k + 1 (which is resident or requested earlier in the same update);
/// - `releases()` is fine to coarse; each released chunk leaves its ring and none of its 8
///   children lies in the new ring k − 1 (children in the old ring were released earlier);
/// - the number of requests and releases per level equals the delta counts.
#[test]
fn parent_before_child_at_preset_scale_with_largest_accepted_hysteresis() {
    let reach = PROVISIONAL_LOW.policy.validate().unwrap().reach_chunks();
    let policy = LodPolicy { hysteresis_chunks: reach + 1, ..PROVISIONAL_LOW.policy };
    let levels = PROVISIONAL_LOW.levels;
    let mut rings = ClipmapRings::new(&policy, levels, IVec3::new(100, -100, 7)).unwrap();
    assert_eq!(rings.radius(), 2 * (reach + 1));
    let mut rng = Rng::new(0x9a2e, 0, 0);
    let steps = if cfg!(debug_assertions) { 8 } else { 40 };
    let mut view = IVec3::new(100, -100, 7);
    let mut total_requests = 0u64;
    for i in 0..steps {
        let scale = match i % 4 {
            0 => 64 * 3,
            1 => 64 * 64,
            2 => 64 * 64 * 16,
            _ => 1 << 28,
        };
        view = step(view, random_offset(&mut rng, scale));
        let old: Vec<ChunkBox> = (0..levels).map(|k| rings.ring(k)).collect();
        let u = rings.update(view);
        let new: Vec<ChunkBox> = (0..levels).map(|k| rings.ring(k)).collect();
        let mut per_level = vec![0u64; usize::from(levels)];
        let mut last_lod = u8::MAX;
        for c in u.requests() {
            assert!(c.lod <= last_lod, "requests must go coarse to fine");
            last_lod = c.lod;
            let k = usize::from(c.lod);
            let p = c.pos();
            assert!(!old[k].contains(p) && new[k].contains(p), "{c:?} is not entering");
            if k + 1 < usize::from(levels) {
                let parent = IVec3::new(p.x >> 1, p.y >> 1, p.z >> 1);
                assert!(new[k + 1].contains(parent), "{c:?} requested without its parent");
            }
            per_level[k] += 1;
        }
        let mut last_lod = 0u8;
        let mut per_level_out = vec![0u64; usize::from(levels)];
        for c in u.releases() {
            assert!(c.lod >= last_lod, "releases must go fine to coarse");
            last_lod = c.lod;
            let k = usize::from(c.lod);
            let p = c.pos();
            assert!(old[k].contains(p) && !new[k].contains(p), "{c:?} is not leaving");
            if k > 0 {
                for d in 0..8 {
                    let child =
                        IVec3::new(2 * p.x + (d & 1), 2 * p.y + ((d >> 1) & 1), 2 * p.z + ((d >> 2) & 1));
                    assert!(!new[k - 1].contains(child), "{c:?} released while child {child} stays");
                }
            }
            per_level_out[k] += 1;
        }
        for l in u.levels() {
            assert_eq!(per_level[usize::from(l.lod())], l.entering_count());
            assert_eq!(per_level_out[usize::from(l.lod())], l.leaving_count());
        }
        total_requests += per_level.iter().sum::<u64>();
        assert!(rings.rings_nest());
    }
    assert!(total_requests > 1_000_000, "the walk must exercise large deltas: {total_requests}");
}

/// ADR 0020 Verification's nesting walk at every LOD k of a 16-level ring set (the original test
/// runs k = 0, 1, 2 only): with h = D + 1 the rings nest; with h = D + 2, run without
/// validation, `c_k − 2c_{k+1}` reaches −2h or 2h + 1 and ring k is not covered by ring k + 1.
#[test]
fn adr_walk_at_every_lod_of_sixteen_levels() {
    for preset in PROVISIONAL_TIER_PRESETS {
        let reach = preset.policy.validate().unwrap().reach_chunks();
        for (h, nests) in [(reach + 1, true), (reach + 2, false)] {
            let policy = LodPolicy { hysteresis_chunks: h, ..preset.policy };
            assert_eq!(policy.validate().is_ok(), nests);
            let g = policy.ring_geometry_without_nesting_check().unwrap();
            let hi = i64::from(h);
            for k in 0..15u8 {
                for (second, expected) in [(2, -2 * hi), (4 * hi + 3, 2 * hi + 1)] {
                    let mut rings = ClipmapRings::with_geometry(g, 16, IVec3::ZERO).unwrap();
                    let at = |chunk: i64| {
                        IVec3::new(0, i32::try_from(chunk * (64i64 << k)).expect("walk fits in i32"), 0)
                    };
                    rings.update(at(2 * hi + 2));
                    rings.update(at(second));
                    let diff = i64::from(rings.centre(k).y) - 2 * i64::from(rings.centre(k + 1).y);
                    assert_eq!(diff, expected, "preset {} k={k} h={h}", preset.name);
                    assert_eq!(rings.ring_nests_in_parent(k), nests, "preset {} k={k} h={h}", preset.name);
                    assert_eq!(rings.rings_nest(), nests);
                }
            }
        }
    }
}

/// The `MAX_RING_RADIUS` guard at its edge: q = 1, vfov = 0.5 makes `D = ceil(res_y / 16)`, so
/// `res_y = 16·(2^20 − 1)` gives D = 2^20 − 1. With h = 0, R = 2^20 is accepted; with h = 1,
/// R = 2^20 + 1 is rejected. At R = 2^20 and 16 levels, views at the `i32` extremes build rings
/// and deltas without overflow, and the counts are exact.
#[test]
fn ring_radius_guard_edge_has_no_overflow() {
    let base = LodPolicy {
        internal_res: (1, 16 * ((1 << 20) - 1)),
        vfov: 0.5,
        q: 1.0,
        window_shape: WindowShape::Full,
        hysteresis_chunks: 0,
    };
    let g = base.validate().unwrap();
    assert_eq!(g.reach_chunks(), (1 << 20) - 1);
    assert_eq!(g.radius_chunks(), MAX_RING_RADIUS);
    assert_eq!(LodPolicy { hysteresis_chunks: 1, ..base }.validate(), Err(LodPolicyError::RingTooLarge));
    // One more row: D = 2^20, R = 2^20 + 1 with h = 0.
    let over = LodPolicy { internal_res: (1, 16 * ((1 << 20) - 1) + 1), ..base };
    assert_eq!(over.validate(), Err(LodPolicyError::RingTooLarge));

    let side = u128::from(2 * MAX_RING_RADIUS + 1);
    let mut rings = ClipmapRings::new(&base, 16, IVec3::splat(i32::MIN)).unwrap();
    for view in [IVec3::splat(i32::MAX), IVec3::new(i32::MIN, i32::MAX, 0), IVec3::splat(i32::MIN)] {
        let u = rings.update(view);
        for k in 0..16 {
            assert_eq!(u128::from(rings.ring(k).count()), side * side * side);
        }
        for l in u.levels() {
            let d = l.new_centre() - l.old_centre();
            let overlap =
                (0..3).fold(1u128, |acc, a| acc * side.saturating_sub(u128::from(d[a].unsigned_abs())));
            assert_eq!(u128::from(l.entering_count()), side * side * side - overlap);
            assert_eq!(u128::from(l.leaving_count()), side * side * side - overlap);
        }
        assert!(rings.rings_nest());
        assert_eq!(rings.finest_lod_containing(view), Some(0));
    }
}

/// With nesting, a point in ring k is in ring k + 1, so `finest_lod_containing(p) = j` implies
/// every coarser ring contains p as well (checked on random paths for every preset).
#[test]
fn containment_is_monotone_in_lod() {
    let mut rng = Rng::new(0x3070, 0, 0);
    for preset in PROVISIONAL_TIER_PRESETS {
        let reach = preset.policy.validate().unwrap().reach_chunks();
        let policy = LodPolicy { hysteresis_chunks: reach + 1, ..preset.policy };
        let mut rings = ClipmapRings::new(&policy, preset.levels, IVec3::ZERO).unwrap();
        let span = (64i64 << preset.levels) * i64::from(rings.radius());
        let mut view = IVec3::ZERO;
        let s = i32::try_from(span).unwrap();
        for _ in 0..200 {
            view = step(view, random_offset(&mut rng, s));
            rings.update(view);
            for _ in 0..50 {
                let p = step(view, random_offset(&mut rng, s));
                let inside: Vec<bool> =
                    (0..preset.levels).map(|k| rings.contains(k, view_chunk(p, k))).collect();
                if let Some(j) = rings.finest_lod_containing(p) {
                    assert!(inside[usize::from(j)..].iter().all(|&b| b), "{inside:?}");
                    assert!(inside[..usize::from(j)].iter().all(|&b| !b));
                } else {
                    assert!(inside.iter().all(|&b| !b));
                }
            }
        }
    }
}

/// Toroidal slots against a naive `((c mod n) + n) mod n` in `i64`, for ring sides from 3 to
/// `2·MAX_RING_RADIUS + 1` and chunk coordinates over the whole `i32` range.
#[test]
fn slot_matches_naive_modulo() {
    let mut rng = Rng::new(0x5107, 1, 0);
    for (reach, h) in [(0u32, 0u32), (1, 0), (22, 1), (43, 44), (86, 87), ((1 << 20) - 1, 0)] {
        let rings = ClipmapRings::with_geometry(RingGeometry::from_parts_unchecked(reach, h), 1, IVec3::ZERO)
            .unwrap();
        let n = i64::from(rings.geometry().side_chunks());
        for i in 0..20_000 {
            let c = if i < 8 {
                IVec3::new(i32::MIN, i32::MAX, -i)
            } else {
                IVec3::new(rng.next_u32() as i32, rng.next_u32() as i32, rng.range_i32(-1000, 1000))
            };
            let s = rings.slot(c);
            for a in 0..3 {
                let naive = ((i64::from(c[a]) % n) + n) % n;
                assert_eq!(i64::from(s[a]), naive, "c={c} n={n}");
            }
        }
    }
}

#[test]
#[should_panic(expected = "lod 16")]
fn view_chunk_panics_above_lod_15() {
    let _ = view_chunk(IVec3::ZERO, 16);
}

#[test]
#[should_panic]
fn ring_panics_for_a_missing_level() {
    let rings = ClipmapRings::new(&PROVISIONAL_LOW.policy, 3, IVec3::ZERO).unwrap();
    let _ = rings.ring(3);
}
