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
//! - `lawn`: the step 0 lawn 1000 by 800 touched, as the editor builds it.
//! - `volume`: the chunked volume on those scenes (docs/plan/rendering.md, "A DAG").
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
    Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: 62.0 * scale, rise: Some(110.0 * scale), tree: Tree { seed: 1, ..Tree::of(Kind::Oak) }, ..Spec::default() }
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
        // (with a print of its bricks and colours, to show a change to the fitter left them as they were)
        let mut h = 0xcbf29ce484222325u64;
        let mut take = |v: i64| h = (h ^ v as u64).wrapping_mul(0x100000001b3);
        for (b, shade) in built.bricks.iter().zip(built.shades.iter().chain(std::iter::repeat(&0))) {
            take(b.mask as i64);
            b.min.iter().chain(&b.ext).for_each(|v| take(*v as i64));
            take(*shade as i64);
        }
        println!("oak {scale}x, measured, {} threads: {ms:.0} ms, {} bricks, print {h:016x}", threads.count(), built.bricks.len());
    }
}

/// The step 0 join: the oak three times its size and a solid sphere of
/// `ball` in its crown, a quarter of the way down from its top, blend 2.
fn join(ball: f64, runs: usize) {
    let tree = oak(3.0);
    let built: Built = build_with(&tree, true, Threads::available()).unwrap();
    let (lo, hi) = brickloft_core::shapes::bounds(&built.bricks).unwrap();
    let crown = [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, lo[2] + 3 * (hi[2] - lo[2]) / 4];
    let sphere = Spec { form: Form::Sphere, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: ball, fill: true, blend: Some(2.0), ..Spec::default() };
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

/// The chunked volume on the scenes: how long a whole sample, a stroke and
/// a fit take, that the fit is `fit_volume`'s, and what the chunks hold.
fn volume() {
    use brickloft_core::fit_volume::{fit_volume, Opts};
    use brickloft_core::volume::{ground, stroked, Stroke, Volume};
    let opts = Opts { threads: Threads::available(), ..Opts::default() };
    let show = |name: &str, volume: &Volume| {
        let s = volume.stats();
        println!("{name}: {} chunks in the box, {} solid, {} crossed ({} unlike), {:.1} MB, {:.1} KB a crossed chunk", s.all, s.solid, s.mixed, s.unlike, s.bytes as f64 / 1048576.0, s.bytes as f64 / 1024.0 / s.mixed.max(1) as f64);
    };
    let time = |f: &mut dyn FnMut()| (0..3).map(|_| { let at = Instant::now(); f(); at.elapsed().as_secs_f64() * 1000.0 }).fold(f64::INFINITY, f64::min);
    // rolling ground 384 by 384 and 64 tall, and a bore through it
    let hills = ground(|x, y| 40.0 + 10.0 * (x / 23.0).sin() * (y / 29.0).cos(), 0.6);
    let (min, max) = ([-192, -192, 0], [192, 192, 64]);
    let mut v = Volume::new(min, max, opts);
    let whole = time(&mut || v.sample(&hills));
    let bore = [Stroke { from: DVec3::new(-20.0, 3.5, 30.0), to: DVec3::new(20.0, -2.5, 34.0), radius: 6.0, cut: true }];
    let solid = stroked(&hills, &bore);
    let (lo, hi) = bore[0].reach();
    let mut redone = 0;
    let stroke = time(&mut || redone = v.resample(&solid, lo, hi));
    let fit = time(&mut || { std::hint::black_box(v.fit()); });
    let fresh = time(&mut || { std::hint::black_box(fit_volume(&solid, min, max, &opts)); });
    println!("ground 384 by 384 by 64: sampled whole {whole:.1} ms; a bore samples {redone} chunks in {stroke:.2} ms; fitting the chunks {fit:.1} ms; fit_volume from nothing {fresh:.1} ms; same bricks: {}", v.fit().bricks == fit_volume(&solid, min, max, &opts).bricks);
    show("ground with a bore", &v);
    // a solid sphere of radius 150 at single cells
    let ball = |p: DVec3| (p - DVec3::splat(0.5)).length() - 150.0;
    let mut v = Volume::new([-152; 3], [153; 3], opts);
    let t = time(&mut || v.sample(&ball));
    println!("sphere of radius 150 sampled in {t:.0} ms");
    show("sphere of radius 150", &v);
    // the oak six times its size, at the brick size it is built at (3)
    let built = build_with(&oak(6.0), false, Threads::available()).unwrap();
    let probe = brickloft_core::spec::Probe::new(&oak(6.0), built.grain).unwrap();
    let g = built.grain as f64;
    let f = |p: DVec3| probe.distance(p * g) / g;
    let (lo, hi) = brickloft_core::shapes::bounds(&built.bricks).unwrap();
    let (min, max) = (lo.map(|v| v.div_euclid(built.grain) - 2), hi.map(|v| v.div_euclid(built.grain) + 3));
    let mut v = Volume::new(min, max, opts);
    let t = time(&mut || v.sample(&f));
    let fresh = time(&mut || { std::hint::black_box(fit_volume(&f, min, max, &opts)); });
    println!("oak 6x at size {g}: sampled into chunks {t:.0} ms, fit_volume {fresh:.0} ms; same bricks: {}", v.fit().bricks == fit_volume(&f, min, max, &opts).bricks);
    show("oak 6x at size 3", &v);
    // the lawn 1000 by 800 of step 0 with its first two strokes (a dig and a hill), its ground as a height surface
    let corners = [(-500.0, -400.0), (500.0, -400.0), (500.0, 400.0), (-500.0, 400.0)];
    let lawn = Spec { form: Form::Landscape, points: corners.iter().map(|(x, y)| DVec3::new(x + 0.5, y + 0.5, 0.5)).collect(), closed: true, rise: Some(brickloft_core::grass::USUAL_SIZE.0), pulls: vec![(DVec3::new(117.0, -88.0, 0.5), DVec3::new(24.0, 0.0, -23.5)), (DVec3::new(-113.0, 26.0, 0.5), DVec3::new(24.0, 0.0, 27.0))], ..Spec::default() };
    let earth = brickloft_core::spec::lawn_ground(&lawn).unwrap();
    let (lo, hi) = earth.cells();
    let (mut low, mut high, mut steep) = (f64::INFINITY, f64::NEG_INFINITY, 0.0f64);
    for y in lo[1]..hi[1] {
        for x in lo[0]..hi[0] {
            let place = earth.at(x, y).unwrap();
            (low, high) = (low.min(place.height), high.max(place.height));
            if let Some(s) = earth.slope(x, y) {
                steep = steep.max(s.length());
            }
        }
    }
    let height = |x: f64, y: f64| earth.at(x.floor() as i32, y.floor() as i32).map_or(low, |p| p.height);
    let f = ground(height, steep.min(4.0));
    let mut v = Volume::new([lo[0], lo[1], low.floor() as i32 - 2], [hi[0], hi[1], high.ceil() as i32 + 3], opts);
    let t = time(&mut || v.sample(&f));
    println!("lawn 1000 by 800: heights {low:.1} to {high:.1}, steepest {steep:.2}; sampled into chunks in {t:.0} ms");
    show("lawn 1000 by 800 as a volume", &v);
}

/// The step 0 lawn 1000 by 800 with its first two strokes, built as the
/// editor builds it, and then touched: a hill, the same lawn again, a dig
/// as deep as the deepest, each from what was kept of the build before.
fn lawn(runs: usize) {
    let corners = [(-500.0, -400.0), (500.0, -400.0), (500.0, 400.0), (-500.0, 400.0)];
    let touch = |x: f64, y: f64, range: f64, amount: f64| (DVec3::new(x + 0.5, y + 0.5, 0.5), DVec3::new(range, 0.0, amount));
    let lawn = Spec { form: Form::Landscape, points: corners.iter().map(|(x, y)| DVec3::new(x + 0.5, y + 0.5, 0.5)).collect(), closed: true, rise: Some(brickloft_core::grass::USUAL_SIZE.0), pulls: vec![touch(116.5, -88.5, 24.0, -23.5), touch(-113.5, 25.5, 24.0, 27.0)], ..Spec::default() }.snapped();
    let start = Instant::now();
    let bricks = build_with(&lawn, true, Threads::available()).unwrap().bricks.len();
    println!("lawn 1000 by 800: first build {:.0} ms, {bricks} bricks", start.elapsed().as_secs_f64() * 1000.0);
    for (name, extra) in [("a hill far from the edge", touch(-180.5, -150.5, 14.0, 9.0)), ("a dig as deep as the deepest", touch(90.5, -6.5, 24.0, -23.0))] {
        let touched = Spec { pulls: [lawn.pulls.clone(), vec![extra]].concat(), ..lawn.clone() };
        let ms: Vec<f64> = (0..2 * runs).map(|n| {
            let start = Instant::now();
            std::hint::black_box(build_with(if n % 2 == 0 { &touched } else { &lawn }, true, Threads::available()).unwrap());
            start.elapsed().as_secs_f64() * 1000.0
        }).collect();
        println!("{name}, and back, each from the build before: {:?} ms", ms.iter().map(|v| v.round() as i64).collect::<Vec<_>>());
    }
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
    if what == "lawn" {
        lawn(runs);
    }
    if what == "volume" {
        volume();
    }
}
