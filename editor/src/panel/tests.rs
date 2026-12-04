//! Tests of the side panel.

use super::plant::{kind_in, plant_title};
use super::*;
#[test]
fn a_plants_settings_are_explained_for_the_kind_it_is() {
    use brickloft_core::tree::{Kind, Tree, KINDS};
    const T: brickloft_core::tree::TreeTable = Tree::TABLE;
    // each kind has a line of its own for what every plant has, and is told nothing of another kind
    // (but the plants in pots, which have settings of their own: see `pot`)
    // (and the climbing vine, which is in Potted but grown as a plant is, with a plant's settings)
    for (kind, name) in KINDS.into_iter().filter(|(kind, _)| kind.plant().category != brickloft_core::tree::Category::Potted || *kind == Kind::Vine) {
        for about in [T.count.help, T.fullness.help, T.bend.help, help("tree_spread")] {
            let said = for_kind(about, kind);
            assert!(said != about && !said.contains('\n') && !said.contains(": "), "{name}: {said:?}");
        }
    }
    assert_eq!(for_kind(T.count.help, Kind::Pine), "How many tiers of boughs the tree has.");
    assert_eq!(for_kind(T.count.help, Kind::ScotsPine), "How many main limbs leave its stem.");
    assert_eq!(for_kind(T.bend.help, Kind::DatePalm), "How far its trunk leans.");
    // an extra only for the kinds that have one, each its own
    assert!(for_kind(T.extras.help, Kind::Palm).contains("coconuts") && for_kind(T.extras.help, Kind::Cherry).contains("blossom"));
    // every name in the lists is a kind, so that none is written for a plant that is not there
    for about in [T.count.help, T.fullness.help, T.bend.help, help("tree_spread"), T.extras.help] {
        for line in about.lines() {
            let (kinds, _) = line.split_once(": ").expect("a line without its kinds");
            assert!(kinds.split(", ").all(|k| KINDS.iter().any(|(_, name)| *name == k)), "{kinds}");
        }
    }
}

#[test]
fn a_pieces_settings_are_explained_for_the_kind_it_is() {
    use brickloft_core::furniture::{settings, Field, Furniture, KINDS};
    const T: brickloft_core::furniture::FurnitureTable = Furniture::TABLE;
    // Each setting a kind has, and its seed, which every kind has, has a
    // line of its own in the explanation for it. (The coffee table had
    // no seed line, and its seed explained every kind's.)
    for (kind, name) in KINDS {
        let mut about = vec![&T.seed];
        for setting in settings(kind) {
            about.push(match setting.field {
                Field::Count => &T.count,
                Field::Choice => &T.choice,
                Field::Second => &T.second,
                Field::Extra => &T.extra,
                Field::Span => &T.span,
                Field::Bevel => &T.bevel,
                // (one sentence for every kind that has them)
                Field::Shine => continue,
            });
        }
        for field in about {
            let said = for_name(field.help, name);
            assert!(said != field.help && !said.contains('\n'), "{}'s help has no line for {name}: {said:?}", field.name);
        }
    }
    // and every name in those lines is a kind
    for field in [&T.seed, &T.count, &T.choice, &T.second, &T.extra, &T.span, &T.bevel] {
        for line in field.help.lines() {
            let (kinds, _) = line.split_once(": ").expect("a line without its kinds");
            assert!(kinds.split(", ").all(|k| KINDS.iter().any(|(_, name)| *name == k)), "{}: {kinds}", field.name);
        }
    }
}

