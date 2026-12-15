//! Coarse "air graph": per coarse cell (CxCxC fine voxels) the 6-connected air components are
//! found by flood fill; graph nodes = components, edges = components of face-adjacent cells that
//! share air across the face (weight = centroid distance, integer millimetres for determinism).
//! Dijkstra from the listener gives path lengths to every node; per-source paths are then
//! string-pulled with line-of-sight ray casts on the fine grid.
use crate::grid::Grid;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const CS: i32 = 8; // coarse cell size in fine voxels

pub struct AirGraph {
    pub cx: i32, pub cy: i32, pub cz: i32,
    pub cell_first: Vec<u32>,       // first node index of each coarse cell (len cells+1)
    pub centroid: Vec<[f32; 3]>,    // node centroid (fine voxel units)
    pub adj_start: Vec<u32>, pub adj: Vec<(u32, u32)>, // CSR (neighbor, weight_mm)
    pub comp_of_voxel: Vec<u16>,    // per fine voxel: component index within its cell (u16::MAX = solid)
}

fn cell_components(g: &Grid, cx: i32, cy: i32, cz: i32, labels: &mut [u16], stack: &mut Vec<(i32, i32, i32)>) -> (usize, Vec<[f64; 4]>) {
    // labels: CS^3 local array; returns count and (sumx,sumy,sumz,n)
    for l in labels.iter_mut() { *l = u16::MAX; }
    let (x0, y0, z0) = (cx * CS, cy * CS, cz * CS);
    let li = |x: i32, y: i32, z: i32| ((z * CS + y) * CS + x) as usize;
    let mut ncomp = 0usize; let mut acc: Vec<[f64; 4]> = vec![];
    for z in 0..CS { for y in 0..CS { for x in 0..CS {
        if labels[li(x, y, z)] != u16::MAX || g.solid(x0 + x, y0 + y, z0 + z) { continue; }
        let id = ncomp as u16; ncomp += 1; acc.push([0.0; 4]);
        labels[li(x, y, z)] = id; stack.clear(); stack.push((x, y, z));
        while let Some((a, b, c)) = stack.pop() {
            let e = acc.last_mut().unwrap(); e[0] += (x0 + a) as f64 + 0.5; e[1] += (y0 + b) as f64 + 0.5; e[2] += (z0 + c) as f64 + 0.5; e[3] += 1.0;
            for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                let (p, q, r) = (a + dx, b + dy, c + dz);
                if p < 0 || q < 0 || r < 0 || p >= CS || q >= CS || r >= CS { continue; }
                if labels[li(p, q, r)] != u16::MAX || g.solid(x0 + p, y0 + q, z0 + r) { continue; }
                labels[li(p, q, r)] = id; stack.push((p, q, r));
            }
        }
    } } }
    (ncomp, acc)
}

