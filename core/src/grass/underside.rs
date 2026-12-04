//! A floating island's underside (moved out of `grass.rs` by concern,
//! 2026-11-22, when Separation and Points came to it).

use super::*;

/// How far under a floating island's level its underside hangs at each
/// cell of a table `n` cells each way, the first at `first` from the foot,
/// whose distances inside the outline are `far`: `protrude` times the
/// island's narrower width at its deepest. The user, 2026-11-19: "a large
/// rocky bottom of interlocking spheres, ridges, etc., with the protrusion
/// adjustable".
///
/// The underside is the deepest of several shapes at each place, each
/// from the seed:
///
/// - a bowl under the whole island, going down from the outline with the
///   distance inside it ($`0.45\,D\,t^{0.7}`$ for $`t`$ the distance as a
///   share of the greatest), so the rim is a lip and the middle hangs;
/// - lumps, half-spheres flattened or drawn out into ridges two or three
///   times as long as they are wide, a quarter to a half of the width
///   across and a third to two thirds of the depth $`D`$ down, set
///   anywhere a fifth of the way in or more;
/// - one to three tips by the seed, or as many as **Points** says, narrow
///   and as deep as $`D`$ or nearly, set half way in or more: the craggy
///   point, or several hanging points. Pulled apart by **Separation**
///   (the user, 2026-11-22: at a high Protrusion the points ran into one
///   mass), each is the furthest of several throws from those set before
///   it, as far out as a fifth of the way in, narrower, and the lumps and
///   the bowl between them shallower, so that each reads on its own;
///
/// and on that a little noise, two octaves, 11 and 5 cells across,
/// so the faces are craggy and not smooth bowls. Each shape is the depth
/// of a half-ellipsoid, $`d\sqrt{1 - r^2}`$ ([`profile::dome`]), so where
/// two overlap the deeper shows: spheres that interlock; and each is read
/// at the place moved by domain warping, so its rim bends.
///
/// The noise is the terrain's (the user, 2026-11-24, of Randomize's noise:
/// "This should use a shared mechanism with the protrusions rather than
/// being isolated functionality"): layered gradient noise and domain
/// warping from [`noise`], as the hills and the pond outlines are. It was
/// value noise of its own, blockier, on two lattices 5 and 11 across.
///
/// Worked out once for an outline and kept, as its distances are, and laid
/// as rock in level beds whose pieces join across the cells into slabs
/// (see `Rule::tile`): the volume fitted in bricks as large as its beds
/// allow, and not a brick for each cell of it.
pub(super) fn underside(far: &[f32], n: [usize; 2], first: DVec2, [protrude, separation, tips]: [f64; 3], seed: u32) -> Vec<f32> {
    let at = |c: usize| first + DVec2::new((c % n[0]) as f64, (c / n[0]) as f64);
    let covered: Vec<usize> = (0..far.len()).filter(|c| far[*c].is_sign_positive()).collect();
    if covered.is_empty() {
        return vec![0.0; far.len()];
    }
    let most = covered.iter().map(|c| far[*c] as f64).fold(1.0, f64::max);
    let (lo, hi) = covered.iter().fold((DVec2::MAX, DVec2::MIN), |(lo, hi), c| (lo.min(at(*c)), hi.max(at(*c))));
    let width = (hi - lo).min_element().max(4.0);
    let deep = protrude * width;
    // (numbers in turn from the seed: each from its own place in the run)
    let mut k = 0;
    let mut next = || {
        k += 1;
        hash(k, 7, 71, seed)
    };
    // a covered cell at least `share` of the greatest distance in, of a few thrown
    let inner = |share: f64, next: &mut dyn FnMut() -> f64| (0..24).map(|_| covered[(next() * covered.len() as f64) as usize % covered.len()]).find(|c| far[*c] as f64 >= share * most).map(at);
    // each shape: its middle, how far across it reaches, how deep, which way it is drawn out and by how much
    let mut shapes: Vec<(DVec2, f64, f64, DVec2, f64)> = Vec::new();
    // (the seed's number of tips drawn whatever is asked, so that the numbers after it are the same: at 0 and 0 the underside is the one it was)
    let by_seed = 1 + (next() * 3.0) as usize;
    let s = separation.clamp(0.0, 1.0);
    let tips = if tips >= 1.0 { tips as usize } else { by_seed };
    // (more tips than three are narrower, so that they fit side by side)
    let narrow = (1.0 - 0.5 * s) / (tips as f64 / 3.0).max(1.0).sqrt();
    let mut set: Vec<DVec2> = Vec::new();
    for _ in 0..tips {
        let c = if s > 0.0 && !set.is_empty() {
            let clear = |c: &DVec2| set.iter().map(|q| c.distance(*q)).fold(f64::MAX, f64::min);
            (0..2 + (10.0 * s) as usize).filter_map(|_| inner(0.5 - 0.3 * s, &mut next)).max_by(|a, b| clear(a).total_cmp(&clear(b)))
        } else {
            inner(0.5 - 0.3 * s, &mut next)
        };
        if let Some(c) = c {
            set.push(c);
            shapes.push((c, width * (0.1 + 0.08 * next()) * narrow, deep * (0.8 + 0.2 * next()), DVec2::from_angle(TAU * next()), 1.0 + 0.4 * next()));
        }
    }
    let lumps = 4 + ((hi - lo).x * (hi - lo).y / 2500.0).min(8.0) as usize;
    for _ in 0..lumps {
        if let Some(c) = inner(0.2, &mut next) {
            let ridge = next() < 0.4;
            shapes.push((c, width * (0.12 + 0.12 * next()), deep * (0.33 + 0.33 * next()) * (1.0 - 0.6 * s), DVec2::from_angle(TAU * next()), if ridge { 2.0 + next() } else { 1.0 + 0.3 * next() }));
        }
    }
    (0..far.len())
        .map(|c| {
            if !far[c].is_sign_positive() {
                return 0.0;
            }
            let p = at(c);
            let t = (far[c] as f64 / most).clamp(0.0, 1.0);
            let bowl = 0.45 * (1.0 - 0.5 * s) * deep * t.powf(0.7);
            // (each shape read at the place moved by the terrain's domain warping, so that its rim bends as a pond's shore does: lumps that are not ellipses)
            let bent = p + noise::warp(p / (0.25 * width), 2, seed) * (0.06 * width);
            let lumpy = shapes.iter().map(|&(middle, reach, down, way, long)| {
                let q = bent - middle;
                let r2 = (q.dot(way) / (reach * long)).powi(2) + (q.perp_dot(way) / reach).powi(2);
                down * profile::dome(r2)
            }).fold(0.0, f64::max);
            // (the terrain's layered gradient noise, about 11 cells across and half that on it)
            let crag = 3.0 * noise::fbm(p / 11.0, 2, seed ^ 0x0C2A) * (deep / 20.0).min(1.0);
            // (at least two cells of rock all round: a lip under the soil at the outline)
            (bowl.max(lumpy) + crag).max(2.0 + 2.0 * t) as f32
        })
        .collect()
}
