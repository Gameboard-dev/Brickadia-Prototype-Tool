//! How smooth a stained window's lead is as built: each slice of its depth
//! seen as a flat outline, and the corners of that outline counted where
//! the drawing it was laid from runs smoothly (the user, 2026-11-24: "I
//! can't get the tracing of the cathedral window (ramps and cubes) to be
//! smooth. It keeps having ramps sticking out jagged or staircase cube
//! tracing").
//!
//! Every brick a window's lead is laid with (a cube, a ramp, a ramp
//! stretched over a few cells) has its corners on the lattice of cells, so
//! the outline of a slice turns only at lattice points. Looked at on a
//! small circle about each lattice point, the outline is either not there,
//! passes straight through, or turns by some angle. Where the drawing's own
//! edge runs smoothly nearby (its direction changing little within a cell),
//! a turn of more than 60 degrees is a jag: a step of cubes (about 90) where
//! the edge slants enough for a ramp, or a spike (more than 120: the tip of
//! a lone wedge sticking out, or a notch). A smooth curve laid in ramps
//! turns by 45 degrees at most at a lattice point (from a ramp of one in
//! one to the level, or from one in two to two in one, 37). Two pieces
//! that touch only at a point (four crossings of the circle) are a pinch,
//! a band broken into teeth.

use crate::shapes::{inside_shape, shape_info, ShapeInfo};
use crate::spec::Built;

/// The bricks of a build, looked up by cell: which brick holds each cell
/// of their box, so that whether a point is inside one is asked of that
/// brick alone.
pub struct Bricks {
    pub low: [i32; 3],
    pub n: [usize; 3],
    /// each cell's brick, by its number in `bricks` plus one; 0 for none
    cell: Vec<u32>,
    bricks: Vec<(Option<ShapeInfo>, [i32; 3], [i32; 3], u8)>,
}

impl Bricks {
    pub fn of(built: &Built) -> Bricks {
        let mut low = [i32::MAX; 3];
        let mut high = [i32::MIN; 3];
        for b in &built.bricks {
            for k in 0..3 {
                low[k] = low[k].min(b.min[k]);
                high[k] = high[k].max(b.min[k] + b.ext[k]);
            }
        }
        if built.bricks.is_empty() {
            return Bricks { low: [0; 3], n: [0; 3], cell: Vec::new(), bricks: Vec::new() };
        }
        let n = [0, 1, 2].map(|k| (high[k] - low[k]) as usize);
        let mut cell = vec![0u32; n[0] * n[1] * n[2]];
        let mut bricks = Vec::with_capacity(built.bricks.len());
        for (i, b) in built.bricks.iter().enumerate() {
            // (a brick of a special piece is taken as its whole box, as `front::Front` takes it)
            let info = if b.special.is_none() { shape_info(b.mask) } else { None };
            bricks.push((info, b.min, b.ext, built.shades.get(i).copied().unwrap_or(0)));
            for z in 0..b.ext[2] {
                for y in 0..b.ext[1] {
                    for x in 0..b.ext[0] {
                        let at = [b.min[0] + x - low[0], b.min[1] + y - low[1], b.min[2] + z - low[2]].map(|v| v as usize);
                        cell[at[0] + n[0] * (at[1] + n[1] * at[2])] = i as u32 + 1;
                    }
                }
            }
        }
        Bricks { low, n, cell, bricks }
    }

    /// The shade of the brick the point `p` (in cells) is inside, if any.
    pub fn at(&self, p: [f64; 3]) -> Option<u8> {
        let c = [0, 1, 2].map(|k| p[k].floor() as i64 - self.low[k] as i64);
        if (0..3).any(|k| c[k] < 0 || c[k] >= self.n[k] as i64) {
            return None;
        }
        let i = self.cell[c[0] as usize + self.n[0] * (c[1] as usize + self.n[1] * c[2] as usize)];
        let (info, min, ext, shade) = *self.bricks.get(i.checked_sub(1)? as usize)?;
        let t = [0, 1, 2].map(|k| (p[k] - min[k] as f64) / ext[k] as f64);
        match info {
            None => Some(shade),
            Some(info) => inside_shape(info, t[0], t[1], t[2]).then_some(shade),
        }
    }

