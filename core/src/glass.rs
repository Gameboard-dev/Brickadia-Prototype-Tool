//! Glass: a form glazed as panes of the game's glass held in a frame.
//!
//! Three forms take it, each in the way its own kind of building is
//! glazed:
//!
//! - a sphere, a dome or a segment of one is a geodesic dome: a frame of
//!   bars along the edges of hexagons, with the twelve pentagons a sphere
//!   tiled that way must have, or (asked for with eight corners) octagons
//!   with small square panes where four of them meet;
//! - an arch is a greenhouse: ribs that follow the arch's curve, one at
//!   each end and more between, and purlins that run the arch's depth,
//!   one at each foot and more between;
//! - a box is a window grid: a frame round each face, and bars across it
//!   both ways. A box with room inside is glazed on all six faces; a solid
//!   box, or one too thin to have a room in it, is one window through its
//!   shortest length.
//!
//! In every form the frame is the form's whole wall, and the pane is a
//! thinner sheet at the middle of the wall, so the frame stands proud of
//! the glass on both faces, as a real glazing bar does. The user's own
//! greenhouse (`docs/plan/glass.md`) has the pane a microbrick thick in a
//! frame two to four deep.
//!
//! Unlike the tile patterns of [`crate::pattern`], which colour a form's
//! bricks and leave it as it was fitted, glass decides which bricks there
//! are: a pane is thinner than the frame round it, so the bricks of the
//! plain form cannot be kept and coloured. Each cell of the form's box is
//! first told frame or pane by where its middle lies, and is then fitted
//! cell by cell against the frame's solid (the whole wall) or the pane's
//! (the thin sheet), with the shapes and the scoring `fit_volume` uses.
//! The cells are then joined into bricks, frame with frame and pane with
//! pane, so that no brick is half glass. Telling the cells apart first, and
//! not fitting the frame and the pane as two separate solids, is what keeps
//! the two from overlapping: each cell belongs to one of them and is fitted
//! once. The bar between frame and pane is therefore stepped by whole
//! cells, which at one or two microbricks is the side of a glazing bar.
//!
//! A sphere or an arch glazed this way is fitted cell by cell, as
//! `fit_volume` fits any solid, and not by the fitters that lay a plain
//! sphere (`fit_round`) or a plain arch (`fit_planar`) as long facets. A
//! frame cut into those facets would cross them at every angle, and a
//! facet cannot be half frame. Ramps are still stretched over the gentle
//! slope at the top of a dome, as `fit_volume` stretches them.

use crate::fit_volume::{drop_spikes, merge, patterns, stretch_ramps, K};
use crate::par::Threads;
use crate::sdf::{Region, Stroke};
use crate::shapes::{least_unshared, CUBE};
use crate::spec::{plane_axes, Built, Form, Solid, Spec};
use glam::DVec3;
use std::collections::HashMap;

/// How a form is glazed: the settings a form carries for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glass {
    /// About how far across a pane is, in microbricks: from one bar of the
    /// frame to the next, within the bars. The panes of a face, a band or a
    /// dome are made all alike (to a microbrick) and as near this as a
    /// whole number of them allows.
    pub pane: i32,
    /// How wide a bar of the frame is, in microbricks. A bar on a curved
    /// face is at least [`CURVED_FRAME`].
    pub frame: i32,
    /// The corners of a dome's panes: 6 for hexagons (with twelve
    /// pentagons), 8 for octagons (with small squares between them).
    /// Other forms take no notice of it.
    pub corners: i32,
    /// How see-through the panes are, 0 to 100 percent (see [`intensity`]).
    pub clear: i32,
}

/// The narrowest a pane may be asked to be. A hexagon five microbricks
/// across is a blob with a bar round it: its six corners are a microbrick
/// apart and a cell cannot show them.
pub const LEAST_PANE: i32 = 6;
/// The widest. A pane wider than this is a wall of glass with a frame at
/// its edge, which is the plain form in the pane's colour; and at 64 a
/// pane is still well inside the longest brick.
pub const MOST_PANE: i32 = 64;
/// The narrowest bar. One microbrick reads on a flat face, as the rails
/// of the user's greenhouse do.
pub const LEAST_FRAME: i32 = 1;
/// The widest bar. Past four the frame is more than the glass on all but
/// the largest panes.
pub const MOST_FRAME: i32 = 4;
/// The narrowest bar on a curved face. A bar runs there at any angle to
/// the grid, and a band of cells whose middles lie within half a bar of a
/// line is unbroken only if it is at least the cell's own width measured
/// across the line, which is up to the square root of 2 at 45 degrees. A
/// bar of 1 there falls apart into single cells touching at their corners.
pub const CURVED_FRAME: i32 = 2;
/// How thick a pane on a curved face is. A sheet one cell thick at an
/// angle to the grid leaves holes, where it passes between the middles of
/// two cells and fills less than half of either; two cells thick it is
/// whole at every angle.
const CURVED_PANE: f64 = 2.0;

/// The most panes across one of a geodesic dome's twenty triangles (its
/// frequency). A sphere glazed at it has 10 x 63 x 63 + 2 = 39,692 panes,
/// which is far past what anyone builds and keeps the table of their
/// middles under a megabyte.
const MOST_FREQUENCY: usize = 63;
/// The most octagons along one of the six faces of the cube an octagon
/// dome is laid out on: 6 x 81 x 81 = 39,366 of them, the same bound.
const MOST_FACE_CELLS: usize = 81;

