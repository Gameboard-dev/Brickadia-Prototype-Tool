//! The Brickloft editor: a view of a form and its bricks, handles to reshape it,
//! and a copy of the bricks to the clipboard for the game to paste.
//!
//! All geometry comes from `brickloft-core`; this crate draws it and edits the
//! spec. It builds as a desktop program and, as an optional extra, as a
//! page for a browser (see docs/web-page.md).

pub mod bricks;
#[cfg(not(target_arch = "wasm32"))]
pub mod brz;
pub mod camera;
#[cfg(not(target_arch = "wasm32"))]
pub mod crash;
pub mod faces;
pub mod floor;
#[cfg(not(target_arch = "wasm32"))]
pub mod gif;
pub mod icon;
pub mod import;
pub mod jobs;
pub mod launch;
pub mod material;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp;
pub mod mesh;
#[cfg(not(target_arch = "wasm32"))]
pub mod missing;
pub mod paint;
pub mod palette;
pub mod panel;
#[cfg(not(target_arch = "wasm32"))]
pub mod places;
pub mod render;
pub mod ruler;
pub mod send;
pub mod settings;
pub mod state;
pub mod store;
#[cfg(not(target_arch = "wasm32"))]
pub mod window;
pub mod tiles;
pub mod timing;


/// Where the editor listens for Claude on `port`. Here and not in `mcp`,
/// which the browser build has not, so that the panel, which it has, can
/// show it.
pub fn claude_address(port: u16) -> String {
    format!("http://127.0.0.1:{port}/mcp")
}
use brickloft_core::DVec3;
use state::{Handle, State};
use three_d::*;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// The browser calls this when the page loads the module.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn start() {
    run();
}

/// The window, with the application's icon where the platform has one.
///
/// three-d's `WindowSettings` has no icon, so on the desktop the window is
/// made here with winit, the windowing library three-d itself uses, and
/// handed over; `Window::new` does exactly this minus the icon. In the
/// browser the page's own icon (index.html) serves, and three-d makes the
/// window from the page's canvas as before.
///
/// And it is drawn in through `window::Desk`, which is three-d's window
/// with the files dropped on it reported (see `window`).
///
/// A window opens as large as the screen allows, or with its inside the
/// `--size` asked for. A hidden editor (`--hidden`, see `launch`) still
/// has a window, since OpenGL is reached through one, but it is never
/// shown: winit makes it without the flag that puts a window on the screen
/// and in the taskbar, and the editor draws off the screen instead (see
/// `window::Canvas`). The usual way to have OpenGL with no window at all,
/// a context of its own with no surface (EGL's surfaceless contexts, or
/// WGL's pbuffers), is one system's way each, and three-d builds its
/// context from a window only.
/// https://docs.rs/winit/0.28/winit/window/struct.WindowBuilder.html#method.with_visible
#[cfg(not(target_arch = "wasm32"))]
fn open_window(launch: &launch::Launch) -> Result<window::Desk, WindowError> {
    use winit::dpi::PhysicalSize;
    use winit::window::{Icon, WindowBuilder};
    let event_loop = winit::event_loop::EventLoop::new();
    // 256 pixels: Windows scales it down for the title bar and up for Alt+Tab
    let icon = |size: u32| Icon::from_rgba(icon::rgba(size), size, size).ok();
    let builder = WindowBuilder::new().with_title("Brickloft").with_window_icon(icon(64)).with_visible(!launch.hidden);
    let builder = match (launch.hidden, launch.size) {
        // (small, since nothing is drawn in a hidden window; the system may make it larger)
        (true, _) => builder.with_inner_size(PhysicalSize::new(64, 64)),
        (false, Some([w, h])) => builder.with_inner_size(PhysicalSize::new(w, h)),
        (false, None) => builder.with_maximized(true),
    };
    // the taskbar and Alt+Tab take their own, larger icon on Windows
    // https://docs.rs/winit/0.28/winit/platform/windows/trait.WindowBuilderExtWindows.html#tymethod.with_taskbar_icon
    // (and a hidden window is kept out of the taskbar twice over: should
    // anything ever show it, it still has no button there)
    #[cfg(target_os = "windows")]
    let builder = {
        use winit::platform::windows::WindowBuilderExtWindows;
        builder.with_taskbar_icon(icon(256)).with_skip_taskbar(launch.hidden)
    };
    let winit_window = builder.build(&event_loop)?;
    match launch.size.filter(|_| launch.hidden) {
        // (with no multisampling: the hidden window's own surface is never drawn in)
        Some([w, h]) => window::Desk::from_winit_window(winit_window, event_loop, SurfaceSettings { multisamples: 0, ..SurfaceSettings::default() }).map(|desk| desk.hidden(w, h)),
        None => {
            winit_window.focus_window();
            window::Desk::from_winit_window(winit_window, event_loop, SurfaceSettings::default())
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn open_window(_: &launch::Launch) -> Result<Window, WindowError> {
    Window::new(WindowSettings { title: "Brickloft".into(), ..Default::default() })
}

/// Milliseconds from some fixed moment. `std::time::Instant` is not
/// available in the browser, where it panics.
pub(crate) fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now();
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::OnceLock;
        static START: OnceLock<std::time::Instant> = OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1000.0
    }
}

use paint::UNPAINTED;

/// How long a frame gives tiles of the form being edited to the card, in
/// ms, past the first tile (see where `own_waiting` is emptied): a sixth of
/// a frame at 60 a second, about 130,000 bricks at the 45 ns a brick it
/// was measured at.
const OWN_FILL_MS: f64 = 6.0;

/// Which form a brick a click lands on belongs to: every brick of a set
/// of one form's (the form being edited's, or another's, see `bricks`),
/// or each brick its own, listed by instance (three-d's meshes, which hold
/// the bricks of a shape from every form).
#[derive(Clone, Copy)]
enum Owner<'a> {
    Form(usize),
    Each(&'a [usize]),
}

impl Owner<'_> {
    fn form(self, instance: u32) -> Option<usize> {
        match self {
            Owner::Form(form) => Some(form),
            Owner::Each(owners) => owners.get(instance as usize).copied(),
        }
    }
}

/// The meshes of a set that have bricks, each with the forms its bricks belong to: what a click on the view is tried against.
fn with_bricks<'a, M: Material>(meshes: &'a [Gm<InstancedMesh, M>], owners: &'a [Vec<usize>]) -> impl Iterator<Item = (&'a dyn Geometry, Owner<'a>)> {
    meshes.iter().zip(owners).filter(|(mesh, _)| mesh.geometry.instance_count() > 0).map(|(mesh, owners)| (&mesh.geometry as &dyn Geometry, Owner::Each(owners)))
}

/// The sets of bricks of the form being edited and of the others that
/// have bricks, each with its form: what a click is tried against first.
fn solid_sets<'a>(own: &'a bricks::Bricks, rest: &'a [(Gm<bricks::Bricks, material::BrickMaterial>, tiles::Tiles)]) -> impl Iterator<Item = (&'a dyn Geometry, Owner<'a>)> {
    let rest = rest.iter().enumerate().filter(|(_, (set, _))| set.geometry.count() > 0).map(|(n, (set, _))| (&set.geometry as &dyn Geometry, Owner::Form(n + 1)));
    rest.chain((own.count() > 0).then_some((own as &dyn Geometry, Owner::Form(0))))
}

