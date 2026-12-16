//! Surface voxels, exactly as report 01's Table A defines them (01 §4.1 "Metrics" and
//! `proto-voxrep`'s `analyze`): an occupied voxel with at least one empty 6-neighbour, where a
//! neighbour outside the grid counts as **empty** (`Grid::get` returns 0 outside). The same
//! definition as `VoxelWorld::stats().surface_voxels`. A variant that treats outside
//! neighbours as solid is reported as context (it drops the extent's bottom and side walls).
//!
//! Per chunk, the occupancy is held as 64 × 64 rows of `u64` (row `z·64 + y`, bit `x`), and the
//! six face neighbours come from one boundary plane of each neighbour chunk.

use vx_jobs::{Chunking, JobSystem};
use vx_voxel::n2::{n2, n2_inv};
use vx_voxel::node::BRICK_REF_UNIFORM;
use vx_voxel::{ChunkKey, EntryValue, VoxelGridView};

/// Occupancy of one chunk: rows `z·64 + y`, bit `x`.
pub type Rows = Vec<u64>;

/// What a chunk holds, for occupancy.
enum Content {
    Empty,
    Solid,
    Node(u32),
}

fn content<V: VoxelGridView + ?Sized>(view: &V, key: ChunkKey) -> Option<Content> {
    Some(match view.entry(key)?.value() {
        EntryValue::Empty(_) => Content::Empty,
        EntryValue::Uniform { .. } | EntryValue::NotResident => Content::Solid,
        EntryValue::Node { node_ref } => Content::Node(node_ref),
    })
}

/// Whether the brick of rank `rank` (N2 index `bi`) is all non-empty.
fn brick_full<V: VoxelGridView + ?Sized>(view: &V, node_ref: u32, bi: usize, rank: usize) -> bool {
    let node = view.node(node_ref);
    node.masks.is_full(bi) || node.brick_ref[rank] & BRICK_REF_UNIFORM != 0
}

/// The occupancy rows of a non-Empty chunk (`None` for Empty chunks and outside the extent).
pub fn chunk_rows<V: VoxelGridView + ?Sized>(view: &V, key: ChunkKey) -> Option<Rows> {
    let mut rows = vec![0u64; 4096];
    match content(view, key)? {
        Content::Empty => return None,
        Content::Solid => rows.iter_mut().for_each(|r| *r = !0),
        Content::Node(node_ref) => {
            let node = view.node(node_ref);
            let mut rank = 0;
            for bi in 0..512 {
                if !node.masks.is_nonempty(bi) {
                    continue;
                }
                let [bx, by, bz] = n2_inv(bi);
                if brick_full(view, node_ref, bi, rank) {
                    for z in 8 * bz..8 * bz + 8 {
                        for y in 8 * by..8 * by + 8 {
                            rows[z * 64 + y] |= 0xFFu64 << (8 * bx);
                        }
                    }
                } else {
                    let p = view.payload(node_ref, node.brick_ref[rank]);
                    for (w, &word) in p.occupancy().iter().enumerate() {
                        let mut bits = word;
                        while bits != 0 {
                            let i = w * 64 + bits.trailing_zeros() as usize;
                            bits &= bits - 1;
                            let [x, y, z] = n2_inv(i);
                            rows[(8 * bz + z) * 64 + 8 * by + y] |= 1u64 << (8 * bx + x);
                        }
                    }
                }
                rank += 1;
            }
        }
    }
    Some(rows)
}