/// The colour numbers of a glazed form's bricks (see `spec::Built::shades`):
/// the frame is the ground, the first colour, and the glass the second.
pub const FRAME: u8 = 0;
pub const PANE: u8 = 1;

impl Glass {
    /// How a form is glazed when glass is first chosen. Panes 16 across, a
    /// little over half the 30 by 18 of the user's greenhouse, so that a
    /// dome of radius 30 has some forty of them; bars 2 wide; hexagons;
    /// and 80% see-through, which is the user's own intensity of 2 (see
    /// [`intensity`]).
    pub const USUAL: Glass = Glass { pane: 16, frame: 2, corners: 6, clear: 80 };

    /// Each setting brought within what it may be: the corners to 6 or 8,
    /// whichever is nearer.
    pub fn clamped(self) -> Glass {
        Glass { pane: self.pane.clamp(LEAST_PANE, MOST_PANE), frame: self.frame.clamp(LEAST_FRAME, MOST_FRAME), corners: if self.corners >= 7 { 8 } else { 6 }, clear: self.clear.clamp(0, 100) }
    }
}

/// Whether the game's glass is more see-through at a higher intensity.
///
/// A brick's material has an intensity from 0 to 10 (`brdb`'s
/// `material_intensity`), and what it does to glass is not written
/// anywhere the editor's authors have found. The user's own greenhouse
/// panes are glass at 2, and a window is meant to be seen through, so a
/// low intensity is taken to be the clearer: `false`. If the game shows the
/// opposite, this one constant turns the slider round, and the test
/// `transparency_maps_to_intensity` says which way it now runs.
pub const CLEARER_AT_HIGHER: bool = false;

/// The intensity a pane's glass is written with for a transparency of
/// `clear` percent: the nearest tenth, counted from the clear end. With
/// [`CLEARER_AT_HIGHER`] false, 100% is 0, 80% is 2 and 0% is 10.
pub fn intensity(clear: i32) -> u8 {
    let clear = clear.clamp(0, 100);
    let towards = if CLEARER_AT_HIGHER { clear } else { 100 - clear };
    // (whole numbers, halves rounded up: 75% is 3 and not 2.5)
    ((towards + 5) / 10) as u8
}

/// Whether a form is one glass is laid on: a sphere (a dome, a segment),
/// an arch and a box. Other forms take no notice of their glass.
pub fn suits(form: Form) -> bool {
    matches!(form, Form::Sphere | Form::Arch(_) | Form::Cube)
}

/// Whether a form will be glazed: it has glass and is a form that takes it.
pub fn glazed(spec: &Spec) -> bool {
    spec.glass.is_some() && suits(spec.form)
}

/// How far into a cell's neighbours a value at its corners can be trusted:
/// half the cell's diagonal. A cell whose eight corners are all further
/// than this outside a solid has none of it, and all further inside is
/// whole. (`fit_volume`'s own `CELL_REACH`, for the same test.)
const CELL_REACH: f64 = 0.87;

/// A form glazed: its bricks, frame and pane told apart in `shades`.
/// `None` where the form is not one that is glazed, or is one in a shape
/// glass is not laid on (a filled or round arch, a box with points added),
/// which is then built plain. So is a form whose box is more than
/// [`crate::spec::MAX_CELLS`] cells: glass keeps three bytes for every cell
/// of the box, as `fit_volume` keeps one, and is held to the same bound.
///
/// `spec` is the form as the lattice has it (snapped, at brick size 1),
/// and `solid` and `path` are what `spec::solid` made of it.
pub(crate) fn fit(spec: &Spec, solid: &Solid, path: &[DVec3], threads: Threads) -> Option<Built> {
    let glass = spec.glass?.clamped();
    let laid = match (spec.form, solid) {
        (Form::Sphere, _) => sphere(spec, glass, threads)?,
        (Form::Arch(_), Solid::Flat { region: Region::Stroke(stroke), axis, min, max, w0, depth }) => arch(spec, glass, stroke, *axis, *min, *max, *w0, *depth)?,
        (Form::Cube, _) if spec.pulls.is_empty() => cube(spec, glass)?,
        _ => return None,
    };
    let mut built = laid.finish(spec.wedges, spec.max_ext.max(1) as usize, threads);
    built.path = path.to_vec();
    Some(built)
}

/// The best unit brick for one cell, as `fit_volume` chooses it.
#[derive(Clone, Copy)]
struct Choice {
    mask: u8,
    /// the solid's samples in the cell, where the surface crosses it
    bits: Option<u64>,
    /// how many of the cell's samples the solid fills, and how many the brick gets wrong
    inside: u32,
    wrong: u32,
}

impl Choice {
    const WHOLE: Choice = Choice { mask: CUBE, bits: None, inside: (K * K * K) as u32, wrong: 0 };

    /// From the samples the solid fills and the corners it holds: the
    /// least disagreement, then the shape whose corners best match the
    /// solid's, ties broken as `fit_volume::classify` breaks them (see
    /// `least_unshared`).
    fn of(bits: u64, corners: u8, wedges: bool) -> Choice {
        let all = patterns();
        let offered = if wedges { all } else { &all[..2] };
        let mut scores = [(0u32, 0u32); 30];
        for (score, (mask, pattern)) in scores.iter_mut().zip(offered) {
            *score = ((bits ^ pattern).count_ones(), (corners ^ mask).count_ones());
        }
        let (mask, pattern) = offered[least_unshared(&scores[..offered.len()], 2)];
        Choice { mask, bits: Some(bits), inside: bits.count_ones(), wrong: (bits ^ pattern).count_ones() }
    }

