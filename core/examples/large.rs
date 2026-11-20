//! How long the large forms of step 0 take in the core
//! (docs/performance.md, "Step 0" and "Large forms in chunks"):
//! `cargo run --release -p brickloft-core --example large -- [join|join60|tree3|tree6|all] [runs]`
//!
//! - `join`: the Smooth union of a solid sphere of radius 150 in the crown
//!   of an oak three times its usual size, blend 2, as the editor joins it;
//!   `join60` the same with a sphere of radius 60.
//! - `tree3`, `tree6`: an oak three and six times its usual size, as the
//!   editor builds one (measured, every thread).
//!
//! Each time is the least of `runs` (3 unless given).

use brickloft_core::blend::{union_with, Member};
use brickloft_core::par::Threads;
use brickloft_core::spec::{build_with, Built, Form, Spec};
use brickloft_core::tree::{Kind, Tree};
use brickloft_core::DVec3;
use std::time::Instant;

/// An oak `scale` times its usual size, as the editor starts one.
fn oak(scale: f64) -> Spec {
    Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: 62.0 * scale, rise: Some(110.0 * scale), tree: Tree { seed: 1, ..Tree::of(Kind::Oak) }, simplify: 0.25, grain: 0, budget: 2500, ..Spec::default() }
}

fn least<T>(runs: usize, mut f: impl FnMut() -> T) -> (f64, T) {
    let mut best = (f64::INFINITY, None);
    for _ in 0..runs {
        let start = Instant::now();
        let out = f();
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        if ms < best.0 {
            best = (ms, Some(out));
        }
    }
    (best.0, best.1.unwrap())
}

fn tree(scale: f64, runs: usize) {
    let spec = oak(scale);
    for threads in [Threads::available(), Threads::ONE] {
        let (ms, built) = least(runs, || build_with(&spec, true, threads).unwrap());
        println!("oak {scale}x, measured, {} threads: {ms:.0} ms, {} bricks", threads.count(), built.bricks.len());
    }
}

/// The step 0 join: the oak three times its size and a solid sphere of
/// `ball` in its crown, a quarter of the way down from its top, blend 2.
fn join(ball: f64, runs: usize) {
    let tree = oak(3.0);
    let built: Built = build_with(&tree, true, Threads::available()).unwrap();
    let (lo, hi) = brickloft_core::shapes::bounds(&built.bricks).unwrap();
    let crown = [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, lo[2] + 3 * (hi[2] - lo[2]) / 4];
    let sphere = Spec { form: Form::Sphere, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: ball, fill: true, blend: Some(2.0), simplify: 0.25, grain: 0, budget: 2500, ..Spec::default() };
    let round: Built = build_with(&sphere, true, Threads::available()).unwrap();
    println!("oak 3x: {} bricks; sphere {ball}: {} bricks (grains {} and {})", built.bricks.len(), round.bricks.len(), built.grain, round.grain);
    let members = [Member { spec: &tree, built: &built, place: [0; 3], grid: 0 }, Member { spec: &sphere, built: &round, place: crown.map(|v| 2 * v), grid: 0 }];
    for threads in [Threads::available(), Threads::ONE] {
        let (ms, pieces) = least(runs, || union_with(&members, threads));
        println!("join, sphere {ball} in oak 3x, {} threads: {ms:.0} ms, {} pieces, print {:016x}", threads.count(), pieces.len(), print_of(&pieces));
    }
}

/// A number that stands for the pieces of a join, in order: the same
/// number is the same pieces.
fn print_of(pieces: &[brickloft_core::blend::Piece]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mut take = |v: i64| h = (h ^ v as u64).wrapping_mul(0x100000001b3);
    for p in pieces {
        take(p.brick.mask as i64);
        p.brick.min.iter().chain(&p.brick.ext).for_each(|v| take(*v as i64));
        take(p.member as i64);
        take(p.from.map_or(-1, |f| f as i64));
        take(p.loose as i64);
    }
    h
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let what = args.first().map_or("all", |s| s.as_str());
    let runs = args.get(1).map_or(3, |s| s.parse().expect("the number of runs is not a number"));
    if matches!(what, "join" | "all") {
        join(150.0, runs);
    }
    if matches!(what, "join60" | "all") {
        join(60.0, runs);
    }
    if matches!(what, "tree3" | "all") {
        tree(3.0, runs);
    }
    if matches!(what, "tree6" | "all") {
        tree(6.0, runs);
    }
}
