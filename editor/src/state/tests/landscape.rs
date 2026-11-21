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
                (Climate::Winter, Kind::Pine | Kind::ScotsPine) => &[1],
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

/// A new landscape is about 144 by 96 (the user, 2026-11-20: "slightly
/// wider"). Its rounded edge runs inside the four dots it starts with,
/// so with the dots 144 by 96 apart it was 131 by 87; the dots are
/// spread so that what is built is the size.
#[test]
fn a_new_landscape_is_about_144_by_96() {
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    state.refresh(|| 0.0);
    let (lo, hi) = state.bounds.expect("a lawn with no bricks");
    let size = [hi[0] - lo[0], hi[1] - lo[1]];
    assert!((size[0] - 144).abs() <= 2 && (size[1] - 96).abs() <= 2, "{size:?}");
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
    // (Its dots 158 by 106 apart, a tenth past the 144 by 96 it is to be
    // (the user, 2026-11-20). Rounded, as a new lawn starts since
    // 2026-11-19, the edge comes in from them, most at the corners and
    // 4 at the middles of its sides, see `brickloft_core::spec::rounded`:
    // about 144 by 96. Square, it is 158 by 106 from its outline to its
    // outline, which runs through the middles of cells: one cell more
    // each way of bricks.)
    assert!((140..=148).contains(&(hi[0] - lo[0])) && (92..=100).contains(&(hi[1] - lo[1])) && state.spec.grass.edge && state.spec.grass.slope == USUAL_SLOPE, "a new lawn from {lo:?} to {hi:?}");
    let mut square = State::new();
    square.form = Menu::Landscape;
    square.preset();
    square.spec.grass.curvy = 0;
    assert!(square.refresh(|| 0.0) && square.problem.is_none());
    let (lo, hi) = square.bounds.unwrap();
    assert_eq!((hi[0] - lo[0], hi[1] - lo[1]), (159, 107), "a new lawn made square from {lo:?} to {hi:?}");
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
    state.record();
    let (flat, before) = (state.built.bricks.len(), state.forms());
    let at = std::time::Instant::now();
    let made = state.randomize_lawn(3, 60).unwrap();
    let took = at.elapsed();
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
    let grown = std::time::Instant::now();
    wait_for_plants(&mut state);
    let grown = grown.elapsed();
    // The press is the lawn's own work, and no heavier than the plants
    // it leaves to be built after it. That a press builds no plant is
    // held above, by what it leaves (every plant owed, none with a
    // brick), which no load can change. The time is a check on the
    // press growing slow of itself, and is generous for that reason:
    // four times its plants. It was "less than its plants", and failed
    // under the load of the other tests at 721 ms against 703
    // (2026-11-19), since the press is one thread and the plants
    // several, and other tests take cores from one and not the other
    // alike; before that it was a fixed 1,500 ms, which failed the same
    // way (2026-11-18).
    assert!(took < grown * 4, "the press took {took:?}, and its plants {grown:?} after it");
    // (a troop of fungi is a few dozen bricks, any other plant more)
    let fungus = |o: &Item| o.spec.tree.kind.plant().category == brickloft_core::tree::Category::Fungi;
    assert!(state.others.iter().all(|o| !o.owed && o.built.bricks.len() > if fungus(o) { 0 } else { 50 } && o.bounds.is_some()));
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
    // (a fungus as above: a bracket on a trunk is a few dozen bricks, as it was when it was built behind the window)
    assert!(state.redo() && state.others.len() == made.plants.len() && state.owed() == 0 && state.others.iter().all(|o| o.built.bricks.len() > if fungus(o) { 0 } else { 50 }), "made again, {} plants are waiting to be built over", state.owed());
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

/// Not a test: what a touch of the brush on a large lawn costs, and a tree joined into it.
#[test]
#[ignore]
fn timing_sculpting_a_lawn() {
    use std::time::Instant;
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    state.spec.radius = 60.0;
    state.refresh(|| 0.0);
    println!("lawn: {} bricks, box {:?}", state.built.bricks.len(), state.bounds);
    let mut seed = 7u64;
    let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((seed >> 33) % 1000) as f64 / 1000.0 };
    for n in 0..24 {
        let at = DVec3::new(next() * 100.0 - 50.0, next() * 80.0 - 40.0, 2.0);
        state.spec.pulls.push((at, DVec3::new(10.0 + next() * 15.0, 0.0, next() * 12.0 - 4.0)));
        if n % 6 == 5 {
            state.busy = true;
            let t = Instant::now();
            state.refresh(|| 0.0);
            let dragging = t.elapsed();
            state.busy = false;
            let t = Instant::now();
            let again = state.refresh(|| 0.0);
            println!("{} touches: {} bricks; built while dragging {:?}; built again on letting go ({again}) {:?}", n + 1, state.built.bricks.len(), dragging, t.elapsed());
        }
    }
    let t = Instant::now();
    std::hint::black_box(state.painted().len());
    println!("painted, nothing joined: {:?}", t.elapsed());
    // an oak moved into it
    state.add_cube();
    state.form = Menu::Plant;
    state.preset();
    state.usual_tree(brickloft_core::tree::Kind::Oak);
    state.refresh(|| 0.0);
    let towards = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
    state.stack = false;
    state.move_by([towards[0], towards[1], towards[2] + 4], DVec3::ZERO);
    println!("oak: {} bricks, joined {}", state.built.bricks.len(), state.joined());
    for n in 0..4 {
        let t = Instant::now();
        state.move_by([if n % 2 == 0 { 2 } else { -2 }, 0, 0], DVec3::ZERO);
        let moved = t.elapsed();
        let t = Instant::now();
        let all = state.painted().len();
        println!("oak moved a cell: move {:?}, painted {:?} ({all} bricks)", moved, t.elapsed());
    }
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
    lawn.spec.points = vec![DVec3::new(-99.5, 0.5, 0.5), DVec3::new(0.5, 0.5, 0.5), DVec3::new(100.5, 0.5, 0.5)];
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
    // (a lawn of this size as the panel starts one is some 1.5 million bricks, over what is kept whole)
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

/// Not a test: what a touch of the brush costs from the build to the
/// tiles the graphics card is given, on lawns of three sizes, with the
/// last build kept (`brickloft_core::grass`) and with nothing kept, as
/// every touch was before. Run by name, with `--release -- --ignored --nocapture`.
#[test]
#[ignore]
fn timing_a_touch_on_lawns_of_three_sizes() {
    use std::time::{Duration, Instant};
    for (name, long, wide) in [("180 by 120", 180.0, 120.0), ("300 by 240", 300.0, 240.0), ("600 by 480", 600.0, 480.0)] {
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        let (spread, half): (f64, f64) = (wide / 2.0, long / 2.0 - wide / 2.0);
        state.spec.radius = spread;
        state.spec.points = vec![DVec3::new(0.5 - half, 0.5, 0.5), DVec3::new(0.5, 0.5, 0.5), DVec3::new(0.5 + half, 0.5, 0.5)];
        let mut seed = 7u64;
        let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((seed >> 33) % 1000) as f64 / 1000.0 };
        state.spec.pulls = (0..24).map(|_| (DVec3::new((next() - 0.5) * (long - 20.0), (next() - 0.5) * (wide - 20.0), 2.0), DVec3::new(10.0 + next() * 15.0, 0.0, next() * 12.0 - 4.0))).collect();
        state.refresh(|| 0.0);
        let mut tiles = crate::tiles::Tiles::default();
        let mut take = |state: &State| {
            let at = Instant::now();
            let bricks = state.painted();
            let painted = at.elapsed();
            let at = Instant::now();
            let changed = tiles.take(bricks.iter().filter(|b| b.2 == 0).map(|(b, colour, ..)| (*b, { let [r, g, b, _] = colour.unwrap_or([0; 4]); [r, g, b] }, [false; 3])));
            let given: usize = changed.now.iter().map(|key| tiles.of(key).len()).sum();
            (painted, at.elapsed(), given, bricks.len())
        };
        take(&state);
        for kept in [true, false] {
            let mut least = [Duration::MAX; 3];
            let (mut given, mut all) = (0, 0);
            for n in 0..8 {
                // a touch 20 in range made and taken back, turn about; with nothing kept, on a lawn of another seed each time, which is a lawn never built
                if n % 2 == 0 { state.spec.pulls.push((DVec3::new(long / 4.0, wide / 5.0, 2.0), DVec3::new(20.0, 0.0, 7.0))); } else { state.spec.pulls.pop(); }
                if !kept { state.spec.tree.seed += 1; }
                state.busy = true;
                let at = Instant::now();
                state.refresh(|| 0.0);
                let built = at.elapsed();
                state.busy = false;
                let (painted, taken, gave, of) = take(&state);
                least = [least[0].min(built), least[1].min(painted), least[2].min(taken)];
                // (with another seed every tile is other bricks: what is given then says nothing of a touch)
                (given, all) = (gave, of);
            }
            println!("{name}, {}: build {:?}, bricks with their colours {:?}, finding the tiles that changed {:?}; {given} of {all} bricks to give the card", if kept { "the last build kept" } else { "nothing kept" }, least[0], least[1], least[2]);
        }
    }
}

