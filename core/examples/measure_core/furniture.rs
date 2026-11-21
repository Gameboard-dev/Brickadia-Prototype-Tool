//! Furniture: how long pieces take to lay out, and how many bricks they are.

use brickloft_core::furniture::{Furniture, Kind, Model, KINDS};
use brickloft_core::spec::{build, cube_sides, Form, Spec};
use brickloft_core::DVec3;

/// A piece `w` by `d` by `h` as the editor builds one: a spec, its box
/// standing on the floor.
fn piece(f: Furniture, [w, d, h]: [f64; 3]) -> Spec {
    Spec { form: Form::Furniture, points: vec![DVec3::new(0.5, 0.5, h / 2.0)], radius: d / 2.0, stretch: DVec3::new(w / d, 1.0, h / d), furniture: f, ..Spec::default() }
}

/// The piece's own layout in a box from the origin, as the furniture's
/// tests make it.
fn made(f: &Furniture, [w, d, h]: [i32; 3]) -> Model {
    Model::new(f, [(0.0, w as f64), (0.0, d as f64), (0.0, h as f64)], 80).unwrap_or_else(|e| panic!("{f:?} at {w} by {d} by {h}: {e}"))
}

/// How long bookcases of four sizes take to build and how many bricks
/// each is: the figures in docs/performance.md.
pub fn how_long_a_bookcase_takes(_: &[String]) {
    let f = Furniture::of(Kind::Bookcase);
    for (name, [w, d, h]) in [("a bedside shelf", [20.0, 8.0, 20.0]), ("the usual bookcase", Furniture::usual_size(Kind::Bookcase)), ("a library wall", [400.0, 12.0, 240.0]), ("the largest the dots drag out", [800.0, 20.0, 800.0])] {
        let spec = piece(f, [w, d, h]);
        let rounds = 200;
        let started = std::time::Instant::now();
        let mut built = build(&spec).unwrap();
        for _ in 1..rounds {
            built = build(&spec).unwrap();
        }
        let each = started.elapsed().as_secs_f64() * 1000.0 / rounds as f64;
        let count = Model::new(&f, cube_sides(&spec.snapped(), spec.points[0]), 80).unwrap().count;
        println!("{name}, {w} by {d} by {h}: {} bricks ({} shelves in each of {} bays, {} books and ornaments), {each:.3} ms, discrepancy {}", built.bricks.len(), count.shelves, count.bays, count.books, built.error);
    }
}

/// Seeds far enough apart to give pieces unlike each other, as the
/// furniture's tests take them (`furniture/tests_kinds.rs`).
const SEEDS: [u64; 5] = [0, 101, 202, 303, 404];

/// How many bricks each kind but the bookcase is at its usual size, from
/// five seeds, and how long it takes to build: the figures in the docs.
pub fn how_many_bricks_each_kind_is(_: &[String]) {
    for kind in KINDS.into_iter().map(|k| k.0).filter(|k| *k != Kind::Bookcase) {
        let size = Furniture::usual_size(kind);
        let counts: Vec<usize> = SEEDS.iter().map(|seed| Model::new(&Furniture { seed: *seed, ..Furniture::of(kind) }, size.map(|v| (0.0, v)), 80).unwrap().bricks.len()).collect();
        let spec = piece(Furniture::of(kind), size);
        let started = std::time::Instant::now();
        for _ in 0..200 {
            build(&spec).unwrap();
        }
        println!("{:?} {}x{}x{}: {counts:?} bricks from five seeds, {:.3} ms", kind, size[0], size[1], size[2], started.elapsed().as_secs_f64() * 5.0);
    }
}

/// How long the largest pieces of the furniture plan's timing tests take,
/// beside the plan's limits.
pub fn how_long_the_large_pieces_take(_: &[String]) {
    let of = |kind: Kind, choice: i32| Furniture { choice, ..Furniture::of(kind) };
    // (the plan's limits, in release: a Georgian 96 by 96 by 100 in 500 ms, a four-poster 96 by 140 by 150 in 1 s, a Tiffany lamp 128 across in 400 ms)
    for (f, size, limit) in [(of(Kind::Chandelier, 1), [96, 96, 100], 500), (of(Kind::FourPoster, 1), [96, 140, 150], 1000), (of(Kind::Tiffany, 3), [128, 128, 170], 400), (of(Kind::Staircase, 4), [96, 96, 200], 500)] {
        let started = std::time::Instant::now();
        let model = made(&f, size);
        println!("{:?} at {size:?}: {} bricks in {:?} (limit {limit} ms)", f.kind, model.bricks.len(), started.elapsed());
    }
}
