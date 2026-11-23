//! Tests of each form's start and settings: plants, hedges, mazes, furniture, textures.

use super::*;

#[test]
fn a_plant_randomize_sets_down_is_the_plant_a_whole_editor_made() {
    // (`plant_form` made a `State` for every plant: a landscape of 48 plants made 48 editors)
    for (kind, _) in brickloft_core::tree::KINDS {
        for season in 0..5 {
            for (height, spread, seed) in [(30.0, 9.0, 1), (61.0, 22.5, 77)] {
                let made = State::plant_form(kind, height, spread, seed, season);
                assert_eq!(made, plant_the_long_way(kind, height, spread, seed, season), "{kind:?} in season {season}");
            }
        }
    }
}

#[test]
fn a_maze_starts_at_its_usual_size_with_dots_for_its_radius_and_wall_height() {
    use brickloft_core::maze::{Maze, USUAL_HEIGHT, USUAL_SIZE};
    let mut state = State::new();
    state.spec.maze.seed = 5;
    state.form = Menu::Maze;
    state.preset();
    assert_eq!((state.spec.radius, state.spec.thick, state.spec.rise), (USUAL_SIZE.0, USUAL_SIZE.1, Some(USUAL_HEIGHT)));
    assert_eq!(state.spec.maze, Maze { seed: 5, ..Maze::default() }, "the seed is not kept, or the rest is not as a maze starts");
    assert_eq!((state.paint.mode, &state.paint.colours), (crate::paint::Mode::Pattern, &crate::paint::maze_palettes("none")[0]));
    assert_eq!(state.full_spec().form, Form::Maze);
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    // a dot at its middle, one over it at the top of the walls and one on the rim, half way up
    let dots = state.handles();
    assert_eq!(dots.iter().map(|d| d.0).collect::<Vec<_>>(), [Handle::Point(0), Handle::Rise, Handle::Radius]);
    let (top, rim) = (dots[1].1, dots[2].1);
    assert_eq!((top.x, top.y, top.z), (0.5, 0.5, USUAL_HEIGHT));
    assert_eq!((rim.x, rim.y, rim.z), (0.5 + USUAL_SIZE.0, 0.5, USUAL_HEIGHT / 2.0));
    let high = |state: &State| state.built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap();
    let far = |state: &State| state.built.bricks.iter().map(|b| b.min[0] + b.ext[0]).max().unwrap();
    // (the outside of the rim wall is half a thickness past the dot, which stands in the middle of a cell; the bricks end on the cell boundary at or within it)
    let outside = |radius: f64| (0.5 + radius + USUAL_SIZE.1 / 2.0).floor() as i32;
    assert_eq!((high(&state), far(&state)), (USUAL_HEIGHT as i32, outside(USUAL_SIZE.0)), "the dots are not where the bricks end");
    // the top dot dragged down ten cells lowers the walls by ten, and the bricks follow
    let eye = DVec3::new(0.5, -400.0, top.z);
    state.drag(Handle::Rise, eye, (top - DVec3::Z * 10.0 - eye).normalize(), DVec3::Y);
    assert_eq!(state.spec.rise, Some(USUAL_HEIGHT - 10.0));
    // with a floor under them the walls are as tall as they were, and the dot is at their top
    state.spec.maze.floor = 2;
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    assert_eq!((high(&state), state.handles()[1].1.z), (USUAL_HEIGHT as i32 - 8, USUAL_HEIGHT - 8.0));
    let top = state.handles()[1].1;
    state.drag(Handle::Rise, DVec3::new(0.5, -400.0, top.z), (top + DVec3::Z * 3.0 - DVec3::new(0.5, -400.0, top.z)).normalize(), DVec3::Y);
    assert_eq!(state.spec.rise, Some(USUAL_HEIGHT - 7.0));
    // the rim dot dragged out thirty cells makes the maze thirty larger: wider corridors, the same rings
    let eye = DVec3::new(rim.x, -400.0, rim.z);
    state.drag(Handle::Radius, eye, (rim + DVec3::X * 30.0 - eye).normalize(), DVec3::Y);
    assert_eq!((state.spec.radius, state.spec.maze.rings), (USUAL_SIZE.0 + 30.0, Maze::default().rings));
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    assert_eq!(far(&state), outside(USUAL_SIZE.0 + 30.0));
    // dragged in until its walls no longer fit, they are built thinner (see `brickloft_core::maze::Layout::new`)
    state.spec.radius = 30.0;
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    // and further, until no wall leaves a corridor, it is not built and says why; the last maze stands
    let bricks = state.built.bricks.len();
    state.spec.radius = 18.0;
    state.refresh(|| 0.0);
    assert!(state.problem.as_deref().is_some_and(|why| why.contains("corridors")), "{:?}", state.problem);
    assert_eq!(state.built.bricks.len(), bricks);
    // no points are added to a maze, and nothing about it is searched for
    assert!(!state.can_pull() && state.tunable(None).is_empty());
}

