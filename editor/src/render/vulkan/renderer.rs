//! The Vulkan renderer (docs/plan/rendering.md, branch B): the bricks kept
//! by set and tile in blocks the card reads where the processor wrote them
//! (`store`), drawn by mesh shaders where the card has them (box.mesh for
//! whole boxes, look.mesh for the other corner masks) and from each look's
//! mesh by look.vert otherwise, lit as three-d lights them (brick.frag,
//! light.glsl) with the sun's shadow map, the bricks seen through summed
//! in any order and laid over them (seen.vert, `record_glass`), and the panel painted by a pass of
//! its own (`panel`). In a window each frame is copied to the window's
//! swapchain at the end (`swapchain`); a hidden editor draws off the screen.
//!
//! Two frames in flight. A frame is one command buffer, recorded as the
//! frame loop calls and sent when the frame ends (`present`), or before,
//! to read its pixels back. Each of the two places in flight has its own
//! command buffer, fence, and buffers the processor writes each frame (the
//! camera and lights, the bricks seen through, the panel's corners), so
//! the processor records the next frame while the card draws this one. A
//! run of bricks a tile no longer holds is freed only once the card has
//! finished every frame that may have drawn it (`retired`), so a tile
//! changing never waits for the card.

use super::gpu::{self, range, Buffer, Gpu, Image, COLOUR, DEPTH};
use super::panel::Panel;
use super::store::{Block, Brick, Run, Store, BLOCK};
use super::swapchain::Swapchain;
use crate::faces;
use crate::render::{panel::Painted, Among, Counts, Egui, Hit, Layer, Renderer, Scene, Seen, LAYERS};

// (the bricks seen through summed and laid over the rest, in a file of its own: see there)
#[path = "glass.rs"]
mod glass;
use crate::tiles::{Drawn, Key};
use ash::vk;
use brickloft_core::shapes::CUBE;
use std::collections::{BTreeMap, HashMap};
use three_d::{AxisAlignedBoundingBox, Camera, Frustum, InnerSpace, Mat4, MetricSpace, PhysicalPoint, SquareMatrix, Vec3, Viewport};

const BOX_MESH: &[u8] = include_bytes!("shaders/box.mesh.spv");
const LOOK_MESH: &[u8] = include_bytes!("shaders/look.mesh.spv");
const LOOK_VERT: &[u8] = include_bytes!("shaders/look.vert.spv");
const BRICK_FRAG: &[u8] = include_bytes!("shaders/brick.frag.spv");
const BRICK_MARKED_FRAG: &[u8] = include_bytes!("shaders/brick_marked.frag.spv");
const PICK_FRAG: &[u8] = include_bytes!("shaders/pick.frag.spv");
const PLAIN_VERT: &[u8] = include_bytes!("shaders/plain.vert.spv");
const PLAIN_FRAG: &[u8] = include_bytes!("shaders/plain.frag.spv");
const PICK_PLAIN_FRAG: &[u8] = include_bytes!("shaders/pick_plain.frag.spv");
const SEEN_VERT: &[u8] = include_bytes!("shaders/seen.vert.spv");
const SEEN_FRAG: &[u8] = include_bytes!("shaders/seen.frag.spv");
const PICK_SEEN_FRAG: &[u8] = include_bytes!("shaders/pick_seen.frag.spv");

/// What a click's pick is drawn into: where it hit, and what (one more than its number).
const PICKED: vk::Format = vk::Format::R32G32B32A32_SFLOAT;
/// The pictures the bricks seen through are summed into: half floats, as OpenGL's (editor/src/through.rs, `Layers`).
const SUMS: vk::Format = vk::Format::R16G16B16A16_SFLOAT;
const GLASS_MIX_VERT: &[u8] = include_bytes!("shaders/glass_mix.vert.spv");
const GLASS_MIX_FRAG: &[u8] = include_bytes!("shaders/glass_mix.frag.spv");

/// Bricks a workgroup of box.mesh takes (its EACH).
const EACH: u32 = 10;

/// Timestamps kept for `timing`: two a ticket.
const TICKETS: u32 = 64;

/// The sun's shadow map's size, as render::gl asks three-d for.
const SHADOW_SIZE: u32 = 2048;

/// The floats a corner of a look's mesh is given to look.vert as: where
/// it is, where on its face, the side of the box it lies in, its mark.
const CORNER: usize = 9;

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
    /// the set, for a click's pick
    id: u32,
}

/// What each draw of a shape is given (shaders/plain.vert's `Push`).
#[repr(C)]
#[derive(Clone, Copy)]
struct PlainPush {
    model: [[f32; 4]; 4],
    colour: [f32; 4],
    id: u32,
    lit: u32,
}

/// A brick seen through as the card reads it (shaders/seen.vert's `Seen`).
#[repr(C)]
#[derive(Clone, Copy)]
struct SeenBrick {
    at: [[f32; 4]; 4],
    colour: u32,
    form: u32,
    /// which of its box's six sides are drawn (`render::Seen::bits`)
    bits: u32,
    pad: u32,
}

/// The bricks seen through of one look in one layer.
struct SeenGroup {
    look: u16,
    bricks: Vec<SeenBrick>,
}

/// The shapes drawn beside the bricks, each a list of triangles' corners
/// in one buffer: the floor's square, the dots' sphere, an arrow and a ring,
/// made as `render::gl` makes them for three-d.
struct Shapes {
    vertices: Buffer,
    /// where each begins in `vertices`, and how many corners
    floor: (u32, u32),
    sphere: (u32, u32),
    arrow: (u32, u32),
    ring: (u32, u32),
}

impl Shapes {
    fn new(gpu: &Gpu) -> Result<Shapes, String> {
        use three_d::{CpuMesh, Indices, Positions};
        let (ring_corners, ring_triangles) = crate::mesh::ring_mesh(0.035);
        let ring = CpuMesh { positions: Positions::F32(ring_corners.iter().map(|c| three_d::vec3(c[0], c[1], c[2])).collect()), indices: Indices::U32(ring_triangles), ..Default::default() };
        let meshes = [crate::floor::mesh(), CpuMesh::sphere(16), CpuMesh::arrow(0.9, 0.45, 16), ring];
        let mut corners: Vec<[f32; 3]> = Vec::new();
        let mut ranges = [(0, 0); 4];
        for (mesh, range) in meshes.iter().zip(&mut ranges) {
            let positions = mesh.positions.to_f32();
            let first = corners.len() as u32;
            match mesh.indices.to_u32() {
                Some(indices) => corners.extend(indices.iter().map(|&i| positions[i as usize]).map(|p| [p.x, p.y, p.z])),
                None => corners.extend(positions.iter().map(|p| [p.x, p.y, p.z])),
            }
            *range = (first, corners.len() as u32 - first);
        }
        let vertices = gpu.mapped_buffer(corners.len() * 12, vk::BufferUsageFlags::VERTEX_BUFFER, false)?;
        unsafe { std::ptr::copy_nonoverlapping(corners.as_ptr() as *const u8, vertices.mapped, corners.len() * 12) };
        Ok(Shapes { vertices, floor: ranges[0], sphere: ranges[1], arrow: ranges[2], ring: ranges[3] })
    }
}

/// The three ways a solid brick is drawn: box.mesh, look.mesh (where the
/// card has mesh shaders) and look.vert, for the scene, a click's pick or
/// the shadow map.
#[derive(Clone, Copy)]
struct Brickways {
    boxes: Option<vk::Pipeline>,
    looks: Option<vk::Pipeline>,
    vertices: vk::Pipeline,
}

/// What a `Brickways` draws into.
#[derive(Clone, Copy)]
enum Target {
    /// the scene: the mesh shaders' looks with `frag`, look.vert's with `marked`, into colour images of `samples`
    Scene { frag: vk::ShaderModule, marked: vk::ShaderModule, samples: vk::SampleCountFlags },
    /// a click's pick, every way with `frag`
    Pick { frag: vk::ShaderModule },
    /// the shadow map: depth alone, both sides of every face drawn, as
    /// three-d's DepthMaterial draws it (its render states' cull is none)
    Shadow,
}

