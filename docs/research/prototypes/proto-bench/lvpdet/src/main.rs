// Throwaway: is lavapipe output bit-reproducible across runs and LP_NUM_THREADS, and how far is it
// from a CPU f32 reference of the same shader? Also: is an atomic-append order reproducible?
const W: u32 = 512;
const H: u32 = 512;

fn fnv(data: &[u32]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &x in data {
        for b in x.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

fn sdf(p: [f32; 3]) -> f32 {
    let q = [p[0] + 0.3 * (p[1] * 3.1).sin(), p[1] + 0.3 * (p[2] * 2.3).cos(), p[2] + 0.3 * (p[0] * 1.7).sin()];
    (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt() - 1.0
        + 0.05 * (10.0 * p[0]).sin() * (10.0 * p[1]).sin() * (10.0 * p[2]).sin()
}
fn norm(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}
fn cpu_pixel(x: u32, y: u32) -> f32 {
    let u = ((x as f32 + 0.5) / W as f32) * 2.0 - 1.0;
    let v = ((y as f32 + 0.5) / H as f32) * 2.0 - 1.0;
    let ro = [0.0f32, 0.0, -3.0];
    let rd = norm([u, v, 1.5]);
    let mut t = 0.0f32;
    let mut hit = false;
    for _ in 0..96 {
        let d = sdf([ro[0] + rd[0] * t, ro[1] + rd[1] * t, ro[2] + rd[2] * t]);
        if d < 0.001 {
            hit = true;
            break;
        }
        t += d;
        if t > 10.0 {
            break;
        }
    }
    let p = [ro[0] + rd[0] * t, ro[1] + rd[1] * t, ro[2] + rd[2] * t];
    let e = 0.001;
    let g = |a: [f32; 3]| sdf(a);
    let n = norm([
        g([p[0] + e, p[1], p[2]]) - g([p[0] - e, p[1], p[2]]),
        g([p[0], p[1] + e, p[2]]) - g([p[0], p[1] - e, p[2]]),
        g([p[0], p[1], p[2] + e]) - g([p[0], p[1], p[2] - e]),
    ]);
    let ld = norm([1.0, 1.0, -1.0]);
    let l = (n[0] * ld[0] + n[1] * ld[1] + n[2] * ld[2]).max(0.0);
    let c = l.powf(2.2) * (-0.1 * t).exp() + 0.01 * t / (1.0 + t);
    if hit { c } else { 0.0 }
}

fn main() {
    let instance = wgpu::Instance::new({
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = wgpu::Backends::VULKAN;
        d
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("adapter");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("device");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
    });
    let pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let npx = (W * H) as u64;
    let mk = |size: u64, usage: wgpu::BufferUsages| {
        device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false })
    };
    let s = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
    let img = mk(npx * 4, s);
    let ctr = mk(4, s);
    let app = mk(npx * 4, s);
    let rb = mk(npx * 4 * 2 + 4, wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipe.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: img.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: ctr.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: app.as_entire_binding() },
        ],
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.clear_buffer(&ctr, 0, None);
    {
        let mut cp = enc.begin_compute_pass(&Default::default());
        cp.set_pipeline(&pipe);
        cp.set_bind_group(0, &bg, &[]);
        cp.dispatch_workgroups(W / 8, H / 8, 1);
    }
    enc.copy_buffer_to_buffer(&img, 0, &rb, 0, npx * 4);
    enc.copy_buffer_to_buffer(&app, 0, &rb, npx * 4, npx * 4);
    enc.copy_buffer_to_buffer(&ctr, 0, &rb, npx * 8, 4);
    queue.submit([enc.finish()]);
    rb.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let data: Vec<u32> = {
        let view = rb.slice(..).get_mapped_range().expect("range");
        view.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
    };
    let imgv = &data[..npx as usize];
    let count = data[2 * npx as usize] as usize;
    let appv = &data[npx as usize..npx as usize + count];
    let mut sorted = appv.to_vec();
    sorted.sort_unstable();
    let in_order = appv.windows(2).filter(|w| w[0] < w[1]).count();
    // CPU reference comparison
    let mut diff_px = 0usize;
    let mut max_ulp = 0u32;
    let mut max_abs = 0f32;
    let mut hitmask_diff = 0usize;
    for y in 0..H {
        for x in 0..W {
            let g = f32::from_bits(imgv[(y * W + x) as usize]);
            let c = cpu_pixel(x, y);
            if g.to_bits() != c.to_bits() {
                diff_px += 1;
                max_ulp = max_ulp.max((g.to_bits() as i64 - c.to_bits() as i64).unsigned_abs() as u32);
                max_abs = max_abs.max((g - c).abs());
                if (g == 0.0) != (c == 0.0) {
                    hitmask_diff += 1;
                }
            }
        }
    }
    println!(
        "{{\"lp_num_threads\":\"{}\",\"img_hash\":\"{:016x}\",\"append_count\":{},\"append_order_hash\":\"{:016x}\",\"append_sorted_hash\":\"{:016x}\",\"append_ascending_pairs_pct\":{:.1},\"cpu_ref_bit_diff_px\":{},\"cpu_ref_max_ulp\":{},\"cpu_ref_max_abs\":{:.3e},\"cpu_ref_hit_mismatch_px\":{}}}",
        std::env::var("LP_NUM_THREADS").unwrap_or_default(),
        fnv(imgv),
        count,
        fnv(appv),
        fnv(&sorted),
        100.0 * in_order as f64 / (count.max(2) - 1) as f64,
        diff_px,
        max_ulp,
        max_abs,
        hitmask_diff
    );
}
