//! Tests of the editor's state.

use super::*;
use brickloft_core::shapes::Special;

mod build;
mod forms;
mod group;
mod handles;
mod joins;
mod landscape;
pub(crate) mod recolour;

#[test]
fn the_menu_is_in_its_order_and_every_form_of_the_core_has_its_entry() {
    // (no Bricks: a Bricks form is made by dropping a brick from the palette, which every form has)
    assert_eq!(Menu::OFFERED.map(Menu::name), ["Arch", "Circle", "Spline", "Sphere", "Revolve", "Pyramid", "Cube", "Plant", "Landscape", "Furniture", "Maze", "Pillar"]);
    // each entry's form is under that entry again, and so is each form the list leaves out
    let mut state = State::new();
    for menu in Menu::OFFERED.into_iter().chain([Menu::Imported, Menu::Bricks]) {
        assert_eq!(Menu::of(state.form_for(menu)), menu, "{}", menu.name());
    }
    // and an arch with three points or more is an arc or a curve, under Arch still
    state.spec.points = vec![cell(0.0, 0.0, 0.0), cell(4.0, 0.0, 6.0), cell(8.0, 0.0, 0.0)];
    assert_eq!((state.form_for(Menu::Arch), Menu::of(Form::Arc)), (Form::Arc, Menu::Arch));
}

/// A plant as Randomize sets one down, made the way `plant_form` once
/// made it: a whole editor, its form made a plant, its kind chosen.
fn plant_the_long_way(kind: brickloft_core::tree::Kind, height: f64, spread: f64, seed: u64, season: usize) -> (Spec, Paint) {
    let mut plant = State::new();
    plant.form = Menu::Plant;
    plant.preset();
    plant.usual_tree(kind);
    (plant.spec.tree.seed, plant.spec.rise, plant.spec.radius) = (seed, Some(height), spread);
    let (_, paint) = State::plant_form(kind, height, spread, seed, season);
    // (its colours are chosen by its season, as they are below: what is compared is everything else)
    plant.paint.colours = paint.colours.clone();
    use brickloft_core::tree::Kind;
    if matches!(kind, Kind::Oak | Kind::Beech | Kind::Willow | Kind::Kapok) {
        plant.spec.tree.fullness = 100;
    }
    if season == 4 && matches!(kind, Kind::Oak | Kind::Beech | Kind::Birch | Kind::Willow) {
        plant.spec.tree.extras = true;
    }
    (plant.full_spec(), plant.paint)
}

#[test]
fn every_preset_builds() {
    let mut state = State::new();
    // (but a mesh, which has nothing to build until a file is opened for it: see `import::tests`)
    // (and a Bricks form, which the list leaves out and MCP's add_form still starts)
    for form in Menu::OFFERED.into_iter().chain([Menu::Bricks]) {
        state.form = form;
        state.preset();
        assert!(state.refresh(|| 0.0));
        assert_eq!(state.problem, None, "{}", form.name());
        assert!(!state.built.bricks.is_empty(), "{}", form.name());
        let (lo, hi) = state.bounds.expect("a built form has bounds");
        assert!(state.built.bricks.iter().all(|b| (0..3).all(|i| lo[i] <= b.min[i] && b.min[i] + b.ext[i] <= hi[i])));
        assert!((0..3).all(|i| state.built.bricks.iter().any(|b| b.min[i] == lo[i]) && state.built.bricks.iter().any(|b| b.min[i] + b.ext[i] == hi[i])));
        assert!(!state.refresh(|| 0.0), "nothing changed, so nothing should rebuild");
    }
}

