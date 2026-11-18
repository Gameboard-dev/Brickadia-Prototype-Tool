//! The side panel's settings for an Imported form: its size, which way is
//! up in the file, and how it is turned into bricks. The file itself comes
//! by being dropped on the window or pasted (see `State::take_file`).
//!
//! In a file of its own beside the readers, and not in `crate::panel` with
//! the other forms' settings, so that this form can be changed without
//! touching the file every form shares. It uses that file's `help` and
//! `helped`, and its explanations are in `help.json` with the rest (the
//! test that every explanation is used reads this file too).

use crate::panel::{help, helped, in_order};
use crate::state::State;
use brickloft_core::mesh::form::{FITTERS, MOST_COLOURS, MOST_LOOSE, MOST_SMOOTH, UPS};
use brickloft_core::mesh::{Fitter, Up};
use three_d::egui::{self, Color32, ComboBox, Slider, Ui};

pub fn show(ui: &mut Ui, state: &mut State, largest: f64) {
    match (&state.spec.import.mesh, state.spec.import.name.is_empty()) {
        (Some(mesh), _) => {
            let turned = if mesh.turned > 0 { format!(", {} of them turned over to face outwards", mesh.turned) } else { String::new() };
            ui.label(format!("{} triangles{turned}. {}", mesh.triangles(), if mesh.coloured() { "It has colours of its own." } else { "It has no colours of its own." }));
        }
        // (a form with no mesh named is one Claude added without a file: it has nothing to say)
        (None, true) => {}
        (None, false) => {
            ui.colored_label(Color32::from_rgb(255, 120, 100), help("import_missing"));
        }
    }
    let before = state.spec.import.clone();
    let s = &mut state.spec;
    // Its size as it is built: the length of its longest side. The form
    // keeps half of that (see `brickloft_core::spec::Form::Imported`), so
    // that the dot in the view is a radius dot like any other.
    let mut size = 2.0 * s.radius;
    helped(ui, help("import_size"), |ui| ui.add(Slider::new(&mut size, 2.0..=(2.0 * largest).max(2.0)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text("Size (longest side)")));
    if size != 2.0 * s.radius && size.is_finite() {
        // (as far as its slider goes: it was held to a radius of 400, the furthest a dot could be dragged, while the slider reached a radius of 1000)
        s.radius = (size.round() / 2.0).clamp(1.0, largest.clamp(1.0, brickloft_core::spec::MAX_SPAN));
    }
    let up_name = |up: Up| match up {
        Up::Y => "Y (glTF, most OBJ)",
        Up::Z => "Z",
        Up::X => "X",
    };
    helped(ui, help("import_up"), |ui| {
        ComboBox::from_label("Up in the file").selected_text(up_name(s.import.up)).show_ui(ui, |ui| {
            for n in in_order(&UPS.map(|(up, _)| up_name(up)), 0) {
                ui.selectable_value(&mut s.import.up, UPS[n].0, up_name(UPS[n].0));
            }
        })
        .response
    });
    // (the names alone: what each does is in the tooltip, a point to each)
    let fitter_name = |fitter: Fitter| match fitter {
        Fitter::Smoothed => "Smoothed",
        Fitter::Blocks => "Blocks",
        Fitter::Regions => "Regions",
    };
    helped(ui, help("import_fitter"), |ui| {
        ComboBox::from_label("Generation Type").selected_text(fitter_name(s.import.fitter)).show_ui(ui, |ui| {
            // (in alphabetical order, as every list is: see `panel::in_order`)
            for n in in_order(&FITTERS.map(|(fitter, _)| fitter_name(fitter)), 0) {
                ui.selectable_value(&mut s.import.fitter, FITTERS[n].0, fitter_name(FITTERS[n].0));
            }
        })
        .response
    });
    helped(ui, help("import_fill"), |ui| ui.checkbox(&mut s.fill, "Fill the inside (untick for a shell)"));
    if !s.fill {
        helped(ui, help("import_shell"), |ui| ui.add(Slider::new(&mut s.thick, 1.0..=16.0).step_by(1.0).text("Shell thickness")));
    }
    helped(ui, help("import_loose"), |ui| ui.add(Slider::new(&mut s.import.loose, 0..=MOST_LOOSE).logarithmic(true).text("Drop loose pieces under")));
    helped(ui, help("import_smooth"), |ui| ui.add(Slider::new(&mut s.import.smooth, 0..=MOST_SMOOTH).text("Smooth the surface")));
    helped(ui, help("import_colours"), |ui| ui.add(Slider::new(&mut s.import.colours, 0..=MOST_COLOURS).text("Colours")));
    helped(ui, help("import_simplify"), |ui| ui.add(Slider::new(&mut s.simplify, 0.0..=1.5).text("Simplify")));
    helped(ui, help("import_detail"), |ui| ui.label("Brick size, Brick budget and Longest brick apply too."));
    if s.import != before {
        if s.import.up != before.up || s.import.smooth != before.smooth {
            // the same file stood another way up, or smoothed more or less, is another mesh to index: read again, here
            s.import.mesh = None;
            crate::import::attach(s);
        }
        if s.import.colours != before.colours {
            // its colours are the mesh's own, as many as are now asked for; with none, it is coloured as any form is
            state.paint = crate::import::paint_of(&state.spec).unwrap_or_default();
        }
        state.scene += 1;
    }
}
