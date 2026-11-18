//! The brick palette: every brick the editor can draw as an icon, in a bar
//! across the top of the view, to be dragged into the view and placed (see
//! `State::drop_brick`); and the panel's section for a Bricks form, its
//! mode, its bricks picked and their colour.
//!
//! # Where the palette is
//!
//! Over the view, whatever form is being edited, and not in the panel. It
//! was in the panel under the Form list, reached by choosing Bricks from
//! that list, and the user asked for single bricks to be placeable from
//! any form (2026-11-18). The panel scrolls and the bar does not, so the
//! bricks stay in reach however far down the panel has been read; and the
//! 36 bricks take two rows across the view, where the panel's width held
//! seven to a row.
//!
//! # How the icons are drawn
//!
//! Each icon is the brick's own mesh, the one the view draws it with
//! (`mesh::look_mesh`), at the size it is placed at, seen from above and to
//! one side as the view's camera starts, and painted by the panel as flat
//! shaded triangles: those facing away dropped, the rest drawn far to near
//! (the painter's algorithm, https://en.wikipedia.org/wiki/Painter%27s_algorithm),
//! each shaded by how squarely it faces a light. They are worked out once,
//! the first time the palette is opened, and kept.
//!
//! The other way was to render each brick with the view's own renderer into
//! a texture at start-up and hand the texture to the panel. The panel's
//! painter does not take a texture of the renderer's without reaching into
//! the graphics context both share, which three-d does not offer, and an
//! icon a few dozen pixels across needs no lighting or shadows: the mesh
//! drawn flat shows the true shape, the curve of a pole and the slope of a
//! wedge, at any scale of the screen and in the browser alike.

use crate::panel::{help, helped, in_order, told};
use crate::state::State;
use brickloft_core::bricks::{Brick, Material, CATALOGUE, MATERIALS};
use brickloft_core::DVec3;
use three_d::egui::{self, Color32, Pos2, Rect, Sense, Ui, Vec2};
use std::sync::OnceLock;

/// How wide an icon is, in points: small enough that the bar is two rows
/// across a view 900 points wide.
const ICON: f32 = 36.0;

/// An icon: its triangles, each three corners in a square from 0 to 1 and
/// a shade of grey.
type Drawn = Vec<([[f32; 2]; 3], u8)>;

/// A brick being dragged from the palette: its number in the catalogue.
#[derive(Clone, Copy)]
struct Carried(u16);

/// Every icon, in the catalogue's order.
fn icons() -> &'static [Drawn] {
    static ICONS: OnceLock<Vec<Drawn>> = OnceLock::new();
    ICONS.get_or_init(|| (0..CATALOGUE.len() as u16).map(icon).collect())
}

