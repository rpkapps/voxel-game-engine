//! Ring tests: ADR 0020 Verification's `vx-lod` items for rings (extents, the nesting check on the
//! named walk, coverage, toroidal addressing, O(Δ) deltas against a naive difference,
//! hysteresis) plus parent-before-child ordering and extreme coordinates.

use super::*;
use crate::policy::{LodPolicyError, VOXEL_M, WindowShape};
use crate::presets::PROVISIONAL_TIER_PRESETS;
use std::collections::{BTreeMap, BTreeSet};
use vx_core::Rng;

type Set = BTreeSet<(i32, i32, i32)>;

fn t(c: IVec3) -> (i32, i32, i32) {
    (c.x, c.y, c.z)
}

fn box_set(b: &ChunkBox) -> Set {
    b.iter().map(t).collect()
}

fn small(reach: u32, h: u32, levels: u8, view: IVec3) -> ClipmapRings {
    ClipmapRings::with_geometry(RingGeometry::from_parts_unchecked(reach, h), levels, view).unwrap()
}

/// LOD-k chunk edge in LOD-0 voxels.
fn chunk_vox(k: u8) -> i64 {
    64i64 << k
}

fn clamp_i32(v: i64) -> i32 {
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// A random view path mixing one-voxel jitter, chunk-scale steps, ring-scale jumps, teleports
/// anywhere in `i32` (negative coordinates and the extremes included).
fn random_path(rng: &mut Rng, len: usize, ring_scale_vox: i64) -> Vec<IVec3> {
    let mut p = IVec3::new(rng.range_i32(-5000, 5000), rng.range_i32(-500, 500), rng.range_i32(-5000, 5000));
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let kind = rng.below_u32(100);
        let step = |rng: &mut Rng, s: i64| rng.range_i64(-s, s + 1);
        p = match kind {
            0..40 => IVec3::new(
                clamp_i32(i64::from(p.x) + step(rng, 3)),
                clamp_i32(i64::from(p.y) + step(rng, 3)),
                clamp_i32(i64::from(p.z) + step(rng, 3)),
            ),
            40..70 => IVec3::new(
                clamp_i32(i64::from(p.x) + step(rng, 300)),
                clamp_i32(i64::from(p.y) + step(rng, 300)),
                clamp_i32(i64::from(p.z) + step(rng, 300)),
            ),
            70..93 => IVec3::new(
                clamp_i32(i64::from(p.x) + step(rng, ring_scale_vox)),
                clamp_i32(i64::from(p.y) + step(rng, ring_scale_vox)),
                clamp_i32(i64::from(p.z) + step(rng, ring_scale_vox)),
            ),
            93..97 => IVec3::new(rng.next_u32() as i32, rng.next_u32() as i32, rng.next_u32() as i32),
            _ => {
                let pick = |rng: &mut Rng| {
                    *rng.choose(&[i32::MIN, i32::MIN + 1, -1, 0, i32::MAX - 1, i32::MAX]).unwrap()
                };
                IVec3::new(pick(rng), pick(rng), pick(rng))
            }
        };
        out.push(p);
    }
    out
}

fn policy_with_h(policy: &LodPolicy, h: u32) -> LodPolicy {
    LodPolicy { hysteresis_chunks: h, ..*policy }
}

/// Brute-force nesting of ring `k` in ring `k + 1`: every chunk's parent (`c >> 1`) is in ring
/// k + 1.
fn brute_nests(rings: &ClipmapRings, k: u8) -> bool {
    rings.ring(k).iter().all(|c| rings.contains(k + 1, IVec3::new(c.x >> 1, c.y >> 1, c.z >> 1)))
}

