//! Glass: a form glazed as panes of the game's glass held in a frame.
//!
//! Four forms take it, each in the way its own kind of building is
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
//!   both ways. A box with room inside is glazed on its four walls and its
//!   roof, and stands on a floor of frame; a solid box, or one too thin to
//!   have a room in it, is one window through its shortest length;
//! - a circle is a round window: a rim, rings, spokes between them and a
//!   boss at the middle, after the user's own round window.
//!
//! In every form the frame is the form's whole wall, and the pane is a
//! thinner sheet at the middle of the wall, so the frame stands proud of
//! the glass on both faces, as a real glazing bar does. The user's own
//! greenhouse (`docs/plan/glass.md`) has the pane a microbrick thick in a
//! frame two to four deep.
//!
//! A bar is either a post or a rail, each with a width of its own, and the
//! panes have a width and a height: posts are the upright bars, so the
//! panes' width is the space between two posts, and rails are the bars
//! across, so their height is the space between two rails.
//!
//! Unlike the tile patterns of [`crate::pattern`], which colour a form's
//! bricks and leave it as it was fitted, glass decides which bricks there
//! are: a pane is thinner than the frame round it, so the bricks of the
//! plain form cannot be kept and coloured. The form is fitted cell by cell
//! against one solid, the bars' part of the wall together with the sheet
//! of glass, with the shapes and the scoring `fit_volume` uses, so the
//! sides of a bar slope with ramps and corner pieces as any surface does.
//! Each cell holds one brick, and that brick is frame or glass by which of
//! the two fills more of its cell. The cells are then joined into bricks,
//! frame with frame and glass with glass, so that no brick is half glass.
//!
//! A sphere, an arch or a circle glazed this way is fitted cell by cell,
//! and not by the fitters that lay the plain form as long facets
//! (`fit_round`, `fit_planar`): a bar crosses such a facet at any angle,
//! and a facet cannot be half frame. Ramps are still stretched over the
//! gentle slope at the top of a dome, as `fit_volume` stretches them.

use crate::fit_volume::{drop_spikes, merge, patterns, stretch_ramps, K};
use crate::par::Threads;
use crate::sdf::{Region, Stroke};
use crate::shapes::{least_unshared, CUBE};
use crate::spec::{plane_axes, Built, Form, Solid, Spec};
use glam::{DVec2, DVec3};
use std::collections::HashMap;

/// How a form is glazed: the settings a form carries for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glass {
    /// About how wide a pane is, in microbricks: the glass between two
    /// posts. Along a box's length and breadth, along an arch's depth,
    /// across a dome's panes, and round a circle's rings.
    pub width: i32,
    /// About how tall a pane is: the glass between two rails. Up a box's
    /// walls, along an arch's curve, and from one ring of a circle to the
    /// next. A dome's panes are as wide as they are tall, and take the
    /// width.
    pub height: i32,
    /// How wide an upright bar is, in microbricks: a box's posts, an
    /// arch's ribs, a dome's bars and a circle's spokes.
    pub post: i32,
    /// How wide a bar across is: a box's rails, an arch's purlins, the rim
    /// of a dome, and a circle's rings and rim.
    pub rail: i32,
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
/// The narrowest bar that runs at an angle to the grid: a dome's, an
/// arch's purlins, a circle's rings and spokes. A band of cells whose
/// middles lie within half a bar of a line is unbroken only if it is at
/// least the cell's own width measured across the line, which is up to
/// the square root of 2 at 45 degrees. A bar of 1 there falls apart into
/// single cells touching at their corners.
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
    /// How a form is glazed when glass is first chosen. Panes 16 each way,
    /// a little over half the 30 by 18 of the user's greenhouse, so that a
    /// dome of radius 30 has some forty of them; posts and rails 2 wide;
    /// hexagons; and 80% see-through.
    pub const USUAL: Glass = Glass { width: 16, height: 16, post: 2, rail: 2, corners: 6, clear: 80 };

    /// Each setting brought within what it may be: the corners to 6 or 8,
    /// whichever is nearer.
    pub fn clamped(self) -> Glass {
        let pane = |v: i32| v.clamp(LEAST_PANE, MOST_PANE);
        let bar = |v: i32| v.clamp(LEAST_FRAME, MOST_FRAME);
        Glass { width: pane(self.width), height: pane(self.height), post: bar(self.post), rail: bar(self.rail), corners: if self.corners >= 7 { 8 } else { 6 }, clear: self.clear.clamp(0, 100) }
    }
}

/// Whether the game's glass is more see-through at a higher intensity.
///
/// A brick's material has an intensity from 0 to 10 (`brdb`'s
/// `material_intensity`), and what it does to glass is written nowhere
/// the editor's authors have found. The user, who has seen it in the game,
/// says 0 is fully opaque and 10 fully transparent (2026-11-18): `true`.
/// This one constant turns the slider round if that is ever found to be
/// otherwise, and the test `transparency_maps_to_intensity` says which way
/// it runs.
pub const CLEARER_AT_HIGHER: bool = true;