/// The icon of asset `asset`, drawn from its mesh at its usual size.
fn icon(asset: u16) -> Drawn {
    let brick = Brick::new(asset, [0; 3], [255; 4]).cell();
    let shape = crate::mesh::look_mesh(brickloft_core::special::look(&brick));
    let ext = brick.ext.map(|e| e as f32);
    // seen as the view's camera first sees a form: from +x a little, -y and above
    let toward = normal([22.0, -42.0, 26.0]);
    let right = normal(cross([0.0, 0.0, 1.0], toward));
    let up = cross(toward, right);
    let light = normal([0.4, -0.5, 1.0]);
    let at = |p: &[f32; 3]| [p[0] * ext[0], p[1] * ext[1], p[2] * ext[2]];
    let mut faces: Vec<([[f32; 3]; 3], f32, u8)> = Vec::new();
    for t in shape.positions.chunks_exact(3) {
        let corners = [at(&t[0]), at(&t[1]), at(&t[2])];
        let n = normal(cross(sub(corners[1], corners[0]), sub(corners[2], corners[0])));
        // (facing away from the eye: behind the faces that face it)
        if dot(n, toward) <= 0.0 {
            continue;
        }
        let shade = (90.0 + 150.0 * dot(n, light).max(0.0)) as u8;
        let depth = corners.iter().map(|c| dot(*c, toward)).sum::<f32>();
        faces.push((corners, depth, shade));
    }
    // far to near: the nearest painted last
    faces.sort_by(|a, b| a.1.total_cmp(&b.1));
    let flat: Vec<[[f32; 2]; 3]> = faces.iter().map(|(c, ..)| c.map(|p| [dot(p, right), -dot(p, up)])).collect();
    // into the square, the same scale both ways, with a margin
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in flat.iter().flatten() {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-6);
    let offset = [0, 1].map(|k| (span - (hi[k] - lo[k])) / 2.0);
    flat.into_iter().zip(faces).map(|(tri, (_, _, shade))| (tri.map(|p| [0, 1].map(|k| 0.08 + 0.84 * (p[k] - lo[k] + offset[k]) / span)), shade)).collect()
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normal(a: [f32; 3]) -> [f32; 3] {
    let length = dot(a, a).sqrt().max(1e-9);
    a.map(|v| v / length)
}

/// Paint an icon into `rect`, tinted by `tint`.
fn paint(ui: &Ui, rect: Rect, drawn: &Drawn, tint: [u8; 3]) {
    let mut mesh = egui::Mesh::default();
    for (tri, shade) in drawn {
        let colour = Color32::from_rgb(((tint[0] as u32 * *shade as u32) / 255) as u8, ((tint[1] as u32 * *shade as u32) / 255) as u8, ((tint[2] as u32 * *shade as u32) / 255) as u8);
        let first = mesh.vertices.len() as u32;
        for p in tri {
            mesh.colored_vertex(rect.min + Vec2::new(p[0], p[1]) * rect.size(), colour);
        }
        mesh.add_triangle(first, first + 1, first + 2);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// The id of the icon of brick `n` of the catalogue, which is what egui
/// knows a drag from it by.
fn icon_id(n: usize) -> egui::Id {
    egui::Id::new(("brick palette", n))
}

/// The palette, in the bar over the view: its name, the colour the next
/// brick is placed in, and an icon of every brick, as many to a row as the
/// view is wide. Each is dragged into the view to place one of that brick.
/// Resting the pointer on one names it, unless the tooltips are off.
pub fn show(ui: &mut Ui, state: &mut State) {
    // The bar's ground takes a press, so that one between the icons does
    // not go through to the view under it, where it would pick a brick or
    // turn the camera. Made first, so the icons over it come first. (The
    // panel needs none: its scrolling area takes every press on it.)
    // https://docs.rs/egui/latest/egui/struct.Ui.html#method.interact
    ui.interact(ui.max_rect(), egui::Id::new("brick bar ground"), Sense::click_and_drag());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        helped(ui, help("palette"), |ui| ui.label("Bricks to place"));
        // (here as well as with the picked bricks, which a form other than a Bricks form has none of)
        helped(ui, help("brick_next_colour"), |ui| crate::panel::colour_button(ui, &mut state.brick_colour));
        let tint = [state.brick_colour[0], state.brick_colour[1], state.brick_colour[2]];
        for (n, asset) in CATALOGUE.iter().enumerate() {
            // Carried over the view, the brick itself is drawn there where
            // it would land (see `carry`), and its icon is not: two of it
            // under the pointer would hide what is under it. Over the panel
            // and the bar, where it cannot land, the icon follows the
            // pointer so that it is seen to be still carried.
            let in_view = ui.ctx().is_being_dragged(icon_id(n)) && ui.ctx().pointer_interact_pos().is_some_and(|p| over_view(state, p));
            // The icon's square is taken in the bar first and the drag
            // source put in it. Made by `dnd_drag_source` alone, each icon
            // was a child laid out from the bar's cursor, which wraps to
            // its own left edge and not the bar's, so the row never wrapped
            // and ran off the window's right side.
            let (square, _) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
            let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(square));
            let response = cell.dnd_drag_source(icon_id(n), Carried(n as u16), |ui| {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
                if !in_view {
                    ui.painter().rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
                    paint(ui, rect, &icons()[n], tint);
                }
                response
            });
            if state.tooltips {
                response.response.on_hover_text(format!("{}\n{}", asset.label, asset.name));
            }
        }
    });
}

