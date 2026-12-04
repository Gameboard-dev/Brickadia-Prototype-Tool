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
//!   outline): the lowest eighth is lowland, sloping gently down to the
//!   lawn's level and rising into the hills, which is where Randomize's
//!   rivers and ponds sit; the highest stands at the terrain's height.
//!   Ranked, and not scaled by what the noise can reach, so every seed has
//!   the relief asked for.
//! - **No hollows.** Each hollow is half filled and drained by a valley cut
//!   through its rim (see [`breached`]), so that water on the terrain runs
//!   off at the edge from anywhere. A hollow in it would be a raised pond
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
//! The noises are the landscape's shared ones ([`super::noise`]), which the
//! pond outlines, the island's underside and the river's meander read too:
//! whole-number hashing and the four operations of arithmetic, so the same
//! terrain is the same on any machine.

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
///
/// Under the lawn a landscape starts at, gentler in proportion to its
/// size: the height as that lawn's times the breadth's share of its
/// breadth to the power 1.5, so the hills stand lower for the lawn's size
/// the smaller the lawn (about 6 on a lawn 80 by 60, a twelfth of its
/// breadth; 20 at 180 by 120). The power alone made a small lawn steeper
/// for its size, 12 at 80 by 60, a sixth of its breadth: its bank and its
/// ponds had no room, its river's water stood outside its outline (seed
/// 4) and its ponds at one level (seed 1); in plain proportion, 10, they
/// still did. Not none, which would leave a small lawn the flat ground of
/// before (terrain88's open question, answered 2026-11-24: "small lawns
/// get gentler terrain, proportionate, not none"); a lawn under about 20
/// across, whose terrain would stand under a cell, has none.
pub fn usual_height(breadth: f64) -> f64 {
    let base = super::SIZE_BASE;
    if breadth >= base { 0.32 * breadth.powf(0.85) } else { 0.32 * base.powf(0.85) * (breadth.max(1.0) / base).powf(1.5) }
}

impl Terrain {
    /// The terrain's own number at `q`, a place measured from its middle
    /// in breadths, before it is ranked: higher is higher ground.
    fn raw(&self, q: DVec2) -> f64 {
        let s = self.seed;
        // (moved by noise a third as large as the terrain's own features, so that a ridge bends and a valley winds)
        let w = q + noise::warp(q * 1.3, 3, s) * 0.32;
        // (about two of its largest features to a breadth: hills half the landscape across)
        let rolling = 0.5 + 0.5 * noise::fbm(w * 2.2, 5, s);
        let crests = noise::ridged(w * 1.8 + DVec2::new(11.0, 4.0), 5, s ^ 0xC33E);
        // (where the ridges are: over about two fifths of the landscape, in one or two ranges)
        let range = noise::smoothstep(-0.1, 0.45, noise::gradient(q * 1.1 + DVec2::new(2.3, -6.1), s ^ 0xD44F));
        rolling * (1.0 - 0.75 * range) + (0.15 + 0.85 * crests) * 0.75 * range
    }
}

/// The share of the landscape that is lowland: low ground, sloping gently
/// down to the lawn's level, where the rivers and ponds go. An eighth: the
/// rest is hills, the user's want ("It's mostly flat" was the fault).
const LOWLAND: f64 = 0.12;

/// How high the lowlands rise at their top, where the hills begin, as a
/// share of the terrain's height: a gentle slope down to the lawn's level at
/// their lowest, a cell in twenty or so on a landscape 1000 by 800. Level,
/// the lowlands were a dead-flat floor an eighth of the landscape wide,
/// which with the fills (see [`breached`]) and the ponds' level ground was
/// the flat the user did not want (review of terrain88's sketches,
/// 2026-11-24: "keep lowland as gentle slopes, not a dead-flat floor").
const LOWLAND_RISE: f64 = 0.06;

