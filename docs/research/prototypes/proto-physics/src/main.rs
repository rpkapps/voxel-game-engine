// Throwaway prototype for research report 03 (physics & destruction).
// Measures, on CPU:
//   (1) bit-parallel brick-component labelling + brick-component graph connectivity vs scalar voxel BFS
//   (2) bit-plane popcount moments (mass properties) vs naive loop
//   (3) RBSM-style 6-DOF bond-graph structural solve (PCG, block-Jacobi) on the brick-component graph
// Bit layout inside a brick: word z (0..8), bit x + 8*y.  Voxel = 2.5 cm.
use std::collections::HashMap;
use std::time::Instant;

const VS: f64 = 0.025;
const RHO: f64 = 2400.0; // concrete, kg/m^3 (assumption)
const GRAV: f64 = 9.81;
const E_MOD: f64 = 30e9; // Pa (assumption: normal concrete)
const NU: f64 = 0.2;
const F_T: f64 = 3.0e6; // tensile strength, Pa (Wikipedia table: 2-5 MPa)
const F_C: f64 = 30.0e6; // compressive strength, Pa (17-70 MPa)
const COH: f64 = 6.0e6; // cohesion for shear (ASSUMPTION)
const MU: f64 = 0.6; // friction coefficient (ASSUMPTION)

type Brick = [u64; 8];

struct World {
    nbx: usize,
    nby: usize,
    nbz: usize,
    bricks: Vec<Brick>,
}

impl World {
    fn new(nx: usize, ny: usize, nz: usize) -> Self {
        let (nbx, nby, nbz) = (nx / 8, ny / 8, nz / 8);
        World { nbx, nby, nbz, bricks: vec![[0; 8]; nbx * nby * nbz] }
    }
    #[inline]
    fn bidx(&self, bx: usize, by: usize, bz: usize) -> usize {
        bx + self.nbx * (by + self.nby * bz)
    }
    #[inline]
    fn get(&self, x: usize, y: usize, z: usize) -> bool {
        let b = &self.bricks[self.bidx(x >> 3, y >> 3, z >> 3)];
        (b[z & 7] >> ((x & 7) + 8 * (y & 7))) & 1 != 0
    }
    fn fill_box(&mut self, lo: [usize; 3], hi: [usize; 3], val: bool) {
        for z in lo[2]..hi[2] {
            for y in lo[1]..hi[1] {
                for x in lo[0]..hi[0] {
                    let bi = self.bidx(x >> 3, y >> 3, z >> 3);
                    let m = 1u64 << ((x & 7) + 8 * (y & 7));
                    if val { self.bricks[bi][z & 7] |= m } else { self.bricks[bi][z & 7] &= !m }
                }
            }
        }
    }
    fn clear_sphere(&mut self, c: [f64; 3], r: f64) -> (usize, Vec<usize>) {
        let mut removed = 0;
        let mut dirty = Vec::new();
        let lo = |v: f64| ((v - r).floor().max(0.0)) as usize;
        let (x0, y0, z0) = (lo(c[0]), lo(c[1]), lo(c[2]));
        let (x1, y1, z1) = ((c[0] + r).ceil() as usize, (c[1] + r).ceil() as usize, (c[2] + r).ceil() as usize);
        for z in z0..=z1.min(self.nbz * 8 - 1) {
            for y in y0..=y1.min(self.nby * 8 - 1) {
                for x in x0..=x1.min(self.nbx * 8 - 1) {
                    let d = [x as f64 + 0.5 - c[0], y as f64 + 0.5 - c[1], z as f64 + 0.5 - c[2]];
                    if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= r * r && self.get(x, y, z) {
                        let bi = self.bidx(x >> 3, y >> 3, z >> 3);
                        self.bricks[bi][z & 7] &= !(1u64 << ((x & 7) + 8 * (y & 7)));
                        removed += 1;
                        dirty.push(bi);
                    }
                }
            }
        }
        dirty.sort_unstable();
        dirty.dedup();
        (removed, dirty)
    }
    fn count(&self) -> u64 {
        self.bricks.iter().map(|b| b.iter().map(|w| w.count_ones() as u64).sum::<u64>()).sum()
    }
}

// ---------------------------------------------------------------- bit-parallel brick ops
#[inline]
fn dilate_within(s: &Brick, m: &Brick) -> Brick {
    let mut o = [0u64; 8];
    for z in 0..8 {
        let w = s[z];
        let mut d = w | ((w << 1) & 0xFEFE_FEFE_FEFE_FEFE) | ((w >> 1) & 0x7F7F_7F7F_7F7F_7F7F) | (w << 8) | (w >> 8);
        if z > 0 { d |= s[z - 1]; }
        if z < 7 { d |= s[z + 1]; }
        o[z] = d & m[z];
    }
    o
}

/// 6-connected components of a brick mask. Returns (component masks, total dilation iterations).
fn brick_components(m: &Brick) -> (Vec<Brick>, u32) {
    let mut rest = *m;
    let mut out = Vec::new();
    let mut iters = 0;
    loop {
        let z = match rest.iter().position(|&w| w != 0) { Some(z) => z, None => break };
        let mut s = [0u64; 8];
        s[z] = rest[z] & rest[z].wrapping_neg();
        loop {
            let n = dilate_within(&s, &rest);
            iters += 1;
            if n == s { break; }
            s = n;
        }
        for k in 0..8 { rest[k] &= !s[k]; }
        out.push(s);
    }
    (out, iters)
}

/// Face masks: 0:-x 1:+x 2:-y 3:+y 4:-z 5:+z. Index inside the face: (u + 8 v) with
/// x-faces: (y,z); y-faces: (x,z); z-faces: (x,y).
#[inline]
fn face(c: &Brick, f: usize) -> u64 {
    match f {
        0 | 1 => {
            let sh = if f == 0 { 0 } else { 7 };
            let mut r = 0u64;
            for z in 0..8 {
                let v = (c[z] >> sh) & 0x0101_0101_0101_0101;
                r |= ((v.wrapping_mul(0x0102_0408_1020_4080) >> 56) & 0xFF) << (8 * z);
            }
            r
        }
        2 | 3 => {
            let sh = if f == 2 { 0 } else { 56 };
            let mut r = 0u64;
            for z in 0..8 { r |= ((c[z] >> sh) & 0xFF) << (8 * z); }
            r
        }
        4 => c[0],
        _ => c[7],
    }
}

fn face_naive(c: &Brick, f: usize) -> u64 {
    let mut r = 0u64;
    for v in 0..8 {
        for u in 0..8 {
            let (x, y, z) = match f {
                0 => (0, u, v), 1 => (7, u, v), 2 => (u, 0, v), 3 => (u, 7, v), 4 => (u, v, 0), _ => (u, v, 7),
            };
            if (c[z] >> (x + 8 * y)) & 1 != 0 { r |= 1 << (u + 8 * v); }
        }
    }
    r
}

// ---------------------------------------------------------------- moments
fn plane_masks() -> [[Brick; 3]; 3] {
    // [axis][bit k] -> mask of voxels whose coordinate along axis has bit k set
    let mut p = [[[0u64; 8]; 3]; 3];
    for z in 0..8 { for y in 0..8 { for x in 0..8 {
        let c = [x, y, z];
        for a in 0..3 { for k in 0..3 {
            if (c[a] >> k) & 1 != 0 { p[a][k][z] |= 1 << (x + 8 * y); }
        }}
    }}}
    p
}

#[inline]
fn pc_and(a: &Brick, b: &Brick) -> u64 {
    let mut s = 0u64;
    for z in 0..8 { s += (a[z] & b[z]).count_ones() as u64; }
    s
}
#[inline]
fn pc_and3(a: &Brick, b: &Brick, c: &Brick) -> u64 {
    let mut s = 0u64;
    for z in 0..8 { s += (a[z] & b[z] & c[z]).count_ones() as u64; }
    s
}

