//! Tests of the handles in the view, grids, and dragging.

use super::*;

#[test]
fn the_dots_near_a_dragged_one_go_with_it() {
    let mut state = State::new();
    state.form = Menu::Spline; // four points in a row, held in their upright plane
    state.preset();
    let was = state.spec.points.clone();
    let drag_up = |state: &mut State, by: f64| {
        let at = state.handles()[1].1;
        state.drag(Handle::Point(1), at + DVec3::new(0.0, -90.0, by), DVec3::Y, DVec3::Y);
    };
    // on its own
    state.follow = 0.0;
    drag_up(&mut state, 6.0);
    assert_eq!(state.spec.points[1], was[1] + DVec3::Z * 6.0);
    assert!([0, 2, 3].iter().all(|k| state.spec.points[*k] == was[*k]));
    // with its neighbours following: the nearer by more, none by more than it, none off the grid
    state.spec.points = was.clone();
    state.follow = 0.8;
    drag_up(&mut state, 6.0);
    let rose: Vec<f64> = (0..4).map(|k| state.spec.points[k].z - was[k].z).collect();
    assert_eq!(rose[1], 6.0);
    assert!(rose[0] > 0.0 && rose[2] > 0.0 && rose[0] < 6.0 && rose[2] < 6.0, "{rose:?}");
    assert!(rose[3] <= rose[2], "{rose:?}");
    assert!(state.spec.points.iter().all(|p| (p.z - 0.5).fract() == 0.0 && p.y == was[0].y), "{:?}", state.spec.points);
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
}

#[test]
fn a_turned_form_shows_its_dots_where_it_now_is_and_is_dragged_by_them() {
    let mut state = State::new(); // an arch, standing up along z across x
    state.refresh(|| 0.0);
    let tall = state.bounds.unwrap().1[2] - state.bounds.unwrap().0[2];
    let rise_before = state.arch_rise();
    // a quarter turn about x lays it down along y
    state.turn(0, false);
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    let (lo, hi) = state.bounds.unwrap();
    assert_eq!(hi[1] - lo[1], tall, "it is not lying along y");
    // its crown's dot is at the crown as it lies: out along y, not up
    let (_, crown) = *state.handles().iter().find(|h| h.0 == Handle::Rise).unwrap();
    let (_, foot) = state.handles()[0];
    assert!((crown.y - foot.y).abs() > rise_before - 1.0 && (crown.z - foot.z).abs() < 1.0, "crown {crown:?}, foot {foot:?}");
    // pulled three cells further out along y, it is three cells taller as an arch
    let further = crown + DVec3::Y * 3.0 * (crown.y - foot.y).signum();
    state.drag(Handle::Rise, further + DVec3::Z * 80.0, -DVec3::Z, -DVec3::Z);
    assert!((state.arch_rise() - (rise_before + 3.0)).abs() <= 0.5, "rise {} from {rise_before}", state.arch_rise());
    // four turns bring it back
    for _ in 0..3 {
        state.turn(0, false);
    }
    assert_eq!(state.spec.turned, brickloft_core::shapes::UPRIGHT);
    state.turn(2, false);
    state.turn(2, true);
    assert_eq!(state.spec.turned, brickloft_core::shapes::UPRIGHT);
}

/// Own grid (the user, 2026-11-20): the form being edited, and any
/// picked with it, onto a grid of their own where they stand, as one
/// step to undo; the rings then turn them alone. A form with its grid
/// to itself has nothing to move.
#[test]
fn a_form_moves_onto_a_grid_of_its_own_and_back_with_undo() {
    let mut state = State::new();
    state.refresh(|| 0.0);
    // three forms on one grid, turned and set somewhere
    state.add_copy();
    state.add_copy();
    let turned = [0.0, 0.0, 0.6, 0.8];
    state.set_grid(turned, [12.0, -4.0, 2.0]);
    state.refresh(|| 0.0);
    state.record();
    let (on, place) = (state.spec.on_grid, state.place);
    assert!(state.shares_grid());
    // the one being edited and one picked with it go; the third stays
    state.toggle_pick(0);
    assert!(state.own_grid());
    state.record();
    let moved = state.spec.on_grid;
    assert!(moved != on && state.others[0].spec.on_grid == moved && state.others[1].spec.on_grid == on);
    // where they stood, at the same angle: nothing moves on screen, and nothing is built again
    assert_eq!((state.spec.grid, state.spec.grid_at, state.place), (turned, [12.0, -4.0, 2.0], place));
    assert!(state.built_from.as_ref() == Some(&fitted(state.most_cells, &state.full_spec())));
    // the rings now turn the new grid alone
    state.set_grid(LEVEL, [0.0; 3]);
    assert!(state.others[0].spec.grid == LEVEL && state.others[1].spec.grid == turned);
    state.record();
    // one undo for the turn, one for the move, and the three share a grid again
    assert!(state.undo() && state.undo());
    let grids: Vec<u32> = std::iter::once(state.spec.on_grid).chain(state.others.iter().map(|o| o.spec.on_grid)).collect();
    assert!(grids.iter().all(|g| *g == on), "{grids:?}");
    assert!(state.redo());
    assert!(std::iter::once(&state.spec).chain(state.others.iter().map(|o| &o.spec)).filter(|s| s.on_grid == moved).count() == 2);
    // a form alone on its grid, or with all of it picked, has its own already
    let mut alone = State::new();
    assert!(!alone.shares_grid() && !alone.own_grid());
    alone.add_copy();
    alone.pick_all();
    assert!(!alone.shares_grid() && !alone.own_grid());
}

