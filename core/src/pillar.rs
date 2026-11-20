//! Pillars: the classical orders and their kin, as a form of their own,
//! and the column an arch may stand on (docs/plan/architecture.md, Parts 1
//! and 2).
//!
//! A pillar is a stack of parts, each owning a slab of whole cells in
//! height: a plinth, the mouldings of a base, the shaft, the parts of a
//! capital, a pedestal under it and an entablature over it. Each slab is
//! laid by the method that suits its shape:
//!
//! - **round** (a shaft, a torus, an echinus, a neck) as stacked rings,
//!   each a disc pushed straight up by `fit_planar`, with exact upright
//!   faces (see `turned`): the same cells at every height of a ring;
//! - **a box** (a plinth, an abacus, a pilaster's shaft and mouldings) as
//!   its bricks exactly;
//! - **a fluted or lobed plan pushed straight up** cell by cell, each
//!   column of cells one upright brick (see `upright`);
//! - **anything else** (leaves, scrolls) cell by cell by `fit_volume`.
//!
//! No two slabs share a cell, so the bricks need no joining. The pillar's
//! true form, against which it is measured, is the union of its slabs'
//! solids, each limited to its slab.
//!
//! Detail grows with size, at the thresholds of architecture.md §1.5:
//! below 6 cells across every order is a [`Order::Pier`]; Ionic and
//! Corinthian capitals from 12; flutes from 16, a reduced count of them up
//! to 31 and the full count from 32; and so on. An order too thin for
//! itself is built as the next simpler thing it can be, and [`note`] says
//! so for the panel.
//!
//! A colonnade is the same pillar `count` times along x, its middle at the
//! form's point, with the entablature (if asked for) running across the
//! tops of them all (the user, 2026-11-18). The pillars are identical, so
//! one is laid and copied: a row of eight costs one pillar's fitting.

use crate::fit_planar::{self, fit_planar};
use crate::fit_volume::{self, fit_volume};
use crate::par::Threads;
use crate::sdf::Fill;
use crate::shapes::{CellBrick, Special, CUBE};
use glam::{DVec2, DVec3};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// Which pillar. The user chose eight when phase 8 began (2026-11-18):
/// Papyrus was dropped, and Composite is a setting on Corinthian
/// ([`Pillar::composite`]), not an order of its own. The Solomonic
/// (twisted) column was then dropped on seeing it, as it "looks
/// structurally unstable and not aesthetically pleasing in voxel form"
/// (the user, 2026-11-18).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    /// A plain post, round or square, with a chamfered cap and foot: under
    /// an arch, and for plain work.
    Pier,
    /// Plain shaft narrowed by a quarter, round echinus under a square abacus.
    Tuscan,
    /// Greek Doric: no base, fluted with sharp edges, a flaring echinus.
    Doric,
    /// Two scrolls (volutes) on the front and back of the capital.
    Ionic,
    /// A capital as tall as the column is thick, a bell of acanthus leaves.
    Corinthian,
    /// Gothic: shafts clustered round a core, not tapered.
    Clustered,
    /// Romanesque: a cube rounded off to the shaft below.
    Cushion,
}

/// Each order and its word in a save, in the order of the enum.
pub const ORDERS: [(Order, &str); 7] = [
    (Order::Pier, "pier"),
    (Order::Tuscan, "tuscan"),
    (Order::Doric, "doric"),
    (Order::Ionic, "ionic"),
    (Order::Corinthian, "corinthian"),
    (Order::Clustered, "clustered"),
    (Order::Cushion, "cushion"),
];

/// A pillar's settings, kept in `Spec::pillar`. Its diameter is twice the
/// form's `radius` and its height the form's `rise` (`None` for the
/// order's own, see [`natural_height`]).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pillar {
    pub order: Order,
    /// A square section: the order's pilaster. Pier, Tuscan, Doric, Ionic
    /// and Corinthian only, since every order has its pilaster; the others
    /// take no notice of it.
    pub square: bool,
    /// Flutes on a Doric, Ionic or Corinthian shaft (from 16 across; see [`flutes`]).
    pub fluted: bool,
    /// A base under a Doric column, which then has the Roman proportion of
    /// 8 diameters: Roman Doric as a setting, not an order (architecture.md §1.1).
    pub base: bool,
    /// Corinthian: Ionic scrolls over its leaves, the Composite capital
    /// (the user, 2026-11-18).
    pub composite: bool,
    /// A pedestal a third of the column's height.
    pub pedestal: bool,
    /// An entablature a quarter of the column's height: architrave, frieze
    /// and cornice, running across the tops of a colonnade.
    pub entablature: bool,
    /// Clustered: shafts round the core, 4 or 8 (8 from 24 across).
    pub shafts: i32,
    /// How many pillars stand in a row along x: a colonnade.
    pub count: i32,
    /// The clear space between two pillars of a colonnade, in lower
    /// diameters: the classical intercolumniation, so that a row keeps its
    /// look as the pillars are made larger. 2.25 is Vitruvius's eustyle,
    /// the spacing he thought best (III.3.6).
    pub spacing: f64,
}

impl Default for Pillar {
    fn default() -> Self {
        Pillar { order: Order::Tuscan, square: false, fluted: true, base: false, composite: false, pedestal: false, entablature: false, shafts: 4, count: 1, spacing: 2.25 }
    }
}

/// The most pillars in a row.
pub const MOST_COUNT: i32 = 16;
/// The least and most spacing of a colonnade, in diameters: from Vitruvius's
/// pycnostyle (1.5) down to half, where neighbouring bases nearly touch, up
/// to an araeostyle wider than any he names.
pub const SPACING: (f64, f64) = (0.5, 6.0);

impl Pillar {
    /// Each value within what it may be.
    pub fn clamped(self) -> Pillar {
        Pillar {
            shafts: if self.shafts >= 8 { 8 } else { 4 },
            count: self.count.clamp(1, MOST_COUNT),
            spacing: if self.spacing.is_finite() { self.spacing.clamp(SPACING.0, SPACING.1) } else { 2.25 },
            ..self
        }
    }

    /// Whether the order has a square form, its pilaster.
    pub fn squares(order: Order) -> bool {
        matches!(order, Order::Pier | Order::Tuscan | Order::Doric | Order::Ionic | Order::Corinthian)
    }
}

/// The colour numbers of a pillar's parts, in `Built::shades`: a pillar
/// coloured by pattern shows its parts, as furniture does.
pub const SHAFT: u8 = 0;
pub const BASE: u8 = 1;
pub const CAPITAL: u8 = 2;
pub const PEDESTAL: u8 = 3;
pub const ENTABLATURE: u8 = 4;
/// the capital's detail: volutes, leaves, scrolls, fleurons
pub const DETAIL: u8 = 5;

/// How tall an order stands, in lower diameters, from the bottom of its
/// base to the top of its capital. Tuscan 7 (Vitruvius IV.7.2), Greek
/// Doric 7 (IV.1.8), Roman Doric 8 (Vignola), Ionic 9 and Corinthian 10
/// (Vignola), as the Cyclopedia of Carpentry and Building quotes them.
/// The pier, the cushion column and the clustered pier have
/// no canon; these are this design's: a pier and a Romanesque column are
/// squat (6), a Gothic pier taller (8).
pub fn natural_height(order: Order, base: bool) -> f64 {
    match order {
        Order::Pier | Order::Cushion => 6.0,
        Order::Tuscan => 7.0,
        Order::Doric => if base { 8.0 } else { 7.0 },
        Order::Ionic => 9.0,
        Order::Corinthian => 10.0,
        Order::Clustered => 8.0,
    }
}

/// What an order is built as at a lower diameter of `d` cells: itself
/// where it is thick enough, or the next simpler thing (architecture.md
/// §1.5). Under 6 everything is a pier. An Ionic or Corinthian capital
/// needs 12 to hold one turn of a scroll or a row of leaves, a clustered
/// pier 12 for shafts 3
/// thick, and a cushion 8 for its rounded corners to show.
pub fn built_as(order: Order, d: f64) -> Order {
    if d < 6.0 {
        return Order::Pier;
    }
    match order {
        Order::Ionic | Order::Corinthian if d < 12.0 => Order::Tuscan,
        Order::Clustered if d < 12.0 => Order::Pier,
        Order::Cushion if d < 8.0 => Order::Tuscan,
        other => other,
    }
}

/// How many cells across an order must be to be built as itself (see
/// [`built_as`]).
pub fn least(order: Order) -> f64 {
    match order {
        Order::Ionic | Order::Corinthian | Order::Clustered => 12.0,
        Order::Cushion => 8.0,
        Order::Pier => 0.0,
        Order::Tuscan | Order::Doric => 6.0,
    }
}

/// An order's name, as a sentence has it.
pub fn named(order: Order) -> &'static str {
    match order {
        Order::Pier => "pier",
        Order::Tuscan => "Tuscan",
        Order::Doric => "Doric",
        Order::Ionic => "Ionic",
        Order::Corinthian => "Corinthian",
        Order::Clustered => "clustered pier",
        Order::Cushion => "cushion",
    }
}

/// What the panel says of a pillar built as something simpler than asked,
/// at a lower diameter of `d`; `None` where it is built as asked.
pub fn note(pillar: &Pillar, d: f64) -> Option<String> {
    let built = built_as(pillar.order, d);
    (built != pillar.order).then(|| format!("A {} pillar needs {} across; this one is {}, so it is {}.", named(pillar.order), least(pillar.order).max(6.0), d, named(built)))
}

/// A pillar too thin for its order made the order it is built as, and
/// why: the user ruled (2026-11-19) that a fallback "must actually set the
/// correct column type it is on to avoid user confusion", with "a clear
/// fallback message" saying why. `None` where it is built as asked.
pub fn settle(pillar: &mut Pillar, d: f64) -> Option<String> {
    let note = note(pillar, d)?;
    pillar.order = built_as(pillar.order, d);
    Some(note)
}