    /// The cell whose low corner is `cell`, against the solid `f`
    /// (negative inside); `None` for a cell the solid does not reach.
    fn fitted(f: &impl Fn(DVec3) -> f64, cell: DVec3, wedges: bool) -> Option<Choice> {
        let corner: [f64; 8] = std::array::from_fn(|k| f(cell + DVec3::new((k & 1) as f64, (k >> 1 & 1) as f64, (k >> 2) as f64)));
        if corner.iter().all(|&v| v > CELL_REACH) {
            return None;
        }
        if corner.iter().all(|&v| v < -CELL_REACH) {
            return Some(Choice::WHOLE);
        }
        let bits = (0..K * K * K).fold(0u64, |bits, s| {
            let at = DVec3::new((s % K) as f64 + 0.5, (s / K % K) as f64 + 0.5, (s / (K * K)) as f64 + 0.5) / K as f64;
            // (strictly inside, as `fit_volume` samples)
            bits | ((f(cell + at) < 0.0) as u64) << s
        });
        let corners = (0..8).fold(0u8, |m, k| m | ((corner[k] <= 0.0) as u8) << k);
        Some(Choice::of(bits, corners, wedges))
    }
}

/// The cells of a form's box, each fitted and told frame or pane, before
/// they are joined into bricks.
///
/// Flat arrays, one byte a cell and x fastest, as `fit_volume::classify`
/// keeps its own, so that its passes over them (`drop_spikes`,
/// `stretch_ramps`, `merge`) can be run here unchanged.
struct Laid {
    min: [i32; 3],
    n: [usize; 3],
    /// each cell's brick, as a corner mask (0 for none)
    shape: Vec<u8>,
    /// whether each cell is glass
    pane: Vec<bool>,
    /// the samples of every cell the surface crosses, by index, in order
    sampled: Vec<(usize, u64)>,
    inside: u64,
    wrong: u64,
}

impl Laid {
    /// `None` for a box of more than [`crate::spec::MAX_CELLS`] cells.
    fn new(min: [i32; 3], n: [usize; 3]) -> Option<Laid> {
        let cells = n[0].checked_mul(n[1])?.checked_mul(n[2])?;
        (cells as i64 <= crate::spec::MAX_CELLS).then(|| Laid { min, n, shape: vec![0; cells], pane: vec![false; cells], sampled: Vec::new(), inside: 0, wrong: 0 })
    }

    fn index(&self, at: [usize; 3]) -> usize {
        at[0] + self.n[0] * (at[1] + self.n[1] * at[2])
    }

    /// Put a cell's choice in place. Cells must be put in the order of
    /// their index, so that `sampled` is in order.
    fn put(&mut self, index: usize, choice: Choice, pane: bool) {
        self.shape[index] = choice.mask;
        self.pane[index] = pane;
        if let Some(bits) = choice.bits {
            self.sampled.push((index, bits));
        }
        self.inside += choice.inside as u64;
        self.wrong += choice.wrong as u64;
    }

    /// The cells as bricks: spikes taken off and ramps stretched over the
    /// whole, as `fit_volume` does, and then the frame's cells and the
    /// glass's joined each among themselves, so that no brick is part
    /// frame and part glass. A stretched ramp takes the part its middle
    /// cell is: the frame and the glass lie at different depths, so a ramp
    /// stretched from one to the other would fit neither and is not chosen
    /// where the two meet.
    fn finish(mut self, wedges: bool, max_ext: usize, threads: Threads) -> Built {
        let n = self.n;
        let mut wrong = self.wrong as i64;
        let mut bricks = Vec::new();
        let mut shades = Vec::new();
        if wedges {
            wrong += drop_spikes(&mut self.shape, &self.sampled, n);
            let (stretched, saved) = stretch_ramps(&mut self.shape, &self.sampled, n, max_ext, threads);
            wrong -= saved as i64;
            for brick in stretched {
                let middle = [0, 1, 2].map(|k| brick.min[k] as usize + brick.ext[k] as usize / 2);
                shades.push(if self.pane[self.index(middle)] { PANE } else { FRAME });
                bricks.push(brick);
            }
        }
        let mut glass = vec![0u8; self.shape.len()];
        for (at, (frame, &pane)) in glass.iter_mut().zip(self.shape.iter_mut().zip(&self.pane)) {
            if pane {
                *at = std::mem::take(frame);
            }
        }
        for (cells, shade) in [(self.shape, FRAME), (glass, PANE)] {
            let joined = merge(cells, n, max_ext);
            shades.resize(shades.len() + joined.len(), shade);
            bricks.extend(joined);
        }
        for b in &mut bricks {
            for k in 0..3 {
                b.min[k] += self.min[k];
            }
        }
        let per_cell = (K * K * K) as f64;
        Built { bricks, solid: self.inside as f64 / per_cell, error: wrong.max(0) as f64 / per_cell, path: Vec::new(), grain: 1, unmeasured: false, shades }
    }
}