#[test]
fn a_dot_dragged_in_a_plane_seen_edge_on_moves_no_further_than_the_cursor() {
    let mut state = State::new(); // an arch across x, standing along z
    state.lock = Lock::Axis(0); // its dots move in y and z
    let at = state.dots().iter().find(|(h, _)| *h == Handle::Point(0)).unwrap().1;
    let before = state.spec.points[0];
    // looked at along y, from 50 away and a cell to one side: the plane
    // x = the dot's own is seen edge on. The cursor a hair to the side of
    // the dot met that plane 117 cells beyond it.
    let origin = at + DVec3::new(1.0, -50.0, 0.0);
    state.drag_alone(Handle::Point(0), origin, DVec3::new(-0.006, 1.0, 0.1).normalize(), DVec3::Y, DVec3::Z);
    let moved = state.spec.points[0] - before;
    assert_eq!(moved.x, 0.0, "the dot left its plane");
    assert!(moved.y.abs() <= 1.0 && (moved.z - 5.0).abs() <= 1.0, "the dot moved by {moved:?}");
}

#[test]
fn an_arch_at_an_angle_is_lined_up_on_a_grid_of_its_own_where_it_stands() {
    let mut state = State::new(); // an arch across x
    state.add_copy(); // and another on the same grid
    let (from, to) = (cell(0.0, 0.0, 0.0), cell(6.0, 8.0, 0.0));
    state.spec.points = vec![from, to];
    state.refresh(|| 0.0);
    assert!(state.askew());
    let world = |state: &State, p: DVec3| out_of_grid(&state.spec, p + state.standing());
    let (was_from, was_to, cell_by_cell) = (world(&state, from), world(&state, to), state.built.bricks.len());
    assert!(state.line_up());
    state.refresh(|| 0.0);
    // along x within its grid, ten apart as before, and no longer askew
    let (a, b) = (state.spec.points[0], state.spec.points[1]);
    assert!(!state.askew() && a == from && b == from + DVec3::X * 10.0, "{a:?} {b:?}");
    // on a grid of its own, at the angle it stood at, with its feet where they were
    assert!(state.others.iter().all(|o| o.spec.on_grid != state.spec.on_grid));
    assert!((world(&state, a) - was_from).length() < 1e-9 && (world(&state, b) - was_to).length() < 1e-9, "{:?} {:?}", world(&state, a), world(&state, b));
    // and fitted as an outline: far fewer bricks than cell by cell
    assert!(state.problem.is_none() && state.built.bricks.len() * 2 < cell_by_cell, "{} bricks, {cell_by_cell} before", state.built.bricks.len());
    assert!(!state.line_up(), "an arch already lined up was turned again");
}

/// Level feet sets an arch's feet at the mean of their heights, each
/// where it is across, and one undo puts them back.
#[test]
fn level_feet_sets_an_arches_feet_at_one_height_and_undoes_in_one_step() {
    let mut state = State::new(); // an arch across x
    let (from, to) = (cell(0.0, 0.0, 0.0), cell(10.0, 0.0, 4.0));
    state.spec.points = vec![from, to];
    state.refresh(|| 0.0);
    assert!(state.uneven_feet());
    state.record();
    assert!(state.level_feet());
    let (a, b) = (state.spec.points[0], state.spec.points[1]);
    assert!(a.z == b.z && a.z == (from.z + to.z) / 2.0, "{a:?} {b:?}");
    assert!((a.x, a.y, b.x, b.y) == (from.x, from.y, to.x, to.y), "the span moved: {a:?} {b:?}");
    assert!(!state.level_feet(), "feet level already were moved");
    assert!(state.undo());
    assert_eq!(state.spec.points, vec![from, to]);
}

