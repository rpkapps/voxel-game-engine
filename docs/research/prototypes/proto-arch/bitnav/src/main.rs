// Throwaway prototype: bit-parallel walkable-surface extraction on 10 cm voxel columns (u64 per
// column = 6.4 m of height), per-chunk node labelling, HPA*-style abstract graph with incremental
// rebuild after destruction, compared against full-resolution A*. Std only.
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::time::Instant;

const W: usize = 1024; // columns per side (10 cm cells -> 102.4 m)
const CS: usize = 64; // chunk side in columns (6.4 m)
const NC: usize = W / CS; // chunks per side
const H: u32 = 18; // agent height in cells (1.8 m)
const S: u32 = 4; // max step in cells (0.4 m)
const R: i64 = 3; // agent radius in cells (0.3 m), box erosion
const SKIP_UNCHANGED: bool = true;

// ---------------- deterministic hash / noise ----------------
fn hash(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ceb9fe1a85ec53);
    x ^= x >> 33;
    x
}
fn h2(x: i64, y: i64, s: u64) -> f64 {
    (hash((x as u64).wrapping_mul(0x9E3779B97F4A7C15) ^ (y as u64).wrapping_mul(0xC2B2AE3D27D4EB4F) ^ s) >> 11) as f64
        / (1u64 << 53) as f64
}
fn vnoise(x: f64, y: f64, cell: f64, s: u64) -> f64 {
    let (fx, fy) = (x / cell, y / cell);
    let (ix, iy) = (fx.floor() as i64, fy.floor() as i64);
    let (tx, ty) = (fx - ix as f64, fy - iy as f64);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let a = h2(ix, iy, s) + (h2(ix + 1, iy, s) - h2(ix, iy, s)) * sx;
    let b = h2(ix, iy + 1, s) + (h2(ix + 1, iy + 1, s) - h2(ix, iy + 1, s)) * sx;
    a + (b - a) * sy
}

struct World {
    occ: Vec<u64>, // bit z = solid at height z (10 cm cells)
}
impl World {
    fn idx(x: usize, y: usize) -> usize {
        y * W + x
    }
    fn fill(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, z0: u32, z1: u32, solid: bool) {
        // inclusive-exclusive box
        let z1 = z1.min(64);
        if z0 >= z1 {
            return;
        }
        let m = if z1 - z0 == 64 { !0u64 } else { ((1u64 << (z1 - z0)) - 1) << z0 };
        for y in y0..y1.min(W) {
            for x in x0..x1.min(W) {
                let c = &mut self.occ[Self::idx(x, y)];
                if solid { *c |= m } else { *c &= !m }
            }
        }
    }
}

fn gen_world(seed: u64) -> World {
    let mut w = World { occ: vec![0; W * W] };
    let mut ground = vec![0u32; W * W];
    for y in 0..W {
        for x in 0..W {
            let (fx, fy) = (x as f64, y as f64);
            let h = 6.0 + 10.0 * vnoise(fx, fy, 180.0, seed) + 4.0 * vnoise(fx, fy, 45.0, seed ^ 7);
            let h = h as u32;
            ground[y * W + x] = h;
            w.occ[y * W + x] = (1u64 << h) - 1;
        }
    }
    // rubble: small boxes 1-6 cells high
    for i in 0..6000u64 {
        let r = hash(seed ^ (i * 77 + 1));
        let (x, y) = ((r % W as u64) as usize, ((r >> 20) % W as u64) as usize);
        let (sx, sy, sz) = (1 + (r >> 40) % 6, 1 + (r >> 44) % 6, 1 + (r >> 48) % 6);
        let g = ground[y * W + x];
        w.fill(x, y, x + sx as usize, y + sy as usize, g, g + sz as u32, true);
    }
    // two-storey buildings with door gaps, a staircase and a stair hole
    for i in 0..30u64 {
        let r = hash(seed ^ (0xB00 + i));
        let (bw, bd) = (90 + (r % 60) as usize, 90 + ((r >> 8) % 60) as usize);
        let (x0, y0) = (8 + ((r >> 16) % (W as u64 - 170)) as usize, 8 + ((r >> 32) % (W as u64 - 170)) as usize);
        let (x1, y1) = (x0 + bw, y0 + bd);
        let mut b = 0;
        for y in y0..y1 {
            for x in x0..x1 {
                b = b.max(ground[y * W + x]);
            }
        }
        w.fill(x0, y0, x1, y1, 0, b, true); // foundation
        w.fill(x0, y0, x1, y1, b, 64, false); // clear interior volume
        let top = (b + 50).min(64);
        // walls 2 cells thick
        w.fill(x0, y0, x1, y0 + 2, b, top, true);
        w.fill(x0, y1 - 2, x1, y1, b, top, true);
        w.fill(x0, y0, x0 + 2, y1, b, top, true);
        w.fill(x1 - 2, y0, x1, y1, b, top, true);
        // doors (10 wide, 22 high) on two sides
        let dx = x0 + 20 + (r >> 48) as usize % (bw - 40);
        w.fill(dx, y0, dx + 10, y0 + 2, b, b + 22, false);
        let dy = y0 + 20 + (r >> 52) as usize % (bd - 40);
        w.fill(x1 - 2, dy, x1, dy + 10, b, b + 22, false);
        // second floor slab at b+28..b+30
        if b + 30 < 64 {
            w.fill(x0 + 2, y0 + 2, x1 - 2, y1 - 2, b + 28, b + 30, true);
            // staircase along x near the north-west inner corner: 15 steps of rise 2, run 3, width 12
            let (sx, sy) = (x0 + 6, y0 + 6);
            w.fill(sx, sy, sx + 50, sy + 12, b + 28, b + 30, false); // stair hole
            for k in 0..15u32 {
                let xs = sx + 3 * k as usize;
                w.fill(xs, sy, xs + 3, sy + 12, b, b + 2 * (k + 1), true);
            }
        }
    }
    w
}

