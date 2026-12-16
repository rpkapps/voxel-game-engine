//! The side structures of modes C and A against dense brute-force references built from
//! `material_via_view` alone, the prototype's `aadf_build` (verbatim loop, with a brute-force
//! slab test instead of its prefix sums), and the N2 layout facts the modes rely on.

mod common;

use vx_core::IVec3;
use vx_raycast::{ChunkCubes, SectorAccel, VoxelGridView};
use vx_voxel::n2::{n2, n2_inv};
use vx_voxel::{ChunkKey, EntryValue, VoxelWorld, material_via_view};

fn lin(c: [usize; 3], d: [usize; 3]) -> usize {
    c[0] + d[0] * (c[1] + d[1] * c[2])
}

/// The prototype's `aadf_build` (`aadf_vs_masks`), with a brute-force emptiness test.
fn aadf_build(occ: &[bool], d: [usize; 3], cap: i32) -> Vec<[u8; 6]> {
    let empty = |l: [i32; 3], h: [i32; 3]| {
        for z in l[2]..=h[2] {
            for y in l[1]..=h[1] {
                for x in l[0]..=h[0] {
                    if occ[lin([x as usize, y as usize, z as usize], d)] {
                        return false;
                    }
                }
            }
        }
        true
    };
    let dims = [d[0] as i32, d[1] as i32, d[2] as i32];
    let mut out = vec![[0u8; 6]; occ.len()];
    for z in 0..d[2] {
        for y in 0..d[1] {
            for x in 0..d[0] {
                let i = lin([x, y, z], d);
                if occ[i] {
                    continue;
                }
                let c = [x as i32, y as i32, z as i32];
                let (mut lo, mut hi) = (c, c);
                let mut grew = true;
                while grew {
                    grew = false;
                    for a in 0..3 {
                        for s in 0..2 {
                            let (mut l2, mut h2) = (lo, hi);
                            if s == 0 {
                                if hi[a] + 1 >= dims[a] || hi[a] - c[a] >= cap {
                                    continue;
                                }
                                h2[a] += 1;
                                l2[a] = h2[a];
                            } else {
                                if lo[a] - 1 < 0 || c[a] - lo[a] >= cap {
                                    continue;
                                }
                                l2[a] -= 1;
                                h2[a] = l2[a];
                            }
                            if empty(l2, h2) {
                                if s == 0 {
                                    hi[a] += 1
                                } else {
                                    lo[a] -= 1
                                };
                                grew = true;
                            }
                        }
                    }
                }
                out[i] = [
                    (hi[0] - c[0]) as u8,
                    (c[0] - lo[0]) as u8,
                    (hi[1] - c[1]) as u8,
                    (c[1] - lo[1]) as u8,
                    (hi[2] - c[2]) as u8,
                    (c[2] - lo[2]) as u8,
                ];
            }
        }
    }
    out
}

/// Brick occupancy of the whole extent from `material_via_view` (relative brick coordinates).
fn brick_occupancy(w: &VoxelWorld) -> (Vec<bool>, [usize; 3], IVec3) {
    let e = VoxelGridView::extent(w);
    let s = e.size_chunks();
    let bd = [8 * s[0] as usize, 8 * s[1] as usize, 8 * s[2] as usize];
    let base = e.min_voxel();
    let mut occ = vec![false; bd[0] * bd[1] * bd[2]];
    for bz in 0..bd[2] {
        for by in 0..bd[1] {
            for bx in 0..bd[0] {
                let b0 = base + IVec3::new(8 * bx as i32, 8 * by as i32, 8 * bz as i32);
                occ[lin([bx, by, bz], bd)] = (0..512)
                    .any(|i| material_via_view(w, b0 + IVec3::from_array(n2_inv(i).map(|x| x as i32))) != 0);
            }
        }
    }
    (occ, bd, base)
}

/// The test worlds on a 3×1×2-chunk extent (dense and full omitted: no empty sectors), plus a
/// 20-chunk-long extent with one voxel at its end, where sector boxes reach the cap of 31.
fn side_worlds() -> Vec<common::TestWorld> {
    let mut out = common::worlds(common::extent([-1, 0, -1], [3, 1, 2]), 41);
    out.retain(|w| w.name != "dense" && w.name != "full");
    let long = common::extent([-17, 0, 0], [20, 1, 1]);
    out.push(common::TestWorld {
        name: "long".into(),
        world: common::single_voxel(long, IVec3::new(-17 * 64 + 3, 40, 9)),
    });
    out
}