/// The Plant form's two lists (the user, 2026-11-18): the categories
/// with kinds, by name; each one's kinds by name; and a change of
/// category takes the kind last used there, or the first of the list.
#[test]
fn the_plant_categories_and_their_kinds_are_listed_by_name() {
    use brickloft_core::tree::{Category, Kind};
    let with_kinds: Vec<&str> = Category::ALL.into_iter().filter(|c| c.kinds().next().is_some()).map(Category::title).collect();
    let listed: Vec<&str> = in_order(&with_kinds, 0).into_iter().map(|n| with_kinds[n]).collect();
    // (Fungi is listed since phase 8 brought it kinds: it was left out while it had none)
    assert_eq!(listed, ["Bush", "Cacti & succulents", "Climbers", "Flower", "Fungi", "Potted", "Tree"]);
    let potted: Vec<&str> = Category::Potted.kinds().map(plant_title).collect();
    let listed: Vec<&str> = in_order(&potted, 0).into_iter().map(|n| potted[n]).collect();
    assert_eq!(listed, ["Hanging basket", "Potted plant", "Trellis", "Window box"]);
    // (the climbing vine and the liana in a category of their own: the user, 2026-11-22, "I also don't think 'Climbing Vine' belongs in potted")
    let climbers: Vec<&str> = Category::Climbers.kinds().map(plant_title).collect();
    let listed: Vec<&str> = in_order(&climbers, 0).into_iter().map(|n| climbers[n]).collect();
    assert_eq!(listed, ["Climbing vine", "Liana"]);
    let fungi: Vec<&str> = Category::Fungi.kinds().map(plant_title).collect();
    let listed: Vec<&str> = in_order(&fungi, 0).into_iter().map(|n| fungi[n]).collect();
    assert_eq!(listed, ["Bracket fungus", "Chanterelle", "Fly agaric", "Porcini"]);
    assert_eq!(Category::Succulent.kinds().count(), 8, "the nine the user chose, the yucca among them, less the echeveria (2026-11-19)");
    assert_eq!((kind_in(&[], Category::Tree), kind_in(&[], Category::Bush), kind_in(&[], Category::Succulent), kind_in(&[], Category::Fungi)), (Kind::Bamboo, Kind::Boxwood, Kind::Agave, Kind::Bracket));
    assert_eq!(kind_in(&[Kind::Oak, Kind::Tulip, Kind::Willow, Kind::Daisy], Category::Tree), Kind::Willow);
    assert_eq!(kind_in(&[Kind::Oak, Kind::Tulip, Kind::Willow, Kind::Daisy], Category::Flower), Kind::Daisy);
}

#[test]
fn every_plant_maze_and_flower_has_the_name_it_had() {
    // (the names were lists in the order of the core's enums: the same names, now by kind)
    use brickloft_core::tree::KINDS;
    let names: Vec<&str> = KINDS.iter().map(|(kind, _)| plant_title(*kind)).collect();
    assert_eq!(names, ["Pine tree", "Palm tree", "Oak tree", "Beech tree", "Boxwood bush", "Hedge", "Peony", "Sunflower", "Tulip", "Hydrangea", "Petunias", "Reeds", "Birch tree", "Willow tree", "Date palm", "Scots pine", "Cypress", "Yucca", "Daisies", "Daffodils", "Bed of mixed flowers", "Cherry blossom tree", "Single flower", "Potted plant", "Hanging basket", "Window box", "Trellis", "Saguaro", "Organ pipe cactus", "Barrel cactus", "Candelabra euphorbia", "Prickly pear", "Agave", "Aloe", "Fly agaric", "Porcini", "Chanterelle", "Bracket fungus", "Climbing vine", "Kapok tree", "Banana", "Tree fern", "Bamboo", "Monstera", "Elephant ear", "Bird of paradise", "Heliconia", "Hibiscus", "Orchid", "Liana"]);
    assert!(KINDS.iter().enumerate().all(|(n, (kind, _))| *kind as usize == n), "the kinds are not listed in the order of their numbers");
}

#[test]
// (the windowless way of running egui that this test uses has newer names in egui; the old ones are what the version three_d carries still has in common with them)
#[allow(deprecated)]
fn the_panel_draws_every_pattern_on_every_curve_without_panicking() {
    // the panel drawn with no window, as it is every frame, for each form with each pattern chosen
    let styles = brickloft_core::pattern::STYLES.len();
    for form in Menu::OFFERED.into_iter().filter(|form| form.curve()) {
        for choice in 0..styles + 2 {
            let mut state = State::new();
            state.form = form;
            state.preset();
            state.refresh(|| 0.0);
            state.spec.stones = (choice == 1).then_some(brickloft_core::pattern::Stones { size: 10.0, gap: 1.5, uneven: 0.5, seed: 1 });
            state.spec.mosaic = (choice >= 2).then(|| brickloft_core::pattern::Mosaic { style: choice - 2, size: 2, bevel: false, border: 0, seed: 1, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] });
            if choice != 0 {
                state.paint.mode = Mode::Pattern;
                state.paint.colours = crate::paint::palette(if choice == 1 { "stepping stones" } else { brickloft_core::pattern::STYLES[choice - 2].name }).to_vec();
            }
            let context = egui::Context::default();
            for _ in 0..3 {
                state.refresh(|| 0.0);
                let _ = context.run(egui::RawInput::default(), |context| {
                    egui::SidePanel::left("panel").show(context, |ui| {
                        show(ui, &mut state);
                    });
                });
                let _ = state.painted();
            }
        }
    }
}

