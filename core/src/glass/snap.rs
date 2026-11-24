//! A flat outline laid smooth on the lattice of cells: the lead's own layer
//! (see `forms::windowed`) as bands of even width whose edges follow their
//! curves in cubes, wedges and stretched ramps, with no lone wedge or step
//! of cubes (the user, 2026-11-24: "I can't get the tracing of the
//! cathedral window (ramps and cubes) to be smooth. It keeps having ramps
//! sticking out jagged or staircase cube tracing").
//!
//! Why the layer was jagged. Each cell was fitted alone, the best of
//! `fit_volume`'s shapes for its own 64 samples, and runs were then
//! stretched into ramps where that fitted better (`stretch_ramps`). A line
//! of lead is a cell wide along the axis nearer its normal, so wherever its
//! edges do not pass through the lattice's points (most places, on a
//! curve), a cell it crosses is cut by both edges: no brick is that, and the
//! cell came out a cube or nothing, a staircase of cubes and gaps; and a
//! ramp stretched to fit the samples best ran on straight past a bend, its
//! end standing out of the curve.
//!
//! How it is laid now. Every brick's corners are on the lattice, so the
//! layer's edges are moved onto it first, the way a line is drawn on a
//! grid of pixels:
//!
//! 1. Each side of each cell is in the layer or not by its middle. An edge
//!    then crosses a row of sides between the last side in and the first
//!    out, at a lattice point: the point nearest where the drawing's edge
//!    crosses that line. A cell is a cube where three or four of its sides
//!    are in, or two opposite ones (a band through it); a wedge where two
//!    sides meeting at a corner are (an edge cutting that corner off); and
//!    empty otherwise. A band a cell wide along the axis is then a cell
//!    wide everywhere: a 45 degree line is two wedges a step, and a level
//!    one a row of cubes.
//! 2. An edge nearer level than 45 degrees crosses a row of cells from one
//!    of the row's lines (at a lattice point) to the other (at another),
//!    and between them step 1 lays it level, a wedge, and level again. Laid
//!    instead as one ramp stretched from point to point, the edge is the
//!    straight line between the two lattice points nearest its crossings:
//!    within half a cell of them along the row, and nearer between. The
//!    same down a column for an edge nearer upright. A cell two such ramps
//!    would both take keeps step 1's shape.
//!
//! The two edges of a band are moved alike (their crossings are a band's
//! width apart and round the same way), so a band keeps its width; and the
//! rules are the same turned or mirrored any way, so a window that is its
//! own mirror image is laid as one.

use super::Choice;

/// A cell's shape across the plane: which of its four corners (bit
/// `u | v << 1`) it holds; a cube holds all four, a wedge three.
pub(super) const WHOLE: u8 = 0xf;

/// A ramp stretched along a row or a column of cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ramp {
    /// its low cell, across and up
    pub(super) low: [usize; 2],
    /// its cells along the plane's two axes (one of them 1)
    pub(super) ext: [usize; 2],
    /// the corners of its box it holds, as a cell's (see [`WHOLE`])
    pub(super) corners: u8,
}

/// A flat outline laid smooth (see the module's notes): each cell's shape,
/// as the corners it holds (0 for a cell in a ramp), and the ramps.
pub(super) struct Snapped {
    pub(super) nu: usize,
    pub(super) shape: Vec<u8>,
    /// the ramp each cell is in, by its number in `ramps`
    pub(super) ramp: Vec<Option<u32>>,
    pub(super) ramps: Vec<Ramp>,
}

