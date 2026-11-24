//! Tests of the Landscape form: its outline, its brush, Randomize and its plants, its climate.

use super::*;

/// Alt + click on any form but grass adds no point, and leaves the
/// form as it was: added points were removed from every form but the
/// lawn's terrain, because they gave bad results there.
#[test]
fn alt_click_adds_a_point_to_no_form_but_grass() {
    use brickloft_core::tree::Kind;
    let mut state = State::new();
    for form in [Menu::Arch, Menu::Circle, Menu::Spline, Menu::Sphere, Menu::Revolve, Menu::Pyramid, Menu::Cube, Menu::Plant, Menu::Furniture, Menu::Maze] {
        state.form = form;
        state.preset();
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{form:?}: {:?}", state.problem);
        let (spec, bricks) = (state.spec.clone(), state.built.bricks.clone());
        // clicked where its first dot is
        let on = state.spec.points[0] + state.standing();
        assert!(!state.can_pull() && state.add_pull(on).is_none(), "{form:?} took a point");
        assert!(state.spec == spec && !state.refresh(|| 0.0) && state.built.bricks == bricks, "{form:?} changed");
    }
    // a hedge and reeds, which a point once bent, take none either; a lawn takes a touch
    state.form = Menu::Plant;
    state.preset();
    for kind in [Kind::Hedge, Kind::Reeds, Kind::Oak] {
        state.usual_tree(kind);
        state.refresh(|| 0.0);
        let on = state.spec.points[1.min(state.spec.points.len() - 1)] + state.standing();
        assert!(!state.can_pull() && state.add_pull(on).is_none() && state.spec.pulls.is_empty(), "{kind:?}");
    }
    state.form = Menu::Landscape;
    state.preset();
    state.refresh(|| 0.0);
    let on = state.spec.points[1] + state.standing();
    assert!(state.can_pull() && state.add_pull(on).is_some() && state.spec.pulls.len() == 1);
    // and a lawn made a plant loses its touches, which no other form may have
    state.form = Menu::Plant;
    state.usual_tree(Kind::Hedge);
    assert!(state.spec.pulls.is_empty());
}

/// One Climate list (the user, 2026-11-20: "there should just be one
/// climate dropdown"): a climate sets the ground's colours and what
/// Randomize plants; Autumn and Winter plant the temperate kinds, in
/// their season's colours where a kind has them, Winter under a frozen
/// pond and with no flowers; Tropical never plants a sunflower or a
/// cherry; and colours of the player's own are replaced, with a note.
#[test]
fn every_plant_randomize_sets_down_is_in_its_climates_colours_and_its_own() {
    // (the user, 2026-11-22: "Colour coordination follows the Climate setting value", and the plants "all look very similar")
    use brickloft_core::grass::land::Climate;
    let mut ivy = 0;
    for climate in [Climate::Temperate, Climate::Autumn, Climate::Winter, Climate::Mediterranean, Climate::Tropical] {
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        state.refresh(|| 0.0);
        state.set_climate(climate);
        // (Max depth 16, which holds a new lawn's Pond depth of 16 to 11: deeper, the landscape's edge comes down to a deeper bed and its bank grows out further, which moves the plants this was written for; see `brickloft_core::grass::Grass::pond_depth`)
        state.spec.grass.depth = 16;
        state.randomize_lawn(3, 100).unwrap();
        let season = crate::paint::grass_set_of(climate);
        let trees: Vec<&Item> = state.others.iter().filter(|o| o.spec.form == Form::Tree && o.spec.tree.kind.plant().category == brickloft_core::tree::Category::Tree).collect();
        for item in state.others.iter().filter(|o| o.spec.form == Form::Tree) {
            let kind = item.spec.tree.kind;
            let sets = crate::paint::palettes(brickloft_core::tree::KINDS[kind as usize].1);
            // (one of the sets its climate's season has for its kind, or any of a kind whose sets are varieties)
            let allowed: Vec<usize> = match super::super::landscape::season_sets(kind, season) {
                [] => (0..sets.len()).collect(),
                some => some.to_vec(),
            };
            assert!(allowed.iter().any(|s| item.paint.colours == sets[*s]), "{climate:?}: a {kind:?} in colours of no set its climate has for it");
            // (ivy only where it can be grown)
            if item.spec.tree.ivy {
                ivy += 1;
                assert!(brickloft_core::tree::climber_fits(&item.spec.tree, item.spec.rise.unwrap()).is_ok(), "{climate:?}: ivy on a {kind:?} that cannot carry it");
            }
        }
        // and its trees of their own heights, widths and trunks, not their kind's alone
        // (the width as a share of the height to a thousandth: a cypress is a column, 8 to 12 hundredths as wide as it is tall, and Mediterranean's
        // fourteen cypresses on seed 3 were five widths in hundredths though each its own, 2026-11-23)
        let distinct = |f: &dyn Fn(&Item) -> i64| trees.iter().map(|t| f(t)).collect::<std::collections::BTreeSet<i64>>().len();
        assert!(trees.len() >= 4 && distinct(&|t| t.spec.rise.unwrap() as i64) * 2 >= trees.len() && distinct(&|t| t.spec.tree.girth as i64) * 2 >= trees.len() && distinct(&|t| (1000.0 * t.spec.radius / t.spec.rise.unwrap()) as i64) * 2 >= trees.len(), "{climate:?}: {} trees too much alike", trees.len());
    }
    assert!(ivy >= 1, "no ivy or vines on any landscape");
}

#[test]
fn one_climate_list_sets_the_ground_and_the_plants() {
    use brickloft_core::grass::land::Climate;
    use brickloft_core::tree::Kind;
    let sets = crate::paint::palettes("grass");
    let lawn = || {
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        state.refresh(|| 0.0);
        state
    };
    let temperate = [Kind::Birch, Kind::Cherry, Kind::Oak, Kind::Beech, Kind::Pine, Kind::ScotsPine, Kind::Willow, Kind::Boxwood, Kind::Hydrangea, Kind::Tulip, Kind::Daffodil, Kind::Daisy, Kind::Peony, Kind::Sunflower, Kind::Petunia, Kind::Bed, Kind::FlyAgaric, Kind::Porcini, Kind::Chanterelle, Kind::Bracket];
    for (climate, set) in [(Climate::Autumn, 3), (Climate::Winter, 4), (Climate::Tropical, 7)] {
        let mut state = lawn();
        state.set_climate(climate);
        assert_eq!((state.paint.colours.clone(), state.spec.grass.frozen), (sets[set].clone(), climate == Climate::Winter), "{climate:?}");
        assert!(state.climate_note.is_none(), "{climate:?}: the lawn's own colours are no colours of the player's");
        let made = state.randomize_lawn(2, 100).unwrap();
        let kinds: Vec<Kind> = made.plants.iter().map(|p| p.0).collect();
        assert!(!kinds.is_empty(), "{climate:?}: nothing planted");
        if climate == Climate::Tropical {
            assert!(!kinds.iter().any(|k| matches!(k, Kind::Sunflower | Kind::Cherry)), "{climate:?}: {kinds:?}");
            continue;
        }
        let grows = |k: &Kind| temperate.contains(k);
        assert!(kinds.iter().all(grows), "{climate:?}: {kinds:?}");
        // (a beech or a birch in its autumn set; a pine under snow)
        let mut seen = 0;
        for item in state.others.iter().filter(|o| o.spec.form == Form::Tree) {
            let sets_of = crate::paint::palettes(brickloft_core::tree::KINDS[item.spec.tree.kind as usize].1);
            // (as `plant_form` chooses a season's set, for the kinds that have one)
            let seasonal: &[usize] = match (climate, item.spec.tree.kind) {
                (Climate::Autumn, Kind::Beech | Kind::Birch) => &[1],
                (Climate::Autumn, Kind::Oak) => &[1, 2],
                (Climate::Autumn, Kind::Willow) => &[2],
                (Climate::Autumn, Kind::Cherry) => &[5],
                (Climate::Winter, Kind::Pine) => &[1, 3],
                (Climate::Winter, Kind::ScotsPine) => &[1],
                (Climate::Winter, Kind::Cherry | Kind::Hydrangea) => &[2],
                _ => &[],
            };
            if !seasonal.is_empty() {
                assert!(seasonal.iter().any(|set| item.paint.colours == sets_of[*set]), "{climate:?}: a {:?} out of season", item.spec.tree.kind);
                seen += 1;
            }
        }
        assert!(seen > 0, "{climate:?}: no tree of a season's colours was planted, or this tests nothing");
        if climate == Climate::Winter {
            assert!(!kinds.iter().any(|k| k.plant().category == brickloft_core::tree::Category::Flower), "flowers under snow: {kinds:?}");
        }
    }
    // the player's own colours, replaced with a note
    let mut state = lawn();
    state.paint.colours[1] = [1, 2, 3, 255];
    state.set_climate(Climate::Desert);
    assert_eq!(state.paint.colours, sets[6]);
    assert!(state.climate_note.as_ref().is_some_and(|(c, note)| *c == Climate::Desert && note.contains("own")));
    // a lawn is saved and opened in its own climate and colours, whichever set they are
    let mut saved = lawn().full_spec();
    saved.grass.climate = Climate::Temperate;
    let winter = Paint { mode: crate::paint::Mode::Pattern, colours: sets[4].clone(), ..Paint::default() };
    let read = crate::store::forms_in(&crate::store::describe(&[(saved.clone(), winter.clone(), [0; 3])])).unwrap();
    assert_eq!((read[0].0.grass.climate, read[0].0.grass.frozen, &read[0].1.colours), (Climate::Temperate, saved.grass.frozen, &winter.colours));
}

