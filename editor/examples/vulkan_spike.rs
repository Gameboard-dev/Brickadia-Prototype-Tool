//! Branch B's spike (docs/plan/rendering.md): does drawing the bricks
//! with Vulkan and mesh shaders beat drawing them as the editor does, by
//! enough to be worth a second renderer?
//!
//!   cargo run --release -p brickloft-editor --example vulkan_spike -- SCENE [MODE ...] [--size WxH] [--out DIR]
//!
//! SCENE is one of step 0's scenes, built through the editor's own MCP
//! calls as step 0's script built them (brickloft-notes/measure14/scenes.py):
//! `oak6` (an oak six times its size), `blades1000` and `blades600` (a
//! Landscape in Blades), `both` (the oak on the large lawn), or `lawn200`
//! (a small lawn, to try the program quickly). The bricks are what the
//! editor gives the card: `State::painted`, the solid ones, in the tiles
//! `tiles::Tiles` sorts them into, each drawn box by `special::each_drawn`.
//!
//! Each MODE draws them another way, and is timed with the card's own
//! timestamps over the phases of step 0 (still, flying round, low over a
//! lawn, inside a tree):
//!
//! - `all`: as the editor draws today, every face of every brick from its
//!   look's shared mesh (a cube is 24 triangles), instanced, with the back
//!   faces culled. This is Vulkan doing what OpenGL does now.
//! - `faces`: the same with each brick's visible-face bits, hidden faces
//!   collapsed in the vertex shader: branch A's step 2.
//! - `indexed`: as `faces`, with the whole-box bricks drawn from an
//!   indexed cube of 24 corners and 12 triangles, the edge line worked out
//!   in the fragment shader: the most branch A's vertex path could do
//!   ("fewer vertices a face", its ranked step 2).
//! - `mesh`: the whole-box bricks built by a mesh shader with only the faces
//!   that look at the eye and are visible (box.mesh), the other looks as in
//!   `faces`. This is what branch B adds.
//! - `meshall`: as `mesh`, with the other corner-mask looks built by a
//!   mesh shader too, from their faces (look.mesh), each face emitted only
//!   if it looks at the eye and is visible. Rounds, poles and the other
//!   special pieces stay on the vertex path.
//!
//! `--only-boxes` draws the whole-box bricks alone, to time them apart.
//!
//! The window is never shown: the frames are drawn into an image of their
//! own, which Vulkan allows with no window at all, at 1920 by 1080 and
//! with no multisampling, as step 0's hidden editor drew. A picture of the
//! first still frame of each mode is written to DIR.
//!
//! The visible-face bits follow the format of docs/plan/rendering.md
//! ("Visible-face bits"), worked out here more simply than branch A does:
//! a side is hidden when whole-box solid bricks fill every cell beside it.
//! Other masks that cover a side are not counted, so this hides a little
//! less than branch A will.

use ash::vk;
use brickloft_core::shapes::{CellBrick, CUBE};
use brickloft_editor::state::{seen_through, State};
use serde_json::{json, Value};
use std::time::Instant;
use three_d::{degrees, vec3, AxisAlignedBoundingBox, Camera, Frustum, InnerSpace, Mat4, Vec3, Viewport};

/// The shaders, compiled from the files beside this one by build-shaders.sh.
const BOX_MESH: &[u8] = include_bytes!("vulkan_spike/box.mesh.spv");
const LOOK_MESH: &[u8] = include_bytes!("vulkan_spike/look.mesh.spv");
const LOOK_VERT: &[u8] = include_bytes!("vulkan_spike/look.vert.spv");
const FRAG: &[u8] = include_bytes!("vulkan_spike/spike.frag.spv");

/// Bricks a mesh shader's workgroup takes (box.mesh's EACH).
const EACH: u32 = 10;

/// One brick as the card reads it: 32 bytes, where the editor gives
/// OpenGL 40 (its colour as four floats). The colour is 8-bit sRGB, made
/// linear in the shader as three-d makes it on the processor.
#[repr(C)]
#[derive(Clone, Copy)]
struct Brick {
    at: [f32; 3],
    colour: u32,
    size: [f32; 3],
    faces: u32,
}

/// What each shader is given for a draw (the same block in all three).
#[repr(C)]
#[derive(Clone, Copy)]
struct Push {
    view_projection: [[f32; 4]; 4],
    eye: [f32; 4],
    first: u32,
    count: u32,
    /// for look.mesh: where the look's faces begin, how many, and how many bricks a workgroup takes
    look_face: u32,
    face_count: u32,
    per_group: u32,
    pad: u32,
}

/// A face of a look, for look.mesh: where its corners begin, how many, the side of the unit box it lies in (6 for none), and which way it looks.
#[repr(C)]
#[derive(Clone, Copy)]
struct Face {
    first_corner: u32,
    count: u32,
    side: u32,
    pad: u32,
    normal: [f32; 4],
}

/// One draw: the bricks of one look in one tile, which are `count` from `first` in the buffer.
struct Batch {
    look: u16,
    first: u32,
    count: u32,
    /// the same in the buffer with every face shown
    all_first: u32,
    all_count: u32,
    aabb: AxisAlignedBoundingBox,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    All,
    Faces,
    Indexed,
    Mesh,
    MeshAll,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().position(|a| a == name).map(|i| args[i + 1].clone());
    let scene_name = args.first().cloned().unwrap_or_else(|| "lawn200".into());
    let (width, height) = flag("--size").map_or((1920, 1080), |s| {
        let (w, h) = s.split_once('x').expect("--size is WxH");
        (w.parse().unwrap(), h.parse().unwrap())
    });
    let out = flag("--out");
    let modes: Vec<Mode> = args.iter().skip(1).filter_map(|a| match a.as_str() {
        "all" => Some(Mode::All),
        "faces" => Some(Mode::Faces),
        "indexed" => Some(Mode::Indexed),
        "mesh" => Some(Mode::Mesh),
        "meshall" => Some(Mode::MeshAll),
        _ => None,
    }).collect();
    let modes = if modes.is_empty() { vec![Mode::All, Mode::Faces, Mode::Indexed, Mode::Mesh, Mode::MeshAll] } else { modes };

