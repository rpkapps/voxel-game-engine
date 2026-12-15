@group(0) @binding(2) var<storage, read_write> img: array<u32>;
@group(0) @binding(1) var<storage, read_write> counter: atomic<u32>;
@group(0) @binding(0) var<storage, read_write> appended: array<u32>;

const W: u32 = 512u;
const H: u32 = 512u;

fn sdf(p: vec3<f32>) -> f32 {
    let q = p + 0.3 * vec3<f32>(sin(p.y * 3.1), cos(p.z * 2.3), sin(p.x * 1.7));
    return length(q) - 1.0 + 0.05 * sin(10.0 * p.x) * sin(10.0 * p.y) * sin(10.0 * p.z);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= W || gid.y >= H) { return; }
    let uv = (vec2<f32>(gid.xy) + 0.5) / vec2<f32>(f32(W), f32(H)) * 2.0 - 1.0;
    let ro = vec3<f32>(0.0, 0.0, -3.0);
    let rd = normalize(vec3<f32>(uv, 1.5));
    var t = 0.0;
    var hit = 0u;
    for (var i = 0; i < 96; i++) {
        let d = sdf(ro + rd * t);
        if (d < 0.001) { hit = 1u; break; }
        t += d;
        if (t > 10.0) { break; }
    }
    let p = ro + rd * t;
    let e = 0.001;
    let n = normalize(vec3<f32>(
        sdf(p + vec3<f32>(e, 0.0, 0.0)) - sdf(p - vec3<f32>(e, 0.0, 0.0)),
        sdf(p + vec3<f32>(0.0, e, 0.0)) - sdf(p - vec3<f32>(0.0, e, 0.0)),
        sdf(p + vec3<f32>(0.0, 0.0, e)) - sdf(p - vec3<f32>(0.0, 0.0, e))));
    let l = max(dot(n, normalize(vec3<f32>(1.0, 1.0, -1.0))), 0.0);
    let c = pow(l, 2.2) * exp(-0.1 * t) + 0.01 * t / (1.0 + t);
    let idx = gid.y * W + gid.x;
    img[idx] = bitcast<u32>(select(0.0, c, hit == 1u));
    if (((idx * 2654435761u) >> 16u) % 7u == 0u) {
        let k = atomicAdd(&counter, 1u);
        appended[k] = idx;
    }
}
