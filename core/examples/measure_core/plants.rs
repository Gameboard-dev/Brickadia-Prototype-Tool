//! Plants: where a build's time goes, and what each flower costs. The
//! bound on a plant's time is the test
//! `tree::tests::a_tree_a_hundred_tall_builds_in_about_a_second`.

use brickloft_core::fit_volume::{fit_volume, Opts};
use brickloft_core::par::Threads;
use brickloft_core::spec::{build_with, Form, Spec, USUAL_MOST_CELLS};
use brickloft_core::tree::{Bloom, Category, Kind, Model, Tree, FLOWERS, KINDS};
use brickloft_core::DVec3;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How many parts and bricks each flower is and how long it takes, at three openings.
pub fn how_long_a_bloom_takes(_: &[String]) {
    let (height, spread) = Tree::usual_size(Kind::Flower);
    for (flower, name) in FLOWERS {
        for open in [0, 60, 100] {
            let spec = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: spread, rise: Some(height), tree: Tree { bend: open, extras: true, bloom: Bloom { flower, ..Bloom::default() }, ..Tree::of(Kind::Flower) }, ..Spec::default() };
            let model = Model::new(&spec.tree, spec.points[0], height, spread);
            let timed = |threads: Threads| (0..5).map(|_| { let at = Instant::now(); build_with(&spec, true, threads).unwrap(); at.elapsed() }).min().unwrap();
            let built = build_with(&spec, true, Threads::ONE).unwrap();
            let (lo, hi) = model.bounds();
            println!("{name} {open}% open: {} parts, {} bricks, {:.0} by {:.0} by {:.0}, {:?} on one thread, {:?} on {}", model.parts(), built.bricks.len(), hi.x - lo.x, hi.y - lo.y, hi.z - lo.z, timed(Threads::ONE), timed(Threads::available()), Threads::available().count());
        }
    }
}

/// Where a build's time goes, for each kind grown before phase 8 at its
/// usual size: growing, fitting (and of that, the field's samples asked
/// again on their own), colouring, and a whole build; with how full the
/// buckets the parts are filed in are.
pub fn where_the_time_goes(_: &[String]) {
    // (the kinds grown before phase 8, as the plant tests take them: all but the plants in pots, and phase 8's, whose salt is 29 or more)
    for (kind, name) in KINDS.into_iter().filter(|(kind, _)| kind.plant().category != Category::Potted && kind.plant().salt < 29) {
        let (height, spread) = Tree::usual_size(kind);
        let spec = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: spread, rise: Some(height), tree: Tree { seed: 1, ..Tree::of(kind) }, ..Spec::default() };
        let start = Instant::now();
        let model = Model::new(&spec.tree, spec.points[0], spec.rise.unwrap(), spec.radius);
        let grown = start.elapsed();
        let (lo, hi) = model.bounds();
        let (min, max) = ((lo - 1.0).floor().to_array().map(|v| v as i32), (hi + 1.0).ceil().to_array().map(|v| v as i32));
        // every 16th sample is kept, to be asked again on their own
        let (calls, kept) = (AtomicU64::new(0), Mutex::new(Vec::new()));
        let near = AtomicU64::new(0);
        let field = |p: DVec3| {
            // (a sample inside a cell is at eighths; a block's middle and a cell's corner are at wholes and halves)
            if (p.x * 4.0).fract().abs() == 0.5 {
                near.fetch_add(1, Ordering::Relaxed);
            }
            if calls.fetch_add(1, Ordering::Relaxed) % 16 == 0 {
                kept.lock().unwrap().push(p);
            }
            model.eval(p)
        };
        let start = Instant::now();
        let fit = fit_volume(&field, min, max, &Opts::default());
        let fitted = start.elapsed();
        let start = Instant::now();
        let (bricks, _) = model.colour(fit.bricks, 80, USUAL_MOST_CELLS, Threads::ONE);
        let coloured = start.elapsed();
        let (kept, calls) = (kept.into_inner().unwrap(), calls.into_inner());
        let again = (0..3).map(|_| { let at = Instant::now(); let sum: f64 = kept.iter().map(|p| model.eval(*p).min(1.0)).sum(); std::hint::black_box(sum); at.elapsed() }).min().unwrap();
        let timed: Duration = again * 16;
        let listed: usize = kept.iter().map(|p| model.listed_at(*p)).sum();
        println!("{name}: a sample's bucket lists {:.1} parts", listed as f64 / kept.len() as f64);
        let timed_on = |threads: Threads| (0..3).map(|_| { let at = Instant::now(); build_with(&spec, true, threads).unwrap(); at.elapsed() }).min().unwrap();
        let (whole, shared) = (timed_on(Threads::ONE), timed_on(Threads::available()));
        println!("{name}: a whole build on {} threads {shared:?}; {} of its {} samples are the 64 inside a cell the surface crosses", Threads::available().count(), near.load(Ordering::Relaxed), calls);
        let (buckets, occupied, listings) = model.buckets();
        println!("{name}: {buckets} buckets, {occupied} with parts, {:.1} parts in each of those", listings as f64 / occupied as f64);
        println!("{name}: {} parts, {} bricks; grown in {grown:?}, fitted in {fitted:?} of which the field's {} samples took about {timed:?}, coloured in {coloured:?}; a whole build {whole:?}", model.parts(), bricks.len(), calls);
    }
}
