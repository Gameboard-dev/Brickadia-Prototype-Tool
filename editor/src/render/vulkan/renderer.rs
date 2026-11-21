//! The Vulkan renderer (docs/plan/rendering.md, branch B): the bricks kept
//! by set and tile in blocks the card reads where the processor wrote them
//! (`store`), drawn by mesh shaders where the card has them (box.mesh for
//! whole boxes, look.mesh for the other corner masks) and from each look's
//! mesh by look.vert otherwise, lit as three-d lights them (brick.frag),
//! with the panel painted by a pass of its own (`panel`).
//!
//! What it draws so far, and what it does not yet (see
//! brickloft-notes/vulkan28/handoff.md): the solid bricks and the panel,
//! off the screen (a hidden editor); not yet a window's swapchain, the
//! floor, the shadows, the stud marks, the bricks seen through, the dots,
//! rings and arrows, the carried brick, or a click's pick. Until it does,
//! `render::VULKAN_READY` is false and it is used only when asked for with
//! `BRICKLOFT_VULKAN_UNFINISHED=1` as well as `--renderer vulkan`.
//!
//! A frame is one command buffer, recorded as the frame loop calls and
//! sent when the frame ends (`present`), or before, to read its pixels
//! back. The next frame's first command waits for it (`begin`), and a tile
//! changed waits for it first (`settle`), since the card may still be
//! reading the bricks a tile is to free. A frame's processor work and the
//! card's do not overlap yet: with the card at 1 to 2 ms for the largest
//! scenes measured, that costs little, and two frames in flight is a later
//! step.

use super::gpu::{self, range, Buffer, Gpu, Image, COLOUR, DEPTH};
use super::panel::Panel;
use super::store::{Block, Brick, Run, Store, BLOCK};
use crate::render::{panel::Painted, Among, Counts, Egui, Hit, Layer, Renderer, Scene, Seen};
use crate::tiles::{Drawn, Key};
use ash::vk;
use brickloft_core::shapes::CUBE;
use std::collections::{BTreeMap, HashMap};
use three_d::{AxisAlignedBoundingBox, Camera, Frustum, InnerSpace, Mat4, PhysicalPoint, SquareMatrix, Vec3};

const BOX_MESH: &[u8] = include_bytes!("shaders/box.mesh.spv");
const LOOK_MESH: &[u8] = include_bytes!("shaders/look.mesh.spv");
const LOOK_VERT: &[u8] = include_bytes!("shaders/look.vert.spv");
const BRICK_FRAG: &[u8] = include_bytes!("shaders/brick.frag.spv");

/// Bricks a workgroup of box.mesh takes (its EACH).
const EACH: u32 = 10;

/// Timestamps kept for `timing`: two a ticket.
const TICKETS: u32 = 64;

/// What each brick draw is given (shaders/common.glsl's `Push`).
#[repr(C)]
#[derive(Clone, Copy)]
struct Push {
    model: [[f32; 4]; 4],
    eye_local: [f32; 4],
    first: u32,
    count: u32,
    look_face: u32,
    face_count: u32,
    per_group: u32,
    pad: u32,
}

/// The frame's camera and lights (shaders/common.glsl's `Frame`).
#[repr(C)]
#[derive(Clone, Copy)]
struct FrameData {
    view_projection: [[f32; 4]; 4],
    eye: [f32; 4],
    sun_direction: [f32; 4],
    sun_colour: [f32; 4],
    fill_direction: [f32; 4],
    fill_colour: [f32; 4],
    ambient_colour: [f32; 4],
}

/// A face of a look, for look.mesh: where its corners begin, how many, the
/// side of the unit box it lies in (6 for none), and which way it looks.
#[repr(C)]
#[derive(Clone, Copy)]
struct Face {
    first_corner: u32,
    count: u32,
    side: u32,
    pad: u32,
    normal: [f32; 4],
}

/// A tile's bricks on the card: a run of each look's, and its box on the set's lattice.
struct Tile {
    runs: Vec<(u16, Run)>,
    low: Vec3,
    high: Vec3,
}

struct Set {
    grid: Mat4,
    tiles: BTreeMap<Key, Tile>,
}

