//! A change of colour alone on a large form: the time from the change to
//! its bricks coloured anew, through the same `State` functions the panel
//! and MCP call, and whether the form was built again for it.

use brickloft_core::curves::ArchType;
use brickloft_core::glass::{Glass, Kind, Pattern, Period, Subject};
use brickloft_core::spec::{Form, Spec};
use brickloft_core::DVec3;
use brickloft_editor::paint::{palette, Mode, Paint};
use brickloft_editor::state::{Menu, State};
use std::time::{Duration, Instant};

/// A large stained form, `name`.
fn stained(name: &str, subject: Subject, pattern: Pattern) -> Spec {
    let glass = Some(Glass { kind: Kind::Stained, subject, pattern, ..Glass::DEFAULT });
    match name {
        "round window 400 across" => Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 200.5)], radius: 200.0, depth: 3, fill: true, plane: 1, glass, ..Spec::default() },
        "arched window 200 by 330" => Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-99.5, 0.5, 30.5), DVec3::new(100.5, 0.5, 30.5)], rise: Some(300.0), thick: 6.0, depth: 4, fill: true, glass, ..Spec::default() },
        "dome 240 across" => Spec { form: Form::Sphere, points: vec![DVec3::splat(0.5)], radius: 120.0, thick: 4.0, cut: Some((0.0, f64::INFINITY)), glass, ..Spec::default() },
        "greenhouse 200 by 300" => Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-100.5, 0.5, 0.5), DVec3::new(100.5, 0.5, 0.5)], thick: 4.0, depth: 300, glass, ..Spec::default() },
        _ => unreachable!("{name}"),
    }
}

/// The time from `change` to the form's bricks coloured as it now is, on
/// the window's thread (a build done here, as the window waits for a
/// quick one), and whether it was built again.
fn timed(state: &mut State, change: impl FnOnce(&mut State)) -> (Duration, bool) {
    // (a build sets how long it took, which is 0 by this clock: see `State::put_built`)
    state.build_ms = -1.0;
    let at = Instant::now();
    change(state);
    state.refresh(|| 0.0);
    let painted = state.painted();
    let took = at.elapsed();
    assert!(!painted.is_empty());
    (took, state.build_ms != -1.0)
}

pub fn timing_a_colour_change() {
    let say = |what: &str, (took, rebuilt): (Duration, bool), bricks: usize| println!("{what}: {:.1} ms, {bricks} bricks, {}", took.as_secs_f64() * 1000.0, if rebuilt { "built again" } else { "recoloured" });
    for (name, subject, pattern) in [
        ("arched window 200 by 330", Subject::Geometric, Pattern::Random),
        ("arched window 200 by 330", Subject::Floral, Pattern::Random),
        ("arched window 200 by 330", Subject::Cathedral, Pattern::Random),
        ("round window 400 across", Subject::Floral, Pattern::Random),
        ("dome 240 across", Subject::Geometric, Pattern::Random),
        ("greenhouse 200 by 300", Subject::Geometric, Pattern::Striped),
    ] {
        let mut state = State::new();
        let spec = stained(name, subject, pattern);
        state.form = match spec.form { Form::Sphere => Menu::Sphere, Form::Circle => Menu::Circle, _ => Menu::Arch };
        state.load_spec(spec);
        state.paint = Paint { mode: Mode::Pattern, colours: palette("stained glass"), ..Paint::default() };
        state.refresh(|| 0.0);
        let bricks = state.built.bricks.len();
        let what = format!("{name}, {subject:?} {pattern:?}");
        say(&format!("{what}: Period to 13th century"), timed(&mut state, |s| s.spec.glass.as_mut().unwrap().period = Period::Thirteenth), bricks);
        say(&format!("{what}: Colours 6 to 4"), timed(&mut state, |s| s.spec.glass.as_mut().unwrap().colours = 4), bricks);
        say(&format!("{what}: Transparency 5 to 8"), timed(&mut state, |s| s.spec.glass.as_mut().unwrap().transparency = 8), bricks);
        say(&format!("{what}: a colour of the Paint"), timed(&mut state, |s| s.paint.colours[2] = [200, 40, 40, 102]), bricks);
    }
    // A landscape 1000 by 800 microbricks, not planted: its climate, its frozen pond and a colour.
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    let cell = |x: f64, y: f64| DVec3::new(x + 0.5, y + 0.5, 0.5);
    let lawn = Spec { points: vec![cell(-500.0, -400.0), cell(500.0, -400.0), cell(500.0, 400.0), cell(-500.0, 400.0)], closed: true, protrude: true, radius: 4.0, ..state.full_spec() };
    state.load_spec(lawn);
    state.refresh(|| 0.0);
    let bricks = state.built.bricks.len();
    say("landscape 1000 by 800: Climate to Desert", timed(&mut state, |s| s.set_climate(brickloft_core::grass::land::Climate::Desert)), bricks);
    say("landscape 1000 by 800: Frozen pond", timed(&mut state, |s| s.spec.grass.frozen = !s.spec.grass.frozen), bricks);
    say("landscape 1000 by 800: a colour of the Paint", timed(&mut state, |s| s.paint.colours[0] = [90, 160, 60, 255]), bricks);
}