/// A new landscape is about 216 by 144 (144 by 96, the user, 2026-11-20:
/// "slightly wider"; half as large again each way since 2026-11-22,
/// "a bigger starting lawn", `LAWN_START`). Its rounded edge runs inside the four dots it starts with,
/// so with the dots 144 by 96 apart it was 131 by 87; the dots are
/// spread so that what is built is the size.
#[test]
fn a_new_landscape_is_about_216_by_144() {
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    state.refresh(|| 0.0);
    let (lo, hi) = state.bounds.expect("a lawn with no bricks");
    let size = [hi[0] - lo[0], hi[1] - lo[1]];
    assert!((size[0] - 216).abs() <= 2 && (size[1] - 144).abs() <= 2, "{size:?}");
}

/// The mouse dragged straight up or down from where the grass was
/// clicked (`clicked`, a place in the view), by `by`, while the button
/// is still down: seen from the side, the cursor's ray level with
/// where it is to be.
/// The user, 2026-11-20: "When the camera is looking straight down,
/// dragging down raises the land rather than lowering it." A touch of
/// the brush made below the middle of a view straight down, and dragged
/// down the screen, lowers the ground, and up raises it; and the same
/// in a view at a slant, where the dot still follows the cursor. Each
/// drag is the cursor's ray from the eye through a place on the screen,
/// the screen's up being the camera's.
#[test]
fn a_touch_dragged_down_the_screen_lowers_the_ground_in_every_view() {
    // (the eye, which way it looks and its up; the touch; how far down the screen; the height it should come to, if exact)
    let straight_down = (DVec3::new(10.5, 40.5, 120.0), -DVec3::Z, DVec3::Y);
    let slant = DVec3::new(-1.0, 0.0, -1.0).normalize();
    let tilted = (DVec3::new(70.5, 3.5, 70.0), slant, DVec3::new(-1.0, 0.0, 1.0).normalize());
    for (name, (eye, view, up), exact) in [("straight down", straight_down, false), ("at a slant", tilted, true)] {
        for down in [8.0, -8.0] {
            let mut state = State::new();
            state.form = Menu::Landscape;
            state.preset();
            state.refresh(|| 0.0);
            state.brush = Brush { range: 20.0, action: Action::Elevation, sharp: false };
            state.camera_up = up;
            // (below the middle of the straight-down view: where the touch's own upright line runs down the screen)
            let clicked = DVec3::new(10.5, 3.5, 2.0) + state.standing();
            let handle = state.add_pull(clicked).unwrap();
            // the cursor moved down the screen: its ray through a place that far down from the click, in the plane facing the eye
            let to = clicked - (up - view * up.dot(view)).normalize() * down;
            for k in 1..=4 {
                let at = clicked.lerp(to, k as f64 / 4.0);
                state.drag(handle, eye, (at - eye).normalize(), view);
            }
            let height = state.spec.pulls[0].1.z;
            assert!(height * down < 0.0, "{name}: dragged {down} down the screen, the touch went to {height}");
            if exact {
                // (at 45 degrees an upright step goes up the screen by 0.71 of itself, so the touch follows the cursor at 1.41 of its travel)
                assert!((height + down * std::f64::consts::SQRT_2).abs() <= 1.0, "{name}: {height}");
            }
        }
    }
}

/// Elevation, the one mode the lawn's brush raises and lowers the
/// ground with: a touch made at height 0, dragged down from where the
/// grass was clicked, lowers the ground there by as much, and dragged
/// up raises it. Saved as Push down and Push up saved one, with its
/// height negative or positive.
#[test]
fn a_touch_dragged_down_lowers_the_ground_and_dragged_up_raises_it() {
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    // (no tufts: the highest brick is then the ground's own. With a tuft at every place, the flat lawn's tufts stood as high as the plates of a hill raised 7 over 14 cells, whose top is ramps, which take no tufts)
    state.spec.grass.coverage = 0;
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    let (lowest, highest) = state.bounds.unwrap();
    let ground = |state: &State| brickloft_core::spec::grass_ground(&state.spec.snapped(), DVec3::new(11.0, 4.0, 0.5));
    let flat = ground(&state);
    state.brush = Brush { range: 14.0, action: Action::Elevation, sharp: false };
    // clicked on the grass a cell and a half over the lawn's foot: a touch at height 0, which changes nothing
    let clicked = DVec3::new(10.5, 3.5, 2.0) + state.standing();
    let handle = state.add_pull(clicked).unwrap();
    assert_eq!(state.spec.pulls, vec![(DVec3::new(11.0, 4.0, 0.5), DVec3::new(14.0, 0.0, 0.0))]);
    assert_eq!(ground(&state), flat);
    // the first small movement of the mouse is a small change, not the height of the grass clicked on
    drag_from_click(&mut state, handle, clicked, 0.4);
    assert!(state.spec.pulls[0].1.z.abs() <= 0.5, "{:?}", state.spec.pulls[0]);
    // dragged down 5: the ground there is 5 lower, and the lawn's bricks go deeper than they did
    drag_from_click(&mut state, handle, clicked, -5.0);
    assert_eq!(state.spec.pulls[0].1, DVec3::new(14.0, 0.0, -5.0));
    assert_eq!(ground(&state), flat - 5.0);
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    assert!(state.bounds.unwrap().0[2] < lowest[2], "the ground was not lowered: {:?} then {:?}", lowest, state.bounds.unwrap().0);
    // and on up, still holding the button: 7 above where it was clicked raises the ground 7
    drag_from_click(&mut state, handle, clicked, 7.0);
    assert_eq!((state.spec.pulls[0].1.z, ground(&state)), (7.0, flat + 7.0));
    assert!(state.refresh(|| 0.0) && state.bounds.unwrap().1[2] > highest[2]);
    // saved as a push up is, and read back the same; lowered, as a push down is
    let text = brickloft_core::report::spec_text(&state.full_spec());
    assert!(text.contains("\npulls = 11,4,0.5 > 14,0,7\n"), "{text}");
    state.spec.pulls[0].1.z = -5.0;
    let lowered = brickloft_core::report::parse_spec(&brickloft_core::report::spec_text(&state.full_spec())).unwrap();
    assert_eq!(lowered.pulls, vec![(DVec3::new(11.0, 4.0, 0.5), DVec3::new(14.0, 0.0, -5.0))]);
    // let go, and taken hold of again by its dot, it follows the dot
    state.held_touch = None;
    state.touch_anchor = None;
    let dot = state.handles().iter().find(|h| h.0 == handle).unwrap().1;
    let eye = DVec3::new(dot.x, dot.y - 300.0, dot.z - 2.0);
    state.drag(handle, eye, DVec3::Y, DVec3::Y);
    assert_eq!(state.spec.pulls[0].1.z, -7.0);
}

/// The user, 2026-11-19: a landscape is an area, starts rounded, and
/// its dots are its real edge, foot of the slope included; the ground
/// grown round it by digging is ground the brush shapes, where a click
/// once made a dot that did nothing.
#[test]
fn a_landscapes_dots_are_its_edge_and_its_grown_ground_takes_the_brush() {
    use brickloft_core::grass::{DEPTH, USUAL_CURVY};
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    assert!(state.refresh(|| 0.0));
    let s = &state.spec;
    assert!(s.points.len() == 4 && s.closed && s.radius == 0.0 && s.grass.curvy == USUAL_CURVY && s.grass.depth == DEPTH.2, "{:?}", s.points);
    assert!(!state.dots().iter().any(|(h, _)| *h == Handle::Radius), "a reach dot on a landscape");
    let middle = s.points.iter().fold(DVec3::ZERO, |a, p| a + *p) / 4.0;
    let lawn = |state: &State| brickloft_core::spec::lawn_ground(&fitted(state.most_cells, &state.full_spec())).unwrap();
    // (each dot on the edge: its cell covered, or the cell in from it, which goes by its middle; and the cell a cell and a half on out from the corner not)
    let on_edge = |state: &State| {
        let g = lawn(state);
        let covered = |at: DVec3| g.at(at.x.floor() as i32, at.y.floor() as i32).is_some_and(|p| p.covered);
        state.dots().into_iter().filter(|(h, _)| matches!(h, Handle::Point(_))).all(|(_, at)| { let out = DVec3::new((at.x - middle.x).signum(), (at.y - middle.y).signum(), 0.0).normalize(); (covered(at) || covered(at - out)) && !covered(at + out * 1.5) })
    };
    // rounded, as it starts: the dots on its edge, inside its corners
    assert!(on_edge(&state) && (0..4).all(|i| (state.spec.points[i] + state.grown_out(i) - middle).truncate().length() < (state.spec.points[i] - middle).truncate().length() - 10.0));
    // square, and nothing dug: the dots on the points
    state.spec.grass.curvy = 0;
    assert!(state.refresh(|| 0.0));
    assert!((0..4).all(|i| state.grown_out(i) == DVec3::ZERO));
    // dug 12 in its middle: grown, and each dot that far out from its corner, outwards, on the edge
    // (its water as dug: the touches here make its ground, and a hollow with water in it is set to Pond depth, its bed under a new touch on the bank held to the bank under the water, see `brickloft_core::grass::water::deepened`)
    (state.spec.grass.river_depth, state.spec.grass.pond_depth) = (0, 0);
    state.spec.pulls.push((middle, DVec3::new(30.0, 0.0, -12.0)));
    assert!(state.refresh(|| 0.0));
    let grown = brickloft_core::spec::lawn(&fitted(state.most_cells, &state.full_spec())).unwrap().ground.grown();
    assert!(grown > 20.0 && on_edge(&state));
    for (i, (h, at)) in state.dots().into_iter().filter(|(h, _)| matches!(h, Handle::Point(_))).enumerate() {
        let point = state.spec.points[i];
        // (and down at the foot of the slope, as deep under the level as the deepest ground: the slope's run less its knee, see `brickloft_core::grass::banked`)
        let foot = grown * brickloft_core::grass::USUAL_SLOPE as f64 / 100.0 - 2.0;
        assert!(h == Handle::Point(i) && ((at - point).truncate().length() - grown).abs() <= 1.0 && (at - middle).truncate().length() > (point - middle).truncate().length() && foot >= 12.0 && (at.z - (point.z - foot)).abs() <= 1.0, "dot {i} at {at} for its point at {point}, grown {grown}");
    }
    // dragging a dot moves its point by as much, and the dot stays that far out
    let (before, shown) = (state.spec.points[0], state.dots().into_iter().find(|(h, _)| *h == Handle::Point(0)).unwrap().1);
    let to = shown + DVec3::new(-6.0, 0.0, 0.0);
    state.drag(Handle::Point(0), to + DVec3::Z * 50.0, -DVec3::Z, -DVec3::Z);
    assert!((state.spec.points[0].x - (before.x - 6.0)).abs() <= 1.0 && (state.spec.points[0].y - before.y).abs() <= 1.0, "the point went from {before} to {}", state.spec.points[0]);
    // Alt + click on the grown ground, past the dots' outline: a touch that digs it
    assert!(state.refresh(|| 0.0));
    let ring = state.spec.points[1] + (state.grown_out(1) * 0.5).truncate().extend(0.0);
    let (x, y) = (ring.x.floor() as i32, ring.y.floor() as i32);
    let was = lawn(&state).at(x, y).unwrap();
    assert!(was.covered, "the grown ground at {x}, {y} is no landscape");
    let handle = state.add_pull(ring + state.standing()).expect("no touch on the grown ground");
    assert_eq!(handle, Handle::Pull(1));
    // (dug 10 there: the bank holds the grown ground some 4 under the level, and the touch takes it under that)
    state.spec.pulls[1].1 = DVec3::new(8.0, 0.0, -10.0);
    assert!(state.refresh(|| 0.0));
    assert!(lawn(&state).at(x, y).unwrap().height < was.height - 2.0, "the touch did nothing to the grown ground");
    // and rounded again, grown: the dots still on the edge
    state.spec.grass.curvy = 60;
    assert!(state.refresh(|| 0.0) && on_edge(&state));
}