#[test]
#[allow(deprecated)]
fn the_panel_draws_a_maze_of_every_texture_without_panicking() {
    // as above, for a maze of each kind with each thing its walls may be made of: none, each pattern, and hedge
    let styles = brickloft_core::pattern::STYLES.len();
    for kind in brickloft_core::maze::KINDS {
        for choice in (0..styles + 3).filter(|choice| *choice != 1) {
            let mut state = State::new();
            state.form = Menu::Maze;
            state.preset();
            // (small, so that the hedge is quick)
            (state.spec.radius, state.spec.thick, state.spec.rise) = (60.0, 6.0, Some(14.0));
            state.spec.maze = brickloft_core::maze::Maze { kind: kind.0, rings: 3, hedge: choice == styles + 2, floor: 1, solution: true, ..state.spec.maze };
            state.spec.mosaic = (2..styles + 2).contains(&choice).then(|| brickloft_core::pattern::Mosaic { style: choice - 2, size: 2, bevel: false, border: 0, seed: 1, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] });
            state.paint.colours = crate::paint::maze_palettes(crate::paint::maze_texture(&state.spec))[0].clone();
            let context = egui::Context::default();
            for _ in 0..3 {
                state.refresh(|| 0.0);
                assert_eq!(state.problem, None, "{} with texture {choice}", kind.1);
                let _ = context.run(egui::RawInput::default(), |context| {
                    egui::SidePanel::left("panel").show(context, |ui| {
                        show(ui, &mut state);
                    });
                });
                let _ = state.painted();
            }
            // every colour number the maze's bricks have is one of its colours, and the way through has the last of the walls' (of a hedge's, before its footpath's eight)
            let most = *state.built.shades.iter().max().unwrap() as usize;
            let way = state.paint.colours.len() - 1 - if state.spec.maze.hedge { 8 } else { 0 };
            assert_eq!(most, way, "{} with texture {choice}: the way through is colour {most} of {}", kind.1, state.paint.colours.len());
        }
    }
}


#[test]
fn drop_downs_list_random_and_none_first_and_the_rest_by_name() {
    fn shown<'a>(names: &[&'a str], kept: usize) -> Vec<&'a str> {
        in_order(names, kept).into_iter().map(|n| names[n]).collect()
    }
    assert_eq!(shown(&["Whole", "Dome", "Segment"], 0), ["Dome", "Segment", "Whole"]);
    // (case is not counted, so the Texture list's "none" is pinned as None is)
    assert_eq!(shown(&["none", "stepping stones", "medallions", "rug", "planks", "bricks", "cobblestone", "hedge"], 0), ["none", "bricks", "cobblestone", "hedge", "medallions", "planks", "rug", "stepping stones"]);
    assert_eq!(shown(&["Zed", "None", "alpha", "Random", "Beta"], 0), ["Random", "None", "alpha", "Beta", "Zed"]);
    // a furniture setting's first choice is the seed's pick, Random by another name, and stays first
    assert_eq!(shown(&["Random", "Knobs", "Bars", "None"], 1), ["Random", "None", "Bars", "Knobs"]);
    assert_eq!(shown(&["The seed picks", "Ivy", "Clematis", "Climbing rose", "Wisteria", "A bare trellis"], 1), ["The seed picks", "A bare trellis", "Clematis", "Climbing rose", "Ivy", "Wisteria"]);
    // every entry once, whatever is kept, and an empty list is no trouble
    for kept in 0..6 {
        let mut order = in_order(&["b", "a", "None", "c", "Random"], kept);
        order.sort();
        assert_eq!(order, [0, 1, 2, 3, 4]);
    }
    assert!(in_order(&[], 3).is_empty());
}

#[test]
// (the windowless way of running egui, as in the tests below)
#[allow(deprecated)]
fn a_line_explains_itself_over_its_label_as_well_as_its_control() {
    // A slider with a name, laid out as the panel lays one out, and the
    // pointer then put on the name. The slider alone does not count as
    // hovered there, so an explanation hung on it said nothing over the
    // name (the bug). The area over the whole line does.
    let context = egui::Context::default();
    let mut value = 5.0;
    let mut pointer = None;
    let mut seen = None;
    for _ in 0..4 {
        let mut input = egui::RawInput::default();
        if let Some(at) = pointer {
            input.events.push(egui::Event::PointerMoved(at));
        }
        let _ = context.run(input, |context| {
            egui::SidePanel::left("panel").show(context, |ui| {
                let line = ui.horizontal(|ui| {
                    let slider = ui.add(Slider::new(&mut value, 0.0..=10.0).text("A long name for the slider"));
                    mark(ui);
                    slider
                });
                let explained = explain_line(ui, &line.response, "what it does").expect("tooltips are on unless switched off");
                seen = Some((line.inner.rect, line.inner.hovered(), explained.hovered()));
            });
        });
        // On the name, the last thing in the slider's rectangle. (egui
        // widens the slider's rectangle to take in its name, but not its
        // hovering: `Slider::ui` joins the response of the line round
        // the slider, which does not count as hovered under the name.)
        let (slider, _, _) = seen.unwrap();
        pointer = Some(egui::pos2(slider.right() - 20.0, slider.center().y));
    }
    let (_, slider_hovered, line_hovered) = seen.unwrap();
    assert!(!slider_hovered, "the slider now counts its name as its own: the area over the line may no longer be needed");
    assert!(line_hovered, "the pointer on a slider's name is not seen by the line's explanation");
}