    let at = Instant::now();
    let (solid, place_lo, place_hi) = scene(&scene_name);
    println!("{scene_name}: {} solid bricks, built in {:.1} s", solid.len(), at.elapsed().as_secs_f64());
    let at = Instant::now();
    let faces = visible_faces(&solid);
    let hidden = faces.iter().map(|f| 6 - f.count_ones()).sum::<u32>();
    println!("visible-face bits in {:.0} ms: {:.1}% of faces hidden, {} bricks with none showing", at.elapsed().as_secs_f64() * 1e3, 100.0 * hidden as f64 / (6.0 * faces.len() as f64), faces.iter().filter(|f| **f == 0).count());
    let (bricks, batches, all_faces) = batches(&solid, &faces);

    let boxes: u32 = batches.iter().filter(|b| b.look == CUBE as u16).map(|b| b.count).sum();
    let others: u32 = batches.iter().filter(|b| b.look != CUBE as u16).map(|b| b.count).sum();
    let other_triangles: u64 = batches.iter().filter(|b| b.look != CUBE as u16).map(|b| b.count as u64 * (brickloft_editor::mesh::look_mesh(b.look).positions.len() / 3) as u64).sum();
    println!("drawn: {boxes} whole boxes and {others} bricks of other looks ({:.1} M triangles in their meshes)", other_triangles as f64 / 1e6);
    let gpu = Gpu::new();
    println!("card: {} (Vulkan {}.{}), mesh shaders: {}", gpu.name, vk::api_version_major(gpu.api), vk::api_version_minor(gpu.api), gpu.mesh.is_some());
    let mut renderer = Spike::new(&gpu, width, height, &bricks, &all_faces);
    println!("bricks given to the card: {:.1} ms for {} ({} MB), mapped", renderer.fill_ms, bricks.len(), bricks.len() * std::mem::size_of::<Brick>() >> 20);

    let cameras = phases(&scene_name, place_lo, place_hi, width, height);
    println!("| mode | phase | card median (ms) | card 1% (ms) | triangles drawn, median | bricks in view, median |");
    println!("|---|---|---|---|---|---|");
    let mut first_picture: Option<Vec<u8>> = None;
    for &mode in &modes {
        if matches!(mode, Mode::Mesh | Mode::MeshAll) && gpu.mesh.is_none() {
            println!("| mesh | (no mesh shaders on this card) | | | | |");
            continue;
        }
        let name = match mode { Mode::All => "all", Mode::Faces => "faces", Mode::Indexed => "indexed", Mode::Mesh => "mesh", Mode::MeshAll => "meshall" };
        for (phase, path) in &cameras {
            // (a second of frames first, so that the card is at the clock it keeps while drawing)
            for camera in path.iter().take(60) {
                renderer.frame(&gpu, camera, mode, &batches, false);
            }
            let mut times = Vec::new();
            let mut triangles = Vec::new();
            let mut drawn = Vec::new();
            for (n, camera) in path.iter().enumerate() {
                let shot = out.is_some() && n == 0 && phase == "still";
                let (ms, tris, bricks_in_view) = renderer.frame(&gpu, camera, mode, &batches, shot);
                times.push(ms);
                triangles.push(tris);
                drawn.push(bricks_in_view);
                if shot {
                    let path = format!("{}/{scene_name}-{name}.png", out.as_ref().unwrap());
                    renderer.save(&gpu, &path);
                    // (how far the picture is from the first mode's, which draws every face: the same picture is the aim)
                    let pixels = renderer.pixels().to_vec();
                    match &first_picture {
                        None => first_picture = Some(pixels),
                        Some(first) => {
                            let differ = first.chunks_exact(4).zip(pixels.chunks_exact(4)).filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 8)).count();
                            println!("{name}'s picture differs from the first mode's in {:.3}% of its pixels (by more than 8 of 255)", 100.0 * differ as f64 / (pixels.len() / 4) as f64);
                        }
                    }
                }
            }
            let (median, slow) = (percentile(&mut times, 0.5), percentile(&mut times, 0.99));
            triangles.sort_unstable();
            drawn.sort_unstable();
            println!("| {name} | {phase} | {median:.2} | {slow:.2} | {:.1} M | {} |", triangles[triangles.len() / 2] as f64 / 1e6, drawn[drawn.len() / 2]);
        }
    }
}

fn percentile(values: &mut [f64], p: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    values[((values.len() - 1) as f64 * p).round() as usize]
}

/// A scene of step 0, built as its script built it, and its solid bricks
/// in the world (each with its form's place added) with their colours;
/// and the box round them.
fn scene(name: &str) -> (Vec<(CellBrick, [u8; 3])>, Vec3, Vec3) {
    let mut state = State::new();
    let mut call = |tool: &str, arguments: Value| {
        brickloft_editor::mcp::apply(&mut state, tool, &arguments, || 0.0).unwrap_or_else(|e| panic!("{tool}: {e}"));
    };
    // (the Landscape's settings of step 0's script, and its style)
    let grass = |style: &str| format!("1,70,30,3,0,0,1,0,1,50,0,-1,1,50,0,100,100,1,temperate,50,50,50,0,50,80,0,{style}");
    let rect = |w: f64, h: f64| json!([[-w / 2.0 + 0.5, -h / 2.0 + 0.5, 0.5], [w / 2.0 + 0.5, -h / 2.0 + 0.5, 0.5], [w / 2.0 + 0.5, h / 2.0 + 0.5, 0.5], [-w / 2.0 + 0.5, h / 2.0 + 0.5, 0.5]]);
    let lawn = |w: f64, h: f64| json!({"index": 0, "settings": {"form": "landscape", "points": rect(w, h), "closed": true, "grass": grass("blades")}});
    match name {
        "oak6" => call("update_form", json!({"index": 0, "settings": {"form": "tree", "tree": ["oak", 1], "radius": 372, "rise": 660}})),
        "blades1000" => call("update_form", lawn(1000.0, 800.0)),
        "blades600" => call("update_form", lawn(600.0, 480.0)),
        "lawn200" => call("update_form", lawn(200.0, 160.0)),
        "both" => {
            call("update_form", lawn(1000.0, 800.0));
            call("add_form", json!({"settings": {"form": "tree", "tree": ["oak", 1], "radius": 372, "rise": 660, "grain": 0, "blend": "none"}, "place": [0, 0, 20]}));
        }
        _ => panic!("no scene {name}: oak6, blades1000, blades600, both or lawn200"),
    }
    let waters = state.waters();
    let mut solid = Vec::new();
    let (mut lo, mut hi) = (vec3(f32::MAX, f32::MAX, f32::MAX), vec3(f32::MIN, f32::MIN, f32::MIN));
    for (b, colour, form, place) in state.painted() {
        // (the editor draws the seen-through bricks apart, after the solid ones)
        if seen_through(&waters, colour, form).is_some() {
            continue;
        }
        let [r, g, blue, _] = colour.unwrap_or(brickloft_editor::paint::UNPAINTED);
        let moved = CellBrick { min: [0, 1, 2].map(|k| b.min[k] + place[k]), ..b };
        lo = vec3(lo.x.min(moved.min[0] as f32), lo.y.min(moved.min[1] as f32), lo.z.min(moved.min[2] as f32));
        hi = vec3(hi.x.max((moved.min[0] + b.ext[0]) as f32), hi.y.max((moved.min[1] + b.ext[1]) as f32), hi.z.max((moved.min[2] + b.ext[2]) as f32));
        solid.push((moved, [r, g, blue]));
    }
    (solid, lo, hi)
}

