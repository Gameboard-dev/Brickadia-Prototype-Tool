//! The terrain a landscape's touches are laid on: hills, ridges, valleys
//! and broad lowlands from a seed, scaled to the landscape (the user,
//! 2026-11-23: "Even on a very large landscape I am not seeing sloping
//! hills with perlin noise sampling (proper terrain generation) or other
//! techniques for the basis. It's mostly flat", and Randomize's hills were
//! "a tenth of what's desired").
//!
//! Until then Randomize's ground was its touches alone, a few hills each a
//! raised cosine on level ground, and `land` said why noise was not taken:
//! it "would need a grid of heights kept in the form". It does not: the
//! terrain is one touch of the brush that says where the landscape's
//! middle was, how broad and how high its terrain is and its seed
//! ([`crate::spec::TERRAIN`]), and the heights are worked out from those
//! whenever the ground is made. So it moves with the lawn, grows with Area
//! Size (which scales a touch's reach, its breadth) and is taken back by an
//! undo, as any touch is; and every touch after it works on it as on any
//! ground, which is how Randomize lays its rivers and ponds into it.
//!
//! The heights, at a place `q` measured from the middle in breadths:
//!
//! - **Fractal noise.** Gradient noise (Perlin's, with sixteen directions
//!   from a hash of the lattice point,
//!   <https://mrl.cs.nyu.edu/~perlin/paper445.pdf>) in five octaves, each
//!   twice as fine and half as strong, turned a little each octave so that
//!   no two octaves share a lattice (fractional Brownian motion,
//!   <https://iquilezles.org/articles/fbm/>). The largest features are
//!   about half a breadth across, so a landscape 1000 by 800 has hills some
//!   400 cells across and one 216 by 144 hills some 80.
//! - **Domain warping.** The place is moved by two more such noises before
//!   the terrain is read there (<https://iquilezles.org/articles/warp/>),
//!   so ridges bend and valleys wind, and nothing lines up with the lattice.
//! - **Ridges.** Ridged noise, one less the size of gradient noise, squared
//!   and each octave weighted by the one before (Musgrave's ridged
//!   multifractal, in Ebert et al., *Texturing and Modeling*, 2003), makes
//!   sharp crests and the valleys between them; a slow noise mixes it in
//!   over part of the landscape and leaves the rest rolling.
//! - **Lowlands.** The heights are ranked over the landscape (inside its
//!   outline): the lowest eighth is level ground at the lawn's level, rising
//!   gently into the hills, which is where Randomize's rivers and ponds sit;
//!   the highest stands at the terrain's height. Ranked, and not scaled by
//!   what the noise can reach, so every seed has the relief asked for.
//! - **No hollows.** The terrain is filled from the outline inwards
//!   (priority flood, as `Waters` floods: Barnes, Lehman and Mulla 2014,
//!   <https://arxiv.org/abs/1511.04463>), so that water on it runs off at
//!   the edge from anywhere. A hollow in it would be a raised pond
//!   (`Waters`), and noise has hundreds: a landscape of puddles and streams
//!   that nobody laid. The ponds are the touches Randomize digs.
//!
//! It is worked out on a grid, a cell apart on a landscape up to about 200
//! across and further apart on a larger one (a fifth of a percent of its
//! breadth), and read between the grid's places by Catmull-Rom splines, so
//! its slopes run smoothly with no crease. The noise at every cell of a
//! landscape 1000 by 800 was 20 noises a cell, 0.3 s of processor time for
//! every ground made, and Randomize makes a ground for each try; on the
//! grid it is 60,000 places, and each ground reads the grid. The grids of
//! the last few terrains are kept ([`basis`]).
//!
//! Everything is whole-number hashing and the four operations of
//! arithmetic, so the same terrain is the same on any machine: no sine or
//! cosine, which the platform's library may round differently.

use super::*;
use std::sync::Mutex;

/// A landscape's terrain, from its touch ([`crate::spec::TERRAIN`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Terrain {
    /// the middle of the landscape it was laid for, from the lawn's foot
    pub at: DVec2,
    /// How broad it is, in cells: the size of the landscape it was laid
    /// for, the square root of the area of its dots' box. Its largest
    /// features are about half of this across.
    pub breadth: f64,
    /// how high its highest ground stands over the lawn's level, in cells
    pub height: f64,
    pub seed: u32,
}