    /// How many bricks crossing the slice `layer` along `axis` are not the
    /// same all along it (neither a cube nor a ramp whose prism runs along
    /// the axis): a slice of a flat outline pushed through its depth should
    /// have none, and such a brick's outline in the slice is not on the
    /// lattice.
    pub fn skewed(&self, axis: usize, layer: i32) -> usize {
        self.bricks.iter().filter(|(info, min, ext, _)| (min[axis]..min[axis] + ext[axis]).contains(&layer) && info.is_some_and(|s| s.mask != 0xff && !(s.kind == crate::shapes::Kind::Ramp && s.axis as usize == axis))).count()
    }
}

/// What [`jags`] counts on one slice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Jags {
    /// lattice points the outline passes where the drawing's edge runs
    /// smoothly: how much smooth edge was looked at, about a point a cell
    pub edge: usize,
    /// turns of 60 to 120 degrees where the drawing's edge slants enough
    /// for a ramp (more than 8 degrees off the grid): steps of cubes
    pub steps: usize,
    /// turns of more than 120 degrees: lone wedges' tips and notches
    pub spikes: usize,
    /// pieces touching at a point alone
    pub pinches: usize,
}

impl Jags {
    pub fn add(self, o: Jags) -> Jags {
        Jags { edge: self.edge + o.edge, steps: self.steps + o.steps, spikes: self.spikes + o.spikes, pinches: self.pinches + o.pinches }
    }

    /// Steps, spikes and pinches together.
    pub fn jags(&self) -> usize {
        self.steps + self.spikes + self.pinches
    }
}

/// One defect [`jags`] found: where (the lattice point, in cells across
/// and up) and what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jag {
    Step([i32; 2]),
    Spike([i32; 2]),
    Pinch([i32; 2]),
}

/// The jags of the slice `layer` (along `axis`) of `bricks`, against the
/// drawing `ideal` (negative inside, as a distance in cells, in the
/// slice's plane, across and up; `None` where it says nothing), at each
/// lattice point `keep` holds for. Each found is also given to `found`.
pub fn jags(bricks: &Bricks, axis: usize, layer: i32, ideal: &dyn Fn(f64, f64) -> Option<f64>, keep: &dyn Fn(i32, i32) -> bool, found: &mut dyn FnMut(Jag)) -> Jags {
    let (u, v) = crate::spec::plane_axes(axis);
    let filled = |x: f64, y: f64| {
        let mut p = [0.0; 3];
        (p[u], p[v], p[axis]) = (x, y, layer as f64 + 0.5);
        bricks.at(p).is_some()
    };
    // (a circle smaller than any brick's edge is near a lattice point it does not end at: a ramp of one in six
    // passes 0.16 of a cell from the nearest)
    const RING: usize = 64;
    const R: f64 = 0.08;
    let ring: Vec<(f64, f64)> = (0..RING).map(|k| (std::f64::consts::TAU * (k as f64 + 0.5) / RING as f64).sin_cos()).map(|(s, c)| (R * c, R * s)).collect();
    let mut out = Jags::default();
    for y in bricks.low[v] + 1..bricks.low[v] + bricks.n[v] as i32 {
        for x in bricks.low[u] + 1..bricks.low[u] + bricks.n[u] as i32 {
            if !keep(x, y) {
                continue;
            }
            let (px, py) = (x as f64, y as f64);
            let around: Vec<bool> = ring.iter().map(|(dx, dy)| filled(px + dx, py + dy)).collect();
            let crossings = (0..RING).filter(|&k| around[k] != around[(k + 1) % RING]).count();
            if crossings == 0 {
                continue;
            }
            let Some(slant) = smooth(ideal, px, py) else { continue };
            if crossings > 2 {
                out.pinches += 1;
                found(Jag::Pinch([x, y]));
                continue;
            }
            out.edge += 1;
            let inside = around.iter().filter(|f| **f).count() as f64 * 360.0 / RING as f64;
            let turn = (180.0 - inside).abs();
            if turn > 120.0 {
                out.spikes += 1;
                found(Jag::Spike([x, y]));
            } else if turn > 60.0 && slant > 8.0 {
                out.steps += 1;
                found(Jag::Step([x, y]));
            }
        }
    }
    out
}

