// Throwaway critic prototype (not for the repo). Report 01 idea N3: mass-conserving bake-back of a rigid
// fragment at rest: supersampled coverage (S^3 samples per fragment voxel), then per material the top-N_m
// world voxels by coverage (tie-break Morton, conflicts resolved in material order, occupied world voxels
// excluded). Measures: cost per fragment voxel, exact count conservation, IoU vs point-sampled re-rasterisation,
// and connectivity of the result (stray voxels would be re-detected as new fragments by report 03's L0).
use std::collections::VecDeque;

fn hash(mut x: u64) -> u64 { x = x.wrapping_add(0x9E3779B97F4A7C15); x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB); x ^ (x >> 31) }
fn part1by2(mut x: u64) -> u64 { x &= 0x1fffff; x = (x | x << 32) & 0x1f00000000ffff; x = (x | x << 16) & 0x1f0000ff0000ff; x = (x | x << 8) & 0x100f00f00f00f00f; x = (x | x << 4) & 0x10c30c30c30c30c3; x = (x | x << 2) & 0x1249249249249249; x }
fn morton(x: usize, y: usize, z: usize) -> u64 { part1by2(x as u64) | part1by2(y as u64) << 1 | part1by2(z as u64) << 2 }

struct Frag { d: [usize; 3], mat: Vec<u8> } // 0 empty, 1.. material
fn make_frag(d: [usize; 3], seed: u64) -> Frag {
    let mut mat = vec![0u8; d[0] * d[1] * d[2]];
    for z in 0..d[2] { for y in 0..d[1] { for x in 0..d[0] {
        // masonry: 2 materials (brick / mortar every 3rd layer and every 8th column), rough broken surface
        let edge = x.min(d[0] - 1 - x).min(y.min(d[1] - 1 - y)).min(z.min(d[2] - 1 - z));
        let h = hash(seed ^ (x as u64) << 40 ^ (y as u64) << 20 ^ z as u64);
        if edge == 0 && h % 100 < 35 { continue; }
        if edge == 1 && h % 100 < 10 { continue; }
        mat[x + d[0] * (y + d[1] * z)] = if y % 3 == 0 || (x + 4 * ((y / 3) & 1)) % 8 == 0 { 2 } else { 1 };
    }}}
    // an extracted fragment is one 6-connected component (report 03 L0): keep only the largest component
    let n = d[0] * d[1] * d[2]; let mut lab = vec![0u32; n]; let mut best = (0usize, 0u32); let mut next = 0u32;
    for s0 in 0..n { if mat[s0] == 0 || lab[s0] != 0 { continue; } next += 1; let mut q = vec![s0]; lab[s0] = next; let mut cnt = 0;
        while let Some(i) = q.pop() { cnt += 1; let (x, y, z) = (i % d[0], (i / d[0]) % d[1], i / (d[0] * d[1]));
            let mut nb = Vec::with_capacity(6);
            if x > 0 { nb.push(i - 1) } if x + 1 < d[0] { nb.push(i + 1) } if y > 0 { nb.push(i - d[0]) } if y + 1 < d[1] { nb.push(i + d[0]) } if z > 0 { nb.push(i - d[0] * d[1]) } if z + 1 < d[2] { nb.push(i + d[0] * d[1]) }
            for j in nb { if mat[j] != 0 && lab[j] == 0 { lab[j] = next; q.push(j); } } }
        if cnt > best.0 { best = (cnt, next); } }
    for i in 0..n { if lab[i] != best.1 { mat[i] = 0; } }
    Frag { d, mat }
}

