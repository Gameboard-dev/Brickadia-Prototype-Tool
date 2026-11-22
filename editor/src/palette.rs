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
//! bricks stay in reach however far down the panel has been read.
//!
//! The icons are one row that scrolls sideways, with a scroll bar, and the
//! wheel over it scrolls it too; a search box at the bar's start keeps
//! only the bricks whose name holds what is typed (the user, 2026-11-18).
//! The row wrapped onto as many rows as the view's width needed, which took
//! the view's height from the top and changed it as the window was
//! resized, and the catalogue only grows. One row keeps the bar's height
//! the same whatever the window's width and however many bricks match.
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

/// How wide an icon is, in points.
const ICON: f32 = 36.0;

/// How wide the search box is, in points: room for a name such as
/// "octagonal" or "B_2x2F" without taking the icons' room. 90 less the
/// eyedropper beside the colour before it (18, and 4 between), so that the
/// icons stand where they did: the hidden tests press them at fixed pixels.
const SEARCH_WIDE: f32 = 68.0;

/// The id of the search box, by which a test finds it.
fn search_id() -> egui::Id {
    egui::Id::new("brick bar search")
}

/// Whether the brick `asset` is shown for what is typed in the search
/// box: every word of `search` is somewhere in its name in the palette or
/// its game asset name, whatever the case. So "round", "pole", "oct" and
/// "B_2x2" each find the bricks a player would expect, and "round plate"
/// finds the round plates whichever word comes first. Nothing typed shows
/// every brick.
pub fn matches(asset: &brickloft_core::bricks::Asset, search: &str) -> bool {
    let (label, name) = (asset.label.to_lowercase(), asset.name.to_lowercase());
    search.split_whitespace().map(str::to_lowercase).all(|word| label.contains(&word) || name.contains(&word))
}

/// An icon: its triangles, each three corners in a square from 0 to 1 and
/// a shade of grey.
type Drawn = Vec<([[f32; 2]; 3], u8)>;

/// A brick being dragged from the palette: its number among [`entries`].
#[derive(Clone, Copy)]
struct Carried(u16);

/// One brick the palette offers: an asset at the size it is placed at, and
/// what the palette calls it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub asset: u16,
    pub size: [i32; 3],
    pub label: &'static str,
}

/// What the palette offers, in its order: every brick of the catalogue at
/// its usual size, and after the studded plate the same asset as a 1x1
/// brick, three plates tall (the user asked for "a 1x1 plate and a 1x1
/// brick to start", 2026-11-20). One asset and two sizes, and not two
/// entries of the catalogue, whose names are the game's and are each one
/// asset of a save.
pub fn entries() -> &'static [Entry] {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        let mut all = Vec::new();
        for (n, asset) in CATALOGUE.iter().enumerate() {
            all.push(Entry { asset: n as u16, size: asset.usual, label: asset.label });
            if asset.name == "PB_DefaultBrick" {
                all.push(Entry { asset: n as u16, size: [5, 5, 6], label: "Studded brick" });
            }
        }
        all
    })
}

/// Every icon, in the order of [`entries`].
fn icons() -> &'static [Drawn] {
    static ICONS: OnceLock<Vec<Drawn>> = OnceLock::new();
    ICONS.get_or_init(|| entries().iter().map(|e| icon(e.asset, e.size)).collect())
}