/// How a terrain's ranked number `t` (0 at the top of the lowlands, 1 at
/// its highest ground; `least`, negative, at its lowest) becomes a share of
/// its height: under 0 the lowlands, rising evenly from nothing at `least`
/// to [`LOWLAND_RISE`]; over it the hills, rising along a parabola over the
/// first [`ONSET`] so that the lowlands run into the hills with no crease,
/// and on along a curve a little steeper than a line, so that the valleys
/// are broad and the crests narrower.
fn ramp(t: f64, least: f64) -> f64 {
    if t <= 0.0 {
        return LOWLAND_RISE * (1.0 - t / least.min(-1e-9)).clamp(0.0, 1.0);
    }
    let eased = if t < ONSET { t * t / (2.0 * ONSET) } else { t - ONSET / 2.0 };
    LOWLAND_RISE + (1.0 - LOWLAND_RISE) * (eased / (1.0 - ONSET / 2.0)).powf(1.3)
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
        let raw = spread_out(&raw, n, (0.15 * breadth / step).round().max(1.0) as usize);
        // ranked over the places inside the outline: the top of the lowlands and the highest ground
        let mut ranked: Vec<f64> = raw.iter().zip(&inside).filter(|(_, inside)| **inside).map(|(v, _)| *v).collect();
        ranked.sort_by(f64::total_cmp);
        let rank = |share: f64| ranked.get(((ranked.len() as f64 - 1.0) * share) as usize).copied();
        let (least, low, top) = match (ranked.first(), rank(LOWLAND), rank(0.995)) {
            (Some(least), Some(low), Some(top)) if top > low => (*least, low, top),
            _ => (-1.0, 0.0, 1.0),
        };
        // (and nothing outside the outline, where the landscape's edge comes down to its floor: the flood's way out there is at the lawn's level, and a lowland near the edge is not filled to the height of the hills beyond it, which made it a flat as high as they)
        let mut high: Vec<f64> = raw.iter().zip(&inside).map(|(v, inside)| if *inside { terrain.height * ramp((v - low) / (top - low), (least - low) / (top - low)).min(1.15) } else { 0.0 }).collect();
        breached(&mut high, &inside, n);
        Basis { lo, step, n, high }
    }
}

/// The terrain's numbers `raw` on a grid `n` across with most of their
/// broadest swell taken out: each less [`EVEN`] of their mean over the
/// square `r` places to each side of it (a box blur, by a table of sums,
/// <https://en.wikipedia.org/wiki/Summed-area_table>). The noise's largest
/// octave is half a landscape across, and on some seeds it set the hills in
/// one half and a broad low plain over the rest, which the ranking then made
/// lowland (terrain95's pictures at 1000 by 800: the near third a plain,
/// the hills in the back half). Less the mean round it, every part of the
/// landscape has its high and its low ground, and the hills, as broad as
/// they were, stand all over it.
fn spread_out(raw: &[f64], n: [usize; 2], r: usize) -> Vec<f64> {
    let (w, h) = (n[0], n[1]);
    let mut sums = vec![0.0; (w + 1) * (h + 1)];
    for j in 0..h {
        for i in 0..w {
            sums[(j + 1) * (w + 1) + i + 1] = raw[j * w + i] + sums[j * (w + 1) + i + 1] + sums[(j + 1) * (w + 1) + i] - sums[j * (w + 1) + i];
        }
    }
    (0..w * h)
        .map(|c| {
            let (i, j) = (c % w, c / w);
            let (i0, i1, j0, j1) = (i.saturating_sub(r), (i + r + 1).min(w), j.saturating_sub(r), (j + r + 1).min(h));
            let sum = sums[j1 * (w + 1) + i1] - sums[j0 * (w + 1) + i1] - sums[j1 * (w + 1) + i0] + sums[j0 * (w + 1) + i0];
            raw[c] - EVEN * sum / ((i1 - i0) * (j1 - j0)) as f64
        })
        .collect()
}

/// How much of the mean round it [`spread_out`] takes from each place:
/// most, and not all, so that some parts are still hillier than others.
const EVEN: f64 = 0.95;

/// How much of a hollow's depth [`breached`] fills, the rest being cut
/// through its rim: half, so that neither the fill's level floor nor the
/// cut's trench is more than half as deep as the hollow was.
const FILL_SHARE: f64 = 0.5;