/// How many panes fill `room` (the length less one bar), at about `pitch`
/// apart (a pane and a bar): as near that as a whole number allows, and
/// then held so that no pane is narrower than [`LEAST_PANE`] or wider than
/// [`MOST_PANE`]. One at the least, which in a room too short for even one
/// pane of the least width is a single smaller one. The two bounds always
/// leave a choice: the widest pitch is at least twice the narrowest, so
/// there is a whole number between the two counts.
fn panes(room: f64, pitch: f64, bar: f64) -> usize {
    let near = (room / pitch).round();
    let fewest = (room / (MOST_PANE as f64 + bar)).ceil();
    let most = (room / (LEAST_PANE as f64 + bar)).floor();
    near.max(fewest).min(most).max(1.0) as usize
}

/// Where the bars across a length of `len` cells go: the first cell of
/// each, `bar` wide, from 0 (one at each end) to `len - bar`, with the
/// panes between as near `pane` wide as [`panes`] allows. `None` where
/// there is no room for a pane between the two end bars.
///
/// Each bar is placed from the nearer end, so that the bars are the mirror
/// image of themselves about the middle: rounded from one end alone, a bar
/// half way between two cells goes the same way at both ends and the
/// middle pane is a cell off centre.
///
/// An even number of panes has a bar at the middle, which an odd `room`
/// cannot centre: it would stand half a cell to one side. There the count
/// is moved by one to an odd number, the nearer way that keeps the panes
/// within their limits, and is left as it is only if neither way does.
fn bars(len: i32, bar: i32, pane: i32) -> Option<Vec<i32>> {
    if len < 2 * bar + 1 {
        return None;
    }
    let room = len - bar;
    let mut count = panes(room as f64, (pane + bar) as f64, bar as f64);
    if room % 2 == 1 && count % 2 == 0 {
        let within = |n: usize| n >= 1 && (LEAST_PANE..=MOST_PANE).contains(&(room / n as i32 - bar)) && room / n as i32 - bar + (room % n as i32 > 0) as i32 <= MOST_PANE;
        let wanted = room as f64 / (pane + bar) as f64;
        let ways = if wanted > count as f64 { [count + 1, count - 1] } else { [count - 1, count + 1] };
        if let Some(odd) = ways.into_iter().find(|&n| within(n)) {
            count = odd;
        }
    }
    let pitch = room as f64 / count as f64;
    Some((0..=count).map(|k| if 2 * k <= count { (k as f64 * pitch).round() as i32 } else { room - ((count - k) as f64 * pitch).round() as i32 }).collect())
}

/// For each of `len` cells, whether it is in a bar (see [`bars`]); all of
/// them where there is no room for a pane.
fn barred(len: i32, bar: i32, pane: i32) -> Vec<bool> {
    let mut is = vec![bars(len, bar, pane).is_none(); len.max(0) as usize];
    for start in bars(len, bar, pane).unwrap_or_default() {
        for k in start..(start + bar).min(len) {
            is[k as usize] = true;
        }
    }
    is
}

/// A box glazed: each face a window grid (see the module's notes).
///
/// Every cell is whole, since a box's faces lie on the lattice, so nothing
/// here is sampled: a cell of the box's wall is frame or pane or empty by
/// where it is.
///
/// A box with room for a hollow inside it (its walls `thick` through, and
/// more than twice that along every side) is glazed on all six faces, each
/// wall a frame `thick` deep with its pane at the middle of that depth. A
/// cell in two walls at once is along an edge of the box, and is frame.
/// Any other box is one window through its shortest length, as the plain
/// cube lays a pattern through it: the frame round its face and the bars
/// across it are the box's whole depth, and the pane is at the middle.
///
/// A pane is one cell thick where the wall's depth is odd and two where it
/// is even, so that it is always at the middle and the frame stands as far
/// proud of it on one face as on the other.
fn cube(spec: &Spec, glass: Glass) -> Option<Laid> {
    let middle = *spec.points.first()?;
    let sides = crate::spec::cube_sides(spec, middle);
    let len = sides.map(|(lo, hi)| (hi - lo) as i32);
    let min = sides.map(|(lo, _)| lo as i32);
    let n = len.map(|l| l.max(0) as usize);
    // (the axis the plain cube is pushed through: the shortest, and of two as short the later)
    let through = (0..3).rev().min_by_key(|&k| len[k]).unwrap_or(2);
    let wall = spec.thick.round().max(1.0) as i32;
    let rooms = !spec.fill && len.iter().all(|&l| 2 * wall < l);
    // the pane's cells across a wall `depth` deep, from its outer face
    let sheet = |depth: i32| {
        let thick = if depth % 2 == 1 { 1 } else { 2.min(depth) };
        let from = (depth - thick) / 2;
        from..from + thick
    };
    let bar = glass.frame;
    let across: [Vec<bool>; 3] = std::array::from_fn(|k| barred(len[k], bar, glass.pane));
    let mut laid = Laid::new(min, n)?;
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let at = [x, y, z];
                let index = laid.index(at);
                let o = at.map(|v| v as i32);
                // (how far in from the nearer face along each axis)
                let inward: [i32; 3] = std::array::from_fn(|k| o[k].min(len[k] - 1 - o[k]));
                let (face, depth) = if rooms {
                    // (the walls the cell is in: counted and not listed, since this is asked of every cell of the box)
                    let mut walls = (0..3).filter(|&k| inward[k] < wall);
                    match (walls.next(), walls.next()) {
                        (None, _) => continue, // the room inside
                        (Some(k), None) => (Some(k), wall),
                        _ => (None, wall), // an edge or a corner of the box
                    }
                } else {
                    (Some(through), len[through])
                };
                let pane = face.is_some_and(|k| {
                    let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                    !across[a][at[a]] && !across[b][at[b]] && sheet(depth).contains(&inward[k])
                });
                let frame = face.is_none_or(|k| {
                    let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                    across[a][at[a]] || across[b][at[b]]
                });
                if pane || frame {
                    laid.put(index, Choice::WHOLE, pane);
                }
            }
        }
    }
    Some(laid)
}