// ---------------- walkability ----------------
#[inline]
fn runs(f: u128, n: u32) -> u128 {
    // bit z set iff bits z..z+n-1 of f are all set
    let mut r = f;
    let mut have = 1;
    while have * 2 <= n {
        r &= r >> have;
        have *= 2;
    }
    if have < n {
        r &= r >> (n - have);
    }
    r
}
#[inline]
fn free128(c: u64) -> u128 {
    (!c as u128) | (!0u128 << 64)
}
#[inline]
fn clear_h(c: u64) -> u64 {
    runs(free128(c), H) as u64
}
#[inline]
fn clear_hs(c: u64) -> u64 {
    (runs(free128(c), H - S) >> S) as u64
}

/// Bit-parallel walk mask for columns in [x0,x1)x[y0,y1) (written into `walk`).
fn walk_bits(occ: &[u64], walk: &mut [u64], x0: usize, y0: usize, x1: usize, y1: usize, tmp: &mut Vec<u64>, tmp2: &mut Vec<u64>) {
    let r = R as usize;
    // clear_hs over region expanded by R
    let ex0 = x0.saturating_sub(r);
    let ey0 = y0.saturating_sub(r);
    let ex1 = (x1 + r).min(W);
    let ey1 = (y1 + r).min(W);
    let ew = ex1 - ex0;
    let eh = ey1 - ey0;
    tmp.clear();
    tmp.resize(ew * eh, 0);
    for y in ey0..ey1 {
        for x in ex0..ex1 {
            tmp[(y - ey0) * ew + (x - ex0)] = clear_hs(occ[y * W + x]);
        }
    }
    // erosion along x (out-of-world = blocked)
    tmp2.clear();
    tmp2.resize(ew * eh, 0);
    for yy in 0..eh {
        for gx in x0..x1 {
            let xx = gx - ex0;
            let mut a = !0u64;
            for d in -R..=R {
                let nx = gx as i64 + d;
                if nx < 0 || nx >= W as i64 {
                    a = 0;
                    break;
                }
                a &= tmp[yy * ew + (nx as usize - ex0)];
            }
            tmp2[yy * ew + xx] = a;
        }
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let mut a = !0u64;
            for d in -R..=R {
                let ny = y as i64 + d;
                if ny < 0 || ny >= W as i64 {
                    a = 0;
                    break;
                }
                a &= tmp2[(ny as usize - ey0) * ew + (x - ex0)];
            }
            let c = occ[y * W + x];
            let stand = clear_h(c) & ((c << 1) | 1);
            walk[y * W + x] = stand & a;
        }
    }
}

