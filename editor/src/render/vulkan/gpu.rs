//! The Vulkan device and the few kinds of thing the renderer makes on it:
//! buffers the processor writes where the card reads them, images, shader
//! modules and pipelines. Moved from the spike (examples/vulkan_spike.rs),
//! with each failure a message in place of a panic, so that a card that
//! fails here leaves the editor on OpenGL with the reason in the panel.
//!
//! Memory is taken a buffer or an image at a time, with no allocator: the
//! renderer makes a few large buffers (the bricks are kept in blocks of
//! them, see `store`) and a handful of images, well under the 4,096
//! allocations every driver allows, so an allocator would add a crate
//! (`gpu-allocator` also brings a procedural macro crate) for nothing.
//! https://registry.khronos.org/vulkan/specs/1.3/html/vkspec.html#limits-maxMemoryAllocationCount

use ash::vk;

pub const COLOUR: vk::Format = vk::Format::R8G8B8A8_UNORM;
pub const DEPTH: vk::Format = vk::Format::D32_SFLOAT;

pub struct Gpu {
    _entry: ash::Entry,
    pub instance: ash::Instance,
    pub physical: vk::PhysicalDevice,
    /// a window's surface, which the swapchain shows on (see `swapchain`), and the calls for it
    pub surface: Option<(ash::khr::surface::Instance, vk::SurfaceKHR)>,
    pub device: ash::Device,
    pub queue: vk::Queue,
    pub family: u32,
    /// the mesh shaders' calls, where the card has them
    pub mesh: Option<ash::ext::mesh_shader::Device>,
    /// nanoseconds a timestamp tick
    pub tick_ns: f64,
    memory: vk::PhysicalDeviceMemoryProperties,
}

/// A buffer and its memory, mapped where it is host-visible.
pub struct Buffer {
    pub buffer: vk::Buffer,
    pub memory: vk::DeviceMemory,
    pub mapped: *mut u8,
    pub size: usize,
}

/// An image, its view and its memory.
pub struct Image {
    pub image: vk::Image,
    pub view: vk::ImageView,
    memory: vk::DeviceMemory,
}

pub fn range(aspect: vk::ImageAspectFlags) -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange { aspect_mask: aspect, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 }
}