/// An arch glazed as a greenhouse (see the module's notes).
///
/// The arch is the flat band `spec::planar` made of it: `stroke` across
/// `axis`, filling cells `w0..w0 + depth` along it. The purlins are bars
/// across the band at even steps of length along it, measured along the
/// band's middle, one at each foot; the ribs are slices of the whole band
/// at even steps along its depth, one at each end. Where the arch is too
/// shallow for a pane between two ribs it has no ribs, and is glazed along
/// its curve alone; where its band is too short for a pane between its
/// feet, it is frame.
///
/// The band is the same in every slice along `axis`, so each cell of its
/// outline is fitted once, as frame and as glass, and each slice takes
/// one or the other for each cell by whether a rib or a purlin is there.
#[allow(clippy::too_many_arguments)]
fn arch(spec: &Spec, glass: Glass, stroke: &Stroke, axis: usize, min: [i32; 2], max: [i32; 2], w0: i32, depth: i32) -> Option<Laid> {
    let (ua, va) = plane_axes(axis);
    let bar = glass.frame.max(CURVED_FRAME);
    let half_bar = bar as f64 / 2.0;
    let half_pane = (CURVED_PANE / 2.0).min(stroke.half());
    // how far along the band's middle each of its pieces starts
    let pieces = stroke.pieces();
    let mut along = Vec::with_capacity(pieces.len() + 1);
    along.push(0.0);
    for (a, b) in pieces {
        along.push(along.last().copied().unwrap_or(0.0) + a.distance(*b));
    }
    let length = along.last().copied().unwrap_or(0.0);
    // the purlins' middles, `pitch` apart from half a bar in; none where no pane fits between the feet
    let purlins = (length >= (2 * bar + 1) as f64).then(|| {
        let count = panes(length - bar as f64, (glass.pane + bar) as f64, bar as f64);
        (count, (length - bar as f64) / count as f64)
    });
    let in_purlin = |p: DVec3| {
        let Some((count, pitch)) = purlins else { return true };
        let hit = stroke.nearest(p);
        if hit.seg == usize::MAX {
            return false;
        }
        let s = along[hit.seg] + hit.t * (along[hit.seg + 1] - along[hit.seg]) - half_bar;
        let k = (s / pitch).round().clamp(0.0, count as f64);
        (s - k * pitch).abs() <= half_bar
    };
    let ribs = bars(depth, bar, glass.pane).map_or_else(|| vec![false; depth.max(0) as usize], |_| barred(depth, bar, glass.pane));
    let full = |p: DVec3| stroke.eval(p);
    let sheet = |p: DVec3| full(p).max(stroke.nearest(p).d - half_pane);
    // Which of a cell's 64 samples and 8 corners each of the outline's 16
    // samples and 4 corners is, for this axis: a sample of the slab is
    // the sample of the outline it lies over.
    let sample_of: [usize; 64] = std::array::from_fn(|s| {
        let at = [s % K, s / K % K, s / (K * K)];
        at[ua] + K * at[va]
    });
    let corner_of: [usize; 8] = std::array::from_fn(|c| {
        let at = [c & 1, c >> 1 & 1, c >> 2];
        at[ua] + 2 * at[va]
    });
    let (nu, nv) = ((max[0] - min[0]).max(0) as usize, (max[1] - min[1]).max(0) as usize);
    // each cell of the outline as frame and as glass, and whether a purlin is there
    let outline: Vec<([Option<Choice>; 2], bool)> = (0..nu * nv)
        .map(|i| {
            let cell = DVec3::new((min[0] + (i % nu) as i32) as f64, (min[1] + (i / nu) as i32) as f64, 0.0);
            let fitted = |f: &dyn Fn(DVec3) -> f64| {
                let corner: [f64; 4] = std::array::from_fn(|c| f(cell + DVec3::new((c & 1) as f64, (c >> 1) as f64, 0.0)));
                if corner.iter().all(|&v| v > CELL_REACH) {
                    return None;
                }
                if corner.iter().all(|&v| v < -CELL_REACH) {
                    return Some(Choice::WHOLE);
                }
                let flat: [bool; 16] = std::array::from_fn(|s| f(cell + DVec3::new((s % K) as f64 + 0.5, (s / K) as f64 + 0.5, 0.0) / K as f64) < 0.0);
                let bits = (0..64).fold(0u64, |bits, s| bits | (flat[sample_of[s]] as u64) << s);
                let corners = (0..8).fold(0u8, |m, c| m | ((corner[corner_of[c]] <= 0.0) as u8) << c);
                Some(Choice::of(bits, corners, spec.wedges))
            };
            ([fitted(&full), fitted(&sheet)], in_purlin(cell + DVec3::new(0.5, 0.5, 0.0)))
        })
        .collect();
    let mut low = [0; 3];
    let mut n = [0; 3];
    (low[ua], low[va], low[axis]) = (min[0], min[1], w0);
    (n[ua], n[va], n[axis]) = (nu, nv, depth.max(0) as usize);
    let mut laid = Laid::new(low, n)?;
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let at = [x, y, z];
                let ([as_frame, as_pane], purlin) = outline[at[ua] + nu * at[va]];
                let frame = purlin || ribs[at[axis]];
                if let Some(choice) = if frame { as_frame } else { as_pane } {
                    let index = laid.index(at);
                    laid.put(index, choice, !frame);
                }
            }
        }
    }
    Some(laid)
}

