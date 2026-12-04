//! The egui panel painted with Vulkan, as `egui_glow` paints it under
//! OpenGL: one pipeline (shaders/panel.vert and panel.frag, egui_glow's
//! own), a vertex and an index buffer filled each frame, egui's textures
//! as images, and a scissor for each mesh's clip rectangle, blended in
//! gamma space with alpha premultiplied.
//!
//! Written here and not taken from a crate: `egui-ash-renderer` 0.13, the
//! one kept up, is built for egui 0.36 where the editor has 0.34 (three-d
//! 0.19's), and brings `thiserror`, a procedural macro crate
//! (docs/plan/rendering.md, "The panel under Vulkan").

use super::gpu::{range, Buffer, Gpu, Image};
use crate::render::panel::Painted;
use ash::vk;
use std::collections::HashMap;
use three_d::egui;

const VERT: &[u8] = include_bytes!("shaders/panel.vert.spv");
const FRAG: &[u8] = include_bytes!("shaders/panel.frag.spv");

/// A texture egui asked for: its image, its size, and the descriptor set that samples it.
struct Texture {
    image: Image,
    size: [usize; 2],
    set: vk::DescriptorSet,
}

/// An egui drawing's painter: the panel's, or the recording mark's, each
/// with its own textures, since each egui context numbers its own.
pub struct Panel {
    set_layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    samplers: [vk::Sampler; 2],
    textures: HashMap<egui::TextureId, Texture>,
    /// the corners and indices, a buffer each for each of the two frames in flight
    vertices: [Option<Buffer>; 2],
    indices: [Option<Buffer>; 2],
    /// what textures were uploaded through, and the textures egui let go of,
    /// each with the frame it was last named in, freed once the card is
    /// done with that frame (see `renderer::Vulkan::begin`)
    staging: Vec<(u64, Buffer)>,
    retiring: Vec<(u64, Texture)>,
}