/// Where a part of a brick is drawn: the brick's matrix `at` (its unit
/// box to the world) narrowed to the part's box within it, `lo` and `size`
/// as shares of the brick's (see `brickloft_core::special::each_drawn`).
/// A brick drawn whole, as all but a composed plate are, keeps its matrix.
fn within(at: Mat4, lo: [f32; 3], size: [f32; 3]) -> Mat4 {
    if lo == [0.0; 3] && size == [1.0; 3] {
        return at;
    }
    at * Mat4::from_translation(vec3(lo[0], lo[1], lo[2])) * Mat4::from_nonuniform_scale(size[0], size[1], size[2])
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

fn v(p: DVec3) -> Vec3 {
    vec3(p.x as f32, p.y as f32, p.z as f32)
}

fn d(p: Vec3) -> DVec3 {
    DVec3::new(p.x as f64, p.y as f64, p.z as f64)
}

pub fn run() {
    // (on a cube: the plainest form there is, and the one new forms are added as)
    run_form(launch::Launch::default());
}

/// Open the editor as `launch` says (see `launch`): on its form, if it is
/// one the menu offers (an Imported form is made by opening a mesh), or
/// else on the form it starts with; listening for Claude (see `mcp`) from
/// the start if it says so, which is otherwise switched on in the panel;
/// and in a window or hidden.
pub fn run_form(launch: launch::Launch) {
    let window = match open_window(&launch) {
        Ok(window) => window,
        Err(e) => panic!("brickloft editor: could not open a WebGL2 window: {e}. A browser with WebGL2 (or a desktop with OpenGL 3.3) is needed."),
    };
    let context = window.gl();
    let (form, claude) = (launch.form, launch.claude);
    #[cfg(not(target_arch = "wasm32"))]
    let hidden = launch.hidden;
    // What a hidden editor draws in, in place of its window (see `window::Canvas`).
    #[cfg(not(target_arch = "wasm32"))]
    let canvas = window.canvas();

    // Brickadia's up is Z, so the camera's is too
    let mut camera = Camera::new_perspective(window.viewport(), vec3(22.0, -42.0, 26.0), vec3(0.0, 0.0, 6.0), vec3(0.0, 0.0, 1.0), degrees(45.0), 0.5, 4000.0);
    let mut controls = camera::Controls::new(&camera);
    let mut gui = GUI::new(&context);
    // A sun that casts shadows, a weak light from the other side so that
    // faces turned away from the sun still differ from one another, and a
    // little ambient light so that nothing is black.
    let ambient = AmbientLight::new(&context, 0.32, Srgba::WHITE);
    let mut sun = DirectionalLight::new(&context, 2.6, Srgba::new_opaque(255, 247, 235), vec3(-0.45, 0.6, -1.0));
    let fill_light = DirectionalLight::new(&context, 0.55, Srgba::new_opaque(200, 215, 255), vec3(0.7, -0.5, -0.35));

    // One instanced mesh per pose of each brick shape (125 in all): a
    // build is drawn in at most that many draw calls, one for each pose in
    // use, however many bricks it has. A mesh per brick would be a draw
    // call per brick, which is what limits WebGL long before triangles do.
    //
    // Two sets of them: one for the form being edited and one for all the
    // others. With one set, every change to the workspace gave every brick
    // of every form to the graphics card again: measured with a lawn of
    // 86,000 bricks standing by, 35 to 200 ms for each step of dragging a
    // single cube. A set is now made again only when what it shows has
    // changed (see `State::drawn_from`), and the form being edited is
    // moved by moving its set, which gives the card one matrix. A set for
    // every form would spare a little more, when one of the others changes
    // while not being edited, at 125 more draw calls a form.
    //
    // That is how the other forms are drawn. The form being edited is the
    // one that changes, at every touch of a brush or step of a slider, so
    // its bricks go to the card by a shorter way: one object for all its
    // shapes, with a shader of its own (see `bricks`), and for a very
    // large form in tiles of ground of which only the changed are given
    // again (see `tiles`).
    // Every look a brick may have: the corner masks, and after them the
    // pole, round and octagonal bricks in each way they may lie and at
    // each level of detail (see `brickloft_core::special::look`). A mesh
    // with no bricks is not drawn (see where they are rendered), so the
    // looks no form uses cost a few buffers made once.
    let looks = brickloft_core::special::looks();
    // (with the stud marks for the solid bricks' material; without them for
    // the glass, water and ghosts, whose colour's alpha is how clear they
    // are and would be changed by an alpha carrying a mark)
    let shape_marked = |look: u16, marked: bool| {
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
    };
    // The other forms' solid bricks: a set for each form, drawn as the
    // form being edited is (see `bricks`), its grid's turn one matrix for
    // the whole form and its bricks kept by tile, so that a change to one
    // form gives the card only the tiles it changed. They were three-d's
    // `InstancedMesh`, one for each shape holding every form's bricks, a
    // matrix a brick: making the Blades lawn 1000 by 800 one of them, when
    // another form became the one edited, took one frame 393 ms, and each
    // arrival of a large union's join 37 to 47 ms (docs/performance.md).
    let mut rest_bricks: Vec<(Gm<bricks::Bricks, material::BrickMaterial>, tiles::Tiles)> = Vec::new();
    // (a closure that captures nothing, so `move` copies it into the frame loop, where the brick being carried in from the bar is drawn)
    let shape_of = move |look: u16| shape_marked(look, false);
    let mut own_tiles = tiles::Tiles::default();
    // The form being edited as built, kept by tile, and coloured a tile
    // at a time where its colours go by each brick alone (see
    // `tiles::Parts`): what it was last coloured by, and the bricks of
    // each tile that are seen through, which are drawn with the water's.
    // It is in `own_tiles` where they do not (forms joined, placed bricks).
    let mut own_parts = tiles::Parts::default();
    let mut own_painted_by: Option<state::Painter> = None;
    let mut own_through: std::collections::BTreeMap<tiles::Key, Vec<(brickloft_core::shapes::CellBrick, Option<paint::Rgba>)>> = std::collections::BTreeMap::new();
    // The tiles coloured and not yet given to the card, which are given a
    // few milliseconds' worth a frame (see where they are given).
    let mut own_waiting: std::collections::BTreeMap<tiles::Key, Vec<tiles::Drawn>> = std::collections::BTreeMap::new();
    let mut own_bricks = Gm::new(bricks::Bricks::new(&context), material::BrickMaterial::default());
    // what each set was last made from
    let mut shown_from: [Option<Vec<state::DrawnFrom>>; 2] = [None, None];
    // The bricks of a form that is taken away from others (`State::ghosts`):
    // none of them is built, and with nothing drawn there would be nothing
    // to see of the form, or to take hold of, but its dots. They are drawn
    // as tinted glass, unlit, so the hole shows through its own form. The
    // meshes are a second set and not more instances of the first: a mesh
    // is drawn with one material, and glass is drawn after everything solid.
    let mut ghost_meshes: Vec<Gm<InstancedMesh, ColorMaterial>> = looks.iter().map(|&look| Gm::new(InstancedMesh::new(&context, &Instances::default(), &shape_of(look)), ColorMaterial::new_transparent(&context, &CpuMaterial { albedo: Srgba::new(255, 255, 255, 255), ..Default::default() }))).collect();
    // The bricks seen through (`state::seen_through`): the water and ice of
    // ponds, so that the basin shows under them, and every brick whose
    // colour is less than opaque, a glazed form's panes among them. Sets
    // made as the ghosts' is and drawn with them after everything solid:
    // tested against the depth of the solid bricks and leaving none of
    // their own, so what is under water shows and what stands in front of
    // it still hides it. Two sets of each, as the solid bricks have: the
    // other forms', then those of the form being edited, each made again
    // only when its solid set is. One set made again on every change of
    // the scene, as it first was, went through every brick of the
    // workspace once for each of the 125 shapes: 6 to 10 ms a touch on a
    // lawn of 28,000 bricks, and as much for every step of dragging any
    // form beside one.
    //
    // Water and the bricks seen through by their alpha are apart (the
    // first two sets and the last two, `SEEN` below) because a click lands
    // on the second and not the first. A click on a pond goes through its
    // water to the bed under it, as it always has, but a form whose colour
    // is all less than opaque would have nothing to click on if its bricks
    // let the click through as well.
    let mut water_meshes: Vec<Gm<InstancedMesh, ColorMaterial>> = (0..4).flat_map(|_| looks.iter()).map(|&look| Gm::new(InstancedMesh::new(&context, &Instances::default(), &shape_of(look)), ColorMaterial::new_transparent(&context, &CpuMaterial { albedo: Srgba::new(255, 255, 255, 255), ..Default::default() }))).collect();
    // The seen-through bricks (water, ice, glass, and the ghosts of forms
    // taken away) show the faces that look towards the camera only. Both
    // sides were drawn, so a pane of glass was four faces deep through a
    // glass box (the near pane's front and back, the far pane's back and
    // front), each laid over the last: the user found glass nearly opaque
    // and white (2026-11-18). A brick is closed and wound outward (see
    // `material::BrickMaterial::render_states`), so one face of each brick
    // is all the eye passes through on the way in.
    for object in water_meshes.iter_mut().chain(ghost_meshes.iter_mut()) {
        object.material.render_states.cull = Cull::Back;
    }
    let mut handle_mesh = Gm::new(
        InstancedMesh::new(&context, &Instances::default(), &CpuMesh::sphere(16)),
        ColorMaterial::new_opaque(&context, &CpuMaterial { albedo: Srgba::WHITE, ..Default::default() }),
    );
    // drawn over the bricks whatever is in front: a sphere's centre dot would
    // otherwise be buried inside it, out of sight and out of reach
    handle_mesh.material.render_states.depth_test = DepthTest::Always;
    // The three rings that turn the grid of the form being edited, by any
    // angle: red about x, green about y, blue about z. One mesh, lying
    // about z, turned to face each axis. Drawn over the bricks, as the
    // arrows are, since they are no larger and start inside the form.
    let (ring_corners, ring_triangles) = mesh::ring_mesh(0.035);
    let ring = CpuMesh { positions: Positions::F32(ring_corners.iter().map(|c| vec3(c[0], c[1], c[2])).collect()), indices: Indices::U32(ring_triangles), ..Default::default() };
    let mut rings: Vec<Gm<Mesh, ColorMaterial>> = [Srgba::new_opaque(230, 60, 60), Srgba::new_opaque(70, 200, 80), Srgba::new_opaque(70, 120, 240)]
        .into_iter()
        .map(|albedo| {
            let mut ring = Gm::new(Mesh::new(&context, &ring), ColorMaterial::new_opaque(&context, &CpuMaterial { albedo, ..Default::default() }));
            ring.material.render_states.depth_test = DepthTest::Always;
            ring
        })
        .collect();
    // The three arrows that move the form being edited: red along x, green
    // along y, blue along z. Drawn over the bricks, like the dots, since
    // they start inside the form. They also show which way the axes run,
    // which a second set of arrows fixed at the origin once did.
    let mut arrows: Vec<Gm<Mesh, ColorMaterial>> = [Srgba::new_opaque(230, 60, 60), Srgba::new_opaque(70, 200, 80), Srgba::new_opaque(70, 120, 240)]
        .into_iter()
        .map(|albedo| {
            let mut arrow = Gm::new(Mesh::new(&context, &CpuMesh::arrow(0.9, 0.45, 16)), ColorMaterial::new_opaque(&context, &CpuMaterial { albedo, ..Default::default() }));
            arrow.material.render_states.depth_test = DepthTest::Always;
            arrow
        })
        .collect();
    // the floor the build stands on, to catch its shadow
    let mut ground = Gm::new(
        Mesh::new(&context, &CpuMesh::square()),
        PhysicalMaterial::new_opaque(&context, &CpuMaterial { albedo: Srgba::new_opaque(92, 96, 104), roughness: 0.95, metallic: 0.0, ..Default::default() }),
    );
    // Drawn from above only. From underneath the floor is not there at all,
    // so a camera lowered through it looks straight up into the form
    // instead of at the floor's underside.
    ground.material.render_states.cull = Cull::Back;
    let mut shown_gap = f64::NAN;

    let mut state = State::new();
    // which renderer draws the view, and why, for the panel (see `render::choose`)
    state.renderer_line = render::choose(launch.renderer, cfg!(target_arch = "wasm32"), render::VULKAN_READY, render::probe).line();
    // (read here and not by `State::new`, which tests make by the hundred: they then never list the user's folders)
    state.list_saved();
    state.claude_on = claude;
    state.claude_port = launch.port;
    // (a quick form's build is waited for no longer than a slow one's is noticed: see `State::refresh_behind`)
    state.patience_ms = state::SLOW_BUILD_MS;
    // (and the tooltip switch, for the same reason: see `settings`; anything but "off" is on, so a damaged line leaves the tooltips showing)
    let kept = settings::load();
    state.tooltips = kept.get("tooltips") != Some("off");
    // (and the most cells a form may span: a number, or the usual one if it is none)
    if let Some(most) = kept.get("most_cells").and_then(|n| n.parse::<i64>().ok()).filter(|n| *n > 0) {
        state.most_cells = most;
    }
    // the leg of a flight the camera is on: where it set out from and
    // which way it was looking, and how long ago in seconds
    let mut leg: Option<(Vec3, Vec3, f64)> = None;
    // the listener Claude reaches the editor through, while the player has it switched on
    #[cfg(not(target_arch = "wasm32"))]
    let mut claude: Option<mcp::Server> = None;
    // (only a form the menu offers: an Imported form is made by opening a mesh)
    if state::Menu::OFFERED.contains(&form) {
        state.form = form;
        state.preset();
    }
    // The brick carried from the palette, drawn where it would land as the
    // bricks are drawn, lit and in its colour (see `palette::carry`): one
    // mesh of its shape, made again only when another shape is carried.
    let mut carried_mesh: Option<(u16, Gm<InstancedMesh, material::BrickMaterial>)> = None;
    // and where it was last worked out for: the brick and the pointer
    let mut carried_at: Option<(u16, egui::Pos2)> = None;
    let mut dragging: Option<Handle> = None;
    let mut shown_handles: Vec<(Handle, DVec3)> = Vec::new();
    let mut shown_eye = (Vec3::zero(), Vec3::zero());
    let mut first = true;
    let mut shown_scene = state.scene;
    // for each shape's mesh of bricks drawn as glass, which of the
    // workspace's forms each of its bricks belongs to, so that a click on a
    // brick says which form was hit (a solid brick's set is its form's)
    let mut ghost_owners: Vec<Vec<usize>> = vec![Vec::new(); looks.len()];
    // and for those seen through by their colour's alpha, the other forms' and then the edited one's (`water_meshes`)
    let mut seen_owners: Vec<Vec<usize>> = vec![Vec::new(); 2 * looks.len()];
    // where in `water_meshes` those seen through by their alpha begin
    let seen_at = 2 * looks.len();
    // which look is which place in a set
    let place_of: std::collections::HashMap<u16, usize> = looks.iter().enumerate().map(|(n, &look)| (look, n)).collect();
    // whether the shadows are of bricks that have since changed, and when they were last cast
    let (mut shadow_due, mut shadow_at) = (false, f64::NEG_INFINITY);

    // the mark shown while a GIF is recorded, made when the first recording starts
    #[cfg(not(target_arch = "wasm32"))]
    let mut gif_mark: Option<gif::Mark> = None;

    // mesh files dropped on the window, opened as the frame begins (see `State::drop_mesh`)
    #[cfg(not(target_arch = "wasm32"))]
    let dropped = window.dropped();
    // Where each frame's time goes, written to the file BRICKLOFT_FRAME_TIMES names, and nothing when it names none (see `timing`).
    let mut timing = timing::Timing::from_env(&context);
    window.render_loop(move |mut frame| {
        // (the time since the last lap to `stage`: a test of an `Option` when timing is off)
        macro_rules! lap {
            ($stage:ident) => {
                if let Some(t) = timing.as_mut() {
                    t.lap(timing::Stage::$stage);
                }
            };
        }
        if let Some(t) = timing.as_mut() {
            t.begin();
        }
        #[cfg(not(target_arch = "wasm32"))]
        for path in dropped.take() {
            state.take_file(&path);
        }
        camera.set_viewport(frame.viewport);
        // (a step of the mouse a test asked for over MCP, one a frame, handled as the player's is: see `mcp::Server::next_pointer`)
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(step) = claude.as_mut().and_then(|server| server.next_pointer(frame.viewport.height)) {
            frame.events.push(step);
        }
        let mut asked = panel::Asked::default();
        gui.update(&mut frame.events, frame.accumulated_time, frame.viewport, frame.device_pixel_ratio, |ui| {
            asked = panel::show(ui, &mut state);
            // Drawn here because only the panel's painter has text. The camera
            // is where the last frame left it, so while the view is turning
            // the rulers trail it by one frame.
            if let (true, Some((lo, hi))) = (state.show_ruler, state.bounds) {
                // where the form stands, to the cell below
                let stands = state.place.map(|u| u.div_euclid(2));
                ruler::draw(ui, &camera, frame.device_pixel_ratio, state.panel_right, [0, 1, 2].map(|k| lo[k] + stands[k]), [0, 1, 2].map(|k| hi[k] + stands[k]));
            }
            // (what egui copied, onto the system's clipboard: three-d does not)
            send::hand_over_copies(ui.ctx(), send::text_on_clipboard);
        });
        lap!(Panel);

        // handles take the mouse before the camera does
        for event in frame.events.iter_mut() {
            match event {
                // Alt + right click on a touch of a lawn's brush takes it off again (no other form has added points)
                Event::MousePress { button: MouseButton::Right, position, modifiers, handled, .. } if !*handled && modifiers.alt => {
                    if let Ok(Some(hit)) = pick(&context, &camera, *position, &handle_mesh, Cull::Back) {
                        if let Some((Handle::Pull(which), _)) = shown_handles.get(hit.instance_id as usize) {
                            state.remove_pull_at(*which);
                            *handled = true;
                        }
                    }
                }
                // a middle click turns the camera to face what the cursor is on
                Event::MousePress { button: MouseButton::Middle, position, handled, .. } if !*handled => {
                    let towards = camera.view_direction_at_pixel(*position);
                    controls.face(&mut camera, towards);
                    *handled = true;
                }
                Event::MousePress { button: MouseButton::Left, position, modifiers, handled, .. } if !*handled => {
                    if let Ok(Some(hit)) = pick(&context, &camera, *position, &handle_mesh, Cull::Back) {
                        dragging = shown_handles.get(hit.instance_id as usize).map(|h| h.0);
                        *handled = dragging.is_some();
                    }
                    // then the arrows, which move the form along one axis
                    if dragging.is_none() && state.show_arrows && state.gizmo().is_some() {
                        if let Ok(Some(hit)) = pick(&context, &camera, *position, arrows.iter().map(|a| &a.geometry), Cull::Back) {
                            let axis = hit.geometry_id as usize;
                            let (origin, dir) = (camera.position_at_pixel(*position), camera.view_direction_at_pixel(*position));
                            if axis < 3 && state.hold_arrow(axis, d(origin), d(dir)) {
                                dragging = Some(Handle::Slide(axis));
                                *handled = true;
                            }
                        }
                    }
                    // then the rings: dragging one round turns the form's grid about its axis
                    if dragging.is_none() && !*handled && state.show_rings && state.rings().is_some() {
                        if let Ok(Some(hit)) = pick(&context, &camera, *position, rings.iter().map(|r| &r.geometry), Cull::None) {
                            let axis = hit.geometry_id as usize;
                            let (origin, dir) = (camera.position_at_pixel(*position), camera.view_direction_at_pixel(*position));
                            if axis < 3 && state.hold_ring(axis, d(origin), d(dir)) {
                                dragging = Some(Handle::Spin(axis));
                                *handled = true;
                            }
                        }
                    }
                    // Otherwise a press on a brick takes hold of its form: a
                    // form other than the one being edited becomes the one
                    // being edited, and either way dragging from there moves
                    // it. Where the press landed is what the drag holds on to.
                    if dragging.is_none() && !*handled {
                        // the meshes that have bricks, in the order they are given to `pick`: the solid ones, then the glass ones
                        // (a form that is taken away is taken hold of by its glass, whichever of it or the bricks round its hole is nearer)
                        // (each with the forms its bricks belong to; `None` for the form being edited, whose bricks are all its own)
                        let drawn: Vec<(&dyn Geometry, Owner)> = solid_sets(&own_bricks.geometry, &rest_bricks).chain(with_bricks(&ghost_meshes, &ghost_owners)).chain(with_bricks(&water_meshes[seen_at..], &seen_owners)).collect();
                        let hit = pick(&context, &camera, *position, drawn.iter().map(|(m, _)| *m), Cull::Back);
                        if let Ok(Some(hit)) = hit {
                            let form = drawn.get(hit.geometry_id as usize).and_then(|(_, owner)| owner.form(hit.instance_id));
                            if let Some(form) = form {
                                // With Alt, on the form being edited: on grass,
                                // a touch of the brush is made there, and dragged
                                // from there. On any other form nothing happens,
                                // not even a move: Alt + click once added a point
                                // to any form to pull it out of shape, which was
                                // removed because it gave bad results everywhere
                                // but the lawn's terrain, and a click that moved
                                // the form instead would be a surprise.
                                // (Alt, and Shift for marking forms: Shift is what
                                // every other program picks several things with,
                                // and it was taken here by the adding of points)
                                // A press on a placed brick picks it (with Shift, adds it to those picked, or lets it go), and drags the picked: see `state::bricks`. Another Bricks form is edited first. (Its dots and arrows, which resize and slide it, were tried above.)
                                let placed = (form == 0 && state.is_bricks()) || (form > 0 && !modifiers.shift && state.others.get(form - 1).is_some_and(|o| o.spec.form == brickloft_core::spec::Form::Bricks));
                                if modifiers.alt && form == 0 {
                                    dragging = state.add_pull(d(hit.position));
                                } else if placed {
                                    if form > 0 {
                                        state.activate(form - 1);
                                    }
                                    let towards = d(camera.view_direction_at_pixel(*position));
                                    if state.click_brick(d(hit.position), towards, modifiers.shift) == Some(true) && !modifiers.shift {
                                        dragging = Some(Handle::Bricks);
                                    }
                                } else if modifiers.shift && form > 0 {
                                    // with Shift, another form is picked as well as the one being edited, or let go
                                    state.toggle_pick(form - 1);
                                } else {
                                    if form > 0 {
                                        state.activate(form - 1);
                                    }
                                    state.take_hold(d(hit.position));
                                    dragging = Some(Handle::Move);
                                }
                                *handled = true;
                            }
                        }
                    }
                }
                Event::MouseMotion { position, modifiers, handled, .. } if dragging.is_some() => {
                    state.lift = modifiers.ctrl || modifiers.command;
                    // Ctrl stacks a moved form on what is in its way, where
                    // without it the form goes into it and is joined. (Ctrl
                    // and not Shift: Shift picks forms.)
                    state.stack = modifiers.ctrl || modifiers.command;
                    let (origin, dir) = (camera.position_at_pixel(*position), camera.view_direction_at_pixel(*position));
                    // (which way is up the screen, for a touch of the lawn's brush: see `state::raised_by`)
                    state.camera_up = d(camera.up());
                    state.drag(dragging.unwrap(), d(origin), d(dir), d(camera.view_direction()));
                    *handled = true;
                }
                Event::MouseRelease { button: MouseButton::Left, .. } => {
                    // (a touch of the lawn's brush just made is let go of: taken hold of again, it is dragged by its dot)
                    state.held_touch = None;
                    state.touch_anchor = None;
                    // a form only moved is the same form: there is no better fit to look for
                    let let_go = dragging.take();
                    // (a spline stretched long is given dots along its long spans: see `State::fill_spline`)
                    if matches!(let_go, Some(Handle::Point(_))) {
                        state.fill_spline();
                    }
                    if let (Some(handle), true) = (let_go.filter(|h| !matches!(h, Handle::Move | Handle::Slide(_) | Handle::Spin(_))), state.auto_best) {
                        state.snap_best(Some(handle));
                    }
                }
                _ => {}
            }
        }
        // while a name is being typed, its letters are not camera keys
        let typing = gui.context().egui_wants_keyboard_input();
        // Keys that act on the workspace. Not while typing, when Delete and
        // Ctrl+C, Z and Y belong to the text box.
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut, unused_variables))]
        let mut copy_keyed = false;
        // a picture of the window was asked for with F12: with the panel,
        // or with Shift held the view alone
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut shot_keyed: Option<bool> = None;
        // a GIF recording was started or stopped with F11: with the panel,
        // or with Shift held the view alone
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut, unused_variables))]
        let mut gif_keyed: Option<bool> = None;
        for event in frame.events.iter_mut() {
            // Ctrl + the wheel resizes a round form, a cell of radius a
            // notch; without Ctrl, or on any other form, the wheel is the
            // camera's.
            if let Event::MouseWheel { delta, modifiers, handled, .. } = event {
                if !*handled && (modifiers.ctrl || modifiers.command) && delta.1 != 0.0 {
                    state.resize(if delta.1 > 0.0 { 1.0 } else { -1.0 });
                    // with Ctrl the wheel is never the camera's, resized or not
                    *handled = true;
                }
            }
            if let Event::KeyPress { kind, modifiers, handled } = event {
                if typing || *handled {
                    continue;
                }
                let held = modifiers.ctrl || modifiers.command;
                *handled = match kind {
                    // (with bricks picked in a Bricks form, those bricks alone)
                    // Ctrl + X as well (the user, 2026-11-20: "a shortcut for
                    // 'delete' for the current form, also compatible with
                    // undo"): the same step as Delete, noted first so that
                    // Ctrl + Z brings it back. It deletes and does not cut:
                    // what was asked for, and a cut would replace whatever
                    // the player last put on the clipboard with a file of
                    // this form. X alone still turns picked bricks, below.
                    Key::Delete | Key::X if *kind == Key::Delete || held => {
                        state.record();
                        if state.selection().is_empty() {
                            state.remove_active();
                        } else {
                            state.delete_bricks();
                        }
                        true
                    }
                    // Quarter turns of the bricks picked in a Bricks form about x, y and z (with Shift the other way). Free keys: the camera has W, A, S, D, Q, E and Space, and Ctrl takes Z and Y.
                    Key::X | Key::Y | Key::Z if !held && !state.selection().is_empty() => {
                        let axis = match kind { Key::X => 0, Key::Y => 1, _ => 2 };
                        state.record();
                        if let Err(why) = state.turn_bricks(axis, modifiers.shift) {
                            state.toast = Some((why, None));
                        }
                        true
                    }
                    Key::A if held => {
                        state.pick_all();
                        true
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    Key::F12 => {
                        shot_keyed = Some(!modifiers.shift);
                        true
                    }
                    // (F11 and not Ctrl+F12: one key, beside the screenshot's, and neither the system nor the panel uses it)
                    #[cfg(not(target_arch = "wasm32"))]
                    Key::F11 => {
                        gif_keyed = Some(!modifiers.shift);
                        true
                    }
                    // (D alone is a camera key, as A is: with Ctrl it is taken here first)
                    Key::D if held => {
                        state.record();
                        if state.selection().is_empty() {
                            state.add_copy();
                            state.toast = Some(("Duplicated the form being edited".to_string(), None));
                        } else {
                            state.toast = Some((state.duplicate_bricks().map_or_else(|why| why, |n| format!("Duplicated {n} brick{}", if n == 1 { "" } else { "s" })), None));
                        }
                        true
                    }
                    Key::Z if held => state.undo() || true,
                    Key::Y if held => state.redo() || true,
                    #[cfg(not(target_arch = "wasm32"))]
                    Key::C if held => {
                        copy_keyed = true;
                        true
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    Key::V if held => {
                        // (a clipboard holding no prefab or mesh file has nothing to paste)
                        if let Some(path) = brz::file_on_clipboard() {
                            state.take_file(&path);
                        }
                        true
                    }
                    _ => false,
                };
            }
        }
        // A change is noted as one step to undo once the mouse is let go: a
        // drag of a dot or of a slider is then one step, not one per frame.
        // nor in the middle of a best-fit search, which is one step however
        // many of the form's numbers it ends up changing.
        if dragging.is_none() && !gui.context().input(|i| i.pointer.any_down()) && !state.searching() {
            state.record();
        }
        // Claude's changes are made here, between the player's own and the
        // fitting, so that they are fitted and drawn in this same frame.
        #[cfg(not(target_arch = "wasm32"))]
        {
            if state.claude_on && claude.is_none() {
                match mcp::Server::start_on(state.claude_port) {
                    Ok((mut server, port)) => {
                        // Port 0 is any free port, and the one taken is kept:
                        // switched off and on again, the editor is where it was.
                        // It is said on the standard output, for whoever
                        // started the editor to read and connect to. (Not
                        // with `println!`, which panics if the output has
                        // been closed: whoever started it may have gone.)
                        state.claude_port = port;
                        {
                            use std::io::Write;
                            let mut out = std::io::stdout();
                            let _ = writeln!(out, "brickloft mcp port {port}").and_then(|_| out.flush());
                        }
                        // (only a hidden editor may be closed over MCP: a window is the player's to close)
                        server.may_quit = hidden;
                        claude = Some(server);
                        state.claude_note = format!("Listening at {}", claude_address(port));
                    }
                    // A hidden editor that cannot listen can be reached by
                    // nothing, and nothing would close it: it stops at once.
                    Err(why) if hidden => {
                        eprintln!("brickloft: a hidden editor could not start listening for MCP, so it stops: {why}. Start it with --port 0 for any free port.");
                        std::process::exit(1);
                    }
                    Err(why) => {
                        state.claude_on = false;
                        state.claude_note = format!("Not switched on: {why}");
                    }
                }
            } else if !state.claude_on && claude.is_some() {
                claude = None;
                state.claude_note.clear();
            }
            if let Some(server) = &mut claude {
                // said over the view each time, so that a change the player
                // did not make is never unexplained
                let called = server.serve(&mut state, now_ms);
                // Closed by the `quit` tool once its answer has gone; and a
                // hidden editor nobody has called on for a long while is
                // taken to have been left behind by an agent that stopped,
                // and closes itself: nobody can see it to close it.
                if server.closed() {
                    timing = None;
                    return FrameOutput { exit: true, ..FrameOutput::default() };
                }
                // (a change over MCP, a touch of the brush among them, is timed until its bricks are drawn)
                if let Some(t) = timing.as_mut() {
                    t.called(&called);
                }
                if hidden && server.idle() > mcp::LEFT_BEHIND {
                    eprintln!("brickloft: a hidden editor has had no MCP request for {} minutes, so it closes itself.", mcp::LEFT_BEHIND.as_secs() / 60);
                    return FrameOutput { exit: true, ..FrameOutput::default() };
                }
                if called.iter().any(|name| name == "take_screenshot") {
                    // a picture is of the editor, not of the notice that one was asked for
                    state.toast = None;
                } else if let Some(last) = called.iter().rev().find(|name| !mcp::read_only(name) && !name.ends_with("_gif")) {
                    // (nor is a recording, which has its own mark and says where it was saved)
                    // (a tool that only asks changes nothing, and is not announced: `readOnlyHint` in mcp_tools.json says which)
                    state.toast = Some((format!("Claude: {}", last.replace('_', " ")), None));
                }
            }
        }
        controls.update(&mut camera, &mut frame.events, frame.elapsed_time, typing);
        // A flight the camera has been sent on (see `mcp`), a leg at a time.
        // It sets out and arrives gently: its place along the leg follows
        // the smoothstep curve, which starts and ends with no speed.
        // https://en.wikipedia.org/wiki/Smoothstep
        if let Some(next) = state.flight.front().copied() {
            let (from, facing, flown) = leg.get_or_insert((camera.position(), camera.view_direction(), 0.0));
            *flown += frame.elapsed_time / 1000.0;
            let share = if next.seconds > 0.0 { (*flown / next.seconds).min(1.0) } else { 1.0 };
            let eased = (share * share * (3.0 - 2.0 * share)) as f32;
            let to = v(DVec3::from_array(next.to));
            let towards = v(DVec3::from_array(next.look_at)) - to;
            // (arriving on top of what it is to look at, it keeps looking the way it was)
            let towards = if towards.magnitude() > 1e-4 { towards.normalize() } else { *facing };
            controls.place(&mut camera, *from + (to - *from) * eased, *facing + (towards - *facing) * eased);
            if share >= 1.0 {
                state.flight.pop_front();
                leg = None;
            }
        }
        state.camera_at = (d(camera.position()).to_array(), d(camera.view_direction()).to_array());
        if asked.line_up {
            state.record();
            state.line_up();
        }
        if asked.best {
            state.snap_best(None);
        }
        if let Some(axis) = asked.turn {
            state.turn(axis, false);
        }
        if asked.level {
            state.level();
        }
        // A brick from the palette carried over the view, shown where it
        // would land, and placed there when let go (see `palette::carry`):
        // where the ray through the pointer's pixel meets a brick, or else
        // the floor. (Not the brick carried, which is in none of these.)
        let hit_at = |pixel: PhysicalPoint| {
            let drawn: Vec<(&dyn Geometry, Owner)> = solid_sets(&own_bricks.geometry, &rest_bricks).chain(with_bricks(&water_meshes[seen_at..], &seen_owners)).collect();
            pick(&context, &camera, pixel, drawn.iter().map(|(m, _)| *m), Cull::Back).ok().flatten().and_then(|hit| {
                let form = drawn.get(hit.geometry_id as usize).and_then(|(_, owner)| owner.form(hit.instance_id))?;
                Some((d(hit.position), form))
            })
        };
        if let Some(said) = palette::carry(&mut state, &camera, frame.device_pixel_ratio, asked.place, asked.carrying, &mut carried_at, hit_at) {
            state.toast = Some((said, None));
        }
        // A search under way is given half of a frame at 60 a second, so
        // that the view still turns and the progress bar still moves while
        // it runs. A form that takes longer than that to build once holds
        // each frame for one build.
        lap!(Input);
        // (a change that leaves the edited form's bricks out of date, a touch of the brush among them, is timed from here until they are drawn)
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(t) = timing.as_mut().filter(|t| !t.touch_waiting()) {
            if !state.built_as_asked() {
                t.touched();
            }
        }
        state.search_for(8.0, now_ms);

        // rebuild only when the spec changed; a frame with nothing new costs nothing
        // dragging a dot or a form in the view, or anything in the panel
        state.busy = dragging.is_some() || gui.context().input(|i| i.pointer.any_down());
        // (a form being dragged about: joined forms are drawn apart for as long, and together when it ends)
        let moving = matches!(dragging, Some(Handle::Move | Handle::Slide(_)));
        if state.moving != moving {
            state.moving = moving;
            state.scene += 1;
        }
        // (a form slow to build is built on another thread, where there are threads: see `State::refresh_behind`)
        #[cfg(not(target_arch = "wasm32"))]
        let rebuilt = state.refresh_behind(now_ms);
        #[cfg(target_arch = "wasm32")]
        let rebuilt = state.refresh(now_ms);
        // (and the forms set down without bricks, a landscape's plants, are built one at a time behind it: see `State::build_owed`)
        // (an arch on legs among the others, whose ground has moved since it was built, is built again: see `State::settle_legs`)
        state.settle_legs();
        let rebuilt = state.build_owed() || rebuilt;
        // (a mesh file read behind the window is made a form once it has been: see `State::drop_mesh`)
        #[cfg(not(target_arch = "wasm32"))]
        let rebuilt = state.poll_opening() || rebuilt;
        // (and a join put together behind the window is drawn once it has come: see `State::pieces`)
        #[cfg(not(target_arch = "wasm32"))]
        let rebuilt = state.poll_join() || rebuilt;
        // (a build that failed is said over the view, once its change has settled: see `State::settle_failure`)
        state.settle_failure();
        lap!(Build);
        if let Some(t) = timing.as_mut().filter(|_| rebuilt) {
            t.rebuilt();
        }
        // (whether the edited form's tiles were given to the card in this frame, for the time a touch takes to show)
        let mut filled = false;
        if rebuilt || first || shown_gap != state.floor_gap || shown_scene != state.scene {
            shown_gap = state.floor_gap;
            // the floor sits under the lowest brick of any form, less the gap asked for (see `floor`)
            let edited = state.full_spec();
            let forms: Vec<floor::Placed> = state.others.iter().map(|i| (&i.spec, i.place, i.bounds)).chain([(&edited, state.place, state.bounds)]).collect();
            let at = floor::drawn(&forms, state.floor_gap);
            ground.geometry = Mesh::new(&context, &floor::mesh());
            ground.set_transformation(Mat4::from_translation(vec3(0.0, 0.0, at - 0.02)));
        }
        if rebuilt || first || shown_scene != state.scene {
            shown_scene = state.scene;
            // each form's grid, where it is at an angle: turned, then moved to where the grid is
            let grids: Vec<Option<Mat4>> = state
                .grids()
                .into_iter()
                .map(|(at, q)| (q != state::LEVEL).then(|| Mat4::from_translation(vec3(at[0] as f32, at[1] as f32, at[2] as f32)) * Mat4::from(Quat::new(q[3] as f32, q[0] as f32, q[1] as f32, q[2] as f32))))
                .collect();
            // the mesh is a unit box at the origin: scale it to the brick's
            // extent, then move it to the brick's corner (its form may
            // stand an odd unit, half a cell, off the cells)
            let on_lattice = |b: &brickloft_core::shapes::CellBrick, place: [i32; 3]| Mat4::from_translation(vec3(b.min[0] as f32 + place[0] as f32 / 2.0, b.min[1] as f32 + place[1] as f32 / 2.0, b.min[2] as f32 + place[2] as f32 / 2.0)) * Mat4::from_nonuniform_scale(b.ext[0] as f32, b.ext[1] as f32, b.ext[2] as f32);
            // (each brick is put with the others of its shape in one pass over them all)
            let by_shape = || -> Vec<(Instances, Vec<Srgba>, Vec<usize>)> { (0..looks.len()).map(|_| (Instances::default(), Vec::new(), Vec::new())).collect() };
            // (made again only when there are any, or were: most workspaces have no form that is taken away)
            let ghosts = state.ghosts();
            // (and the bricks picked in a Bricks form, outlined in a light blue glass a hair larger than each)
            let outlined = state.picked_bricks();
            // The brick carried from the palette: the brick itself where it
            // would land, in a glass a hair larger, light where it fits and
            // red, without the brick, where there is no room for it.
            let carried = state.carried_drawn().map(|(cell, place, (at, q), colour, room)| {
                let grid = if q != state::LEVEL { Mat4::from_translation(vec3(at[0] as f32, at[1] as f32, at[2] as f32)) * Mat4::from(Quat::new(q[3] as f32, q[0] as f32, q[1] as f32, q[2] as f32)) } else { Mat4::identity() };
                (cell, grid * on_lattice(&cell, place), colour, room)
            });
            let look = carried.map(|(cell, ..)| brickloft_core::special::look(&cell));
            if carried_mesh.as_ref().map(|m| m.0) != look {
                carried_mesh = look.map(|look| (look, Gm::new(InstancedMesh::new(&context, &Instances::default(), &shape_marked(look, true)), material::BrickMaterial::default())));
            }
            if let (Some((carried_look, mesh)), Some((_, at, [r, g, b, _], room))) = (carried_mesh.as_mut(), carried) {
                let shown = match (room, crate::mesh::look_stud_axis(*carried_look)) {
                    (false, _) => Instances::default(),
                    (true, None) => Instances { transformations: vec![at], colors: Some(vec![Srgba::new_opaque(r, g, b)]), ..Default::default() },
                    (true, Some(k)) => {
                        let (studs, across) = studs_of(k, at);
                        Instances { transformations: vec![at], texture_transformations: Some(vec![studs]), colors: Some(vec![Srgba::new(r, g, b, across)]) }
                    }
                };
                mesh.geometry.set_instances(&shown);
            }
            if !ghosts.is_empty() || !outlined.is_empty() || carried.is_some() || ghost_meshes.iter().any(|m| m.geometry.instance_count() > 0) {
                let mut sorted = by_shape();
                let larger = Mat4::from_translation(vec3(0.5, 0.5, 0.5)) * Mat4::from_scale(1.06) * Mat4::from_translation(vec3(-0.5, -0.5, -0.5));
                // (each brick in the boxes it is drawn as: one for most, a composed plate's parts for one of those)
                for (b, place) in &outlined {
                    let at = grids.first().copied().flatten().unwrap_or(Mat4::identity()) * on_lattice(b, *place) * larger;
                    brickloft_core::special::each_drawn(b, |look, lo, size| {
                        let Some((instances, colours, owner)) = place_of.get(&look).map(|&n| &mut sorted[n]) else { return };
                        instances.transformations.push(within(at, lo, size));
                        colours.push(Srgba::new(90, 200, 255, 110));
                        owner.push(0);
                    });
                }
                if let Some((cell, at, _, room)) = carried {
                    if let Some((instances, colours, owner)) = place_of.get(&brickloft_core::special::look(&cell)).map(|&n| &mut sorted[n]) {
                        instances.transformations.push(at * larger);
                        colours.push(if room { Srgba::new(255, 255, 255, 70) } else { Srgba::new(235, 70, 60, 150) });
                        owner.push(0);
                    }
                }
                for (b, form, place) in &ghosts {
                    let at = match grids.get(*form).copied().flatten() {
                        Some(turn) => turn * on_lattice(b, *place),
                        None => on_lattice(b, *place),
                    };
                    brickloft_core::special::each_drawn(b, |look, lo, size| {
                        let Some((instances, colours, owner)) = place_of.get(&look).map(|&n| &mut sorted[n]) else { return };
                        instances.transformations.push(within(at, lo, size));
                        // red, as what is taken away; fainter for a form that is not the one being edited
                        colours.push(Srgba::new(235, 90, 70, if *form == 0 { 90 } else { 45 }));
                        owner.push(*form);
                    });
                }
                for ((object, (mut instances, colours, owner)), owned) in ghost_meshes.iter_mut().zip(sorted).zip(ghost_owners.iter_mut()) {
                    instances.colors = Some(colours);
                    object.geometry.set_instances(&instances);
                    *owned = owner;
                }
            }
            // The form being edited is drawn from where it stands: its
            // bricks are placed as if it stood at the origin of a level
            // grid, and its whole set is then moved there and turned.
            let stands = vec3(state.place[0] as f32 / 2.0, state.place[1] as f32 / 2.0, state.place[2] as f32 / 2.0);
            let own_way = grids.first().copied().flatten().unwrap_or(Mat4::identity()) * Mat4::from_translation(stands);
            let (own_from, rest_from) = state.drawn_from();
            let now_from = [rest_from, vec![own_from]];
            let stale = [0, 1].map(|set| shown_from[set].as_ref() != Some(&now_from[set]));
            if stale.contains(&true) {
                // Every brick with its colour, asked for only now that a
                // set is to be made again: a form only moved, or the view
                // of a workspace whose bricks are as they were, asks for
                // none of it.
                lap!(Other);
                // (the form being edited coloured a tile at a time where it can be, below, and not here)
                let painter = if stale[1] { state.own_painter() } else { None };
                let bricks = state.painted_of(&|form| if form == 0 { stale[1] && painter.is_none() } else { stale[0] });
                lap!(Painted);
                let picked = state.picked();
                // each form's water, and whether a brick is seen through: its colour and how solid it is drawn
                let waters = state.waters();
                let seen = |colour: &Option<paint::Rgba>, form: usize| state::seen_through(&waters, *colour, form);
                for (set, now) in now_from.into_iter().enumerate().filter(|(set, _)| stale[*set]) {
                    let own = set == 1;
                    shown_from[set] = Some(now);
                    // (water is in its own set, and so casts no shadow on its bed and is not what a click lands on;
                    // a brick seen through by its alpha casts no shadow either, and is clicked on)
                    let mut wet = by_shape();
                    let mut clear = by_shape();
                    // (each other form's solid bricks, as its set is given them: see `rest_bricks`)
                    let mut rest_drawn: Vec<Vec<tiles::Drawn>> = vec![Vec::new(); if own { 0 } else { state.others.len() }];
                    // The form being edited, coloured a tile at a time: the
                    // tiles whose bricks as built changed (see `tiles::Parts`),
                    // and every tile where the colouring did.
                    if let Some(painter) = painter.as_ref().filter(|_| own) {
                        // (from the other way, what it gave the card is taken back)
                        for key in own_tiles.keys() {
                            own_bricks.geometry.set_tile(*key, &[]);
                        }
                        own_tiles = tiles::Tiles::default();
                        let fresh = own_painted_by.as_ref() != Some(painter);
                        let changed = own_parts.take(&state.built.bricks, &state.built.shades, fresh);
                        own_painted_by = Some(painter.clone());
                        lap!(Take);
                        for key in &changed.gone {
                            own_bricks.geometry.set_tile(*key, &[]);
                            own_through.remove(key);
                            own_waiting.remove(key);
                        }
                        for key in &changed.now {
                            let (mut drawn, mut through) = (Vec::with_capacity(own_parts.of(key).len()), Vec::new());
                            for (b, shade) in own_parts.of(key) {
                                painter.paint(b, *shade, |piece, colour| match painter.through(colour) {
                                    Some(_) => through.push((piece, colour)),
                                    None => {
                                        let [r, g, blue, _] = colour.unwrap_or(UNPAINTED);
                                        drawn.push((piece, [r, g, blue], [false; 3]));
                                    }
                                });
                            }
                            own_waiting.insert(*key, drawn);
                            if through.is_empty() {
                                own_through.remove(key);
                            } else {
                                own_through.insert(*key, through);
                            }
                        }
                        lap!(Painted);
                        filled |= own_waiting.is_empty() && !changed.gone.is_empty();
                    } else if own {
                        for key in own_parts.keys() {
                            own_bricks.geometry.set_tile(*key, &[]);
                        }
                        (own_parts, own_painted_by) = (tiles::Parts::default(), None);
                        own_through.clear();
                        own_waiting.clear();
                    }
                    // (the bricks seen through of a form coloured a tile at a time are those its tiles keep)
                    let kept_through = own_through.values().flatten().filter(|_| own && painter.is_some()).map(|(b, colour)| (*b, *colour, 0, state.place));
                    for (b, colour, form, place) in bricks.iter().copied().filter(|b| (b.2 == 0) == own).chain(kept_through) {
                        let (b, colour, form, place) = (&b, &colour, &form, &place);
                        let water = seen(colour, *form);
                        // (a solid brick needs no matrix: see `bricks`; the form being edited's are given it below, and another form's
                        // are kept for its set, with a placed brick a unit off its form's cells drawn that unit past them)
                        if water.is_none() {
                            if let Some(drawn) = rest_drawn.get_mut(form.wrapping_sub(1)).filter(|_| !own) {
                                // a brick left to the player's colour in the game
                                // is shown in a neutral one; the forms not being
                                // edited are shown a little darker, to tell them
                                // apart (and those picked with the one being
                                // edited, to be copied, only a little)
                                let [r, g, blue, _] = colour.unwrap_or(UNPAINTED);
                                let dim = if picked.get(*form).copied().unwrap_or(false) { 0.9 } else { 0.72 };
                                let shade = |c: u8| (c as f32 * dim) as u8;
                                let stands = state.others[*form - 1].place;
                                drawn.push((*b, [shade(r), shade(g), shade(blue)], [0, 1, 2].map(|k| place[k] - stands[k] == 1)));
                            }
                            continue;
                        }
                        let place = if own { [0, 1, 2].map(|k| place[k] - state.place[k]) } else { *place };
                        // turned with its form's grid, if that is at an angle
                        let at = match grids.get(*form).copied().flatten().filter(|_| !own) {
                            Some(turn) => turn * on_lattice(b, place),
                            None => on_lattice(b, place),
                        };
                        // (in each box it is drawn as: one for most bricks, a composed plate's parts for one of those)
                        let Some([r, g, blue, how_solid]) = water else { continue };
                        brickloft_core::special::each_drawn(b, |look, lo, size| {
                            let Some(n) = place_of.get(&look).copied() else { return };
                            let at = within(at, lo, size);
                            let into = if colour.is_some_and(|c| c[3] < paint::OPAQUE) { &mut clear[n] } else { &mut wet[n] };
                            into.0.transformations.push(at);
                            into.1.push(Srgba::new(r, g, blue, how_solid));
                            into.2.push(*form);
                        });
                    }
                    lap!(Sets);
                    for (object, (mut instances, colours, _)) in water_meshes[set * looks.len()..(set + 1) * looks.len()].iter_mut().zip(wet) {
                        // (a shape with no water before and none now is left alone)
                        if !colours.is_empty() || object.geometry.instance_count() > 0 {
                            instances.colors = Some(colours);
                            object.geometry.set_instances(&instances);
                        }
                    }
                    let these = seen_at + set * looks.len()..seen_at + (set + 1) * looks.len();
                    for ((object, (mut instances, colours, owner)), owned) in water_meshes[these].iter_mut().zip(clear).zip(&mut seen_owners[set * looks.len()..(set + 1) * looks.len()]) {
                        if !colours.is_empty() || object.geometry.instance_count() > 0 {
                            instances.colors = Some(colours);
                            object.geometry.set_instances(&instances);
                        }
                        *owned = owner;
                    }
                    if !own {
                        // Each other form's set: the tiles whose bricks changed (see `tiles`), and where the form stands and how its grid is turned.
                        rest_bricks.truncate(rest_drawn.len());
                        while rest_bricks.len() < rest_drawn.len() {
                            rest_bricks.push((Gm::new(bricks::Bricks::new(&context), material::BrickMaterial::default()), tiles::Tiles::default()));
                        }
                        for (n, ((set, tiles), drawn)) in rest_bricks.iter_mut().zip(rest_drawn).enumerate() {
                            let changed = tiles.take(drawn.into_iter());
                            for key in &changed.gone {
                                set.geometry.set_tile(*key, &[]);
                            }
                            for key in &changed.now {
                                set.geometry.set_tile(*key, tiles.of(key));
                            }
                            let place = state.others[n].place;
                            let stands = vec3(place[0] as f32 / 2.0, place[1] as f32 / 2.0, place[2] as f32 / 2.0);
                            set.geometry.set_transformation(grids.get(n + 1).copied().flatten().unwrap_or(Mat4::identity()) * Mat4::from_translation(stands));
                        }
                        lap!(FillRest);
                        continue;
                    }
                    lap!(FillRest);
                    if painter.is_some() {
                        continue;
                    }
                    // The form being edited: the tiles whose bricks are not
                    // what the card has, and no others (see `tiles`).
                    // (a placed brick a unit off its form's cells stands that unit past the form: see `State::painted`)
                    let changed = own_tiles.take(bricks.iter().filter(|b| b.2 == 0 && seen(&b.1, 0).is_none()).map(|(b, colour, _, place)| { let [r, g, blue, _] = colour.unwrap_or(UNPAINTED); (*b, [r, g, blue], [0, 1, 2].map(|k| place[k] - state.place[k] == 1)) }));
                    lap!(Take);
                    for key in &changed.gone {
                        own_bricks.geometry.set_tile(*key, &[]);
                    }
                    for key in &changed.now {
                        own_bricks.geometry.set_tile(*key, own_tiles.of(key));
                    }
                    lap!(FillOwn);
                    filled |= !changed.now.is_empty() || !changed.gone.is_empty();
                }
            }
            own_bricks.geometry.set_transformation(own_way);
            // (the edited form's water and its bricks seen through by their alpha: the second set of each)
            let (water, seen) = water_meshes.split_at_mut(seen_at);
            for object in water[looks.len()..].iter_mut().chain(&mut seen[looks.len()..]) {
                object.geometry.set_transformation(own_way);
            }
            shadow_due = true;
        }
        // The edited form's tiles coloured above, given to the card a few
        // milliseconds' worth a frame. A touch that changes most tiles of
        // a large lawn (one that digs it past its Max depth grows the slope
        // all round it) gave the card every brick in one frame: 58 ms for
        // the Blades lawn 600 by 480 and 120 for the one 1000 by 800. Given
        // a part a frame, the old bricks of the tiles not yet given show
        // for those few frames beside the new.
        if !own_waiting.is_empty() {
            lap!(Other);
            let from = now_ms();
            while let Some((key, drawn)) = own_waiting.pop_first() {
                own_bricks.geometry.set_tile(key, &drawn);
                if now_ms() - from > OWN_FILL_MS {
                    break;
                }
            }
            lap!(FillOwn);
            filled |= own_waiting.is_empty();
            shadow_due = true;
        }
        // The shadow map is redrawn only when the bricks have changed, not
        // every frame: turning the camera does not move a shadow. And
        // while something is being dragged, no more than thirty times a
        // second: each redrawing draws every brick once more, and a drag
        // changes the bricks at every frame. The shadows are then a frame
        // behind the bricks at most, and are right the moment the drag ends.
        if shadow_due && (!state.busy || now_ms() - shadow_at >= 1000.0 / 30.0) {
            (shadow_due, shadow_at) = (false, now_ms());
            lap!(Other);
            if let Some(t) = timing.as_mut() {
                t.card_begin(timing::Card::Shadow);
            }
            let casters: Vec<&dyn Geometry> = solid_sets(&own_bricks.geometry, &rest_bricks).map(|(set, _)| set).collect();
            if let Err(e) = sun.generate_shadow_map(2048, casters) {
                eprintln!("brickloft editor: no shadows this time: {e}");
            }
            if let Some(t) = timing.as_mut() {
                t.card_end();
            }
            lap!(Shadow);
        }
        // (what the shadows drew is not the scene's, and is not counted with it)
        if timing.is_some() {
            own_bricks.geometry.take_drawn();
            for (set, _) in &rest_bricks {
                set.geometry.take_drawn();
            }
        }
        let handles = if state.show_dots { state.handles() } else { Vec::new() };
        // (a placed brick's side dots are kept a few pixels across, so they are drawn again when the camera moves or turns)
        let faced = handles.iter().any(|(h, _)| matches!(h, Handle::Face(_)));
        if handles != shown_handles || first || (faced && (camera.position(), camera.view_direction()) != shown_eye) {
            shown_eye = (camera.position(), camera.view_direction());
            let mut instances = Instances::default();
            let mut colours = Vec::new();
            for (handle, at) in &handles {
                // A placed brick's side dots follow the size of their face, up to a most (see `State::face_dot`), but never
                // under 3 points in radius, from how many pixels a cell spans where the dot is, so that one far off can still be grabbed.
                let size = match handle {
                    Handle::Face(side) => {
                        let (from, to) = (camera.pixel_at_position(v(*at)), camera.pixel_at_position(v(*at) + camera.right_direction()));
                        let cell = (to.x - from.x).hypot(to.y - from.y);
                        state.face_dot(*side, 3.0 * frame.device_pixel_ratio as f64 / (cell as f64).max(1e-3)) as f32
                    }
                    _ => 0.7,
                };
                instances.transformations.push(Mat4::from_translation(v(*at)) * Mat4::from_scale(size));
                colours.push(match handle {
                    Handle::Move | Handle::Slide(_) | Handle::Spin(_) | Handle::Bricks => Srgba::new_opaque(250, 250, 250),
                    Handle::Point(_) => Srgba::new_opaque(255, 220, 60),
                    Handle::Pull(_) => Srgba::new_opaque(255, 140, 40),
                    Handle::Radius | Handle::Rise | Handle::Side(_) | Handle::Face(_) => Srgba::new_opaque(70, 230, 240),
                });
            }
            instances.colors = Some(colours);
            handle_mesh.geometry.set_instances(&instances);
            shown_handles = handles;
        }
        first = false;

        // what a copy or a report written behind the window came to, since the last frame (see `State::chore`)
        #[cfg(not(target_arch = "wasm32"))]
        let mut finished = state.poll_chores();
        #[cfg(not(target_arch = "wasm32"))]
        if asked.copy || copy_keyed {
            // what is picked: the form being edited, and any picked with it
            // (every brick, those of plants still waiting to be built among them)
            state.build_owed_now();
            let (bricks, forms) = state.copied();
            // (written behind the window, with a bar, if it is large: see `State::chore`)
            let name = format!("Copying {} bricks", bricks.len());
            finished.extend(state.chore(name, jobs::Cancel::Copy, move || brz::copy(&bricks, &forms)).map(|said| (jobs::Cancel::Copy, said)));
        }
        if asked.clear_reports {
            state.report_note = send::clear_reports();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if asked.report {
            // (the report builds the form again and measures it, behind the window as a copy is written)
            let spec = state.full_spec();
            let report = move || match brickloft_core::report::report(&spec) {
                Ok(text) => send::save_report(&text),
                Err(e) => format!("No report: {e}"),
            };
            finished.extend(state.chore("Writing the report".into(), jobs::Cancel::Report, report).map(|said| (jobs::Cancel::Report, said)));
        }
        #[cfg(not(target_arch = "wasm32"))]
        for (what, said) in finished {
            if what == jobs::Cancel::Copy {
                // Said over the view as well as in the panel: the keys give
                // no other sign that anything happened. A copy that worked
                // is said in passing; one that did not has to be read and
                // closed.
                if said.starts_with("Copied") {
                    state.toast = Some((said.clone(), None));
                } else {
                    state.alert = Some(("Not copied", said.clone()));
                }
            }
            state.report_note = said;
        }
        #[cfg(target_arch = "wasm32")]
        if asked.report {
            state.report_note = match brickloft_core::report::report(&state.full_spec()) {
                Ok(text) => send::save_report(&text),
                Err(e) => format!("No report: {e}"),
            };
        }

        let lights: [&dyn Light; 3] = [&ambient, &sun, &fill_light];
        // (a hidden editor's frame is drawn off the screen, at the size asked for: see `window::Canvas`)
        #[cfg(not(target_arch = "wasm32"))]
        let screen = canvas.as_ref().map_or_else(|| frame.screen(), window::Canvas::target);
        #[cfg(target_arch = "wasm32")]
        let screen = frame.screen();
        lap!(Other);
        if let Some(t) = timing.as_mut() {
            t.card_begin(timing::Card::Scene);
        }
        screen.clear(ClearState::color_and_depth(0.17, 0.19, 0.23, 1.0, 1.0));
        screen.render(&camera, &ground, &lights);
        screen.render(&camera, rest_bricks.iter().map(|(set, _)| set).filter(|set| set.geometry.count() > 0), &lights);
        if let Some((_, mesh)) = carried_mesh.as_ref().filter(|m| m.1.geometry.instance_count() > 0 && state.carried.is_some()) {
            screen.render(&camera, mesh, &lights);
        }
        if own_bricks.geometry.count() > 0 {
            screen.render(&camera, &own_bricks, &lights);
        }
        screen.render(&camera, water_meshes.iter().filter(|m| m.geometry.instance_count() > 0), &[]);
        screen.render(&camera, ghost_meshes.iter().filter(|m| m.geometry.instance_count() > 0), &[]);
        if let Some((middle, wide)) = state.rings().filter(|_| state.show_rings) {
            // the ring's mesh lies about z, one wide: turned to face its axis and grown to clear the form
            let faces = [Mat4::from_angle_y(degrees(90.0)), Mat4::from_angle_x(degrees(90.0)), Mat4::identity()];
            for (ring, face) in rings.iter_mut().zip(faces) {
                ring.set_transformation(Mat4::from_translation(v(middle)) * face * Mat4::from_scale(wide as f32));
            }
            screen.render(&camera, &rings, &lights);
        }
        if let Some((middle, reach)) = state.gizmo().filter(|_| state.show_arrows) {
            // the arrow's mesh lies along x, one long: turned to its axis and stretched to its length
            let turns = [Mat4::identity(), Mat4::from_angle_z(degrees(90.0)), Mat4::from_angle_y(degrees(-90.0))];
            for ((arrow, turn), length) in arrows.iter_mut().zip(turns).zip(reach) {
                // (as thick as suits its length, so that a small one is not a blob)
                let thick = (length as f32 / 10.0).clamp(0.12, 0.6);
                arrow.set_transformation(Mat4::from_translation(v(middle)) * turn * Mat4::from_nonuniform_scale(length as f32, thick, thick));
            }
            screen.render(&camera, &arrows, &lights);
        }
        screen.render(&camera, &handle_mesh, &lights);
        if let Some(t) = timing.as_mut() {
            t.card_end();
            t.lap(timing::Stage::Scene);
            // What was drawn: each form's bricks as its set counted them.
            for set in std::iter::once(&own_bricks).chain(rest_bricks.iter().map(|(set, _)| set)) {
                let [instances, triangles, calls] = set.geometry.take_drawn();
                t.drawn(instances, triangles, calls);
            }
            t.bricks(own_bricks.geometry.count() as u64, rest_bricks.iter().map(|(set, _)| set.geometry.count() as u64).chain(water_meshes.iter().map(|m| m.geometry.instance_count() as u64)).sum());
            lap!(Other);
        }
        // the button is in the panel, so its picture has the panel in it
        let shot = shot_keyed.or(asked.screenshot.then_some(true));
        // Read back from the frame as drawn so far, before the window shows
        // it. The alternative, asking Windows for a picture of the window,
        // is one more system interface and cannot leave the panel out.
        // https://docs.rs/three-d/latest/three_d/core/render_target/struct.RenderTarget.html#method.read_color
        // (and to Claude, if it asked for the view without the panel: see below)
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(server) = claude.as_mut().filter(|server| server.wants_picture(false) && state.flight.is_empty()) {
            server.give_picture(false, frame.viewport.width, frame.viewport.height, &screen.read_color());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if shot == Some(false) {
            state.toast = Some((send::save_screenshot(frame.viewport.width, frame.viewport.height, &screen.read_color()), None));
        }
        // A GIF recording (see `gif`) is started or stopped here, and takes
        // its pictures as a screenshot does: of the view before the panel is
        // drawn, or below of the window with it.
        #[cfg(not(target_arch = "wasm32"))]
        let gif_at = now_ms();
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(gif::Said::Failed(why)) = gif_keyed.or(asked.gif.then_some(true)).and_then(|panel| state.gif.toggle(panel, gif_at)) {
                state.alert = Some(("Not recording", why));
            }
            if state.gif.wants(false, gif_at) {
                state.gif.give(frame.viewport.width, frame.viewport.height, || screen.read_color(), gif_at);
            }
        }
        lap!(Other);
        if let Some(t) = timing.as_mut() {
            t.card_begin(timing::Card::Egui);
        }
        if let Err(e) = screen.write(|| gui.render()) {
            // the panel failing to draw should not take the view down with it
            eprintln!("brickloft editor: could not draw the panel: {e}");
        }
        if let Some(t) = timing.as_mut() {
            t.card_end();
            t.lap(timing::Stage::Egui);
            // (a touch is on the screen once the bricks it asked for have been given to the card and drawn)
            #[cfg(not(target_arch = "wasm32"))]
            if filled && t.touch_waiting() && state.built_as_asked() {
                t.shown();
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if shot == Some(true) {
            state.toast = Some((send::save_screenshot(frame.viewport.width, frame.viewport.height, &screen.read_color()), None));
        }
        // and to Claude, if it has asked to see the window: once the camera
        // has got to where it was sent, not from somewhere on the way
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(server) = claude.as_mut().filter(|server| server.wants_picture(true) && state.flight.is_empty()) {
            server.give_picture(true, frame.viewport.width, frame.viewport.height, &screen.read_color());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if state.gif.wants(true, gif_at) {
                state.gif.give(frame.viewport.width, frame.viewport.height, || screen.read_color(), gif_at);
            }
            match state.gif.poll(gif_at) {
                Some(gif::Said::Done(said)) => state.toast = Some((said, None)),
                Some(gif::Said::Failed(why)) => state.alert = Some(("Recording", why)),
                None => {}
            }
            // the mark of a recording, drawn last: after every picture of
            // the window has been read back, so that it is in none of them
            if let Some(status) = state.gif.status(gif_at) {
                gif_mark.get_or_insert_with(|| gif::Mark::new(&context)).draw(&screen, frame.accumulated_time, frame.viewport, frame.device_pixel_ratio, &status);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (shot, filled);
        if let Some(t) = timing.as_mut() {
            t.end();
        }
        FrameOutput::default()
    });
}
