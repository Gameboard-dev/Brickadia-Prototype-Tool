//! The OpenGL renderer: the drawing the frame loop did itself before the
//! Vulkan renderer (docs/plan/rendering.md, branch B), moved behind
//! [`Renderer`] unchanged. It draws with three-d: the solid bricks
//! through `bricks::Bricks` with `material::BrickMaterial`, the bricks
//! seen through as three-d's instanced meshes, three-d's lights and shadow
//! map, and the panel with `egui_glow`, as three-d's `GUI` paints it. It is
//! the only renderer in a browser (WebGL 2), and the one a desktop falls
//! back to where Vulkan cannot be had.

use super::{panel::Painted, Among, Counts, Egui, Hit, Layer, Renderer, Scene, Seen, LAYERS};
use crate::tiles::{Drawn, Key};
use crate::{bricks, material, mesh};
use std::collections::HashMap;
use three_d::*;

/// A picture off the screen that a hidden editor draws each frame in, in
/// place of its window, with the depth buffer the drawing needs: a colour
/// texture and a depth texture of one size, made once.
///
/// A window that is never shown has a surface of its own, but what is
/// drawn there cannot be relied on to stay: OpenGL leaves the pixels of a
/// window that are not on the screen undefined ("pixel ownership"), and
/// some drivers do not keep them, so a screenshot read back from it could
/// be blank. A texture's pixels are the program's own on every driver.
/// https://registry.khronos.org/OpenGL/specs/gl/glspec33.core.pdf (4.1.1, Pixel Ownership Test)
///
/// It is not multisampled, as the window's surface is, so the edges of
/// bricks in a hidden editor's pictures are not smoothed. Smoothing would
/// take a multisampled target, which three-d draws in only through
/// `write`, where everything drawn through the target it is given would
/// have to be drawn another way.
struct Canvas {
    color: Texture2D,
    depth: DepthTexture2D,
}

// (a browser page has no hidden editor)
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl Canvas {
    fn new(context: &Context, size: Viewport) -> Canvas {
        // (read back pixel for pixel, never sampled: no filtering and no mipmaps)
        let color = Texture2D::new_empty::<[u8; 4]>(context, size.width, size.height, Interpolation::Nearest, Interpolation::Nearest, None, Wrapping::ClampToEdge, Wrapping::ClampToEdge);
        let depth = DepthTexture2D::new::<f32>(context, size.width, size.height, Wrapping::ClampToEdge, Wrapping::ClampToEdge);
        Canvas { color, depth }
    }

    /// Where a frame is drawn, as the screen is for a window. Made for each
    /// frame, since it borrows the textures; a framebuffer is a name and two
    /// attachments, which costs nothing beside a frame's drawing.
    fn target(&self) -> RenderTarget<'_> {
        RenderTarget::new(self.color.as_color_target(None), self.depth.as_depth_target())
    }
}

/// OpenGL's timer queries as the card's clock (see `timing`): a ticket is
/// a query's place in `queries`, kept and used again once read.
/// https://registry.khronos.org/OpenGL/extensions/ARB/ARB_timer_query.txt
struct Clock {
    context: Context,
    queries: Vec<three_d::context::Query>,
    free: Vec<u32>,
}

impl crate::timing::CardClock for Clock {
    fn start(&mut self) -> Option<u32> {
        let ticket = match self.free.pop() {
            Some(ticket) => ticket,
            None => {
                let query = unsafe { self.context.create_query() }.ok()?;
                self.queries.push(query);
                self.queries.len() as u32 - 1
            }
        };
        unsafe { self.context.begin_query(three_d::context::TIME_ELAPSED, self.queries[ticket as usize]) };
        Some(ticket)
    }

    /// (with `glFlush`: see `Timing::card_end`)
    fn stop(&mut self) {
        unsafe {
            self.context.end_query(three_d::context::TIME_ELAPSED);
            self.context.flush();
        }
    }

    fn ready(&mut self, ticket: u32) -> bool {
        unsafe { self.context.get_query_parameter_u32(self.queries[ticket as usize], three_d::context::QUERY_RESULT_AVAILABLE) != 0 }
    }

    fn read(&mut self, ticket: u32) -> f64 {
        self.free.push(ticket);
        // (waits, if it has not come)
        (unsafe { self.context.get_query_parameter_u64(self.queries[ticket as usize], three_d::context::QUERY_RESULT) }) as f64 / 1e6
    }
}