/// The intensity a pane's glass is written with for a transparency of
/// `clear` percent: the nearest tenth, counted from the clear end. With
/// [`CLEARER_AT_HIGHER`] true, 100% is 10, 80% is 8 and 0% is 0.
pub fn intensity(clear: i32) -> u8 {
    let clear = clear.clamp(0, 100);
    let towards = if CLEARER_AT_HIGHER { clear } else { 100 - clear };
    // (whole numbers, halves rounded up: 75% is 8 and not 7.5)
    ((towards + 5) / 10) as u8
}

/// Whether a form is one glass is laid on: a sphere (a dome, a segment),
/// an arch, a box and a circle. Other forms take no notice of their glass.
pub fn suits(form: Form) -> bool {
    matches!(form, Form::Sphere | Form::Arch(_) | Form::Cube | Form::Circle)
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

/// How far from the side of a bar a cell's middle must be for the bar to
/// be all through the cell or nowhere in it. Half the cell's diagonal, and
/// a little more: the distance to a bar is a true distance on a sphere,
/// but along an arch's curve or round an octagon's cell it is measured
/// over the surface, which on the inside of a curve stretches it a little.
const BAR_REACH: f64 = 1.0;

/// How the side of a bar is fitted: [`BAR_REACH`], so that a cell near it
/// is fitted against frame and glass together (see [`Cell::met`]). At 0,
/// every cell is told frame or glass by its middle alone and fitted whole
/// to its part, which is how glass was first laid, with the side of a bar
/// a staircase of whole cells: kept so that the two can be measured
/// against each other (the test `how_much_frame`).
#[derive(Clone, Copy)]
struct Sides(f64);

/// A form glazed: its bricks, frame and pane told apart in `shades`.
/// `None` where the form is not one that is glazed, or is one in a shape
/// glass is not laid on (a filled or round arch, a round tube, a box with
/// points added), which is then built plain. So is a form whose box is
/// more than [`crate::spec::MAX_CELLS`] cells: glass keeps three bytes for
/// every cell of the box, as `fit_volume` keeps one, and is held to the
/// same bound.
///
/// `spec` is the form as the lattice has it (snapped, at brick size 1),
/// and `solid` and `path` are what `spec::solid` made of it.
pub(crate) fn fit(spec: &Spec, solid: &Solid, path: &[DVec3], threads: Threads) -> Option<Built> {
    let laid = lay(spec, solid, threads)?;
    let mut built = laid.finish(spec.wedges, spec.max_ext.max(1) as usize, threads);
    built.path = path.to_vec();
    Some(built)
}

/// The cells of a glazed form, fitted and told frame or glass (see [`fit`]).
fn lay(spec: &Spec, solid: &Solid, threads: Threads) -> Option<Laid> {
    let glass = spec.glass?.clamped();
    match (spec.form, solid) {
        (Form::Sphere, _) => sphere(spec, glass, threads),
        (Form::Arch(_), Solid::Flat { region: Region::Stroke(stroke), axis, min, max, w0, depth }) => arch(spec, glass, stroke, *axis, Flat { min: *min, max: *max, w0: *w0, depth: *depth }),
        (Form::Circle, Solid::Flat { region, axis, min, max, w0, depth }) => circle(spec, glass, region, *axis, Flat { min: *min, max: *max, w0: *w0, depth: *depth }),
        (Form::Cube, _) if spec.pulls.is_empty() => cube(spec, glass),
        _ => None,
    }
}

/// The best unit brick for one cell, as `fit_volume` chooses it.
#[derive(Clone, Copy)]
struct Choice {
    mask: u8,
    /// the solid's samples in the cell, where the surface crosses it
    bits: Option<u64>,
    /// how many of the cell's samples the solid fills, how many the brick
    /// gets wrong, and how many are the frame's (for measuring)
    inside: u32,
    wrong: u32,
    framed: u32,
}

impl Choice {
    const WHOLE: Choice = Choice { mask: CUBE, bits: None, inside: (K * K * K) as u32, wrong: 0, framed: 0 };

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
        Choice { mask, bits: Some(bits), inside: bits.count_ones(), wrong: (bits ^ pattern).count_ones(), framed: 0 }
    }

    /// This choice with `framed` of its samples the frame's.
    fn framed(self, framed: u32) -> Choice {
        Choice { framed, ..self }
    }
}

/// Where one cell's samples are: the cell's 64 sample points and 8
/// corners, as `fit_volume` places them. For a cell of a flat outline
/// pushed through a depth (an arch, a circle), the points are those of
/// the outline's cell that each sample lies over, in the plane of the
/// outline, so the outline is fitted once for every cell along the depth.
struct Cell {
    point: [DVec3; 64],
    corner: [DVec3; 8],
    middle: DVec3,
}

impl Cell {
    /// The cell whose low corner is `low`.
    fn at(low: DVec3) -> Cell {
        let k = K as f64;
        Cell {
            point: std::array::from_fn(|s| low + DVec3::new((s % K) as f64 + 0.5, (s / K % K) as f64 + 0.5, (s / (K * K)) as f64 + 0.5) / k),
            corner: std::array::from_fn(|c| low + DVec3::new((c & 1) as f64, (c >> 1 & 1) as f64, (c >> 2) as f64)),
            middle: low + DVec3::splat(0.5),
        }
    }