/// count, first moments S_a, second moments S_ab (a<=b) via bit planes (all integer, exact).
/// `pm` = precomputed product masks: [pair][j][k] = P[a][j] & P[b][k].
fn product_masks(p: &[[Brick; 3]; 3]) -> Vec<[[Brick; 3]; 3]> {
    let pairs = [(0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 2)];
    pairs.iter().map(|&(a, b)| {
        let mut t = [[[0u64; 8]; 3]; 3];
        for j in 0..3 { for k in 0..3 { for z in 0..8 { t[j][k][z] = p[a][j][z] & p[b][k][z]; } } }
        t
    }).collect()
}
fn moments_bitplane(m: &Brick, p: &[[Brick; 3]; 3], pm: &[[[Brick; 3]; 3]]) -> (u64, [u64; 3], [u64; 6]) {
    let n: u64 = m.iter().map(|w| w.count_ones() as u64).sum();
    let mut s1 = [0u64; 3];
    for a in 0..3 { for k in 0..3 { s1[a] += pc_and(m, &p[a][k]) << k; } }
    let mut s2 = [0u64; 6];
    for (i, t) in pm.iter().enumerate() {
        let mut acc = 0u64;
        for j in 0..3 { for k in 0..3 { acc += pc_and(m, &t[j][k]) << (j + k); } }
        s2[i] = acc;
    }
    let _ = pc_and3;
    (n, s1, s2)
}

fn moments_naive(m: &Brick) -> (u64, [u64; 3], [u64; 6]) {
    let mut n = 0; let mut s1 = [0u64; 3]; let mut s2 = [0u64; 6];
    for z in 0..8u64 { for y in 0..8u64 { for x in 0..8u64 {
        if (m[z as usize] >> (x + 8 * y)) & 1 != 0 {
            n += 1; s1[0] += x; s1[1] += y; s1[2] += z;
            s2[0] += x * x; s2[1] += y * y; s2[2] += z * z; s2[3] += x * y; s2[4] += x * z; s2[5] += y * z;
        }
    }}}
    (n, s1, s2)
}

// ---------------------------------------------------------------- brick-component graph
#[derive(Clone)]
struct Node { brick: usize, mask: Brick, mass: f64, com: [f64; 3], anchor: bool, cell: [usize; 3] }

#[derive(Clone)]
struct Edge {
    a: usize, b: usize, axis: usize, // face normal axis (b is on + side of a)
    fmask: u64, // contact voxel-face mask in face coordinates
    plane: f64, // coordinate of the interface plane (m)
    origin: [f64; 2], // world (u,v) origin of face coords (m)
    area: f64, c: [f64; 3], kn: f64, ks: f64,
    kth: [[f64; 3]; 3],
    pts: Vec<[f32; 2]>, // generic sample points (u,v world m); empty => use fmask
}

struct Graph { nodes: Vec<Node>, edges: Vec<Edge>, node_of_brick: Vec<u32>, ncomp_of_brick: Vec<u8> }

fn uv_axes(axis: usize) -> (usize, usize) { match axis { 0 => (1, 2), 1 => (0, 2), _ => (0, 1) } }

fn build_graph(w: &World, comps: &[Vec<Brick>]) -> Graph {
    let mut nodes = Vec::new();
    let mut node_of_brick = vec![u32::MAX; w.bricks.len()];
    let mut ncomp = vec![0u8; w.bricks.len()];
    for bz in 0..w.nbz { for by in 0..w.nby { for bx in 0..w.nbx {
        let bi = w.bidx(bx, by, bz);
        if comps[bi].is_empty() { continue; }
        node_of_brick[bi] = nodes.len() as u32;
        ncomp[bi] = comps[bi].len() as u8;
        for c in &comps[bi] {
            let (n, s1, _) = moments_naive(c);
            let mass = n as f64 * VS * VS * VS * RHO;
            let com = [
                (bx as f64 * 8.0 + s1[0] as f64 / n as f64 + 0.5) * VS,
                (by as f64 * 8.0 + s1[1] as f64 / n as f64 + 0.5) * VS,
                (bz as f64 * 8.0 + s1[2] as f64 / n as f64 + 0.5) * VS,
            ];
            // anchor: touches foundation layer (brick row 0)
            let anchor = by == 0;
            nodes.push(Node { brick: bi, mask: *c, mass, com, anchor, cell: [bx, by, bz] });
        }
    }}}
    let gmod = E_MOD / (2.0 * (1.0 + NU));
    let mut edges = Vec::new();
    for bz in 0..w.nbz { for by in 0..w.nby { for bx in 0..w.nbx {
        let bi = w.bidx(bx, by, bz);
        if node_of_brick[bi] == u32::MAX { continue; }
        let bc = [bx, by, bz];
        for axis in 0..3 {
            let mut nc = bc; nc[axis] += 1;
            if nc[0] >= w.nbx || nc[1] >= w.nby || nc[2] >= w.nbz { continue; }
            let bj = w.bidx(nc[0], nc[1], nc[2]);
            if node_of_brick[bj] == u32::MAX { continue; }
            for (ia, ca) in comps[bi].iter().enumerate() {
                let fa = face(ca, 2 * axis + 1);
                if fa == 0 { continue; }
                for (ib, cb) in comps[bj].iter().enumerate() {
                    let fm = fa & face(cb, 2 * axis);
                    if fm == 0 { continue; }
                    let a = node_of_brick[bi] as usize + ia;
                    let b = node_of_brick[bj] as usize + ib;
                    let plane = (nc[axis] * 8) as f64 * VS;
                    let (ua, va) = uv_axes(axis);
                    let origin = [(bc[ua] * 8) as f64 * VS, (bc[va] * 8) as f64 * VS];
                    // face integrals from sample points (voxel-face centres)
                    let npts = fm.count_ones() as f64;
                    let area = npts * VS * VS;
                    let mut cu = 0.0; let mut cv = 0.0;
                    let mut bits = fm;
                    while bits != 0 { let t = bits.trailing_zeros() as usize; bits &= bits - 1;
                        cu += origin[0] + ((t & 7) as f64 + 0.5) * VS; cv += origin[1] + ((t >> 3) as f64 + 0.5) * VS; }
                    cu /= npts; cv /= npts;
                    let mut c = [0.0; 3]; c[axis] = plane; c[ua] = cu; c[va] = cv;
                    let h = (nodes[b].com[axis] - nodes[a].com[axis]).abs().max(VS);
                    let kn = E_MOD / h; let ks = gmod / h;
                    let dg = { let mut d = [ks; 3]; d[axis] = kn; d };
                    // kth = -sum [r]x D [r]x * a
                    let mut kth = [[0.0; 3]; 3];
                    let mut bits = fm;
                    while bits != 0 { let t = bits.trailing_zeros() as usize; bits &= bits - 1;
                        let mut r = [0.0; 3];
                        r[ua] = origin[0] + ((t & 7) as f64 + 0.5) * VS - cu;
                        r[va] = origin[1] + ((t >> 3) as f64 + 0.5) * VS - cv;
                        let rx = [[0.0, -r[2], r[1]], [r[2], 0.0, -r[0]], [-r[1], r[0], 0.0]];
                        for i in 0..3 { for j in 0..3 {
                            let mut s = 0.0;
                            for k in 0..3 { s += rx[i][k] * dg[k] * rx[k][j]; }
                            kth[i][j] -= s * VS * VS;
                        }}
                    }
                    edges.push(Edge { a, b, axis, fmask: fm, plane, origin, area, c, kn, ks, kth, pts: Vec::new() });
                }
            }
        }
    }}}
    Graph { nodes, edges, node_of_brick, ncomp_of_brick: ncomp }
}

