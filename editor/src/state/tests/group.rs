//! A prefab of several grids, pasted: its forms set down, dragged and
//! taken back as one group (see `state::group`).

use super::*;
use brdb::{BString, Brick, BrickSize, BrickType, World};

/// A prefab made in the game on three grids: the world's, a frozen grid at
/// an angle and a level grid standing apart, a fraction of a unit off.
fn three_grids() -> Vec<u8> {
    let micro = BrickType::Procedural { asset: BString::str("PB_DefaultMicroBrick"), size: BrickSize { x: 2, y: 1, z: 1 } };
    let row = |from: i32, n: i32| -> Vec<Brick> { (0..n).map(|i| Brick { asset: micro.clone(), position: (from + 8 * i, 30, 1).into(), ..Default::default() }).collect() };
    let mut world = World::new();
    world.bricks.extend(row(-200, 12));
    let w = (1.0f32 - 0.04 - 0.09).sqrt();
    let grid = |turn: [f32; 4], at: [f32; 3]| brdb::Entity { frozen: true, location: (at[0], at[1], at[2]).into(), rotation: brdb::Quat4f { x: turn[0], y: 0.0, z: turn[2], w: turn[3] }, ..Default::default() };
    world.add_brick_grid(grid([0.2, 0.0, 0.3, w], [47.4, 67.8, 58.7]), row(-20, 6));
    world.add_brick_grid(grid([0.0, 0.0, 0.0, 1.0], [-120.5, 20.0, 7.0]), row(0, 4));
    world.make_prefab();
    // (the grids' entity data is declared with the components, as `brz::prefab` does)
    world.register_all_components();
    world.to_brz_vec().unwrap()
}

/// The forms of a group copied to the game, each grid's bricks (see
/// `brz::bricks_by_grid`).
fn copied(forms: &[Placed]) -> std::collections::BTreeMap<String, Vec<crate::brz::Seen>> {
    crate::brz::bricks_by_grid(&crate::brz::prefab(&[], forms).unwrap().to_brz_vec().unwrap())
}

/// [`copied`] of the same forms, moved as a whole by `by` units of the
/// world: the bricks of the world's grid by that, and every other grid.
fn moved(forms: &[Placed], by: [i32; 3]) -> std::collections::BTreeMap<String, Vec<crate::brz::Seen>> {
    let forms: Vec<Placed> = forms
        .iter()
        .map(|(spec, paint, place)| {
            if on_own_grid(spec) {
                (Spec { grid_at: [0, 1, 2].map(|k| spec.grid_at[k] + by[k] as f64 / 2.0), ..spec.clone() }, paint.clone(), *place)
            } else {
                (spec.clone(), paint.clone(), [0, 1, 2].map(|k| place[k] + by[k]))
            }
        })
        .collect();
    copied(&forms)
}

/// The forms of group `group` in the workspace, the one being edited
/// among them, each grid's in the order of their grids.
fn of_group(state: &State, group: u32) -> Vec<Placed> {
    let mut forms: Vec<Placed> = state.forms().into_iter().filter(|f| f.0.group == group).collect();
    forms.sort_by_key(|f| f.0.on_grid);
    forms
}