#[test]
fn chunk_box_basics() {
    let b = ChunkBox::new(IVec3::new(-1, 0, 5), IVec3::new(0, 1, 5));
    let order: Vec<IVec3> = b.iter().collect();
    assert_eq!(
        order,
        vec![IVec3::new(-1, 0, 5), IVec3::new(0, 0, 5), IVec3::new(-1, 1, 5), IVec3::new(0, 1, 5)]
    );
    assert_eq!(b.count(), 4);
    assert!(b.contains(IVec3::new(0, 1, 5)) && !b.contains(IVec3::new(1, 1, 5)));
    let empty = ChunkBox::new(IVec3::ONE, IVec3::ZERO);
    assert!(empty.is_empty() && empty.count() == 0 && empty.iter().next().is_none());
    assert!(b.contains_box(&empty) && !b.intersects(&empty));
    let cube = ChunkBox::cube(IVec3::new(i32::MIN + 5, 0, i32::MAX - 5), 5);
    assert_eq!(cube.min, IVec3::new(i32::MIN, -5, i32::MAX - 10));
    assert_eq!(cube.max, IVec3::new(i32::MIN + 10, 5, i32::MAX));
    assert_eq!(cube.count(), 11 * 11 * 11);
    assert_eq!(cube.iter().count(), 11 * 11 * 11);
    // A box ending at i32::MAX iterates without overflow.
    let edge = ChunkBox::new(IVec3::splat(i32::MAX - 1), IVec3::splat(i32::MAX));
    assert_eq!(edge.iter().count(), 8);
}

#[test]
fn view_chunk_is_floor_division() {
    let cases = [(0, 0, 0), (63, 0, 0), (64, 0, 1), (-1, 0, -1), (-64, 0, -1), (-65, 0, -2), (-1, 1, -1)];
    for (v, lod, c) in cases {
        assert_eq!(view_chunk(IVec3::new(v, 0, 0), lod), IVec3::new(c, 0, 0), "v={v} lod={lod}");
    }
    assert_eq!(view_chunk(IVec3::new(-128, 127, 128), 1), IVec3::new(-1, 0, 1));
    assert_eq!(view_chunk(IVec3::splat(i32::MIN), 0), IVec3::splat(-(1 << 25)));
    assert_eq!(view_chunk(IVec3::splat(i32::MAX), 15), IVec3::splat((1 << 10) - 1));
    assert_eq!(view_chunk(IVec3::splat(i32::MIN), 15), IVec3::splat(-(1 << 10)));
    // A parent is the child's chunk shifted by one: view_chunk(v, k + 1) = view_chunk(v, k) >> 1.
    let mut rng = Rng::new(1, 0, 0);
    for _ in 0..10_000 {
        let v = IVec3::new(rng.next_u32() as i32, rng.next_u32() as i32, rng.next_u32() as i32);
        for k in 0..15u8 {
            let c = view_chunk(v, k);
            assert_eq!(view_chunk(v, k + 1), IVec3::new(c.x >> 1, c.y >> 1, c.z >> 1));
        }
    }
}

#[test]
fn ring_extents_and_initial_centres() {
    for preset in PROVISIONAL_TIER_PRESETS {
        let view = IVec3::new(-1, 7, 123_456);
        let rings = ClipmapRings::new(&preset.policy, preset.levels, view).unwrap();
        let g = preset.policy.validate().unwrap();
        let r = g.radius_chunks();
        assert_eq!(rings.radius(), r);
        assert_eq!(rings.levels(), preset.levels);
        for k in 0..preset.levels {
            let c = view_chunk(view, k);
            assert_eq!(rings.centre(k), c);
            let ring = rings.ring(k);
            assert_eq!(ring.min, c - IVec3::splat(r as i32));
            assert_eq!(ring.max, c + IVec3::splat(r as i32));
            assert_eq!(ring.count(), u64::from(2 * r + 1).pow(3));
            assert!(rings.contains(k, ring.min) && rings.contains(k, ring.max));
            assert!(!rings.contains(k, ring.max + IVec3::X) && !rings.contains(k, ring.min - IVec3::Z));
        }
        assert!(rings.rings_nest());
    }
}

#[test]
fn invalid_levels_and_annular_rejected() {
    let p = PROVISIONAL_TIER_PRESETS[1].policy;
    assert_eq!(ClipmapRings::new(&p, 0, IVec3::ZERO), Err(LodPolicyError::InvalidLevels { levels: 0 }));
    assert_eq!(ClipmapRings::new(&p, 17, IVec3::ZERO), Err(LodPolicyError::InvalidLevels { levels: 17 }));
    assert!(ClipmapRings::new(&p, 16, IVec3::ZERO).is_ok());
    let annular = LodPolicy { window_shape: WindowShape::Annular, ..p };
    assert_eq!(ClipmapRings::new(&annular, 4, IVec3::ZERO), Err(LodPolicyError::AnnularNotSupported));
}