/// Not a test: what moving and reshaping a form beside a large lawn
/// costs, part by part. Run by name, with `--release -- --ignored --nocapture`.
#[test]
#[ignore]
fn timing_a_cube_on_a_lawn() {
    use std::time::Instant;
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    state.spec.radius = 60.0;
    state.refresh(|| 0.0);
    println!("lawn: {} bricks, box {:?}", state.built.bricks.len(), state.bounds);
    state.add_cube();
    state.refresh(|| 0.0);
    // onto the lawn
    let towards = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
    state.move_by([towards[0], towards[1], 40], DVec3::ZERO);
    println!("cube at {:?}, lawn at {:?}", state.place, state.others[0].place);
    let time = |what: &str, mut run: Box<dyn FnMut() + '_>| {
        let at = Instant::now();
        for _ in 0..20 {
            run();
        }
        println!("{what}: {:.2} ms each", at.elapsed().as_secs_f64() * 1000.0 / 20.0);
    };
    let mut n = 0;
    time("move the cube a unit", Box::new(|| { n += 1; state.move_by([if n % 2 == 0 { 1 } else { -1 }, 0, 0], DVec3::ZERO); }));
    time("painted", Box::new(|| { std::hint::black_box(state.painted().len()); }));
    time("join_where_touching", Box::new(|| state.join_where_touching([0; 3], false)));
    // down among the blades, inside the lawn's box
    state.stack = false;
    state.move_by([0, 0, -30], DVec3::ZERO);
    state.stack = true;
    state.spec.blend = None;
    println!("cube at {:?}", state.place);
    let mut n = 0;
    time("move the cube a unit, among the blades", Box::new(|| { n += 1; state.move_by([if n % 2 == 0 { 1 } else { -1 }, 0, 0], DVec3::ZERO); }));
    time("join_where_touching, among the blades", Box::new(|| state.join_where_touching([0; 3], false)));
    let mut n = 0;
    time("resize the cube and refresh", Box::new(|| { n += 1; state.spec.radius += if n % 2 == 0 { 1.0 } else { -1.0 }; state.refresh(|| 0.0); }));
    time("record a step to undo", Box::new(|| state.record()));
    state.activate(0);
    state.refresh(|| 0.0);
    let mut n = 0;
    time("move the lawn a unit", Box::new(|| { n += 1; state.move_by([if n % 2 == 0 { 1 } else { -1 }, 0, 0], DVec3::ZERO); }));
    time("join_where_touching from the lawn", Box::new(|| state.join_where_touching([0; 3], false)));
}