/// How high Randomize's terrain is on a landscape `breadth` across, at a
/// Terrain height of 100%: its highest ground, in cells.
///
/// Slower than the breadth, so a small landscape's relief is gentler:
/// 26 on the lawn a landscape starts at (216 by 144, breadth 176), whose
/// middle is 72 cells from its long sides, so that the bank at its edge
/// (one in two by default, see [`USUAL_SLOPE`]) leaves the hills most of
/// their height; 57 at 500 by 400; 103 at 1000 by 800, where the hills are
/// some 400 across, so that their flanks rise one in four to one in two
/// and the ridges' crests are steeper. Proportionate to the breadth, the
/// small lawn's hills were as high as the bank let them be anywhere, and a
/// dome; held to one height, the large landscape's were the bumps on flat
/// ground the user did not want.
pub fn usual_height(breadth: f64) -> f64 {
    0.32 * breadth.max(1.0).powf(0.85)
}

/// Sixteen directions, evenly round, for the gradients at the lattice's
/// points: written out, so that no machine works out a cosine of its own.
const WAYS: [(f64, f64); 16] = [
    (1.0, 0.0), (0.923_879_532_511_286_7, 0.382_683_432_365_089_8), (0.707_106_781_186_547_6, 0.707_106_781_186_547_6), (0.382_683_432_365_089_8, 0.923_879_532_511_286_7),
    (0.0, 1.0), (-0.382_683_432_365_089_8, 0.923_879_532_511_286_7), (-0.707_106_781_186_547_6, 0.707_106_781_186_547_6), (-0.923_879_532_511_286_7, 0.382_683_432_365_089_8),
    (-1.0, 0.0), (-0.923_879_532_511_286_7, -0.382_683_432_365_089_8), (-0.707_106_781_186_547_6, -0.707_106_781_186_547_6), (-0.382_683_432_365_089_8, -0.923_879_532_511_286_7),
    (0.0, -1.0), (0.382_683_432_365_089_8, -0.923_879_532_511_286_7), (0.707_106_781_186_547_6, -0.707_106_781_186_547_6), (0.923_879_532_511_286_7, -0.382_683_432_365_089_8),
];