/// A brick let go of over the view this frame: which, and where, in the
/// panel's points. Taken whether or not it lands on the view, so that it is
/// not left hanging on the pointer; let go of over the panel or the bar, it
/// is put back.
pub fn dropped(ui: &Ui, state: &State) -> Option<(u16, Pos2)> {
    let (released, pointer) = ui.input(|i| (i.pointer.any_released(), i.pointer.interact_pos()));
    // (only a brick: taken blind, a saved form being carried would be lost, as a brick once was to that form's drop: see `panel::dropped_form`)
    if !released || !egui::DragAndDrop::has_payload_of_type::<Carried>(ui.ctx()) {
        return None;
    }
    let carried = egui::DragAndDrop::take_payload::<Carried>(ui.ctx())?;
    pointer.filter(|p| over_view(state, *p)).map(|p| (carried.0, p))
}

/// A brick carried from the palette over the view this frame, and not let
/// go of: which, and where, in egui's points. (Escape puts it down: egui
/// then lets go of what is carried, and there is none.)
pub fn carried(ui: &Ui, state: &State) -> Option<(u16, Pos2)> {
    let carried = egui::DragAndDrop::payload::<Carried>(ui.ctx())?;
    let pointer = ui.input(|i| i.pointer.interact_pos())?;
    over_view(state, pointer).then_some((carried.0, pointer))
}

/// Whether `p`, in egui's points, is over the view: right of the panel and
/// below the bar.
fn over_view(state: &State, p: Pos2) -> bool {
    p.x > state.panel_right && p.y > state.view_top
}

/// What a brick from the palette does this frame, as the panel saw it.
/// Let go of over the view at `place`: placed where it was last shown, so
/// that what is placed is what was seen, or, if it was never shown, where
/// it lands at that point. Carried over the view at `carrying`: shown where
/// it would land (`State::carry_brick`), worked out again only when the
/// pointer has moved since `last`. Neither: nothing is carried. `hit` is
/// what the view finds at one of its pixels, the brick met and its form's
/// number (the GPU's pick, in the editor). Returns what to say when a brick
/// is let go.
pub fn carry(state: &mut State, camera: &three_d::Camera, ratio: f32, place: Option<(u16, Pos2)>, carrying: Option<(u16, Pos2)>, last: &mut Option<(u16, Pos2)>, hit: impl Fn(three_d::PhysicalPoint) -> Option<(DVec3, usize)>) -> Option<String> {
    if let Some((asset, at)) = place {
        *last = None;
        let shown = state.carried.take().filter(|landing| landing.asset == asset);
        state.record();
        let said = match shown {
            Some(landing) => state.place_landing(landing),
            None => {
                let (pixel, origin, dir) = view_ray(camera, at, ratio);
                let floor = state.floor();
                state.drop_brick(asset, origin, dir, hit(pixel), floor)
            }
        };
        // (and what was shown goes, placed or not)
        state.scene += 1;
        return Some(said);
    }
    match carrying {
        Some(now) if *last == Some(now) => {}
        Some((asset, at)) => {
            *last = Some((asset, at));
            let (pixel, origin, dir) = view_ray(camera, at, ratio);
            let floor = state.floor();
            state.carry_brick(asset, origin, dir, hit(pixel), floor);
        }
        None => {
            *last = None;
            state.stop_carrying();
        }
    }
    None
}

/// The pixel of the view under `at`, a point of egui's, and the ray from
/// the camera through it: where a brick let go of at `at` is looked for.
///
/// egui counts points from the top left, and a point is `ratio` pixels
/// (the screen's scale: 1.5 or 2 on many laptops); three-d counts pixels
/// from the bottom left. This undoes what three-d's GUI does to a pointer
/// event before egui sees it (`three_d::GUI::update`), so a brick lands
/// under the pointer at any scale of the screen.
pub fn view_ray(camera: &three_d::Camera, at: Pos2, ratio: f32) -> (three_d::PhysicalPoint, DVec3, DVec3) {
    let pixel = three_d::PhysicalPoint { x: at.x * ratio, y: camera.viewport().height as f32 - at.y * ratio };
    let (origin, dir) = (camera.position_at_pixel(pixel), camera.view_direction_at_pixel(pixel));
    (pixel, DVec3::new(origin.x as f64, origin.y as f64, origin.z as f64), DVec3::new(dir.x as f64, dir.y as f64, dir.z as f64))
}