/// The user's rule, 2026-11-19: a setting that holds back what was
/// asked says what was built and why. Dug deeper than Max depth, the
/// ground stops at it, and the panel and MCP say so until the dig or
/// the setting changes.
#[test]
fn a_dig_past_max_depth_is_said_and_not_silent() {
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    let middle = state.spec.points.iter().fold(DVec3::ZERO, |a, p| a + *p) / 4.0;
    state.spec.pulls.push((middle, DVec3::new(30.0, 0.0, -20.0)));
    assert!(state.refresh(|| 0.0) && state.depth_note().is_none());
    state.spec.pulls[0].1.z = -40.0;
    assert!(state.refresh(|| 0.0));
    let note = state.depth_note().expect("dug 40 with a Max depth of 24, and nothing said");
    assert!(note.contains("40") && note.contains("24"), "{note}");
    let told: serde_json::Value = serde_json::from_str(&crate::mcp::apply(&mut state, "get_workspace", &serde_json::json!({}), || 0.0).unwrap()).unwrap();
    assert_eq!(told["forms"][0]["depth_held_because"].as_str(), Some(note.as_str()));
    state.spec.grass.depth = 40;
    assert!(state.refresh(|| 0.0) && state.depth_note().is_none());
}

/// A new lawn is wide enough for a usual hill in its middle under the
/// slope at its edge, and for a waterfall from Randomize: the user
/// chose a wider new lawn once its edge sloped (2026-11-18), where the
/// strip 40 across it was held no hill over 10 high at one in two.
#[test]
fn a_new_lawn_holds_a_usual_hill_in_its_middle_and_a_waterfall() {
    use brickloft_core::grass::USUAL_SLOPE;
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    let (lo, hi) = state.bounds.unwrap();
    // (Its dots 238 by 158 apart, a tenth past the 216 by 144 it is to be
    // (the user, 2026-11-20; half as large again each way since
    // 2026-11-22, `LAWN_START`). Rounded, as a new lawn starts since
    // 2026-11-19, the edge comes in from them, most at the corners, see
    // `brickloft_core::spec::rounded`: about 216 by 144. Made square after it was laid out, it is
    // 238 by 158, its dots, from its outline to its outline, which runs through the
    // middles of cells: one cell more each way of bricks.)
    assert!((210..=224).contains(&(hi[0] - lo[0])) && (138..=150).contains(&(hi[1] - lo[1])) && state.spec.grass.edge && state.spec.grass.slope == USUAL_SLOPE, "a new lawn from {lo:?} to {hi:?}");
    let mut square = State::new();
    square.form = Menu::Landscape;
    square.preset();
    square.spec.grass.curvy = 0;
    assert!(square.refresh(|| 0.0) && square.problem.is_none());
    let (lo, hi) = square.bounds.unwrap();
    assert_eq!((hi[0] - lo[0], hi[1] - lo[1]), (239, 159), "a new lawn made square from {lo:?} to {hi:?}");
    // a hill 20 high and 24 in range brushed in its middle is the hill the touch makes, every cell of it, with the slope at the edge on
    let middle = state.spec.points.iter().fold(DVec3::ZERO, |a, p| a + *p) / state.spec.points.len() as f64;
    // (smooth, to be compared with the touch's own height: a new lawn starts rough, see `brickloft_core::grass::roughened`)
    let mut hill = Spec { pulls: vec![(middle, DVec3::new(24.0, 0.0, 20.0))], ..state.full_spec() };
    assert_eq!(hill.grass.rough, brickloft_core::grass::USUAL_ROUGH);
    hill.grass.rough = 0;
    let ground = brickloft_core::spec::lawn_ground(&hill).unwrap();
    let (lo, hi) = ground.cells();
    let mut cells = 0;
    for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))) {
        let raw = brickloft_core::spec::grass_ground(&hill, DVec3::new(x as f64 + 0.5, y as f64 + 0.5, middle.z));
        if raw >= 0.5 {
            cells += 1;
            // (to a hundredth: rounded, the lawn's sides are 4 nearer its middle, and the bank's ease into level ground, see `brickloft_core::grass::edged`, takes under a thousandth off the hill's top; the bricks go by whole cells)
            assert!((ground.at(x, y).unwrap().height - raw).abs() < 0.01, "the hill at {x}, {y}: {} where the touch makes {raw}", ground.at(x, y).unwrap().height);
        }
    }
    assert!(cells > 1000 && (ground.at(middle.x.floor() as i32, middle.y.floor() as i32).unwrap().height - 20.0).abs() < 0.01);
    // the strip a new lawn was, 100 by 40, flattens that hill to 10 and a little under
    // (open, as the strip was, with no Curviness, which only an area's edge has; built from the spec, the strip's reach is honoured as a save from before opens it, see `brickloft_core::spec::landscape_area`)
    let strip = Spec { radius: 20.0, closed: false, protrude: false, points: vec![middle - DVec3::X * 30.0, middle, middle + DVec3::X * 30.0], grass: brickloft_core::grass::Grass { curvy: 0, ..hill.grass }, ..hill.clone() };
    let top = brickloft_core::spec::lawn_ground(&strip).unwrap().at(middle.x.floor() as i32, middle.y.floor() as i32).unwrap().height;
    assert!(top <= 10.0, "the old strip held the hill at {top}");
    // and Randomize has room for its waterfall on it
    for seed in 1..=3 {
        let mut lawn = State::new();
        lawn.form = Menu::Landscape;
        lawn.preset();
        lawn.refresh(|| 0.0);
        assert!(lawn.randomize_lawn(seed, 0).unwrap().fall.is_some(), "seed {seed}: no waterfall on a new lawn");
    }
}

#[test]
fn the_landscapes_leaves_tick_is_every_plant_it_sets() {
    // (the user, 2026-11-19: one tick on the landscape for every plant it places, on to begin with)
    let mut state = a_lawn();
    assert!(state.spec.grass.soft);
    state.randomize_lawn(3, 60).unwrap();
    assert!(state.others.len() >= 8 && state.others.iter().all(|o| o.spec.tube), "a plant with solid leaves");
    // a plant the user changes is the user's, and keeps its own tick
    state.others[0].spec.tree.fullness += 1;
    state.spec.grass.soft = false;
    let changed = state.soften_plants();
    assert_eq!(changed, state.others.len() - 1);
    assert!(state.others[0].spec.tube && state.others[1..].iter().all(|o| !o.spec.tube));
    // and the rest are still Randomize's: the next press takes them away and sets solid ones in their place
    let lawn = state.place;
    assert!(state.others[1..].iter().all(|o| State::is_made(&o.spec, &o.paint, o.place, lawn)));
    let kept = state.others[0].spec.clone();
    state.randomize_lawn(4, 60).unwrap();
    assert!(state.others.iter().any(|o| o.spec == kept) && state.others.iter().filter(|o| o.spec != kept).all(|o| !o.spec.tube && State::is_made(&o.spec, &o.paint, o.place, lawn)));
}

