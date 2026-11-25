//! The lawn 1000 by 800 of step 0 (docs/performance.md, "The large lawn"):
//! what is kept of it, and a touch on it from what was kept.

use super::*;

/// The lawn 1000 by 800 of step 0 is kept, its tiles and their pieces of
/// ground with it; and a touch far from
/// its edge and its water, built from what was kept, lays only the tiles
/// it reaches and is several times quicker than the whole lawn. Its
/// tiles' pieces of ground took 152 MB with a margin each, and nothing
/// was kept of it: every touch laid all 1,596 tiles (0.23 to 0.87 s, and
/// 1.2 s on a busy machine). The faster of two, timed only where the
/// build is optimised, in the processor time of every thread
/// (`par::meter`), which a machine busy with other tests does not
/// lengthen: on the clock, a touch timed under the load of other builds
/// read 2.4 s against 3.1 s for the whole lawn, where alone it is 0.31
/// against 1.47 (2026-11-23). What is kept and the times are printed
/// (`-- --nocapture`).
#[test]
fn the_largest_lawn_keeps_its_tiles_and_a_touch_lays_only_its_own() {
    if cfg!(debug_assertions) {
        return;
    }
    use crate::par::meter::processor_time;
    let lawn = Spec { pulls: vec![touch(116.5, -88.5, 24.0, -23.5, 0.0), touch(-113.5, 25.5, 24.0, 27.0, 0.0)], ..as_measured(1000.0, 800.0) };
    let touched = Spec { pulls: [lawn.pulls.clone(), vec![touch(-180.5, -150.5, 14.0, 9.0, 0.0)]].concat(), ..lawn.clone() };
    let mut kept = kept::Lawn::default();
    laid_from(&mut kept, &lawn, Threads::available());
    assert!(kept.trimmed() && kept.tiles.len() > 1500, "{:?}", kept.parts());
    let (all, parts) = kept.parts();
    println!("kept: {} MB of {} tiles; {parts:?}", all >> 20, kept.tiles.len());
    let whole = (0..2).map(|_| processor_time(|| std::hint::black_box(laid_from(&mut kept::Lawn::default(), &touched, Threads::available()))).1.as_secs_f64()).fold(f64::INFINITY, f64::min);
    let (mut most, mut took) = (0, f64::INFINITY);
    for n in 0..4 {
        let (_, spent) = processor_time(|| std::hint::black_box(laid_from(&mut kept, if n % 2 == 0 { &touched } else { &lawn }, Threads::available())));
        took = took.min(spent.as_secs_f64());
        most = most.max(kept.laid);
        assert!(kept.trimmed());
    }
    println!("a touch from nothing {whole:.3} s, from what was kept {took:.3} s, laying at most {most} tiles; kept after trimming: {} MB, {} tiles, the last lawn {}", kept.parts().0 >> 20, kept.tiles.len(), if kept.last.is_some() { "kept" } else { "dropped" });
    assert!(most <= 9, "a touch laid {most} tiles");
    assert!(took * 3.0 < whole, "a touch took {took:.3} s from what was kept, and the whole lawn {whole:.3} s");
}

/// A landscape 1000 by 800 from Randomize, composed and built whole: the
/// processor time of every thread (`par::meter`, which a machine busy with
/// other tests does not lengthen), the least of two, printed
/// (`-- --nocapture`). Step 5 of the landscape rework (2026-11-22: wider
/// rivers and ponds, larger hills) measured it before and after:
/// docs/performance.md. The ceiling is some three times what was measured.
#[test]
fn a_randomized_landscape_1000_by_800_is_built_in_its_time() {
    if cfg!(debug_assertions) {
        return;
    }
    let lawn = land::settings(&as_measured(1000.0, 800.0));
    let spec = Spec { pulls: land::compose(&lawn, 1, None).unwrap().pulls, ..lawn };
    let took = crate::par::meter::least(2, || {
        // (from nothing kept: `build` keeps the lawn, and its second run was the first's)
        std::hint::black_box(laid_from(&mut kept::Lawn::default(), &spec, Threads::available()));
    })
    .as_secs_f64();
    println!("a Randomized landscape 1000 by 800, {} touches: {took:.2} s of processor time", spec.pulls.len());
    // (13.6 s before step 5, 2026-11-22)
    assert!(took < 40.0, "{took:.2} s");
}

/// Randomize's touches on lawns 216 by 144 to 1400 by 1100, several seeds
/// each, facing either way: within what a lawn takes
/// ([`crate::spec::MOST_TOUCHES`]), with a third of it to spare for the
/// brush, and read back from a save. A pond is kept as its touch and 16
/// points of its shore (`crate::spec::POND_POINT`): 500 by 400, seed 3,
/// had 185 touches of the 240 there were (land107), and a landscape whose
/// touches are over the most is refused when it is opened again.
#[test]
fn randomize_keeps_within_the_touches_a_lawn_takes() {
    let (mut most, mut composed) = ((0, String::new()), Vec::new());
    for (long, wide, seeds) in [(216.0, 144.0, 1..=4u64), (500.0, 400.0, 1..=6), (1000.0, 800.0, 1..=4), (1400.0, 1100.0, 1..=2)] {
        for seed in seeds {
            for facing in [None, Some(270)] {
                let lawn = land::settings(&plain(long, wide));
                let Ok(made) = land::compose(&lawn, seed, facing) else { continue };
                let name = format!("{long}x{wide} seed {seed} facing {facing:?}");
                composed.push(format!("{long}x{wide}: {}", made.pulls.len()));
                if made.pulls.len() > most.0 {
                    most = (made.pulls.len(), name.clone());
                }
                assert!(made.pulls.len() * 3 <= crate::spec::MOST_TOUCHES * 2, "{name}: {} touches of {}", made.pulls.len(), crate::spec::MOST_TOUCHES);
                let saved = crate::report::spec_text(&Spec { pulls: made.pulls.clone(), ..lawn.clone() });
                assert!(crate::report::parse_spec(&saved).is_ok_and(|read| read.pulls.len() == made.pulls.len()), "{name}: its save is not read back");
            }
        }
    }
    println!("the most touches: {} ({}), of {}; each landscape's {composed:?}", most.0, most.1, crate::spec::MOST_TOUCHES);
    // (the largest lawns composed too, and not refused as too large)
    assert!(composed.iter().any(|c| c.starts_with("1400x1100")), "{composed:?}");
}