impl Brickways {
    fn new(gpu: &Gpu, layout: vk::PipelineLayout, target: Target) -> Result<Brickways, String> {
        let attributes = [(vk::Format::R32G32B32_SFLOAT, 0), (vk::Format::R32G32_SFLOAT, 12), (vk::Format::R32_SFLOAT, 20), (vk::Format::R32G32B32_SFLOAT, 24)];
        let (mesh_frag, vertex_frag, colour, samples, cull) = match target {
            // (the vertex path culls back faces, as the OpenGL material does; the mesh shaders emit none)
            Target::Scene { frag, marked, samples } => (Some(frag), Some(marked), Some(COLOUR), samples, vk::CullModeFlags::BACK),
            Target::Pick { frag } => (Some(frag), Some(frag), Some(PICKED), vk::SampleCountFlags::TYPE_1, vk::CullModeFlags::BACK),
            Target::Shadow => (None, None, None, vk::SampleCountFlags::TYPE_1, vk::CullModeFlags::NONE),
        };
        let look = |shaders, vertices, cull| gpu::Look { shaders, vertices, cull, depth_test: true, depth_write: true, blend: None, colour, depth: Some(DEPTH), samples };
        let with_frag = |first: (vk::ShaderStageFlags, vk::ShaderModule), frag: Option<vk::ShaderModule>| -> Vec<(vk::ShaderStageFlags, vk::ShaderModule)> { std::iter::once(first).chain(frag.map(|f| (vk::ShaderStageFlags::FRAGMENT, f))).collect() };
        let vert = gpu.shader(LOOK_VERT)?;
        let stages = with_frag((vk::ShaderStageFlags::VERTEX, vert), vertex_frag);
        let vertices = gpu::pipeline(gpu, layout, &look(&stages, Some((4 * CORNER as u32, &attributes)), cull));
        unsafe { gpu.device.destroy_shader_module(vert, None) };
        let (mut boxes, mut looks) = (None, None);
        if gpu.mesh.is_some() {
            let (box_mesh, look_mesh) = (gpu.shader(BOX_MESH)?, gpu.shader(LOOK_MESH)?);
            let (box_stages, look_stages) = (with_frag((vk::ShaderStageFlags::MESH_EXT, box_mesh), mesh_frag), with_frag((vk::ShaderStageFlags::MESH_EXT, look_mesh), mesh_frag));
            boxes = gpu::pipeline(gpu, layout, &look(&box_stages, None, vk::CullModeFlags::NONE)).ok();
            looks = gpu::pipeline(gpu, layout, &look(&look_stages, None, vk::CullModeFlags::NONE)).ok();
            unsafe {
                gpu.device.destroy_shader_module(box_mesh, None);
                gpu.device.destroy_shader_module(look_mesh, None);
            }
        }
        Ok(Brickways { boxes, looks, vertices: vertices? })
    }

    fn all(&self) -> [Option<vk::Pipeline>; 3] {
        [self.boxes, self.looks, Some(self.vertices)]
    }
}

/// The frame's camera and lights (shaders/frame.glsl's `Frame`).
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
    shadow_matrix: [[f32; 4]; 4],
    shadow_on: [f32; 4],
}

/// A descriptor set of the frame's (set 1 of every pipeline but the
/// panel's): its camera and lights, the looks' faces, the shadow map, and
/// the bricks seen through in the order they are drawn. Each of the two
/// frames in flight has one for its scene and one for its shadow map, and
/// a click's pick one of its own.
struct FrameSet {
    set: vk::DescriptorSet,
    data: Buffer,
    seen: Buffer,
    /// which giving of the bricks seen through `seen` holds (see `Vulkan::seen_given`)
    seen_given: u64,
}

impl FrameSet {
    fn new(gpu: &Gpu, pool: vk::DescriptorPool, layout: vk::DescriptorSetLayout, looks: &Looks, shadow: (vk::ImageView, vk::Sampler)) -> Result<FrameSet, String> {
        let data = gpu.mapped_buffer(std::mem::size_of::<FrameData>(), vk::BufferUsageFlags::UNIFORM_BUFFER, false)?;
        let seen = gpu.mapped_buffer(64 * std::mem::size_of::<SeenBrick>(), vk::BufferUsageFlags::STORAGE_BUFFER, false)?;
        unsafe {
            let set = gpu.device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&[layout])).map_err(|e| e.to_string())?[0];
            let buffers = [(0, data.buffer, vk::DescriptorType::UNIFORM_BUFFER), (1, looks.face_buffer.buffer, vk::DescriptorType::STORAGE_BUFFER), (2, looks.face_corners.buffer, vk::DescriptorType::STORAGE_BUFFER), (4, seen.buffer, vk::DescriptorType::STORAGE_BUFFER)];
            let infos = buffers.map(|(_, buffer, _)| [vk::DescriptorBufferInfo { buffer, offset: 0, range: vk::WHOLE_SIZE }]);
            let image = [vk::DescriptorImageInfo { sampler: shadow.1, image_view: shadow.0, image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL }];
            let mut writes: Vec<vk::WriteDescriptorSet> = buffers.iter().zip(&infos).map(|((binding, _, kind), info)| vk::WriteDescriptorSet::default().dst_set(set).dst_binding(*binding).descriptor_type(*kind).buffer_info(info)).collect();
            writes.push(vk::WriteDescriptorSet::default().dst_set(set).dst_binding(3).descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).image_info(&image));
            gpu.device.update_descriptor_sets(&writes, &[]);
            Ok(FrameSet { set, data, seen, seen_given: u64::MAX })
        }
    }

    fn write(&self, data: &FrameData) {
        unsafe { std::ptr::copy_nonoverlapping(data as *const FrameData as *const u8, self.data.mapped, std::mem::size_of::<FrameData>()) };
    }

    /// Give the card `bricks` seen through, in a buffer made larger if they
    /// do not fit. (The card is not reading the old one: this set's frame was waited for.)
    fn write_seen(&mut self, gpu: &Gpu, bricks: &[SeenBrick]) -> Result<(), String> {
        let bytes = std::mem::size_of_val(bricks);
        if bytes > self.seen.size {
            let made = gpu.mapped_buffer(bytes * 3 / 2, vk::BufferUsageFlags::STORAGE_BUFFER, false)?;
            gpu.free_buffer(&self.seen);
            self.seen = made;
            let info = [vk::DescriptorBufferInfo { buffer: self.seen.buffer, offset: 0, range: vk::WHOLE_SIZE }];
            unsafe { gpu.device.update_descriptor_sets(&[vk::WriteDescriptorSet::default().dst_set(self.set).dst_binding(4).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&info)], &[]) };
        }
        unsafe { std::ptr::copy_nonoverlapping(bricks.as_ptr() as *const u8, self.seen.mapped, bytes) };
        // (a pick's set is written for each pick: it holds no giving)
        self.seen_given = u64::MAX;
        Ok(())
    }

    fn free(&self, gpu: &Gpu) {
        gpu.free_buffer(&self.data);
        gpu.free_buffer(&self.seen);
    }
}

