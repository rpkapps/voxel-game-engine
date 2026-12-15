fn main() {
    let entry = unsafe { ash::Entry::load().expect("vulkan loader") };
    let app = ash::vk::ApplicationInfo::default().api_version(ash::vk::make_api_version(0, 1, 3, 0));
    let ci = ash::vk::InstanceCreateInfo::default().application_info(&app);
    let inst = unsafe { entry.create_instance(&ci, None).expect("instance") };
    for pd in unsafe { inst.enumerate_physical_devices().unwrap() } {
        let p = unsafe { inst.get_physical_device_properties(pd) };
        println!("{:?} api {}", p.device_name_as_c_str().unwrap(), p.api_version);
    }
    unsafe { inst.destroy_instance(None) };
}
