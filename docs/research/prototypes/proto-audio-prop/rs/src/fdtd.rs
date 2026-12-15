//! 3D standard leapfrog (SLF) FDTD, 7-point stencil, f32, Courant number 1/sqrt(3).
//! p_next = 2 p - p_prev + l2 * (sum6 - 6 p), with l2 = 1/3. Writes p_next into the prev buffer.
pub fn step_slab(prev_slab: &mut [f32], cur: &[f32], n: usize, z0: usize, z1: usize) {
    let l2 = 1.0f32 / 3.0; let nn = n * n; let off = z0 * nn;
    for z in z0.max(1)..z1.min(n - 1) { for y in 1..n - 1 {
        let row = z * nn + y * n;
        for x in 1..n - 1 {
            let i = row + x;
            let s = cur[i - 1] + cur[i + 1] + cur[i - n] + cur[i + n] + cur[i - nn] + cur[i + nn];
            prev_slab[i - off] = 2.0 * cur[i] - prev_slab[i - off] + l2 * (s - 6.0 * cur[i]);
        }
    } }
}
pub fn step_parallel(prev: &mut [f32], cur: &[f32], n: usize, threads: usize) {
    let nn = n * n; let per = n.div_ceil(threads);
    std::thread::scope(|sc| {
        let mut rest: &mut [f32] = prev; let mut z0 = 0;
        while z0 < n {
            let z1 = (z0 + per).min(n);
            let (slab, r) = rest.split_at_mut((z1 - z0) * nn); rest = r;
            sc.spawn(move || step_slab(slab, cur, n, z0, z1));
            z0 = z1;
        }
    });
}
