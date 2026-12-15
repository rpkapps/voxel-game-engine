//! 1-bit-per-voxel occupancy grid stored as 4x4x4 bricks (one u64 per brick),
//! with a two-level DDA (brick level, then voxel level inside non-empty bricks).
//! Coordinates for tracing are in *voxel units*; the caller converts to metres.

pub struct Grid { pub nx: i32, pub ny: i32, pub nz: i32, pub bx: i32, pub by: i32, pub bz: i32, pub bricks: Vec<u64> }

#[derive(Clone, Copy, Debug)]
pub struct Hit { pub t: f64, pub axis: usize, pub cell: [i32; 3] }

#[inline(always)]
fn bit(x: i32, y: i32, z: i32) -> u64 { 1u64 << (((z & 3) << 4) | ((y & 3) << 2) | (x & 3)) }

impl Grid {
    pub fn new(nx: i32, ny: i32, nz: i32) -> Self {
        assert!(nx % 4 == 0 && ny % 4 == 0 && nz % 4 == 0);
        let (bx, by, bz) = (nx / 4, ny / 4, nz / 4);
        Grid { nx, ny, nz, bx, by, bz, bricks: vec![0; (bx * by * bz) as usize] }
    }
    #[inline(always)] pub fn bidx(&self, x: i32, y: i32, z: i32) -> usize { ((z * self.by + y) * self.bx + x) as usize }
    #[inline(always)] pub fn inside(&self, x: i32, y: i32, z: i32) -> bool { x >= 0 && y >= 0 && z >= 0 && x < self.nx && y < self.ny && z < self.nz }
    #[inline(always)]
    pub fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        self.bricks[self.bidx(x >> 2, y >> 2, z >> 2)] & bit(x, y, z) != 0
    }
    pub fn set(&mut self, x: i32, y: i32, z: i32, s: bool) {
        let i = self.bidx(x >> 2, y >> 2, z >> 2);
        if s { self.bricks[i] |= bit(x, y, z) } else { self.bricks[i] &= !bit(x, y, z) }
    }
    pub fn fill_box(&mut self, lo: [i32; 3], hi: [i32; 3], s: bool) {
        for z in lo[2].max(0)..hi[2].min(self.nz) { for y in lo[1].max(0)..hi[1].min(self.ny) { for x in lo[0].max(0)..hi[0].min(self.nx) { self.set(x, y, z, s); } } }
    }

    /// Trace ray o + t d (|d| = 1, voxel units). Returns first solid voxel entered with t <= tmax.
    /// None = no hit within tmax or ray left the grid (escape).
    pub fn trace(&self, o: [f64; 3], d: [f64; 3], tmax: f64) -> Option<Hit> {
        let step = [sgn(d[0]), sgn(d[1]), sgn(d[2])];
        let inv = [inv(d[0]), inv(d[1]), inv(d[2])];
        // brick-level DDA
        let mut cb = [(o[0] / 4.0).floor() as i32, (o[1] / 4.0).floor() as i32, (o[2] / 4.0).floor() as i32];
        if cb[0] < 0 || cb[1] < 0 || cb[2] < 0 || cb[0] >= self.bx || cb[1] >= self.by || cb[2] >= self.bz { return None; }
        let mut tm = [0f64; 3]; let mut td = [0f64; 3];
        for a in 0..3 {
            td[a] = 4.0 * inv[a].abs();
            tm[a] = if step[a] > 0 { ((cb[a] + 1) as f64 * 4.0 - o[a]) * inv[a] } else if step[a] < 0 { (cb[a] as f64 * 4.0 - o[a]) * inv[a] } else { f64::INFINITY };
        }
        let mut t_cur = 0.0f64; let mut axis = dominant(d);
        loop {
            if t_cur > tmax { return None; }
            let b = self.bricks[self.bidx(cb[0], cb[1], cb[2])];
            if b != 0 {
                if let Some(h) = self.fine(o, d, &step, &inv, t_cur, cb, axis, b) { return if h.t <= tmax { Some(h) } else { None }; }
            }
            let a = if tm[0] < tm[1] { if tm[0] < tm[2] { 0 } else { 2 } } else if tm[1] < tm[2] { 1 } else { 2 };
            t_cur = tm[a]; cb[a] += step[a]; axis = a; tm[a] += td[a];
            let lim = [self.bx, self.by, self.bz][a];
            if cb[a] < 0 || cb[a] >= lim { return None; }
        }
    }
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn fine(&self, o: [f64; 3], d: [f64; 3], step: &[i32; 3], inv: &[f64; 3], t0: f64, cb: [i32; 3], entry_axis: usize, bits: u64) -> Option<Hit> {
        let mut c = [0i32; 3]; let mut tm = [0f64; 3];
        for a in 0..3 {
            let p = o[a] + d[a] * t0;
            c[a] = (p.floor() as i32).clamp(cb[a] * 4, cb[a] * 4 + 3);
            tm[a] = if step[a] > 0 { ((c[a] + 1) as f64 - o[a]) * inv[a] } else if step[a] < 0 { (c[a] as f64 - o[a]) * inv[a] } else { f64::INFINITY };
        }
        let mut t = t0; let mut axis = entry_axis;
        loop {
            if bits & bit(c[0], c[1], c[2]) != 0 { return Some(Hit { t, axis, cell: c }); }
            let a = if tm[0] < tm[1] { if tm[0] < tm[2] { 0 } else { 2 } } else if tm[1] < tm[2] { 1 } else { 2 };
            t = tm[a]; c[a] += step[a]; axis = a; tm[a] += inv[a].abs();
            if (c[a] >> 2) != cb[a] { return None; }
        }
    }
    /// Line of sight between two points (voxel units): true if no solid voxel strictly between.
    pub fn los(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len < 1e-9 { return true; }
        let dn = [d[0] / len, d[1] / len, d[2] / len];
        match self.trace(a, dn, len) { Some(h) => h.t >= len - 1e-9, None => true }
    }
}
#[inline(always)] fn sgn(v: f64) -> i32 { if v > 0.0 { 1 } else if v < 0.0 { -1 } else { 0 } }
#[inline(always)] fn inv(v: f64) -> f64 { if v != 0.0 { 1.0 / v } else { f64::INFINITY } }
#[inline(always)] fn dominant(d: [f64; 3]) -> usize { let a = [d[0].abs(), d[1].abs(), d[2].abs()]; if a[0] >= a[1] && a[0] >= a[2] { 0 } else if a[1] >= a[2] { 1 } else { 2 } }

/// Reference implementation: brute-force fine stepping (for correctness test of trace()).
pub fn trace_reference(g: &Grid, o: [f64; 3], d: [f64; 3], tmax: f64) -> Option<[i32; 3]> {
    // tiny-step marching; finds first solid voxel (may miss grazing corner hits, used only on random rays)
    let dt = 1e-3; let mut t = 0.0;
    while t <= tmax {
        let p = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
        let c = [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32];
        if !g.inside(c[0], c[1], c[2]) { return None; }
        if g.solid(c[0], c[1], c[2]) { return Some(c); }
        t += dt;
    }
    None
}