/// The Conic arch and Spline's Bézier mode (the user, 2026-11-18):
/// choosing Conic gives the arch its control over the middle, weight 1,
/// the parabola of the arch's height; leaving it drops the control and
/// keeps the crown's height; and a spline in its Bézier mode is the
/// core's Bézier curve, never closed.
#[test]
fn choosing_a_conic_arch_or_the_bezier_mode_keeps_the_dots() {
    let mut state = State::new();
    state.form = Menu::Arch;
    state.preset();
    let feet = state.spec.points.clone();
    let conic = ARCHES.iter().position(|a| a.1 == ArchType::Conic).unwrap();
    state.set_arch(0, conic);
    assert!(state.conic() && state.spec.points.len() == 3 && state.spec.weights == [1.0; 3] && state.full_spec().form == Form::Arch(ArchType::Conic));
    assert_eq!((state.spec.points[0], state.spec.points[2]), (feet[0], feet[1]));
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    state.set_arch(conic, 0);
    assert!(state.has_rise() && state.spec.points == feet && state.full_spec().form == Form::Arch(ArchType::Round));
    // the Spline entry: through its points, or pulled towards them
    state.form = Menu::Spline;
    state.preset();
    state.spec.closed = true;
    state.pulled = true;
    let pulled = state.full_spec();
    assert!(pulled.form == Form::Bezier && !pulled.closed && Menu::of(Form::Bezier) == Menu::Spline);
    state.load_spec(Spec { form: Form::Spline, ..pulled.clone() });
    assert!(!state.pulled);
    state.load_spec(pulled);
    assert!(state.pulled && state.refresh(|| 0.0) && state.problem.is_none());
}

/// A spline stretched long gains dots along its long spans when the
/// drag ends (the user, 2026-11-18): every span then no longer than
/// `LONGEST_SPAN` and a little rounding, the curve moved by under a cell
/// (measured both ways between the two curves), the closing span of a
/// loop counted, the Bézier mode left alone, and never past 64 dots.
#[test]
fn a_spline_stretched_long_gains_dots_and_keeps_its_shape() {
    use brickloft_core::curves::catmull_rom;
    // the furthest any point of one curve is from the other
    let apart = |a: &[DVec3], b: &[DVec3]| a.iter().map(|p| b.windows(2).map(|w| { let (d, t) = (w[1] - w[0], 0.0f64); let t = ((*p - w[0]).dot(d) / d.length_squared().max(1e-12)).clamp(t, 1.0); p.distance(w[0] + d * t) }).fold(f64::MAX, f64::min)).fold(0.0, f64::max);
    let mut state = State::new();
    state.form = Menu::Spline;
    state.preset();
    assert_eq!(state.fill_spline(), 0, "the spline as it starts");
    let mut worst: f64 = 0.0;
    for (far, closed) in [(60.0, false), (150.0, false), (90.0, true)] {
        state.preset();
        state.spec.closed = closed;
        state.spec.points[3] = cell(far, 0.0, 30.0);
        let before = catmull_rom(&state.spec.points, closed).unwrap();
        let added = state.fill_spline();
        let after = catmull_rom(&state.spec.points, closed).unwrap();
        let moved = apart(&before, &after).max(apart(&after, &before));
        worst = worst.max(moved);
        assert!(added >= 2 && moved < 1.0, "stretched to {far}, closed {closed}: {added} dots added, the curve moved {moved:.2}");
        // no span now longer than the limit, but for the rounding of the dots to the lattice (the closing span too)
        let n = state.spec.points.len();
        for k in 0..if closed { n } else { n - 1 } {
            let (a, b) = (state.spec.points[k], state.spec.points[(k + 1) % n]);
            assert!(a.distance(b) <= LONGEST_SPAN + 1.5, "span {k} of {n}: {} long", a.distance(b));
        }
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
    }
    eprintln!("the curve moved {worst:.3} at the most");
    // the Bézier mode is left as it is
    state.pulled = true;
    state.spec.points[3] = cell(300.0, 0.0, 0.0);
    let points = state.spec.points.clone();
    assert!(state.fill_spline() == 0 && state.spec.points == points);
    // never past 64 dots
    state.pulled = false;
    state.spec.points = (0..60).map(|k| cell(k as f64 * 6.0, 0.0, if k % 2 == 0 { 0.0 } else { 6.0 })).collect();
    state.spec.points[59] = cell(390.0, 0.0, 200.0);
    state.fill_spline();
    assert_eq!(state.spec.points.len(), brickloft_core::spec::MOST_POINTS);
}

