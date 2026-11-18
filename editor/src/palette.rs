//! The brick palette: every brick the editor can draw as an icon, to be
//! dragged into the view and placed (see `State::drop_brick`); and the
//! panel's section for a Bricks form, its mode, its bricks picked and
//! their colour.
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
use crate::state::{BrickMode, State};
use brickloft_core::bricks::{Brick, Material, CATALOGUE, MATERIALS};
use three_d::egui::{self, Color32, Pos2, Rect, Sense, Ui, Vec2};
use std::sync::OnceLock;

/// How wide an icon is, in points.
const ICON: f32 = 44.0;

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

/// The palette, under the Form list: a grid of icons, each dragged into
/// the view to place one of that brick. Resting the pointer on one names
/// it, unless the tooltips are switched off.
pub fn show(ui: &mut Ui, state: &mut State) {
    egui::CollapsingHeader::new("Bricks to place").default_open(false).show(ui, |ui| {
        told(ui.label("Drag a brick into the view."), help("palette"));
        let per_row = ((ui.available_width() / (ICON + 4.0)).floor() as usize).max(1);
        let tint = [state.brick_colour[0], state.brick_colour[1], state.brick_colour[2]];
        egui::Grid::new("brick palette").spacing([4.0, 4.0]).show(ui, |ui| {
            for (n, asset) in CATALOGUE.iter().enumerate() {
                let id = egui::Id::new(("brick palette", n));
                let response = ui.dnd_drag_source(id, Carried(n as u16), |ui| {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
                    ui.painter().rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
                    paint(ui, rect, &icons()[n], tint);
                    response
                });
                if state.tooltips {
                    response.response.on_hover_text(format!("{}\n{}", asset.label, asset.name));
                }
                if (n + 1) % per_row == 0 {
                    ui.end_row();
                }
            }
        });
        missing(ui, state);
    });
}

/// A brick let go of over the view this frame: which, and where, in the
/// panel's points. Taken whether or not it lands on the view, so that it is
/// not left hanging on the pointer.
pub fn dropped(ui: &Ui, state: &State) -> Option<(u16, Pos2)> {
    let (released, pointer) = ui.input(|i| (i.pointer.any_released(), i.pointer.interact_pos()));
    if !released {
        return None;
    }
    let carried = egui::DragAndDrop::take_payload::<Carried>(ui.ctx())?;
    pointer.filter(|p| p.x > state.panel_right).map(|p| (carried.0, p))
}

/// The bricks the last paste left out, and where every name left out is
/// kept (see `missing`).
fn missing(ui: &mut Ui, state: &State) {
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

/// The panel's section for a Bricks form: its two modes, what is picked,
/// and the colour and material of the bricks picked.
pub fn bricks(ui: &mut Ui, state: &mut State) {
    let picked = state.selection();
    helped(ui, help("brick_mode"), |ui| {
        ui.label("Drag picked bricks to");
        ui.selectable_value(&mut state.brick_mode, BrickMode::Move, "Move (M)");
        ui.selectable_value(&mut state.brick_mode, BrickMode::Resize, "Resize (R)");
    });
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
}
