//! Flat regions laid smooth on the lattice of cells: the rule both the
//! Cathedral's lead (see `glass::forms::windowed`) and the Canvas's
//! patches of colour (see `canvas::patches`) are laid by, so that an edge
//! is cubes, wedges and stretched ramps, with no lone wedge or step of
//! cubes (the user, 2026-11-24: "I can't get the tracing of the cathedral
//! window (ramps and cubes) to be smooth. It keeps having ramps sticking
//! out jagged or staircase cube tracing"; and of the Canvas: "the same
//! image tracing logic that the cathedral stained glass uses should be used
//! for the canvas").
//!
//! Why the lead's layer was jagged. Each cell was fitted alone, the best of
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
//! edges are moved onto it first, the way a line is drawn on a grid of
//! pixels:
//!
//! 1. Each side of each cell is given the region its middle is in (for the
//!    lead, in the layer or not; for a Canvas, which patch). An edge then
//!    crosses a row of sides between the last side of one region and the
//!    first of the other, at a lattice point: the point nearest where the
//!    drawing's edge crosses that line. A cell is a region's whole where
//!    three or four of its sides are the region's, or two opposite ones (a
//!    band through it); a wedge where two sides meeting at a corner are (an
//!    edge cutting that corner off); and none of it otherwise. A band a cell
//!    wide along the axis is then a cell wide everywhere: a 45 degree line
//!    is two wedges a step, and a level one a row of cubes.
//! 2. An edge nearer level than 45 degrees crosses a row of cells from one
//!    of the row's lines (at a lattice point) to the other (at another),
//!    and between them step 1 lays it level, a wedge, and level again. Laid
//!    instead as one ramp stretched from point to point, the edge is the
//!    straight line between the two lattice points nearest its crossings:
//!    within half a cell of them along the row, and nearer between. The
//!    same down a column for an edge nearer upright. A cell two such ramps
//!    of one region would both take keeps step 1's shape.
//!
//! The two edges of a band are moved alike (their crossings are a band's
//! width apart and round the same way), so a band keeps its width; and the
//! rules are the same turned or mirrored any way, so a window that is its
//! own mirror image is laid as one.
//!
//! Between two regions of a Canvas ([`patches`]), each edge is cut once,
//! with both regions' halves: a wedge of each in one cell, or a ramp of
//! each sharing one run's box, the two halves of the box. A cell where an
//! edge comes in level and leaves upright is a patch's square corner, and
//! is left whole (`Sides::square`): its two edges, moved to the lattice in
//! the cells beside it, meet at one of its corners. The Cathedral's lead
//! ([`Snapped::of`]) is a band of curves and is laid by step 1 alone.

/// A cell's shape across the plane: which of its four corners (bit
/// `u | v << 1`) it holds; a cube holds all four, a wedge three.
pub(crate) const WHOLE: u8 = 0xf;

/// A ramp stretched along a row or a column of cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Ramp {
    /// its low cell, across and up
    pub(crate) low: [usize; 2],
    /// its cells along the plane's two axes (one of them 1)
    pub(crate) ext: [usize; 2],
    /// the corners of its box it holds, as a cell's (see [`WHOLE`])
    pub(crate) corners: u8,
}

/// A flat outline laid smooth (see the module's notes): each cell's shape,
/// as the corners it holds (0 for a cell in a ramp), and the ramps.
pub(crate) struct Snapped {
    pub(crate) nu: usize,
    pub(crate) shape: Vec<u8>,
    /// the ramp each cell is in, by its number in `ramps`
    pub(crate) ramp: Vec<Option<u32>>,
    pub(crate) ramps: Vec<Ramp>,
}

/// The region of the sides out of a binary outline's ([`Snapped::of`]).
const OUT: u32 = 0;
/// The region of the sides in it.
const IN: u32 = 1;