/// Pillar height (the user, 2026-11-23: "a value you can change for the
/// 'height' of an arch to increase the extent of the pillars reaching
/// down to the ground"): it reads back a drag of the whole arch, and set,
/// it moves the arch so that its feet stand that high above the ground,
/// its pillars filling down to the ground, the arch above its springing
/// as it was, in one step to undo.
#[test]
fn pillar_height_reads_a_drag_and_set_lifts_the_arch_on_longer_pillars() {
    let mut state = State::new(); // an arch across x
    state.spec.points = vec![cell(-10.0, 0.0, 20.0), cell(10.0, 0.0, 20.0)];
    (state.spec.thick, state.spec.depth) = (4.0, 4);
    state.refresh(|| 0.0);
    assert_eq!(state.arch_pillar_height(), None, "an arch without legs has a pillar height");
    state.spec.legs = Some(brickloft_core::spec::Legs::default());
    state.refresh(|| 0.0);
    // (alone, its legs reach the world's 0; its band springs from the bottom of its feet's cells, 20)
    assert_eq!(state.arch_pillar_height(), Some(20.0));
    // in the world: the lowest brick, the top, and the cells at and above the springing, as they stand on the form's own cells
    let lowest = |s: &State| s.built.bricks.iter().map(|b| b.min[2]).min().unwrap() + s.place[2] / 2;
    let highest = |s: &State| s.built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap() + s.place[2] / 2;
    let above = |s: &State, spring: i32| {
        let mut cells: Vec<[i32; 3]> = s.built.bricks.iter().flat_map(|b| (0..b.ext[0]).flat_map(move |x| (0..b.ext[1]).flat_map(move |y| (0..b.ext[2]).map(move |z| [b.min[0] + x, b.min[1] + y, b.min[2] + z])))).filter(|c| c[2] >= spring).collect();
        cells.sort();
        cells
    };
    let (points, top, arch) = (state.spec.points.clone(), highest(&state), above(&state, 20));
    assert_eq!(lowest(&state), 0);

    // dragged up 4 by the arch itself: read back
    let at = state.spec.points[0] + DVec3::new(2.0, 0.0, 5.0);
    state.grab = Some(at);
    state.lock = Lock::Axis(1);
    let eye = DVec3::new(0.0, -80.0, at.z);
    state.drag(Handle::Move, eye, (at + DVec3::Z * 4.0 - eye).normalize(), DVec3::Y);
    assert_eq!(state.place, [0, 0, 8]);
    assert_eq!(state.arch_pillar_height(), Some(24.0));
    state.lock = Lock::Free;
    state.record();

    // set to 35: the arch 11 higher, its dots and its shape above the springing as they were, its pillars down to the ground
    assert!(state.set_arch_pillar_height(35.0));
    state.refresh(|| 0.0);
    assert_eq!((state.place, state.arch_pillar_height()), ([0, 0, 30], Some(35.0)));
    assert_eq!(state.spec.points, points, "the arch's dots moved on it");
    assert_eq!((lowest(&state), highest(&state)), (0, top + 15), "the pillars do not reach the ground, or the arch is not 15 higher than it was at 20");
    assert_eq!(above(&state, 20), arch, "the arch above its springing changed");
    // (the pillars fill from the ground to the springing: the cell under each foot's band, at the ground and just under the springing, is filled)
    let filled = |s: &State, x: i32, z: i32| s.built.bricks.iter().any(|b| (b.min[0]..b.min[0] + b.ext[0]).contains(&x) && (b.min[2]..b.min[2] + b.ext[2]).contains(&z));
    assert!([-10, 10].iter().all(|&x| filled(&state, x, -15) && filled(&state, x, 19)), "a pillar does not fill down to the ground");
    assert!(!state.set_arch_pillar_height(35.0), "set to the height it has, it moved");

    // one step to undo, back to where the drag left it
    assert!(state.undo());
    assert_eq!((state.place, state.arch_pillar_height()), ([0, 0, 8], Some(24.0)));
}

#[test]
fn a_pasted_form_joins_the_grid_being_worked_on() {
    let mut state = State::new();
    state.add_grid();
    let here = (state.spec.on_grid, state.spec.grid, state.spec.grid_at);
    // copied from some other grid, standing at some other angle
    let mut copied = state.full_spec();
    (copied.on_grid, copied.grid, copied.grid_at) = (7, [0.0, 0.0, 0.6, 0.8], [40.0, 0.0, 0.0]);
    let mut apart = copied.clone();
    apart.on_grid = 9;
    state.paste(vec![(copied.clone(), Paint::default(), [0; 3]), (copied, Paint::default(), [8, 0, 0]), (apart, Paint::default(), [16, 0, 0])]);
    // the last pasted is the one being edited: a grid of its own
    assert!(state.spec.on_grid != here.0, "a second grid in what was pasted joined the first");
    let joined = state.others.iter().filter(|o| (o.spec.on_grid, o.spec.grid, o.spec.grid_at) == here).count();
    // the form that was there, and the two pasted from one grid
    assert_eq!(joined, 3);
}