#[test]
fn randomize_makes_a_lawn_a_landscape_in_one_step_with_plants_built_behind_the_window() {
    use brickloft_core::tree::Kind;
    let mut state = a_lawn();
    // (Max depth 16, which holds a new lawn's Pond depth of 16 to 11: deeper, the landscape's edge comes down to a deeper bed and its bank grows out further, which moves the plants this was written for; see `brickloft_core::grass::Grass::pond_depth`)
    state.spec.grass.depth = 16;
    state.record();
    let (flat, before) = (state.built.bricks.len(), state.forms());
    // (pressed as the panel presses it: composed behind the window, and made the landscape once it is done, see `randomize`; what the
    // press costs the window is the processor time of the press and of every frame that asks whether it is done, held to a frame below)
    let press = |state: &mut State| {
        use brickloft_core::par::meter::processor_time;
        let (begun, mut took) = processor_time(|| state.begin_randomize(3, 60, true));
        begun.expect("Randomize could not begin");
        for _ in 0..12000 {
            let (done, put) = processor_time(|| state.poll_randomize());
            took += put;
            if done {
                return took;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the Randomize was never composed");
    };
    let took = press(&mut state);
    let made = state.randomize_done.take().unwrap().unwrap();
    // the lawn: sculpted, with raised ponds and cliffs, built here and now, and a fall in it
    assert!(made.fall.is_some_and(|tall| tall >= 6) && made.ponds >= 2 && state.spec.pulls.len() == made.touches && state.spec.grass.raised && state.spec.grass.cliffs >= 2);
    assert!(state.built.bricks.len() != flat && state.built.shades.contains(&brickloft_core::grass::FOAM));
    // the plants: forms of their own on the lawn's grid, joined into it, with no bricks yet: nothing of theirs was built in the press
    assert!(made.plants.len() >= 8 && state.others.len() == made.plants.len() && state.owed() == made.plants.len(), "{} plants, {} forms, {} waiting", made.plants.len(), state.others.len(), state.owed());
    assert!(state.others.iter().all(|o| o.spec.form == Form::Tree && o.spec.blend == Some(0.0) && o.spec.on_grid == state.spec.on_grid && o.built.bricks.is_empty()));
    // of several kinds and sizes, each with its own seed, in colours of its kind's own
    let kinds: std::collections::HashSet<u8> = state.others.iter().map(|o| o.spec.tree.kind as u8).collect();
    let sizes: std::collections::HashSet<i64> = state.others.iter().map(|o| o.spec.rise.unwrap() as i64).collect();
    let seeds: std::collections::HashSet<u64> = state.others.iter().map(|o| o.spec.tree.seed).collect();
    assert!(kinds.len() >= 4 && sizes.len() >= 5 && seeds.len() == state.others.len());
    for other in &state.others {
        let name = brickloft_core::tree::KINDS[other.spec.tree.kind as usize].1;
        assert!(crate::paint::palettes(name).iter().any(|set| other.paint.colours == *set), "a {name} in colours that are no set of its kind's");
    }
    // built behind the window, one after another, each standing in the lawn's soil where the ground is
    wait_for_plants(&mut state);
    // The press holds the window for little: the lawn is composed and
    // built and its plants found on a thread of its own, and the window's
    // thread only puts them in place. That a press builds no plant is held
    // above, by what it leaves (every plant owed, none with a brick), which
    // no load can change.
    //
    // What it costs the window is held to one frame at 60 a second, the
    // user's requirement that Randomize not freeze the window. It is
    // measured as `par::meter` measures a build: the processor time of the
    // window's thread and of every thread it shares work out to and waits
    // for, counted in the time-stamp counter's units on Windows. Run alone
    // the press is 0.2 to 0.4 ms, all of it on the window's thread. The
    // measure leaves out two things a busy machine changes. One is the
    // wait for a core, which the clock counts: the press on the clock
    // against its plants on the clock failed under the other tests' load
    // (2026-11-18 to -21). The other is which thread does work shared out:
    // the window's thread counted alone (its own cycles, as this test was
    // until 2026-11-22) does all of it when the threads it shares with are
    // kept waiting, and a sixteenth when they are not. Counted in the
    // 15.6 ms ticks of `GetThreadTimes`, a press of a few milliseconds
    // read as 62.5 ms. A bound against a press made here and now (half of
    // one, before) is no stricter than a frame: that press is a whole
    // build of the lawn, 100 ms.
    //
    // In the full suite a press read 18 to 87 ms, nearly all of it in the
    // frame that put the landscape in place: that frame asked the store of
    // kept lawns how far the lawn reached, and the editor's other tests,
    // building lawns beside it, had pushed the lawn out of the store, so
    // the window laid it out again, sharing it out over every core
    // (meter52). The reach is now asked where the lawn is built
    // (`build::reach_of`), and the second check below makes the store
    // miss every time: four other lawns built between the composing and
    // the putting in place push the composed lawn out of it.
    let frame = std::time::Duration::from_micros(16_667);
    assert!(took < frame, "the press took {took:?} of the processor, more than a frame ({frame:?})");
    {
        use brickloft_core::par::meter::processor_time;
        let mut here = a_lawn();
        here.record();
        let composed = super::super::randomize::compose(here.spec.clone(), here.full_spec(), (here.paint.clone(), here.place), 3, 60, here.most_cells, here.most_plant_bricks.0, true).unwrap();
        for seed in 1..=4 {
            let mut other = a_lawn();
            other.spec.grass.seed = 1000 + seed;
            other.refresh(|| 0.0);
        }
        let (made, put) = processor_time(|| here.finish_randomize(3, composed));
        // (printed, to be read with --nocapture)
        eprintln!("Randomize's press took {took:?} of the processor, and its landscape put in place with nothing kept of its lawn {put:?}");
        assert!(made.is_ok() && here.reach.is_some(), "the composed landscape was not put in place");
        assert!(put < frame, "with nothing of its lawn kept, the landscape took {put:?} of the processor to put in place, more than a frame ({frame:?})");
    }
    // (a troop of fungi is a few dozen bricks, any other plant more)
    // (and so is a small flower, a few bricks a head: a daisy of one head, its stem and leaves is 26, and Randomize gives a daisy one to thirteen, see `land::planting`'s `own`;
    // a flower under 20 cells tall, or a sunflower under 32, is built small, see `tree::small::is_small`)
    let fungus = |o: &Item| o.spec.tree.kind.plant().category == brickloft_core::tree::Category::Fungi;
    let small = |o: &Item| o.spec.tree.kind.plant().category == brickloft_core::tree::Category::Flower && o.spec.rise.unwrap() < if o.spec.tree.kind == brickloft_core::tree::Kind::Sunflower { 32.0 } else { 20.0 };
    assert!(state.others.iter().all(|o| !o.owed && o.built.bricks.len() > if fungus(o) { 0 } else if small(o) { 12 * o.spec.tree.count.max(1) as usize } else { 50 } && o.bounds.is_some()), "{:?}", state.others.iter().map(|o| (o.spec.tree.kind, o.spec.tree.count, o.built.bricks.len())).collect::<Vec<_>>());
    let ground = brickloft_core::spec::lawn_ground(&Spec { grid: LEVEL, grid_at: [0.0; 3], on_grid: 0, blend: None, ..state.full_spec() }).unwrap();
    for other in &state.others {
        let (x, y, z) = ((other.place[0] - state.place[0]) / 2, (other.place[1] - state.place[1]) / 2, (other.place[2] - state.place[2]) / 2);
        // (but a bracket fungus, which is up a tree's trunk: see `land::planting`)
        if other.spec.tree.kind == brickloft_core::tree::Kind::Bracket {
            continue;
        }
        let place = ground.at(x, y).unwrap();
        assert!(place.covered && place.water.is_none() && place.cliff == 0 && z == place.top - 1, "a plant at {x}, {y}, {z} on {place:?}");
    }
    // drawn as one build with the lawn: the grass gives way under each plant, and no two bricks share a cell
    state.refresh(|| 0.0);
    let painted = state.painted();
    let mut cells = std::collections::HashSet::new();
    for (brick, _, _, place) in &painted {
        for z in 0..brick.ext[2] { for y in 0..brick.ext[1] { for x in 0..brick.ext[0] {
            assert!(cells.insert([2 * (brick.min[0] + x) + place[0], 2 * (brick.min[1] + y) + place[1], 2 * (brick.min[2] + z) + place[2]]), "two bricks in one cell at {:?}", brick.min);
        } } }
    }
    // one step: Ctrl + Z puts back the flat lawn with no plants, and Ctrl + Y the landscape, with the bricks its plants had
    state.record();
    assert!(state.undo() && state.forms() == before && state.others.is_empty());
    // (a fungus and a small flower as above: a bracket on a trunk is a few dozen bricks, as it was when it was built behind the window)
    assert!(state.redo() && state.others.len() == made.plants.len() && state.owed() == 0 && state.others.iter().all(|o| o.built.bricks.len() > if fungus(o) { 0 } else if small(o) { 12 * o.spec.tree.count.max(1) as usize } else { 50 }), "made again, {} plants are waiting to be built over", state.owed());
    // The same seed is the same landscape, though the view has turned since: the fall faces the way it did for the first press
    let facing = state.spec.grass.facing;
    assert!(facing >= 0 && facing % 5 == 0, "a fall facing {facing}");
    state.camera_at.1 = [-state.camera_at.1[1], state.camera_at.1[0], state.camera_at.1[2]];
    // and the plants of the last are replaced: but for one the user moved, one the user changed, and one added by hand.
    let again = state.randomize_lawn(3, 60).unwrap();
    assert_eq!(state.spec.grass.facing, facing);
    assert_eq!((again.plants.clone(), again.replaced, state.others.len()), (made.plants.clone(), made.plants.len(), made.plants.len()));
    // (and none of them is built over: each is given the bricks its like had)
    state.record();
    state.others[0].place[0] += 4;
    state.others[1].spec.rise = Some(state.others[1].spec.rise.unwrap() + 6.0);
    let (moved, changed) = (state.others[0].place, state.others[1].spec.clone());
    let by_hand = Spec { points: vec![cell(0.0, 0.0, 0.0)], radius: 8.0, rise: Some(30.0), tree: brickloft_core::tree::Tree::of(Kind::Boxwood), ..state.others[2].spec.clone() };
    state.others.push(Item { spec: Spec { weights: Vec::new(), ..by_hand.clone() }, paint: Paint::default(), place: [state.place[0] + 300, state.place[1], state.place[2]], built: Default::default(), bounds: None, picked: false, owed: true });
    let next = state.randomize_lawn(4, 60).unwrap();
    assert_eq!(next.replaced, made.plants.len() - 2);
    assert!(state.others.iter().any(|o| o.place == moved) && state.others.iter().any(|o| o.spec == changed) && state.others.iter().any(|o| o.spec.weights.is_empty() && o.spec.tree.kind == Kind::Boxwood));
    assert_eq!(state.others.len(), next.plants.len() + 3);
    // through a save: the marks are part of the forms, so a landscape opened again is still known for what Randomize made
    let saved = crate::store::describe(&state.forms());
    let mut opened = State::new();
    opened.open(crate::store::forms_in(&saved).unwrap());
    assert!(opened.is_grass() && opened.owed() >= next.plants.len(), "the plants of a landscape opened from a save are built behind the window");
    // (and it knows how it was made: its foliage, which landscape, and the way its fall faces, saved with it)
    assert_eq!((opened.spec.grass.foliage, opened.spec.grass.landscape, opened.spec.grass.facing), (60, 4, facing));
    opened.build_owed_now();
    // (no plants: every group's density at 0, the trees' given with the press)
    (opened.spec.grass.bushes, opened.spec.grass.flowers, opened.spec.grass.fungi) = (0, 0, 0);
    let last = opened.randomize_lawn(5, 0).unwrap();
    assert_eq!((last.replaced, last.plants.len(), opened.others.len()), (next.plants.len(), 0, 3));
    // not for a form that is no lawn, nor a lawn turned on its side
    opened.activate(0);
    assert!(opened.randomize_lawn(1, 50).is_err());
    let mut turned = a_lawn();
    turned.turn(0, false);
    assert!(turned.randomize_lawn(1, 50).is_err());
}

/// The view colours the form being edited a tile at a time, and only
/// the tiles whose bricks as built changed (`tiles::Parts`, with
/// `own_painter`). What it has after each change is what colouring the
/// whole form gives: on a lawn of a pattern, touched again and again,
/// and on a sphere in a blend, which is cut where its colour changes
/// and whose box changes with its radius.
#[test]
fn colouring_a_tile_at_a_time_is_colouring_the_whole() {
    type Coloured = (CellBrick, Option<crate::paint::Rgba>);
    let sorted = |mut bricks: Vec<Coloured>| {
        bricks.sort_by_key(|(b, colour)| (b.min, b.ext, b.mask, b.special, *colour));
        bricks
    };
    // each change, then what the tiles have and how many of them were coloured again
    let check = |state: &mut State, changes: &[&dyn Fn(&mut State)]| {
        let (mut parts, mut by, mut coloured) = (crate::tiles::Parts::default(), None::<Painter>, std::collections::BTreeMap::new());
        let mut again = Vec::new();
        for change in changes {
            change(state);
            state.refresh(|| 0.0);
            let painter = state.own_painter().expect("a form drawn apart is coloured a tile at a time");
            let changed = parts.take(&state.built.bricks, &state.built.shades, by.as_ref() != Some(&painter));
            for key in &changed.gone {
                coloured.remove(key);
            }
            for key in &changed.now {
                let mut tile: Vec<Coloured> = Vec::new();
                for (b, shade) in parts.of(key) {
                    painter.paint(b, *shade, |piece, colour| tile.push((piece, colour)));
                }
                coloured.insert(*key, tile);
            }
            by = Some(painter);
            let whole: Vec<Coloured> = state.painted().into_iter().filter(|b| b.2 == 0).map(|b| (b.0, b.1)).collect();
            assert!(sorted(coloured.values().flatten().copied().collect()) == sorted(whole), "after change {} of {}", again.len() + 1, changes.len());
            again.push((changed.now.len(), coloured.len()));
        }
        again
    };
    let mut lawn = State::new();
    lawn.form = Menu::Landscape;
    lawn.preset();
    lawn.spec.radius = 120.0;
    // (a tuft at every place, so that the lawn is many tiles of bricks: see `a_lawn`)
    lawn.spec.grass.coverage = 100;
    // (twice as long as the lawn of blades this was written on: plates join into a fifth as many bricks as blades did, and that lawn was 92,000 bricks, under six tiles' worth)
    lawn.spec.points = vec![DVec3::new(-199.5, 0.5, 0.5), DVec3::new(0.5, 0.5, 0.5), DVec3::new(200.5, 0.5, 0.5)];
    // (a pond dug from the start, so that the touch dug below the water later is no deeper than it: a pond as deep as Pond depth takes the whole edge down with it, 22 cells, and every tile with it)
    lawn.spec.pulls.push((DVec3::new(150.5, 50.5, 0.5), DVec3::new(20.0, 0.0, -8.0)));
    let touch = |at: [f64; 2], amount: f64| move |state: &mut State| state.spec.pulls.push((DVec3::new(at[0], at[1], 0.5), DVec3::new(20.0, 0.0, amount)));
    let again = check(&mut lawn, &[&|_| {}, &touch([-150.5, 40.5], 7.0), &touch([90.5, -60.5], -5.0), &|state: &mut State| state.paint.colours[0] = [9, 9, 9, 255], &touch([-60.5, -30.5], 6.0)]);
    assert!(lawn.paint.mode == crate::paint::Mode::Pattern && lawn.built.bricks.len() > 6 * crate::tiles::EACH, "{} bricks", lawn.built.bricks.len());
    // (a touch colours the few tiles it reaches; a change of paint colours them all)
    assert!(again[1].0 <= 4 && again[2].0 <= 4 && again[3].0 == again[3].1 && again[4].0 <= 4, "tiles coloured again, of all: {again:?}");
    let mut ball = State::new();
    ball.form = Menu::Sphere;
    ball.preset();
    ball.paint = Paint { mode: crate::paint::Mode::Blend, colours: vec![[200, 30, 30, 255], [20, 40, 220, 255]], axis: 2, width: 3 };
    check(&mut ball, &[&|state: &mut State| state.spec.radius = 30.0, &|state: &mut State| state.spec.radius = 34.0, &|state: &mut State| state.paint.mode = crate::paint::Mode::Stripes]);
}

/// A frame with nothing new asks nothing of a lawn too large to be
/// kept whole (`brickloft_core::grass::kept`). How far it grew and how
/// deep it is dug (`note_reach`) were asked of the lawn at every such
/// frame, and a lawn that large was laid out again to answer: 100 to
/// 130 ms a frame for one 1000 cells by 800, measured in step 0
/// (docs/performance.md), where it should be nothing.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn a_frame_with_nothing_new_lays_no_large_lawn_out_again() {
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    // (a lawn of this size as the panel starts one is some 1.5 million bricks, over what is kept whole; with a tuft at every place, as these were written on blades)
    state.spec.grass.coverage = 100;
    let (w, h) = (1400.0, 1100.0);
    state.spec.points = vec![DVec3::new(-w / 2.0 + 0.5, -h / 2.0 + 0.5, 0.5), DVec3::new(w / 2.0 + 0.5, -h / 2.0 + 0.5, 0.5), DVec3::new(w / 2.0 + 0.5, h / 2.0 + 0.5, 0.5), DVec3::new(-w / 2.0 + 0.5, h / 2.0 + 0.5, 0.5)];
    state.refresh(|| 0.0);
    assert!(state.built.bricks.len() > 1_000_000 && state.reach.is_some(), "{} bricks", state.built.bricks.len());
    let at = std::time::Instant::now();
    for _ in 0..5 {
        assert!(!state.refresh_behind(|| 0.0));
    }
    // (laid out again, each is a lawn's build, a tenth of a second and more)
    assert!(at.elapsed() < std::time::Duration::from_millis(50), "five frames with nothing new took {:?}", at.elapsed());
}

/// A Randomize composed behind the window (`State::begin_randomize`, the
/// panel's press and MCP's) is the landscape a Randomize here and now
/// makes (`State::randomize_lawn`): the same lawn, the same bricks as
/// built, the same plants where they stand, and one Ctrl + Z takes it back.
/// The window draws the old lawn meanwhile, and a second is refused while
/// it is composed (waves40).
#[test]
fn randomize_behind_the_window_is_what_randomize_here_makes() {
    let (mut here, mut behind) = (a_lawn(), a_lawn());
    here.record();
    behind.record();
    let (before, flat) = (behind.forms(), behind.built.clone());
    let made = here.randomize_lawn(3, 60).unwrap();
    behind.begin_randomize(3, 60, true).unwrap();
    assert!(behind.composing() && Arc::ptr_eq(&behind.built, &flat) && behind.forms() == before, "the lawn is as it was while it is composed");
    assert_eq!(behind.jobs().iter().map(|j| (j.name.as_str(), j.cancel)).collect::<Vec<_>>(), vec![("Composing the landscape", Some(crate::jobs::Cancel::Plants))]);
    assert!(behind.begin_randomize(4, 60, true).is_err(), "a second Randomize while one is composed");
    wait_for_randomize(&mut behind);
    assert_eq!(behind.randomize_done.take().unwrap().unwrap(), made);
    assert!(!behind.composing());
    assert_eq!(behind.spec, here.spec);
    assert_eq!((&behind.built.bricks, &behind.built.shades, &behind.built_from, behind.bounds), (&here.built.bricks, &here.built.shades, &here.built_from, here.bounds));
    let plants = |state: &State| state.others.iter().map(|o| (o.spec.clone(), o.paint.clone(), o.place, o.owed)).collect::<Vec<_>>();
    assert_eq!(plants(&behind), plants(&here));
    // (built as the landscape is, foliage and number and all: the next frame builds nothing again)
    assert!(!behind.refresh_behind(|| 0.0) && !here.refresh_behind(|| 0.0));
    behind.record();
    assert!(behind.undo() && behind.forms() == before && behind.others.is_empty());
}

/// A landscape's lawn is coloured and sorted into tiles on the thread that
/// composed it, as the window draws it apart while its plants' join is put
/// together (`State::stand_in`), and the view takes that drawing: what the
/// window's thread would have made, some 80 ms of the frame the landscape
/// came in on the lawn 1000 by 800 (finish42).
#[test]
fn a_randomized_lawn_is_drawn_on_the_thread_that_composed_it() {
    let mut state = a_lawn();
    state.record();
    state.begin_randomize(3, 60, true).unwrap();
    wait_for_randomize(&mut state);
    assert!(state.randomize_done.take().unwrap().is_ok() && !state.others.is_empty());
    let part = state.apart.get(&(Arc::as_ptr(&state.built) as usize)).map(|(_, part)| part.clone()).expect("the lawn drawn on its thread");
    let drawing = part.drawing.clone().unwrap();
    state.patience_ms = 0.0;
    let (painted, drawings) = state.painted_of(&|form| form == 0);
    // (unless its plants' join has come already, which draws it on its own thread)
    if state.joins.borrow().as_ref().unwrap().2 {
        assert!(painted.is_empty(), "coloured on the window's thread");
        assert!(Arc::ptr_eq(drawings[0].as_ref().unwrap(), &drawing));
    }
    super::joins::drawn_as_the_window_draws(&state, 0, &drawing);
}

/// A lawn changed while Randomize composes it keeps the change, and is
/// not made the landscape composed from what it was; a Randomize stopped
/// while it is composed leaves the lawn as it was (waves40).
#[test]
fn a_lawn_changed_while_randomize_composes_it_keeps_the_change() {
    let mut state = a_lawn();
    state.record();
    state.begin_randomize(3, 60, true).unwrap();
    state.spec.grass.seed += 1;
    let changed = state.forms();
    wait_for_randomize(&mut state);
    let said = state.randomize_done.take().unwrap().unwrap_err();
    assert!(said.contains("changed while Randomize composed it"), "{said}");
    assert!(state.forms() == changed && state.others.is_empty() && state.spec.pulls.is_empty());
    // stopped
    let before = state.forms();
    state.begin_randomize(3, 60, true).unwrap();
    assert!(state.cancel(crate::jobs::Cancel::Plants).unwrap().contains("Stopped the Randomize"));
    assert!(!state.composing() && state.jobs().is_empty() && state.randomize_done.take().unwrap().is_err());
    assert!(!state.poll_randomize() && state.forms() == before && state.others.is_empty());
}

/// The user, 2026-11-23: "When pressing 'cancel' for the landscape
/// randomization, can you make it just stop and not try to revert anything
/// (true cancel)". Cancelled part way through its plants, a Randomize keeps
/// its ground and the plants built so far, no more arrive, and one Ctrl + Z
/// still takes the whole of it back. (Cancel took the Randomize back until
/// then, and this test asked that it did.)
#[test]
fn cancelling_a_randomize_while_its_plants_are_built_stops_them_and_keeps_what_is_built() {
    use crate::jobs::Cancel;
    let mut state = a_lawn();
    state.record();
    let before = state.forms();
    let made = state.randomize_lawn(3, 60).unwrap();
    state.build_owed();
    state.record();
    let jobs = state.jobs();
    assert_eq!(jobs.len(), 1);
    assert_eq!((jobs[0].name.clone(), jobs[0].cancel), (format!("Building the plants (1 of {})", made.plants.len()), Some(Cancel::Plants)));
    // (part way: the first plant to be built given its bricks, as a wave gives them, and the rest still being built. Taken as it comes and
    // not by waiting for a wave: a wave is held until `WAVE_MS` after the first or until the last plant, and once this lawn's plants came
    // to be built in under that, they all came in one wave, and nothing was ever part way (terrain95).)
    let owed = state.owed.as_mut().expect("no plants being built");
    let (asked, result) = owed.next(std::time::Duration::from_secs(120)).expect("no plant was built in two minutes");
    let asked = asked.clone();
    State::settle_owed(&mut state.others, &mut state.apart, &asked, result);
    assert!(state.owed() > 0 && state.owed() < made.plants.len(), "{} of {} still owed: not part way", state.owed(), made.plants.len());
    let pulls = state.spec.pulls.clone();
    state.cancel(Cancel::Plants).unwrap();
    let kept = state.others.len();
    assert!(kept > 0 && kept < made.plants.len() && state.others.iter().all(|item| !item.owed && !item.built.bricks.is_empty()), "{kept} plants kept of {}", made.plants.len());
    assert!(state.owed() == 0 && state.jobs().is_empty() && state.spec.pulls == pulls && !pulls.is_empty());
    // no more arrive
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        state.build_owed();
    }
    state.record();
    assert_eq!(state.others.len(), kept);
    // and one Ctrl + Z takes the whole Randomize back
    assert!(state.undo());
    assert!(state.forms() == before);
}