/// Every look's mesh, for look.vert, and the corner masks' faces, for look.mesh.
struct Looks {
    /// each look's corners: where they begin in `vertices` and how many
    corners: HashMap<u16, (u32, u32)>,
    /// for each corner mask look.mesh draws: where its faces begin, how many, and bricks a workgroup
    faces: HashMap<u16, (u32, u32, u32)>,
    vertices: Buffer,
    face_buffer: Buffer,
    face_corners: Buffer,
}

impl Looks {
    /// Moved from the spike: each triangle's corner with where on its face
    /// it is and the side of the box it lies in; and each corner mask but
    /// the whole box as its faces (a face is the triangles from one middle
    /// with one normal, see `mesh::shape_mesh`).
    fn new(gpu: &Gpu) -> Result<Looks, String> {
        let mut vertices: Vec<f32> = Vec::new();
        let mut corners = HashMap::new();
        for look in brickloft_core::special::looks() {
            let mesh = crate::mesh::look_mesh(look);
            let first = (vertices.len() / 6) as u32;
            for (triangle, rims) in mesh.positions.chunks_exact(3).zip(mesh.rim.chunks_exact(3)) {
                let side = (0..3).find_map(|k| if triangle.iter().all(|p| p[k].abs() < 1e-5) { Some(2 * k) } else if triangle.iter().all(|p| (p[k] - 1.0).abs() < 1e-5) { Some(2 * k + 1) } else { None }).unwrap_or(6);
                for (p, rim) in triangle.iter().zip(rims) {
                    vertices.extend([p[0], p[1], p[2], 0.5 * rim, 0.5, side as f32]);
                }
            }
            corners.insert(look, (first, mesh.positions.len() as u32));
        }
        let (mut faces, mut face_corners): (Vec<Face>, Vec<[f32; 4]>) = (Vec::new(), Vec::new());
        let mut by_faces = HashMap::new();
        for look in 0..CUBE as u16 {
            let mesh = crate::mesh::look_mesh(look);
            let look_face = faces.len() as u32;
            let (mut corners_in_look, mut triangles_in_look) = (0u32, 0u32);
            for (t, triangle) in mesh.positions.chunks_exact(3).enumerate() {
                let normal = mesh.normals[3 * t];
                // (the face's middle is kept just before its corners, to be known again by the face's next triangle)
                let same = faces.len() as u32 > look_face && faces.last().is_some_and(|f| f.normal[..3] == normal[..] && face_corners[f.first_corner as usize - 1][..3] == triangle[0][..]);
                if !same {
                    face_corners.push([triangle[0][0], triangle[0][1], triangle[0][2], 0.0]);
                    faces.push(Face { first_corner: face_corners.len() as u32, count: 0, side: 6, pad: 0, normal: [normal[0], normal[1], normal[2], 0.0] });
                    corners_in_look += 1;
                }
                face_corners.push([triangle[1][0], triangle[1][1], triangle[1][2], 0.0]);
                faces.last_mut().expect("pushed above").count += 1;
                (corners_in_look, triangles_in_look) = (corners_in_look + 1, triangles_in_look + 1);
            }
            for face in &mut faces[look_face as usize..] {
                let corners = &face_corners[face.first_corner as usize..(face.first_corner + face.count) as usize];
                face.side = (0..3).find_map(|k| if corners.iter().all(|p| p[k].abs() < 1e-5) { Some(2 * k as u32) } else if corners.iter().all(|p| (p[k] - 1.0).abs() < 1e-5) { Some(2 * k as u32 + 1) } else { None }).unwrap_or(6);
            }
            let face_count = faces.len() as u32 - look_face;
            // (as many bricks as fit a workgroup's 32 lanes, 128 corners and 96 triangles: look.mesh's limits)
            let per_group = (32 / face_count.max(1)).min(128 / corners_in_look.max(1)).min(96 / triangles_in_look.max(1));
            if face_count > 0 && per_group > 0 {
                by_faces.insert(look, (look_face, face_count, per_group));
            }
        }
        let upload = |bytes: &[u8], usage| -> Result<Buffer, String> {
            let buffer = gpu.mapped_buffer(bytes.len(), usage, false)?;
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.mapped, bytes.len()) };
            Ok(buffer)
        };
        let bytes = |p: *const u8, n: usize| unsafe { std::slice::from_raw_parts(p, n) };
        Ok(Looks {
            vertices: upload(bytes(vertices.as_ptr() as *const u8, vertices.len() * 4), vk::BufferUsageFlags::VERTEX_BUFFER)?,
            face_buffer: upload(bytes(faces.as_ptr() as *const u8, std::mem::size_of_val(&faces[..])), vk::BufferUsageFlags::STORAGE_BUFFER)?,
            face_corners: upload(bytes(face_corners.as_ptr() as *const u8, std::mem::size_of_val(&face_corners[..])), vk::BufferUsageFlags::STORAGE_BUFFER)?,
            corners,
            faces: by_faces,
        })
    }
}

