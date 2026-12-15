fn main() {
    let src = "@group(0) @binding(0) var<storage, read_write> b: array<u32>; @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) g: vec3<u32>) { b[g.x] = b[g.x] * 2u; }";
    let m = naga::front::wgsl::parse_str(src).unwrap();
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap();
    let spv = naga::back::spv::write_vec(&m, &info, &naga::back::spv::Options::default(), None).unwrap();
    println!("spv words {}", spv.len());
    let _ = unsafe { ash::Entry::load() }.is_ok();
}