/// How many flutes a shaft of lower diameter `d` has: none below 16 or
/// unfluted; then as many as keep their spacing round the shaft 4 cells or
/// more, in multiples of 4, `4 floor(pi d / 16)`; and from 32 the order's
/// full count, 20 for Doric (Vitruvius IV.3.9) and 24 for Ionic and
/// Corinthian (III.5.14). A multiple of 4 keeps the shaft its own image
/// under quarter turns and in both diagonals (architecture.md §1.1).
pub fn flutes(order: Order, d: f64, fluted: bool) -> usize {
    let full = match order {
        Order::Doric => 20,
        Order::Ionic | Order::Corinthian => 24,
        _ => return 0,
    };
    if !fluted || d < 16.0 {
        return 0;
    }
    if d >= 32.0 {
        return full;
    }
    (4 * (PI * d / 16.0).floor() as usize).min(full)
}

/// How many whole turns an Ionic volute of radius `v` with an eye of
/// radius `eye` makes: as many as leave its spiral line and gap a cell
/// each or more, between 1 and 3 (architecture.md §1.6, test 4: 1 at 12
/// across, 2 at 24, 3 at 48).
fn volute_turns(v: f64, eye: f64) -> usize {
    (((v - eye) / 2.0).floor() as usize).clamp(1, 3)
}

/// How a pillar is laid: the fitters' own options.
#[derive(Clone, Copy, Debug)]
pub struct Lay {
    pub max_ext: i32,
    pub wedges: bool,
    pub threads: Threads,
    /// the most cells a slab's box may span ([`crate::spec::Spec::most_cells`])
    pub most_cells: i64,
}

/// A solid given as a distance function, shared between threads.
type Solid3 = Arc<dyn Fn(DVec3) -> f64 + Send + Sync>;
type Solid2 = Arc<dyn Fn(DVec2) -> f64 + Send + Sync>;

/// How one slab is shaped, and so how it is laid.
#[derive(Clone)]
enum Shape {
    /// A box, `lo` to `hi` in the plane: its bricks exactly.
    Block { lo: [i32; 2], hi: [i32; 2] },
    /// A plan pushed straight up.
    Prism { plan: Solid2 },
    /// Any other solid, with the part of it that is detail.
    Shaped { solid: Solid3, detail: Option<Solid3> },
}

/// One part of a pillar: the cells `z0..z1` high and `lo..hi` in the plane.
#[derive(Clone)]
struct Slab {
    z0: i32,
    z1: i32,
    lo: [i32; 2],
    hi: [i32; 2],
    shade: u8,
    shape: Shape,
}

impl Slab {
    fn new(z0: i32, z1: i32, axis: DVec2, reach: f64, shade: u8, shape: Shape) -> Slab {
        let lo = [(axis.x - reach).floor() as i32 - 1, (axis.y - reach).floor() as i32 - 1];
        let hi = [(axis.x + reach).ceil() as i32 + 1, (axis.y + reach).ceil() as i32 + 1];
        Slab { z0, z1, lo, hi, shade, shape }
    }

    /// How far outside the slab's box `p` is: never more than its distance from the solid.
    fn outside_box(&self, p: DVec3) -> f64 {
        let q = DVec3::new(
            (self.lo[0] as f64 - p.x).max(p.x - self.hi[0] as f64),
            (self.lo[1] as f64 - p.y).max(p.y - self.hi[1] as f64),
            (self.z0 as f64 - p.z).max(p.z - self.z1 as f64),
        );
        q.max(DVec3::ZERO).length()
    }

    /// The slab's solid: negative inside, limited to its slab.
    fn distance(&self, p: DVec3) -> f64 {
        let held = (self.z0 as f64 - p.z).max(p.z - self.z1 as f64);
        let d = match &self.shape {
            Shape::Block { lo, hi } => {
                let q = DVec2::new((lo[0] as f64 - p.x).max(p.x - hi[0] as f64), (lo[1] as f64 - p.y).max(p.y - hi[1] as f64));
                if q.x > 0.0 || q.y > 0.0 { q.max(DVec2::ZERO).length() } else { q.max_element() }
            }
            Shape::Prism { plan } => plan(p.truncate()),
            Shape::Shaped { solid, .. } => solid(p),
        };
        d.max(held)
    }

    /// The slab's bricks, the colour of each, its own volume and the
    /// volume where the two disagree.
    ///
    /// Each slab is measured as it is laid, against its own solid in its
    /// own box: by the fitter that laid it where that fitter measures (cell
    /// by cell, an outline pushed up), and exactly for a box. Measured whole afterwards, as a
    /// pyramid is, the pillar's every sample asked each of its slabs where
    /// it was, and the measuring took five times as long as the laying: a
    /// second for an Ionic pillar 24 across on a pedestal. A colonnade's
    /// pillars are one pillar's figures as many times over.
    fn lay(&self, lay: Lay) -> (Vec<CellBrick>, Vec<u8>, f64, f64) {
        let min = [self.lo[0], self.lo[1], self.z0];
        let max = [self.hi[0], self.hi[1], self.z1];
        let opts = fit_volume::Opts { max_ext: lay.max_ext, wedges: lay.wedges, stretch: true, threads: lay.threads };
        // (held to the mirror images the solid has, as any form asked to be symmetric is: `fit_volume`'s passes after the cells are chosen, joining ramps and dropping spikes, were found to leave a clustered pier's capital a cell different on one side)
        let cell_by_cell = || {
            let mut fit = fit_volume(&|p| self.distance(p), min, max, &opts);
            crate::spec::symmetrise(&mut fit.bricks, &|p| self.distance(p));
            (fit.bricks, fit.solid, fit.error)
        };
        let (bricks, solid, error) = match &self.shape {
            Shape::Block { lo, hi } => {
                let volume = ((hi[0] - lo[0]) * (hi[1] - lo[1]) * (self.z1 - self.z0)) as f64;
                (boxes([lo[0], lo[1], self.z0], [hi[0], hi[1], self.z1], lay.max_ext), volume, 0.0)
            }
            Shape::Prism { plan } => {
                let opts = fit_planar::Opts { brick_cost: 0.0, max_ext: lay.max_ext, wedges: lay.wedges, threads: lay.threads };
                let fit = fit_planar(&|x, y| plan(DVec2::new(x, y)), self.lo, self.hi, &opts);
                let mut bricks = Vec::new();
                for piece in &fit.pieces {
                    // (the outline's corner bits, `x | y << 1`, as a brick's eight, the same at both ends along z)
                    let mask = (0..8u8).fold(0u8, |m, c| m | (piece.mask >> (c & 3) & 1) << c);
                    let mut at = self.z0;
                    while at < self.z1 {
                        let run = (self.z1 - at).min(lay.max_ext.max(1));
                        bricks.push(CellBrick { special: Special::NONE, mask, min: [piece.x, piece.y, at], ext: [piece.w, piece.h, run] });
                        at += run;
                    }
                }
                let tall = (self.z1 - self.z0) as f64;
                (bricks, fit.solid * tall, fit.error * tall)
            }
            Shape::Shaped { .. } => {
                let (mut bricks, solid, mut error) = cell_by_cell();
                error += drop_lone(&mut bricks);
                (bricks, solid, error)
            }
        };
        let shades = match &self.shape {
            Shape::Shaped { detail: Some(detail), .. } => bricks.iter().map(|b| if detail(middle(b)) <= 0.25 { DETAIL } else { self.shade }).collect(),
            _ => vec![self.shade; bricks.len()],
        };
        (bricks, shades, solid, error)
    }
}

/// Take out every brick one cell across that stands alone in each layer it
/// is in, no other brick beside it, and return the volume taken out, which
/// is then wrong by at most as much.
///
/// The user asked (2026-11-19) for columns with no "small/random
/// protrusions out of it", at thin and middling widths above all. A
/// capital's scrolls and leaves are fitted cell by cell, and where a
/// groove or a leaf's edge ran a cell from another part a single cell was
/// left standing in its layer with nothing beside it: a nub. A cell alone
/// in its layer is no detail a player can read at that size, and is taken
/// out rather than kept.
fn drop_lone(bricks: &mut Vec<CellBrick>) -> f64 {
    // (each cell a brick holds the middle of: a sloped brick's corner cells it leaves are not beside anything)
    let middles = |b: &CellBrick| -> Vec<[i32; 3]> {
        let Some(info) = crate::shapes::shape_info(b.mask) else { return Vec::new() };
        let mut cells = Vec::new();
        for x in 0..b.ext[0] {
            for y in 0..b.ext[1] {
                for z in 0..b.ext[2] {
                    let u = |i: i32, k: usize| (i as f64 + 0.5) / b.ext[k] as f64;
                    if crate::shapes::inside_shape(info, u(x, 0), u(y, 1), u(z, 2)) {
                        cells.push([b.min[0] + x, b.min[1] + y, b.min[2] + z]);
                    }
                }
            }
        }
        cells
    };
    let mut taken = 0.0;
    // (again, until none is left: a cell taken out may leave the one beside it alone)
    loop {
        let held: std::collections::HashSet<[i32; 3]> = bricks.iter().flat_map(middles).collect();
        // (a brick none of whose cells' middles it holds, a ramp whose slope runs through them, stands out of nothing and is kept)
        let lone = |b: &CellBrick| {
            let cells = middles(b);
            !cells.is_empty() && cells.iter().all(|c| [[1, 0], [-1, 0], [0, 1], [0, -1]].iter().all(|d| !held.contains(&[c[0] + d[0], c[1] + d[1], c[2]])))
        };
        let before = bricks.len();
        bricks.retain(|b| {
            let out = lone(b);
            if out {
                taken += b.volume();
            }
            !out
        });
        if bricks.len() == before {
            return taken;
        }
    }
}

