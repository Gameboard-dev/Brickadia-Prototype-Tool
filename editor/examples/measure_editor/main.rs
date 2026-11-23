//! Measurements of the editor: what a change costs from the build to the
//! tiles the graphics card is given, printed to be read. They check
//! nothing, and need no window.
//!
//! `cargo run --release -p brickloft-editor --example measure_editor -- <name>`
//!
//! With no name, or a name it does not know, it lists them. Each was a
//! test marked `#[ignore]` of the same name until 2026-11-21, when the user
//! asked that every test pass and none be left out ("A test that is 'not
//! meant to pass' doesn't make sense"): a measurement asserts nothing, so
//! it is run here by name and `cargo test` never carries it. Run them with
//! `--release`; the figures in docs/performance.md were taken so.

mod colour;
mod lawn;

use brickloft_core::spec::{build, Form, Spec};
use brickloft_core::DVec3;
use brickloft_editor::faces::{bits, Index};
use brickloft_editor::tiles::{Drawn, Tiles};

/// A measurement: its name, what it prints, and the function that runs it.
type Measure = (&'static str, &'static str, fn());

const ALL: [Measure; 7] = [
    ("how_long_the_bits_take", "the visible-face bits of each tile of a lawn and of a large oak: time, and the faces and bricks left out", how_long_the_bits_take),
    ("how_long_taking_a_lawn_is", "taking a large lawn's bricks into tiles, and again after a touch", how_long_taking_a_lawn_is),
    ("timing_sculpting_a_lawn", "touches of the brush on a lawn while dragged and let go, and an oak joined into it", lawn::timing_sculpting_a_lawn),
    ("timing_a_touch_on_lawns_of_three_sizes", "a touch from the build to the tiles, on lawns of three sizes, with the last build kept and with none", lawn::timing_a_touch_on_lawns_of_three_sizes),
    ("timing_a_cube_on_a_lawn", "moving and reshaping a cube beside a lawn and among its blades, part by part", lawn::timing_a_cube_on_a_lawn),
    ("timing_the_plants_of_a_large_landscape", "the plants of a 1000 by 800 landscape built behind the window (BRICKLOFT_LAWN, BRICKLOFT_CEILING, BRICKLOFT_ALONE)", lawn::timing_the_plants_of_a_large_landscape),
    ("timing_a_colour_change", "a change of colour alone on large stained-glass forms and a 1000 by 800 landscape: the time to the bricks coloured anew, and whether it built", colour::timing_a_colour_change),
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().and_then(|name| ALL.iter().find(|m| m.0 == name.as_str())) {
        Some((_, _, run)) => run(),
        None => {
            if let Some(name) = args.first() {
                eprintln!("measure: no measurement called {name:?}");
            }
            eprintln!("cargo run --release -p brickloft-editor --example measure_editor -- <name>\n");
            for (name, what, _) in ALL {
                eprintln!("  {name}: {what}");
            }
            std::process::exit(if args.is_empty() { 0 } else { 2 });
        }
    }
}

/// How long the visible-face bits take for each tile of a lawn and of a
/// large oak, and how many faces and bricks they leave out
/// (`editor/src/faces.rs`).
fn how_long_the_bits_take() {
    let blades = Spec { form: Form::Landscape, points: vec![DVec3::new(-149.5, -119.5, 0.5), DVec3::new(150.5, -119.5, 0.5), DVec3::new(150.5, 120.5, 0.5), DVec3::new(-149.5, 120.5, 0.5)], closed: true, ..Spec::default() };
    let oak = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 124.0, rise: Some(220.0), ..Spec::default() };
    for (name, spec) in [("lawn 300 by 240", blades), ("oak 2x", oak)] {
        let built = build(&spec).unwrap();
        let bricks: Vec<Drawn> = built.bricks.iter().map(|b| (*b, [100, 100, 100], [false; 3])).collect();
        let mut tiles = Tiles::default();
        tiles.take(bricks.iter().copied());
        let keys: Vec<_> = tiles.keys().copied().collect();
        let at = std::time::Instant::now();
        let indexes: Vec<Index> = keys.iter().map(|k| Index::of(tiles.of(k))).collect();
        let indexing = at.elapsed();
        let at = std::time::Instant::now();
        let (mut faces, mut shown, mut gone) = (0usize, 0usize, 0usize);
        for (k, index) in keys.iter().zip(&indexes) {
            let near: Vec<&Index> = indexes.iter().filter(|o| o.meets(index.low, index.high)).collect();
            for b in bits(tiles.of(k), &near) {
                faces += 6;
                shown += b.count_ones() as usize;
                gone += (b == 0) as usize;
            }
        }
        println!("{name}: {} bricks in {} tiles; indexing {:?}, bits {:?}; faces shown {} of {} ({:.0}%), bricks left out {} ({:.0}%)", bricks.len(), keys.len(), indexing, at.elapsed(), shown, faces, 100.0 * shown as f64 / faces as f64, gone, 100.0 * gone as f64 / bricks.len() as f64);
    }
}

/// A dry lawn 320 by 240 with a touch of the brush at each of `touches`,
/// as the tiles' tests take one, in tile bricks.
fn lawn(touches: &[(f64, f64)]) -> Vec<Drawn> {
    use brickloft_core::grass::Grass;
    let pulls = touches.iter().map(|(x, y)| (DVec3::new(*x, *y, 0.5), DVec3::new(20.0, 0.0, 7.0))).collect();
    // (dry: a pond's level is found from the whole of the ground)
    let spec = Spec { form: Form::Landscape, points: vec![DVec3::new(-99.5, 0.5, 0.5), DVec3::new(0.5, 0.5, 0.5), DVec3::new(100.5, 0.5, 0.5)], radius: 120.0, rise: Some(5.0), grass: Grass { water: 0, ..Grass::default() }, pulls, ..Spec::default() };
    let built = build(&spec).unwrap();
    built.bricks.iter().zip(&built.shades).map(|(b, shade)| (*b, [*shade, 100, 50], [false; 3])).collect()
}

/// How long taking a large lawn's bricks into tiles is, and again after a
/// touch: the least of twenty (`editor/src/tiles.rs`).
fn how_long_taking_a_lawn_is() {
    let (before, after) = (lawn(&[(-150.5, 40.5), (90.5, -60.5)]), lawn(&[(-150.5, 40.5), (90.5, -60.5), (-60.5, -30.5)]));
    let mut tiles = Tiles::default();
    let mut least = [std::time::Duration::MAX; 2];
    for _ in 0..20 {
        for (n, bricks) in [&before, &after].into_iter().enumerate() {
            let at = std::time::Instant::now();
            std::hint::black_box(tiles.take(bricks.iter().copied()));
            least[n] = least[n].min(at.elapsed());
        }
    }
    println!("taking {} bricks: {:?}, and after a touch {:?}", before.len(), least[0], least[1]);
}
