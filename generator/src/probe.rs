//! What the computer offers before anything of the runtime is installed or
//! loaded: the graphics cards Vulkan sees, with their own memory, and the
//! system libraries' paths. Asked once at start, so that the device can be
//! chosen, and the Install offer can say which device will draw, without
//! loading a DLL from the runtime folder (see `device::choose`).

use std::path::PathBuf;

/// The system folder (`C:\Windows\System32`), where the driver libraries
/// this program loads by name are: `nvml.dll` and `vulkan-1.dll`. They are
/// loaded by this full path, never by a search, so a file of the same name
/// in the current folder or on the PATH is never taken for them.
#[cfg(windows)]
pub fn system_folder() -> Option<PathBuf> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    }
    let mut buf = [0u16; 260];
    // SAFETY: a buffer of the size given
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    (n > 0 && n < buf.len()).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}

/// A system library's full path: in the system folder on Windows; the
/// bare name elsewhere, where the loader's own search is the system's.
pub fn system_library(name_windows: &str, name_other: &str) -> PathBuf {
    #[cfg(windows)]
    {
        let _ = name_other;
        system_folder().map_or_else(|| PathBuf::from(name_windows), |d| d.join(name_windows))
    }
    #[cfg(not(windows))]
    {
        let _ = name_windows;
        PathBuf::from(name_other)
    }
}

/// The graphics card (discrete or integrated) with the most memory of its
/// own that Vulkan sees: its name and bytes. `None` without a Vulkan
/// driver or such a card.
pub fn vulkan_card() -> Option<(String, u64)> {
    use ash::vk;
    // SAFETY: the system's Vulkan loader, by its full path; its initialiser has no preconditions
    let entry = unsafe { ash::Entry::load_from(system_library("vulkan-1.dll", "libvulkan.so.1")) }.ok()?;
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_0);
    // SAFETY: a valid create-info; the instance is destroyed below
    let instance = unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None) }.ok()?;
    // SAFETY: a live instance; the devices are only read
    let best = unsafe {
        instance
            .enumerate_physical_devices()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|d| {
                let p = instance.get_physical_device_properties(d);
                if !matches!(p.device_type, vk::PhysicalDeviceType::DISCRETE_GPU | vk::PhysicalDeviceType::INTEGRATED_GPU) {
                    return None;
                }
                let m = instance.get_physical_device_memory_properties(d);
                let own = m.memory_heaps_as_slice().iter().filter(|h| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL)).map(|h| h.size).max().unwrap_or(0);
                Some((p.device_name_as_c_str().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|_| "a graphics card".into()), own))
            })
            .max_by_key(|c| c.1)
    };
    // SAFETY: made above, destroyed once
    unsafe { instance.destroy_instance(None) };
    best
}

/// Bytes free on the disk that holds `path` (or its nearest existing
/// parent), for the Install offer; `None` if it cannot be read.
pub fn disk_free(path: &std::path::Path) -> Option<u64> {
    let mut p = path.to_path_buf();
    while !p.exists() {
        p = p.parent()?.to_path_buf();
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn GetDiskFreeSpaceExW(dir: *const u16, free_to_caller: *mut u64, total: *mut u64, total_free: *mut u64) -> i32;
        }
        let wide: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut free = 0u64;
        // SAFETY: a NUL-terminated path and out-pointers to a local (the other two may be null)
        (unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(free)
    }
    #[cfg(not(windows))]
    {
        let _ = p;
        None
    }
}