/// One of the two places a frame may be in flight in.
struct Slot {
    cb: vk::CommandBuffer,
    fence: vk::Fence,
    /// sent and not yet waited for
    pending: bool,
    scene: FrameSet,
    shadow: FrameSet,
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

impl Set {
    fn new() -> Set {
        Set { grid: Mat4::identity(), tiles: BTreeMap::new() }
    }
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
    /// it is, the side of the box it lies in and its stud mark; and each
    /// corner mask but the whole box as its faces (a face is the triangles
    /// from one middle with one normal, see `mesh::shape_mesh`).
    fn new(gpu: &Gpu) -> Result<Looks, String> {
        let mut vertices: Vec<f32> = Vec::new();
        let mut corners = HashMap::new();
        for look in brickloft_core::special::looks() {
            let mesh = crate::mesh::look_mesh(look);
            let first = (vertices.len() / CORNER) as u32;
            for ((triangle, rims), decals) in mesh.positions.chunks_exact(3).zip(mesh.rim.chunks_exact(3)).zip(mesh.decal.chunks_exact(3)) {
                let side = (0..3).find_map(|k| if triangle.iter().all(|p| p[k].abs() < 1e-5) { Some(2 * k) } else if triangle.iter().all(|p| (p[k] - 1.0).abs() < 1e-5) { Some(2 * k + 1) } else { None }).unwrap_or(6);
                for ((p, rim), d) in triangle.iter().zip(rims).zip(decals) {
                    vertices.extend([p[0], p[1], p[2], 0.5 * rim, 0.5, side as f32, d[0], d[1], d[2]]);
                }
            }
            corners.insert(look, (first, mesh.positions.len() as u32));
        }
        let (mut faces, mut face_corners): (Vec<Face>, Vec<[f32; 4]>) = (Vec::new(), Vec::new());
        let mut by_faces = HashMap::new();
        for look in 0..CUBE as u16 {
            let mesh = crate::mesh::look_mesh(look);
            // (the corner masks carry no marks, so the mesh shaders' bricks need none: see brick.frag)
            debug_assert!(mesh.decal.iter().all(|d| *d == [0.0; 3]), "corner mask {look} has a mark");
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

/// What the scene is drawn in, at the view's size: the colour image the
/// frame ends in (read back, copied to the window), its depth, and where
/// there is more than one sample a pixel, the image of samples it is
/// resolved from.
struct Targets {
    colour: Image,
    depth: Image,
    samples: Option<Image>,
    /// the two pictures the bricks seen through are summed into (see editor/src/through.rs), read by the pass that lays them over the rest; and where there is more than one sample a pixel, the samples they are resolved from
    sums: [Image; 2],
    sums_many: Option<[Image; 2]>,
}

impl Targets {
    fn new(gpu: &Gpu, [width, height]: [u32; 2], samples: vk::SampleCountFlags) -> Result<Targets, String> {
        let colour = gpu.image(COLOUR, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC, vk::ImageAspectFlags::COLOR, width, height)?;
        let depth = gpu.image_sampled(DEPTH, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT, vk::ImageAspectFlags::DEPTH, width, height, samples)?;
        let many = if samples == vk::SampleCountFlags::TYPE_1 { None } else { Some(gpu.image_sampled(COLOUR, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSIENT_ATTACHMENT, vk::ImageAspectFlags::COLOR, width, height, samples)?) };
        let sum = || gpu.image(SUMS, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::STORAGE, vk::ImageAspectFlags::COLOR, width, height);
        let sums = [sum()?, sum()?];
        let sum_many = || gpu.image_sampled(SUMS, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSIENT_ATTACHMENT, vk::ImageAspectFlags::COLOR, width, height, samples);
        let sums_many = if samples == vk::SampleCountFlags::TYPE_1 { None } else { Some([sum_many()?, sum_many()?]) };
        Ok(Targets { colour, depth, samples: many, sums, sums_many })
    }

    fn free(&self, gpu: &Gpu) {
        for image in [&self.colour, &self.depth].into_iter().chain(self.samples.as_ref()).chain(&self.sums).chain(self.sums_many.iter().flatten()) {
            gpu.free_image(image);
        }
    }
}

pub struct Vulkan {
    gpu: Gpu,
    size: [u32; 2],
    targets: Targets,
    /// samples a pixel of the scene: four in a window, as the OpenGL
    /// window's surface has (three-d's `SurfaceSettings` default), one in a
    /// hidden editor, whose OpenGL canvas has one
    samples: vk::SampleCountFlags,
    /// whether drawn for a hidden editor, at a size of its own whatever its window's
    hidden: bool,
    swapchain: Option<Swapchain>,
    brick_layout: vk::DescriptorSetLayout,
    frame_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    descriptors: vk::DescriptorPool,
    looks: Looks,
    shapes: Shapes,
    bricks: Brickways,
    pick_bricks: Brickways,
    shadow_bricks: Brickways,
    /// the floor (lit, tested against depth), the dots, rings and arrows (over everything), and their picks (culled, or not)
    floor_pipeline: vk::Pipeline,
    over_pipeline: vk::Pipeline,
    pick_culled: vk::Pipeline,
    pick_unculled: vk::Pipeline,
    /// the bricks seen through, and their pick
    seen_pipeline: vk::Pipeline,
    pick_seen: vk::Pipeline,
    /// the pass that lays the sums of the bricks seen through over the rest: its layout (the two sums, read as storage images), its set (written again when the targets are made again), and its pipeline
    mix_layout: vk::DescriptorSetLayout,
    mix_pipeline_layout: vk::PipelineLayout,
    mix_set: vk::DescriptorSet,
    mix_pipeline: vk::Pipeline,
    /// the sun's shadow map, what samples it, whether it has been put in the layout it is read in, and its matrix (three-d's shadowMVP) once drawn
    shadow_map: Image,
    shadow_sampler: vk::Sampler,
    shadow_ready: bool,
    shadow: Option<Mat4>,
    /// what a click's pick is drawn in, and read back through, and its frame's set
    pick_target: (Image, Image, Buffer),
    pick_set: FrameSet,
    store: Store,
    /// runs no tile holds any more, with the frame they were let go in, freed once the card has finished it
    retired: Vec<(u64, Run)>,
    /// bytes of bricks put in the store since `uploaded` last asked
    uploaded: u64,
    floor: Option<Mat4>,
    handles: Vec<(Mat4, [u8; 3])>,
    /// the rings and arrows as the last frame drew them, which a click is tried against
    rings: Option<[Mat4; 3]>,
    arrows: Option<[Mat4; 3]>,
    /// the brick carried from the palette, as a run of one brick and its matrix
    carried: Option<(u16, Run, Mat4)>,
    sets: Vec<Set>,
    seen: [Vec<SeenGroup>; LAYERS],
    /// counted up at each `set_seen`: a frame's set is written again only when it holds an older giving. Summed in any
    /// order, the bricks seen through need not be laid out again as the camera moves, and copying 150,000 of them into
    /// each frame's buffer took 7.3 ms of a still frame's 8.5 on the see-through lawn (docs/performance.md)
    seen_given: u64,
    commands: vk::CommandPool,
    slots: [Slot; 2],
    /// the frame being recorded, or next to be: its place in flight is `frame % 2`
    frame: u64,
    /// whether the frame's command buffer is being recorded
    recording: bool,
    timestamps: vk::QueryPool,
    free_tickets: Vec<u32>,
    open_ticket: Option<u32>,
    readback: Option<Buffer>,
    panels: [Option<Panel>; 2],
    drawn: [u64; 3],
}

impl Vulkan {
    /// The renderer of `window`: drawing in it through a swapchain, or
    /// for a hidden editor (`hidden` its size) off the screen. A hidden
    /// editor with `BRICKLOFT_VULKAN_SWAPCHAIN=1` shows on its hidden window
    /// as well, which tries the swapchain where no window can be seen.
    pub fn on_window(window: &winit::window::Window, hidden: Option<Viewport>) -> Result<Vulkan, String> {
        let swapchain = hidden.is_none() || std::env::var("BRICKLOFT_VULKAN_SWAPCHAIN").as_deref() == Ok("1");
        let handles = if swapchain { Some(window_handles(window)?) } else { None };
        let (width, height): (u32, u32) = window.inner_size().into();
        let size = hidden.map_or([width, height], |v| [v.width, v.height]);
        // (BRICKLOFT_VULKAN_SAMPLES=4 draws a hidden editor as a window is, to try that path where no window is seen)
        let four = hidden.is_none() || std::env::var("BRICKLOFT_VULKAN_SAMPLES").as_deref() == Ok("4");
        let samples = if four { vk::SampleCountFlags::TYPE_4 } else { vk::SampleCountFlags::TYPE_1 };
        Vulkan::new(handles, size, samples, hidden.is_some())
    }

    fn new(window: Option<(isize, isize)>, size: [u32; 2], samples: vk::SampleCountFlags, hidden: bool) -> Result<Vulkan, String> {
        let gpu = Gpu::new(window)?;
        let d = &gpu.device;
        let targets = Targets::new(&gpu, size.map(|s| s.max(1)), samples)?;
        let swapchain = if gpu.surface.is_some() { Some(Swapchain::new(&gpu, size)?) } else { None };
        let looks = Looks::new(&gpu)?;
        unsafe {
            let stages = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT | if gpu.mesh.is_some() { vk::ShaderStageFlags::MESH_EXT } else { vk::ShaderStageFlags::empty() };
            let binding = |n: u32, kind| vk::DescriptorSetLayoutBinding::default().binding(n).descriptor_type(kind).descriptor_count(1).stage_flags(stages);
            let brick_layout = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&[binding(0, vk::DescriptorType::STORAGE_BUFFER)]), None).map_err(|e| e.to_string())?;
            let frame_bindings = [binding(0, vk::DescriptorType::UNIFORM_BUFFER), binding(1, vk::DescriptorType::STORAGE_BUFFER), binding(2, vk::DescriptorType::STORAGE_BUFFER), binding(3, vk::DescriptorType::COMBINED_IMAGE_SAMPLER), binding(4, vk::DescriptorType::STORAGE_BUFFER)];
            let frame_layout = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&frame_bindings), None).map_err(|e| e.to_string())?;
            let push = [vk::PushConstantRange { stage_flags: stages, offset: 0, size: std::mem::size_of::<Push>() as u32 }];
            let layout = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[brick_layout, frame_layout]).push_constant_ranges(&push), None).map_err(|e| e.to_string())?;
            // (a set a block of bricks: 64 blocks is 64 million bricks, far past any workspace measured; and five of the frame's)
            const FRAMES: u32 = 5;
            let sizes = [
                vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: BLOCKS + 3 * FRAMES },
                vk::DescriptorPoolSize { ty: vk::DescriptorType::UNIFORM_BUFFER, descriptor_count: FRAMES },
                vk::DescriptorPoolSize { ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER, descriptor_count: FRAMES },
                vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_IMAGE, descriptor_count: 2 },
            ];
            let descriptors = d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(BLOCKS + FRAMES + 1).pool_sizes(&sizes), None).map_err(|e| e.to_string())?;
            let image_binding = |n: u32| vk::DescriptorSetLayoutBinding::default().binding(n).descriptor_type(vk::DescriptorType::STORAGE_IMAGE).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT);
            let mix_layout = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&[image_binding(0), image_binding(1)]), None).map_err(|e| e.to_string())?;
            let mix_pipeline_layout = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[mix_layout]), None).map_err(|e| e.to_string())?;
            let mix_set = d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(descriptors).set_layouts(&[mix_layout])).map_err(|e| e.to_string())?[0];
            Vulkan::write_mix_set(&gpu, mix_set, &targets);
            let (frag, marked, pick_frag) = (gpu.shader(BRICK_FRAG)?, gpu.shader(BRICK_MARKED_FRAG)?, gpu.shader(PICK_FRAG)?);
            let bricks = Brickways::new(&gpu, layout, Target::Scene { frag, marked, samples })?;
            let pick_bricks = Brickways::new(&gpu, layout, Target::Pick { frag: pick_frag })?;
            let shadow_bricks = Brickways::new(&gpu, layout, Target::Shadow)?;
            for module in [frag, marked, pick_frag] {
                d.destroy_shader_module(module, None);
            }
            let (plain_vert, plain_frag, pick_plain) = (gpu.shader(PLAIN_VERT)?, gpu.shader(PLAIN_FRAG)?, gpu.shader(PICK_PLAIN_FRAG)?);
            let corners = [(vk::Format::R32G32B32_SFLOAT, 0)];
            let shape = |frag, cull, depth_test, colour, samples| gpu::pipeline(&gpu, layout, &gpu::Look { shaders: &[(vk::ShaderStageFlags::VERTEX, plain_vert), (vk::ShaderStageFlags::FRAGMENT, frag)], vertices: Some((12, &corners)), cull, depth_test, depth_write: depth_test, blend: None, colour: Some(colour), depth: Some(DEPTH), samples });
            // (the floor drawn from above only, as render::gl's; the dots, rings and arrows over everything, both sides)
            let floor_pipeline = shape(plain_frag, vk::CullModeFlags::BACK, true, COLOUR, samples)?;
            let over_pipeline = shape(plain_frag, vk::CullModeFlags::NONE, false, COLOUR, samples)?;
            // (a pick finds the nearest of what it is tried against, as three-d's `pick` does: the dots and arrows culled, the rings not)
            let pick_culled = shape(pick_plain, vk::CullModeFlags::BACK, true, PICKED, vk::SampleCountFlags::TYPE_1)?;
            let pick_unculled = shape(pick_plain, vk::CullModeFlags::NONE, true, PICKED, vk::SampleCountFlags::TYPE_1)?;
            for module in [plain_vert, plain_frag, pick_plain] {
                d.destroy_shader_module(module, None);
            }
            // The bricks seen through: as render::gl's ColorMaterial draws
            // them, the faces towards the eye only, tested against depth and
            // writing none, blended by their alpha; picked as the solid are.
            let (seen_vert, seen_frag, pick_seen_frag) = (gpu.shader(SEEN_VERT)?, gpu.shader(SEEN_FRAG)?, gpu.shader(PICK_SEEN_FRAG)?);
            // (each corner's place and the side of its box it lies in: see `Looks::new`)
            let position = [(vk::Format::R32G32B32_SFLOAT, 0), (vk::Format::R32_SFLOAT, 20)];
            // (summed into two pictures in any order, as OpenGL's: see editor/src/through.rs)
            let seen_pipeline = gpu::pipeline(&gpu, layout, &gpu::Look { shaders: &[(vk::ShaderStageFlags::VERTEX, seen_vert), (vk::ShaderStageFlags::FRAGMENT, seen_frag)], vertices: Some((4 * CORNER as u32, &position)), cull: vk::CullModeFlags::BACK, depth_test: true, depth_write: false, blend: Some(gpu::Blend::Sum), colour: Some(SUMS), depth: Some(DEPTH), samples })?;
            let (mix_vert, mix_frag) = (gpu.shader(GLASS_MIX_VERT)?, gpu.shader(GLASS_MIX_FRAG)?);
            let mix_pipeline = gpu::pipeline(&gpu, mix_pipeline_layout, &gpu::Look { shaders: &[(vk::ShaderStageFlags::VERTEX, mix_vert), (vk::ShaderStageFlags::FRAGMENT, mix_frag)], vertices: None, cull: vk::CullModeFlags::NONE, depth_test: false, depth_write: false, blend: Some(gpu::Blend::Alpha), colour: Some(COLOUR), depth: Some(DEPTH), samples })?;
            d.destroy_shader_module(mix_vert, None);
            d.destroy_shader_module(mix_frag, None);
            let pick_seen = gpu::pipeline(&gpu, layout, &gpu::Look { shaders: &[(vk::ShaderStageFlags::VERTEX, seen_vert), (vk::ShaderStageFlags::FRAGMENT, pick_seen_frag)], vertices: Some((4 * CORNER as u32, &position)), cull: vk::CullModeFlags::BACK, depth_test: true, depth_write: true, blend: None, colour: Some(PICKED), depth: Some(DEPTH), samples: vk::SampleCountFlags::TYPE_1 })?;
            for module in [seen_vert, seen_frag, pick_seen_frag] {
                d.destroy_shader_module(module, None);
            }
            let shapes = Shapes::new(&gpu)?;
            // (three-d's depth texture: nearest, clamped to its edge)
            let shadow_map = gpu.image(DEPTH, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED, vk::ImageAspectFlags::DEPTH, SHADOW_SIZE, SHADOW_SIZE)?;
            let edge = vk::SamplerAddressMode::CLAMP_TO_EDGE;
            let shadow_sampler = d.create_sampler(&vk::SamplerCreateInfo::default().mag_filter(vk::Filter::NEAREST).min_filter(vk::Filter::NEAREST).address_mode_u(edge).address_mode_v(edge).address_mode_w(edge), None).map_err(|e| e.to_string())?;
            let frame_set = || FrameSet::new(&gpu, descriptors, frame_layout, &looks, (shadow_map.view, shadow_sampler));
            let pick_target = (
                gpu.image(PICKED, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC, vk::ImageAspectFlags::COLOR, 1, 1)?,
                gpu.image(DEPTH, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT, vk::ImageAspectFlags::DEPTH, 1, 1)?,
                gpu.mapped_buffer(16, vk::BufferUsageFlags::TRANSFER_DST, true)?,
            );
            let commands = d.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(gpu.family).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER), None).map_err(|e| e.to_string())?;
            let cbs = d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(commands).command_buffer_count(2)).map_err(|e| e.to_string())?;
            let slot = |cb| -> Result<Slot, String> { Ok(Slot { cb, fence: d.create_fence(&vk::FenceCreateInfo::default(), None).map_err(|e| e.to_string())?, pending: false, scene: frame_set()?, shadow: frame_set()? }) };
            let slots = [slot(cbs[0])?, slot(cbs[1])?];
            let pick_set = frame_set()?;
            let timestamps = d.create_query_pool(&vk::QueryPoolCreateInfo::default().query_type(vk::QueryType::TIMESTAMP).query_count(2 * TICKETS), None).map_err(|e| e.to_string())?;
            let panels = [Some(Panel::new(&gpu, COLOUR)?), Some(Panel::new(&gpu, COLOUR)?)];
            Ok(Vulkan {
                size,
                targets,
                samples,
                hidden,
                swapchain,
                brick_layout,
                frame_layout,
                layout,
                descriptors,
                looks,
                shapes,
                bricks,
                pick_bricks,
                shadow_bricks,
                floor_pipeline,
                over_pipeline,
                pick_culled,
                pick_unculled,
                seen_pipeline,
                pick_seen,
                mix_layout,
                mix_pipeline_layout,
                mix_set,
                mix_pipeline,
                shadow_map,
                shadow_sampler,
                shadow_ready: false,
                shadow: None,
                pick_target,
                pick_set,
                store: Store::default(),
                retired: Vec::new(),
                uploaded: 0,
                floor: None,
                handles: Vec::new(),
                rings: None,
                arrows: None,
                carried: None,
                sets: vec![Set::new()],
                seen: Default::default(),
                seen_given: 0,
                commands,
                slots,
                frame: 0,
                recording: false,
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

    fn slot(&self) -> usize {
        (self.frame % 2) as usize
    }

    fn cb(&self) -> vk::CommandBuffer {
        self.slots[self.slot()].cb
    }

    /// Wait for what was sent last from the frame's place in flight, if it has not been waited for.
    fn settle(&mut self) {
        let slot = self.slot();
        if self.slots[slot].pending {
            unsafe {
                let _ = self.gpu.device.wait_for_fences(&[self.slots[slot].fence], true, u64::MAX);
                let _ = self.gpu.device.reset_fences(&[self.slots[slot].fence]);
            }
            self.slots[slot].pending = false;
        }
    }

    /// Start recording the frame's commands, once the frame that was in
    /// its place in flight before it (two frames ago) is done; and free
    /// what only frames up to that one could have read.
    fn begin(&mut self) {
        if self.recording {
            return;
        }
        self.settle();
        // Frame F waits here for frame F - 2, and frame F - 1 waited for F - 3
        // before it: so every frame to F - 2 is done, and a run let go in
        // any of them (none drawn since names it) can be given out again.
        if let Some(done) = self.frame.checked_sub(2) {
            let (old, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.retired).into_iter().partition(|(frame, _)| *frame <= done);
            self.retired = kept;
            for (_, run) in old {
                self.store.free(run);
            }
            for panel in self.panels.iter_mut().flatten() {
                panel.collect(&self.gpu, done);
            }
        }
        let cb = self.cb();
        unsafe {
            let d = &self.gpu.device;
            let _ = d.reset_command_buffer(cb, vk::CommandBufferResetFlags::empty());
            let _ = d.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT));
        }
        self.recording = true;
        // (the shadow map in the layout it is read in from the first frame, drawn or not: its binding is in every frame's set)
        if !self.shadow_ready {
            self.barrier(self.shadow_map.image, vk::ImageAspectFlags::DEPTH, (vk::ImageLayout::UNDEFINED, vk::PipelineStageFlags2::TOP_OF_PIPE, vk::AccessFlags2::NONE), (vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::PipelineStageFlags2::FRAGMENT_SHADER, vk::AccessFlags2::SHADER_READ));
            self.shadow_ready = true;
        }
    }

    /// Send what was recorded, and with `wait` wait for the card to do it.
    fn send(&mut self, wait: bool) {
        self.send_with(&[], &[]);
        if wait {
            self.settle();
        }
    }

    /// Send what was recorded, waiting first for `waits` at the stage each
    /// gives, and signalling `signals` when it is done.
    fn send_with(&mut self, waits: &[(vk::Semaphore, vk::PipelineStageFlags2)], signals: &[vk::Semaphore]) {
        if !self.recording {
            return;
        }
        self.recording = false;
        let slot = self.slot();
        unsafe {
            let d = &self.gpu.device;
            let _ = d.end_command_buffer(self.slots[slot].cb);
            let cbs = [vk::CommandBufferSubmitInfo::default().command_buffer(self.slots[slot].cb)];
            let waits: Vec<vk::SemaphoreSubmitInfo> = waits.iter().map(|&(semaphore, stage)| vk::SemaphoreSubmitInfo::default().semaphore(semaphore).stage_mask(stage)).collect();
            let signals: Vec<vk::SemaphoreSubmitInfo> = signals.iter().map(|&semaphore| vk::SemaphoreSubmitInfo::default().semaphore(semaphore).stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)).collect();
            let submit = vk::SubmitInfo2::default().command_buffer_infos(&cbs).wait_semaphore_infos(&waits).signal_semaphore_infos(&signals);
            if let Err(e) = d.queue_submit2(self.gpu.queue, &[submit], self.slots[slot].fence) {
                eprintln!("brickloft editor: Vulkan could not send a frame to the card ({e}); the frame is lost");
                return;
            }
        }
        self.slots[slot].pending = true;
    }

    /// Record a barrier on `image`: from a layout, the stage and access
    /// that wrote or read it last, to a layout, the stage and access next.
    fn barrier(&self, image: vk::Image, aspect: vk::ImageAspectFlags, from: (vk::ImageLayout, vk::PipelineStageFlags2, vk::AccessFlags2), to: (vk::ImageLayout, vk::PipelineStageFlags2, vk::AccessFlags2)) {
        let barrier = [vk::ImageMemoryBarrier2::default().image(image).subresource_range(range(aspect)).old_layout(from.0).src_stage_mask(from.1).src_access_mask(from.2).new_layout(to.0).dst_stage_mask(to.1).dst_access_mask(to.2)];
        unsafe { self.gpu.device.cmd_pipeline_barrier2(self.cb(), &vk::DependencyInfo::default().image_memory_barriers(&barrier)) };
    }

    /// A block of bricks: its buffer, and the descriptor set its draws use.
    fn make_block(gpu: &Gpu, pool: vk::DescriptorPool, layout: vk::DescriptorSetLayout) -> Result<Block, String> {
        let buffer = gpu.mapped_buffer(BLOCK as usize * std::mem::size_of::<Brick>(), vk::BufferUsageFlags::STORAGE_BUFFER, false)?;
        unsafe {
            let set = gpu.device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&[layout])).map_err(|e| format!("no room for another block of bricks ({e})"))?[0];
            let info = [vk::DescriptorBufferInfo { buffer: buffer.buffer, offset: 0, range: vk::WHOLE_SIZE }];
            gpu.device.update_descriptor_sets(&[vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&info)], &[]);
            Ok(Block::new(buffer, set))
        }
    }

    /// Put `bricks` in the store: a run of them.
    fn put(&mut self, bricks: &[Brick]) -> Result<Run, String> {
        let (pool, layout) = (self.descriptors, self.brick_layout);
        let blocks = self.store.blocks.len();
        let run = self.store.put(&self.gpu, bricks, |gpu| Vulkan::make_block(gpu, pool, layout));
        // (a block more is worth a line: the store ran out of blocks when every change gave the tiles beside it again, see docs/performance.md, "Touch to screen with the bits on")
        if self.store.blocks.len() > blocks && blocks >= 2 {
            eprintln!("brickloft editor: Vulkan's brick store takes block {} of {} ({} MB each); the bricks drawn are {} MB", blocks + 1, BLOCKS, BLOCK as usize * std::mem::size_of::<Brick>() >> 20, self.sets.iter().flat_map(|set| set.tiles.values()).flat_map(|tile| tile.runs.iter()).map(|(_, run)| run.count as usize).sum::<usize>() * std::mem::size_of::<Brick>() >> 20);
        }
        run
    }

    /// The frame's camera and lights, for what is drawn next with `set`.
    fn frame_data(&self, view_projection: Mat4, eye: Vec3) -> FrameData {
        // the lights of render::gl: the sun, the fill and the ambient light
        FrameData {
            view_projection: view_projection.into(),
            eye: [eye.x, eye.y, eye.z, 1.0],
            sun_direction: direction(SUN),
            sun_colour: light([255, 247, 235], 2.6),
            fill_direction: direction(three_d::vec3(0.7, -0.5, -0.35)),
            fill_colour: light([200, 215, 255], 0.55),
            ambient_colour: light([255, 255, 255], 0.32),
            shadow_matrix: self.shadow.unwrap_or(Mat4::identity()).into(),
            shadow_on: [self.shadow.is_some() as u32 as f32, 0.0, 0.0, 0.0],
        }
    }

    /// Begin drawing into a colour image (its image and view; one of many
    /// samples a pixel to draw in and resolve from, if any; its clear
    /// colour) and a depth image, `size` large. `upright` turns y with a
    /// viewport of negative height so the picture is the right way up for
    /// read-back (see `to_vulkan`); the shadow map is drawn the way up
    /// OpenGL draws it, which three-d's matrix reads.
    fn begin_pass(&self, colour: Option<(vk::ImageView, Option<vk::ImageView>, [f32; 4])>, depth: vk::ImageView, keep_depth: bool, size: [u32; 2], upright: bool) {
        let (d, cb) = (&self.gpu.device, self.cb());
        let [width, height] = size;
        unsafe {
            let colours: Vec<vk::RenderingAttachmentInfo> = colour
                .map(|(view, samples, clear)| {
                    let clear = vk::ClearValue { color: vk::ClearColorValue { float32: clear } };
                    match samples {
                        None => vk::RenderingAttachmentInfo::default().image_view(view).image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::CLEAR).store_op(vk::AttachmentStoreOp::STORE).clear_value(clear),
                        // (the samples kept where the pass that lays the bricks seen through over them draws on: see `record_glass`)
                        Some(many) => vk::RenderingAttachmentInfo::default().image_view(many).image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::CLEAR).store_op(if keep_depth { vk::AttachmentStoreOp::STORE } else { vk::AttachmentStoreOp::DONT_CARE }).clear_value(clear).resolve_mode(vk::ResolveModeFlags::AVERAGE).resolve_image_view(view).resolve_image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL),
                    }
                })
                .into_iter()
                .collect();
            let store = if keep_depth { vk::AttachmentStoreOp::STORE } else { vk::AttachmentStoreOp::DONT_CARE };
            let depths = vk::RenderingAttachmentInfo::default().image_view(depth).image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::CLEAR).store_op(store).clear_value(vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 } });
            let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width, height } };
            d.cmd_begin_rendering(cb, &vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&colours).depth_attachment(&depths));
            let viewport = if upright { vk::Viewport { x: 0.0, y: height as f32, width: width as f32, height: -(height as f32), min_depth: 0.0, max_depth: 1.0 } } else { vk::Viewport { x: 0.0, y: 0.0, width: width as f32, height: height as f32, min_depth: 0.0, max_depth: 1.0 } };
            d.cmd_set_viewport(cb, 0, &[viewport]);
            d.cmd_set_scissor(cb, 0, &[area]);
        }
    }

    /// Ready colour images and a depth image to be drawn in from nothing (their old contents not kept).
    fn fresh(&self, colours: &[vk::Image], depth: vk::Image) {
        // (after every write before, the last frame's included, whose drawing may still be finishing on the card)
        let from = (vk::ImageLayout::UNDEFINED, vk::PipelineStageFlags2::ALL_COMMANDS, vk::AccessFlags2::MEMORY_WRITE);
        for &image in colours {
            self.barrier(image, vk::ImageAspectFlags::COLOR, from, (vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT, vk::AccessFlags2::COLOR_ATTACHMENT_WRITE));
        }
        self.barrier(depth, vk::ImageAspectFlags::DEPTH, from, (vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL, vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS, vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ));
    }

    fn stages(&self) -> vk::ShaderStageFlags {
        vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT | if self.gpu.mesh.is_some() { vk::ShaderStageFlags::MESH_EXT } else { vk::ShaderStageFlags::empty() }
    }

    /// Record a shape (`range` of `Shapes`) at `at` in `colour`, numbered `id` for a pick.
    fn record_shape(&self, pipeline: vk::Pipeline, set: vk::DescriptorSet, (first, count): (u32, u32), at: Mat4, colour: [u8; 3], id: u32, lit: bool) {
        let (d, cb) = (&self.gpu.device, self.cb());
        let push = PlainPush { model: at.into(), colour: [colour[0] as f32 / 255.0, colour[1] as f32 / 255.0, colour[2] as f32 / 255.0, 1.0], id, lit: lit as u32 };
        unsafe {
            d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, pipeline);
            d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, self.layout, 1, &[set], &[]);
            d.cmd_bind_vertex_buffers(cb, 0, &[self.shapes.vertices.buffer], &[0]);
            d.cmd_push_constants(cb, self.layout, self.stages(), 0, std::slice::from_raw_parts(&push as *const PlainPush as *const u8, std::mem::size_of::<PlainPush>()));
            d.cmd_draw(cb, count, 1, first, 0);
        }
    }

    /// Record every set's bricks in `frustum` (and the carried brick, if
    /// `carried`), with the pipelines given (the scene's, a pick's or the
    /// shadow map's) and the frame's `set`: the instances and draw calls it
    /// took (no triangle count: the mesh shaders make them).
    fn record_bricks(&self, pipelines: [Option<vk::Pipeline>; 3], set: vk::DescriptorSet, frustum: &Frustum, eye: Vec3, carried: bool) -> [u64; 3] {
        let (d, cb) = (&self.gpu.device, self.cb());
        let stages = self.stages();
        let mut drawn = [0u64; 3];
        // which pipeline draws a look: box.mesh the whole boxes, look.mesh the other corner masks, look.vert the rest
        let kind = |look: u16| match (pipelines[0], pipelines[1]) {
            (Some(_), _) if look == CUBE as u16 => 0,
            (_, Some(_)) if self.looks.faces.contains_key(&look) => 1,
            _ => 2,
        };
        // (each set's tiles, and the carried brick as a set of its own)
        let carried = self.carried.filter(|_| carried).map(|(look, run, at)| (at, look, run));
        unsafe {
            d.cmd_bind_vertex_buffers(cb, 0, &[self.looks.vertices.buffer], &[0]);
            d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, self.layout, 1, &[set], &[]);
            for (pass, pipeline) in pipelines.iter().enumerate() {
                let Some(pipeline) = *pipeline else { continue };
                let mut bound_pipeline = false;
                let mut bound_block = u32::MAX;
                let sets = self.sets.iter().enumerate().map(|(n, set)| (n, set.grid, Some(set), None)).chain(carried.map(|(at, look, run)| (usize::MAX, at, None, Some((look, run)))));
                for (n, grid, set, one) in sets {
                    let eye_local = grid.invert().unwrap_or(Mat4::identity()) * eye.extend(1.0);
                    let mut push = Push { model: grid.into(), eye_local: [eye_local.x / eye_local.w, eye_local.y / eye_local.w, eye_local.z / eye_local.w, crate::given::NEAR], first: 0, count: 0, look_face: 0, face_count: 0, per_group: 0, id: n as u32 };
                    let tiles = set.into_iter().flat_map(|set| set.tiles.values()).filter(|tile| frustum.contains(AxisAlignedBoundingBox::new_with_positions(&[tile.low, tile.high]).transformed(grid)));
                    for (look, run) in tiles.flat_map(|tile| tile.runs.iter().copied()).chain(one).filter(|(look, _)| kind(*look) == pass) {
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
                        match (pass, self.gpu.mesh.as_ref()) {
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
        drawn
    }

    /// The bricks seen through of `layers` into `out`, and the draws that
    /// take them: each look's in a layer, with its layer's matrix. In the
    /// order they were given: they are summed in any order (see
    /// editor/src/through.rs), and a click's pick keeps the nearest.
    /// With no `out`, only the draws: the bricks are where they were.
    fn order_seen(&self, layers: &[Layer], mut out: Option<&mut Vec<SeenBrick>>) -> Vec<(Mat4, u16, u32, u32)> {
        let (mut draws, mut first) = (Vec::new(), 0);
        for &layer in layers {
            let model = if layer.own() { self.sets[0].grid } else { Mat4::identity() };
            for group in &self.seen[layer as usize] {
                draws.push((model, group.look, first, group.bricks.len() as u32));
                first += group.bricks.len() as u32;
                if let Some(out) = out.as_deref_mut() {
                    out.extend_from_slice(&group.bricks);
                }
            }
        }
        draws
    }

    /// Record the draws of bricks seen through (see `order_seen`) with `pipeline` and the frame's `set`.
    fn record_seen(&self, pipeline: vk::Pipeline, set: vk::DescriptorSet, draws: &[(Mat4, u16, u32, u32)]) {
        let (d, cb) = (&self.gpu.device, self.cb());
        if draws.is_empty() {
            return;
        }
        unsafe {
            d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, pipeline);
            d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, self.layout, 1, &[set], &[]);
            d.cmd_bind_vertex_buffers(cb, 0, &[self.looks.vertices.buffer], &[0]);
            for &(model, look, first, count) in draws {
                let Some(&(corner, corners)) = self.looks.corners.get(&look) else { continue };
                let model: [[f32; 4]; 4] = model.into();
                d.cmd_push_constants(cb, self.layout, self.stages(), 0, std::slice::from_raw_parts(model.as_ptr() as *const u8, 64));
                d.cmd_draw(cb, corners, count, corner, first);
            }
        }
    }

    /// Let go of a tile's runs: freed once no frame in flight can draw them.
    fn remove_tile(&mut self, set: usize, key: Key) {
        if let Some(tile) = self.sets[set].tiles.remove(&key) {
            let frame = self.frame;
            self.retired.extend(tile.runs.into_iter().map(|(_, run)| (frame, run)));
        }
    }

    /// Give the card the tile `key` of `set` as these bricks, with the
    /// faces of each that can be seen (as `bricks::Bricks::set_tile`), in
    /// place of what it had; none takes it away.
    fn upload(&mut self, set: usize, key: Key, bricks: &[Drawn], bits: &[u8]) {
        self.remove_tile(set, key);
        let mut by_look: BTreeMap<u16, Vec<Brick>> = BTreeMap::new();
        let (mut low, mut high) = (Vec3::new(f32::MAX, f32::MAX, f32::MAX), Vec3::new(f32::MIN, f32::MIN, f32::MIN));
        crate::bricks::parts(bricks, bits, |look, at, size, [r, g, b], shown| {
            by_look.entry(look).or_default().push(Brick { at, colour: u32::from_le_bytes([r, g, b, 255]), size, faces: shown as u32 });
            low = Vec3::new(low.x.min(at[0]), low.y.min(at[1]), low.z.min(at[2]));
            high = Vec3::new(high.x.max(at[0] + size[0]), high.y.max(at[1] + size[1]), high.z.max(at[2] + size[2]));
        });
        let mut runs = Vec::new();
        for (look, list) in by_look {
            for part in list.chunks(BLOCK as usize) {
                match self.put(part) {
                    Ok(run) => {
                        self.uploaded += std::mem::size_of_val(part) as u64;
                        runs.push((look, run))
                    }
                    Err(e) => eprintln!("brickloft editor: Vulkan has no room for a tile's bricks: {e}"),
                }
            }
        }
        if !runs.is_empty() {
            self.sets[set].tiles.insert(key, Tile { runs, low, high });
        }
    }

    /// Make the scene's images and the swapchain again at `size` (a window resized).
    fn remake(&mut self, size: [u32; 2]) -> Result<(), String> {
        if self.recording {
            self.send(false);
        }
        unsafe {
            let _ = self.gpu.device.device_wait_idle();
        }
        for slot in &mut self.slots {
            if slot.pending {
                unsafe {
                    let _ = self.gpu.device.reset_fences(&[slot.fence]);
                }
                slot.pending = false;
            }
        }
        if let Some(swapchain) = self.swapchain.as_mut() {
            swapchain.make(&self.gpu, size)?;
        }
        let made = Targets::new(&self.gpu, size, self.samples)?;
        // (no frame in flight reads the old sums: every one was waited for above)
        Vulkan::write_mix_set(&self.gpu, self.mix_set, &made);
        std::mem::replace(&mut self.targets, made).free(&self.gpu);
        self.size = size;
        Ok(())
    }
}

/// The most blocks of bricks the store may make (`store::BLOCK` bricks,
/// 32 MB, each): one descriptor set each.
const BLOCKS: u32 = 64;

/// The sun's direction, as render::gl gives three-d's DirectionalLight.
const SUN: Vec3 = Vec3::new(-0.45, 0.6, -1.0);

/// The window's HWND and HINSTANCE, which a Vulkan surface is made on.
#[cfg(windows)]
fn window_handles(window: &winit::window::Window) -> Result<(isize, isize), String> {
    use winit::platform::windows::WindowExtWindows;
    Ok((window.hwnd(), window.hinstance()))
}

#[cfg(not(windows))]
fn window_handles(_window: &winit::window::Window) -> Result<(isize, isize), String> {
    Err("the Vulkan renderer draws in a window on Windows only so far".into())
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

fn direction(d: Vec3) -> [f32; 4] {
    let d = d.normalize();
    [d.x, d.y, d.z, 0.0]
}

impl Renderer for Vulkan {
    fn resize(&mut self, width: u32, height: u32) {
        // (a hidden editor's size is fixed; a window's minimised to nothing keeps what it had)
        if self.hidden || self.swapchain.is_none() || width == 0 || height == 0 || [width, height] == self.size {
            return;
        }
        if let Err(e) = self.remake([width, height]) {
            eprintln!("brickloft editor: Vulkan could not draw at the window's new size {width}x{height}: {e}");
        }
    }

    fn sets(&mut self, others: usize) {
        while self.sets.len() > others + 1 {
            let set = self.sets.len() - 1;
            let keys: Vec<Key> = self.sets[set].tiles.keys().copied().collect();
            for key in keys {
                self.remove_tile(set, key);
            }
            self.sets.pop();
        }
        while self.sets.len() < others + 1 {
            self.sets.push(Set::new());
        }
    }

    fn set_tile(&mut self, set: usize, key: Key, bricks: &[Drawn]) {
        self.upload(set, key, bricks, &vec![faces::ALL; bricks.len()]);
    }

    /// The tile's bricks with their visible-face bits, as `shown`'s thread
    /// works them out (the window's thread worked them out here before,
    /// which slowed brushing: docs/performance.md, "Branch A, face bits
    /// off the window's thread").
    fn set_tile_shown(&mut self, set: usize, key: Key, bricks: &std::sync::Arc<Vec<Drawn>>, bits: &[u8]) {
        self.upload(set, key, bricks, bits);
    }

    fn uploaded(&mut self) -> u64 {
        std::mem::take(&mut self.uploaded)
    }

    fn set_grid(&mut self, set: usize, at: Mat4) {
        self.sets[set].grid = at;
    }

    fn set_seen(&mut self, layer: Layer, bricks: &[Seen]) {
        let mut groups: BTreeMap<u16, SeenGroup> = BTreeMap::new();
        for brick in bricks {
            let group = groups.entry(brick.look).or_insert_with(|| SeenGroup { look: brick.look, bricks: Vec::new() });
            group.bricks.push(SeenBrick { at: brick.at.into(), colour: u32::from_le_bytes(brick.colour), form: brick.form as u32, bits: brick.bits as u32, pad: 0 });
        }
        self.seen[layer as usize] = groups.into_values().collect();
        self.seen_given += 1;
    }

    fn set_carried(&mut self, look: Option<u16>, shown: Option<(Mat4, [u8; 3])>) {
        if let Some((_, run, _)) = self.carried.take() {
            self.retired.push((self.frame, run));
        }
        let (Some(look), Some((at, [r, g, b]))) = (look, shown) else { return };
        // One brick of its box's size, its matrix the rest: so that a
        // studded brick's marks are a stud each, as `studs_of` makes them
        // for OpenGL from the matrix's columns.
        let size = [at.x, at.y, at.z].map(|column| column.truncate().magnitude().max(1e-6));
        let brick = [Brick { at: [0.0; 3], colour: u32::from_le_bytes([r, g, b, 255]), size, faces: faces::ALL as u32 }];
        if let Ok(run) = self.put(&brick) {
            self.carried = Some((look, run, at * Mat4::from_nonuniform_scale(1.0 / size[0], 1.0 / size[1], 1.0 / size[2])));
        }
    }

    fn set_handles(&mut self, handles: &[(Mat4, [u8; 3])]) {
        self.handles = handles.to_vec();
    }

    fn set_floor(&mut self, at: Mat4) {
        self.floor = Some(at);
    }

    /// The sun's shadow map, as three-d's `DirectionalLight::generate_shadow_map`
    /// draws it for OpenGL: an orthographic camera from the middle of the
    /// box round every solid brick, looking along the sun, as wide as the
    /// box's diagonal; every set's bricks drawn into a 2048 square of depth.
    /// Left as it was when there are none, as three-d leaves it.
    /// https://github.com/asny/three-d/blob/v0.19.0/src/renderer/light/directional_light.rs
    fn cast_shadows(&mut self) -> Result<(), String> {
        let mut aabb = AxisAlignedBoundingBox::EMPTY;
        for set in &self.sets {
            for tile in set.tiles.values() {
                aabb.expand_with_aabb(AxisAlignedBoundingBox::new_with_positions(&[tile.low, tile.high]).transformed(set.grid));
            }
        }
        if aabb.is_empty() {
            return Ok(());
        }
        let up = if three_d::vec3(1.0, 0.0, 0.0).dot(SUN).abs() > 0.9 { three_d::vec3(0.0, 1.0, 0.0).cross(SUN).normalize() } else { three_d::vec3(1.0, 0.0, 0.0).cross(SUN).normalize() };
        let position = aabb.center();
        let z_far = aabb.distance_max(position);
        let camera = Camera::new_orthographic(Viewport::new_at_origo(SHADOW_SIZE, SHADOW_SIZE), position, position + SUN.normalize(), up, aabb.max().distance(aabb.min()), -z_far, z_far);
        let light = camera.projection() * camera.view();
        // (three-d's bias matrix: OpenGL's clip space to the texture's 0 to 1)
        let bias = Mat4::new(0.5, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.5, 0.5, 0.5, 1.0);
        self.shadow = Some(bias * light);
        // The mesh shaders draw the faces turned to their eye: for the
        // sun's, a point far back along its rays, from where every face it
        // lights is turned to it, as near as makes no difference. The faces
        // turned away, which three-d draws too, are behind those from the
        // sun, and leave the map's depth as it is.
        let eye = position - SUN.normalize() * (1000.0 * z_far + 1000.0);
        self.begin();
        let slot = self.slot();
        self.slots[slot].shadow.write(&self.frame_data(to_vulkan() * light, eye));
        let map = (self.shadow_map.image, self.shadow_map.view);
        let fragment_tests = vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS;
        self.barrier(map.0, vk::ImageAspectFlags::DEPTH, (vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::PipelineStageFlags2::FRAGMENT_SHADER, vk::AccessFlags2::NONE), (vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL, fragment_tests, vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ));
        self.begin_pass(None, map.1, true, [SHADOW_SIZE; 2], false);
        self.record_bricks(self.shadow_bricks.all(), self.slots[slot].shadow.set, &Frustum::new(light), eye, false);
        unsafe { self.gpu.device.cmd_end_rendering(self.cb()) };
        self.barrier(map.0, vk::ImageAspectFlags::DEPTH, (vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL, fragment_tests, vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE), (vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::PipelineStageFlags2::FRAGMENT_SHADER, vk::AccessFlags2::SHADER_READ));
        Ok(())
    }

    /// Drawn again into a target one pixel large, with a projection that
    /// fills it with the pixel asked about (three-d's `pick` draws the
    /// whole view and reads one pixel of it), and read back at once.
    fn pick(&mut self, camera: &Camera, pixel: PhysicalPoint, among: Among) -> Option<Hit> {
        let viewport = camera.viewport();
        // the pixel's middle in OpenGL's clip space (three-d's pixels count up from the bottom)
        let (x, y) = (2.0 * (pixel.x - viewport.x as f32) / viewport.width as f32 - 1.0, 2.0 * (pixel.y - viewport.y as f32) / viewport.height as f32 - 1.0);
        let narrowed = Mat4::from_nonuniform_scale(viewport.width as f32, viewport.height as f32, 1.0) * Mat4::from_translation(three_d::vec3(-x, -y, 0.0)) * camera.projection();
        self.begin();
        self.pick_set.write(&self.frame_data(to_vulkan() * narrowed * camera.view(), camera.position()));
        // (the bricks seen through a click lands on: those by their alpha, and the ghosts if asked)
        let mut seen_draws = Vec::new();
        if let Among::Bricks { ghosts } = among {
            let layers: Vec<Layer> = [Layer::Ghosts].into_iter().filter(|_| ghosts).chain([Layer::Clear, Layer::ClearOwn]).collect();
            let mut bricks = Vec::new();
            seen_draws = self.order_seen(&layers, Some(&mut bricks));
            if let Err(e) = self.pick_set.write_seen(&self.gpu, &bricks) {
                eprintln!("brickloft editor: Vulkan could not pick among the bricks seen through: {e}");
                seen_draws.clear();
            }
        }
        let (image, depth, _) = &self.pick_target;
        let (image, view, depth_image, depth_view) = (image.image, image.view, depth.image, depth.view);
        let set = self.pick_set.set;
        self.fresh(&[image], depth_image);
        self.begin_pass(Some((view, None, [0.0; 4])), depth_view, false, [1, 1], true);
        match among {
            Among::Bricks { .. } => {
                let frustum = Frustum::new(narrowed * camera.view());
                self.record_bricks(self.pick_bricks.all(), set, &frustum, camera.position(), false);
                self.record_seen(self.pick_seen, set, &seen_draws);
            }
            Among::Handles => {
                for (n, (at, _)) in self.handles.iter().enumerate() {
                    self.record_shape(self.pick_culled, set, self.shapes.sphere, *at, [0; 3], n as u32, false);
                }
            }
            Among::Arrows => {
                for (n, at) in self.arrows.into_iter().flatten().enumerate() {
                    self.record_shape(self.pick_culled, set, self.shapes.arrow, at, [0; 3], n as u32, false);
                }
            }
            Among::Rings => {
                for (n, at) in self.rings.into_iter().flatten().enumerate() {
                    self.record_shape(self.pick_unculled, set, self.shapes.ring, at, [0; 3], n as u32, false);
                }
            }
        }
        let (d, cb) = (&self.gpu.device, self.cb());
        unsafe {
            d.cmd_end_rendering(cb);
            self.barrier(image, vk::ImageAspectFlags::COLOR, (vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT, vk::AccessFlags2::COLOR_ATTACHMENT_WRITE), (vk::ImageLayout::TRANSFER_SRC_OPTIMAL, vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_READ));
            let region = vk::BufferImageCopy::default().image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 }).image_extent(vk::Extent3D { width: 1, height: 1, depth: 1 });
            d.cmd_copy_image_to_buffer(cb, image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, self.pick_target.2.buffer, &[region]);
        }
        self.send(true);
        let [px, py, pz, what] = unsafe { *(self.pick_target.2.mapped as *const [f32; 4]) };
        if what < 0.5 {
            return None;
        }
        let n = what.round() as usize - 1;
        Some(match among {
            Among::Bricks { .. } => Hit::Brick { form: n, at: Vec3::new(px, py, pz) },
            Among::Handles => Hit::Handle(n),
            Among::Arrows | Among::Rings => Hit::Axis(n),
        })
    }

    fn draw_scene(&mut self, camera: &Camera, scene: &Scene) {
        self.begin();
        let slot = self.slot();
        let eye = camera.position();
        self.slots[slot].scene.write(&self.frame_data(to_vulkan() * camera.projection() * camera.view(), eye));
        (self.rings, self.arrows) = (scene.rings, scene.arrows);
        // (the water, the bricks seen through and the ghosts, every layer at once and in no order: summed, see editor/src/through.rs)
        // (written into this frame's set only when given anew since it was last written: see `seen_given`)
        let fresh = self.slots[slot].scene.seen_given != self.seen_given;
        let mut bricks = Vec::new();
        let mut seen_draws = self.order_seen(&[Layer::Water, Layer::WaterOwn, Layer::Clear, Layer::ClearOwn, Layer::Ghosts], fresh.then_some(&mut bricks));
        let set = self.slots[slot].scene.set;
        if fresh {
            match self.slots[slot].scene.write_seen(&self.gpu, &bricks) {
                Ok(()) => self.slots[slot].scene.seen_given = self.seen_given,
                Err(e) => {
                    eprintln!("brickloft editor: Vulkan could not draw the bricks seen through: {e}");
                    seen_draws.clear();
                }
            }
        }
        let targets = &self.targets;
        let glass = !seen_draws.is_empty();
        let sums = targets.sums.iter().chain(targets.sums_many.iter().flatten()).filter(|_| glass).map(|s| s.image);
        let colours: Vec<vk::Image> = std::iter::once(targets.colour.image).chain(targets.samples.as_ref().map(|s| s.image)).chain(sums).collect();
        self.fresh(&colours, targets.depth.image);
        // (the samples and the depth kept for the bricks seen through, if any)
        self.begin_pass(Some((targets.colour.view, targets.samples.as_ref().map(|s| s.view), [0.17, 0.19, 0.23, 1.0])), targets.depth.view, glass, self.size, true);
        if let Some(at) = self.floor {
            self.record_shape(self.floor_pipeline, set, self.shapes.floor, at, [92, 96, 104], 0, true);
        }
        let frustum = Frustum::new(camera.projection() * camera.view());
        self.drawn = self.record_bricks(self.bricks.all(), set, &frustum, eye, scene.carried);
        if glass {
            self.record_glass(set, &seen_draws);
        }
        // the dots, rings and arrows, over everything
        for at in self.rings.into_iter().flatten().zip([[230, 60, 60], [70, 200, 80], [70, 120, 240]]) {
            self.record_shape(self.over_pipeline, set, self.shapes.ring, at.0, at.1, 0, false);
        }
        for at in self.arrows.into_iter().flatten().zip([[230, 60, 60], [70, 200, 80], [70, 120, 240]]) {
            self.record_shape(self.over_pipeline, set, self.shapes.arrow, at.0, at.1, 0, false);
        }
        for &(at, colour) in &self.handles {
            self.record_shape(self.over_pipeline, set, self.shapes.sphere, at, colour, 0, false);
        }
        unsafe { self.gpu.device.cmd_end_rendering(self.cb()) };
    }

    fn read_pixels(&mut self) -> Vec<[u8; 4]> {
        let [width, height] = self.size;
        let bytes = (width * height * 4) as usize;
        if self.readback.as_ref().is_none_or(|b| b.size < bytes) {
            // (the old buffer may be the one a read-back sent and waited for; nothing else names it)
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
        let (d, cb, image) = (&self.gpu.device, self.cb(), self.targets.colour.image);
        let target = self.readback.as_ref().expect("made above").buffer;
        unsafe {
            self.barrier(image, vk::ImageAspectFlags::COLOR, (vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT, vk::AccessFlags2::COLOR_ATTACHMENT_WRITE), (vk::ImageLayout::TRANSFER_SRC_OPTIMAL, vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_READ));
            let region = vk::BufferImageCopy::default().image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 }).image_extent(vk::Extent3D { width, height, depth: 1 });
            d.cmd_copy_image_to_buffer(cb, image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, target, &[region]);
            self.barrier(image, vk::ImageAspectFlags::COLOR, (vk::ImageLayout::TRANSFER_SRC_OPTIMAL, vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_READ), (vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT, vk::AccessFlags2::COLOR_ATTACHMENT_WRITE | vk::AccessFlags2::COLOR_ATTACHMENT_READ));
        }
        self.send(true);
        // (rows from the top, as three-d's read_color gives them: the scene is drawn the right way up, see `to_vulkan`)
        unsafe { std::slice::from_raw_parts(self.readback.as_ref().expect("made above").mapped as *const [u8; 4], (width * height) as usize) }.to_vec()
    }

    fn draw_egui(&mut self, which: Egui, painted: &Painted) {
        self.begin();
        let (gpu, cb, view, size, frame) = (&self.gpu, self.cb(), self.targets.colour.view, self.size, self.frame);
        if let Some(panel) = self.panels[which as usize].as_mut() {
            if let Err(e) = panel.draw(gpu, cb, view, size, painted, frame) {
                eprintln!("brickloft editor: could not draw the panel with Vulkan: {e}");
            }
        }
    }

    /// Send the frame; in a window, copied first to an image of the
    /// swapchain, which is shown once the card has written it.
    fn present(&mut self) {
        let slot = self.slot();
        let acquired = match self.swapchain.as_mut() {
            Some(swapchain) if self.recording => Some(swapchain.acquire(slot)),
            _ => None,
        };
        let shown = match acquired {
            Some(Ok(true)) => {
                let swapchain = self.swapchain.as_ref().expect("acquired from it");
                swapchain.record_copy(&self.gpu, self.slots[slot].cb, self.targets.colour.image, self.size);
                let (waits, signals) = ([(swapchain.held.expect("acquired").1, vk::PipelineStageFlags2::BLIT)], [swapchain.written().expect("acquired")]);
                self.send_with(&waits, &signals);
                self.swapchain.as_mut().expect("acquired from it").show(self.gpu.queue)
            }
            Some(other) => {
                self.send(false);
                other
            }
            None => {
                self.send(false);
                Ok(true)
            }
        };
        match shown {
            Ok(true) => {}
            // (the window changed under the swapchain: made again for the next frame)
            Ok(false) => {
                eprintln!("brickloft editor: the window's swapchain is out of date; made again at {}x{}", self.size[0], self.size[1]);
                if let Err(e) = self.remake(self.size) {
                    eprintln!("brickloft editor: Vulkan could not make the window's swapchain again: {e}");
                }
            }
            Err(e) => eprintln!("brickloft editor: {e}"),
        }
        self.frame += 1;
    }

    /// A frame resting in the background: what it recorded sent (a click's
    /// pick sends its own; a timing's stamps do not), and every frame sent
    /// waited for, before it is counted. Counted, so that the runs let go
    /// while resting (a landscape's waves of plants give tiles again) are
    /// given out again two frames on, as `begin` frees them; waited for,
    /// since `begin` frees them on the word of the frame two back, which a
    /// rested frame never sent. The card is idle by then, so the wait is
    /// nothing, at fifteen frames a second.
    fn rest(&mut self) {
        self.send(false);
        for slot in 0..self.slots.len() {
            if self.slots[slot].pending {
                unsafe {
                    let _ = self.gpu.device.wait_for_fences(&[self.slots[slot].fence], true, u64::MAX);
                    let _ = self.gpu.device.reset_fences(&[self.slots[slot].fence]);
                }
                self.slots[slot].pending = false;
            }
        }
        self.frame += 1;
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
        // (and the bricks seen through but the ghosts, as render::gl counts them with the others)
        counts.others += self.seen[..Layer::Ghosts as usize].iter().flatten().map(|g| g.bricks.len() as u64).sum::<u64>();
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
            self.gpu.device.cmd_reset_query_pool(self.cb(), self.timestamps, 2 * ticket, 2);
            self.gpu.device.cmd_write_timestamp2(self.cb(), vk::PipelineStageFlags2::TOP_OF_PIPE, self.timestamps, 2 * ticket);
        }
        self.open_ticket = Some(ticket);
        Some(ticket)
    }

    fn stop(&mut self) {
        if let Some(ticket) = self.open_ticket.take() {
            self.begin();
            unsafe { self.gpu.device.cmd_write_timestamp2(self.cb(), vk::PipelineStageFlags2::BOTTOM_OF_PIPE, self.timestamps, 2 * ticket + 1) };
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
        if let Some(swapchain) = self.swapchain.as_mut() {
            swapchain.destroy(gpu);
        }
        for panel in self.panels.iter_mut().flatten() {
            panel.destroy(gpu);
        }
        for block in &self.store.blocks {
            gpu.free_buffer(&block.buffer);
        }
        for buffer in [&self.looks.vertices, &self.looks.face_buffer, &self.looks.face_corners, &self.shapes.vertices, &self.pick_target.2].into_iter().chain(self.readback.as_ref()) {
            gpu.free_buffer(buffer);
        }
        for set in self.slots.iter().flat_map(|slot| [&slot.scene, &slot.shadow]).chain([&self.pick_set]) {
            set.free(gpu);
        }
        self.targets.free(gpu);
        for image in [&self.pick_target.0, &self.pick_target.1, &self.shadow_map] {
            gpu.free_image(image);
        }
        unsafe {
            let d = &gpu.device;
            let pipelines = self.bricks.all().into_iter().chain(self.pick_bricks.all()).chain(self.shadow_bricks.all()).flatten().chain([self.floor_pipeline, self.over_pipeline, self.pick_culled, self.pick_unculled, self.seen_pipeline, self.pick_seen, self.mix_pipeline]);
            for pipeline in pipelines {
                d.destroy_pipeline(pipeline, None);
            }
            d.destroy_sampler(self.shadow_sampler, None);
            d.destroy_query_pool(self.timestamps, None);
            for slot in &self.slots {
                d.destroy_fence(slot.fence, None);
            }
            d.destroy_command_pool(self.commands, None);
            d.destroy_descriptor_pool(self.descriptors, None);
            d.destroy_pipeline_layout(self.layout, None);
            d.destroy_descriptor_set_layout(self.brick_layout, None);
            d.destroy_descriptor_set_layout(self.frame_layout, None);
            d.destroy_pipeline_layout(self.mix_pipeline_layout, None);
            d.destroy_descriptor_set_layout(self.mix_layout, None);
        }
    }
}