fn connectivity(g: &Graph) -> Vec<bool> {
    let n = g.nodes.len();
    let mut adj_start = vec![0u32; n + 1];
    for e in &g.edges { adj_start[e.a + 1] += 1; adj_start[e.b + 1] += 1; }
    for i in 0..n { adj_start[i + 1] += adj_start[i]; }
    let mut fill = adj_start.clone();
    let mut adj = vec![0u32; adj_start[n] as usize];
    for e in &g.edges {
        adj[fill[e.a] as usize] = e.b as u32; fill[e.a] += 1;
        adj[fill[e.b] as usize] = e.a as u32; fill[e.b] += 1;
    }
    let mut seen = vec![false; n];
    let mut q: Vec<u32> = Vec::new();
    for (i, nd) in g.nodes.iter().enumerate() { if nd.anchor { seen[i] = true; q.push(i as u32); } }
    let mut h = 0;
    while h < q.len() {
        let i = q[h] as usize; h += 1;
        for k in adj_start[i]..adj_start[i + 1] {
            let j = adj[k as usize] as usize;
            if !seen[j] { seen[j] = true; q.push(j as u32); }
        }
    }
    seen
}

fn scalar_bfs(w: &World, nx: usize, ny: usize, nz: usize) -> u64 {
    // visit all solid voxels reachable from y<8 solid voxels, 6-connected, plain queue
    let mut vis = vec![0u64; (nx * ny * nz + 63) / 64];
    let idx = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
    let mut q: Vec<u32> = Vec::new();
    let pack = |x: usize, y: usize, z: usize| (x | (y << 10) | (z << 20)) as u32;
    for z in 0..nz { for y in 0..8 { for x in 0..nx {
        if w.get(x, y, z) { let i = idx(x, y, z); vis[i >> 6] |= 1 << (i & 63); q.push(pack(x, y, z)); }
    }}}
    let mut h = 0usize;
    while h < q.len() {
        let p = q[h] as usize; h += 1;
        let (x, y, z) = (p & 1023, (p >> 10) & 1023, p >> 20);
        let nb = [(x.wrapping_sub(1), y, z), (x + 1, y, z), (x, y.wrapping_sub(1), z), (x, y + 1, z), (x, y, z.wrapping_sub(1)), (x, y, z + 1)];
        for &(a, b, c) in &nb {
            if a >= nx || b >= ny || c >= nz { continue; }
            if !w.get(a, b, c) { continue; }
            let i = idx(a, b, c);
            if vis[i >> 6] >> (i & 63) & 1 != 0 { continue; }
            vis[i >> 6] |= 1 << (i & 63);
            q.push(pack(a, b, c));
        }
    }
    q.len() as u64
}

// ---------------------------------------------------------------- structural solve (RBSM, 6 DOF/node)
#[inline]
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }

/// relative displacement at face centroid (j minus i) and relative rotation
#[inline]
fn edge_kinematics(e: &Edge, ni: &Node, nj: &Node, x: &[f64]) -> ([f64; 3], [f64; 3]) {
    let (ui, ti) = ([x[6 * e.a], x[6 * e.a + 1], x[6 * e.a + 2]], [x[6 * e.a + 3], x[6 * e.a + 4], x[6 * e.a + 5]]);
    let (uj, tj) = ([x[6 * e.b], x[6 * e.b + 1], x[6 * e.b + 2]], [x[6 * e.b + 3], x[6 * e.b + 4], x[6 * e.b + 5]]);
    let ri = [e.c[0] - ni.com[0], e.c[1] - ni.com[1], e.c[2] - ni.com[2]];
    let rj = [e.c[0] - nj.com[0], e.c[1] - nj.com[1], e.c[2] - nj.com[2]];
    let a = cross(ti, ri); let b = cross(tj, rj);
    let dc = [uj[0] + b[0] - ui[0] - a[0], uj[1] + b[1] - ui[1] - a[1], uj[2] + b[2] - ui[2] - a[2]];
    let om = [tj[0] - ti[0], tj[1] - ti[1], tj[2] - ti[2]];
    (dc, om)
}

fn matvec(g: &Graph, x: &[f64], y: &mut [f64], fixed: &[bool]) {
    y.iter_mut().for_each(|v| *v = 0.0);
    for e in &g.edges {
        let (ni, nj) = (&g.nodes[e.a], &g.nodes[e.b]);
        let (dc, om) = edge_kinematics(e, ni, nj, x);
        let mut t = [e.ks * dc[0] * e.area, e.ks * dc[1] * e.area, e.ks * dc[2] * e.area];
        t[e.axis] = e.kn * dc[e.axis] * e.area;
        let mut mc = [0.0; 3];
        for i in 0..3 { for j in 0..3 { mc[i] += e.kth[i][j] * om[j]; } }
        let ri = [e.c[0] - ni.com[0], e.c[1] - ni.com[1], e.c[2] - ni.com[2]];
        let rj = [e.c[0] - nj.com[0], e.c[1] - nj.com[1], e.c[2] - nj.com[2]];
        let mi = cross(ri, t); let mj = cross(rj, t);
        // y = grad E = -(internal forces)
        for k in 0..3 {
            y[6 * e.a + k] -= t[k];
            y[6 * e.a + 3 + k] -= mi[k] + mc[k];
            y[6 * e.b + k] += t[k];
            y[6 * e.b + 3 + k] += mj[k] + mc[k];
        }
    }
    for (i, &f) in fixed.iter().enumerate() { if f { for k in 0..6 { y[6 * i + k] = 0.0; } } }
}

fn chol6(a: &[[f64; 6]; 6]) -> [[f64; 6]; 6] {
    let mut l = [[0.0; 6]; 6];
    for i in 0..6 { for j in 0..=i {
        let mut s = a[i][j];
        for k in 0..j { s -= l[i][k] * l[j][k]; }
        if i == j { l[i][i] = s.max(1e-30).sqrt(); } else { l[i][j] = s / l[j][j]; }
    }}
    l
}
fn chol6_solve(l: &[[f64; 6]; 6], b: &[f64]) -> [f64; 6] {
    let mut y = [0.0; 6];
    for i in 0..6 { let mut s = b[i]; for k in 0..i { s -= l[i][k] * y[k]; } y[i] = s / l[i][i]; }
    let mut x = [0.0; 6];
    for i in (0..6).rev() { let mut s = y[i]; for k in i + 1..6 { s -= l[k][i] * x[k]; } x[i] = s / l[i][i]; }
    x
}

/// Local 12x12 stiffness of one edge (probing the matrix-free operator; setup only).
fn edge_k(e: &Edge, ni: &Node, nj: &Node) -> [[f64; 12]; 12] {
    let mut k = [[0.0; 12]; 12];
    let mut le = e.clone(); le.a = 0; le.b = 1;
    let nodes = vec![ni.clone(), nj.clone()];
    let g1 = Graph { nodes, edges: vec![le], node_of_brick: Vec::new(), ncomp_of_brick: Vec::new() };
    let nofix = [false, false];
    let mut x = [0.0; 12]; let mut y = [0.0; 12];
    for c in 0..12 {
        x[c] = 1.0; matvec(&g1, &x, &mut y, &nofix); x[c] = 0.0;
        for r in 0..12 { k[r][c] = y[r]; }
    }
    k
}

struct Precond {
    bj: Vec<[[f64; 6]; 6]>, // Cholesky of diagonal blocks
    omega: f64,
    // coarse space (rigid modes per chunk aggregate)
    agg_of: Vec<u32>, agg_ctr: Vec<[f64; 3]>, nagg: usize,
    kc_l: Vec<f64>, // dense Cholesky factor, nc x nc row-major lower
    mode: u8, // 0 = block-Jacobi, 1 = additive two-level, 2 = symmetric multiplicative two-level
}

fn rmap(d: [f64; 3]) -> [[f64; 6]; 6] {
    // node (u,theta) = R * aggregate (U,Theta); u = U - [d]x Theta
    let mut r = [[0.0; 6]; 6];
    for i in 0..6 { r[i][i] = 1.0; }
    let dx = [[0.0, -d[2], d[1]], [d[2], 0.0, -d[0]], [-d[1], d[0], 0.0]];
    for i in 0..3 { for j in 0..3 { r[i][3 + j] = -dx[i][j]; } }
    r
}

