fn main() {
    let instance = wgpu::Instance::new({ let mut d = wgpu::InstanceDescriptor::new_without_display_handle(); d.backends = wgpu::Backends::VULKAN; d });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("adapter");
    let info = adapter.get_info();
    let f = adapter.features();
    let l = adapter.limits();
    println!("{:?}", info);
    for (n, flag) in [
        ("EXPERIMENTAL_RAY_QUERY", wgpu::Features::EXPERIMENTAL_RAY_QUERY),
        ("EXPERIMENTAL_MESH_SHADER", wgpu::Features::EXPERIMENTAL_MESH_SHADER),
        ("SUBGROUP", wgpu::Features::SUBGROUP),
        ("SHADER_INT64", wgpu::Features::SHADER_INT64),
        ("SHADER_INT64_ATOMIC_MIN_MAX", wgpu::Features::SHADER_INT64_ATOMIC_MIN_MAX),
        ("SHADER_INT64_ATOMIC_ALL_OPS", wgpu::Features::SHADER_INT64_ATOMIC_ALL_OPS),
        ("TIMESTAMP_QUERY", wgpu::Features::TIMESTAMP_QUERY),
        ("TIMESTAMP_QUERY_INSIDE_PASSES", wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES),
        ("BUFFER_BINDING_ARRAY", wgpu::Features::BUFFER_BINDING_ARRAY),
        ("STORAGE_RESOURCE_BINDING_ARRAY", wgpu::Features::STORAGE_RESOURCE_BINDING_ARRAY),
        ("PARTIALLY_BOUND_BINDING_ARRAY", wgpu::Features::PARTIALLY_BOUND_BINDING_ARRAY),
        ("MULTI_DRAW_INDIRECT_COUNT", wgpu::Features::MULTI_DRAW_INDIRECT_COUNT),
        ("SHADER_F16", wgpu::Features::SHADER_F16),
        ("TEXTURE_INT64_ATOMIC", wgpu::Features::TEXTURE_INT64_ATOMIC),
        ("PASSTHROUGH_SHADERS", wgpu::Features::PASSTHROUGH_SHADERS),
    ] { println!("{:32} {}", n, f.contains(flag)); }
    println!("max_storage_buffer_binding_size {}", l.max_storage_buffer_binding_size);
    println!("max_buffer_size {}", l.max_buffer_size);
    println!("max_binding_array_elements_per_shader_stage {}", l.max_binding_array_elements_per_shader_stage);
    println!("max_compute_workgroup_storage_size {}", l.max_compute_workgroup_storage_size);
    println!("subgroup {} {}", info.subgroup_min_size, info.subgroup_max_size);
}