#[test]
#[allow(deprecated)]
fn with_tooltips_off_there_is_no_mark_and_nothing_is_explained() {
    let context = egui::Context::default();
    let mut state = State::new();
    for on in [true, false] {
        state.tooltips = on;
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::SidePanel::left("panel").show(context, |ui| {
                show(ui, &mut state);
                assert_eq!(tooltips_on(ui.ctx()), on);
                assert_eq!(mark(ui).is_some(), on);
                let line = ui.horizontal(|ui| ui.label("a setting"));
                assert_eq!(explain_line(ui, &line.response, "what it does").is_some(), on);
            });
        });
    }
}

/// The eyedropper beside a colour button (the user, 2026-11-22): asked
/// for by the button's icon and given a brick's colour, the colour is that
/// brick's in the next frame, the button says it changed, and no other
/// colour button takes it.
#[test]
#[allow(deprecated)]
fn a_colour_button_takes_the_colour_its_eyedropper_picks() {
    let context = egui::Context::default();
    let (mut mine, mut other) = ([10, 20, 30, 255], [1, 2, 3, 255]);
    let mut ids = None;
    let mut changed = Vec::new();
    for frame in 0..3 {
        if frame == 1 {
            let (id, _) = ids.unwrap();
            crate::eyedropper::ask(&context, egui::Id::with(id, "eyedropper"));
            assert!(crate::eyedropper::give(&context, [200, 100, 50, 255]));
        }
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::SidePanel::left("panel").show(context, |ui| {
                let (a, b) = (colour_button(ui, &mut mine), colour_button(ui, &mut other));
                changed.push(a.changed());
                ids = Some((a.id, b.id));
            });
        });
    }
    assert_eq!((mine, other), ([200, 100, 50, 255], [1, 2, 3, 255]));
    assert_eq!(changed, [false, true, false]);
}

#[test]
// (the windowless way of running egui, as in the tests above)
#[allow(deprecated)]
fn a_colour_button_opens_its_wheel_on_a_click_and_its_menu_on_a_right_click() {
    // A colour button clicked, and some frames after; then the same for
    // a right click. The wheel shut in the frame it opened (the bug),
    // because the copy-and-paste menu shared its pop-up's id.
    for (button, opened) in [(egui::PointerButton::Primary, "the colour wheel"), (egui::PointerButton::Secondary, "the copy-and-paste menu")] {
        let context = egui::Context::default();
        // (wholly clear, which a colour multiplied by its alpha would lose: drawing the button and opening it changes nothing of it)
        let mut colour = [10, 20, 30, 0];
        let mut at = None;
        let mut open = Vec::new();
        for frame in 0..8 {
            let mut input = egui::RawInput::default();
            if let Some(rect) = at {
                let pos = egui::Rect::center(&rect);
                input.events.push(egui::Event::PointerMoved(pos));
                if frame == 3 || frame == 4 {
                    input.events.push(egui::Event::PointerButton { pos, button, pressed: frame == 3, modifiers: Default::default() });
                }
            }
            let _ = context.run(input, |context| {
                egui::SidePanel::left("panel").show(context, |ui| at = Some(colour_button(ui, &mut colour).rect));
            });
            open.push(egui::Popup::is_any_open(&context));
        }
        assert_eq!(open, [false, false, false, false, true, true, true, true], "{opened} did not open, or did not stay open");
        assert_eq!(colour, [10, 20, 30, 0], "{opened} changed the colour");
    }
}

