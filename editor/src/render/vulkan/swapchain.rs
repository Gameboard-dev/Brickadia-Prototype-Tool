//! The window's swapchain: the images Windows shows, one of which each
//! frame is copied into from the image the frame was drawn in, and shown.
//!
//! The frame is drawn in an image of the renderer's own (`Vulkan::colour`)
//! and copied here at the end, not drawn in the swapchain's image itself:
//! a screenshot, a GIF's picture and Claude's view read the frame back
//! before it is shown, and drawing always in one image keeps that one
//! path for the hidden editor and the window alike. The copy is a blit of
//! 8 MB at 1920x1080, a few hundredths of a millisecond on the card.
//!
//! FIFO, which every driver has, waits for the screen's refresh as the
//! OpenGL window does (three-d's `SurfaceSettings` asks for vsync).
//! https://registry.khronos.org/vulkan/specs/1.3-extensions/html/vkspec.html#VkPresentModeKHR

use super::gpu::{range, Gpu};
use ash::vk;

pub struct Swapchain {
    calls: ash::khr::swapchain::Device,
    swapchain: vk::SwapchainKHR,
    pub images: Vec<vk::Image>,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    /// signalled when an image is ready to be written, one for each frame in flight
    acquired: [vk::Semaphore; 2],
    /// signalled when an image is written and may be shown, one for each image
    written: Vec<vk::Semaphore>,
    /// the image acquired for the frame being recorded, and the semaphore it waits on
    pub held: Option<(u32, vk::Semaphore)>,
    /// frames shown, for the log's line once the first is
    shown: u64,
}