/// Each brick's six visible-face bits (bit 0 its box's side towards -x,
/// 1 +x, 2 -y, 3 +y, 4 -z, 5 +z): set where the side can be seen, clear
/// where whole-box solid bricks fill every cell beside it.
fn visible_faces(bricks: &[(CellBrick, [u8; 3])]) -> Vec<u8> {
    let whole = |b: &CellBrick| brickloft_core::special::look(b) == CUBE as u16;
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    for (b, _) in bricks.iter().filter(|(b, _)| whole(b)) {
        for k in 0..3 {
            lo[k] = lo[k].min(b.min[k]);
            hi[k] = hi[k].max(b.min[k] + b.ext[k]);
        }
    }
    if lo[0] > hi[0] {
        return vec![63; bricks.len()];
    }
    // one bit a cell, over the box round the whole-box bricks
    let size = [0, 1, 2].map(|k| (hi[k] - lo[k]) as usize);
    let mut filled = vec![0u64; (size[0] * size[1] * size[2]).div_ceil(64)];
    let index = |c: [i32; 3]| -> Option<usize> {
        let d = [0, 1, 2].map(|k| c[k] - lo[k]);
        (0..3).all(|k| d[k] >= 0 && (d[k] as usize) < size[k]).then(|| d[0] as usize + size[0] * (d[1] as usize + size[1] * d[2] as usize))
    };
    for (b, _) in bricks.iter().filter(|(b, _)| whole(b)) {
        for z in b.min[2]..b.min[2] + b.ext[2] {
            for y in b.min[1]..b.min[1] + b.ext[1] {
                for x in b.min[0]..b.min[0] + b.ext[0] {
                    let i = index([x, y, z]).unwrap();
                    filled[i / 64] |= 1 << (i % 64);
                }
            }
        }
    }
    let is_filled = |c: [i32; 3]| index(c).is_some_and(|i| filled[i / 64] >> (i % 64) & 1 == 1);
    bricks.iter().map(|(b, _)| {
        let mut bits = 0u8;
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for side in 0..2 {
                let across = if side == 0 { b.min[axis] - 1 } else { b.min[axis] + b.ext[axis] };
                let covered = (b.min[u]..b.min[u] + b.ext[u]).all(|i| (b.min[v]..b.min[v] + b.ext[v]).all(|j| {
                    let mut c = [0; 3];
                    (c[axis], c[u], c[v]) = (across, i, j);
                    is_filled(c)
                }));
                if !covered {
                    bits |= 1 << (2 * axis + side);
                }
            }
        }
        bits
    }).collect()
}

/// The bricks as the card is given them, in the editor's tiles, a look's
/// bricks of a tile together, and the draws; and the same with every face
/// shown, for the mode that draws them all. A brick with no face showing
/// is left out of the first, as branch A leaves it out of its buffers.
fn batches(solid: &[(CellBrick, [u8; 3])], faces: &[u8]) -> (Vec<Brick>, Vec<Batch>, Vec<Brick>) {
    use std::collections::{BTreeMap, HashMap};
    let mut tiles = brickloft_editor::tiles::Tiles::default();
    let changed = tiles.take(solid.iter().map(|(b, c)| (*b, *c, [false; 3])));
    // (Tiles hands back each tile's bricks and not their places in `solid`: found again by what they are, to read their bits)
    let mut place_of: HashMap<([i32; 3], [i32; 3], u8, [u8; 3]), Vec<usize>> = HashMap::new();
    for (i, (b, c)) in solid.iter().enumerate() {
        place_of.entry((b.min, b.ext, b.mask, *c)).or_default().push(i);
    }
    let mut by_look: BTreeMap<(u16, [i32; 2]), (Vec<Brick>, Vec<Brick>)> = BTreeMap::new();
    for key in &changed.now {
        for (b, c, _) in tiles.of(key) {
            let i = place_of.get_mut(&(b.min, b.ext, b.mask, *c)).and_then(|v| v.pop()).expect("a brick of the tile");
            let ([r, g, blue], ext) = (*c, b.ext.map(|e| e as f32));
            brickloft_core::special::each_drawn(b, |look, lo, part| {
                // a part's side on its brick's side takes the brick's bit; any other side of the part is drawn
                let mut bits = 0u32;
                for k in 0..3 {
                    let low = lo[k] <= 0.0 && faces[i] >> (2 * k) & 1 == 0;
                    let high = lo[k] + part[k] >= 1.0 && faces[i] >> (2 * k + 1) & 1 == 0;
                    bits |= (!low as u32) << (2 * k) | (!high as u32) << (2 * k + 1);
                }
                let brick = Brick { at: [0, 1, 2].map(|k| b.min[k] as f32 + lo[k] * ext[k]), colour: u32::from_le_bytes([r, g, blue, 255]), size: [0, 1, 2].map(|k| part[k] * ext[k]), faces: bits };
                let (some, all) = by_look.entry((look, *key)).or_default();
                if bits != 0 {
                    some.push(brick);
                }
                all.push(Brick { faces: 63, ..brick });
            });
        }
    }
    let (mut bricks, mut all, mut batches) = (Vec::new(), Vec::new(), Vec::new());
    for ((look, _), (some, every)) in by_look {
        let mut aabb = AxisAlignedBoundingBox::EMPTY;
        let corners: Vec<Vec3> = every.iter().flat_map(|b| [vec3(b.at[0], b.at[1], b.at[2]), vec3(b.at[0] + b.size[0], b.at[1] + b.size[1], b.at[2] + b.size[2])]).collect();
        aabb.expand(&corners);
        batches.push(Batch { look, first: bricks.len() as u32, count: some.len() as u32, all_first: all.len() as u32, all_count: every.len() as u32, aabb });
        bricks.extend(some);
        all.extend(every);
    }
    (bricks, batches, all)
}

