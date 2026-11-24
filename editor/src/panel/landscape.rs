//! The Landscape form's controls in the side panel, and its brush.

use super::*;
use brickloft_core::grass::{Grass, GrassTable};

/// The Landscape's settings: each one's label, range and help (see `brickloft_core::grass::settings`).
const T: &GrassTable = &Grass::TABLE;

/// The controls of a lawn: its colours, its blades, its water and ground,
/// the brush, and Randomize. Its settings are its own
/// (`brickloft_core::grass::Grass`); they were a plant's, kept in fields
/// meant for other things, until the lawn became the Landscape form.
pub(super) fn landscape(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::grass::{LEAST_HEIGHT, USUAL_SIZE};
    // (The ground is always the game's studded plates on the stud grid,
    // with tufts of grass over them as thickly as Grass coverage says: the
    // user, 2026-11-22, merged the styles Blades and Studded plates into
    // one. Its plates are on the world's studs, so that they line up with
    // studded bricks beside it: see `state::on_studs`.)
    if let Some(note) = state.studs_note() {
        note_line(ui, note, T.coverage.help);
    }
    // (the user, 2026-11-22: one slider for the whole landscape's size, in place of dragging each dot: it moves the dots and the touches out from their middle, see `state::scale_area`)
    let mut grass = state.spec.grass;
    // (a number to type or drag, not a slider: the user, 2026-11-23, "make the 'Area Size' for the Landscape a value input not a slider")
    let area = helped(ui, T.area.help, |ui| ui.horizontal(|ui| {
        let typed = ui.add(egui::DragValue::new(&mut grass.area).range(T.area.low as i32..=T.area.high as i32).suffix(T.area.unit).speed(1.0));
        ui.label(T.area.label);
        typed
    }).inner);
    if area.changed() {
        state.change_landscape(grass);
    }
    // (No list of the ground's colour sets: the Climate list sets them,
    // further down, with the plants, as the user asked, 2026-11-20. The
    // colours are still changed by hand in the palette.)
    // (why the ground is not as deep as the brush dug it, said under Max depth: see `State::depth_note`)
    let held = state.depth_note();
    let s = &mut state.spec;
    // (the tufts' own controls only where there are tufts: at no coverage the ground is bare plates)
    slider(ui, &mut s.grass.coverage, &T.coverage);
    let bladed = s.grass.coverage > 0;
    let mut height = s.rise.unwrap_or(USUAL_SIZE.0);
    if bladed && helped(ui, help("grass_blades"), |ui| ui.add(Slider::new(&mut height, LEAST_HEIGHT..=largest.max(LEAST_HEIGHT)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text("Blade length"))).changed() {
        s.rise = Some(height);
    }
    // (No reach to each side: a landscape is the area inside its dots, the
    // user, 2026-11-19, who found that lowering the ground grew it past
    // what the reach said, and the reach no use to set by hand. How curvy
    // its edge is, in place of the ticks for a closed outline and sharp
    // corners, which said nothing of a landscape that it is not always.)
    let g = &mut s.grass;
    slider(ui, &mut g.curvy, &T.curvy);
    slider(ui, &mut g.water, &T.water);
    // (a pond is a hollow pushed down deeper than the water stands: see `brickloft_core::grass`)
    slider(ui, &mut g.reeds, &T.reeds);
    tick(ui, &mut g.raised, &T.raised);
    slider(ui, &mut g.cliffs, &T.cliffs);
    // (the user, 2026-11-19: a mound was an even staircase; rough, its flanks are terraces and lumps, see `brickloft_core::grass::roughened`)
    slider(ui, &mut g.rough, &T.rough);
    // (the user's request of 2026-11-18: a landscape's edge sloped down to the ground, so that it does not hover; the slider only while it slopes, as it means nothing otherwise)
    // (the user, 2026-11-19: a floating island, its underside of rock in place of the slope at its edge, and floating on purpose)
    tick(ui, &mut g.island, &T.island);
    if g.island {
        slider(ui, &mut g.protrude, &T.protrude);
        // (the user, 2026-11-22: hanging points pulled apart, and how many, so that each reads on its own at a high Protrusion; see `brickloft_core::grass::underside`)
        slider(ui, &mut g.separation, &T.separation);
        slider(ui, &mut g.tips, &T.tips);
        // (the user, 2026-11-22: how far a waterfall off the island's edge falls past its rock, see `brickloft_core::grass::Grass::fall`)
        slider(ui, &mut g.fall, &T.fall);
    } else {
        tick(ui, &mut g.edge, &T.edge);
        if g.edge {
            // (to near vertical, on a scale that gives the gentle grades their room: above 100%, 45 degrees, a player cannot walk up it)
            slider(ui, &mut g.slope, &T.slope);
        }
    }
    // (the user, 2026-11-19: digging grows the landscape outward by its bank, and this holds how far)
    slider(ui, &mut g.depth, &T.depth);
    if let Some(note) = &held {
        note_line(ui, note, T.depth.help);
    }
    brush(ui, &mut state.brush, &mut state.touched, s, largest);
    foliage(ui, &mut state.foliage);
    let g = &mut s.grass;
    // (see `brz::stuff_of`)
    tick(ui, &mut g.frozen, &T.frozen);
    if bladed {
        tick(ui, &mut g.passable, &T.passable);
    }
    ui.label("Drag its yellow dots to lay it out: they are its edge.");
    let g = &mut s.grass;
    seed_row(ui, &mut g.seed, T.seed.help);
    // A landscape from one press: beside the seed's Another, which goes
    // on meaning other blades on the same ground. Each press is the next
    // landscape, so pressing again is how to see another. How thickly it
    // plants and which landscape it made are saved with the lawn.
    // What it plants (the user, 2026-11-19): a climate, each with its own
    // kinds, and how thickly each group grows.
    let was = state.spec.grass.climate;
    let mut climate = was;
    helped(ui, T.climate.help, |ui| {
        ComboBox::from_label(T.climate.label).selected_text(climate.title()).show_ui(ui, |ui| {
            for (each, _) in brickloft_core::grass::land::CLIMATES {
                ui.selectable_value(&mut climate, each, each.title());
            }
        })
    });
    if climate != was {
        state.set_climate(climate);
    }
    if let Some(note) = state.colours_note().map(str::to_string) {
        note_line(ui, note, T.climate.help);
    }
    // (the user, 2026-11-19: wider rivers and larger ponds. River width widens the streams of raised ponds at once, and Randomize's river when it next makes one)
    // (a plated style's rivers a stud wide at the least: a narrower width asked for is set to it, and why is said under the slider)
    let mut grass = state.spec.grass;
    if slider(ui, &mut grass.river, &T.river).changed() {
        state.change_landscape(grass);
    }
    if let Some(note) = state.river_note().map(str::to_string) {
        note_line(ui, note, T.river.help);
    }
    // (the user, 2026-11-22: "There is still no pond/river depth slider". No deeper than Max depth less where the water stands: a deeper one asked for is set to that, and why is said under them. Moved, the ground under the water moves, and the plants Randomize set follow it once the slider is let go, see `State::settle_ground`)
    // (and a Max depth or a water level changed above that holds them: they are set to what is built, and why is said, as when they are moved)
    let mut grass = state.spec.grass;
    let held = grass.clamped();
    if [held.river_depth, held.pond_depth] != [grass.river_depth, grass.pond_depth] {
        state.change_landscape(grass);
        grass = state.spec.grass;
    }
    let river = slider(ui, &mut grass.river_depth, &T.river_depth).changed();
    if slider(ui, &mut grass.pond_depth, &T.pond_depth).changed() || river {
        state.change_landscape(grass);
    }
    if let Some(note) = state.water_depth_note().map(str::to_string) {
        note_line(ui, note, T.pond_depth.help);
    }
    // (the user, 2026-11-20: wider shores. A plated style's is whole studs: another width asked for is set to the nearest, and why is said under the slider)
    let mut grass = state.spec.grass;
    if slider(ui, &mut grass.shore, &T.shore).changed() {
        state.change_landscape(grass);
    }
    if let Some(note) = state.shore_note().map(str::to_string) {
        note_line(ui, note, T.shore.help);
    }
    // (the user, 2026-11-19: one tick for every plant the landscape sets, apart from each Plant form's own; the plants already set follow it)
    let mut grass = state.spec.grass;
    if tick(ui, &mut grass.soft, &T.soft).changed() {
        state.change_landscape(grass);
    }
    // What only Randomize reads, under a heading of its own, so that a
    // slider that changes nothing until the next press is not taken for
    // one that does nothing (the user, 2026-11-22: "a 'Randomization
    // Settings' section"). River depth and Pond depth are not here: they
    // act at once, and Randomize digs its water as deep as they say (the
    // user's correction, 2026-11-22). Open unless closed, its state egui's.
    egui::CollapsingHeader::new("Randomization Settings").default_open(true).show(ui, |ui| {
        ui.label("Used when Randomize is pressed: changing these changes nothing until the next press.");
        let g = &mut state.spec.grass;
        slider(ui, &mut g.foliage, &T.foliage);
        slider(ui, &mut g.bushes, &T.bushes);
        slider(ui, &mut g.flowers, &T.flowers);
        slider(ui, &mut g.fungi, &T.fungi);
        // (the user, 2026-11-22: a grass intensity one can see, among Randomize's options: each press sets Grass coverage about it, see `land::cover`)
        slider(ui, &mut g.cover, &T.cover);
        slider(ui, &mut g.pond, &T.pond);
        // (the user, 2026-11-23: a real terrain of hills, ridges and valleys in place of Hill size, as broad as the landscape and as high as this; see `brickloft_core::grass::terrain`)
        slider(ui, &mut g.relief, &T.relief);
        // (the user, 2026-11-23: the least and the most of what Randomize varies from plant to plant, a row each with a Min and a Max column; see `brickloft_core::grass::land::Ranges`)
        ranges(ui, "randomize_ranges", &mut [(&mut g.tree_height, &T.tree_height), (&mut g.trunk, &T.trunk), (&mut g.lean, &T.lean), (&mut g.ivy, &T.ivy), (&mut g.vines, &T.vines)]);
    });
    let (mut pressed, mut clear) = (false, false);
    // (the user, 2026-11-21: a button to take away the plants Randomize set, greyed where there are none)
    let made = state.randomized_plants();
    ui.horizontal(|ui| {
        pressed = helped(ui, help("grass_randomize"), |ui| ui.button("Randomize")).clicked();
        clear = helped(ui, help("grass_clear_plants"), |ui| ui.add_enabled(made > 0, egui::Button::new("Clear plants")).on_disabled_hover_text("This landscape has no plants Randomize set.")).clicked();
        if state.spec.grass.landscape > 0 {
            ui.label(format!("Landscape {}", state.spec.grass.landscape));
        }
        let waiting = state.owed();
        if waiting > 0 {
            ui.label(format!("({waiting} plants still to build)"));
        }
    });
    if pressed {
        let (seed, density) = (state.spec.grass.landscape + 1, state.spec.grass.foliage);
        // (composed behind the window, and told in a toast when it is done: see `State::begin_randomize`)
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(why) = state.begin_randomize(seed, density, false) {
            state.toast = Some((why, None));
        }
        #[cfg(target_arch = "wasm32")]
        {
            let told = state.randomize_lawn(seed, density).map_or_else(|why| why, |made| made.told(state.spec.grass.facing));
            state.toast = Some((told, None));
        }
    }
    if clear {
        let gone = state.clear_plants();
        state.toast = Some((format!("Took away {gone} plants; Ctrl+Z puts them back"), None));
    }
    if let Some(note) = state.planting_note().map(str::to_string) {
        note_line(ui, note, help("grass_randomize"));
    }
    // (the plants Randomize set follow ground a change moved, once it is let go of: see `State::settle_ground`)
    state.settle_ground(!ui.input(|i| i.pointer.any_down()));
}

/// The Foliage Brush's settings (see `state::foliage`): on, Alt + drag
/// paints what Type says over the landscape at the Brush's Range, as
/// thickly as Intensity says, or with Remove clears it.
fn foliage(ui: &mut Ui, foliage: &mut crate::state::Foliage) {
    use crate::state::FoliageKind;
    helped(ui, help("foliage_brush"), |ui| ui.checkbox(&mut foliage.on, "Foliage Brush: Alt + drag paints foliage"));
    if !foliage.on {
        return;
    }
    helped(ui, help("foliage_type"), |ui| {
        ComboBox::from_label("Type")
            .selected_text(foliage.kind.name())
            .show_ui(ui, |ui| {
                for kind in FoliageKind::ALL {
                    ui.selectable_value(&mut foliage.kind, kind, kind.name());
                }
            })
            .response
    });
    helped(ui, help("foliage_intensity"), |ui| ui.add(Slider::new(&mut foliage.intensity, 0..=100).text("Intensity")));
    helped(ui, help("foliage_remove"), |ui| ui.checkbox(&mut foliage.remove, "Remove"));
}

/// The brush grass's ground is shaped with, and the touch last made with it.
///
/// A touch is a point added to the form, so it is undone, saved and
/// copied as any added point is. A brush dragged over the ground, as in
/// a game with terrain, was the other way to do it, and was not taken:
/// the ground it leaves would have to be kept as a grid of heights in
/// the form, where everything a form keeps now is a few numbers a person
/// can read and change, and a stroke would be hundreds of them. Touches
/// with a wide range do what strokes do, one at a time.
fn brush(ui: &mut Ui, brush: &mut crate::state::Brush, touched: &mut Option<usize>, s: &mut brickloft_core::spec::Spec, largest: f64) {
    use crate::state::{Action, Brush};
    ui.label("Shape the ground: Alt + click on the grass and, with the button still down, drag up to raise the ground there or down to lower it. Then hold Ctrl as well to paint a stroke of touches at that height as you move. The settings here are for touches still to be made. Drag a touch's orange dot up or down to change it, and Alt + right-click takes it off.");
    let named = |action: Action| match action {
        Action::Elevation => "Elevation",
        Action::Flatten => "Flatten",
    };
    // the touch being changed, if there is one: the sliders show it, and change it and the brush together
    let touch = touched.filter(|i| *i < s.pulls.len());
    if let Some(i) = touch {
        let by = s.pulls[i].1;
        (brush.range, brush.action, brush.sharp) = (if by.x > 0.0 { by.x } else { brush.range }, if Brush::flattens(by) { Action::Flatten } else { Action::Elevation }, brickloft_core::spec::is_sharp(by));
    }
    let was = *brush;
    helped(ui, help("grass_action"), |ui| {
        ComboBox::from_label("Brush").selected_text(named(brush.action)).show_ui(ui, |ui| {
            let actions = [Action::Elevation, Action::Flatten];
            for n in in_order(&actions.map(named), 0) {
                ui.selectable_value(&mut brush.action, actions[n], named(actions[n]));
            }
        })
        .response
    });
    helped(ui, help("grass_range"), |ui| ui.add(Slider::new(&mut brush.range, brickloft_core::tree::LEAST_RANGE..=largest.min(200.0)).logarithmic(true).step_by(1.0).text("Range")));
    // A touch already made has its height or level here. A new one has
    // none to set: Elevation's is how far the mouse is dragged, and
    // Flatten's the height of the ground where it is clicked. (There was
    // an Intensity slider for the pushes up and down, set before the
    // click. With one Elevation mode the drag says how far, and which
    // way, so the slider went.)
    let mut level = touch.map_or(0.0, |i| s.pulls[i].1.z);
    if touch.is_some() {
        let most = largest.min(100.0);
        match brush.action {
            Action::Flatten => helped(ui, help("grass_level"), |ui| ui.add(Slider::new(&mut level, 0.0..=most).step_by(0.5).text("Level"))),
            Action::Elevation => helped(ui, help("grass_height"), |ui| ui.add(Slider::new(&mut level, -most..=most).step_by(0.5).text("Height"))),
        };
    }
    // (A sharp edge is what makes a cliff under a level top: the easing
    // brush is steepest half way out, `pi * height / (2 * range)`, which
    // passes 45 degrees only where the height is two thirds of the range.)
    helped(ui, help("grass_sharp"), |ui| ui.checkbox(&mut brush.sharp, "Sharp edge (a table or a pit with steep sides)"));
    if let Some(i) = touch {
        let was_level = s.pulls[i].1.z;
        if *brush != was || level != was_level {
            // (made a flattening touch, it flattens to the height it had raised the ground to, or to the floor if it had lowered it)
            // (a river's point or a pond's touch keeps its kind: its range is the river's reach or the pond's there, and its amount its bed's height or depth, see `spec::RIVER`)
            let by = s.pulls[i].1;
            s.pulls[i].1 = if brickloft_core::spec::is_shaped(by) { brickloft_core::DVec3::new(brush.range, by.y, level) } else { brush.touch(if brush.action == Action::Flatten { level.max(0.0) } else { level }) };
        }
        ui.horizontal(|ui| {
            ui.label(format!("Changing touch {} of {}.", i + 1, s.pulls.len()));
            if ui.button("Next").clicked() {
                // (the terrain Randomize laid is no touch of the brush to change here: see `brickloft_core::spec::TERRAIN`)
                let n = s.pulls.len();
                *touched = (1..=n).map(|k| (i + k) % n).find(|k| !brickloft_core::spec::is_terrain(s.pulls[*k].1));
            }
            if ui.button("Done").clicked() {
                *touched = None;
            }
        });
    } else if let Some(last) = s.pulls.iter().rposition(|(_, by)| !brickloft_core::spec::is_terrain(*by)) {
        if ui.button("Change a touch already made").clicked() {
            *touched = Some(last);
        }
    }
}