/// Scalar reference: direct definition, one cell at a time.
fn walk_scalar(occ: &[u64], x: usize, y: usize) -> u64 {
    let solid = |x: i64, y: i64, z: i64| -> bool {
        if z < 0 {
            return true;
        }
        if z >= 64 {
            return false;
        }
        (occ[y as usize * W + x as usize] >> z) & 1 == 1
    };
    let mut m = 0u64;
    for z in 0..64i64 {
        let (xi, yi) = (x as i64, y as i64);
        if !solid(xi, yi, z - 1) {
            continue;
        }
        if (z..z + H as i64).any(|k| solid(xi, yi, k)) {
            continue;
        }
        let mut ok = true;
        'n: for dy in -R..=R {
            for dx in -R..=R {
                let (nx, ny) = (xi + dx, yi + dy);
                if nx < 0 || ny < 0 || nx >= W as i64 || ny >= W as i64 {
                    ok = false;
                    break 'n;
                }
                if (z + S as i64..z + H as i64).any(|k| solid(nx, ny, k)) {
                    ok = false;
                    break 'n;
                }
            }
        }
        if ok {
            m |= 1 << z;
        }
    }
    m
}

// ---------------- chunk labelling & HPA* ----------------
#[derive(Clone, Default)]
struct Chunk {
    off: Vec<u32>,    // per column (CS*CS) prefix of node counts
    xyz: Vec<u32>,    // per local node: packed x | y<<10 | z<<20 (global coords)
    eps: Vec<(u32, u32)>, // endpoints: (border id, transition index*2 + side)
    ep_node: Vec<u32>,    // local node of each endpoint
    dist: Vec<u32>,       // eps.len()^2 intra distances (u32::MAX = unreachable)
}

#[derive(Clone, Default)]
struct Border {
    // transitions: (chunk A local node, chunk B local node)
    tr: Vec<(u32, u32)>,
}

struct Nav {
    walk: Vec<u64>,
    chunks: Vec<Chunk>,
    borders: Vec<Border>, // 2 per chunk: 0 = east (+x), 1 = north (+y)
}

#[inline]
fn pack(x: usize, y: usize, z: u32) -> u32 {
    x as u32 | (y as u32) << 10 | z << 20
}
#[inline]
fn unpack(p: u32) -> (usize, usize, u32) {
    ((p & 1023) as usize, ((p >> 10) & 1023) as usize, p >> 20)
}
#[inline]
fn zwin(z: u32) -> u64 {
    // bits z-S..=z+S
    let lo = z.saturating_sub(S);
    let hi = (z + S).min(63);
    let n = hi - lo + 1;
    (if n == 64 { !0 } else { (1u64 << n) - 1 }) << lo
}