/// The cameras of each phase of step 0's script, a frame each: still,
/// flying round, low over a lawn, inside a tree.
fn phases(scene: &str, lo: Vec3, hi: Vec3, width: u32, height: u32) -> Vec<(String, Vec<Camera>)> {
    let viewport = Viewport::new_at_origo(width, height);
    let camera = |at: Vec3, look: Vec3| Camera::new_perspective(viewport, at, look, vec3(0.0, 0.0, 1.0), degrees(45.0), 0.5, 4000.0);
    let c = (lo + hi) * 0.5;
    let r = (hi - lo).magnitude() * 0.5;
    let whole = c + vec3(1.1 * r, -1.5 * r, 0.9 * r);
    let mut phases = vec![("still".to_string(), vec![camera(whole, c); 300])];
    // eight legs of a second round the middle, from where the whole is seen
    let mut fly = Vec::new();
    let mut from = whole;
    for i in 1..=8 {
        let a = -std::f32::consts::FRAC_PI_2 + 0.35 + std::f32::consts::TAU * i as f32 / 8.0;
        let to = c + vec3(1.9 * r * a.cos(), 1.9 * r * a.sin(), 0.9 * r);
        for f in 0..60 {
            fly.push(camera(from + (to - from) * (f as f32 / 60.0), c));
        }
        from = to;
    }
    phases.push(("fly".into(), fly));
    if scene.starts_with("blades") || scene.starts_with("lawn") {
        // four legs of two seconds low over the lawn, corner to corner and back
        let z = hi.z + 40.0;
        let pts = [(lo.x * 0.8, lo.y * 0.8), (hi.x * 0.8, hi.y * 0.8), (hi.x * 0.8, lo.y * 0.8), (lo.x * 0.8, hi.y * 0.8), (lo.x * 0.8, lo.y * 0.8)];
        let mut skim = Vec::new();
        for i in 1..=4 {
            let ((x0, y0), (x1, y1)) = (pts[i], pts[(i + 1) % pts.len()]);
            let (px, py) = pts[i - 1];
            for f in 0..120 {
                let t = f as f32 / 120.0;
                let at = vec3(px + (x0 - px) * t, py + (y0 - py) * t, z);
                skim.push(camera(at, vec3(x0 + (x1 - x0) * 0.3, y0 + (y1 - y0) * 0.3, hi.z - 20.0)));
            }
        }
        phases.push(("skim".into(), skim));
    } else {
        phases.push(("close".into(), vec![camera(c + vec3(0.3 * r, -0.6 * r, 0.0), c); 240]));
    }
    phases
}

/// The Vulkan device: the card that draws, found and opened once.
struct Gpu {
    _entry: ash::Entry,
    instance: ash::Instance,
    physical: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    family: u32,
    mesh: Option<ash::ext::mesh_shader::Device>,
    name: String,
    api: u32,
    /// nanoseconds a timestamp tick
    tick_ns: f64,
}

