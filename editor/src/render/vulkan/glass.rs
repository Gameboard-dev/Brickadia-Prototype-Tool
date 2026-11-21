//! The bricks seen through under Vulkan, summed in any order and laid
//! over the solid bricks, as editor/src/through.rs does under OpenGL (see
//! there for why): the mix pass's set, and the two passes after the
//! scene's. A part of `renderer`, whose fields it reads.

use super::*;

impl Vulkan {
    /// Point the mix pass's set at `targets`' sums.
    pub(super) fn write_mix_set(gpu: &Gpu, set: vk::DescriptorSet, targets: &Targets) {
        let infos = targets.sums.each_ref().map(|s| [vk::DescriptorImageInfo { sampler: vk::Sampler::null(), image_view: s.view, image_layout: vk::ImageLayout::GENERAL }]);
        let writes = [0, 1].map(|n| vk::WriteDescriptorSet::default().dst_set(set).dst_binding(n).descriptor_type(vk::DescriptorType::STORAGE_IMAGE).image_info(&infos[n as usize]));
        unsafe { gpu.device.update_descriptor_sets(&writes, &[]) };
    }

    /// End the scene's pass, sum the bricks seen through (`draws`, in any
    /// order) into the two pictures of `Targets::sums`, tested against the
    /// solid bricks' depth, and begin the pass that lays them over the
    /// rest, which the dots, rings and arrows are drawn in after. As
    /// editor/src/through.rs does under OpenGL; see there for why.
    pub(super) fn record_glass(&self, set: vk::DescriptorSet, draws: &[(Mat4, u16, u32, u32)]) {
        let (d, cb, t) = (&self.gpu.device, self.cb(), &self.targets);
        let [width, height] = self.size;
        let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width, height } };
        let begin = |colours: &[vk::RenderingAttachmentInfo], depth: &vk::RenderingAttachmentInfo| unsafe {
            d.cmd_begin_rendering(cb, &vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(colours).depth_attachment(depth));
            // (upright, as the scene's pass: see `begin_pass`)
            d.cmd_set_viewport(cb, 0, &[vk::Viewport { x: 0.0, y: height as f32, width: width as f32, height: -(height as f32), min_depth: 0.0, max_depth: 1.0 }]);
            d.cmd_set_scissor(cb, 0, &[area]);
        };
        let colour_write = (vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT, vk::AccessFlags2::COLOR_ATTACHMENT_WRITE);
        let colour_again = (vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT, vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE);
        let tests = vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS;
        let depth_access = vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE;
        unsafe { d.cmd_end_rendering(cb) };
        // (the solid bricks' depth, written, now tested against)
        self.barrier(t.depth.image, vk::ImageAspectFlags::DEPTH, (vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL, tests, depth_access), (vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL, tests, depth_access));
        // nothing summed, and everything behind let through
        let clear = vk::ClearValue { color: vk::ClearColorValue { float32: [0.0, 0.0, 0.0, 1.0] } };
        let sums: Vec<vk::RenderingAttachmentInfo> = (0..2)
            .map(|n| match &t.sums_many {
                None => vk::RenderingAttachmentInfo::default().image_view(t.sums[n].view).image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::CLEAR).store_op(vk::AttachmentStoreOp::STORE).clear_value(clear),
                // (the samples' sums averaged: a sum over a pixel's samples is the sum of their averages, so the mean and what comes through are a pixel's)
                Some(many) => vk::RenderingAttachmentInfo::default().image_view(many[n].view).image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::CLEAR).store_op(vk::AttachmentStoreOp::DONT_CARE).clear_value(clear).resolve_mode(vk::ResolveModeFlags::AVERAGE).resolve_image_view(t.sums[n].view).resolve_image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL),
            })
            .collect();
        let depth = vk::RenderingAttachmentInfo::default().image_view(t.depth.view).image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::LOAD).store_op(vk::AttachmentStoreOp::STORE);
        begin(&sums, &depth);
        self.record_seen(self.seen_pipeline, set, draws);
        unsafe { d.cmd_end_rendering(cb) };
        // (the sums, written, now read by the mix's fragment shader; the scene's picture, and its samples, drawn on again)
        for sum in &t.sums {
            self.barrier(sum.image, vk::ImageAspectFlags::COLOR, colour_write, (vk::ImageLayout::GENERAL, vk::PipelineStageFlags2::FRAGMENT_SHADER, vk::AccessFlags2::SHADER_STORAGE_READ));
        }
        for image in std::iter::once(&t.colour).chain(t.samples.as_ref()) {
            self.barrier(image.image, vk::ImageAspectFlags::COLOR, colour_again, colour_again);
        }
        self.barrier(t.depth.image, vk::ImageAspectFlags::DEPTH, (vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL, tests, depth_access), (vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL, tests, depth_access));
        let scene = match &t.samples {
            None => vk::RenderingAttachmentInfo::default().image_view(t.colour.view).image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::LOAD).store_op(vk::AttachmentStoreOp::STORE),
            Some(many) => vk::RenderingAttachmentInfo::default().image_view(many.view).image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::LOAD).store_op(vk::AttachmentStoreOp::DONT_CARE).resolve_mode(vk::ResolveModeFlags::AVERAGE).resolve_image_view(t.colour.view).resolve_image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL),
        };
        let depth = vk::RenderingAttachmentInfo::default().image_view(t.depth.view).image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::LOAD).store_op(vk::AttachmentStoreOp::DONT_CARE);
        begin(&[scene], &depth);
        unsafe {
            d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, self.mix_pipeline);
            d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, self.mix_pipeline_layout, 0, &[self.mix_set], &[]);
            d.cmd_draw(cb, 3, 1, 0, 0);
        }
    }
}