impl Snapped {
    /// The region `inside` (negative inside) laid smooth over `nu` by `nv`
    /// cells, its places in cells from their low corner; ramps only where
    /// `may` holds for each of their cells.
    pub(super) fn of(nu: usize, nv: usize, inside: impl Fn(f64, f64) -> f64, may: impl Fn(usize) -> bool) -> Snapped {
        // (each side of each cell by its middle: along u on the line v = j, and along v on the line u = i; a middle
        // on the edge is in, so that a band a cell wide whose edges run through cells' middles, as a line of lead
        // along the mirror line between two cells does, is laid two wide, alike either side, and not left out)
        let along_u: Vec<bool> = (0..=nv).flat_map(|j| (0..nu).map(move |k| (k, j))).map(|(k, j)| inside(k as f64 + 0.5, j as f64) <= 0.0).collect();
        let along_v: Vec<bool> = (0..=nu).flat_map(|i| (0..nv).map(move |k| (i, k))).map(|(i, k)| inside(i as f64, k as f64 + 0.5) <= 0.0).collect();
        let side = Sides { nu, nv, along_u: &along_u, along_v: &along_v };
        let shape: Vec<u8> = (0..nu * nv).map(|c| side.cell(c % nu, c / nu)).collect();
        // ramps, along rows and down columns, each way up and round; a cell two would take is in neither
        let mut found: Vec<Ramp> = Vec::new();
        for turn in 0..8u8 {
            side.ramps(Turn { across: turn & 1 != 0, flip_a: turn & 2 != 0, flip_b: turn & 4 != 0 }, &mut found);
        }
        let mut claims = vec![0u8; nu * nv];
        for r in &found {
            for c in r.cells(nu) {
                claims[c] = claims[c].saturating_add(1);
            }
        }
        let mut ramp = vec![None; nu * nv];
        let mut ramps = Vec::new();
        for r in found {
            if r.cells(nu).all(|c| claims[c] == 1 && may(c)) {
                for c in r.cells(nu) {
                    ramp[c] = Some(ramps.len() as u32);
                }
                ramps.push(r);
            }
        }
        Snapped { nu, shape, ramp, ramps }
    }

    /// The cell `c` as a [`Choice`] across a depth of `axis` (the outline in
    /// the plane `plane_axes(axis)`): its shape, or an empty one where it
    /// is a ramp's (laid as the ramp: see [`Snapped::ramps`]); `None` where
    /// it holds nothing. Its samples are not kept: the cells are laid as
    /// they are, and not fitted again.
    pub(super) fn choice(&self, c: usize, axis: usize) -> Option<Choice> {
        if self.ramp[c].is_some() {
            return Some(Choice { mask: 0, bits: None, inside: 0, wrong: 0 });
        }
        match self.shape[c] {
            0 => None,
            corners => Some(Choice { mask: across(corners, axis), bits: None, inside: 0, wrong: 0 }),
        }
    }
}

impl Snapped {
    /// How the cell `c` is laid, as the corners of its box it holds and
    /// that box's place and size in cells: its own, or its ramp's.
    fn laid(&self, c: usize) -> (u8, [usize; 2], [usize; 2]) {
        match self.ramp[c] {
            Some(r) => {
                let r = self.ramps[r as usize];
                (r.corners, r.low, r.ext)
            }
            None => (self.shape[c], [c % self.nu, c / self.nu], [1, 1]),
        }
    }

    /// Whether the place `(x, y)` (in cells, inside the box) is laid.
    #[cfg(test)]
    pub(super) fn holds(&self, x: f64, y: f64) -> bool {
        let (corners, low, ext) = self.laid(x as usize + self.nu * y as usize);
        let (s, t) = ((x - low[0] as f64) / ext[0] as f64, (y - low[1] as f64) / ext[1] as f64);
        match corners {
            0 => false,
            WHOLE => true,
            // (a wedge or a ramp: all but the triangle at the corner it lacks)
            _ => {
                let m = (0..4u8).find(|k| corners >> k & 1 == 0).unwrap_or(0);
                (s - (m & 1) as f64).abs() + (t - (m >> 1) as f64).abs() >= 1.0
            }
        }
    }

    /// Whether the layer leaves any of the cell `c` open: `None` where it
    /// covers it whole, and `Some(true)` where it covers none of it.
    pub(super) fn open(&self, c: usize) -> Option<bool> {
        match self.laid(c).0 {
            WHOLE => None,
            corners => Some(corners == 0),
        }
    }

    /// Whether the layer covers the whole of the cell `c`'s side `side`
    /// (left, right, below, above): a wedge the two sides at its right
    /// angle, a ramp's cell its long side under the slope. A ramp's cell is
    /// cut across by its slope, its ends partly covered.
    pub(super) fn covers(&self, c: usize, side: usize) -> bool {
        let (corners, low, ext) = self.laid(c);
        // (the side's two corners of the box: left 0 and 2, right 1 and 3, below 0 and 1, above 2 and 3)
        let ends = [(0, 2), (1, 3), (0, 1), (2, 3)][side];
        // (a side across a ramp is its box's side only at the ramp's end; between its cells the slope cuts it)
        let (axis, at) = (side / 2, [c % self.nu, c / self.nu]);
        let end = if side % 2 == 0 { at[axis] == low[axis] } else { at[axis] + 1 == low[axis] + ext[axis] };
        end && corners >> ends.0 & 1 == 1 && corners >> ends.1 & 1 == 1
    }
}