/// The icon of asset `asset` at `size` in its own frame, drawn from the
/// meshes of the boxes it is drawn in (one for most bricks; a ramp at
/// other than its least size, or a composed plate, in parts).
fn icon(asset: u16, size: [i32; 3]) -> Drawn {
    let brick = Brick { size, ..Brick::new(asset, [0; 3], [255; 4]) }.cell();
    let ext = brick.ext.map(|e| e as f32);
    // seen as the view's camera first sees a form: from +x a little, -y and above
    let toward = normal([22.0, -42.0, 26.0]);
    let right = normal(cross([0.0, 0.0, 1.0], toward));
    let up = cross(toward, right);
    let light = normal([0.4, -0.5, 1.0]);
    let lit = |n: [f32; 3]| (90.0 + 150.0 * dot(n, light).max(0.0)) as u8;
    let mut faces: Vec<([[f32; 3]; 3], f32, u8)> = Vec::new();
    // The triangles of each face with a stud mark, a top's or an
    // underside's, with where each corner is across the face in studs, and
    // whether it is an underside. By face (its part, and the middle every
    // triangle of a face is cut from, see `mesh::shape_mesh`), so that a
    // ramp corner's L-shaped top is marked on its two flats and not over
    // its valley.
    let mut ends: Vec<((usize, [i32; 3]), bool, Vec<([[f32; 3]; 3], [[f32; 2]; 3])>)> = Vec::new();
    let mut part = 0;
    brickloft_core::special::each_drawn(&brick, |look, lo, share| {
        let shape = crate::mesh::look_mesh(look);
        let at = |p: &[f32; 3]| [0, 1, 2].map(|i| (lo[i] + p[i] * share[i]) * ext[i]);
        // (the part's size in studs along each world axis, for a studded face's marks)
        let studs = [0, 1, 2].map(|i| share[i] * ext[i] / brickloft_core::studded::STUD as f32);
        for (t, corners) in shape.positions.chunks_exact(3).enumerate() {
            let middle = corners[0].map(|v| (v * 1e4).round() as i32);
            let corners = [at(&corners[0]), at(&corners[1]), at(&corners[2])];
            let n = normal(cross(sub(corners[1], corners[0]), sub(corners[2], corners[0])));
            // (facing away from the eye: behind the faces that face it)
            if dot(n, toward) <= 0.0 {
                continue;
            }
            let depth = corners.iter().map(|c| dot(*c, toward)).sum::<f32>();
            faces.push((corners, depth, lit(n)));
            let decal = &shape.decal[3 * t..3 * t + 3];
            let code = decal[0][0];
            let (under, across) = if code > 0.5 && code < 2.5 {
                (code > 1.5, [0, 1, 2].map(|k| [decal[k][1], decal[k][2]]))
            } else if (crate::mesh::STUD_TOP..crate::mesh::DOTTED).contains(&code) {
                let k = code as usize % 10;
                (code >= crate::mesh::STUD_UNDER, [0, 1, 2].map(|c| [decal[c][1] * studs[(k + 1) % 3], decal[c][2] * studs[(k + 2) % 3]]))
            } else {
                continue;
            };
            let key = (part, middle);
            match ends.iter_mut().find(|e| e.0 == key) {
                Some(end) => end.2.push((corners, across)),
                None => ends.push((key, under, vec![(corners, across)])),
            }
        }
        part += 1;
    });
    // The stud marks on the round bricks' ends and the studded bricks'
    // faces, as the view draws them (shaders/brick.frag), painted over
    // each that faces the eye: on a top a raised square, on an underside a
    // dark one (the user asked for them on the icons, 2026-11-18). As
    // shapes and not a picture, so they are as sharp as the rest of the
    // icon.
    for (_, under, end) in &ends {
        faces.extend(stud_marks(end, *under, toward, &lit));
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

/// The stud marks of one end of a brick (`triangles`, each with where its
/// corners are across the end, in studs), as triangles to paint over it,
/// each with its depth towards the eye and its shade (see [`icon`]). An
/// underside's (`under`) is a dark square; a top's a raised one.
///
/// Where a point is across the end is worked out from one triangle, since
/// it is the same flat map over the whole end: a point and the end's two
/// directions, one stud along each. Each mark is cut to the end's
/// outline (the hull of its corners: every end with marks is round, and
/// so convex), so that a stud's sides do not run off a round end.
fn stud_marks(triangles: &[([[f32; 3]; 3], [[f32; 2]; 3])], under: bool, toward: [f32; 3], lit: &dyn Fn([f32; 3]) -> u8) -> Vec<([[f32; 3]; 3], f32, u8)> {
    let (p, uv) = triangles[0];
    // from studs across the end to the world: p0 + u * du + v * dv
    let (e1, e2) = (sub(p[1], p[0]), sub(p[2], p[0]));
    let (a, b) = ([uv[1][0] - uv[0][0], uv[1][1] - uv[0][1]], [uv[2][0] - uv[0][0], uv[2][1] - uv[0][1]]);
    let det = a[0] * b[1] - a[1] * b[0];
    if det.abs() < 1e-9 {
        return Vec::new();
    }
    let du = [0, 1, 2].map(|k| (e1[k] * b[1] - e2[k] * a[1]) / det);
    let dv = [0, 1, 2].map(|k| (e2[k] * a[0] - e1[k] * b[0]) / det);
    let world = |q: [f32; 2]| [0, 1, 2].map(|k| p[0][k] + (q[0] - uv[0][0]) * du[k] + (q[1] - uv[0][1]) * dv[k]);
    let n = normal(cross(e1, e2));
    let n = if dot(n, toward) < 0.0 { n.map(|v| -v) } else { n };
    // the end's outline, in studs: the hull of its corners, counter-clockwise
    let mut corners: Vec<[f32; 2]> = triangles.iter().flat_map(|t| t.1).collect();
    corners.sort_by(|x, y| x[0].total_cmp(&y[0]).then(x[1].total_cmp(&y[1])));
    corners.dedup_by(|x, y| (x[0] - y[0]).abs() < 1e-5 && (x[1] - y[1]).abs() < 1e-5);
    let outline = hull(&corners);
    // (a hair nearer the eye than the end, so that it is painted after it)
    let depth = triangles.iter().flat_map(|t| t.0).map(|c| dot(c, toward)).sum::<f32>() / triangles.len() as f32 + 1e-3;
    let studs = corners.iter().fold([0.0f32; 2], |m, c| [m[0].max(c[0]), m[1].max(c[1])]).map(|v| v.round().max(1.0) as i32);
    // (from the first whole stud at or before the face's low corner: a face of a part starts a whole number of studs into its brick)
    let first = corners.iter().fold([f32::MAX; 2], |m, c| [m[0].min(c[0]), m[1].min(c[1])]).map(|v| (v + 1e-3).floor() as i32);
    let mut out = Vec::new();
    let mut paint = |polygon: &[[f32; 2]], shade: u8| {
        let cut = clip(polygon, &outline);
        for k in 1..cut.len().saturating_sub(1) {
            out.push(([world(cut[0]), world(cut[k]), world(cut[k + 1])], depth, shade));
        }
    };
    for (i, j) in (first[0]..studs[0]).flat_map(|i| (first[1]..studs[1]).map(move |j| (i, j))) {
        let middle = [i as f32 + 0.5, j as f32 + 0.5];
        let square = |w: f32| [[-w, -w], [w, -w], [w, w], [-w, w]].map(|c| [middle[0] + c[0], middle[1] + c[1]]);
        let (inner, outer) = (square(0.2), square(0.5));
        if under {
            paint(&inner, (lit(n) as f32 * 0.22) as u8);
            continue;
        }
        // The four sloping sides, each between the flat top's edge and the
        // stud's, tilted out along the way it faces (-v, +u, +v, -u for
        // the corners taken in turn), as the view tilts them.
        for (from, out_along) in [(0, dv.map(|v| -v)), (1, du), (2, dv), (3, du.map(|v| -v))] {
            let to = (from + 1) % 4;
            let tilted = normal([0, 1, 2].map(|k| n[k] + 0.7 * normal(out_along)[k]));
            paint(&[inner[from], outer[from], outer[to], inner[to]], lit(tilted));
        }
    }
    out
}

/// The convex hull of `points` (sorted, no two alike), counter-clockwise:
/// Andrew's monotone chain.
/// https://en.wikibooks.org/wiki/Algorithm_Implementation/Geometry/Convex_hull/Monotone_chain
fn hull(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let turn = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lower: Vec<[f32; 2]> = Vec::new();
    for &p in points {
        while lower.len() >= 2 && turn(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<[f32; 2]> = Vec::new();
    for &p in points.iter().rev() {
        while upper.len() >= 2 && turn(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// `polygon` cut to what of it is inside `convex`, a convex polygon
/// counter-clockwise: Sutherland and Hodgman's clipping, an edge of
/// `convex` at a time.
/// https://en.wikipedia.org/wiki/Sutherland%E2%80%93Hodgman_algorithm
fn clip(polygon: &[[f32; 2]], convex: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut out = polygon.to_vec();
    for (k, &a) in convex.iter().enumerate() {
        let b = convex[(k + 1) % convex.len()];
        // (how far left of the edge from `a` to `b`: inside is left, for a counter-clockwise outline)
        let side = |p: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        let input = std::mem::take(&mut out);
        for (i, &p) in input.iter().enumerate() {
            let q = input[(i + 1) % input.len()];
            let (sp, sq) = (side(p), side(q));
            if sp >= 0.0 {
                out.push(p);
            }
            if (sp >= 0.0) != (sq >= 0.0) {
                let t = sp / (sp - sq);
                out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
        if out.is_empty() {
            break;
        }
    }
    out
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
/// brick is placed in, a search box, and an icon of every brick that
/// matches the search, in one row that scrolls sideways. Each is dragged
/// into the view to place one of that brick. Resting the pointer on one
/// names it, unless the tooltips are off.
pub fn show(ui: &mut Ui, state: &mut State) {
    // The bar's ground takes a press, so that one between the icons does
    // not go through to the view under it, where it would pick a brick or
    // turn the camera. Made first, so the icons over it come first. (The
    // panel needs none: its scrolling area takes every press on it.)
    // https://docs.rs/egui/latest/egui/struct.Ui.html#method.interact
    ui.interact(ui.max_rect(), egui::Id::new("brick bar ground"), Sense::click_and_drag());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        helped(ui, help("palette"), |ui| ui.label("Bricks to place"));
        // (here as well as with the picked bricks, which a form other than a Bricks form has none of)
        helped(ui, help("brick_next_colour"), |ui| crate::panel::colour_button(ui, &mut state.brick_colour));
        search(ui, state);
        // The icons scroll and what is left of them does not: the search
        // box stays where it is, however far along the row is scrolled.
        // The wheel scrolls the row sideways, as a row that scrolls only
        // sideways is expected to. A drag does not scroll it: a press on
        // an icon picks up its brick. The bar is solid, below the icons,
        // and not egui's usual floating one, which is drawn over what it
        // scrolls and would cover the bottom of every icon.
        // https://docs.rs/egui/latest/egui/containers/scroll_area/struct.ScrollArea.html
        ui.style_mut().always_scroll_the_only_direction = true;
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::horizontal()
            .id_salt("brick bar icons")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .scroll_source(egui::scroll_area::ScrollSource { drag: false, ..egui::scroll_area::ScrollSource::ALL })
            .show(ui, |ui| ui.horizontal(|ui| icons_row(ui, state)));
    });
}

/// The search box at the start of the bar: only bricks whose name holds
/// what is typed in it are shown (see [`matches`]). Escape in it empties
/// it, and every brick is shown again.
fn search(ui: &mut Ui, state: &mut State) {
    // (Escape takes the focus away before any widget is drawn, so it is asked of the box as it was last frame)
    if ui.memory(|m| m.had_focus_last_frame(search_id())) && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.brick_search.clear();
    }
    helped(ui, help("brick_search"), |ui| ui.add(egui::TextEdit::singleline(&mut state.brick_search).id(search_id()).hint_text("Search").desired_width(SEARCH_WIDE)));
}

/// The icons of the bricks that match the search, in the catalogue's order.
fn icons_row(ui: &mut Ui, state: &State) {
    // (as high as an icon even when none matches, so that the bar does not shrink)
    ui.set_min_height(ICON);
    let tint = [state.brick_colour[0], state.brick_colour[1], state.brick_colour[2]];
    for (n, entry) in entries().iter().enumerate().filter(|(_, e)| matches(&brickloft_core::bricks::Asset { label: e.label, ..CATALOGUE[e.asset as usize] }, &state.brick_search)) {
        let asset = &CATALOGUE[entry.asset as usize];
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
            response.response.on_hover_text(format!("{}\n{}", entry.label, asset.name));
        }
    }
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
pub fn carry(state: &mut State, camera: &three_d::Camera, ratio: f32, place: Option<(u16, Pos2)>, carrying: Option<(u16, Pos2)>, last: &mut Option<(u16, Pos2)>, mut hit: impl FnMut(three_d::PhysicalPoint) -> Option<(DVec3, usize)>) -> Option<String> {
    // (what is carried is an entry of the palette: an asset at a size)
    let entry = |n: u16| entries().get(n as usize).copied().unwrap_or(Entry { asset: n, size: [1; 3], label: "" });
    if let Some((n, at)) = place {
        *last = None;
        let Entry { asset, size, .. } = entry(n);
        let shown = state.carried.take().filter(|landing| landing.asset == asset && landing.brick.size == size);
        state.record();
        let said = match shown {
            Some(landing) => state.place_landing(landing),
            None => {
                let (pixel, origin, dir) = view_ray(camera, at, ratio);
                let floor = state.floor();
                state.drop_brick_sized(asset, Some(size), origin, dir, hit(pixel), floor)
            }
        };
        // (and what was shown goes, placed or not)
        state.scene += 1;
        return Some(said);
    }
    match carrying {
        Some(now) if *last == Some(now) => {}
        Some((n, at)) => {
            *last = Some((n, at));
            let (pixel, origin, dir) = view_ray(camera, at, ratio);
            let floor = state.floor();
            let Entry { asset, size, .. } = entry(n);
            state.carry_brick_sized(asset, Some(size), origin, dir, hit(pixel), floor);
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
/// bricks picked, and turning, deleting and duplicating them. Returns the
/// colour button's response, for a test to press it.
pub fn bricks(ui: &mut Ui, state: &mut State) -> egui::Response {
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
    // (the panel's colour button, with its right-click menu to copy and
    // paste a colour: egui's own button here had no menu, so a colour
    // could not be copied from a pasted prefab's bricks (the user,
    // 2026-11-18). A paste paints every brick picked, and is one step to
    // undo, as any change between frames is: see `State::record`.)
    let was = colour;
    let colour_button = helped(ui, help("brick_colour"), |ui| {
        ui.label("Colour");
        crate::panel::colour_button(ui, &mut colour)
    });
    if colour != was {
        state.paint_bricks(colour);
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
    colour_button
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
            assert!(drawn.len() >= 3, "{}", entries()[n].label);
            assert!(drawn.iter().flat_map(|(t, _)| t.iter()).all(|p| p.iter().all(|v| (0.0..=1.0).contains(v))), "{}", entries()[n].label);
        }
        // every asset once at its usual size, and the studded brick a second time, three plates tall
        assert_eq!(entries().len(), CATALOGUE.len() + 1);
        let studded = brickloft_core::bricks::find("PB_DefaultBrick").unwrap();
        assert_eq!(entries().iter().filter(|e| e.asset == studded).map(|e| e.size).collect::<Vec<_>>(), [[5, 5, 2], [5, 5, 6]]);
        // a pole and a cube are not drawn alike
        assert_ne!(icons()[0].len(), icons()[brickloft_core::bricks::find("PB_DefaultPole").unwrap() as usize].len());
    }

    /// The icons of the four round bricks with stud marks have them on
    /// their tops, as the view does (the user, 2026-11-18): more triangles
    /// than their faces that face the eye, some of them lit otherwise than
    /// the top they lie on; and so have the studded plate, brick, ramp and
    /// corner, a mark for each stud of their tops; and no other brick's
    /// icon has any.
    #[test]
    fn the_round_bricks_icons_have_their_stud_marks() {
        let mut marked = 0;
        for (n, drawn) in icons().iter().enumerate() {
            let entry = entries()[n];
            let brick = Brick { size: entry.size, ..Brick::new(entry.asset, [0; 3], [255; 4]) }.cell();
            if brick.special.piece().is_some_and(|p| p.studded()) {
                // (a stud's square and its four sloping sides on each stud of the top: a ramp has one stud of flat, a corner three)
                let tops = if entry.label.contains("corner") { 3 } else { 1 };
                assert!(drawn.len() >= 3 + 5 * tops && drawn.iter().map(|(_, s)| *s).collect::<std::collections::BTreeSet<u8>>().len() >= 4, "{}: {} triangles", entry.label, drawn.len());
                continue;
            }
            let look = brickloft_core::special::look(&brick);
            let studs = brickloft_core::special::look_of(look).is_some_and(|(profile, ..)| profile.studs().is_some());
            let shape = crate::mesh::look_mesh(look);
            let ext = brick.ext.map(|e| e as f32);
            let toward = normal([22.0, -42.0, 26.0]);
            let facing = shape.positions.chunks_exact(3).filter(|t| { let c = t.iter().map(|p| [p[0] * ext[0], p[1] * ext[1], p[2] * ext[2]]).collect::<Vec<_>>(); dot(normal(cross(sub(c[1], c[0]), sub(c[2], c[0]))), toward) > 0.0 }).count();
            let shades: std::collections::BTreeSet<u8> = drawn.iter().map(|(_, s)| *s).collect();
            if studs {
                marked += 1;
                // (a square and its four sides, each cut to the end: some sides in more than one triangle)
                assert!(drawn.len() >= facing + 6 && shades.len() >= 4, "{}: {} triangles of {facing} faces, {} shades", entry.label, drawn.len(), shades.len());
            } else {
                assert_eq!(drawn.len(), facing, "{} has a mark", entry.label);
            }
        }
        assert_eq!(marked, 4, "the round bricks with marks are not the four");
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
        /// how wide the window is, in pixels: [`WIDE`] unless a test narrows it
        wide: f32,
        /// the time of the next frame, in seconds, for egui's smoothed scrolling
        time: f64,
        /// Whether the view's pick finds the placed bricks of the form being
        /// edited: the GPU's pick, done here by the ray through the pixel
        /// and the boxes of those bricks. Without it a ray meets the floor.
        pick: bool,
    }

    impl Window {
        fn new(ratio: f32) -> Window {
            Window { context: egui::Context::default(), camera: camera(), ratio, last: None, said: None, wide: WIDE as f32, time: 0.0, pick: false }
        }

        fn frame(&mut self, state: &mut State, events: Vec<egui::Event>) {
            self.context.set_pixels_per_point(self.ratio);
            self.time += 1.0 / 60.0;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(self.wide, HIGH as f32) / self.ratio)), events, time: Some(self.time), ..Default::default() };
            let mut asked = None;
            let _ = self.context.run_ui(input, |ui| asked = Some(crate::panel::show(ui, state)));
            let asked = asked.expect("the panel was not drawn");
            // the boxes of the placed bricks of the form being edited, in the world (on a level grid), for the pick
            let standing = state.standing();
            let boxes: Vec<(DVec3, DVec3)> = if self.pick && state.is_bricks() { state.spec.bricks.iter().map(|b| (standing + DVec3::from_array(b.low.map(|u| u as f64 / 2.0)), standing + DVec3::from_array(b.high().map(|u| u as f64 / 2.0)))).collect() } else { Vec::new() };
            let camera = self.camera.clone();
            let hit = move |pixel: three_d::PhysicalPoint| -> Option<(DVec3, usize)> {
                let (o, d) = (camera.position_at_pixel(pixel), camera.view_direction_at_pixel(pixel));
                let (origin, dir) = (DVec3::new(o.x as f64, o.y as f64, o.z as f64), DVec3::new(d.x as f64, d.y as f64, d.z as f64));
                // where the ray first enters each box (https://en.wikipedia.org/wiki/Slab_method), the nearest
                boxes.iter().filter_map(|(lo, hi)| {
                    let (mut near, mut far) = (0.0f64, f64::INFINITY);
                    for k in 0..3 {
                        let (a, b) = ((lo[k] - origin[k]) / dir[k], (hi[k] - origin[k]) / dir[k]);
                        (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
                    }
                    (near <= far).then_some(near)
                }).min_by(f64::total_cmp).map(|t| (origin + dir * t, 0))
            };
            if let Some(said) = carry(state, &self.camera, self.ratio, asked.place, asked.carrying, &mut self.last, hit) {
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

    /// The colour of placed bricks has the right-click menu of a form's
    /// colours, to copy and paste a colour (the user, 2026-11-18: it did
    /// not open for a pasted prefab's bricks, whose colour was egui's own
    /// button), and Paste colour paints every brick picked. Real pointer
    /// events, as `panel`'s test of `colour_button` gives them.
    #[test]
    #[allow(deprecated)]
    fn the_colour_of_picked_bricks_has_the_copy_and_paste_menu() {
        let mut state = State::new();
        state.form = crate::state::Menu::Bricks;
        state.preset();
        let brick = |x: i32| brickloft_core::bricks::Brick::new(0, [x, 0, 0], [10, 10, 10, 255]);
        state.spec.bricks = std::sync::Arc::new(vec![brick(0), brick(40), brick(80)]);
        state.selected = vec![0, 1, 2];
        state.refresh(|| 0.0);
        let context = egui::Context::default();
        let red: crate::paint::Rgba = [200, 30, 40, 255];
        // a colour copied from elsewhere, as the menu's Copy colour keeps it
        context.data_mut(|data| data.insert_temp(egui::Id::new("copied colour"), red));
        let mut at: Option<Rect> = None;
        let mut paste: Option<Rect> = None;
        for frame in 0..12 {
            let mut input = egui::RawInput::default();
            if let (Some(rect), true) = (at, frame < 8) {
                let pos = rect.center();
                input.events.push(egui::Event::PointerMoved(pos));
                if frame == 3 || frame == 4 {
                    input.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: frame == 3, modifiers: Default::default() });
                }
            }
            if let (Some(rect), true) = (paste, frame >= 8) {
                let pos = rect.center();
                input.events.push(egui::Event::PointerMoved(pos));
                if frame == 9 || frame == 10 {
                    input.events.push(button(pos, frame == 9));
                }
            }
            let _ = context.run(input, |context| {
                egui::SidePanel::left("panel").show(context, |ui| at = Some(bricks(ui, &mut state).rect));
                if frame == 6 {
                    assert!(egui::Popup::is_any_open(context), "the menu did not open on a right click");
                }
            });
            if frame == 6 {
                // (the menu's last item, Paste colour, at the foot of its area)
                paste = context.memory(|m| m.layer_ids().filter(|l| l.order == egui::Order::Foreground).find_map(|l| m.area_rect(l.id))).map(|r| Rect::from_center_size(r.center_bottom() - Vec2::new(0.0, 14.0), Vec2::ZERO));
            }
        }
        assert!(paste.is_some(), "no menu was drawn");
        assert!(state.spec.bricks.iter().all(|b| b.colour == red), "Paste colour did not paint every brick picked: {:?}", state.spec.bricks.iter().map(|b| b.colour).collect::<Vec<_>>());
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
                assert!(b.low[k] as f64 / 2.0 - 0.5 <= met[k] && met[k] <= b.high()[k] as f64 / 2.0 + 0.5, "at a scale of {ratio}: the pointer met the floor at {met:?}, the brick is at {:?} units", b.low);
            }
            assert_eq!(b.low[2] as f64 / 2.0, floor, "not on the floor");
            assert_eq!(state.others.len(), 0, "a form was made before the brick was let go");
            let drawn_before = state.drawn_from();
            assert_eq!(window.let_go(&mut state, to).as_deref(), Some("Placed a microbrick"));
            // the brick shown is the brick placed, in a Bricks form made for it, the form that was edited kept
            assert!(state.is_bricks() && state.others.iter().any(|o| crate::state::Menu::of(o.spec.form) == editing));
            assert_eq!(*state.spec.bricks, vec![b]);
            // built and handed to the view
            assert_ne!(state.drawn_from(), drawn_before, "the view would not draw the bricks again");
            assert!(state.painted().iter().any(|(cell, _, form, place)| *form == 0 && cell.min == b.cell().min && cell.ext == b.ext() && [0, 1, 2].map(|k| place[k] - state.place[k]) == b.odd()), "the brick is not among the bricks drawn");
            // Another carried to the same spot is shown where it would go,
            // on top of the first, which is where it is placed, in the same form.
            let forms = state.others.len();
            window.carry_to(&mut state, 0, to, |_| {});
            let on_top = state.carried.clone().expect("the second brick is not shown");
            assert_eq!(on_top.brick.low, [b.low[0], b.low[1], b.low[2] + 4], "shown where it would overlap the first");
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
        assert_eq!(state.spec.bricks[0].low, [10, 0, 0], "moved by its x arrow");
        // its body taken hold of on top and dragged towards the camera with
        // Ctrl: on the level, its height kept
        let top = DVec3::new(6.0, 1.0, 2.0) + standing;
        let (_, dir) = ray_at(&camera, top);
        assert_eq!(state.click_brick(top, dir, false), Some(true));
        state.stack = true;
        let (origin, dir) = ray_at(&camera, top - DVec3::Y * 6.0);
        state.drag(Handle::Bricks, origin, dir, view);
        assert_eq!(state.spec.bricks[0].low, [10, -12, 0], "with Ctrl, a drag towards the camera changed its height");
        // Ctrl let go with the pointer still: no jump; then a drag without it goes up as well
        state.stack = false;
        state.drag(Handle::Bricks, origin, dir, view);
        assert_eq!(state.spec.bricks[0].low, [10, -12, 0], "letting go of Ctrl moved it");
        let (origin, dir) = ray_at(&camera, top - DVec3::Y * 6.0 + DVec3::Z * 4.0);
        state.drag(Handle::Bricks, origin, dir, view);
        assert!(state.spec.bricks[0].low[2] > 0, "without Ctrl, a drag up the screen did not lift it");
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
        state.place_exactly(Brick::new(0, [0, 20, 0], [255; 4])).unwrap();
        state.selected = vec![0, 1];
        assert!(state.handles().is_empty(), "dots with two bricks picked");
    }

    /// The search matches each word anywhere in a brick's name in the
    /// palette or its asset name, whatever the case.
    #[test]
    fn the_search_finds_bricks_by_either_name() {
        let found = |search: &str| CATALOGUE.iter().filter(|a| matches(a, search)).map(|a| a.name).collect::<Vec<_>>();
        assert_eq!(found("").len(), CATALOGUE.len());
        assert_eq!(found("pole"), ["PB_DefaultPole"]);
        assert!(found("oct").len() == 9 && found("oct").iter().all(|n| n.contains("Octo")), "{:?}", found("oct"));
        assert_eq!(found("B_2x2"), ["B_2x2_Round", "B_2x2F_Round", "B_2x2F_Octo", "B_2x2F_Octo_Converter_Inv", "B_2x2f_Plate_Center", "B_2x2f_Plate_Center_Inv"]);
        assert_eq!(found("ROUND"), found("round"));
        assert!(found("round").contains(&"PB_DefaultMicroRoundHalf") && found("round").contains(&"B_1x1_Round"));
        assert_eq!(found("plate round"), found("round plate"));
        assert!(found("nothing like this").is_empty());
    }

    /// The pointer's click on the search box, and text typed there.
    fn type_in(window: &mut Window, state: &mut State, text: &str) {
        let at = window.context.read_response(search_id()).expect("no search box").rect.center();
        window.frame(state, vec![egui::Event::PointerMoved(at), button(at, true)]);
        window.frame(state, vec![button(at, false)]);
        window.frame(state, vec![egui::Event::Text(text.into())]);
        window.frame(state, Vec::new());
    }

    /// The icons drawn in the last frame, by their number in the catalogue.
    fn drawn(window: &Window) -> Vec<usize> {
        (0..entries().len()).filter(|&n| window.context.read_response(icon_id(n)).is_some()).collect()
    }

    /// The bar is one row of icons that scrolls sideways, as high in a
    /// window too narrow for them as in one wide enough and with any
    /// number of them shown; the wheel over it scrolls it, and the search
    /// box stays put. Typing in the search box shows only the bricks that
    /// match, and Escape there shows them all again. All by the pointer and
    /// keys as egui is given them (the user, 2026-11-18).
    #[test]
    fn the_bar_is_one_row_that_scrolls_and_the_search_filters_it() {
        let mut state = State::new();
        let mut window = Window::new(1.0);
        window.wide = 900.0;
        for _ in 0..2 {
            window.frame(&mut state, Vec::new());
        }
        let high = state.view_top;
        assert_eq!(drawn(&window).len(), entries().len());
        let rects: Vec<Rect> = (0..entries().len()).map(|n| window.context.read_response(icon_id(n)).unwrap().rect).collect();
        assert!(rects.iter().all(|r| (r.top() - rects[0].top()).abs() < 0.5), "the icons are not one row");
        assert!(rects.last().unwrap().right() > window.wide, "the row fits a narrow window, so nothing here scrolls");
        // the scroll bar is under the icons, inside the bar
        assert!(high > rects[0].bottom() + 2.0, "no room for the scroll bar under the icons: the bar ends at {high}, the icons at {}", rects[0].bottom());
        // as high in a window wide enough for every icon
        window.wide = 3000.0;
        window.frame(&mut state, Vec::new());
        window.frame(&mut state, Vec::new());
        assert_eq!(state.view_top, high, "the bar's height changed with the window's width");
        window.wide = 900.0;
        window.frame(&mut state, Vec::new());
        // the wheel over the icons scrolls them sideways; the search box stays where it is
        let (first, field) = (window.context.read_response(icon_id(0)).unwrap().rect.left(), window.context.read_response(search_id()).unwrap().rect);
        let over = window.context.read_response(icon_id(2)).unwrap().rect.center();
        window.frame(&mut state, vec![egui::Event::PointerMoved(over)]);
        for _ in 0..30 {
            window.frame(&mut state, vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, -60.0), phase: egui::TouchPhase::Move, modifiers: Default::default() }]);
        }
        for _ in 0..30 {
            window.frame(&mut state, Vec::new());
        }
        let now = window.context.read_response(icon_id(0)).map(|r| r.rect.left());
        assert!(now.is_none_or(|x| x < first - 100.0), "the wheel did not scroll the row: its first icon went from {first} to {now:?}");
        assert_eq!(window.context.read_response(search_id()).unwrap().rect, field, "the search box moved with the row");
        assert_eq!(state.view_top, high);
        // typed in: only the octagonal bricks, the bar as high
        type_in(&mut window, &mut state, "oct");
        assert_eq!(state.brick_search, "oct");
        let octagonal: Vec<usize> = (0..CATALOGUE.len()).filter(|&n| CATALOGUE[n].label.contains("octagon")).collect();
        assert_eq!(drawn(&window), octagonal);
        assert_eq!(state.view_top, high, "the bar's height changed with the number of icons");
        // a word that matches nothing: no icons, the bar as high
        type_in(&mut window, &mut state, "zzz");
        assert!(drawn(&window).is_empty());
        assert_eq!(state.view_top, high, "the bar shrank with no icons in it");
        // Escape in the box empties it, and every brick is back
        window.frame(&mut state, vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
        window.frame(&mut state, Vec::new());
        assert_eq!(state.brick_search, "");
        assert_eq!(drawn(&window).len(), entries().len());
    }

    /// A round brick a stud wide, found by the search and dragged from the
    /// bar onto the middle of a plate two studs wide, lands centred on it:
    /// half a cell off the plate's cells, which it could not when bricks
    /// stood on whole cells (the user, 2026-11-18). Its x arrow then moves
    /// it half a cell, and a drag of the brick itself with Ctrl half a cell
    /// back, its height kept, centred again. The bar by pointer events and
    /// the view by the ray through the pixel the pointer is at.
    #[test]
    fn a_round_brick_from_the_bar_lands_centred_on_a_plate_and_moves_by_half_cells() {
        use crate::state::Handle;
        let mut window = Window::new(1.0);
        window.pick = true;
        let mut state = State::new();
        state.refresh(|| 0.0);
        let plate = Brick::new(brickloft_core::bricks::find("B_2x2f_Plate_Center").unwrap(), [0, 0, 0], [120, 120, 130, 255]);
        state.add_form(brickloft_core::spec::Spec { form: brickloft_core::spec::Form::Bricks, bricks: std::sync::Arc::new(vec![plate]), ..Default::default() });
        // (alone, at the origin, in front of the camera as the editor starts it)
        state.others.clear();
        state.place = [0; 3];
        state.refresh(|| 0.0);
        state.lock = crate::state::Lock::Free;
        for _ in 0..2 {
            window.frame(&mut state, Vec::new());
        }
        type_in(&mut window, &mut state, "1x1 round brick");
        let round = brickloft_core::bricks::find("B_1x1_Round").unwrap() as usize;
        assert_eq!(drawn(&window), [round]);
        // the pointer a little off the middle of the plate's top, which is 10 cells across and 2 high
        let standing = state.standing();
        let aim = standing + DVec3::new(5.3, 4.8, 2.0);
        let pixel = window.camera.pixel_at_position(three_d::vec3(aim.x as f32, aim.y as f32, aim.z as f32));
        let to = [pixel.x, pixel.y];
        window.carry_to(&mut state, round, to, |_| {});
        assert_eq!(window.let_go(&mut state, to).as_deref(), Some("Placed a 1x1 round brick"));
        assert_eq!(state.spec.bricks.len(), 2);
        let b = state.spec.bricks[1];
        assert_eq!(b.low, [5, 5, 4], "not centred on the plate");
        assert_eq!(b.odd(), [1, 1, 0], "not half a cell off the plate's cells");
        assert_eq!(brickloft_core::bricks::first_overlap(&state.spec.bricks), None);
        // its x arrow, taken hold of a little way along and dragged half a cell
        let view = DVec3::new(-22.0, 42.0, -20.0).normalize();
        assert_eq!(state.selection(), [1]);
        let (middle, reach) = state.gizmo().unwrap();
        let held = middle + DVec3::X * (reach[0] * 0.7);
        let (origin, dir) = ray_at(&window.camera, held);
        assert!(state.hold_arrow(0, origin, dir));
        let (origin, dir) = ray_at(&window.camera, held + DVec3::X * 0.5);
        state.drag(Handle::Slide(0), origin, dir, view);
        assert_eq!(state.spec.bricks[1].low, [6, 5, 4], "the arrow did not move it half a cell");
        // its body taken hold of on its top (8 cells up: the plate's 2 and its 6) and dragged half a cell back with Ctrl: on the level
        let top = standing + DVec3::new(5.5, 5.0, 8.0);
        let (_, dir) = ray_at(&window.camera, top);
        assert_eq!(state.click_brick(top, dir, false), Some(true));
        state.stack = true;
        let (origin, dir) = ray_at(&window.camera, top - DVec3::X * 0.5);
        state.drag(Handle::Bricks, origin, dir, view);
        assert_eq!(state.spec.bricks[1].low, [5, 5, 4], "not back in the middle, on the level");
    }
}