/// How a dome's frame is laid out over its surface: where the bars are,
/// as the distance from any place to the middle of the nearest bar.
enum Lattice {
    /// Hexagons and twelve pentagons: the cells of the points of an
    /// icosahedron whose triangles are each cut into `frequency` squared
    /// smaller ones, pushed out onto the sphere. This is the geodesic
    /// sphere's own layout: a point where five triangles meet (one of the
    /// icosahedron's twelve corners) has a pentagon round it, and every
    /// other point six, a hexagon. Its cells are the places nearer that
    /// point than any other (its Voronoi cells), so a bar is where two
    /// points are equally near.
    /// https://en.wikipedia.org/wiki/Geodesic_polyhedron
    /// https://en.wikipedia.org/wiki/Goldberg_polyhedron
    Hexagons(Sites),
    /// Octagons with small squares between them: each face of a cube, its
    /// corners pushed out onto the sphere, cut into `across` by `across`
    /// cells of equal angle, each cell an octagon and each place where
    /// four meet a square turned on its corner (the truncated square
    /// tiling). Where three faces of the cube meet the square is a
    /// triangle, eight in all. `across` is odd, so that an octagon crowns
    /// the dome.
    /// https://en.wikipedia.org/wiki/Truncated_square_tiling
    Octagons { across: usize },
}

impl Lattice {
    /// The lattice for a sphere of `radius` with panes about `pane` across
    /// and bars `bar` wide, `corners` choosing which; `None` where even the
    /// fewest panes it can have would be narrower than [`LEAST_PANE`], and
    /// the dome is then plain glass.
    ///
    /// A hexagon's middle is one edge of the small triangles from the next,
    /// and an icosahedron's edge spans an angle of arctan 2 (63.4 degrees)
    /// at its middle, so at frequency `f` the middles are `radius *
    /// atan(2) / f` apart over the surface, which is a pane and a bar. An
    /// octagon's are a quarter turn over the number across.
    fn new(radius: f64, pane: i32, bar: f64, corners: i32) -> Option<Lattice> {
        let span = if corners == 8 { std::f64::consts::FRAC_PI_2 } else { 2f64.atan() } * radius;
        let most = if corners == 8 { MOST_FACE_CELLS } else { MOST_FREQUENCY };
        // (the fewest panes are one to an icosahedron's edge or a cube's face)
        if span - bar < LEAST_PANE as f64 {
            return None;
        }
        let count = panes(span, pane as f64 + bar, bar).min(most);
        Some(if corners == 8 {
            // (odd: the next odd number up from an even one, unless that is past the bound)
            let across = if count % 2 == 1 { count } else if count < most { count + 1 } else { count - 1 };
            Lattice::Octagons { across: across.max(1) }
        } else {
            Lattice::Hexagons(Sites::new(count))
        })
    }

    /// How far `q`, a place measured from the dome's middle, is from the
    /// middle of the nearest bar, in cells.
    fn distance(&self, q: DVec3) -> f64 {
        match self {
            Lattice::Hexagons(sites) => sites.distance(q),
            Lattice::Octagons { across } => octagon_distance(q, *across),
        }
    }
}

/// The points of a geodesic sphere of some frequency, on the unit sphere,
/// filed in a grid of buckets so that the few near any place are found
/// without looking at them all (as `sdf::PolyDist` files a path's pieces:
/// one flat list, indexed by bucket).
struct Sites {
    at: Vec<DVec3>,
    /// the side of a bucket, and how many there are along each axis of the cube about the sphere
    side: f64,
    dims: usize,
    /// bucket `b` holds `items[start[b]..start[b + 1]]`
    start: Vec<u32>,
    items: Vec<u32>,
}