/// What a brick of a look with studded faces carries to three-d's shader
/// so that each of its faces has a stud for every stud across it, `k`
/// being the world axis those faces look along (`mesh::stud_axis`) and
/// `at` the matrix of the box it is drawn as: the texture transform that
/// multiplies the place across by the box's studs along the axis after
/// `k`, and its studs along the next axis as a colour's alpha, out of 255
/// (see `mesh::ShapeMesh::packed`). The box's size along each axis is the
/// length of its matrix's column, which a grid turned at an angle does not
/// change. (At most 255 studs: a larger box is drawn in boxes that size,
/// see `brickloft_core::studded::MOST_STUDS`.)
fn studs_of(k: usize, at: Mat4) -> (Mat3, u8) {
    let studs = [at.x, at.y, at.z].map(|column| column.truncate().magnitude() / brickloft_core::studded::STUD as f32);
    let along = studs[(k + 1) % 3];
    (Mat3::new(1.0, 0.0, 0.0, 0.0, along, 0.0, 0.0, 0.0, 1.0), studs[(k + 2) % 3].round().clamp(0.0, 255.0) as u8)
}

/// A look's mesh for three-d, with the stud marks for the solid bricks'
/// material, or without them for the glass, water and ghosts, whose
/// colour's alpha is how clear they are and would be changed by an alpha
/// carrying a mark.
fn shape_marked(look: u16, marked: bool) -> CpuMesh {
    let shape = mesh::look_mesh(look);
    // The first texture coordinate carries how near the rim of its
    // face a vertex is. The second, and on a round brick the vertex
    // colour's alpha, carry its stud marks (see `mesh::ShapeMesh::packed`).
    // A look with no marks has 0 for the second and no vertex colours,
    // as before there were marks, so its mesh and its shader are as they
    // were. The vertex colour's red, green and blue are white: the
    // brick's colour is the instance's, multiplied by them.
    let (uvs, alpha) = shape.packed();
    CpuMesh {
        positions: Positions::F32(shape.positions.iter().map(|p| vec3(p[0], p[1], p[2])).collect()),
        normals: Some(shape.normals.iter().map(|n| vec3(n[0], n[1], n[2])).collect()),
        // (unmarked, the rim alone: a studded brick's mark rides in the first coordinate's tens)
        uvs: Some(uvs.iter().zip(&shape.rim).map(|([first, mark], rim)| if marked { vec2(*first, *mark) } else { vec2(*rim, 0.0) }).collect()),
        colors: alpha.filter(|_| marked).map(|alpha| alpha.into_iter().map(|a| Srgba::new(255, 255, 255, a)).collect()),
        ..Default::default()
    }
}

pub struct Gl {
    context: Context,
    /// a window's surface, shown at the end of each frame; none in a browser, where three-d's window shows it
    #[cfg(not(target_arch = "wasm32"))]
    surface: Option<WindowedContext>,
    /// what a hidden editor draws in, in place of its window
    canvas: Option<Canvas>,
    /// the size the last scene was drawn at
    viewport: Viewport,
    ambient: AmbientLight,
    sun: DirectionalLight,
    fill: DirectionalLight,
    /// every look a brick may have, and which is which place in a layer
    looks: Vec<u16>,
    place_of: HashMap<u16, usize>,
    /// the solid bricks, a set a form: the edited form's first, then the others'
    sets: Vec<Gm<bricks::Bricks, material::BrickMaterial>>,
    /// the bricks seen through, a mesh a look in each layer, and the form each instance is of
    seen: Vec<Vec<Gm<InstancedMesh, ColorMaterial>>>,
    owners: Vec<Vec<Vec<usize>>>,
    carried: Option<(u16, Gm<InstancedMesh, material::BrickMaterial>)>,
    handles: Gm<InstancedMesh, ColorMaterial>,
    rings: Vec<Gm<Mesh, ColorMaterial>>,
    arrows: Vec<Gm<Mesh, ColorMaterial>>,
    ground: Gm<Mesh, PhysicalMaterial>,
    /// the panel's painter and the recording mark's, made when first drawn
    painters: [Option<egui_glow::Painter>; 2],
    clock: Clock,
}