#[test]
fn a_tree_starts_at_its_usual_size_with_dots_for_its_height_and_spread() {
    use brickloft_core::tree::{Kind, Tree};
    let mut state = State::new();
    state.form = Menu::Plant;
    state.preset();
    let (height, spread) = Tree::usual_size(Kind::Pine);
    assert_eq!((state.spec.rise, state.spec.radius, state.floor_gap), (Some(height), spread, 0.0));
    assert_eq!(state.paint.mode, crate::paint::Mode::Pattern);
    assert_eq!(state.full_spec().form, Form::Tree);
    // small, for the rest: a dot at the foot, one at the top and one at the side
    (state.spec.rise, state.spec.radius) = (Some(30.0), 10.0);
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    let dots = state.handles();
    assert_eq!(dots.iter().map(|d| d.0).collect::<Vec<_>>(), [Handle::Point(0), Handle::Rise, Handle::Radius]);
    let top = dots[1].1;
    assert_eq!((top.x, top.y, top.z), (0.5, 0.5, 30.0), "the top dot is not at the top of the tree");
    // the top dot dragged up six cells makes it six taller, and stops at the least a tree can be
    let eye = DVec3::new(0.5, -200.0, 30.0);
    state.drag(Handle::Rise, eye, (top + DVec3::Z * 6.0 - eye).normalize(), DVec3::Y);
    assert_eq!(state.spec.rise, Some(36.0));
    state.drag(Handle::Rise, eye, (top - DVec3::Z * 29.0 - eye).normalize(), DVec3::Y);
    assert_eq!(state.spec.rise, Some(brickloft_core::tree::LEAST_HEIGHT));
    // the side dot sets its spread
    let side = state.handles()[2].1;
    let eye = DVec3::new(side.x, -200.0, side.z);
    state.drag(Handle::Radius, eye, (side + DVec3::X * 4.0 - eye).normalize(), DVec3::Y);
    assert_eq!(state.spec.radius, 14.0);
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    // no points are added to a tree, and nothing about it is searched for
    assert!(!state.can_pull() && state.tunable(None).is_empty());
    // another kind comes at its own size and in its own colours, and is the same tree when come back to
    state.spec.tree.seed = 9;
    state.usual_tree(Kind::Oak);
    assert_eq!((state.spec.tree, state.spec.rise), (Tree { seed: 9, ..Tree::of(Kind::Oak) }, Some(Tree::usual_size(Kind::Oak).0)));
    assert_eq!(state.paint.colours, crate::paint::palette("oak"));
    // every set of colours has a colour for each of a tree's eight parts, and a name
    for (k, kind) in brickloft_core::tree::KINDS {
        // (grass has six more, for its cliffs and the white water under a fall; a kind that may carry ivy or vines four more, for them)
        let parts = if kind == "grass" { 14 } else if k.plant().climber.is_some() { 12 } else { 8 };
        assert!(crate::paint::palettes(kind).iter().all(|set| set.len() == parts), "{kind}");
        assert_eq!(crate::paint::palettes(kind).len(), crate::paint::tree_palette_names(kind).len(), "{kind}");
    }
}

