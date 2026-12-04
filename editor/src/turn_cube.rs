//! The cube R held chooses on (see `state::turning`): drawn over the view
//! at the middle of what turns, a face for each of the six ways its top
//! may face in its grid, the one the cursor chooses lit and named, the one
//! it faces now outlined. Let go of R to turn it.
//!
//! Drawn as the rulers are (`ruler`), by the panel's 2D painter from
//! points of the scene projected to the screen, and not as geometry in the
//! scene: so both renderers show it with nothing of their own, it carries
//! its words, and it is never hidden behind the bricks it is about.

use crate::state::turning::{along, FACES};
use crate::state::{out_of_grid, into_grid, State};
use brickloft_core::DVec3;
use three_d::egui::{self, Align2, Color32, FontId, Stroke};
use three_d::{vec3, Camera, InnerSpace};

const CHOSEN: Color32 = Color32::from_rgba_premultiplied(150, 115, 30, 170);
const OTHER: Color32 = Color32::from_rgba_premultiplied(40, 44, 52, 70);
const EDGE: Color32 = Color32::from_rgb(236, 236, 242);
const NOW: Color32 = Color32::from_rgb(90, 170, 255);

/// Draw the cube of `state`'s form with face `chosen` lit; `left` is where
/// the panel ends, as for the rulers.
pub fn draw(ui: &egui::Ui, camera: &Camera, pixels_per_point: f32, left: f32, state: &State, chosen: usize) {
    let Some((middle, half)) = state.stand_cube() else { return };
    let mut view = ui.ctx().content_rect();
    view.min.x = view.min.x.max(left);
    let painter = ui.ctx().layer_painter(egui::LayerId::background()).with_clip_rect(view);
    let centre = into_grid(&state.spec, middle);
    let world = |p: DVec3| {
        let w = out_of_grid(&state.spec, p);
        vec3(w.x as f32, w.y as f32, w.z as f32)
    };
    // a face's middle and its four corners, in the world
    let face = |f: usize| {
        let (n, u, v) = (along(f), DVec3::AXES[(f / 2 + 1) % 3], DVec3::AXES[(f / 2 + 2) % 3]);
        let at = centre + n * half;
        (world(at), [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(a, b)| world(at + (u * a + v * b) * half)))
    };
    // the far faces first, so that the near ones are painted over them
    let mut order: Vec<usize> = (0..6).collect();
    order.sort_by(|a, b| (face(*b).0 - camera.position()).magnitude2().total_cmp(&(face(*a).0 - camera.position()).magnitude2()));
    let now = state.top_faces();
    for f in order {
        let (_, corners) = face(f);
        let Some(points) = corners.iter().map(|c| crate::ruler::on_screen(camera, pixels_per_point, *c)).collect::<Option<Vec<_>>>() else { continue };
        let fill = if f == chosen { CHOSEN } else { OTHER };
        let stroke = if f == now { Stroke::new(2.5_f32, NOW) } else { Stroke::new(1.0_f32, EDGE) };
        painter.add(egui::Shape::convex_polygon(points, fill, stroke));
    }
    if let Some(at) = crate::ruler::on_screen(camera, pixels_per_point, face(chosen).0) {
        let said = if chosen == now { format!("Top faces {} already", FACES[chosen]) } else { format!("Top to {}: let go of R to turn", FACES[chosen]) };
        // (a dark copy under the light one, as the rulers' numbers have, reads against bricks and floor alike)
        let font = FontId::proportional(14.0);
        painter.text(at + egui::vec2(1.0, 1.0), Align2::CENTER_BOTTOM, &said, font.clone(), Color32::from_rgb(20, 22, 26));
        painter.text(at, Align2::CENTER_BOTTOM, said, font, EDGE);
    }
}
