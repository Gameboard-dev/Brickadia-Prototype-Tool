//! The landscape's height profiles, in one place: how a raised or dug
//! shape falls away from its middle, and how two heights meet. A brush's
//! hill or hollow ([`touch_share`]), a pond whose outline is noise
//! ([`pond_distance`]), the bank at a landscape's edge ([`smooth_min`]),
//! a stream's banks and a bed's floor ([`crate::grass::noise::ease`],
//! [`ramp`]) and the island's hanging rock ([`dome`]) are each one of
//! these, so that a hill, a pond and the underside are made of the same
//! curves and none is written out twice.
//!
//! The terrain itself is noise ranked over the landscape (see
//! `terrain::ramp`), and is not a profile about a middle.

use glam::DVec2;
use std::f64::consts::PI;

use super::noise;

/// A raised cosine: how much of a shape stands at `x` of the way out to
/// `y`, 1 at its middle falling to 0 at `y`, level at both
/// (<https://en.wikipedia.org/wiki/Raised_cosine_distribution>). So a hill
/// runs into its neighbours and into the flat with no crease. Written as
/// `x` of `y`, and not as one share, so that each of its users works out
/// the very same number it always has.
pub(crate) fn bell(x: f64, y: f64) -> f64 {
    0.5 * (1.0 + (PI * x / y).cos())
}

/// How much of a touch of the brush stands at `d` from its middle, of
/// `range`: the share of a push it raises (or digs) there, or of the way a
/// flattening brings the ground to its level.
///
/// A push is a [`bell`] over its whole range. A flattening does all of it
/// out to half its range and eases back over the other half on the same
/// curve, so a terrace cut into a hillside has a level top and a bank that
/// runs smoothly back into the hill. A sharp touch does all of it out to a
/// band at its edge, a fifth of the range wide and two cells at least, and
/// falls away over that: a table with steep sides or a pit with steep
/// walls, which the bell cannot make under a wide level top (its steepest
/// slope is `pi * amount / (2 * range)`).
pub(crate) fn touch_share(d: f64, range: f64, sharp: bool, flatten: bool) -> f64 {
    if sharp {
        let band = (range * 0.2).max(2.0).min(range);
        if d < range - band { 1.0 } else { bell(d - (range - band), band) }
    } else if flatten {
        if d < range * 0.5 { 1.0 } else { bell(d - range * 0.5, range * 0.5) }
    } else {
        bell(d, range)
    }
}

/// How far a pond's touch at `at` reaching `range` reads `p` from its
/// middle: the distance as a share of how far out its outline is that way,
/// times the range. Its outline is a closed spline, the Spline form's own
/// (centripetal Catmull-Rom, [`crate::curves::catmull_rom_span`]), through
/// sixteen points round the middle, each pushed in from [`FULL`] of the
/// range by up to [`WARP`] of it by the shared noise ([`noise::fbm`], three
/// octaves round a circle 3.2 lattice squares across):
/// bays where the noise pushes a run of points in, spits where it leaves
/// one out between them (the user, 2026-11-24: "the river and pond shapes
/// are still unnatural circles"; "Why not just use the same algorithm as
/// the spline").
///
/// So the touch's profile is its [`bell`] over that distance, and each of
/// its levels, the shore among them, is the outline drawn smaller: the
/// pond's water is that shape. A place on the outline reads the range, and
/// the outline is inside the range, so the touch reaches no further than a
/// round one of its range: the ground made from one kept knows which
/// places it reaches. Its numbers from the touch's own place, so a pond
/// keeps its shape however the lawn round it changes, and differs from the
/// next.
///
/// The outline is read a span at a time, the three about the way `p` lies
/// in, each as eight straight pieces, and not flattened whole as a Spline
/// is: a pond 40 across has 5,000 cells, each of which asks. `radii` are
/// how far its sixteen points are from the middle, the ways
/// [`noise::WAYS`] go: the noise's ([`pond_radii`]), or where its points
/// have been dragged (`crate::spec::pond_outline`).
pub(crate) fn pond_distance(at: DVec2, range: f64, radii: &[f32; 16], p: DVec2) -> f64 {
    let q = p - at;
    let d = q.length();
    if d >= range || d < 1e-9 {
        return d;
    }
    let way = |k: usize| DVec2::from(noise::WAYS[k % 16]);
    let point = |k: usize| (way(k) * radii[k % 16] as f64).extend(0.0);
    // (the sector of the sixteen `p` is in, and the ray from the middle through it against the spans of it and either side)
    let k = (0..16).find(|&k| way(k).perp_dot(q) >= 0.0 && q.perp_dot(way(k + 1)) > 0.0).unwrap_or(0);
    let u = q / d;
    let mut out = f64::MAX;
    for s in [k + 15, k + 16, k + 17] {
        let (span, t1, t2) = crate::curves::catmull_rom_span(point(s - 1), point(s), point(s + 1), point(s + 2));
        let mut a = span(t1).truncate();
        for i in 1..=8 {
            let b = span(t1 + (t2 - t1) * i as f64 / 8.0).truncate();
            let e = b - a;
            let across = u.perp_dot(e);
            if across.abs() > 1e-12 {
                let (r, along) = (a.perp_dot(e) / across, a.perp_dot(u) / across);
                if r > 0.0 && (0.0..=1.0).contains(&along) {
                    out = out.min(r);
                }
            }
            a = b;
        }
    }
    if out == f64::MAX { range } else { d / out * range }
}