#[test]
fn a_hedge_is_bent_by_its_dots_and_narrowed_without_changing_its_length() {
    use brickloft_core::tree::Kind;
    let mut state = State::new();
    state.form = Menu::Plant;
    state.preset();
    state.usual_tree(Kind::Hedge);
    // three dots along its line, then its height and its thickness; the thickness dot out to one side of the line
    let dots = state.handles();
    assert_eq!(dots.iter().map(|d| d.0).collect::<Vec<_>>(), [Handle::Point(0), Handle::Point(1), Handle::Point(2), Handle::Rise, Handle::Radius]);
    let (middle, side) = (dots[1].1, dots[4].1);
    assert!((side.y - middle.y).abs() == state.spec.radius && side.x == middle.x, "the thickness dot is at {side}, the middle of the line at {middle}");
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    let long = |state: &State| { let b = state.bounds.unwrap(); ((b.1[0] - b.0[0]) as f64, (b.1[1] - b.0[1]) as f64) };
    let before = long(&state);
    assert!((before.0 - 72.0).abs() < 6.0 && (before.1 - 24.0).abs() < 4.0, "{before:?}");
    // widened, it is wider and no longer: the fault was that it grew longer with every step wider
    let eye = DVec3::new(side.x, side.y, 300.0);
    state.drag(Handle::Radius, eye, (side + DVec3::Y * 28.0 * (side.y - middle.y).signum() - eye).normalize(), -DVec3::Z);
    assert_eq!(state.spec.radius, 40.0);
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    let wide = long(&state);
    assert!((wide.0 - before.0).abs() <= 2.0 * 30.0 && wide.0 < 140.0 && wide.1 > 70.0, "wide it is {wide:?}, from {before:?}");
    // and narrowed again it is as it was
    let side = state.handles()[4].1;
    let eye = DVec3::new(side.x, side.y, 300.0);
    state.drag(Handle::Radius, eye, (side - DVec3::Y * 28.0 * (side.y - middle.y).signum() - eye).normalize(), -DVec3::Z);
    assert_eq!(state.spec.radius, 12.0);
    assert!(state.refresh(|| 0.0));
    assert_eq!(long(&state), before);
    // its middle dot dragged aside bends it: it now reaches where a straight hedge does not
    let eye = DVec3::new(middle.x, middle.y, 300.0);
    state.drag(Handle::Point(1), eye, (middle + DVec3::Y * 30.0 - eye).normalize(), -DVec3::Z);
    assert_eq!(state.spec.points[1].y - state.spec.points[0].y, 30.0);
    assert_eq!(state.spec.points[1].z, state.spec.points[0].z, "the dot left the ground");
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    assert!(long(&state).1 > before.1 + 20.0, "{:?}", long(&state));
    // no point is added to it: only grass takes one
    let on = state.built.path[state.built.path.len() / 4];
    assert!(state.add_pull(on + state.standing()).is_none() && state.spec.pulls.is_empty());
    // a hedge given one point and a stretch, as MCP may give one: it is laid as long as the stretch says, with its ends as dots
    let old = Spec { form: Form::Tree, points: vec![cell(0.0, 0.0, 0.0)], radius: 10.0, rise: Some(30.0), stretch: DVec3::new(6.0, 1.0, 1.0), tree: brickloft_core::tree::Tree::of(Kind::Hedge), ..Spec::default() };
    state.load_spec(old);
    assert_eq!((state.spec.points.len(), state.spec.points[2].x - state.spec.points[0].x, state.spec.stretch), (3, 120.0, DVec3::ONE));
    // a lawn: a point added where it is clicked, and lifted, raises the ground there
    state.form = Menu::Landscape;
    state.preset();
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    let flat = state.bounds.unwrap().1[2];
    // a touch of the brush where it is clicked: as wide as the brush is, at height 0, and raised as far as it is dragged up from the click
    // (a new lawn has cliffs at their middle setting)
    assert_eq!(state.spec.grass.cliffs, 2);
    state.brush = Brush { range: 20.0, action: Action::Elevation, sharp: false };
    let clicked = DVec3::new(10.5, 3.5, 2.0) + state.standing();
    let handle = state.add_pull(clicked).expect("grass could not be touched");
    assert_eq!((state.spec.pulls[0].1, state.touched), (DVec3::new(20.0, 0.0, 0.0), None));
    drag_from_click(&mut state, handle, clicked, 6.0);
    assert_eq!(state.spec.pulls[0].1, DVec3::new(20.0, 0.0, 6.0));
    // (the button let go: taken hold of again, the touch is dragged by its dot)
    state.held_touch = None;
    state.touch_anchor = None;
    // A sharp edge is the brush's, for touches still to be made: ticked, the touch already made is as it was, and the next has it (32 in its middle number, and 48 if it flattens).
    {
        let mut sharp = State::new();
        sharp.form = Menu::Landscape;
        sharp.preset();
        sharp.refresh(|| 0.0);
        sharp.brush = Brush { range: 12.0, action: Action::Elevation, sharp: false };
        // (each raised 9, as a drag up from the click raises it)
        sharp.add_pull(DVec3::new(-10.5, 0.5, 2.0) + sharp.standing()).unwrap();
        sharp.spec.pulls[0].1.z = 9.0;
        sharp.brush.sharp = true;
        sharp.add_pull(DVec3::new(10.5, 0.5, 2.0) + sharp.standing()).unwrap();
        sharp.spec.pulls[1].1.z = 9.0;
        sharp.brush.action = Action::Flatten;
        sharp.add_pull(DVec3::new(10.5, 0.5, 2.0) + sharp.standing()).unwrap();
        assert_eq!(sharp.spec.pulls.iter().map(|touch| (touch.1.x, touch.1.y)).collect::<Vec<_>>(), [(12.0, 0.0), (12.0, SHARP), (12.0, SHARP + FLATTENS)]);
        assert_eq!(sharp.spec.pulls[2].1.z, 9.0, "flattened to the height of the table it was touched on");
        // the sharp one is a table: as high three quarters of the way out as at its middle, where the eased one has fallen most of the way
        sharp.spec.pulls.truncate(2);
        let high = |x: f64| brickloft_core::spec::grass_ground(&sharp.spec, DVec3::new(x, 0.5, 0.5) + sharp.standing() * 0.0);
        assert!(high(10.5 + 9.0) == 9.0 && high(-10.5 + 9.0) < 2.0, "{} and {}", high(19.5), high(-1.5));
    }
    // its dot is on the hilltop, and dragged up it pushes harder: where it is and how wide stay as they were
    let at = state.handles().iter().find(|h| h.0 == handle).unwrap().1;
    assert_eq!(at.z - state.spec.points[0].z, 6.0);
    let eye = DVec3::new(at.x, -300.0, at.z);
    state.drag(handle, eye, (at + DVec3::Z * 8.0 - eye).normalize(), DVec3::Y);
    assert_eq!(state.spec.pulls[0], (DVec3::new(11.0, 4.0, 0.5), DVec3::new(20.0, 0.0, 14.0)));
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    assert!(state.bounds.unwrap().1[2] >= flat + 10, "{} high raised, {flat} flat", state.bounds.unwrap().1[2]);
    // pushed down beside it, a hollow in the hill; and flattened on its flank, a terrace at the height the flank had there
    state.brush = Brush { range: 10.0, action: Action::Elevation, sharp: false };
    let clicked = DVec3::new(16.5, 3.5, 2.0) + state.standing();
    let hollow = state.add_pull(clicked).unwrap();
    drag_from_click(&mut state, hollow, clicked, -4.0);
    state.held_touch = None;
    state.touch_anchor = None;
    assert_eq!(state.spec.pulls[1].1, DVec3::new(10.0, 0.0, -4.0));
    state.brush.action = Action::Flatten;
    let flank = brickloft_core::spec::grass_ground(&state.spec, DVec3::new(2.0, 4.0, 0.5));
    state.add_pull(DVec3::new(1.5, 3.5, 2.0) + state.standing()).unwrap();
    assert!(flank > 2.0 && state.spec.pulls[2].1.y != 0.0 && (state.spec.pulls[2].1.z - flank).abs() <= 0.25, "{:?}, flank {flank}", state.spec.pulls[2]);
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    // a stroke: with Ctrl held, the cursor moved 30 cells along the ground leaves a row of the same touch, 0.4 of its range apart
    state.brush = Brush { range: 10.0, action: Action::Elevation, sharp: false };
    let clicked = DVec3::new(-20.5, -5.5, 2.0) + state.standing();
    let begun = state.add_pull(clicked).unwrap();
    drag_from_click(&mut state, begun, clicked, 3.0);
    let had = state.spec.pulls.len();
    state.lift = true;
    for step in 1..=60 {
        let over = DVec3::new(-20.5 + step as f64, -5.5, 0.5) + state.standing();
        state.drag(begun, over + DVec3::Z * 200.0, -DVec3::Z, -DVec3::Z);
    }
    state.lift = false;
    state.held_touch = None;
    state.touch_anchor = None;
    let stroke = &state.spec.pulls[had - 1..];
    assert!(stroke.len() >= 13 && stroke.len() <= 17, "{} touches in a stroke of 60", stroke.len());
    assert!(stroke.iter().all(|t| t.1 == DVec3::new(10.0, 0.0, 3.0)) && stroke.windows(2).all(|w| (w[1].0.x - w[0].0.x - 4.0).abs() <= 1.0 && w[1].0.y == w[0].0.y), "{stroke:?}");
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    // and a patch takes touches up to its own most
    let had = state.spec.pulls.len();
    state.spec.pulls.resize(brickloft_core::spec::MOST_TOUCHES, state.spec.pulls[0]);
    assert!(state.add_pull(DVec3::new(0.5, 0.5, 2.0) + state.standing()).is_none());
    state.spec.pulls.truncate(had);
    // the line's dots moved, the touches stay as they are
    let before = state.spec.pulls.clone();
    let end = state.handles()[2].1;
    let eye = DVec3::new(end.x, end.y, 300.0);
    state.drag(Handle::Point(2), eye, (end + DVec3::X * 6.0 - eye).normalize(), -DVec3::Z);
    assert_eq!(state.spec.pulls, before);
    // a kind that does not lie along a line has one dot again, and no added points
    state.usual_tree(Kind::Oak);
    assert_eq!((state.spec.points.len(), state.spec.pulls.len()), (1, 0));
}