#[test]
fn the_rings_and_arrows_turn_and_move_a_whole_grid() {
    let mut state = State::new(); // an arch across x, standing along z
    state.refresh(|| 0.0);
    // a second form on the same grid, and a third on a grid of its own
    state.add_form(state.full_spec());
    state.refresh(|| 0.0);
    state.add_grid();
    state.refresh(|| 0.0);
    assert_eq!(state.others.iter().map(|o| o.spec.on_grid).collect::<Vec<_>>(), vec![0, 0]);
    assert_eq!(state.spec.on_grid, 1);
    // Only what is picked is copied: the form being edited, and any picked with it.
    assert_eq!(state.copied().1.len(), 1);
    assert!(state.copied().0.iter().all(|b| b.2 == 0) && state.copied().0.len() == state.built.bricks.len());
    state.toggle_pick(1);
    let (bricks, forms) = state.copied();
    assert_eq!((forms.len(), forms[1].0.on_grid), (2, state.others[1].spec.on_grid));
    assert_eq!(bricks.iter().filter(|b| b.2 == 1).count(), state.others[1].built.bricks.len());
    assert!(bricks.iter().all(|b| b.2 < 2));
    state.toggle_pick(1);
    assert_eq!(state.copied().1.len(), 1);
    state.pick_all();
    assert_eq!(state.copied().1.len(), 3);
    // choosing another form to edit lets the rest go
    state.activate(0);
    assert_eq!(state.picked(), vec![true, false, false]);
    state.activate(0);
    state.refresh(|| 0.0);
    // (a copy is coloured as what it was copied from)
    state.paint.colours = vec![[10, 200, 30, 255]];
    state.add_copy();
    assert_eq!(state.paint.colours, vec![[10, 200, 30, 255]]);
    assert_eq!(state.others.last().unwrap().paint.colours, vec![[10, 200, 30, 255]]);
    state.remove_active();
    state.paint = Paint::default();
    state.refresh(|| 0.0);
    // back to the grid of two: its arrows and rings stand at the middle of both forms
    state.activate(0);
    state.refresh(|| 0.0);
    assert_eq!(state.spec.on_grid, 0);
    // (both picked: the arrows stand at the middle of what they move, and move the whole grid when that is all of it)
    state.others.iter_mut().filter(|o| o.spec.on_grid == 0).for_each(|o| o.picked = true);
    let (middle, reach) = state.gizmo().unwrap();
    let mate = state.others.iter().find(|o| o.spec.on_grid == 0).unwrap();
    let own = (state.bounds.unwrap(), state.place);
    let both_lo = (2 * own.0 .0[0] + own.1[0]).min(2 * mate.bounds.unwrap().0[0] + mate.place[0]) as f64 / 2.0;
    let both_hi = (2 * own.0 .1[0] + own.1[0]).max(2 * mate.bounds.unwrap().1[0] + mate.place[0]) as f64 / 2.0;
    assert!((middle.x - (both_lo + both_hi) / 2.0).abs() < 1e-9, "not at the middle of the two: {middle:?}");
    // a quarter of the way out to their furthest side, and the rings as large as the arrows
    assert!((reach[0] - GIZMO * (both_hi - both_lo) / 2.0).abs() < 1e-9 && state.rings().unwrap().1 == reach[0]);
    let bricks = state.built.bricks.clone();
    let foot = state.handles()[0].1;

    // the ring about y, seen along y: taken hold of and carried 37 degrees round
    let eye = middle - DVec3::Y * 200.0;
    let towards = |angle: f64| (middle + DVec3::new(angle.sin(), 0.0, angle.cos()) * 4.0 - eye).normalize();
    assert!(state.hold_ring(1, eye, towards(0.0)));
    state.drag(Handle::Spin(1), eye, towards(37f64.to_radians()), DVec3::Y);
    assert!(on_own_grid(&state.spec));
    let up = turned_way(state.spec.grid, DVec3::Z, false);
    assert!((up - DVec3::new(37f64.to_radians().sin(), 0.0, 37f64.to_radians().cos())).length() < 1e-9, "{up:?}");
    // both forms on the grid turned, and the one on the other grid did not
    let grids: Vec<(u32, bool)> = state.others.iter().map(|o| (o.spec.on_grid, on_own_grid(&o.spec))).collect();
    assert!(grids.contains(&(0, true)) && grids.contains(&(1, false)), "{grids:?}");
    // about the rings' middle, which has stayed where it was
    assert!((state.gizmo().unwrap().0 - middle).length() < 1e-9);
    // the same bricks, not fitted again, and the dots gone round with them
    assert!(!state.refresh(|| 0.0));
    assert_eq!(state.built.bricks, bricks);
    let now = state.handles()[0].1;
    assert!((now - (middle + turned_way(state.spec.grid, foot - middle, false))).length() < 1e-9);

    // a dot is dragged where it is seen: the crown, two cells further along the arch's own up
    let rise = state.arch_rise();
    let crown = state.handles().iter().find(|h| h.0 == Handle::Rise).unwrap().1;
    let side = turned_way(state.spec.grid, DVec3::Y, false);
    state.drag(Handle::Rise, crown + up * 2.0 - side * 80.0, side, side);
    assert!((state.arch_rise() - (rise + 2.0)).abs() <= 0.5, "rise {} from {rise}", state.arch_rise());
    state.spec.rise = Some(rise);
    state.refresh(|| 0.0);

    // an arrow moves the whole grid, freely, and nothing on it against anything else
    let (middle, _) = state.gizmo().unwrap();
    let places: Vec<[i32; 3]> = std::iter::once(state.place).chain(state.others.iter().map(|o| o.place)).collect();
    let far = middle + DVec3::new(-60.0, -200.0, 40.0);
    assert!(state.hold_arrow(2, far, (middle - far).normalize()));
    state.drag(Handle::Slide(2), far, (middle + DVec3::Z * 3.3 - far).normalize(), DVec3::Y);
    assert!((state.gizmo().unwrap().0 - (middle + DVec3::Z * 3.3)).length() < 1e-6, "{:?}", state.gizmo().unwrap().0 - middle);
    assert_eq!(std::iter::once(state.place).chain(state.others.iter().map(|o| o.place)).collect::<Vec<_>>(), places);
    // and a form is moved within its grid by its bricks: along the grid's own axes
    let at = state.handles()[0].1;
    state.take_hold(at);
    let along = turned_way(state.spec.grid, DVec3::X, false);
    state.lock = Lock::Axis(1);
    state.drag(Handle::Move, at + along * 2.0 - side * 80.0, side, side);
    assert_eq!([state.place[0] - places[0][0], state.place[1] - places[0][1], state.place[2] - places[0][2]], [4, 0, 0]);

    // levelled, the grid is the world's again, about where its middle was
    let middle = state.gizmo().unwrap().0;
    state.level();
    assert!(!on_own_grid(&state.spec) && state.others.iter().all(|o| !on_own_grid(&o.spec)));
    assert!((state.gizmo().unwrap().0 - middle).length() <= 0.9, "{:?}", state.gizmo().unwrap().0 - middle);
    // seen edge on, a ring cannot be taken hold of
    assert!(!state.hold_ring(1, middle - DVec3::X * 60.0, DVec3::X));
}