/// The user, 2026-11-20: a new Landscape stretched to 8 times its size as
/// a floating island (about 1,170 by 780) was refused by Randomize as
/// "too small to make a landscape of". Its underside was counted by the
/// box it hangs in, 96 million cells; it is counted now by the beds it is
/// laid in (`spec::lawn_room`), and Randomizes under the usual 32 million.
/// A lawn that is over the limit says so, with both numbers and the fix.
#[test]
fn a_wide_island_randomizes_and_one_over_the_most_cells_says_so() {
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    let middle = state.spec.points.iter().sum::<DVec3>() / state.spec.points.len() as f64;
    // (eight times the lawn that started 144 by 96: the start is half as large again each way since 2026-11-22, `LAWN_START`)
    let wide = 8.0 / crate::state::LAWN_START;
    state.spec.points = state.spec.points.iter().map(|p| middle + (*p - middle) * DVec3::new(wide, wide, 1.0)).collect();
    state.spec.grass.island = true;
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    assert_eq!(state.most_cells, brickloft_core::spec::USUAL_MOST_CELLS);
    let made = state.randomize_lawn(1, 0).unwrap();
    assert!(made.touches > 0 && state.problem.is_none(), "{made:?} {:?}", state.problem);
    state.most_cells = 2_000_000;
    let refused = state.randomize_lawn(2, 0).unwrap_err();
    assert!(!refused.contains("too small") && refused.contains("2,000,000") && refused.contains("Most cells in one form") && refused.contains("Make it smaller") && !refused.contains("Brick size"), "{refused}");
    let needs: i64 = refused.split(" would need ").nth(1).and_then(|rest| rest.split(' ').next()).map(|n| n.replace(',', "").parse().unwrap()).unwrap();
    assert!(needs > 2_000_000 && needs < brickloft_core::spec::USUAL_MOST_CELLS, "{refused}");
}