/// "Sliders go up to" starts at 1000 and takes any number from 20 to
/// what the core builds (25,000, the user's ceiling, 2026-11-18): it
/// was held to 1000, so an oak at the top of its height slider was 1000
/// tall at the most. The dots are dragged as far as the sliders go.
#[test]
#[allow(deprecated)]
fn sliders_go_up_to_any_size_the_core_builds() {
    let context = egui::Context::default();
    let mut state = State::new();
    assert_eq!(state.max_size, 1000.0);
    for (asked, kept) in [(20_000.0, 20_000.0), (2000.0, 2000.0), (40_000.0, brickloft_core::spec::MAX_SPAN), (5.0, 20.0)] {
        state.max_size = asked;
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::SidePanel::left("panel").show(context, |ui| show(ui, &mut state));
        });
        assert_eq!(state.max_size, kept, "asked for {asked}");
    }
    state.max_size = 3000.0;
    assert_eq!(state.handle_limit(), 3000.0);
    state.max_size = brickloft_core::spec::MAX_SPAN;
    assert_eq!(state.handle_limit(), brickloft_core::spec::MAX_SPAN / 2.0);
}

/// Every piece of text the panel drew in a frame, one string.
fn drawn_text(output: &egui::FullOutput) -> String {
    fn of(shape: &egui::Shape, into: &mut String) {
        match shape {
            egui::Shape::Text(text) => {
                into.push_str(text.galley.text());
                into.push('\n');
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| of(s, into)),
            _ => {}
        }
    }
    let mut into = String::new();
    output.shapes.iter().for_each(|clipped| of(&clipped.shape, &mut into));
    into
}

/// The panel drawn for a few frames with no window, and what it said in the last.
#[allow(deprecated)]
fn panel_text(state: &mut State) -> String {
    let context = egui::Context::default();
    let mut said = String::new();
    for _ in 0..3 {
        state.refresh(|| 0.0);
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 20000.0))), ..Default::default() };
        let output = context.run(input, |context| {
            egui::SidePanel::left("panel").show(context, |ui| {
                show(ui, state);
            });
        });
        said = drawn_text(&output);
    }
    said
}

/// The user, 2026-11-20: "The filled circle needs to support 'Subject'
/// for Stained Glass. The Cube should also support it." The core
/// offered it there, but the panel asked the core of the spec it edits,
/// whose form is never set (it is the arch every spec starts as; the
/// form built is put in by `State::full_spec`): to the core a filled
/// circle was a filled arch of one point, with no face, and a glass box
/// an arch, with none either.
#[test]
fn the_panel_offers_a_subject_on_a_stained_filled_circle_and_a_glass_box() {
    use brickloft_core::glass::{Glass, Kind};
    let mut circle = State::new();
    circle.form = Menu::Circle;
    circle.preset();
    (circle.spec.radius, circle.spec.depth, circle.spec.fill) = (16.0, 3, true);
    circle.spec.glass = Some(Glass { kind: Kind::Stained, ..Glass::DEFAULT });
    let said = panel_text(&mut circle);
    assert!(said.contains("Subject"), "no Subject on a filled circle:\n{said}");
    let mut cube = State::new();
    cube.form = Menu::Cube;
    cube.preset();
    cube.spec.radius = 16.5;
    cube.spec.glass = Some(Glass { kind: Kind::Stained, ..Glass::DEFAULT });
    let said = panel_text(&mut cube);
    assert!(said.contains("Subject"), "no Subject on a glass box:\n{said}");
    // (and the glass box's Solid floor is offered, as it was not: asked of the arch, the box was never a glass box)
    assert!(brickloft_core::glass::glass_box(&cube.full_spec()));
}

/// A tube arch takes legs (the user, 2026-11-20: "It can still apply,
/// with straight round tubes to the ground"), and says in place of the
/// plinth, impost and column that its legs are tubes.
#[test]
fn a_tube_arch_offers_legs_and_says_its_legs_are_tubes() {
    let mut state = State::new();
    state.form = Menu::Arch;
    state.preset();
    state.spec.tube = true;
    state.spec.legs = Some(brickloft_core::spec::Legs::default());
    let said = panel_text(&mut state);
    assert!(said.contains("legs are tubes") && !said.contains("Plinth") && !said.contains("Impost"), "{said}");
    assert_eq!(brickloft_core::spec::legs_refused(&state.full_spec()), None);
}

/// Pillar height is offered with Pillars to the ground ticked, and not
/// without, saying the arch's height now.
#[test]
fn pillar_height_is_offered_only_with_pillars_to_the_ground() {
    let mut state = State::new();
    state.form = Menu::Arch;
    state.preset();
    assert!(!panel_text(&mut state).contains("Pillar height"));
    state.spec.legs = Some(brickloft_core::spec::Legs::default());
    let said = panel_text(&mut state);
    let height = state.arch_pillar_height().unwrap();
    assert!(said.contains("Pillar height") && said.contains(&format!("{height}")), "{height}:\n{said}");
}