/// Pasted beside a form already there, the three grids are three forms
/// of one new group, set down together: copied back, each is where the
/// paste put the whole, to the brick. Dragged by an arrow and by its
/// bricks, the form on the grid at an angle takes the other two with it
/// by the same whole units of the world. And the paste is one step to
/// take back.
#[test]
fn a_prefab_of_several_grids_is_set_down_dragged_and_taken_back_as_one() {
    let mut state = State::new();
    state.refresh(|| 0.0);
    state.record();
    let (forms, said) = crate::brz::foreign(&three_grids()).unwrap();
    assert_eq!((said.grids, said.forms, forms.len()), (3, 3, 3));
    let before = state.others.len();
    state.paste(forms.clone());
    state.refresh(|| 0.0);
    state.record();
    assert_eq!(state.others.len(), before + 3);
    let group = state.spec.group;
    assert!(group != 0);
    assert_eq!(state.forms().iter().filter(|f| f.0.group == group).count(), 3);
    // set down beside the form that was there, all three by as far
    let pasted = of_group(&state, group);
    let level = pasted.iter().find(|f| !on_own_grid(&f.0)).unwrap();
    let by = level.2;
    assert!(by[0] > 0, "not set down beside what was there: {by:?}");
    assert_eq!(copied(&pasted), moved(&forms, by));

    // the form on the grid at an angle edited, alone on its grid; an arrow pulls it 3.3 cells along x: the group goes 7 units
    let k = state.others.iter().position(|o| o.spec.group == group && on_own_grid(&o.spec) && o.spec.grid != crate::state::APART).unwrap();
    state.activate(k);
    state.refresh(|| 0.0);
    assert!(on_own_grid(&state.spec) && state.spec.grid != crate::state::APART);
    let was = of_group(&state, group);
    let (middle, _) = state.gizmo().unwrap();
    let far = middle + DVec3::new(-60.0, -200.0, 40.0);
    assert!(state.hold_arrow(0, far, (middle - far).normalize()));
    state.drag(Handle::Slide(0), far, (middle + DVec3::X * 3.3 - far).normalize(), DVec3::Y);
    assert_eq!(copied(&of_group(&state, group)), moved(&was, [7, 0, 0]));
    // a little further along: the 0.3 left over is not lost
    state.drag(Handle::Slide(0), far, (middle + DVec3::X * 3.6 - far).normalize(), DVec3::Y);
    assert_eq!(copied(&of_group(&state, group)), moved(&was, [7, 0, 0]));
    state.drag(Handle::Slide(0), far, (middle + DVec3::X * 4.0 - far).normalize(), DVec3::Y);
    assert_eq!(copied(&of_group(&state, group)), moved(&was, [8, 0, 0]));

    // dragged by its bricks, 2 cells along its grid's x: in the world that is no whole number of units, so the group goes by the nearest
    let was = of_group(&state, group);
    let place = state.place;
    // (a Bricks form has no dots: held at the middle of its grid's forms, where its arrows stand)
    let (at, _) = state.gizmo().unwrap();
    state.take_hold(at);
    let along = turned_way(state.spec.grid, DVec3::X, false);
    let side = turned_way(state.spec.grid, DVec3::Y, false);
    state.lock = Lock::Axis(1);
    state.drag(Handle::Move, at + along * 2.0 - side * 80.0, side, side);
    let went = turned_way(state.spec.grid, DVec3::X * 4.0, false).round();
    let went = [went.x as i32, went.y as i32, went.z as i32];
    assert!(went != [0; 3]);
    assert_eq!(state.place, place, "it moved within its grid, and not with it");
    assert_eq!(copied(&of_group(&state, group)), moved(&was, went));

    // the drags taken back, one step, and then the paste, one step: the workspace as it was
    state.lock = Lock::Free;
    state.record();
    assert!(state.undo());
    assert_eq!(state.others.len(), before + 3);
    assert_eq!(copied(&of_group(&state, group)), moved(&forms, by));
    assert!(state.undo());
    assert_eq!(state.others.len(), before, "the paste was more than one step");
    assert!(state.forms().iter().all(|f| f.0.group == 0));
}

/// A second paste of the same prefab is a group of its own, and a copy of
/// one of its forms is in none.
#[test]
fn each_paste_is_a_group_of_its_own_and_a_copy_is_in_none() {
    let mut state = State::new();
    state.refresh(|| 0.0);
    let (forms, _) = crate::brz::foreign(&three_grids()).unwrap();
    state.paste(forms.clone());
    let first = state.spec.group;
    state.paste(forms);
    let second = state.spec.group;
    assert!(first != 0 && second != 0 && first != second);
    let grids: std::collections::BTreeSet<u32> = state.forms().iter().filter(|f| f.0.group != 0).map(|f| f.0.on_grid).collect();
    // (each a grid of its own but the first paste's level form, which joined the level grid being worked on: the second was pasted
    // while the last form of the first, on a grid apart, was being edited)
    assert_eq!(grids.len(), 6);
    state.add_copy();
    assert_eq!(state.spec.group, 0);
}