fn build_precond(g: &Graph, fixed: &[bool], mode: u8, agg_shift: u32, w: &World) -> (Precond, f64, f64) {
    let t0 = Instant::now();
    let n = g.nodes.len();
    let mut d = vec![[[0.0; 6]; 6]; n];
    let mut eks = Vec::with_capacity(g.edges.len());
    for e in &g.edges {
        let k = edge_k(e, &g.nodes[e.a], &g.nodes[e.b]);
        for r in 0..6 { for c in 0..6 { d[e.a][r][c] += k[r][c]; d[e.b][r][c] += k[6 + r][6 + c]; } }
        eks.push(k);
    }
    for i in 0..n { if fixed[i] { d[i] = [[0.0; 6]; 6]; for k in 0..6 { d[i][k][k] = 1.0; } } }
    let bj: Vec<_> = d.iter().map(chol6).collect();
    let t_bj = ms(t0);
    // aggregates: chunk of (2^agg_shift)^3 bricks
    let t1 = Instant::now();
    let mut map: std::collections::BTreeMap<(usize, usize, usize), u32> = Default::default();
    let mut agg_of = vec![u32::MAX; n];
    for (i, nd) in g.nodes.iter().enumerate() {
        if fixed[i] { continue; }
        let _ = w; let [bx, by, bz] = nd.cell;
        let key = (bz >> agg_shift, by >> agg_shift, bx >> agg_shift);
        let l = map.len() as u32;
        agg_of[i] = *map.entry(key).or_insert(l);
    }
    let nagg = map.len();
    let mut agg_ctr = vec![[0.0; 3]; nagg]; let mut am = vec![0.0; nagg];
    for (i, nd) in g.nodes.iter().enumerate() { if agg_of[i] != u32::MAX { let a = agg_of[i] as usize; for k in 0..3 { agg_ctr[a][k] += nd.com[k] * nd.mass; } am[a] += nd.mass; } }
    for a in 0..nagg { for k in 0..3 { agg_ctr[a][k] /= am[a]; } }
    let nc = 6 * nagg;
    let mut kc_l = Vec::new();
    if mode > 0 {
        let mut kc = vec![0.0; nc * nc];
        for (ei, e) in g.edges.iter().enumerate() {
            let ends = [e.a, e.b];
            let mut t: [Option<(usize, [[f64; 6]; 6])>; 2] = [None, None];
            for s in 0..2 { let i = ends[s]; if agg_of[i] != u32::MAX { let a = agg_of[i] as usize; let c = agg_ctr[a]; let p = g.nodes[i].com;
                t[s] = Some((a, rmap([p[0] - c[0], p[1] - c[1], p[2] - c[2]]))); } }
            let k = &eks[ei];
            for s in 0..2 { for u in 0..2 {
                if let (Some((aa, ra)), Some((ab, rb))) = (&t[s], &t[u]) {
                    // Kc[aa,ab] += ra^T k[s,u] rb
                    let mut tmp = [[0.0; 6]; 6];
                    for r in 0..6 { for c in 0..6 { let mut acc = 0.0; for m in 0..6 { acc += k[6 * s + r][6 * u + m] * rb[m][c]; } tmp[r][c] = acc; } }
                    for r in 0..6 { for c in 0..6 { let mut acc = 0.0; for m in 0..6 { acc += ra[m][r] * tmp[m][c]; } kc[(6 * aa + r) * nc + 6 * ab + c] += acc; } }
                }
            }}
        }
        // dense Cholesky (prototype only; engine would use sparse/banded)
        for j in 0..nc {
            let mut s = kc[j * nc + j];
            for k in 0..j { s -= kc[j * nc + k] * kc[j * nc + k]; }
            let djj = s.max(1e-12 * kc[j * nc + j].abs().max(1e-30)).sqrt();
            kc[j * nc + j] = djj;
            for i in j + 1..nc {
                let mut s = kc[i * nc + j];
                let (ri, rj) = (i * nc, j * nc);
                for k in 0..j { s -= kc[ri + k] * kc[rj + k]; }
                kc[i * nc + j] = s / djj;
            }
        }
        kc_l = kc;
    }
    let t_c = ms(t1);
    (Precond { bj, omega: if mode == 2 { 0.6 } else { 1.0 }, agg_of, agg_ctr, nagg, kc_l, mode }, t_bj, t_c)
}

fn apply_bj(p: &Precond, r: &[f64], z: &mut [f64]) {
    for i in 0..p.bj.len() { let s = chol6_solve(&p.bj[i], &r[6 * i..6 * i + 6]); for k in 0..6 { z[6 * i + k] = p.omega * s[k]; } }
}

fn coarse_correct(p: &Precond, g: &Graph, r: &[f64], z: &mut [f64]) {
    let nc = 6 * p.nagg;
    let mut rc = vec![0.0; nc];
    for (i, nd) in g.nodes.iter().enumerate() {
        let a = p.agg_of[i]; if a == u32::MAX { continue; } let a = a as usize;
        let c = p.agg_ctr[a]; let rm = rmap([nd.com[0] - c[0], nd.com[1] - c[1], nd.com[2] - c[2]]);
        for col in 0..6 { let mut acc = 0.0; for m in 0..6 { acc += rm[m][col] * r[6 * i + m]; } rc[6 * a + col] += acc; }
    }
    let l = &p.kc_l;
    for i in 0..nc { let mut s = rc[i]; for k in 0..i { s -= l[i * nc + k] * rc[k]; } rc[i] = s / l[i * nc + i]; }
    for i in (0..nc).rev() { let mut s = rc[i]; for k in i + 1..nc { s -= l[k * nc + i] * rc[k]; } rc[i] = s / l[i * nc + i]; }
    for (i, nd) in g.nodes.iter().enumerate() {
        let a = p.agg_of[i]; if a == u32::MAX { continue; } let a = a as usize;
        let c = p.agg_ctr[a]; let rm = rmap([nd.com[0] - c[0], nd.com[1] - c[1], nd.com[2] - c[2]]);
        for row in 0..6 { let mut acc = 0.0; for m in 0..6 { acc += rm[row][m] * rc[6 * a + m]; } z[6 * i + row] += acc; }
    }
}

fn apply_prec(p: &Precond, g: &Graph, fixed: &[bool], r: &[f64], z: &mut [f64], tmp: &mut [f64], tmp2: &mut [f64]) -> usize {
    match p.mode {
        0 => { apply_bj(p, r, z); 0 }
        1 => { apply_bj(p, r, z); coarse_correct(p, g, r, z); 0 }
        _ => {
            apply_bj(p, r, z);
            matvec(g, z, tmp, fixed);
            for i in 0..r.len() { tmp[i] = r[i] - tmp[i]; }
            coarse_correct(p, g, tmp, z);
            matvec(g, z, tmp, fixed);
            for i in 0..r.len() { tmp[i] = r[i] - tmp[i]; }
            apply_bj(p, tmp, tmp2);
            for i in 0..r.len() { z[i] += tmp2[i]; }
            2
        }
    }
}

fn pcg(g: &Graph, f: &[f64], x: &mut [f64], fixed: &[bool], prec: &Precond, rtol: f64, maxit: usize) -> (usize, f64, usize, f64) {
    let n = f.len();
    let mut r = vec![0.0; n]; let mut ap = vec![0.0; n];
    let mut tmp = vec![0.0; n]; let mut tmp2 = vec![0.0; n];
    let mut nmv = 1;
    matvec(g, x, &mut ap, fixed);
    for i in 0..n { r[i] = f[i] - ap[i]; }
    for (i, &fx) in fixed.iter().enumerate() { if fx { for k in 0..6 { r[6 * i + k] = 0.0; } } }
    let fnorm = f.iter().map(|v| v * v).sum::<f64>().sqrt();
    let mut z = vec![0.0; n];
    nmv += apply_prec(prec, g, fixed, &r, &mut z, &mut tmp, &mut tmp2);
    let mut p = z.clone();
    let mut rz: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
    let mut it = 0;
    let mut rel = r.iter().map(|v| v * v).sum::<f64>().sqrt() / fnorm;
    let rel0 = rel;
    while it < maxit && rel > rtol {
        matvec(g, &p, &mut ap, fixed); nmv += 1;
        let pap: f64 = p.iter().zip(&ap).map(|(a, b)| a * b).sum();
        if pap <= 0.0 { eprintln!("PCG breakdown pAp={pap}"); break; }
        let alpha = rz / pap;
        for i in 0..n { x[i] += alpha * p[i]; r[i] -= alpha * ap[i]; }
        nmv += apply_prec(prec, g, fixed, &r, &mut z, &mut tmp, &mut tmp2);
        let rz2: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
        let beta = rz2 / rz; rz = rz2;
        for i in 0..n { p[i] = z[i] + beta * p[i]; }
        it += 1;
        rel = r.iter().map(|v| v * v).sum::<f64>().sqrt() / fnorm;
    }
    (it, rel, nmv, rel0)
}