#[test]
fn sector_and_brick_aadf_equal_the_prototype_build() {
    for tw in side_worlds() {
        let w = &tw.world;
        let sa = SectorAccel::build(w);
        let (bocc, bd, base) = brick_occupancy(w);
        let sd = bd.map(|d| d / 4);
        assert_eq!(sa.sector_dims(), sd);
        let mut socc = vec![false; sd[0] * sd[1] * sd[2]];
        for bz in 0..bd[2] {
            for by in 0..bd[1] {
                for bx in 0..bd[0] {
                    if bocc[lin([bx, by, bz], bd)] {
                        socc[lin([bx / 4, by / 4, bz / 4], sd)] = true;
                    }
                }
            }
        }
        let saadf = aadf_build(&socc, sd, 31);
        let baadf = aadf_build(&bocc, bd, 3);
        let mut checked = (0u64, 0u64);
        for sz in 0..sd[2] {
            for sy in 0..sd[1] {
                for sx in 0..sd[0] {
                    let s = [sx, sy, sz];
                    let si = lin(s, sd);
                    assert_eq!(sa.sector_occupied(s), socc[si], "{}: sector {s:?}", tw.name);
                    if !socc[si] {
                        assert_eq!(sa.sector_aadf(s), saadf[si], "{}: sector {s:?}", tw.name);
                        checked.0 += 1;
                        continue;
                    }
                    for l in 0..64 {
                        let b = [4 * sx + (l & 3), 4 * sy + ((l >> 2) & 3), 4 * sz + (l >> 4)];
                        let bi = lin(b, bd);
                        if bocc[bi] {
                            continue;
                        }
                        let babs = [0, 1, 2].map(|a| (base.to_array()[a] >> 3) as i64 + b[a] as i64);
                        assert_eq!(sa.brick_aadf(babs), baadf[bi], "{}: brick {b:?}", tw.name);
                        checked.1 += 1;
                    }
                }
            }
        }
        if tw.name == "long" {
            assert!(saadf.iter().any(|d| d[0] == 31), "the long world must reach the sector cap");
        }
        assert_eq!(sa.occupied_sectors(), socc.iter().filter(|&&o| o).count());
        assert_eq!(sa, SectorAccel::build(w), "the build is deterministic");
        eprintln!("{}: {} empty sectors, {} empty bricks in occupied sectors", tw.name, checked.0, checked.1);
    }
}