/// A landscape's plants are built many at once behind the window, each on
/// a thread of its own (`state::owed`), and each is the bricks building
/// it alone gives: the same bricks, colours and figures to the last bit,
/// whatever was built beside it. The workspace's plants are compared with
/// each built by itself on every core, and with one built on one thread.
#[test]
fn plants_built_many_at_once_are_each_what_building_it_alone_gives() {
    let mut state = a_lawn();
    state.randomize_lawn(3, 100).unwrap();
    let count = state.owed();
    assert!(count >= 16, "{count} plants: too few to keep every core busy");
    wait_for_plants(&mut state);
    for (k, other) in state.others.iter().enumerate() {
        let spec = fitted(state.most_cells, &other.spec);
        for threads in [brickloft_core::par::Threads::available(), brickloft_core::par::Threads::ONE] {
            let alone = brickloft_core::spec::build_with(&spec, true, threads).unwrap_or_default();
            assert!(other.built.bricks == alone.bricks && other.built.shades == alone.shades, "plant {k} ({:?}) differs from it built alone on {threads:?}", other.spec.tree.kind);
            assert!(other.built.solid.to_bits() == alone.solid.to_bits() && other.built.error.to_bits() == alone.error.to_bits() && other.built.grain == alone.grain, "plant {k}'s figures differ");
            assert_eq!(other.bounds, bounds_of(&alone));
        }
    }
}

/// The user, 2026-11-21: "Changing the Climate should also update all
/// plants colours to follow ... Just trigger randomization on a new
/// Climate." A landscape Randomize planted is planted again for its new
/// climate: the plants Randomize set and nobody changed are replaced by
/// the new climate's, a plant changed by hand stays, the ground is as it
/// was, and one Ctrl + Z takes back the climate and the planting
/// together. A bare lawn only takes the colours.
#[test]
fn a_new_climate_plants_the_landscape_again_on_the_same_ground() {
    use brickloft_core::grass::land::Climate;
    use brickloft_core::tree::Kind;
    let mut state = a_lawn();
    state.record();
    state.randomize_lawn(3, 60).unwrap();
    state.build_owed_now();
    state.record();
    // a plant changed by hand, a bigger one
    state.others[0].spec.radius += 2.0;
    state.record();
    let mine = (state.others[0].spec.clone(), state.others[0].place);
    let (before, pulls) = (state.forms(), state.spec.pulls.clone());
    let ground = brickloft_core::spec::lawn_ground(&fitted(state.most_cells, &state.full_spec())).unwrap();
    state.set_climate(Climate::Desert);
    state.record();
    let desert = [Kind::Saguaro, Kind::Yucca, Kind::Candelabra, Kind::OrganPipe, Kind::PricklyPear, Kind::Agave, Kind::Barrel, Kind::Aloe];
    assert!(state.others.iter().any(|o| (o.spec.clone(), o.place) == mine), "the plant changed by hand was taken away");
    let new: Vec<Kind> = state.others.iter().filter(|o| (o.spec.clone(), o.place) != mine).map(|o| o.spec.tree.kind).collect();
    assert!(new.len() >= 4 && new.iter().all(|k| desert.contains(k)), "not the desert's plants: {new:?}");
    assert!(state.owed() == new.len(), "the new plants are built behind the window");
    // the same ground: no touch of it changed, and every cell as high
    let heights = |g: &brickloft_core::grass::Ground| { let (lo, hi) = g.cells(); (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).map(|(x, y)| g.at(x, y).map(|p| (p.height.to_bits(), p.top, p.water))).collect::<Vec<_>>() };
    let after = brickloft_core::spec::lawn_ground(&fitted(state.most_cells, &state.full_spec())).unwrap();
    assert!(state.spec.pulls == pulls && heights(&after) == heights(&ground), "the ground was composed again");
    // one undo: the climate and the planting both
    assert!(state.undo());
    assert!(state.forms() == before && state.spec.grass.climate == Climate::Temperate);
    // a bare lawn takes the colours alone
    let mut bare = a_lawn();
    bare.set_climate(Climate::Desert);
    assert!(bare.others.is_empty() && bare.owed() == 0);
}