#[test]
fn a_plants_blend_and_stripes_run_up_it_however_it_is_turned_or_flipped() {
    for mode in [crate::paint::Mode::Blend, crate::paint::Mode::Stripes] {
        let plant = |turns: &[usize], flipped: bool| {
            let mut state = State::new();
            state.form = Menu::Plant;
            state.preset();
            state.usual_tree(brickloft_core::tree::Kind::Tulip);
            state.paint = Paint { mode, colours: vec![[200, 0, 0, 255], [0, 200, 0, 255], [0, 0, 200, 255]], axis: 2, width: 3 };
            turns.iter().for_each(|axis| state.turn(*axis, false));
            state.spec.flip[2] = flipped;
            state.refresh(|| 0.0);
            assert!(state.problem.is_none(), "{:?}", state.problem);
            // (each brick of a blend or stripes is cut where its colour changes, so the painted bricks are not the built ones one for one)
            let painted: Vec<(CellBrick, Option<crate::paint::Rgba>)> = state.painted().iter().map(|brick| (brick.0, brick.1)).collect();
            (painted, state.built.bricks.clone())
        };
        // how much of the plant is each colour, which turning or flipping it does not change
        let shares = |painted: &[(CellBrick, Option<crate::paint::Rgba>)]| {
            let mut shares: Vec<(Option<crate::paint::Rgba>, i64)> = Vec::new();
            for (brick, colour) in painted {
                match shares.iter_mut().find(|(c, _)| c == colour) {
                    Some((_, room)) => *room += (brick.volume() * 8.0).round() as i64,
                    None => shares.push((*colour, (brick.volume() * 8.0).round() as i64)),
                }
            }
            shares.sort();
            shares
        };
        // as it grew: the first colour at its foot, others above, and in a blend the last at its top (stripes come round again)
        let (upright, bricks) = plant(&[], false);
        let foot = upright.iter().min_by_key(|(b, _)| b.min[2]).unwrap().1;
        let top = upright.iter().max_by_key(|(b, _)| b.min[2] + b.ext[2]).unwrap().1;
        assert!(foot == Some([200, 0, 0, 255]) && (mode == crate::paint::Mode::Stripes || top == Some([0, 0, 200, 255])) && shares(&upright).len() >= 3, "{mode:?}: {foot:?} at its foot, {top:?} at its top");
        // Laid on its side about x, about y, both, upside down, and upside down on its side:
        // as much of each colour as upright (a build turned or flipped is the same bricks, cut at the same changes of colour).
        for (turns, flipped) in [(&[0usize][..], false), (&[1], false), (&[0, 1], false), (&[2, 0, 0], false), (&[], true), (&[1], true)] {
            let (painted, turned) = plant(turns, flipped);
            assert!(turned.len() == bricks.len() && (turns.is_empty() && !flipped || turned != bricks));
            assert_eq!(shares(&painted), shares(&upright), "{mode:?}, turned {turns:?}, flipped {flipped}: the colours are not where they were upright");
        }
    }
}