pub struct Vulkan {
    gpu: Gpu,
    size: [u32; 2],
    colour: Image,
    depth: Image,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    descriptors: vk::DescriptorPool,
    /// the frame's camera and lights, written each scene
    frame: Buffer,
    looks: Looks,
    box_pipeline: Option<vk::Pipeline>,
    look_mesh_pipeline: Option<vk::Pipeline>,
    look_pipeline: vk::Pipeline,
    store: Store,
    sets: Vec<Set>,
    commands: vk::CommandPool,
    cb: vk::CommandBuffer,
    fence: vk::Fence,
    /// whether `cb` is being recorded, and whether it was sent and not yet waited for
    recording: bool,
    pending: bool,
    timestamps: vk::QueryPool,
    free_tickets: Vec<u32>,
    open_ticket: Option<u32>,
    readback: Option<Buffer>,
    panels: [Option<Panel>; 2],
    drawn: [u64; 3],
}

impl Vulkan {
    /// A renderer drawing off the screen at `width` by `height` (a hidden editor).
    pub fn hidden(width: u32, height: u32) -> Result<Vulkan, String> {
        let gpu = Gpu::new(&[])?;
        let d = &gpu.device;
        let colour = gpu.image(COLOUR, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC, vk::ImageAspectFlags::COLOR, width, height)?;
        let depth = gpu.image(DEPTH, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT, vk::ImageAspectFlags::DEPTH, width, height)?;
        let looks = Looks::new(&gpu)?;
        let frame = gpu.mapped_buffer(std::mem::size_of::<FrameData>(), vk::BufferUsageFlags::UNIFORM_BUFFER, false)?;
        unsafe {
            let stages = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT | if gpu.mesh.is_some() { vk::ShaderStageFlags::MESH_EXT } else { vk::ShaderStageFlags::empty() };
            let kinds = [vk::DescriptorType::STORAGE_BUFFER, vk::DescriptorType::STORAGE_BUFFER, vk::DescriptorType::STORAGE_BUFFER, vk::DescriptorType::UNIFORM_BUFFER];
            let bindings: Vec<vk::DescriptorSetLayoutBinding> = kinds.iter().enumerate().map(|(n, &kind)| vk::DescriptorSetLayoutBinding::default().binding(n as u32).descriptor_type(kind).descriptor_count(1).stage_flags(stages)).collect();
            let set_layout = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None).map_err(|e| e.to_string())?;
            let push = [vk::PushConstantRange { stage_flags: stages, offset: 0, size: std::mem::size_of::<Push>() as u32 }];
            let layout = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[set_layout]).push_constant_ranges(&push), None).map_err(|e| e.to_string())?;
            // (a set a block of bricks: 64 blocks is 64 million bricks, far past any workspace measured)
            let sizes = [vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: 3 * 64 }, vk::DescriptorPoolSize { ty: vk::DescriptorType::UNIFORM_BUFFER, descriptor_count: 64 }];
            let descriptors = d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(64).pool_sizes(&sizes), None).map_err(|e| e.to_string())?;
            let frag = gpu.shader(BRICK_FRAG)?;
            let attributes = [(vk::Format::R32G32B32_SFLOAT, 0), (vk::Format::R32G32_SFLOAT, 12), (vk::Format::R32_SFLOAT, 20)];
            let vert = gpu.shader(LOOK_VERT)?;
            // (the vertex path culls back faces, as the OpenGL material does; the mesh shaders emit none)
            let look_pipeline = gpu::pipeline(&gpu, layout, &solid(&[(vk::ShaderStageFlags::VERTEX, vert), (vk::ShaderStageFlags::FRAGMENT, frag)], Some((24, &attributes)), vk::CullModeFlags::BACK))?;
            let (mut box_pipeline, mut look_mesh_pipeline) = (None, None);
            if gpu.mesh.is_some() {
                let (boxes, others) = (gpu.shader(BOX_MESH)?, gpu.shader(LOOK_MESH)?);
                box_pipeline = Some(gpu::pipeline(&gpu, layout, &solid(&[(vk::ShaderStageFlags::MESH_EXT, boxes), (vk::ShaderStageFlags::FRAGMENT, frag)], None, vk::CullModeFlags::NONE))?);
                look_mesh_pipeline = Some(gpu::pipeline(&gpu, layout, &solid(&[(vk::ShaderStageFlags::MESH_EXT, others), (vk::ShaderStageFlags::FRAGMENT, frag)], None, vk::CullModeFlags::NONE))?);
                d.destroy_shader_module(boxes, None);
                d.destroy_shader_module(others, None);
            }
            d.destroy_shader_module(vert, None);
            d.destroy_shader_module(frag, None);
            let commands = d.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(gpu.family).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER), None).map_err(|e| e.to_string())?;
            let cb = d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(commands).command_buffer_count(1)).map_err(|e| e.to_string())?[0];
            let fence = d.create_fence(&vk::FenceCreateInfo::default(), None).map_err(|e| e.to_string())?;
            let timestamps = d.create_query_pool(&vk::QueryPoolCreateInfo::default().query_type(vk::QueryType::TIMESTAMP).query_count(2 * TICKETS), None).map_err(|e| e.to_string())?;
            let panels = [Some(Panel::new(&gpu, COLOUR)?), Some(Panel::new(&gpu, COLOUR)?)];
            Ok(Vulkan {
                size: [width, height],
                colour,
                depth,
                set_layout,
                layout,
                descriptors,
                frame,
                looks,
                box_pipeline,
                look_mesh_pipeline,
                look_pipeline,
                store: Store::default(),
                sets: vec![Set { grid: Mat4::identity(), tiles: BTreeMap::new() }],
                commands,
                cb,
                fence,
                recording: false,
                pending: false,
                timestamps,
                free_tickets: (0..TICKETS).rev().collect(),
                open_ticket: None,
                readback: None,
                panels,
                drawn: [0; 3],
                gpu,
            })
        }
    }

    /// Wait for the frame sent last, if it has not been waited for.
    fn settle(&mut self) {
        if self.pending {
            unsafe {
                let _ = self.gpu.device.wait_for_fences(&[self.fence], true, u64::MAX);
                let _ = self.gpu.device.reset_fences(&[self.fence]);
            }
            self.pending = false;
        }
    }

    /// Start recording the frame's commands, once the last frame is done.
    fn begin(&mut self) {
        if self.recording {
            return;
        }
        self.settle();
        unsafe {
            let d = &self.gpu.device;
            let _ = d.reset_command_buffer(self.cb, vk::CommandBufferResetFlags::empty());
            let _ = d.begin_command_buffer(self.cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT));
        }
        self.recording = true;
    }

    /// Send what was recorded, and with `wait` wait for the card to do it.
    fn send(&mut self, wait: bool) {
        if self.recording {
            unsafe {
                let d = &self.gpu.device;
                let _ = d.end_command_buffer(self.cb);
                let cbs = [self.cb];
                if let Err(e) = d.queue_submit(self.gpu.queue, &[vk::SubmitInfo::default().command_buffers(&cbs)], self.fence) {
                    eprintln!("brickloft editor: Vulkan could not send a frame to the card ({e})");
                    self.recording = false;
                    return;
                }
            }
            self.recording = false;
            self.pending = true;
        }
        if wait {
            self.settle();
        }
    }

    /// A block of bricks: its buffer, and the descriptor set its draws use.
    fn make_block(gpu: &Gpu, pool: vk::DescriptorPool, set_layout: vk::DescriptorSetLayout, looks: &Looks, frame: &Buffer) -> Result<Block, String> {
        let buffer = gpu.mapped_buffer(BLOCK as usize * std::mem::size_of::<Brick>(), vk::BufferUsageFlags::STORAGE_BUFFER, false)?;
        unsafe {
            let set = gpu.device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&[set_layout])).map_err(|e| format!("no room for another block of bricks ({e})"))?[0];
            let infos = [buffer.buffer, looks.face_buffer.buffer, looks.face_corners.buffer, frame.buffer].map(|buffer| [vk::DescriptorBufferInfo { buffer, offset: 0, range: vk::WHOLE_SIZE }]);
            let writes: Vec<vk::WriteDescriptorSet> = infos.iter().enumerate().map(|(n, info)| vk::WriteDescriptorSet::default().dst_set(set).dst_binding(n as u32).descriptor_type(if n == 3 { vk::DescriptorType::UNIFORM_BUFFER } else { vk::DescriptorType::STORAGE_BUFFER }).buffer_info(info)).collect();
            gpu.device.update_descriptor_sets(&writes, &[]);
            Ok(Block::new(buffer, set))
        }
    }

    fn remove_tile(&mut self, set: usize, key: Key) {
        if let Some(tile) = self.sets[set].tiles.remove(&key) {
            for (_, run) in tile.runs {
                self.store.free(run);
            }
        }
    }
}

