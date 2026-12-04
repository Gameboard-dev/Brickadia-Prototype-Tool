//! Lawns and landscapes: what a lawn costs from nothing and after a touch,
//! and landscapes written out to look at.
//!
//! The lawns are those of `core/src/grass/tests.rs`, written again here:
//! a measurement is run on lawns of its own, which a change to a test's
//! lawns should not move.

use brickloft_core::grass::land::{self, Climate, Density};
use brickloft_core::grass::{Grass, Ground, Model, DEPTH, USUAL_SIZE};
use brickloft_core::par::Threads;
use brickloft_core::spec::{build_with, tree_lay, Form, Spec, SHARP};
use brickloft_core::DVec3;
use std::time::Instant;

/// The lawn the grass tests' pinned prints were taken with: smooth,
/// straight-edged, rivers and ponds at their base size, dug to 80 cells.
fn pinned() -> Grass {
    Grass { rough: 0, river: 100, pond: 100, depth: DEPTH.1, curvy: 0, ..Grass::default() }
}

/// Grass through `points`, reaching `spread` to each side, as a spec.
fn along(points: &[(f64, f64)], spread: f64, closed: bool) -> Spec {
    let (height, _) = USUAL_SIZE;
    Spec { form: Form::Landscape, points: points.iter().map(|(x, y)| DVec3::new(x + 0.5, y + 0.5, 0.5)).collect(), radius: spread, rise: Some(height), closed, stretch: DVec3::ONE, grass: pinned(), ..Spec::default() }
}

/// The lawn `spec` with its own settings changed by `change`.
fn with(mut spec: Spec, change: impl FnOnce(&mut Grass)) -> Spec {
    change(&mut spec.grass);
    spec
}

/// A touch of the brush at `x`, `y`, as a spec keeps it: `how` is 0 for a push and [`SHARP`] more for a sharp edge.
fn touch(x: f64, y: f64, range: f64, amount: f64, how: f64) -> (DVec3, DVec3) {
    (DVec3::new(x + 0.5, y + 0.5, 0.5), DVec3::new(range, how, amount))
}

/// The same few numbers each time, from 0 to 1, for touches spread over a lawn.
fn numbers() -> impl FnMut() -> f64 {
    let mut seed = 7u64;
    move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) % 1000) as f64 / 1000.0
    }
}

/// A lawn 180 by 120 with 24 touches of the brush on it.
fn sculpted() -> Spec {
    let mut next = numbers();
    let pulls = (0..24).map(|_| (DVec3::new(next() * 100.0 - 50.0, next() * 80.0 - 40.0, 2.0), DVec3::new(10.0 + next() * 15.0, 0.0, next() * 12.0 - 4.0))).collect();
    Spec { pulls, ..along(&[(-30.0, 0.0), (0.0, 0.0), (30.0, 0.0)], 60.0, false) }
}

/// A lawn with a hill that has a hollow on it, and a hollow in the flat beside the hill.
fn two_hollows() -> Spec {
    let lawn = with(along(&[(-60.0, -40.0), (60.0, -40.0), (60.0, 40.0), (-60.0, 40.0)], 4.0, true), |g| g.reeds = 3);
    let touch = |x: f64, range: f64, amount: f64| (DVec3::new(x + 0.5, 0.5, 0.5), DVec3::new(range, 0.0, amount));
    Spec { pulls: vec![touch(-25.0, 34.0, 16.0), touch(-25.0, 16.0, -14.0), touch(30.0, 20.0, -10.0)], ..lawn }
}

/// A lawn 120 by 80 with a table 16 high in its west half, cut with a sharp edge so that its sides are cliffs, a hollow on it and a hollow in the low ground to the east; raised ponds on.
fn fall() -> Spec {
    Spec { grass: Grass { raised: true, reeds: 3, seed: 3, cliffs: 2, ..pinned() }, pulls: vec![touch(-31.0, 0.0, 30.0, 16.0, SHARP), touch(-18.0, 0.0, 9.0, -8.0, 0.0), touch(22.0, 2.0, 17.0, -9.0, 0.0)], ..along(&[(-60.0, -40.0), (60.0, -40.0), (60.0, 40.0), (-60.0, 40.0)], 4.0, true) }
}

/// A lawn `long` by `wide` with `touches` touches of the brush spread over it, each 10 to 25 in range.
fn sized(long: f64, wide: f64, touches: usize) -> Spec {
    let mut next = numbers();
    let spread = wide / 2.0;
    let half = long / 2.0 - spread;
    let pulls = (0..touches).map(|_| (DVec3::new((next() - 0.5) * (long - 20.0), (next() - 0.5) * (wide - 20.0), 2.0), DVec3::new(10.0 + next() * 15.0, 0.0, next() * 12.0 - 4.0))).collect();
    Spec { pulls, ..along(&[(-half, 0.0), (0.0, 0.0), (half, 0.0)], spread, false) }
}

/// The lawn of a snapped spec, laid from nothing and keeping nothing.
fn fresh_of(spec: &Spec, threads: Threads) -> std::sync::Arc<Model> {
    let (lay, _) = tree_lay(spec, spec.points[0]).unwrap();
    Model::fresh(&spec.grass, spec.points[0], spec.rise.unwrap(), spec.radius, &lay, spec.max_ext, threads)
}

