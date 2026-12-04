//! Tests of forms that touch: joined, blended, cut out, pushed clear.

use super::*;

#[test]
fn reshaping_a_form_into_its_neighbour_joins_them_and_leaves_the_neighbour_where_it_was() {
    let mut state = State::new();
    state.form = Menu::Sphere;
    state.preset();
    state.spec.radius = 4.5;
    state.refresh(|| 0.0);
    let mut ball = State::new();
    ball.form = Menu::Sphere;
    ball.preset();
    ball.spec.radius = 4.5;
    state.add_form(ball.full_spec());
    state.refresh(|| 0.0);
    let overlap = |state: &State| Standing::new(&state.others[0].built.bricks, state.others[0].place).meets(cells_of(&state.built.bricks), state.place);
    assert!(!overlap(&state) && !state.joined());
    let (was, bricks) = (state.others[0].place, state.others[0].built.bricks.clone());
    // grown until it would swallow half of the other: the other stays put, whole, and the two are joined by a smooth union
    state.spec.radius = 12.5;
    assert!(state.refresh(|| 0.0));
    assert!(overlap(&state) && state.spec.blend == Some(SMOOTH_BLEND));
    assert_eq!((state.others[0].place, &state.others[0].built.bricks), (was, &bricks), "the other form moved or changed");
    // shrunk clear of it again, the join is let go
    state.spec.radius = 4.5;
    assert!(state.refresh(|| 0.0));
    assert!(!overlap(&state) && !state.joined());
}

#[test]
fn a_form_moved_goes_into_another_and_gives_up_the_room_they_share_and_with_ctrl_stops_against_it() {
    let ball = |radius: f64| Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 0.0)], radius, ..Spec::default() };
    let mut state = State::new();
    state.load_spec(ball(8.0));
    state.refresh(|| 0.0);
    state.add_form(ball(6.0));
    state.refresh(|| 0.0);
    // (the form being edited is the smaller ball, set down clear of the larger)
    let apart = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
    let overlap = |state: &State| Standing::new(&state.others[0].built.bricks, state.others[0].place).meets(cells_of(&state.built.bricks), state.place);
    let boxes_meet = |all: &[Painted]| all.iter().enumerate().any(|(n, a)| all[n + 1..].iter().any(|b| a.2 != b.2 && (0..3).all(|k| 2 * a.0.min[k] + a.3[k] < 2 * (b.0.min[k] + b.0.ext[k]) + b.3[k] && 2 * b.0.min[k] + b.3[k] < 2 * (a.0.min[k] + a.0.ext[k]) + a.3[k])));
    // with Ctrl it stops against the other
    state.stack = true;
    state.move_by(apart, DVec3::ZERO);
    assert!(!overlap(&state) && !state.joined());
    let whole = state.painted().iter().filter(|b| b.2 == 0).count();
    // without it, it goes all the way in, most of the way to the other's middle, and is joined by a smooth union
    state.stack = false;
    let most = [0, 1, 2].map(|k| (state.others[0].place[k] - state.place[k]) * 2 / 3);
    state.move_by(most, DVec3::ZERO);
    assert!(overlap(&state) && state.spec.blend == Some(SMOOTH_BLEND), "it did not go in");
    // no brick's box overlaps a brick of the other form, and the joined one has lost bricks but not all
    let all = state.painted();
    assert!(!boxes_meet(&all), "two forms' bricks share room");
    // The other form is its own bricks away from the seam, and fitted
    // afresh at it: it was whole before the join was a refit, which
    // left a notch all round the seam where the joined form's sloped
    // bricks were left out.
    let own = &state.others[0].built.bricks;
    let kept = all.iter().filter(|b| b.2 == 1 && own.contains(&b.0)).count();
    assert!(kept > own.len() / 4 && kept < own.len(), "{kept} of the other form's {} bricks are its own", own.len());
    let left: i32 = all.iter().filter(|b| b.2 == 0).map(|b| b.0.ext.iter().product::<i32>()).sum();
    let had: i32 = state.built.bricks.iter().map(|b| b.ext.iter().product::<i32>()).sum();
    assert!(left > had / 4 && left < had, "{left} of {had} cells left, from {whole} bricks");
    // reshaping the other form does not push the joined one out of it
    state.activate(0);
    state.spec.radius = 9.0;
    state.refresh(|| 0.0);
    assert!(state.others[0].spec.blend.is_some() && Standing::new(&state.others[0].built.bricks, state.others[0].place).meets(cells_of(&state.built.bricks), state.place), "the joined form was pushed out");
    // moved with Ctrl, it is set clear again
    state.activate(0);
    state.stack = true;
    state.move_by([2, 0, 0], DVec3::ZERO);
    assert!(!overlap(&state) && !state.joined());
    assert!(!boxes_meet(&state.painted()));
}

