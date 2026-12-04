//! Tests of building: behind the window, cancelling, failures, and best fit.

use super::*;

#[test]
fn a_form_is_measured_once_the_mouse_is_let_go() {
    let mut state = State::new();
    state.form = Menu::Sphere;
    state.preset();
    state.refresh(|| 0.0);
    assert!(state.built.solid > 0.0 && !state.built.unmeasured);
    // dragged: bricks, and no measurement
    state.busy = true;
    state.spec.radius += 2.0;
    assert!(state.refresh(|| 0.0));
    assert!(state.built.unmeasured && state.built.solid == 0.0 && !state.built.bricks.is_empty());
    let bricks = state.built.bricks.clone();
    assert!(!state.refresh(|| 0.0), "nothing changed, and it is still being dragged");
    // let go: the same bricks, measured
    state.busy = false;
    assert!(state.refresh(|| 0.0));
    assert!(!state.built.unmeasured && state.built.solid > 0.0 && state.built.error > 0.0);
    assert_eq!(state.built.bricks, bricks);
    assert!(!state.refresh(|| 0.0));
}

#[test]
fn taking_a_change_back_builds_only_the_forms_it_changed() {
    let mut state = State::new();
    state.load_spec(Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 12.0)], radius: 12.0, fill: true, ..Spec::default() });
    state.refresh(|| 0.0);
    state.record();
    state.add_cube();
    state.refresh(|| 0.0);
    state.record();
    // the cube is moved, and the move taken back: the sphere's bricks are the very ones it had
    let bricks = state.others[0].built.bricks.as_ptr();
    let was = state.place;
    state.stack = true;
    state.move_by([0, 0, 6], DVec3::ZERO);
    state.record();
    assert!(state.undo() && state.place == was);
    assert_eq!(state.others[0].built.bricks.as_ptr(), bricks, "the sphere was built again for a move of the cube");
    // and the cube's own, with nothing owed to be built
    assert!(!state.built.bricks.is_empty() && !state.refresh(|| 0.0));
    // a form that did change is built: the cube resized, and the resize taken back
    let size = state.built.bricks[0].ext;
    state.spec.radius += 4.0;
    state.refresh(|| 0.0);
    state.record();
    assert_ne!(state.built.bricks[0].ext, size);
    assert!(state.undo());
    state.refresh(|| 0.0);
    assert_eq!(state.built.bricks[0].ext, size);
    assert_eq!(state.others[0].built.bricks.as_ptr(), bricks);
}

#[test]
fn taking_back_a_change_of_colour_builds_nothing_of_a_form_cut_out_of_another() {
    // (`restore` once kept a form's bricks under a key that did not strip
    // `carve`, which `rebuild` does: a carved form being edited was built
    // again after every undo, redo, open and change from MCP)
    let mut state = a_sphere_in_a_cube();
    state.spec.carve = true;
    state.refresh(|| 0.0);
    state.record();
    let bricks = state.built.bricks.as_ptr();
    state.paint.colours[0] = [10, 20, 30, 255];
    state.record();
    assert!(state.undo());
    assert!(!state.refresh(|| 0.0), "the carved form was built again for a change of colour taken back");
    assert_eq!(state.built.bricks.as_ptr(), bricks);
}

#[test]
fn a_form_just_added_has_its_own_bricks_and_not_the_last_forms() {
    let mut state = State::new();
    state.load_spec(Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 12.0)], radius: 12.0, fill: true, ..Spec::default() });
    state.refresh(|| 0.0);
    let sphere = state.built.bricks.len();
    assert!(sphere > 50);
    // (as a form slow to build would leave it: the next build would be made behind the window)
    state.build_ms = 1000.0;
    state.add_cube();
    // before anything is built again: one brick, the cube's, and the sphere set down whole beside it
    assert_eq!((state.built.bricks.len(), state.others[0].built.bricks.len()), (1, sphere));
    // and its first build is made at once, not behind the window
    state.refresh_behind(|| 0.0);
    assert!(!state.fitting() && state.built.bricks.len() == 1 && state.form == Menu::Cube);
}

