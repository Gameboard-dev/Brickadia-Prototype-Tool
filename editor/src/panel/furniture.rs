//! The Furniture form's controls in the side panel.

use super::*;

/// The controls of a piece of furniture: its kind, its colours, its
/// three sizes, and the settings of its kind.
pub(super) fn furniture(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::furniture::{settings, Field, Kind, GROUPS, KINDS, LEAST_BAY, LEAST_SPACING, MOST_BOARD, MOST_PLINTH, MOST_SHELVES};
    let titled = |kind: Kind| GROUPS.iter().flat_map(|group| group.1.iter()).find(|k| k.0 == kind).map_or("", |k| k.1);
    let before = state.spec.furniture.kind;
    let mut kind = before;
    // (in groups, each under its name: twenty kinds in one run were a list to read through)
    // (The groups in alphabetical order, and the kinds of each group: the
    // user asked on 2026-11-18 that every drop-down be alphabetical, the
    // furniture's groups among them.)
    let groups: Vec<&str> = GROUPS.iter().map(|g| g.0).collect();
    helped(ui, help("furniture_kind"), |ui| {
        ComboBox::from_label("Kind").selected_text(titled(kind)).height(420.0).show_ui(ui, |ui| {
            for (group, kinds) in in_order(&groups, 0).into_iter().map(|g| GROUPS[g]) {
                ui.label(egui::RichText::new(group).weak());
                let names: Vec<&str> = kinds.iter().map(|(_, name)| *name).collect();
                for n in in_order(&names, 0) {
                    ui.selectable_value(&mut kind, kinds[n].0, kinds[n].1);
                }
            }
        })
        .response
    });
    if kind != before {
        state.usual_furniture(kind);
    }
    let named = KINDS[kind as usize].1;
    // (whether it is still in the colours its seed picked: if so, another seed picks again, below)
    let seed_before = state.spec.furniture.seed;
    let picked_before = state.paint.mode == Mode::Pattern && state.paint.colours == crate::paint::furniture_paint(&state.spec.furniture);
    let colours = state.spec.furniture.colours();
    let (sets, names) = (crate::paint::palettes(colours), crate::paint::furniture_palette_names(colours));
    if named_sets(ui, &mut state.paint, &sets, names, help("furniture_colours")).is_some() {
        // (drawn again now: see the same lines of `tree`)
        state.scene += 1;
    }
    // (why a setting was set to what is built, where it could not be built as chosen: see `State::settle_orders`)
    let fallback = state.fallback_note().map(str::to_string);
    let s = &mut state.spec;
    // Its three sizes in microbricks, as a cube's are shown and for a
    // cube's reason (see `Menu::Cube` above). The width and the depth change
    // about its middle. The height changes at its top: a bookcase stands
    // on a floor, and made taller about its middle it would sink into it.
    let snapped = s.snapped();
    if let Some(&middle) = snapped.points.first() {
        let sides = brickloft_core::spec::cube_sides(&snapped, middle);
        for (axis, name) in [(0, "Width"), (1, "Depth"), (2, "Height")] {
            let (low, high) = sides[axis];
            let before = high - low;
            let mut size = before;
            helped(ui, help("furniture_size"), |ui| ui.add(Slider::new(&mut size, 1.0..=(2.0 * largest).max(1.0)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text(name)));
            if size != before && size.is_finite() {
                let size = size.round().clamp(1.0, 2.0 * brickloft_core::spec::MAX_SPAN);
                s.radius = snapped.radius;
                s.stretch[axis] = size / 2.0 / snapped.radius;
                if axis == 2 {
                    s.points[0] = middle;
                    s.points[0].z = low + size / 2.0;
                }
            }
        }
    }
    let f = &mut s.furniture;
    if kind == Kind::Bookcase {
        helped(ui, help("furniture_board"), |ui| ui.add(Slider::new(&mut f.board, 1..=MOST_BOARD).text("Board thickness")));
        // (0 is no number at all: as many as the height has room for)
        helped(ui, help("furniture_shelves"), |ui| ui.add(Slider::new(&mut f.shelves, 0..=MOST_SHELVES).custom_formatter(|n, _| if n == 0.0 { "by spacing".into() } else { format!("{n}") }).text("Shelves")));
        if f.shelves == 0 {
            helped(ui, help("furniture_spacing"), |ui| ui.add(Slider::new(&mut f.spacing, LEAST_SPACING..=(largest as i32).clamp(LEAST_SPACING + 1, brickloft_core::furniture::MOST_SPACING)).logarithmic(true).text("Shelf spacing")));
        }
        let mut divided = f.bay > 0;
        if helped(ui, help("furniture_divided"), |ui| ui.checkbox(&mut divided, "Uprights where it is wide")).changed() {
            f.bay = if divided { brickloft_core::furniture::Furniture::of(kind).bay } else { 0 };
        }
        if f.bay > 0 {
            helped(ui, help("furniture_bay"), |ui| ui.add(Slider::new(&mut f.bay, LEAST_BAY..=(largest as i32).clamp(LEAST_BAY + 1, brickloft_core::furniture::MOST_BAY)).logarithmic(true).text("Widest bay")));
        }
        helped(ui, help("furniture_plinth"), |ui| ui.add(Slider::new(&mut f.plinth, 0..=MOST_PLINTH).text("Plinth height")));
        helped(ui, help("furniture_back"), |ui| ui.checkbox(&mut f.back, "Back panel"));
        helped(ui, help("furniture_moulding"), |ui| ui.checkbox(&mut f.moulding, "Cornice and skirting"));
        helped(ui, help("furniture_books"), |ui| ui.add(Slider::new(&mut f.books, 0..=100).suffix("%").text("Books")));
    }
    // The settings of its kind, which the furniture itself lists (see
    // `brickloft_core::furniture::settings`): each kind has two or three,
    // under its own names, and one list of them serves this panel and the
    // text another program sends.
    for setting in settings(kind) {
        match setting.field {
            Field::Count => {
                helped(ui, for_name(help("furniture_count"), named), |ui| ui.add(Slider::new(&mut f.count, 0..=setting.most).custom_formatter(|n, _| if n == 0.0 { "by its size".into() } else { format!("{n}") }).text(setting.label)));
            }
            Field::Choice | Field::Second => {
                let (value, text) = if setting.field == Field::Choice { (&mut f.choice, help("furniture_choice")) } else { (&mut f.second, help("furniture_second")) };
                // The first choice is the seed's pick, Random by whatever
                // name, and stays first. The rest are by name, but for a
                // number of things (a bed's one or two pillows), which count up.
                let counted = matches!((kind, setting.field), (Kind::Bed, Field::Second));
                let order: Vec<usize> = if counted { (0..setting.choices.len()).collect() } else { in_order(setting.choices, 1) };
                helped(ui, for_name(text, named), |ui| {
                    ComboBox::from_label(setting.label).selected_text(setting.choices[(*value).clamp(0, setting.most) as usize]).show_ui(ui, |ui| {
                        for n in order {
                            ui.selectable_value(value, n as i32, setting.choices[n]);
                        }
                    })
                    .response
                });
            }
            Field::Extra => {
                helped(ui, for_name(help("furniture_extra"), named), |ui| ui.checkbox(&mut f.extra, setting.label));
            }
            Field::Shine => {
                helped(ui, help("furniture_shine"), |ui| ui.checkbox(&mut f.shine, setting.label));
            }
            Field::Span => {
                helped(ui, for_name(help("furniture_span"), named), |ui| ui.add(Slider::new(&mut f.span, brickloft_core::furniture::LEAST_SPAN..=setting.most).text(setting.label)));
            }
            Field::Bevel => {
                helped(ui, for_name(help("furniture_bevel"), named), |ui| ui.checkbox(&mut f.bevel, setting.label));
                // (said under the tick it unticked)
                if let Some(note) = &fallback {
                    told(ui.colored_label(Color32::from_rgb(255, 200, 90), note), help("ramps_and_corners"));
                }
            }
        }
    }
    seed_row(ui, &mut f.seed, for_name(help("furniture_seed"), named));
    // The colours the seed picked go with it when the seed is changed.
    // Colours a player has chosen or made their own are left alone.
    if picked_before && state.spec.furniture.seed != seed_before {
        state.paint.colours = crate::paint::furniture_paint(&state.spec.furniture).to_vec();
        state.scene += 1;
    }
    if kind != Kind::Bookcase && helped(ui, help("furniture_match"), |ui| ui.button("Make all the furniture match this")).clicked() {
        state.match_furniture();
    }
}