#[test]
fn a_join_and_its_blend_come_back_with_undo_and_with_a_save() {
    let mut state = a_sphere_in_a_cube();
    assert_eq!(state.spec.blend, Some(0.0));
    let sharp = bricks_where_they_stand(&state);
    // a blend rounds the join: more room is filled, and the bricks differ
    state.spec.blend = Some(4.0);
    state.record();
    let round = bricks_where_they_stand(&state);
    let room = |all: &[(CellBrick, [i32; 3], Option<crate::paint::Rgba>)]| all.iter().map(|b| b.0.volume()).sum::<f64>();
    assert!(room(&round) > room(&sharp) + 20.0, "a blend of 4 added {} cells to the join", room(&round) - room(&sharp));
    // undo takes the blend back and leaves the join; again, and the sphere is out of the cube
    assert!(state.undo());
    state.refresh(|| 0.0);
    assert_eq!(state.spec.blend, Some(0.0));
    assert!(bricks_where_they_stand(&state) == sharp, "undo did not bring the sharp join back");
    assert!(state.undo());
    state.refresh(|| 0.0);
    assert!(!state.joined());
    assert!(state.redo() && state.redo());
    state.refresh(|| 0.0);
    assert_eq!(state.spec.blend, Some(4.0));
    assert!(bricks_where_they_stand(&state) == round, "redo did not bring the blend back");
    // a save holds the join and its blend, and opening it builds the same bricks
    let saved = crate::store::describe(&state.forms());
    let mut opened = State::new();
    opened.open(crate::store::forms_in(&saved).unwrap());
    opened.refresh(|| 0.0);
    assert_eq!(opened.spec.blend, Some(4.0));
    assert!(bricks_where_they_stand(&opened) == round, "a save opened again is not the same bricks");
}

#[test]
fn a_form_cut_out_of_another_builds_none_of_its_own_bricks_and_comes_back_with_undo_a_save_and_a_copy() {
    let mut state = a_sphere_in_a_cube();
    let joined = bricks_where_they_stand(&state);
    let room = |all: &[(CellBrick, [i32; 3], Option<crate::paint::Rgba>)]| all.iter().map(|b| b.0.volume()).sum::<f64>();
    let cube: f64 = state.others[0].built.bricks.iter().map(|b| b.volume()).sum();
    assert!(state.ghosts().is_empty());
    state.spec.carve = true;
    assert!(state.refresh(|| 0.0) || state.scene > 0);
    state.record();
    // the sphere is drawn as glass and none of it is built; the cube has a hollow where it stood
    let cut = bricks_where_they_stand(&state);
    assert!(state.painted().iter().all(|b| b.2 == 1), "a brick of the form cut out was built");
    assert_eq!(state.ghosts().len(), state.built.bricks.len());
    assert!(room(&cut) < cube - 200.0 && room(&cut) > cube / 2.0 && room(&joined) > cube + 200.0, "{} cells of a cube of {cube}, and {} joined", room(&cut), room(&joined));
    // undo and redo
    assert!(state.undo());
    state.refresh(|| 0.0);
    assert!(!state.spec.carve && bricks_where_they_stand(&state) == joined, "undo did not fill the hole");
    assert!(state.redo());
    state.refresh(|| 0.0);
    assert!(state.spec.carve && bricks_where_they_stand(&state) == cut, "redo did not cut it again");
    // a save, and a copy of both forms
    let mut opened = State::new();
    opened.open(crate::store::forms_in(&crate::store::describe(&state.forms())).unwrap());
    opened.refresh(|| 0.0);
    assert!(opened.spec.carve && bricks_where_they_stand(&opened) == cut, "a save opened again is not the same bricks");
    state.pick_all();
    let (bricks, forms) = state.copied();
    assert!(bricks.len() == cut.len() && forms.len() == 2 && forms[0].0.carve && forms[0].0.blend == Some(0.0));
    // moved without Ctrl it is set clear, and is a sphere of bricks again
    state.move_by([2, 0, 0], DVec3::ZERO);
    assert!(!state.joined() && state.ghosts().is_empty() && state.painted().iter().any(|b| b.2 == 0));
}

