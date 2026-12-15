// Print the feature/limit bits report 02 lists as open for the LOW tier, for whatever
// Vulkan device is enumerated (RADV null device via RADV_FORCE_FAMILY, lavapipe, ...).
use ash::vk;
use std::ffi::CStr;
fn main() { unsafe {
    let entry = ash::Entry::load().unwrap();
    let app = vk::ApplicationInfo::default().api_version(vk::make_api_version(0, 1, 3, 0));
    let inst = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).unwrap();
    for pd in inst.enumerate_physical_devices().unwrap() {
        let mut sg = vk::PhysicalDeviceSubgroupProperties::default();
        let mut sgc = vk::PhysicalDeviceSubgroupSizeControlProperties::default();
        let mut p2 = vk::PhysicalDeviceProperties2::default().push_next(&mut sg).push_next(&mut sgc);
        inst.get_physical_device_properties2(pd, &mut p2);
        let props = p2.properties;
        let name = CStr::from_ptr(props.device_name.as_ptr()).to_string_lossy().to_string();
        let mut a64 = vk::PhysicalDeviceShaderAtomicInt64Features::default();
        let mut v12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut f2 = vk::PhysicalDeviceFeatures2::default().push_next(&mut a64);
        inst.get_physical_device_features2(pd, &mut f2);
        let f = f2.features;
        let mut f2b = vk::PhysicalDeviceFeatures2::default().push_next(&mut v12);
        inst.get_physical_device_features2(pd, &mut f2b);
        let exts = inst.enumerate_device_extension_properties(pd).unwrap();
        let has = |n: &CStr| exts.iter().any(|e| CStr::from_ptr(e.extension_name.as_ptr()) == n);
        println!("{{\"device\":\"{name}\",\"maxStorageBufferRange\":{},\"maxComputeSharedMemorySize\":{},\"subgroupSize\":{},\"minSubgroupSize\":{},\"maxSubgroupSize\":{},\"shaderInt64\":{},\"shaderBufferInt64Atomics\":{},\"shaderFloat16\":{},\"runtimeDescriptorArray\":{},\"storageBufferArrayNonUniformIndexing\":{},\"timestampPeriod\":{},\"ray_query\":{},\"mesh_shader\":{},\"timestampComputeAndGraphics\":{}}}",
            props.limits.max_storage_buffer_range, props.limits.max_compute_shared_memory_size,
            sg.subgroup_size, sgc.min_subgroup_size, sgc.max_subgroup_size,
            f.shader_int64, a64.shader_buffer_int64_atomics, v12.shader_float16,
            v12.runtime_descriptor_array, v12.shader_storage_buffer_array_non_uniform_indexing,
            props.limits.timestamp_period, has(c"VK_KHR_ray_query"), has(c"VK_EXT_mesh_shader"), props.limits.timestamp_compute_and_graphics);
    }
}}