/// The centre moves iff the Chebyshev distance to the view's chunk exceeds h, and then to the
/// view's chunk.
#[test]
fn hysteresis_rule() {
    let mut rings = small(3, 2, 1, IVec3::ZERO);
    let at = |x: i32, y: i32, z: i32| IVec3::new(x * 64, y * 64, z * 64);
    for (view, expected_centre) in [
        (at(1, 0, 0), IVec3::ZERO),
        (at(2, 0, 0), IVec3::ZERO),
        (at(2, -2, 2), IVec3::ZERO), // Chebyshev 2, not Manhattan 6.
        (at(3, 0, 0), IVec3::new(3, 0, 0)),
        (at(1, 0, 0), IVec3::new(3, 0, 0)),
        (at(0, 0, 0), IVec3::ZERO),
        (at(0, 0, -3), IVec3::new(0, 0, -3)),
    ] {
        let u = rings.update(view);
        assert_eq!(rings.centre(0), expected_centre, "view {view}");
        assert_eq!(u.is_empty(), u.levels().iter().all(|l| l.old_centre() == l.new_centre()));
    }
    // Positions inside the same chunk never move anything.
    let mut rings = small(3, 0, 2, IVec3::ZERO);
    assert!(rings.update(IVec3::new(63, 63, 63)).is_empty());
    assert!(!rings.update(IVec3::new(64, 0, 0)).is_empty());
}

#[test]
fn centres_update_coarse_to_fine() {
    let preset = PROVISIONAL_TIER_PRESETS[0];
    let mut rings = ClipmapRings::new(&preset.policy, preset.levels, IVec3::ZERO).unwrap();
    let u = rings.update(IVec3::new(1 << 30, -(1 << 29), 12_345_678));
    let lods: Vec<u8> = u.levels().iter().map(LevelDelta::lod).collect();
    assert_eq!(lods, (0..preset.levels).rev().collect::<Vec<_>>());
    for l in u.levels() {
        assert_eq!(l.new_centre(), rings.centre(l.lod()));
        assert_eq!(l.old_centre(), view_chunk(IVec3::ZERO, l.lod()));
    }
}

/// ADR 0020 Verification, `vx-lod` nesting check, exactly as written: validation accepts
/// h = D + 1 (R = 2h) and rejects h = D + 2 (R = 2h − 1); the centre update, run with each h
/// without validation, on the walk that starts with the view and every centre at chunk 0, moves
/// the view to LOD-k chunk 2h + 2 and then to chunk 2 or to chunk 4h + 3
/// (c_k − 2c_{k+1} = −2h or 2h + 1), nests with the accepted h and not with the rejected one.
#[test]
fn adr_walk_nests_only_with_accepted_hysteresis() {
    for preset in PROVISIONAL_TIER_PRESETS {
        let reach = preset.policy.validate().unwrap().reach_chunks();
        let (accepted, rejected) = (reach + 1, reach + 2);
        let pol = |h| policy_with_h(&preset.policy, h);
        let ok = pol(accepted).validate().unwrap();
        assert_eq!(ok.radius_chunks(), 2 * accepted);
        assert_eq!(
            pol(rejected).validate(),
            Err(LodPolicyError::HysteresisBreaksNesting { hysteresis: rejected, max: accepted })
        );
        assert!(ClipmapRings::new(&pol(rejected), 5, IVec3::ZERO).is_err());
        for k in 0..3u8 {
            for (h, nests) in [(accepted, true), (rejected, false)] {
                // The unvalidated run: every check except nesting.
                let g = pol(h).ring_geometry_without_nesting_check().unwrap();
                assert_eq!(g.radius_chunks(), if nests { 2 * h } else { 2 * h - 1 });
                let h64 = i64::from(h);
                for (second, expected) in [(2, -2 * h64), (4 * h64 + 3, 2 * h64 + 1)] {
                    let mut rings = ClipmapRings::with_geometry(g, k + 3, IVec3::ZERO).unwrap();
                    assert!((0..k + 3).all(|j| rings.centre(j) == IVec3::ZERO));
                    let at = |chunk: i64| IVec3::new((chunk * chunk_vox(k)) as i32, 0, 0);
                    rings.update(at(2 * h64 + 2));
                    assert_eq!(i64::from(rings.centre(k).x), 2 * h64 + 2);
                    assert_eq!(i64::from(rings.centre(k + 1).x), h64 + 1);
                    rings.update(at(second));
                    assert_eq!(i64::from(rings.centre(k + 1).x), h64 + 1, "c_(k+1) stays");
                    let diff = i64::from(rings.centre(k).x) - 2 * i64::from(rings.centre(k + 1).x);
                    assert_eq!(diff, expected);
                    assert_eq!(rings.ring_nests_in_parent(k), nests, "preset {} k={k} h={h}", preset.name);
                    assert_eq!(rings.rings_nest(), nests);
                    if !nests {
                        // A concrete orphan: the ring-k chunk on the violated side has no parent
                        // in ring k + 1.
                        let ring = rings.ring(k);
                        let edge = if expected < 0 { ring.min } else { ring.max };
                        let parent = IVec3::new(edge.x >> 1, edge.y >> 1, edge.z >> 1);
                        assert!(!rings.contains(k + 1, parent));
                    }
                }
            }
        }
    }
}