    /// The cell of a flat outline whose low corner is `low` (in the
    /// outline's plane, `z` 0), as a cell of the slab it is pushed into
    /// across `axis`: each of the slab's samples and corners is the point
    /// of the outline it lies over.
    fn over(low: DVec2, axis: usize) -> Cell {
        let (ua, va) = plane_axes(axis);
        let k = K as f64;
        // (a sample's or a corner's place in the slab's cell, as a place in the outline's)
        let sample = |at: [usize; 3]| DVec3::new(low.x + (at[ua] as f64 + 0.5) / k, low.y + (at[va] as f64 + 0.5) / k, 0.0);
        let corner = |at: [usize; 3]| DVec3::new(low.x + at[ua] as f64, low.y + at[va] as f64, 0.0);
        Cell {
            point: std::array::from_fn(|s| sample([s % K, s / K % K, s / (K * K)])),
            corner: std::array::from_fn(|c| corner([c & 1, c >> 1 & 1, c >> 2])),
            middle: DVec3::new(low.x + 0.5, low.y + 0.5, 0.0),
        }
    }

    /// The cell fitted against the solid `f` (negative inside); `None`
    /// where the solid does not reach it.
    fn fitted(&self, f: &impl Fn(DVec3) -> f64, wedges: bool) -> Option<Choice> {
        let corner = self.corner.map(f);
        if corner.iter().all(|&v| v > CELL_REACH) {
            return None;
        }
        if corner.iter().all(|&v| v < -CELL_REACH) {
            return Some(Choice::WHOLE);
        }
        // (strictly inside, as `fit_volume` samples)
        let bits = (0..64).fold(0u64, |bits, s| bits | ((f(self.point[s]) < 0.0) as u64) << s);
        let corners = (0..8).fold(0u8, |m, c| m | ((corner[c] <= 0.0) as u8) << c);
        Some(Choice::of(bits, corners, wedges))
    }

    /// The cell fitted where frame and glass meet, and which of them it is
    /// (`true` for glass).
    ///
    /// `wall` is the frame's wall, `sheet` the glass's sheet, and `bar`
    /// how far a place is outside the bars (negative inside). The frame is
    /// the wall where the bars are, and the glass the sheet where they are
    /// not. A cell well inside a bar is the wall's, and one well clear of
    /// every bar the sheet's, each fitted as it was. A cell near the side
    /// of a bar is fitted against the frame and the glass together, so the
    /// bar's side is fitted as any surface is, with ramps and corner pieces
    /// where it runs at an angle to the grid; and the cell is whichever of
    /// the two fills more of it. Told by its middle alone, as it once was,
    /// a cell was all frame or all glass to the whole depth of the wall,
    /// and the side of a bar was a staircase of whole cells.
    ///
    /// The two together are one solid with no seam between frame and
    /// glass, so no hole is left between a bar and its pane. Where each
    /// cell takes the part that fills more of it, the frame has as many
    /// cells as the bars fill, on average, and a bar is no wider than it was.
    fn met(&self, wall: &impl Fn(DVec3) -> f64, sheet: &impl Fn(DVec3) -> f64, bar: &impl Fn(DVec3) -> f64, sides: Sides, wedges: bool) -> Option<(Choice, bool)> {
        let at_middle = bar(self.middle);
        if at_middle < -sides.0 || (sides.0 == 0.0 && at_middle <= 0.0) {
            return self.fitted(wall, wedges).map(|c| (c.framed(c.inside), false));
        }
        if at_middle > sides.0 {
            return self.fitted(sheet, wedges).map(|c| (c, true));
        }
        let frame = |p: DVec3| wall(p).max(bar(p));
        let glass = |p: DVec3| sheet(p).max(-bar(p));
        let both = |p: DVec3| frame(p).min(glass(p));
        let corner = self.corner.map(both);
        if corner.iter().all(|&v| v > CELL_REACH) {
            return None;
        }
        let (mut bits, mut framed, mut glazed) = (0u64, 0u32, 0u32);
        for (s, p) in self.point.iter().enumerate() {
            let (f, g) = (frame(*p) < 0.0, glass(*p) < 0.0);
            bits |= ((f || g) as u64) << s;
            framed += f as u32;
            glazed += g as u32;
        }
        let corners = (0..8).fold(0u8, |m, c| m | ((corner[c] <= 0.0) as u8) << c);
        let choice = Choice::of(bits, corners, wedges).framed(framed);
        // (as many of each: the middle decides)
        Some((choice, glazed > framed || (glazed == framed && at_middle > 0.0)))
    }
}

