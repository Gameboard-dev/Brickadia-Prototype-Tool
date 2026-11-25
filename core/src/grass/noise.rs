//! The landscape's noise, in one place: value noise and gradient noise,
//! layered noise (fractional Brownian motion and its ridged kind), domain
//! warping, a meander along a line, and the easing curves they and the
//! height profiles blend with (the user, 2026-11-24: ponds, rivers and
//! hills "'all' use the same/centralized logic for terrain manipulation,
//! gradients, and noise sampling").
//!
//! Until then there were three: value noise twice in `grass.rs` (once on
//! whole cells for the cliffs' edges, once anywhere for the roughness, the
//! island's underside and the river's way), and gradient noise in
//! `terrain.rs`; the smoothstep ease was written out in five places. Each
//! user now reads these, and each kind is written once.
//!
//! Which kind where:
//!
//! - **Value noise** ([`value`], [`value_cell`]): a number thrown at each
//!   lattice point, eased between (<https://en.wikipedia.org/wiki/Value_noise>).
//!   A third the arithmetic of gradient noise, and blockier: for what is
//!   cut into cells anyway and read millions of times, the cliffs' edges,
//!   the ledges, the terraces and lumps of rough ground.
//! - **Gradient noise** ([`gradient`]) and its layers ([`fbm`], [`ridged`]):
//!   smoother, with no lattice showing, for shapes seen whole: the
//!   terrain's hills and ridges, the pond outlines ([`warp`]), the
//!   island's underside, the meander of a river or stream ([`meander`]).
//!
//! Everything is whole-number hashing and the four operations of
//! arithmetic, so the same landscape is the same on any machine: no sine
//! or cosine, which a platform's library may round differently.

use glam::DVec2;

use crate::tree::hash;

/// Smoothstep's cubic, $`3t^2 - 2t^3`$ for `t` from 0 to 1: level at both
/// ends. The ease of value noise, of a terrace's riser, of a stream's bank
/// and of where the terrain's ridges are.
pub(crate) fn ease(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// [`ease`] between `a` and `b`: 0 at `a` or before, 1 at `b` or after.
pub(crate) fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    ease(((x - a) / (b - a)).clamp(0.0, 1.0))
}

/// Perlin's quintic, $`6t^5 - 15t^4 + 10t^3`$: level and with no bend at
/// both ends, so gradient noise has no crease along its lattice lines.
pub(crate) fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Value noise, 0 to 1, in the square of the lattice at `(i, j)`, `u` and
/// `v` of the way across it.
fn value_in(i: i32, j: i32, u: f64, v: f64, which: i32, seed: u32) -> f64 {
    let (u, v) = (ease(u), ease(v));
    let at = |a: i32, b: i32| hash(i + a, j + b, which, seed);
    let (low, high) = (at(0, 0) + (at(1, 0) - at(0, 0)) * u, at(0, 1) + (at(1, 1) - at(0, 1)) * u);
    low + (high - low) * v
}

/// Value noise at any place `p`, 0 to 1, on squares `side` across: a
/// number that changes slowly from place to place. `which` keeps one use's
/// numbers apart from another's.
pub(crate) fn value(p: DVec2, side: f64, which: i32, seed: u32) -> f64 {
    let q = p / side;
    let (i, j) = (q.x.floor(), q.y.floor());
    value_in(i as i32, j as i32, q.x - i, q.y - j, which, seed)
}

/// [`value`] at a cell `(x, y)` on squares a whole `side` of cells across,
/// worked out in whole numbers where it can be: the cliffs' edges and
/// ledges read it at every cell of the lawn, and a cell's place in its
/// square is then its remainder, exactly, with no division to round.
pub(crate) fn value_cell(x: i32, y: i32, side: i32, which: i32, seed: u32) -> f64 {
    value_in(x.div_euclid(side), y.div_euclid(side), x.rem_euclid(side) as f64 / side as f64, y.rem_euclid(side) as f64 / side as f64, which, seed)
}

/// Sixteen directions, evenly round, for the gradients at the lattice's
/// points: written out, so that no machine works out a cosine of its own.
pub(crate) const WAYS: [(f64, f64); 16] = [
    (1.0, 0.0), (0.923_879_532_511_286_7, 0.382_683_432_365_089_8), (0.707_106_781_186_547_6, 0.707_106_781_186_547_6), (0.382_683_432_365_089_8, 0.923_879_532_511_286_7),
    (0.0, 1.0), (-0.382_683_432_365_089_8, 0.923_879_532_511_286_7), (-0.707_106_781_186_547_6, 0.707_106_781_186_547_6), (-0.923_879_532_511_286_7, 0.382_683_432_365_089_8),
    (-1.0, 0.0), (-0.923_879_532_511_286_7, -0.382_683_432_365_089_8), (-0.707_106_781_186_547_6, -0.707_106_781_186_547_6), (-0.382_683_432_365_089_8, -0.923_879_532_511_286_7),
    (0.0, -1.0), (0.382_683_432_365_089_8, -0.923_879_532_511_286_7), (0.707_106_781_186_547_6, -0.707_106_781_186_547_6), (0.923_879_532_511_286_7, -0.382_683_432_365_089_8),
];