#[test]
fn a_form_joined_half_a_microbrick_off_is_moved_onto_the_other_forms_cells() {
    let fresh = |state: &State| {
        let own: Vec<&[CellBrick]> = std::iter::once(&*state.built).chain(state.others.iter().map(|o| &*o.built)).map(|b| b.bricks.as_slice()).collect();
        state.painted().iter().filter(|b| b.0.mask != brickloft_core::shapes::CUBE && !own[b.2].contains(&b.0)).count()
    };
    let mut state = a_cube();
    state.add_form(Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 0.0)], radius: 10.0, fill: true, ..Spec::default() });
    state.refresh(|| 0.0);
    let cube = state.others[0].place;
    let off = |state: &State| [0, 1, 2].map(|k| (state.place[k] - cube[k]).rem_euclid(2));
    // dragged with Ctrl to a place an odd unit off along x and z, it stops a unit short of the pointer on each
    state.stack = false;
    let to = [0, 1, 2].map(|k| cube[k] + [21, 8, 31][k] - state.place[k]);
    state.move_by(to, DVec3::ZERO);
    assert_eq!((off(&state), [0, 1, 2].map(|k| state.place[k] - cube[k])), ([0; 3], [21 - to[0].signum(), 8, 31 - to[2].signum()]));
    assert!(fresh(&state) > 20, "the join was not fitted afresh");
    // and goes on a whole microbrick at a time: one more unit moves nothing, two move two
    let at = state.place;
    state.move_by([1, 0, -1], DVec3::ZERO);
    assert_eq!(state.place, at);
    state.move_by([2, 0, -3], DVec3::ZERO);
    assert_eq!(state.place, [at[0] + 2, at[1], at[2] - 2]);
    state.stack = true;
    // set half off by other means (a save from before, or Claude), it is settled when next looked at, and that is said
    state.place[1] += 1;
    state.toast = None;
    state.refresh(|| 0.0);
    assert!(off(&state) == [0; 3] && state.toast.is_some() && fresh(&state) > 20);
    assert!(state.unblended().is_none());
}

#[test]
fn a_workspace_opened_with_a_form_joined_half_a_microbrick_off_is_settled_the_first_time_it_is_built() {
    // the joined form is not the one being edited, and the one that is has not been built when the workspace is opened
    let cube = Spec { form: Form::Cube, points: vec![cell(0.0, 0.0, 8.0)], radius: 8.5, fill: true, ..Spec::default() };
    let ball = Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 0.0)], radius: 10.0, fill: true, blend: Some(3.0), ..Spec::default() };
    let mut state = State::new();
    state.open(vec![(cube, Paint::default(), [0; 3]), (ball, Paint::default(), [9, 4, 31])]);
    state.refresh(|| 0.0);
    assert_eq!(state.others[0].place, [10, 4, 32], "the joined form was left half a microbrick off");
    let own = &state.others[0].built.bricks;
    assert!(state.painted().iter().filter(|b| b.2 == 1 && b.0.mask != brickloft_core::shapes::CUBE && !own.contains(&b.0)).count() > 20, "the join was not fitted afresh");
}

#[test]
fn a_join_is_the_same_bricks_whichever_of_its_forms_is_being_edited() {
    let mut state = a_sphere_in_a_cube();
    state.spec.blend = Some(2.0);
    let before = bricks_where_they_stand(&state);
    state.activate(0);
    assert!(state.spec.form == Form::Cube && bricks_where_they_stand(&state) == before, "editing the cube changed the join");
    // and both of them joined, as when the cube is then moved with Ctrl too
    state.spec.blend = Some(0.0);
    let both = bricks_where_they_stand(&state);
    state.activate(0);
    assert!(bricks_where_they_stand(&state) == both, "with both forms joined, choosing the other to edit changed the join");
}

#[test]
fn a_join_is_put_together_once_and_not_for_every_change_of_colour() {
    let mut state = a_sphere_in_a_cube();
    state.painted();
    let first = state.joins.borrow().as_ref().map(|j| j.1[0].clone()).unwrap();
    state.paint.colours = vec![[200, 30, 30, 255]];
    state.others[0].picked = true;
    let recoloured = state.painted();
    assert!(Arc::ptr_eq(&first, &state.joins.borrow().as_ref().unwrap().1[0]), "a change of colour put the join together again");
    assert!(recoloured.iter().any(|b| b.1 == Some([200, 30, 30, 255])));
    // moving a form, or changing its blend, does
    state.spec.blend = Some(1.0);
    state.painted();
    assert!(!Arc::ptr_eq(&first, &state.joins.borrow().as_ref().unwrap().1[0]));
}