impl Sites {
    /// The points for `frequency`: 10 f^2 + 2 of them.
    ///
    /// The icosahedron is the one with corners at (0, ±1, ±φ) and the
    /// other two turns of those, turned about x so that one corner is
    /// straight up. A pentagon then crowns a dome, and the points are their
    /// own mirror image across x, exactly, since a turn about x leaves x
    /// alone. Each point is rounded to a fine grid once it is made, so that
    /// a point on the edge two triangles share is the same number from
    /// both, and the points are exactly mirror images of each other and
    /// not to within rounding.
    fn new(frequency: usize) -> Sites {
        let f = frequency.max(1);
        let phi = (1.0 + 5f64.sqrt()) / 2.0;
        let mut corners = Vec::with_capacity(12);
        for a in [-1.0, 1.0] {
            for b in [-phi, phi] {
                corners.extend([DVec3::new(0.0, a, b), DVec3::new(a, b, 0.0), DVec3::new(b, 0.0, a)]);
            }
        }
        let (sin, cos) = (1.0 / phi).atan().sin_cos();
        let corners: Vec<DVec3> = corners.into_iter().map(|v| DVec3::new(v.x, v.y * cos - v.z * sin, v.y * sin + v.z * cos).normalize()).collect();
        // (neighbouring corners of an icosahedron are 63 degrees apart, and the rest 117 or 180)
        let next = |i: usize, j: usize| corners[i].dot(corners[j]) > 0.0;
        const FINE: f64 = (1u64 << 30) as f64;
        let key = |v: DVec3| v.to_array().map(|c| (c * FINE).round() as i64);
        let mut found: HashMap<[i64; 3], ()> = HashMap::new();
        for i in 0..12 {
            for j in i + 1..12 {
                for k in j + 1..12 {
                    if !(next(i, j) && next(j, k) && next(i, k)) {
                        continue;
                    }
                    let (a, b, c) = (corners[i], corners[j], corners[k]);
                    for u in 0..=f {
                        for v in 0..=f - u {
                            let w = f - u - v;
                            found.insert(key((a * w as f64 + b * u as f64 + c * v as f64).normalize()), ());
                        }
                    }
                }
            }
        }
        // (in a fixed order, which a map does not keep)
        let mut keys: Vec<[i64; 3]> = found.into_keys().collect();
        keys.sort_unstable();
        let at: Vec<DVec3> = keys.into_iter().map(|k| DVec3::new(k[0] as f64, k[1] as f64, k[2] as f64) / FINE).collect();
        // A bucket's side is 1.8 times the distance between neighbouring
        // points, so the 27 buckets round any place hold every point within
        // that of it: the nearest point (at most 0.6 of the distance off)
        // and all of its neighbours (1.15 from it).
        let side = 1.8 * 2f64.atan() / f as f64;
        let dims = (2.0 / side).ceil() as usize + 1;
        let bucket = |v: DVec3| v.to_array().map(|c| (((c + 1.0) / side).floor().max(0.0) as usize).min(dims - 1));
        let index = |b: [usize; 3]| b[0] + dims * (b[1] + dims * b[2]);
        let mut start = vec![0u32; dims * dims * dims + 1];
        for v in &at {
            start[index(bucket(*v)) + 1] += 1;
        }
        for b in 1..start.len() {
            start[b] += start[b - 1];
        }
        let mut items = vec![0u32; at.len()];
        let mut next_free = start.clone();
        for (i, v) in at.iter().enumerate() {
            let b = index(bucket(*v));
            items[next_free[b] as usize] = i as u32;
            next_free[b] += 1;
        }
        Sites { at, side, dims, start, items }
    }

    /// Each point that may be near `q`: those in the bucket of the place
    /// on the unit sphere in its direction and the 26 round it.
    fn each_near(&self, q: DVec3, mut visit: impl FnMut(DVec3)) {
        let u = q.normalize_or_zero();
        let b = u.to_array().map(|c| (((c + 1.0) / self.side).floor().max(0.0) as usize).min(self.dims - 1));
        let (from, to) = (b.map(|c| c.saturating_sub(1)), b.map(|c| (c + 2).min(self.dims)));
        for z in from[2]..to[2] {
            for y in from[1]..to[1] {
                for x in from[0]..to[0] {
                    let bucket = x + self.dims * (y + self.dims * z);
                    for &i in &self.items[self.start[bucket] as usize..self.start[bucket + 1] as usize] {
                        visit(self.at[i as usize]);
                    }
                }
            }
        }
    }

    /// How far `q` is from the nearest bar: from the nearest plane halfway
    /// between its nearest point `a` and another `b`. The points are all one
    /// distance from the middle, so that plane passes through the middle,
    /// square to `a - b`, and the distance is `q . (a - b) / |a - b|`: a
    /// true distance in cells, at any distance from the middle. The least
    /// over every `b` is the distance to the edge of `a`'s cell.
    ///
    /// Two passes over the few points near, and no list of them kept: this
    /// is asked once for every cell of a dome's wall, and a list would be an
    /// allocation each time.
    fn distance(&self, q: DVec3) -> f64 {
        let (mut a, mut most) = (None, f64::NEG_INFINITY);
        self.each_near(q, |v| {
            if q.dot(v) > most {
                (a, most) = (Some(v), q.dot(v));
            }
        });
        let Some(a) = a else { return 0.0 };
        let mut least = f64::INFINITY;
        self.each_near(q, |b| {
            if b != a {
                least = least.min(q.dot(a - b) / (a - b).length());
            }
        });
        least.max(0.0)
    }
}