/// Where a flat outline pushed through a depth lies: its outline's cells
/// `min..max` in the plane across `axis`, and cells `w0..w0 + depth`
/// along the axis (`Solid::Flat`'s own).
#[derive(Clone, Copy)]
struct Flat {
    min: [i32; 2],
    max: [i32; 2],
    w0: i32,
    depth: i32,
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
    /// how many samples are the frame's: the frame's volume as it would be
    /// built exactly, to measure the bricks' against
    framed: u64,
}

impl Laid {
    /// `None` for a box of more than [`crate::spec::MAX_CELLS`] cells.
    fn new(min: [i32; 3], n: [usize; 3]) -> Option<Laid> {
        let cells = n[0].checked_mul(n[1])?.checked_mul(n[2])?;
        (cells as i64 <= crate::spec::MAX_CELLS).then(|| Laid { min, n, shape: vec![0; cells], pane: vec![false; cells], sampled: Vec::new(), inside: 0, wrong: 0, framed: 0 })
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
        self.framed += choice.framed as u64;
    }

    /// The cells as bricks: spikes taken off and ramps stretched over the
    /// whole, as `fit_volume` does, and then the frame's cells and the
    /// glass's joined each among themselves, so that no brick is part
    /// frame and part glass. A stretched ramp takes the part its middle
    /// cell is.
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

/// The middles of the bars along a length `len`, `bar` wide, with panes
/// about `pane` between them and one bar at each end: the first and the
/// last are `bar / 2` in from the ends. A curve's bars (an arch's
/// purlins, a circle's rings), which are not on the lattice and so are
/// placed where they fall.
fn middles(len: f64, bar: f64, pane: f64) -> Vec<f64> {
    if len < 2.0 * bar + 1.0 {
        return vec![len / 2.0];
    }
    let count = panes(len - bar, pane + bar, bar);
    let pitch = (len - bar) / count as f64;
    (0..=count).map(|k| bar / 2.0 + k as f64 * pitch).collect()
}

/// How far `at` is from the nearest of `middles` (sorted), or infinitely
/// far where there are none.
fn from_nearest(middles: &[f64], at: f64) -> f64 {
    let after = middles.partition_point(|m| *m < at);
    let before = after.checked_sub(1).map_or(f64::INFINITY, |k| at - middles[k]);
    before.min(middles.get(after).map_or(f64::INFINITY, |m| m - at))
}

/// A box glazed: each face a window grid (see the module's notes).
///
/// Every cell is whole, since a box's faces lie on the lattice and its
/// bars along them, so nothing here is sampled and nothing needs sloping:
/// a cell of the box's wall is frame or pane or empty by where it is.
///
/// A box with room for a hollow inside it (its walls `thick` through, and
/// more than twice that along every side) is glazed on its four walls and
/// its roof, each wall a frame `thick` deep with its pane at the middle
/// of that depth, and stands on a floor of frame: a greenhouse stands on
/// solid ground, not on glass. A cell in two walls at once is along an
/// edge of the box, and is frame. Any other box is one window through its
/// shortest length, as the plain cube lays a pattern through it: the frame
/// round its face and the bars across it are the box's whole depth, and
/// the pane is at the middle.
///
/// Along x and y the bars are posts, with panes the glass's width between
/// them, and along z they are rails, with panes its height: a wall's panes
/// are as wide and as tall as asked, and a roof's are the width both ways.
/// Every face counts its bars along an axis from the same length, so the
/// bars of two faces meet at the edge they share.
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
    let across: [Vec<bool>; 3] = std::array::from_fn(|k| if k == 2 { barred(len[k], glass.rail, glass.height) } else { barred(len[k], glass.post, glass.width) });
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
                        // (the floor: low along z)
                        (Some(2), None) if o[2] < wall => (None, wall),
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
                    laid.put(index, Choice { framed: if frame { 64 } else { 0 }, ..Choice::WHOLE }, pane);
                }
            }
        }
    }
    Some(laid)
}

/// The cells of a flat outline pushed through a depth, glazed: each cell
/// of the outline fitted once for each of the ways a slice of the depth
/// may have it (`ways`, which gives the choice and whether it is glass),
/// and each slice taking one of them for each cell (`which`, from the
/// slice's place along the depth).
///
/// An arch and a circle are the same outline in every slice along their
/// axis, so the outline's cells are fitted once each, and a form a hundred
/// deep costs no more to fit than one slice of it.
fn pushed<const WAYS: usize>(axis: usize, flat: Flat, ways: impl Fn(&Cell) -> [Option<(Choice, bool)>; WAYS], which: impl Fn(usize) -> usize) -> Option<Laid> {
    let (ua, va) = plane_axes(axis);
    let (nu, nv) = ((flat.max[0] - flat.min[0]).max(0) as usize, (flat.max[1] - flat.min[1]).max(0) as usize);
    let mut low = [0; 3];
    let mut n = [0; 3];
    (low[ua], low[va], low[axis]) = (flat.min[0], flat.min[1], flat.w0);
    (n[ua], n[va], n[axis]) = (nu, nv, flat.depth.max(0) as usize);
    let mut laid = Laid::new(low, n)?;
    let outline: Vec<[Option<(Choice, bool)>; WAYS]> = (0..nu * nv).map(|i| ways(&Cell::over(DVec2::new((flat.min[0] + (i % nu) as i32) as f64, (flat.min[1] + (i / nu) as i32) as f64), axis))).collect();
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let at = [x, y, z];
                if let Some((choice, pane)) = outline[at[ua] + nu * at[va]][which(at[axis])] {
                    let index = laid.index(at);
                    laid.put(index, choice, pane);
                }
            }
        }
    }
    Some(laid)
}

