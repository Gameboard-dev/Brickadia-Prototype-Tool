use super::*;
use crate::fit_volume::fit_volume;

fn same(a: &Fit, b: &Fit) -> bool {
    a.bricks == b.bricks && a.solid.to_bits() == b.solid.to_bits() && a.error.to_bits() == b.error.to_bits()
}

fn ball(at: DVec3, radius: f64) -> impl Fn(DVec3) -> f64 + Sync {
    move |p| (p - at).length() - radius
}

/// Solids of several sorts, each in a box that is not a whole number of
/// chunks, off the lattice's lines: a solid sphere, a thin shell, a torus,
/// and rolling ground.
fn solids() -> Vec<(&'static str, Box<dyn Fn(DVec3) -> f64 + Sync>, [i32; 3], [i32; 3])> {
    let shell = |p: DVec3| ((p - DVec3::new(0.3, -0.2, 0.4)).length() - 21.0).abs() - 1.2;
    let torus = |p: DVec3| DVec3::new((p.x * p.x + p.y * p.y).sqrt() - 18.0, p.z, 0.0).length() - 5.5;
    let hills = ground(|x, y| 6.0 + 4.0 * (x / 9.0).sin() * (y / 11.0).cos(), 0.8);
    vec![
        ("solid sphere", Box::new(ball(DVec3::new(0.4, 0.1, -0.3), 23.5)), [-26, -25, -27], [27, 26, 25]),
        ("thin shell", Box::new(shell), [-24, -23, -24], [25, 24, 26]),
        ("torus", Box::new(torus), [-25, -25, -7], [25, 25, 7]),
        ("rolling ground", Box::new(hills), [-37, -29, -3], [40, 30, 14]),
    ]
}

/// A volume's bricks are `fit_volume`'s over the same box, brick for brick,
/// and its two totals to the last bit, on any number of threads.
#[test]
fn a_volume_fits_as_the_cell_by_cell_fitter_does() {
    for (name, f, min, max) in solids() {
        let whole = fit_volume(&f, min, max, &Opts::default());
        assert!(!whole.bricks.is_empty(), "{name}");
        for threads in [Threads::ONE, Threads::forced(3), Threads::available()] {
            let mut volume = Volume::new(min, max, Opts { threads, ..Opts::default() });
            volume.sample(&f);
            assert!(same(&volume.fit(), &whole), "{name} on {} threads", threads.count());
        }
    }
}

/// A chunk wholly inside is one value and one wholly outside is not kept:
/// a solid sphere of radius 60 is nearly all solid chunks, and the chunks
/// that hold a byte a cell are those its surface passes through.
#[test]
fn a_chunk_wholly_inside_or_outside_is_one_value_or_none() {
    let f = ball(DVec3::splat(0.5), 60.0);
    let mut volume = Volume::new([-64; 3], [65; 3], Opts { threads: Threads::available(), ..Opts::default() });
    volume.sample(&f);
    let stats = volume.stats();
    // (a sphere of radius 60 in chunks of 16: 100 wholly inside and 302 crossed, of the 729 in its box)
    assert!(stats.solid > 80 && stats.mixed < 400 && (stats.solid + stats.mixed) * 5 < stats.all * 3, "{stats:?}");
    assert!(volume.filled([0, 0, 0]) && volume.filled([0, 0, 59]) && !volume.filled([0, 0, 62]) && !volume.filled([50, 50, 50]));
}

/// A bore cut through rolling ground, and a mound added beside it, each
/// samples only the chunks it reaches again, and the fit after is that of
/// the whole solid fitted from nothing.
#[test]
fn a_stroke_samples_only_the_chunks_it_reaches_and_fits_as_a_whole_build() {
    let hills = ground(|x, y| 20.0 + 5.0 * (x / 13.0).sin() * (y / 17.0).cos(), 0.6);
    let (min, max) = ([-60, -50, -2], [61, 49, 30]);
    let opts = Opts { threads: Threads::available(), ..Opts::default() };
    let mut volume = Volume::new(min, max, opts);
    volume.sample(&hills);
    let strokes = [Stroke { from: DVec3::new(-30.3, -8.2, 14.4), to: DVec3::new(25.6, 3.1, 15.2), radius: 5.0, cut: true }, Stroke { from: DVec3::new(10.5, 30.5, 22.0), to: DVec3::new(10.5, 30.5, 22.0), radius: 7.0, cut: false }];
    let all = volume.stats().all;
    for k in 1..=strokes.len() {
        let solid = stroked(&hills, &strokes[..k]);
        let (lo, hi) = strokes[k - 1].reach();
        let redone = volume.resample(&solid, lo, hi);
        assert!(redone * 4 < all, "stroke {k} sampled {redone} chunks of {all}");
        assert!(same(&volume.fit(), &fit_volume(&solid, min, max, &opts)), "after stroke {k}");
    }
}

/// The cells that face up are the ground's top and, over a bore through
/// it, the bore's floor too: two in such a column, where a height a
/// column has room for one.
#[test]
fn a_bore_has_a_floor_that_faces_up_under_the_ground_s_top() {
    let flat = ground(|_, _| 24.0, 0.0);
    let bore = [Stroke { from: DVec3::new(-40.0, 0.5, 12.0), to: DVec3::new(40.0, 0.5, 12.0), radius: 6.0, cut: true }];
    let solid = stroked(&flat, &bore);
    let mut volume = Volume::new([-30, -20, 0], [30, 20, 32], Opts { threads: Threads::available(), ..Opts::default() });
    volume.sample(&solid);
    let tops = volume.tops();
    let column = |x: i32, y: i32| tops.iter().filter(|p| p[0] == x && p[1] == y).map(|p| p[2]).collect::<Vec<i32>>();
    assert_eq!(column(0, 0), vec![5, 23], "over the bore");
    assert_eq!(column(0, 15), vec![23], "beside it");
}

/// Sampling only the chunks a stroke reaches is several times quicker than
/// sampling the whole box again: a bore through ground 384 by 384 cells
/// and 64 tall. On one thread, so that it measures the work and not how
/// soon threads are given a core on a busy machine (on all of them a
/// stroke's 16 chunks took 4 ms alone and 50 in a full test run). The
/// faster of two, release only.
#[test]
#[cfg(not(debug_assertions))]
fn a_stroke_on_a_large_ground_is_sampled_quickly() {
    let hills = ground(|x, y| 40.0 + 10.0 * (x / 23.0).sin() * (y / 29.0).cos(), 0.6);
    let (min, max) = ([-192, -192, 0], [192, 192, 64]);
    let mut volume = Volume::new(min, max, Opts { threads: Threads::ONE, ..Opts::default() });
    let time = |f: &mut dyn FnMut()| (0..2).map(|_| { let at = std::time::Instant::now(); f(); at.elapsed().as_secs_f64() }).fold(f64::INFINITY, f64::min);
    let whole = time(&mut || volume.sample(&hills));
    let bore = [Stroke { from: DVec3::new(-20.0, 3.5, 30.0), to: DVec3::new(20.0, -2.5, 34.0), radius: 6.0, cut: true }];
    let solid = stroked(&hills, &bore);
    let (lo, hi) = bore[0].reach();
    let stroke = time(&mut || { volume.resample(&solid, lo, hi); });
    assert!(stroke * 8.0 < whole, "a stroke took {:.1} ms, the whole {:.1} ms", stroke * 1e3, whole * 1e3);
}