impl Gl {
    /// The renderer of a desktop window, or of a hidden editor's canvas
    /// of `hidden` size: an OpenGL context on the window, with no
    /// multisampling if the system will not give a surface with it (as
    /// `three_d::Window::from_winit_window` does), and none hidden, whose
    /// surface is never drawn in.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn on_window(window: &winit::window::Window, hidden: Option<Viewport>) -> Result<Gl, String> {
        let settings = SurfaceSettings { multisamples: if hidden.is_some() { 0 } else { SurfaceSettings::default().multisamples }, ..SurfaceSettings::default() };
        let surface = WindowedContext::from_winit_window(window, settings).or_else(|_| WindowedContext::from_winit_window(window, SurfaceSettings { multisamples: 0, ..settings })).map_err(|e| e.to_string())?;
        let context: Context = (*surface).clone();
        let canvas = hidden.map(|size| Canvas::new(&context, size));
        let (width, height): (u32, u32) = window.inner_size().into();
        let mut gl = Gl::new(context, canvas, hidden.unwrap_or(Viewport::new_at_origo(width, height)));
        gl.surface = Some(surface);
        Ok(gl)
    }

    /// The renderer of a browser page's canvas (three-d's window shows each frame).
    #[cfg(target_arch = "wasm32")]
    pub fn in_browser(context: Context, viewport: Viewport) -> Gl {
        Gl::new(context, None, viewport)
    }

    fn new(context: Context, canvas: Option<Canvas>, viewport: Viewport) -> Gl {
        // A sun that casts shadows, a weak light from the other side so that
        // faces turned away from the sun still differ from one another, and a
        // little ambient light so that nothing is black.
        let ambient = AmbientLight::new(&context, 0.32, Srgba::WHITE);
        let sun = DirectionalLight::new(&context, 2.6, Srgba::new_opaque(255, 247, 235), vec3(-0.45, 0.6, -1.0));
        let fill = DirectionalLight::new(&context, 0.55, Srgba::new_opaque(200, 215, 255), vec3(0.7, -0.5, -0.35));
        // Every look a brick may have: the corner masks, and after them the
        // pole, round and octagonal bricks in each way they may lie and at
        // each level of detail (see `brickloft_core::special::look`). A mesh
        // with no bricks is not drawn (see `draw_scene`), so the looks no
        // form uses cost a few buffers made once.
        let looks = brickloft_core::special::looks();
        let place_of = looks.iter().enumerate().map(|(n, &look)| (look, n)).collect();
        // The bricks seen through (`state::seen_through`), a layer of
        // instanced meshes each (see `Layer`), drawn after everything solid:
        // tested against the depth of the solid bricks and leaving none of
        // their own, so what is under water shows and what stands in front
        // of it still hides it. They show the faces that look towards the
        // camera only. Both sides were drawn, so a pane of glass was four
        // faces deep through a glass box (the near pane's front and back,
        // the far pane's back and front), each laid over the last: the user
        // found glass nearly opaque and white (2026-11-18). A brick is
        // closed and wound outward (see `material::BrickMaterial::render_states`),
        // so one face of each brick is all the eye passes through on the way in.
        let seen = (0..LAYERS)
            .map(|_| {
                looks
                    .iter()
                    .map(|&look| {
                        let mut object = Gm::new(InstancedMesh::new(&context, &Instances::default(), &shape_marked(look, false)), ColorMaterial::new_transparent(&context, &CpuMaterial { albedo: Srgba::new(255, 255, 255, 255), ..Default::default() }));
                        object.material.render_states.cull = Cull::Back;
                        object
                    })
                    .collect()
            })
            .collect();
        let owners = (0..LAYERS).map(|_| vec![Vec::new(); looks.len()]).collect();
        let mut handles = Gm::new(InstancedMesh::new(&context, &Instances::default(), &CpuMesh::sphere(16)), ColorMaterial::new_opaque(&context, &CpuMaterial { albedo: Srgba::WHITE, ..Default::default() }));
        // drawn over the bricks whatever is in front: a sphere's centre dot would
        // otherwise be buried inside it, out of sight and out of reach
        handles.material.render_states.depth_test = DepthTest::Always;
        // The three rings that turn the grid of the form being edited, by any
        // angle: red about x, green about y, blue about z. One mesh, lying
        // about z, turned to face each axis. Drawn over the bricks, as the
        // arrows are, since they are no larger and start inside the form.
        let (ring_corners, ring_triangles) = mesh::ring_mesh(0.035);
        let ring = CpuMesh { positions: Positions::F32(ring_corners.iter().map(|c| vec3(c[0], c[1], c[2])).collect()), indices: Indices::U32(ring_triangles), ..Default::default() };
        let axis_colours = [Srgba::new_opaque(230, 60, 60), Srgba::new_opaque(70, 200, 80), Srgba::new_opaque(70, 120, 240)];
        let over = |mesh: &CpuMesh, albedo: Srgba| {
            let mut object = Gm::new(Mesh::new(&context, mesh), ColorMaterial::new_opaque(&context, &CpuMaterial { albedo, ..Default::default() }));
            object.material.render_states.depth_test = DepthTest::Always;
            object
        };
        let rings = axis_colours.into_iter().map(|albedo| over(&ring, albedo)).collect();
        // The three arrows that move the form being edited: red along x, green
        // along y, blue along z. Drawn over the bricks, like the dots, since
        // they start inside the form. They also show which way the axes run,
        // which a second set of arrows fixed at the origin once did.
        let arrow = CpuMesh::arrow(0.9, 0.45, 16);
        let arrows = axis_colours.into_iter().map(|albedo| over(&arrow, albedo)).collect();
        // the floor the build stands on, to catch its shadow
        let mut ground = Gm::new(Mesh::new(&context, &CpuMesh::square()), PhysicalMaterial::new_opaque(&context, &CpuMaterial { albedo: Srgba::new_opaque(92, 96, 104), roughness: 0.95, metallic: 0.0, ..Default::default() }));
        // Drawn from above only. From underneath the floor is not there at all,
        // so a camera lowered through it looks straight up into the form
        // instead of at the floor's underside.
        ground.material.render_states.cull = Cull::Back;
        let sets = vec![Gm::new(bricks::Bricks::new(&context), material::BrickMaterial::default())];
        let clock = Clock { context: context.clone(), queries: Vec::new(), free: Vec::new() };
        Gl {
            #[cfg(not(target_arch = "wasm32"))]
            surface: None,
            canvas,
            viewport,
            ambient,
            sun,
            fill,
            looks,
            place_of,
            sets,
            seen,
            owners,
            carried: None,
            handles,
            rings,
            arrows,
            ground,
            painters: [None, None],
            clock,
            context,
        }
    }

    /// Where a frame is drawn: the hidden editor's canvas, or the screen.
    fn target(&self) -> RenderTarget<'_> {
        match &self.canvas {
            Some(canvas) => canvas.target(),
            None => RenderTarget::screen(&self.context, self.viewport.width, self.viewport.height),
        }
    }
}