/// The middle of a brick's box.
fn middle(b: &CellBrick) -> DVec3 {
    DVec3::new(b.min[0] as f64 + b.ext[0] as f64 / 2.0, b.min[1] as f64 + b.ext[1] as f64 / 2.0, b.min[2] as f64 + b.ext[2] as f64 / 2.0)
}

/// A box of whole cells `lo..hi` as bricks no longer than `longest`.
fn boxes(lo: [i32; 3], hi: [i32; 3], longest: i32) -> Vec<CellBrick> {
    let step = longest.max(1);
    let runs = |k: usize| (lo[k]..hi[k]).step_by(step as usize).map(move |a| (a, (hi[k] - a).min(step)));
    let mut bricks = Vec::new();
    for (z, ez) in runs(2) {
        for (y, ey) in runs(1) {
            for (x, ex) in runs(0) {
                bricks.push(CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, z], ext: [ex, ey, ez] });
            }
        }
    }
    bricks
}

/// How far outside a rectangle of half sides `core` about the origin `q`
/// is, as the larger of the two distances: what a moulding swept round
/// the rectangle is drawn against, so that its corners are mitred. Never
/// more than the true distance, as the fitters need.
fn outward(q: DVec2, core: DVec2) -> f64 {
    (q.x.abs() - core.x).max(q.y.abs() - core.y)
}

/// A plan's distance from its middle: round, or square (a pilaster's).
fn norm(q: DVec2, square: bool) -> f64 {
    if square { q.x.abs().max(q.y.abs()) } else { q.length() }
}

/// The low and high lattice lines of a length about `middle`, as near
/// `2 * half` as the lattice allows with the middle kept: an odd number of
/// cells about a cell's middle, an even one about a lattice line, so that
/// a square part is its own mirror image as the round parts about the same
/// axis are. (A cube is moved half a cell instead, `spec::cube_sides`; a
/// pillar's parts must share one middle.)
fn span(middle: f64, half: f64) -> (i32, i32) {
    let on_cell = (middle - middle.floor() - 0.5).abs() < 0.25;
    let mut long = (2.0 * half).round().max(1.0) as i32;
    if (long % 2 == 1) != on_cell {
        long += if (long as f64) < 2.0 * half || long < 2 { 1 } else { -1 };
    }
    let lo = (middle - long as f64 / 2.0).round() as i32;
    (lo, lo + long)
}

/// A square of half side about `half` round `axis`, on the lattice.
fn square_at(axis: DVec2, half: f64) -> ([i32; 2], [i32; 2]) {
    let (x, y) = (span(axis.x, half), span(axis.y, half));
    ([x.0, y.0], [x.1, y.1])
}

/// The half side of a lattice square of about `half` round `axis` (see [`span`]).
fn lattice_half(axis: DVec2, half: f64) -> f64 {
    let (lo, hi) = span(axis.x, half);
    (hi - lo) as f64 / 2.0
}

/// A section built from the bottom up: bands, each a height and how far
/// out it reaches along it, as (reach, height) points.
struct Section {
    at: f64,
    points: Vec<DVec2>,
}

impl Section {
    fn from(z: f64) -> Section {
        Section { at: z, points: Vec::new() }
    }

    /// A band `h` tall reaching `f(t)` out at the share `t` of its height,
    /// sampled every quarter cell where it curves.
    fn band(&mut self, h: f64, curved: bool, f: impl Fn(f64) -> f64) -> &mut Self {
        if h > 1e-9 {
            let n = if curved { (h * 4.0).ceil().max(2.0) as usize } else { 1 };
            for i in 0..=n {
                let t = i as f64 / n as f64;
                self.points.push(DVec2::new(f(t), self.at + h * t));
            }
            self.at += h;
        }
        self
    }

    fn flat(&mut self, h: f64, r: f64) -> &mut Self {
        self.band(h, false, |_| r)
    }

    fn slope(&mut self, h: f64, a: f64, b: f64) -> &mut Self {
        self.band(h, false, |t| a + (b - a) * t)
    }

    fn curve(&mut self, h: f64, f: impl Fn(f64) -> f64) -> &mut Self {
        self.band(h, true, f)
    }

    /// The section closed along `inner`, its axis (0 for a turned part) or
    /// a line inside a swept one: an outline the fitters can be given.
    fn closed(&self, inner: f64) -> Fill {
        let (low, high) = (self.points.first().map_or(0.0, |p| p.y), self.points.last().map_or(0.0, |p| p.y));
        let mut poly = vec![DVec2::new(inner, low)];
        for p in &self.points {
            // (two points the same would make a piece of no length, which has no direction)
            if poly.last().is_none_or(|last| last.distance(*p) > 1e-9) {
                poly.push(*p);
            }
        }
        poly.push(DVec2::new(inner, high));
        poly.dedup_by(|a, b| a.distance(*b) < 1e-9);
        Fill::new(poly)
    }
}

/// A turned part `z0..z1` about `axis` (or swept round a square, where the
/// pillar is `square`), its section a reach from the axis at each height,
/// laid as stacked rings: each layer of cells a disc (or a square) at the
/// section's reach at the layer's middle, to the nearest whole cell, and
/// layers of one reach one ring, its disc pushed straight up.
///
/// Turned by `fit_lathe`, a moulding was sloped rings and corner pieces,
/// and on a thin or a middling column they stood out of it in points: the
/// user found the round orders "not fitted smoothly", with "jagged
/// protrusions" and "small/random protrusions", where the square pier and
/// the clustered pier were not (2026-11-19). A ring is the same cells at
/// every height, as round about its axis as the lattice allows, and two
/// rings differ by a whole cell all the way round, so a moulding too small
/// for a cell (a fillet on a thin column) is not built at all, rather than
/// drawn as nubs.
fn turned(z0: i32, z1: i32, axis: DVec2, shade: u8, square: bool, build: impl Fn(&mut Section)) -> Vec<Slab> {
    let mut section = Section::from(z0 as f64);
    build(&mut section);
    let points = &section.points;
    // the reach at height `z`: the section's at the last place it is at `z` or below, between its points
    let reach = |z: f64| {
        let mut r = points.first().map_or(0.0, |p| p.x);
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a.y <= z && z <= b.y {
                r = if b.y - a.y > 1e-9 { a.x + (b.x - a.x) * (z - a.y) / (b.y - a.y) } else { b.x };
            }
        }
        r
    };
    let mut rings: Vec<(i32, i32, f64)> = Vec::new();
    for z in z0..z1 {
        let r = reach(z as f64 + 0.5).round().max(0.5);
        match rings.last_mut() {
            Some(last) if last.2 == r => last.1 = z + 1,
            _ => rings.push((z, z + 1, r)),
        }
    }
    rings.into_iter().map(|(a, b, r)| ring(axis, a, b, r, square, shade)).collect()
}

/// One ring of a turned part: a disc of radius `r` about `axis` pushed
/// straight up from `z0` to `z1`, or a square of half side `r`.
fn ring(axis: DVec2, z0: i32, z1: i32, r: f64, square: bool, shade: u8) -> Slab {
    if square {
        return block(z0, z1, axis, r, shade);
    }
    let plan: Solid2 = Arc::new(move |p: DVec2| p.distance(axis) - r);
    Slab::new(z0, z1, axis, r, shade, Shape::Prism { plan })
}

/// A square block `z0..z1` of half side about `half` round `axis`.
fn block(z0: i32, z1: i32, axis: DVec2, half: f64, shade: u8) -> Slab {
    let (lo, hi) = square_at(axis, half);
    Slab { z0, z1, lo, hi, shade, shape: Shape::Block { lo, hi } }
}

/// A slab of any solid, reaching `reach` from `axis`.
fn shaped(z0: i32, z1: i32, axis: DVec2, reach: f64, shade: u8, solid: Solid3, detail: Option<Solid3>) -> Slab {
    Slab::new(z0, z1, axis, reach, shade, Shape::Shaped { solid, detail })
}

/// The plain band at the top of a round shaft, `z0..z1`, at the radius of
/// the neck its capital starts from: a fillet where the classical shaft
/// narrows in a hollow (the apophyge). A disc pushed straight up, as the
/// shaft is. Turned as a hollow curve it was two cells of sloped rings and
/// corner pieces, which on a thin shaft stood out of it in points.
fn neck_fillet(axis: DVec2, z0: i32, z1: i32, neck: f64) -> Slab {
    let plan: Solid2 = Arc::new(move |p: DVec2| p.distance(axis) - neck);
    Slab::new(z0, z1, axis, neck, SHAFT, Shape::Prism { plan })
}

/// A fluted plan pushed straight up, fitted cell by cell. Every cell of a
/// column is then the same shape, and joined up the column into one long
/// upright brick. Not `fit_planar`, which keeps the plain shaft's circle
/// exact: it follows one continuous outline and pays for every change in
/// the way it turns, and an outline that turns back every two cells, as a
/// fluted one does, came out as an octagon with no flutes at all, a
/// seventh of the shaft wrong.
fn upright(plan: Solid2) -> Shape {
    Shape::Shaped { solid: Arc::new(move |p: DVec3| plan(p.truncate())), detail: None }
}

/// A Lipschitz-safe box: the signed distance from the box `lo..hi`.
fn in_box(p: DVec3, lo: DVec3, hi: DVec3) -> f64 {
    let q = (lo - p).max(p - hi);
    if q.max_element() > 0.0 { q.max(DVec3::ZERO).length() } else { q.max_element() }
}

