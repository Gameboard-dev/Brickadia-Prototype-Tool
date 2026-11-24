//! The Texture list's settings in the side panel: a mosaic's, stepping stones', glass's and the rest.

use super::*;

/// The Mosaic's settings table, for its controls' labels, ranges and help.
const M: &brickloft_core::pattern::MosaicTable = &brickloft_core::pattern::Mosaic::TABLE;
/// Glass's settings table, likewise.
const G: &brickloft_core::glass::GlassTable = &brickloft_core::glass::Glass::TABLE;

/// How the form's faces are laid: one texture in place of plain brick, or
/// none. The patterns of `brickloft_core::pattern`, under the name a
/// player looks for them by. (Not Materials, as it was called for a day:
/// in the game a material is what the paint can gives a brick, plastic or
/// glass or metal, which this is not.)
///
/// It stands under the settings every form shares, in a box of its own
/// colour. It was a list called Pattern among a form's own sliders, below
/// its thickness, where it was passed over: what a wall or a floor is made
/// of is asked before how thick it is, and a list that changes the whole
/// look of a form was drawn like any slider beside it.
///
/// For a curve or a cube, which have a flat face to lay it on (a round
/// tube too: see `brickloft_core::spec::pattern_flat_faces`; a cube is its
/// largest face pushed through its shortest length). And glass, which is
/// not a pattern but a frame with panes in it, for the forms it is laid
/// on: a sphere (whose list holds nothing else), an arch and a cube (see
/// `brickloft_core::glass`).
pub(super) fn texture(ui: &mut Ui, state: &mut State, largest: f64) {
    // A maze has the same list for what its walls are made of: the
    // patterns that can be wrapped along a wall (see
    // `brickloft_core::maze::walls`), and one more, hedge, which is not a
    // pattern at all but is chosen in the same breath.
    let walls = state.form == Menu::Maze;
    // (and an arch has it too: the same hedge, grown over the arch's own band)
    let arch = state.form == Menu::Arch;
    let ball = state.form == Menu::Sphere;
    if !(state.form.curve() || state.form == Menu::Cube || walls || ball) {
        return;
    }
    // A warm tint laid over whichever theme the panel is in, and the
    // name in a stronger one of the same: a fixed colour would be right
    // in the dark theme or the light one and not both.
    let dark = ui.visuals().dark_mode;
    let (fill, ink) = if dark { (egui::Color32::from_rgba_unmultiplied(214, 150, 70, 26), egui::Color32::from_rgb(236, 184, 112)) } else { (egui::Color32::from_rgba_unmultiplied(190, 120, 40, 30), egui::Color32::from_rgb(138, 82, 20)) };
    egui::Frame::group(ui.style()).fill(fill).show(ui, |ui| {
        ui.set_width(ui.available_width());
        // (why the glass was set to what is built, where it could not be built as chosen, and what a stained form is drawn in: asked before the spec is borrowed)
        let glass_note = state.glass_note().map(str::to_string);
        // Asked of the form as it is built, and not of `state.spec`, whose
        // form is never set: it is the arch every spec starts as, and the
        // form built is put in by `State::full_spec`. Asked of that arch, a
        // filled circle had no face and a glass box was no box, so neither
        // was offered a Subject (the user, 2026-11-20), and a dome's corners
        // and a box's floor were never told either. One spec cloned a
        // frame, where the core asked of the editor's spec would need the
        // editor's menu.
        let as_built = state.full_spec();
        let subject_used = brickloft_core::glass::subject_used(&as_built);
        let pictures = brickloft_core::glass::takes_pictures(&as_built);
        let pictures_room = brickloft_core::glass::picture_fits(&as_built);
        // (whether the glazed form is a band, a greenhouse or a curved wall, and how its coloured pieces are laid out now)
        let band = brickloft_core::glass::band(&as_built);
        let pattern_used = brickloft_core::glass::pattern_used(&as_built);
        let tracery = brickloft_core::glass::has_tracery(&as_built);
        // (what a picture leaves out at this size, a rose's rings: see `State::detail_note`)
        let detail_note = state.detail_note();
        // (and the long part of it, the parts left out, for the line's tooltip: the note itself says only what to set)
        let detail_more = state.detail_more();
        let built_as = as_built.form;
        let glass_was = state.spec.glass;
        let s = &mut state.spec;
    // One pattern in place of solid brick, or none: see
    // `brickloft_core::pattern`. One list and not a tickbox for
    // each, since a form has one pattern at most. 0 is none, 1
    // the stepping stones, and 2 onwards the styles of mosaic.
    let styles = &brickloft_core::pattern::STYLES;
    // (past the styles, and for a maze or an arch alone)
    let hedge = styles.len() + 2;
    // (the last, for the forms glass is laid on: see `brickloft_core::glass::suits`)
    let glassy = styles.len() + 3;
    let glazes = arch || state.form == Menu::Cube || ball || state.form == Menu::Circle || state.form == Menu::Spline;
    let named = |choice: usize| match choice {
        0 => "none",
        1 => "stepping stones",
        n if n == hedge => "hedge",
        n if n == glassy => "glass",
        _ => styles[(choice - 2).min(styles.len() - 1)].name,
    };
    // What of the list a form may have: a maze no stepping stones, no rug
    // and no glass; a sphere none or glass; and nothing else a hedge, or
    // glass but an arch or a cube.
    let offered = |choice: usize| {
        if walls {
            choice != 1 && named(choice) != "rug" && choice != glassy
        } else if ball {
            choice == 0 || choice == glassy
        } else {
            (choice != hedge || arch) && (choice != glassy || glazes)
        }
    };
    // the sets of colours a choice comes in, which for a maze have the floor and the way through among them
    let sets = |choice: usize| if walls { crate::paint::maze_palettes(named(choice)) } else { crate::paint::palettes(named(choice)) };
    let before = if s.glass.is_some() && glazes { glassy } else if (walls && s.maze.hedge) || (arch && s.hedge) { hedge } else if s.stones.is_some() { 1 } else { s.mosaic.map_or(0, |laid| 2 + laid.style.min(styles.len() - 1)) };
    // (a maze given a rug or stones from outside has plain walls: see `brickloft_core::maze::walls::wrapped`)
    let before = if offered(before) { before } else { 0 };
    let mut choice = before;
    let about = if walls { help("maze_texture") } else { help("pattern") };
    helped(ui, about, |ui| {
        ComboBox::from_label(egui::RichText::new("Texture").strong().color(ink)).selected_text(named(choice)).show_ui(ui, |ui| {
            let listed: Vec<usize> = (0..styles.len() + 4).filter(|n| offered(*n)).collect();
            let names: Vec<&str> = listed.iter().map(|n| named(*n)).collect();
            for at in in_order(&names, 0) {
                ui.selectable_value(&mut choice, listed[at], names[at]);
            }
        })
        .response
    });
    // Why the glass is not as chosen, under the list, where it shows
    // whether the glass is still there (a picture set to coloured pieces)
    // or was taken off (a spline that cannot be glazed, now none): see
    // `State::glass_note`.
    if let Some(note) = &glass_note {
        note_line(ui, note, G.subject.help);
    }
    // The form takes the new texture, after going back to how it was
    // before the one it leaves, and the new texture's colours: see
    // `State::set_texture`, which MCP's choice of colours goes by too.
    if choice != before {
        let to = match choice {
            0 => Texture::None,
            1 => Texture::Stones,
            n if n == hedge => Texture::Hedge,
            n if n == glassy => Texture::Glass,
            n => Texture::Mosaic(n - 2),
        };
        state.set_texture(to);
    }
    let s = &mut state.spec;
    // another pattern, in the next of its sets of colours
    let mut another = None;
    if (walls && s.maze.hedge) || (arch && s.hedge) {
        if arch {
            told(ui.label("A hedge is at least 6 thick and 6 deep."), help("arch_hedge"));
        }
        // the hedge's own settings, as the Plant form has them for a hedge (see `tree`)
        helped(ui, for_kind(brickloft_core::tree::Tree::TABLE.fullness.help, brickloft_core::tree::Kind::Hedge), |ui| ui.add(Slider::new(&mut s.tree.fullness, 0..=100).suffix("%").text("Density")));
        helped(ui, for_kind(brickloft_core::tree::Tree::TABLE.bend.help, brickloft_core::tree::Kind::Hedge), |ui| ui.add(Slider::new(&mut s.tree.bend, 0..=100).suffix("%").text("Looseness")));
        helped(ui, for_kind(brickloft_core::tree::Tree::TABLE.extras.help, brickloft_core::tree::Kind::Hedge), |ui| ui.checkbox(&mut s.tree.extras, "Berries"));
        if seed_row(ui, &mut s.tree.seed, brickloft_core::tree::Tree::TABLE.seed.help) {
            another = Some(s.tree.seed);
        }
    }
    if let Some(laid) = s.stones.as_mut().filter(|_| !walls) {
        helped(ui, help("stone_size"), |ui| ui.add(Slider::new(&mut laid.size, brickloft_core::pattern::LEAST_STONE..=largest.min(100.0)).logarithmic(true).step_by(0.5).text("Stone size")));
        helped(ui, help("stone_gap"), |ui| ui.add(Slider::new(&mut laid.gap, brickloft_core::pattern::LEAST_GAP..=8.0).step_by(0.5).text("Gap")));
        helped(ui, help("stone_uneven"), |ui| ui.add(Slider::new(&mut laid.uneven, 0.0..=1.0).step_by(0.05).text("Uneven")));
        if seed_row(ui, &mut laid.seed, M.seed.help) {
            another = Some(laid.seed);
        }
    }
    // (how many corners a dome's windows have at its size, which may be fewer than asked: asked of the form as it was built)
    // (asked of the form as built, as above, and as it is after this frame's choice: the spec edited, given the form it is built as)
    let now = brickloft_core::spec::Spec { form: built_as, tube: s.tube && state.form != Menu::Cube, ..s.clone() };
    let used = brickloft_core::glass::corners_used(&now);
    // (a box glazed as one window is at least 3 through, as a round window is deep, and so is each wall of a glass box: said where its sizes ask for less, since it is built so)
    let held = state.form == Menu::Cube && brickloft_core::glass::held_deeper(&now);
    // (whether the box is a glass box, which has a floor to make solid, or one window, which has none)
    let boxed = state.form == Menu::Cube && brickloft_core::glass::glass_box(&now);
    if let Some(glass) = s.glass.as_mut().filter(|_| choice == glassy) {
        use brickloft_core::glass::stained::PICTURES;
        use brickloft_core::glass::{Direction, Kind, Pattern, Subject, CURVED_FRAME, LEAST_WINDOW, PICTURE_FROM, SUBJECTS};
        if held {
            let what = if boxed { "A glazed wall" } else { "A window" };
            told(ui.label(format!("{what} is at least {LEAST_WINDOW} thick.")), help("glass_window_depth"));
        }
        // Plain or Stained Glass: a kind of the Glass texture and not a
        // texture of its own, as the user asked (2026-11-19). Every form
        // glass is laid on takes both, a sphere's stained glass being its
        // plain panes coloured.
        let kind_name = |kind: Kind| if kind == Kind::Stained { "Stained Glass" } else { "Plain" };
        helped(ui, G.kind.help, |ui| {
            ComboBox::from_label(G.kind.label).selected_text(kind_name(glass.kind)).show_ui(ui, |ui| {
                ui.selectable_value(&mut glass.kind, Kind::Plain, kind_name(Kind::Plain));
                ui.selectable_value(&mut glass.kind, Kind::Stained, kind_name(Kind::Stained));
            })
            .response
        });
        // Chosen now, a band starts striped along its curve (the user,
        // 2026-11-19: greenhouses and bands "start as Geometric, Striped,
        // Along"); see `brickloft_core::glass::stained_start`.
        if glass.stained() && glass_was.is_some_and(|g| !g.stained()) && band {
            (glass.subject, glass.pattern, glass.direction) = (Subject::Geometric, Pattern::Striped, Direction::Along);
        }
        let stained = glass.stained();
        // The plain kind's panes and bars; a stained dome keeps them, since
        // it is the plain dome's frame and panes with each pane coloured.
        // A stained form of any other kind is laid by its pieces and its
        // lead, below, and these would change nothing there.
        if !stained || ball {
            // (a dome's panes are as tall as they are wide, so it has the width alone; a vaulted one's straight walls and barrel have rails and purlins the height apart: see `brickloft_core::glass::rotunda`)
            slider(ui, &mut glass.width, &G.width);
            if !ball || brickloft_core::rotunda::Plan::of_sphere(&now).straight != brickloft_core::DVec3::ZERO {
                slider(ui, &mut glass.height, &G.height);
            }
            slider(ui, &mut glass.post, &G.post);
            slider(ui, &mut glass.rail, &G.rail);
            // Said where it applies, since there the slider moves and the bar
            // does not: a bar at an angle to the grid is 2 at the least (a
            // dome's posts, an arch's rails, a circle's both).
            let curved = (ball && glass.post < CURVED_FRAME) || (arch && glass.rail < CURVED_FRAME) || (state.form == Menu::Circle && glass.post.min(glass.rail) < CURVED_FRAME);
            if curved {
                ui.label(format!("A bar at an angle to the grid is at least {CURVED_FRAME} wide."));
            }
        }
        if stained {
            // What the glass shows: offered only on a form with a flat face
            // for a picture. On a dome, a band or a ring it is coloured
            // pieces whatever is asked, so the line says so in its place.
            if pictures {
                use brickloft_core::glass::{Family, FAMILIES};
                let named = |subject: Subject| match subject {
                    Subject::Any => "Any (from the seed)",
                    Subject::Cathedral => "Cathedral",
                    Subject::Floral => "Floral",
                    Subject::Geometric => "Geometric",
                    Subject::Grisaille => "Grisaille",
                    Subject::Rose => "Rose (the original flower)",
                    Subject::Generated => "Generated (from a prompt)",
                    Subject::Image => "From image",
                };
                // Two families, clearly apart (the user, 2026-11-23): the
                // family is read from the subject, and choosing another
                // family starts it at its first subject.
                let family = glass.subject.family();
                let family_name = |f: Family| FAMILIES.iter().find(|w| w.0 == f).map_or("", |w| w.1);
                let mut chosen = family;
                helped(ui, G.subject.help, |ui| {
                    ComboBox::from_label("Family").selected_text(family_name(family)).show_ui(ui, |ui| {
                        for (f, name) in FAMILIES {
                            ui.selectable_value(&mut chosen, f, name);
                        }
                    })
                    .response
                });
                if chosen != family {
                    glass.subject = chosen.first();
                }
                helped(ui, G.subject.help, |ui| {
                    ComboBox::from_label(G.subject.label).selected_text(named(glass.subject)).show_ui(ui, |ui| {
                        // (the family's own, in the order of `SUBJECTS`: Any first, the rest alphabetical)
                        for (subject, _) in SUBJECTS.into_iter().filter(|(s, _)| s.family() == chosen) {
                            ui.selectable_value(&mut glass.subject, subject, named(subject));
                        }
                    })
                    .response
                });
                // (what Any drew, or that the face is too small for a picture yet: not a fallback, since nothing in particular was asked for)
                if glass.subject == Subject::Any {
                    match subject_used {
                        Some(used) if pictures_room => ui.label(format!("The seed chose {}.", named(used))),
                        _ => ui.label(format!("Coloured pieces: a picture needs a face {PICTURE_FROM} across.")),
                    };
                }
                // (what a picture leaves out at this size, and from what size it has it all: not a fallback, so it changes no control)
                if let Some(note) = &detail_note {
                    let tip = detail_more.as_ref().map_or_else(|| G.subject.help.to_string(), |more| format!("{more}

{}", G.subject.help));
                    note_line(ui, note, &tip);
                }
            } else {
                let what = if ball { "Each pane is one colour, in the plain dome's frame." } else if s.fill { "Coloured pieces: this form has no flat face for a picture." } else { "Coloured pieces: a picture would cut across the curve." };
                told(ui.label(what), G.subject.help);
            }
            // How coloured pieces are laid out, under Geometric (the user,
            // 2026-11-19): random, or in stripes. Shown as what is built;
            // chosen while Any is asked, it makes the subject Geometric, as
            // otherwise the choice would change nothing.
            // (a window drawn from a picture has its own controls, below, and is coloured pieces only until it has one)
            let from_picture = glass.subject.from_picture();
            if subject_used == Some(Subject::Geometric) && !from_picture {
                let named = |pattern: Pattern| if pattern == Pattern::Striped { "Striped" } else { "Random" };
                let mut pattern = pattern_used;
                helped(ui, G.pattern.help, |ui| {
                    ComboBox::from_label(G.pattern.label).selected_text(named(pattern)).show_ui(ui, |ui| {
                        ui.selectable_value(&mut pattern, Pattern::Random, named(Pattern::Random));
                        ui.selectable_value(&mut pattern, Pattern::Striped, named(Pattern::Striped));
                    })
                    .response
                });
                if pattern != pattern_used {
                    (glass.subject, glass.pattern) = (Subject::Geometric, pattern);
                }
                // Which way the stripes run: along or across a band's curve,
                // or upright, level or diagonal on a flat window. A dome's
                // stripes are rings by height, and have no direction; and a
                // curve has no diagonal (the user, 2026-11-19).
                if pattern == Pattern::Striped && !ball {
                    let named = |direction: Direction| match (direction, band) {
                        (Direction::Along, true) => "Along the curve",
                        (Direction::Across, true) => "Across the curve",
                        (Direction::Along, false) => "Upright",
                        (Direction::Across, false) => "Level",
                        (Direction::Diagonal, _) => "Diagonal",
                    };
                    helped(ui, G.direction.help, |ui| {
                        ComboBox::from_label(G.direction.label).selected_text(named(glass.direction)).show_ui(ui, |ui| {
                            for direction in [Direction::Along, Direction::Across, Direction::Diagonal].into_iter().filter(|d| !band || *d != Direction::Diagonal) {
                                ui.selectable_value(&mut glass.direction, direction, named(direction));
                            }
                        })
                        .response
                    });
                }
            }
            // What a cathedral arched window has below its rose: a type of
            // the filled Arch, not a form of its own (the user, 2026-11-22).
            if subject_used == Some(Subject::Cathedral) && arch {
                use brickloft_core::glass::{Window, WINDOWS};
                let named = |window: Window| if window == Window::Lancets { "Rose over lancets" } else { "Rose alone" };
                helped(ui, G.window.help, |ui| {
                    ComboBox::from_label(G.window.label).selected_text(named(glass.window)).show_ui(ui, |ui| {
                        for (window, _) in WINDOWS {
                            ui.selectable_value(&mut glass.window, window, named(window));
                        }
                    })
                    .response
                });
                // (how high the arches under the rose stand: only where there is tracery under it, the user, 2026-11-24)
                if tracery {
                    slider(ui, &mut glass.lower_arches, &G.lower_arches);
                }
            }
            let picture = subject_used.is_some_and(|used| PICTURES.contains(&used));
            // Which period's colours: for random pieces, a cathedral rose and a floral picture, not for
            // stripes (which take every colour evenly) or a grisaille (in
            // grisaille's own).
            let random = subject_used == Some(Subject::Geometric) && pattern_used == Pattern::Random && !from_picture;
            if random || matches!(subject_used, Some(Subject::Floral | Subject::Cathedral)) {
                use brickloft_core::glass::{Period, PERIODS};
                let named = |period: Period| match period {
                    Period::Mixed => "Mixed",
                    Period::Thirteenth => "13th century",
                    Period::Fourteenth => "14th century",
                    Period::Fifteenth => "15th century",
                    Period::Grisaille => "Grisaille",
                };
                helped(ui, G.period.help, |ui| {
                    ComboBox::from_label(G.period.label).selected_text(named(glass.period)).show_ui(ui, |ui| {
                        for (period, _) in PERIODS {
                            ui.selectable_value(&mut glass.period, period, named(period));
                        }
                    })
                    .response
                });
            }
            if !ball {
                // (a picture's pieces are its own, cut by its lead: no Piece size)
                if !from_picture {
                    slider(ui, &mut glass.piece, &G.piece);
                }
                slider(ui, &mut glass.lead, &G.lead);
            }
            // (a picture draws each part in the colour of what it is, so the count is for coloured pieces alone, and for them only where the period is Mixed or they are striped; the border for a picture alone)
            if !picture && !from_picture {
                if !random || glass.period == brickloft_core::glass::Period::Mixed {
                    slider(ui, &mut glass.colours, &G.colours);
                }
            } else if subject_used != Some(Subject::Cathedral) {
                // (a cathedral rose has no border: its roundels are its rim)
                slider(ui, &mut glass.border, &G.border);
            }
            if !from_picture && seed_row(ui, &mut glass.seed, G.seed.help) {
                another = Some(glass.seed);
            }
        }
        if ball {
            // A most: a smaller dome has windows of fewer corners, and the
            // line under it says how many. The slider steps 3, 5, 6, 8, the
            // user's choice (2026-11-18): it runs over the place in
            // `CORNERS` and shows the number there, so it moves as any
            // slider does and never stops on 4 or 7.
            use brickloft_core::glass::CORNERS;
            let mut step = CORNERS.iter().position(|&c| c == brickloft_core::glass::corners(glass.corners)).unwrap_or(0);
            let slider = Slider::new(&mut step, 0..=CORNERS.len() - 1)
                .custom_formatter(|n, _| CORNERS.get(n as usize).map_or(String::new(), |c| c.to_string()))
                .custom_parser(|typed| typed.trim().parse::<i32>().ok().and_then(|c| CORNERS.iter().position(|&o| o == c)).map(|n| n as f64))
                .text(G.corners.label);
            if helped(ui, G.corners.help, |ui| ui.add(slider)).changed() {
                glass.corners = CORNERS[step];
            }
            if let Some(used) = used.filter(|used| *used != glass.corners) {
                ui.label(format!("{used} corners at this size."));
            }
        }
        // (How the frame is built: Blocks, the one way that is built. The
        // Frame list offered Poles as well, which were built as blocks; it
        // is gone until poles are built (the user, 2026-11-20), since a list
        // of one choice chooses nothing. A save or MCP asking for poles is
        // set to blocks with a note: see `brickloft_core::glass::settle`.)
        // How see-through the panes are, plain or stained: one of the
        // game's steps of glass for every pane, over each colour's own
        // alpha. The slider that was here went when colours were given an
        // alpha (2026-11-18), and each pane then took its colour's; the
        // user, 2026-11-23: "there should be a slider for transparency for
        // windows because they are too transparent for the game right
        // now". A change of it builds nothing (see `state::unbuilt`).
        slider(ui, &mut glass.transparency, &G.transparency);
        // (a box glazed as one window has no floor, so there the tick is greyed and keeps its value for when the box is large enough)
        if state.form == Menu::Cube {
            helped(ui, G.floor.help, |ui| ui.add_enabled(boxed, egui::Checkbox::new(&mut glass.floor, G.floor.label)));
        }
    }
    if let Some(laid) = s.mosaic.as_mut().filter(|_| choice >= 2 && choice != hedge && choice != glassy) {
        // (each style shows the settings it has a use for)
        let style = named(choice);
        let masonry = matches!(style, "bricks" | "cobblestone");
        if style == "planks" || masonry {
            slider(ui, &mut laid.size, &M.size);
        }
        if masonry {
            // how unlike one another the pieces are, each way (see `brickloft_core::pattern::Masonry`)
            pair(ui, &mut laid.uneven, &M.uneven);
            tick(ui, &mut laid.mortar, &M.mortar);
        }
        // The depth each of these styles has, off unless asked for (see
        // `brickloft_core::pattern::Mosaic::bevel` and `sunk`). Each is
        // offered only where it would do something: sunk mortar needs
        // mortar, and grooves boards three microbricks broad or more.
        if style == "cobblestone" && laid.mortar {
            tick(ui, &mut laid.sunk, &M.sunk);
        }
        if style == "planks" && laid.size >= 3 {
            tick(ui, &mut laid.bevel, &M.bevel);
        }
        if style == "bricks" {
            // (not on a maze's walls, where either would take a cell off the wall's face)
            if !walls {
                // Flat, bevelled, or flat with the mortar sunk: one choice, since the last two cut the same top cell of a brick.
                let named = |bevel: bool, sunk: bool| if sunk { "Mortar sunk" } else if bevel { "Bevelled" } else { "Flat" };
                let mut choice = (laid.bevel && !laid.sunk, laid.sunk && laid.mortar);
                helped(ui, help("pattern_bevel"), |ui| {
                    ComboBox::from_label("Tops").selected_text(named(choice.0, choice.1)).show_ui(ui, |ui| {
                        // (in alphabetical order, as every list is to be; Mortar sunk only where there is mortar)
                        ui.selectable_value(&mut choice, (true, false), "Bevelled");
                        ui.selectable_value(&mut choice, (false, false), "Flat");
                        if laid.mortar {
                            ui.selectable_value(&mut choice, (false, true), "Mortar sunk");
                        }
                    })
                    .response
                });
                (laid.bevel, laid.sunk) = choice;
            }
            // below nothing, every course is moved along by an amount of its own
            let mut uneven = laid.stagger < 0;
            if helped(ui, help("pattern_stagger_uneven"), |ui| ui.checkbox(&mut uneven, "Uneven stagger")).changed() {
                laid.stagger = if uneven { -1 } else { 50 };
            }
            if !uneven {
                // (to 50 only: a stagger past half a brick is the same bond the other way)
                helped(ui, M.stagger.help, |ui| ui.add(Slider::new(&mut laid.stagger, 0..=50).suffix(M.stagger.unit).text(M.stagger.label)));
            }
            tick(ui, &mut laid.upright, &M.upright);
        }
        if matches!(style, "medallions" | "rug") && !walls {
            slider(ui, &mut laid.border, &M.border);
        }
        if seed_row(ui, &mut laid.seed, M.seed.help) {
            another = Some(laid.seed);
        }
    }
    // Glass of another kind comes in that kind's colours, as a texture does
    // (plain glass's frame and pane, stained glass's lead and eight
    // glasses), unless the colours are the player's own: the last kind's
    // colours, in none of its sets.
    let kind_now = s.glass.filter(|_| choice == glassy).map(|g| g.kind);
    let kind_was = glass_was.filter(|_| before == glassy).map(|g| g.kind);
    if let Some((now, was)) = kind_now.zip(kind_was).filter(|(now, was)| now != was) {
        let name = |kind: brickloft_core::glass::Kind| if kind == brickloft_core::glass::Kind::Stained { "stained glass" } else { "glass" };
        let own = state.paint.mode == Mode::Pattern && !crate::paint::palettes(name(was)).iter().any(|set| state.paint.colours == *set);
        if !own {
            (state.paint.mode, state.paint.colours) = (Mode::Pattern, crate::paint::palette(name(now)));
        }
    }
    if let Some(seed) = another {
        // (stained glass's sets, not plain glass's, for a stained form)
        let sets = if choice == glassy && kind_now == Some(brickloft_core::glass::Kind::Stained) { crate::paint::palettes("stained glass") } else { sets(choice) };
        state.paint.colours = sets[seed as usize % sets.len()].clone();
    }
    // (a window drawn from a picture: its prompt, Generate and its file; see `pictorial`)
    pictorial(ui, state);
    });
}