/// An arch glazed as a greenhouse (see the module's notes).
///
/// The arch is the flat band `spec::planar` made of it: `stroke` across
/// `axis`, filling `flat`. The purlins (rails) are bars across the band at
/// even steps of length along it, measured along the band's middle, one at
/// each foot; the ribs (posts) are slices of the whole band at even steps
/// along its depth, one at each end. Where the arch is too shallow for a
/// pane between two ribs it has no ribs, and is glazed along its curve
/// alone; where its band is too short for a pane between its feet, it is
/// frame.
///
/// A rib is the band's whole wall in its slices of the depth. Elsewhere a
/// cell is fitted where frame and glass meet (see [`Cell::met`]), so the
/// sides of a purlin slope as the band curves.
fn arch(spec: &Spec, glass: Glass, stroke: &Stroke, axis: usize, flat: Flat) -> Option<Laid> {
    let rail = glass.rail.max(CURVED_FRAME) as f64;
    let half_pane = (CURVED_PANE / 2.0).min(stroke.half());
    // how far along the band's middle each of its pieces starts
    let pieces = stroke.pieces();
    let mut along = Vec::with_capacity(pieces.len() + 1);
    along.push(0.0);
    for (a, b) in pieces {
        along.push(along.last().copied().unwrap_or(0.0) + a.distance(*b));
    }
    let length = along.last().copied().unwrap_or(0.0);
    // the purlins' middles; one bar the whole length where no pane fits between the feet
    let purlins = if length >= 2.0 * rail + 1.0 { middles(length, rail, glass.height as f64) } else { Vec::new() };
    let bar = |p: DVec3| {
        if purlins.is_empty() {
            return f64::NEG_INFINITY;
        }
        let hit = stroke.nearest(p);
        if hit.seg == usize::MAX {
            return f64::INFINITY;
        }
        let s = along[hit.seg] + hit.t * (along[hit.seg + 1] - along[hit.seg]);
        from_nearest(&purlins, s) - rail / 2.0
    };
    let ribs = bars(flat.depth, glass.post, glass.width).map_or_else(|| vec![false; flat.depth.max(0) as usize], |_| barred(flat.depth, glass.post, glass.width));
    let wall = |p: DVec3| stroke.eval(p);
    let sheet = |p: DVec3| wall(p).max(stroke.nearest(p).d - half_pane);
    let wedges = spec.wedges;
    pushed(axis, flat, |cell| [cell.fitted(&wall, wedges).map(|c| (c.framed(c.inside), false)), cell.met(&wall, &sheet, &bar, Sides(BAR_REACH), wedges)], |w| if ribs[w] { 0 } else { 1 })
}