impl Snapped {
    /// The region `inside` (negative inside) laid smooth over `nu` by `nv`
    /// cells, its places in cells from their low corner; ramps only where
    /// `may` holds for each of their cells.
    pub(crate) fn of(nu: usize, nv: usize, inside: impl Fn(f64, f64) -> f64, may: impl Fn(usize) -> bool) -> Snapped {
        // (each side of each cell by its middle: along u on the line v = j, and along v on the line u = i; a middle
        // on the edge is in, so that a band a cell wide whose edges run through cells' middles, as a line of lead
        // along the mirror line between two cells does, is laid two wide, alike either side, and not left out)
        let label = |inside: bool| if inside { IN } else { OUT };
        let along_u: Vec<u32> = (0..=nv).flat_map(|j| (0..nu).map(move |k| (k, j))).map(|(k, j)| label(inside(k as f64 + 0.5, j as f64) <= 0.0)).collect();
        let along_v: Vec<u32> = (0..=nu).flat_map(|i| (0..nv).map(move |k| (i, k))).map(|(i, k)| label(inside(i as f64, k as f64 + 0.5) <= 0.0)).collect();
        let side = Sides { nu, nv, along_u: &along_u, along_v: &along_v };
        let shape: Vec<u8> = (0..nu * nv).map(|c| side.cell(c % nu, c / nu, IN)).collect();
        // ramps, along rows and down columns, each way up and round; a cell two would take is in neither
        let found: Vec<Ramp> = side.all_ramps().into_iter().filter(|(region, _)| *region == IN).map(|(_, r)| r).collect();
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
    pub(crate) fn holds(&self, x: f64, y: f64) -> bool {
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
    pub(crate) fn open(&self, c: usize) -> Option<bool> {
        match self.laid(c).0 {
            WHOLE => None,
            corners => Some(corners == 0),
        }
    }

    /// Whether the layer covers the whole of the cell `c`'s side `side`
    /// (left, right, below, above): a wedge the two sides at its right
    /// angle, a ramp's cell its long side under the slope. A ramp's cell is
    /// cut across by its slope, its ends partly covered.
    pub(crate) fn covers(&self, c: usize, side: usize) -> bool {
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
    pub(crate) fn cells(&self, nu: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.ext[1]).flat_map(move |y| (0..self.ext[0]).map(move |x| self.low[0] + x + nu * (self.low[1] + y)))
    }

    /// The corner of its box it lacks.
    fn missing(&self) -> u8 {
        (0..4u8).find(|k| self.corners >> k & 1 == 0).unwrap_or(0)
    }
}

/// The corners `corners` of a cell across the plane (see [`WHOLE`]) as a
/// brick's corner mask through a depth along `axis`: each corner the same
/// at both ends of the depth.
pub(crate) fn across(corners: u8, axis: usize) -> u8 {
    let (u, v) = crate::spec::plane_axes(axis);
    (0..8u8).filter(|c| corners >> ((c >> u & 1) | (c >> v & 1) << 1) & 1 == 1).fold(0, |m, c| m | 1 << c)
}

/// A cut between two regions of a Canvas ([`patches`]): a box of cells
/// (one cell, or a ramp's run) parted along its diagonal, region
/// `sides[0]` holding the triangle whose right angle is at the box's corner
/// `corner` (as a cell's, see [`WHOLE`]) and `sides[1]` the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub low: [usize; 2],
    pub ext: [usize; 2],
    pub corner: u8,
    pub sides: [u32; 2],
}

/// The cuts between the regions of a plane `nu` by `nv` cells: each side
/// of each cell given its region (`along_u`: the sides along u, on each
/// line v = j from 0 to `nv`, u fastest; `along_v`: those along v, on each
/// line u = i, v fastest), and each cell its own (`cell`, the region
/// covering most of it). By the rule of the module's notes, for every
/// region at once: a ramp of one region and the ramp of another over the
/// same run, each the other's half, are one cut along the run; any other
/// cell whose sides are two regions' two and two meeting at corners is cut
/// on its diagonal, but for the square corner of a patch, which is left
/// whole and given to the region its moved edges give it, in `cell` (see
/// `Sides::square`). A cut only where `may` holds for each of its cells,
/// and where the cell's own region is one of its two; no cell is in two
/// cuts.
pub(crate) fn patches(nu: usize, nv: usize, along_u: &[u32], along_v: &[u32], cell: &mut [u32], may: impl Fn(usize) -> bool) -> Vec<Cut> {
    let side = Sides { nu, nv, along_u, along_v };
    let found = side.all_ramps();
    // (a cell two ramps of one region would take is in neither, as for one region alone)
    let mut claimed: Vec<(usize, u32)> = found.iter().flat_map(|(region, r)| r.cells(nu).map(move |c| (c, *region))).collect();
    claimed.sort_unstable();
    let once = |c: usize, region: u32| {
        let at = claimed.partition_point(|&k| k < (c, region));
        claimed[at..].iter().take_while(|&&k| k == (c, region)).count() == 1
    };
    let kept: Vec<(u32, Ramp)> = found.into_iter().filter(|(region, r)| r.cells(nu).all(|c| once(c, *region) && may(c))).collect();
    let mut by_box: std::collections::HashMap<([usize; 2], [usize; 2], u8), u32> = std::collections::HashMap::new();
    for (region, r) in &kept {
        by_box.insert((r.low, r.ext, r.missing()), *region);
    }
    let mut used = vec![false; nu * nv];
    let mut cuts = Vec::new();
    for (region, r) in &kept {
        let m = r.missing();
        // (the other half: the same box lacking the opposite corner, of another region; each pair once)
        let Some(&other) = by_box.get(&(r.low, r.ext, m ^ 3)) else { continue };
        if other == *region || (m & 1 == 1) {
            continue;
        }
        if r.cells(nu).any(|c| used[c] || (cell[c] != *region && cell[c] != other)) {
            continue;
        }
        r.cells(nu).for_each(|c| used[c] = true);
        cuts.push(Cut { low: r.low, ext: r.ext, corner: m ^ 3, sides: [*region, other] });
    }
    for c in 0..nu * nv {
        if used[c] || !may(c) {
            continue;
        }
        let (x, y) = (c % nu, c / nu);
        let (b, t, l, r) = (side.u(x, y), side.u(x, y + 1), side.v(x, y), side.v(x + 1, y));
        // (below and left one region, above and right another: the right angle of the first at corner 0; below and
        // right one, above and left another: at corner 1)
        let corner = if b == l && t == r && b != t { 0 } else if b == r && t == l && b != t { 1 } else { continue };
        if cell[c] != b && cell[c] != t {
            continue;
        }
        if let Some(region) = side.square(x, y, corner, [b, t]) {
            cell[c] = region;
            continue;
        }
        used[c] = true;
        cuts.push(Cut { low: [x, y], ext: [1, 1], corner, sides: [b, t] });
    }
    cuts
}

/// Which region each side of the cells is in (see the module's notes).
struct Sides<'a> {
    nu: usize,
    nv: usize,
    along_u: &'a [u32],
    along_v: &'a [u32],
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
    /// The side along u on the line v = `j` from u = `k`: its region.
    fn u(&self, k: usize, j: usize) -> u32 {
        self.along_u[k + self.nu * j]
    }