/// A volute: a disc of radius `v` about `eye`, in the plane across
/// `along`, pushed `half` to each side along it, with a spiral groove a
/// cell deep in both its faces, `turns` turns from an eye of radius `eye_r`
/// out, the groove half the spiral's pitch wide, so that line and gap are
/// each a cell where the pitch is 2 (architecture.md §1.3, step 7), and a
/// cell wide at the least, or a scroll 12 across, its pitch under 2, has
/// a groove no cell's middle falls in. `up`
/// is the disc's own up, so that the spiral opens the same way on both
/// faces' scrolls and a capital is its own mirror image.
#[derive(Clone, Copy)]
struct Volute {
    eye: DVec3,
    along: DVec3,
    out: DVec3,
    up: DVec3,
    v: f64,
    half: f64,
    eye_r: f64,
    turns: usize,
    grooved: bool,
}

impl Volute {
    fn distance(&self, p: DVec3) -> f64 {
        let q = p - self.eye;
        let a = q.dot(self.along);
        let (u, w) = (q.dot(self.out), q.dot(self.up));
        let rho = u.hypot(w);
        let disc = (rho - self.v).max(a.abs() - self.half);
        if !self.grooved {
            return disc;
        }
        let pitch = (self.v - self.eye_r) / self.turns as f64;
        // how far round the spiral a place is, in turns from where it leaves the eye; the line is at whole turns and the groove half way between, so that a ray from the eye crosses the groove once a turn
        let angle = w.atan2(u).rem_euclid(TAU) / TAU;
        let s = (rho - self.eye_r) / pitch - angle - 0.5;
        let off = (s - s.round()).abs() * pitch;
        // the groove: the gap between the spiral's turns, a cell into either face, between the eye and the rim
        let groove = (off - (pitch / 4.0).max(0.5)).max(self.eye_r - rho).max(rho - (self.v - 0.5)).max(self.half - 1.0 - a.abs());
        // (the angle's share of the gradient is at most pitch / (tau rho), a tenth or so: held under 1)
        disc.max(-groove * 0.9)
    }
}

/// The pillar as laid out: its bricks and the colour of each, and its
/// slabs, to say how far a place is from it.
pub struct Model {
    pub bricks: Vec<CellBrick>,
    pub shades: Vec<u8>,
    /// its volume, and the volume where its bricks and its form disagree, in cells cubed
    pub solid: f64,
    pub error: f64,
    /// one pillar's slabs, at the first of the row
    repeated: Vec<Slab>,
    /// the slabs laid once: the entablature over the row
    once: Vec<Slab>,
    /// how far apart along x the pillars of a row stand, and how many
    pitch: i32,
    count: i32,
    /// where the first pillar's axis is along x
    x0: f64,
    lo: DVec3,
    hi: DVec3,
}

/// The most cells a slab's box may span, as any form's (`Spec::most_cells`):
/// a slab is fitted in its own box, cell by cell where it is not laid out,
/// with a byte for each.
fn check_cells(lo: DVec3, hi: DVec3, most: i64) -> Result<(), crate::spec::BuildError> {
    let n = (hi - lo).max(DVec3::ZERO);
    crate::spec::check_size(&[n.x.ceil() as i64, n.y.ceil() as i64, n.z.ceil() as i64], most)
}

impl Model {
    /// The pillar `pillar` describes, standing on the floor of the cell
    /// `foot` is in, its axis through `foot` (the middle of a colonnade's
    /// row), `radius` its lower radius and `rise` the column's height from
    /// the bottom of its base to the top of its capital (`None` for the
    /// order's own). A pedestal is added below and an entablature above,
    /// so the foot stays the foot of the whole.
    pub fn new(pillar: &Pillar, foot: DVec3, radius: f64, rise: Option<f64>, lay: Lay) -> Result<Model, crate::spec::BuildError> {
        let pillar = pillar.clamped();
        let d = 2.0 * radius.max(0.5);
        let h = rise.unwrap_or(natural_height(pillar.order, pillar.base) * d).round().max(3.0) as i32;
        let z0 = foot.z.floor() as i32;
        let pedestal = if pillar.pedestal { ((h as f64) / 3.0).round().max(2.0) as i32 } else { 0 };
        let entablature = if pillar.entablature { ((h as f64) / 4.0).round().max(3.0) as i32 } else { 0 };
        let count = pillar.count;
        // the widest part, for the spacing to keep clear of
        let order = built_as(pillar.order, d);
        let column = Column::new(&pillar, order, d, pillar.square && Pillar::squares(order));
        let widest = column.widest().max(if pedestal > 0 { column.pedestal_half() } else { 0.0 });
        // (on a cell's middle both ways or a lattice line both ways: where it is one and the other, half a cell on along y, since only about such an axis is a ring of cells its own image under a quarter turn)
        let half_way = |v: f64| (v - v.floor() - 0.5).abs() < 0.25;
        let first = DVec2::new(foot.x, foot.y + if half_way(foot.x) != half_way(foot.y) { 0.5 } else { 0.0 });
        let mut pitch = ((1.0 + pillar.spacing) * d).round() as i32;
        pitch = pitch.max((2.0 * widest).ceil() as i32);
        // (an even pitch for an even count, so that every axis is where the middle one would be, a half cell off or not)
        if count % 2 == 0 && pitch % 2 == 1 {
            pitch += 1;
        }
        let x0 = first.x - pitch as f64 * (count - 1) as f64 / 2.0;
        let axis = DVec2::new(x0, first.y);
        let mut repeated = Vec::new();
        if pedestal > 0 {
            column.pedestal(axis, z0, z0 + pedestal, &mut repeated);
        }
        column.stack(axis, z0 + pedestal, h, &mut repeated);
        let mut once = Vec::new();
        if entablature > 0 {
            column.entablature(axis, pitch, count, z0 + pedestal + h, entablature, &mut once);
        }
        // (each slab is fitted in its own box, which is what takes memory: see `check_cells`)
        for slab in repeated.iter().chain(&once) {
            check_cells(DVec3::new(slab.lo[0] as f64, slab.lo[1] as f64, slab.z0 as f64), DVec3::new(slab.hi[0] as f64, slab.hi[1] as f64, slab.z1 as f64), lay.most_cells)?;
        }
        Ok(Model::laid(repeated, once, pitch, count, x0, lay))
    }

    /// One column of `order` under an arch's foot: `d` across, its axis at
    /// `axis`, from `z0` to `z1`, with no pedestal or entablature (see
    /// `spec::legs`). `None` where it is too short to be a column.
    pub fn column(order: Order, square: bool, d: f64, axis: DVec2, z0: i32, z1: i32, lay: Lay) -> Option<Model> {
        Some(Model::laid(Model::column_slabs(order, square, d, axis, z0, z1)?, Vec::new(), 0, 1, axis.x, lay))
    }

    /// The box the form reaches to, low and high corners, in cells.
    pub fn extent(&self) -> (DVec3, DVec3) {
        (self.lo, self.hi)
    }

    /// [`Model::column`]'s form alone, with no bricks: to ask where it is
    /// (see `spec::Probe`), without laying it again.
    pub fn column_form(order: Order, square: bool, d: f64, axis: DVec2, z0: i32, z1: i32) -> Option<Model> {
        let repeated = Model::column_slabs(order, square, d, axis, z0, z1)?;
        let lo = repeated.iter().fold(DVec3::MAX, |a, s| a.min(DVec3::new(s.lo[0] as f64, s.lo[1] as f64, s.z0 as f64)));
        let hi = repeated.iter().fold(DVec3::MIN, |a, s| a.max(DVec3::new(s.hi[0] as f64, s.hi[1] as f64, s.z1 as f64)));
        Some(Model { bricks: Vec::new(), shades: Vec::new(), solid: 0.0, error: 0.0, repeated, once: Vec::new(), pitch: 0, count: 1, x0: axis.x, lo, hi })
    }

    fn column_slabs(order: Order, square: bool, d: f64, axis: DVec2, z0: i32, z1: i32) -> Option<Vec<Slab>> {
        if z1 - z0 < 3 {
            return None;
        }
        let pillar = Pillar { order, square, ..Pillar::default() };
        let order = built_as(order, d);
        let column = Column::new(&pillar, order, d, square && Pillar::squares(order));
        let mut repeated = Vec::new();
        column.stack(axis, z0, z1 - z0, &mut repeated);
        Some(repeated)
    }

    fn laid(repeated: Vec<Slab>, once: Vec<Slab>, pitch: i32, count: i32, x0: f64, lay: Lay) -> Model {
        let laid: Vec<(Vec<CellBrick>, Vec<u8>, f64, f64)> = repeated.iter().chain(&once).map(|slab| slab.lay(lay)).collect();
        let (mut bricks, mut shades, mut solid, mut error) = (Vec::new(), Vec::new(), 0.0, 0.0);
        for k in 0..count {
            for (b, s, v, e) in &laid[..repeated.len()] {
                bricks.extend(b.iter().map(|b| CellBrick { min: [b.min[0] + k * pitch, b.min[1], b.min[2]], ..*b }));
                shades.extend_from_slice(s);
                (solid, error) = (solid + v, error + e);
            }
        }
        for (b, s, v, e) in &laid[repeated.len()..] {
            bricks.extend_from_slice(b);
            shades.extend_from_slice(s);
            (solid, error) = (solid + v, error + e);
        }
        let lo = repeated.iter().chain(&once).fold(DVec3::MAX, |a, s| a.min(DVec3::new(s.lo[0] as f64, s.lo[1] as f64, s.z0 as f64)));
        let mut hi = repeated.iter().chain(&once).fold(DVec3::MIN, |a, s| a.max(DVec3::new(s.hi[0] as f64, s.hi[1] as f64, s.z1 as f64)));
        hi.x += (pitch * (count - 1)) as f64;
        Model { bricks, shades, solid, error, repeated, once, pitch, count, x0, lo, hi }
    }