/// The plane `local[axis] == c` of chunk `key`: for axis 0, rows by z with bits y; for axis 1,
/// rows by z with bits x; for axis 2, rows by y with bits x. Outside the extent: all ones if
/// `outside_solid`, else zeros.
pub fn plane<V: VoxelGridView + ?Sized>(
    view: &V,
    key: ChunkKey,
    axis: usize,
    c: usize,
    outside_solid: bool,
) -> [u64; 64] {
    let mut out = [0u64; 64];
    let node_ref = match content(view, key) {
        None => return if outside_solid { [!0; 64] } else { out },
        Some(Content::Empty) => return out,
        Some(Content::Solid) => return [!0; 64],
        Some(Content::Node(r)) => r,
    };
    let node = view.node(node_ref);
    let (bc, lc) = (c / 8, c % 8);
    for i in 0..8 {
        for j in 0..8 {
            // (i, j) index the plane's brick grid: first and second remaining axes.
            let b = match axis {
                0 => [bc, i, j],
                1 => [i, bc, j],
                _ => [i, j, bc],
            };
            let bi = n2(b[0], b[1], b[2]);
            if !node.masks.is_nonempty(bi) {
                continue;
            }
            let rank = node.masks.rank(bi);
            let full = brick_full(view, node_ref, bi, rank);
            let p = (!full).then(|| view.payload(node_ref, node.brick_ref[rank]));
            for u in 0..8 {
                for w in 0..8 {
                    let l = match axis {
                        0 => [lc, u, w],
                        1 => [u, lc, w],
                        _ => [u, w, lc],
                    };
                    let occ = p.as_ref().is_none_or(|p| p.is_occupied(n2(l[0], l[1], l[2])));
                    if occ {
                        // Row index: the second remaining axis; bit: the first.
                        out[8 * j + w] |= 1u64 << (8 * i + u);
                    }
                }
            }
        }
    }
    out
}

/// Surface rows of a chunk given its rows and the six neighbour planes.
pub fn surface_rows(rows: &[u64], nb: &[[u64; 64]; 6]) -> Rows {
    let [xm, xp, ym, yp, zm, zp] = nb;
    let mut s = vec![0u64; 4096];
    for z in 0..64 {
        for y in 0..64 {
            let r = rows[z * 64 + y];
            if r == 0 {
                continue;
            }
            let l = (r << 1) | ((xm[z] >> y) & 1);
            let h = (r >> 1) | (((xp[z] >> y) & 1) << 63);
            let d = if y > 0 { rows[z * 64 + y - 1] } else { ym[z] };
            let u = if y < 63 { rows[z * 64 + y + 1] } else { yp[z] };
            let b = if z > 0 { rows[(z - 1) * 64 + y] } else { zm[y] };
            let f = if z < 63 { rows[(z + 1) * 64 + y] } else { zp[y] };
            s[z * 64 + y] = r & !(l & h & d & u & b & f);
        }
    }
    s
}

/// The six neighbour planes of chunk `key` (−x, +x, −y, +y, −z, +z).
pub fn neighbour_planes<V: VoxelGridView + ?Sized>(
    view: &V,
    key: ChunkKey,
    outside_solid: bool,
) -> [[u64; 64]; 6] {
    let k = |dx: i32, dy: i32, dz: i32| ChunkKey::lod0(key.x + dx, key.y + dy, key.z + dz);
    [
        plane(view, k(-1, 0, 0), 0, 63, outside_solid),
        plane(view, k(1, 0, 0), 0, 0, outside_solid),
        plane(view, k(0, -1, 0), 1, 63, outside_solid),
        plane(view, k(0, 1, 0), 1, 0, outside_solid),
        plane(view, k(0, 0, -1), 2, 63, outside_solid),
        plane(view, k(0, 0, 1), 2, 0, outside_solid),
    ]
}

/// Surface voxels per brick (N2 order) from surface rows.
pub fn per_brick(surf: &[u64]) -> [u16; 512] {
    let mut out = [0u16; 512];
    for z in 0..64 {
        for y in 0..64 {
            let r = surf[z * 64 + y];
            if r == 0 {
                continue;
            }
            for bx in 0..8 {
                let c = ((r >> (8 * bx)) & 0xFF).count_ones() as u16;
                if c != 0 {
                    out[n2(bx, y / 8, z / 8)] += c;
                }
            }
        }
    }
    out
}

/// Surface results of one chunk.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChunkSurface {
    /// Table A surface voxels (outside = empty).
    pub surface: u64,
    /// Variant: outside = solid.
    pub surface_outside_solid: u64,
    /// Non-empty bricks with no surface voxel (Table A definition).
    pub unexposed_bricks: u64,
    /// Non-empty bricks.
    pub nonempty_bricks: u64,
    /// For Node chunks: surface voxels of each non-empty brick in rank order.
    pub exposed_per_rank: Option<Vec<u16>>,
    /// Whether the chunk is a Uniform chunk.
    pub uniform_chunk: bool,
}