impl Ramp {
    /// Its cells, by index in a box `nu` across.
    fn cells(&self, nu: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.ext[1]).flat_map(move |y| (0..self.ext[0]).map(move |x| self.low[0] + x + nu * (self.low[1] + y)))
    }
}

/// The corners `corners` of a cell across the plane (see [`WHOLE`]) as a
/// brick's corner mask through a depth along `axis`: each corner the same
/// at both ends of the depth.
pub(super) fn across(corners: u8, axis: usize) -> u8 {
    let (u, v) = crate::spec::plane_axes(axis);
    (0..8u8).filter(|c| corners >> ((c >> u & 1) | (c >> v & 1) << 1) & 1 == 1).fold(0, |m, c| m | 1 << c)
}

/// Which sides of the cells are in (see the module's notes).
struct Sides<'a> {
    nu: usize,
    nv: usize,
    along_u: &'a [bool],
    along_v: &'a [bool],
}

/// A way of turning the plane: rows along `a` and lines of them up `b`,
/// where `a` is the plane's v if `across` and its u otherwise, either one
/// run backwards if flipped.
#[derive(Clone, Copy)]
struct Turn {
    across: bool,
    flip_a: bool,
    flip_b: bool,
}

impl Sides<'_> {
    /// The side along u on the line v = `j` from u = `k`, in.
    fn u(&self, k: usize, j: usize) -> bool {
        self.along_u[k + self.nu * j]
    }

    /// The side along v on the line u = `i` from v = `k`, in.
    fn v(&self, i: usize, k: usize) -> bool {
        self.along_v[k + self.nv * i]
    }

    /// The cell `(x, y)`'s corners, from its sides (see the module's notes).
    fn cell(&self, x: usize, y: usize) -> u8 {
        let (b, t, l, r) = (self.u(x, y), self.u(x, y + 1), self.v(x, y), self.v(x + 1, y));
        match (b, t, l, r) {
            (true, true, true, true) | (true, true, _, _) | (_, _, true, true) => WHOLE,
            (true, false, true, false) => 0b0111,
            (true, false, false, true) => 0b1011,
            (false, true, false, true) => 0b1110,
            (false, true, true, false) => 0b1101,
            _ => 0,
        }
    }

    /// The lengths of the turned plane's rows and its lines.
    fn dims(&self, t: Turn) -> (usize, usize) {
        if t.across { (self.nv, self.nu) } else { (self.nu, self.nv) }
    }

    /// In the turned plane: the side along a row, on the line `j`, from `k`.
    fn row_side(&self, t: Turn, k: usize, j: usize) -> bool {
        let (na, nb) = self.dims(t);
        let (k, j) = (if t.flip_a { na - 1 - k } else { k }, if t.flip_b { nb - j } else { j });
        if t.across { self.v(j, k) } else { self.u(k, j) }
    }

    /// In the turned plane: the side across a row, on the line `i` across, from the line `k` up.
    fn cross_side(&self, t: Turn, i: usize, k: usize) -> bool {
        let (na, nb) = self.dims(t);
        let (i, k) = (if t.flip_a { na - i } else { i }, if t.flip_b { nb - 1 - k } else { k });
        if t.across { self.u(k, i) } else { self.v(i, k) }
    }

    /// The ramps turned `t`: in the turned plane, each run of cells `a..b`
    /// along row `j` (two or more) under an edge rising from the lattice
    /// point `(a, j)` to `(b, j + 1)` with the layer below it and to its
    /// right. The line `j` is in from `a` on (out just before it) and the
    /// line `j + 1` out over the run and in from `b`; across the row, the
    /// lines from `a` to `b` are out and then in, once.
    fn ramps(&self, t: Turn, found: &mut Vec<Ramp>) {
        let (na, nb) = self.dims(t);
        for j in 0..nb {
            let mut a = 1;
            while a + 1 < na {
                // (the line j comes in at a, and the line j + 1 is out there)
                if !(self.row_side(t, a, j) && !self.row_side(t, a - 1, j) && !self.row_side(t, a, j + 1)) {
                    a += 1;
                    continue;
                }
                let mut b = a + 1;
                while b < na && self.row_side(t, b, j) && !self.row_side(t, b, j + 1) {
                    b += 1;
                }
                // (b is where the line j + 1 comes in; across, out at a and in at b, turning once)
                let ok = b < na && b - a >= 2 && self.row_side(t, b, j + 1) && !self.cross_side(t, a, j) && self.cross_side(t, b, j) && (a..b).filter(|&i| self.cross_side(t, i, j) != self.cross_side(t, i + 1, j)).count() == 1;
                if ok {
                    found.push(self.placed(t, a, b, j));
                }
                a = b;
            }
        }
    }

    /// The ramp over the turned plane's cells `a..b` of row `j`, holding
    /// the corners below and to the right of its rising edge, in the plane.
    fn placed(&self, t: Turn, a: usize, b: usize, j: usize) -> Ramp {
        let (na, nb) = self.dims(t);
        // (its first and last cells, and its corners (a, b) of (0, 0), (1, 0), (1, 1), in the plane)
        let place = |ka: usize, kb: usize| {
            let (ka, kb) = (if t.flip_a { na - 1 - ka } else { ka }, if t.flip_b { nb - 1 - kb } else { kb });
            if t.across { [kb, ka] } else { [ka, kb] }
        };
        let (p, q) = (place(a, j), place(b - 1, j));
        let low = [p[0].min(q[0]), p[1].min(q[1])];
        let ext = [p[0].max(q[0]) - low[0] + 1, p[1].max(q[1]) - low[1] + 1];
        let corners = [(0u8, 0u8), (1, 0), (1, 1)]
            .iter()
            .map(|&(ca, cb)| {
                let (ca, cb) = (if t.flip_a { 1 - ca } else { ca }, if t.flip_b { 1 - cb } else { cb });
                if t.across { (cb, ca) } else { (ca, cb) }
            })
            .fold(0u8, |m, (cu, cv)| m | 1 << (cu | cv << 1));
        Ramp { low, ext, corners }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holds(s: &Snapped, x: f64, y: f64) -> bool {
        s.holds(x, y)
    }

    /// A straight band a cell tall, at slopes from level to 45 degrees and
    /// at offsets across the lattice: laid exactly a cell tall at every
    /// place along it (its two edges' crossings of each line a cell apart
    /// round alike), and in ramps where it is gentler than one in two. The
    /// same turned upright.
    #[test]
    fn a_straight_band_is_laid_a_cell_wide_in_ramps() {
        for (rise, run) in [(0, 1), (1, 7), (1, 4), (1, 3), (2, 5), (1, 2), (2, 3), (1, 1)] {
            // (none whose edges run through the middles of a line of sides: see `Snapped::of`)
            for offset in [0.07, 0.23, 0.41, 0.62, 0.88] {
                for upright in [false, true] {
                    let slope = rise as f64 / run as f64;
                    let n = 60;
                    // (a band of height 1 about the line through the box's middle y = 30 + slope (x - 30) + offset, or that
                    // with x and y swapped)
                    let band = |x: f64, y: f64| { let (x, y) = if upright { (y, x) } else { (x, y) }; (y - (30.0 + slope * (x - 30.0) + offset)).abs() - 0.5 };
                    let s = Snapped::of(n, n, band, |_| true);
                    let name = format!("rise {rise} in {run}, offset {offset}{}", if upright { ", upright" } else { "" });
                    // (how much of each line across the band, away from the box's ends, is laid: in 64ths)
                    for k in 5 * 16..(n - 5) * 16 {
                        let along = (k as f64 + 0.5) / 16.0;
                        let laid = (0..n * 64).filter(|&q| { let across = (q as f64 + 0.5) / 64.0; if upright { holds(&s, across, along) } else { holds(&s, along, across) } }).count();
                        // (a sample on a sloped edge is outside it, one at each of the band's two edges at most)
                        assert!(laid.abs_diff(64) <= 2, "{name}: {laid} sixty-fourths laid across at {along}");
                    }
                    if run >= 2 * rise && rise > 0 {
                        let laid: usize = s.ramps.iter().map(|r| r.ext[0] * r.ext[1]).sum();
                        assert!(laid >= 2 * (n - 12), "{name}: only {laid} cells in ramps");
                    }
                }
            }
        }
    }
}