    /// The box the pillar's slabs may fill.
    pub fn bounds(&self) -> (DVec3, DVec3) {
        (self.lo, self.hi)
    }

    /// Negative inside the pillar, positive outside; near its surface, the
    /// distance to it in cells.
    pub fn distance(&self, p: DVec3) -> f64 {
        let outside = (self.lo - p).max(p - self.hi).max(DVec3::ZERO).length();
        if outside > 2.0 {
            return outside;
        }
        let mut best = f64::INFINITY;
        let mut near = |slab: &Slab, p: DVec3| {
            if slab.outside_box(p) < best {
                best = best.min(slab.distance(p));
            }
        };
        // the pillar of the row whose axis is nearest, and those either side
        let at = if self.pitch > 0 { ((p.x - self.x0) / self.pitch as f64).round() as i32 } else { 0 };
        for k in (at - 1).max(0)..=(at + 1).min(self.count - 1) {
            let q = p - DVec3::X * (k * self.pitch) as f64;
            for slab in &self.repeated {
                near(slab, q);
            }
        }
        for slab in &self.once {
            near(slab, p);
        }
        best
    }
}

/// What kind of base a column stands on.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Base {
    None,
    /// a plinth and a chamfer: a pier's
    Pier,
    /// a plinth and one torus: Tuscan, and every order below 12 across
    Tuscan,
    /// plinth, torus, scotia, torus (Vitruvius III.5.1 to 3)
    Attic,
}

/// One column's proportions, from which its slabs are laid.
struct Column {
    order: Order,
    pillar: Pillar,
    d: f64,
    square: bool,
    /// lower and upper radius of the shaft
    r0: f64,
    r1: f64,
    base: Base,
    /// a pier's chamfers, and every margin that scales with the pillar
    chamfer: f64,
}

impl Column {
    fn new(pillar: &Pillar, order: Order, d: f64, square: bool) -> Column {
        let r0 = d / 2.0;
        // Vitruvius narrows a Tuscan shaft by a quarter at the top (IV.7.2)
        // and others by a sixth (III.3.12); a pilaster, a pier, a Gothic or
        // Romanesque shaft keep their width. The capital starts from that
        // narrower neck. A fluted shaft does not narrow (see `fluted`).
        let taper = match order {
            _ if square => 0.0,
            Order::Tuscan => 0.25,
            Order::Doric | Order::Ionic | Order::Corinthian => 1.0 / 6.0,
            _ => 0.0,
        };
        let base = match order {
            Order::Pier => Base::Pier,
            Order::Doric if !pillar.base => Base::None,
            Order::Tuscan | Order::Doric | Order::Cushion => Base::Tuscan,
            _ if d >= 12.0 => Base::Attic,
            _ => Base::Tuscan,
        };
        Column { order, pillar: *pillar, d, square, r0, r1: r0 * (1.0 - taper), base, chamfer: (d / 8.0).round().max(1.0) }
    }

    /// The half side of the plinth: a third of a diameter wider than the
    /// shaft on each side for the classical bases, a chamfer wider for a pier.
    fn plinth_half(&self) -> f64 {
        match self.base {
            Base::Pier => self.r0 + self.chamfer,
            Base::None => self.r0,
            Base::Tuscan | Base::Attic => self.r0 + self.d / 6.0,
        }
    }

    /// The half side of the abacus (or a pier's cap).
    fn abacus_half(&self) -> f64 {
        match self.order {
            Order::Pier => self.r0 + self.chamfer,
            // as wide as the column's foot (Vitruvius IV.7.3)
            Order::Tuscan => self.r0 + 0.5,
            Order::Doric => 0.6 * self.d,
            Order::Ionic => 0.55 * self.d,
            // its diagonal twice the lower diameter (Vitruvius IV.1.11)
            Order::Corinthian => self.d / std::f64::consts::SQRT_2,
            Order::Cushion => 1.15 * self.r0 + 1.0,
            Order::Clustered => self.r0 + self.chamfer + 1.0,
        }
    }

    /// How far the widest part reaches from the axis.
    /// How far the widest part reaches from the axis along x, the way a
    /// row runs: a plinth or abacus, or an Ionic capital's scrolls.
    fn widest(&self) -> f64 {
        let ionic = if self.order == Order::Ionic { 0.44 * self.d + Self::volute_radius(self.d) } else { 0.0 };
        self.plinth_half().max(self.abacus_half()).max(ionic) + 0.5
    }

    /// The half side of a pedestal's die, and how far its mouldings stand out from it.
    fn pedestal_half(&self) -> f64 {
        self.plinth_half() + 2.0 * self.margin()
    }

    fn margin(&self) -> f64 {
        (self.d / 12.0).round().max(1.0)
    }

    /// The heights of base and capital for a column `h` tall, whole cells,
    /// each cut down in proportion where together they would leave the
    /// shaft less than a third of the height.
    fn heights(&self, h: i32) -> (i32, i32) {
        let d = self.d;
        let c = self.chamfer as i32;
        let base = match self.base {
            Base::None => 0,
            Base::Pier => 2 * c,
            Base::Tuscan | Base::Attic => (d / 2.0).round().max(2.0) as i32,
        };
        let capital = match self.order {
            Order::Pier => 2 * c,
            // tall enough for the scrolls to hang below the abacus
            Order::Ionic => ((d / 12.0).round().max(1.0) + 2.0 * Self::volute_radius(d)).ceil().max((0.55 * d).round()) as i32,
            // as tall as the column is thick (Vitruvius IV.1.11)
            Order::Corinthian => d.round().max(4.0) as i32,
            Order::Tuscan | Order::Doric | Order::Cushion | Order::Clustered => (d / 2.0).round().max(2.0) as i32,
        };
        let room = 2 * h / 3;
        if base + capital > room && base + capital > 0 {
            let scale = room as f64 / (base + capital) as f64;
            return (((base as f64) * scale).floor() as i32, ((capital as f64) * scale).floor().max(1.0) as i32);
        }
        (base, capital)
    }

    fn volute_radius(d: f64) -> f64 {
        (0.22 * d).max(2.0)
    }

    /// The column's slabs, from `z0`, `h` tall.
    fn stack(&self, axis: DVec2, z0: i32, h: i32, slabs: &mut Vec<Slab>) {
        let (hb, hc) = self.heights(h);
        let (zs, zc) = (z0 + hb, z0 + h - hc);
        self.base(axis, z0, zs, slabs);
        self.shaft(axis, zs, zc, slabs);
        self.capital(axis, zc, z0 + h, slabs);
    }

    fn base(&self, axis: DVec2, z0: i32, z1: i32, slabs: &mut Vec<Slab>) {
        if z1 <= z0 {
            return;
        }
        let (r0, h) = (self.r0, z1 - z0);
        let plinth = self.plinth_half();
        let room = (lattice_half(axis, plinth) - r0 - 0.5).max(0.5);
        match self.base {
            Base::None => {}
            Base::Pier => {
                let c = (h / 2).max(1);
                slabs.push(block(z0, z0 + c, axis, plinth, BASE));
                if z0 + c < z1 {
                    let top = lattice_half(axis, plinth);
                    slabs.extend(turned(z0 + c, z1, axis, BASE, self.square, |s| {
                        s.slope((h - c) as f64, top, r0);
                    }));
                }
            }
            Base::Tuscan => {
                let p = (h / 2).max(1);
                slabs.push(block(z0, z0 + p, axis, plinth, BASE));
                if z0 + p < z1 {
                    let t = ((h - p) as f64 / 2.0).min(room);
                    slabs.extend(turned(z0 + p, z1, axis, BASE, self.square, |s| {
                        s.curve((h - p) as f64, |u| r0 + t * (1.0 - (2.0 * u - 1.0).powi(2)).sqrt());
                    }));
                }
            }
            Base::Attic => {
                let p = (h / 3).max(1);
                slabs.push(block(z0, z0 + p, axis, plinth, BASE));
                let rest = (h - p) as f64;
                if rest > 0.0 {
                    let (lower, scotia) = (0.4 * rest, 0.3 * rest);
                    let upper = rest - lower - scotia;
                    let t1 = (lower / 2.0).min(room).max(0.5);
                    let t2 = (upper / 2.0).min(0.7 * t1).max(0.5);
                    slabs.extend(turned(z0 + p, z1, axis, BASE, self.square, |s| {
                        s.curve(lower, |u| r0 + t1 * (1.0 - (2.0 * u - 1.0).powi(2)).sqrt())
                            .curve(scotia, |u| r0 + 0.5 * t2 - 0.5 * t2 * (PI * u).sin())
                            .curve(upper, |u| r0 + t2 * (1.0 - (2.0 * u - 1.0).powi(2)).sqrt());
                    }));
                }
            }
        }
    }

    fn shaft(&self, axis: DVec2, z0: i32, z1: i32, slabs: &mut Vec<Slab>) {
        if z1 <= z0 {
            return;
        }
        let (d, r0, h) = (self.d, self.r0, (z1 - z0) as f64);
        match self.order {
            Order::Clustered => slabs.push(Slab::new(z0, z1, axis, r0, SHAFT, upright(self.cluster(axis, 0.0)))),
            _ => {
                let n = flutes(self.order, d, self.pillar.fluted);
                if self.square {
                    let half = lattice_half(axis, r0);
                    if n == 0 {
                        slabs.push(block(z0, z1, axis, half, SHAFT));
                    } else {
                        self.fluted_pilaster(axis, z0, z1, half, slabs);
                    }
                } else if n == 0 {
                    // A round shaft is a disc pushed straight up, its upright
                    // face exact, whatever its order: one straight piece from
                    // its base to its neck. A tapered shaft was turned by
                    // `fit_lathe`, and a slow taper over a tall shaft was
                    // long sloped rings of every height with corner pieces
                    // standing out of them: the user found the round orders
                    // "not fitted smoothly", with "jagged protrusions"
                    // (2026-11-19), and the pier and the clustered pier,
                    // pushed straight up, were not. The narrowing to the neck
                    // the capital starts from is a fillet at the top, as a
                    // fluted shaft's is (see `fluted`).
                    let end = ((self.d / 16.0).round().max(1.0) as i32).min(h as i32 / 4);
                    let neck = self.r1;
                    let narrows = neck < r0 - 0.25 && end > 0;
                    let top = if narrows { z1 - end } else { z1 };
                    let plan: Solid2 = Arc::new(move |p: DVec2| p.distance(axis) - r0);
                    slabs.push(Slab::new(z0, top, axis, r0, SHAFT, Shape::Prism { plan }));
                    if narrows {
                        slabs.push(neck_fillet(axis, top, z1, neck));
                    }
                } else {
                    self.fluted(axis, z0, z1, n, slabs);
                }
            }
        }
    }