#[test]
fn furniture_starts_as_a_bookcase_on_the_floor_in_its_own_colours() {
    use brickloft_core::furniture::{Furniture, Kind};
    let mut state = a_bookcase();
    assert_eq!((state.full_spec().form, state.spec.furniture), (Form::Furniture, Furniture::of(Kind::Bookcase)));
    // 36 by 10 by 60, standing on the floor
    assert_eq!(state.bounds, Some(([-18, -5, 0], [18, 5, 60])));
    assert!(state.problem.is_none() && state.built.error == 0.0 && state.built.shades.len() == state.built.bricks.len());
    assert_eq!((state.paint.mode, state.paint.colours.as_slice()), (crate::paint::Mode::Pattern, crate::paint::palette("bookcase").as_slice()));
    // its bricks are in its colours: the wood, the back, and several of the books'
    let seen: std::collections::HashSet<crate::paint::Rgba> = state.painted().iter().filter_map(|b| b.1).collect();
    assert!(seen.len() >= 6 && seen.iter().all(|c| state.paint.colours.contains(c)), "{} colours", seen.len());
    // a dot at its middle and one on each side, as a cube has; no points are added to it, and nothing about it is searched for
    assert_eq!(state.handles().iter().map(|d| d.0).collect::<Vec<_>>(), [Handle::Point(0)].into_iter().chain((0..6).map(Handle::Side)).collect::<Vec<_>>());
    assert!(!state.can_pull() && state.add_pull(DVec3::new(0.5, -5.0, 30.0)).is_none() && state.tunable(None).is_empty());
    // every set of colours has a colour for each of its eight numbers, and a name
    let sets = crate::paint::palettes("bookcase");
    assert!(sets.len() == crate::paint::furniture_palette_names("bookcase").len() && sets.iter().all(|set| set.len() == crate::paint::USUAL_COLOURS));
    // put back to how it starts, it keeps its seed and the floor it stands on
    state.spec.furniture = Furniture { seed: 9, board: 5, books: 10, ..state.spec.furniture };
    state.spec.points[0].z += 20.0;
    state.usual_furniture(Kind::Bookcase);
    state.refresh(|| 0.0);
    assert_eq!((state.spec.furniture, state.bounds), (Furniture { seed: 9, ..Furniture::of(Kind::Bookcase) }, Some(([-18, -5, 20], [18, 5, 80]))));
    // and a save of it is read back as it was
    let forms = state.forms();
    assert_eq!(crate::store::forms_in(&crate::store::describe(&forms)).unwrap(), forms);
}

/// A save that carries a setting since removed is refused, and the open
/// dialog's message names the setting, says it is gone, and says why the
/// save cannot be opened (the user, 2026-11-21: refused, not read over).
#[test]
fn a_save_with_a_removed_setting_is_refused_saying_which() {
    let saved = crate::store::describe(&State::new().forms());
    for (key, label, _) in brickloft_core::report::error::REMOVED {
        let old = saved.replacen("\nform = ", &format!("\n{key} = 80\nform = "), 1);
        assert_ne!(old, saved, "{key} was not put in");
        let said = crate::store::forms_in(&old).unwrap_err();
        assert!(said.starts_with("its form 1, line 1: "), "{said}");
        assert!(said.contains(&format!("`{key}` is the {label} setting, which no longer exists")), "{said}");
        assert!(said.ends_with("It was saved by an earlier version of Brickloft, which this one does not open"), "{said}");
    }
}

#[test]
fn dragging_a_side_of_a_bookcase_resizes_it_and_its_shelves_and_books_follow() {
    // the cursor `far` microbricks further out than the dot on `side`, seen from square to the side's axis
    let dragged = |state: &mut State, side: usize, far: f64| {
        let axis = side / 2;
        let at = state.handles().iter().find(|h| h.0 == Handle::Side(side)).unwrap().1;
        let (mut way, mut from) = (DVec3::ZERO, DVec3::ZERO);
        (way[axis], from[(axis + 1) % 3]) = (if side % 2 == 0 { -1.0 } else { 1.0 }, 1.0);
        state.drag(Handle::Side(side), at + way * far - from * 80.0, from, from);
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "side {side}: {:?}", state.problem);
        assert!(state.built.error == 0.0 && state.built.shades.len() == state.built.bricks.len(), "side {side}");
    };
    let mut state = a_bookcase();
    state.place = [6, -4, 2];
    let (shelves, bays, books) = counted(&state);
    assert_eq!((shelves, bays), (3, 1));
    // its top dragged up by 26: the floor stays, and there are two more shelves, with books on them
    dragged(&mut state, 5, 26.2);
    assert_eq!(state.bounds, Some(([-18, -5, 0], [18, 5, 86])));
    let taller = counted(&state);
    assert!(taller.0 == shelves + 2 && taller.1 == 1 && taller.2 > books, "{taller:?}");
    // its right side dragged out by 40: the left stays, and it is two bays (70 inside, and a bay is 34 at most)
    dragged(&mut state, 1, 40.4);
    assert_eq!(state.bounds, Some(([-18, -5, 0], [58, 5, 86])));
    let wider = counted(&state);
    assert!(wider.0 == taller.0 && wider.1 == 2 && wider.2 * 2 > 3 * taller.2, "{wider:?} after {taller:?}");
    // its front dragged in by 4: shallower, and the same shelves and bays
    dragged(&mut state, 2, -4.0);
    assert_eq!(state.bounds, Some(([-18, -1, 0], [58, 5, 86])));
    assert_eq!((counted(&state).0, counted(&state).1), (wider.0, wider.1));
    // each side pushed in through the one opposite stops a microbrick short of it, and something is still built
    for side in [5, 1, 2] {
        dragged(&mut state, side, -500.0);
    }
    assert_eq!(state.bounds, Some(([-18, 4, 0], [-17, 5, 1])));
    assert_eq!(state.built.bricks.len(), 1);
    // and dragged back out it is a bookcase again
    for (side, far) in [(5, 59.0), (1, 35.0), (2, 9.0)] {
        dragged(&mut state, side, far);
    }
    assert_eq!(state.bounds, Some(([-18, -5, 0], [18, 5, 60])));
    assert_eq!(counted(&state), (shelves, bays, books));
    // undone, it is as it was before the last drag
    state.record();
    dragged(&mut state, 5, 30.0);
    assert!(state.undo() && state.refresh(|| 0.0));
    assert_eq!(state.bounds, Some(([-18, -5, 0], [18, 5, 60])));
}

