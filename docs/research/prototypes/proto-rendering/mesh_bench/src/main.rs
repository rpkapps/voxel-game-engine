// Throwaway prototype: binary (bitmask) face culling + greedy merging on 64^3 chunks
// (62^3 interior + 1 voxel padding) at cm-scale voxel content. Measures quads and time.
use std::time::Instant;

const N: usize = 64;
const I0: usize = 1; // first interior index
const I1: usize = 62; // last interior index

#[inline] fn idx(x: usize, y: usize, z: usize) -> usize { x + N * (y + N * z) }

fn hash(mut x: u64) -> u64 { x = x.wrapping_add(0x9E3779B97F4A7C15); x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB); x ^ (x >> 31) }
fn h3(x: i64, y: i64, z: i64, s: u64) -> u64 { hash((x as u64).wrapping_mul(73856093) ^ (y as u64).wrapping_mul(19349663) ^ (z as u64).wrapping_mul(83492791) ^ s.wrapping_mul(0x51ED27)) }
fn rnd(x: i64, y: i64, z: i64, s: u64) -> f32 { (h3(x, y, z, s) >> 40) as f32 / (1u64 << 24) as f32 }
fn vnoise2(x: f32, z: f32, s: u64) -> f32 {
    let (xi, zi) = (x.floor() as i64, z.floor() as i64);
    let (fx, fz) = (x - x.floor(), z - z.floor());
    let (ux, uz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let a = rnd(xi, 0, zi, s); let b = rnd(xi + 1, 0, zi, s); let c = rnd(xi, 0, zi + 1, s); let d = rnd(xi + 1, 0, zi + 1, s);
    (a + (b - a) * ux) + ((c + (d - c) * ux) - (a + (b - a) * ux)) * uz
}
fn fbm(x: f32, z: f32, s: u64, oct: u32) -> f32 { let mut a = 0.5; let mut f = 1.0; let mut v = 0.0; for o in 0..oct { v += a * (vnoise2(x * f, z * f, s + o as u64) - 0.5); a *= 0.5; f *= 2.0; } v }

// ---- content generators: world-space origin (ox,oz) in voxels so chunks differ ----
fn gen(kind: &str, ox: i64, oz: i64, seed: u64) -> Vec<u8> {
    let mut v = vec![0u8; N * N * N];
    let base = 30.0f32;
    for z in 0..N { for x in 0..N {
        let (wx, wz) = ((ox + x as i64) as f32, (oz + z as i64) as f32);
        let smooth_h = base + 40.0 * fbm(wx / 256.0, wz / 256.0, seed, 3);
        let h = match kind {
            "smooth" => smooth_h,
            _ => smooth_h + 14.0 * fbm(wx / 24.0, wz / 24.0, seed + 11, 4) + (rnd(wx as i64, 1, wz as i64, seed) - 0.5) * 2.0,
        };
        let hi = h.round().clamp(0.0, (N - 1) as f32) as usize;
        for y in 0..=hi {
            let depth = hi - y;
            let patch = vnoise2(wx / 40.0, wz / 40.0, seed + 5);
            let mut m: u8 = if depth < 2 { if patch > 0.5 { 2 } else { 3 } } else if depth < 12 { 4 } else { 5 };
            if kind == "rough_matnoise" || kind == "grass" {
                if rnd(wx as i64, y as i64, wz as i64, seed + 77) < 0.3 { m = 6 + (h3(wx as i64, y as i64, wz as i64, 3) % 3) as u8; }
            }
            v[idx(x, y, z)] = m;
        }
        if kind == "grass" && hi + 1 < N && rnd(wx as i64, 7, wz as i64, seed + 9) < 0.25 {
            let bh = 2 + (h3(wx as i64, 0, wz as i64, seed + 13) % 9) as usize;
            for y in hi + 1..(hi + 1 + bh).min(N) { v[idx(x, y, z)] = 10; }
        }
    }}
    if kind == "rubble" {
        for i in v.iter_mut() { *i = 0; }
        // ground slab
        for z in 0..N { for x in 0..N { for y in 0..6 { v[idx(x, y, z)] = 5; } } }
        // pile of random axis-aligned debris boxes
        let mut k = 0u64;
        let mut placed = 0;
        while placed < 900 {
            k += 1;
            let r = |n: u64| (h3(ox, oz, k as i64, seed + n) % 1000) as f32 / 1000.0;
            let cx = r(1) * 64.0; let cz = r(2) * 64.0;
            let dist = ((cx - 32.0).powi(2) + (cz - 32.0).powi(2)).sqrt();
            let top = (50.0 - dist * 1.2).max(6.0);
            let cy = 6.0 + r(3) * (top - 6.0);
            let (sx, sy, sz) = (2.0 + r(4) * 10.0, 2.0 + r(5) * 6.0, 2.0 + r(6) * 10.0);
            let m = 11 + (h3(k as i64, 0, 0, seed) % 4) as u8;
            for z in (cz as i64)..((cz + sz) as i64) { for y in (cy as i64)..((cy + sy) as i64) { for x in (cx as i64)..((cx + sx) as i64) {
                if x >= 0 && y >= 0 && z >= 0 && (x as usize) < N && (y as usize) < N && (z as usize) < N { v[idx(x as usize, y as usize, z as usize)] = m; }
            }}}
            placed += 1;
        }
    }
    if kind == "wall_damaged" {
        for i in v.iter_mut() { *i = 0; }
        for z in 0..N { for y in 0..N { for x in 22..42 {
            // brick courses: alternating 2 materials per 8x4 brick with 1-voxel mortar
            let (bx, by) = ((z + (y / 5 % 2) * 4) / 9, y / 5);
            let mortar = (z + (y / 5 % 2) * 4) % 9 == 0 || y % 5 == 0;
            v[idx(x, y, z)] = if mortar { 20 } else { 21 + ((bx + by * 7) % 2) as u8 };
        }}}
        // carve craters (spheres with noisy radius)
        for c in 0..6u64 {
            let r = |n: u64| (h3(ox, oz, c as i64, seed + n) % 1000) as f32 / 1000.0;
            let (cx, cy, cz, rad) = (22.0 + r(1) * 20.0, r(2) * 64.0, r(3) * 64.0, 6.0 + r(4) * 12.0);
            for z in 0..N { for y in 0..N { for x in 0..N {
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2) + (z as f32 - cz).powi(2)).sqrt();
                if d < rad + (rnd(x as i64, y as i64, z as i64, seed + c) - 0.5) * 4.0 { v[idx(x, y, z)] = 0; }
            }}}
        }
    }
    v
}

