//! The Landscape form's controls in the side panel, and its brush.

use super::*;

/// The controls of a lawn: its colours, its blades, its water and ground,
/// the brush, and Randomize. Its settings are its own
/// (`brickloft_core::grass::Grass`); they were a plant's, kept in fields
/// meant for other things, until the lawn became the Landscape form.
pub(super) fn landscape(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::grass::{LEAST_HEIGHT, LEAST_SLOPE, MOST_CLIFFS, MOST_SLOPE, MOST_WATER, USUAL_SIZE};
    // How its ground is dressed (the user, 2026-11-20): blades, or the
    // game's studded plates and ramps on the stud grid. A drop-down of its
    // own at the top, since it changes what much of the panel under it
    // means. Only the two the user has asked for; the hybrids are read
    // from a save or the MCP and drawn as such, and shown here by name.
    let was = state.spec.grass.style;
    let mut style = was;
    helped(ui, help("grass_style"), |ui| {
        ComboBox::from_label("Style").selected_text(style.title()).show_ui(ui, |ui| {
            for each in brickloft_core::grass::style::OFFERED {
                ui.selectable_value(&mut style, each, each.title());
            }
        })
    });
    if style != was {
        state.spec.grass.style = style;
        // (onto the world's studs, so that its plates line up with studded bricks beside it: see `state::on_studs`)
        state.place = state.on_studs(state.place);
        state.scene += 1;
    }
    if let Some(note) = state.studs_note() {
        told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("grass_style"));
    }
    // (No list of the ground's colour sets: the Climate list sets them,
    // further down, with the plants, as the user asked, 2026-11-20. The
    // colours are still changed by hand in the palette.)
    // (why the ground is not as deep as the brush dug it, said under Max depth: see `State::depth_note`)
    let held = state.depth_note();
    let s = &mut state.spec;
    // (the blades' own controls only where there are blades: Studded plates has none, and its plants are set by Randomize)
    let bladed = s.grass.style.bladed();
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
    helped(ui, help("grass_curvy"), |ui| ui.add(Slider::new(&mut g.curvy, 0..=100).suffix("%").text("Curviness")));
    helped(ui, help("grass_water"), |ui| ui.add(Slider::new(&mut g.water, 0..=MOST_WATER).text("Water stands this far below it")));
    // (a pond is a hollow pushed down deeper than the water stands: see `brickloft_core::grass`)
    helped(ui, help("grass_reeds"), |ui| ui.add(Slider::new(&mut g.reeds, 0..=10).text("Reeds round the water")));
    helped(ui, help("grass_levels"), |ui| ui.checkbox(&mut g.raised, "Raised ponds, with streams and waterfalls"));
    helped(ui, help("grass_cliffs"), |ui| ui.add(Slider::new(&mut g.cliffs, 0..=MOST_CLIFFS).text("Cliffs")));
    // (the user, 2026-11-19: a mound was an even staircase; rough, its flanks are terraces and lumps, see `brickloft_core::grass::roughened`)
    helped(ui, help("grass_rough"), |ui| ui.add(Slider::new(&mut g.rough, 0..=100).suffix("%").text("Roughness")));
    // (the user's request of 2026-11-18: a landscape's edge sloped down to the ground, so that it does not hover; the slider only while it slopes, as it means nothing otherwise)
    // (the user, 2026-11-19: a floating island, its underside of rock in place of the slope at its edge, and floating on purpose)
    helped(ui, help("grass_island"), |ui| ui.checkbox(&mut g.island, "Floating island"));
    if g.island {
        let (least, most, _) = brickloft_core::grass::PROTRUDE;
        helped(ui, help("grass_protrude"), |ui| ui.add(Slider::new(&mut g.protrude, least..=most).suffix("%").text("Protrusion")));
    } else {
        helped(ui, help("grass_edge"), |ui| ui.checkbox(&mut g.edge, "Slope down to the ground at the edges"));
        if g.edge {
            // (to near vertical, on a scale that gives the gentle grades their room: above 100%, 45 degrees, a player cannot walk up it)
            helped(ui, help("grass_slope"), |ui| ui.add(Slider::new(&mut g.slope, LEAST_SLOPE..=MOST_SLOPE).logarithmic(true).suffix("%").text("Edge slope")));
        }
    }
    // (the user, 2026-11-19: digging grows the landscape outward by its bank, and this holds how far)
    let (least, most, _) = brickloft_core::grass::DEPTH;
    helped(ui, help("grass_depth"), |ui| ui.add(Slider::new(&mut g.depth, least..=most).text("Max depth")));
    if let Some(note) = &held {
        told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("grass_depth"));
    }
    brush(ui, &mut state.brush, &mut state.touched, s, largest);
    let g = &mut s.grass;
    // (see `brz::stuff_of`)
    helped(ui, help("grass_frozen"), |ui| ui.checkbox(&mut g.frozen, "Frozen pond (ice to stand on)"));
    if bladed {
        helped(ui, help("grass_passable"), |ui| ui.checkbox(&mut g.passable, "Blades can be walked through in the game"));
    }
    ui.label("Drag its yellow dots to lay it out: they are its edge.");
    let g = &mut s.grass;
    if bladed {
        helped(ui, help("grass_thick"), |ui| ui.add(Slider::new(&mut g.thick, 0..=100).suffix("%").text("How thick it grows")));
        helped(ui, help("grass_lean"), |ui| ui.add(Slider::new(&mut g.lean, 0..=100).suffix("%").text("Lean")));
    }
    seed_row(ui, &mut g.seed, help("grass_seed"));
    // A landscape from one press: beside the seed's Another, which goes
    // on meaning other blades on the same ground. Each press is the next
    // landscape, so pressing again is how to see another. How thickly it
    // plants and which landscape it made are saved with the lawn.
    // What it plants (the user, 2026-11-19): a climate, each with its own
    // kinds, and how thickly each group grows, in place of one Foliage
    // density, which a lawn saved with one gives all four.
    let was = state.spec.grass.climate;
    let mut climate = was;
    helped(ui, help("grass_climate"), |ui| {
        ComboBox::from_label("Climate").selected_text(climate.title()).show_ui(ui, |ui| {
            for (each, _) in brickloft_core::grass::land::CLIMATES {
                ui.selectable_value(&mut climate, each, each.title());
            }
        })
    });
    if climate != was {
        state.set_climate(climate);
    }
    if let Some((_, note)) = state.climate_note.as_ref().filter(|(said, _)| *said == state.spec.grass.climate) {
        told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("grass_climate"));
    }
    let g = &mut state.spec.grass;
    helped(ui, help("grass_foliage"), |ui| ui.add(Slider::new(&mut g.foliage, 0..=100).suffix("%").text("Trees")));
    helped(ui, help("grass_bushes"), |ui| ui.add(Slider::new(&mut g.bushes, 0..=100).suffix("%").text("Bushes")));
    helped(ui, help("grass_flowers"), |ui| ui.add(Slider::new(&mut g.flowers, 0..=100).suffix("%").text("Flowers")));
    helped(ui, help("grass_fungi"), |ui| ui.add(Slider::new(&mut g.fungi, 0..=100).suffix("%").text("Fungi")));
    // (the user, 2026-11-19: wider rivers and larger ponds. River width widens the streams of raised ponds at once, and Randomize's river when it next makes one)
    let g = &mut state.spec.grass;
    let (least, most, _) = brickloft_core::grass::RIVER;
    helped(ui, help("grass_river"), |ui| ui.add(Slider::new(&mut g.river, least..=most).suffix("%").text("River width")));
    // (a plated style's rivers a stud wide at the least: a narrower width asked for is set to it, and why is said under the slider)
    if let Some(note) = crate::state::plates_river(g) {
        state.river_note = Some((state.spec.grass.river, note));
    }
    if let Some(note) = state.river_note().map(str::to_string) {
        told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("grass_river"));
    }
    let g = &mut state.spec.grass;
    helped(ui, help("grass_pond"), |ui| ui.add(Slider::new(&mut g.pond, least..=most).suffix("%").text("Pond size")));
    // (the user, 2026-11-19: one tick for every plant the landscape sets, apart from each Plant form's own; the plants already set follow it)
    if helped(ui, help("grass_soft"), |ui| ui.checkbox(&mut g.soft, "Leaves can be walked through in the game")).changed() {
        state.soften_plants();
    }
    let mut pressed = false;
    ui.horizontal(|ui| {
        pressed = helped(ui, help("grass_randomize"), |ui| ui.button("Randomize")).clicked();
        if state.spec.grass.landscape > 0 {
            ui.label(format!("Landscape {}", state.spec.grass.landscape));
        }
        let waiting = state.owed();
        if waiting > 0 {
            ui.label(format!("({waiting} plants still to build)"));
        }
    });
    if pressed {
        match state.randomize_lawn(state.spec.grass.landscape + 1, state.spec.grass.foliage) {
            Ok(made) => {
                let fall = made.fall.map_or("no room for a waterfall".to_string(), |tall| format!("a waterfall {tall} high, facing {} degrees", state.spec.grass.facing));
                state.toast = Some((format!("Landscape {}: {} ponds, {fall}, {} plants", made.seed, made.ponds, made.plants.len()), None));
            }
            Err(why) => state.toast = Some((why, None)),
        }
    }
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
    use crate::state::{Action, Brush, SHARP};
    ui.label("Shape the ground: Alt + click on the grass and, with the button still down, drag up to raise the ground there or down to lower it. Then hold Ctrl as well to paint a stroke of touches at that height as you move. The settings here are for touches still to be made. Drag a touch's orange dot up or down to change it, and Alt + right-click takes it off.");
    let named = |action: Action| match action {
        Action::Elevation => "Elevation",
        Action::Flatten => "Flatten",
    };
    // the touch being changed, if there is one: the sliders show it, and change it and the brush together
    let touch = touched.filter(|i| *i < s.pulls.len());
    if let Some(i) = touch {
        let by = s.pulls[i].1;
        (brush.range, brush.action, brush.sharp) = (if by.x > 0.0 { by.x } else { brush.range }, if Brush::flattens(by) { Action::Flatten } else { Action::Elevation }, by.y >= SHARP);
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
            s.pulls[i].1 = brush.touch(if brush.action == Action::Flatten { level.max(0.0) } else { level });
        }
        ui.horizontal(|ui| {
            ui.label(format!("Changing touch {} of {}.", i + 1, s.pulls.len()));
            if ui.button("Next").clicked() {
                *touched = Some((i + 1) % s.pulls.len());
            }
            if ui.button("Done").clicked() {
                *touched = None;
            }
        });
    } else if !s.pulls.is_empty() && ui.button("Change a touch already made").clicked() {
        *touched = Some(s.pulls.len() - 1);
    }
}