#[test]
fn an_arc_through_three_points_opens_as_an_arch_with_three() {
    // (as a save or MCP gives one: the panel has no way to add a point the form is drawn through)
    let mut state = State::new();
    state.form = Menu::Arch;
    state.preset();
    let feet = state.spec.points.clone();
    assert!(state.has_rise() && matches!(state.full_spec().form, Form::Arch(_)));
    let mut arc = state.full_spec();
    arc.form = Form::Arc;
    arc.points.insert(1, cell(0.0, 0.0, 6.0));
    state.load_spec(arc);
    assert_eq!((state.form, state.spec.points.len(), state.spec.points[0], state.spec.points[2]), (Menu::Arch, 3, feet[0], feet[1]));
    assert!(!state.has_rise() && state.full_spec().form == Form::Arc);
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    // and with more, the curve through them all
    state.spec.points.insert(2, cell(4.0, 0.0, 4.0));
    assert_eq!(state.full_spec().form, Form::Spline);
    assert!(state.handles().iter().all(|(h, _)| *h != Handle::Rise));
}

#[test]
fn reset_puts_back_the_sizes_and_choices_as_well_as_the_dots() {
    let mut state = State::new();
    state.form = Menu::Pyramid;
    state.preset();
    let dots = state.spec.points.clone();
    state.spec.points[0] += DVec3::new(3.0, 0.0, 2.0);
    // Reset puts back the sizes and choices too, not only the dots
    state.spec.stretch = DVec3::new(2.0, 0.5, 1.0);
    state.spec.symmetric = true;
    state.spec.mirror = [true, true, false];
    state.spec.flip = [true, false, true];
    state.spec.radius = 31.0;
    state.reset();
    let fresh = Spec::default();
    assert_eq!((state.spec.stretch, state.spec.symmetric, state.spec.flip), (fresh.stretch, fresh.symmetric, fresh.flip));
    assert_eq!(state.spec.mirror, fresh.mirror);
    assert_eq!(state.spec.radius, fresh.radius.floor() + 0.5, "a pyramid starts half a cell over a whole radius");
    assert_eq!(state.spec.points, dots);
    // The texture and the colours too (the user, 2026-11-20): to none,
    // and to the form's own colours, the plain colour for an arch, a
    // maze's plain walls' for a maze.
    for (form, to) in [(Menu::Arch, Texture::Glass), (Menu::Arch, Texture::Hedge), (Menu::Cube, Texture::Mosaic(1)), (Menu::Sphere, Texture::Glass), (Menu::Maze, Texture::Hedge)] {
        let mut state = State::new();
        state.form = form;
        state.preset();
        let fresh = state.paint.clone();
        state.set_texture(to);
        assert_ne!(state.paint, fresh, "{form:?} with {to:?} is in its starting colours, or this tests nothing");
        state.reset();
        assert_eq!(state.texture(), Texture::None, "{form:?} with {to:?}");
        assert_eq!(state.paint, fresh, "{form:?} with {to:?}");
    }
}

fn drag_from_click(state: &mut State, handle: Handle, clicked: DVec3, by: f64) {
    let to = clicked + DVec3::Z * by;
    let eye = DVec3::new(to.x, to.y - 300.0, to.z);
    state.drag(handle, eye, (to - eye).normalize(), DVec3::Y);
}

#[test]
fn opening_a_save_replaces_the_workspace_and_can_be_undone() {
    let mut state = State::new();
    state.add_grid();
    state.spec.grid = [0.0, 0.0, 0.6, 0.8];
    state.paint.colours = vec![[9, 8, 7, 255]];
    let saved = state.forms();
    let mut other = State::new();
    other.add_copy();
    other.add_copy();
    let before = other.forms();
    other.open(saved.clone());
    assert_eq!(other.forms(), saved);
    assert_eq!((other.spec.grid, other.paint.colours.clone()), ([0.0, 0.0, 0.6, 0.8], vec![[9, 8, 7, 255]]));
    assert!(other.undo());
    assert_eq!(other.forms(), before);
}

/// A cube with a sphere moved into its corner, the sphere being edited
/// and joined to it with a sharp crease, and the bricks of the two
/// wherever they stand.
fn a_sphere_in_a_cube() -> State {
    let mut state = a_cube();
    state.add_form(Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 0.0)], radius: 10.0, fill: true, ..Spec::default() });
    state.refresh(|| 0.0);
    state.record();
    state.stack = false;
    let to = [0, 1, 2].map(|k| state.others[0].place[k] + [20, 8, 30][k] - state.place[k]);
    state.move_by(to, DVec3::ZERO);
    // (a sharp crease, the least blend, which the tests of a join compare others with)
    state.spec.blend = Some(0.0);
    state.stack = true;
    state.record();
    state
}