/// The user, 2026-11-20: "I'm not seeing any pillar type options for
/// the Arch anymore? The dropdown has disappeared." A filled arch of
/// brick has no columns, and the list went without a word: it says why
/// in its place now. A window, a filled arch of glass, has the list.
#[test]
fn a_filled_arch_says_why_it_has_no_columns_and_a_window_offers_them() {
    let mut state = State::new();
    state.form = Menu::Arch;
    state.preset();
    (state.spec.thick, state.spec.depth, state.spec.fill) = (8.0, 8, true);
    state.spec.legs = Some(brickloft_core::spec::Legs::default());
    let said = panel_text(&mut state);
    assert!(said.contains("untick Fill") && !said.contains("Column
"), "a filled arch:
{said}");
    state.set_texture(Texture::Glass);
    let said = panel_text(&mut state);
    assert!(said.contains("Column") && !said.contains("untick Fill"), "a window:
{said}");
}

/// The user, 2026-11-22: the Ivy box "should only be shown if it would
/// look good on the tree. If the tree is too small or isn't seen with
/// Ivy/Vines in real life then it doesn't appear", and "For Jungle trees,
/// Ivy doesn't make sense and the tickbox is for Vines instead". One
/// ticked on a tree then made too small is taken off, and says why.
#[test]
fn the_ivy_box_is_offered_only_where_ivy_would_grow_and_says_why_it_went() {
    use brickloft_core::tree::Kind;
    let plant = |kind: Kind, height: f64| {
        let mut state = State::new();
        state.form = Menu::Plant;
        state.preset();
        state.usual_tree(kind);
        let (tall, wide) = brickloft_core::tree::Tree::usual_size(kind);
        (state.spec.rise, state.spec.radius) = (Some(height), (wide * height / tall).round());
        state
    };
    let boxes = |said: &str| (said.lines().any(|l| l.trim() == "Ivy"), said.lines().any(|l| l.trim() == "Vines"));
    let mut oak = plant(Kind::Oak, 60.0);
    assert_eq!(boxes(&panel_text(&mut oak)), (true, false), "an oak 60 tall");
    assert_eq!(boxes(&panel_text(&mut plant(Kind::Kapok, 90.0))), (false, true), "a kapok 90 tall");
    for (kind, height) in [(Kind::Oak, 36.0), (Kind::Pine, 100.0), (Kind::Willow, 100.0), (Kind::Kapok, 60.0), (Kind::Birch, 120.0)] {
        assert_eq!(boxes(&panel_text(&mut plant(kind, height))), (false, false), "a {kind:?} {height} tall");
    }
    // ticked, then made too short: taken off as it is built, and said why until the plant changes again
    oak.spec.tree.ivy = true;
    oak.spec.rise = Some(36.0);
    let said = panel_text(&mut oak);
    assert!(!oak.spec.tree.ivy && said.contains("Ivy is left off") && boxes(&said) == (false, false), "{said}");
    assert!(State::NOTES.iter().any(|(name, note)| *name == "ivy_set_because" && note(&oak).is_some()));
    oak.spec.rise = Some(60.0);
    let said = panel_text(&mut oak);
    assert!(!said.contains("Ivy is left off") && boxes(&said) == (true, false), "{said}");
    // its slider, how far the ivy has grown or how long the vines are (the user, 2026-11-22), only with the box ticked
    assert!(!said.contains("Ivy growth") && !said.contains("Vine length"), "{said}");
    oak.spec.tree.ivy = true;
    let said = panel_text(&mut oak);
    assert!(said.contains("Ivy growth") && !said.contains("Vine length"), "{said}");
    let mut kapok = plant(Kind::Kapok, 90.0);
    kapok.spec.tree.ivy = true;
    let said = panel_text(&mut kapok);
    assert!(said.contains("Vine length") && !said.contains("Ivy growth"), "{said}");
}

use std::collections::{BTreeMap, BTreeSet};

#[test]
fn every_explanation_asked_for_is_written_and_every_one_written_is_used() {
    let written: BTreeMap<String, String> = serde_json::from_str(include_str!("../help.json")).expect("help.json is not a list of names and sentences");
    // the names this file asks for: whatever follows `help("`, up to the next quote
    // (in this file and its forms' and Save as World's, in the one that lays out a mesh's settings, and in the palette's, which use the same explanations)
    let asked: BTreeSet<&str> = concat!(include_str!("../panel.rs"), include_str!("arch.rs"), include_str!("furniture.rs"), include_str!("landscape.rs"), include_str!("maze.rs"), include_str!("canvas.rs"), include_str!("pillar.rs"), include_str!("plant.rs"), include_str!("texture.rs"), include_str!("world.rs"), include_str!("../import/panel.rs"), include_str!("../palette.rs")).split("help(\"").skip(1).filter_map(|rest| rest.split('"').next()).filter(|name| !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_')).collect();
    assert!(asked.len() > 50, "only {} names were found: the search for them is broken", asked.len());
    for name in &asked {
        assert!(written.get(*name).is_some_and(|text| !text.trim().is_empty()), "help.json has no explanation named {name}");
    }
    for name in written.keys() {
        assert!(asked.contains(name.as_str()), "help.json has an explanation named {name} that no control asks for");
    }
    assert_eq!(super::help("form"), written["form"]);
}

/// Save as World sits beside Copy to Clipboard, with the box for the
/// world's name and the file it makes: the usual name until one is typed.
#[test]
fn save_as_world_is_beside_copy_with_its_name_and_file() {
    let mut state = State::new();
    let said = panel_text(&mut state);
    let usual = crate::world::usual_name("", state.form.name());
    assert!(said.contains("Copy to Clipboard") && said.contains("Save as World") && said.contains("World name") && said.contains("Z offset"), "{said}");
    assert!(said.contains(&format!("Saved as {usual}.brdb")), "{said}");
    // (no note: under a test the worlds go to a folder of the temporary folder, which is no fallback)
    assert!(!said.contains("worlds are saved in"), "{said}");
}

/// How wide the panel is once `state` has been drawn for a few frames, in
/// points, on a screen far wider than any panel should be.
#[allow(deprecated)]
fn panel_width(context: &egui::Context, state: &mut State) -> f32 {
    let mut wide = 0.0;
    for _ in 0..12 {
        state.refresh(|| 0.0);
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(3000.0, 2000.0))), ..Default::default() };
        let _ = context.run(input, |context| {
            wide = egui::SidePanel::left("panel").show(context, |ui| show(ui, state)).response.rect.width();
        });
    }
    wide
}

/// The user, 2026-11-23: "When I select 'Pictoral' in that editor the
/// side pane on the left grows and fills the screen, extending
/// horizontally." The prompt's box took every point left on its line,
/// and the "?" after it then reached past the panel, which grew to hold
/// it, giving the box more to take the next frame, and so on to the
/// screen's edge. The prompt is now the Canvas's: the panel keeps its
/// width with a Canvas, with no picture, a picture from a file and a
/// generated one, and with the notes under them.
#[test]
fn the_panel_keeps_its_width_with_a_canvas() {
    use brickloft_core::canvas::picture::Source;
    use brickloft_core::canvas::pixels::Image;
    use brickloft_core::glass::{Glass, Kind};
    let context = egui::Context::default();
    let mut state = State::new();
    state.form = Menu::Circle;
    state.preset();
    (state.spec.radius, state.spec.depth, state.spec.fill) = (16.0, 3, true);
    state.spec.glass = Some(Glass { kind: Kind::Stained, ..Glass::DEFAULT });
    let glass_wide = panel_width(&context, &mut state);
    // (the generator not with this editor, so that its long sentence shows)
    state.generation.link = Some(crate::generator::Link::NotShipped);
    state.set_texture(Texture::Canvas);
    let wide = panel_width(&context, &mut state);
    assert!(wide <= glass_wide + 1.0, "a Canvas: the panel grew from {glass_wide} to {wide} points");
    // (a picture far too fine for the face, so that the note says what to set)
    let fine: Vec<u8> = (0..320 * 320).flat_map(|i| if (i % 320 / 3 + i / 320 / 3) % 2 == 0 { [250, 240, 230] } else { [20, 30, 120] }).collect();
    for generated in [false, true] {
        state.spec.picture.source = Some(std::sync::Arc::new(Source::new(Vec::new(), Image { w: 320, h: 320, rgb: fine.clone() }, [33, 33], [33, 33], Some(("a peacock".into(), 1)).filter(|_| generated))));
        let wide = panel_width(&context, &mut state);
        assert!(wide <= glass_wide + 1.0, "a Canvas with a picture (generated: {generated}): the panel grew from {glass_wide} to {wide} points");
    }
}

/// The words the panel shows once `state` has been drawn for a few
/// frames, one line each.
#[allow(deprecated)]
fn panel_words(context: &egui::Context, state: &mut State) -> String {
    fn words(shape: &egui::Shape, out: &mut String) {
        match shape {
            egui::Shape::Text(text) => {
                out.push_str(text.galley.text());
                out.push('\n');
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| words(s, out)),
            _ => {}
        }
    }
    let mut out = String::new();
    for _ in 0..4 {
        state.refresh(|| 0.0);
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 4000.0))), ..Default::default() };
        let full = context.run(input, |context| {
            egui::SidePanel::left("panel").show(context, |ui| egui::ScrollArea::vertical().show(ui, |ui| show(ui, state)));
        });
        out.clear();
        full.shapes.iter().for_each(|c| words(&c.shape, &mut out));
    }
    out
}