/// A circle glazed as a round window, after the user's own: a rim round
/// its edge, a boss at its middle, rings between, and spokes from the
/// boss to the rim with the panes between them (see the module's notes).
///
/// The circle is the flat outline `spec::planar` made of it, a filled disc
/// or a ring, across `axis`, filling `flat`. The window's face is the
/// outline, and its depth the circle's Depth: the frame is the whole depth
/// and the pane at the middle of it, as a box's window is.
///
/// The rings are placed as a wall's rails are, from the boss (or a ring's
/// inner edge) to the rim, the glass's height apart. The spokes are posts,
/// a cross of four at the least, and between each pair of rings there are
/// as many as keep the panes about the glass's width round their outer
/// edge, doubled as often as that needs from the ring inside: so every
/// spoke runs on from the ring where it starts out to the rim, as a rose
/// window's tracery does, and the panes near the middle are not slivers.
///
/// Where a slice of the depth is the pane's, a cell is fitted where frame
/// and glass meet (see [`Cell::met`]); where it stands proud of the pane,
/// against the bars alone. The rings and spokes run at every angle to the
/// grid, and their sides slope with them.
fn circle(spec: &Spec, glass: Glass, region: &Region, axis: usize, flat: Flat) -> Option<Laid> {
    let (ua, va) = plane_axes(axis);
    let middle = *spec.points.first()?;
    let (post, rail) = (glass.post.max(CURVED_FRAME) as f64, glass.rail.max(CURVED_FRAME) as f64);
    // The middle as the outline has it. A band an even number of cells
    // wide is laid half a cell over towards the low side of both axes
    // (`spec::planar`), which no setting says: so the middle is whichever
    // of the point and the point moved so is the one the outline is the
    // mirror image of itself about.
    let point = DVec2::new(middle[ua], middle[va]);
    let reach = spec.radius * 0.7;
    let lopsided = |c: DVec2| (0..8).map(|k| f64::from(k) * std::f64::consts::FRAC_PI_4).map(|a| DVec2::from_angle(a) * reach).map(|d| (region.eval(c + d) - region.eval(c - d)).abs()).sum::<f64>();
    let centre = [point, point - DVec2::splat(0.5)].into_iter().min_by(|a, b| lopsided(*a).total_cmp(&lopsided(*b))).unwrap_or(point);
    // A spoke along an axis of the face is a whole number of cells wide:
    // with its edges half way through a row of cells, each of those cells
    // was half a spoke, fitted as a slanted piece, and the spoke had a seam
    // down each side. So a window whose middle is a cell's middle has odd
    // spokes, and one whose middle is a lattice point even ones; a width
    // asked for that is not is made one wider. The user's own round window
    // has spokes one cell wide, about a cell's middle.
    let on_cell = (centre.x - centre.x.floor() - 0.5).abs() < 0.25;
    let post = if (post as i32 % 2 == 1) == on_cell { post } else { post + 1.0 };
    // an ellipse as the circle of its shorter radius, squashed to it
    let stretch = DVec2::new(spec.stretch[ua], spec.stretch[va]).max(DVec2::splat(0.05));
    let squash = DVec2::splat(stretch.min_element()) / stretch;
    let radius = spec.radius * stretch.min_element();
    let filled = matches!(region, Region::Fill(_));
    // the glazed part: from the boss (a disc) or the ring's inside edge, to its outside edge
    let boss = if filled { post.max(2.0) } else { 0.0 };
    let (inner, outer) = if filled { (boss, radius) } else { ((radius - spec.thick / 2.0).max(0.0), radius + spec.thick / 2.0) };
    let rings: Vec<f64> = middles(outer - inner, rail, glass.height as f64).into_iter().map(|m| inner + m).collect();
    // spokes between each ring and the next: a cross at the least, doubled to keep the panes about their width
    let mut spokes = Vec::with_capacity(rings.len());
    let mut count = 4usize;
    for k in 0..rings.len().saturating_sub(1) {
        // (doubled while the panes round the outside of this band would still be three quarters of their width or more)
        let round = std::f64::consts::TAU * rings[k + 1];
        while round / (2 * count) as f64 >= 0.75 * (glass.width as f64 + post) && count < 1024 {
            count *= 2;
        }
        spokes.push(count);
    }
    // How far a place is outside every bar. Measured from the middle and
    // not from the outline, whose edge is a polygon a little off the
    // circle; and the angle is taken in the quarter of the face the place
    // is in, folded over both axes: the spokes are a multiple of four from
    // the first axis, so this is the same, and a place and its mirror image
    // are then the same numbers to the last digit, where an angle measured
    // round the whole circle is not.
    let bar = |p: DVec3| {
        let q = ((DVec2::new(p.x, p.y) - centre) * squash).abs();
        let r = q.length();
        // the rim, round the window's edge (inside and out, for a ring), and the boss
        let mut nearest = (outer - r).min(if filled { f64::INFINITY } else { r - inner }) - rail;
        nearest = nearest.min(r - boss);
        nearest = nearest.min(from_nearest(&rings, r) - rail / 2.0);
        // the spokes of the band of rings the place is in
        let band = rings.partition_point(|m| *m <= r);
        if let Some(&count) = band.checked_sub(1).and_then(|b| spokes.get(b)) {
            let step = std::f64::consts::TAU / count as f64;
            let angle = q.y.atan2(q.x);
            let off = angle - (angle / step).round() * step;
            nearest = nearest.min(r * off.sin().abs() - post / 2.0);
        }
        nearest
    };
    // The outline pushed out by a little: a disc about a cell's middle with
    // a whole radius has its edge through the middle of the row of cells at
    // each of its four ends, and those cells, exactly half full, were left
    // out, a notch in the rim at each end. At 0.15 of a cell (the least of
    // `fit_round`'s swells, for the same reason) they are three quarters
    // full and kept, as the plain disc keeps them.
    const SWELL: f64 = 0.15;
    let wall = |p: DVec3| region.eval(DVec2::new(p.x, p.y)) - SWELL;
    let frame = |p: DVec3| wall(p).max(bar(p));
    // the pane's slices of the depth: the middle one, or the middle two of an even depth
    let depth = flat.depth.max(1);
    let thick = if depth % 2 == 1 { 1 } else { 2.min(depth) };
    let from = (depth - thick) / 2;
    let wedges = spec.wedges;
    pushed(axis, flat, |cell| [cell.fitted(&frame, wedges).map(|c| (c.framed(c.inside), false)), cell.met(&wall, &wall, &bar, Sides(BAR_REACH), wedges)], |w| (from..from + thick).contains(&(w as i32)) as usize)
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
    /// and bars `bar` wide, `corners` choosing which.
    ///
    /// A hexagon's middle is one edge of the small triangles from the next,
    /// and an icosahedron's edge spans an angle of arctan 2 (63.4 degrees)
    /// at its middle, so at frequency `f` the middles are `radius *
    /// atan(2) / f` apart over the surface, which is a pane and a bar. An
    /// octagon's are a quarter turn over the number across.
    ///
    /// A dome always has a frame. One too small for even the fewest panes
    /// of the least width has them anyway, smaller: at frequency 1 the
    /// hexagons are twelve pentagons, a dodecahedron, and at one octagon to
    /// a face the octagons are a cube's corners cut off.
    fn new(radius: f64, pane: i32, bar: f64, corners: i32) -> Lattice {
        let span = if corners == 8 { std::f64::consts::FRAC_PI_2 } else { 2f64.atan() } * radius;
        let most = if corners == 8 { MOST_FACE_CELLS } else { MOST_FREQUENCY };
        let count = panes(span, pane as f64 + bar, bar).min(most);
        if corners == 8 {
            // (odd: the next odd number up from an even one, unless that is past the bound)
            let across = if count % 2 == 1 { count } else if count < most { count + 1 } else { count - 1 };
            Lattice::Octagons { across: across.max(1) }
        } else {
            Lattice::Hexagons(Sites::new(count))
        }
    }

    /// How far `q`, a place measured from the dome's middle, is from the
    /// middle of the nearest bar, in cells.
    fn distance(&self, q: DVec3) -> f64 {
        match self {
            Lattice::Hexagons(sites) => sites.distance(q),
            Lattice::Octagons { across } => octagon_distance(q, *across),
        }
    }

    /// The bars near one cell, to be asked of each of its samples: for the
    /// hexagons, the few planes between the nearest point to `q` (the
    /// cell's middle) and its neighbours that may be the nearest bar
    /// anywhere in the cell, found once for the cell and not once for each
    /// of its 72 samples; the octagons are asked as they are.
    fn near(&self, q: DVec3) -> Near {
        match self {
            Lattice::Hexagons(sites) => Near::Planes(sites.planes(q)),
            Lattice::Octagons { across } => Near::Octagons(*across),
        }
    }
}