/// `ring_nests_in_parent` agrees with brute-force enumeration, the nesting theorem holds for
/// every h ≤ D + 1 on random paths, and the brute-force check does see failures for h > D + 1
/// (on this fixed seed; the ADR walk above is the deterministic witness for each preset).
#[test]
fn nesting_predicate_against_brute_force() {
    let mut rng = Rng::new(0xa11, 0, 0);
    let mut failures_above_bound = 0u32;
    for reach in 0..=3u32 {
        for h in 0..=reach + 3 {
            let mut rings = small(reach, h, 4, IVec3::ZERO);
            for view in random_path(&mut rng, 150, 64 * 16 * i64::from(reach + h + 2)) {
                rings.update(view);
                for k in 0..3u8 {
                    let fast = rings.ring_nests_in_parent(k);
                    assert_eq!(fast, brute_nests(&rings, k), "reach={reach} h={h} k={k}");
                    if h <= reach + 1 {
                        assert!(fast, "theorem: R >= 2h nests (reach={reach} h={h})");
                    } else if !fast {
                        failures_above_bound += 1;
                    }
                }
            }
        }
    }
    assert!(failures_above_bound > 0);
}

/// Random view paths with h = D + 1 (and other accepted h) on the real presets: rings nest after
/// every update, every centre is within h of the view's chunk, and c_k − 2c_{k+1} stays in
/// [−2h, 2h + 1].
#[test]
fn random_paths_nest_with_accepted_hysteresis() {
    let mut rng = Rng::new(0xa12, 0, 0);
    let steps = if cfg!(debug_assertions) { 400 } else { 4000 };
    for preset in PROVISIONAL_TIER_PRESETS {
        let reach = preset.policy.validate().unwrap().reach_chunks();
        for h in [0, 1, reach / 2, reach, reach + 1] {
            let pol = policy_with_h(&preset.policy, h);
            let mut rings = ClipmapRings::new(&pol, preset.levels, IVec3::ZERO).unwrap();
            let scale = 64 * (1 << preset.levels) * i64::from(rings.radius());
            for view in random_path(&mut rng, steps, scale) {
                rings.update(view);
                assert!(rings.rings_nest(), "preset {} h={h} view={view}", preset.name);
                for k in 0..preset.levels {
                    assert!(chebyshev(rings.centre(k), view_chunk(view, k)) <= u64::from(h));
                    if k + 1 < preset.levels {
                        let (c, p) = (rings.centre(k), rings.centre(k + 1));
                        for a in 0..3 {
                            let d = i64::from(c[a]) - 2 * i64::from(p[a]);
                            assert!((-2 * i64::from(h)..=2 * i64::from(h) + 1).contains(&d), "axis {a}: {d}");
                        }
                    }
                }
            }
        }
    }
}

