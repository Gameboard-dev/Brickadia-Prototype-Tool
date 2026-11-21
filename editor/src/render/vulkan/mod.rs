//! The Vulkan renderer (branch B of docs/plan/rendering.md), through `ash`.
//!
//! [`probe`] asks the computer whether a card offers what the renderer
//! needs, for the choice at start (`render::choose`); [`Vulkan`] draws
//! (`renderer`), on a window through its swapchain (`swapchain`) or off
//! the screen for a hidden editor.

mod gpu;
mod panel;
mod renderer;
mod store;
mod swapchain;

pub use renderer::Vulkan;

use super::Offer;
use ash::vk;

/// Whether a Vulkan card here offers what the renderer needs, and which:
/// the Vulkan loader (`vulkan-1.dll` on Windows), loaded at run time so
/// that a computer without it still starts; a device with Vulkan 1.3 and
/// its dynamic rendering and synchronization 2; and a queue that draws.
/// Mesh shaders are reported and not required: without them the boxes go
/// the vertex path. `Err` says, for the panel, what is missing.
///
/// Whether the window's surface takes a format the renderer draws in is
/// known only once the surface is made, and is checked there.
pub fn probe() -> Result<Offer, String> {
    // (Entry::load finds the loader where the system's library search does; it runs no code from it but the loader's own)
    let entry = unsafe { ash::Entry::load() }.map_err(|e| format!("no Vulkan loader on this computer ({e})"))?;
    let app = vk::ApplicationInfo::default().application_name(c"Brickloft").api_version(vk::API_VERSION_1_3);
    let instance = unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None) }.map_err(|e| format!("Vulkan would not start ({e})"))?;
    let found = best_card(&instance);
    unsafe { instance.destroy_instance(None) };
    found
}

/// The card to draw with: the best of those that offer what is needed, a
/// card of its own before one built into the processor.
fn best_card(instance: &ash::Instance) -> Result<Offer, String> {
    let cards = unsafe { instance.enumerate_physical_devices() }.map_err(|e| format!("Vulkan lists no cards ({e})"))?;
    let mut why_not = Vec::new();
    let mut best: Option<(bool, Offer)> = None;
    for card in cards {
        let properties = unsafe { instance.get_physical_device_properties(card) };
        let name = properties.device_name_as_c_str().map_or("a card".into(), |n| n.to_string_lossy().into_owned());
        match offer(instance, card, &properties, &name) {
            Ok(offer) => {
                let own = properties.device_type == vk::PhysicalDeviceType::DISCRETE_GPU;
                if best.as_ref().is_none_or(|(was_own, _)| own && !was_own) {
                    best = Some((own, offer));
                }
            }
            Err(why) => why_not.push(format!("{name}: {why}")),
        }
    }
    match best {
        Some((_, offer)) => Ok(offer),
        None if why_not.is_empty() => Err("Vulkan finds no card".into()),
        None => Err(format!("no card offers what the Vulkan renderer needs ({})", why_not.join("; "))),
    }
}

/// What `card` offers, or why it will not do.
fn offer(instance: &ash::Instance, card: vk::PhysicalDevice, properties: &vk::PhysicalDeviceProperties, name: &str) -> Result<Offer, String> {
    let version = format!("{}.{}", vk::api_version_major(properties.api_version), vk::api_version_minor(properties.api_version));
    if properties.api_version < vk::API_VERSION_1_3 {
        return Err(format!("Vulkan {version}, and 1.3 is needed"));
    }
    let mut v13 = vk::PhysicalDeviceVulkan13Features::default();
    let mut mesh = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
    let has_mesh_extension = unsafe { instance.enumerate_device_extension_properties(card) }.unwrap_or_default().iter().any(|e| e.extension_name_as_c_str() == Ok(ash::ext::mesh_shader::NAME));
    let mut asked = vk::PhysicalDeviceFeatures2::default().push_next(&mut v13);
    if has_mesh_extension {
        asked = asked.push_next(&mut mesh);
    }
    unsafe { instance.get_physical_device_features2(card, &mut asked) };
    if v13.dynamic_rendering != vk::TRUE || v13.synchronization2 != vk::TRUE {
        return Err("no dynamic rendering or synchronization 2".into());
    }
    let draws = unsafe { instance.get_physical_device_queue_family_properties(card) }.iter().any(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS));
    if !draws {
        return Err("no queue that draws".into());
    }
    // (the card's own memory: its heaps on the device, which a card built into the processor shares with it)
    let heaps = unsafe { instance.get_physical_device_memory_properties(card) };
    let memory = heaps.memory_heaps_as_slice().iter().filter(|h| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL)).map(|h| h.size).sum();
    Ok(Offer { card: name.to_string(), version, mesh_shaders: has_mesh_extension && mesh.mesh_shader == vk::TRUE, memory })
}

#[cfg(test)]
mod tests {
    /// Not a check of this computer, which may have no Vulkan: that the
    /// probe answers, either way, with something to say in the panel.
    #[test]
    fn the_probe_answers_with_a_card_or_a_reason() {
        let at = std::time::Instant::now();
        match super::probe() {
            Ok(offer) => assert!(!offer.card.is_empty() && offer.version.starts_with("1."), "{offer:?}"),
            Err(why) => assert!(!why.is_empty()),
        }
        // (asked at start only when it can change the choice; see render::choose)
        println!("probed in {:?}", at.elapsed());
    }
}