    /// A round shaft less `n` flutes, straight up. A
    /// Doric flute is "the segment formed by the circumference and the
    /// side of the square" on its breadth (Vitruvius IV.3.9): an arc a
    /// fifth of its breadth deep, flutes meeting in sharp edges. An Ionic
    /// or Corinthian flute is a half circle with a fillet a quarter of the
    /// spacing between neighbours (III.5.14). Each is a disc in plan centred
    /// on the surface or behind it; the flutes stop short of each end of the
    /// shaft by a sixteenth of a diameter, which is left plain.
    ///
    /// The fluted part is one plan pushed straight up (see [`upright`]),
    /// so that every flute is one upright run of bricks from the bottom of
    /// the shaft to the top, and does not taper. It was laid in steps of
    /// half a cell in radius to follow the taper, and the user found the
    /// steps' flutes out of line from one to the next: "It should just be
    /// one vertical segment" (2026-11-18). The narrowing to the neck the
    /// capital starts from is then all in the plain band at the top, a
    /// fillet at the neck's radius (see [`neck_fillet`]), which the capital
    /// the user approved sits on unchanged.
    fn fluted(&self, axis: DVec2, z0: i32, z1: i32, n: usize, slabs: &mut Vec<Slab>) {
        let (r, neck, h) = (self.r0, self.r1, z1 - z0);
        let doric = self.order == Order::Doric;
        let end = ((self.d / 16.0).round().max(1.0) as i32).min(h / 4);
        let step = TAU / n as f64;
        let disc: Solid2 = Arc::new(move |p: DVec2| p.distance(axis) - r);
        let fluted: Solid2 = Arc::new(move |p: DVec2| {
            let plan = p - axis;
            let shaft = plan.length() - r;
            // the flute nearest, in the place's own angle
            let k = (plan.y.atan2(plan.x) / step).round();
            let toward = DVec2::from_angle(k * step);
            let breadth = TAU * r / n as f64;
            let flute = if doric {
                // the circle through the ends of a chord `breadth` long whose arc is the side of a square on it
                let depth = breadth / std::f64::consts::SQRT_2 - breadth / 2.0;
                let radius = (breadth * breadth / 4.0 + depth * depth) / (2.0 * depth);
                plan.distance(toward * (r - depth + radius)) - radius
            } else {
                plan.distance(toward * r) - 0.375 * breadth
            };
            shaft.max(-flute)
        });
        if end > 0 {
            slabs.push(Slab::new(z0, z0 + end, axis, r, SHAFT, Shape::Prism { plan: disc.clone() }));
        }
        slabs.push(Slab::new(z0 + end, z1 - end, axis, r, SHAFT, upright(fluted)));
        if end > 0 && neck < r - 0.25 {
            slabs.push(neck_fillet(axis, z1 - end, z1, neck));
        } else if end > 0 {
            slabs.push(Slab::new(z1 - end, z1, axis, r, SHAFT, Shape::Prism { plan: disc }));
        }
    }

    /// A pilaster's square shaft with flutes down each face: channels a
    /// cell deep (two from 40 across), half their spacing wide, the
    /// spacing 4 cells or more, a margin left at each edge of the face;
    /// plain for a sixteenth of a diameter at each end. A plan pushed
    /// straight up, as a round fluted shaft is (see [`upright`]).
    fn fluted_pilaster(&self, axis: DVec2, z0: i32, z1: i32, half: f64, slabs: &mut Vec<Slab>) {
        let h = z1 - z0;
        let pitch = (self.d / 6.0).round().max(4.0);
        let margin = (self.d / 10.0).round().max(1.0);
        let count = ((2.0 * (half - margin)) / pitch).floor().max(1.0);
        let wide = (pitch / 2.0).round().max(1.0);
        let deep = if self.d >= 40.0 { 2.0 } else { 1.0 };
        let end = ((self.d / 16.0).round().max(1.0) as i32).min(h / 4);
        slabs.push(block(z0, z0 + end, axis, half, SHAFT));
        let plan: Solid2 = Arc::new(move |p: DVec2| {
            let q = p - axis;
            let (x, y) = (q.x.abs(), q.y.abs());
            let block = x.max(y) - half;
            // the face the place is nearest, and how far along it
            let (along, out) = if x >= y { (q.y, x) } else { (q.x, y) };
            let i = (along / pitch + (count - 1.0) / 2.0).round().clamp(0.0, count - 1.0);
            let middle = (i - (count - 1.0) / 2.0) * pitch;
            let groove = ((along - middle).abs() - wide / 2.0).max(half - deep - out);
            block.max(-groove)
        });
        slabs.push(Slab::new(z0 + end, z1 - end, axis, half, SHAFT, upright(plan)));
        slabs.push(block(z1 - end, z1, axis, half, SHAFT));
    }

    /// The clustered pier's plan: a core disc of radius 0.36 D with shafts
    /// of radius D / 8 round it touching the circle of radius D / 2 (4, or
    /// 8 from 24 across), grown by `grow` (architecture.md §1.3, step 6).
    fn cluster(&self, axis: DVec2, grow: f64) -> Solid2 {
        let d = self.d;
        let shafts = if d >= 24.0 && self.pillar.shafts >= 8 { 8 } else { 4 };
        let (core, small) = (0.36 * d, d / 8.0);
        // (to the nearest billionth: a sine of a right angle a hair off 0 put a sample on a lobe's edge inside it on one side and outside on the other, and the pier was no mirror image)
        let centres: Vec<DVec2> = (0..shafts).map(|k| (DVec2::from_angle(TAU * k as f64 / shafts as f64) * (d / 2.0 - small) * 1e9).round() / 1e9).collect();
        Arc::new(move |p: DVec2| {
            let q = p - axis;
            centres.iter().map(|c| q.distance(*c) - small).fold(q.length() - core, f64::min) - grow
        })
    }

    fn capital(&self, axis: DVec2, z0: i32, z1: i32, slabs: &mut Vec<Slab>) {
        if z1 <= z0 {
            return;
        }
        let (d, r0, r1, h) = (self.d, self.r0, self.r1, z1 - z0);
        let square = self.square;
        match self.order {
            Order::Pier => {
                let c = (h / 2).max(1);
                let top = lattice_half(axis, self.abacus_half());
                if z0 + c < z1 {
                    slabs.extend(turned(z0, z1 - c, axis, CAPITAL, square, |s| {
                        s.slope((h - c) as f64, r0, top);
                    }));
                }
                slabs.push(block(z1 - c, z1, axis, self.abacus_half(), CAPITAL));
            }
            Order::Tuscan => {
                // a neck with an astragal at its foot, the echinus, the abacus, a third each (Vitruvius IV.7.3)
                let (neck, echinus) = ((h as f64 / 3.0).round().max(1.0) as i32, (h as f64 / 3.0).round().max(1.0) as i32);
                let abacus = (h - neck - echinus).max(1);
                let top = (lattice_half(axis, self.abacus_half()) - 0.5).max(r1);
                let bead = (d / 24.0).round().max(1.0);
                let lower = z1 - abacus;
                slabs.extend(turned(z0, lower, axis, CAPITAL, square, |s| {
                    let ring = 1.0_f64.min(neck as f64);
                    s.flat(ring, r1 + bead).flat(neck as f64 - ring, r1).curve((lower - z0 - neck) as f64, |u| r1 + (top - r1) * (1.0 - (1.0 - u).powi(2)).sqrt());
                }));
                slabs.push(block(lower, z1, axis, self.abacus_half(), CAPITAL));
            }
            Order::Doric => {
                // annulets and a flaring echinus under an abacus four tenths of the capital, from the shaft's neck
                let neck = r1;
                let abacus = (0.4 * h as f64).round().max(1.0) as i32;
                let lower = z1 - abacus;
                let rings = ((d / 12.0) as i32).clamp(1, 3);
                let ringed = (2 * rings - 1).min((lower - z0) / 3);
                let top = (lattice_half(axis, self.abacus_half()) - 0.5).max(neck);
                slabs.extend(turned(z0, lower, axis, CAPITAL, square, |s| {
                    for k in 0..ringed {
                        s.flat(1.0, if k % 2 == 0 { neck + 1.0 } else { neck });
                    }
                    s.curve((lower - z0 - ringed) as f64, |u| neck + (top - neck) * (u * PI / 2.0).sin());
                }));
                slabs.push(block(lower, z1, axis, self.abacus_half(), CAPITAL));
            }
            Order::Ionic => slabs.push(self.ionic(axis, z0, z1)),
            Order::Corinthian => {
                let abacus = (h as f64 / 7.0).round().max(1.0) as i32;
                slabs.push(self.corinthian(axis, z0, z1 - abacus));
                slabs.push(self.corinthian_abacus(axis, z1 - abacus, z1));
            }
            Order::Cushion => {
                // A box the abacus's width cut by a sphere centred on the
                // middle of its top face, its radius reaching the shaft's
                // circle at the capital's foot: each face is cut in a half
                // disc, the "shield" (architecture.md §1.3, step 7).
                let abacus = (h as f64 / 5.0).round().max(1.0) as i32;
                let k = (z1 - abacus - z0) as f64;
                let half = lattice_half(axis, 1.15 * r0 + 0.5);
                let sphere = r0.hypot(k);
                // In rings, as a turned part is (see `turned`): each layer the
                // square cut by the sphere's circle at the layer's middle, the
                // circle's radius to the nearest whole cell, and layers alike
                // one ring.
                let mut rings: Vec<(i32, i32, f64)> = Vec::new();
                for z in z0..z1 - abacus {
                    let below = k - (z - z0) as f64 - 0.5;
                    let r = (sphere * sphere - below * below).max(0.0).sqrt().round();
                    match rings.last_mut() {
                        Some(last) if last.2 == r => last.1 = z + 1,
                        _ => rings.push((z, z + 1, r)),
                    }
                }
                for (a, b, r) in rings {
                    let plan: Solid2 = Arc::new(move |p: DVec2| {
                        let q = p - axis;
                        (q.x.abs().max(q.y.abs()) - half).max(q.length() - r)
                    });
                    slabs.push(Slab::new(a, b, axis, half * std::f64::consts::SQRT_2, CAPITAL, Shape::Prism { plan }));
                }
                slabs.push(block(z1 - abacus, z1, axis, half + 1.0, CAPITAL));
            }
            Order::Clustered => {
                // the plan grown into a bell, then a band a cell wider: the abacus
                let abacus = (0.3 * h as f64).round().max(1.0) as i32;
                let grow = self.chamfer;
                let bell = (h - abacus) as f64;
                let plan = self.cluster(axis, 0.0);
                let wide = self.cluster(axis, grow + 1.0);
                let z = z0 as f64;
                let solid: Solid3 = Arc::new(move |p: DVec3| {
                    let t = ((p.z - z) / bell).clamp(0.0, 1.0);
                    let bell_part = plan(p.truncate()) - grow * t * t;
                    if p.z - z > bell { wide(p.truncate()) } else { bell_part }
                });
                slabs.push(shaped(z0, z1, axis, r0 + grow + 2.0, CAPITAL, solid, None));
            }
        }
    }