/// Whether the drawing `ideal`'s edge runs smoothly within a cell of
/// `(x, y)`: it has an edge there (places less than 0.3 from it), and its
/// direction varies by less than 30 degrees over them (as lines: the two
/// sides of a band face opposite ways). `Some` of how far the edge slants
/// off the grid, in degrees (0 to 45), where it does.
fn smooth(ideal: &dyn Fn(f64, f64) -> Option<f64>, x: f64, y: f64) -> Option<f64> {
    const E: f64 = 0.02;
    let mut dirs = Vec::new();
    for j in -8..=8 {
        for i in -8..=8 {
            let (dx, dy) = (i as f64 / 8.0, j as f64 / 8.0);
            if dx.hypot(dy) > 1.0 {
                continue;
            }
            let (px, py) = (x + dx, y + dy);
            let Some(f) = ideal(px, py) else { return None };
            if f.abs() >= 0.3 {
                continue;
            }
            let g = (|| Some((ideal(px + E, py)? - ideal(px - E, py)?, ideal(px, py + E)? - ideal(px, py - E)?)))();
            let Some((gx, gy)) = g.filter(|(gx, gy)| gx.hypot(*gy) > 1e-6) else { continue };
            // (doubled, so that a direction and its opposite are one)
            dirs.push(2.0 * gy.atan2(gx));
        }
    }
    if dirs.len() < 3 {
        return None;
    }
    let (s, c) = dirs.iter().fold((0.0, 0.0), |(s, c), a| (s + a.sin(), c + a.cos()));
    let mean = s.atan2(c);
    let spread = dirs.iter().map(|a| { let d = (a - mean).rem_euclid(std::f64::consts::TAU); d.min(std::f64::consts::TAU - d) / 2.0 }).fold(0.0, f64::max);
    if spread.to_degrees() >= 30.0 {
        return None;
    }
    // (the mean direction, halved back, and its distance from the nearest axis)
    let angle = (mean / 2.0).to_degrees().rem_euclid(90.0);
    Some(angle.min(90.0 - angle))
}

/// How much of a round window is its own mirror image and its own image
/// turned a quarter, as built: of the places within `within` cells of its
/// middle `centre` (across and up), in the slice `layer` along `axis`,
/// the shares (0 to 1) that are laid alike (both lead, both the same
/// glass, or both empty) at the place and at its mirror image across the
/// upright through the middle, and at the place a quarter turn round:
/// sampled `per` to a cell each way. `colour` compares glass by colour;
/// without it, by whether a place holds lead.
pub fn symmetry(bricks: &Bricks, axis: usize, layer: i32, centre: [f64; 2], within: f64, per: usize, colour: bool) -> (f64, f64) {
    let (u, v) = crate::spec::plane_axes(axis);
    let at = |x: f64, y: f64| {
        let mut p = [0.0; 3];
        (p[u], p[v], p[axis]) = (x, y, layer as f64 + 0.5);
        let s = bricks.at(p);
        if colour { s } else { s.map(|s| (s == super::FRAME) as u8) }
    };
    let (mut seen, mut mirrored, mut turned) = (0usize, 0usize, 0usize);
    // (the samples at the same places in every cell, so that a sample's mirror image and turned image, about a
    // middle on the lattice or in a cell's middle, are samples too)
    let r = (within.ceil() as i64 + 2) * per as i64;
    let (x0, y0) = ((centre[0] * per as f64).floor() as i64, (centre[1] * per as f64).floor() as i64);
    for j in y0 - r..y0 + r {
        for i in x0 - r..x0 + r {
            let (dx, dy) = ((i as f64 + 0.5) / per as f64 - centre[0], (j as f64 + 0.5) / per as f64 - centre[1]);
            if dx.hypot(dy) > within {
                continue;
            }
            let here = at(centre[0] + dx, centre[1] + dy);
            seen += 1;
            mirrored += (here == at(centre[0] - dx, centre[1] + dy)) as usize;
            turned += (here == at(centre[0] - dy, centre[1] + dx)) as usize;
        }
    }
    (mirrored as f64 / seen.max(1) as f64, turned as f64 / seen.max(1) as f64)
}