    /// The side along v on the line u = `i` from v = `k`: its region.
    fn v(&self, i: usize, k: usize) -> u32 {
        self.along_v[k + self.nv * i]
    }

    /// How an edge passes through the lattice point `(px, py)`: whether
    /// the two sides either side of it along the line v = `py` are of two
    /// regions (an edge crosses that line there), and the same along the
    /// line u = `px`; `None` on the plane's border, where a side is
    /// missing.
    fn through(&self, px: usize, py: usize) -> Option<(bool, bool)> {
        if px == 0 || px >= self.nu || py == 0 || py >= self.nv {
            return None;
        }
        Some((self.u(px - 1, py) != self.u(px, py), self.v(px, py - 1) != self.v(px, py)))
    }

    /// Whether the cell `(x, y)`, whose sides would cut it on its diagonal
    /// with the right angle of `sides[0]` at its corner `corner` (0 or 1;
    /// `sides[1]` at the opposite corner), is the square corner of a patch
    /// instead, and the region the cell then is.
    ///
    /// Each end of the diagonal is a lattice point the edge passes through.
    /// A slanted edge crosses both lines there, or one line at both ends
    /// (a step of a gentle or a steep slope). An edge that comes in level
    /// at one end and leaves upright at the other turns a right angle in
    /// the cell: the corner of a rectangle laid along the axes, whose two
    /// edges the rule has already moved to the lattice in the cells beside
    /// it. Cut on the diagonal it was a lone wedge, a bevel where the picture
    /// has a square corner (canvas106, Shapes Rectangles). Not cut, the cell
    /// is whole, of the region on the far side of the corner where its two
    /// edges meet once moved: the level edge runs on from its end across
    /// the cell to the next corner, and the cell is the region holding the
    /// two sides at the corner opposite that one. Where either end is on
    /// the plane's border the cut is kept, as there is no telling.
    fn square(&self, x: usize, y: usize, corner: u8, sides: [u32; 2]) -> Option<u32> {
        let ends = if corner == 0 { [1u8, 2] } else { [0, 3] };
        let [a, b] = ends.map(|e| self.through(x + (e & 1) as usize, y + (e >> 1) as usize));
        let (a, b) = (a?, b?);
        // (crossing the upright line only, the edge runs level there; the level line only, upright)
        let (level, upright) = (|p: (bool, bool)| !p.0 && p.1, |p: (bool, bool)| p.0 && !p.1);
        let at = if level(a) && upright(b) { ends[0] } else if level(b) && upright(a) { ends[1] } else { return None };
        // (the level edge runs on across the cell to the corner `at ^ 1`: where that is the right angle of `sides[0]`,
        // the cell is beyond it, `sides[1]`'s)
        Some(if at ^ 1 == corner { sides[1] } else { sides[0] })
    }