#[test]
fn a_piece_made_into_another_kind_keeps_its_seed_and_the_rest_are_made_to_match() {
    use brickloft_core::furniture::{Furniture, Kind};
    let mut state = a_bookcase();
    state.spec.furniture = Furniture { seed: 7, ..state.spec.furniture };
    // made a dining table: its usual size, on the floor it stood on, in the colours seed 7 picks, and still seed 7
    state.usual_furniture(Kind::Dining);
    state.refresh(|| 0.0);
    assert_eq!(state.spec.furniture, Furniture { seed: 7, ..Furniture::of(Kind::Dining) });
    assert_eq!(state.bounds, Some(([-22, -12, 0], [22, 12, 19])));
    let colours = crate::paint::furniture_paint(&state.spec.furniture);
    assert_eq!(state.paint.colours.as_slice(), colours);
    assert!(state.problem.is_none() && state.built.error == 0.0 && !state.can_pull());
    // its dots resize it as they do a cube, and it is a table at the new size
    let top = state.handles().iter().find(|h| h.0 == Handle::Side(5)).unwrap().1;
    state.drag(Handle::Side(5), top + DVec3::Z * 6.2 - DVec3::X * 80.0, DVec3::X, DVec3::X);
    state.refresh(|| 0.0);
    assert_eq!(state.bounds, Some(([-22, -12, 0], [22, 12, 25])));
    // two chairs of other seeds beside it, and a bookcase: matched, the chairs take the table's seed and colours, and the bookcase is left alone
    for (kind, seed) in [(Kind::Chair, 1), (Kind::Chair, 2), (Kind::Bookcase, 3)] {
        state.record();
        state.add_cube();
        state.form = Menu::Furniture;
        state.spec.furniture.seed = seed;
        state.usual_furniture(kind);
        state.refresh(|| 0.0);
    }
    let table = state.others.iter().position(|o| o.spec.furniture.kind == Kind::Dining).unwrap();
    state.activate(table);
    state.refresh(|| 0.0);
    assert_eq!(state.spec.furniture.kind, Kind::Dining);
    let before = state.forms();
    assert_eq!(state.match_furniture(), 2);
    let after = state.forms();
    for (n, ((spec, paint, _), (was, ..))) in after.iter().zip(&before).enumerate() {
        match spec.furniture.kind {
            Kind::Bookcase => assert_eq!(spec, was, "form {n}"),
            _ => assert_eq!((spec.furniture.seed, paint.colours.as_slice()), (7, colours.as_slice()), "form {n}"),
        }
    }
    // one step to undo, and nothing to do a second time
    assert_eq!(state.match_furniture(), 2);
    assert!(state.undo());
}

/// The user, 2026-11-20: "Switching from 'Stained Glass' to
/// 'Medallions' doesn't reset the colour palette so the medallions get
/// stained glass semi-transparent colours. Same happens when switching
/// to hedge." A texture comes in its own colours, alpha and all; and
/// glass left for none keeps colours of the player's own, made solid.
#[test]
fn a_texture_chosen_comes_in_its_own_colours_and_leaving_glass_leaves_no_glass() {
    use brickloft_core::glass::{Glass, Kind};
    let medallions = brickloft_core::pattern::STYLES.iter().position(|s| s.name == "medallions").unwrap();
    let stained = |state: &mut State| {
        state.set_texture(Texture::Glass);
        state.spec.glass = Some(Glass { kind: Kind::Stained, ..Glass::DEFAULT });
        state.paint.colours = crate::paint::palette("stained glass");
    };
    let solid = |state: &State| state.paint.colours.iter().all(|c| c[3] == 255);
    for (to, name) in [(Texture::Mosaic(medallions), "medallions"), (Texture::Hedge, "hedge")] {
        let mut state = State::new();
        state.form = Menu::Arch;
        state.preset();
        stained(&mut state);
        state.set_texture(to);
        assert_eq!(state.paint.colours, crate::paint::palette(name), "stained glass to {name}");
        assert!(solid(&state), "{name}");
        // and in colours of the player's own, see-through ones among them: still the new texture's
        stained(&mut state);
        state.paint.colours[1] = [10, 200, 30, 90];
        state.set_texture(to);
        assert_eq!(state.paint.colours, crate::paint::palette(name), "the player's own glass colours to {name}");
    }
    // glass's own set, to none: the plain colour
    let mut state = State::new();
    state.form = Menu::Circle;
    state.preset();
    stained(&mut state);
    state.set_texture(Texture::None);
    assert_eq!(state.paint, Paint::default());
    // the player's own, to none: kept, and solid
    stained(&mut state);
    state.paint.colours[1] = [10, 200, 30, 90];
    state.set_texture(Texture::None);
    assert_eq!(state.paint.colours[1], [10, 200, 30, 255]);
    assert!(solid(&state) && state.spec.glass.is_none());
}

