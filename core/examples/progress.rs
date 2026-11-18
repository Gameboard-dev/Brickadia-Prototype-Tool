//! How a large build's progress bar moves, for setting each stage's share
//! of the bar (see `progress::part`), and what the bar costs.
//! `cargo run --release -p brickloft-core --example progress [-- name]`
//!
//! For each form: how long its build took, and the bar's amount and stage
//! every 25 ms of it (`EVERY=10` in the environment for every 10 ms). A
//! bar that moved evenly would have its amount rise with the time, from 0
//! at the start to 1 at the end: each line prints the two side by side.
//!
//! `-- cost` builds each form five times with a bar and five times
//! without, and prints the least time of each.

use brickloft_core::maze::Maze;
use brickloft_core::progress::{self, Progress};
use brickloft_core::spec::{build, Form, Spec};
use brickloft_core::tree::{Kind, Tree};
use brickloft_core::DVec3;
use std::time::{Duration, Instant};

fn tree(kind: Kind, times: f64) -> Spec {
    let (height, spread) = Tree::usual_size(kind);
    Spec { form: Form::Tree, points: vec![DVec3::splat(0.5)], radius: spread * times, rise: Some(height * times), grain: 0, tree: Tree { seed: 1, ..Tree::of(kind) }, ..Spec::default() }
}

fn main() {
    let asked = std::env::args().nth(1);
    let cost = asked.as_deref() == Some("cost");
    let only = asked.filter(|_| !cost);
    let every = std::env::var("EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(25);
    let sphere = |radius: f64, fill: bool| Spec { form: Form::Sphere, points: vec![DVec3::splat(0.5)], radius, fill, thick: 2.0, ..Spec::default() };
    let forms = [
        ("oak", tree(Kind::Oak, 1.0)),
        ("oak3", tree(Kind::Oak, 3.0)),
        ("oak6", tree(Kind::Oak, 6.0)),
        ("pine3", tree(Kind::Pine, 3.0)),
        ("beech6", tree(Kind::Beech, 6.0)),
        ("sphere", sphere(150.0, true)),
        ("shell", sphere(100.0, false)),
        ("maze", Spec { form: Form::Maze, points: vec![DVec3::splat(0.5)], radius: 160.0, thick: 6.0, rise: Some(30.0), maze: Maze { rings: 6, hedge: true, ..Maze::default() }, ..Spec::default() }),
    ];
    for (name, spec) in forms.iter().filter(|(name, _)| only.as_deref().is_none_or(|o| o == *name)) {
        if cost {
            let least = |reported: bool| {
                (0..5)
                    .map(|_| {
                        let began = Instant::now();
                        if reported {
                            let _ = progress::run(&Progress::new(), || build(spec));
                        } else {
                            let _ = build(spec);
                        }
                        began.elapsed().as_secs_f64() * 1000.0
                    })
                    .fold(f64::INFINITY, f64::min)
            };
            println!("{name}: {:.0} ms without a bar, {:.0} ms with one", least(false), least(true));
            continue;
        }
        let bar = Progress::new();
        let watched = bar.clone();
        let began = Instant::now();
        let watcher = std::thread::spawn(move || {
            let mut seen = Vec::new();
            while watched.fraction() != Some(1.0) && seen.len() < 4000 {
                seen.push((began.elapsed().as_secs_f64() * 1000.0, watched.fraction(), watched.stage().word()));
                std::thread::sleep(Duration::from_millis(every));
            }
            seen
        });
        let built = progress::run(&bar, || build(spec)).expect("not cancelled");
        let took = began.elapsed().as_secs_f64() * 1000.0;
        let seen = watcher.join().unwrap_or_default();
        println!("{name}: {took:.0} ms, {} bricks", built.map_or(0, |b| b.bricks.len()));
        for (at, fraction, stage) in seen {
            println!("  {:>6.0} ms  time {:>4.2}  bar {}  {stage}", at, at / took, fraction.map_or("  -  ".to_string(), |f| format!("{f:.2}")));
        }
    }
}