impl Swapchain {
    /// A swapchain on `gpu`'s surface, `size` large where the surface lets
    /// the size be chosen.
    pub fn new(gpu: &Gpu, size: [u32; 2]) -> Result<Swapchain, String> {
        let calls = ash::khr::swapchain::Device::new(&gpu.instance, &gpu.device);
        let semaphore = || unsafe { gpu.device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None) }.map_err(|e| e.to_string());
        let mut made = Swapchain { calls, swapchain: vk::SwapchainKHR::null(), images: Vec::new(), format: vk::Format::UNDEFINED, extent: vk::Extent2D::default(), acquired: [semaphore()?, semaphore()?], written: Vec::new(), held: None, shown: 0 };
        made.make(gpu, size)?;
        Ok(made)
    }

    /// Make the swapchain again at `size` (the window was resized, or the
    /// old one is out of date). The card must be idle.
    pub fn make(&mut self, gpu: &Gpu, size: [u32; 2]) -> Result<(), String> {
        let (surface_calls, surface) = gpu.surface.as_ref().ok_or("no surface")?;
        unsafe {
            let caps = surface_calls.get_physical_device_surface_capabilities(gpu.physical, *surface).map_err(|e| format!("the window's surface would not say what it takes ({e})"))?;
            let formats = surface_calls.get_physical_device_surface_formats(gpu.physical, *surface).map_err(|e| e.to_string())?;
            // (the frame is already sRGB in 8 bits: an _UNORM image shows it as it is, where _SRGB would encode it twice)
            let format = formats.iter().find(|f| matches!(f.format, vk::Format::B8G8R8A8_UNORM | vk::Format::R8G8B8A8_UNORM) && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR).ok_or("the window takes no 8-bit sRGB format the renderer draws in")?;
            if !caps.supported_usage_flags.contains(vk::ImageUsageFlags::TRANSFER_DST) {
                return Err("the window's images cannot be copied into".into());
            }
            // (u32::MAX: the surface takes the size of the swapchain, else it is the window's)
            let extent = if caps.current_extent.width == u32::MAX {
                vk::Extent2D { width: size[0].clamp(caps.min_image_extent.width, caps.max_image_extent.width), height: size[1].clamp(caps.min_image_extent.height, caps.max_image_extent.height) }
            } else {
                caps.current_extent
            };
            let count = if caps.max_image_count == 0 { caps.min_image_count + 1 } else { (caps.min_image_count + 1).min(caps.max_image_count) };
            let old = self.swapchain;
            let info = vk::SwapchainCreateInfoKHR::default()
                .surface(*surface)
                .min_image_count(count)
                .image_format(format.format)
                .image_color_space(format.color_space)
                .image_extent(extent)
                .image_array_layers(1)
                .image_usage(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::COLOR_ATTACHMENT)
                .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
                .pre_transform(caps.current_transform)
                .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
                .present_mode(vk::PresentModeKHR::FIFO)
                .clipped(true)
                .old_swapchain(old);
            self.swapchain = self.calls.create_swapchain(&info, None).map_err(|e| format!("no swapchain on the window ({e})"))?;
            if old != vk::SwapchainKHR::null() {
                self.calls.destroy_swapchain(old, None);
            }
            self.images = self.calls.get_swapchain_images(self.swapchain).map_err(|e| e.to_string())?;
            self.format = format.format;
            self.extent = extent;
            for semaphore in self.written.drain(..) {
                gpu.device.destroy_semaphore(semaphore, None);
            }
            for _ in &self.images {
                self.written.push(gpu.device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None).map_err(|e| e.to_string())?);
            }
            self.held = None;
        }
        Ok(())
    }

    /// Take an image to show the frame in `slot` (of the two in flight):
    /// `Ok(false)` if the swapchain must be made again first; an error if
    /// no image came within a second (the frame is then drawn, not shown).
    pub fn acquire(&mut self, slot: usize) -> Result<bool, String> {
        let semaphore = self.acquired[slot];
        match unsafe { self.calls.acquire_next_image(self.swapchain, 1_000_000_000, semaphore, vk::Fence::null()) } {
            Ok((index, _)) => {
                self.held = Some((index, semaphore));
                Ok(true)
            }
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(false),
            Err(e @ (vk::Result::TIMEOUT | vk::Result::NOT_READY)) => Err(format!("the window gave no image to draw in within a second ({e}); this frame is not shown")),
            Err(e) => Err(format!("no image of the window to draw in ({e})")),
        }
    }

    /// Record the copy of `from` (`size` large, in COLOR_ATTACHMENT_OPTIMAL)
    /// into the image acquired, left ready to be shown.
    pub fn record_copy(&self, gpu: &Gpu, cb: vk::CommandBuffer, from: vk::Image, size: [u32; 2]) {
        let Some((index, _)) = self.held else { return };
        let to = self.images[index as usize];
        let d = &gpu.device;
        unsafe {
            let before = [
                vk::ImageMemoryBarrier2::default().image(from).subresource_range(range(vk::ImageAspectFlags::COLOR)).old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT).src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE).dst_stage_mask(vk::PipelineStageFlags2::BLIT).dst_access_mask(vk::AccessFlags2::TRANSFER_READ),
                // (the acquire's semaphore is waited for at the copy's stage: see `Vulkan::send`)
                vk::ImageMemoryBarrier2::default().image(to).subresource_range(range(vk::ImageAspectFlags::COLOR)).old_layout(vk::ImageLayout::UNDEFINED).new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::BLIT).dst_stage_mask(vk::PipelineStageFlags2::BLIT).dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE),
            ];
            d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&before));
            // (a blit, not a copy: it turns RGBA into the BGRA most windows take)
            let layers = vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 };
            let (w, h) = (size[0].min(self.extent.width) as i32, size[1].min(self.extent.height) as i32);
            let corners = [vk::Offset3D { x: 0, y: 0, z: 0 }, vk::Offset3D { x: w, y: h, z: 1 }];
            let region = vk::ImageBlit { src_subresource: layers, src_offsets: corners, dst_subresource: layers, dst_offsets: corners };
            d.cmd_blit_image(cb, from, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, to, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &[region], vk::Filter::NEAREST);
            let after = [
                vk::ImageMemoryBarrier2::default().image(from).subresource_range(range(vk::ImageAspectFlags::COLOR)).old_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL).new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::BLIT).src_access_mask(vk::AccessFlags2::TRANSFER_READ).dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT).dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE),
                vk::ImageMemoryBarrier2::default().image(to).subresource_range(range(vk::ImageAspectFlags::COLOR)).old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL).new_layout(vk::ImageLayout::PRESENT_SRC_KHR).src_stage_mask(vk::PipelineStageFlags2::BLIT).src_access_mask(vk::AccessFlags2::TRANSFER_WRITE).dst_stage_mask(vk::PipelineStageFlags2::BOTTOM_OF_PIPE),
            ];
            d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&after));
        }
    }

    /// The semaphore the image acquired is written under, for the frame's submission to signal.
    pub fn written(&self) -> Option<vk::Semaphore> {
        self.held.map(|(index, _)| self.written[index as usize])
    }

    /// Show the image acquired, once the frame's submission has written it:
    /// `Ok(false)` if the swapchain must be made again (out of date; a
    /// suboptimal one is kept: see below).
    pub fn show(&mut self, queue: vk::Queue) -> Result<bool, String> {
        let Some((index, _)) = self.held.take() else { return Ok(true) };
        let (waits, swapchains, indices) = ([self.written[index as usize]], [self.swapchain], [index]);
        match unsafe { self.calls.queue_present(queue, &vk::PresentInfoKHR::default().wait_semaphores(&waits).swapchains(&swapchains).image_indices(&indices)) } {
            // (Suboptimal is shown and kept, not made again. The frame was
            // shown; the swapchain no longer matches the surface exactly,
            // which the Vulkan specification allows presenting to. On the
            // user's machine (2026-11-21) an NVIDIA window answered
            // suboptimal at its own size after every remake, so making it
            // again for that remade it every frame, waiting for the card each
            // time, and printed "out of date" each frame. A real change of
            // size comes as ERROR_OUT_OF_DATE_KHR, below or from `acquire`.)
            Ok(_suboptimal) => {
                self.shown += 1;
                if self.shown == 1 {
                    eprintln!("brickloft editor: Vulkan shows its first frame on the window ({}x{}, {}, FIFO)", self.extent.width, self.extent.height, if self.format == vk::Format::B8G8R8A8_UNORM { "BGRA" } else { "RGBA" });
                }
                Ok(true)
            }
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(false),
            Err(e) => Err(format!("the window would not show the frame ({e})")),
        }
    }

    /// Free it all. The card must be idle.
    pub fn destroy(&mut self, gpu: &Gpu) {
        unsafe {
            for semaphore in self.written.drain(..).chain(self.acquired) {
                gpu.device.destroy_semaphore(semaphore, None);
            }
            self.calls.destroy_swapchain(self.swapchain, None);
        }
    }
}