/// A box laid as a Canvas, 30 microbricks each way.
fn canvas_box() -> State {
    let mut state = State::new();
    state.form = Menu::Cube;
    state.preset();
    state.spec.points = vec![brickloft_core::DVec3::new(0.5, 0.5, 15.5)];
    (state.spec.radius, state.spec.stretch) = (15.0, brickloft_core::DVec3::ONE);
    state.generation.link = Some(crate::generator::Link::NotShipped);
    state.set_texture(Texture::Canvas);
    state
}

/// The user, 2026-11-24: "the algorithm type (e.g., circles/trapezoids)
/// can be chosen from a dropdown when Geometrize is selected". The Style
/// list is shown on every Canvas, Pixels first as it starts; the Shapes
/// list only while Geometrize is chosen.
#[test]
fn the_shapes_list_shows_only_for_geometrize() {
    let context = egui::Context::default();
    let mut state = canvas_box();
    assert_eq!(state.spec.canvas.unwrap().style, brickloft_core::canvas::Style::Pixels);
    let pixels = panel_words(&context, &mut state);
    assert!(pixels.lines().any(|l| l == "Style") && pixels.lines().any(|l| l == "Pixels"), "{pixels}");
    assert!(!pixels.lines().any(|l| l == "Shapes"), "Shapes shown in Pixels:\n{pixels}");
    state.spec.canvas.as_mut().unwrap().style = brickloft_core::canvas::Style::Geometrize;
    let geometrize = panel_words(&context, &mut state);
    assert!(geometrize.lines().any(|l| l == "Shapes") && geometrize.contains("Rotated rectangles + triangles"), "{geometrize}");
}

