//! A sloped piece may reach as far as the game's longest brick, and the forms
//! it changes fit their true surfaces at least as closely as they did when a
//! piece reached only 80 microbricks.
//!
//! The user lifted the reach (2026-11-21, "lift the outline reach to the
//! game's 4,000, so gentle slopes are fitted more closely"), knowing that
//! the shapes of gently sloping forms would change. These tests hold the
//! reason for the change: where a shape moved, it moved towards the form.
//! `print_the_fit` prints each form's figures at both reaches.

use brickloft_core::report::{analyse, parse_spec};
use brickloft_core::spec::{build, Spec};
use std::time::Instant;

fn spec(text: &str) -> Spec {
    parse_spec(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// Forms laid with sloped pieces whose reach was held to 80: outlines,
/// turned profiles, a pyramid, a column and a maze. Of these, and of every
/// form `core/tests/same_shape.rs` and the pinned digests hold, only the
/// gentle spline changed shape; the rest are here to show they fit no
/// worse.
fn form(name: &str) -> Spec {
    match name {
        "gentle spline" => spec("form = spline\npoints = 0.5,0.5,0.5;150.5,2.5,0.5;300.5,3.5,0.5\nthick = 4\ndepth = 2"),
        "spline band" => spec("form = spline\npoints = 0.5,0.5,0.5;40.5,30.5,0.5;80.5,0.5,0.5;120.5,20.5,0.5\nthick = 4\ndepth = 3"),
        "arch span 240" => spec("form = arch round\npoints = -119.5,0.5,0.5;120.5,0.5,0.5\nthick = 8\ndepth = 8"),
        "revolve bell" => spec("form = revolve\npoints = 0.5,0.5,40;9,0.5,39;13,0.5,33;15,0.5,22;18,0.5,10;24,0.5,3;26,0.5,0\nfill = true"),
        "pyramid 240" => spec("form = pyramid\npoints = 0.5,0.5,0.5\nradius = 120\nrise = 90\nfill = true"),
        "pillar" => spec("form = pillar\npoints = 0.5,0.5,0\nradius = 10\npillar = corinthian"),
        "maze" => spec("form = maze\npoints = 0.5,0.5,0.5\nradius = 144"),
        _ => panic!("no form {name}"),
    }
}

const FORMS: [&str; 7] = ["gentle spline", "spline band", "arch span 240", "revolve bell", "pyramid 240", "pillar", "maze"];

/// What a build at `reach` came to: bricks, the volume where bricks and form
/// disagree as the build measures it, the cells that disagree with the form
/// as a report finds them, and the seconds it took.
struct Fit {
    bricks: usize,
    error: f64,
    wrong_cells: Option<usize>,
    seconds: f64,
}

fn fit(name: &str, reach: i32) -> Fit {
    let mut s = form(name);
    s.reach = reach;
    let start = Instant::now();
    let built = build(&s).unwrap_or_else(|e| panic!("{name}: {e}"));
    let seconds = start.elapsed().as_secs_f64();
    let wrong_cells = analyse(&s, &built).ok().map(|a| a.cells.len());
    Fit { bricks: built.bricks.len(), error: built.error, wrong_cells, seconds }
}

#[test]
#[ignore = "prints each changed form's fit at the old reach and the new"]
fn print_the_fit() {
    for name in FORMS {
        let (old, new) = (fit(name, 80), fit(name, brickloft_core::spec::REACH));
        println!("{name}: bricks {} -> {}, error {:.1} -> {:.1} cells cubed, cells off the form {:?} -> {:?}, {:.2} s -> {:.2} s", old.bricks, new.bricks, old.error, new.error, old.wrong_cells, new.wrong_cells, old.seconds, new.seconds);
    }
}

/// The band rising one cell in a hundred: at a reach of 80 its slope was a
/// run of steps, at the game's longest it is laid as long gentle ramps that
/// follow it.
#[test]
fn a_gentle_slope_is_fitted_more_closely_with_the_longer_reach() {
    let (old, new) = (fit("gentle spline", 80), fit("gentle spline", brickloft_core::spec::REACH));
    assert!(new.error < old.error, "the gentle spline is {:.1} cells cubed off its form, no closer than the {:.1} it was", new.error, old.error);
}

/// No form the longer reach changed fits worse for it.
#[test]
fn no_form_fits_worse_with_the_longer_reach() {
    for name in FORMS {
        let (old, new) = (fit(name, 80), fit(name, brickloft_core::spec::REACH));
        assert!(new.error <= old.error + 1e-6, "{name} is {:.2} cells cubed off its form, worse than the {:.2} it was", new.error, old.error);
    }
}