/// A hash of a lattice point and a seed (a few rounds of multiply and
/// shift, as [`hash`]), whole: which of [`WAYS`] the gradient there takes.
pub(crate) fn lattice(i: i32, j: i32, seed: u32) -> u32 {
    let mut h = (i as u32).wrapping_mul(0x8DA6_B343) ^ (j as u32).wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h = (h ^ (h >> 16)).wrapping_mul(0x7FEB_352D);
    h = (h ^ (h >> 15)).wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

/// Gradient noise at `p`, about -1 to 1: Perlin's, with sixteen directions
/// from a hash of the lattice point
/// (<https://mrl.cs.nyu.edu/~perlin/paper445.pdf>), eased by his quintic.
pub(crate) fn gradient(p: DVec2, seed: u32) -> f64 {
    let (fi, fj) = (p.x.floor(), p.y.floor());
    let (fx, fy) = (p.x - fi, p.y - fj);
    let (i, j) = (fi as i32, fj as i32);
    let dot = |di: i32, dj: i32| {
        let (gx, gy) = WAYS[(lattice(i + di, j + dj, seed) & 15) as usize];
        gx * (fx - di as f64) + gy * (fy - dj as f64)
    };
    let (u, v) = (fade(fx), fade(fy));
    let (a, b) = (dot(0, 0) + u * (dot(1, 0) - dot(0, 0)), dot(0, 1) + u * (dot(1, 1) - dot(0, 1)));
    // (a 2-D gradient noise of unit gradients reaches about 0.7: scaled to about 1)
    1.414 * (a + v * (b - a))
}

/// The next octave's place: twice as fine, turned by about 37 degrees
/// (cos 0.8, sin 0.6, a rotation in rational numbers) and moved, so that
/// the octaves' lattices do not line up.
fn finer(q: DVec2) -> DVec2 {
    DVec2::new(1.6 * q.x - 1.2 * q.y + 17.3, 1.2 * q.x + 1.6 * q.y - 9.1)
}

/// Fractional Brownian motion (<https://iquilezles.org/articles/fbm/>):
/// `octaves` of gradient noise, each twice as fine and half as strong;
/// about -1 to 1.
pub(crate) fn fbm(p: DVec2, octaves: u32, seed: u32) -> f64 {
    let (mut sum, mut strength, mut whole, mut q) = (0.0, 1.0, 0.0, p);
    for k in 0..octaves {
        sum += strength * gradient(q, seed.wrapping_add(k.wrapping_mul(0x9E37)));
        whole += strength;
        strength *= 0.5;
        q = finer(q);
    }
    sum / whole
}

/// Ridged noise, 0 to 1: sharp crests along the lines where gradient noise
/// is 0, each octave weighted by the one before so that the fine crests
/// stand on the large ones and the valleys between them are smooth
/// (Musgrave's ridged multifractal, in Ebert et al., *Texturing and
/// Modeling*, 2003).
pub(crate) fn ridged(p: DVec2, octaves: u32, seed: u32) -> f64 {
    let (mut sum, mut strength, mut whole, mut weight, mut q) = (0.0, 1.0, 0.0, 1.0, p);
    for k in 0..octaves {
        let crest = 1.0 - gradient(q, seed.wrapping_add(k.wrapping_mul(0x51ED))).abs().min(1.0);
        let crest = crest * crest * weight;
        weight = (crest * 1.8).clamp(0.0, 1.0);
        sum += strength * crest;
        whole += strength;
        strength *= 0.5;
        q = finer(q);
    }
    sum / whole
}

/// How far domain warping moves the place `q`: two more [`fbm`]s, one
/// for each way, about -1 to 1 each (<https://iquilezles.org/articles/warp/>).
/// A shape read at `q` plus a share of this bends: the terrain's ridges
/// and valleys, a pond's outline into bays and spits, the island's
/// underside into crags. Its two noises from places well apart, so that
/// the two ways do not move together.
pub(crate) fn warp(q: DVec2, octaves: u32, seed: u32) -> DVec2 {
    DVec2::new(fbm(q + DVec2::new(3.1, 7.7), octaves, seed ^ 0xA11C), fbm(q + DVec2::new(-5.3, 2.9), octaves, seed ^ 0xB22D))
}

/// How far to one side a line that meanders goes, at `s` along it, in
/// shares of its swing, about -1 to 1: two octaves of gradient noise along
/// the line, a bend about every `bend` of its length, so the bends come
/// unevenly, some tight and some long, as a river's do. A river and a
/// stream both wind by this; it is 0 nowhere in particular, and the line's
/// own ends are held by whoever reads it.
pub(crate) fn meander(s: f64, bend: f64, which: u32, seed: u32) -> f64 {
    // (along one row of the lattice, a third of the way across it so that its gradients' sideways halves count too)
    fbm(DVec2::new(s / bend, 0.37 + which as f64 * 7.3), 2, seed ^ 0x3EA7)
}