/// How a solid brick pipeline draws: tested against depth and writing it, opaque.
fn solid<'a>(shaders: &'a [(vk::ShaderStageFlags, vk::ShaderModule)], vertices: Option<(u32, &'a [(vk::Format, u32)])>, cull: vk::CullModeFlags) -> gpu::Look<'a> {
    gpu::Look { shaders, vertices, cull, depth_test: true, depth_write: true, blend: None, colour: COLOUR, depth: Some(DEPTH) }
}

/// three-d's projection is OpenGL's, depth from -1 to 1; Vulkan's is 0 to 1
/// (and y is turned by a viewport of negative height, so the meshes'
/// winding and three-d's camera hold as they are).
fn to_vulkan() -> Mat4 {
    Mat4::new(1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.5, 1.0)
}

/// A light's colour times its intensity, in linear light, as three-d gives it to its shader.
fn light(rgb: [u8; 3], intensity: f32) -> [f32; 4] {
    let linear = three_d::Srgba::new_opaque(rgb[0], rgb[1], rgb[2]).to_linear_srgb();
    [linear.x * intensity, linear.y * intensity, linear.z * intensity, 0.0]
}

fn direction(x: f32, y: f32, z: f32) -> [f32; 4] {
    let d = three_d::vec3(x, y, z).normalize();
    [d.x, d.y, d.z, 0.0]
}

impl Renderer for Vulkan {
    fn resize(&mut self, _width: u32, _height: u32) {
        // (a hidden editor's size is fixed; a window's swapchain is not written yet)
    }

    fn sets(&mut self, others: usize) {
        while self.sets.len() > others + 1 {
            let set = self.sets.len() - 1;
            let keys: Vec<Key> = self.sets[set].tiles.keys().copied().collect();
            if !keys.is_empty() {
                self.settle();
            }
            for key in keys {
                self.remove_tile(set, key);
            }
            self.sets.pop();
        }
        while self.sets.len() < others + 1 {
            self.sets.push(Set { grid: Mat4::identity(), tiles: BTreeMap::new() });
        }
    }

    fn set_tile(&mut self, set: usize, key: Key, bricks: &[Drawn]) {
        // (the card may still be drawing the bricks this frees)
        self.settle();
        self.remove_tile(set, key);
        if bricks.is_empty() {
            return;
        }
        // Each box with the others of its look. (The visible-face bits are
        // not worked out here yet: every face is drawn, and the mesh shaders
        // leave out those turned away. See the handoff.)
        let mut by_look: BTreeMap<u16, Vec<Brick>> = BTreeMap::new();
        let (mut low, mut high) = (Vec3::new(f32::MAX, f32::MAX, f32::MAX), Vec3::new(f32::MIN, f32::MIN, f32::MIN));
        let bits = vec![crate::faces::ALL; bricks.len()];
        crate::bricks::parts(bricks, &bits, |look, at, size, [r, g, b], shown| {
            by_look.entry(look).or_default().push(Brick { at, colour: u32::from_le_bytes([r, g, b, 255]), size, faces: shown as u32 });
            low = Vec3::new(low.x.min(at[0]), low.y.min(at[1]), low.z.min(at[2]));
            high = Vec3::new(high.x.max(at[0] + size[0]), high.y.max(at[1] + size[1]), high.z.max(at[2] + size[2]));
        });
        let mut runs = Vec::new();
        for (look, list) in by_look {
            for part in list.chunks(BLOCK as usize) {
                let (gpu, pool, set_layout, looks, frame) = (&self.gpu, self.descriptors, self.set_layout, &self.looks, &self.frame);
                match self.store.put(gpu, part, |gpu| Vulkan::make_block(gpu, pool, set_layout, looks, frame)) {
                    Ok(run) => runs.push((look, run)),
                    Err(e) => eprintln!("brickloft editor: Vulkan has no room for a tile's bricks: {e}"),
                }
            }
        }
        self.sets[set].tiles.insert(key, Tile { runs, low, high });
    }

    fn set_grid(&mut self, set: usize, at: Mat4) {
        self.sets[set].grid = at;
    }

    fn set_seen(&mut self, _layer: Layer, _bricks: &[Seen]) {}

    fn set_carried(&mut self, _look: Option<u16>, _shown: Option<(Mat4, [u8; 3])>) {}

    fn set_handles(&mut self, _handles: &[(Mat4, [u8; 3])]) {}

    fn set_floor(&mut self, _at: Mat4) {}

    fn cast_shadows(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn pick(&mut self, _camera: &Camera, _pixel: PhysicalPoint, _among: Among) -> Option<Hit> {
        None
    }

    fn draw_scene(&mut self, camera: &Camera, _scene: &Scene) {
        self.begin();
        let [width, height] = self.size;
        let eye = camera.position();
        let view_projection = to_vulkan() * camera.projection() * camera.view();
        // the lights of render::gl: the sun, the fill and the ambient light
        let data = FrameData {
            view_projection: view_projection.into(),
            eye: [eye.x, eye.y, eye.z, 1.0],
            sun_direction: direction(-0.45, 0.6, -1.0),
            sun_colour: light([255, 247, 235], 2.6),
            fill_direction: direction(0.7, -0.5, -0.35),
            fill_colour: light([200, 215, 255], 0.55),
            ambient_colour: light([255, 255, 255], 0.32),
        };
        unsafe { std::ptr::copy_nonoverlapping(&data as *const FrameData as *const u8, self.frame.mapped, std::mem::size_of::<FrameData>()) };
        let frustum = Frustum::new(camera.projection() * camera.view());
        let d = &self.gpu.device;
        let cb = self.cb;
        let mut drawn = [0u64; 3];
        unsafe {
            let barriers = [
                vk::ImageMemoryBarrier2::default().image(self.colour.image).subresource_range(range(vk::ImageAspectFlags::COLOR)).old_layout(vk::ImageLayout::UNDEFINED).new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS).dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT).dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE),
                vk::ImageMemoryBarrier2::default().image(self.depth.image).subresource_range(range(vk::ImageAspectFlags::DEPTH)).old_layout(vk::ImageLayout::UNDEFINED).new_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS).dst_stage_mask(vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS).dst_access_mask(vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE),
            ];
            d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&barriers));
            let colour = [vk::RenderingAttachmentInfo::default().image_view(self.colour.view).image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::CLEAR).store_op(vk::AttachmentStoreOp::STORE).clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: [0.17, 0.19, 0.23, 1.0] } })];
            let depth = vk::RenderingAttachmentInfo::default().image_view(self.depth.view).image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::CLEAR).store_op(vk::AttachmentStoreOp::DONT_CARE).clear_value(vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 } });
            let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width, height } };
            d.cmd_begin_rendering(cb, &vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&colour).depth_attachment(&depth));
            d.cmd_set_viewport(cb, 0, &[vk::Viewport { x: 0.0, y: height as f32, width: width as f32, height: -(height as f32), min_depth: 0.0, max_depth: 1.0 }]);
            d.cmd_set_scissor(cb, 0, &[area]);
            d.cmd_bind_vertex_buffers(cb, 0, &[self.looks.vertices.buffer], &[0]);
            let stages = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT | if self.gpu.mesh.is_some() { vk::ShaderStageFlags::MESH_EXT } else { vk::ShaderStageFlags::empty() };
            // which pipeline draws a look: box.mesh the whole boxes, look.mesh the other corner masks, look.vert the rest
            let kind = |look: u16| match (self.box_pipeline, self.look_mesh_pipeline) {
                (Some(_), _) if look == CUBE as u16 => 0,
                (_, Some(_)) if self.looks.faces.contains_key(&look) => 1,
                _ => 2,
            };
            for pass in 0..3 {
                let Some(pipeline) = [self.box_pipeline, self.look_mesh_pipeline, Some(self.look_pipeline)][pass] else { continue };
                let mut bound_pipeline = false;
                let mut bound_block = u32::MAX;
                for set in &self.sets {
                    let eye_local = set.grid.invert().unwrap_or(Mat4::identity()) * eye.extend(1.0);
                    let mut push = Push { model: set.grid.into(), eye_local: [eye_local.x, eye_local.y, eye_local.z, 1.0], first: 0, count: 0, look_face: 0, face_count: 0, per_group: 0, pad: 0 };
                    for tile in set.tiles.values() {
                        if !frustum.contains(AxisAlignedBoundingBox::new_with_positions(&[tile.low, tile.high]).transformed(set.grid)) {
                            continue;
                        }
                        for &(look, run) in tile.runs.iter().filter(|(look, _)| kind(*look) == pass) {
                            if !bound_pipeline {
                                d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, pipeline);
                                bound_pipeline = true;
                            }
                            if bound_block != run.block {
                                d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, self.layout, 0, &[self.store.blocks[run.block as usize].set], &[]);
                                bound_block = run.block;
                            }
                            (push.first, push.count) = (run.first, run.count);
                            if pass == 1 {
                                (push.look_face, push.face_count, push.per_group) = self.looks.faces[&look];
                            }
                            d.cmd_push_constants(cb, self.layout, stages, 0, std::slice::from_raw_parts(&push as *const Push as *const u8, std::mem::size_of::<Push>()));
                            let mesh = self.gpu.mesh.as_ref();
                            match (pass, mesh) {
                                (0, Some(mesh)) => mesh.cmd_draw_mesh_tasks(cb, run.count.div_ceil(EACH), 1, 1),
                                (1, Some(mesh)) => mesh.cmd_draw_mesh_tasks(cb, run.count.div_ceil(push.per_group), 1, 1),
                                _ => {
                                    let (corner, corners) = self.looks.corners.get(&look).copied().unwrap_or((0, 0));
                                    d.cmd_draw(cb, corners, run.count, corner, run.first);
                                }
                            }
                            drawn = [drawn[0] + run.count as u64, drawn[1], drawn[2] + 1];
                        }
                    }
                }
            }
            d.cmd_end_rendering(cb);
        }
        self.drawn = drawn;
    }

    fn read_pixels(&mut self) -> Vec<[u8; 4]> {
        let [width, height] = self.size;
        let bytes = (width * height * 4) as usize;
        if self.readback.as_ref().is_none_or(|b| b.size < bytes) {
            self.settle();
            if let Some(old) = self.readback.take() {
                self.gpu.free_buffer(&old);
            }
            match self.gpu.mapped_buffer(bytes, vk::BufferUsageFlags::TRANSFER_DST, true) {
                Ok(buffer) => self.readback = Some(buffer),
                Err(e) => {
                    eprintln!("brickloft editor: Vulkan could not read the picture back: {e}");
                    return Vec::new();
                }
            }
        }
        self.begin();
        let (d, cb, image) = (&self.gpu.device, self.cb, self.colour.image);
        let target = self.readback.as_ref().expect("made above").buffer;
        unsafe {
            let to_copy = [vk::ImageMemoryBarrier2::default().image(image).subresource_range(range(vk::ImageAspectFlags::COLOR)).old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT).src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE).dst_stage_mask(vk::PipelineStageFlags2::COPY).dst_access_mask(vk::AccessFlags2::TRANSFER_READ)];
            d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&to_copy));
            let region = vk::BufferImageCopy::default().image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 }).image_extent(vk::Extent3D { width, height, depth: 1 });
            d.cmd_copy_image_to_buffer(cb, image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, target, &[region]);
            let back = [vk::ImageMemoryBarrier2::default().image(image).subresource_range(range(vk::ImageAspectFlags::COLOR)).old_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL).new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::COPY).src_access_mask(vk::AccessFlags2::TRANSFER_READ).dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT).dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE | vk::AccessFlags2::COLOR_ATTACHMENT_READ)];
            d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&back));
        }
        self.send(true);
        // (rows from the top, as three-d's read_color gives them: the scene is drawn the right way up, see `to_vulkan`)
        unsafe { std::slice::from_raw_parts(self.readback.as_ref().expect("made above").mapped as *const [u8; 4], (width * height) as usize) }.to_vec()
    }

    fn draw_egui(&mut self, which: Egui, painted: &Painted) {
        self.begin();
        let (gpu, cb, view, size) = (&self.gpu, self.cb, self.colour.view, self.size);
        if let Some(panel) = self.panels[which as usize].as_mut() {
            if let Err(e) = panel.draw(gpu, cb, view, size, painted) {
                eprintln!("brickloft editor: could not draw the panel with Vulkan: {e}");
            }
        }
    }

    fn present(&mut self) {
        self.send(false);
    }

    fn clock(&mut self) -> &mut dyn crate::timing::CardClock {
        self
    }

    fn counts(&mut self) -> Counts {
        let mut counts = Counts { drawn: self.drawn, ..Counts::default() };
        for (n, set) in self.sets.iter().enumerate() {
            let bricks: u64 = set.tiles.values().flat_map(|t| &t.runs).map(|(_, run)| run.count as u64).sum();
            if n == 0 {
                counts.own = bricks;
            } else {
                counts.others += bricks;
            }
        }
        counts
    }
}