/// The bricks the last paste left out, and where every name left out is
/// kept (see `missing`). In the panel under the Form list.
pub fn missing(ui: &mut Ui, state: &State) {
    if state.left_out.is_empty() {
        return;
    }
    let kinds = state.left_out.len();
    egui::CollapsingHeader::new(format!("Left out of the last paste: {kinds} kind{}", if kinds == 1 { "" } else { "s" })).show(ui, |ui| {
        for (name, count) in &state.left_out {
            ui.label(format!("{name} ({count})"));
        }
        told(ui.label("Every name left out is kept in missing-bricks.txt."), help("missing_bricks"));
    });
}

/// The panel's section for a Bricks form, at the top of the panel where a
/// form's own settings begin: how picked bricks are moved and resized and
/// the plane they move in, what is picked, the colour and material of the
/// bricks picked, and turning, deleting and duplicating them.
pub fn bricks(ui: &mut Ui, state: &mut State) {
    let picked = state.selection();
    told(ui.label("Drag a picked brick or an arrow to move it, Ctrl to keep it level; drag a dot to resize it."), help("brick_handles"));
    // (with the line on moving, and not lower down with a form's dots, which a Bricks form has none of)
    crate::panel::lock_choice(ui, state, "Bricks move");
    let count = state.spec.bricks.len();
    ui.label(format!("{count} brick{}, {} picked", if count == 1 { "" } else { "s" }, picked.len()));
    if let Some(&last) = picked.last() {
        let b = state.spec.bricks[last];
        let a = b.asset();
        let size = if a.fixed() { "one size".to_string() } else { format!("{}x{}x{}", b.size[0], b.size[1], b.size[2]) };
        ui.label(format!("{} ({}), {size}", a.label, a.name));
    }
    let mut colour = state.brick_colour;
    if let Some(&last) = picked.last() {
        colour = state.spec.bricks[last].colour;
    }
    let mut edited = egui::Color32::from_rgba_unmultiplied(colour[0], colour[1], colour[2], colour[3]);
    let changed = helped(ui, help("brick_colour"), |ui| {
        ui.label("Colour");
        egui::color_picker::color_edit_button_srgba(ui, &mut edited, egui::color_picker::Alpha::OnlyBlend).changed()
    });
    if changed {
        let [r, g, b, a] = edited.to_srgba_unmultiplied();
        state.paint_bricks([r, g, b, a]);
    }
    if let Some(&last) = picked.last() {
        let now = state.spec.bricks[last].material;
        let mut to = now;
        let names: Vec<&str> = MATERIALS.iter().map(|m| m.2).collect();
        helped(ui, help("brick_material"), |ui| {
            egui::ComboBox::from_label("Material").selected_text(MATERIALS.iter().find(|m| m.0 == now).map_or("plastic", |m| m.2)).show_ui(ui, |ui| {
                for n in in_order(&names, 0) {
                    ui.selectable_value(&mut to, MATERIALS[n].0, MATERIALS[n].2);
                }
            })
            .response
        });
        if to != now {
            set_material(state, to);
        }
    }
    let mut turned = None;
    helped(ui, help("brick_turn"), |ui| {
        ui.label("Turn picked");
        for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
            if ui.small_button(name).clicked() {
                turned = Some(axis);
            }
        }
    });
    if let Some(axis) = turned {
        if let Err(why) = state.turn_bricks(axis, false) {
            state.toast = Some((why, None));
        }
    }
    ui.horizontal(|ui| {
        if told(ui.button("Delete picked"), help("brick_delete")).clicked() && !picked.is_empty() {
            state.record();
            state.delete_bricks();
        }
        if told(ui.button("Duplicate picked"), help("brick_duplicate")).clicked() {
            state.record();
            if let Err(why) = state.duplicate_bricks() {
                state.toast = Some((why, None));
            }
        }
    });
}