impl Gpu {
    fn new() -> Gpu {
        unsafe {
            let entry = ash::Entry::load().expect("no Vulkan loader (vulkan-1.dll) on this computer");
            let app = vk::ApplicationInfo::default().application_name(c"brickloft vulkan spike").api_version(vk::API_VERSION_1_3);
            let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).expect("no Vulkan instance");
            // the discrete card, if there is one
            let physical = instance.enumerate_physical_devices().unwrap().into_iter().max_by_key(|&p| (instance.get_physical_device_properties(p).device_type == vk::PhysicalDeviceType::DISCRETE_GPU) as u8).expect("no Vulkan device");
            let properties = instance.get_physical_device_properties(physical);
            assert!(properties.api_version >= vk::API_VERSION_1_3, "the card offers Vulkan 1.3 at least");
            let name = properties.device_name_as_c_str().unwrap().to_string_lossy().into_owned();
            let has_mesh_extension = instance.enumerate_device_extension_properties(physical).unwrap().iter().any(|e| e.extension_name_as_c_str() == Ok(ash::ext::mesh_shader::NAME));
            let mut mesh_features = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
            if has_mesh_extension {
                let mut asked = vk::PhysicalDeviceFeatures2::default().push_next(&mut mesh_features);
                instance.get_physical_device_features2(physical, &mut asked);
            }
            let has_mesh = has_mesh_extension && mesh_features.mesh_shader == vk::TRUE;
            let family = instance.get_physical_device_queue_family_properties(physical).iter().position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS)).expect("a queue that draws") as u32;
            let priorities = [1.0];
            let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&priorities)];
            let mut v13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true).synchronization2(true).maintenance4(true);
            let mut mesh = vk::PhysicalDeviceMeshShaderFeaturesEXT::default().mesh_shader(true);
            let core = vk::PhysicalDeviceFeatures::default().pipeline_statistics_query(true);
            let mut features = vk::PhysicalDeviceFeatures2::default().features(core).push_next(&mut v13);
            if has_mesh {
                features = features.push_next(&mut mesh);
            }
            let extensions = if has_mesh { vec![ash::ext::mesh_shader::NAME.as_ptr()] } else { vec![] };
            let device = instance.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queues).enabled_extension_names(&extensions).push_next(&mut features), None).expect("no Vulkan device opened");
            let queue = device.get_device_queue(family, 0);
            let mesh = has_mesh.then(|| ash::ext::mesh_shader::Device::new(&instance, &device));
            Gpu { _entry: entry, instance, physical, device, queue, family, mesh, name, api: properties.api_version, tick_ns: properties.limits.timestamp_period as f64 }
        }
    }

    /// A memory type of those `bits` allows with all of `want`.
    fn memory(&self, bits: u32, want: vk::MemoryPropertyFlags) -> Option<u32> {
        let types = unsafe { self.instance.get_physical_device_memory_properties(self.physical) };
        (0..types.memory_type_count).find(|&i| bits >> i & 1 == 1 && types.memory_types[i as usize].property_flags.contains(want))
    }

    /// A buffer the processor writes and the card reads where it stands:
    /// in the card's own memory if the card shows it all to the processor
    /// (resizable BAR), else in the processor's.
    fn mapped_buffer(&self, size: usize, usage: vk::BufferUsageFlags) -> (vk::Buffer, vk::DeviceMemory, *mut u8) {
        unsafe {
            let buffer = self.device.create_buffer(&vk::BufferCreateInfo::default().size(size.max(16) as u64).usage(usage), None).unwrap();
            let needs = self.device.get_buffer_memory_requirements(buffer);
            let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let kind = self.memory(needs.memory_type_bits, host | vk::MemoryPropertyFlags::DEVICE_LOCAL).filter(|_| size < 1 << 30).or_else(|| self.memory(needs.memory_type_bits, host)).unwrap();
            let memory = self.device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(needs.size).memory_type_index(kind), None).unwrap();
            self.device.bind_buffer_memory(buffer, memory, 0).unwrap();
            let at = self.device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).unwrap() as *mut u8;
            (buffer, memory, at)
        }
    }

    fn image(&self, format: vk::Format, usage: vk::ImageUsageFlags, aspect: vk::ImageAspectFlags, width: u32, height: u32) -> (vk::Image, vk::ImageView) {
        unsafe {
            let image = self.device.create_image(&vk::ImageCreateInfo::default().image_type(vk::ImageType::TYPE_2D).format(format).extent(vk::Extent3D { width, height, depth: 1 }).mip_levels(1).array_layers(1).samples(vk::SampleCountFlags::TYPE_1).usage(usage), None).unwrap();
            let needs = self.device.get_image_memory_requirements(image);
            let memory = self.device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(needs.size).memory_type_index(self.memory(needs.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL).unwrap()), None).unwrap();
            self.device.bind_image_memory(image, memory, 0).unwrap();
            let view = self.device.create_image_view(&vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(format).subresource_range(range(aspect)), None).unwrap();
            (image, view)
        }
    }

    fn shader(&self, spv: &[u8]) -> vk::ShaderModule {
        let words = ash::util::read_spv(&mut std::io::Cursor::new(spv)).unwrap();
        unsafe { self.device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None).unwrap() }
    }
}

fn range(aspect: vk::ImageAspectFlags) -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange { aspect_mask: aspect, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 }
}

const COLOUR: vk::Format = vk::Format::R8G8B8A8_UNORM;
const DEPTH: vk::Format = vk::Format::D32_SFLOAT;

/// The spike's drawing: the bricks in two buffers (with the bits, and with
/// every face), the looks' meshes, the two pipelines, the image drawn in.
struct Spike {
    width: u32,
    height: u32,
    colour: (vk::Image, vk::ImageView),
    depth: (vk::Image, vk::ImageView),
    layout: vk::PipelineLayout,
    stages: vk::ShaderStageFlags,
    sets: [vk::DescriptorSet; 2],
    look_pipeline: vk::Pipeline,
    box_pipeline: Option<vk::Pipeline>,
    look_mesh_pipeline: Option<vk::Pipeline>,
    /// for each corner-mask look look.mesh draws: where its faces begin, how many, and bricks a workgroup
    by_faces: std::collections::HashMap<u16, (u32, u32, u32)>,
    /// each look's corners, and where in `vertices` they are
    vertices: vk::Buffer,
    /// the indexed cube's triangles, and where its corners begin in `vertices`
    indices: vk::Buffer,
    cube_first: i32,
    looks: std::collections::HashMap<u16, (u32, u32)>,
    _pool: vk::CommandPool,
    commands: vk::CommandBuffer,
    fence: vk::Fence,
    timestamps: vk::QueryPool,
    statistics: vk::QueryPool,
    readback: (vk::Buffer, *mut u8),
    fill_ms: f64,
    /// draw the whole boxes alone (`--only-boxes`), to time them apart from the other looks
    only_boxes: bool,
}

