// Throwaway critic probe (engineering lens). Questions:
// (1) Does a two-level f32 voxel DDA in WGSL on lavapipe return the same hit voxel/face as the
//     identical Rust f32 code? How many mismatches, and are they all near-ties (f64 margin)?
// (2) Do lavapipe outputs (DDA ids, and a float-heavy SDF image) change with LP_NATIVE_VECTOR_WIDTH
//     or LP_NUM_THREADS?
const NR: usize = 1 << 20;
const N: i32 = 64;

fn fnv(data: &[u32]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &x in data { for b in x.to_le_bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); } }
    h
}
fn hash32(mut x: u32) -> u32 { x ^= x >> 16; x = x.wrapping_mul(0x7feb352d); x ^= x >> 15; x = x.wrapping_mul(0x846ca68b); x ^= x >> 16; x }
fn unit(h: u32) -> f32 { (h >> 8) as f32 / 16777216.0 }

macro_rules! trace_impl {
    ($name:ident, $f:ty) => {
        // returns (result, min relative tie margin seen at decisions)
        fn $name(occ: &[u32], bocc: &[u32], o: [$f; 3], d0: [$f; 3], mode: u32) -> (u32, f64) {
            let vox = |c: [i32; 3]| { let i = (c[0] + 64 * (c[1] + 64 * c[2])) as u32; (occ[(i >> 5) as usize] >> (i & 31)) & 1 == 1 };
            let brk = |c: [i32; 3]| bocc[(c[0] + 8 * (c[1] + 8 * c[2])) as usize] != 0;
            let mut margin = f64::INFINITY;
            let mut argmin3 = |t: [$f; 3]| -> usize {
                let mut s = [t[0] as f64, t[1] as f64, t[2] as f64]; s.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let m = (s[1] - s[0]).abs() / s[1].abs().max(1e-30); if m < margin { margin = m; }
                if t[0] < t[1] { if t[0] < t[2] { 0 } else { 2 } } else if t[1] < t[2] { 1 } else { 2 }
            };
            let mut d = d0;
            for a in 0..3 { if d[a].abs() < 1e-8 { d[a] = if d[a] >= 0.0 { 1e-8 } else { -1e-8 }; } }
            let mut invd = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
            if mode & 2 != 0 { for a in 0..3 { let b = (invd[a] as f32).to_bits(); if b & 1 == 1 { invd[a] = f32::from_bits(b + 1) as $f; } } }
            let ta = [(0.0 - o[0]) * invd[0], (0.0 - o[1]) * invd[1], (0.0 - o[2]) * invd[2]];
            let tb = [(64.0 - o[0]) * invd[0], (64.0 - o[1]) * invd[1], (64.0 - o[2]) * invd[2]];
            let tlo = [ta[0].min(tb[0]), ta[1].min(tb[1]), ta[2].min(tb[2])];
            let thi = [ta[0].max(tb[0]), ta[1].max(tb[1]), ta[2].max(tb[2])];
            let t0 = tlo[0].max(tlo[1]).max(tlo[2]);
            let t1 = thi[0].min(thi[1]).min(thi[2]);
            if t1 < t0.max(0.0) { return (0xFFFF_FFFF, margin); }
            let mut t = t0.max(0.0);
            let mut face: usize = 3;
            if t0 > 0.0 { face = if tlo[0] >= tlo[1] && tlo[0] >= tlo[2] { 0 } else if tlo[1] >= tlo[2] { 1 } else { 2 }; }
            let stp = [if d[0] >= 0.0 { 1 } else { -1 }, if d[1] >= 0.0 { 1 } else { -1 }, if d[2] >= 0.0 { 1 } else { -1 }];
            let pos: [$f; 3] = [if stp[0] > 0 { 1.0 } else { 0.0 }, if stp[1] > 0 { 1.0 } else { 0.0 }, if stp[2] > 0 { 1.0 } else { 0.0 }];
            let p = if mode & 1 != 0 { [d[0].mul_add(t, o[0]), d[1].mul_add(t, o[1]), d[2].mul_add(t, o[2])] } else { [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t] };
            let mut bc = [0i32; 3];
            for a in 0..3 { bc[a] = ((p[a] * 0.125).floor() as i32).clamp(0, 7); }
            let tdb = [(8.0 * invd[0]).abs(), (8.0 * invd[1]).abs(), (8.0 * invd[2]).abs()];
            let mut tmb = [0.0 as $f; 3];
            for a in 0..3 { tmb[a] = ((bc[a] as $f + pos[a]) * 8.0 - o[a]) * invd[a]; }
            let tdv = [invd[0].abs(), invd[1].abs(), invd[2].abs()];
            for _ib in 0..64 {
                if brk(bc) {
                    let pv = if mode & 1 != 0 { [d[0].mul_add(t, o[0]), d[1].mul_add(t, o[1]), d[2].mul_add(t, o[2])] } else { [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t] };
                    let lo = [bc[0] * 8, bc[1] * 8, bc[2] * 8];
                    let mut vc = [0i32; 3];
                    for a in 0..3 { vc[a] = (pv[a].floor() as i32).clamp(lo[a], lo[a] + 7); }
                    let mut tmv = [0.0 as $f; 3];
                    for a in 0..3 { tmv[a] = ((vc[a] as $f + pos[a]) - o[a]) * invd[a]; }
                    let mut vf = face;
                    for _iv in 0..24 {
                        if vox(vc) { return (((vc[0] + 64 * (vc[1] + 64 * vc[2])) as u32) | ((vf as u32) << 20), margin); }
                        let a = argmin3(tmv);
                        vc[a] += stp[a]; tmv[a] += tdv[a]; vf = a;
                        if vc[a] < lo[a] || vc[a] > lo[a] + 7 { break; }
                    }
                }
                let a = argmin3(tmb);
                t = tmb[a]; bc[a] += stp[a]; tmb[a] += tdb[a]; face = a;
                if bc[a] < 0 || bc[a] > 7 { return (0xFFFF_FFFF, margin); }
            }
            (0xFFFF_FFFE, margin)
        }
    };
}
trace_impl!(trace32, f32);
trace_impl!(trace64, f64);