    /// The cell `(x, y)`'s corners held by `region`, from its sides (see
    /// the module's notes).
    fn cell(&self, x: usize, y: usize, region: u32) -> u8 {
        let is = |s: u32| s == region;
        let (b, t, l, r) = (is(self.u(x, y)), is(self.u(x, y + 1)), is(self.v(x, y)), is(self.v(x + 1, y)));
        match (b, t, l, r) {
            (true, true, true, true) | (true, true, _, _) | (_, _, true, true) => WHOLE,
            (true, false, true, false) => 0b0111,
            (true, false, false, true) => 0b1011,
            (false, true, false, true) => 0b1110,
            (false, true, true, false) => 0b1101,
            _ => 0,
        }
    }

    /// The ramps of every region, along rows and down columns, each way up
    /// and round, each with its region.
    fn all_ramps(&self) -> Vec<(u32, Ramp)> {
        let mut found = Vec::new();
        for turn in 0..8u8 {
            self.ramps(Turn { across: turn & 1 != 0, flip_a: turn & 2 != 0, flip_b: turn & 4 != 0 }, &mut found);
        }
        found
    }

    /// The lengths of the turned plane's rows and its lines.
    fn dims(&self, t: Turn) -> (usize, usize) {
        if t.across { (self.nv, self.nu) } else { (self.nu, self.nv) }
    }

    /// In the turned plane: the side along a row, on the line `j`, from `k`.
    fn row_side(&self, t: Turn, k: usize, j: usize) -> u32 {
        let (na, nb) = self.dims(t);
        let (k, j) = (if t.flip_a { na - 1 - k } else { k }, if t.flip_b { nb - j } else { j });
        if t.across { self.v(j, k) } else { self.u(k, j) }
    }

    /// In the turned plane: the side across a row, on the line `i` across, from the line `k` up.
    fn cross_side(&self, t: Turn, i: usize, k: usize) -> u32 {
        let (na, nb) = self.dims(t);
        let (i, k) = (if t.flip_a { na - i } else { i }, if t.flip_b { nb - 1 - k } else { k });
        if t.across { self.u(k, i) } else { self.v(i, k) }
    }