impl Spike {
    fn new(gpu: &Gpu, width: u32, height: u32, bricks: &[Brick], all: &[Brick]) -> Spike {
        let d = &gpu.device;
        unsafe {
            let colour = gpu.image(COLOUR, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC, vk::ImageAspectFlags::COLOR, width, height);
            let depth = gpu.image(DEPTH, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT, vk::ImageAspectFlags::DEPTH, width, height);
            // the bricks: written into memory the card reads, with no copy after
            let as_bytes = |b: &[Brick]| std::slice::from_raw_parts(b.as_ptr() as *const u8, std::mem::size_of_val(b));
            let at = Instant::now();
            let mut buffers = Vec::new();
            for list in [bricks, all] {
                let (buffer, _, mapped) = gpu.mapped_buffer(std::mem::size_of_val(list), vk::BufferUsageFlags::STORAGE_BUFFER);
                std::ptr::copy_nonoverlapping(as_bytes(list).as_ptr(), mapped, std::mem::size_of_val(list));
                buffers.push((buffer, std::mem::size_of_val(list)));
            }
            let fill_ms = at.elapsed().as_secs_f64() * 1e3 / 2.0;
            // every look's mesh, with the side of the box each triangle lies in
            let mut corners: Vec<f32> = Vec::new();
            let mut looks = std::collections::HashMap::new();
            let mut wanted: Vec<u16> = brickloft_core::special::looks();
            wanted.sort_unstable();
            for look in wanted {
                let mesh = brickloft_editor::mesh::look_mesh(look);
                let first = (corners.len() / 6) as u32;
                for (triangle, rims) in mesh.positions.chunks_exact(3).zip(mesh.rim.chunks_exact(3)) {
                    let side = (0..3).find_map(|k| {
                        if triangle.iter().all(|p| p[k].abs() < 1e-5) { Some(2 * k) } else if triangle.iter().all(|p| (p[k] - 1.0).abs() < 1e-5) { Some(2 * k + 1) } else { None }
                    }).unwrap_or(6);
                    for (p, rim) in triangle.iter().zip(rims) {
                        corners.extend([p[0], p[1], p[2], 0.5 * rim, 0.5, side as f32]);
                    }
                }
                looks.insert(look, (first, (mesh.positions.len()) as u32));
            }
            // the indexed cube: four corners a side, each with where on its side it is, and two triangles a side wound outward
            let cube_first = (corners.len() / 6) as i32;
            let mut cube_indices: Vec<u32> = Vec::new();
            for axis in 0..3 {
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                for side in 0..2 {
                    let base = (corners.len() / 6 - cube_first as usize) as u32;
                    for (a, b) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                        let mut p = [0.0f32; 3];
                        (p[axis], p[u], p[v]) = (side as f32, a, b);
                        corners.extend([p[0], p[1], p[2], a, b, (2 * axis + side) as f32]);
                    }
                    // (u, v, axis is right-handed, so u then v turns about +axis: counter-clockwise seen from the high side)
                    let order = if side == 1 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                    cube_indices.extend(order.map(|i| base + i));
                }
            }
            // every corner-mask look but the whole box as its faces, for look.mesh: a face is the triangles from one middle with one normal (see `mesh::shape_mesh`)
            let (mut faces, mut face_corners): (Vec<Face>, Vec<[f32; 4]>) = (Vec::new(), Vec::new());
            let mut by_faces = std::collections::HashMap::new();
            for look in 0..CUBE as u16 {
                let mesh = brickloft_editor::mesh::look_mesh(look);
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
                    faces.last_mut().unwrap().count += 1;
                    (corners_in_look, triangles_in_look) = (corners_in_look + 1, triangles_in_look + 1);
                }
                for face in &mut faces[look_face as usize..] {
                    let corners = &face_corners[face.first_corner as usize..(face.first_corner + face.count) as usize];
                    face.side = (0..3).find_map(|k| {
                        if corners.iter().all(|p| p[k].abs() < 1e-5) { Some(2 * k as u32) } else if corners.iter().all(|p| (p[k] - 1.0).abs() < 1e-5) { Some(2 * k as u32 + 1) } else { None }
                    }).unwrap_or(6);
                }
                let face_count = faces.len() as u32 - look_face;
                let per_group = (32 / face_count.max(1)).min(128 / corners_in_look.max(1)).min(96 / triangles_in_look.max(1));
                if face_count > 0 && per_group > 0 {
                    by_faces.insert(look, (look_face, face_count, per_group));
                }
            }
            let (face_buffer, _, mapped) = gpu.mapped_buffer(std::mem::size_of_val(&faces[..]), vk::BufferUsageFlags::STORAGE_BUFFER);
            std::ptr::copy_nonoverlapping(faces.as_ptr() as *const u8, mapped, std::mem::size_of_val(&faces[..]));
            let (corner_buffer, _, mapped) = gpu.mapped_buffer(std::mem::size_of_val(&face_corners[..]), vk::BufferUsageFlags::STORAGE_BUFFER);
            std::ptr::copy_nonoverlapping(face_corners.as_ptr() as *const u8, mapped, std::mem::size_of_val(&face_corners[..]));
            let (indices, _, mapped) = gpu.mapped_buffer(cube_indices.len() * 4, vk::BufferUsageFlags::INDEX_BUFFER);
            std::ptr::copy_nonoverlapping(cube_indices.as_ptr() as *const u8, mapped, cube_indices.len() * 4);
            let (vertices, _, mapped) = gpu.mapped_buffer(corners.len() * 4, vk::BufferUsageFlags::VERTEX_BUFFER);
            std::ptr::copy_nonoverlapping(corners.as_ptr() as *const u8, mapped, corners.len() * 4);

