// Representative two-level voxel DDA (brick table -> 8^3 brick occupancy masks).
// Written by the benchmark critic only to measure register pressure / ISA size offline.
struct Params { dims: vec3<u32>, width: u32, cam_pos: vec3<f32>, height: u32, cam_fwd: vec3<f32>, max_steps: u32 };
@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read> brick_table: array<u32>;   // 0 = empty, else 1 + brick index
@group(0) @binding(2) var<storage, read> brick_occ: array<u32>;     // 16 words (512 bits) per brick
@group(0) @binding(3) var<storage, read_write> out_hit: array<vec2<u32>>;

fn brick_at(c: vec3<i32>) -> u32 {
  if (any(c < vec3<i32>(0)) || any(vec3<u32>(c) >= P.dims)) { return 0xffffffffu; }
  let i = (u32(c.z) * P.dims.y + u32(c.y)) * P.dims.x + u32(c.x);
  return brick_table[i];
}

fn voxel_set(b: u32, v: vec3<i32>) -> bool {
  let bit = u32(v.x) + 8u * u32(v.y) + 64u * u32(v.z);
  return ((brick_occ[b * 16u + (bit >> 5u)] >> (bit & 31u)) & 1u) != 0u;
}

@compute @workgroup_size(8, 4, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  if (gid.x >= P.width || gid.y >= P.height) { return; }
  let uv = (vec2<f32>(gid.xy) + 0.5) / vec2<f32>(f32(P.width), f32(P.height)) * 2.0 - 1.0;
  let right = normalize(cross(P.cam_fwd, vec3<f32>(0.0, 1.0, 0.0)));
  let up = cross(right, P.cam_fwd);
  let rd = normalize(P.cam_fwd + uv.x * right + uv.y * up);
  let inv = 1.0 / rd;
  let step = vec3<i32>(sign(rd));
  // brick-level DDA (brick = 8 voxel units)
  var bc = vec3<i32>(floor(P.cam_pos / 8.0));
  var tmax = ((vec3<f32>(bc) + max(vec3<f32>(step), vec3<f32>(0.0))) * 8.0 - P.cam_pos) * inv;
  let tdelta = abs(8.0 * inv);
  var t = 0.0;
  var result = vec2<u32>(0xffffffffu, 0u);
  var steps = 0u;
  loop {
    if (steps >= P.max_steps) { break; }
    steps = steps + 1u;
    let e = brick_at(bc);
    if (e == 0xffffffffu) { break; }
    if (e != 0u) {
      // in-brick DDA
      let b = e - 1u;
      let p = P.cam_pos + rd * (t + 1e-4) - vec3<f32>(bc) * 8.0;
      var vc = clamp(vec3<i32>(floor(p)), vec3<i32>(0), vec3<i32>(7));
      var vt = ((vec3<f32>(vc) + max(vec3<f32>(step), vec3<f32>(0.0))) - p) * inv;
      let vd = abs(inv);
      var found = false;
      for (var k = 0u; k < 24u; k = k + 1u) {
        if (voxel_set(b, vc)) { found = true; break; }
        if (vt.x < vt.y && vt.x < vt.z) { vc.x += step.x; vt.x += vd.x; }
        else if (vt.y < vt.z) { vc.y += step.y; vt.y += vd.y; }
        else { vc.z += step.z; vt.z += vd.z; }
        if (any(vc < vec3<i32>(0)) || any(vc > vec3<i32>(7))) { break; }
      }
      if (found) { result = vec2<u32>(b, u32(vc.x) | (u32(vc.y) << 3u) | (u32(vc.z) << 6u)); break; }
    }
    if (tmax.x < tmax.y && tmax.x < tmax.z) { t = tmax.x; bc.x += step.x; tmax.x += tdelta.x; }
    else if (tmax.y < tmax.z) { t = tmax.y; bc.y += step.y; tmax.y += tdelta.y; }
    else { t = tmax.z; bc.z += step.z; tmax.z += tdelta.z; }
  }
  result.y = result.y | (steps << 16u);
  out_hit[gid.y * P.width + gid.x] = result;
}
