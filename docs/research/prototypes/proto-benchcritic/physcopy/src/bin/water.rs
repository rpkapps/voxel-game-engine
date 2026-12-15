// Integer (fixed-point) virtual-pipe shallow water on a 2.5D column grid.
// Exact volume conservation by construction: every transfer is a debit+credit of the same integer.
// Units: height in 1/256 mm? -> we use 1 unit = 1/4096 of a 10 cm cell height (~0.0244 mm).
use std::time::Instant;
const N: usize = 512; // 512 x 512 columns of 10 cm = 51.2 m square
const UNIT_PER_CELL: i64 = 4096; // units per 10 cm
fn main() {
    let idx = |x: usize, z: usize| x + N * z;
    // terrain: bowl + ridge, in units
    let mut terr = vec![0i32; N * N];
    for z in 0..N { for x in 0..N {
        let dx = x as f64 - 256.0; let dz = z as f64 - 256.0;
        let h = (dx * dx + dz * dz).sqrt() * 0.08 + if (x / 64) % 2 == 0 { 3.0 } else { 0.0 };
        terr[idx(x, z)] = (h * UNIT_PER_CELL as f64) as i32;
    }}
    let mut w = vec![0i32; N * N];
    // dam break: a 10 m x 10 m block of water 2 m deep in one corner
    for z in 20..120 { for x in 20..120 { w[idx(x, z)] = (20 * UNIT_PER_CELL) as i32; } }
    let mut flux = vec![[0i32; 4]; N * N]; // outflow to -x,+x,-z,+z (units per step)
    let total0: i64 = w.iter().map(|&v| v as i64).sum();
    // pipe gain: flux += K * dh ; K = dt*g*A/l scaled; chosen for stability (K <= 1/4 per neighbour), in 1/256
    let k_num: i64 = 48; // 48/256 = 0.1875
    let damp_num: i64 = 250; // flux *= 250/256 (friction)
    let steps = 400;
    let t = Instant::now();
    for _ in 0..steps {
        // pass 1: fluxes (reads h, writes flux) -- data-parallel, order-independent
        for z in 0..N { for x in 0..N {
            let i = idx(x, z);
            let h = terr[i] as i64 + w[i] as i64;
            let nb = [if x > 0 { Some(i - 1) } else { None }, if x + 1 < N { Some(i + 1) } else { None },
                      if z > 0 { Some(i - N) } else { None }, if z + 1 < N { Some(i + N) } else { None }];
            let mut f = [0i64; 4]; let mut sum = 0i64;
            for d in 0..4 {
                if let Some(j) = nb[d] {
                    let dh = h - (terr[j] as i64 + w[j] as i64);
                    let v = ((flux[i][d] as i64 * damp_num) >> 8) + ((k_num * dh) >> 8);
                    f[d] = v.max(0); sum += f[d];
                }
            }
            let avail = w[i] as i64;
            if sum > avail && sum > 0 { for d in 0..4 { f[d] = f[d] * avail / sum; } } // integer scale-down: never exceeds water present
            for d in 0..4 { flux[i][d] = f[d] as i32; }
        }}
        // pass 2: depths (reads flux, writes w) -- inflow from neighbours' opposite outflow
        for z in 0..N { for x in 0..N {
            let i = idx(x, z);
            let mut dv = -(flux[i][0] as i64 + flux[i][1] as i64 + flux[i][2] as i64 + flux[i][3] as i64);
            if x > 0 { dv += flux[i - 1][1] as i64; }
            if x + 1 < N { dv += flux[i + 1][0] as i64; }
            if z > 0 { dv += flux[i - N][3] as i64; }
            if z + 1 < N { dv += flux[i + N][2] as i64; }
            w[i] = (w[i] as i64 + dv) as i32;
        }}
    }
    let el = t.elapsed().as_secs_f64();
    let total1: i64 = w.iter().map(|&v| v as i64).sum();
    let minw = *w.iter().min().unwrap();
    let wet = w.iter().filter(|&&v| v > 0).count();
    let mut hsh: u64 = 0xcbf29ce484222325; for &v in &w { hsh = (hsh ^ v as u64).wrapping_mul(0x100000001b3); }
    println!("{{\"bench\":\"int_virtual_pipes\",\"columns\":{},\"steps\":{},\"ns_per_column_step\":{:.2},\"ms_per_step\":{:.2},\"volume_before\":{},\"volume_after\":{},\"exact\":{},\"min_depth\":{},\"wet_columns\":{},\"state_hash\":\"{:016x}\"}}",
        N * N, steps, el * 1e9 / (N * N * steps) as f64, el * 1e3 / steps as f64, total0, total1, total0 == total1, minw, wet, hsh);
}