            let stages = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT | if gpu.mesh.is_some() { vk::ShaderStageFlags::MESH_EXT } else { vk::ShaderStageFlags::empty() };
            let binding = [0, 1, 2].map(|n| vk::DescriptorSetLayoutBinding::default().binding(n).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(1).stage_flags(stages));
            let set_layout = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&binding), None).unwrap();
            let push = [vk::PushConstantRange { stage_flags: stages, offset: 0, size: std::mem::size_of::<Push>() as u32 }];
            let layout = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[set_layout]).push_constant_ranges(&push), None).unwrap();
            let sizes = [vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: 6 }];
            let descriptor_pool = d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(2).pool_sizes(&sizes), None).unwrap();
            let sets = d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(descriptor_pool).set_layouts(&[set_layout, set_layout])).unwrap();
            for (set, (buffer, size)) in sets.iter().zip(&buffers) {
                let info = [vk::DescriptorBufferInfo { buffer: *buffer, offset: 0, range: (*size).max(16) as u64 }];
                d.update_descriptor_sets(&[vk::WriteDescriptorSet::default().dst_set(*set).dst_binding(0).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&info)], &[]);
                for (n, buffer) in [(1, face_buffer), (2, corner_buffer)] {
                    let info = [vk::DescriptorBufferInfo { buffer, offset: 0, range: vk::WHOLE_SIZE }];
                    d.update_descriptor_sets(&[vk::WriteDescriptorSet::default().dst_set(*set).dst_binding(n).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&info)], &[]);
                }
            }

            let frag = gpu.shader(FRAG);
            let look_pipeline = pipeline(gpu, layout, &[(vk::ShaderStageFlags::VERTEX, gpu.shader(LOOK_VERT)), (vk::ShaderStageFlags::FRAGMENT, frag)], true);
            let box_pipeline = gpu.mesh.as_ref().map(|_| pipeline(gpu, layout, &[(vk::ShaderStageFlags::MESH_EXT, gpu.shader(BOX_MESH)), (vk::ShaderStageFlags::FRAGMENT, frag)], false));
            let look_mesh_pipeline = gpu.mesh.as_ref().map(|_| pipeline(gpu, layout, &[(vk::ShaderStageFlags::MESH_EXT, gpu.shader(LOOK_MESH)), (vk::ShaderStageFlags::FRAGMENT, frag)], false));

            let pool = d.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(gpu.family).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER), None).unwrap();
            let commands = d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1)).unwrap()[0];
            let fence = d.create_fence(&vk::FenceCreateInfo::default(), None).unwrap();
            let timestamps = d.create_query_pool(&vk::QueryPoolCreateInfo::default().query_type(vk::QueryType::TIMESTAMP).query_count(2), None).unwrap();
            let statistics = d.create_query_pool(&vk::QueryPoolCreateInfo::default().query_type(vk::QueryType::PIPELINE_STATISTICS).query_count(1).pipeline_statistics(vk::QueryPipelineStatisticFlags::CLIPPING_PRIMITIVES), None).unwrap();
            let (readback, _, mapped) = gpu.mapped_buffer((width * height * 4) as usize, vk::BufferUsageFlags::TRANSFER_DST);
            Spike { width, height, colour, depth, layout, stages, sets: [sets[0], sets[1]], look_pipeline, box_pipeline, look_mesh_pipeline, by_faces, vertices, indices, cube_first, looks, _pool: pool, commands, fence, timestamps, statistics, readback: (readback, mapped), fill_ms, only_boxes: std::env::args().any(|a| a == "--only-boxes") }
        }
    }

    /// Draw one frame and wait for it: the card's time for it in ms, the
    /// triangles that reached the rasteriser, and the bricks in view.
    fn frame(&mut self, gpu: &Gpu, camera: &Camera, mode: Mode, batches: &[Batch], shot: bool) -> (f64, u64, u64) {
        let d = &gpu.device;
        let cb = self.commands;
        // three-d's projection is OpenGL's, depth from -1 to 1; Vulkan's is 0 to 1 (the viewport is flipped below for y)
        let to_vulkan = Mat4::new(1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.5, 1.0);
        let view_projection = to_vulkan * camera.projection() * camera.view();
        let frustum = Frustum::new(camera.projection() * camera.view());
        let eye = camera.position();
        let mut push = Push { view_projection: view_projection.into(), eye: [eye.x, eye.y, eye.z, 1.0], first: 0, count: 0, look_face: 0, face_count: 0, per_group: 0, pad: 0 };
        let mut in_view = 0u64;
        unsafe {
            d.reset_command_buffer(cb, vk::CommandBufferResetFlags::empty()).unwrap();
            d.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).unwrap();
            d.cmd_reset_query_pool(cb, self.timestamps, 0, 2);
            d.cmd_reset_query_pool(cb, self.statistics, 0, 1);
            let barriers = [
                vk::ImageMemoryBarrier2::default().image(self.colour.0).subresource_range(range(vk::ImageAspectFlags::COLOR)).old_layout(vk::ImageLayout::UNDEFINED).new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS).dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT).dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE),
                vk::ImageMemoryBarrier2::default().image(self.depth.0).subresource_range(range(vk::ImageAspectFlags::DEPTH)).old_layout(vk::ImageLayout::UNDEFINED).new_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS).dst_stage_mask(vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS).dst_access_mask(vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE),
            ];
            d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&barriers));
            d.cmd_write_timestamp2(cb, vk::PipelineStageFlags2::TOP_OF_PIPE, self.timestamps, 0);
            d.cmd_begin_query(cb, self.statistics, 0, vk::QueryControlFlags::empty());
            let colour = [vk::RenderingAttachmentInfo::default().image_view(self.colour.1).image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::CLEAR).store_op(vk::AttachmentStoreOp::STORE).clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: [0.17, 0.19, 0.23, 1.0] } })];
            let depth = vk::RenderingAttachmentInfo::default().image_view(self.depth.1).image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::CLEAR).store_op(vk::AttachmentStoreOp::DONT_CARE).clear_value(vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 } });
            let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: self.width, height: self.height } };
            d.cmd_begin_rendering(cb, &vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&colour).depth_attachment(&depth));
            // (a viewport of negative height turns y as OpenGL has it, so the meshes' winding and three-d's camera hold as they are)
            d.cmd_set_viewport(cb, 0, &[vk::Viewport { x: 0.0, y: self.height as f32, width: self.width as f32, height: -(self.height as f32), min_depth: 0.0, max_depth: 1.0 }]);
            d.cmd_set_scissor(cb, 0, &[area]);
            let set = if mode == Mode::All { self.sets[1] } else { self.sets[0] };
            d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, self.layout, 0, &[set], &[]);
            d.cmd_bind_vertex_buffers(cb, 0, &[self.vertices], &[0]);
            // the boxes first if a mesh shader draws them, then the other masks if one draws them, then every look through its mesh
            let kind = |batch: &Batch| match mode {
                Mode::Mesh | Mode::MeshAll if batch.look == CUBE as u16 => 0,
                Mode::MeshAll if self.by_faces.contains_key(&batch.look) => 1,
                _ => 2,
            };
            for pass in 0..3 {
                let mut bound = false;
                for batch in batches {
                    if kind(batch) != pass || !frustum.contains(batch.aabb) || (self.only_boxes && batch.look != CUBE as u16) {
                        continue;
                    }
                    let (first, count) = if mode == Mode::All { (batch.all_first, batch.all_count) } else { (batch.first, batch.count) };
                    if count == 0 {
                        continue;
                    }
                    in_view += count as u64;
                    if !bound {
                        d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, [self.box_pipeline, self.look_mesh_pipeline, Some(self.look_pipeline)][pass].unwrap());
                        bound = true;
                    }
                    (push.first, push.count) = (first, count);
                    if pass == 1 {
                        (push.look_face, push.face_count, push.per_group) = self.by_faces[&batch.look];
                    }
                    let bytes = std::slice::from_raw_parts(&push as *const Push as *const u8, std::mem::size_of::<Push>());
                    d.cmd_push_constants(cb, self.layout, self.stages, 0, bytes);
                    if pass == 0 {
                        gpu.mesh.as_ref().unwrap().cmd_draw_mesh_tasks(cb, count.div_ceil(EACH), 1, 1);
                    } else if pass == 1 {
                        gpu.mesh.as_ref().unwrap().cmd_draw_mesh_tasks(cb, count.div_ceil(push.per_group), 1, 1);
                    } else if mode == Mode::Indexed && batch.look == CUBE as u16 {
                        d.cmd_bind_index_buffer(cb, self.indices, 0, vk::IndexType::UINT32);
                        d.cmd_draw_indexed(cb, 36, count, 0, self.cube_first, first);
                    } else {
                        let (corner, corners) = self.looks[&batch.look];
                        d.cmd_draw(cb, corners, count, corner, first);
                    }
                }
            }
            d.cmd_end_rendering(cb);
            d.cmd_end_query(cb, self.statistics, 0);
            d.cmd_write_timestamp2(cb, vk::PipelineStageFlags2::BOTTOM_OF_PIPE, self.timestamps, 1);
            if shot {
                let to_copy = [vk::ImageMemoryBarrier2::default().image(self.colour.0).subresource_range(range(vk::ImageAspectFlags::COLOR)).old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL).new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL).src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT).src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE).dst_stage_mask(vk::PipelineStageFlags2::COPY).dst_access_mask(vk::AccessFlags2::TRANSFER_READ)];
                d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&to_copy));
                let region = vk::BufferImageCopy::default().image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 }).image_extent(vk::Extent3D { width: self.width, height: self.height, depth: 1 });
                d.cmd_copy_image_to_buffer(cb, self.colour.0, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, self.readback.0, &[region]);
            }
            d.end_command_buffer(cb).unwrap();
            d.queue_submit(gpu.queue, &[vk::SubmitInfo::default().command_buffers(&[cb])], self.fence).unwrap();
            d.wait_for_fences(&[self.fence], true, u64::MAX).unwrap();
            d.reset_fences(&[self.fence]).unwrap();
            let mut stamps = [0u64; 2];
            d.get_query_pool_results(self.timestamps, 0, &mut stamps, vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WAIT).unwrap();
            let mut triangles = [0u64; 1];
            d.get_query_pool_results(self.statistics, 0, &mut triangles, vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WAIT).unwrap();
            ((stamps[1].wrapping_sub(stamps[0])) as f64 * gpu.tick_ns / 1e6, triangles[0], in_view)
        }
    }

    /// The last frame drawn with `shot`, as RGBA bytes.
    fn pixels(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.readback.1, (self.width * self.height * 4) as usize) }
    }

    /// The last frame drawn with `shot`, as a PNG.
    fn save(&self, _gpu: &Gpu, path: &str) {
        let pixels = unsafe { std::slice::from_raw_parts(self.readback.1, (self.width * self.height * 4) as usize) };
        let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap_or_else(|e| panic!("could not write {path}: {e}")));
        let mut encoder = png::Encoder::new(file, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(pixels).unwrap();
        println!("wrote {path}");
    }
}