/// The user, 2026-11-20: switching from Hedge to another texture "fails
/// to revert the differences to the form that 'Hedge' makes". What a
/// texture raised is put back when it is left, but a value the player
/// changed since is theirs; and glass's own raise is put back as well,
/// before the next texture makes its own.
#[test]
fn leaving_hedge_or_glass_puts_back_what_choosing_it_changed() {
    let mut state = State::new();
    state.form = Menu::Arch;
    state.preset();
    let (thick, depth, tree) = (state.spec.thick, state.spec.depth, state.spec.tree);
    assert!(thick < brickloft_core::maze::LEAST_HEDGE && (depth as f64) < brickloft_core::maze::LEAST_HEDGE, "the arch starts thinner than a hedge, or this tests nothing");
    state.set_texture(Texture::Hedge);
    assert!(state.spec.thick > thick && state.spec.depth > depth && state.spec.tree.kind == brickloft_core::tree::Kind::Hedge);
    state.set_texture(Texture::None);
    assert_eq!((state.spec.thick, state.spec.depth, state.spec.tree), (thick, depth, tree), "hedge to none");
    // hedge to glass: the hedge's sizes put back first, then glass's own raise of Thickness alone
    state.set_texture(Texture::Hedge);
    state.set_texture(Texture::Glass);
    assert_eq!((state.spec.thick, state.spec.depth), (4.0_f64.max(thick), depth), "hedge to glass");
    state.set_texture(Texture::Mosaic(0));
    assert_eq!((state.spec.thick, state.spec.depth), (thick, depth), "glass to a mosaic");
    // a size the player changed while it was hedge is theirs
    state.set_texture(Texture::Hedge);
    state.spec.depth = 20;
    state.set_texture(Texture::Stones);
    assert_eq!((state.spec.thick, state.spec.depth), (thick, 20));
    // a maze's hedge walls the same
    let mut maze = State::new();
    maze.form = Menu::Maze;
    maze.preset();
    let (thick, tree) = (maze.spec.thick, maze.spec.tree);
    maze.set_texture(Texture::Hedge);
    assert!(maze.spec.maze.hedge && maze.spec.thick > thick);
    maze.set_texture(Texture::Mosaic(3));
    assert_eq!((maze.spec.thick, maze.spec.tree, maze.spec.maze.hedge), (thick, tree, false));
    // and what was raised on one form is not put back on another
    state.set_texture(Texture::Hedge);
    state.form = Menu::Circle;
    state.preset();
    assert_eq!(state.raised, None);
}

/// Glass chosen on a ring, which takes none, ticks its Fill and says so
/// (the user's rule for a fallback: say it, and set the control to what
/// is built); the glass left, the ring is a ring again. And Fill
/// unticked on a glazed circle is ticked again, with the same note.
#[test]
fn glass_on_a_ring_ticks_fill_says_why_and_leaving_it_unticks_it() {
    let mut state = State::new();
    state.form = Menu::Circle;
    state.preset();
    assert!(!state.spec.fill, "the circle starts as a ring, or this tests nothing");
    state.set_texture(Texture::Glass);
    assert!(state.spec.fill && state.glass_note().is_some_and(|why| why.contains("ring")), "{:?}", state.glass_note());
    state.set_texture(Texture::None);
    assert!(!state.spec.fill && state.spec.glass.is_none());
    state.set_texture(Texture::Glass);
    state.spec.fill = false;
    state.refresh(|| 0.0);
    assert!(state.spec.fill && state.glass_note().is_some_and(|why| why.contains("Fill is ticked")), "{:?}", state.glass_note());
}

#[test]
fn a_mosaic_is_coloured_as_its_pattern_has_it() {
    let mut state = State::new();
    state.spec = Spec { form: Form::Circle, points: vec![cell(0.0, 0.0, 0.0)], radius: 24.0, fill: true, depth: 1, mosaic: Some(brickloft_core::pattern::Mosaic { style: 1, size: 2, bevel: false, border: 1, seed: 3, mortar: true, sunk: false, stagger: -1, upright: false, uneven: [0; 2] }), ..Spec::default() };
    state.form = Menu::Circle;
    state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: crate::paint::all_opaque(&crate::paint::MOSAIC), axis: 2, width: 2 };
    state.refresh(|| 0.0);
    assert!(state.problem.is_none(), "{:?}", state.problem);
    assert_eq!(state.built.shades.len(), state.built.bricks.len());
    let painted = state.painted();
    // each brick in the colour of its number, and more than one colour in use
    assert!(painted.iter().zip(&state.built.shades).all(|(brick, shade)| brick.1 == Some(crate::paint::opaque(crate::paint::MOSAIC[brickloft_core::pattern::colour_of(*shade, 4)]))));
    let colours: std::collections::HashSet<crate::paint::Rgba> = painted.iter().filter_map(|p| p.1).collect();
    assert!(colours.len() >= 3, "{} colours", colours.len());
    // a quarter turn and a flip leave each brick its colour
    let before: Vec<u8> = state.built.shades.clone();
    state.spec.flip = [true, false, false];
    state.refresh(|| 0.0);
    assert_eq!(state.built.shades, before);
}

#[test]
fn stepping_stones_can_be_chosen_on_every_curve_as_it_starts() {
    // as the panel does it: the form as the editor starts it, then the pattern, then the colours
    for form in Menu::OFFERED.into_iter().filter(|form| form.curve()) {
        for (fill, busy) in [(false, false), (true, false), (false, true)] {
            let mut state = State::new();
            state.form = form;
            state.refresh(|| 0.0);
            state.spec.fill = fill;
            state.spec.stones = Some(brickloft_core::pattern::Stones { size: 10.0, gap: 1.5, uneven: 0.5, seed: 1 });
            state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: crate::paint::palette("stepping stones").to_vec(), axis: 2, width: 2 };
            state.busy = busy;
            state.refresh(|| 0.0);
            let painted = state.painted();
            assert!(state.problem.is_some() || !painted.is_empty(), "{}: nothing laid", form.name());
        }
    }
}