#[test]
fn cancelling_a_randomize_while_its_plants_are_built_takes_it_back() {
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
    state.cancel(Cancel::Plants).unwrap();
    assert!(state.forms() == before && state.owed() == 0 && state.jobs().is_empty());
    // and Ctrl + Y does not bring it back to be built over
    assert!(!state.redo());
    // A Randomize followed by another change is not taken back: Cancel
    // would take back the later change with it.
    state.randomize_lawn(4, 60).unwrap();
    state.build_owed();
    state.spec.grass.seed += 1;
    assert_eq!(state.jobs()[0].cancel, None);
    assert!(state.cancel(Cancel::Plants).is_err());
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
    state.spec.points = state.spec.points.iter().map(|p| middle + (*p - middle) * DVec3::new(8.0, 8.0, 1.0)).collect();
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

/// Not a test: the plants of a large landscape, the 1000 by 800
/// Mediterranean at 100 (`docs/performance.md`, "Randomize on a large
/// lawn"), built behind the window as the frames would build them: how
/// long until the last arrives, and the longest a frame waited on
/// `build_owed`. With `BRICKLOFT_ALONE=1`, each plant is also built by
/// itself on one thread, for what that sums to and the slowest few.
#[test]
#[ignore]
fn timing_the_plants_of_a_large_landscape() {
    use std::time::Instant;
    let size: f64 = std::env::var("BRICKLOFT_LAWN").ok().and_then(|s| s.parse().ok()).unwrap_or(500.0);
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    let (x, y) = (size, size * 0.8);
    let lawn = Spec { points: vec![cell(-x, -y, 0.0), cell(x, -y, 0.0), cell(x, y, 0.0), cell(-x, y, 0.0)], closed: true, protrude: true, radius: 4.0, ..state.full_spec() };
    state.load_spec(lawn);
    state.refresh(|| 0.0);
    state.set_climate(brickloft_core::grass::land::Climate::Mediterranean);
    // (this computer's ceiling, as the editor finds it: see `memory`)
    state.most_plant_bricks = (std::env::var("BRICKLOFT_CEILING").ok().and_then(|s| s.parse().ok()).unwrap_or(crate::memory::HARD_MOST), "the hard maximum".into());
    let g = &mut state.spec.grass;
    (g.bushes, g.flowers, g.fungi) = (100, 100, 100);
    let t = Instant::now();
    state.randomize_lawn(1, 100).unwrap();
    println!("lawn {}x{}: {} bricks; Randomize {:?}; {} plants", 2.0 * x, 2.0 * y, state.built.bricks.len(), t.elapsed(), state.owed());
    let specs: Vec<Spec> = state.others.iter().map(|o| fitted(state.most_cells, &o.spec)).collect();
    if std::env::var("BRICKLOFT_ALONE").is_ok() {
        let mut each: Vec<(f64, usize, usize)> = Vec::new();
        // (where the time goes, by the stage its bar is in, looked at every tenth of a millisecond from another thread)
        let stages = std::sync::Arc::new(std::sync::Mutex::new(std::collections::BTreeMap::<&'static str, f64>::new()));
        for (k, spec) in specs.iter().enumerate() {
            let progress = brickloft_core::progress::Progress::new();
            let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let watcher = {
                let (progress, done, stages) = (progress.clone(), done.clone(), stages.clone());
                std::thread::spawn(move || {
                    let mut last = Instant::now();
                    while !done.load(std::sync::atomic::Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_micros(100));
                        let now = Instant::now();
                        *stages.lock().unwrap().entry(progress.stage().word()).or_default() += (now - last).as_secs_f64() * 1000.0;
                        last = now;
                    }
                })
            };
            let t = Instant::now();
            let built = brickloft_core::progress::run(&progress, || brickloft_core::spec::build_with(spec, true, brickloft_core::par::Threads::ONE)).unwrap().unwrap_or_default();
            each.push((t.elapsed().as_secs_f64() * 1000.0, built.bricks.len(), k));
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            watcher.join().unwrap();
        }
        println!("by stage (ms): {:?}", stages.lock().unwrap());
        let sum: f64 = each.iter().map(|e| e.0).sum();
        each.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("alone on one thread: {sum:.0} ms in all, {:.0} ms over 16 threads; slowest: {:?}", sum / 16.0, &each[..each.len().min(8)].iter().map(|e| (e.0 as i64, e.1, brickloft_core::tree::KINDS[specs[e.2].tree.kind as usize].1)).collect::<Vec<_>>());
    }
    let (t, mut longest, mut frames) = (Instant::now(), 0.0f64, Vec::new());
    while state.owed() > 0 {
        let frame = Instant::now();
        state.build_owed();
        let took = frame.elapsed().as_secs_f64() * 1000.0;
        (longest, frames) = (longest.max(took), { frames.push(took); frames });
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    frames.sort_by(f64::total_cmp);
    let bricks: usize = state.others.iter().map(|o| o.built.bricks.len()).sum();
    // (a print of every plant's bricks and colours, in the workspace's order: a change to the fitter must leave it as it was)
    let mut h = 0xcbf29ce484222325u64;
    let mut take = |v: i64| h = (h ^ v as u64).wrapping_mul(0x100000001b3);
    for o in &state.others {
        for (b, shade) in o.built.bricks.iter().zip(o.built.shades.iter().chain(std::iter::repeat(&0))) {
            take(b.mask as i64);
            b.min.iter().chain(&b.ext).for_each(|v| take(*v as i64));
            take(*shade as i64);
        }
    }
    println!("built behind the window: {:?} for {bricks} bricks, print {h:016x}; build_owed took at most {longest:.2} ms, the slowest 1% {:.2} ms, over {} calls", t.elapsed(), frames[frames.len() * 99 / 100], frames.len());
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