/// The card's clock under Vulkan: a timestamp written where the timing
/// starts and one where it stops, two to a ticket, read back once the
/// card has written both.
/// https://registry.khronos.org/vulkan/specs/1.3/html/vkspec.html#queries-timestamps
impl crate::timing::CardClock for Vulkan {
    fn start(&mut self) -> Option<u32> {
        let ticket = self.free_tickets.pop()?;
        self.begin();
        unsafe {
            self.gpu.device.cmd_reset_query_pool(self.cb, self.timestamps, 2 * ticket, 2);
            self.gpu.device.cmd_write_timestamp2(self.cb, vk::PipelineStageFlags2::TOP_OF_PIPE, self.timestamps, 2 * ticket);
        }
        self.open_ticket = Some(ticket);
        Some(ticket)
    }

    fn stop(&mut self) {
        if let Some(ticket) = self.open_ticket.take() {
            self.begin();
            unsafe { self.gpu.device.cmd_write_timestamp2(self.cb, vk::PipelineStageFlags2::BOTTOM_OF_PIPE, self.timestamps, 2 * ticket + 1) };
        }
    }

    fn ready(&mut self, ticket: u32) -> bool {
        // (not yet sent, it cannot have come)
        if self.recording {
            return false;
        }
        let mut stamps = [0u64; 2];
        unsafe { self.gpu.device.get_query_pool_results(self.timestamps, 2 * ticket, &mut stamps, vk::QueryResultFlags::TYPE_64) }.is_ok()
    }