#[test]
fn an_arrow_moves_the_forms_that_are_picked_and_leaves_the_rest_of_the_grid() {
    let mut state = State::new();
    state.form = Menu::Cube;
    state.preset();
    state.refresh(|| 0.0);
    state.add_cube();
    state.refresh(|| 0.0);
    state.add_cube();
    state.refresh(|| 0.0);
    assert!(state.others.iter().all(|o| o.spec.on_grid == state.spec.on_grid));
    let places = |state: &State| -> Vec<[i32; 3]> { std::iter::once(state.place).chain(state.others.iter().map(|o| o.place)).collect() };
    let pull = |state: &mut State, axis: usize, by: f64| {
        let (middle, _) = state.gizmo().unwrap();
        let far = middle + DVec3::new(-60.0, -200.0, 40.0);
        assert!(state.hold_arrow(axis, far, (middle - far).normalize()));
        let mut to = middle;
        to[axis] += by;
        state.drag(Handle::Slide(axis), far, (to - far).normalize(), DVec3::Y);
    };
    // nothing else picked: the form being edited goes up alone, and the arrows with it
    let (before, rings) = (places(&state), state.rings().unwrap().0);
    let arrows = state.gizmo().unwrap().0;
    pull(&mut state, 2, 5.0);
    let after = places(&state);
    assert_eq!(after[0], [before[0][0], before[0][1], before[0][2] + 10]);
    assert_eq!(after[1..], before[1..]);
    assert!((state.gizmo().unwrap().0 - (arrows + DVec3::Z * 5.0)).length() < 1e-9);
    // (the rings are at the middle of the whole grid, which is not where the arrows are)
    assert!((state.rings().unwrap().0 - state.gizmo().unwrap().0).length() > 1.0 && (state.rings().unwrap().0 - rings).length() < 6.0);
    // one picked with it: the two go together, and the third stays
    state.others[0].picked = true;
    pull(&mut state, 2, 3.0);
    let two = places(&state);
    assert_eq!((two[0][2] - after[0][2], two[1][2] - after[1][2], two[2]), (6, 6, after[2]));
    // moved down again beside the one that stays, and across at it with Ctrl held: it stops short of it
    state.others[0].picked = false;
    state.stack = true;
    pull(&mut state, 2, -8.0);
    let towards = [0, 1].map(|k| state.others[1].place[k] - state.place[k]);
    let axis = if towards[0].abs() > towards[1].abs() { 0 } else { 1 };
    let was = state.place[axis];
    pull(&mut state, axis, towards[axis] as f64 / 2.0);
    assert!(state.place[axis] != was && state.place[axis] != state.others[1].place[axis], "did not move towards it, or went into it: {:?}", places(&state));
    let all = state.painted();
    let unit_box = |b: &Painted| ([0, 1, 2].map(|k| 2 * b.0.min[k] + b.3[k]), [0, 1, 2].map(|k| 2 * (b.0.min[k] + b.0.ext[k]) + b.3[k]));
    for (n, a) in all.iter().enumerate() {
        let a_box = unit_box(a);
        assert!(all[n + 1..].iter().all(|b| { let b_box = unit_box(b); (0..3).any(|k| a_box.1[k] <= b_box.0[k] || b_box.1[k] <= a_box.0[k]) }), "two forms share room");
    }
    // all picked: the whole grid, as it always was
    state.others.iter_mut().for_each(|o| o.picked = true);
    let before = places(&state);
    pull(&mut state, 0, 4.0);
    assert!(places(&state).iter().zip(&before).all(|(now, was)| now[0] - was[0] == 8));
}