// ---- mesher ----
#[derive(Default, Clone, Copy)]
struct Stats { faces: u64, quads: u64 }

// Generic over axis permutation: a = normal axis, (b, c) = plane axes. coord(a,b,c) -> (x,y,z)
#[inline(always)]
fn perm(axis: usize, a: usize, b: usize, c: usize) -> (usize, usize, usize) {
    match axis { 0 => (a, b, c), 1 => (b, a, c), _ => (b, c, a) }
}

fn occupancy(vox: &[u8]) -> Vec<[u64; N * N]> {
    // occupancy columns per axis: col[axis][b*N + c] bit a (an engine keeps these incrementally)
    let mut col = vec![[0u64; N * N]; 3];
    for z in 0..N { for y in 0..N { for x in 0..N {
        if vox[idx(x, y, z)] != 0 {
            col[0][y * N + z] |= 1u64 << x;
            col[1][x * N + z] |= 1u64 << y;
            col[2][x * N + y] |= 1u64 << z;
        }
    }}}
    col
}

fn mesh(vox: &[u8], col: &[[u64; N * N]], out: &mut Vec<u64>) -> Stats {
    out.clear();
    let mut st = Stats::default();
    let interior: u64 = ((1u64 << 63) - 1) & !1u64 & !(1u64 << 63); // bits 1..=62
    let mut planes = vec![0u64; N * N]; // planes[a*N + c] bit b
    for axis in 0..3 {
        for dir in 0..2 {
            for p in planes.iter_mut() { *p = 0; }
            // face masks -> planes
            for b in I0..=I1 { for c in I0..=I1 {
                let cv = col[axis][b * N + c];
                let f = if dir == 0 { cv & !(cv >> 1) } else { cv & !(cv << 1) } & interior;
                let mut m = f;
                while m != 0 { let a = m.trailing_zeros() as usize; m &= m - 1; planes[a * N + c] |= 1u64 << b; st.faces += 1; }
            }}
            // greedy merge per plane a, rows indexed by c, bits by b
            for a in I0..=I1 {
                for c in I0..=I1 {
                    loop {
                        let row = planes[a * N + c];
                        if row == 0 { break; }
                        let b0 = row.trailing_zeros() as usize;
                        let (x0, y0, z0) = perm(axis, a, b0, c);
                        let m = vox[idx(x0, y0, z0)];
                        let mut w = 1;
                        while b0 + w <= I1 && (row >> (b0 + w)) & 1 == 1 {
                            let (x, y, z) = perm(axis, a, b0 + w, c);
                            if vox[idx(x, y, z)] != m { break; }
                            w += 1;
                        }
                        let span: u64 = if w == 64 { !0 } else { ((1u64 << w) - 1) << b0 };
                        planes[a * N + c] &= !span;
                        let mut h = 1;
                        'grow: while c + h <= I1 {
                            let r2 = planes[a * N + c + h];
                            if r2 & span != span { break; }
                            for k in 0..w { let (x, y, z) = perm(axis, a, b0 + k, c + h); if vox[idx(x, y, z)] != m { break 'grow; } }
                            planes[a * N + c + h] &= !span;
                            h += 1;
                        }
                        // 8-byte quad: 6b a, 6b b, 6b c, 6b w-1, 6b h-1, 3b face dir | 32b material
                        let face = (axis * 2 + dir) as u64;
                        let q = (a as u64) | (b0 as u64) << 6 | (c as u64) << 12 | ((w - 1) as u64) << 18 | ((h - 1) as u64) << 24 | face << 30 | (m as u64) << 33;
                        out.push(q);
                        st.quads += 1;
                    }
                }
            }
        }
    }
    st
}

fn main() {
    let kinds = ["smooth", "rough", "rough_matnoise", "grass", "rubble", "wall_damaged"];
    let chunks = 24; // different chunks per kind
    let reps = 20;
    println!("kind,chunks,avg_solid_voxels,avg_faces,avg_quads,merge_ratio,avg_quad_bytes,mesh_median_us,mesh_p95_us,naive_occupancy_build_median_us,footprint_m2,quads_per_footprint_m2,mixed_bricks_per_chunk,brick_bytes_per_chunk_576B,exposed_voxels_per_chunk,exposed_frac_of_mixed_brick_slots");
    let mut out = Vec::with_capacity(1 << 18);
    for kind in kinds {
        let mut tot = Stats::default();
        let mut times = Vec::new(); let mut otimes: Vec<f64> = Vec::new();
        let mut solid = 0u64;
        let mut topcells = 0u64;
        let mut mixed_bricks = 0u64; let mut exposed = 0u64;
        for ci in 0..chunks {
            let vox = gen(kind, (ci as i64 % 6) * 62, (ci as i64 / 6) * 62, 1234);
            solid += vox.iter().filter(|&&m| m != 0).count() as u64;
            for z in 1..N-1 { for y in 1..N-1 { for x in 1..N-1 { if vox[idx(x,y,z)] != 0 && (vox[idx(x+1,y,z)]==0 || vox[idx(x-1,y,z)]==0 || vox[idx(x,y+1,z)]==0 || vox[idx(x,y-1,z)]==0 || vox[idx(x,y,z+1)]==0 || vox[idx(x,y,z-1)]==0) { exposed += 1; } } } }
            for bz in 0..8 { for by in 0..8 { for bx in 0..8 {
                let mut n = 0; for z in 0..8 { for y in 0..8 { for x in 0..8 { if vox[idx(bx*8+x, by*8+y, bz*8+z)] != 0 { n += 1; } } } }
                if n != 0 && n != 512 { mixed_bricks += 1; }
            }}}
            // count +Y faces for an "area" estimate in the interior (projected area proxy)
            let mut s = Stats::default();
            for r in 0..reps {
                let t0 = Instant::now();
                let col = occupancy(&vox);
                let t1 = Instant::now();
                s = mesh(&vox, &col, &mut out);
                let t2 = Instant::now();
                if r > 1 { times.push((t2 - t1).as_nanos() as f64 / 1000.0); otimes.push((t1 - t0).as_nanos() as f64 / 1000.0); }
            }
            tot.faces += s.faces; tot.quads += s.quads;
            topcells += 62 * 62;
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let med = times[times.len() / 2]; let p95 = times[times.len() * 95 / 100];
        otimes.sort_by(|a, b| a.partial_cmp(b).unwrap()); let omed = otimes[otimes.len() / 2];
        let c = chunks as f64;
        let area_m2 = (topcells as f64 / c) * 0.025 * 0.025; // projected footprint of one chunk (62x62 voxels at 2.5 cm)
        println!("{},{},{:.0},{:.0},{:.0},{:.2},{:.0},{:.1},{:.1},{:.1},{:.3},{:.0},{:.0},{:.0},{:.0},{:.3}", kind, chunks, solid as f64 / c, tot.faces as f64 / c, tot.quads as f64 / c,
            tot.faces as f64 / tot.quads as f64, tot.quads as f64 / c * 8.0, med, p95, omed, area_m2, tot.quads as f64 / c / area_m2, mixed_bricks as f64 / c, mixed_bricks as f64 / c * 576.0, exposed as f64 / c, exposed as f64 / (mixed_bricks as f64 * 512.0));
    }
}