impl AirGraph {
    pub fn build(g: &Grid) -> Self {
        let (cx, cy, cz) = (g.nx / CS, g.ny / CS, g.nz / CS);
        let ncell = (cx * cy * cz) as usize;
        let mut cell_first = Vec::with_capacity(ncell + 1); let mut centroid = vec![];
        let mut comp_of_voxel = vec![u16::MAX; (g.nx * g.ny * g.nz) as usize];
        let mut labels = vec![0u16; (CS * CS * CS) as usize]; let mut stack = vec![];
        for z in 0..cz { for y in 0..cy { for x in 0..cx {
            cell_first.push(centroid.len() as u32);
            let (n, acc) = cell_components(g, x, y, z, &mut labels, &mut stack);
            for a in acc.iter().take(n) { centroid.push([(a[0] / a[3]) as f32, (a[1] / a[3]) as f32, (a[2] / a[3]) as f32]); }
            for lz in 0..CS { for ly in 0..CS { for lx in 0..CS {
                let gi = (((z * CS + lz) * g.ny + (y * CS + ly)) * g.nx + (x * CS + lx)) as usize;
                comp_of_voxel[gi] = labels[((lz * CS + ly) * CS + lx) as usize];
            } } }
        } } }
        cell_first.push(centroid.len() as u32);
        let nn = centroid.len();
        // edges across +x,+y,+z faces
        let mut edges: Vec<(u32, u32)> = vec![];
        let vid = |x: i32, y: i32, z: i32| ((z * g.ny + y) * g.nx + x) as usize;
        let cidx = |x: i32, y: i32, z: i32| ((z * cy + y) * cx + x) as usize;
        for z in 0..cz { for y in 0..cy { for x in 0..cx {
            let base = cell_first[cidx(x, y, z)];
            for axis in 0..3 {
                let (nx_, ny_, nz_) = match axis { 0 => (x + 1, y, z), 1 => (x, y + 1, z), _ => (x, y, z + 1) };
                if nx_ >= cx || ny_ >= cy || nz_ >= cz { continue; }
                let nbase = cell_first[cidx(nx_, ny_, nz_)];
                let mut seen: Vec<(u16, u16)> = vec![];
                for u in 0..CS { for v in 0..CS {
                    let (a, b) = match axis {
                        0 => ([x * CS + CS - 1, y * CS + u, z * CS + v], [x * CS + CS, y * CS + u, z * CS + v]),
                        1 => ([x * CS + u, y * CS + CS - 1, z * CS + v], [x * CS + u, y * CS + CS, z * CS + v]),
                        _ => ([x * CS + u, y * CS + v, z * CS + CS - 1], [x * CS + u, y * CS + v, z * CS + CS]),
                    };
                    let la = comp_of_voxel[vid(a[0], a[1], a[2])]; let lb = comp_of_voxel[vid(b[0], b[1], b[2])];
                    if la != u16::MAX && lb != u16::MAX && !seen.contains(&(la, lb)) { seen.push((la, lb)); }
                } }
                for (la, lb) in seen { edges.push((base + la as u32, nbase + lb as u32)); }
            }
        } } }
        let mut deg = vec![0u32; nn + 1];
        for &(a, b) in &edges { deg[a as usize] += 1; deg[b as usize] += 1; }
        let mut adj_start = vec![0u32; nn + 1]; for i in 0..nn { adj_start[i + 1] = adj_start[i] + deg[i]; }
        let mut fillp = adj_start.clone(); let mut adj = vec![(0u32, 0u32); edges.len() * 2];
        for &(a, b) in &edges {
            let (ca, cb) = (centroid[a as usize], centroid[b as usize]);
            let w = (((ca[0] - cb[0]).powi(2) + (ca[1] - cb[1]).powi(2) + (ca[2] - cb[2]).powi(2)).sqrt() * 100.0).round() as u32; // 0.01 voxel units
            adj[fillp[a as usize] as usize] = (b, w); fillp[a as usize] += 1;
            adj[fillp[b as usize] as usize] = (a, w); fillp[b as usize] += 1;
        }
        AirGraph { cx, cy, cz, cell_first, centroid, adj_start, adj, comp_of_voxel }
    }
    pub fn node_at(&self, g: &Grid, p: [f64; 3]) -> Option<u32> {
        let v = [p[0] as i32, p[1] as i32, p[2] as i32];
        let l = self.comp_of_voxel[((v[2] * g.ny + v[1]) * g.nx + v[0]) as usize];
        if l == u16::MAX { return None; }
        let c = (((v[2] / CS) * self.cy + v[1] / CS) * self.cx + v[0] / CS) as usize;
        Some(self.cell_first[c] + l as u32)
    }
    /// Dijkstra from start; dist in 0.01 voxel units; parent pointers. Deterministic tie-break by node id.
    pub fn dijkstra(&self, start: u32, dist: &mut Vec<u32>, parent: &mut Vec<u32>) {
        let n = self.centroid.len();
        dist.clear(); dist.resize(n, u32::MAX); parent.clear(); parent.resize(n, u32::MAX);
        let mut h = BinaryHeap::new(); dist[start as usize] = 0; h.push(Reverse((0u32, start)));
        while let Some(Reverse((d, u))) = h.pop() {
            if d != dist[u as usize] { continue; }
            for k in self.adj_start[u as usize]..self.adj_start[u as usize + 1] {
                let (v, w) = self.adj[k as usize]; let nd = d + w;
                if nd < dist[v as usize] { dist[v as usize] = nd; parent[v as usize] = u; h.push(Reverse((nd, v))); }
            }
        }
    }
}

fn plen(p: &[[f64; 3]]) -> f64 { p.windows(2).map(|w| ((w[0][0] - w[1][0]).powi(2) + (w[0][1] - w[1][1]).powi(2) + (w[0][2] - w[1][2]).powi(2)).sqrt()).sum() }
pub fn path_len(p: &[[f64; 3]]) -> f64 { plen(p) }

/// Greedy string pulling + iterative vertex relaxation (binary search toward the chord) using LOS rays.
/// Returns (polyline, number of LOS queries).
pub fn string_pull(g: &Grid, pts: &[[f64; 3]], relax_iters: usize) -> (Vec<[f64; 3]>, usize) {
    let mut q = 0usize;
    let mut out = vec![pts[0]]; let mut i = 0;
    while i < pts.len() - 1 {
        let mut j = pts.len() - 1;
        while j > i + 1 { q += 1; if g.los(pts[i], pts[j]) { break; } j -= 1; }
        out.push(pts[j]); i = j;
    }
    for _ in 0..relax_iters {
        for k in 1..out.len().saturating_sub(1) {
            let (a, v, b) = (out[k - 1], out[k], out[k + 1]);
            // target: closest point to v on chord a-b
            let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]; let l2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
            let t = (((v[0] - a[0]) * ab[0] + (v[1] - a[1]) * ab[1] + (v[2] - a[2]) * ab[2]) / l2).clamp(0.0, 1.0);
            let tgt = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
            let (mut lo, mut hi) = (0.0f64, 1.0f64);
            for _ in 0..12 {
                let m = 0.5 * (lo + hi); let p = [v[0] + (tgt[0] - v[0]) * m, v[1] + (tgt[1] - v[1]) * m, v[2] + (tgt[2] - v[2]) * m];
                q += 2; if g.los(a, p) && g.los(p, b) { lo = m } else { hi = m }
            }
            out[k] = [v[0] + (tgt[0] - v[0]) * lo, v[1] + (tgt[1] - v[1]) * lo, v[2] + (tgt[2] - v[2]) * lo];
        }
    }
    (out, q)
}

pub fn cell_components_pub(g: &Grid, cx: i32, cy: i32, cz: i32, labels: &mut [u16], stack: &mut Vec<(i32, i32, i32)>) -> usize {
    cell_components(g, cx, cy, cz, labels, stack).0
}