    fn read(&mut self, ticket: u32) -> f64 {
        self.free_tickets.push(ticket);
        if self.recording {
            self.send(false);
        }
        let mut stamps = [0u64; 2];
        let waited = unsafe { self.gpu.device.get_query_pool_results(self.timestamps, 2 * ticket, &mut stamps, vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WAIT) };
        if waited.is_err() {
            return 0.0;
        }
        stamps[1].wrapping_sub(stamps[0]) as f64 * self.gpu.tick_ns / 1e6
    }
}

impl Drop for Vulkan {
    fn drop(&mut self) {
        let gpu = &self.gpu;
        unsafe {
            let _ = gpu.device.device_wait_idle();
        }
        for panel in self.panels.iter_mut().flatten() {
            panel.destroy(gpu);
        }
        for block in &self.store.blocks {
            gpu.free_buffer(&block.buffer);
        }
        for buffer in [&self.frame, &self.looks.vertices, &self.looks.face_buffer, &self.looks.face_corners].into_iter().chain(self.readback.as_ref()) {
            gpu.free_buffer(buffer);
        }
        gpu.free_image(&self.colour);
        gpu.free_image(&self.depth);
        unsafe {
            let d = &gpu.device;
            for pipeline in [Some(self.look_pipeline), self.box_pipeline, self.look_mesh_pipeline].into_iter().flatten() {
                d.destroy_pipeline(pipeline, None);
            }
            d.destroy_query_pool(self.timestamps, None);
            d.destroy_fence(self.fence, None);
            d.destroy_command_pool(self.commands, None);
            d.destroy_descriptor_pool(self.descriptors, None);
            d.destroy_pipeline_layout(self.layout, None);
            d.destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}