#[test]
fn a_form_slow_to_build_is_built_on_another_thread_and_shown_when_it_is_done() {
    let wait = |state: &mut State| {
        for _ in 0..4000 {
            if state.refresh_behind(|| 0.0) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    };
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    state.refresh(|| 0.0);
    let flat = state.built.bricks.clone();
    // (as a lawn large enough to be slow would have it)
    state.build_ms = 1000.0;
    // a touch of the brush: nothing is built here, the lawn on screen is the one it was, and a build is under way
    state.spec.pulls.push((DVec3::new(4.0, 2.0, 2.0), DVec3::new(14.0, 0.0, 8.0)));
    assert!(!state.refresh_behind(|| 0.0) && state.fitting());
    assert_eq!(state.built.bricks, flat);
    // when it is done the lawn is the one a build here would have made
    let scene = state.scene;
    assert!(wait(&mut state) && !state.fitting() && state.scene > scene);
    let mut here = State::new();
    here.load_spec(state.full_spec());
    here.refresh(|| 0.0);
    assert!(state.built.bricks != flat && state.built.bricks == here.built.bricks);
    assert!(!state.refresh_behind(|| 0.0) && !state.fitting(), "built twice");
    // Another form chosen while a build is under way: the lawn is set
    // down among the others owed the bricks of what it now is, which
    // are built behind the window (where they were built here, with
    // the window held: see `catch_up`), and the build's answer is not
    // taken for the new form's.
    state.build_ms = 1000.0;
    state.spec.pulls.push((DVec3::new(-10.0, 0.0, 2.0), DVec3::new(10.0, 0.0, 6.0)));
    assert!(!state.refresh_behind(|| 0.0) && state.fitting());
    let mut touched = State::new();
    touched.load_spec(state.full_spec());
    touched.refresh(|| 0.0);
    state.add_cube();
    assert!(state.others[0].owed);
    wait_for_plants(&mut state);
    assert_eq!(state.others[0].built.bricks, touched.built.bricks, "the lawn was left with the bricks it had before its last touch");
    state.refresh(|| 0.0);
    let cube = state.built.bricks.clone();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    state.refresh_behind(|| 0.0);
    assert!(state.form == Menu::Cube && state.built.bricks == cube);
}

#[test]
fn cancelling_a_build_puts_the_form_back_as_its_bricks_show_it_and_leaves_no_step() {
    use crate::jobs::Cancel;
    let mut state = an_oak();
    let (before, bricks, paint, steps) = (state.full_spec(), state.built.bricks.clone(), state.paint.clone(), state.undone.len());
    // made twice the size, as a slow form: built behind the window, with a bar that can be cancelled
    state.build_ms = 1000.0;
    state.spec.radius *= 2.0;
    state.spec.rise = state.spec.rise.map(|r| r * 2.0);
    assert!(!state.refresh_behind(|| 0.0) && state.fitting());
    state.record();
    let jobs = state.jobs();
    assert_eq!(jobs.iter().map(|j| (j.name.as_str(), j.cancel)).collect::<Vec<_>>(), vec![("Building the oak", Some(Cancel::Build))]);
    state.cancel(Cancel::Build).unwrap();
    // as before the change: the form, its colours and its bricks, with nothing under way
    assert!(!state.fitting() && state.jobs().is_empty());
    assert!(state.full_spec() == before && state.paint == paint && state.built.bricks == bricks);
    // nothing is built again, and Ctrl + Z does not bring the cancelled change back
    assert!(!state.refresh_behind(|| 0.0) && !state.fitting() && state.built.bricks == bricks);
    state.record();
    assert_eq!(state.undone.len(), steps);
    // with nothing under way, there is nothing to cancel
    assert!(state.cancel(Cancel::Build).is_err());
}

#[test]
fn a_form_too_large_for_single_microbricks_is_built_in_larger_ones_and_says_why() {
    let note = |state: &State| State::NOTES.iter().find(|(name, _)| *name == "size_set_because").and_then(|(_, note)| note(state));
    let mut state = State::new();
    state.form = Menu::Sphere;
    state.preset();
    state.spec.fill = true;
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    assert!(state.built.grain == 1 && note(&state).is_none(), "brick size {}", state.built.grain);
    // a ball 17 across: some 5,000 cells at single microbricks and well under 2,000 at 2
    state.most_cells = 2_000;
    assert!(state.refresh(|| 0.0));
    assert!(state.problem.is_none() && state.built.grain == 2, "{:?}, brick size {}", state.problem, state.built.grain);
    let said = note(&state).expect("no note");
    assert!(said.contains("bricks of 2 microbricks") && said.contains("Most cells in one form") && said.contains("2,000"), "{said}");
    // room again, it is single microbricks again and the note goes
    state.most_cells = brickloft_core::spec::USUAL_MOST_CELLS;
    assert!(state.refresh(|| 0.0));
    assert!(state.built.grain == 1 && note(&state).is_none());
}

/// Bricks carried from a box to a sphere, as a form changed in the panel
/// keeps its texture, are taken off with a note that stays until the form
/// changes, and is told to MCP as `texture_set_because` (see
/// `brickloft_core::pattern::settle`). The user, 2026-11-24: "Bricks
/// should NOT be offered for curved forms like the Pyramid, Revolve, or
/// Sphere."
#[test]
fn bricks_carried_to_a_sphere_are_taken_off_with_a_note_until_the_form_changes() {
    let note = |state: &State| State::NOTES.iter().find(|(name, _)| *name == "texture_set_because").and_then(|(_, note)| note(state));
    let bricks = brickloft_core::pattern::STYLES.iter().position(|s| s.name == "bricks").unwrap();
    let mut state = State::new();
    state.form = Menu::Cube;
    state.preset();
    state.set_texture(crate::state::Texture::Mosaic(bricks));
    assert!(state.refresh(|| 0.0) && state.spec.mosaic.is_some() && note(&state).is_none());
    state.form = Menu::Sphere;
    state.preset();
    assert!(state.refresh(|| 0.0));
    let said = note(&state).expect("no note");
    assert!(state.spec.mosaic.is_none() && state.built.shades.is_empty(), "the sphere kept its bricks");
    assert!(said.contains("a sphere is curved all over") && said.contains("Texture is set to none") && said.contains("then set Texture to bricks"), "{said}");
    assert_eq!(state.pattern_note(), Some(said.as_str()));
    // back to a box: the note goes, and the box may have bricks again
    state.form = Menu::Cube;
    state.preset();
    assert!(state.refresh(|| 0.0) && note(&state).is_none());
    state.set_texture(crate::state::Texture::Mosaic(bricks));
    assert!(state.refresh(|| 0.0) && state.spec.mosaic.is_some() && note(&state).is_none());
}

#[test]
fn a_form_over_the_limit_is_refused_and_said_once_in_a_popup_that_goes_to_the_setting() {
    // a sphere 17 across at single microbricks: some 5,000 cells
    let mut state = State::new();
    state.form = Menu::Sphere;
    state.preset();
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    let bricks = state.built.bricks.clone();
    state.settle_failure();
    assert_eq!(state.failure, None, "a form that builds raises nothing");
    // a limit below it refuses it, and a change of the limit alone is enough to build again
    state.most_cells = 1000;
    assert!(state.refresh(|| 0.0));
    assert!(state.problem.is_some() && state.built.bricks == bricks, "{:?}", state.problem);
    state.settle_failure();
    let failure = state.failure.clone().expect("no popup");
    assert!(failure.settings && failure.title == "The sphere was not built", "{failure:?}");
    assert!(failure.why.contains("the most allowed in one form is 1,000") && failure.what_to_do.contains("Most cells in one form"), "{failure:?}");
    // dismissed, it is not raised again for the same failure
    state.failure = None;
    state.settle_failure();
    assert_eq!(state.failure, None);
    // nor while a slider is dragged through larger sizes, each another failure
    state.busy = true;
    for radius in [9.0, 10.0, 11.0] {
        state.spec.radius = radius;
        state.refresh(|| 0.0);
        state.settle_failure();
        assert_eq!(state.failure, None, "raised during the drag, at {radius}");
    }
    // once it ends and the form is built as it settles, it is said again: it has changed
    state.busy = false;
    state.refresh(|| 0.0);
    state.settle_failure();
    assert!(state.failure.as_ref().is_some_and(|f| f.why.contains("1,000")), "{:?}", state.failure);
    // raised again, the limit builds it, and the popup is not raised
    state.failure = None;
    state.most_cells = brickloft_core::spec::USUAL_MOST_CELLS;
    assert!(state.refresh(|| 0.0) && state.problem.is_none());
    state.settle_failure();
    assert_eq!(state.failure, None);
    // and a failure that is not a matter of the limit has no button to it
    let other = Failure::of(&state.full_spec(), Some(&BuildError::NeedsPoints { needs: 3, has: 1 }), "this form needs 3 points, and has 1", 1000);
    assert!(!other.settings && other.why == "This form needs 3 points, and has 1.", "{other:?}");
}

#[test]
fn a_build_the_user_cancels_raises_no_popup() {
    let mut state = an_oak();
    state.build_ms = 1000.0;
    state.spec.rise = state.spec.rise.map(|r| r * 3.0);
    assert!(!state.refresh_behind(|| 0.0) && state.fitting());
    // (while it is being built, nothing is said)
    state.settle_failure();
    assert_eq!(state.failure, None);
    state.cancel(crate::jobs::Cancel::Build).unwrap();
    state.settle_failure();
    assert!(state.failure.is_none() && state.problem.is_none());
    // nor at the frames after, while the cancelled build winds down
    for _ in 0..3 {
        state.refresh_behind(|| 0.0);
        state.settle_failure();
        assert_eq!(state.failure, None);
    }
}

#[test]
fn the_bricks_are_counted_by_shape_once_a_build_and_not_once_a_frame() {
    let mut state = an_oak();
    let line = state.brick_tally().to_string();
    assert!(line.starts_with(&format!("{} bricks: ", state.built.bricks.len())), "{line}");
    // The bricks are not counted again while they are the same build:
    // a brick changed behind the count's back is not seen. (Counted at
    // every frame, this would be another line.)
    let ramp = state.built.bricks.iter().position(|b| brickloft_core::shapes::shape_info(b.mask).is_some_and(|s| s.kind == brickloft_core::shapes::Kind::Ramp)).unwrap();
    Arc::make_mut(&mut state.built).bricks[ramp].mask = brickloft_core::shapes::CUBE;
    assert_eq!(state.brick_tally(), line);
    // another build is counted afresh
    state.spec.tree.seed += 1;
    assert!(state.refresh(|| 0.0));
    let count = state.built.bricks.len();
    assert!(state.brick_tally().starts_with(&format!("{count} bricks: ")));
    assert_ne!(state.brick_tally(), line);
}

#[test]
fn a_change_made_while_a_build_runs_is_cancelled_with_it() {
    // Builds behind the window are overtaken by newer edits: the bricks
    // on screen are older than both changes, and Cancel takes both back.
    let mut state = an_oak();
    let (before, bricks) = (state.full_spec(), state.built.bricks.clone());
    state.build_ms = 1000.0;
    state.spec.radius *= 1.5;
    assert!(!state.refresh_behind(|| 0.0) && state.fitting());
    state.spec.tree.seed += 1;
    state.cancel(crate::jobs::Cancel::Build).unwrap();
    assert!(state.full_spec() == before && state.built.bricks == bricks && !state.fitting());
}

#[test]
fn a_quick_form_made_slow_at_a_stroke_is_built_behind_the_window_with_a_bar() {
    // A sphere quick to build, given a size that is slow: built here,
    // it held the window with no bar. As the window has it, the build
    // is waited for no longer than `patience_ms` (none here, to stand
    // for a build that outlasts it) and then comes behind the window.
    let mut state = State::new();
    state.form = Menu::Sphere;
    state.preset();
    state.refresh(|| 0.0);
    // (as quick a build as a small sphere's is, whatever this machine's load made of it)
    state.build_ms = 0.0;
    let small = state.built.bricks.clone();
    state.patience_ms = 0.0;
    state.spec.radius = 60.0;
    assert!(!state.refresh_behind(|| 0.0) && state.fitting() && state.built.bricks == small);
    let jobs = state.jobs();
    assert_eq!(jobs.iter().map(|j| j.name.as_str()).collect::<Vec<_>>(), vec!["Building the sphere"]);
    for _ in 0..6000 {
        if state.refresh_behind(|| 0.0) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!state.fitting() && state.jobs().is_empty() && state.built.bricks != small);
    assert_eq!(state.built.bricks, build(&fitted(state.most_cells, &state.full_spec())).unwrap().bricks);
}

#[test]
fn another_form_chosen_while_one_is_built_leaves_it_owed_its_bricks_and_not_built_here() {
    let mut state = an_oak();
    let old = state.built.bricks.clone();
    state.build_ms = 1000.0;
    state.spec.tree.seed += 1;
    assert!(!state.refresh_behind(|| 0.0) && state.fitting());
    state.add_cube();
    // set down with the bricks it had, and owed new ones, which come behind the window
    assert!(state.others[0].owed && state.others[0].built.bricks == old && !state.fitting());
    assert_eq!(state.jobs().len(), 0, "nothing is begun until the frame loop asks");
    state.build_owed();
    assert_eq!(state.jobs().iter().map(|j| j.name.as_str()).collect::<Vec<_>>(), vec!["Building the plants (1 of 1)"]);
    wait_for_plants(&mut state);
    let mut here = State::new();
    here.load_spec(state.others[0].spec.clone());
    here.refresh(|| 0.0);
    assert!(state.others[0].built.bricks == here.built.bricks && state.others[0].built.bricks != old);
}

#[test]
fn a_ring_is_on_the_grid_without_best_fit() {
    let misfit_at = |radius: f64| {
        let mut state = State::new();
        state.form = Menu::Circle;
        state.preset();
        state.spec.radius = radius;
        state.spec.thick = 2.0;
        (state.misfit().unwrap(), state)
    };
    let (half, mut state) = misfit_at(12.5);
    let (whole, _) = misfit_at(13.0);
    // (off the grid it was 14% and more)
    assert!(half < 0.1 && whole < 0.14, "radius 12.5 fits {half}, radius 13 fits {whole}");
    best_now(&mut state, None);
    assert!(state.misfit().unwrap() <= half);
}

#[test]
fn best_fit_is_done_a_little_at_a_time_and_says_how_far_it_has_got() {
    let mut state = State::new(); // an arch
    state.spec.rise = Some(10.5);
    let mut whole = State::new();
    whole.spec.rise = Some(10.5);
    best_now(&mut whole, None);
    assert!(!whole.searching() && !whole.best_note.is_empty());

    // a clock that says a build takes 10 ms, and frames of 15
    let clock = std::cell::Cell::new(0.0);
    let now = || {
        clock.set(clock.get() + 5.0);
        clock.get()
    };
    state.snap_best(None);
    assert_eq!(state.search_progress(), Some(0.0));
    // the frame it is begun in only shows the bar
    state.search_for(15.0, now);
    assert_eq!(state.search_progress(), Some(0.0));
    let (mut frames, mut last) = (0, 0.0);
    while state.searching() {
        state.search_for(15.0, now);
        if let Some(p) = state.search_progress() {
            assert!(p > last && p <= 1.0, "progress went from {last} to {p}");
            last = p;
        }
        frames += 1;
    }
    assert!(frames > 3, "the whole search was done in {frames} frames");
    // and it comes to what it came to done all at once
    assert_eq!((state.spec.clone(), state.best_note.clone()), (whole.spec.clone(), whole.best_note.clone()));

    // a change made by hand part way through ends it, and is kept
    state.spec.rise = Some(10.5);
    state.snap_best(None);
    state.search_for(15.0, now);
    state.search_for(15.0, now);
    assert!(state.searching());
    state.spec.thick += 1.0;
    let mine = state.spec.clone();
    state.search_for(15.0, now);
    assert!(!state.searching());
    assert_eq!(state.spec, mine);
}

#[test]
fn best_fit_respects_the_drag_lock_and_the_handle_asked_for() {
    let mut state = State::new(); // an arch, with y held
    state.spec.rise = Some(10.5);
    let feet = state.spec.points.clone();
    best_now(&mut state, Some(Handle::Rise));
    assert_eq!(state.spec.points, feet, "only the rise was to change");
    assert_ne!(state.spec.rise, Some(10.5));
    best_now(&mut state, None);
    assert!(state.spec.points.iter().all(|p| p.y == 0.5), "y is locked");
}

#[test]
fn cancelling_a_search_for_the_best_fit_leaves_the_form_as_it_was() {
    let mut state = State::new();
    state.form = Menu::Arch;
    state.preset();
    state.refresh(|| 0.0);
    let before = state.full_spec();
    state.snap_best(None);
    // (the first frame waits, and the second tries a value)
    state.search_for(0.0, || 0.0);
    state.search_for(0.0, || 0.0);
    let jobs = state.jobs();
    assert_eq!(jobs.iter().map(|j| (j.name.as_str(), j.cancel)).collect::<Vec<_>>(), vec![("Finding the best fit", Some(crate::jobs::Cancel::Search))]);
    assert!(jobs[0].progress.fraction().is_some_and(|f| f > 0.0 && f < 1.0));
    state.cancel(crate::jobs::Cancel::Search).unwrap();
    assert!(!state.searching() && state.full_spec() == before && state.jobs().is_empty());
}