    /// The Ionic capital: an echinus under a thin abacus, and two scrolls
    /// whose axis runs from the front of the capital to the back, joined
    /// across the top by the channel between them (architecture.md §1.3,
    /// step 7). The scroll's eye sits at 0.44 D from the axis and its disc
    /// is 0.22 D in radius, after Vitruvius's construction (III.5.5 to 7),
    /// its top under the abacus.
    fn ionic(&self, axis: DVec2, z0: i32, z1: i32) -> Slab {
        let (d, r1) = (self.d, self.r1);
        let h = (z1 - z0) as f64;
        let abacus = (d / 12.0).round().max(1.0);
        let v = Self::volute_radius(d);
        let eye_r = (v / 8.0).max(1.0);
        let turns = volute_turns(v, eye_r);
        let x_eye = 0.44 * d;
        let z_eye = h - abacus - v;
        let deep = (0.95 * r1).max(1.0);
        let half = lattice_half(axis, self.abacus_half().max(deep + 1.0));
        let echinus = (0.8 * v).round().max(1.0);
        let bead = if d >= 16.0 { 1.0 } else { 0.0 };
        let square = self.square;
        let at = DVec3::new(axis.x, axis.y, z0 as f64);
        let volutes = [-1.0, 1.0].map(|side| Volute { eye: DVec3::new(side * x_eye, 0.0, z_eye), along: DVec3::Y, out: DVec3::X * side, up: DVec3::Z, v, half: deep, eye_r, turns, grooved: true });
        let scrolls = move |q: DVec3| volutes[0].distance(q).min(volutes[1].distance(q));
        let detail: Solid3 = Arc::new(move |p: DVec3| scrolls(p - at));
        let solid: Solid3 = Arc::new(move |p: DVec3| {
            let q = p - at;
            let plan = norm(q.truncate(), square);
            // the shaft's top run on, a bead at its foot, the echinus swelling under the abacus
            let below = h - abacus - echinus;
            let ring = if q.z < bead { r1 + 1.0 } else if q.z < below { r1 } else { r1 + 0.1 * d * ((q.z - below) / echinus).clamp(0.0, 1.0).sqrt() };
            let body = (plan - ring).max(-q.z).max(q.z - (h - abacus));
            let channel = in_box(q, DVec3::new(-x_eye, -deep, z_eye), DVec3::new(x_eye, deep, h - abacus));
            let top = in_box(q, DVec3::new(-half, -half, h - abacus), DVec3::new(half, half, h));
            body.min(channel).min(top).min(scrolls(q))
        });
        shaped(z0, z1, axis, x_eye + v + 1.0, CAPITAL, solid, Some(detail))
    }

    /// The Corinthian bell with its leaves and scrolls, under the abacus:
    /// a bell flaring from the shaft's top, two rows of eight leaves at the
    /// sides and the diagonals, the upper row turned half a leaf from the
    /// lower, and a small scroll under each corner of the abacus
    /// (Vitruvius IV.1.11 to 12). How much of a leaf is built grows with
    /// size (architecture.md §1.5): scalloped bumps at 12 to 17; a midrib
    /// and lobed edges from 18; tips leaning out from 24. Composite puts
    /// Ionic scrolls on the diagonals in place of the small ones, over an
    /// echinus, the leaves kept to the lower two thirds.
    fn corinthian(&self, axis: DVec2, z0: i32, z1: i32) -> Slab {
        let (d, r1) = (self.d, self.r1);
        let h = (z1 - z0) as f64;
        let composite = self.pillar.composite && self.order == Order::Corinthian;
        let square = self.square;
        let flare = 0.12 * d;
        let bell = move |z: f64| r1 + flare * (z / h).clamp(0.0, 1.0).powi(2);
        let thick = (d / 24.0).max(1.0);
        let shaped_leaf = d >= 18.0;
        let lean = if d >= 24.0 { thick } else { 0.0 };
        // the two rows' heights, as shares of the bell
        let rows: [(f64, f64, f64); 2] = if composite { [(0.0, 0.0, 0.42), (PI / 8.0, 0.18, 0.66)] } else { [(0.0, 0.0, 0.4), (PI / 8.0, 0.2, 0.7)] };
        let at = DVec3::new(axis.x, axis.y, z0 as f64);
        let leaves = move |q: DVec3| {
            let plan = q.truncate();
            let rho = norm(plan, square);
            let angle = plan.y.atan2(plan.x);
            let mut best = f64::INFINITY;
            for (turn, from, to) in rows {
                let (low, high) = (from * h, to * h);
                if q.z < low - 1.0 || q.z > high + 1.0 {
                    continue;
                }
                let u = ((q.z - low) / (high - low)).clamp(0.0, 1.0);
                // (the two leaves either side, and the nearer kept: rounded to one, a place half way between two went to whichever the rounding of its angle chose, and a capital was a cell off its own quarter turn)
                let k = ((angle - turn) / (PI / 4.0)).floor();
                for k in [k, k + 1.0] {
                    let off = angle - turn - k * PI / 4.0;
                    let s = off * rho;
                    let full = TAU * bell(q.z) / 8.0 * 0.95;
                    // wide below, pointed at the tip; lobed from 18 across
                    let mut wide = full * (PI * (0.15 + 0.85 * u)).sin().max(0.0).powf(0.7);
                    if shaped_leaf {
                        wide *= 0.88 + 0.12 * (TAU * 3.0 * u).cos();
                    }
                    let rib = if shaped_leaf && s.abs() < 1.0 { 0.75 } else { 0.0 };
                    let tip = lean * ((u - 0.75) / 0.25).max(0.0);
                    let out = if shaped_leaf { thick + rib + tip } else { thick * (PI * u).sin() };
                    let leaf = (rho - bell(q.z) - out).max(s.abs() - wide / 2.0).max(low - q.z).max(q.z - high);
                    best = best.min(leaf);
                }
            }
            best
        };
        // the scrolls under the abacus's corners: small ones, or Ionic ones for Composite
        let corner = lattice_half(axis, self.abacus_half()) * std::f64::consts::SQRT_2;
        let v = if composite { Self::volute_radius(d) } else { (d / 12.0).max(1.5) };
        let eye_r = (v / 8.0).max(1.0).min(v / 2.0);
        let grooved = composite || d >= 48.0;
        let scrolls: [Volute; 4] = std::array::from_fn(|k| {
            // (the diagonals' directions exactly, from their signs: a cosine of a quarter turn a hair off 0 left one scroll a cell different from the others)
            let out = DVec2::new([1.0, -1.0, -1.0, 1.0][k], [1.0, 1.0, -1.0, -1.0][k]) * std::f64::consts::FRAC_1_SQRT_2;
            let out3 = DVec3::new(out.x, out.y, 0.0);
            let half = if composite { (0.6 * v).max(1.0) } else { (v / 2.0).max(1.0) };
            // (in from the corner by its own thickness too, which lies across the diagonal: so that it stays under the abacus)
            Volute { eye: out3 * (corner - v - half * std::f64::consts::FRAC_1_SQRT_2) + DVec3::Z * (h - v), along: DVec3::new(-out.y, out.x, 0.0), out: out3, up: DVec3::Z, v, half, eye_r, turns: volute_turns(v, eye_r), grooved }
        });
        // Each scroll on the end of a stalk springing from the bell, a fin
        // as thick as the scroll along its diagonal under the abacus: the
        // caulicoli and helices that carry the corners. Without it a scroll
        // under a corner of the abacus hung in the air beside the bell,
        // which at 24 across is ten cells away.
        let stalks = move |q: DVec3| {
            scrolls.iter().map(|s| {
                let out = q.truncate().dot(s.out.truncate());
                let across = q.truncate().dot(s.along.truncate());
                (across.abs() - s.half).max(out - (corner - v - s.half * std::f64::consts::FRAC_1_SQRT_2)).max(-out).max(h - 2.0 * v - q.z).max(q.z - h)
            })
            .fold(f64::INFINITY, f64::min)
        };
        // an echinus ring under the Composite's scrolls
        let echinus = move |q: DVec3| if composite { (norm(q.truncate(), square) - (bell(q.z) + 0.06 * d)).max(0.66 * h - q.z).max(q.z - 0.8 * h) } else { f64::INFINITY };
        let detail_at = move |q: DVec3| scrolls.iter().map(|s| s.distance(q)).fold(leaves(q).min(stalks(q)), f64::min);
        let detail: Solid3 = Arc::new(move |p: DVec3| detail_at(p - at));
        let solid: Solid3 = Arc::new(move |p: DVec3| {
            let q = p - at;
            let body = (norm(q.truncate(), square) - bell(q.z)).max(-q.z).max(q.z - h);
            body.min(detail_at(q)).min(echinus(q))
        });
        shaped(z0, z1, axis, corner + 2.0, CAPITAL, solid, Some(detail))
    }