#[derive(Default, Debug)]
struct StressReport { checked: usize, fail_tension: usize, fail_shear: usize, fail_comp: usize, max_tension_mpa: f64, max_comp_mpa: f64, max_shear_mpa: f64 }

fn stress_check(g: &Graph, x: &[f64], active: &[bool]) -> (StressReport, Vec<usize>) {
    let mut rep = StressReport::default();
    let mut failed = Vec::new();
    for (ei, e) in g.edges.iter().enumerate() {
        if !active[e.a] || !active[e.b] { continue; }
        rep.checked += 1;
        let (dc, om) = edge_kinematics(e, &g.nodes[e.a], &g.nodes[e.b], x);
        let (ua, va) = uv_axes(e.axis);
        let mut bits = e.fmask;
        let (mut smax, mut smin, mut tmax) = (f64::MIN, f64::MAX, 0.0f64);
        let mut fail = (false, false, false);
        let mut pi = 0usize;
        loop {
            let mut r = [0.0; 3];
            if e.pts.is_empty() {
                if bits == 0 { break; }
                let t = bits.trailing_zeros() as usize; bits &= bits - 1;
                r[ua] = e.origin[0] + ((t & 7) as f64 + 0.5) * VS - e.c[ua];
                r[va] = e.origin[1] + ((t >> 3) as f64 + 0.5) * VS - e.c[va];
            } else {
                if pi == e.pts.len() { break; }
                r[ua] = e.pts[pi][0] as f64 - e.c[ua]; r[va] = e.pts[pi][1] as f64 - e.c[va]; pi += 1;
            }
            let w = cross(om, r);
            let d = [dc[0] + w[0], dc[1] + w[1], dc[2] + w[2]];
            let sn = e.kn * d[e.axis]; // >0 tension
            let tau = e.ks * (d[ua] * d[ua] + d[va] * d[va]).sqrt();
            smax = smax.max(sn); smin = smin.min(sn); tmax = tmax.max(tau);
            if sn > F_T { fail.0 = true; }
            if tau > COH + MU * (-sn).max(0.0) { fail.1 = true; }
            if -sn > F_C { fail.2 = true; }
        }
        rep.max_tension_mpa = rep.max_tension_mpa.max(smax / 1e6);
        rep.max_comp_mpa = rep.max_comp_mpa.max(-smin / 1e6);
        rep.max_shear_mpa = rep.max_shear_mpa.max(tmax / 1e6);
        if fail.0 { rep.fail_tension += 1; }
        if fail.1 { rep.fail_shear += 1; }
        if fail.2 { rep.fail_comp += 1; }
        if fail.0 || fail.1 || fail.2 { failed.push(ei); }
    }
    (rep, failed)
}

// ---------------------------------------------------------------- scene
const NX: usize = 512; const NY: usize = 408; const NZ: usize = 512;

fn build_scene() -> World {
    let mut w = World::new(NX, NY, NZ);
    w.fill_box([0, 0, 0], [NX, 8, NZ], true); // foundation slab (anchored)
    let (x0, x1, z0, z1) = (32, 480, 32, 480);
    for k in 1..=3 { let y = 8 + 128 * k; w.fill_box([x0, y, z0], [x1, y + 8, z1], true); } // slabs (20 cm)
    for k in 0..3 {
        let ya = 8 + 128 * k + if k == 0 { 0 } else { 8 }; let yb = 8 + 128 * (k + 1);
        // exterior walls 20 cm
        w.fill_box([x0, ya, z0], [x1, yb, z0 + 8], true);
        w.fill_box([x0, ya, z1 - 8], [x1, yb, z1], true);
        w.fill_box([x0, ya, z0], [x0 + 8, yb, z1], true);
        w.fill_box([x1 - 8, ya, z0], [x1, yb, z1], true);
        // windows 1.2 m x 1.2 m every 2.4 m, sill at 0.9 m
        let mut s = x0 + 40;
        while s + 48 < x1 - 8 {
            let (wa, wb) = (ya + 36, ya + 84);
            w.fill_box([s, wa, z0], [s + 48, wb, z0 + 8], false);
            w.fill_box([s, wa, z1 - 8], [s + 48, wb, z1], false);
            w.fill_box([x0, wa, s], [x0 + 8, wb, s + 48], false);
            w.fill_box([x1 - 8, wa, s], [x1, wb, s + 48], false);
            s += 96;
        }
        // interior columns 40 cm on a 3.2 m grid
        let mut cx = x0 + 128;
        while cx < x1 - 64 { let mut cz = z0 + 128;
            while cz < z1 - 64 { w.fill_box([cx - 8, ya, cz - 8], [cx + 8, yb, cz + 8], true); cz += 128; }
            cx += 128; }
        // interior wall 15 cm with a door
        w.fill_box([254, ya, z0], [260, yb, z1], true);
        w.fill_box([254, ya, 240], [260, ya + 84, 276], false);
    }
    w
}

fn label_all(w: &World) -> (Vec<Vec<Brick>>, u64, u64) {
    let mut comps = Vec::with_capacity(w.bricks.len());
    let mut iters = 0u64; let mut nonempty = 0u64;
    for b in &w.bricks {
        if b.iter().all(|&x| x == 0) { comps.push(Vec::new()); continue; }
        nonempty += 1;
        let (c, it) = brick_components(b); iters += it as u64; comps.push(c);
    }
    (comps, iters, nonempty)
}

fn ms(t: Instant) -> f64 { t.elapsed().as_secs_f64() * 1e3 }