/// The outline the noise gives a pond's touch at `at` reaching `range`:
/// how far its shore is from the middle each of the sixteen ways round
/// ([`noise::WAYS`]), each pushed in from [`FULL`] of the range by up to
/// [`WARP`] of it by the shared noise ([`noise::fbm`]). Its numbers from
/// the touch's own place, so a pond keeps its shape however the lawn round
/// it changes, and differs from the next. Randomize keeps these as the
/// pond's points (`crate::spec::POND_POINT`), which may then be dragged.
pub(crate) fn pond_radii(at: DVec2, range: f64) -> [f32; 16] {
    let seed = noise::lattice(at.x.floor() as i32, at.y.floor() as i32, 0x9_0DD);
    // (the noise's own spread stretched to reach the whole of 0 to 1: octaves of it round a circle stay within about a half either way)
    std::array::from_fn(|k| {
        let way = DVec2::from(noise::WAYS[k]);
        (range * FULL * (1.0 - WARP * (0.5 + 0.5 * (1.8 * noise::fbm(way * 3.2, 3, seed)).clamp(-1.0, 1.0)))) as f32
    })
}

/// How far in from [`FULL`] of a pond's range the noise pushes a point of
/// its outline at the most (see [`pond_distance`]), as a share of the
/// range: a little over half, so that a bay or a spit is seen, and no
/// point is pushed in so far that the pond is pinched in two. It was two
/// fifths, with two octaves on a circle 2.4 across, and the bays were soft
/// and the spits mild (land105's pictures): the third octave, finer,
/// makes the narrow spits and coves between the broad bays.
pub(crate) const WARP: f64 = 0.55;

/// How far out a pond's outline goes, as a share of its range, where the
/// noise does not push it in: a little inside, so that the spline, which
/// may bulge a little past its points, stays inside the range.
pub(crate) const FULL: f64 = 0.95;

/// The lower of `a` and `b`, taken smoothly over a knee `k` wide: the
/// quadratic smooth minimum (<https://iquilezles.org/articles/smin/>),
/// which is the lower exactly where they are `k` or more apart and dips
/// under both, by up to a quarter of `k`, where they meet. The bank at a
/// landscape's edge meets the ground above it by this with no crease.
pub(crate) fn smooth_min(a: f64, b: f64, k: f64) -> f64 {
    let gap = (k - (a - b).abs()).max(0.0);
    a.min(b) - gap * gap / (4.0 * k)
}

/// A half-ellipsoid's depth at `r2`, the square of the distance from its
/// middle in its own radii: 1 at the middle, 0 at its rim and past it. The
/// island's hanging shapes are each this, so where two overlap the deeper
/// shows, as spheres that interlock.
pub(crate) fn dome(r2: f64) -> f64 {
    if r2 < 1.0 { (1.0 - r2).sqrt() } else { 0.0 }
}

/// A straight ramp from `from` at 0 to `to` at `run`, and `to` beyond:
/// a bed going down from its shore to its depth.
pub(crate) fn ramp(x: f64, run: f64, from: f64, to: f64) -> f64 {
    (from + x * (to - from) / run).min(to)
}