#[test]
fn a_path_of_stones_is_coloured_a_stone_at_a_time() {
    let mut state = State::new();
    state.spec = Spec { form: Form::Circle, points: vec![cell(0.0, 0.0, 0.0)], radius: 30.0, thick: 16.0, depth: 2, stones: Some(brickloft_core::pattern::Stones { size: 7.0, gap: 1.5, uneven: 0.5, seed: 2 }), ..Spec::default() };
    state.form = Menu::Circle;
    state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: crate::paint::all_opaque(&crate::paint::STONE), axis: 2, width: 2 };
    state.refresh(|| 0.0);
    assert!(state.problem.is_none(), "{:?}", state.problem);
    let painted = state.painted();
    let pieces = brickloft_core::pattern::pieces(&state.built.bricks);
    // many stones, and every one of the colours in use
    let stones: std::collections::HashSet<u32> = pieces.iter().copied().collect();
    let colours: std::collections::HashSet<crate::paint::Rgba> = painted.iter().filter_map(|p| p.1).collect();
    assert!(stones.len() > 20 && colours.len() == 4, "{} stones in {} colours", stones.len(), colours.len());
    // the bricks of one stone are one colour
    let mut of_piece: std::collections::HashMap<u32, Option<crate::paint::Rgba>> = std::collections::HashMap::new();
    for (brick, piece) in painted.iter().zip(&pieces) {
        assert_eq!(*of_piece.entry(*piece).or_insert(brick.1), brick.1, "a stone is in two colours");
    }
}

#[test]
fn a_brick_of_a_colour_less_than_opaque_is_drawn_seen_through_at_its_step_of_glass() {
    let mut state = State::new();
    state.refresh(|| 0.0);
    let drawn = |state: &State| -> Vec<(Option<crate::paint::Rgba>, Option<crate::paint::Rgba>)> {
        let waters = state.waters();
        state.painted().iter().map(|b| (b.1, seen_through(&waters, b.1, b.2))).collect()
    };
    // opaque, as every form starts: nothing is seen through
    assert!(drawn(&state).iter().all(|(_, seen)| seen.is_none()));
    // one colour less than opaque: every brick, in its colour, as solid as its step of glass is drawn
    state.paint.colours = vec![[30, 60, 90, 120]];
    state.scene += 1;
    let all = drawn(&state);
    assert!(!all.is_empty() && all.iter().all(|(_, seen)| *seen == Some([30, 60, 90, crate::paint::drawn_alpha(120)])));
    // opaque red blended to clear blue: the bricks at the red end are solid and the rest seen through, ever clearer
    state.paint = Paint { mode: crate::paint::Mode::Blend, colours: vec![[200, 0, 0, 255], [0, 0, 200, 0]], axis: 0, width: 3 };
    state.scene += 1;
    let all = drawn(&state);
    assert!(all.iter().any(|(_, seen)| seen.is_none()) && all.iter().any(|(_, seen)| seen.is_some()));
    assert!(all.iter().all(|(colour, seen)| seen.is_some() == (colour.unwrap()[3] < 255)));
    let steps: std::collections::HashSet<u8> = all.iter().filter_map(|(_, seen)| seen.map(|c| c[3])).collect();
    assert!(steps.len() >= 3 && steps.iter().all(|a| (25..=225).contains(a)), "{steps:?}");
}

/// The user, 2026-11-23, dropping a photograph of 3000 by 3000 pixels on
/// a window: "the loading bar disappeared for a long moment before it
/// did". A picture file is read behind the window, as a job with its bar
/// from the drop until the picture is the window's, its size check made
/// with it, and the window is not held still meanwhile.
#[test]
fn a_dropped_picture_is_read_behind_the_window_as_a_job() {
    use brickloft_core::glass::pixels::Image;
    use brickloft_core::glass::{Glass, Kind, Subject};
    let mut state = State::new();
    state.form = Menu::Circle;
    state.preset();
    (state.spec.radius, state.spec.depth, state.spec.fill) = (30.0, 3, true);
    state.spec.glass = Some(Glass { kind: Kind::Stained, ..Glass::DEFAULT });
    state.refresh(|| 0.0);
    // (a picture larger than is kept, so that it takes a moment to read)
    let image = Image { w: 1200, h: 1200, rgb: (0..1200 * 1200).flat_map(|i| [(i % 1200 / 5) as u8, (i / 1200 / 5) as u8, 90]).collect() };
    let path = std::env::temp_dir().join(format!("brickloft-dropped-{}.png", std::process::id()));
    std::fs::write(&path, crate::image_file::encode_png(&image).unwrap()).unwrap();
    state.patience_ms = 0.0;
    state.take_file(&path);
    let reading = state.jobs().iter().any(|j| j.name.starts_with("Reading brickloft-dropped"));
    for _ in 0..4000 {
        if state.poll_picturing() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = std::fs::remove_file(&path);
    assert!(reading, "no job while the picture was read");
    assert!(state.jobs().iter().all(|j| !j.name.starts_with("Reading")) && state.alert.is_none(), "{:?}", state.alert);
    let source = state.spec.picture.drawable().expect("the picture is the window's");
    assert_eq!((source.image.w, state.spec.glass.unwrap().subject), (brickloft_core::glass::pictorial::KEPT, Subject::Image));
}