    /// The Corinthian abacus: a square slab whose sides are made concave
    /// from 32 across, a fleuron on the middle of each side from 40.
    fn corinthian_abacus(&self, axis: DVec2, z0: i32, z1: i32) -> Slab {
        let d = self.d;
        if d < 32.0 {
            return block(z0, z1, axis, self.abacus_half(), CAPITAL);
        }
        let half = lattice_half(axis, self.abacus_half());
        let hollow = (0.06 * d).round().max(1.0);
        let h = (z1 - z0) as f64;
        let fleuron = d >= 40.0;
        let at = DVec3::new(axis.x, axis.y, z0 as f64);
        // a boss on the middle of each side, standing a cell proud of the side's hollow there
        let rose = move |q: DVec3| {
            if !fleuron {
                return f64::INFINITY;
            }
            let (x, y) = (q.x.abs(), q.y.abs());
            let (along, out) = if x >= y { (q.y, x) } else { (q.x, y) };
            (DVec2::new(along, q.z - h / 2.0).length() - (h / 2.0).max(1.0)).max(out - (half - hollow + 1.0))
        };
        let detail: Solid3 = Arc::new(move |p: DVec3| rose(p - at));
        let solid: Solid3 = Arc::new(move |p: DVec3| {
            let q = p - at;
            let (x, y) = (q.x.abs(), q.y.abs());
            // each side drawn in by `hollow` at its middle, as an arc through the corners
            let side = |out: f64, along: f64| out - (half - hollow * (1.0 - (along / half).powi(2)).max(0.0));
            let slab = side(x, q.y).max(side(y, q.x)).max(-q.z).max(q.z - h);
            slab.min(rose(q))
        });
        shaped(z0, z1, axis, half + 1.0, CAPITAL, solid, Some(detail))
    }

    /// A pedestal under the column: a die the plinth's width with a base
    /// and a cap standing out from it by a margin, each joined to the die
    /// by a chamfer (Vignola's pedestal, a third of the column's height).
    fn pedestal(&self, axis: DVec2, z0: i32, z1: i32, slabs: &mut Vec<Slab>) {
        let h = z1 - z0;
        let m = self.margin();
        let die = lattice_half(axis, self.plinth_half());
        let band = ((h as f64) / 10.0).round().max(1.0) as i32;
        let chamfer = (m as i32).min((h - 2 * band) / 4).max(0);
        slabs.push(block(z0, z0 + band, axis, die + m, PEDESTAL));
        if chamfer > 0 {
            slabs.extend(turned(z0 + band, z0 + band + chamfer, axis, PEDESTAL, true, |s| {
                s.slope(chamfer as f64, die + m, die);
            }));
        }
        slabs.push(block(z0 + band + chamfer, z1 - band - chamfer, axis, die, PEDESTAL));
        if chamfer > 0 {
            slabs.extend(turned(z1 - band - chamfer, z1 - band, axis, PEDESTAL, true, |s| {
                s.slope(chamfer as f64, die, die + m);
            }));
        }
        slabs.push(block(z1 - band, z1, axis, die + m, PEDESTAL));
    }

    /// The entablature over a row of `count` pillars `pitch` apart, the
    /// first at `axis`, from `z0`, `h` tall: architrave (three tenths),
    /// frieze (a third) and cornice (the rest), swept round a rectangle as
    /// deep as the top of the shaft and running the row's length. The
    /// architrave of Ionic and Corinthian orders has three fasciae, each a
    /// cell proud of the one below; a Doric frieze has triglyphs over each
    /// column and each space between, three upright bands with two grooves
    /// a cell deep; the cornice has dentils, blocks a cell wide with
    /// one-cell gaps, from 32 across (architecture.md §1.3, step 8).
    fn entablature(&self, axis: DVec2, pitch: i32, count: i32, z0: i32, h: i32, slabs: &mut Vec<Slab>) {
        let d = self.d;
        let middle = DVec2::new(axis.x + (pitch * (count - 1)) as f64 / 2.0, axis.y);
        let deep = lattice_half(axis, self.r1.max(1.0));
        let core = DVec2::new(deep + (pitch * (count - 1)) as f64 / 2.0, deep);
        let hf = h as f64;
        let architrave = (0.3 * hf).round().max(1.0);
        let frieze = (0.35 * hf).round().max(1.0);
        let cornice = (hf - architrave - frieze).max(1.0);
        let fasciae = !matches!(self.order, Order::Tuscan | Order::Doric | Order::Pier | Order::Cushion | Order::Clustered) && architrave >= 3.0;
        let bed = (0.45 * cornice).round().max(1.0);
        let project = bed.max(1.0);
        let dentils = d >= 32.0 && bed >= 2.0;
        let mut section = Section::from(z0 as f64);
        if fasciae {
            let third = (architrave / 3.0).floor();
            section.flat(third, 0.0).flat(third, 1.0).flat(architrave - 2.0 * third, 2.0);
        } else {
            section.flat(architrave, 0.0);
        }
        section.flat(frieze, 0.0);
        let dentil_band = if dentils { (bed / 2.0).round().max(1.0) } else { 0.0 };
        section.flat(dentil_band, 0.0).slope(bed - dentil_band, 0.0, project).flat(cornice - bed, project);
        let fill = Arc::new(section.closed(-core.min_element() - 1.0));
        let (dentil_from, dentil_out) = (z0 as f64 + architrave + frieze, (project / 2.0).round().max(1.0));
        let triglyphs = self.order == Order::Doric;
        let band = (d / 6.0).round().max(1.0);
        let glyph = 3.0 * band + 2.0;
        let (frieze_from, frieze_to) = (z0 as f64 + architrave, z0 as f64 + architrave + frieze);
        // the outermost triglyph: over the last column
        let last = (pitch * (count - 1)) as f64 / 2.0 + 1e-9;
        // (whether the middle is a cell's middle, which the dentils are counted from, so that they are their own mirror image about it)
        let on_cell = [0, 1].map(|k| (middle[k] - middle[k].floor() - 0.5).abs() < 0.25);
        let solid: Solid3 = Arc::new(move |p: DVec3| {
            let q = p.truncate() - middle;
            let out = outward(q, core);
            let mut d = fill.eval(DVec2::new(out, p.z));
            // (the faces along the row, front and back, carry the triglyphs; the ends are plain)
            let face = q.y.abs() - core.y;
            if triglyphs && p.z > frieze_from - 1.0 && p.z < frieze_to + 1.0 {
                // over each column and each space between: half a pitch apart
                let step = pitch as f64 / 2.0;
                let k = if step > 0.0 { (q.x / step).round() } else { 0.0 };
                if (k * step).abs() <= last {
                    let off = q.x - k * step;
                    let glyph_box = (off.abs() - glyph / 2.0).max(face - 1.0).max(frieze_from - p.z).max(p.z - frieze_to);
                    // its two grooves, a cell wide, between its three bands, back to the frieze's face
                    let groove = ((off.abs() - (band / 2.0 + 0.5)).abs() - 0.5).max(-face);
                    d = d.min(glyph_box.max(-groove));
                }
            }
            if dentil_band > 0.0 && p.z > dentil_from - 1.0 && p.z < dentil_from + dentil_band + 1.0 {
                // Blocks a cell wide with a cell between, along every face,
                // counted from the middle: the cell at the middle (or the
                // two either side of a middle on a lattice line) a block.
                let (k, along) = if q.x.abs() - core.x > q.y.abs() - core.y { (1, q.y) } else { (0, q.x) };
                let c = if on_cell[k] { along.abs() } else { along.abs() - 0.5 };
                let i = c.round();
                let across = if (i as i64).rem_euclid(2) == 0 { (c - i).abs() - 0.5 } else { 0.5 - (c - i).abs() };
                let block = (out - dentil_out).max(across).max(dentil_from - p.z).max(p.z - (dentil_from + dentil_band));
                d = d.min(block);
            }
            d
        });
        let reach = core.max_element() + project + 2.0;
        let mut slab = Slab::new(z0, z0 + h, middle, reach, ENTABLATURE, Shape::Shaped { solid, detail: None });
        // (a rectangle: its box along x is the row's)
        slab.lo = [(middle.x - core.x - project).floor() as i32 - 1, (middle.y - core.y - project).floor() as i32 - 1];
        slab.hi = [(middle.x + core.x + project).ceil() as i32 + 1, (middle.y + core.y + project).ceil() as i32 + 1];
        slabs.push(slab);
    }
}