/// The bars near one cell of a dome (see [`Lattice::near`]).
enum Near {
    /// up to eight planes through the middle, by their normals; a place's
    /// distance to the nearest is the nearest bar's
    Planes(([DVec3; 8], usize)),
    /// an octagon lattice with so many cells along a face of its cube
    Octagons(usize),
}

impl Near {
    fn distance(&self, q: DVec3) -> f64 {
        match self {
            Near::Planes((normals, count)) => normals[..*count].iter().map(|n| q.dot(*n).abs()).fold(f64::INFINITY, f64::min),
            Near::Octagons(across) => octagon_distance(q, *across),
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

    /// The point nearest `q` in direction: the one `q` has the largest
    /// share of, the points being all one distance from the middle.
    fn nearest(&self, q: DVec3) -> Option<DVec3> {
        let (mut a, mut most) = (None, f64::NEG_INFINITY);
        self.each_near(q, |v| {
            if q.dot(v) > most {
                (a, most) = (Some(v), q.dot(v));
            }
        });
        a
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
        let Some(a) = self.nearest(q) else { return 0.0 };
        let mut least = f64::INFINITY;
        self.each_near(q, |b| {
            if b != a {
                least = least.min(q.dot(a - b) / (a - b).length());
            }
        });
        least.max(0.0)
    }

    /// The planes between `q`'s nearest point and those of its neighbours
    /// whose plane may be the nearest bar anywhere within a cell of `q`:
    /// those no more than two cells further from `q` than the nearest
    /// (a cell's samples are within 0.87 of its middle, and a plane's
    /// distance changes no faster than the place). Eight at the most,
    /// which is more than a cell ever has near it: a hexagon's corner is
    /// three planes.
    ///
    /// A place across one of these planes is in the neighbour's cell, and
    /// its distance to the plane is still its distance to the bar between
    /// the two, so the distance is taken either side of the plane.
    fn planes(&self, q: DVec3) -> ([DVec3; 8], usize) {
        let mut found = ([DVec3::ZERO; 8], 0);
        let Some(a) = self.nearest(q) else { return found };
        let least = self.distance(q);
        self.each_near(q, |b| {
            if b != a && found.1 < 8 {
                let normal = (a - b) / (a - b).length();
                if q.dot(normal) <= least + 2.0 {
                    found.0[found.1] = normal;
                    found.1 += 1;
                }
            }
        });
        found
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
/// ball with a glass skin would be a ball. The bars are posts, strips of
/// the whole wall within half a post of a line of the lattice, and a pane
/// is the sheet [`CURVED_PANE`] thick at the middle of the wall between.
/// The flat face of a dome or a segment has a rail along its rim, as a
/// greenhouse dome stands on a ring. Each cell is fitted where frame and
/// glass meet (see [`Cell::met`]), so a bar's sides slope round its pane.
///
/// An ellipsoid is laid out as the sphere of its shortest radius squashed
/// to it, so its bars are wider along its longer axes, in proportion.
fn sphere(spec: &Spec, glass: Glass, threads: Threads) -> Option<Laid> {
    sphere_with(spec, glass, threads, Sides(BAR_REACH))
}

/// A dome's solids: its wall, its sheet of glass and its bars, as
/// distance functions, in one place for the fitting and for measuring it.
struct Dome {
    middle: DVec3,
    radii: DVec3,
    /// the flat cuts, on lattice planes
    lo: f64,
    hi: f64,
    wall: f64,
    post: f64,
    rail: f64,
    half_pane: f64,
    squash: DVec3,
    lattice: Lattice,
}

impl Dome {
    fn new(spec: &Spec, glass: Glass) -> Option<Dome> {
        let middle = *spec.points.first()?;
        let radii = spec.stretch.max(DVec3::splat(0.05)) * spec.radius;
        let shortest = radii.min_element();
        // (the flat cuts on lattice planes, as the plain dome's are: a cut through the middle of a row of cells goes to the face above it; see `fit_round`)
        let plane = |z: f64| (z + 0.5).floor();
        let (lo, hi) = spec.cut.map_or((f64::NEG_INFINITY, f64::INFINITY), |(lo, hi)| (plane(middle.z + lo), plane(middle.z + hi)));
        let wall = spec.thick.clamp(1.0, shortest);
        let post = glass.post.max(CURVED_FRAME) as f64;
        Some(Dome { middle, radii, lo, hi, wall, post, rail: glass.rail as f64, half_pane: (CURVED_PANE / 2.0).min(wall / 2.0), squash: DVec3::splat(shortest) / radii, lattice: Lattice::new(shortest, glass.width, post, glass.corners) })
    }

    /// How far outside the ellipsoid of radii `r` the place `q` (from the
    /// middle) is, never more than it really is.
    fn outside(q: DVec3, r: DVec3) -> f64 {
        if r.min_element() > 0.0 { ((q / r).length() - 1.0) * r.min_element() } else { f64::INFINITY }
    }

    /// The wall: the shell `wall` through inside the surface, cut flat.
    fn full(&self, p: DVec3) -> f64 {
        let q = p - self.middle;
        Dome::outside(q, self.radii).max(-Dome::outside(q, self.radii - self.wall)).max(self.lo - p.z).max(p.z - self.hi)
    }

    /// The glass: a sheet at the middle of the wall.
    fn sheet(&self, p: DVec3) -> f64 {
        self.full(p).max(Dome::outside(p - self.middle, self.radii - self.wall / 2.0).abs() - self.half_pane)
    }

    /// The rim: within a rail of a flat cut. A horizontal band, so its cells are whole.
    fn rim(&self, p: DVec3) -> f64 {
        (p.z - self.lo - self.rail).min(self.hi - self.rail - p.z)
    }

    /// How far outside every bar a place is, asked of the whole lattice.
    fn bar(&self, p: DVec3) -> f64 {
        (self.lattice.distance((p - self.middle) * self.squash) - self.post / 2.0).min(self.rim(p))
    }
}

/// [`sphere`], with the sides of its bars fitted as `sides` says.
fn sphere_with(spec: &Spec, glass: Glass, threads: Threads, sides: Sides) -> Option<Laid> {
    let dome = Dome::new(spec, glass)?;
    let (radii, middle) = (dome.radii, dome.middle);
    let mut low = (middle - radii).floor().to_array().map(|v| v as i32);
    let mut high = (middle + radii).ceil().to_array().map(|v| v as i32);
    if dome.lo.is_finite() {
        low[2] = low[2].max(dome.lo.floor() as i32);
    }
    if dome.hi.is_finite() {
        high[2] = high[2].min(dome.hi.ceil() as i32);
    }
    let n = [0, 1, 2].map(|k| (high[k] - low[k]).max(0) as usize);
    let wedges = spec.wedges;
    // (made first: a box too large to keep is refused before any of it is fitted)
    let mut laid = Laid::new(low, n)?;
    let (full, sheet) = (|p: DVec3| dome.full(p), |p: DVec3| dome.sheet(p));
    // A layer at a time on as many threads as are worth it: each cell
    // depends on nothing but itself, and the layers come back in order.
    let layers = threads.map(n[2], (8_000 / (n[0] * n[1]).max(1)).max(1), |z| {
        let mut cells = Vec::new();
        for y in 0..n[1] {
            for x in 0..n[0] {
                let cell = Cell::at(DVec3::new((low[0] + x as i32) as f64, (low[1] + y as i32) as f64, (low[2] + z as i32) as f64));
                // (the wall's own distance first: most of the box is far from it)
                if full(cell.middle) > CELL_REACH {
                    continue;
                }
                // the bars near this cell, found once for it and asked of each of its samples
                let near = dome.lattice.near((cell.middle - middle) * dome.squash);
                let at_middle = dome.bar(cell.middle);
                let bar = |p: DVec3| if p == cell.middle { at_middle } else { (near.distance((p - middle) * dome.squash) - dome.post / 2.0).min(dome.rim(p)) };
                if let Some((choice, pane)) = cell.met(&full, &sheet, &bar, sides, wedges) {
                    cells.push((x + n[0] * y, choice, pane));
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
