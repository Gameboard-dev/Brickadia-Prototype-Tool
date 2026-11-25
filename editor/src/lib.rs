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
pub mod given;
pub mod icon;
#[cfg(not(target_arch = "wasm32"))]
pub mod image_file;
#[cfg(not(target_arch = "wasm32"))]
pub mod generator;
pub mod import;
pub mod jobs;
pub mod launch;
pub mod material;
#[cfg(not(target_arch = "wasm32"))]
pub mod memory;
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
#[cfg(not(target_arch = "wasm32"))]
pub mod rest;
pub mod eyedropper;
pub mod ruler;
pub mod turn_cube;
pub mod send;
pub mod settings;
pub mod shown;
pub mod state;
pub mod store;
#[cfg(not(target_arch = "wasm32"))]
pub mod window;
#[cfg(not(target_arch = "wasm32"))]
pub mod world;
pub mod through;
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
/// `render::gl`; Vulkan needs no window to draw off the screen). The usual way to have OpenGL with no window at all,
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
        Some([w, h]) => Ok(window::Desk::new(winit_window, event_loop).hidden(w, h)),
        None => {
            winit_window.focus_window();
            Ok(window::Desk::new(winit_window, event_loop))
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

/// How long a frame gives tiles to the card, in ms, past the first group
/// of them (see where `visible` is emptied): a sixth of a frame at 60 a
/// second, about 130,000 bricks at the 45 ns a brick it was measured at.
const OWN_FILL_MS: f64 = 6.0;

/// And how many bytes of solid bricks it gives at most, past the first
/// group: the same budget, counted in what reaches the card. A driver that
/// works on a thread of its own, as NVIDIA's OpenGL driver does, returns
/// from each write before it is done, so the window's clock sees bricks
/// sorted and handed over and not their uploads: a frame of the planted
/// landscape 2,000 by 400 gave up to 170,000 bricks in its 6 ms. 6 MiB is
/// the 130,000 bricks above at OpenGL's 41 bytes a brick (corner, size,
/// colour and form, and its bits), and at most 196,000 at Vulkan's 32. What
/// is over waits, in order, for the next frames (docs/performance.md,
/// "OpenGL's stall while plants arrive").
const OWN_FILL_BYTES: u64 = 6 << 20;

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
    let (form, claude) = (launch.form, launch.claude);
    #[cfg(not(target_arch = "wasm32"))]
    let hidden = launch.hidden;

    // Brickadia's up is Z, so the camera's is too
    let mut camera = Camera::new_perspective(window.viewport(), vec3(22.0, -42.0, 26.0), vec3(0.0, 0.0, 6.0), vec3(0.0, 0.0, 1.0), degrees(45.0), 0.5, 4000.0);
    let mut controls = camera::Controls::new(&camera);
    // The panel, laid out by egui each frame and painted by the renderer (see `render::panel`).
    let mut gui = render::panel::Panel::default();
    // Which renderer draws the view, and why, for the panel (see `render::choose`).
    // (the card's memory, where Vulkan is asked about it, for the ceiling on a landscape's plants: see `memory`)
    let mut card_memory = None;
    let chosen = render::choose(launch.renderer, cfg!(target_arch = "wasm32"), render::VULKAN_READY, render::VULKAN_DEFAULT, || {
        let offer = render::probe();
        card_memory = offer.as_ref().ok().map(|offer| offer.memory);
        offer
    });
    let (renderer, chosen) = open_renderer(&window, chosen);
    // The other forms' solid bricks: a set for each form, drawn as the
    // form being edited is (see `bricks`), its grid's turn one matrix for
    // the whole form and its bricks kept by tile, so that a change to one
    // form gives the card only the tiles it changed. They were three-d's
    // `InstancedMesh`, one for each shape holding every form's bricks, a
    // matrix a brick: making the Blades lawn 1000 by 800 one of them, when
    // another form became the one edited, took one frame 393 ms, and each
    // arrival of a large union's join 37 to 47 ms (docs/performance.md).
    // Here, the tiles each was last given (see `tiles`).
    let mut rest_tiles: Vec<tiles::Tiles> = Vec::new();
    // each other form's water and its bricks seen through by their alpha, as last made (see `stale_rest`),
    // with each one's box and key for the faces glass of its colour hides (see `faces::seen_bits`)
    type SeenKept = (Vec<render::Seen>, Vec<(faces::Boxed, u64)>);
    let (mut rest_wet, mut rest_clear): (Vec<SeenKept>, Vec<SeenKept>) = (Vec::new(), Vec::new());
    let mut own_tiles = tiles::Tiles::default();
    // Every form's parts on grids of their own (a curved wall's segments,
    // see `brickloft_core::curved`), each drawn as a set after the forms'
    // own sets: what they were drawn from (each form's number, its build,
    // its paint and whether it is picked), how many forms' sets came
    // before them, each part's form and grid, and its tiles.
    type TurnedFrom = Vec<(usize, usize, paint::Paint, bool)>;
    let mut turned_from: Option<(TurnedFrom, usize)> = None;
    let mut turned_sets: Vec<(usize, Mat4, tiles::Tiles)> = Vec::new();
    // The form of each set a click may land on: a form's own set is its
    // number, and a part on a grid of its own is its form's (see `turned_sets`).
    let owner_of = |set: usize, others: usize, turned: &[(usize, Mat4, tiles::Tiles)]| if set <= others { set } else { turned.get(set - others - 1).map_or(0, |t| t.0) };
    // The form being edited as built, kept by tile, and coloured a tile
    // at a time where its colours go by each brick alone (see
    // `tiles::Parts`): what it was last coloured by, and the bricks of
    // each tile that are seen through, which are drawn with the water's.
    // It is in `own_tiles` where they do not (forms joined, placed bricks).
    let mut own_parts = tiles::Parts::default();
    let mut own_painted_by: Option<state::Painter> = None;
    let mut own_through: std::collections::BTreeMap<tiles::Key, Vec<(brickloft_core::shapes::CellBrick, Option<paint::Rgba>)>> = std::collections::BTreeMap::new();
    // The bricks seen through of the form being edited's drawing (see
    // `state::Drawing`) last laid as its water, and that water: while a
    // drawing gives the same list again by the same water, its layers are
    // as they were (a lawn's water while waves of plants cut its ground:
    // 20 to 60 ms a wave to lay again; waves40).
    type OwnSeen = (std::sync::Arc<Vec<(brickloft_core::shapes::CellBrick, Option<paint::Rgba>)>>, Option<(paint::Rgba, u8)>);
    let mut own_seen_laid: Option<OwnSeen> = None;
    // Every set's tiles go to the card through this, which works out the
    // faces of their bricks that can be seen on a thread of its own and
    // hands each tile back with them, to be given to the card a few
    // milliseconds' worth a frame (see `shown`, and where they are given).
    let mut visible = shown::Shown::new();
    // what each set was last made from
    let mut shown_from: [Option<Vec<state::DrawnFrom>>; 2] = [None, None];
    // The bricks of a form that is taken away from others (`State::ghosts`):
    // none of them is built, and with nothing drawn there would be nothing
    // to see of the form, or to take hold of, but its dots. They are drawn
    // as tinted glass, unlit, so the hole shows through its own form. The
    // meshes are a second set and not more instances of the first: a mesh
    // is drawn with one material, and glass is drawn after everything solid.
    // drawn as glass: whether any are, so that a workspace with none left need not say so again
    let mut ghosts_shown = false;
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
    let mut shown_gap = f64::NAN;

    let mut state = State::new();
    // which renderer draws the view, and why, for the panel (see `render::choose`)
    state.renderer_line = chosen.line();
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
    // (and the most bricks a landscape's plants may be: --most-plant-bricks, else Most plant bricks as kept, else this computer's; a browser page keeps the fixed one `State::new` gives)
    #[cfg(not(target_arch = "wasm32"))]
    {
        (state.most_plant_bricks, state.plant_bricks_own) = memory::at_start(launch.most_plant_bricks, kept.get(state::PLANT_BRICKS_KEPT_AS), memory::installed(), card_memory);
        state.plant_bricks_by_launch = launch.most_plant_bricks.is_some();
        // (and the Longest recording as kept; a saved GIF goes on the clipboard too, except from a hidden editor, which an agent or a test runs beside the person at the desk)
        if let Some(minutes) = kept.get(gif::LONGEST_KEPT_AS).and_then(|n| n.parse::<f64>().ok()) {
            state.gif.set_longest(minutes);
        }
        state.gif.clipboard = !launch.hidden;
        // (and whether to rest in the background: --rest-in-background, else as kept; a hidden editor only when asked at launch, see `rest`)
        state.rest_in_background = rest::at_start(launch.rest_in_background, kept.get(rest::KEPT_AS).filter(|_| !launch.hidden));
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
    // The brick carried from the palette is drawn where it would land as the
    // bricks are drawn, lit and in its colour (see `palette::carry`): where
    // it was last worked out for, the brick and the pointer
    let mut carried_at: Option<(u16, egui::Pos2)> = None;
    let mut dragging: Option<Handle> = None;
    // R held (see `state::turning`): when it went down, and the face of the
    // cube the cursor chooses once it has been held long enough to be a hold
    let mut r_held: Option<(f64, Option<usize>)> = None;
    // where the cursor last was over the window, for the face R held chooses
    let mut pointer: Option<PhysicalPoint> = None;
    let mut shown_handles: Vec<(Handle, DVec3)> = Vec::new();
    let mut shown_guides: Vec<DVec3> = Vec::new();
    let mut shown_eye = (Vec3::zero(), Vec3::zero());
    let mut first = true;
    let mut shown_scene = state.scene;
    // whether the shadows are of bricks that have since changed, and when they were last cast
    let (mut shadow_due, mut shadow_at) = (false, f64::NEG_INFINITY);

    // the mark shown while a GIF is recorded, made when the first recording starts
    #[cfg(not(target_arch = "wasm32"))]
    let mut gif_mark: Option<gif::Mark> = None;

    // mesh files dropped on the window, opened as the frame begins (see `State::drop_mesh`)
    #[cfg(not(target_arch = "wasm32"))]
    let dropped = window.dropped();
    // Where each frame's time goes, written to the file BRICKLOFT_FRAME_TIMES names, and nothing when it names none (see `timing`).
    let mut timing = timing::Timing::from_env();
    let body = move |mut frame: render::Frame, renderer: &mut dyn render::Renderer| -> render::Ended {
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
        if let Some((step, numpad)) = claude.as_mut().and_then(|server| server.next_pointer(frame.viewport.height)) {
            // (a key of the number pad is told apart as the window's are: see `render::Frame::numpad`)
            if let (true, Event::KeyPress { kind, .. }) = (numpad, &step) {
                frame.numpad.push(*kind);
            }
            frame.events.push(step);
        }
        let mut asked = panel::Asked::default();
        gui.update(&mut frame.events, frame.accumulated_time, frame.viewport, frame.device_pixel_ratio, |ui| {
            asked = panel::show(ui, &mut state);
            // Here with the panel's own changes, before the frame's change is
            // noted, and not noted first as a button's is: a slid height is
            // then one step to undo when the slider is let go, as any
            // slider's change is, the last pixel of the slide among it.
            if let Some(height) = asked.pillar_height {
                state.set_arch_pillar_height(height);
            }
            // (a cross for the pointer while the eyedropper waits for a click on a brick)
            if eyedropper::waiting(ui.ctx()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            // (the cube R held chooses a face of, over the view: see `turn_cube`)
            if let Some((_, Some(face))) = r_held {
                turn_cube::draw(ui, &camera, frame.device_pixel_ratio, state.panel_right, &state, face);
            }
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
                    if let Some(render::Hit::Handle(n)) = renderer.pick(&camera, *position, render::Among::Handles) {
                        if let Some((Handle::Pull(which), _)) = shown_handles.get(n) {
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
                // The eyedropper waiting (see `eyedropper`): a click on a brick gives
                // the colour that asked the brick's colour, and does nothing else
                Event::MousePress { button: MouseButton::Left, position, handled, .. } if !*handled && eyedropper::waiting(gui.context()) => {
                    let dir = camera.view_direction_at_pixel(*position);
                    let colour = match renderer.pick(&camera, *position, render::Among::Bricks { ghosts: false }) {
                        Some(render::Hit::Brick { form, at }) => state.colour_at(owner_of(form, state.others.len(), &turned_sets), d(at), d(dir)),
                        _ => None,
                    };
                    match colour {
                        Some(colour) => {
                            eyedropper::give(gui.context(), colour);
                        }
                        None => state.toast = Some(("No colour there: click a brick to take its colour, or press Escape.".into(), None)),
                    }
                    *handled = true;
                }
                Event::MousePress { button: MouseButton::Left, position, modifiers, handled, .. } if !*handled => {
                    if let Some(render::Hit::Handle(n)) = renderer.pick(&camera, *position, render::Among::Handles) {
                        dragging = shown_handles.get(n).map(|h| h.0);
                        *handled = dragging.is_some();
                        // (a river's or a pond's point clicked is chosen, its line drawn, before it is dragged at all: see `State::guide_dots`)
                        if let Some(Handle::Pull(which)) = dragging {
                            state.choose_touch(which);
                        }
                        // (with Shift, a size dot scales the whole form: see `state::scale`)
                        if let (Some(handle), true) = (dragging, modifiers.shift) {
                            state.hold_uniform(handle);
                        }
                    }
                    // then the arrows, which move the form along one axis
                    if dragging.is_none() && state.show_arrows && state.gizmo().is_some() {
                        if let Some(render::Hit::Axis(axis)) = renderer.pick(&camera, *position, render::Among::Arrows) {
                            let (origin, dir) = (camera.position_at_pixel(*position), camera.view_direction_at_pixel(*position));
                            if axis < 3 && state.hold_arrow(axis, d(origin), d(dir)) {
                                dragging = Some(Handle::Slide(axis));
                                *handled = true;
                            }
                        }
                    }
                    // then the rings: dragging one round turns the form's grid about its axis
                    if dragging.is_none() && !*handled && state.show_rings && state.rings().is_some() {
                        if let Some(render::Hit::Axis(axis)) = renderer.pick(&camera, *position, render::Among::Rings) {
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
                        // (a form that is taken away is taken hold of by its glass, whichever of it or the bricks round its hole is nearer)
                        if let Some(render::Hit::Brick { form, at }) = renderer.pick(&camera, *position, render::Among::Bricks { ghosts: true }) {
                            // (a part on a grid of its own is its form's: see `turned_sets`)
                            let form = owner_of(form, state.others.len(), &turned_sets);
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
                                dragging = state.add_pull(d(at));
                            } else if placed {
                                if form > 0 {
                                    state.activate(form - 1);
                                }
                                let towards = d(camera.view_direction_at_pixel(*position));
                                if state.click_brick(d(at), towards, modifiers.shift) == Some(true) && !modifiers.shift {
                                    dragging = Some(Handle::Bricks);
                                }
                            } else if modifiers.shift && form > 0 {
                                // with Shift, another form is picked as well as the one being edited, or let go
                                state.toggle_pick(form - 1);
                            } else {
                                if form > 0 {
                                    state.activate(form - 1);
                                }
                                state.take_hold(d(at));
                                dragging = Some(Handle::Move);
                            }
                            *handled = true;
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
                    // (and a whole form scaled with Shift is left as scaled: a search for the best fit of its one dot would change one of its sizes alone)
                    let scaled = state.uniform.take().is_some();
                    // a form only moved is the same form: there is no better fit to look for
                    let let_go = dragging.take();
                    // (a spline stretched long is given dots along its long spans: see `State::fill_spline`)
                    if matches!(let_go, Some(Handle::Point(_))) {
                        state.fill_spline();
                    }
                    if let (Some(handle), true) = (let_go.filter(|h| !scaled && !matches!(h, Handle::Move | Handle::Slide(_) | Handle::Spin(_))), state.auto_best) {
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
            if let Event::MouseMotion { position, .. } = event {
                pointer = Some(*position);
            }
            // R let go: a quarter turn if it was tapped, or held, the form
            // stood with its top to the face chosen (see `state::turning`);
            // one step to undo either way
            if let Event::KeyRelease { kind: Key::R, .. } = event {
                if let Some((since, face)) = r_held.take() {
                    state.record();
                    if frame.accumulated_time - since < state::turning::HOLD_MS {
                        state.turn_upright(true);
                    } else if let Some(face) = face {
                        state.stand_towards(face);
                    }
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
                    // R, Brickadia's: tapped, a quarter turn clockwise seen from
                    // above; held, the top stood towards a face of a cube. Acted
                    // on when let go, above. (The key repeats while held: the
                    // first press is the one kept.) Escape lets go of a hold
                    // without turning.
                    Key::R if !held => {
                        r_held.get_or_insert((frame.accumulated_time, None));
                        true
                    }
                    Key::Escape if r_held.is_some() => {
                        r_held = None;
                        true
                    }
                    // (and lets go of the eyedropper, changing no colour)
                    Key::Escape if eyedropper::waiting(gui.context()) => {
                        eyedropper::cancel(gui.context());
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
        // Numpad 7 and 9, Brickadia's: a quarter turn clockwise or
        // anticlockwise seen from above, each one step to undo
        if !typing {
            for key in &frame.numpad {
                if let Key::Num7 | Key::Num9 = key {
                    state.record();
                    state.turn_upright(*key == Key::Num7);
                }
            }
        }
        // R held long enough to be a hold: the face of the cube the cursor chooses
        if let (Some((since, face)), Some(at)) = (r_held.as_mut(), pointer) {
            if frame.accumulated_time - *since >= state::turning::HOLD_MS {
                *face = state.stand_face(d(camera.position_at_pixel(at)), d(camera.view_direction_at_pixel(at)));
            }
        }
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
                    return render::Ended::Quit;
                }
                // (a change over MCP, a touch of the brush among them, is timed until its bricks are drawn)
                if let Some(t) = timing.as_mut() {
                    t.called(&called);
                }
                if hidden && server.idle() > mcp::LEFT_BEHIND {
                    eprintln!("brickloft: a hidden editor has had no MCP request for {} minutes, so it closes itself.", mcp::LEFT_BEHIND.as_secs() / 60);
                    return render::Ended::Quit;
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
        if asked.level_feet {
            state.record();
            state.level_feet();
        }
        if asked.best {
            state.snap_best(None);
        }
        if asked.level {
            state.level();
        }
        // A brick from the palette carried over the view, shown where it
        // would land, and placed there when let go (see `palette::carry`):
        // where the ray through the pointer's pixel meets a brick, or else
        // the floor. (Not the brick carried, which is in none of these.)
        let others_now = state.others.len();
        let hit_at = |pixel: PhysicalPoint| match renderer.pick(&camera, pixel, render::Among::Bricks { ghosts: false }) {
            Some(render::Hit::Brick { form, at }) => Some((d(at), owner_of(form, others_now, &turned_sets))),
            _ => None,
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
        // (and the forms set down without bricks, a landscape's plants, are built behind it, many at once: see `State::build_owed`)
        // (an arch on legs among the others, whose ground has moved since it was built, is built again: see `State::settle_legs`)
        state.settle_legs();
        let rebuilt = state.build_owed() || rebuilt;
        // (a Randomize composed behind the window is made the landscape once it is done: see `State::begin_randomize`)
        #[cfg(not(target_arch = "wasm32"))]
        let rebuilt = state.poll_randomize() || rebuilt;
        // (a mesh file read behind the window is made a form once it has been: see `State::drop_mesh`)
        #[cfg(not(target_arch = "wasm32"))]
        let rebuilt = state.poll_opening() || rebuilt;
        // (and a picture file read behind the window is made the window's picture: see `State::drop_picture`)
        #[cfg(not(target_arch = "wasm32"))]
        let rebuilt = state.poll_picturing() || rebuilt;
        // (and a join put together behind the window is drawn once it has come: see `State::pieces`)
        #[cfg(not(target_arch = "wasm32"))]
        let rebuilt = state.poll_join() || rebuilt;
        // (and a picture the generator has finished is given to its window: see `State::poll_generation`)
        #[cfg(not(target_arch = "wasm32"))]
        let rebuilt = state.poll_generation() || rebuilt;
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
            renderer.set_floor(Mat4::from_translation(vec3(0.0, 0.0, at - 0.02)));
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
            renderer.set_carried(carried.map(|(cell, ..)| brickloft_core::special::look(&cell)), carried.filter(|c| c.3).map(|(_, at, [r, g, b, _], _)| (at, [r, g, b])));
            if !ghosts.is_empty() || !outlined.is_empty() || carried.is_some() || ghosts_shown {
                let mut sorted: Vec<render::Seen> = Vec::new();
                let larger = Mat4::from_translation(vec3(0.5, 0.5, 0.5)) * Mat4::from_scale(1.06) * Mat4::from_translation(vec3(-0.5, -0.5, -0.5));
                // (each brick in the boxes it is drawn as: one for most, a composed plate's parts for one of those)
                for (b, place) in &outlined {
                    let at = grids.first().copied().flatten().unwrap_or(Mat4::identity()) * on_lattice(b, *place) * larger;
                    brickloft_core::special::each_drawn(b, |look, lo, size| {
                        sorted.push(render::Seen { look, at: within(at, lo, size), colour: [90, 200, 255, 110], form: 0, bits: faces::ALL });
                    });
                }
                if let Some((cell, at, _, room)) = carried {
                    sorted.push(render::Seen { look: brickloft_core::special::look(&cell), at: at * larger, colour: if room { [255, 255, 255, 70] } else { [235, 70, 60, 150] }, form: 0, bits: faces::ALL });
                }
                for (b, form, place) in &ghosts {
                    let at = match grids.get(*form).copied().flatten() {
                        Some(turn) => turn * on_lattice(b, *place),
                        None => on_lattice(b, *place),
                    };
                    brickloft_core::special::each_drawn(b, |look, lo, size| {
                        // red, as what is taken away; fainter for a form that is not the one being edited
                        sorted.push(render::Seen { look, at: within(at, lo, size), colour: [235, 90, 70, if *form == 0 { 90 } else { 45 }], form: *form, bits: faces::ALL });
                    });
                }
                renderer.set_seen(render::Layer::Ghosts, &sorted);
                ghosts_shown = !sorted.is_empty();
            }
            // Each form's parts on grids of their own (see `turned_sets`):
            // made again only when a form with any was built again, painted
            // or picked, or the forms became more or fewer, which moves the
            // sets after theirs. What the last made gave is taken back here,
            // before the forms' own sets change below, by the numbers its
            // sets had.
            let turned_now: TurnedFrom = std::iter::once((&state.built, &state.paint, true))
                .chain(state.others.iter().map(|o| (&o.built, &o.paint, o.picked)))
                .enumerate()
                .filter(|(_, f)| !f.0.turned.is_empty())
                .map(|(n, (built, paint, picked))| (n, std::sync::Arc::as_ptr(built) as usize, paint.clone(), picked))
                .collect();
            let turned_fresh = turned_from.as_ref().is_none_or(|(from, before)| *from != turned_now || *before != state.others.len());
            if turned_fresh {
                if let Some((_, before)) = &turned_from {
                    for (k, (_, _, tiles)) in turned_sets.iter().enumerate() {
                        for key in tiles.keys() {
                            visible.tile(before + 1 + k, *key, Vec::new());
                        }
                    }
                }
                let picked = state.picked();
                turned_sets = state
                    .turned_painted()
                    .into_iter()
                    .map(|part| {
                        // (coloured as the form's own bricks are: see `state::drawn_colour`)
                        let dim = (part.form != 0).then(|| picked.get(part.form).copied().unwrap_or(false));
                        let drawn: Vec<tiles::Drawn> = part.bricks.iter().map(|(b, colour)| (*b, state::drawn_colour(*colour, dim), [false; 3])).collect();
                        let mut tiles = tiles::Tiles::default();
                        tiles.take(drawn.into_iter());
                        let [x, y, z] = part.turn.map(|c| vec3(c[0] as f32, c[1] as f32, c[2] as f32));
                        let at = vec3(part.at[0] as f32, part.at[1] as f32, part.at[2] as f32);
                        (part.form, Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), at.extend(1.0)), tiles)
                    })
                    .collect();
                turned_from = Some((turned_now, state.others.len()));
            }
            // The form being edited is drawn from where it stands: its
            // bricks are placed as if it stood at the origin of a level
            // grid, and its whole set is then moved there and turned.
            let stands = vec3(state.place[0] as f32 / 2.0, state.place[1] as f32 / 2.0, state.place[2] as f32 / 2.0);
            let own_way = grids.first().copied().flatten().unwrap_or(Mat4::identity()) * Mat4::from_translation(stands);
            let (own_from, rest_from) = state.drawn_from();
            // (each other form apart: of a lawn and its 770 plants, a plant arriving changes the lawn's bricks and its own, and no other's; see `State::prints`)
            let stale_rest: Vec<bool> = rest_from.iter().enumerate().map(|(n, now)| shown_from[0].as_ref().and_then(|shown| shown.get(n)) != Some(now)).collect();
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
                // (and a form coloured and sorted into tiles on its join's thread is not coloured here: see `state::Drawing`)
                let (bricks, drawings) = state.painted_of(&|form| if form == 0 { stale[1] && painter.is_none() } else { stale_rest[form - 1] });
                // (the form being edited's bricks and the others' apart: the list is in form order, that one first)
                let own_end = bricks.partition_point(|b| b.2 == 0);
                debug_assert!(bricks[own_end..].iter().all(|b| b.2 != 0), "the bricks are in form order");
                let own_bricks = &bricks[..own_end];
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
                    let (mut wet, mut clear): (SeenKept, SeenKept) = Default::default();
                    // (each other form's solid bricks, as its set is given them: see `rest_bricks`)
                    let mut rest_drawn: Vec<Vec<tiles::Drawn>> = vec![Vec::new(); if own { 0 } else { state.others.len() }];
                    // (and its water and bricks seen through, kept for it until it changes; those of the forms made again cleared)
                    // (whether any of those was or is seen through: a plant arriving among a lawn's 770 has none, and the
                    // layers it would give the card again, and the faces hidden in them, are as they were; see below)
                    let mut seen_changed = false;
                    // (the form being edited's water as last laid, if its drawing's bricks seen through are those, by the same water: see `own_seen_laid`)
                    let own_seen = drawings[0].as_ref().filter(|_| own && painter.is_none()).map(|d| (d.seen.clone(), waters.first().copied().flatten()));
                    let own_seen_same = own_seen.as_ref().zip(own_seen_laid.as_ref()).is_some_and(|(now, laid)| std::sync::Arc::ptr_eq(&now.0, &laid.0) && now.1 == laid.1);
                    if own {
                        own_seen_laid = own_seen;
                    }
                    if !own {
                        for kept in [&mut rest_wet, &mut rest_clear] {
                            seen_changed |= kept.iter().skip(state.others.len()).any(|seen| !seen.0.is_empty());
                            kept.resize_with(state.others.len(), Default::default);
                            for (seen, _) in kept.iter_mut().zip(&stale_rest).filter(|(_, stale)| **stale) {
                                seen_changed |= !seen.0.is_empty();
                                seen.0.clear();
                                seen.1.clear();
                            }
                        }
                    }
                    // The form being edited, coloured a tile at a time: the
                    // tiles whose bricks as built changed (see `tiles::Parts`),
                    // and every tile where the colouring did.
                    if let Some(painter) = painter.as_ref().filter(|_| own) {
                        // (from the other way, what it gave the card is taken back)
                        for key in own_tiles.keys() {
                            visible.tile(0, *key, Vec::new());
                        }
                        own_tiles = tiles::Tiles::default();
                        let fresh = own_painted_by.as_ref() != Some(painter);
                        let changed = own_parts.take(&state.built.bricks, &state.built.shades, fresh);
                        own_painted_by = Some(painter.clone());
                        lap!(Take);
                        for key in &changed.gone {
                            visible.tile(0, *key, Vec::new());
                            own_through.remove(key);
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
                            visible.tile(0, *key, drawn);
                            if through.is_empty() {
                                own_through.remove(key);
                            } else {
                                own_through.insert(*key, through);
                            }
                        }
                        lap!(Painted);
                    } else if own {
                        for key in own_parts.keys() {
                            visible.tile(0, *key, Vec::new());
                        }
                        (own_parts, own_painted_by) = (tiles::Parts::default(), None);
                        own_through.clear();
                    }
                    // (the bricks seen through of a form coloured a tile at a time are those its tiles keep)
                    let kept_through = own_through.values().flatten().filter(|_| own && painter.is_some()).map(|(b, colour)| (*b, *colour, 0, state.place));
                    // (and those of a form drawn on its join's thread, which are in its drawing and not among the bricks)
                    let place_of = |form: usize| if form == 0 { state.place } else { state.others[form - 1].place };
                    let drawn_through = drawings.iter().enumerate().filter(|(form, _)| (*form == 0) == own && !own_seen_same).flat_map(|(form, d)| d.iter().flat_map(move |d| d.seen.iter().map(move |(b, colour)| (*b, *colour, form, place_of(form)))));
                    for (b, colour, form, place) in (if own { own_bricks } else { &bricks[own_end..] }).iter().copied().chain(kept_through).chain(drawn_through) {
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
                                let stands = state.others[*form - 1].place;
                                drawn.push((*b, state::drawn_colour(*colour, Some(picked.get(*form).copied().unwrap_or(false))), [0, 1, 2].map(|k| place[k] - stands[k] == 1)));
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
                        // (its box in half cells, and what covers it: bricks of its colour and alpha, on its form's grid where that is turned; see `faces::seen_bits`)
                        let low = [0, 1, 2].map(|k| 2 * b.min[k] + place[k]);
                        let boxed = ((low, [0, 1, 2].map(|k| low[k] + 2 * b.ext[k]), faces::fills(b)), u32::from_le_bytes([r, g, blue, how_solid]) as u64 | (grids.get(*form).copied().flatten().filter(|_| !own).map_or(0, |_| *form as u64 + 1) << 32));
                        let is_clear = colour.is_some_and(|c| c[3] < paint::OPAQUE);
                        // (a piece drawn in parts, a composed plate, is shown whole: `fills` takes it for cover nowhere)
                        let key = if b.special.is_none() { boxed.1 } else { faces::ALONE };
                        let (wet, clear) = if own { (&mut wet, &mut clear) } else { (&mut rest_wet[*form - 1], &mut rest_clear[*form - 1]) };
                        seen_changed = true;
                        brickloft_core::special::each_drawn(b, |look, lo, size| {
                            let into = if is_clear { &mut *clear } else { &mut *wet };
                            into.0.push(render::Seen { look, at: within(at, lo, size), colour: [r, g, blue, how_solid], form: *form, bits: faces::ALL });
                            into.1.push((boxed.0, key));
                        });
                    }
                    // (the other forms' layers whole, from what each kept, when any of them changed)
                    if !own && seen_changed {
                        let whole = |kept: &[SeenKept]| (kept.iter().flat_map(|k| k.0.iter().copied()).collect(), kept.iter().flat_map(|k| k.1.iter().copied()).collect());
                        (wet, clear) = (whole(&rest_wet), whole(&rest_clear));
                    }
                    // (the faces where glass meets glass of its colour, hidden: see `faces::seen_bits`; over the whole layer, since
                    // glass of one form hides the face it shares with another's; worked out on `shown`'s thread, and given to the card below when they come)
                    if (own && !own_seen_same) || seen_changed {
                        visible.seen(if own { render::Layer::WaterOwn } else { render::Layer::Water }, wet.0, wet.1);
                        visible.seen(if own { render::Layer::ClearOwn } else { render::Layer::Clear }, clear.0, clear.1);
                    }
                    lap!(Sets);
                    if !own {
                        // Each other form's set: the tiles whose bricks changed (see `tiles`), and where the form stands and how its grid is turned.
                        rest_tiles.truncate(rest_drawn.len());
                        rest_tiles.resize_with(rest_drawn.len(), tiles::Tiles::default);
                        // (and the parts on grids of their own after them: see `turned_sets`)
                        renderer.sets(rest_drawn.len() + turned_sets.len());
                        visible.sets(rest_drawn.len() + turned_sets.len());
                        for (n, (tiles, drawn)) in rest_tiles.iter_mut().zip(rest_drawn).enumerate() {
                            // (a form whose bricks are as they were keeps its tiles: none of its bricks were asked for)
                            if stale_rest[n] {
                                let changed = match &drawings[n + 1] {
                                    Some(drawing) => tiles.adopt(&drawing.solid),
                                    None => tiles.take(drawn.into_iter()),
                                };
                                for key in &changed.gone {
                                    visible.tile(n + 1, *key, Vec::new());
                                }
                                for key in &changed.now {
                                    visible.tile(n + 1, *key, tiles.shared(key));
                                }
                            }
                            let place = state.others[n].place;
                            let stands = vec3(place[0] as f32 / 2.0, place[1] as f32 / 2.0, place[2] as f32 / 2.0);
                            let grid = grids.get(n + 1).copied().flatten().unwrap_or(Mat4::identity()) * Mat4::from_translation(stands);
                            renderer.set_grid(n + 1, grid);
                            visible.grid(n + 1, grid);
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
                    let changed = match &drawings[0] {
                        Some(drawing) => own_tiles.adopt(&drawing.solid),
                        None => own_tiles.take(own_bricks.iter().filter(|b| seen(&b.1, 0).is_none()).map(|(b, colour, _, place)| (*b, state::drawn_colour(*colour, None), [0, 1, 2].map(|k| place[k] - state.place[k] == 1)))),
                    };
                    lap!(Take);
                    for key in &changed.gone {
                        visible.tile(0, *key, Vec::new());
                    }
                    for key in &changed.now {
                        visible.tile(0, *key, own_tiles.shared(key));
                    }
                    lap!(FillOwn);
                }
            }
            // (the edited form's water and its bricks seen through by their alpha with it)
            renderer.set_grid(0, own_way);
            visible.grid(0, own_way);
            // The parts on grids of their own: given to the card when made
            // again, and each moved where its form stands and turned with
            // its form's grid, then by its own (see `turned_sets`).
            let others = state.others.len();
            if turned_fresh {
                renderer.sets(others + turned_sets.len());
                visible.sets(others + turned_sets.len());
                for (k, (_, _, tiles)) in turned_sets.iter().enumerate() {
                    for key in tiles.keys() {
                        visible.tile(others + 1 + k, *key, tiles.shared(key));
                    }
                }
            }
            for (k, (form, part, _)) in turned_sets.iter().enumerate() {
                let place = if *form == 0 { state.place } else { state.others[*form - 1].place };
                let stands = vec3(place[0] as f32 / 2.0, place[1] as f32 / 2.0, place[2] as f32 / 2.0);
                let grid = grids.get(*form).copied().flatten().unwrap_or(Mat4::identity()) * Mat4::from_translation(stands) * *part;
                renderer.set_grid(others + 1 + k, grid);
                visible.grid(others + 1 + k, grid);
            }
            shadow_due = true;
        }
        // The tiles handed over above, or in a frame before, that have come
        // back with their visible-face bits (see `shown`), given to the card
        // a few milliseconds' worth a frame, a whole group at a time. A
        // touch that changes most tiles of a large lawn (one that digs it
        // past its Max depth grows the slope all round it) gave the card
        // every brick in one frame: 58 ms for the Blades lawn 600 by 480 and
        // 120 for the one 1000 by 800. Given a part a frame, the old bricks
        // of the tiles not yet given show for those few frames beside the new.
        let mut own_given = false;
        let from = now_ms();
        // (what was given outside this loop, a frame before, is not this frame's)
        let _ = renderer.uploaded();
        let mut bytes = 0;
        while let Some(group) = visible.next() {
            // (a group all of whose tiles were of a set since taken away)
            if group.is_empty() {
                continue;
            }
            lap!(Other);
            for ready in &group {
                renderer.set_tile_shown(ready.set, ready.key, &ready.bricks, &ready.bits);
                own_given |= ready.set == 0;
            }
            lap!(FillOwn);
            shadow_due = true;
            bytes += renderer.uploaded();
            if now_ms() - from > OWN_FILL_MS || bytes > OWN_FILL_BYTES {
                break;
            }
        }
        // (and the layers seen through whose faces hidden have come: see `shown`)
        for (layer, bricks) in visible.take_seen() {
            renderer.set_seen(layer, &bricks);
        }
        // (a touch is drawn once every tile it changed has been given)
        filled |= own_given && visible.all_given();
        // (and when nothing waits, a tile given new bits alone in which a brick is drawn not at all is given again without it: see `bricks`)
        if !own_given && !state.busy && visible.idle() {
            renderer.tidy();
        }
        // (the bricks with no face to show near the camera, whose faces are drawn there: see `given::NEAR`)
        for ready in visible.near(camera.position()) {
            renderer.set_tile_shown(ready.set, ready.key, &ready.bricks, &ready.bits);
            shadow_due = true;
        }

        // Resting in the background (see `rest`): everything above and below
        // goes on, but no shadows are cast and nothing is drawn or shown,
        // unless a picture is wanted of this frame, a recording's among them.
        #[cfg(not(target_arch = "wasm32"))]
        let rest = frame.background && state.rest_in_background && !(state.gif.recording() || gif_keyed.is_some() || asked.gif || shot_keyed.is_some() || asked.screenshot || claude.as_ref().is_some_and(|server| server.wants_picture(false) || server.wants_picture(true)));
        #[cfg(target_arch = "wasm32")]
        let rest = false;
        // The shadow map is redrawn only when the bricks have changed, not
        // every frame: turning the camera does not move a shadow. And
        // while something is being dragged, no more than thirty times a
        // second: each redrawing draws every brick once more, and a drag
        // changes the bricks at every frame. The shadows are then a frame
        // behind the bricks at most, and are right the moment the drag ends.
        if !rest && shadow_due &&(!state.busy || now_ms() - shadow_at >= 1000.0 / 30.0) {
            (shadow_due, shadow_at) = (false, now_ms());
            lap!(Other);
            if let Some(t) = timing.as_mut() {
                t.card_begin(timing::Card::Shadow, renderer.clock());
            }
            if let Err(e) = renderer.cast_shadows() {
                eprintln!("brickloft editor: no shadows this time: {e}");
            }
            if let Some(t) = timing.as_mut() {
                t.card_end(renderer.clock());
            }
            lap!(Shadow);
        }
        let handles = if state.show_dots { state.handles() } else { Vec::new() };
        // (and the line of the river or pond whose point was last dragged, as small dots that are not taken hold of: see `State::guide_dots`)
        let guides = if state.show_dots { state.guide_dots() } else { Vec::new() };
        // (a placed brick's side dots are kept a few pixels across, so they are drawn again when the camera moves or turns)
        let faced = handles.iter().any(|(h, _)| matches!(h, Handle::Face(_)));
        if handles != shown_handles || guides != shown_guides || first || (faced && (camera.position(), camera.view_direction()) != shown_eye) {
            shown_eye = (camera.position(), camera.view_direction());
            let mut shown = Vec::with_capacity(handles.len());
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
                let colour = match handle {
                    Handle::Move | Handle::Slide(_) | Handle::Spin(_) | Handle::Bricks => [250, 250, 250],
                    Handle::Point(_) => [255, 220, 60],
                    // (a river's or a pond's point blue, as its water: dragged over the ground and not up and down, see `State::drag_alone`)
                    Handle::Pull(i) if state.spec.pulls.get(*i).is_some_and(|(_, by)| brickloft_core::spec::is_shaped(*by)) => [60, 170, 255],
                    Handle::Pull(_) | Handle::Foliage => [255, 140, 40],
                    Handle::Radius | Handle::Rise | Handle::Side(_) | Handle::Face(_) => [70, 230, 240],
                };
                shown.push((Mat4::from_translation(v(*at)) * Mat4::from_scale(size), colour));
            }
            // (after the handles, so that a pick's number is still a handle's: one past them is none)
            shown.extend(guides.iter().map(|at| (Mat4::from_translation(v(*at)) * Mat4::from_scale(0.35), [150, 215, 255])));
            renderer.set_handles(&shown);
            (shown_handles, shown_guides) = (handles, guides);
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
            let turned = state.turned_copied();
            // (written behind the window, with a bar, if it is large: see `State::chore`)
            let name = format!("Copying {} bricks", bricks.len() + turned.iter().map(|part| part.bricks.len()).sum::<usize>());
            finished.extend(state.chore(name, jobs::Cancel::Copy, move || brz::copy(&bricks, &forms, &turned)).map(|said| (jobs::Cancel::Copy, said)));
        }
        // (the same bricks as a copy, saved as a world in the game's worlds folder: see `world`)
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((name, replace, raise)) = asked.world.take() {
            state.build_owed_now();
            let (bricks, forms) = state.copied();
            let turned = state.turned_copied();
            let job = format!("Saving {} bricks as a world", bricks.len() + turned.iter().map(|part| part.bricks.len()).sum::<usize>());
            finished.extend(state.chore(job, jobs::Cancel::World, move || world::save_named(&bricks, &forms, &turned, &name, replace, raise)).map(|said| (jobs::Cancel::World, said)));
        }
        if asked.clear_reports {
            state.report_note = send::clear_reports();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(kind) = asked.report {
            // (a cell-by-cell report builds the form again and measures it, behind the window as a copy is written; one of the settings only builds nothing, and is written at once)
            let spec = state.full_spec();
            let report = move || match send::report_text(kind, &spec) {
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
            if what == jobs::Cancel::World {
                // (as a copy is said; a world saved outside the game's
                // folder says so in the notice, and the note under its
                // name said it before: see `panel::world`)
                if said.starts_with("Saved") {
                    state.toast = Some((said.clone(), None));
                } else {
                    state.alert = Some(("Not saved as a world", said.clone()));
                }
            }
            state.report_note = said;
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(kind) = asked.report {
            state.report_note = match send::report_text(kind, &state.full_spec()) {
                Ok(text) => send::save_report(&text),
                Err(e) => format!("No report: {e}"),
            };
        }

        lap!(Other);
        if let Some(t) = timing.as_mut() {
            t.card_begin(timing::Card::Scene, renderer.clock());
        }
        // the ring's mesh lies about z, one wide: turned to face its axis and grown to clear the form
        let rings = state.rings().filter(|_| state.show_rings).map(|(middle, wide)| [Mat4::from_angle_y(degrees(90.0)), Mat4::from_angle_x(degrees(90.0)), Mat4::identity()].map(|face| Mat4::from_translation(v(middle)) * face * Mat4::from_scale(wide as f32)));
        // the arrow's mesh lies along x, one long: turned to its axis and stretched to its length
        let arrows = state.gizmo().filter(|_| state.show_arrows).map(|(middle, reach)| {
            let turns = [Mat4::identity(), Mat4::from_angle_z(degrees(90.0)), Mat4::from_angle_y(degrees(-90.0))];
            [0, 1, 2].map(|k| {
                let length = reach[k] as f32;
                // (as thick as suits its length, so that a small one is not a blob)
                let thick = (length / 10.0).clamp(0.12, 0.6);
                Mat4::from_translation(v(middle)) * turns[k] * Mat4::from_nonuniform_scale(length, thick, thick)
            })
        });
        if !rest {
            renderer.draw_scene(&camera, &render::Scene { rings, arrows, carried: state.carried.is_some() });
        }
        if let Some(t) = timing.as_mut().filter(|_| !rest) {
            t.card_end(renderer.clock());
            t.lap(timing::Stage::Scene);
            // What was drawn: each form's bricks as its set counted them.
            let counts = renderer.counts();
            t.drawn(counts.drawn[0], counts.drawn[1], counts.drawn[2]);
            t.bricks(counts.own, counts.others);
            lap!(Other);
        }
        // the button is in the panel, so its picture has the panel in it
        let shot = shot_keyed.or(asked.screenshot.then_some(true));
        // Read back from the frame as drawn so far, before the window shows
        // it. The alternative, asking Windows for a picture of the window,
        // is one more system interface and cannot leave the panel out.
        // (and to Claude, if it asked for the view without the panel: see below)
        // (a picture waits for the forms still being built behind the window, for a while: see `mcp::PICTURE_PATIENCE`)
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(server) = claude.as_mut() {
            // (a lawn being composed by Randomize among them, which it is made a landscape of)
            server.building = state.owed() + state.composing() as usize;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(server) = claude.as_mut().filter(|server| server.wants_picture(false) && state.flight.is_empty() && visible.idle()) {
            server.give_picture(false, frame.viewport.width, frame.viewport.height, &renderer.read_pixels());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if shot == Some(false) {
            state.toast = Some((send::save_screenshot(frame.viewport.width, frame.viewport.height, &renderer.read_pixels()), None));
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
                state.gif.give(frame.viewport.width, frame.viewport.height, || renderer.read_pixels(), gif_at);
            }
        }
        lap!(Other);
        if let Some(t) = timing.as_mut() {
            t.card_begin(timing::Card::Egui, renderer.clock());
        }
        // (left untaken while resting: its textures' changes are kept for the frame that paints it, see `render::panel::Panel::update`)
        if let Some(painted) = (!rest).then(|| gui.take()).flatten() {
            renderer.draw_egui(render::Egui::Panel, &painted);
        }
        if let Some(t) = timing.as_mut() {
            t.card_end(renderer.clock());
            t.lap(timing::Stage::Egui);
            // (a touch is on the screen once the bricks it asked for have been given to the card and drawn)
            #[cfg(not(target_arch = "wasm32"))]
            if filled && t.touch_waiting() && state.built_as_asked() {
                t.shown();
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if shot == Some(true) {
            state.toast = Some((send::save_screenshot(frame.viewport.width, frame.viewport.height, &renderer.read_pixels()), None));
        }
        // and to Claude, if it has asked to see the window: once the camera
        // has got to where it was sent, not from somewhere on the way
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(server) = claude.as_mut().filter(|server| server.wants_picture(true) && state.flight.is_empty() && visible.idle()) {
            server.give_picture(true, frame.viewport.width, frame.viewport.height, &renderer.read_pixels());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if state.gif.wants(true, gif_at) {
                state.gif.give(frame.viewport.width, frame.viewport.height, || renderer.read_pixels(), gif_at);
            }
            match state.gif.poll(gif_at) {
                Some(gif::Said::Done(said)) => state.toast = Some((said, None)),
                Some(gif::Said::Failed(why)) => state.alert = Some(("Recording", why)),
                None => {}
            }
            // the mark of a recording, drawn last: after every picture of
            // the window has been read back, so that it is in none of them
            if let Some(status) = state.gif.status(gif_at).filter(|_| !rest) {
                if let Some(painted) = gif_mark.get_or_insert_with(gif::Mark::default).draw(frame.accumulated_time, frame.viewport, frame.device_pixel_ratio, &status) {
                    renderer.draw_egui(render::Egui::Mark, &painted);
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (shot, filled);
        if let Some(t) = timing.as_mut() {
            t.end(renderer.clock());
        }
        if rest {
            state.frames_rested += 1;
            return render::Ended::Rested;
        }
        render::Ended::Drawn
    };
    #[cfg(not(target_arch = "wasm32"))]
    window.render_loop(renderer, body);
    // (a browser page's frames come from three-d's own window, as three-d's `FrameInput`)
    #[cfg(target_arch = "wasm32")]
    {
        let (mut renderer, mut body) = (renderer, body);
        window.render_loop(move |input| {
            let frame = render::Frame { events: input.events, elapsed_time: input.elapsed_time, accumulated_time: input.accumulated_time, viewport: input.viewport, device_pixel_ratio: input.device_pixel_ratio, numpad: Vec::new(), background: false };
            FrameOutput { exit: body(frame, renderer.as_mut()) == render::Ended::Quit, ..FrameOutput::default() }
        });
    }
}

/// The renderer `chosen` on the window, and the choice as it came out:
/// Vulkan, if it was chosen and opens, or else OpenGL, with the line in
/// the panel saying why Vulkan could not be had.
#[cfg(not(target_arch = "wasm32"))]
fn open_renderer(window: &window::Desk, chosen: render::Chosen) -> (Box<dyn render::Renderer>, render::Chosen) {
    let mut chosen = chosen;
    if chosen.kind == render::Kind::Vulkan {
        match render::vulkan::Vulkan::on_window(window.window(), window.hidden_size()) {
            Ok(vulkan) => return (Box::new(vulkan), chosen),
            Err(why) => chosen = render::Chosen { kind: render::Kind::Gl, why: format!("Vulkan would not open ({why})") },
        }
    }
    match render::gl::Gl::on_window(window.window(), window.hidden_size()) {
        Ok(gl) => (Box::new(gl), chosen),
        Err(e) => panic!("brickloft editor: could not open OpenGL on the window: {e}. A desktop with OpenGL 3.3 is needed."),
    }
}

#[cfg(target_arch = "wasm32")]
fn open_renderer(window: &Window, chosen: render::Chosen) -> (Box<dyn render::Renderer>, render::Chosen) {
    (Box::new(render::gl::Gl::in_browser(window.gl(), window.viewport())), chosen)
}