fn solve_and_check(g: &Graph, w: &World, label: &str, warm: Option<&HashMap<(usize, u64), [f64; 6]>>, modes: &[u8]) -> HashMap<(usize, u64), [f64; 6]> {
    let t = Instant::now();
    let conn = connectivity(g);
    let t_conn = ms(t);
    let detached: usize = conn.iter().filter(|&&c| !c).count();
    let n = g.nodes.len();
    let fixed: Vec<bool> = (0..n).map(|i| g.nodes[i].anchor || !conn[i]).collect();
    let mut f = vec![0.0; 6 * n];
    for i in 0..n { if !fixed[i] { f[6 * i + 1] = -g.nodes[i].mass * GRAV; } }
    let mut x0 = vec![0.0; 6 * n];
    let mut warm_hits = 0;
    if let Some(wm) = warm {
        for (i, nd) in g.nodes.iter().enumerate() {
            let key = (nd.brick, first_bit(&nd.mask));
            let v = wm.get(&key).or_else(|| wm.get(&(nd.brick, u64::MAX)));
            if let Some(v) = v { if !fixed[i] { x0[6 * i..6 * i + 6].copy_from_slice(v); warm_hits += 1; } }
        }
    }
    let mut y = vec![0.0; 6 * n];
    let t = Instant::now();
    for _ in 0..10 { matvec(g, &x0, &mut y, &fixed); }
    let t_mv = ms(t) / 10.0;
    println!("{{\"scenario\":\"{}\",\"nodes\":{},\"edges\":{},\"detached_nodes\":{},\"conn_bfs_ms\":{:.3},\"matvec_ms\":{:.3},\"warm_hits\":{}}}", label, n, g.edges.len(), detached, t_conn, t_mv, warm_hits);
    let mut xs_out = x0.clone();
    for &mode in modes {
        for &shift in if mode == 0 { &[0u32][..] } else { &[3u32][..] } {
            let (prec, t_bj, t_c) = build_precond(g, &fixed, mode, shift, w);
            for &(tol, use_warm) in &[(1e-2, false), (1e-3, false), (1e-4, false), (1e-2, true), (1e-3, true)] {
                if use_warm && warm.is_none() { continue; }
                let mut xx = if use_warm { x0.clone() } else { vec![0.0; 6 * n] };
                let t = Instant::now();
                let (it, rel, nmv, rel0) = pcg(g, &f, &mut xx, &fixed, &prec, tol, 6000);
                let tt = ms(t);
                let t2 = Instant::now();
                let (rep, failed) = stress_check(g, &xx, &conn);
                let tst = ms(t2);
                println!("  {{\"mode\":{},\"agg_bricks\":{},\"nagg\":{},\"setup_bj_ms\":{:.1},\"setup_coarse_ms\":{:.1},\"rtol\":{:e},\"warm\":{},\"rel0\":{:.2e},\"iters\":{},\"matvecs\":{},\"solve_ms\":{:.1},\"stress_ms\":{:.1},\"fail_t_s_c\":[{},{},{}],\"failed\":{},\"max_t_MPa\":{:.3},\"max_c_MPa\":{:.3},\"max_s_MPa\":{:.3},\"rel\":{:.1e}}}",
                    mode, 1u32 << (3 * shift), prec.nagg, t_bj, t_c, tol, use_warm, rel0, it, nmv, tt, tst, rep.fail_tension, rep.fail_shear, rep.fail_comp, failed.len(), rep.max_tension_mpa, rep.max_comp_mpa, rep.max_shear_mpa, rel);
                if tol == 1e-4 && !use_warm { xs_out = xx; }
            }
        }
    }
    let mut out = HashMap::new();
    for (i, nd) in g.nodes.iter().enumerate() { let mut v = [0.0; 6]; v.copy_from_slice(&xs_out[6 * i..6 * i + 6]); out.insert((nd.brick, first_bit(&nd.mask)), v); out.insert((nd.brick, u64::MAX), v); }
    out
}


fn build_graph_coarse(w: &World, sz: usize) -> Graph {
    let (nx, ny, nz) = (w.nbx * 8, w.nby * 8, w.nbz * 8);
    let (gx, gy, gz) = (nx / sz, ny / sz, nz / sz);
    let mut labels: Vec<Option<Vec<u16>>> = vec![None; gx * gy * gz];
    let mut node_base = vec![u32::MAX; gx * gy * gz];
    let mut nodes = Vec::new();
    let bidx = |x: usize, y: usize, z: usize| x + gx * (y + gy * z);
    for bz in 0..gz { for by in 0..gy { for bx in 0..gx {
        let o = [bx * sz, by * sz, bz * sz];
        let li = |x: usize, y: usize, z: usize| x + sz * (y + sz * z);
        let mut lab = vec![0u16; sz * sz * sz];
        let mut ncomp = 0u16;
        let mut stack = Vec::new();
        let base = nodes.len();
        for z in 0..sz { for y in 0..sz { for x in 0..sz {
            if lab[li(x, y, z)] != 0 || !w.get(o[0] + x, o[1] + y, o[2] + z) { continue; }
            ncomp += 1; lab[li(x, y, z)] = ncomp; stack.push((x, y, z));
            let (mut cnt, mut sx, mut sy, mut sz2, mut anchor) = (0u64, 0u64, 0u64, 0u64, false);
            while let Some((a, b, c)) = stack.pop() {
                cnt += 1; sx += (o[0] + a) as u64; sy += (o[1] + b) as u64; sz2 += (o[2] + c) as u64;
                if o[1] + b < 8 { anchor = true; }
                let nb = [(a.wrapping_sub(1), b, c), (a + 1, b, c), (a, b.wrapping_sub(1), c), (a, b + 1, c), (a, b, c.wrapping_sub(1)), (a, b, c + 1)];
                for &(p, q, r) in &nb {
                    if p >= sz || q >= sz || r >= sz { continue; }
                    if lab[li(p, q, r)] != 0 || !w.get(o[0] + p, o[1] + q, o[2] + r) { continue; }
                    lab[li(p, q, r)] = ncomp; stack.push((p, q, r));
                }
            }
            let com = [(sx as f64 / cnt as f64 + 0.5) * VS, (sy as f64 / cnt as f64 + 0.5) * VS, (sz2 as f64 / cnt as f64 + 0.5) * VS];
            nodes.push(Node { brick: bidx(bx, by, bz), mask: [0; 8], mass: cnt as f64 * VS * VS * VS * RHO, com, anchor, cell: [bx * sz / 8, by * sz / 8, bz * sz / 8] });
        }}}
        if ncomp > 0 { labels[bidx(bx, by, bz)] = Some(lab); node_base[bidx(bx, by, bz)] = base as u32; }
    }}}
    let gmod = E_MOD / (2.0 * (1.0 + NU));
    let mut edges = Vec::new();
    for bz in 0..gz { for by in 0..gy { for bx in 0..gx {
        let bi = bidx(bx, by, bz);
        let la = match &labels[bi] { Some(l) => l, None => continue };
        let bc = [bx, by, bz];
        for axis in 0..3 {
            let mut nc = bc; nc[axis] += 1;
            if nc[0] >= gx || nc[1] >= gy || nc[2] >= gz { continue; }
            let bj = bidx(nc[0], nc[1], nc[2]);
            let lb = match &labels[bj] { Some(l) => l, None => continue };
            let (ua, va) = uv_axes(axis);
            let mut acc: Vec<(u16, u16, Vec<[f32; 2]>)> = Vec::new();
            for v in 0..sz { for u in 0..sz {
                let mut pa = [0usize; 3]; pa[axis] = sz - 1; pa[ua] = u; pa[va] = v;
                let mut pb = pa; pb[axis] = 0;
                let ia = la[pa[0] + sz * (pa[1] + sz * pa[2])]; let ib = lb[pb[0] + sz * (pb[1] + sz * pb[2])];
                if ia == 0 || ib == 0 { continue; }
                let pt = [((bc[ua] * sz + u) as f64 + 0.5) as f32 * VS as f32, ((bc[va] * sz + v) as f64 + 0.5) as f32 * VS as f32];
                match acc.iter_mut().find(|t| t.0 == ia && t.1 == ib) { Some(t) => t.2.push(pt), None => acc.push((ia, ib, vec![pt])) }
            }}
            for (ia, ib, pts) in acc {
                let a = node_base[bi] as usize + ia as usize - 1; let b = node_base[bj] as usize + ib as usize - 1;
                let npts = pts.len() as f64; let area = npts * VS * VS;
                let cu = pts.iter().map(|p| p[0] as f64).sum::<f64>() / npts; let cv = pts.iter().map(|p| p[1] as f64).sum::<f64>() / npts;
                let plane = (nc[axis] * sz) as f64 * VS;
                let mut c = [0.0; 3]; c[axis] = plane; c[ua] = cu; c[va] = cv;
                let h = (nodes[b].com[axis] - nodes[a].com[axis]).abs().max(VS);
                let kn = E_MOD / h; let ks = gmod / h;
                let dg = { let mut d = [ks; 3]; d[axis] = kn; d };
                let mut kth = [[0.0; 3]; 3];
                for p in &pts {
                    let mut r = [0.0; 3]; r[ua] = p[0] as f64 - cu; r[va] = p[1] as f64 - cv;
                    let rx = [[0.0, -r[2], r[1]], [r[2], 0.0, -r[0]], [-r[1], r[0], 0.0]];
                    for i in 0..3 { for j in 0..3 { let mut sacc = 0.0; for k in 0..3 { sacc += rx[i][k] * dg[k] * rx[k][j]; } kth[i][j] -= sacc * VS * VS; } }
                }
                edges.push(Edge { a, b, axis, fmask: 0, plane, origin: [0.0, 0.0], area, c, kn, ks, kth, pts });
            }
        }
    }}}
    Graph { nodes, edges, node_of_brick: Vec::new(), ncomp_of_brick: Vec::new() }
}