impl Nav {
    fn chunk_of(x: usize, y: usize) -> usize {
        (y / CS) * NC + x / CS
    }
    fn local(&self, x: usize, y: usize, z: u32) -> u32 {
        let c = &self.chunks[Self::chunk_of(x, y)];
        let col = (y % CS) * CS + x % CS;
        c.off[col] + (self.walk[y * W + x] & ((1u64 << z) - 1)).count_ones()
    }
    fn label_chunk(&mut self, ci: usize) {
        let (cx, cy) = (ci % NC, ci / NC);
        let c = &mut self.chunks[ci];
        c.off.clear();
        c.xyz.clear();
        let mut n = 0u32;
        for ly in 0..CS {
            for lx in 0..CS {
                let (x, y) = (cx * CS + lx, cy * CS + ly);
                c.off.push(n);
                let mut m = self.walk[y * W + x];
                while m != 0 {
                    let z = m.trailing_zeros();
                    c.xyz.push(pack(x, y, z));
                    m &= m - 1;
                    n += 1;
                }
            }
        }
    }
    fn build_border(&mut self, ci: usize, dir: usize) {
        let (cx, cy) = (ci % NC, ci / NC);
        let mut tr = Vec::new();
        if (dir == 0 && cx + 1 < NC) || (dir == 1 && cy + 1 < NC) {
            // runs along the border: (last t, last za, members)
            let mut open: Vec<(usize, u32, Vec<(usize, u32, u32)>)> = Vec::new();
            let mut closed: Vec<Vec<(usize, u32, u32)>> = Vec::new();
            for t in 0..CS {
                let (ax, ay, bx, by) = if dir == 0 {
                    (cx * CS + CS - 1, cy * CS + t, cx * CS + CS, cy * CS + t)
                } else {
                    (cx * CS + t, cy * CS + CS - 1, cx * CS + t, cy * CS + CS)
                };
                let (wa, wb) = (self.walk[ay * W + ax], self.walk[by * W + bx]);
                let mut m = wa;
                let mut next_open = Vec::new();
                while m != 0 {
                    let za = m.trailing_zeros();
                    m &= m - 1;
                    let cand = wb & zwin(za);
                    if cand == 0 {
                        continue;
                    }
                    // closest zb
                    let mut best = 99u32;
                    let mut cm = cand;
                    while cm != 0 {
                        let zb = cm.trailing_zeros();
                        cm &= cm - 1;
                        if za.abs_diff(zb) < za.abs_diff(best) {
                            best = zb;
                        }
                    }
                    if let Some(p) = open.iter().position(|o| o.0 + 1 == t && o.1.abs_diff(za) <= S) {
                        let mut o = open.swap_remove(p);
                        o.0 = t;
                        o.1 = za;
                        o.2.push((t, za, best));
                        next_open.push(o);
                    } else {
                        next_open.push((t, za, vec![(t, za, best)]));
                    }
                }
                for o in open.drain(..) {
                    closed.push(o.2);
                }
                open = next_open;
            }
            for o in open.drain(..) {
                closed.push(o.2);
            }
            // deterministic order: by first member
            closed.sort_by_key(|r| (r[0].0, r[0].1));
            for r in closed {
                let (t, za, zb) = r[r.len() / 2];
                let (ax, ay, bx, by) = if dir == 0 {
                    (cx * CS + CS - 1, cy * CS + t, cx * CS + CS, cy * CS + t)
                } else {
                    (cx * CS + t, cy * CS + CS - 1, cx * CS + t, cy * CS + CS)
                };
                tr.push((self.local(ax, ay, za), self.local(bx, by, zb)));
            }
        }
        self.borders[ci * 2 + dir].tr = tr;
    }
    /// neighbours of a node restricted to an optional chunk
    fn for_nbrs(&self, x: usize, y: usize, z: u32, chunk: Option<usize>, mut f: impl FnMut(usize, usize, u32)) {
        let w = zwin(z);
        for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
            if nx < 0 || ny < 0 || nx >= W as i64 || ny >= W as i64 {
                continue;
            }
            let (nx, ny) = (nx as usize, ny as usize);
            if let Some(c) = chunk {
                if Self::chunk_of(nx, ny) != c {
                    continue;
                }
            }
            let mut m = self.walk[ny * W + nx] & w;
            while m != 0 {
                let nz = m.trailing_zeros();
                m &= m - 1;
                f(nx, ny, nz);
            }
        }
    }
    fn bfs_chunk(&self, ci: usize, src: u32, out: &mut Vec<u32>, q: &mut Vec<u32>) {
        let c = &self.chunks[ci];
        out.clear();
        out.resize(c.xyz.len(), u32::MAX);
        q.clear();
        out[src as usize] = 0;
        q.push(src);
        let mut h = 0;
        while h < q.len() {
            let u = q[h];
            h += 1;
            let (x, y, z) = unpack(c.xyz[u as usize]);
            let du = out[u as usize];
            self.for_nbrs(x, y, z, Some(ci), |nx, ny, nz| {
                let v = self.local(nx, ny, nz) as usize;
                if out[v] == u32::MAX {
                    out[v] = du + 10;
                    q.push(v as u32);
                }
            });
        }
    }
    fn build_intra(&mut self, ci: usize) {
        let (cx, cy) = (ci % NC, ci / NC);
        let mut eps = Vec::new();
        let mut ep_node = Vec::new();
        // own east/north borders (side 0 = A), west neighbour's east border and south neighbour's north (side 1 = B)
        for (b, side) in [(ci * 2, 0u32), (ci * 2 + 1, 0)] {
            for (i, t) in self.borders[b].tr.iter().enumerate() {
                eps.push((b as u32, i as u32 * 2 + side));
                ep_node.push(t.0);
            }
        }
        if cx > 0 {
            let b = (ci - 1) * 2;
            for (i, t) in self.borders[b].tr.iter().enumerate() {
                eps.push((b as u32, i as u32 * 2 + 1));
                ep_node.push(t.1);
            }
        }
        if cy > 0 {
            let b = (ci - NC) * 2 + 1;
            for (i, t) in self.borders[b].tr.iter().enumerate() {
                eps.push((b as u32, i as u32 * 2 + 1));
                ep_node.push(t.1);
            }
        }
        let n = eps.len();
        let mut dist = vec![u32::MAX; n * n];
        let (mut out, mut q) = (Vec::new(), Vec::new());
        for i in 0..n {
            self.bfs_chunk(ci, ep_node[i], &mut out, &mut q);
            for j in 0..n {
                dist[i * n + j] = out[ep_node[j] as usize];
            }
        }
        let c = &mut self.chunks[ci];
        c.eps = eps;
        c.ep_node = ep_node;
        c.dist = dist;
    }
}