/// Every point within d_{k+1} of the view lies in ring k: exactly in integers (every chunk within
/// Chebyshev D of the view's chunk is in the ring) and geometrically, by sampling points within
/// d_{k+1} (boundary included) of real view positions inside the view voxel.
#[test]
fn coverage_within_next_handoff_distance() {
    let mut rng = Rng::new(0xc0, 0, 0);
    let steps = if cfg!(debug_assertions) { 60 } else { 600 };
    for preset in PROVISIONAL_TIER_PRESETS {
        let reach = preset.policy.validate().unwrap().reach_chunks();
        for h in [0, 1, reach + 1] {
            let pol = policy_with_h(&preset.policy, h);
            let mut rings = ClipmapRings::new(&pol, preset.levels, IVec3::ZERO).unwrap();
            let r = i64::from(rings.radius());
            let scale = 64 * (1 << preset.levels) * r;
            for view in random_path(&mut rng, steps, scale) {
                rings.update(view);
                for k in 0..preset.levels {
                    let v = view_chunk(view, k);
                    let c = rings.centre(k);
                    // Integer: the cube [v − D, v + D] lies in the ring (corners suffice: convex).
                    let d = i64::from(reach);
                    for corner in 0..8 {
                        let sx = if corner & 1 == 0 { -d } else { d };
                        let sy = if corner & 2 == 0 { -d } else { d };
                        let sz = if corner & 4 == 0 { -d } else { d };
                        let p = [i64::from(v.x) + sx, i64::from(v.y) + sy, i64::from(v.z) + sz];
                        let cc = [i64::from(c.x), i64::from(c.y), i64::from(c.z)];
                        assert!((0..3).all(|a| (p[a] - cc[a]).abs() <= r), "integer coverage");
                    }
                    // Geometric: points within d_{k+1} (in voxels) of a real view position.
                    let reach_vox = pol.handoff_distance_m(k + 1) / VOXEL_M;
                    let side = chunk_vox(k) as f64;
                    for s in 0..24 {
                        let origin = [
                            f64::from(view.x) + rng.next_f64(),
                            f64::from(view.y) + rng.next_f64(),
                            f64::from(view.z) + rng.next_f64(),
                        ];
                        let dir = loop {
                            let g = [rng.normal_f64(), rng.normal_f64(), rng.normal_f64()];
                            let n = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
                            if n > 1e-9 {
                                break [g[0] / n, g[1] / n, g[2] / n];
                            }
                        };
                        // Half the samples exactly on the sphere of radius d_{k+1}; axis extremes too.
                        let radius = if s % 2 == 0 { reach_vox } else { reach_vox * rng.next_f64() };
                        let dir = if s < 6 {
                            let mut a = [0.0; 3];
                            a[s / 2] = if s % 2 == 0 { 1.0 } else { -1.0 };
                            a
                        } else {
                            dir
                        };
                        let radius = if s < 6 { reach_vox } else { radius };
                        for a in 0..3 {
                            let p = origin[a] + dir[a] * radius;
                            let chunk = (p / side).floor() as i64;
                            assert!((chunk - i64::from(c[a])).abs() <= r, "geometric coverage k={k}");
                        }
                    }
                }
            }
        }
    }
}

/// Expands a delta's slabs and checks they are disjoint (no chunk listed twice).
fn expand(boxes: &[ChunkBox]) -> Set {
    let mut set = Set::new();
    for b in boxes {
        for c in b.iter() {
            assert!(set.insert(t(c)), "slabs overlap at {c}");
        }
    }
    let total: u64 = boxes.iter().map(ChunkBox::count).sum();
    assert_eq!(total, set.len() as u64);
    set
}

/// Entering and leaving slabs equal the naive set differences, are at most 3 disjoint boxes, and
/// a level is listed iff its centre moved.
#[test]
fn deltas_equal_naive_set_difference() {
    let mut rng = Rng::new(0xde1, 0, 0);
    let mut configs: Vec<(u32, u32)> = Vec::new();
    for reach in 0..=3 {
        for h in 0..=reach + 1 {
            configs.push((reach, h));
        }
    }
    for (reach, h) in configs {
        let mut rings = small(reach, h, 3, IVec3::new(-77, 3, 1 << 20));
        for view in random_path(&mut rng, 120, 64 * 8 * i64::from(reach + h + 2)) {
            let old: Vec<Set> = (0..3).map(|k| box_set(&rings.ring(k))).collect();
            let old_centres: Vec<IVec3> = (0..3).map(|k| rings.centre(k)).collect();
            let u = rings.update(view);
            let mut listed = BTreeSet::new();
            for l in u.levels() {
                let k = l.lod();
                listed.insert(k);
                assert!(l.entering().len() <= 3 && l.leaving().len() <= 3);
                let new = box_set(&rings.ring(k));
                let entering: Set = new.difference(&old[usize::from(k)]).copied().collect();
                let leaving: Set = old[usize::from(k)].difference(&new).copied().collect();
                assert_eq!(expand(l.entering()), entering);
                assert_eq!(expand(l.leaving()), leaving);
                assert_eq!(l.entering_count(), entering.len() as u64);
                assert_eq!(l.leaving_count(), leaving.len() as u64);
                assert_eq!(l.old_centre(), old_centres[usize::from(k)]);
            }
            for k in 0..3u8 {
                assert_eq!(listed.contains(&k), rings.centre(k) != old_centres[usize::from(k)]);
            }
        }
    }
}