impl Renderer for Gl {
    fn resize(&mut self, width: u32, height: u32) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(surface) = &self.surface {
            surface.resize(winit::dpi::PhysicalSize::new(width, height));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (width, height);
    }

    fn sets(&mut self, others: usize) {
        self.sets.truncate(others + 1);
        while self.sets.len() < others + 1 {
            self.sets.push(Gm::new(bricks::Bricks::new(&self.context), material::BrickMaterial::default()));
        }
    }

    fn set_tile(&mut self, set: usize, key: Key, bricks: &[Drawn]) {
        self.sets[set].geometry.set_tile(key, bricks, &vec![crate::faces::ALL; bricks.len()]);
    }

    fn set_tile_shown(&mut self, set: usize, key: Key, bricks: &[Drawn], bits: &[u8]) {
        self.sets[set].geometry.set_tile(key, bricks, bits);
    }

    fn set_grid(&mut self, set: usize, at: Mat4) {
        self.sets[set].geometry.set_transformation(at);
        if set == 0 {
            for layer in Layer::ALL.into_iter().filter(|layer| layer.own()) {
                for object in &mut self.seen[layer as usize] {
                    object.geometry.set_transformation(at);
                }
            }
        }
    }

    fn set_seen(&mut self, layer: Layer, bricks: &[Seen]) {
        // (each brick is put with the others of its look in one pass over them all)
        let mut sorted: Vec<(Instances, Vec<Srgba>, Vec<usize>)> = (0..self.looks.len()).map(|_| (Instances::default(), Vec::new(), Vec::new())).collect();
        for brick in bricks {
            let Some(&n) = self.place_of.get(&brick.look) else { continue };
            let [r, g, b, a] = brick.colour;
            sorted[n].0.transformations.push(brick.at);
            sorted[n].1.push(Srgba::new(r, g, b, a));
            sorted[n].2.push(brick.form);
        }
        for ((object, (mut instances, colours, owner)), owned) in self.seen[layer as usize].iter_mut().zip(sorted).zip(&mut self.owners[layer as usize]) {
            // (a look with none before and none now is left alone)
            if !colours.is_empty() || object.geometry.instance_count() > 0 {
                instances.colors = Some(colours);
                object.geometry.set_instances(&instances);
            }
            *owned = owner;
        }
    }