fn build_all(occ: &[u64]) -> (Nav, [f64; 4]) {
    let mut nav = Nav { walk: vec![0; W * W], chunks: vec![Chunk::default(); NC * NC], borders: vec![Border::default(); NC * NC * 2] };
    let (mut t1, mut t2) = (Vec::new(), Vec::new());
    let t = Instant::now();
    for ci in 0..NC * NC {
        let (cx, cy) = (ci % NC, ci / NC);
        walk_bits(occ, &mut nav.walk, cx * CS, cy * CS, cx * CS + CS, cy * CS + CS, &mut t1, &mut t2);
    }
    let tw = t.elapsed().as_secs_f64();
    let t = Instant::now();
    for ci in 0..NC * NC {
        nav.label_chunk(ci);
    }
    let tl = t.elapsed().as_secs_f64();
    let t = Instant::now();
    for ci in 0..NC * NC {
        nav.build_border(ci, 0);
        nav.build_border(ci, 1);
    }
    let tb = t.elapsed().as_secs_f64();
    let t = Instant::now();
    for ci in 0..NC * NC {
        nav.build_intra(ci);
    }
    let ti = t.elapsed().as_secs_f64();
    (nav, [tw, tl, tb, ti])
}

// ---------------- queries ----------------
fn astar_full(nav: &Nav, s: (usize, usize, u32), g: (usize, usize, u32), base: &[u32], gs: &mut Vec<u32>) -> (Option<u32>, usize) {
    let total = *base.last().unwrap() as usize;
    gs.clear();
    gs.resize(total, u32::MAX);
    let gid = |x: usize, y: usize, z: u32| (base[Nav::chunk_of(x, y)] + nav.local(x, y, z)) as usize;
    let hfn = |x: usize, y: usize| 10 * (x.abs_diff(g.0) + y.abs_diff(g.1)) as u32;
    let mut heap = BinaryHeap::new();
    gs[gid(s.0, s.1, s.2)] = 0;
    heap.push(Reverse((hfn(s.0, s.1), 0u32, pack(s.0, s.1, s.2))));
    let mut pops = 0;
    while let Some(Reverse((_, gc, p))) = heap.pop() {
        let (x, y, z) = unpack(p);
        if gc > gs[gid(x, y, z)] {
            continue;
        }
        pops += 1;
        if (x, y, z) == g {
            return (Some(gc), pops);
        }
        nav.for_nbrs(x, y, z, None, |nx, ny, nz| {
            let v = gid(nx, ny, nz);
            let ng = gc + 10;
            if ng < gs[v] {
                gs[v] = ng;
                heap.push(Reverse((ng + hfn(nx, ny), ng, pack(nx, ny, nz))));
            }
        });
    }
    (None, pops)
}