/// The same on the real LOW preset (R = 24) for moderate moves, where the slabs are large.
#[test]
fn deltas_equal_naive_set_difference_preset_size() {
    let preset = PROVISIONAL_TIER_PRESETS[0];
    let mut rings = ClipmapRings::new(&preset.policy, 2, IVec3::new(-100, 0, 100)).unwrap();
    let moves = [
        IVec3::new(64 * 3, 0, 0),
        IVec3::new(64 * 3, -64 * 5, 64 * 2),
        IVec3::new(-64 * 40, 64 * 20, -64 * 47),
        IVec3::new(64 * 200, 0, 0),    // disjoint at LOD 0
        IVec3::new(64 * 203, 64, -64), // Chebyshev 3 > h = 1: overlapping move
    ];
    for view in moves {
        let old = box_set(&rings.ring(0));
        let u = rings.update(view);
        let l = u.levels().iter().find(|l| l.lod() == 0).expect("LOD 0 moved");
        let new = box_set(&rings.ring(0));
        assert_eq!(expand(l.entering()), new.difference(&old).copied().collect::<Set>());
        assert_eq!(expand(l.leaving()), old.difference(&new).copied().collect::<Set>());
    }
}

/// Applying releases (fine to coarse) then requests (coarse to fine) keeps every resident LOD-k
/// chunk's parent resident at every step: no chunk is requested before its parent and no parent
/// is released before its children. The resident sets always end equal to the rings.
#[test]
fn requests_never_precede_parents() {
    let mut rng = Rng::new(0x9a1, 0, 0);
    for reach in 0..=3u32 {
        for h in 0..=reach + 1 {
            let levels = 4u8;
            let mut rings = small(reach, h, levels, IVec3::new(5, -5, 1000));
            let mut resident: Vec<Set> = vec![Set::new(); usize::from(levels)];
            let request = |resident: &mut Vec<Set>, c: ChunkCoord| {
                let k = usize::from(c.lod);
                if k + 1 < usize::from(levels) {
                    assert!(
                        resident[k + 1].contains(&(c.x >> 1, c.y >> 1, c.z >> 1)),
                        "parent missing for {c:?}"
                    );
                }
                assert!(resident[k].insert((c.x, c.y, c.z)), "requested twice: {c:?}");
            };
            for c in rings.full_load().requests() {
                request(&mut resident, c);
            }
            for view in random_path(&mut rng, 100, 64 * 16 * i64::from(reach + h + 2)) {
                let u = rings.update(view);
                for c in u.releases() {
                    let k = usize::from(c.lod);
                    if k > 0 {
                        for d in 0..8 {
                            let child =
                                (2 * c.x + (d & 1), 2 * c.y + ((d >> 1) & 1), 2 * c.z + ((d >> 2) & 1));
                            assert!(
                                !resident[k - 1].contains(&child),
                                "released {c:?} before child {child:?}"
                            );
                        }
                    }
                    assert!(resident[k].remove(&(c.x, c.y, c.z)), "released a non-resident chunk {c:?}");
                }
                for c in u.requests() {
                    request(&mut resident, c);
                }
                for k in 0..levels {
                    assert_eq!(
                        resident[usize::from(k)],
                        box_set(&rings.ring(k)),
                        "reach={reach} h={h} k={k}"
                    );
                }
            }
        }
    }
}

