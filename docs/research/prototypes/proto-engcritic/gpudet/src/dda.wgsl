// Two-level (8^3 brick -> voxel) f32 DDA over a 64^3 grid. Mirrors trace_cpu() in main.rs op for op.
@group(0) @binding(0) var<storage, read> occ: array<u32>;     // 64^3 bits
@group(0) @binding(1) var<storage, read> bocc: array<u32>;    // 512 brick flags
@group(0) @binding(2) var<storage, read> rays: array<f32>;    // 6 per ray
@group(0) @binding(3) var<storage, read_write> outp: array<u32>;

const NR: u32 = 1048576u;

fn vox(c: vec3<i32>) -> bool {
    let i = u32(c.x) + 64u * (u32(c.y) + 64u * u32(c.z));
    return ((occ[i >> 5u] >> (i & 31u)) & 1u) == 1u;
}
fn brk(c: vec3<i32>) -> bool {
    let i = u32(c.x) + 8u * (u32(c.y) + 8u * u32(c.z));
    return bocc[i] != 0u;
}
fn argmin3(t: vec3<f32>) -> i32 {
    if (t.x < t.y) { if (t.x < t.z) { return 0; } else { return 2; } }
    else { if (t.y < t.z) { return 1; } else { return 2; } }
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let r = gid.x;
    if (r >= NR) { return; }
    let o = vec3<f32>(rays[6u*r], rays[6u*r+1u], rays[6u*r+2u]);
    var d = vec3<f32>(rays[6u*r+3u], rays[6u*r+4u], rays[6u*r+5u]);
    for (var a = 0; a < 3; a++) { if (abs(d[a]) < 1e-8) { d[a] = select(-1e-8, 1e-8, d[a] >= 0.0); } }
    let invd = 1.0 / d;
    let ta = (vec3<f32>(0.0) - o) * invd;
    let tb = (vec3<f32>(64.0) - o) * invd;
    let tlo = min(ta, tb);
    let thi = max(ta, tb);
    let t0 = max(max(tlo.x, tlo.y), tlo.z);
    let t1 = min(min(thi.x, thi.y), thi.z);
    if (t1 < max(t0, 0.0)) { outp[r] = 0xFFFFFFFFu; return; }
    var t = max(t0, 0.0);
    var face = 3;
    if (t0 > 0.0) { if (tlo.x >= tlo.y && tlo.x >= tlo.z) { face = 0; } else if (tlo.y >= tlo.z) { face = 1; } else { face = 2; } }
    let stp = vec3<i32>(select(vec3<f32>(-1.0), vec3<f32>(1.0), d >= vec3<f32>(0.0)));
    let pos = vec3<f32>(select(vec3<i32>(0), vec3<i32>(1), stp > vec3<i32>(0)));
    let p = o + d * t;
    var bc = clamp(vec3<i32>(floor(p * 0.125)), vec3<i32>(0), vec3<i32>(7));
    let tdb = abs(8.0 * invd);
    var tmb = ((vec3<f32>(bc) + pos) * 8.0 - o) * invd;
    let tdv = abs(invd);
    for (var ib = 0; ib < 64; ib++) {
        if (brk(bc)) {
            let pv = o + d * t;
            let lo = bc * 8;
            var vc = clamp(vec3<i32>(floor(pv)), lo, lo + vec3<i32>(7));
            var tmv = ((vec3<f32>(vc) + pos) - o) * invd;
            var vf = face;
            for (var iv = 0; iv < 24; iv++) {
                if (vox(vc)) { outp[r] = (u32(vc.x) + 64u * (u32(vc.y) + 64u * u32(vc.z))) | (u32(vf) << 20u); return; }
                let a = argmin3(tmv);
                vc[a] += stp[a];
                tmv[a] += tdv[a];
                vf = a;
                if (vc[a] < lo[a] || vc[a] > lo[a] + 7) { break; }
            }
        }
        let a = argmin3(tmb);
        t = tmb[a];
        bc[a] += stp[a];
        tmb[a] += tdb[a];
        face = a;
        if (bc[a] < 0 || bc[a] > 7) { outp[r] = 0xFFFFFFFFu; return; }
    }
    outp[r] = 0xFFFFFFFEu;
}