fn astar_hpa(nav: &Nav, s: (usize, usize, u32), g: (usize, usize, u32), epbase: &[u32]) -> (Option<u32>, usize) {
    // abstract node ids: epbase[chunk] + i; plus START = total, GOAL = total+1
    let total = *epbase.last().unwrap() as usize;
    let (cs, cg) = (Nav::chunk_of(s.0, s.1), Nav::chunk_of(g.0, g.1));
    let (mut out, mut q) = (Vec::new(), Vec::new());
    nav.bfs_chunk(cs, nav.local(s.0, s.1, s.2), &mut out, &mut q);
    let s_to: Vec<u32> = nav.chunks[cs].ep_node.iter().map(|&n| out[n as usize]).collect();
    let direct = if cs == cg { out[nav.local(g.0, g.1, g.2) as usize] } else { u32::MAX };
    nav.bfs_chunk(cg, nav.local(g.0, g.1, g.2), &mut out, &mut q);
    let g_to: Vec<u32> = nav.chunks[cg].ep_node.iter().map(|&n| out[n as usize]).collect();
    let pos = |id: usize| -> (usize, usize) {
        if id == total {
            return (s.0, s.1);
        }
        if id == total + 1 {
            return (g.0, g.1);
        }
        let ci = epbase.partition_point(|&b| b as usize <= id) - 1;
        let c = &nav.chunks[ci];
        let (x, y, _) = unpack(c.xyz[c.ep_node[id - epbase[ci] as usize] as usize]);
        (x, y)
    };
    let hfn = |id: usize| {
        let (x, y) = pos(id);
        10 * (x.abs_diff(g.0) + y.abs_diff(g.1)) as u32
    };
    let mut gs = vec![u32::MAX; total + 2];
    let mut heap = BinaryHeap::new();
    gs[total] = 0;
    heap.push(Reverse((hfn(total), 0u32, total)));
    let mut pops = 0;
    let mut best = direct;
    while let Some(Reverse((f, gc, u))) = heap.pop() {
        if f >= best {
            break;
        }
        if gc > gs[u] {
            continue;
        }
        pops += 1;
        let mut relax = |v: usize, c: u32, heap: &mut BinaryHeap<Reverse<(u32, u32, usize)>>| {
            if c == u32::MAX {
                return;
            }
            let ng = gc + c;
            if ng < gs[v] {
                gs[v] = ng;
                heap.push(Reverse((ng + hfn(v), ng, v)));
            }
        };
        if u == total {
            for (i, &d) in s_to.iter().enumerate() {
                relax(epbase[cs] as usize + i, d, &mut heap);
            }
            continue;
        }
        let ci = epbase.partition_point(|&b| b as usize <= u) - 1;
        let li = u - epbase[ci] as usize;
        let c = &nav.chunks[ci];
        let n = c.eps.len();
        if ci == cg && g_to[li] != u32::MAX {
            let ng = gc + g_to[li];
            if ng < best {
                best = ng;
            }
        }
        for j in 0..n {
            if j != li {
                relax(epbase[ci] as usize + j, c.dist[li * n + j], &mut heap);
            }
        }
        // partner across the border
        let (b, ts) = c.eps[li];
        let (bi, side) = (b as usize, ts & 1);
        let other_chunk = if side == 0 { if bi % 2 == 0 { bi / 2 + 1 } else { bi / 2 + NC } } else { bi / 2 };
        let oc = &nav.chunks[other_chunk];
        if let Some(k) = oc.eps.iter().position(|&(ob, ots)| ob == b && ots == (ts ^ 1)) {
            relax(epbase[other_chunk] as usize + k, 10, &mut heap);
        }
    }
    (if best == u32::MAX { None } else { Some(best) }, pops)
}

fn bases(nav: &Nav) -> (Vec<u32>, Vec<u32>) {
    let mut b = vec![0u32];
    let mut e = vec![0u32];
    for c in &nav.chunks {
        b.push(b.last().unwrap() + c.xyz.len() as u32);
        e.push(e.last().unwrap() + c.eps.len() as u32);
    }
    (b, e)
}

fn random_node(nav: &Nav, r: u64) -> Option<(usize, usize, u32)> {
    let (x, y) = ((r % W as u64) as usize, ((r >> 24) % W as u64) as usize);
    let m = nav.walk[y * W + x];
    if m == 0 { None } else { Some((x, y, m.trailing_zeros())) }
}