/// Surface data of one chunk (`None` for Empty chunks).
pub fn chunk_surface<V: VoxelGridView + ?Sized>(view: &V, key: ChunkKey) -> Option<ChunkSurface> {
    let rows = chunk_rows(view, key)?;
    let s0 = surface_rows(&rows, &neighbour_planes(view, key, false));
    let e = view.extent();
    let (lo, hi) = (e.min_chunk(), e.max_voxel());
    let boundary = key.x == lo.x
        || key.y == lo.y
        || key.z == lo.z
        || (key.x + 1) * 64 - 1 == hi.x
        || (key.y + 1) * 64 - 1 == hi.y
        || (key.z + 1) * 64 - 1 == hi.z;
    let surface: u64 = s0.iter().map(|r| r.count_ones() as u64).sum();
    let surface_outside_solid = if boundary {
        surface_rows(&rows, &neighbour_planes(view, key, true)).iter().map(|r| r.count_ones() as u64).sum()
    } else {
        surface
    };
    let pb = per_brick(&s0);
    let mut out = ChunkSurface { surface, surface_outside_solid, ..Default::default() };
    match view.entry(key).expect("inside").value() {
        EntryValue::Node { node_ref } => {
            let node = view.node(node_ref);
            let mut v = Vec::with_capacity(node.brick_ref.len());
            for (bi, &c) in pb.iter().enumerate() {
                if node.masks.is_nonempty(bi) {
                    v.push(c);
                    out.nonempty_bricks += 1;
                    out.unexposed_bricks += u64::from(c == 0);
                }
            }
            out.exposed_per_rank = Some(v);
        }
        _ => {
            out.uniform_chunk = true;
            out.nonempty_bricks = 512;
            out.unexposed_bricks = pb.iter().filter(|&&c| c == 0).count() as u64;
        }
    }
    Some(out)
}

/// Voxel columns `(x, z)` of the extent holding at least one non-empty voxel (per chunk column:
/// the union over its chunks of each row set `z·64 + y`'s bits, projected over `y`).
pub fn occupied_columns<V: VoxelGridView + Sync + ?Sized>(view: &V, jobs: &JobSystem) -> u64 {
    let e = view.extent();
    let (lo, s) = (e.min_chunk(), e.size_chunks());
    let per = jobs.map_indices(s[0] as usize * s[2] as usize, Chunking::Len(4), |i| {
        let (cx, cz) = (lo.x + (i % s[0] as usize) as i32, lo.z + (i / s[0] as usize) as i32);
        let mut cols = [0u64; 64];
        for cy in lo.y..lo.y + s[1] as i32 {
            if let Some(rows) = chunk_rows(view, ChunkKey::lod0(cx, cy, cz)) {
                for (z, c) in cols.iter_mut().enumerate() {
                    *c |= rows[z * 64..z * 64 + 64].iter().fold(0, |a, &r| a | r);
                }
            }
        }
        cols.iter().map(|c| c.count_ones() as u64).sum::<u64>()
    });
    per.iter().sum()
}