/// The lawn of a snapped spec, laid from what was kept of its last build.
fn kept_of(spec: &Spec, threads: Threads) -> std::sync::Arc<Model> {
    let (lay, _) = tree_lay(spec, spec.points[0]).unwrap();
    Model::new(&spec.grass, spec.points[0], spec.rise.unwrap(), spec.radius, &lay, spec.max_ext, threads)
}

/// A lawn 180 by 120 with 24 touches, a lawn with raised ponds and a
/// stream, and one with a fall over a cliff, each built from nothing and
/// timed: the least of seven.
pub fn how_long_a_lawn_takes(_: &[String]) {
    for (name, spec) in [("24 touches", sculpted()), ("raised ponds and a stream", with(two_hollows(), |g| g.raised = true)), ("a fall over a cliff", fall())] {
        let spec = spec.snapped();
        for threads in [Threads::ONE, Threads::available()] {
            // (from nothing: built as any form is, a lawn built a second time is the lawn kept from the first)
            let least = (0..7).map(|_| { let at = Instant::now(); let built = fresh_of(&spec, threads); (at.elapsed(), built.bricks.len()) }).min().unwrap();
            println!("{name}, on {} threads: {:?}, {} bricks", threads.count(), least.0, least.1);
        }
    }
}

/// What a touch costs on lawns of three sizes: built from nothing (and
/// its ground alone), from what was kept of the build before, and as the
/// editor asks for a whole build. (How many tiles a touch lays is held by
/// the grass tests, `a_touch_lays_the_tiles_it_reaches_and_works_out_the_ground_it_reaches`.)
pub fn where_a_touch_on_a_lawn_goes(_: &[String]) {
    for (name, long, wide, touches) in [("180 by 120", 180.0, 120.0, 24), ("300 by 240", 300.0, 240.0, 24), ("600 by 480", 600.0, 480.0, 24), ("600 by 480, 120 touches", 600.0, 480.0, 120)] {
        for levels in [1, 2] {
            let spec = with(sized(long, wide, touches), |g| g.raised = levels == 2).snapped();
            // one more touch, 20 in range, and the same lawn without it, turn about: each build is one touch's worth of change
            let mut touched = spec.clone();
            touched.pulls.push((DVec3::new(long / 4.0 + 0.5, wide / 5.0 + 0.5, 0.5), DVec3::new(20.0, 0.0, 7.0)));
            for threads in [Threads::available(), Threads::ONE] {
                let whole = (0..5).map(|_| { let at = Instant::now(); std::hint::black_box(fresh_of(&touched, threads)); at.elapsed() }).min().unwrap();
                let ground = (0..5).map(|_| { let (lay, _) = tree_lay(&touched, touched.points[0]).unwrap(); let at = Instant::now(); std::hint::black_box(Ground::new(&touched.grass, touched.points[0], touched.radius, &lay, threads)); at.elapsed() }).min().unwrap();
                kept_of(&spec, threads);
                let kept = (0..10).map(|n| { let at = Instant::now(); std::hint::black_box(kept_of(if n % 2 == 0 { &touched } else { &spec }, threads)); at.elapsed() }).min().unwrap();
                // and through the whole of a build, as the editor asks for it
                build_with(&spec, true, threads).unwrap();
                let built = (0..10).map(|n| { let at = Instant::now(); std::hint::black_box(build_with(if n % 2 == 0 { &touched } else { &spec }, true, threads).unwrap().bricks.len()); at.elapsed() }).min().unwrap();
                println!("{name}, {levels} level(s), {} thread(s): from nothing {whole:?} (its ground {ground:?}); a touch with the last build kept {kept:?}; as a whole build {built:?}", threads.count());
            }
        }
    }
}

/// Landscapes of ten seeds at three sizes, written as spec files to the
/// folder given, to be drawn with the editor's `form_picture` example; and
/// a line for each of what Randomize made of it.
pub fn landscapes_to_look_at(args: &[String]) {
    let Some(out) = args.first() else {
        eprintln!("landscapes_to_look_at: give the folder to write the landscapes to");
        std::process::exit(2);
    };
    // (a lawn with square corners and nothing done to it, as the editor makes one)
    let plain = |long: f64, wide: f64| Spec { protrude: true, grass: Grass { reeds: 3, cliffs: 2, ..pinned() }, ..along(&[(-long / 2.0, -wide / 2.0), (long / 2.0, -wide / 2.0), (long / 2.0, wide / 2.0), (-long / 2.0, wide / 2.0)], 4.0, true) };
    for (name, long, wide) in [("small", 80.0, 60.0), ("middling", 180.0, 120.0), ("large", 300.0, 240.0)] {
        for seed in 1..=10u64 {
            let lawn = land::settings(&plain(long, wide));
            let made = land::compose(&lawn, seed, None).unwrap();
            let spec = Spec { pulls: made.pulls.clone(), ..lawn };
            let ground = brickloft_core::spec::lawn_ground(&spec).unwrap();
            let plants = land::planting(&ground, seed, Density::all(60), Climate::Temperate);
            println!("LAND {name} {seed}: {} touches, {} ponds, fall {:?}, try {}, {} plants", made.pulls.len(), made.ponds, made.fall, made.tries, plants.len());
            let path = std::path::Path::new(out).join(format!("{name}-{seed}.txt"));
            if let Err(e) = std::fs::write(&path, format!("[spec]\n{}", brickloft_core::report::spec_text(&spec))) {
                eprintln!("landscapes_to_look_at: could not write {}: {e}", path.display());
                std::process::exit(1);
            }
        }
    }
}