impl Gpu {
    /// Open the card `vulkan::probe` would choose (the discrete one, if
    /// there is one), with Vulkan 1.3's dynamic rendering and
    /// synchronization 2, and mesh shaders where it has them. With a
    /// `window` (its HWND and HINSTANCE), a surface on it as well, and the
    /// card's queue must be able to show on it.
    pub fn new(window: Option<(isize, isize)>) -> Result<Gpu, String> {
        unsafe {
            let entry = ash::Entry::load().map_err(|e| format!("no Vulkan loader on this computer ({e})"))?;
            let app = vk::ApplicationInfo::default().application_name(c"Brickloft").api_version(vk::API_VERSION_1_3);
            let surface_extensions = if window.is_some() { vec![ash::khr::surface::NAME.as_ptr(), ash::khr::win32_surface::NAME.as_ptr()] } else { Vec::new() };
            let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app).enabled_extension_names(&surface_extensions), None).map_err(|e| format!("Vulkan would not start ({e})"))?;
            // (the surface before the card is opened, which needs a queue that can show on it)
            let surface = match window {
                Some((hwnd, hinstance)) => {
                    let made = ash::khr::win32_surface::Instance::new(&entry, &instance).create_win32_surface(&vk::Win32SurfaceCreateInfoKHR::default().hwnd(hwnd).hinstance(hinstance), None);
                    match made {
                        Ok(surface) => Some((ash::khr::surface::Instance::new(&entry, &instance), surface)),
                        Err(e) => {
                            instance.destroy_instance(None);
                            return Err(format!("Vulkan could not draw on the window ({e})"));
                        }
                    }
                }
                None => None,
            };
            let fail = |why: String| {
                if let Some((calls, surface)) = &surface {
                    calls.destroy_surface(*surface, None);
                }
                instance.destroy_instance(None);
                why
            };
            let cards = instance.enumerate_physical_devices().map_err(|e| format!("Vulkan lists no cards ({e})"))?;
            let Some(physical) = cards.into_iter().filter(|&p| instance.get_physical_device_properties(p).api_version >= vk::API_VERSION_1_3).max_by_key(|&p| (instance.get_physical_device_properties(p).device_type == vk::PhysicalDeviceType::DISCRETE_GPU) as u8) else {
                return Err(fail("no card offers Vulkan 1.3".into()));
            };
            let properties = instance.get_physical_device_properties(physical);
            let has_mesh_extension = instance.enumerate_device_extension_properties(physical).unwrap_or_default().iter().any(|e| e.extension_name_as_c_str() == Ok(ash::ext::mesh_shader::NAME));
            let mut mesh_features = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
            if has_mesh_extension {
                let mut asked = vk::PhysicalDeviceFeatures2::default().push_next(&mut mesh_features);
                instance.get_physical_device_features2(physical, &mut asked);
            }
            // (mesh shaders off by BRICKLOFT_VULKAN_MESH=0, to try the vertex path on a card that has them)
            let has_mesh = has_mesh_extension && mesh_features.mesh_shader == vk::TRUE && std::env::var("BRICKLOFT_VULKAN_MESH").as_deref() != Ok("0");
            // (a queue that draws, and shows on the window if there is one: one queue does both on every desktop card)
            let shows = |n: usize| surface.as_ref().is_none_or(|(calls, surface)| calls.get_physical_device_surface_support(physical, n as u32, *surface).unwrap_or(false));
            let Some(family) = instance.get_physical_device_queue_family_properties(physical).iter().enumerate().position(|(n, f)| f.queue_flags.contains(vk::QueueFlags::GRAPHICS) && shows(n)) else {
                return Err(fail(if surface.is_some() { "no queue that draws and shows on the window".into() } else { "no queue that draws".into() }));
            };
            let family = family as u32;
            let priorities = [1.0];
            let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&priorities)];
            let mut v13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true).synchronization2(true).maintenance4(true);
            let mut mesh = vk::PhysicalDeviceMeshShaderFeaturesEXT::default().mesh_shader(true);
            let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut v13);
            if has_mesh {
                features = features.push_next(&mut mesh);
            }
            let mut extensions = vec![ash::khr::swapchain::NAME.as_ptr()];
            if has_mesh {
                extensions.push(ash::ext::mesh_shader::NAME.as_ptr());
            }
            if surface.is_none() {
                extensions.remove(0);
            }
            let device = match instance.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queues).enabled_extension_names(&extensions).push_next(&mut features), None) {
                Ok(device) => device,
                Err(e) => return Err(fail(format!("the card would not open ({e})"))),
            };
            let queue = device.get_device_queue(family, 0);
            let mesh = has_mesh.then(|| ash::ext::mesh_shader::Device::new(&instance, &device));
            let memory = instance.get_physical_device_memory_properties(physical);
            Ok(Gpu { _entry: entry, instance, physical, surface, device, queue, family, mesh, tick_ns: properties.limits.timestamp_period as f64, memory })
        }
    }

    /// A memory type of those `bits` allows with all of `want`.
    fn memory(&self, bits: u32, want: vk::MemoryPropertyFlags) -> Option<u32> {
        (0..self.memory.memory_type_count).find(|&i| bits >> i & 1 == 1 && self.memory.memory_types[i as usize].property_flags.contains(want))
    }

    /// A buffer the processor writes and the card reads where it stands:
    /// in the card's own memory if the card shows it to the processor
    /// (resizable BAR, which the 4060 Ti has), else in the processor's.
    /// `readback` asks for memory the processor reads quickly (cached), for
    /// pixels read back.
    pub fn mapped_buffer(&self, size: usize, usage: vk::BufferUsageFlags, readback: bool) -> Result<Buffer, String> {
        unsafe {
            let buffer = self.device.create_buffer(&vk::BufferCreateInfo::default().size(size.max(16) as u64).usage(usage), None).map_err(|e| format!("no buffer ({e})"))?;
            let needs = self.device.get_buffer_memory_requirements(buffer);
            let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let kind = if readback {
                self.memory(needs.memory_type_bits, host | vk::MemoryPropertyFlags::HOST_CACHED).or_else(|| self.memory(needs.memory_type_bits, host))
            } else {
                self.memory(needs.memory_type_bits, host | vk::MemoryPropertyFlags::DEVICE_LOCAL).or_else(|| self.memory(needs.memory_type_bits, host))
            };
            let kind = kind.ok_or("no memory the processor can write")?;
            // (the card's own memory the processor sees can run out first, 256 MB without resizable BAR: then the processor's)
            let allocate = |kind| self.device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(needs.size).memory_type_index(kind), None);
            let fallback = self.memory(needs.memory_type_bits, host).filter(|&other| other != kind);
            let memory = match (allocate(kind), fallback) {
                (Ok(memory), _) => Ok(memory),
                (Err(_), Some(other)) => allocate(other),
                (Err(e), None) => Err(e),
            };
            let memory = memory.map_err(|e| {
                self.device.destroy_buffer(buffer, None);
                format!("no memory for a buffer of {size} bytes ({e})")
            })?;
            self.device.bind_buffer_memory(buffer, memory, 0).map_err(|e| e.to_string())?;
            let mapped = self.device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).map_err(|e| e.to_string())? as *mut u8;
            Ok(Buffer { buffer, memory, mapped, size })
        }
    }

    pub fn free_buffer(&self, buffer: &Buffer) {
        unsafe {
            self.device.destroy_buffer(buffer.buffer, None);
            self.device.free_memory(buffer.memory, None);
        }
    }

    pub fn image(&self, format: vk::Format, usage: vk::ImageUsageFlags, aspect: vk::ImageAspectFlags, width: u32, height: u32) -> Result<Image, String> {
        self.image_sampled(format, usage, aspect, width, height, vk::SampleCountFlags::TYPE_1)
    }

    /// An image of `samples` samples a pixel (more than one: drawn in and resolved, see `renderer::Vulkan::samples`).
    pub fn image_sampled(&self, format: vk::Format, usage: vk::ImageUsageFlags, aspect: vk::ImageAspectFlags, width: u32, height: u32, samples: vk::SampleCountFlags) -> Result<Image, String> {
        unsafe {
            let image = self.device.create_image(&vk::ImageCreateInfo::default().image_type(vk::ImageType::TYPE_2D).format(format).extent(vk::Extent3D { width, height, depth: 1 }).mip_levels(1).array_layers(1).samples(samples).usage(usage), None).map_err(|e| format!("no image ({e})"))?;
            let needs = self.device.get_image_memory_requirements(image);
            let kind = self.memory(needs.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL).ok_or("no memory for an image")?;
            let memory = self.device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(needs.size).memory_type_index(kind), None).map_err(|e| format!("no memory for an image ({e})"))?;
            self.device.bind_image_memory(image, memory, 0).map_err(|e| e.to_string())?;
            let view = self.device.create_image_view(&vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(format).subresource_range(range(aspect)), None).map_err(|e| e.to_string())?;
            Ok(Image { image, view, memory })
        }
    }

    pub fn free_image(&self, image: &Image) {
        unsafe {
            self.device.destroy_image_view(image.view, None);
            self.device.destroy_image(image.image, None);
            self.device.free_memory(image.memory, None);
        }
    }

    pub fn shader(&self, spv: &[u8]) -> Result<vk::ShaderModule, String> {
        let words = ash::util::read_spv(&mut std::io::Cursor::new(spv)).map_err(|e| e.to_string())?;
        unsafe { self.device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None) }.map_err(|e| format!("a shader would not load ({e})"))
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_device(None);
            if let Some((calls, surface)) = &self.surface {
                calls.destroy_surface(*surface, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}

/// How a pipeline draws.
pub struct Look<'a> {
    /// the shaders, by stage
    pub shaders: &'a [(vk::ShaderStageFlags, vk::ShaderModule)],
    /// the vertex buffer's layout, for a vertex shader that reads one: its stride and each attribute's format and offset
    pub vertices: Option<(u32, &'a [(vk::Format, u32)])>,
    pub cull: vk::CullModeFlags,
    pub depth_test: bool,
    pub depth_write: bool,
    /// blended over what is there by its alpha (egui's colours are premultiplied)
    pub blend: Option<Blend>,
    /// the colour image's format; none for a pass that draws depth alone (the shadow map)
    pub colour: Option<vk::Format>,
    pub depth: Option<vk::Format>,
    /// samples a pixel (1, or more in a window: see `renderer::Vulkan::samples`)
    pub samples: vk::SampleCountFlags,
}

#[derive(Clone, Copy)]
pub enum Blend {
    /// src·α + dst·(1 − α), as three-d draws what is seen through
    Alpha,
    /// src + dst·(1 − α), as egui_glow draws the panel
    Premultiplied,
    /// The bricks seen through summed into two pictures of `colour` at
    /// once (see editor/src/through.rs): colours added, alphas multiplied
    /// by one less the source's. The one blend that takes two targets.
    Sum,
}

/// A pipeline as `look` says, drawn into one colour image and a depth image,
/// with dynamic rendering (no render pass objects) and the viewport and
/// scissor set when it is drawn.
pub fn pipeline(gpu: &Gpu, layout: vk::PipelineLayout, look: &Look) -> Result<vk::Pipeline, String> {
    let stages: Vec<vk::PipelineShaderStageCreateInfo> = look.shaders.iter().map(|(stage, module)| vk::PipelineShaderStageCreateInfo::default().stage(*stage).module(*module).name(c"main")).collect();
    let (stride, formats) = look.vertices.unwrap_or((0, &[]));
    let bindings = [vk::VertexInputBindingDescription { binding: 0, stride, input_rate: vk::VertexInputRate::VERTEX }];
    let attributes: Vec<vk::VertexInputAttributeDescription> = formats.iter().enumerate().map(|(n, &(format, offset))| vk::VertexInputAttributeDescription { location: n as u32, binding: 0, format, offset }).collect();
    let vertex_input = vk::PipelineVertexInputStateCreateInfo::default().vertex_binding_descriptions(if look.vertices.is_some() { &bindings } else { &[] }).vertex_attribute_descriptions(&attributes);
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).cull_mode(look.cull).front_face(vk::FrontFace::COUNTER_CLOCKWISE).line_width(1.0);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(look.samples);
    let depth = vk::PipelineDepthStencilStateCreateInfo::default().depth_test_enable(look.depth_test).depth_write_enable(look.depth_write).depth_compare_op(vk::CompareOp::LESS_OR_EQUAL);
    let blend_attachments = [match look.blend {
        Some(Blend::Sum) => vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::ONE)
            .dst_color_blend_factor(vk::BlendFactor::ONE)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ZERO)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .alpha_blend_op(vk::BlendOp::ADD)
            .color_write_mask(vk::ColorComponentFlags::RGBA),
        None => vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA),
        Some(blend) => vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(true)
            .src_color_blend_factor(match blend {
                Blend::Alpha => vk::BlendFactor::SRC_ALPHA,
                Blend::Premultiplied | Blend::Sum => vk::BlendFactor::ONE,
            })
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_DST_ALPHA)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE)
            .alpha_blend_op(vk::BlendOp::ADD)
            .color_write_mask(vk::ColorComponentFlags::RGBA),
    }];
    // (two pictures for the sums, one for the rest)
    let targets = if matches!(look.blend, Some(Blend::Sum)) { 2 } else { look.colour.is_some() as usize };
    let blend_attachments = vec![blend_attachments[0]; targets];
    let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attachments);
    let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);
    let colour_formats: Vec<vk::Format> = look.colour.into_iter().cycle().take(targets).collect();
    let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&colour_formats).depth_attachment_format(look.depth.unwrap_or(vk::Format::UNDEFINED));
    let mesh = look.shaders.iter().any(|(stage, _)| *stage == vk::ShaderStageFlags::MESH_EXT);
    let mut info = vk::GraphicsPipelineCreateInfo::default().stages(&stages).viewport_state(&viewport).rasterization_state(&raster).multisample_state(&multisample).depth_stencil_state(&depth).color_blend_state(&blend).dynamic_state(&dynamic).layout(layout).push_next(&mut rendering);
    if !mesh {
        info = info.vertex_input_state(&vertex_input).input_assembly_state(&assembly);
    }
    unsafe { gpu.device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None) }.map(|p| p[0]).map_err(|(_, e)| format!("a pipeline would not build ({e})"))
}