/// How far `q` is from the middle of the nearest bar of the octagon
/// lattice with `across` cells along each face of its cube, in cells.
///
/// The face is the one `q` points through (its largest coordinate), and
/// the place on it is measured as two angles from the face's middle, each
/// over the angle of one cell: so an octagon's middle is at whole numbers
/// (`across` being odd) and the lines between cells at halves. Within a
/// cell, the bars are the sides of the square turned on its corner at each
/// corner of the cell, reaching `k` along the cell's sides, and the cell's
/// sides between those squares. `k` is 1 / (2 + √2) of a cell, which makes
/// the octagon's eight sides equal.
fn octagon_distance(q: DVec3, across: usize) -> f64 {
    let a = q.abs();
    let k = if a.z >= a.x && a.z >= a.y { 2 } else if a.y >= a.x { 1 } else { 0 };
    let (i, j) = ((k + 1) % 3, (k + 2) % 3);
    let step = std::f64::consts::FRAC_PI_2 / across as f64;
    // (from the nearest cell's middle, in cells: odd under a mirror, since `round` is)
    let off = |c: f64| {
        let x = (c / a[k]).atan() / step;
        0.5 - (x - x.round()).abs()
    };
    let (dx, dy) = (off(q[i]), off(q[j]));
    let corner = 1.0 / (2.0 + 2f64.sqrt());
    let to_square = ((dx + dy) - corner).abs() / 2f64.sqrt();
    let to_side_x = if dy >= corner { dx } else { dx.hypot(corner - dy) };
    let to_side_y = if dx >= corner { dy } else { dy.hypot(corner - dx) };
    to_square.min(to_side_x).min(to_side_y) * step * q.length()
}

/// A sphere, a dome or a segment glazed (see the module's notes).
///
/// The wall is the shell `thick` through inside the sphere's surface,
/// whether the sphere is solid or hollow: glass is a wall, and a solid
/// ball with a glass skin would be a ball. A bar is a strip of the whole
/// wall within half a bar of a line of the lattice, and a pane the sheet
/// [`CURVED_PANE`] thick at the middle of the wall between. The flat face
/// of a dome or a segment has a bar along its rim, a bar wide, as a
/// greenhouse dome stands on a ring.
///
/// An ellipsoid is laid out as the sphere of its shortest radius squashed
/// to it, so its bars are wider along its longer axes, in proportion.
fn sphere(spec: &Spec, glass: Glass, threads: Threads) -> Option<Laid> {
    let middle = *spec.points.first()?;
    let radii = spec.stretch.max(DVec3::splat(0.05)) * spec.radius;
    let shortest = radii.min_element();
    // (the flat cuts on lattice planes, as the plain dome's are: a cut through the middle of a row of cells goes to the face above it; see `fit_round`)
    let plane = |z: f64| (z + 0.5).floor();
    let (lo, hi) = spec.cut.map_or((f64::NEG_INFINITY, f64::INFINITY), |(lo, hi)| (plane(middle.z + lo), plane(middle.z + hi)));
    let wall = spec.thick.clamp(1.0, shortest);
    let bar = glass.frame.max(CURVED_FRAME) as f64;
    let lattice = Lattice::new(shortest, glass.pane, bar, glass.corners);
    // (with no frame but the rim, the glass is the whole wall: a bubble)
    let half_pane = if lattice.is_some() { (CURVED_PANE / 2.0).min(wall / 2.0) } else { wall };
    let squash = DVec3::splat(shortest) / radii;
    // how far outside the ellipsoid of these radii a place is, never more than it really is
    let outside = |q: DVec3, r: DVec3| if r.min_element() > 0.0 { ((q / r).length() - 1.0) * r.min_element() } else { f64::INFINITY };
    let inner = radii - wall;
    let mid = radii - wall / 2.0;
    let full = move |p: DVec3| {
        let q = p - middle;
        outside(q, radii).max(-outside(q, inner)).max(lo - p.z).max(p.z - hi)
    };
    let sheet = move |p: DVec3| full(p).max(outside(p - middle, mid).abs() - half_pane);
    let in_bar = |p: DVec3| p.z - lo < bar || hi - p.z < bar || lattice.as_ref().is_some_and(|lattice| lattice.distance((p - middle) * squash) <= bar / 2.0);
    let mut low = (middle - radii).floor().to_array().map(|v| v as i32);
    let mut high = (middle + radii).ceil().to_array().map(|v| v as i32);
    if lo.is_finite() {
        low[2] = low[2].max(lo.floor() as i32);
    }
    if hi.is_finite() {
        high[2] = high[2].min(hi.ceil() as i32);
    }
    let n = [0, 1, 2].map(|k| (high[k] - low[k]).max(0) as usize);
    let wedges = spec.wedges;
    // (made first: a box too large to keep is refused before any of it is fitted)
    let mut laid = Laid::new(low, n)?;
    // A layer at a time on as many threads as are worth it: each cell
    // depends on nothing but itself, and the layers come back in order.
    let layers = threads.map(n[2], (8_000 / (n[0] * n[1]).max(1)).max(1), |z| {
        let mut cells = Vec::new();
        for y in 0..n[1] {
            for x in 0..n[0] {
                let cell = DVec3::new((low[0] + x as i32) as f64, (low[1] + y as i32) as f64, (low[2] + z as i32) as f64);
                let centre = cell + DVec3::splat(0.5);
                // (the wall's own distance first: most of the box is far from it)
                if full(centre) > CELL_REACH {
                    continue;
                }
                let frame = in_bar(centre);
                let choice = if frame { Choice::fitted(&full, cell, wedges) } else { Choice::fitted(&sheet, cell, wedges) };
                if let Some(choice) = choice {
                    cells.push((x + n[0] * y, choice, !frame));
                }
            }
        }
        cells
    });
    for (z, cells) in layers.into_iter().enumerate() {
        for (at, choice, pane) in cells {
            laid.put(at + n[0] * n[1] * z, choice, pane);
        }
    }
    Some(laid)
}

#[cfg(test)]
mod tests;