#[test]
fn dragging_moves_handles_on_the_grid() {
    let mut state = State::new(); // an arch, locked to its upright plane
    let eye = DVec3::new(0.0, -50.0, 5.0);
    // drag the right foot (at 8.5, 0.5, 0.5) to a point 3.2 cells further
    // out and 1.7 up: (11.7, 0.5, 2.2), which is in the cell centred (11.5, 0.5, 2.5)
    let target = state.spec.points[1] + DVec3::new(3.2, 0.0, 1.7);
    state.drag(Handle::Point(1), eye, (target - eye).normalize(), DVec3::Y);
    assert_eq!(state.spec.points[1], DVec3::new(11.5, 0.5, 2.5), "whole cells, and y untouched");

    // pull the crown up: the rise becomes explicit, in whole units
    let crown = state.handles().iter().find(|(h, _)| *h == Handle::Rise).unwrap().1;
    let up = crown + DVec3::new(0.0, 0.0, 2.3);
    state.drag(Handle::Rise, eye, (up - eye).normalize(), DVec3::Y);
    let rise = state.spec.rise.unwrap();
    assert_eq!(rise, snap(rise));
    assert!(state.refresh(|| 0.0) && state.problem.is_none());

    // towards the horizon, and above it, the handle stays put
    let before = state.spec.points[1];
    // the handle moves in the plane y = 0.5, so a ray with almost no y
    // in it runs almost along that plane and meets it millions of cells away
    let level = DVec3::new(1.0, 1e-5, 0.3).normalize();
    state.drag(Handle::Point(1), eye, level, DVec3::Y);
    let skyward = DVec3::new(0.3, -0.2, 1.0).normalize(); // heading away from the plane: it never meets it
    state.drag(Handle::Point(1), eye, skyward, DVec3::Y);
    assert_eq!(state.spec.points[1], before);
    // and the most extreme drag that is allowed still builds
    state.drag(Handle::Point(1), eye, (DVec3::new(190.0, 0.5, 60.0) - eye).normalize(), DVec3::Y);
    assert!(state.spec.points[1].x > 100.0, "{}", state.spec.points[1]);
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    state.preset();

    // a sphere's radius handle
    state.form = Menu::Sphere;
    state.preset();
    let (_, at) = state.handles()[1];
    let out = at + DVec3::X * 3.4;
    state.drag(Handle::Radius, eye, (out - eye).normalize(), DVec3::Y);
    assert_eq!(state.spec.radius, 11.5);
}
#[test]
fn a_cube_starts_the_same_each_way_with_a_dot_on_every_side() {
    let state = a_cube();
    assert_eq!(state.full_spec().form, Form::Cube);
    // one brick, 17 each way, standing on the floor about the cell of its middle dot
    assert_eq!(state.bounds, Some(([-8, -8, 0], [9, 9, 17])));
    assert_eq!((state.built.bricks.len(), state.built.error), (1, 0.0));
    let dots = state.handles();
    assert_eq!(dots.iter().map(|d| d.0).collect::<Vec<_>>(), [Handle::Point(0)].into_iter().chain((0..6).map(Handle::Side)).collect::<Vec<_>>());
    // the middle dot in the middle, and each side's dot in the middle of that side of the brick
    assert_eq!(dots[0].1, DVec3::new(0.5, 0.5, 8.5));
    for side in 0..6 {
        let mut at = DVec3::new(0.5, 0.5, 8.5);
        at[side / 2] = [-8.0, 9.0, -8.0, 9.0, 0.0, 17.0][side];
        assert_eq!(dots[1 + side].1, at, "side {side}");
    }
}

