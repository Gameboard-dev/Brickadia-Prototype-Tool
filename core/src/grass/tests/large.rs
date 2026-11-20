//! The lawn 1000 by 800 of step 0 (docs/performance.md, "The large lawn"):
//! what is kept of it, and a touch on it from what was kept.

use super::*;

/// What is kept of the step 0 lawn 1000 by 800, and what a touch on it costs kept and not: run by name with `--release -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn what_the_largest_lawn_keeps() {
    use std::time::Instant;
    let lawn = Spec { pulls: vec![touch(116.5, -88.5, 24.0, -23.5, 0.0), touch(-113.5, 25.5, 24.0, 27.0, 0.0)], ..as_measured(1000.0, 800.0) };
    let touched = Spec { pulls: [lawn.pulls.clone(), vec![touch(-180.5, -150.5, 14.0, 9.0, 0.0)]].concat(), ..lawn.clone() };
    let mut kept = kept::Lawn::default();
    laid_from(&mut kept, &lawn, Threads::available());
    let (all, parts) = kept.parts();
    println!("kept: {} MB of {} tiles; {parts:?}", all >> 20, kept.tiles.len());
    let nothing = (0..2).map(|_| { let at = Instant::now(); std::hint::black_box(laid_from(&mut kept::Lawn::default(), &touched, Threads::available())); at.elapsed() }).min().unwrap();
    let from_kept = (0..4).map(|n| { let at = Instant::now(); std::hint::black_box(laid_from(&mut kept, if n % 2 == 0 { &touched } else { &lawn }, Threads::available())); at.elapsed() }).min().unwrap();
    println!("a touch from nothing {nothing:?}, from what was kept {from_kept:?}, laying {} tiles", kept.laid);
    let trimmed = kept.trimmed();
    println!("trimmed to keep: {} MB, {} tiles, the last lawn {}", kept.parts().0 >> 20, kept.tiles.len(), if kept.last.is_some() { "kept" } else { "dropped" });
    assert!(trimmed);
}

/// The lawn 1000 by 800 of step 0 is kept, its tiles and their pieces of
/// ground with it; and a touch far from
/// its edge and its water, built from what was kept, lays only the tiles
/// it reaches and is several times quicker than the whole lawn. Its
/// tiles' pieces of ground took 152 MB with a margin each, and nothing
/// was kept of it: every touch laid all 1,596 tiles (0.23 to 0.87 s, and
/// 1.2 s on a busy machine). The faster of two, timed only where the
/// build is optimised.
#[test]
fn the_largest_lawn_keeps_its_tiles_and_a_touch_lays_only_its_own() {
    if cfg!(debug_assertions) {
        return;
    }
    use std::time::Instant;
    let lawn = Spec { pulls: vec![touch(116.5, -88.5, 24.0, -23.5, 0.0), touch(-113.5, 25.5, 24.0, 27.0, 0.0)], ..as_measured(1000.0, 800.0) };
    let touched = Spec { pulls: [lawn.pulls.clone(), vec![touch(-180.5, -150.5, 14.0, 9.0, 0.0)]].concat(), ..lawn.clone() };
    let mut kept = kept::Lawn::default();
    laid_from(&mut kept, &lawn, Threads::available());
    assert!(kept.trimmed() && kept.tiles.len() > 1500, "{:?}", kept.parts());
    let whole = (0..2).map(|_| { let at = Instant::now(); std::hint::black_box(laid_from(&mut kept::Lawn::default(), &touched, Threads::available())); at.elapsed().as_secs_f64() }).fold(f64::INFINITY, f64::min);
    let (mut most, mut took) = (0, f64::INFINITY);
    for n in 0..4 {
        let at = Instant::now();
        std::hint::black_box(laid_from(&mut kept, if n % 2 == 0 { &touched } else { &lawn }, Threads::available()));
        took = took.min(at.elapsed().as_secs_f64());
        most = most.max(kept.laid);
        assert!(kept.trimmed());
    }
    assert!(most <= 9, "a touch laid {most} tiles");
    assert!(took * 3.0 < whole, "a touch took {took:.3} s from what was kept, and the whole lawn {whole:.3} s");
}