/// Surface data of every chunk, in extent chunk-index order (`None` for Empty chunks).
pub fn all_chunks<V: VoxelGridView + Sync + ?Sized>(view: &V, jobs: &JobSystem) -> Vec<Option<ChunkSurface>> {
    let e = view.extent();
    jobs.map_indices(e.chunk_count(), Chunking::Len(16), |ci| chunk_surface(view, e.chunk_at(ci)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_core::IVec3;
    use vx_voxel::{Extent, MaterialId, VoxelWorld};

    /// Brute force over voxels with `material_via_view`.
    fn brute(world: &VoxelWorld, outside_solid: bool) -> u64 {
        let e = world.extent();
        let (lo, hi) = (e.min_voxel(), e.max_voxel());
        let inside = |p: IVec3| {
            (0..3).all(|a| lo.to_array()[a] <= p.to_array()[a] && p.to_array()[a] <= hi.to_array()[a])
        };
        let occ = |p: IVec3| {
            if inside(p) { vx_voxel::material_via_view(world, p) != 0 } else { outside_solid }
        };
        let mut n = 0;
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let p = IVec3::new(x, y, z);
                    if !occ(p) {
                        continue;
                    }
                    let nb = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];
                    n += u64::from(nb.iter().any(|&d| !occ(p + d)));
                }
            }
        }
        n
    }

    #[test]
    fn a_hand_made_world_has_the_hand_computed_surface() {
        // One 64³ chunk; a 3 × 3 × 3 solid cube at (10..13)³ and a lone voxel at (40, 40, 40):
        // 26 cube voxels have an empty neighbour (all but the centre), plus the lone voxel.
        let extent = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
        let src = |p: IVec3| -> MaterialId {
            let cube = (10..13).contains(&p.x) && (10..13).contains(&p.y) && (10..13).contains(&p.z);
            u16::from(cube || p == IVec3::new(40, 40, 40)) as MaterialId
        };
        let w = VoxelWorld::build(extent, &src).unwrap();
        let s = chunk_surface(&w, vx_voxel::ChunkKey::lod0(0, 0, 0)).unwrap();
        assert_eq!(s.surface, 27);
        assert_eq!(s.surface_outside_solid, 27);
        assert_eq!(s.nonempty_bricks, 2, "the cube lies in brick (1,1,1), the voxel in (5,5,5)");
        assert_eq!(s.unexposed_bricks, 0);
        assert_eq!(w.stats().surface_voxels, 27);
    }

    #[test]
    fn a_full_chunk_has_only_its_walls_as_surface() {
        // One full chunk of two materials: every voxel on the extent's walls is surface under
        // Table A (outside = empty): 64³ − 62³; none with outside = solid. Interior bricks
        // (6³ of 8³) have no surface voxel.
        let extent = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
        let src = |p: IVec3| -> MaterialId { if p.y < 20 { 1 } else { 2 } };
        let w = VoxelWorld::build(extent, &src).unwrap();
        let s = chunk_surface(&w, vx_voxel::ChunkKey::lod0(0, 0, 0)).unwrap();
        assert_eq!(s.surface, 64 * 64 * 64 - 62 * 62 * 62);
        assert_eq!(s.surface_outside_solid, 0);
        assert_eq!(s.nonempty_bricks, 512);
        assert_eq!(s.unexposed_bricks, 6 * 6 * 6);
    }

    #[test]
    fn surface_matches_brute_force_and_world_stats_on_the_tiny_world() {
        let w = crate::worlds::tiny_world();
        let jobs = JobSystem::new(2);
        let all = all_chunks(&w, &jobs);
        let total: u64 = all.iter().flatten().map(|c| c.surface).sum();
        let solid: u64 = all.iter().flatten().map(|c| c.surface_outside_solid).sum();
        assert_eq!(total, w.stats().surface_voxels);
        assert_eq!(total, brute(&w, false));
        assert_eq!(solid, brute(&w, true));
        assert!(solid < total);
        // Per-brick counts add up to the chunk totals.
        for c in all.iter().flatten() {
            if let Some(v) = &c.exposed_per_rank {
                assert_eq!(v.iter().map(|&x| x as u64).sum::<u64>(), c.surface);
            }
        }
        let uni = all.iter().flatten().filter(|c| c.uniform_chunk).count();
        assert_eq!(uni, 1);
    }

    #[test]
    fn occupied_columns_match_brute_force() {
        for w in [crate::worlds::tiny_world(), {
            // A sparse world: two voxels in one column and one in another, across chunks.
            let extent = Extent::from_chunks(IVec3::new(-1, -1, 0), [2, 2, 2]).unwrap();
            let pts = [IVec3::new(-3, -5, 70), IVec3::new(-3, 40, 70), IVec3::new(9, 0, 1)];
            let src = move |p: IVec3| -> MaterialId { u16::from(pts.contains(&p)) as MaterialId };
            VoxelWorld::build(extent, &src).unwrap()
        }] {
            let e = w.extent();
            let (lo, hi) = (e.min_voxel(), e.max_voxel());
            let mut n = 0;
            for z in lo.z..=hi.z {
                for x in lo.x..=hi.x {
                    n += u64::from(
                        (lo.y..=hi.y).any(|y| vx_voxel::material_via_view(&w, IVec3::new(x, y, z)) != 0),
                    );
                }
            }
            assert_eq!(occupied_columns(&w, &JobSystem::new(2)), n);
        }
    }
}