#[test]
fn dragging_a_side_of_a_cube_moves_that_side_and_no_other() {
    for side in 0..6 {
        let mut state = a_cube();
        state.place = [6, -4, 2]; // standing somewhere else, by whole and half microbricks
        let axis = side / 2;
        let outwards = if side % 2 == 0 { -1.0 } else { 1.0 };
        let (low, high) = state.bounds.unwrap();
        let at = state.handles().iter().find(|h| h.0 == Handle::Side(side)).unwrap().1;
        // looked at from square to the side's axis, the cursor 3.2 microbricks further out
        let mut way = DVec3::ZERO;
        way[axis] = outwards;
        let mut from = DVec3::ZERO;
        from[(axis + 1) % 3] = 1.0;
        state.drag(Handle::Side(side), at + way * 3.2 - from * 80.0, from, from);
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "side {side}: {:?}", state.problem);
        let (mut low_after, mut high_after) = (low, high);
        if side % 2 == 0 { low_after[axis] -= 3 } else { high_after[axis] += 3 };
        assert_eq!(state.bounds, Some((low_after, high_after)), "side {side}");
        assert_eq!((state.built.bricks.len(), state.built.error), (1, 0.0), "side {side}");
        // the dot is on the side it moved, and the next drag starts from there
        let now = state.handles().iter().find(|h| h.0 == Handle::Side(side)).unwrap().1;
        assert_eq!(now[axis], at[axis] + outwards * 3.0, "side {side}");
        // pushed in through the side opposite, it stops a microbrick short of it
        state.drag(Handle::Side(side), now - way * 60.0 - from * 80.0, from, from);
        state.refresh(|| 0.0);
        let (mut low_thin, mut high_thin) = (low, high);
        if side % 2 == 0 { low_thin[axis] = high[axis] - 1 } else { high_thin[axis] = low[axis] + 1 };
        assert_eq!(state.bounds, Some((low_thin, high_thin)), "side {side}");
    }
    // a cube turned a quarter turn is dragged as it is seen: the side that now faces up moves up
    // (where its bricks are in the workspace, in units: the cube is turned about its middle, which a side moves)
    let stands = |state: &State| {
        let (low, high) = state.bounds.unwrap();
        ([0, 1, 2].map(|k| 2 * low[k] + state.place[k]), [0, 1, 2].map(|k| 2 * high[k] + state.place[k]))
    };
    let mut state = a_cube();
    state.turn(0, false);
    state.refresh(|| 0.0);
    let (low, high) = stands(&state);
    let top = *state.handles().iter().filter(|h| matches!(h.0, Handle::Side(_))).max_by(|a, b| a.1.z.total_cmp(&b.1.z)).unwrap();
    state.drag(top.0, top.1 + DVec3::Z * 4.0 - DVec3::Y * 80.0, DVec3::Y, DVec3::Y);
    state.refresh(|| 0.0);
    assert_eq!(stands(&state), (low, [high[0], high[1], high[2] + 8]));
    // and its dot is still on the side it moved
    assert_eq!(state.handles().iter().find(|h| h.0 == top.0).unwrap().1, top.1 + DVec3::Z * 4.0);
}