fn quat(seed: u64) -> [[f64; 3]; 3] {
    let u = |k: u64| (hash(seed * 7 + k) >> 11) as f64 / (1u64 << 53) as f64;
    let (u1, u2, u3) = (u(1), u(2), u(3));
    let (a, b) = ((1.0 - u1).sqrt(), u1.sqrt());
    let q = [a * (2.0 * std::f64::consts::PI * u2).sin(), a * (2.0 * std::f64::consts::PI * u2).cos(), b * (2.0 * std::f64::consts::PI * u3).sin(), b * (2.0 * std::f64::consts::PI * u3).cos()];
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    [[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
     [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
     [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)]]
}

fn main() {
    let sizes: [[usize; 3]; 4] = [[12, 12, 12], [48, 32, 12], [96, 64, 20], [192, 192, 38]];
    println!("{{\"note\":\"one core, f64 transforms, dense local coverage grid\"}}");
    for (si, d) in sizes.iter().enumerate() {
        for &ss in &[1usize, 2, 4] {
            for rot in 0..3u64 {
                let f = make_frag(*d, 1000 + si as u64);
                let r = quat(rot + 17 * si as u64 + 1);
                let c = [d[0] as f64 / 2.0, d[1] as f64 / 2.0, d[2] as f64 / 2.0];
                let n_mat = [0usize, f.mat.iter().filter(|&&m| m == 1).count(), f.mat.iter().filter(|&&m| m == 2).count()];
                let n_tot = n_mat[1] + n_mat[2];
                let src_comps = { let n = d[0] * d[1] * d[2]; let mut seen = vec![false; n]; let mut nc = 0usize; for s0 in 0..n { if f.mat[s0] == 0 || seen[s0] { continue; } nc += 1; let mut q = vec![s0]; seen[s0] = true;
                    while let Some(i) = q.pop() { let (x, y, z) = (i % d[0], (i / d[0]) % d[1], i / (d[0] * d[1]));
                        let mut nb = Vec::with_capacity(6);
                        if x > 0 { nb.push(i - 1) } if x + 1 < d[0] { nb.push(i + 1) } if y > 0 { nb.push(i - d[0]) } if y + 1 < d[1] { nb.push(i + d[0]) } if z > 0 { nb.push(i - d[0] * d[1]) } if z + 1 < d[2] { nb.push(i + d[0] * d[1]) }
                        for j in nb { if f.mat[j] != 0 && !seen[j] { seen[j] = true; q.push(j); } } } } nc };
                // world AABB of the rotated fragment, then drop it so that its lowest point sits at world y = 0.3 voxel (ground y < 0)
                let tf = |p: [f64; 3]| -> [f64; 3] { let q = [p[0] - c[0], p[1] - c[1], p[2] - c[2]]; [r[0][0] * q[0] + r[0][1] * q[1] + r[0][2] * q[2], r[1][0] * q[0] + r[1][1] * q[1] + r[1][2] * q[2], r[2][0] * q[0] + r[2][1] * q[1] + r[2][2] * q[2]] };
                let mut lo = [f64::INFINITY; 3]; let mut hi = [f64::NEG_INFINITY; 3];
                for &cx in &[0.0, d[0] as f64] { for &cy in &[0.0, d[1] as f64] { for &cz in &[0.0, d[2] as f64] { let p = tf([cx, cy, cz]); for a in 0..3 { lo[a] = lo[a].min(p[a]); hi[a] = hi[a].max(p[a]); } } } }
                let off = [0.37 - lo[0] + 2.0, 0.3 - lo[1], 0.61 - lo[2] + 2.0];
                let g = [(hi[0] - lo[0]) as usize + 6, (hi[1] - lo[1]) as usize + 4, (hi[2] - lo[2]) as usize + 6];
                let gi = |x: usize, y: usize, z: usize| x + g[0] * (y + g[1] * z);
                let ng = g[0] * g[1] * g[2];
                let t0 = std::time::Instant::now();
                let mut cov = vec![[0u16; 2]; ng];
                let inv_ss = 1.0 / ss as f64;
                for z in 0..d[2] { for y in 0..d[1] { for x in 0..d[0] {
                    let m = f.mat[x + d[0] * (y + d[1] * z)]; if m == 0 { continue; }
                    for sz in 0..ss { for sy in 0..ss { for sx in 0..ss {
                        let p = tf([x as f64 + (sx as f64 + 0.5) * inv_ss, y as f64 + (sy as f64 + 0.5) * inv_ss, z as f64 + (sz as f64 + 0.5) * inv_ss]);
                        let w = [p[0] + off[0], p[1] + off[1], p[2] + off[2]];
                        if w[1] < 0.0 { continue; }
                        let (ix, iy, iz) = (w[0] as usize, w[1] as usize, w[2] as usize);
                        cov[gi(ix, iy, iz)][m as usize - 1] += 1;
                    }}}
                }}}
                let t_cov = t0.elapsed().as_secs_f64();
                let t1 = std::time::Instant::now();
                let mut taken = vec![0u8; ng];
                for m in 1..=2usize {
                    let mut cand: Vec<(u16, u64, u32)> = Vec::new();
                    for z in 0..g[2] { for y in 0..g[1] { for x in 0..g[0] { let i = gi(x, y, z); let cv = cov[i][m - 1]; if cv > 0 && taken[i] == 0 { cand.push((cv, morton(x, y, z), i as u32)); } } } }
                    cand.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
                    let mut need = n_mat[m];
                    for (_, _, i) in &cand { if need == 0 { break; } taken[*i as usize] = m as u8; need -= 1; }
                    // if coverage candidates run out (conflicts), grow into empty neighbours of taken voxels in Morton order
                    if need > 0 {
                        let mut extra: Vec<(u64, usize)> = Vec::new();
                        for z in 1..g[2] - 1 { for y in 0..g[1] - 1 { for x in 1..g[0] - 1 { let i = gi(x, y, z); if taken[i] == 0 && (taken[i - 1] != 0 || taken[i + 1] != 0 || taken[i + g[0]] != 0 || (y > 0 && taken[i - g[0]] != 0) || taken[i - g[0] * g[1]] != 0 || taken[i + g[0] * g[1]] != 0) { extra.push((morton(x, y, z), i)); } } } }
                        extra.sort_unstable();
                        for (_, i) in extra { if need == 0 { break; } taken[i] = m as u8; need -= 1; }
                    }
                    assert_eq!(need, 0, "could not place material {}", m);
                }
                let t_sel = t1.elapsed().as_secs_f64();
                let got = [taken.iter().filter(|&&m| m == 1).count(), taken.iter().filter(|&&m| m == 2).count()];
                assert_eq!(got, [n_mat[1], n_mat[2]]);
                // point-sampled (nearest-centre) re-rasterisation: world voxel occupied if its centre maps into an occupied fragment voxel
                let rt = [[r[0][0], r[1][0], r[2][0]], [r[0][1], r[1][1], r[2][1]], [r[0][2], r[1][2], r[2][2]]];
                let mut pt = vec![0u8; ng]; let mut n_pt = 0usize;
                for z in 0..g[2] { for y in 0..g[1] { for x in 0..g[0] {
                    let w = [x as f64 + 0.5 - off[0], y as f64 + 0.5 - off[1], z as f64 + 0.5 - off[2]];
                    let l = [rt[0][0] * w[0] + rt[0][1] * w[1] + rt[0][2] * w[2] + c[0], rt[1][0] * w[0] + rt[1][1] * w[1] + rt[1][2] * w[2] + c[1], rt[2][0] * w[0] + rt[2][1] * w[1] + rt[2][2] * w[2] + c[2]];
                    if l.iter().any(|&q| q < 0.0) { continue; }
                    let (lx, ly, lz) = (l[0] as usize, l[1] as usize, l[2] as usize);
                    if lx >= d[0] || ly >= d[1] || lz >= d[2] { continue; }
                    let m = f.mat[lx + d[0] * (ly + d[1] * lz)]; if m != 0 { pt[gi(x, y, z)] = m; n_pt += 1; }
                }}}
                let inter = (0..ng).filter(|&i| taken[i] != 0 && pt[i] != 0).count();
                let uni = (0..ng).filter(|&i| taken[i] != 0 || pt[i] != 0).count();
                let mat_agree = (0..ng).filter(|&i| taken[i] != 0 && taken[i] == pt[i]).count();
                // 6-connected components of the baked set (ground y<0 counts as an anchor for voxels at y==0)
                let mut comp = vec![u32::MAX; ng]; let mut sizes_c: Vec<usize> = Vec::new(); let mut grounded: Vec<bool> = Vec::new();
                for s in 0..ng { if taken[s] == 0 || comp[s] != u32::MAX { continue; }
                    let id = sizes_c.len() as u32; let mut q = VecDeque::new(); q.push_back(s); comp[s] = id; let mut n = 0; let mut gr = false;
                    while let Some(i) = q.pop_front() { n += 1; let (x, y, z) = (i % g[0], (i / g[0]) % g[1], i / (g[0] * g[1])); if y == 0 { gr = true; }
                        let mut nb = Vec::with_capacity(6);
                        if x > 0 { nb.push(i - 1) } if x + 1 < g[0] { nb.push(i + 1) } if y > 0 { nb.push(i - g[0]) } if y + 1 < g[1] { nb.push(i + g[0]) } if z > 0 { nb.push(i - g[0] * g[1]) } if z + 1 < g[2] { nb.push(i + g[0] * g[1]) }
                        for j in nb { if taken[j] != 0 && comp[j] == u32::MAX { comp[j] = id; q.push_back(j); } } }
                    sizes_c.push(n); grounded.push(gr);
                }
                let pt_comps = { let mut seen = vec![false; ng]; let mut nc = 0usize; for s0 in 0..ng { if pt[s0] == 0 || seen[s0] { continue; } nc += 1; let mut q = vec![s0]; seen[s0] = true;
                    while let Some(i) = q.pop() { let (x, y, z) = (i % g[0], (i / g[0]) % g[1], i / (g[0] * g[1]));
                        let mut nb = Vec::with_capacity(6);
                        if x > 0 { nb.push(i - 1) } if x + 1 < g[0] { nb.push(i + 1) } if y > 0 { nb.push(i - g[0]) } if y + 1 < g[1] { nb.push(i + g[0]) } if z > 0 { nb.push(i - g[0] * g[1]) } if z + 1 < g[2] { nb.push(i + g[0] * g[1]) }
                        for j in nb { if pt[j] != 0 && !seen[j] { seen[j] = true; q.push(j); } } } } nc };
                let largest = *sizes_c.iter().max().unwrap();
                let stray = n_tot - largest;
                let floating_comps = sizes_c.iter().zip(&grounded).filter(|(_, &g)| !g).count();
                println!("{{\"frag\":[{},{},{}],\"voxels\":{},\"ss\":{},\"rot\":{},\"coverage_ms\":{:.2},\"select_ms\":{:.2},\"ns_per_voxel\":{:.0},\"counts_exact\":true,\"pointsample_count_err_pct\":{:.2},\"iou_vs_pointsample\":{:.4},\"material_agree_frac\":{:.4},\"components_6c\":{},\"stray_voxels\":{},\"ungrounded_components\":{},\"pointsample_components_6c\":{},\"source_components_6c\":{}}}",
                    d[0], d[1], d[2], n_tot, ss, rot, t_cov * 1e3, t_sel * 1e3, (t_cov + t_sel) * 1e9 / n_tot as f64,
                    100.0 * (n_pt as f64 - n_tot as f64) / n_tot as f64, inter as f64 / uni as f64, mat_agree as f64 / n_tot as f64, sizes_c.len(), stray, floating_comps, pt_comps, src_comps);
            }
        }
    }
}