    /// The ramps turned `t`: in the turned plane, each run of cells `a..b`
    /// along row `j` (two or more) under an edge rising from the lattice
    /// point `(a, j)` to `(b, j + 1)` with a region `p` below it and to its
    /// right. The line `j` is `p`'s from `a` on (another's just before it)
    /// and the line `j + 1` another's over the run and `p`'s from `b`;
    /// across the row, the lines from `a` to `b` are another's and then
    /// `p`'s, turning once.
    fn ramps(&self, t: Turn, found: &mut Vec<(u32, Ramp)>) {
        let (na, nb) = self.dims(t);
        for j in 0..nb {
            let mut a = 1;
            while a + 1 < na {
                let p = self.row_side(t, a, j);
                // (the line j comes in to p at a, and the line j + 1 is not p's there)
                if !(self.row_side(t, a - 1, j) != p && self.row_side(t, a, j + 1) != p) {
                    a += 1;
                    continue;
                }
                let mut b = a + 1;
                while b < na && self.row_side(t, b, j) == p && self.row_side(t, b, j + 1) != p {
                    b += 1;
                }
                // (b is where the line j + 1 comes in to p; across, not p's at a and p's at b, turning once)
                let is = |i: usize| self.cross_side(t, i, j) == p;
                let ok = b < na && b - a >= 2 && self.row_side(t, b, j + 1) == p && !is(a) && is(b) && (a..b).filter(|&i| is(i) != is(i + 1)).count() == 1;
                if ok {
                    found.push((p, self.placed(t, a, b, j)));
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

    /// Two regions parted by a straight edge at slopes from level to 45
    /// degrees, both ways round: each row the edge crosses is one cut, a
    /// ramp the length of the crossing where it is two cells or more, never
    /// two cuts side by side in a row (a saw), and the cuts' halves are the
    /// two regions.
    #[test]
    fn two_patches_are_parted_by_one_cut_a_row() {
        for (rise, run) in [(1, 7), (1, 4), (1, 3), (2, 5), (1, 2), (1, 1)] {
            for offset in [0.13, 0.37, 0.71] {
                for flip in [false, true] {
                    let (nu, nv) = (48, 48);
                    let slope = rise as f64 / run as f64;
                    let region = |x: f64, y: f64| { let below = y < 24.0 + slope * (x - 24.0) + offset; if below != flip { 3 } else { 8 } };
                    let along_u: Vec<u32> = (0..=nv).flat_map(|j| (0..nu).map(move |k| (k, j))).map(|(k, j)| region(k as f64 + 0.5, j as f64)).collect();
                    let along_v: Vec<u32> = (0..=nu).flat_map(|i| (0..nv).map(move |k| (i, k))).map(|(i, k)| region(i as f64, k as f64 + 0.5)).collect();
                    let mut cell: Vec<u32> = (0..nu * nv).map(|c| region((c % nu) as f64 + 0.5, (c / nu) as f64 + 0.5)).collect();
                    let cuts = patches(nu, nv, &along_u, &along_v, &mut cell, |_| true);
                    let name = format!("rise {rise} in {run}, offset {offset}, flip {flip}");
                    for c in &cuts {
                        let mut s = c.sides;
                        s.sort();
                        assert_eq!(s, [3, 8], "{name}: {c:?}");
                    }
                    // (away from the box's edges, each row the edge crosses has exactly one cut)
                    for y in 6..nv - 6 {
                        let in_row: Vec<&Cut> = cuts.iter().filter(|c| c.low[1] == y && c.low[0] >= 4 && c.low[0] + c.ext[0] <= nu - 4).collect();
                        assert!(in_row.len() <= 1, "{name}: row {y} has {} cuts: {in_row:?}", in_row.len());
                    }
                    // (gentler than one in two, each row crossed away from the box's ends is one ramp)
                    if run >= 2 * rise {
                        let crossed = (nu as f64 * slope) as usize;
                        assert!(cuts.iter().filter(|c| c.ext[0] >= 2).count() + 2 >= crossed, "{name}: too few ramps for {crossed} rows: {cuts:?}");
                    }
                }
            }
        }
    }

    /// Rectangles along the axes, their corners anywhere in a cell, over a
    /// field and over one another: no cut at all, every corner square,
    /// each cell of the region its edges moved to the lattice give it (a
    /// rectangle's edge to the nearer line, as a side's middle reads it).
    /// With every corner cut on its diagonal, as canvas106 laid it, a
    /// rectangle whose corner fell past the middle of a cell both ways had
    /// that corner bevelled, and this fails.
    #[test]
    fn a_rectangle_along_the_axes_keeps_square_corners() {
        let (nu, nv) = (40, 40);
        for (k, offset) in [0.1, 0.35, 0.6, 0.85].into_iter().enumerate() {
            for other in [0.2, 0.55, 0.9] {
                // (the region at a place: the last of the rectangles over it, or the field, 0)
                let boxes = [(5.0 + offset, 7.0 + other, 21.0 + other, 30.0 + offset), (14.0 + other, 3.0 + offset, 33.0 + offset, 16.0 + other)];
                let region = |x: f64, y: f64| boxes.iter().enumerate().filter(|(_, b)| b.0 <= x && x < b.2 && b.1 <= y && y < b.3).map(|(i, _)| i as u32 + 1).last().unwrap_or(0);
                let along_u: Vec<u32> = (0..=nv).flat_map(|j| (0..nu).map(move |k| (k, j))).map(|(k, j)| region(k as f64 + 0.5, j as f64)).collect();
                let along_v: Vec<u32> = (0..=nu).flat_map(|i| (0..nv).map(move |k| (i, k))).map(|(i, k)| region(i as f64, k as f64 + 0.5)).collect();
                let mut cell: Vec<u32> = (0..nu * nv).map(|c| region((c % nu) as f64 + 0.5, (c / nu) as f64 + 0.5)).collect();
                let cuts = patches(nu, nv, &along_u, &along_v, &mut cell, |_| true);
                let name = format!("case {k}, offsets {offset} and {other}");
                assert!(cuts.is_empty(), "{name}: cut {cuts:?}");
                // (moved to the lattice: each edge to the nearer whole line)
                let moved = |x: f64, y: f64| boxes.iter().enumerate().filter(|(_, b)| b.0.round() <= x && x < b.2.round() && b.1.round() <= y && y < b.3.round()).map(|(i, _)| i as u32 + 1).last().unwrap_or(0);
                for c in 0..nu * nv {
                    let (x, y) = ((c % nu) as f64 + 0.5, (c / nu) as f64 + 0.5);
                    assert_eq!(cell[c], moved(x, y), "{name}: the cell {x} {y}");
                }
            }
        }
    }
}