    fn set_carried(&mut self, look: Option<u16>, shown: Option<(Mat4, [u8; 3])>) {
        // one mesh of its shape, made again only when another shape is carried
        if self.carried.as_ref().map(|m| m.0) != look {
            self.carried = look.map(|look| (look, Gm::new(InstancedMesh::new(&self.context, &Instances::default(), &shape_marked(look, true)), material::BrickMaterial::default())));
        }
        let Some((look, mesh)) = self.carried.as_mut() else { return };
        let instances = match (shown, mesh::look_stud_axis(*look)) {
            (None, _) => Instances::default(),
            (Some((at, [r, g, b])), None) => Instances { transformations: vec![at], colors: Some(vec![Srgba::new_opaque(r, g, b)]), ..Default::default() },
            (Some((at, [r, g, b])), Some(k)) => {
                let (studs, across) = studs_of(k, at);
                Instances { transformations: vec![at], texture_transformations: Some(vec![studs]), colors: Some(vec![Srgba::new(r, g, b, across)]) }
            }
        };
        mesh.geometry.set_instances(&instances);
    }

    fn set_handles(&mut self, handles: &[(Mat4, [u8; 3])]) {
        let instances = Instances { transformations: handles.iter().map(|h| h.0).collect(), colors: Some(handles.iter().map(|&(_, [r, g, b])| Srgba::new_opaque(r, g, b)).collect()), ..Default::default() };
        self.handles.geometry.set_instances(&instances);
    }

    fn set_floor(&mut self, at: Mat4) {
        self.ground.geometry = Mesh::new(&self.context, &crate::floor::mesh());
        self.ground.set_transformation(at);
    }

    fn cast_shadows(&mut self) -> Result<(), String> {
        let casters: Vec<&dyn Geometry> = self.sets.iter().filter(|set| set.geometry.count() > 0).map(|set| &set.geometry as &dyn Geometry).collect();
        self.sun.generate_shadow_map(2048, casters).map_err(|e| e.to_string())
    }

    fn pick(&mut self, camera: &Camera, pixel: PhysicalPoint, among: Among) -> Option<Hit> {
        match among {
            Among::Handles => pick(&self.context, camera, pixel, &self.handles, Cull::Back).ok().flatten().map(|hit| Hit::Handle(hit.instance_id as usize)),
            Among::Arrows => pick(&self.context, camera, pixel, self.arrows.iter().map(|a| &a.geometry), Cull::Back).ok().flatten().map(|hit| Hit::Axis(hit.geometry_id as usize)),
            Among::Rings => pick(&self.context, camera, pixel, self.rings.iter().map(|r| &r.geometry), Cull::None).ok().flatten().map(|hit| Hit::Axis(hit.geometry_id as usize)),
            Among::Bricks { ghosts } => {
                // the sets that have bricks, in the order they are given to `pick`: the solid ones, the others' and then the
                // edited form's, then the ghosts (a form that is taken away is taken hold of by its glass, whichever of it or
                // the bricks round its hole is nearer), then those seen through by their alpha; each with the form of its
                // bricks (a solid set's all its form's, a mesh's listed by instance)
                enum Owner<'a> {
                    Form(usize),
                    Each(&'a [usize]),
                }
                let solid = (1..self.sets.len()).chain([0]).filter(|n| self.sets[*n].geometry.count() > 0).map(|n| (&self.sets[n].geometry as &dyn Geometry, Owner::Form(n)));
                let layers = [Layer::Ghosts].into_iter().filter(|_| ghosts).chain([Layer::Clear, Layer::ClearOwn]);
                let seen = layers.flat_map(|layer| self.seen[layer as usize].iter().zip(&self.owners[layer as usize])).filter(|(mesh, _)| mesh.geometry.instance_count() > 0).map(|(mesh, owners)| (&mesh.geometry as &dyn Geometry, Owner::Each(owners)));
                let drawn: Vec<(&dyn Geometry, Owner)> = solid.chain(seen).collect();
                let hit = pick(&self.context, camera, pixel, drawn.iter().map(|(m, _)| *m), Cull::Back).ok().flatten()?;
                let form = match drawn.get(hit.geometry_id as usize)?.1 {
                    Owner::Form(form) => form,
                    Owner::Each(owners) => *owners.get(hit.instance_id as usize)?,
                };
                Some(Hit::Brick { form, at: hit.position })
            }
        }
    }