/// A hanging basket's width and depth are set apart (the user,
/// 2026-11-19): its dot along x moves its width alone and its dot along
/// y its depth alone, the box staying on its point, and its bowl follows
/// each; equal, the bowl is round.
#[test]
fn a_baskets_width_and_depth_are_dragged_apart() {
    use brickloft_core::tree::Kind;
    let mut state = State::new();
    state.form = Menu::Plant;
    state.preset();
    state.usual_tree(Kind::Basket);
    state.spec.radius = 10.0;
    state.spec.stretch.x = 1.0;
    state.refresh(|| 0.0);
    let dots: Vec<Handle> = state.handles().iter().map(|h| h.0).filter(|h| !matches!(h, Handle::Point(_) | Handle::Move | Handle::Slide(_) | Handle::Spin(_))).collect();
    assert_eq!(dots, [Handle::Rise, Handle::Side(1), Handle::Side(3)]);
    let span = |state: &State| { let (low, high) = state.bounds.unwrap(); [high[0] - low[0], high[1] - low[1]] };
    // (the bowl: its bricks a layer above its lowest, where nothing trails)
    let bowl = |state: &State| {
        let low = state.built.bricks.iter().zip(&state.built.shades).filter(|(_, s)| **s == brickloft_core::furniture::POT).map(|(b, _)| b.min[2]).min().unwrap();
        let at: Vec<&brickloft_core::shapes::CellBrick> = state.built.bricks.iter().zip(&state.built.shades).filter(|(b, s)| **s == brickloft_core::furniture::POT && b.min[2] <= low + 1 && b.min[2] + b.ext[2] > low + 1).map(|(b, _)| b).collect();
        [0, 1].map(|k| at.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap() - at.iter().map(|b| b.min[k]).min().unwrap())
    };
    let (was, round) = (span(&state), bowl(&state));
    assert_eq!(round[0], round[1], "a square box's bowl is round");
    // wider along x alone
    let at = state.handles().iter().find(|h| h.0 == Handle::Side(1)).unwrap().1;
    state.drag(Handle::Side(1), at + DVec3::X * 6.0 - DVec3::Y * 80.0, DVec3::Y, DVec3::Y);
    state.refresh(|| 0.0);
    let (wider, oval) = (span(&state), bowl(&state));
    assert!(wider[0] > was[0] && wider[1] == was[1], "{was:?} to {wider:?}");
    assert!(oval[0] > round[0] && oval[1] == round[1], "the bowl {round:?} to {oval:?}");
    assert_eq!((state.spec.radius, 2.0 * state.spec.radius * state.spec.stretch.x), (10.0, 32.0));
    // deeper along y alone
    let at = state.handles().iter().find(|h| h.0 == Handle::Side(3)).unwrap().1;
    state.drag(Handle::Side(3), at + DVec3::Y * 4.0 - DVec3::X * 80.0, DVec3::X, DVec3::X);
    state.refresh(|| 0.0);
    let deeper = span(&state);
    assert!(deeper[1] > wider[1] && deeper[0] == wider[0], "{wider:?} to {deeper:?}");
    assert_eq!((state.spec.radius, 2.0 * state.spec.radius * state.spec.stretch.x), (14.0, 32.0));
}
#[test]
fn a_cube_made_short_one_way_takes_a_pattern_on_its_broad_face() {
    // a wall: 2 through along x, by dragging its high x side in
    let mut state = a_cube();
    let at = state.handles().iter().find(|h| h.0 == Handle::Side(1)).unwrap().1;
    state.drag(Handle::Side(1), at - DVec3::X * 15.0 - DVec3::Y * 80.0, DVec3::Y, DVec3::Y);
    state.spec.mosaic = Some(brickloft_core::pattern::Mosaic { style: 0, size: 2, bevel: false, border: 1, seed: 1, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] });
    state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: vec![[200, 200, 200, 255], [150, 30, 30, 255], [30, 30, 150, 255]], ..Paint::default() };
    assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
    assert_eq!(state.bounds, Some(([-8, -8, 0], [-6, 9, 17])));
    // tiles, each right through the wall, in more than one colour
    assert_eq!(state.built.shades.len(), state.built.bricks.len());
    assert!(state.built.bricks.len() > 20 && state.built.bricks.iter().all(|b| (b.min[0], b.ext[0]) == (-8, 2)));
    let colours: std::collections::HashSet<_> = state.painted().iter().map(|b| b.1).collect();
    assert!(colours.len() > 1, "the pattern is one colour");
}

#[test]
fn a_form_added_is_a_plain_cube_and_a_duplicate_is_a_copy() {
    let mut state = State::new();
    state.form = Menu::Sphere;
    state.preset();
    state.paint = Paint { mode: crate::paint::Mode::Blend, colours: vec![[200, 30, 30, 255], [20, 40, 220, 255]], axis: 0, width: 3 };
    state.spec.on_grid = 3;
    state.spec.grid = [0.0, 0.0, 0.6, 0.8];
    state.refresh(|| 0.0);
    let (sphere, paint) = (state.full_spec(), state.paint.clone());
    // Duplicate: the same form in the same colours, on its grid
    state.add_copy();
    assert_eq!((state.full_spec(), state.paint.clone(), state.others.len()), (sphere.clone(), paint.clone(), 1));
    // Add to this grid: a cube as the menu starts one, plain, on the same grid at the same angle
    state.add_cube();
    state.refresh(|| 0.0);
    let cube = state.full_spec();
    assert_eq!((cube.form, cube.radius, cube.stretch, cube.fill, cube.points.clone()), (Form::Cube, 8.5, DVec3::ONE, true, vec![cell(0.0, 0.0, 8.0)]));
    assert_eq!((cube.on_grid, cube.grid), (3, [0.0, 0.0, 0.6, 0.8]));
    assert!(cube.cut.is_none() && state.paint == Paint::default() && state.form == Menu::Cube);
    assert_eq!((state.others.len(), state.built.bricks.len()), (2, 1));
    // set down clear of the forms already there
    assert!(state.others.iter().all(|o| o.place[0] < state.place[0]));
    // New grid: the same cube on a level grid of its own
    state.paint = paint;
    state.record();
    state.add_grid();
    let apart = state.full_spec();
    assert_eq!((apart.form, apart.on_grid, apart.grid, state.paint.clone()), (Form::Cube, 4, LEVEL, Paint::default()));
    assert_eq!(state.others.len(), 3);
    // one step to undo
    assert!(state.undo() && state.others.len() == 2 && state.spec.on_grid == 3);
}