fn coarse_compare(w: &World, label: &str) {
    for &sz in &[16usize, 32] {
        let t = Instant::now();
        let g = build_graph_coarse(w, sz);
        let tb = ms(t);
        println!("{{\"coarse_graph\":\"{}\",\"node_size_m\":{:.2},\"build_ms\":{:.0}}}", label, sz as f64 * VS, tb);
        solve_and_check(&g, w, &format!("{}_S{}", label, sz), None, &[0, 2]);
    }
}

fn region_max(g: &Graph, x: &[f64], act: &[bool]) -> (f64, usize) {
    let (rep, failed) = stress_check(g, x, act);
    (rep.max_tension_mpa, failed.len())
}

fn local_vs_global(g: &Graph, w: &World, label: &str, center: [f64; 3], radius: f64, warm: &HashMap<(usize, u64), [f64; 6]>) {
    let conn = connectivity(g);
    let n = g.nodes.len();
    let mut f = vec![0.0; 6 * n];
    let fixed_g: Vec<bool> = (0..n).map(|i| g.nodes[i].anchor || !conn[i]).collect();
    for i in 0..n { if !fixed_g[i] { f[6 * i + 1] = -g.nodes[i].mass * GRAV; } }
    // global reference
    let (pg, _, _) = build_precond(g, &fixed_g, 0, 0, w);
    let mut xg = vec![0.0; 6 * n];
    let t = Instant::now();
    let (itg, _, _, _) = pcg(g, &f, &mut xg, &fixed_g, &pg, 1e-4, 8000);
    let tg = ms(t);
    let inreg: Vec<bool> = g.nodes.iter().map(|nd| { let d = [nd.com[0] - center[0], nd.com[1] - center[1], nd.com[2] - center[2]]; (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= radius }).collect();
    let act_reg: Vec<bool> = (0..n).map(|i| conn[i] && inreg[i]).collect();
    let (gmax, gfail) = region_max(g, &xg, &act_reg);
    // local: outside region fixed at previous (pre-damage) displacement
    let mut x0 = vec![0.0; 6 * n];
    for (i, nd) in g.nodes.iter().enumerate() {
        let v = warm.get(&(nd.brick, first_bit(&nd.mask))).or_else(|| warm.get(&(nd.brick, u64::MAX)));
        if let Some(v) = v { if !fixed_g[i] { x0[6 * i..6 * i + 6].copy_from_slice(v); } }
    }
    let fixed_l: Vec<bool> = (0..n).map(|i| fixed_g[i] || !inreg[i]).collect();
    let nact = fixed_l.iter().filter(|&&b| !b).count();
    let mut fl = f.clone();
    for i in 0..n { if fixed_l[i] { for k in 0..6 { fl[6 * i + k] = 0.0; } } }
    // shrink region inward by 0.6 m for evaluation to avoid boundary artefacts
    let inner: Vec<bool> = g.nodes.iter().map(|nd| { let d = [nd.com[0] - center[0], nd.com[1] - center[1], nd.com[2] - center[2]]; (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= radius - 0.6 }).collect();
    let act_in: Vec<bool> = (0..n).map(|i| conn[i] && inner[i]).collect();
    let (gmax_in, gfail_in) = region_max(g, &xg, &act_in);
    let t = Instant::now();
    let (pl, _, _) = build_precond(g, &fixed_l, 0, 0, w);
    let tps = ms(t);
    let mut xl = x0.clone();
    let t = Instant::now();
    let (itl, rell, _, rel0) = pcg(g, &fl, &mut xl, &fixed_l, &pl, 1e-4, 8000);
    let tl = ms(t);
    let (lmax_in, lfail_in) = region_max(g, &xl, &act_in);
    println!("{{\"local_vs_global\":\"{}\",\"radius_m\":{},\"active_nodes\":{},\"global_iters\":{},\"global_ms\":{:.0},\"local_iters\":{},\"local_rel0\":{:.2e},\"local_rel\":{:.1e},\"local_ms\":{:.1},\"local_setup_ms\":{:.1},\"region_max_t_global_MPa\":{:.3},\"region_fail_global\":{},\"inner_max_t_global_MPa\":{:.3},\"inner_max_t_local_MPa\":{:.3},\"inner_fail_global\":{},\"inner_fail_local\":{}}}",
        label, radius, nact, itg, tg, itl, rel0, rell, tl, tps, gmax, gfail, gmax_in, lmax_in, gfail_in, lfail_in);
}

fn cantilever_test() {
    // tower block 1 m thick from ground to 2.2 m; slabs 0.2 m thick, 1.0 m wide, lengths 2,3,4 m at top
    let (nx, ny, nz) = (296, 96, 200);
    let mut w = World::new(nx, ny, nz);
    w.fill_box([0, 0, 0], [nx, 8, nz], true);
    w.fill_box([0, 8, 0], [40, 96, nz], true);
    let lens = [80usize, 120, 160]; // voxels: 2, 3, 4 m
    for (k, &l) in lens.iter().enumerate() {
        let z0 = 16 + 64 * k; // 1 m wide strips separated by 0.6 m
        w.fill_box([40, 88, z0], [40 + l, 96, z0 + 40], true);
    }
    let (comps, _, _) = label_all(&w);
    let g = build_graph(&w, &comps);
    let conn = connectivity(&g);
    let n = g.nodes.len();
    let fixed: Vec<bool> = (0..n).map(|i| g.nodes[i].anchor || !conn[i]).collect();
    let mut f = vec![0.0; 6 * n];
    for i in 0..n { if !fixed[i] { f[6 * i + 1] = -g.nodes[i].mass * GRAV; } }
    let (prec, _, _) = build_precond(&g, &fixed, 2, 2, &w);
    let mut x = vec![0.0; 6 * n];
    let (it, rel, _, _) = pcg(&g, &f, &mut x, &fixed, &prec, 1e-8, 20000);
    // root bonds: x-faces at plane x = 40 voxels between z-range of each slab
    for (k, &l) in lens.iter().enumerate() {
        let z0 = (16 + 64 * k) as f64 * VS; let z1 = z0 + 1.0;
        let mut smax = 0.0f64;
        for e in &g.edges {
            if e.axis != 0 || (e.plane - 40.0 * VS).abs() > 1e-9 || e.c[2] < z0 || e.c[2] > z1 || e.c[1] < 88.0 * VS { continue; }
            let (dc, om) = edge_kinematics(e, &g.nodes[e.a], &g.nodes[e.b], &x);
            let mut bits = e.fmask;
            while bits != 0 { let t = bits.trailing_zeros() as usize; bits &= bits - 1;
                let mut r = [0.0; 3];
                r[1] = e.origin[0] + ((t & 7) as f64 + 0.5) * VS - e.c[1];
                r[2] = e.origin[1] + ((t >> 3) as f64 + 0.5) * VS - e.c[2];
                let wv = cross(om, r);
                smax = smax.max(e.kn * (dc[0] + wv[0]));
            }
        }
        let lm = l as f64 * VS; let h = 0.2;
        let analytic = 3.0 * RHO * GRAV * lm * lm / h;
        let analytic_discrete = analytic * (h / 2.0 - VS / 2.0) / (h / 2.0);
        println!("{{\"cantilever_L_m\":{:.1},\"pcg_iters\":{},\"rel\":{:.1e},\"root_max_tension_MPa\":{:.3},\"euler_bernoulli_MPa\":{:.3},\"EB_at_outer_voxel_centre_MPa\":{:.3},\"fails_at_ft_3MPa\":{}}}", lm, it, rel, smax / 1e6, analytic / 1e6, analytic_discrete / 1e6, smax > F_T);
    }
}

fn first_bit(m: &Brick) -> u64 { for z in 0..8 { if m[z] != 0 { return (z as u64) * 64 + m[z].trailing_zeros() as u64; } } 0 }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("all");

    // ---- correctness checks of bit tricks
    let mut seed = 0x1234_5678_9abc_def0u64;
    let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
    let p = plane_masks();
    let pm = product_masks(&p);
    for _ in 0..2000 {
        let mut b = [0u64; 8]; for z in 0..8 { b[z] = rnd() & rnd(); }
        for f in 0..6 { assert_eq!(face(&b, f), face_naive(&b, f)); }
        assert_eq!(moments_bitplane(&b, &p, &pm), moments_naive(&b));
        let (cs, _) = brick_components(&b);
        let mut u = [0u64; 8]; for c in &cs { for z in 0..8 { assert_eq!(u[z] & c[z], 0); u[z] |= c[z]; } }
        assert_eq!(u, b);
    }
    eprintln!("bit-trick correctness checks passed");

    if mode == "moments" || mode == "all" {
        // random bricks of varying density
        let mut bricks = Vec::new();
        for i in 0..100_000 { let mut b = [0u64; 8]; for z in 0..8 { b[z] = if i % 3 == 0 { rnd() } else if i % 3 == 1 { rnd() & rnd() & rnd() } else { !0 }; } bricks.push(b); }
        let t = Instant::now(); let mut acc = 0u64;
        for b in &bricks { let (n, s1, s2) = moments_naive(b); acc = acc.wrapping_add(n + s1[0] + s2[5]); }
        let tn = ms(t);
        let t = Instant::now(); let mut acc2 = 0u64;
        for b in &bricks { let (n, s1, s2) = moments_bitplane(b, &p, &pm); acc2 = acc2.wrapping_add(n + s1[0] + s2[5]); }
        let tb = ms(t);
        assert_eq!(acc, acc2);
        println!("{{\"bench\":\"moments\",\"bricks\":{},\"naive_ns_per_brick\":{:.1},\"bitplane_ns_per_brick\":{:.1}}}", bricks.len(), tn * 1e6 / bricks.len() as f64, tb * 1e6 / bricks.len() as f64);
    }

    if mode == "local" {
        let w = build_scene();
        let (comps, _, _) = label_all(&w);
        let g = build_graph(&w, &comps);
        let conn = connectivity(&g);
        let n = g.nodes.len();
        let fixed: Vec<bool> = (0..n).map(|i| g.nodes[i].anchor || !conn[i]).collect();
        let mut f = vec![0.0; 6 * n];
        for i in 0..n { if !fixed[i] { f[6 * i + 1] = -g.nodes[i].mass * GRAV; } }
        let (p, _, _) = build_precond(&g, &fixed, 0, 0, &w);
        let mut x = vec![0.0; 6 * n];
        pcg(&g, &f, &mut x, &fixed, &p, 1e-5, 8000);
        let mut base = HashMap::new();
        for (i, nd) in g.nodes.iter().enumerate() { let mut v = [0.0; 6]; v.copy_from_slice(&x[6 * i..6 * i + 6]); base.insert((nd.brick, first_bit(&nd.mask)), v); base.insert((nd.brick, u64::MAX), v); }
        let mut wa = World { nbx: w.nbx, nby: w.nby, nbz: w.nbz, bricks: w.bricks.clone() };
        wa.clear_sphere([160.0, 50.0, 160.0], 40.0);
        let (ca, _, _) = label_all(&wa);
        let ga = build_graph(&wa, &ca);
        for &r in &[2.0, 3.0, 4.5] { local_vs_global(&ga, &wa, "A_blast_column_r1m", [4.0, 1.25, 4.0], r, &base); }
        let mut wb = World { nbx: w.nbx, nby: w.nby, nbz: w.nbz, bricks: w.bricks.clone() };
        wb.fill_box([0, 16, 0], [224, 136, 224], false);
        let (cb, _, _) = label_all(&wb);
        let gb = build_graph(&wb, &cb);
        for &r in &[3.0, 4.5, 6.0] { local_vs_global(&gb, &wb, "B_corner_supports_removed", [3.0, 3.4, 3.0], r, &base); }
        return;
    }
    if mode == "cantilever" || mode == "all" { cantilever_test(); }
    if mode == "struct" || mode == "all" {
        let t = Instant::now();
        let mut w = build_scene();
        println!("{{\"scene\":\"3-storey concrete building 11.2x10x11.2 m on slab\",\"voxels\":{},\"build_ms\":{:.0}}}", w.count(), ms(t));
        let t = Instant::now();
        let (comps, iters, nonempty) = label_all(&w);
        let tl = ms(t);
        let multi = comps.iter().filter(|c| c.len() > 1).count();
        println!("{{\"label_all_ms\":{:.1},\"nonempty_bricks\":{},\"ns_per_brick\":{:.0},\"mean_dilation_iters\":{:.1},\"bricks_with_>1_component\":{}}}", tl, nonempty, tl * 1e6 / nonempty as f64, iters as f64 / nonempty as f64, multi);
        let t = Instant::now();
        let g = build_graph(&w, &comps);
        println!("{{\"graph_build_ms\":{:.1},\"nodes\":{},\"edges\":{}}}", ms(t), g.nodes.len(), g.edges.len());
        let t = Instant::now();
        let vis = scalar_bfs(&w, NX, NY, NZ);
        println!("{{\"scalar_voxel_bfs_ms\":{:.1},\"voxels_visited\":{}}}", ms(t), vis);
        let base = solve_and_check(&g, &w, "intact", None, &[0, 2]);
        if mode == "struct" { coarse_compare(&w, "intact"); }

        // Scenario A: blast at a ground-floor interior column (r = 1.0 m)
        let mut wa = World { nbx: w.nbx, nby: w.nby, nbz: w.nbz, bricks: w.bricks.clone() };
        let t = Instant::now();
        let (rem, dirty) = wa.clear_sphere([160.0, 50.0, 160.0], 40.0);
        let t_edit = ms(t);
        let mut comps_a = comps.clone();
        let t = Instant::now();
        for &bi in &dirty { comps_a[bi] = if wa.bricks[bi].iter().all(|&x| x == 0) { Vec::new() } else { brick_components(&wa.bricks[bi]).0 }; }
        let t_relabel = ms(t);
        let t = Instant::now();
        let ga = build_graph(&wa, &comps_a);
        println!("{{\"scenarioA_removed_voxels\":{},\"dirty_bricks\":{},\"edit_ms\":{:.2},\"relabel_dirty_ms\":{:.3},\"graph_rebuild_full_ms\":{:.1}}}", rem, dirty.len(), t_edit, t_relabel, ms(t));
        solve_and_check(&ga, &wa, "A_blast_column_r1m", Some(&base), &[2]);

        // Scenario B: remove all ground-floor supports under a 4.8 m x 4.8 m corner (slab becomes cantilever / hanging)
        w.fill_box([0, 16, 0], [224, 136, 224], false);
        let (comps_b, _, _) = label_all(&w);
        let gb = build_graph(&w, &comps_b);
        solve_and_check(&gb, &w, "B_corner_supports_removed", Some(&base), &[0, 2]);
        if mode == "struct" { coarse_compare(&w, "B_corner_supports_removed"); }
        // Scenario C: B + full-height cuts separating the corner -> detached fragment
        w.fill_box([216, 136, 0], [232, NY, 232], false);
        w.fill_box([0, 136, 216], [232, NY, 232], false);
        let (comps_c, _, _) = label_all(&w);
        let gc = build_graph(&w, &comps_c);
        let t = Instant::now();
        let conn = connectivity(&gc);
        let tconn = ms(t);
        let det: Vec<usize> = (0..gc.nodes.len()).filter(|&i| !conn[i]).collect();
        let dv: u64 = det.iter().map(|&i| gc.nodes[i].mask.iter().map(|w| w.count_ones() as u64).sum::<u64>()).sum();
        let t = Instant::now();
        let vis = scalar_bfs(&w, NX, NY, NZ);
        println!("{{\"scenarioC\":\"detach corner\",\"graph_conn_ms\":{:.3},\"detached_nodes\":{},\"detached_voxels\":{},\"scalar_bfs_ms\":{:.1},\"scalar_unreached_voxels\":{}}}", tconn, det.len(), dv, ms(t), w.count() - vis);
    }
}