fn bricks_where_they_stand(state: &State) -> Vec<(CellBrick, [i32; 3], Option<crate::paint::Rgba>)> {
    let mut all: Vec<_> = state.painted().into_iter().map(|b| (b.0, b.3, b.1)).collect();
    all.sort_by_key(|(b, place, _)| (*place, b.min, b.ext, b.mask));
    all
}

/// A lawn 180 by 120 with square corners, being edited.
fn a_lawn() -> State {
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    let lawn = Spec { points: vec![cell(-90.0, -60.0, 0.0), cell(90.0, -60.0, 0.0), cell(90.0, 60.0, 0.0), cell(-90.0, 60.0, 0.0)], closed: true, protrude: true, radius: 4.0, ..state.full_spec() };
    // (a tuft at every place, as on the lawn of blades these tests were written on: the ground has been plates since 2026-11-22, and at the usual
    // coverage a hill's top or a tile may have no blade, which tests of the highest brick and of a large lawn's many bricks read)
    let lawn = Spec { grass: brickloft_core::grass::Grass { coverage: 100, ..lawn.grass }, ..lawn };
    state.load_spec(lawn);
    state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: crate::paint::palette("grass").to_vec(), ..Paint::default() };
    state.refresh(|| 0.0);
    state
}

/// Wait for every form set down without bricks to be built behind the window, as the frames of a few seconds would.
fn wait_for_plants(state: &mut State) {
    for _ in 0..6000 {
        state.build_owed();
        if state.owed() == 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{} plants were never built", state.owed());
}

/// Wait for the Randomize composed behind the window to be made the
/// landscape, as the frames of a second or two would.
fn wait_for_randomize(state: &mut State) {
    for _ in 0..12000 {
        if state.poll_randomize() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the Randomize was never composed");
}

/// A best-fit search from start to finish.
fn best_now(state: &mut State, only: Option<Handle>) {
    state.snap_best(only);
    while state.search_step() {}
}

#[test]
fn a_saved_form_comes_back_as_it_was() {
    let mut state = State::new();
    state.form = Menu::Sphere;
    state.preset();
    state.cut = Cut::Dome;
    state.spec.radius = 11.0;
    let text = brickloft_core::report::spec_text(&state.full_spec());
    let mut other = State::new();
    other.load_spec(brickloft_core::report::parse_spec(&text).unwrap());
    assert_eq!((other.form, other.cut == Cut::Dome), (Menu::Sphere, true));
    assert_eq!(other.full_spec(), state.full_spec());

    let mut arch = State::new();
    arch.arch = 3;
    arch.spec.rise = Some(5.0);
    other.load_spec(brickloft_core::report::parse_spec(&brickloft_core::report::spec_text(&arch.full_spec())).unwrap());
    assert_eq!((other.form, other.arch), (Menu::Arch, 3));
    assert_eq!(other.full_spec(), arch.full_spec());
}

#[test]
fn a_workspace_holds_several_forms_each_with_its_own_colours() {
    let mut state = State::new(); // an arch
    state.refresh(|| 0.0);
    let arch = state.full_spec();
    let arch_right = state.bounds.unwrap().1[0];
    state.paint.mode = crate::paint::Mode::Solid;
    state.paint.colours = vec![[10, 20, 30, 255]];

    // add a sphere: it becomes the form being edited, clear of the arch
    let mut sphere = State::new();
    sphere.form = Menu::Sphere;
    sphere.preset();
    state.add_form(sphere.full_spec());
    // (built once, as it was set down, and not again at the next frame)
    assert!(!state.refresh(|| 0.0), "built twice");
    assert_eq!((state.form, state.others.len()), (Menu::Sphere, 1));
    // (where it stands is in units, two to a cell)
    assert!(2 * state.bounds.unwrap().0[0] + state.place[0] >= 2 * (arch_right + 4), "the sphere overlaps the arch");
    assert_eq!(state.paint, Paint::default(), "a new form starts with its own colouring");

    // every brick is there, each with its own form's colour
    let all = state.painted();
    assert_eq!(all.len(), state.built.bricks.len() + state.others[0].built.bricks.len());
    assert!(all.iter().filter(|b| b.2 == 0).all(|b| b.1 == Some(Paint::default().colours[0])));
    assert!(all.iter().filter(|b| b.2 == 1).all(|b| b.1 == Some([10, 20, 30, 255])));

    // switch to the arch and back: nothing is rebuilt or lost
    let sphere_spec = state.full_spec();
    state.activate(0);
    assert_eq!(state.full_spec(), arch);
    assert_eq!(state.paint.colours, vec![[10, 20, 30, 255]]);
    assert!(!state.refresh(|| 0.0), "its bricks came with it");
    assert_eq!(state.others[0].spec, sphere_spec);

    // moving a form moves all of it, a unit (half a microbrick) at a time,
    // and changes nothing about it but where it stands
    assert!(state.handles().iter().all(|(h, _)| *h != Handle::Move), "a form has no dot to move it by");
    let bricks = state.built.bricks.clone();
    let at = state.spec.points[0] + DVec3::new(2.0, 0.0, 5.0);
    state.grab = Some(at);
    let eye = DVec3::new(0.0, -80.0, at.z);
    state.lock = Lock::Axis(1);
    state.drag(Handle::Move, eye, (at + DVec3::new(3.4, 0.0, 2.2) - eye).normalize(), DVec3::Y);
    assert_eq!(state.place, [7, 0, 4], "3.4 and 2.2 cells, to the nearest unit");
    assert_eq!(state.spec.points, arch.points);
    assert!(!state.refresh(|| 0.0), "a move is no reason to fit the form again");
    assert_eq!(state.built.bricks, bricks);
    // its dots, and its bricks as drawn and sent, are where it now stands
    assert_eq!(state.handles()[0].1, arch.points[0] + DVec3::new(3.5, 0.0, 2.0));
    assert!(state.painted().iter().filter(|b| b.2 == 0).all(|b| b.3 == [7, 0, 4]));
    // and a second, smaller pull carries on from where the first left it
    assert_eq!(state.grab, Some(at + DVec3::new(3.5, 0.0, 2.0)));

    // By an arrow it moves along that arrow's axis alone, whatever the
    // view and whatever is locked: here along y, which the lock holds.
    let (middle, reach) = state.gizmo().unwrap();
    assert!(reach.iter().all(|r| *r >= 1.5));
    let far = middle + DVec3::new(-60.0, -20.0, 40.0);
    let towards = |p: DVec3| (p - far).normalize();
    assert!(state.hold_arrow(1, far, towards(middle + DVec3::Y * 3.0)));
    let before = state.place;
    // the cursor wanders off the arrow as it goes: 2.3 cells along it, and well aside
    state.drag(Handle::Slide(1), far, towards(middle + DVec3::new(0.0, 5.3, 1.5)), DVec3::X);
    let went = [0, 1, 2].map(|k| state.place[k] - before[k]);
    assert!(went[0] == 0 && went[2] == 0 && (3..=6).contains(&went[1]), "went {went:?}");
    assert_eq!(state.gizmo().unwrap().0, middle + DVec3::Y * went[1] as f64 / 2.0);
    assert!(!state.refresh(|| 0.0) && state.built.bricks == bricks);
    // looking straight down an arrow, there is nowhere along it to take hold
    assert!(!state.hold_arrow(0, middle - DVec3::X * 50.0, DVec3::X));
    state.place = before;
    state.scene += 1;
    state.grab = Some(at + DVec3::new(3.5, 0.0, 2.0));

    // only a form with one size all round is resized by the wheel
    assert!(!state.resize(1.0), "an arch has no single size");
    // each of those changes can be taken back and made again
    state.record();
    let moved = state.place;
    state.spec.thick = 5.0;
    state.record();
    state.paint.colours = vec![[1, 2, 3, 255]];
    state.record();
    assert!(state.undo());
    assert_eq!((state.spec.thick, state.paint.colours.clone()), (5.0, vec![[10, 20, 30, 255]]));
    assert!(state.undo());
    assert_eq!((state.spec.thick, state.place, state.others.len()), (arch.thick, moved, 1));
    assert!(state.redo() && state.redo() && !state.redo());
    assert_eq!((state.spec.thick, state.paint.colours.clone()), (5.0, vec![[1, 2, 3, 255]]));
    // choosing the other form to edit is not a step, and a new change forgets what was undone
    assert!(state.undo());
    state.activate(0);
    state.record();
    state.activate(0);
    state.record();
    assert!(state.redo(), "choosing a form forgot what could be redone");
    assert!(state.undo());
    state.spec.thick = 7.0;
    state.record();
    assert!(!state.redo());
    assert!(state.undo() && state.undo());
    assert_eq!((state.spec.thick, state.place), (arch.thick, moved));
    // a move is a step of its own
    state.place[0] += 3;
    state.record();
    assert!(state.undo());
    assert_eq!(state.place, moved);
    state.refresh(|| 0.0);

    // dragged into the other form with Ctrl held, it stops against it or comes to rest on it
    state.refresh(|| 0.0);
    state.stack = true;
    let overlap = |state: &State| Standing::new(&state.others[0].built.bricks, state.others[0].place).meets(cells_of(&state.built.bricks), state.place);
    assert!(!overlap(&state));
    // where each begins and ends in units, and so how far apart their middles are
    let low = |b: Bounds, place: [i32; 3], k: usize| 2 * b.0[k] + place[k];
    let middle = |b: Bounds, place: [i32; 3], k: usize| b.0[k] + b.1[k] + place[k];
    let (other, theirs, mine, before) = (state.others[0].bounds.unwrap(), state.others[0].place, state.bounds.unwrap(), state.place);
    // straight at the middle of it (the drag is in the plane facing the eye, so not along y)
    let aim = [middle(other, theirs, 0) - middle(mine, before, 0), 0, low(other, theirs, 2) - low(mine, before, 2)];
    state.lock = Lock::Free;
    let at = state.handles()[0].1;
    state.grab = Some(at);
    let target = at + DVec3::new(aim[0] as f64, aim[1] as f64, aim[2] as f64) / 2.0;
    state.drag(Handle::Move, target + DVec3::new(0.0, -200.0, 0.0), DVec3::Y, DVec3::Y);
    assert_ne!(state.place, before, "it did not move at all");
    assert!(!overlap(&state), "the two forms overlap");
    // not where it was aimed, which is inside the other, but up or aside from there
    let went = [0, 1, 2].map(|k| state.place[k] - before[k]);
    let off: Vec<i32> = (0..3).map(|k| went[k] - aim[k]).filter(|d| *d != 0).collect();
    assert!(off.len() == 1 && (went[2] - aim[2]) >= 0, "aimed {aim:?}, went {went:?}");
    // resting on it or against it: one unit back the way it came would overlap
    let back = (0..3).find(|&k| went[k] != aim[k]).unwrap();
    state.place[back] -= (went[back] - aim[back]).signum();
    assert!(overlap(&state), "it stopped short of the other form");
    state.place = before;

    // removing the form being edited leaves the other; the last cannot go
    state.remove_active();
    assert_eq!((state.form, state.others.len()), (Menu::Sphere, 0));
    let before = state.spec.radius;
    assert!(state.resize(-1.0) && state.spec.radius == before - 1.0);
    assert!(state.resize(-1000.0) && state.spec.radius == 0.5);
    state.remove_active();
    assert_eq!(state.form, Menu::Sphere);
}

/// A cube as the menu starts one, built.
fn a_cube() -> State {
    let mut state = State::new();
    state.form = Menu::Cube;
    state.preset();
    state.refresh(|| 0.0);
    state
}

/// A bookcase as the menu starts one, built.
fn a_bookcase() -> State {
    let mut state = State::new();
    state.form = Menu::Furniture;
    state.preset();
    state.refresh(|| 0.0);
    state
}

/// How many shelves, bays and books the bookcase being edited has.
fn counted(state: &State) -> (usize, usize, usize) {
    let spec = state.full_spec().snapped();
    let count = brickloft_core::furniture::Model::new(&spec.furniture, brickloft_core::spec::cube_sides(&spec, spec.points[0]), spec.max_ext).unwrap().count;
    (count.shelves, count.bays, count.books)
}

/// An oak, built, with its build noted as the frame loop notes it.
fn an_oak() -> State {
    let mut state = State::new();
    state.form = Menu::Plant;
    state.preset();
    state.usual_tree(brickloft_core::tree::Kind::Oak);
    state.refresh(|| 0.0);
    state.record();
    state
}