impl Panel {
    pub fn new(gpu: &Gpu, colour: vk::Format) -> Result<Panel, String> {
        let d = &gpu.device;
        unsafe {
            let binding = [vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT)];
            let set_layout = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&binding), None).map_err(|e| e.to_string())?;
            // (egui makes a texture for its fonts and one for each image shown: the editor shows none, so a few hundred is room to spare)
            let sizes = [vk::DescriptorPoolSize { ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER, descriptor_count: 256 }];
            let pool = d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().flags(vk::DescriptorPoolCreateFlags::FREE_DESCRIPTOR_SET).max_sets(256).pool_sizes(&sizes), None).map_err(|e| e.to_string())?;
            let push = [vk::PushConstantRange { stage_flags: vk::ShaderStageFlags::VERTEX, offset: 0, size: 8 }];
            let layout = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[set_layout]).push_constant_ranges(&push), None).map_err(|e| e.to_string())?;
            let (vert, frag) = (gpu.shader(VERT)?, gpu.shader(FRAG)?);
            let attributes = [(vk::Format::R32G32_SFLOAT, 0), (vk::Format::R32G32_SFLOAT, 8), (vk::Format::R8G8B8A8_UNORM, 16)];
            let look = super::gpu::Look { shaders: &[(vk::ShaderStageFlags::VERTEX, vert), (vk::ShaderStageFlags::FRAGMENT, frag)], vertices: Some((20, &attributes)), cull: vk::CullModeFlags::NONE, depth_test: false, depth_write: false, blend: Some(super::gpu::Blend::Premultiplied), colour: Some(colour), depth: None, samples: vk::SampleCountFlags::TYPE_1 };
            let pipeline = super::gpu::pipeline(gpu, layout, &look)?;
            d.destroy_shader_module(vert, None);
            d.destroy_shader_module(frag, None);
            let sampler = |filter: vk::Filter| d.create_sampler(&vk::SamplerCreateInfo::default().mag_filter(filter).min_filter(filter).address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE).address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE).address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE), None);
            let samplers = [sampler(vk::Filter::LINEAR).map_err(|e| e.to_string())?, sampler(vk::Filter::NEAREST).map_err(|e| e.to_string())?];
            Ok(Panel { set_layout, pool, layout, pipeline, samplers, textures: HashMap::new(), vertices: [None, None], indices: [None, None], staging: Vec::new(), retiring: Vec::new() })
        }
    }

    /// Free what only frames up to `done` named, which the card has finished.
    pub fn collect(&mut self, gpu: &Gpu, done: u64) {
        let (old, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.staging).into_iter().partition(|(frame, _)| *frame <= done);
        self.staging = kept;
        for (_, buffer) in old {
            gpu.free_buffer(&buffer);
        }
        let (old, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.retiring).into_iter().partition(|(frame, _)| *frame <= done);
        self.retiring = kept;
        for (_, texture) in old {
            self.retire(gpu, texture);
        }
    }

    /// The textures egui changed, copied in by `cb` before the panel is drawn, in frame `frame`.
    fn update_textures(&mut self, gpu: &Gpu, cb: vk::CommandBuffer, painted: &Painted, frame: u64) -> Result<(), String> {
        let d = &gpu.device;
        for (id, delta) in &painted.textures.set {
            let egui::ImageData::Color(image) = &delta.image;
            let size = image.size;
            // the whole texture made again, or a part of one written over
            if delta.pos.is_none() {
                if let Some(old) = self.textures.remove(id) {
                    self.retiring.push((frame, old));
                }
                let made = gpu.image(vk::Format::R8G8B8A8_UNORM, vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST, vk::ImageAspectFlags::COLOR, size[0] as u32, size[1] as u32)?;
                let set = unsafe { d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(self.pool).set_layouts(&[self.set_layout])) }.map_err(|e| e.to_string())?[0];
                let nearest = delta.options.magnification == egui::TextureFilter::Nearest;
                let info = [vk::DescriptorImageInfo { sampler: self.samplers[nearest as usize], image_view: made.view, image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL }];
                unsafe { d.update_descriptor_sets(&[vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).image_info(&info)], &[]) };
                self.textures.insert(*id, Texture { image: made, size, set });
            }
            let Some(texture) = self.textures.get(id) else { continue };
            let pos = delta.pos.unwrap_or([0, 0]);
            if pos[0] + size[0] > texture.size[0] || pos[1] + size[1] > texture.size[1] {
                continue;
            }
            let staging = gpu.mapped_buffer(size[0] * size[1] * 4, vk::BufferUsageFlags::TRANSFER_SRC, false)?;
            unsafe { std::ptr::copy_nonoverlapping(image.pixels.as_ptr() as *const u8, staging.mapped, size[0] * size[1] * 4) };
            let whole = delta.pos.is_none();
            unsafe {
                let to_write = [vk::ImageMemoryBarrier2::default().image(texture.image.image).subresource_range(range(vk::ImageAspectFlags::COLOR)).old_layout(if whole { vk::ImageLayout::UNDEFINED } else { vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL }).new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADER).dst_stage_mask(vk::PipelineStageFlags2::COPY).dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)];
                d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&to_write));
                let region = vk::BufferImageCopy::default().image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 }).image_offset(vk::Offset3D { x: pos[0] as i32, y: pos[1] as i32, z: 0 }).image_extent(vk::Extent3D { width: size[0] as u32, height: size[1] as u32, depth: 1 });
                d.cmd_copy_buffer_to_image(cb, staging.buffer, texture.image.image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &[region]);
                let to_read = [vk::ImageMemoryBarrier2::default().image(texture.image.image).subresource_range(range(vk::ImageAspectFlags::COLOR)).old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL).new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::COPY).src_access_mask(vk::AccessFlags2::TRANSFER_WRITE).dst_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADER).dst_access_mask(vk::AccessFlags2::SHADER_READ)];
                d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&to_read));
            }
            self.staging.push((frame, staging));
        }
        Ok(())
    }

    /// A texture no longer wanted. (The card is done with it: see `collect`.)
    fn retire(&mut self, gpu: &Gpu, texture: Texture) {
        unsafe {
            let _ = gpu.device.free_descriptor_sets(self.pool, &[texture.set]);
        }
        gpu.free_image(&texture.image);
    }

    /// A mapped buffer of at least `size` bytes in `slot`, made larger when it is too small.
    fn room(gpu: &Gpu, slot: &mut Option<Buffer>, size: usize, usage: vk::BufferUsageFlags) -> Result<*mut u8, String> {
        if slot.as_ref().is_none_or(|b| b.size < size) {
            if let Some(old) = slot.take() {
                gpu.free_buffer(&old);
            }
            *slot = Some(gpu.mapped_buffer((size * 3 / 2).max(1 << 16), usage, false)?);
        }
        Ok(slot.as_ref().map(|b| b.mapped).unwrap_or(std::ptr::null_mut()))
    }

    /// Record the drawing of `painted` over `target` (in COLOR_ATTACHMENT_OPTIMAL), `size` pixels.
    /// `frame` is the frame's number, whose buffers are those of its place in flight (`frame % 2`).
    pub fn draw(&mut self, gpu: &Gpu, cb: vk::CommandBuffer, target: vk::ImageView, size: [u32; 2], painted: &Painted, frame: u64) -> Result<(), String> {
        self.update_textures(gpu, cb, painted, frame)?;
        let slot = (frame % 2) as usize;
        let meshes: Vec<(&egui::Rect, &egui::Mesh)> = painted.primitives.iter().filter_map(|p| match &p.primitive {
            egui::epaint::Primitive::Mesh(mesh) if !mesh.indices.is_empty() => Some((&p.clip_rect, mesh)),
            _ => None,
        }).collect();
        let (corners, indices): (usize, usize) = meshes.iter().fold((0, 0), |(v, i), (_, m)| (v + m.vertices.len(), i + m.indices.len()));
        let d = &gpu.device;
        if corners > 0 {
            let vertex_at = Self::room(gpu, &mut self.vertices[slot], corners * 20, vk::BufferUsageFlags::VERTEX_BUFFER)? as *mut egui::epaint::Vertex;
            let index_at = Self::room(gpu, &mut self.indices[slot], indices * 4, vk::BufferUsageFlags::INDEX_BUFFER)? as *mut u32;
            let (mut v, mut i) = (0, 0);
            for (_, mesh) in &meshes {
                unsafe {
                    std::ptr::copy_nonoverlapping(mesh.vertices.as_ptr(), vertex_at.add(v), mesh.vertices.len());
                    std::ptr::copy_nonoverlapping(mesh.indices.as_ptr(), index_at.add(i), mesh.indices.len());
                }
                (v, i) = (v + mesh.vertices.len(), i + mesh.indices.len());
            }
        }
        unsafe {
            let colour = [vk::RenderingAttachmentInfo::default().image_view(target).image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::LOAD).store_op(vk::AttachmentStoreOp::STORE)];
            let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: size[0], height: size[1] } };
            d.cmd_begin_rendering(cb, &vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&colour));
            if corners > 0 {
                d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
                d.cmd_set_viewport(cb, 0, &[vk::Viewport { x: 0.0, y: 0.0, width: size[0] as f32, height: size[1] as f32, min_depth: 0.0, max_depth: 1.0 }]);
                let points = [size[0] as f32 / painted.pixels_per_point, size[1] as f32 / painted.pixels_per_point];
                let bytes = std::slice::from_raw_parts(points.as_ptr() as *const u8, 8);
                d.cmd_push_constants(cb, self.layout, vk::ShaderStageFlags::VERTEX, 0, bytes);
                d.cmd_bind_vertex_buffers(cb, 0, &[self.vertices[slot].as_ref().unwrap().buffer], &[0]);
                d.cmd_bind_index_buffer(cb, self.indices[slot].as_ref().unwrap().buffer, 0, vk::IndexType::UINT32);
                let (mut v, mut i) = (0i32, 0u32);
                for (clip, mesh) in &meshes {
                    // (the clip rectangle in pixels, inside the target, as egui_glow's scissor)
                    let ppp = painted.pixels_per_point;
                    let lo = [(clip.min.x * ppp).round().clamp(0.0, size[0] as f32), (clip.min.y * ppp).round().clamp(0.0, size[1] as f32)];
                    let hi = [(clip.max.x * ppp).round().clamp(lo[0], size[0] as f32), (clip.max.y * ppp).round().clamp(lo[1], size[1] as f32)];
                    let texture = self.textures.get(&mesh.texture_id);
                    if let (Some(texture), true) = (texture, hi[0] > lo[0] && hi[1] > lo[1]) {
                        d.cmd_set_scissor(cb, 0, &[vk::Rect2D { offset: vk::Offset2D { x: lo[0] as i32, y: lo[1] as i32 }, extent: vk::Extent2D { width: (hi[0] - lo[0]) as u32, height: (hi[1] - lo[1]) as u32 } }]);
                        d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, self.layout, 0, &[texture.set], &[]);
                        d.cmd_draw_indexed(cb, mesh.indices.len() as u32, 1, i, v, 0);
                    }
                    (v, i) = (v + mesh.vertices.len() as i32, i + mesh.indices.len() as u32);
                }
            }
            d.cmd_end_rendering(cb);
        }
        for id in &painted.textures.free {
            // (freed after the frame: this frame's commands may name it)
            if let Some(texture) = self.textures.remove(id) {
                self.retiring.push((frame, texture));
            }
        }
        Ok(())
    }

    pub fn destroy(&mut self, gpu: &Gpu) {
        let d = &gpu.device;
        for texture in self.textures.drain().map(|(_, t)| t).chain(self.retiring.drain(..).map(|(_, t)| t)) {
            gpu.free_image(&texture.image);
        }
        for buffer in self.staging.drain(..).map(|(_, b)| b).chain(self.vertices.iter_mut().flat_map(Option::take)).chain(self.indices.iter_mut().flat_map(Option::take)) {
            gpu.free_buffer(&buffer);
        }
        unsafe {
            d.destroy_pipeline(self.pipeline, None);
            d.destroy_pipeline_layout(self.layout, None);
            d.destroy_descriptor_pool(self.pool, None);
            d.destroy_descriptor_set_layout(self.set_layout, None);
            for sampler in self.samplers {
                d.destroy_sampler(sampler, None);
            }
        }
    }
}
