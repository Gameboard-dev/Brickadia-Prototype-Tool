//! Measurements of the core: what a build costs and what it comes to,
//! printed to be read. They check nothing.
//!
//! `cargo run --release -p brickloft-core --example measure_core -- <name> [arguments]`
//!
//! With no name, or a name it does not know, it lists them. Each was a
//! test marked `#[ignore]` of the same name until 2026-11-21, when the user
//! asked that every test pass and none be left out ("A test that is 'not
//! meant to pass' doesn't make sense"): a measurement asserts nothing, so
//! it is run here by name and `cargo test` never carries it. Run them with
//! `--release`; the figures in docs/performance.md were taken so.

mod furniture;
mod glass;
mod lawn;
mod plants;

use brickloft_core::par::Threads;

/// A measurement: its name, what it prints, and the function that runs it
/// with the arguments after the name.
type Measure = (&'static str, &'static str, fn(&[String]));

const ALL: [Measure; 11] = [
    ("how_long_a_bookcase_takes", "bookcases of four sizes: bricks, shelves and books, and the time each takes", furniture::how_long_a_bookcase_takes),
    ("how_many_bricks_each_kind_is", "each kind of furniture at its usual size: bricks from five seeds, and the time", furniture::how_many_bricks_each_kind_is),
    ("how_long_the_large_pieces_take", "the largest pieces of the furniture plan's timing tests, against the plan's limits", furniture::how_long_the_large_pieces_take),
    ("how_long_glazing_takes", "glazed forms against the same forms plain", glass::how_long_glazing_takes),
    ("how_much_frame", "what glazing builds: bricks, error, the frame's and the glass's volumes", glass::how_much_frame),
    ("how_long_a_lawn_takes", "three lawns built from nothing, on one thread and on all", lawn::how_long_a_lawn_takes),
    ("where_a_touch_on_a_lawn_goes", "a touch on lawns of three sizes, from nothing, from the last build kept and as a whole build", lawn::where_a_touch_on_a_lawn_goes),
    ("landscapes_to_look_at", "<folder>: writes landscapes of ten seeds at three sizes there as spec files, to draw with the editor's form_picture example", lawn::landscapes_to_look_at),
    ("how_long_a_bloom_takes", "each flower at three openings: parts, bricks, size and time", plants::how_long_a_bloom_takes),
    ("where_the_time_goes", "each plant kind's build by stage: growing, fitting, the field's samples, colouring", plants::where_the_time_goes),
    ("spawn_cost", "what starting and joining threads costs, for the thresholds in core/src/par.rs", spawn_cost),
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().and_then(|name| ALL.iter().find(|m| m.0 == name.as_str())) {
        Some((_, _, run)) => run(&args[1..]),
        None => {
            if let Some(name) = args.first() {
                eprintln!("measure: no measurement called {name:?}");
            }
            eprintln!("cargo run --release -p brickloft-core --example measure_core -- <name> [arguments]\n");
            for (name, what, _) in ALL {
                eprintln!("  {name}: {what}");
            }
            std::process::exit(if args.is_empty() { 0 } else { 2 });
        }
    }
}

/// What starting threads costs, for the thresholds (`par.rs`, at the top):
/// the least of 200 starts and joins of each count of threads.
fn spawn_cost(_: &[String]) {
    for count in [2, 4, 8, 16] {
        let least = (0..200)
            .map(|_| {
                let start = std::time::Instant::now();
                std::hint::black_box(Threads::forced(count).map_ranges(count * 4, 1, |r| r.len()));
                start.elapsed().as_secs_f64() * 1e6
            })
            .fold(f64::INFINITY, f64::min);
        println!("{count} threads: {least:.0} microseconds to start and join, {:.0} a thread", least / (count - 1) as f64);
    }
}