#[test]
fn aadf_boxes_contain_only_empty_cells() {
    // Soundness of the reference itself (and so of the side structures equal to it).
    let w = common::build(common::extent([0, 0, 0], [2, 1, 2]), &common::Mixed { seed: 3 });
    let (bocc, bd, _) = brick_occupancy(&w);
    let aadf = aadf_build(&bocc, bd, 3);
    for z in 0..bd[2] {
        for y in 0..bd[1] {
            for x in 0..bd[0] {
                let i = lin([x, y, z], bd);
                if bocc[i] {
                    continue;
                }
                let d = aadf[i];
                for bz in z - d[5] as usize..=z + d[4] as usize {
                    for by in y - d[3] as usize..=y + d[2] as usize {
                        for bx in x - d[1] as usize..=x + d[0] as usize {
                            assert!(!bocc[lin([bx, by, bz], bd)]);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn cell_masks_equal_brute_force() {
    for tw in side_worlds() {
        let w = &tw.world;
        let sa = SectorAccel::build(w);
        let e = VoxelGridView::extent(w);
        let mut bricks = 0u64;
        for ci in 0..e.chunk_count() {
            let key = e.chunk_at(ci);
            let EntryValue::Node { node_ref } = w.entry(key).unwrap().value() else { continue };
            let node = w.node(node_ref);
            for bi in 0..512 {
                if !node.masks.is_nonempty(bi) {
                    continue;
                }
                let b0 = key.min_voxel() + IVec3::from_array(n2_inv(bi).map(|x| 8 * x as i32));
                let mut want = 0u64;
                for i in 0..512 {
                    let l = n2_inv(i);
                    if material_via_view(w, b0 + IVec3::from_array(l.map(|x| x as i32))) != 0 {
                        want |= 1 << ((l[0] >> 1) + 4 * (l[1] >> 1) + 16 * (l[2] >> 1));
                    }
                }
                let c = [key.x as i64, key.y as i64, key.z as i64];
                assert_eq!(
                    sa.cell_mask(c, node.masks.rank(bi)),
                    want,
                    "{}: chunk {key:?} brick {bi}",
                    tw.name
                );
                bricks += 1;
            }
        }
        eprintln!("{}: {bricks} cell masks", tw.name);
    }
}

#[test]
fn chebyshev_radii_equal_brute_force() {
    let mut worlds = common::worlds(common::extent([-3, -1, 0], [7, 3, 5]), 43);
    let long = common::extent([-20, 0, 0], [34, 1, 1]);
    worlds.push(common::TestWorld {
        name: "long".into(),
        world: common::single_voxel(long, IVec3::new(-20 * 64, 0, 0)),
    });
    let mut capped = 0;
    for tw in worlds {
        let w = &tw.world;
        let cc = ChunkCubes::build(w);
        let e = VoxelGridView::extent(w);
        let m = e.min_chunk();
        let s = e.size_chunks().map(|x| x as i32);
        let empty = |c: [i32; 3]| {
            matches!(w.entry(ChunkKey::lod0(c[0], c[1], c[2])).unwrap().value(), EntryValue::Empty(_))
        };
        for ci in 0..e.chunk_count() {
            let k = e.chunk_at(ci);
            let c = [k.x, k.y, k.z];
            if !empty(c) {
                continue;
            }
            let mut want = 0;
            'grow: for r in 1..=15 {
                for z in (c[2] - r).max(m.z)..=(c[2] + r).min(m.z + s[2] - 1) {
                    for y in (c[1] - r).max(m.y)..=(c[1] + r).min(m.y + s[1] - 1) {
                        for x in (c[0] - r).max(m.x)..=(c[0] + r).min(m.x + s[0] - 1) {
                            if !empty([x, y, z]) {
                                break 'grow;
                            }
                        }
                    }
                }
                want = r;
            }
            assert_eq!(cc.radius(c.map(|x| x as i64)) as i32, want, "{}: chunk {c:?}", tw.name);
            capped += u32::from(want == 15);
        }
        assert_eq!(cc, ChunkCubes::build(w));
    }
    assert!(capped > 0, "some radius must reach the cap of 15");
}

/// Mode B relies on vx-voxel's chunk AADF: every Empty entry's box holds only Empty chunks.
#[test]
fn entry_aadf_boxes_hold_only_empty_chunks() {
    for tw in common::worlds(common::extent([-3, -1, 0], [7, 3, 5]), 44) {
        let w = &tw.world;
        let e = VoxelGridView::extent(w);
        for ci in 0..e.chunk_count() {
            let k = e.chunk_at(ci);
            let EntryValue::Empty(d) = w.entry(k).unwrap().value() else { continue };
            for z in k.z - d[5] as i32..=k.z + d[4] as i32 {
                for y in k.y - d[3] as i32..=k.y + d[2] as i32 {
                    for x in k.x - d[1] as i32..=k.x + d[0] as i32 {
                        let v = w.entry(ChunkKey::lod0(x, y, z)).map(|en| en.value());
                        assert!(
                            matches!(v, Some(EntryValue::Empty(_))),
                            "{}: box of {k:?} covers ({x},{y},{z}): {v:?}",
                            tw.name
                        );
                    }
                }
            }
        }
    }
}

/// The N2 layout facts the modes use: word `w` of a node's brick mask is the aligned 4³-brick
/// group `(w & 1, w >> 2, (w >> 1) & 1)` (x, y, z), and word `w` of a payload's occupancy is an
/// aligned 4³-voxel block.
#[test]
fn n2_words_are_aligned_4_cubed_blocks() {
    for x in 0..8 {
        for y in 0..8 {
            for z in 0..8 {
                assert_eq!(n2(x, y, z) >> 6, (x >> 2) + 2 * (z >> 2) + 4 * (y >> 2));
            }
        }
    }
    for w in 0..8 {
        let first = n2_inv(64 * w).map(|c| c >> 2);
        for i in 64 * w..64 * (w + 1) {
            assert_eq!(n2_inv(i).map(|c| c >> 2), first);
        }
    }
}
