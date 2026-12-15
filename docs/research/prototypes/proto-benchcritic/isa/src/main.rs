// Offline ISA statistics for a WGSL compute kernel via Mesa RADV's null device
// (RADV_FORCE_FAMILY=<family>), or any other Vulkan driver exposing
// VK_KHR_pipeline_executable_properties. Throwaway critic prototype.
use ash::vk;
use std::ffi::CStr;

fn main() {
    let path = std::env::args().nth(1).unwrap_or("src/trace.wgsl".into());
    let src = std::fs::read_to_string(&path).expect("read wgsl");
    let module = naga::front::wgsl::parse_str(&src).expect("parse");
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&module).expect("validate");
    let spv = naga::back::spv::write_vec(&module, &info, &naga::back::spv::Options::default(), None).expect("spv");
    eprintln!("SPIR-V words: {}", spv.len());
    unsafe {
        let entry = ash::Entry::load().expect("load vulkan");
        let app = vk::ApplicationInfo::default().api_version(vk::make_api_version(0, 1, 3, 0));
        let inst = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).expect("instance");
        let pds = inst.enumerate_physical_devices().expect("pds");
        for pd in pds {
            let props = inst.get_physical_device_properties(pd);
            let name = CStr::from_ptr(props.device_name.as_ptr()).to_string_lossy().to_string();
            let exts = inst.enumerate_device_extension_properties(pd).unwrap();
            let has = exts.iter().any(|e| CStr::from_ptr(e.extension_name.as_ptr()) == ash::khr::pipeline_executable_properties::NAME);
            println!("device: {name}  pipeline_executable_properties={has}");
            if !has { continue; }
            let qp = [1.0f32];
            let qci = [vk::DeviceQueueCreateInfo::default().queue_family_index(0).queue_priorities(&qp)];
            let ext_names = [ash::khr::pipeline_executable_properties::NAME.as_ptr()];
            let mut pep = vk::PhysicalDevicePipelineExecutablePropertiesFeaturesKHR::default().pipeline_executable_info(true);
            let dci = vk::DeviceCreateInfo::default().queue_create_infos(&qci).enabled_extension_names(&ext_names).push_next(&mut pep);
            let dev = inst.create_device(pd, &dci, None).expect("device");
            let sm = dev.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&spv), None).unwrap();
            let bindings: Vec<_> = (0..4).map(|i| vk::DescriptorSetLayoutBinding::default().binding(i)
                .descriptor_type(if i == 0 { vk::DescriptorType::UNIFORM_BUFFER } else { vk::DescriptorType::STORAGE_BUFFER })
                .descriptor_count(1).stage_flags(vk::ShaderStageFlags::COMPUTE)).collect();
            let dsl = dev.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None).unwrap();
            let dsls = [dsl];
            let pl = dev.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&dsls), None).unwrap();
            let stage = vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(sm).name(c"main");
            let cpci = [vk::ComputePipelineCreateInfo::default().stage(stage).layout(pl)
                .flags(vk::PipelineCreateFlags::CAPTURE_STATISTICS_KHR)];
            let pipe = dev.create_compute_pipelines(vk::PipelineCache::null(), &cpci, None).map_err(|e| e.1).expect("pipeline")[0];
            let pe = ash::khr::pipeline_executable_properties::Device::new(&inst, &dev);
            let pinfo = vk::PipelineInfoKHR::default().pipeline(pipe);
            let execs = pe.get_pipeline_executable_properties(&pinfo).unwrap();
            for (i, e) in execs.iter().enumerate() {
                println!("  executable {i}: {} (subgroup {})", CStr::from_ptr(e.name.as_ptr()).to_string_lossy(), e.subgroup_size);
                let ei = vk::PipelineExecutableInfoKHR::default().pipeline(pipe).executable_index(i as u32);
                for s in pe.get_pipeline_executable_statistics(&ei).unwrap() {
                    let n = CStr::from_ptr(s.name.as_ptr()).to_string_lossy();
                    let v = match s.format {
                        vk::PipelineExecutableStatisticFormatKHR::UINT64 => s.value.u64.to_string(),
                        vk::PipelineExecutableStatisticFormatKHR::INT64 => s.value.i64.to_string(),
                        vk::PipelineExecutableStatisticFormatKHR::FLOAT64 => s.value.f64.to_string(),
                        _ => format!("{}", s.value.b32),
                    };
                    println!("    {n} = {v}");
                }
            }
            dev.destroy_pipeline(pipe, None);
            dev.destroy_device(None);
        }
    }
}