fn main() {
    let t = Instant::now();
    let mut world = gen_world(12345);
    println!("gen world {}x{}x64 (10 cm cells): {:.2} s", W, W, t.elapsed().as_secs_f64());

    // 1) correctness + speed of bit-parallel walk vs scalar reference on a 256x256 sub-area
    let mut walk = vec![0u64; W * W];
    let (mut t1, mut t2) = (Vec::new(), Vec::new());
    let (sx0, sy0, sn) = (384usize, 384usize, 256usize);
    let t = Instant::now();
    walk_bits(&world.occ, &mut walk, sx0, sy0, sx0 + sn, sy0 + sn, &mut t1, &mut t2);
    let tb = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let mut mism = 0;
    let mut cnt = 0u64;
    for y in sy0..sy0 + sn {
        for x in sx0..sx0 + sn {
            let r = walk_scalar(&world.occ, x, y);
            cnt += r.count_ones() as u64;
            if r != walk[y * W + x] {
                mism += 1;
            }
        }
    }
    let ts = t.elapsed().as_secs_f64();
    println!(
        "walk mask 256x256 cols: bit-parallel {:.3} ms ({:.1} ns/col), scalar ref {:.1} ms ({:.0} ns/col), mismatching columns {}, walkable cells {}",
        tb * 1e3,
        tb * 1e9 / (sn * sn) as f64,
        ts * 1e3,
        ts * 1e9 / (sn * sn) as f64,
        mism,
        cnt
    );

    // 2) full build
    let (mut nav, tt) = build_all(&world.occ);
    let nodes: usize = nav.chunks.iter().map(|c| c.xyz.len()).sum();
    let eps: usize = nav.chunks.iter().map(|c| c.eps.len()).sum();
    let maxeps = nav.chunks.iter().map(|c| c.eps.len()).max().unwrap();
    let nch = (NC * NC) as f64;
    println!(
        "full build {} chunks: walk {:.1} ms ({:.3} ms/chunk), label {:.1} ms, borders {:.1} ms, intra-BFS {:.1} ms ({:.3} ms/chunk); nodes {} ({:.2}/column), endpoints {} (max {}/chunk)",
        NC * NC,
        tt[0] * 1e3,
        tt[0] * 1e3 / nch,
        tt[1] * 1e3,
        tt[2] * 1e3,
        tt[3] * 1e3,
        tt[3] * 1e3 / nch,
        nodes,
        nodes as f64 / (W * W) as f64,
        eps,
        maxeps
    );

    // 3) queries: HPA* vs full A*
    let run_queries = |nav: &Nav, label: &str, seed: u64| {
        let (b, e) = bases(nav);
        let mut gs = Vec::new();
        let (mut tf, mut th, mut n, mut found, mut agree, mut ratio_sum, mut ratio_max, mut pf, mut ph) =
            (0.0, 0.0, 0, 0, 0, 0.0, 0.0f64, 0usize, 0usize);
        let mut k = 0u64;
        while n < 200 {
            k += 1;
            let (Some(s), Some(g)) = (random_node(nav, hash(seed + k * 2)), random_node(nav, hash(seed + k * 2 + 1))) else {
                continue;
            };
            n += 1;
            let t = Instant::now();
            let (cf, p1) = astar_full(nav, s, g, &b, &mut gs);
            tf += t.elapsed().as_secs_f64();
            let t = Instant::now();
            let (ch, p2) = astar_hpa(nav, s, g, &e);
            th += t.elapsed().as_secs_f64();
            pf += p1;
            ph += p2;
            if cf.is_some() == ch.is_some() {
                agree += 1;
            }
            if let (Some(a), Some(h)) = (cf, ch) {
                found += 1;
                let r = h as f64 / a.max(1) as f64;
                assert!(h >= a, "HPA cost below optimal?");
                ratio_sum += r;
                ratio_max = ratio_max.max(r);
            }
        }
        println!(
            "{label}: {n} random queries, reachable {found}, reachability agreement {agree}/{n}; full A* {:.2} ms/query ({} pops avg); HPA* {:.3} ms/query ({} pops avg, incl. 2 chunk BFS); HPA/opt cost ratio mean {:.4} max {:.4}",
            tf * 1e3 / n as f64,
            pf / n,
            th * 1e3 / n as f64,
            ph / n,
            ratio_sum / found.max(1) as f64,
            ratio_max
        );
    };
    run_queries(&nav, "before destruction", 1000);

    // 4) destruction: 50 spherical blasts r = 15..25 cells (1.5-2.5 m); incremental rebuild
    let mut times = Vec::new();
    let mut chunks_touched = Vec::new();
    for i in 0..50u64 {
        let r = hash(0xB1A57 ^ i);
        let (cx, cy) = (40 + (r % (W as u64 - 80)) as i64, 40 + ((r >> 20) % (W as u64 - 80)) as i64);
        let rad = 15 + ((r >> 40) % 11) as i64;
        let top = 64 - world.occ[cy as usize * W + cx as usize].leading_zeros() as i64;
        let cz = (top - 2).max(0);
        let t = Instant::now();
        // carve
        for y in (cy - rad).max(0)..(cy + rad + 1).min(W as i64) {
            for x in (cx - rad).max(0)..(cx + rad + 1).min(W as i64) {
                let d2 = (x - cx).pow(2) + (y - cy).pow(2);
                if d2 > rad * rad {
                    continue;
                }
                let hz = (((rad * rad - d2) as f64).sqrt()) as i64;
                let (z0, z1) = ((cz - hz).max(0) as u32, (cz + hz + 1).min(64) as u32);
                if z0 < z1 {
                    let m = if z1 - z0 == 64 { !0 } else { ((1u64 << (z1 - z0)) - 1) << z0 };
                    world.occ[y as usize * W + x as usize] &= !m;
                }
            }
        }
        let tcarve = t.elapsed().as_secs_f64();
        let t = Instant::now();
        // dirty column rectangle: blast bbox + R (erosion) ; dirty chunks = chunks overlapping it
        let m = rad + R;
        let (dx0, dy0) = (((cx - m).max(0)) as usize, ((cy - m).max(0)) as usize);
        let (dx1, dy1) = (((cx + m + 1).min(W as i64)) as usize, ((cy + m + 1).min(W as i64)) as usize);
        let mut dirty = Vec::new();
        for ccy in dy0 / CS..=(dy1 - 1) / CS {
            for ccx in dx0 / CS..=(dx1 - 1) / CS {
                dirty.push(ccy * NC + ccx);
            }
        }
        walk_bits(&world.occ, &mut nav.walk, dx0, dy0, dx1, dy1, &mut t1, &mut t2);
        for &ci in &dirty {
            nav.label_chunk(ci);
        }
        // borders touching dirty chunks (own east/north + west neighbour's east + south neighbour's north)
        let mut bset = Vec::new();
        for &ci in &dirty {
            bset.push((ci, 0));
            bset.push((ci, 1));
            if ci % NC > 0 {
                bset.push((ci - 1, 0));
            }
            if ci / NC > 0 {
                bset.push((ci - NC, 1));
            }
        }
        bset.sort();
        bset.dedup();
        // snapshot border transitions, rebuild, then only re-run intra BFS for non-dirty neighbours
        // whose own-side endpoint list actually changed
        let before: Vec<Border> = bset.iter().map(|&(ci, d)| nav.borders[ci * 2 + d].clone()).collect();
        for &(ci, d) in &bset {
            nav.build_border(ci, d);
        }
        let mut iset = dirty.clone();
        for (k, &(ci, d)) in bset.iter().enumerate() {
            let o = if d == 0 { ci + 1 } else { ci + NC };
            let has_o = (d == 0 && ci % NC + 1 < NC) || (d == 1 && ci / NC + 1 < NC);
            let (old, new) = (&before[k].tr, &nav.borders[ci * 2 + d].tr);
            let a_changed = old.len() != new.len() || old.iter().zip(new).any(|(x, y)| x.0 != y.0);
            let b_changed = old.len() != new.len() || old.iter().zip(new).any(|(x, y)| x.1 != y.1);
            if a_changed || !SKIP_UNCHANGED {
                iset.push(ci);
            }
            if has_o && (b_changed || !SKIP_UNCHANGED) {
                iset.push(o);
            }
        }
        iset.sort();
        iset.dedup();
        for &ci in &iset {
            nav.build_intra(ci);
        }
        times.push((tcarve, t.elapsed().as_secs_f64()));
        chunks_touched.push((dirty.len(), iset.len()));
    }
    let n = times.len() as f64;
    let mean_up = times.iter().map(|t| t.1).sum::<f64>() / n;
    let mut ups: Vec<f64> = times.iter().map(|t| t.1).collect();
    ups.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "50 blasts (r 1.5-2.5 m): nav update mean {:.2} ms, median {:.2} ms, max {:.2} ms; dirty chunks mean {:.1}, intra-rebuilt chunks mean {:.1}",
        mean_up * 1e3,
        ups[ups.len() / 2] * 1e3,
        ups.last().unwrap() * 1e3,
        chunks_touched.iter().map(|c| c.0).sum::<usize>() as f64 / n,
        chunks_touched.iter().map(|c| c.1).sum::<usize>() as f64 / n
    );
    // 5) verify incremental == from-scratch
    let (nav2, _) = build_all(&world.occ);
    let same_walk = nav2.walk == nav.walk;
    let same_eps = nav.chunks.iter().zip(&nav2.chunks).all(|(a, b)| a.eps == b.eps && a.dist == b.dist && a.xyz == b.xyz);
    println!("incremental vs rebuild-from-scratch: walk identical {same_walk}, abstract graph identical {same_eps}");
    run_queries(&nav, "after destruction", 5000);
}