#[test]
fn a_cube_joined_to_a_cube_is_cut_into_a_few_blocks_and_not_into_cells() {
    let mut state = State::new();
    state.form = Menu::Cube;
    state.preset();
    state.refresh(|| 0.0);
    state.add_cube();
    state.refresh(|| 0.0);
    // moved a third of the way into the other, off its lines by an odd unit each way
    let towards = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
    state.stack = false;
    state.move_by([towards[0] * 2 / 3 + 1, towards[1] * 2 / 3 + 1, 11], DVec3::ZERO);
    assert!(state.joined());
    // (a sharp crease: a rounded join is fitted afresh, and is cells and slopes, not blocks)
    state.spec.blend = Some(0.0);
    let all = state.painted();
    let mine: Vec<&Painted> = all.iter().filter(|b| b.2 == 0).collect();
    // what is left of a cube with a corner taken out is a handful of blocks, and most of the cube
    let cells: i32 = mine.iter().map(|b| b.0.ext.iter().product::<i32>()).sum();
    assert!(cells > 17 * 17 * 17 / 2 && cells < 17 * 17 * 17, "{cells} cells left");
    assert!(mine.len() <= 12, "{} bricks for a cube with a corner out", mine.len());
    assert!(mine.iter().any(|b| b.0.ext.iter().product::<i32>() > 500), "no large block is left");
    // no two bricks of the two cubes share room, and the other cube is whole
    let unit_box = |b: &Painted| ([0, 1, 2].map(|k| 2 * b.0.min[k] + b.3[k]), [0, 1, 2].map(|k| 2 * (b.0.min[k] + b.0.ext[k]) + b.3[k]));
    for (n, a) in all.iter().enumerate() {
        let a_box = unit_box(a);
        assert!(all[n + 1..].iter().all(|b| { let b_box = unit_box(b); (0..3).any(|k| a_box.1[k] <= b_box.0[k] || b_box.1[k] <= a_box.0[k]) }), "two bricks share room");
    }
    assert_eq!(all.iter().filter(|b| b.2 == 1).count(), 1);
}

#[test]
fn a_form_far_from_another_is_not_compared_with_it_cell_by_cell() {
    // a cube beside a large sphere: the sphere's cells are never listed while the cube is resized clear of it
    let mut state = State::new();
    state.load_spec(Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 30.0)], radius: 30.0, fill: true, ..Spec::default() });
    state.refresh(|| 0.0);
    let sphere = Standing::new(&state.built.bricks, state.place);
    let cube = [CellBrick { special: Special::NONE, mask: 0xff, min: [0, 0, 0], ext: [17, 17, 17] }];
    assert!(!sphere.meets(cells_of(&cube), [200, 0, 0]) && sphere.cells.get().is_none(), "the sphere's cells were listed for a cube nowhere near it");
    // touching its box is enough to look, and inside it they meet
    assert!(sphere.meets(cells_of(&cube), [0, 0, 40]) && sphere.cells.get().is_some());
}

#[test]
fn forms_overlap_within_their_shared_box_as_their_cells_do() {
    // `overlap` against `Standing::meets`, which lists every cell: random bricks, each form an odd or even unit off the other along each axis
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = |below: i32| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as i32
    };
    let (mut met, mut apart) = (0, 0);
    for _ in 0..400 {
        let mut bricks = || (0..1 + next(6)).map(|_| CellBrick { special: Special::NONE, mask: 0xff, min: [next(12) - 6, next(12) - 6, next(12) - 6], ext: [1 + next(4), 1 + next(4), 1 + next(4)] }).collect::<Vec<_>>();
        let (a, b) = (bricks(), bricks());
        let (a_at, b_at) = ([next(5) - 2, next(5) - 2, next(5) - 2], [next(9) - 4, next(9) - 4, next(9) - 4]);
        let cells = Standing::new(&a, a_at).meets(cells_of(&b), b_at);
        assert_eq!(overlap(&a, bricks_box(&a), a_at, &b, bricks_box(&b), b_at), cells, "{a:?} at {a_at:?} and {b:?} at {b_at:?}");
        assert_eq!(overlap(&b, bricks_box(&b), b_at, &a, bricks_box(&a), a_at), cells, "the other way round");
        if cells { met += 1 } else { apart += 1 }
    }
    // (both answers are tried often)
    assert!(met > 50 && apart > 50, "{met} met, {apart} apart");
}