/// The user, 2026-11-21: "There should also be a 'Clear Plants' button
/// for Landscape." It takes away every plant Randomize set on the
/// landscape, one changed by hand among them, keeps a plant added by
/// hand, stops what was being built, and is one step Ctrl + Z takes back.
#[test]
fn clear_plants_takes_away_randomizes_plants_and_keeps_ones_added_by_hand() {
    let mut state = a_lawn();
    state.record();
    let made = state.randomize_lawn(3, 60).unwrap();
    state.build_owed();
    state.record();
    // a plant changed by hand, and one added by hand on the lawn
    state.others[0].spec.radius += 2.0;
    let (spec, paint) = State::plant_form(brickloft_core::tree::Kind::Oak, 40.0, 12.0, 9, 0);
    let place = state.others[1].place;
    state.others.push(Item { spec, paint, place, built: Default::default(), bounds: None, picked: false, owed: true });
    state.record();
    let before = state.forms();
    assert_eq!(state.randomized_plants(), made.plants.len());
    assert_eq!(state.clear_plants(), made.plants.len());
    state.record();
    assert!(state.others.len() == 1 && state.others[0].spec.weights.is_empty() && state.randomized_plants() == 0, "{} forms left", state.others.len());
    assert!(state.jobs().iter().all(|job| !job.name.contains("plants")));
    assert!(state.undo() && state.forms() == before);
    // nothing to clear on a bare lawn
    assert_eq!(a_lawn().randomized_plants(), 0);
}

/// A plant whose mark is the three numbers Randomize wrote before the mark
/// said where the plant stands (before 2026-11-22, a save no release
/// wrote) is not Randomize's: Clear plants, Randomize and the Leaves tick
/// leave it, as they leave one added by hand (docs/plan/extending.md, rule
/// 15: no compatibility path for an unreleased format).
#[test]
fn a_plant_with_an_old_three_number_mark_is_the_users() {
    let mut state = a_lawn();
    let made = state.randomize_lawn(3, 60).unwrap();
    state.build_owed();
    let (lawn, old) = (state.place, state.others[0].place);
    state.others[0].spec.weights.truncate(3);
    let other = &state.others[0];
    assert!(!State::is_made(&other.spec, &other.paint, other.place, lawn) && !State::marked_from(&other.spec, other.place, lawn));
    assert_eq!(state.randomized_plants(), made.plants.len() - 1);
    state.spec.grass.soft = !state.spec.grass.soft;
    assert_eq!(state.soften_plants(), made.plants.len() - 1);
    assert_eq!(state.clear_plants(), made.plants.len() - 1);
    assert!(state.others.len() == 1 && state.others[0].place == old && state.others[0].spec.weights.len() == 3);
}


/// The places, from the lawn's, of the plants Randomize set on the lawn
/// being edited (by the mark alone) whose foot is not in the soil a cell
/// under the top of a covered, dry cell of its ground as its settings lay
/// it now: plants hanging in the air or sunk in the ground. But `mine`.
fn off_the_ground(state: &State, mine: &[[i32; 3]]) -> Vec<[i32; 3]> {
    let ground = brickloft_core::spec::lawn_ground(&fitted(state.most_cells, &state.full_spec())).unwrap();
    let ours = state.others.iter().filter(|o| o.spec.weights.first() == Some(&MADE) && o.spec.tree.kind != brickloft_core::tree::Kind::Bracket && !mine.contains(&o.place));
    ours.map(|o| [0, 1, 2].map(|k| o.place[k] - state.place[k])).filter(|at| !ground.at(at[0] / 2, at[1] / 2).is_some_and(|p| p.covered && p.water.is_none() && at[2] == 2 * (p.top - 1))).collect()
}

/// The user, 2026-11-22: "'Clear Plants' doesn't work if I Randomize ->
/// Switch to 'Floating Island' -> Clear Plants. Some plants are left
/// over. Switching to floating island also leaves some plants hovering in
/// thin air around the land." Turned on, as the panel's tick turns it on
/// and the frame lets it go, the island is planted again on its own
/// ground, in the same step to undo; a plant changed by hand that stood
/// on the slope the island took away stays where it was, out of the
/// lawn's bricks, and Clear plants still takes it, with every other
/// plant Randomize set, and leaves the one added by hand. The same
/// turned off again, and from an island Randomized.
#[test]
fn a_floating_island_turned_on_or_off_plants_again_and_clear_plants_takes_them_all() {
    for island in [true, false] {
        // (the first seed that sets a plant where the change moves the ground:
        // which seed does depends on how Randomize varies its plants, see `land::variety`)
        let (mut state, k) = (1..=24).find_map(|seed| {
            let mut state = a_lawn();
            state.spec.grass.island = !island;
            // (Max depth 16, which holds a new lawn's Pond depth of 16 to 11: deeper, the landscape's edge comes down to a deeper bed and its bank grows out further, which moves the plants this was written for; see `brickloft_core::grass::Grass::pond_depth`)
            state.spec.grass.depth = 16;
            state.refresh(|| 0.0);
            state.record();
            state.randomize_lawn(seed, 60).unwrap();
            state.build_owed_now();
            state.record();
            // (the panel notes the settings once a frame: see `settle_ground`)
            state.settle_ground(true);
            assert!(off_the_ground(&state, &[]).is_empty());
            // a plant Randomize set that the change will leave off the ground, changed by hand; and an oak added by hand
            let turned = brickloft_core::spec::lawn_ground(&fitted(state.most_cells, &Spec { grass: brickloft_core::grass::Grass { island, ..state.spec.grass }, ..state.full_spec() })).unwrap();
            // (turned on, a plant on the slope the island takes away, which is what (b) is about: no ground under it at all. A plant whose ground the
            // island moved within its outline, by a cell where Randomize's river leaves over the edge, stands on the island's own ground and is not it)
            let k = state.others.iter().position(|o| { let at = [0, 1, 2].map(|k| o.place[k] - state.place[k]); !turned.at(at[0] / 2, at[1] / 2).is_some_and(|p| p.covered && (island || at[2] == 2 * (p.top - 1))) })?;
            Some((state, k))
        }).expect("no seed of 24 sets a plant where the change moves the ground");
        state.others[k].spec.radius += 2.0;
        let changed = state.others[k].place;
        let (spec, paint) = State::plant_form(brickloft_core::tree::Kind::Oak, 40.0, 12.0, 9, 0);
        let by_hand = state.others[(k + 1) % state.others.len()].place;
        state.others.push(Item { spec, paint, place: by_hand, built: Default::default(), bounds: None, picked: false, owed: true });
        state.record();
        let (before, made) = (state.forms(), state.randomized_plants());
        // turned, and a frame with the mouse held changes nothing: the change is followed once it is let go of
        state.spec.grass.island = island;
        state.settle_ground(false);
        assert!(state.forms()[1..] == before[1..]);
        state.settle_ground(true);
        state.refresh(|| 0.0);
        // (a) every plant Randomize set and nobody changed stands on the ground, the one changed by hand where it was
        assert!(state.owed() > 0 && off_the_ground(&state, &[changed]).is_empty(), "island {island}: plants off the ground at {:?}", off_the_ground(&state, &[changed]));
        assert!(state.others.iter().any(|o| o.place == changed && o.spec.weights.first() == Some(&MADE)) && state.others.iter().any(|o| o.place == by_hand && o.spec.weights.is_empty()));
        // (and the ground was not composed again)
        assert_eq!(state.spec.pulls, before[0].0.pulls);
        // one step to undo, the change and the planting
        state.record();
        assert!(state.undo() && state.forms() == before && state.spec.grass.island != island);
        assert!(state.redo() && state.spec.grass.island == island);
        state.refresh(|| 0.0);
        // (b) Clear plants takes every plant Randomize set, the changed one off the lawn's bricks among them, and leaves the oak
        if island {
            // (off every brick of the island, which its box may not be: the slope it stood on may be in a bay of the island's curvy outline)
            let at = [0, 1].map(|k| (changed[k] - state.place[k]).div_euclid(2));
            assert!(!state.built.bricks.iter().any(|b| (0..2).all(|k| (b.min[k]..b.min[k] + b.ext[k]).contains(&at[k]))), "the changed plant stands on the island's bricks, and says nothing of them");
        }
        let left = state.randomized_plants();
        assert!(left > 0 && made > 0);
        assert_eq!(state.clear_plants(), left);
        assert!(state.others.len() == 1 && state.others[0].place == by_hand && state.others[0].spec.weights.is_empty() && state.randomized_plants() == 0, "island {island}: {} forms left", state.others.len());
    }
}

/// A setting that moves no ground a plant stands on plants nothing again:
/// an island's Protrusion only hangs its underside lower, and the plants
/// being built go on.
#[test]
fn a_change_that_moves_no_ground_under_the_plants_plants_nothing_again() {
    let mut state = a_lawn();
    state.spec.grass.island = true;
    state.refresh(|| 0.0);
    state.randomize_lawn(3, 60).unwrap();
    state.build_owed_now();
    state.settle_ground(true);
    let before = state.forms();
    state.spec.grass.protrude += 40;
    state.settle_ground(true);
    assert!(state.forms()[1..] == before[1..] && state.owed() == 0);
}