fn gpu_run(src: &str, entry_bufs: &[(&[u32], bool)], out_words: usize, groups: (u32, u32)) -> Vec<u32> {
    let instance = wgpu::Instance::new({ let mut d = wgpu::InstanceDescriptor::new_without_display_handle(); d.backends = wgpu::Backends::VULKAN; d });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("device");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(src.into()) });
    let pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
    let s = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
    let mut bufs = Vec::new();
    for (data, _) in entry_bufs {
        let b = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (data.len() * 4).max(4) as u64, usage: s, mapped_at_creation: false });
        let bytes: Vec<u8> = data.iter().flat_map(|x| x.to_le_bytes()).collect();
        if !bytes.is_empty() { queue.write_buffer(&b, 0, &bytes); }
        bufs.push(b);
    }
    let out = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (out_words * 4) as u64, usage: s, mapped_at_creation: false });
    let rb = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (out_words * 4) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let mut entries: Vec<wgpu::BindGroupEntry> = bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
    entries.push(wgpu::BindGroupEntry { binding: bufs.len() as u32, resource: out.as_entire_binding() });
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipe.get_bind_group_layout(0), entries: &entries });
    let mut enc = device.create_command_encoder(&Default::default());
    { let mut cp = enc.begin_compute_pass(&Default::default()); cp.set_pipeline(&pipe); cp.set_bind_group(0, &bg, &[]); cp.dispatch_workgroups(groups.0, groups.1, 1); }
    enc.copy_buffer_to_buffer(&out, 0, &rb, 0, (out_words * 4) as u64);
    queue.submit([enc.finish()]);
    rb.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let view = rb.slice(..).get_mapped_range().expect("range");
    view.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "dda".into());
    let env = format!("lp_threads={} lp_vw={}", std::env::var("LP_NUM_THREADS").unwrap_or_default(), std::env::var("LP_NATIVE_VECTOR_WIDTH").unwrap_or_default());
    if mode == "sdf" {
        let img = gpu_run(include_str!("sdf2.wgsl"), &[(&vec![0u32; 512 * 512], true), (&[0u32], true)], 512 * 512, (64, 64));
        let nz = img.iter().filter(|&&x| x != 0).count();
        println!("{{\"mode\":\"sdf\",\"env\":\"{}\",\"img_hash\":\"{:016x}\",\"nonzero\":{}}}", env, fnv(&img), nz);
        return;
    }
    // world
    let mut occ = vec![0u32; (N * N * N / 32) as usize];
    let mut bocc = vec![0u32; 512];
    for bz in 0..8 { for by in 0..8 { for bx in 0..8 {
        let bi = (bx + 8 * (by + 8 * bz)) as u32;
        if unit(hash32(bi ^ 0x1234_5678)) < 0.45 { continue; }
        let fill = 0.1 + 0.5 * unit(hash32(bi ^ 0x9e37_79b9));
        let mut any = false;
        for z in 0..8 { for y in 0..8 { for x in 0..8 {
            let c = [bx * 8 + x, by * 8 + y, bz * 8 + z];
            let i = (c[0] + 64 * (c[1] + 64 * c[2])) as u32;
            if unit(hash32(i.wrapping_mul(2654435761) ^ 0xabcdef)) < fill { occ[(i >> 5) as usize] |= 1 << (i & 31); any = true; }
        }}}
        if any { bocc[bi as usize] = 1; }
    }}}
    // rays: 70% random, 30% adversarial (axis-aligned / diagonal directions, integer or half-integer origins)
    let mut rays = vec![0f32; NR * 6];
    for r in 0..NR {
        let h = |k: u32| hash32((r as u32).wrapping_mul(0x27d4eb2d) ^ k.wrapping_mul(0x165667b1));
        let adv = unit(h(1)) < 0.3;
        let (o, d): ([f32; 3], [f32; 3]) = if !adv {
            let o = [-16.0 + 96.0 * unit(h(2)), -16.0 + 96.0 * unit(h(3)), -16.0 + 96.0 * unit(h(4))];
            let mut d = [unit(h(5)) * 2.0 - 1.0, unit(h(6)) * 2.0 - 1.0, unit(h(7)) * 2.0 - 1.0];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
            for a in 0..3 { d[a] /= l; }
            (o, d)
        } else {
            let q = |k: u32| ((h(k) % 128) as f32) * 0.5 - 0.0; // 0..63.5 half-integers
            let o = [q(2), q(3), q(4)];
            let choices = [0.0f32, 1.0, -1.0, 0.70710677, -0.70710677, 0.57735026, -0.57735026];
            let mut d = [choices[(h(5) % 7) as usize], choices[(h(6) % 7) as usize], choices[(h(7) % 7) as usize]];
            if d == [0.0, 0.0, 0.0] { d = [1.0, 0.0, 0.0]; }
            (o, d)
        };
        rays[r * 6..r * 6 + 3].copy_from_slice(&o);
        rays[r * 6 + 3..r * 6 + 6].copy_from_slice(&d);
    }
    let rays_u: Vec<u32> = rays.iter().map(|x| x.to_bits()).collect();
    let tg = std::time::Instant::now();
    let gpu = gpu_run(include_str!("dda.wgsl"), &[(&occ, false), (&bocc, false), (&rays_u, false)], NR, ((NR / 64) as u32, 1));
    let tg = tg.elapsed().as_secs_f64();
    let tc = std::time::Instant::now();
    let mut chk = 0u32; for r in 0..NR { chk ^= trace32(&occ, &bocc, [rays[r*6],rays[r*6+1],rays[r*6+2]], [rays[r*6+3],rays[r*6+4],rays[r*6+5]], 0).0; }
    let tc = tc.elapsed().as_secs_f64();
    eprintln!("timing: lavapipe incl. device+pipeline creation {:.3} s; cpu f32 1 thread {:.3} s (chk {:x})", tg, tc, chk);
    if std::env::var("TIMING_ONLY").is_ok() { return; }
    let dec = |m: f64| if m <= 0.0 { 0 } else { ((m.log10() + 8.0).floor().max(0.0) as usize).min(7) };
    let mut gpu_vs_cpu = 0usize; let mut hits = 0usize;
    let mut v_fma = 0usize; let mut v_rcp = 0usize; let mut v_64 = 0usize; let mut v_adv = [0usize; 3];
    let mut h_fma = [0usize; 8]; let mut h_rcp = [0usize; 8]; let mut h_64 = [0usize; 8];
    let mut cpu_out = vec![0u32; NR];
    for r in 0..NR {
        let o = [rays[r * 6], rays[r * 6 + 1], rays[r * 6 + 2]];
        let d = [rays[r * 6 + 3], rays[r * 6 + 4], rays[r * 6 + 5]];
        let isadv = unit(hash32((r as u32).wrapping_mul(0x27d4eb2d) ^ 1u32.wrapping_mul(0x165667b1))) < 0.3;
        let (c, _) = trace32(&occ, &bocc, o, d, 0);
        cpu_out[r] = c;
        let (cf, _) = trace32(&occ, &bocc, o, d, 1);
        let (cr, _) = trace32(&occ, &bocc, o, d, 2);
        let (c64, m64) = trace64(&occ, &bocc, [o[0] as f64, o[1] as f64, o[2] as f64], [d[0] as f64, d[1] as f64, d[2] as f64], 0);
        if c < 0xFFFF_FFFE { hits += 1; }
        if gpu[r] != c { gpu_vs_cpu += 1; }
        if cf != c { v_fma += 1; h_fma[dec(m64)] += 1; if isadv { v_adv[0] += 1; } }
        if cr != c { v_rcp += 1; h_rcp[dec(m64)] += 1; if isadv { v_adv[1] += 1; } }
        if c64 != c { v_64 += 1; h_64[dec(m64)] += 1; if isadv { v_adv[2] += 1; } }
    }
    println!("{{\"env\":\"{}\",\"rays\":{},\"cpu_hits\":{},\"gpu_hash\":\"{:016x}\",\"cpu_hash\":\"{:016x}\",\"lavapipe_vs_cpu_f32\":{},\"fma_variant_vs_f32\":{},\"rcp_1ulp_variant_vs_f32\":{},\"f64_vs_f32\":{},\"of_which_adversarial[fma,rcp,f64]\":{:?},\"hist_by_f64_tie_margin_decade(<1e-8..>=1e-1)\":{{\"fma\":{:?},\"rcp\":{:?},\"f64\":{:?}}}}}",
        env, NR, hits, fnv(&gpu), fnv(&cpu_out), gpu_vs_cpu, v_fma, v_rcp, v_64, v_adv, h_fma, h_rcp, h_64);
}
