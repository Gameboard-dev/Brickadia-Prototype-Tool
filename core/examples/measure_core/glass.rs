//! Glass: what glazing costs, and what it builds.
//!
//! The forms are those of `core/src/glass/tests.rs`, written again here:
//! a measurement is run on forms of its own, which a change to a test's
//! forms should not move.

use brickloft_core::curves::ArchType;
use brickloft_core::glass::{Glass, FRAME, PANE};
use brickloft_core::par::Threads;
use brickloft_core::spec::{build_with, Form, Spec};
use brickloft_core::DVec3;

/// A hollow sphere of radius 30 with a wall 4 through, about a cell's middle.
fn ball(corners: i32) -> Spec {
    Spec { form: Form::Sphere, points: vec![DVec3::splat(0.5)], radius: 30.0, thick: 4.0, glass: Some(Glass { corners, ..Glass::DEFAULT }), ..Spec::default() }
}

fn dome(corners: i32) -> Spec {
    Spec { cut: Some((0.0, f64::INFINITY)), ..ball(corners) }
}

/// A round arch 41 across and 60 deep, its band 4 thick: a greenhouse.
fn greenhouse() -> Spec {
    Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-20.5, 0.5, 0.5), DVec3::new(20.5, 0.5, 0.5)], thick: 4.0, depth: 60, glass: Some(Glass::DEFAULT), ..Spec::default() }
}

/// A box 80 long, 30 wide and 24 tall with walls 3 through: a glass room.
fn room() -> Spec {
    Spec { form: Form::Cube, points: vec![DVec3::new(0.0, 0.0, 12.0)], radius: 40.0, stretch: DVec3::new(1.0, 0.375, 0.3), thick: 3.0, glass: Some(Glass::DEFAULT), ..Spec::default() }
}

/// A round window of radius 20, standing up, 3 deep: a filled circle facing y.
fn rose() -> Spec {
    Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 20.0, depth: 3, fill: true, plane: 1, glass: Some(Glass::DEFAULT), ..Spec::default() }
}

/// How long glazing takes, against the same form plain.
pub fn how_long_glazing_takes(_: &[String]) {
    let timed = |spec: &Spec| {
        let started = std::time::Instant::now();
        let built = build_with(spec, true, Threads::available()).unwrap();
        (started.elapsed().as_secs_f64() * 1000.0, built.bricks.len())
    };
    for (name, spec) in [("dome 60", Spec { radius: 60.0, ..dome(6) }), ("octagon dome 60", Spec { radius: 60.0, ..dome(8) }), ("greenhouse", greenhouse()), ("room", room()), ("round window", Spec { radius: 60.0, ..rose() })] {
        let (glazed_ms, glazed_bricks) = timed(&spec);
        let (plain_ms, plain_bricks) = timed(&Spec { glass: None, ..spec });
        println!("{name}: glazed {glazed_ms:.0} ms, {glazed_bricks} bricks; plain {plain_ms:.0} ms, {plain_bricks} bricks");
    }
}

/// What glazing builds, in numbers: bricks, the error against what they
/// were fitted to, and the frame's and the glass's volumes. (How many
/// samples a dome's bricks get wrong against frame and glass built
/// exactly, and the frame's exact volume, are printed by the test
/// `a_domes_bars_keep_their_width`, which reads the dome's own bars.)
pub fn how_much_frame(_: &[String]) {
    for (name, spec) in [("dome 10", Spec { radius: 10.0, ..dome(6) }), ("dome 30", dome(6)), ("dome 60", Spec { radius: 60.0, ..dome(6) }), ("octagon dome 30", dome(8)), ("greenhouse", greenhouse()), ("long box", room()), ("round window", rose())] {
        let built = build_with(&spec, true, Threads::ONE).unwrap();
        let volume = |part: u8| built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s == part).map(|(b, _)| b.volume()).sum::<f64>();
        println!("{name}: {} bricks, error {:.2}% ({:.0} of {:.0}), frame {:.0}, glass {:.0}", built.bricks.len(), 100.0 * built.error / built.solid, built.error, built.solid, volume(FRAME), volume(PANE));
    }
}