/// Take every hollow out of `high` (a grid `n` across), so that water on
/// it runs off at the outline from anywhere: each is filled part of the
/// way, by [`FILL_SHARE`] of how far it is under its rim, keeping its
/// shape, and the rest is breached, a channel cut down through the rim
/// from its lowest place along the way the flood found out of it.
///
/// Filling alone, raising every hollow to its rim (priority flood, Barnes,
/// Lehman and Mulla 2014, <https://arxiv.org/abs/1511.04463>), made each a
/// level floor, and the noise's hollows are many and some broad: a broad
/// low middle, filled, was a flat the size of a hill (terrain88's sketches,
/// 1000 by 800 seed 1). Breaching alone cuts as deep as the hollow, a slot
/// through the hills. Part filled and part breached is the hybrid of
/// Lindsay, "Efficient hybrid breaching-filling sink removal methods for
/// flow path enforcement in digital elevation models" (Hydrological
/// Processes 30, 2016, <https://doi.org/10.1002/hyp.10648>): a hollow
/// stays a hollow in shape, half as deep, and drains by a valley half as
/// deep as it was, eased into the ground beside it so that it is a valley
/// and not a crack.
///
/// The flood (from the places outside the outline, `inside` false, inwards,
/// lowest first) gives every place the level it would be filled to and the
/// place it was reached from, which is its way out. The hollows' places
/// are raised by their share; then from each place lower than every place
/// round it (a pit), its way out is cut down to just under it as far as it
/// is higher, so that the way falls all along it. A cut place's neighbours
/// come down half as far, never under it. Cutting lowers places and makes
/// no pit: each cut place is higher than the place it drains to, and a
/// neighbour brought down stays higher than the cut place beside it.
fn breached(high: &mut [f64], inside: &[bool], n: [usize; 2]) {
    use std::{cmp::Reverse, collections::BinaryHeap};
    const NEAR: [(i64, i64); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
    let key = |h: f64| (h * 4096.0).round() as i64;
    let near = |c: usize| {
        let (i, j) = ((c % n[0]) as i64, (c / n[0]) as i64);
        NEAR.iter().map(move |(di, dj)| (i + di, j + dj)).filter(|(a, b)| *a >= 0 && *b >= 0 && *a < n[0] as i64 && *b < n[1] as i64).map(|(a, b)| b as usize * n[0] + a as usize)
    };
    let (mut level, mut from) = (high.to_vec(), vec![usize::MAX; high.len()]);
    let mut done = vec![false; high.len()];
    let mut heap = BinaryHeap::new();
    for c in (0..high.len()).filter(|c| !inside[*c]) {
        done[c] = true;
        heap.push(Reverse((key(high[c]), key(high[c]), c)));
    }
    // (lowest level first, and of a hollow's places, all at its rim's level, the lowest ground first: so the flood goes into a hollow along
    // its floor, and the way out it gives the hollow's lowest place, the breach's course, keeps to the floor and leaves by the low point of
    // the rim. Ties left to the places' order, the flood went through a hollow row by row, and the breach ran along its side, a crack)
    while let Some(Reverse((_, _, c))) = heap.pop() {
        for m in near(c) {
            if !done[m] {
                (done[m], from[m]) = (true, c);
                level[m] = level[m].max(level[c]);
                heap.push(Reverse((key(level[m]), key(high[m]), m)));
            }
        }
    }
    for c in 0..high.len() {
        high[c] += FILL_SHARE * (level[c] - high[c]);
    }
    let pits: Vec<usize> = (0..high.len()).filter(|&c| inside[c] && near(c).all(|m| high[m] >= high[c])).collect();
    for pit in pits {
        let (mut below, mut c) = (high[pit], from[pit]);
        while c != usize::MAX && inside[c] && high[c] >= below - 0.001 {
            let cut = high[c] - (below - 0.001);
            high[c] = below - 0.001;
            for m in near(c) {
                if inside[m] && m != from[c] {
                    high[m] = (high[m] - 0.5 * cut).max(high[m].min(high[c] + 0.002));
                }
            }
            (below, c) = (high[c], from[c]);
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
    /// height, about an eighth of it is lowland, sloping gently and not
    /// level, none of it holds water, and none of it is a level floor.
    #[test]
    fn a_terrain_has_its_height_lowlands_and_no_hollow() {
        for seed in 1..=4u32 {
            let terrain = Terrain { at: DVec2::ZERO, breadth: 300.0, height: 40.0, seed };
            let far = |p: DVec2| 150.0 - p.x.abs().max(p.y.abs());
            let basis = Basis::new(&terrain, DVec2::splat(-150.0), DVec2::splat(150.0), &far, Threads::available());
            let n = basis.n;
            let is_inside = |c: usize| far(basis.lo + DVec2::new((c % n[0]) as f64, (c / n[0]) as f64) * basis.step) >= 0.0;
            let inside: Vec<f64> = (0..basis.high.len()).filter(|c| is_inside(*c)).map(|c| basis.high[c]).collect();
            // (lowland: under the height its top rises to, with a cell to spare)
            let low = inside.iter().filter(|h| **h < LOWLAND_RISE * 40.0 + 1.0).count() as f64 / inside.len() as f64;
            let level = inside.iter().filter(|h| **h < 0.5).count() as f64 / inside.len() as f64;
            let top = inside.iter().copied().fold(0.0, f64::max);
            assert!((0.08..0.3).contains(&low) && level < 0.04 && (36.0..48.0).contains(&top), "seed {seed}: {low:.2} lowland, {level:.2} of it at the lawn's level, highest {top:.1}");
            // (no place inside lower than all eight of its neighbours, and few with all eight within a fiftieth of a cell of it, a level floor)
            let mut flat = 0;
            for j in 1..n[1] - 1 {
                for i in 1..n[0] - 1 {
                    let h = basis.high[j * n[0] + i];
                    let round = [(-1i64, 0i64), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)].map(|(a, b)| basis.high[(j as i64 + b) as usize * n[0] + (i as i64 + a) as usize]);
                    let lowest = round.iter().copied().fold(f64::MAX, f64::min);
                    assert!(h >= lowest || !is_inside(j * n[0] + i), "seed {seed}: a hollow at {i}, {j}");
                    flat += (is_inside(j * n[0] + i) && round.iter().all(|r| (r - h).abs() < 0.02)) as usize;
                }
            }
            assert!((flat as f64) < 0.02 * inside.len() as f64, "seed {seed}: {flat} of {} places level", inside.len());
            // (and read between its places, it runs through them)
            let p = basis.lo + DVec2::new(40.0, 50.0) * basis.step;
            assert!((basis.at(p) - basis.high[50 * n[0] + 40]).abs() < 1e-9);
        }
    }

    /// Hills stand all over a large landscape, and not in one half of it
    /// with a plain over the rest (terrain95's pictures at 1000 by 800: the
    /// near third a broad, gently sloping plain, the hills in the back half).
    /// Of each ninth of the landscape (three by three), some share is hills,
    /// ground over a quarter of the terrain's height.
    #[test]
    fn hills_stand_all_over_a_large_landscape() {
        let (long, wide) = (1000.0, 800.0);
        let breadth = f64::sqrt(long * wide);
        let mut least: Vec<(u32, f64)> = Vec::new();
        for seed in 1..=8u32 {
            let terrain = Terrain { at: DVec2::ZERO, breadth, height: usual_height(breadth), seed };
            let far = |p: DVec2| (long / 2.0 - p.x.abs()).min(wide / 2.0 - p.y.abs());
            let basis = Basis::new(&terrain, DVec2::new(-long / 2.0, -wide / 2.0), DVec2::new(long / 2.0, wide / 2.0), &far, Threads::available());
            let mut ninths = [(0usize, 0usize); 9];
            for (c, h) in basis.high.iter().enumerate() {
                let p = basis.lo + DVec2::new((c % basis.n[0]) as f64, (c / basis.n[0]) as f64) * basis.step;
                if far(p) < 0.0 {
                    continue;
                }
                let k = ((3.0 * (p.x / long + 0.5)) as usize).min(2) + 3 * ((3.0 * (p.y / wide + 0.5)) as usize).min(2);
                ninths[k] = (ninths[k].0 + (*h > 0.25 * terrain.height) as usize, ninths[k].1 + 1);
            }
            let shares: Vec<f64> = ninths.iter().map(|(hills, all)| *hills as f64 / (*all).max(1) as f64).collect();
            eprintln!("seed {seed}: hills in each ninth {:?}", shares.iter().map(|s| format!("{s:.2}")).collect::<Vec<_>>());
            least.push((seed, shares.iter().copied().fold(1.0, f64::min)));
        }
        // (before the broad swell was taken out (spread_out), the least share was 0.02 to 0.16, 0.09 on the whole)
        let mean = least.iter().map(|(_, share)| share).sum::<f64>() / least.len() as f64;
        assert!(mean >= 0.18 && least.iter().all(|(_, share)| *share >= 0.08), "the least share of hills in a ninth, by seed: {least:?}");
    }
}
