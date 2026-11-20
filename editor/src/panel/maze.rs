//! The Maze form's controls in the side panel.

use super::*;

pub(super) fn maze(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::maze::{Kind, KINDS, LEAST_PASSAGE, MOST_DIVISIONS, MOST_FLOOR, MOST_GROW, RINGS};
    let s = &mut state.spec;
    s.maze = s.maze.clamped();
    // (a `match` and not a list indexed by the kind's number, so that a kind added to the core does not build until it has a name)
    let titled = |kind: Kind| match kind {
        Kind::Theta => "Theta (rings)",
        Kind::Grid => "Grid (squares)",
    };
    helped(ui, help("maze_kind"), |ui| {
        ComboBox::from_label("Kind").selected_text(titled(s.maze.kind)).show_ui(ui, |ui| {
            for n in in_order(&KINDS.map(|(kind, _)| titled(kind)), 0) {
                ui.selectable_value(&mut s.maze.kind, KINDS[n].0, titled(KINDS[n].0));
            }
        })
        .response
    });
    // The form keeps its radius and how many rings it has, and a corridor
    // is the one divided by the other (a grid's room is half a corridor to
    // each side of the middle, so it has half a ring less). The sliders
    // are the two a builder thinks in, the number of rings and how wide a
    // corridor is: changing either keeps the other and moves the radius.
    // The dot on the rim drags the radius, which widens every corridor.
    let across = |rings: i32| if s.maze.kind == Kind::Grid { rings as f64 - 0.5 } else { rings as f64 };
    let mut gap = (s.radius / across(s.maze.rings) * 2.0).round() / 2.0;
    // (Walls are built no thicker than the rings leave room for, see
    // `brickloft_core::maze::Layout::new`: the setting is brought to what
    // is built, so that the slider does not sit at a thickness the maze
    // does not have.)
    if s.thick > (gap - LEAST_PASSAGE).floor().max(1.0) {
        s.thick = (gap - LEAST_PASSAGE).floor().max(1.0);
    }
    let mut rings = s.maze.rings;
    let ringed = helped(ui, help("maze_rings"), |ui| ui.add(Slider::new(&mut rings, RINGS.0..=RINGS.1).text("Rings"))).changed();
    let least = s.thick.round().max(1.0) + LEAST_PASSAGE;
    let gapped = helped(ui, help("maze_gap"), |ui| ui.add(Slider::new(&mut gap, least..=largest.max(least)).logarithmic(true).step_by(0.5).clamping(egui::SliderClamping::Never).text("Ring gap (corridor and wall)"))).changed();
    if ringed || gapped {
        s.maze.rings = rings;
        s.radius = (gap.max(least) * across(rings)).min(brickloft_core::spec::MAX_SPAN);
    }
    if s.maze.kind == Kind::Theta {
        helped(ui, help("maze_divisions"), |ui| ui.add(Slider::new(&mut s.maze.divisions, 1..=MOST_DIVISIONS).logarithmic(true).text("Cells in the first ring")));
        let grown = |grow: i32| match grow {
            0 => "to keep cells square".to_string(),
            1 => "every ring".to_string(),
            n => format!("every {n} rings"),
        };
        helped(ui, help("maze_grow"), |ui| {
            ComboBox::from_label("Cells double").selected_text(grown(s.maze.grow)).show_ui(ui, |ui| {
                // (by how many rings, and not by name, where "every 8 rings" would come before "every ring": square cells, which set their own count, first)
                for grow in 0..=MOST_GROW {
                    ui.selectable_value(&mut s.maze.grow, grow, grown(grow));
                }
            })
            .response
        });
    }
    let mut height = brickloft_core::maze::walls::height_of(&s.maze, s.rise);
    if helped(ui, help("maze_height"), |ui| ui.add(Slider::new(&mut height, 1.0..=largest.max(1.0)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text("Wall height"))).changed() {
        s.rise = Some(height);
    }
    helped(ui, help("maze_entrance"), |ui| ui.add(Slider::new(&mut s.maze.entrance, 0..=359).suffix("°").text("Way in, round the rim")));
    helped(ui, help("maze_floor"), |ui| ui.add(Slider::new(&mut s.maze.floor, 0..=MOST_FLOOR).text("Floor thickness (0 for none)")));
    helped(ui, help("maze_solution"), |ui| ui.checkbox(&mut s.maze.solution, "Mark the way through"));
    // (a hedge maze's alone: see `brickloft_core::maze::Maze::path`)
    if s.maze.hedge && helped(ui, help("maze_path"), |ui| ui.checkbox(&mut s.maze.path, "Stepping-stone footpath")).changed() && s.maze.path {
        // (colours of a hedge maze from before the path had eight, and the stones took the hedge's: given the stones' own)
        if state.paint.mode == crate::paint::Mode::Pattern && state.paint.colours.len() == crate::paint::USUAL_COLOURS {
            state.paint.colours.extend(crate::paint::path_colours());
        }
    }
    seed_row(ui, &mut state.spec.maze.seed, help("maze_seed"));
}