    fn draw_scene(&mut self, camera: &Camera, scene: &Scene) {
        self.viewport = camera.viewport();
        // (what a click's pick and the shadows drew is not the scene's, and is not counted with it)
        for set in &self.sets {
            set.geometry.take_drawn();
        }
        let lights: [&dyn Light; 3] = [&self.ambient, &self.sun, &self.fill];
        let screen = self.target();
        screen.clear(ClearState::color_and_depth(0.17, 0.19, 0.23, 1.0, 1.0));
        screen.render(camera, &self.ground, &lights);
        screen.render(camera, self.sets[1..].iter().filter(|set| set.geometry.count() > 0), &lights);
        if let Some((_, mesh)) = self.carried.as_ref().filter(|m| m.1.geometry.instance_count() > 0 && scene.carried) {
            screen.render(camera, mesh, &lights);
        }
        if self.sets[0].geometry.count() > 0 {
            screen.render(camera, &self.sets[0], &lights);
        }
        // (the water and the bricks seen through, then the ghosts, unlit)
        // (in two calls, as before: three-d orders the meshes seen through of one call among themselves, far to near)
        let (water, ghosts) = self.seen.split_at(Layer::Ghosts as usize);
        screen.render(camera, water.iter().flatten().filter(|m| m.geometry.instance_count() > 0), &[]);
        screen.render(camera, ghosts.iter().flatten().filter(|m| m.geometry.instance_count() > 0), &[]);
        drop(screen);
        if let Some(rings) = scene.rings {
            for (ring, at) in self.rings.iter_mut().zip(rings) {
                ring.set_transformation(at);
            }
            self.target().render(camera, &self.rings, &lights);
        }
        if let Some(arrows) = scene.arrows {
            for (arrow, at) in self.arrows.iter_mut().zip(arrows) {
                arrow.set_transformation(at);
            }
            self.target().render(camera, &self.arrows, &lights);
        }
        self.target().render(camera, &self.handles, &lights);
    }

    fn read_pixels(&mut self) -> Vec<[u8; 4]> {
        // https://docs.rs/three-d/latest/three_d/core/render_target/struct.RenderTarget.html#method.read_color
        self.target().read_color()
    }

    fn draw_egui(&mut self, which: Egui, painted: &Painted) {
        let context = self.context.clone();
        let painter = match &mut self.painters[which as usize] {
            Some(painter) => painter,
            empty => match egui_glow::Painter::new(std::ops::Deref::deref(&context).clone(), "", None, true) {
                Ok(painter) => empty.insert(painter),
                Err(e) => {
                    eprintln!("brickloft editor: could not make the panel's painter: {e}");
                    return;
                }
            },
        };
        let screen = match &self.canvas {
            Some(canvas) => canvas.target(),
            None => RenderTarget::screen(&context, self.viewport.width, self.viewport.height),
        };
        let drawn = screen.write(|| {
            painter.paint_and_update_textures(painted.size, painted.pixels_per_point, &painted.primitives, &painted.textures);
            // (as three-d's `GUI::render`: egui_glow leaves sRGB writing on, which three-d's own drawing does not expect)
            #[cfg(not(target_arch = "wasm32"))]
            unsafe {
                context.disable(three_d::context::FRAMEBUFFER_SRGB);
            }
            Ok::<(), std::convert::Infallible>(())
        });
        if let Err(e) = drawn {
            // the panel failing to draw should not take the view down with it
            eprintln!("brickloft editor: could not draw the panel: {e}");
        }
    }

    fn present(&mut self) {
        // (a hidden editor's frame is in its canvas, and is never shown; a frame that could not be shown is tried again with the next: the window may be between sizes)
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(surface), None) = (&self.surface, &self.canvas) {
            let _ = surface.swap_buffers();
        }
    }

    fn clock(&mut self) -> &mut dyn crate::timing::CardClock {
        &mut self.clock
    }

    fn counts(&mut self) -> Counts {
        let mut drawn = [0; 3];
        for set in &self.sets {
            let [instances, triangles, calls] = set.geometry.take_drawn();
            drawn = [drawn[0] + instances, drawn[1] + triangles, drawn[2] + calls];
        }
        let others = self.sets[1..].iter().map(|set| set.geometry.count() as u64).chain(self.seen[..Layer::Ghosts as usize].iter().flatten().map(|m| m.geometry.instance_count() as u64)).sum();
        Counts { own: self.sets[0].geometry.count() as u64, others, drawn }
    }
}

impl Drop for Gl {
    fn drop(&mut self) {
        for painter in self.painters.iter_mut().flatten() {
            painter.destroy();
        }
    }
}