#[test]
fn joined_forms_are_drawn_apart_while_one_is_dragged_and_together_when_it_is_let_go() {
    let mut state = State::new();
    state.form = Menu::Cube;
    state.preset();
    state.refresh(|| 0.0);
    state.add_cube();
    state.refresh(|| 0.0);
    let towards = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
    state.stack = false;
    state.move_by([towards[0] * 2 / 3, towards[1] * 2 / 3, 10], DVec3::ZERO);
    assert!(state.joined());
    let together = state.painted();
    assert!(together.len() > 2, "the two cubes were not cut into one build");
    // dragged: each its own one brick, and what is drawn of the one being edited does not change as it goes
    state.moving = true;
    assert_eq!(state.painted().len(), 2);
    let (own, rest) = state.drawn_from();
    state.move_by([2, 0, 0], DVec3::ZERO);
    assert!(state.drawn_from().0 == own && state.drawn_from().1 == rest);
    // let go: one build again
    state.moving = false;
    assert!(state.painted().len() > 2 && state.drawn_from().0 != own);
}

#[test]
fn a_slow_join_is_drawn_apart_with_a_bar_until_it_comes_and_copied_whole() {
    let mut state = a_sphere_in_a_cube();
    state.spec.blend = Some(2.0);
    let joined = state.painted();
    let mut state = a_sphere_in_a_cube();
    state.spec.blend = Some(2.0);
    // as a join that outlasts the window's wait would be
    state.patience_ms = 0.0;
    let own = state.built.bricks.len() + state.others[0].built.bricks.len();
    let apart = state.painted();
    assert!(apart.len() == own && apart != joined, "drawn as the forms' own bricks while the join is put together");
    assert_eq!(state.jobs().iter().map(|j| (j.name.as_str(), j.cancel)).collect::<Vec<_>>(), vec![("Joining the forms", None)]);
    // the view is told when it has come, and draws it
    let scene = state.scene;
    for _ in 0..6000 {
        if state.poll_join() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(state.scene > scene && state.jobs().is_empty());
    assert_eq!(state.painted(), joined);
    // what is copied or saved is joined, whatever the window's wait
    let mut copying = a_sphere_in_a_cube();
    copying.spec.blend = Some(2.0);
    copying.patience_ms = 0.0;
    assert_eq!(copying.painted_whole(), joined);
}

/// A form that gains its bricks while forms are joined, as a landscape's
/// plant arriving does, is drawn apart on the last join until its own
/// join comes, and the other forms keep their bricks and their prints, so
/// the view gives the card only the new form (plants34: each arrival had
/// every brick of a lawn and its 770 plants coloured and taken again).
#[test]
fn a_form_given_its_bricks_is_drawn_on_the_last_join_and_the_others_are_not_made_again() {
    let mut state = a_sphere_in_a_cube();
    let cube = state.others[0].spec.clone();
    let far = [0, 1, 2].map(|k| state.others[0].place[k] + [400, 0, 0][k]);
    state.others.push(Item { spec: cube.clone(), paint: Paint::default(), place: far, built: Default::default(), bounds: None, picked: false, owed: true });
    let before = state.prints();
    let kept: Vec<_> = state.joins.borrow().as_ref().unwrap().1.clone();
    // its bricks come, and its join is put together behind the window
    state.others[1].built = std::sync::Arc::new(brickloft_core::spec::build(&cube).unwrap());
    state.others[1].owed = false;
    state.patience_ms = 0.0;
    let standing_in = state.prints();
    let parts = state.joins.borrow().as_ref().unwrap().1.clone();
    assert!((0..2).all(|n| Arc::ptr_eq(&parts[n], &kept[n])), "the forms that had bricks were not drawn on the last join");
    assert_eq!(standing_in[..2], before[..2]);
    assert_eq!(parts[2].pieces.len(), state.others[1].built.bricks.len(), "the new form is drawn apart, whole");
    // and the join, when it comes, is the forms as one, with the two it does not touch as they were
    let whole = state.painted_whole();
    assert!(!state.joins.borrow().as_ref().unwrap().2);
    assert_eq!(state.prints()[..2], before[..2], "a form far from the others changed their bricks");
    assert_eq!(whole.iter().filter(|b| b.2 == 2).count(), state.others[1].built.bricks.len());
}

/// A form's share of a join coloured and sorted into tiles on the join's
/// thread (`state::drawing`) is what the window's thread makes of the same
/// bricks: the solid bricks in the same colours, tiles and order, and the
/// same bricks seen through. A drawing made by another colouring is not
/// given: a form picked since is coloured by the window again (waves39).
#[test]
fn drawn_like_the_window() {
    let mut state = a_sphere_in_a_cube();
    state.spec.blend = Some(2.0);
    // (a join behind the window, as a lawn's is)
    state.patience_ms = 0.0;
    state.prints();
    for _ in 0..6000 {
        if state.poll_join() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (painted, drawings) = state.painted_of(&|_| true);
    assert!(painted.is_empty() && drawings.iter().all(Option::is_some), "every fitted form is drawn on the join's thread");
    for (form, drawing) in drawings.iter().enumerate() {
        drawn_as_the_window_draws(&state, form, drawing.as_ref().unwrap());
    }
    // (and drawn again from the same pieces, its bricks seen through are the last drawing's, which the view then lays not again: see `own_seen_laid` in lib.rs)
    let parts = state.joins.borrow().as_ref().unwrap().1.clone();
    let shown = (&*state.built, &state.paint, state.bounds, state.place, &state.spec);
    let last = drawings[0].as_ref().unwrap();
    let again = super::drawing::draw(shown, &parts[0], last.by.clone(), Some(last));
    assert!(Arc::ptr_eq(&again.seen, &last.seen) && again.solid == last.solid);
    state.others[0].picked = true;
    let (painted, drawings) = state.painted_of(&|_| true);
    assert!(drawings[0].is_some() && drawings[1].is_none() && painted.iter().all(|b| b.2 == 1));
}

/// `drawing` is form `form` of `state` as the window's thread colours and
/// sorts it (see `drawn_like_the_window`).
pub(super) fn drawn_as_the_window_draws(state: &State, form: usize, drawing: &super::drawing::Drawing) {
    let all = state.painted();
    let (waters, picked) = (state.waters(), state.picked());
    let mine = all.iter().filter(|b| b.2 == form);
    let solid: Vec<crate::tiles::Drawn> = mine.clone().filter(|b| seen_through(&waters, b.1, form).is_none()).map(|b| (b.0, drawn_colour(b.1, (form > 0).then_some(picked[form])), [false; 3])).collect();
    let seen: Vec<_> = mine.filter(|b| seen_through(&waters, b.1, form).is_some()).map(|b| (b.0, b.1)).collect();
    assert!(!solid.is_empty());
    assert_eq!(drawing.solid, crate::tiles::sorted(solid.into_iter(), drawing.solid.side), "form {form}'s solid bricks");
    assert_eq!(*drawing.seen, seen, "form {form}'s bricks seen through");
}

/// A plant built behind the window is coloured and sorted into tiles on
/// the thread that built it, as it is drawn apart while the join of its
/// wave is put together (`State::stand_in`), and the view takes that
/// drawing: what the window's thread would have made (waves40).
#[test]
fn a_form_built_behind_the_window_is_drawn_apart_on_its_thread_as_the_window_draws_it() {
    let mut state = a_sphere_in_a_cube();
    let cube = state.others[0].spec.clone();
    let paint = Paint { mode: crate::paint::Mode::Blend, ..Paint::default() };
    let far = [0, 1, 2].map(|k| state.others[0].place[k] + [400, 0, 0][k]);
    state.others.push(Item { spec: cube.clone(), paint: paint.clone(), place: far, built: Default::default(), bounds: None, picked: false, owed: true });
    state.prints();
    // its bricks come, as `owed`'s thread sends them
    let built = brickloft_core::spec::build(&cube).unwrap();
    let part = Part::drawn_apart((&built, &paint, bounds_of(&built), [0; 3], &cube), Some(false));
    let mut apart = std::mem::take(&mut state.apart);
    assert!(State::settle_owed(&mut state.others, &mut apart, &cube, Ok((built, part))));
    state.apart = apart;
    state.patience_ms = 0.0;
    state.prints();
    assert!(state.joins.borrow().as_ref().unwrap().2, "drawn apart while its join is put together");
    let (painted, drawings) = state.painted_of(&|form| form == 2);
    assert!(painted.is_empty(), "coloured on the window's thread");
    drawn_as_the_window_draws(&state, 2, drawings[2].as_ref().unwrap());
    // and forgotten once the join that covers it has come
    for _ in 0..6000 {
        if state.poll_join() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    state.prints();
    state.build_owed();
    assert!(state.apart.is_empty());
}