/// The user, 2026-11-24: "a mode which lets you assign a different canvas
/// image per face ... update the UI live whenever additional faces (flat
/// surfaces) appear, or old faces disappear or become too thin". With one
/// picture a face, the panel lists the box's six faces, each saying whose
/// picture it shows; a picture dropped goes to the face picked; as the box
/// is made thin the faces round it leave the list at once, the left face's
/// own picture said to be kept, and as it is made deep again they come
/// back, the picture with them.
#[test]
fn the_panel_lists_the_faces_live_each_with_its_own_picture() {
    use brickloft_core::canvas::faces::Face;
    let context = egui::Context::default();
    let mut state = canvas_box();
    state.spec.canvas.as_mut().unwrap().per_face = true;
    let all = panel_words(&context, &mut state);
    for name in ["Front", "Back", "Left", "Right", "Top", "Bottom"] {
        assert!(all.lines().any(|l| l.starts_with(&format!("{name} (")) && l.ends_with("the form's picture")), "{name} not listed:\n{all}");
    }
    // (a picture given with the left face picked is the left face's own)
    state.canvas_face = Some(Face::Left);
    let picture = brickloft_core::canvas::picture::Source::new(Vec::new(), brickloft_core::canvas::pixels::Image { w: 8, h: 8, rgb: vec![200; 192] }, [24, 24], [24, 24], None);
    state.give_picture(picture);
    assert!(state.spec.picture.source.is_none() && state.spec.face_pictures.iter().any(|(f, _)| *f == Face::Left));
    let given = panel_words(&context, &mut state);
    assert!(given.lines().any(|l| l.starts_with("Left (") && l.ends_with("its own picture")), "{given}");
    // (a face's own picture is a picture: the panel does not say there is none)
    assert!(all.contains("No picture yet") && !given.contains("No picture yet"), "{given}");
    // (made thin: the faces round it go, the left face's picture kept and said so; deep again, they come back)
    let thin = |state: &mut State, z: f64| {
        state.spec.stretch = brickloft_core::DVec3::new(1.0, 1.0, z / 30.0);
        state.spec.points = vec![brickloft_core::DVec3::new(0.5, 0.5, z / 2.0 + 0.5)];
    };
    thin(&mut state, 8.0);
    let gone = panel_words(&context, &mut state);
    assert!(!gone.lines().any(|l| l.starts_with("Left (")) && gone.lines().any(|l| l.starts_with("Top (")), "{gone}");
    assert!(gone.contains("Kept for faces with no room now: left."), "{gone}");
    thin(&mut state, 30.0);
    let back = panel_words(&context, &mut state);
    assert!(back.lines().any(|l| l.starts_with("Left (") && l.ends_with("its own picture")), "{back}");
}