#[test]
fn full_load_lists_each_ring_once_coarse_to_fine() {
    let rings = small(2, 1, 3, IVec3::new(-1, -1, -1));
    let u = rings.full_load();
    assert_eq!(u.levels().iter().map(LevelDelta::lod).collect::<Vec<_>>(), vec![2, 1, 0]);
    for l in u.levels() {
        assert_eq!(l.entering(), &[rings.ring(l.lod())]);
        assert!(l.leaving().is_empty());
    }
    // R = D + h + 1 = 4, so each ring holds 9^3 chunks.
    assert_eq!(rings.radius(), 4);
    assert_eq!(u.requests().count() as u64, 3 * 9 * 9 * 9);
    assert_eq!(u.releases().count(), 0);
}

/// Toroidal slots: unique within a ring (a bijection onto [0, 2R + 1)^3), and after a move every
/// slot whose chunk changed is vacated by a leaving chunk and taken by an entering one.
#[test]
fn toroidal_slots_unique_and_reused_by_entering_chunks() {
    let mut rng = Rng::new(0x5107, 0, 0);
    for (reach, h) in [(0, 0), (1, 1), (2, 3), (3, 0)] {
        let mut rings = small(reach, h, 2, IVec3::splat(i32::MIN));
        let n = rings.geometry().side_chunks();
        let slot_map = |rings: &ClipmapRings, k: u8| {
            let mut m = BTreeMap::new();
            for c in rings.ring(k).iter() {
                let s = rings.slot(c);
                assert!(s.x < n && s.y < n && s.z < n);
                assert!(m.insert((s.x, s.y, s.z), t(c)).is_none(), "slot collision at {s}");
            }
            assert_eq!(m.len() as u64, u64::from(n).pow(3));
            m
        };
        let mut path = random_path(&mut rng, 80, 64 * 8 * i64::from(reach + h + 2));
        path.extend([
            IVec3::splat(i32::MAX),
            IVec3::new(i32::MIN, i32::MAX, -1),
            IVec3::splat(-1),
            IVec3::ZERO,
        ]);
        for view in path {
            let before: Vec<_> = (0..2).map(|k| slot_map(&rings, k)).collect();
            let u = rings.update(view);
            for l in u.levels() {
                let k = l.lod();
                let after = slot_map(&rings, k);
                let entering = expand(l.entering());
                let leaving = expand(l.leaving());
                for (slot, new_chunk) in &after {
                    let old_chunk = before[usize::from(k)][slot];
                    if old_chunk == *new_chunk {
                        assert!(!entering.contains(new_chunk) && !leaving.contains(&old_chunk));
                    } else {
                        assert!(entering.contains(new_chunk) && leaving.contains(&old_chunk));
                    }
                }
            }
        }
    }
    // rem_euclid on negative coordinates.
    let rings = small(1, 0, 1, IVec3::ZERO);
    assert_eq!(rings.geometry().side_chunks(), 5);
    assert_eq!(rings.slot(IVec3::new(-1, -5, -6)), UVec3::new(4, 0, 4));
    assert_eq!(rings.slot(IVec3::new(i32::MIN, i32::MAX, 7)), UVec3::new(2, 2, 2));
}

/// No thrash: with h ≥ 1, a view oscillating across a chunk boundary (at every LOD at once)
/// moves no centre after the first update, and after any random walk an oscillation moves each
/// centre at most once. h = 0 (no hysteresis) moves on every crossing, as specified.
#[test]
fn no_thrash_when_oscillating_around_a_boundary() {
    let preset = PROVISIONAL_TIER_PRESETS[1];
    for h in [1u32, 2, 44] {
        let pol = policy_with_h(&preset.policy, h);
        // x = -1 / 0 is a chunk boundary at every LOD.
        let mut rings = ClipmapRings::new(&pol, preset.levels, IVec3::new(0, 5, 5)).unwrap();
        for i in 0..200 {
            let view = IVec3::new(if i % 2 == 0 { -1 } else { 0 }, 5, 5);
            assert!(rings.update(view).is_empty(), "h={h} step {i}");
        }
        let mut rng = Rng::new(0x7, h.into(), 0);
        let scale = 64 * (1 << preset.levels) * i64::from(rings.radius());
        for _ in 0..30 {
            for view in random_path(&mut rng, 20, scale) {
                rings.update(view);
            }
            let p =
                IVec3::new(rng.next_u32() as i32 >> 4, rng.range_i32(-999, 999), rng.next_u32() as i32 >> 4);
            let a = p;
            let b = p + IVec3::new(rng.range_i32(-1, 2), rng.range_i32(-1, 2), rng.range_i32(-1, 2));
            let mut moves = vec![0u32; usize::from(preset.levels)];
            for i in 0..100 {
                let u = rings.update(if i % 2 == 0 { a } else { b });
                for l in u.levels() {
                    moves[usize::from(l.lod())] += 1;
                }
                if i >= 2 {
                    assert!(u.is_empty(), "thrash at step {i}, h={h}");
                }
            }
            assert!(moves.iter().all(|&m| m <= 1), "{moves:?}");
        }
    }
    // h = 0 moves on every boundary crossing (documented: no hysteresis).
    let mut rings = ClipmapRings::new(&policy_with_h(&preset.policy, 0), 2, IVec3::ZERO).unwrap();
    for i in 0..10 {
        let u = rings.update(IVec3::new(if i % 2 == 0 { -1 } else { 0 }, 0, 0));
        assert_eq!(u.levels().len(), 2);
    }
}