/// A hash of a lattice point and a seed (a few rounds of multiply and
/// shift, as `tree::hash`), whole.
fn lattice(i: i32, j: i32, seed: u32) -> u32 {
    let mut h = (i as u32).wrapping_mul(0x8DA6_B343) ^ (j as u32).wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h = (h ^ (h >> 16)).wrapping_mul(0x7FEB_352D);
    h = (h ^ (h >> 15)).wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

/// Gradient noise at `p`, about -1 to 1: Perlin's, eased by his quintic.
fn gradient(p: DVec2, seed: u32) -> f64 {
    let (fi, fj) = (p.x.floor(), p.y.floor());
    let (fx, fy) = (p.x - fi, p.y - fj);
    let (i, j) = (fi as i32, fj as i32);
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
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

/// Fractional Brownian motion: `octaves` of gradient noise, each twice as
/// fine and half as strong; about -1 to 1.
fn fbm(p: DVec2, octaves: u32, seed: u32) -> f64 {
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
/// stand on the large ones and the valleys between them are smooth.
fn ridged(p: DVec2, octaves: u32, seed: u32) -> f64 {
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

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Terrain {
    /// The terrain's own number at `q`, a place measured from its middle
    /// in breadths, before it is ranked: higher is higher ground.
    fn raw(&self, q: DVec2) -> f64 {
        let s = self.seed;
        // (moved by noise a third as large as the terrain's own features, so that a ridge bends and a valley winds)
        let warp = DVec2::new(fbm(q * 1.3 + DVec2::new(3.1, 7.7), 3, s ^ 0xA11C), fbm(q * 1.3 + DVec2::new(-5.3, 2.9), 3, s ^ 0xB22D));
        let w = q + warp * 0.32;
        // (about two of its largest features to a breadth: hills half the landscape across)
        let rolling = 0.5 + 0.5 * fbm(w * 2.2, 5, s);
        let crests = ridged(w * 1.8 + DVec2::new(11.0, 4.0), 5, s ^ 0xC33E);
        // (where the ridges are: over about two fifths of the landscape, in one or two ranges)
        let range = smoothstep(-0.1, 0.45, gradient(q * 1.1 + DVec2::new(2.3, -6.1), s ^ 0xD44F));
        rolling * (1.0 - 0.75 * range) + (0.15 + 0.85 * crests) * 0.75 * range
    }
}

/// The share of the landscape that is lowland: ground at the lawn's level,
/// level or nearly so, where the rivers and ponds go. A fifth: the rest is
/// hills, the user's want ("It's mostly flat" was the fault).
const LOWLAND: f64 = 0.12;

/// How a terrain's ranked number `t` (0 at the top of the lowlands, 1 at
/// its highest ground) becomes a share of its height: nothing under 0,
/// rising from it along a parabola over the first [`ONSET`] so that the
/// lowlands run into the hills with no crease, and on along a curve a
/// little steeper than a line, so that the valleys are broad and the crests
/// narrower.
fn ramp(t: f64) -> f64 {
    let eased = if t <= 0.0 { 0.0 } else if t < ONSET { t * t / (2.0 * ONSET) } else { t - ONSET / 2.0 };
    (eased / (1.0 - ONSET / 2.0)).powf(1.3)
}
const ONSET: f64 = 0.15;

/// A terrain worked out on a grid, filled so that it holds no water, to be
/// read anywhere ([`Basis::at`]).
pub(crate) struct Basis {
    /// the grid's first place, from the lawn's foot, and how far apart its places are
    lo: DVec2,
    step: f64,
    n: [usize; 2],
    high: Vec<f64>,
}

impl Basis {
    /// The terrain's height at `p`, from the lawn's foot: Catmull-Rom
    /// splines through the grid's places, the four nearest each way, so
    /// that it runs through them with its slope changing smoothly
    /// (<https://en.wikipedia.org/wiki/Cubic_Hermite_spline#Catmull%E2%80%93Rom_spline>).
    /// Off the grid, the height at its edge.
    pub(crate) fn at(&self, p: DVec2) -> f64 {
        let g = (p - self.lo) / self.step;
        let (fi, fj) = (g.x.floor(), g.y.floor());
        let (tx, ty) = ((g.x - fi).clamp(0.0, 1.0), (g.y - fj).clamp(0.0, 1.0));
        let (i, j) = (fi as i64, fj as i64);
        let at = |a: i64, b: i64| self.high[(b.clamp(0, self.n[1] as i64 - 1) as usize) * self.n[0] + a.clamp(0, self.n[0] as i64 - 1) as usize];
        let spline = |p0: f64, p1: f64, p2: f64, p3: f64, t: f64| p1 + 0.5 * t * (p2 - p0 + t * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + t * (3.0 * (p1 - p2) + p3 - p0)));
        let row = |b: i64| spline(at(i - 1, b), at(i, b), at(i + 1, b), at(i + 2, b), tx);
        // (never under the lawn's level, as no place of the grid is: the spline overshoots a little where the terrain stops at the outline, and the ground dug under its level there grew the landscape outward, see `deepest`)
        spline(row(j - 1), row(j), row(j + 1), row(j + 2), ty).max(0.0)
    }

    /// Worked out for `terrain` on a lawn whose dots' box is `lo` to `hi`
    /// (from its foot), `far` saying how far a place is inside its outline
    /// (negative outside).
    fn new(terrain: &Terrain, lo: DVec2, hi: DVec2, far: &(dyn Fn(DVec2) -> f64 + Sync), threads: Threads) -> Basis {
        let breadth = terrain.breadth.max(8.0);
        let step = (breadth / 200.0).max(1.0);
        // (past the dots as far as the landscape's bank may reach, and the grid's own reach for the splines)
        let pad = 0.15 * breadth + 4.0 * step + 16.0;
        let (lo, hi) = (lo - DVec2::splat(pad), hi + DVec2::splat(pad));
        let n = [((hi.x - lo.x) / step).ceil() as usize + 1, ((hi.y - lo.y) / step).ceil() as usize + 1];
        let place = |c: usize| lo + DVec2::new((c % n[0]) as f64, (c / n[0]) as f64) * step;
        let rows: Vec<Vec<(f64, bool)>> = threads.map(n[1], 8, |j| (0..n[0]).map(|i| { let p = place(j * n[0] + i); (terrain.raw((p - terrain.at) / breadth), far(p) >= 0.0) }).collect());
        let (raw, inside): (Vec<f64>, Vec<bool>) = rows.into_iter().flatten().unzip();
        // ranked over the places inside the outline: the top of the lowlands and the highest ground
        let mut ranked: Vec<f64> = raw.iter().zip(&inside).filter(|(_, inside)| **inside).map(|(v, _)| *v).collect();
        ranked.sort_by(f64::total_cmp);
        let rank = |share: f64| ranked.get(((ranked.len() as f64 - 1.0) * share) as usize).copied();
        let (low, top) = match (rank(LOWLAND), rank(0.995)) {
            (Some(low), Some(top)) if top > low => (low, top),
            _ => (0.0, 1.0),
        };
        // (and nothing outside the outline, where the landscape's edge comes down to its floor: the flood's way out there is at the lawn's level, and a lowland near the edge is not filled to the height of the hills beyond it, which made it a flat as high as they)
        let mut high: Vec<f64> = raw.iter().zip(&inside).map(|(v, inside)| if *inside { terrain.height * ramp((v - low) / (top - low)) } else { 0.0 }).collect();
        filled(&mut high, &inside, n);
        Basis { lo, step, n, high }
    }
}

/// Raise every hollow of `high` (a grid `n` across) to its rim: priority
/// flood from the places outside the outline (`inside` false) inwards, each
/// place no lower than the place it was reached from, and a thousandth of a
/// cell higher still, so that water on a filled hollow runs out of it by
/// the way it was filled (Barnes, Lehman and Mulla's +epsilon variant).
fn filled(high: &mut [f64], inside: &[bool], n: [usize; 2]) {
    use std::{cmp::Reverse, collections::BinaryHeap};
    let key = |h: f64| (h * 4096.0).round() as i64;
    let mut done = vec![false; high.len()];
    let mut heap = BinaryHeap::new();
    for c in (0..high.len()).filter(|c| !inside[*c]) {
        done[c] = true;
        heap.push(Reverse((key(high[c]), c)));
    }
    while let Some(Reverse((_, c))) = heap.pop() {
        let (i, j) = ((c % n[0]) as i64, (c / n[0]) as i64);
        for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let (a, b) = (i + di, j + dj);
            if a < 0 || b < 0 || a >= n[0] as i64 || b >= n[1] as i64 {
                continue;
            }
            let m = b as usize * n[0] + a as usize;
            if !done[m] {
                done[m] = true;
                high[m] = high[m].max(high[c] + 0.001);
                heap.push(Reverse((key(high[m]), m)));
            }
        }
    }
}

/// The grids of the last few terrains, with what each was worked out for.
/// Randomize makes a ground for each of its tries, the editor one for each
/// touch of the brush, and the flatten tool reads the ground's height: one
/// grid serves them all.
static KEPT: Mutex<Vec<(Vec<u64>, Arc<Basis>)>> = Mutex::new(Vec::new());

/// How many grids [`KEPT`] holds: a lawn being edited, the one Randomize is
/// composing, and a few more for tests run side by side.
const KEEPS: usize = 6;

/// The grid of `terrain` on a lawn whose dots' box is `lo` to `hi`, its
/// outline `far` (see [`Basis::new`]); `outline` is every number the
/// outline is made from, which with the terrain's says which grid it is.
pub(crate) fn basis(terrain: &Terrain, lo: DVec2, hi: DVec2, outline: &[u64], far: &(dyn Fn(DVec2) -> f64 + Sync), threads: Threads) -> Arc<Basis> {
    let mut key = vec![terrain.at.x.to_bits(), terrain.at.y.to_bits(), terrain.breadth.to_bits(), terrain.height.to_bits(), terrain.seed as u64, lo.x.to_bits(), lo.y.to_bits(), hi.x.to_bits(), hi.y.to_bits()];
    key.extend_from_slice(outline);
    if let Some((_, kept)) = KEPT.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key) {
        return kept.clone();
    }
    let made = Arc::new(Basis::new(terrain, lo, hi, far, threads));
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    kept.retain(|(k, _)| *k != key);
    kept.insert(0, (key, made.clone()));
    kept.truncate(KEEPS);
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The terrain is a pure function of its numbers, of the order each
    /// ranks in and not of the noise's own reach: every seed reaches its
    /// height, a fifth of it is lowland, and none of it holds water.
    #[test]
    fn a_terrain_has_its_height_lowlands_and_no_hollow() {
        for seed in 1..=4u32 {
            let terrain = Terrain { at: DVec2::ZERO, breadth: 300.0, height: 40.0, seed };
            let far = |p: DVec2| 150.0 - p.x.abs().max(p.y.abs());
            let basis = Basis::new(&terrain, DVec2::splat(-150.0), DVec2::splat(150.0), &far, Threads::available());
            let inside: Vec<f64> = (0..basis.high.len()).filter(|c| far(basis.lo + DVec2::new((c % basis.n[0]) as f64, (c / basis.n[0]) as f64) * basis.step) >= 0.0).map(|c| basis.high[c]).collect();
            let low = inside.iter().filter(|h| **h < 0.5).count() as f64 / inside.len() as f64;
            let top = inside.iter().copied().fold(0.0, f64::max);
            assert!((0.1..0.3).contains(&low) && (36.0..48.0).contains(&top), "seed {seed}: {low:.2} lowland, highest {top:.1}");
            // (no place inside lower than all eight of its neighbours)
            let n = basis.n;
            for j in 1..n[1] - 1 {
                for i in 1..n[0] - 1 {
                    let h = basis.high[j * n[0] + i];
                    let lowest = [(-1i64, 0i64), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)].iter().map(|(a, b)| basis.high[(j as i64 + b) as usize * n[0] + (i as i64 + a) as usize]).fold(f64::MAX, f64::min);
                    assert!(h >= lowest || far(basis.lo + DVec2::new(i as f64, j as f64) * basis.step) < 0.0, "seed {seed}: a hollow at {i}, {j}");
                }
            }
            // (and read between its places, it runs through them)
            let p = basis.lo + DVec2::new(40.0, 50.0) * basis.step;
            assert!((basis.at(p) - basis.high[50 * n[0] + 40]).abs() < 1e-9);
        }
    }
}