/// A pipeline drawing into the colour and depth images: through a mesh
/// shader, or through a vertex shader from the looks' corners.
fn pipeline(gpu: &Gpu, layout: vk::PipelineLayout, shaders: &[(vk::ShaderStageFlags, vk::ShaderModule)], vertex: bool) -> vk::Pipeline {
    let stages: Vec<vk::PipelineShaderStageCreateInfo> = shaders.iter().map(|(stage, module)| vk::PipelineShaderStageCreateInfo::default().stage(*stage).module(*module).name(c"main")).collect();
    let bindings = [vk::VertexInputBindingDescription { binding: 0, stride: 24, input_rate: vk::VertexInputRate::VERTEX }];
    let attributes = [
        vk::VertexInputAttributeDescription { location: 0, binding: 0, format: vk::Format::R32G32B32_SFLOAT, offset: 0 },
        vk::VertexInputAttributeDescription { location: 1, binding: 0, format: vk::Format::R32G32_SFLOAT, offset: 12 },
        vk::VertexInputAttributeDescription { location: 2, binding: 0, format: vk::Format::R32_SFLOAT, offset: 20 },
    ];
    let vertex_input = vk::PipelineVertexInputStateCreateInfo::default().vertex_binding_descriptions(&bindings).vertex_attribute_descriptions(&attributes);
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
    // (the vertex path culls back faces, as the editor's material does; the mesh shader emits none)
    let raster = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).cull_mode(if vertex { vk::CullModeFlags::BACK } else { vk::CullModeFlags::NONE }).front_face(vk::FrontFace::COUNTER_CLOCKWISE).line_width(1.0);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let depth = vk::PipelineDepthStencilStateCreateInfo::default().depth_test_enable(true).depth_write_enable(true).depth_compare_op(vk::CompareOp::LESS);
    let blend_attachments = [vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA)];
    let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attachments);
    let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);
    let formats = [COLOUR];
    let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats).depth_attachment_format(DEPTH);
    let mut info = vk::GraphicsPipelineCreateInfo::default().stages(&stages).viewport_state(&viewport).rasterization_state(&raster).multisample_state(&multisample).depth_stencil_state(&depth).color_blend_state(&blend).dynamic_state(&dynamic).layout(layout).push_next(&mut rendering);
    if vertex {
        info = info.vertex_input_state(&vertex_input).input_assembly_state(&assembly);
    }
    unsafe { gpu.device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None).map_err(|(_, e)| e).unwrap()[0] }
}