/// Make the bricks picked of `material`, at its usual intensity (glow and
/// metal as bright as they go).
fn set_material(state: &mut State, material: Material) {
    let picked = state.selection();
    let intensity = match material {
        Material::Glow | Material::Metallic => 10,
        _ => brickloft_core::bricks::USUAL_INTENSITY,
    };
    let all = std::sync::Arc::make_mut(&mut state.spec.bricks);
    for n in picked {
        (all[n].material, all[n].intensity) = (material, intensity);
    }
    state.scene += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every brick has an icon, inside its square, with something in it.
    #[test]
    fn every_brick_has_an_icon_inside_its_square() {
        for (n, drawn) in icons().iter().enumerate() {
            assert!(drawn.len() >= 3, "{}", CATALOGUE[n].name);
            assert!(drawn.iter().flat_map(|(t, _)| t.iter()).all(|p| p.iter().all(|v| (0.0..=1.0).contains(v))), "{}", CATALOGUE[n].name);
        }
        // a pole and a cube are not drawn alike
        assert_ne!(icons()[0].len(), icons()[brickloft_core::bricks::find("PB_DefaultPole").unwrap() as usize].len());
    }

    /// The window the tests below drive, in pixels, and the camera as the
    /// editor starts it (`run_form`).
    const WIDE: u32 = 1600;
    const HIGH: u32 = 900;

    fn camera() -> three_d::Camera {
        use three_d::{degrees, vec3};
        three_d::Camera::new_perspective(three_d::Viewport::new_at_origo(WIDE, HIGH), vec3(22.0, -42.0, 26.0), vec3(0.0, 0.0, 6.0), vec3(0.0, 0.0, 1.0), degrees(45.0), 0.5, 4000.0)
    }

    /// A pixel of the window as egui is told of it: what three-d's GUI does
    /// to a pointer event (`three_d::GUI::update`), whose pixels count from
    /// the bottom left, for egui, whose points count from the top left.
    fn to_egui(pixel: [f32; 2], ratio: f32) -> Pos2 {
        Pos2::new(pixel[0] / ratio, (HIGH as f32 - pixel[1]) / ratio)
    }

    /// The editor's frames as far as they go without a GPU, at a screen
    /// scale of `ratio`: the panel and the bar given the pointer events as
    /// three-d gives them to egui, then what the editor does with a brick
    /// carried or let go of (`carry`), with no brick met by the view's
    /// pick, so that one lands on the floor.
    struct Window {
        context: egui::Context,
        camera: three_d::Camera,
        ratio: f32,
        last: Option<(u16, Pos2)>,
        /// what was said when a brick was let go of, the last time one was
        said: Option<String>,
    }

    impl Window {
        fn new(ratio: f32) -> Window {
            Window { context: egui::Context::default(), camera: camera(), ratio, last: None, said: None }
        }

        fn frame(&mut self, state: &mut State, events: Vec<egui::Event>) {
            self.context.set_pixels_per_point(self.ratio);
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(WIDE as f32, HIGH as f32) / self.ratio)), events, ..Default::default() };
            let mut asked = None;
            let _ = self.context.run_ui(input, |ui| asked = Some(crate::panel::show(ui, state)));
            let asked = asked.expect("the panel was not drawn");
            if let Some(said) = carry(state, &self.camera, self.ratio, asked.place, asked.carrying, &mut self.last, |_| None) {
                self.said = Some(said);
            }
            state.refresh(|| 0.0);
        }

        /// The pointer put on an icon of the bar and pressed, then moved in
        /// steps to `to`, a pixel of the window, and not let go. After each
        /// step `seen` is told where the brick carried would land.
        fn carry_to(&mut self, state: &mut State, icon: usize, to: [f32; 2], mut seen: impl FnMut(&State)) {
            // two frames first, for egui to lay the bar out and know where each icon is
            for _ in 0..2 {
                self.frame(state, Vec::new());
            }
            let from = self.context.read_response(icon_id(icon)).expect("the icon is not drawn").rect.center();
            self.frame(state, vec![egui::Event::PointerMoved(from)]);
            self.frame(state, vec![button(from, true)]);
            let end = to_egui(to, self.ratio);
            for step in 1..=8 {
                self.frame(state, vec![egui::Event::PointerMoved(from + (end - from) * step as f32 / 8.0)]);
                assert_eq!(self.said, None, "placed before it was let go");
                seen(state);
            }
            assert!(egui::DragAndDrop::has_payload_of_type::<Carried>(&self.context), "the brick is not being carried");
        }

        /// The pointer let go of where it is, `at` a pixel of the window.
        fn let_go(&mut self, state: &mut State, at: [f32; 2]) -> Option<String> {
            self.said = None;
            self.frame(state, vec![button(to_egui(at, self.ratio), false)]);
            assert!(!egui::DragAndDrop::has_any_payload(&self.context), "the brick is left hanging on the pointer");
            assert!(state.carried.is_none(), "the brick is still shown carried");
            self.said.take()
        }
    }

    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    /// A brick dragged from the bar is shown where it would land as it is
    /// carried over the view, and placed there, under the pointer, when it
    /// is let go, at every scale of the screen and while a form other than
    /// a Bricks form is edited; and its bricks are what the view draws
    /// next. The whole way the editor takes, but the GPU's pick: pointer
    /// events, the panel, the pixel and ray of the view, the brick carried,
    /// the drop, the build, and the bricks handed to the view.
    ///
    /// Each drop came to nothing (the user, 2026-11-18): the drop of a
    /// saved form, looked for first, emptied egui's one slot for what is
    /// carried whatever was in it, so no brick was left to be placed.
    #[test]
    fn a_brick_dragged_from_the_bar_onto_the_view_is_shown_and_placed_and_drawn() {
        for ratio in [1.0, 1.5, 2.0] {
            let mut window = Window::new(ratio);
            let mut state = State::new();
            state.refresh(|| 0.0);
            let editing = state.form;
            assert_ne!(editing, crate::state::Menu::Bricks);
            // a pixel low in the view and right of the panel, where the floor is seen in front of the camera
            let to = [0.6 * WIDE as f32, 0.2 * HIGH as f32];
            // the panel's point back to the window's pixel, and the ray through it
            let (pixel, origin, dir) = view_ray(&window.camera, to_egui(to, ratio), ratio);
            assert!((pixel.x - to[0]).abs() < 1e-2 && (pixel.y - to[1]).abs() < 1e-2, "at a scale of {ratio}, the pixel looked under is {pixel:?} for {to:?}");
            let mut shown = 0;
            window.carry_to(&mut state, 0, to, |state| shown += state.carried.is_some() as usize);
            assert!(shown >= 4, "the brick was shown carried over the view {shown} times of 8");
            let landing = state.carried.clone().expect("the brick is not shown where the pointer is");
            assert!(landing.room && landing.into == crate::state::Goes::New);
            // on the floor under the pointer: the ray meets the floor within the brick's footprint
            let b = landing.brick;
            let floor = state.floor();
            let met = origin + dir * ((floor - origin.z) / dir.z);
            for k in 0..2 {
                assert!(b.min[k] as f64 - 0.5 <= met[k] && met[k] <= b.max()[k] as f64 + 0.5, "at a scale of {ratio}: the pointer met the floor at {met:?}, the brick is at {:?}", b.min);
            }
            assert_eq!(b.min[2] as f64, floor, "not on the floor");
            assert_eq!(state.others.len(), 0, "a form was made before the brick was let go");
            let drawn_before = state.drawn_from();
            assert_eq!(window.let_go(&mut state, to).as_deref(), Some("Placed a microbrick"));
            // the brick shown is the brick placed, in a Bricks form made for it, the form that was edited kept
            assert!(state.is_bricks() && state.others.iter().any(|o| crate::state::Menu::of(o.spec.form) == editing));
            assert_eq!(*state.spec.bricks, vec![b]);
            // built and handed to the view
            assert_ne!(state.drawn_from(), drawn_before, "the view would not draw the bricks again");
            assert!(state.painted().iter().any(|(cell, _, form, _)| *form == 0 && cell.min == b.min && cell.ext == b.ext()), "the brick is not among the bricks drawn");
            // Another carried to the same spot is shown where it would go,
            // on top of the first, which is where it is placed, in the same form.
            let forms = state.others.len();
            window.carry_to(&mut state, 0, to, |_| {});
            let on_top = state.carried.clone().expect("the second brick is not shown");
            assert_eq!(on_top.brick.min, [b.min[0], b.min[1], b.min[2] + 2], "shown where it would overlap the first");
            window.let_go(&mut state, to);
            assert_eq!((state.spec.bricks.len(), state.others.len(), state.spec.bricks[1]), (2, forms, on_top.brick));
            // and with the first form edited again, a third joins them, and no form is made
            let first = state.others.iter().position(|o| crate::state::Menu::of(o.spec.form) == editing).unwrap();
            state.activate(first);
            window.carry_to(&mut state, 0, to, |_| {});
            assert_eq!(state.carried.as_ref().map(|l| l.into), Some(crate::state::Goes::Other(first)));
            window.let_go(&mut state, to);
            assert!(state.is_bricks());
            assert_eq!((state.spec.bricks.len(), state.others.len()), (3, forms));
            assert_eq!(brickloft_core::bricks::first_overlap(&state.spec.bricks), None);
        }
    }

    /// A brick let go of over the panel or over the bar, or put down with
    /// Escape, is put back: nothing is placed, and nothing is shown or left
    /// on the pointer.
    #[test]
    fn a_brick_let_go_of_off_the_view_or_put_down_with_escape_is_put_back() {
        let mut window = Window::new(1.0);
        let mut state = State::new();
        let over_view = [0.6 * WIDE as f32, 0.2 * HIGH as f32];
        // carried over the view, then back over the panel, and let go there
        window.carry_to(&mut state, 3, over_view, |_| {});
        assert!(state.carried.is_some());
        let panel = [40.0, HIGH as f32 / 2.0];
        window.frame(&mut state, vec![egui::Event::PointerMoved(to_egui(panel, 1.0))]);
        assert!(state.carried.is_none(), "still shown over the view when over the panel");
        assert_eq!(window.let_go(&mut state, panel), None);
        // let go over the bar right of the panel
        let bar = [0.8 * WIDE as f32, HIGH as f32 - state.view_top / 2.0];
        assert!(state.view_top > 30.0, "the bar is {} high", state.view_top);
        // every icon in the window, the bar wrapped to as many rows as it needs
        let right = (0..CATALOGUE.len()).map(|n| window.context.read_response(icon_id(n)).unwrap().rect.right()).fold(0.0, f32::max);
        assert!(right <= WIDE as f32, "the bar runs off the window to {right}");
        window.carry_to(&mut state, 3, bar, |_| {});
        assert_eq!(window.let_go(&mut state, bar), None);
        // Escape over the view, and then let go there
        window.carry_to(&mut state, 3, over_view, |_| {});
        window.frame(&mut state, vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
        assert!(state.carried.is_none(), "Escape left the brick shown");
        assert_eq!(window.let_go(&mut state, over_view), None);
        assert!(state.others.is_empty() && !state.is_bricks(), "a brick was placed");
    }

    /// The pixel of the window a point of the world is drawn at, and the ray
    /// the view casts through it, as a pointer put there gives it.
    fn ray_at(camera: &three_d::Camera, p: DVec3) -> (DVec3, DVec3) {
        let pixel = camera.pixel_at_position(three_d::vec3(p.x as f32, p.y as f32, p.z as f32));
        let (_, origin, dir) = view_ray(camera, to_egui([pixel.x, pixel.y], 1.0), 1.0);
        (origin, dir)
    }

    /// A picked brick is moved by an arrow along its axis and by a drag of
    /// the brick itself, which with Ctrl keeps its height, and resized by
    /// the dots on its sides, always there while it is picked alone: the
    /// three things a press on a picked brick can take hold of, now that
    /// there are no modes (the user, 2026-11-18). Each by the view's ray
    /// through the pixel the pointer is at, and the calls the editor makes
    /// for a press and a drag there (`run_form`).
    #[test]
    fn a_picked_brick_is_moved_by_its_arrows_and_itself_and_resized_by_its_dots() {
        use crate::state::Handle;
        let camera = camera();
        let view = DVec3::new(-22.0, 42.0, -20.0).normalize();
        let mut state = State::new();
        // (built first, so that the Bricks form is set down beside it and clear of it)
        state.refresh(|| 0.0);
        state.add_form(brickloft_core::spec::Spec { form: brickloft_core::spec::Form::Bricks, bricks: std::sync::Arc::new(vec![Brick::new(0, [0, 0, 0], [255; 4])]), ..Default::default() });
        state.refresh(|| 0.0);
        // (free in the plane facing the camera, and not kept to one as the arch the editor starts on is)
        state.lock = crate::state::Lock::Free;
        let standing = state.standing();
        // picked by a click on its top
        let top = DVec3::new(1.0, 1.0, 2.0) + standing;
        let (_, dir) = ray_at(&camera, top);
        assert_eq!(state.click_brick(top, dir, false), Some(true));
        assert_eq!(state.handles().iter().filter(|(h, _)| matches!(h, Handle::Face(_))).count(), 6, "the dots of a picked brick are there without a mode");
        // the x arrow taken hold of a little way along, and dragged 5 further
        let (middle, reach) = state.gizmo().unwrap();
        assert!((middle - (DVec3::ONE + standing)).length() < 1e-9 && reach[0] > 1.0, "the arrows are not at the brick picked");
        let held = middle + DVec3::X * (reach[0] * 0.7);
        let (origin, dir) = ray_at(&camera, held);
        assert!(state.hold_arrow(0, origin, dir));
        let (origin, dir) = ray_at(&camera, held + DVec3::X * 5.0);
        state.drag(Handle::Slide(0), origin, dir, view);
        assert_eq!(state.spec.bricks[0].min, [5, 0, 0], "moved by its x arrow");
        // its body taken hold of on top and dragged towards the camera with
        // Ctrl: on the level, its height kept
        let top = DVec3::new(6.0, 1.0, 2.0) + standing;
        let (_, dir) = ray_at(&camera, top);
        assert_eq!(state.click_brick(top, dir, false), Some(true));
        state.stack = true;
        let (origin, dir) = ray_at(&camera, top - DVec3::Y * 6.0);
        state.drag(Handle::Bricks, origin, dir, view);
        assert_eq!(state.spec.bricks[0].min, [5, -6, 0], "with Ctrl, a drag towards the camera changed its height");
        // Ctrl let go with the pointer still: no jump; then a drag without it goes up as well
        state.stack = false;
        state.drag(Handle::Bricks, origin, dir, view);
        assert_eq!(state.spec.bricks[0].min, [5, -6, 0], "letting go of Ctrl moved it");
        let (origin, dir) = ray_at(&camera, top - DVec3::Y * 6.0 + DVec3::Z * 4.0);
        state.drag(Handle::Bricks, origin, dir, view);
        assert!(state.spec.bricks[0].min[2] > 0, "without Ctrl, a drag up the screen did not lift it");
        state.record();
        // its dots: the +x side pulled 3 out, then +y 2, then the top 1, each keeping the others
        let pull = |state: &mut State, side: usize, by: f64| {
            let at = state.handles().into_iter().find(|(h, _)| *h == Handle::Face(side)).expect("no dot on that side").1;
            let (origin, dir) = ray_at(&camera, at);
            state.drag(Handle::Face(side), origin, dir, view);
            let (origin, dir) = ray_at(&camera, at + DVec3::AXES[side / 2] * by);
            state.drag(Handle::Face(side), origin, dir, view);
            state.record();
            state.spec.bricks[0].size
        };
        assert_eq!(pull(&mut state, 1, 3.0), [5, 2, 2]);
        assert_eq!(pull(&mut state, 3, 2.0), [5, 4, 2], "the pull along y lost the one along x");
        assert_eq!(pull(&mut state, 5, 1.0), [5, 4, 3]);
        // two picked: the arrows move both, and there are no dots
        state.selected = vec![0];
        state.place_exactly(Brick::new(0, [0, 10, 0], [255; 4])).unwrap();
        state.selected = vec![0, 1];
        assert!(state.handles().is_empty(), "dots with two bricks picked");
    }
}