#[test]
fn finest_lod_containing_matches_naive() {
    let mut rng = Rng::new(0xf1, 0, 0);
    for preset in PROVISIONAL_TIER_PRESETS {
        let mut rings = ClipmapRings::new(&preset.policy, preset.levels, IVec3::ZERO).unwrap();
        let r = i64::from(rings.radius());
        let scale = 64 * (1 << preset.levels) * r;
        for view in random_path(&mut rng, 40, scale) {
            rings.update(view);
            assert_eq!(rings.finest_lod_containing(view), Some(0));
            for _ in 0..200 {
                let reach = 64 * (1i64 << rng.below_u32(u32::from(preset.levels) + 2)) * r;
                let p = IVec3::new(
                    clamp_i32(i64::from(view.x) + rng.range_i64(-reach, reach + 1)),
                    clamp_i32(i64::from(view.y) + rng.range_i64(-reach, reach + 1)),
                    clamp_i32(i64::from(view.z) + rng.range_i64(-reach, reach + 1)),
                );
                let naive = (0..preset.levels).find(|&k| rings.ring(k).contains(view_chunk(p, k)));
                assert_eq!(rings.finest_lod_containing(p), naive);
            }
        }
        // Beyond the coarsest ring: none.
        let rings = ClipmapRings::new(&preset.policy, preset.levels, IVec3::ZERO).unwrap();
        let far = (r + 1) * (64 << (preset.levels - 1));
        assert_eq!(rings.finest_lod_containing(IVec3::new(far as i32, 0, 0)), None);
        // Just outside ring 0 along +x but inside ring 1.
        let just_out = (r + 1) * 64;
        assert_eq!(rings.finest_lod_containing(IVec3::new(just_out as i32, 0, 0)), Some(1));
        assert_eq!(rings.finest_lod_containing(IVec3::new(just_out as i32 - 1, 0, 0)), Some(0));
    }
}

/// Views at and across the i32 extremes: no overflow, a jump across the whole space replaces each
/// ring entirely, and rings still nest.
#[test]
fn extreme_coordinates() {
    let preset = PROVISIONAL_TIER_PRESETS[2];
    let pol = policy_with_h(&preset.policy, preset.policy.validate().unwrap().max_nesting_hysteresis());
    let mut rings = ClipmapRings::new(&pol, 16, IVec3::splat(i32::MIN)).unwrap();
    assert!(rings.rings_nest());
    let u = rings.update(IVec3::splat(i32::MAX));
    assert_eq!(u.levels().len(), 16);
    for l in u.levels() {
        let ring = rings.ring(l.lod());
        // Disjoint only where the rings do not overlap; at coarse LODs they may overlap.
        let old = ChunkBox::cube(l.old_centre(), rings.radius());
        if !old.intersects(&ring) {
            assert_eq!(l.entering(), &[ring]);
            assert_eq!(l.leaving(), &[old]);
        }
    }
    assert!(rings.rings_nest());
    assert_eq!(rings.finest_lod_containing(IVec3::splat(i32::MAX)), Some(0));
    assert_eq!(rings.centre(0), IVec3::splat((1 << 25) - 1));
    assert_eq!(rings.ring(0).max, IVec3::splat((1 << 25) - 1 + rings.radius() as i32));
    let u = rings.update(IVec3::new(i32::MIN, i32::MAX, 0));
    assert!(!u.is_empty());
    assert!(rings.rings_nest());
}