/// The user, 2026-11-22: "There is still no pond/river depth slider".
/// And (the user, 2026-11-22): "Pond depth is updated immediately when
/// the slider is adjusted. It does still determine the depth of
/// ponds/rivers on randomized landscapes." Randomize digs its rivers and
/// ponds as deep as the sliders say and leaves them as they were; moved, deeper than Max depth lets the water stand, a
/// depth is set to what is built and a line says why; and moved, the
/// plants Randomize set stand on the ground as it then is, followed once
/// the slider is let go (`settle_ground`). (Deeper water moves only the
/// beds under it, where no plant stands, and the foot of the edge, and on
/// seeds 1 to 3 left no plant off the ground: `follow_ground` had nothing
/// to do, and this holds that none is left off if it has.)
#[test]
fn river_and_pond_depth_are_kept_by_randomize_held_by_max_depth_and_the_plants_follow() {
    for seed in 1..=3 {
        let mut state = a_lawn();
        (state.spec.grass.river_depth, state.spec.grass.pond_depth) = (13, 19);
        state.refresh(|| 0.0);
        state.record();
        state.randomize_lawn(seed, 60).unwrap();
        state.build_owed_now();
        state.record();
        state.settle_ground(true);
        let g = state.spec.grass;
        assert_eq!([g.river_depth, g.pond_depth], [13, 19], "seed {seed}: Randomize changed the depths");
        // held: 40 asked under a Max depth of 24, the water 3 under the lawn
        let mut grass = state.spec.grass;
        (grass.depth, grass.river_depth, grass.pond_depth) = (24, 40, 40);
        state.change_landscape(grass);
        let room = 24 - state.spec.grass.water - 2;
        assert_eq!([state.spec.grass.river_depth, state.spec.grass.pond_depth], [room, room]);
        assert!(state.water_depth_note().is_some_and(|note| note.contains("40 was asked")), "{:?}", state.water_depth_note());
        // and with room, 40 deep: the plants follow the ground once let go
        let mut grass = state.spec.grass;
        (grass.depth, grass.river_depth, grass.pond_depth) = (80, 40, 40);
        state.change_landscape(grass);
        assert!(state.water_depth_note().is_none());
        state.settle_ground(true);
        state.refresh(|| 0.0);
        assert!(off_the_ground(&state, &[]).is_empty(), "seed {seed}: plants off the ground at {:?}", off_the_ground(&state, &[]));
    }
}

/// A stroke of the brush that leaves a plant Randomize set off the ground
/// plants the landscape again once it is let go of, as a change of a
/// setting does (`settle_ground` follows the touches too): it waited for
/// the next change of a setting (plantfix48). The stroke and the planting
/// are one step to undo.
#[test]
fn a_stroke_of_the_brush_that_moves_ground_under_a_plant_plants_again() {
    let mut state = a_lawn();
    state.refresh(|| 0.0);
    state.record();
    state.randomize_lawn(3, 60).unwrap();
    state.build_owed_now();
    state.record();
    state.settle_ground(true);
    assert!(off_the_ground(&state, &[]).is_empty());
    let before = state.forms();
    // a hill raised under a plant, as the brush's Elevation raises one where it is touched
    let plant = state.others.iter().find(|o| o.spec.weights.first() == Some(&MADE) && o.spec.tree.kind != brickloft_core::tree::Kind::Bracket).unwrap().place;
    let at = [0, 1].map(|k| (plant[k] - state.place[k]).div_euclid(2) as f64);
    let z = state.spec.points.first().unwrap().z;
    state.spec.pulls.push((DVec3::new(at[0], at[1], z), DVec3::new(10.0, 0.0, 6.0)));
    state.refresh(|| 0.0);
    assert!(!off_the_ground(&state, &[]).is_empty(), "the touch moved no plant's ground");
    // held: nothing yet; let go of: planted again on the ground the touch made
    state.settle_ground(false);
    assert!(state.forms()[1..] == before[1..]);
    state.settle_ground(true);
    state.refresh(|| 0.0);
    assert!(state.owed() > 0 && off_the_ground(&state, &[]).is_empty(), "plants off the ground at {:?}", off_the_ground(&state, &[]));
    state.record();
    assert!(state.undo() && state.forms() == before);
}

/// The Foliage Brush (the user, 2026-11-21: paint foliage onto a
/// landscape). With it on, Alt + drag paints: Grass a stroke of touches of
/// tufts at its Intensity (nothing else of the ground changes, see
/// `brickloft_core::grass` tests of strokes of grass), Remove a stroke at
/// none; Tree the Climate's trees as the brush comes within its range of
/// them, on the ground and marked as Randomize's so that they follow it;
/// Remove takes those it reaches away. A stroke is one step to undo.
#[test]
fn the_foliage_brush_paints_tufts_and_plants_where_it_goes_and_clears_them() {
    use crate::state::{Foliage, FoliageKind};
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    state.refresh(|| 0.0);
    state.record();
    let lawn = state.place;
    // (a press over the lawn at x, and the brush dragged on to each of `to`, looking straight down)
    let stroke = |state: &mut State, from: f64, to: &[f64]| {
        let handle = state.add_pull(state.standing() + DVec3::new(from, 0.0, 0.0)).expect("the brush took no hold");
        for x in to {
            state.drag(handle, state.standing() + DVec3::new(*x, 0.0, 80.0), DVec3::new(0.0, 0.0, -1.0), DVec3::new(0.0, 0.0, -1.0));
        }
        state.held_touch = None;
        // (noted once the drag is let go of, as the window notes the workspace each frame no drag is under way)
        state.record();
    };
    state.brush.range = 12.0;
    state.foliage = Foliage { on: true, kind: FoliageKind::Grass, intensity: 80, remove: false };
    let ground = state.spec.pulls.len();
    stroke(&mut state, -30.0, &[-20.0, -10.0, 0.0, 10.0]);
    let tufts: Vec<DVec3> = state.spec.pulls[ground..].iter().map(|(_, by)| *by).collect();
    assert!(tufts.len() >= 5 && tufts.iter().all(|by| *by == DVec3::new(12.0, brickloft_core::spec::TUFTS, 80.0)), "{tufts:?}");
    state.foliage.remove = true;
    let more = state.spec.pulls.len();
    stroke(&mut state, -30.0, &[-20.0]);
    assert!(state.spec.pulls.len() > more && state.spec.pulls[more..].iter().all(|(_, by)| by.y == brickloft_core::spec::TUFTS && by.z == 0.0), "removing grass paints tufts at none");
    // trees, of the climate's, along the stroke
    state.foliage = Foliage { on: true, kind: FoliageKind::Tree, intensity: 100, remove: false };
    let (pulls, before) = (state.spec.pulls.clone(), state.others.len());
    stroke(&mut state, -40.0, &[-20.0, 0.0, 20.0, 40.0]);
    assert_eq!(state.spec.pulls, pulls, "a stroke of plants touches the ground");
    let trees: Vec<&Item> = state.others[before..].iter().collect();
    assert!(!trees.is_empty() && trees.iter().all(|t| t.spec.form == Form::Tree && t.spec.tree.kind.plant().category == brickloft_core::tree::Category::Tree && State::marked_from(&t.spec, t.place, lawn)), "{} trees", trees.len());
    for t in &trees {
        let at = DVec3::new((t.place[0] - lawn[0]) as f64 / 2.0, (t.place[1] - lawn[1]) as f64 / 2.0, 0.0);
        assert!(at.y.abs() <= 12.0 + 1e-9 && (-52.0..=52.0).contains(&at.x), "a tree at {at} off the stroke");
    }
    let with_trees = state.others.len();
    // and taken away where Remove goes, and nowhere else: from the stroke's start to the first tree (larger trees since Tree height, 2026-11-23, and fewer along a short stroke)
    let first = trees.iter().map(|t| (t.place[0] - lawn[0]) as f64 / 2.0).fold(f64::MAX, f64::min);
    state.foliage.remove = true;
    stroke(&mut state, -40.0, &[first]);
    let left = state.others.len();
    assert!(left < with_trees && state.others[before..].iter().all(|t| (t.place[0] - lawn[0]) as f64 / 2.0 > first), "{with_trees} trees, {left} after Remove");
    // each stroke one step to undo: the last first
    assert!(state.undo() && state.others.len() == with_trees, "Remove's stroke is one step");
}

/// A river is bent as a Spline is: its point's dot, at the lawn's level
/// and not down at its bed, chosen shows the river's line as small dots,
/// and dragged over the ground over several frames moves there and the
/// river with it, the rest of the touches as they were; and the whole drag
/// is one step to undo (the user, 2026-11-24: "'select' a river and pull
/// out its meander or 'bend' like you can with the spline already").
#[test]
fn a_rivers_point_is_dragged_over_the_ground_with_its_line_shown_and_undone_in_one_step() {
    use brickloft_core::spec::river_point;
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    state.refresh(|| 0.0);
    state.randomize_lawn(1, 0).unwrap();
    state.refresh(|| 0.0);
    state.record();
    let pulls = state.spec.pulls.clone();
    let i = (0..pulls.len()).filter(|i| river_point(pulls[*i].1) == Some(false)).nth(1).expect("a river of three points");
    let dot = state.dots().into_iter().find(|(h, _)| *h == Handle::Pull(i)).unwrap().1;
    assert_eq!(dot, pulls[i].0, "a river's dot is where its point is, on the lawn's level");
    assert!(state.guide_dots().is_empty(), "a line shown before a river is chosen");
    state.choose_touch(i);
    let line = state.guide_dots();
    assert!(state.touched == Some(i) && line.len() > 10, "{} dots of the river's line", line.len());
    // (dragged from above and in front, five frames of two cells each)
    let from = pulls[i].0;
    for step in 1..=5 {
        let to = from + DVec3::new(0.0, 2.0 * step as f64, 0.0) + state.standing();
        let eye = to + DVec3::new(0.0, -60.0, 200.0);
        state.drag(Handle::Pull(i), eye, (to - eye).normalize(), DVec3::Y);
    }
    let moved = state.spec.pulls[i].0 - from;
    assert!((moved - DVec3::new(0.0, 10.0, 0.0)).length() <= 1.0, "the point moved {moved}");
    assert!(state.spec.pulls.iter().zip(&pulls).enumerate().all(|(j, (now, was))| j == i || now == was), "another touch moved");
    assert!(state.guide_dots() != line, "the river's line did not follow its point");
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    state.record();
    assert!(state.undo());
    assert_eq!(state.spec.pulls, pulls, "one undo did not take the whole drag back");
}
