//! Grass: a lawn laid out by rule, as furniture is, with no fitting.
//!
//! A lawn is a height field with things standing on it. The ground has one
//! height at each place, so every brick of it can be written down from
//! that height: the soil as a column under each cell, the water as the
//! cells between the bed and the water's level, a blade as a column a
//! cell wide with a sloped brick for its tip. [`Ground`] is the height
//! field, and what stands where on it; [`Model`] is the bricks.
//!
//! It was first built as a tree is ([`crate::tree`]): soil, water and
//! every blade were parts of one solid, and the general fitter sampled
//! that solid's distance function over every cell of its box. Measured on
//! a lawn 180 cells by 120 with 24 touches of the brush, that was 15.6
//! million samples for 63,500 bricks: 3.4 s on one thread and 0.53 s on
//! sixteen, of which filing the 27,800 parts took 0.13 s, the samples
//! 0.37 s and the colours 0.01 s. Each touch of the brush built all of it
//! again. Laid out, the same lawn is a few milliseconds (see
//! docs/performance.md), because nothing is searched for: a fitter is the
//! tool for a form whose bricks are not known beforehand, and a lawn's
//! are.
//!
//! A shader was the other way to make it faster, sampling the distance
//! function on the graphics card. It would have kept the fitting and all
//! its samples, and GLSL does not fix how its arithmetic rounds
//! (<https://registry.khronos.org/OpenGL/specs/es/3.0/GLSL_ES_Specification_3.00.pdf>,
//! section 4.5.1), so two cards could build different bricks from one
//! form. Not sampling at all is both faster and exact.
//!
//! The lawn is built in square tiles of ground, [`TILE`] cells a side,
//! each from nothing but the ground under it and a little way round it.
//! Tiles are shared out over the processor's cores and put end to end in
//! their own order ([`crate::par`]), so the bricks are the same on any
//! number of threads. And a touch of the brush changes only the bricks of
//! the tiles it reaches, which is what lets the editor give the graphics
//! card those tiles alone.
//!
//! And what lets a touch cost by the ground it changes and not by the
//! lawn's size: the ground and each tile's bricks are kept from one build
//! to the next (the module `kept`), so a build works out the heights the
//! touch reaches and lays the tiles whose ground is no longer what they
//! were laid from.

use crate::par::Threads;
use crate::shapes::{CellBrick, Special, CUBE};
use crate::tree::{ground, ground_on, hash, Lay, Run, Sculpt, BED, LEAF, LEAF_DARK, LEAF_LIGHT, LEAST_RANGE, SAND, STONE, TRUNK, WATER};

/// The parts a lawn has besides those every plant has
/// ([`crate::tree::TRUNK`] to [`crate::tree::STONE`], which for a lawn are
/// its soil, three greens, the bed of a pond, water, sand and stones).
/// The darker of the two tones of a cliff of bare soil; the other is the soil's own.
pub const CLIFF: u8 = 8;
/// A cliff of rock: most of its beds, the darker beds, and the paler.
pub const ROCK: u8 = 9;
pub const ROCK_DARK: u8 = 10;
pub const ROCK_LIGHT: u8 = 11;
/// The top of a rock: a ledge, weathered or mossy, and snow in winter.
pub const LEDGE: u8 = 12;
/// White water, where a fall lands.
pub const FOAM: u8 = 13;
/// A reed's leaf, and the darker run at its foot. Reeds had the blades'
/// greens, which was right while every ground was green; a desert's blades
/// are sand (the user, 2026-11-19), and its reeds came out sand-coloured
/// with them, which the user called a bug. A reed by water is green in any
/// climate, so it has colours of its own.
pub const REED_LEAF: u8 = 14;
pub const REED_FOOT: u8 = 15;

/// The most [`Lay::cliffs`] may be.
pub const MOST_CLIFFS: i32 = 3;

/// The deepest water may stand under a lawn ([`Grass::water`]).
pub const MOST_WATER: i32 = 40;

/// How steep the slope at a landscape's edge is when nothing says
/// ([`Grass::slope`]), as a grade: cells down for every hundred across.
///
/// 50, one down for two across (27 degrees), because it is the steepest
/// grade on which grass still grows whole with **Cliffs** at 2, where
/// Randomize puts it. Grass begins to thin at three quarters of the first
/// threshold, 0.75 at 2, and the steepness is taken as up to 1.15 times
/// what it is where a cliff's edge wanders (see `Ground::after`), so the
/// least grade that thins it is 0.65. A gentler default spends lawn: a
/// landscape raised 16 then has a bank 32 cells wide all round, a fifth
/// of a lawn 180 across. And a player walks up it: the ground steps a
/// cell at a time with a sloped brick in each step, and Unreal's
/// characters walk up to 44.77 degrees unless a game changes it
/// (`WalkableFloorAngle`,
/// <https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Engine/GameFramework/UCharacterMovementComponent>).
/// Brickadia's own limit and step height are still to be measured
/// (docs/plan/README.md, question 38).
///
/// The range is 25 to 100. One in four is about as gentle as a bank can
/// be before it takes up the lawn (64 cells round a landscape raised 16),
/// and one in one, 45 degrees, is the steepest a player can be counted
/// on to walk up at Unreal's default. At 100 a bank is bare soil where
/// **Cliffs** is 2 or 3, as any slope that steep is.
pub const USUAL_SLOPE: i32 = 50;
/// Steeper than 100 (45 degrees) a bank is no longer walked up by a player
/// at Unreal's default, and reads as a cliff where **Cliffs** is on; the user
/// asked for steeper banks all the same (2026-11-19), so that lowering the
/// ground grows the landscape by less. 1000 is a grade of ten down for one
/// across, 84 degrees: near vertical, where a wall would be.
/// See [`USUAL_SLOPE`].
pub const LEAST_SLOPE: i32 = 25;
/// See [`USUAL_SLOPE`].
pub const MOST_SLOPE: i32 = 1000;

/// The least, the most and the usual of [`Grass::depth`], how far under
/// its level a landscape's ground may be dug, in cells. Lowering the ground
/// grows the landscape outward by the bank down to the deepest ground, so
/// the depth is what holds the growth: at most `depth / slope` cells to a
/// side (the user, 2026-11-19, "Grows, capped"). 24 is half again as deep
/// as Randomize's deepest pond (its lower pond, water and 8 to 12 under it),
/// so it changes no landscape from Randomize, and holds the growth of a new
/// lawn at the usual one in two to 48 cells a side. 80 is as deep as a
/// landscape 160 across can stand over its foot at one in one; 4, a cell
/// under the usual water, a lawn with puddles and no ponds.
pub const DEPTH: (i32, i32, i32) = (4, 80, 24);

/// How curvy a new landscape's edge is ([`Grass::curvy`], 0 to 100). Up to
/// 30 the corners round off, until at 30 the edge is the smooth curve the
/// dots pull towards (see `crate::spec::rounded`); from there it wobbles, up to six cells in and out at
/// 100, by the seed. 50 is rounded and a little irregular, as ground is
/// where nobody laid it out with a rule: the user, 2026-11-19, "currently
/// the lawn starts square". Higher, a lawn's edge is a coastline, which is
/// a choice and not where to start.
pub const USUAL_CURVY: i32 = 50;

/// How far in and out the edge wobbles at a Curviness of 100, in cells.
pub const WOBBLE: f64 = 6.0;

/// How rough a new lawn's ground is ([`Grass::rough`]): a little over a
/// third of the way to rugged, where a hill's flanks step in terraces of
/// one to four cells with lumps on them and its outline is still the
/// brush's. Rugged, a hill is ledges and knobs, which is a crag and not a
/// usual hill; and anything under a quarter still reads as the even
/// staircase the user did not want (2026-11-19).
pub const USUAL_ROUGH: i32 = 40;

/// The least and most of [`Grass::river`] and [`Grass::pond`], and what a
/// lawn starts at; 100 is the base width and size, which the percentages
/// are of.
///
/// A lawn starts at 150: the user asked for wider rivers and larger
/// ponds (2026-11-19), and half as wide again is a stream of five cells of
/// water, which a player crosses in a jump and not a step, and a river
/// whose hollows overlap into one water twice as wide as before. Under 50
/// a stream is a cell of water, and a pond on a small lawn is a puddle;
/// over 300 the ponds of a lawn 180 by 120 run into one another and the
/// fall's lower pond takes the low side of the lawn.
pub const RIVER: (i32, i32, i32) = (50, 300, 150);

/// The least and most of [`Grass::shore`], and what it starts at, in cells
/// from the water: four was the beach every pond had before it was a
/// setting, and twenty, four studs, is wider than a lawn's usual pond is
/// across.
pub const SHORE: (i32, i32, i32) = (0, 20, 4);

/// The least River width in a plated style (the user, 2026-11-20: "To make
/// shores and beds have plates, the minimum river width may be
/// increased"). A stream's water is the cells whose middles are less than
/// [`stream_wide`] from its middle, so across a stream running along a row
/// of cells it is five cells or more wherever it lies on the stud grid if
/// that reach is over two and a half cells: 1.7 times 150% is 2.55. Five
/// cells, a stud, is what a bed of whole plates needs: of the two blocks
/// a stream five cells wide can lie across, one has three of its five
/// rows in the water, more than half, and is a block of water (see
/// `plated::lay_out`), where a stream four cells wide can lie two and two
/// across two blocks, neither of them more than half water, and the stream
/// is broken there. The banks are whole studs at any width: each is the
/// dry block beside the water, which takes the cells of the stream over
/// its whole studs as shore. 150% is also what a new lawn starts at.
pub const PLATE_RIVER: i32 = 150;

/// The least and most of [`Grass::protrude`], and what it starts at: a
/// tenth of the island's narrower width, a lip of rock under it, to one
/// and a half times it, a spire; half, an island about as deep under its
/// middle as a hill is wide, which is the shape of the floating islands
/// of illustration (a cone or a bowl under a level top).
pub const PROTRUDE: (i32, i32, i32) = (10, 150, 50);

/// How far in height the slope at a landscape's edge eases into the
/// ground it meets, in cells (see [`edged`]). The bend is this divided by
/// the slope across: four cells at one in two. Under a cell it would be a
/// crease, as the ground is laid in bricks a cell tall; much over two,
/// and the bank under a low rise would be all bend and no slope.
const KNEE: f64 = 2.0;

/// How tall a lawn's blades are and how far it reaches to each side of its
/// line when nothing says: short and thick, a lawn. Longer and thinner,
/// rough grass.
///
/// The reach is 48, and a new lawn's line runs [`USUAL_LINE`] to each
/// side of its middle, so a new lawn is 144 by 96. The user chose a wider
/// new lawn (2026-11-18) once its edge sloped: a new lawn was a strip 100
/// by 40, and sloped at the usual one in two its middle, 20 from either
/// long side, held no hill over 10 high. Under the slope the ground
/// stands no higher than half its distance from the outline, and the
/// middle of a patch 96 across is 48 from its long sides: room for 24,
/// so a hill brushed 20 high there keeps its full height with the bank's
/// bend ([`KNEE`]) to spare. 20 is the height of a usual hill: Randomize
/// makes its table about 21 high on a lawn 180 by 120 and its ridge's
/// hills 7 to 17, and the editor's test of the brush drags a hill to 14.
/// A waterfall from Randomize needs an outline 36 across at that slope
/// (see [`land`]), which this is well over: the reach to each side alone
/// is 48. Not larger, since a lawn's bricks and its build go with its
/// area: this is 3.5 times the strip's, 18,000 bricks with a hill in it,
/// against 28,000 for a lawn 180 by 120 with 24 touches.
pub const USUAL_SIZE: (f64, f64) = (5.0, 48.0);

/// How far a new lawn's line runs to each side of its middle, from the
/// first of its three dots to the last: with [`USUAL_SIZE`]'s reach, a
/// patch half as long again as it is wide, 144 by 96. A square would take
/// a line of no length, and a lawn's line is what its dots bend; so a
/// patch longer one way, as the strip was, but not much longer, since the
/// middle's height is set by the narrower way.
pub const USUAL_LINE: f64 = 24.0;

/// The shortest a lawn's blades may be, in cells: under the dozen a plant
/// must be, since a blade is a column with a sloped tip.
pub const LEAST_HEIGHT: f64 = 3.0;

/// How steep the ground is, as rise over run, where grass gives way to
/// bare soil and where soil gives way to rock, for each setting of
/// [`Lay::cliffs`] from 1: 52 and 68 degrees, 45 and 61, 36 and 53.
///
/// 45 and 61 for the middle setting were chosen by looking, starting
/// from 40 and 60. At 40 a hill 16 high made with a brush 24 in range,
/// which is 46 degrees at its steepest and a hill anyone might push up,
/// was bare soil nearly all over: a mound of earth and no cliff. At 45
/// it keeps its grass but for a narrow band, a hill pushed half as high
/// again has a face of soil, and rock begins on a hill taller than its
/// brush's range or on ground cut with a sharp edge.
const STEEP: [(f64, f64); 3] = [(1.28, 2.48), (1.0, 1.8), (0.73, 1.33)];

/// How far apart, in cells of height, the ledges of a rock face are.
const LEDGES: i32 = 4;
use glam::{DVec2, DVec3};
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::sync::{Arc, OnceLock};

mod kept;
pub mod land;
mod plated;
mod settings;
pub mod style;
mod blades;
mod water;
use blades::*;
pub use water::*;
pub use settings::{Grass, GrassTable};

/// How many cells a tile of ground is along each side.
///
/// A touch of the brush is 8 to 50 cells across, so at 32 it reaches four
/// to nine tiles of a lawn's twenty or more, and the rest keep their
/// bricks. A level tile's soil is one brick, so at 16 level ground is
/// four times as many bricks of soil. At 64 a lawn 180 by 120 is six
/// tiles: too few pieces of work to share among sixteen cores, and every
/// touch changes the bricks of most of them. The editor's own tiles (its
/// `tiles` module) are this size or a whole number of these.
pub const TILE: i32 = 32;

/// How far over the ground's own height the top of the soil is. The
/// blades' feet are a cell above the ground and stand a little into the
/// soil, as they always did (soil was balls reaching 1.6 over the ground).
const SOIL_OVER: f64 = 1.6;

/// How thick the skin of soil is, in cells, where the ground is level.
const SKIN: i32 = 2;

/// How far under a stream's water its bed is cut. A bed a cell and a half
/// down, which was tried when the soil was balls, was soil to the water's
/// very surface with water showing in the gaps.
const BED_UNDER: f64 = 2.8;

/// The chance that a cell of a pond's bed has a stone standing on it: one
/// in about a hundred. (It was 6 in 100 of the places of a grid 2.4
/// apart, which is the same number of stones.)
const STONES: f64 = 0.06 / (2.4 * 2.4);

/// The most cells a blade may be tall: its height is the plant's, which
/// may be set far beyond what grass is.
const TALLEST: i32 = 200;

/// What is at one cell of a lawn's ground (see [`Ground::at`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// whether the lawn covers the cell: outside it there is no brick, though the ground still has a height there
    pub covered: bool,
    /// how high the ground is over the floor the lawn lies on, with the streams' channels cut into it
    pub height: f64,
    /// the cell the top of the soil is the floor of: soil fills the cells under it
    pub top: i32,
    /// the top of the water standing here, as a cell's floor; `None` on dry ground
    pub water: Option<i32>,
    /// whether the water here, or nearest here, is a stream's and not a pond's
    pub stream: bool,
    /// which part the soil's skin is here: [`TRUNK`] for soil, [`SAND`] or [`BED`]
    pub skin: u8,
    /// what the ground's steepness makes of it: 0 for ground grass grows on, 1 for a cliff of bare soil, 2 for rock
    pub cliff: u8,
    /// the height water comes down onto the cell from, as a cell's floor, where a stream drops here: the water in the cell reaches up to it
    pub falls_from: Option<i32>,
}

/// water stands in the cell
const WET: u8 = 1;
/// How far from water, in cells either way, a reed may stand (see
/// [`Ground::by_water`]): a stand's blades reach a cell or two from its
/// tuft, so four keeps the reeds on the bank by the water and along a
/// stream (three broke a stream's reeds where its banks are gentle). A tile's
/// piece of ground is cut this far past a grass blade's reach (see
/// `Model::laid`), so a tile laid from its piece finds the same water as
/// the whole lawn.
const BY_WATER: i32 = 4;
/// the water beside the cell is a stream's
const STREAM: u8 = 2;
/// a reed stands in the cell or over it
const REED: u8 = 4;
/// the lawn covers the cell
const COVERED: u8 = 8;
/// the water in the cell is white on top: a fall lands by it
const FOAMS: u8 = 16;
/// the cell is on or beside falling water, and bare rock
const ROCKY: u8 = 32;
/// water would stand in the cell by its level, whether or not it drains away (see `Ground::after`); [`WET`] is where it does stand
const POOL: u8 = 64;
/// the water that would stand in the cell drains away down the slope at the edge: the cell is dry ground, its soil soil, with no water beside it
const DRAIN: u8 = 128;

/// A number from 0 to 1 that changes slowly from cell to cell: the
/// numbers thrown at the corners of squares seven cells a side, eased
/// between (value noise: https://en.wikipedia.org/wiki/Value_noise). By
/// it the edge of a cliff wanders, where steepness alone would draw it
/// as a ring at one height round every hill.
fn wander(x: i32, y: i32, which: i32, seed: u32) -> f64 {
    const SIDE: i32 = 7;
    let (i, j) = (x.div_euclid(SIDE), y.div_euclid(SIDE));
    let ease = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v) = (ease(x.rem_euclid(SIDE) as f64 / SIDE as f64), ease(y.rem_euclid(SIDE) as f64 / SIDE as f64));
    let at = |i: i32, j: i32| hash(i, j, which, seed);
    let (low, high) = (at(i, j) + (at(i + 1, j) - at(i, j)) * u, at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * u);
    low + (high - low) * v
}

/// A number from 0 to 1 that changes slowly from place to place, for any
/// place and not only a cell's: [`wander`]'s value noise, on squares
/// `side` across, for the places of a flood's grid as well as of cells.
fn noise(p: DVec2, side: f64, which: i32, seed: u32) -> f64 {
    let q = p / side;
    let (i, j) = (q.x.floor(), q.y.floor());
    let ease = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v) = (ease(q.x - i), ease(q.y - j));
    let at = |a: i32, b: i32| hash(i as i32 + a, j as i32 + b, which, seed);
    let (low, high) = (at(0, 0) + (at(1, 0) - at(0, 0)) * u, at(0, 1) + (at(1, 1) - at(0, 1)) * u);
    low + (high - low) * v
}

/// The height `h` the touches make at `p`, made rough by `rough` (0 to 1):
/// the user, 2026-11-19, "when mounds are pulled up or down, it results in
/// an ugly 1x1x1 microbrick diagonal staircase, which isn't rough and
/// varied like real terrain."
///
/// A brush's hill is a raised cosine, so its flank rises evenly and a
/// whole cell of height is a step of the same width all the way down: a
/// staircase. Here the flank is broken into terraces whose risers are 1.5
/// to 4 cells tall and whose treads are a fifth to three quarters of each
/// step, both changing slowly over the ground (value noise, on squares 13
/// to 37 cells across), with the levels themselves lifted by noise so that
/// a terrace's edge wanders round the hill instead of following one
/// height. On that go lumps and dips of two sizes, 9 and 4 cells across,
/// up to a cell and a half high on a large hill and less on a small one.
/// How much of each is taken goes by `rough`; and none of it on ground
/// within half a cell of the lawn's level, rising to all of it three cells
/// up or down, so a level lawn stays level and the ground round a pond's
/// water stays where the water was found.
///
/// Terraces as a function of the height, and not noise added to it, since
/// that leaves the ground rising wherever it rose: a hollow that would
/// hold water is only made by the lumps, which are too small to hold a
/// raised pond (it needs a hollow more than four cells deep below its rim
/// with the usual water). Octaves of noise over the whole lawn were the
/// other way, and were not taken: they make rough ground where the user
/// left it level, and give every hill the same texture.
///
/// One place's number from its place and the seed alone, so a touch of
/// the brush works it out for the cells it reaches and no others, and the
/// same lawn is the same ground on any machine.
pub(crate) fn roughened(h: f64, p: DVec2, rough: f64, seed: u32) -> f64 {
    let relief = ((h.abs() - 0.5) / 2.5).clamp(0.0, 1.0);
    if rough <= 0.0 || relief <= 0.0 {
        return h;
    }
    let relief = relief * relief * (3.0 - 2.0 * relief);
    let step = 1.5 + 2.5 * noise(p, 23.0, 50, seed);
    let tread = 0.2 + 0.55 * noise(p, 13.0, 51, seed);
    let lift = step * noise(p, 37.0, 52, seed);
    let t = (h - lift) / step;
    let k = t.floor();
    let rise = ((t - k - tread) / (1.0 - tread)).clamp(0.0, 1.0);
    let terraced = (k + rise * rise * (3.0 - 2.0 * rise)) * step + lift;
    let lumps = 2.0 * (noise(p, 9.0, 53, seed) - 0.5) + (noise(p, 4.0, 54, seed) - 0.5);
    let size = (0.4 + 0.08 * h.abs()).min(1.5);
    h + rough * relief * (terraced - h + size * lumps)
}

/// How far under a floating island's level its underside hangs at each
/// cell of a table `n` cells each way, the first at `first` from the foot,
/// whose distances inside the outline are `far`: `protrude` times the
/// island's narrower width at its deepest. The user, 2026-11-19: "a large
/// rocky bottom of interlocking spheres, ridges, etc., with the protrusion
/// adjustable".
///
/// The underside is the deepest of several shapes at each place, each
/// from the seed:
///
/// - a bowl under the whole island, going down from the outline with the
///   distance inside it ($`0.45\,D\,t^{0.7}`$ for $`t`$ the distance as a
///   share of the greatest), so the rim is a lip and the middle hangs;
/// - lumps, half-spheres flattened or drawn out into ridges two or three
///   times as long as they are wide, a quarter to a half of the width
///   across and a third to two thirds of the depth $`D`$ down, set
///   anywhere a fifth of the way in or more;
/// - one to three tips, narrow and as deep as $`D`$ or nearly, set half
///   way in or more: the craggy point, or several hanging points;
///
/// and on that a little noise of two sizes, 5 and 11 cells across, so the
/// faces are craggy and not smooth bowls. Each shape is the depth of a
/// half-ellipsoid, $`d\sqrt{1 - r^2}`$, so where two overlap the deeper
/// shows: spheres that interlock.
///
/// Worked out once for an outline and kept, as its distances are, and laid
/// as rock in level beds whose pieces join across the cells into slabs
/// (see `Rule::tile`): the volume fitted in bricks as large as its beds
/// allow, and not a brick for each cell of it.
fn underside(far: &[f32], n: [usize; 2], first: DVec2, protrude: f64, seed: u32) -> Vec<f32> {
    let at = |c: usize| first + DVec2::new((c % n[0]) as f64, (c / n[0]) as f64);
    let covered: Vec<usize> = (0..far.len()).filter(|c| far[*c].is_sign_positive()).collect();
    if covered.is_empty() {
        return vec![0.0; far.len()];
    }
    let most = covered.iter().map(|c| far[*c] as f64).fold(1.0, f64::max);
    let (lo, hi) = covered.iter().fold((DVec2::MAX, DVec2::MIN), |(lo, hi), c| (lo.min(at(*c)), hi.max(at(*c))));
    let width = (hi - lo).min_element().max(4.0);
    let deep = protrude * width;
    // (numbers in turn from the seed: each from its own place in the run)
    let mut k = 0;
    let mut next = || {
        k += 1;
        hash(k, 7, 71, seed)
    };
    // a covered cell at least `share` of the greatest distance in, of a few thrown
    let inner = |share: f64, next: &mut dyn FnMut() -> f64| (0..24).map(|_| covered[(next() * covered.len() as f64) as usize % covered.len()]).find(|c| far[*c] as f64 >= share * most).map(at);
    // each shape: its middle, how far across it reaches, how deep, which way it is drawn out and by how much
    let mut shapes: Vec<(DVec2, f64, f64, DVec2, f64)> = Vec::new();
    let tips = 1 + (next() * 3.0) as usize;
    for _ in 0..tips {
        if let Some(c) = inner(0.5, &mut next) {
            shapes.push((c, width * (0.1 + 0.08 * next()), deep * (0.8 + 0.2 * next()), DVec2::from_angle(TAU * next()), 1.0 + 0.4 * next()));
        }
    }
    let lumps = 4 + ((hi - lo).x * (hi - lo).y / 2500.0).min(8.0) as usize;
    for _ in 0..lumps {
        if let Some(c) = inner(0.2, &mut next) {
            let ridge = next() < 0.4;
            shapes.push((c, width * (0.12 + 0.12 * next()), deep * (0.33 + 0.33 * next()), DVec2::from_angle(TAU * next()), if ridge { 2.0 + next() } else { 1.0 + 0.3 * next() }));
        }
    }
    (0..far.len())
        .map(|c| {
            if !far[c].is_sign_positive() {
                return 0.0;
            }
            let p = at(c);
            let t = (far[c] as f64 / most).clamp(0.0, 1.0);
            let bowl = 0.45 * deep * t.powf(0.7);
            let lumpy = shapes.iter().map(|&(middle, reach, down, way, long)| {
                let q = p - middle;
                let r2 = (q.dot(way) / (reach * long)).powi(2) + (q.perp_dot(way) / reach).powi(2);
                if r2 < 1.0 { down * (1.0 - r2).sqrt() } else { 0.0 }
            }).fold(0.0, f64::max);
            let crag = (2.5 * (noise(p, 5.0, 60, seed) - 0.5) + 4.0 * (noise(p, 11.0, 61, seed) - 0.5)) * (deep / 20.0).min(1.0);
            // (at least two cells of rock all round: a lip under the soil at the outline)
            (bowl.max(lumpy) + crag).max(2.0 + 2.0 * t) as f32
        })
        .collect()
}

/// The height `h` of the ground at a place `far` inside a landscape's
/// outline, held under the slope at its edge: no further from the floor
/// than `slope * far`, eased into the ground it meets.
///
/// The ground is held inside a cone that rises from the outline at the
/// slope set: `|h|` is brought down to `slope * far` where it is higher
/// than that. So the bank reaches as far in as the ground is high,
/// `h / slope`, and a higher landscape has a wider bank. Ground dug below
/// the floor is held the same way from underneath, so a pond cut by the
/// outline rises to the floor there and its water never stands against
/// the outline as a wall. Ground the cone does not reach is left as the
/// touches made it, to the bit, so a lawn with nothing near its edge is
/// the lawn it was.
///
/// The lower of the two heights is taken smoothly, by the quadratic
/// smooth minimum (<https://iquilezles.org/articles/smin/>) over [`KNEE`]
/// of height, so the bank runs into the ground above it with no crease.
/// Its slope is a weighted mean of the two slopes it is between, so on
/// level ground the bank is no steeper than `slope`. It is held at or
/// above the floor (a smooth minimum dips under the lower of the two by
/// up to a quarter of the knee where they meet), so the ground at the
/// outline is the floor.
///
/// Easing the height by a factor, `h * smoothstep(far / width)` with the
/// width from the height there, was the other way, and was not taken.
/// The bank's slope would then go by how fast the ground rises inwards as
/// well, and where it rises steeply, as it does at a table near the
/// outline, the product dips: a hollow at the foot of the table, which
/// the flood would fill with a pond. Taking the lower of two heights
/// makes no hollow the ground did not have, since the distance from the
/// outline has no low point inside it.
fn edged(h: f64, far: f64, slope: f64) -> f64 {
    let (high, cap) = (h.abs(), (slope * far).max(0.0));
    let gap = (KNEE - (high - cap).abs()).max(0.0);
    let held = (high.min(cap) - gap * gap / (4.0 * KNEE)).max(0.0);
    held.copysign(h)
}

/// How far under the lawn's level its deepest ground is, in whole cells,
/// from the touches' own heights `was` of the cells the lawn covers
/// (`far` non-negative): how far down its edge comes, which is where its
/// lowest brick is.
///
/// The user, 2026-11-19: "When landscape is pushed down, the lowest point
/// is what the landscape 'sits' on I.E., the ground level of the map.
/// Therefore, the 'edges' of the landscape are still floating about the
/// ground." A build rests on its lowest brick in the game, and a pond's
/// bed was that brick, under the level the edge sloped down to. So the
/// edge comes down to this depth: where it slopes, it slopes on past the
/// outline, a skirt of ground round the lawn down to its foot (see
/// `Ground::after`); where it keeps its height, the soil at the outline is
/// a wall down to it (see `Rule::tile`).
///
/// Carried down outside the outline, and not inside it, nor by lifting the
/// lawn. Any of them stands the lawn this depth over the ground of the map,
/// and the bank between is as wide as the depth over the slope, whichever
/// way it goes. Inside, that bank takes the lawn: a pond dug 12 deep with a
/// slope of one in two took 24 cells off every side, ate into ponds near
/// the outline and took the table from under Randomize's fall on most
/// seeds (tried, 2026-11-19). Lifting the lawn moves its surface, its
/// plants and whatever stands beside it up by the depth of whatever was
/// dug last. Outside, everything on the lawn stays as the user made it, and
/// only the skirt round it grows.
///
/// The touches' heights and not the held ground's: the hold only lifts
/// dug ground, so the edge's foot is never above the deepest bed.
///
/// `grown` is how far outside the outline the landscape reaches, the bank
/// round it (see [`banked`]): its cells count as well, since they are
/// ground the brush may dig like any other.
fn deepest(was: &[f64], far: &[f32], grown: f64) -> f64 {
    was.iter().zip(far).filter(|(_, far)| if grown > 0.0 { **far as f64 >= -grown - 0.5 } else { far.is_sign_positive() }).fold(0.0f64, |deep, (h, _)| deep.max(-h)).ceil()
}

/// The height `h` of the ground at a place `far` inside the outline of a
/// landscape whose deepest ground is `deep` under its level, held under
/// the bank at its edge: no higher than `slope * far + KNEE`, a line through
/// the lawn's level just outside the outline and down to `-deep` at the
/// foot, `(deep + KNEE) / slope` outside it, eased into the ground it meets
/// as [`edged`] eases it, so that it meets level ground at the outline.
///
/// The user, 2026-11-19: lowering the ground grew the landscape outward
/// on a slope, as land9 laid it (a skirt past the outline, see
/// [`deepest`]), but the grown ground "is not interactable": the skirt was
/// laid by a rule of its own, and the brush's touches there did nothing.
/// Here the grown ground is the landscape's like any other: the touches
/// make it as they make the rest, and the bank only holds it down; dug, it
/// stays dug, and the foot goes deeper and the landscape further out.
/// Where nothing is dug the bank is [`edged`]'s, to the bit.
///
/// The surface does not jump when the landscape grows: the bank goes
/// through the lawn's level at the outline whatever the depth, so ground
/// inside the outline is held by the same line however deep the foot is,
/// and only ground outside it, which was not there before, is new.
fn banked(h: f64, far: f64, slope: f64, deep: f64) -> f64 {
    if deep <= 0.0 {
        return edged(h, far, slope);
    }
    // (through the lawn's level a knee's width outside the outline, so that the smooth minimum's dip, which is under both lines where they meet, is outside it too: level ground inside the outline is not touched)
    let cap = slope * far + KNEE;
    let gap = (KNEE - (h - cap).abs()).max(0.0);
    (h.min(cap) - gap * gap / (4.0 * KNEE)).max(-deep)
}

/// How far a place is inside the outline of a lawn that lies along `run`
/// and reaches `spread` to each side of it, filling it if it is `closed`;
/// negative outside. What [`edged`] holds the ground by.
///
/// Inside a closed outline it is the reach plus the distance to the line,
/// and anywhere else the reach less that distance, which is 0 exactly
/// where the lawn stops covering. Both are at most the true distance to
/// where the lawn stops (a way out from inside crosses the line and then
/// goes the reach further), and both change by no more than a cell for a
/// cell, so a bank held to `slope` times this is no steeper than `slope`.
/// Where an outline turns in on itself the true distance is more, and the
/// bank there is a little narrower and gentler than it need be.
fn inside(run: &Run, spread: f64, closed: bool, p: DVec3) -> f64 {
    if closed && run.holds(p) {
        spread + run.distance(p)
    } else {
        spread - run.distance(p)
    }
}

/// The ground under a patch of grass: for each cell of it, how high it
/// is, what its skin is, and what water stands on it.
///
/// Everything else about a lawn is laid on this, and whatever wants to
/// know the lie of the land asks here: [`Ground::at`] and
/// [`Ground::slope`] read one cell of a table. It is made without the
/// bricks, in a millisecond or two, so a rule that places things by the
/// ground (a cliff where it is steep, a waterfall where a stream steps
/// down) need not build the lawn to find out where.
///
/// Cells are the world's: cell `(x, y)` is the square from `(x, y)` to
/// `(x + 1, y + 1)`, as a brick's are.
#[derive(Clone)]
pub struct Ground {
    /// What it was made from, kept so that the next ground can be made
    /// from this one (see [`Ground::after`]); a piece cut out of a ground
    /// for a tile to be laid from has none.
    made: Option<Box<Made>>,
    /// where the plant's foot is, on the floor of its cell: the lawn's own places are measured from here
    stand: DVec3,
    /// the first cell of the table each way, and how many
    lo: [i32; 2],
    n: [usize; 2],
    high: Vec<f64>,
    top: Vec<i32>,
    /// the level of the water the place is beside, as a cell's floor; unused where the lawn has no water
    level: Vec<i32>,
    /// the top of the water in the cell, as a cell's floor: the level, or higher where a stream comes down onto the cell
    over: Vec<i32>,
    skin: Vec<u8>,
    flags: Vec<u8>,
    /// the size of the stone whose middle is here, 0 for none
    stone: Vec<f32>,
    /// what the ground's steepness makes of the cell: 0, 1 for a cliff of soil, 2 for rock
    face: Vec<u8>,
    /// how bare of grass the cell's steepness leaves it: 0 for not at all to 255 for wholly
    bare: Vec<u8>,
    /// whether the lawn has water at all
    watered: bool,
    /// The lowest a brick of the lawn may be, as a cell's floor: the foot
    /// of its edge, which comes down as far as its deepest bed (see
    /// [`deepest`]); `i32::MIN` where nothing holds it.
    foot: i32,
    /// A floating island's underside: the floor of the lowest cell of rock
    /// under each cell, `i32::MAX` where there is none (see [`underside`]).
    /// Empty for a lawn that is no island.
    hang: Vec<i32>,
    /// How far outside its dots' outline the landscape reaches, in cells:
    /// the bank down to its foot (see [`banked`]).
    grown: f32,
    /// How far under its level the touches dig it at the deepest, in whole
    /// cells, before **Max depth** holds the ground up: deeper than
    /// [`Grass::depth`], the brush asked for more than was built, which the
    /// editor says (see [`Ground::dug`]).
    dug: f32,
    /// In a plated style, what the stud grid's blocks make of each cell
    /// and the ramps on them (see [`plated`]); empty in Blades, whose
    /// ground is as it always was.
    plated: plated::Plated,
}

/// What a ground was made from, besides the touches: where the lawn is
/// and what water it has. Two grounds of one site differ by their touches
/// alone. Numbers are kept as their bits, so that two sites are the same
/// only where every number of them is the very same number.
#[derive(Clone, PartialEq)]
struct Site {
    base: [u64; 3],
    spread: u64,
    run: Vec<[u64; 3]>,
    closed: bool,
    water: Option<u64>,
    levels: u8,
    cliffs: u8,
    edge: Option<u64>,
    rough: u64,
    stream: u64,
    island: Option<u64>,
    curve: Vec<[u64; 3]>,
    curvy: u64,
    wobble: u64,
    depth: Option<u64>,
    seed: u32,
    /// how the ground is dressed: a plated ground's tops are its plates' (see [`plated`])
    style: style::Style,
    /// how wide the sand is round the water ([`Grass::shore`])
    shore: i32,
}

impl Site {
    fn of(base: DVec3, spread: f64, lay: &Lay, seed: u32, grass: &Grass) -> Site {
        let bits = |v: DVec3| v.to_array().map(f64::to_bits);
        Site { base: bits(base), spread: (if lay.closed && spread <= 0.5 { 0.0 } else { spread.max(0.0) }).to_bits(), run: lay.run.iter().map(|p| bits(*p)).collect(), closed: lay.closed, water: lay.water.map(f64::to_bits), levels: lay.levels, cliffs: lay.cliffs, edge: lay.edge.map(f64::to_bits), rough: lay.rough.to_bits(), stream: lay.stream.to_bits(), island: lay.island.map(f64::to_bits), curve: lay.curve.iter().map(|p| bits(*p)).collect(), curvy: lay.curvy.to_bits(), wobble: lay.wobble.to_bits(), depth: lay.depth.map(f64::to_bits), seed, style: grass.style, shore: grass.shore }
    }
}

/// See [`Ground::made`].
#[derive(Clone)]
struct Made {
    site: Site,
    touches: Vec<Sculpt>,
    /// how high the sculpted ground is at each cell, before any stream is cut into it, and before it is held under the slope at the edge
    was: Vec<f64>,
    /// the same made rough ([`roughened`]): kept, so that a touch works it out only where it reaches
    rough: Vec<f64>,
    /// How far each cell of `was` is inside the outline ([`inside`]).
    /// Worked out once for an outline and kept with it, since a touch
    /// changes heights and not where the outline is: as many as there are
    /// cells, each asking every piece of the line how far off it is.
    far: Vec<f32>,
    /// How far each cell of the skirt is inside the outline (so, less than
    /// nothing), in the order of the table's rows; and how many cells wide
    /// the skirt was, which its table goes by.
    far_ring: Vec<f32>,
    ring: usize,
    /// a floating island's underside, how far under the lawn's level it hangs at each cell of `was` (see [`underside`]); empty for a lawn that is no island
    under: Vec<f32>,
    /// how far under its level the landscape's deepest ground was, which how far it grew goes by
    deep: f64,
    waters: Option<Waters>,
    /// the cells marked [`REED`]
    reeded: Vec<u32>,
    /// The cells [`spill`] changed, with what they were before it: put back
    /// before the next build, which may keep the tables and work out only
    /// the cells a touch reaches, so that a pond no longer open to the edge
    /// is not left with the water of one that was.
    spilled: Vec<Spilled>,
}

/// A cell [`spill`] changed, as it was before: its number in the table,
/// its soil's top, its water's level and top, its flags, its skin and
/// whether it was covered.
#[derive(Clone, Copy)]
struct Spilled {
    c: u32,
    top: i32,
    level: i32,
    over: i32,
    flags: u8,
    skin: u8,
}

/// How far a fall off a floating island's edge drops into the air before
/// it is spray, in cells: a fall to nothing would be a column hanging from
/// the lip to the world's floor.
const ISLAND_FALL: i32 = 8;

/// How high over its water a shore [`Grass::shore`] cells wide reaches,
/// in cells: a beach rises gently, three tenths of a cell for each cell
/// across, so the usual four reach 1.2 over the water, as the sand always
/// did. Without the rise a wider shore would stop where a bank climbs 1.2
/// over the water, and be no wider on any slope.
fn shore_rise(shore: i32) -> f64 {
    1.2 * (shore as f64 / 4.0)
}

/// The lawn's own water in hollows open to the landscape's edge, which
/// drains away (see [`DRAIN`]), standing instead at the lowest point of
/// each hollow's rim, and running over the rim there and down to the
/// landscape's foot as a fall (the user, 2026-11-20: a pond dug at the edge
/// "is created cut off by the edge of the landscape, and it becomes grass
/// surrounded by pond edges ... it should create waterfalls instead at the
/// edge of the landscape"; the user chose the level, the rim's lowest
/// point).
///
/// The rim's lowest point is where a priority flood from the landscape's
/// edge inwards (as `Waters::found` floods for raised ponds) reaches the
/// hollow: every covered cell's spill height, the lowest a path out of it
/// over the ground must climb to. The cell there is the lip.
///
/// The water's top is the lip's soil top: the pond is full to the brim at
/// its outlet, as a pond with an outflow is, and stands in every cell of
/// the hollow inside the rim whose soil is under that. (It was the spill
/// height of the ground taken down to a whole cell, about two cells under
/// the soil's top, [`SOIL_OVER`]: the water stood only in the hollow's deep
/// middle, and the ground the brush dug from there to the rim was dry
/// grass with the fall beyond it, "a river going off towards the border
/// got cut off by grass", as the user saw it, 2026-11-20.) The cells from
/// the water's edge to the lip, whose soil is level with the water's top,
/// are its outflow: a channel three cells wide cut a cell into the rim,
/// along which the water runs at the pond's level to the lip. So the water
/// is one from the pond to the fall, and a fall is laid only where that
/// channel reaches the lip from the water. A natural outflow, and not a
/// stream running down from the pond: water over a sill is level with the
/// pond behind it until it goes over.
///
/// The beach goes with the water: the sand that ringed the lawn's level
/// round the dry hollow is soil again, and sand rings the new level, on
/// the ground inside the rim. And the ground round the hollow that was by
/// the lawn's level is by the new one: the grass thins and the reeds stand
/// by the water that is there, and not by a level no water stands at,
/// which left a ring of bare soil with reeds in it round the dry hollow.
///
/// From the lip the fall goes down the steepest way,
/// cell by cell over covered ground, a sheet of water one cell thick whose
/// every cell reaches up to the one before (as a stream's fall does, see
/// `Waters`), on bare rock, to where the ground stops falling: on a sloped
/// edge the landscape's foot, where it lands in white water and a pool a
/// few cells round. (Marked as a stream's water, which runs: it is not
/// held in as a pond is.) Where the edge is a wall, the fall stands against the
/// wall in the cell outside it, down to the foot, white at the bottom;
/// off a floating island, it drops [`ISLAND_FALL`] cells into the air and
/// ends in spray.
///
/// `floor` is the lawn's level as a cell's floor; `still`, the top of the
/// lawn's own water; `drained`, the cells whose water drains to the edge;
/// `foot`, the landscape's foot as a cell's floor (`None` for an island);
/// `shore`, how wide the beach is round a new level ([`Grass::shore`]).
/// Returns what it changed (see [`Made::spilled`]).
fn spill(made: &mut Ground, floor: i32, still: i32, drained: &[bool], foot: Option<i32>, shore: i32) -> Vec<Spilled> {
    use std::{cmp::Reverse, collections::BinaryHeap};
    let n = made.n;
    let cells = n[0] * n[1];
    let mut changed: Vec<Spilled> = Vec::new();
    if !drained.iter().any(|d| *d) {
        return changed;
    }
    let covered = |made: &Ground, c: usize| made.flags[c] & COVERED != 0;
    let around4 = |c: usize| {
        let (i, j) = ((c % n[0]) as i64, (c / n[0]) as i64);
        [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)].into_iter().map(move |(di, dj)| (i + di, j + dj)).map(move |(i, j)| (i >= 0 && j >= 0 && i < n[0] as i64 && j < n[1] as i64).then(|| j as usize * n[0] + i as usize))
    };
    // (the cells to each side of `c` across the way from `was` to it)
    let across = |c: usize, was: usize| {
        let side = if (c as i64 - was as i64).abs() == 1 { n[0] as i64 } else { 1 };
        [c as i64 - side, c as i64 + side].into_iter().filter(move |m| *m >= 0 && (*m as usize) < cells && (side != 1 || (*m as usize) / n[0] == c / n[0])).map(|m| m as usize)
    };
    // the flood, from the covered cells at the edge of what is covered inwards
    let key = |h: f64| (h * 1024.0).round() as i64;
    let mut fill = vec![f64::NAN; cells];
    let mut heap = BinaryHeap::new();
    for c in (0..cells).filter(|c| covered(made, *c)) {
        if around4(c).any(|m| m.is_none_or(|m| !covered(made, m))) {
            fill[c] = made.high[c];
            heap.push(Reverse((key(made.high[c]), c)));
        }
    }
    // (Only as far as it matters. The flood goes up by height (the cells
    // come off the heap lowest first, and none is given a height under the
    // one it was reached from), and all that is asked of it past the
    // drained cells' own spill heights is whether a cell is under or over
    // one of them. So once every drained cell has its height and the next
    // cell off the heap is over the highest of them, every cell not yet
    // reached is over it too, and is given an endless height, which
    // answers every such question as its own would have. On a deep-dug
    // lawn 600 by 480 with a sloped edge the flood was 40 to 90 ms a
    // build over its 645,000 cells, most of it the high ground the water
    // never reaches; see docs/performance.md.)
    let mut left = drained.iter().filter(|d| **d).count();
    let mut highest = f64::NEG_INFINITY;
    for c in (0..cells).filter(|c| drained[*c] && !fill[*c].is_nan()) {
        (left, highest) = (left - 1, highest.max(fill[c]));
    }
    while let Some(Reverse((k, c))) = heap.pop() {
        // (a key is the height rounded to 1/1024: one under it is under the height)
        if left == 0 && (k - 1) as f64 / 1024.0 > highest {
            for (c, fill) in fill.iter_mut().enumerate() {
                if fill.is_nan() && covered(made, c) {
                    *fill = f64::INFINITY;
                }
            }
            break;
        }
        for m in around4(c).flatten() {
            if covered(made, m) && fill[m].is_nan() {
                fill[m] = made.high[m].max(fill[c]);
                heap.push(Reverse((key(fill[m]), m)));
                if drained[m] {
                    (left, highest) = (left - 1, highest.max(fill[m]));
                }
            }
        }
    }
    // (Each cell changed is kept once, as it was before the first change,
    // in the order first changed. Which cells are kept is marked cell by
    // cell: looked for in the list instead, a cell at a time, it was the
    // whole of a build's time once the bank round a deep-dug landscape
    // drained, 117,000 cells and 2 to 5 seconds a touch on a lawn 600 by
    // 480, see docs/performance.md.)
    let mut noted = vec![false; cells];
    let note = |made: &Ground, c: usize, changed: &mut Vec<Spilled>, noted: &mut [bool]| {
        if !std::mem::replace(&mut noted[c], true) {
            changed.push(Spilled { c: c as u32, top: made.top[c], level: made.level[c], over: made.over[c], flags: made.flags[c], skin: made.skin[c] });
        }
    };
    // The beach round the lawn's own level, where the water drains: the sand
    // reached from a drained cell through drained cells and dry sand is soil
    // again (a beach is laid again round each basin's own level, below).
    // Not sand within the Shore width of water that stands: that is another
    // water's beach, and a wide shore joins the beaches of a whole lawn into
    // one, which the spread cleared to the last cell (shore 10 and 20 on
    // seed 3 had none). (Looked for in the square round the cell, which
    // finds water at once by any beach: sand farther from water than the
    // Shore width is gone already, see `Ground::after`.)
    let reach = shore.max(0);
    let wet_near = |made: &Ground, c: usize| {
        let (x, y) = ((c % n[0]) as i32, (c / n[0]) as i32);
        (y - reach..=y + reach).filter(|y| *y >= 0 && *y < n[1] as i32).any(|y| (x - reach..=x + reach).filter(|x| *x >= 0 && *x < n[0] as i32).any(|x| made.flags[y as usize * n[0] + x as usize] & WET != 0))
    };
    let mut cleared = vec![false; cells];
    let mut front: Vec<usize> = (0..cells).filter(|c| drained[*c]).collect();
    front.iter().for_each(|c| cleared[*c] = true);
    while let Some(c) = front.pop() {
        for m in around4(c).flatten() {
            if !cleared[m] && (drained[m] || (made.skin[m] == SAND && !wet_near(made, m))) && made.flags[m] & WET == 0 {
                cleared[m] = true;
                front.push(m);
            }
        }
    }
    let sand: Vec<usize> = (0..cells).filter(|c| cleared[*c] && made.skin[*c] == SAND).collect();
    for c in sand {
        note(made, c, &mut changed, &mut noted);
        made.skin[c] = TRUNK;
    }
    // (for each cell of water laid here, its basin's spill height: the ground beside it is by that water only on the basin's side of the rim)
    let mut rim_of = vec![f64::NAN; cells];
    // Each basin of the water that drains: the drained cells under their
    // spill height, side by side, which all spill at one height. (Not each
    // hollow of drained cells: on a sloped edge the hollow runs on down the
    // bank to the foot, which spills at its own height, the lowest.)
    let under = |c: usize| drained[c] && !fill[c].is_nan() && fill[c] - made.high[c] > 1e-6;
    // (which basin each cell is in, by number: asked of every cell beside a
    // basin as its lip is looked for, where looking in the basin's list of
    // cells was a search as long as the basin for each)
    let mut basin_of = vec![u32::MAX; cells];
    for start in 0..cells {
        if !under(start) || basin_of[start] != u32::MAX {
            continue;
        }
        let mut basin = vec![start];
        basin_of[start] = start as u32;
        let mut k = 0;
        while k < basin.len() {
            for m in around4(basin[k]).flatten() {
                if under(m) && basin_of[m] == u32::MAX {
                    basin_of[m] = start as u32;
                    basin.push(m);
                }
            }
            k += 1;
        }
        // its rim's lowest point, as the flood found it, and the ground on the basin's side of it
        let spill_at = basin.iter().map(|c| fill[*c]).fold(f64::NEG_INFINITY, f64::max);
        let inside = |c: usize| !fill[c].is_nan() && fill[c] >= spill_at - 1e-6;
        // The lip: a cell beside the basin whose own height is the spill
        // height (the flood reached it from outside, and the basin over
        // it), on the way out: beside the edge of what is covered, or
        // beside ground that drains on out without climbing back to it.
        let in_basin = |c: usize| basin_of[c] == start as u32;
        let outward = |c: usize| around4(c).any(|m| m.is_none_or(|m| !covered(made, m) || fill[m] < spill_at - 1e-6));
        let lip = basin.iter().flat_map(|c| around4(*c).flatten()).find(|c| !in_basin(*c) && covered(made, *c) && (made.high[*c] - spill_at).abs() < 1e-6 && outward(*c));
        // the water's top: the lip's soil top (or, with no lip, where soil at the spill height would be)
        let surface = lip.map_or(floor + (spill_at + SOIL_OVER).round() as i32, |lip| made.top[lip]);
        // (the same as a height of the ground, as a pond's level is: see `Ground::after`)
        let level = (surface - floor) as f64;
        // the water: from the basin, every cell inside the rim whose soil is under its top
        let mut is_wet = vec![false; cells];
        let mut wet: Vec<usize> = basin.iter().copied().filter(|c| made.top[*c] < surface).collect();
        wet.iter().for_each(|c| is_wet[*c] = true);
        let mut k = 0;
        while k < wet.len() {
            for m in around4(wet[k]).flatten() {
                if !is_wet[m] && covered(made, m) && made.flags[m] & WET == 0 && inside(m) && made.top[m] < surface {
                    is_wet[m] = true;
                    wet.push(m);
                }
            }
            k += 1;
        }
        if wet.is_empty() {
            continue;
        }
        // (the beach at the new level: the cleared ground the water reaches, inside the rim, as high as a beach is over its water)
        // (and no more than the Shore width from the water, by steps side by side: along a bank the band of that height runs on round the whole landscape)
        let mut reached = is_wet.clone();
        let mut front: Vec<usize> = wet.clone();
        for _ in 0..shore {
            let mut next = Vec::new();
            for c in front {
                for m in around4(c).flatten() {
                    if !reached[m] && cleared[m] && made.flags[m] & WET == 0 && inside(m) && made.high[m] <= level + shore_rise(shore) {
                        reached[m] = true;
                        next.push(m);
                        note(made, m, &mut changed, &mut noted);
                        made.skin[m] = SAND;
                        made.flags[m] &= !DRAIN;
                        (made.level[m], made.over[m]) = (surface, surface);
                    }
                }
            }
            front = next;
        }
        for &c in &wet {
            note(made, c, &mut changed, &mut noted);
            made.flags[c] = (made.flags[c] | WET | POOL) & !DRAIN;
            (made.level[c], made.over[c]) = (surface, surface);
            made.skin[c] = if made.high[c] <= level - 1.5 { BED } else { SAND };
            rim_of[c] = spill_at;
        }
        let Some(lip) = lip else { continue };
        // The outflow: the shortest way from the water to the lip over the
        // ground inside the rim that is level with the water's top (by steps
        // side by side, https://en.wikipedia.org/wiki/Breadth-first_search),
        // three cells wide, cut a cell down with the pond's water in it.
        let level_with = |made: &Ground, c: usize| covered(made, c) && made.flags[c] & WET == 0 && inside(c) && made.top[c] <= surface;
        let mut back = vec![usize::MAX; cells];
        let mut queue: std::collections::VecDeque<usize> = wet.iter().copied().collect();
        wet.iter().for_each(|c| back[*c] = *c);
        while let Some(c) = queue.pop_front() {
            if c == lip {
                break;
            }
            for m in around4(c).flatten() {
                if back[m] == usize::MAX && level_with(made, m) {
                    back[m] = c;
                    queue.push_back(m);
                }
            }
        }
        // (no way from the water to the lip: the water is held in, and nothing falls)
        if back[lip] == usize::MAX {
            continue;
        }
        let mut way = vec![lip];
        while !is_wet[*way.last().unwrap()] {
            way.push(back[*way.last().unwrap()]);
        }
        for pair in way.windows(2) {
            let (c, was) = (pair[0], pair[1]);
            for m in std::iter::once(c).chain(across(c, was)) {
                if made.flags[m] & WET != 0 || (m != c && !level_with(made, m)) {
                    continue;
                }
                note(made, m, &mut changed, &mut noted);
                made.top[m] = made.top[m].min(surface - 1);
                made.flags[m] = (made.flags[m] | WET | POOL | STREAM) & !(DRAIN | REED);
                (made.level[m], made.over[m]) = (surface, surface);
                made.skin[m] = SAND;
                rim_of[m] = spill_at;
            }
        }
        // the fall, down the steepest way from the lip and away from the basin (where the flood says the ground drains on out), a sheet a cell thick each cell of which reaches up to the one before
        let mut at = lip;
        let mut from = surface;
        let mut path = Vec::new();
        loop {
            let next = around4(at).flatten().filter(|m| covered(made, *m) && fill[*m] < spill_at - 1e-6 && made.high[*m] < made.high[at]).min_by(|a, b| made.high[*a].total_cmp(&made.high[*b]));
            let Some(next) = next else { break };
            path.push(next);
            at = next;
            if path.len() > 4 * (n[0] + n[1]) {
                break;
            }
        }
        // (three cells wide: the path, and a cell to each side of it across its way, which a fall a cell wide was lost among the grass beside it)
        let mut was = lip;
        for (k, &c) in path.iter().enumerate() {
            for m in std::iter::once(c).chain(across(c, was)) {
                if m != c && (!covered(made, m) || made.flags[m] & WET != 0 || fill[m] >= spill_at - 1e-6) {
                    continue;
                }
                note(made, m, &mut changed, &mut noted);
                let level = made.top[m] + 1;
                made.flags[m] = (made.flags[m] | WET | POOL | ROCKY | STREAM) & !(DRAIN | REED);
                (made.level[m], made.over[m]) = (level, from.max(level));
                made.skin[m] = SAND;
                if k + 1 == path.len() {
                    made.flags[m] |= FOAMS;
                }
            }
            from = made.top[c] + 1;
            was = c;
        }
        // where it lands: a pool a few cells round, white, on the ground at the foot (or the lip, where the fall goes off the edge at once)
        let end = path.last().copied().unwrap_or(lip);
        let (ei, ej) = ((end % n[0]) as i64, (end / n[0]) as i64);
        let landed = made.top[end];
        if !path.is_empty() {
            for dj in -2i64..=2 {
                for di in -2i64..=2 {
                    let (i, j) = (ei + di, ej + dj);
                    if di * di + dj * dj > 5 || i < 0 || j < 0 || i >= n[0] as i64 || j >= n[1] as i64 {
                        continue;
                    }
                    let c = j as usize * n[0] + i as usize;
                    if c == end || !covered(made, c) || made.flags[c] & WET != 0 || made.top[c] > landed + 1 {
                        continue;
                    }
                    note(made, c, &mut changed, &mut noted);
                    made.flags[c] = (made.flags[c] | WET | POOL | FOAMS | STREAM) & !(DRAIN | REED);
                    (made.level[c], made.over[c]) = (landed + 1, landed + 1);
                    made.skin[c] = SAND;
                }
            }
        }
        // Off the edge at once: the lip at the outline of a lawn whose edge is
        // a wall or an island's, the fall in the cell beyond it.
        if path.is_empty() {
            let Some(out) = around4(lip).flatten().find(|m| !covered(made, *m)) else { continue };
            let bottom = match foot {
                // (down the wall to the foot, a cell of white water on it)
                Some(foot) => foot + 1,
                // (into the air, ending in spray)
                None => surface - ISLAND_FALL,
            };
            if bottom >= surface {
                continue;
            }
            note(made, out, &mut changed, &mut noted);
            made.flags[out] = (made.flags[out] | COVERED | WET | POOL | ROCKY | FOAMS | STREAM) & !(DRAIN | REED);
            made.top[out] = bottom;
            (made.level[out], made.over[out]) = (bottom + 1, surface);
            // (what the cell stands on, the cells under the water: white water at the foot, spray in the air)
            made.skin[out] = FOAM;
        }
    }
    // The ground round the hollows that was by the lawn's own level (a
    // dry cell's level is the water's nearest it, see `Ground::after`):
    // within NEAR cells of the water that drained, by steps side by side,
    // the level of the nearest water now there, if the cell is on that
    // water's side of its rim; and no water, as on the bank, if none is.
    const NEAR: usize = 8;
    let by_lawn = |made: &Ground, c: usize| covered(made, c) && made.flags[c] & WET == 0 && (made.level[c] == still || made.flags[c] & DRAIN != 0);
    let mut near = vec![false; cells];
    let mut front: Vec<usize> = (0..cells).filter(|c| drained[*c] && by_lawn(made, *c)).collect();
    front.iter().for_each(|c| near[*c] = true);
    for _ in 0..NEAR {
        let mut next = Vec::new();
        for c in front {
            for m in around4(c).flatten() {
                if !near[m] && by_lawn(made, m) {
                    near[m] = true;
                    next.push(m);
                }
            }
        }
        front = next;
    }
    // (the nearest water, from every cell of water, through those cells)
    let mut nearest = vec![usize::MAX; cells];
    let mut front: Vec<usize> = (0..cells).filter(|c| made.flags[*c] & WET != 0 && covered(made, *c)).collect();
    front.iter().for_each(|c| nearest[*c] = *c);
    for _ in 0..NEAR {
        let mut next = Vec::new();
        for c in front {
            for m in around4(c).flatten() {
                if near[m] && nearest[m] == usize::MAX {
                    nearest[m] = nearest[c];
                    next.push(m);
                }
            }
        }
        front = next;
    }
    for c in (0..cells).filter(|c| near[*c]) {
        // (water of the lawn's own level that stayed, or water laid here whose rim the cell is inside)
        let by = Some(nearest[c]).filter(|w| *w != usize::MAX && (rim_of[*w].is_nan() || (!fill[c].is_nan() && fill[c] >= rim_of[*w] - 1e-6)));
        match by {
            Some(w) if made.level[w] == made.level[c] && made.flags[c] & DRAIN == 0 => {}
            Some(w) => {
                note(made, c, &mut changed, &mut noted);
                if made.flags[c] & DRAIN != 0 {
                    made.flags[c] &= !DRAIN;
                    made.skin[c] = TRUNK;
                }
                (made.level[c], made.over[c]) = (made.level[w], made.level[w]);
            }
            None if made.flags[c] & DRAIN == 0 => {
                note(made, c, &mut changed, &mut noted);
                made.flags[c] |= DRAIN;
            }
            None => {}
        }
    }
    changed
}

/// Whether two touches are the very same: every number of them, bit for bit.
fn same_touch(a: &Sculpt, b: &Sculpt) -> bool {
    let bits = |t: &Sculpt| (t.at.to_array().map(f64::to_bits), t.range.to_bits(), t.amount.to_bits(), t.flatten, t.sharp);
    bits(a) == bits(b)
}

/// How the touches a ground is wanted for differ from those a kept ground
/// was made with, and so which places have another height.
///
/// A place's height is the touches that reach it, applied in turn
/// ([`ground`]); a touch that does not reach a place does nothing there.
/// Leave out the touches both lists begin with and those both end with,
/// and what is left of each is the touches that differ: a place none of
/// them reaches has the same touches reaching it in the same order as
/// before, and so the same height. A place one does reach is worked out
/// again, from the floor up; or, where touches were only added to the
/// end, as a stroke of the brush adds them, by applying the new ones to
/// the height it had ([`ground_on`]).
struct Change<'a> {
    /// the touches to apply where a touch that differs reaches
    apply: &'a [Sculpt],
    /// whether they are applied to the height the place had, or from the floor
    onto: bool,
    /// the touches that differ, of the old and of the new
    differ: Vec<Sculpt>,
    /// no ground was kept: every place is worked out
    whole: bool,
}

/// The places of a table that are to be worked out again: which, and the box they lie in.
struct Marks {
    marked: Vec<bool>,
    /// the first place of the box each way, and one past the last; empty if they are equal
    lo: [usize; 2],
    hi: [usize; 2],
}

impl<'a> Change<'a> {
    fn whole(now: &'a [Sculpt]) -> Change<'a> {
        Change { apply: now, onto: false, differ: Vec::new(), whole: true }
    }

    fn between(was: &[Sculpt], now: &'a [Sculpt]) -> Change<'a> {
        let head = was.iter().zip(now).take_while(|(a, b)| same_touch(a, b)).count();
        let tail = was[head..].iter().rev().zip(now[head..].iter().rev()).take_while(|(a, b)| same_touch(a, b)).count();
        let differ = was[head..was.len() - tail].iter().chain(&now[head..now.len() - tail]).copied().collect();
        if head == was.len() { Change { apply: &now[head..], onto: true, differ, whole: false } } else { Change { apply: now, onto: false, differ, whole: false } }
    }

    /// The height of the sculpted ground at `p`, which a touch that differs reaches and where it was `kept`.
    fn height(&self, kept: f64, p: DVec3) -> f64 {
        ground_on(if self.onto { kept } else { 0.0 }, self.apply, p)
    }

    /// The places of a table of `n` places each way, `step` apart from
    /// `first`, that a touch which differs may reach: those in the square
    /// round each such touch, a place more each way than its range. More
    /// than it reaches, which costs those places' heights worked out once
    /// more to the number they were, and is a box to mark and not a circle.
    fn marks(&self, n: [usize; 2], first: DVec2, step: f64) -> Marks {
        if self.whole {
            return Marks { marked: vec![true; n[0] * n[1]], lo: [0, 0], hi: n };
        }
        let mut marks = Marks { marked: vec![false; n[0] * n[1]], lo: n, hi: [0, 0] };
        for touch in &self.differ {
            let range = touch.range.max(LEAST_RANGE);
            // (a touch that is no number reaches who knows where: every place)
            if !(touch.at.is_finite() && range.is_finite()) {
                return Marks { marked: vec![true; n[0] * n[1]], lo: [0, 0], hi: n };
            }
            let span = |k: usize| ((((touch.at[k] - range - first[k]) / step).floor() - 1.0).clamp(0.0, n[k] as f64) as usize, (((touch.at[k] + range - first[k]) / step).ceil() + 2.0).clamp(0.0, n[k] as f64) as usize);
            let ((i0, i1), (j0, j1)) = (span(0), span(1));
            if i0 >= i1 || j0 >= j1 {
                continue;
            }
            for j in j0..j1 {
                marks.marked[j * n[0] + i0..j * n[0] + i1].fill(true);
            }
            (marks.lo, marks.hi) = ([marks.lo[0].min(i0), marks.lo[1].min(j0)], [marks.hi[0].max(i1), marks.hi[1].max(j1)]);
        }
        if marks.lo[0] >= marks.hi[0] {
            (marks.lo, marks.hi) = ([0, 0], [0, 0]);
        }
        marks
    }
}

impl Ground {
    /// The ground of the grass `lay` describes, standing at `base` and
    /// reaching `spread` to each side of its line.
    pub fn new(grass: &Grass, base: DVec3, spread: f64, lay: &Lay, threads: Threads) -> Ground {
        Ground::after(None, grass, base, spread, lay, threads, None).0
    }

    /// [`Ground::new`], made from `kept` if that is a ground of the same
    /// lawn with other touches: only what the touches that differ reach is
    /// worked out, and the rest is `kept`'s. The same ground, to the bit,
    /// as one made from nothing (see [`Change`]). With it, the box of
    /// cells that were worked out, which may have changed: the first each
    /// way and one past the last, the same twice if none were.
    ///
    /// Where the lawn has two levels of water the flood that finds them
    /// is made again whole at every touch, from samples kept as the cells'
    /// heights are: a hollow anywhere may change what stands where. If
    /// the water comes out as it was, the cells are still only those the
    /// touch reaches; if not, every cell is worked out, though only those
    /// the touch reaches have another height to begin from.
    fn after(kept: Option<Ground>, grass: &Grass, base: DVec3, spread: f64, lay: &Lay, threads: Threads, margin: Option<usize>) -> (Ground, [[i32; 2]; 2]) {
        // (A landscape is an area inside its dots, reaching no further: its
        // reach to each side of a line is kept only for a lawn built from a
        // spec that has one, which a save or MCP makes an outline first, see
        // `crate::spec::landscape_area`.)
        // (and a filled outline's reach of half a cell or less is none: a form's snapped radius is half a cell at the least)
        let spread = if lay.closed && spread <= 0.5 { 0.0 } else { spread.max(0.0) };
        let stand = DVec3::new(base.x, base.y, base.z.floor());
        let run = Run::new(lay);
        // the smooth curve through the dots, which Curviness rounds the outline towards
        let curve = (!lay.curve.is_empty() && lay.curvy > 0.0).then(|| Run::new(&Lay { run: lay.curve.clone(), closed: lay.closed, ..Lay::default() }));
        // How far a place is inside the outline, and a height held under
        // the slope at the edge (see `edged`). Kept as a number of 32 bits
        // whether it was worked out now or kept, so that the two are the
        // same number. Everything that reads the ground's height, the
        // water, the cliffs and the soil, reads the held height; `was`
        // keeps the touches' own, which the next touch is applied to.
        // (a floating island has no slope at its edge: its underside is in the slope's place, see `underside`)
        let edge = lay.edge.filter(|_| lay.island.is_none());
        // How far a place is inside the outline: from the straight outline
        // through the dots, towards the curve through them by Curviness,
        // and in and out by a slow wobble from the seed. (A blend of two
        // signed distances is an outline between the two, so the corners
        // round off by degrees and not all at once.)
        let far = |p: DVec3| {
            let straight = inside(&run, spread, lay.closed, p);
            let rounded = curve.as_ref().map_or(straight, |curve| straight + (inside(curve, spread, lay.closed, p) - straight) * lay.curvy);
            (rounded + lay.wobble * 2.0 * (noise(p.truncate(), 17.0, 90, seed_of(grass)) - 0.5)) as f32
        };
        // (and whether a cell is covered: inside the outline, or on the slope grown round it, see below)
        let covered = |far: f32, grown: f64| if grown > 0.0 { far as f64 >= -grown - 0.5 } else { far.is_sign_positive() };
        // The ground held under the slope at the edge: no higher than the
        // bank that rises from the landscape's foot, `deep` under its level
        // and `deep / slope` outside the dots, at the slope set, through the
        // dots' outline at the lawn's own level, eased into the ground it
        // meets (see `banked`).
        let held = |h: f64, far: f32, deep: f64| edge.map_or(h, |slope| banked(h, far as f64, slope, deep));
        let seed = seed_of(grass);
        // (how far a stream's water reaches to each side: the usual where the lay does not say, as a hedge's or a test's need not)
        let stream_wide = if lay.stream > 0.0 { lay.stream } else { STREAM_WIDE };
        // (the touches' height made rough, see `roughened`: everything but the cliffs reads the rough ground)
        let bumpy = |h: f64, p: DVec3| roughened(h, p.truncate(), lay.rough, seed);
        // (and no deeper than the landscape may be dug, see `Grass::depth`)
        let most = lay.depth.unwrap_or(f64::INFINITY);
        let sculpted = |p: DVec3| bumpy(ground(&lay.mounds, p), p).max(-most);
        let site = Site::of(base, spread, lay, seed, grass);
        // The table: as far round the dots as the landscape may grow. Where
        // the edge slopes, lowering the ground grows it outward by the bank
        // down to the deepest ground (see `banked`), and that is at most
        // the depth it may be dug over the slope; and the wobble.
        // (How far that is is known only once the ground is: the table is
        // made as large as the last build's, or as large as is asked, and if
        // the landscape grows past it the ground is made again on a larger
        // one, see below. Made at the most it may grow to from the start,
        // a lawn that may be dug 80 deep at one in two was a table 160
        // cells larger to each side than it needed, for every build.)
        let kept_margin = kept.as_ref().and_then(|g| g.made.as_ref()).filter(|made| made.site == site).map(|made| made.ring);
        let least_room = (spread + lay.wobble).ceil() as usize + 2;
        let room = margin.or(kept_margin).unwrap_or(least_room.div_ceil(16) * 16);
        let margin = room as f64;
        let (low, high) = run.points.iter().chain(lay.curve.iter()).fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p - margin), hi.max(*p + margin)));
        // (The flood's grid on the places it always had, from the outline's
        // own box, and as many more of its steps round that as the table
        // reaches: from the table's box, its places moved with every growth
        // of the table, and a pond's level with them by a part of a cell.)
        let (own_low, own_high) = run.points.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p - spread), hi.max(*p + spread)));
        let steps = ((margin - spread) / 2.4).ceil().max(0.0) * 2.4;
        let (flood_low, flood_high) = (own_low - DVec3::new(steps, steps, 0.0), own_high + DVec3::new(steps, steps, 0.0));
        // The core of the table: one cell more each way than the lawn
        // reaches (a column of soil goes down to meet its neighbours,
        // which it must know the height of). The touches' own heights and
        // each cell's distance inside the outline are kept for these.
        let core_lo = [(stand.x + low.x).floor() as i32 - 1, (stand.y + low.y).floor() as i32 - 1];
        let core_n = [((stand.x + high.x).ceil() as i32 + 1 - core_lo[0]).max(1) as usize, ((stand.y + high.y).ceil() as i32 + 1 - core_lo[1]).max(1) as usize];
        let core_cells = core_n[0] * core_n[1];
        // What was kept of this lawn, if anything: its tables, to be
        // written over where the touches differ, and what it was made from.
        let kept = kept.filter(|g| g.made.as_ref().is_some_and(|made| made.site == site && made.was.len() == core_cells));
        // (and the water, flags and skin a plated ground's blocks gave the
        // cells they changed, as they were: the reeds over the cells that
        // are not the same this time are asked again, see below)
        let mut plated_gave: Vec<(u32, [i32; 2], [u8; 2])> = Vec::new();
        let (mut kept_tables, mut was_made) = match kept {
            Some(mut ground) => {
                let was_made = *ground.made.take().unwrap();
                // (what a plated ground's blocks changed, put back first: they changed it after the spill did, see `plated::lay_out`)
                for s in ground.plated.undo.iter().rev() {
                    let c = s.c as usize;
                    plated_gave.push((s.c, [ground.level[c], ground.over[c]], [ground.flags[c] & !REED, ground.skin[c]]));
                    (ground.level[c], ground.over[c], ground.flags[c], ground.skin[c]) = (s.level, s.over, s.flags, s.skin);
                }
                // (the cells the last build's spill changed, as they were before it: see `spill`)
                for s in was_made.spilled.iter().rev() {
                    let c = s.c as usize;
                    (ground.top[c], ground.level[c], ground.over[c], ground.flags[c], ground.skin[c]) = (s.top, s.level, s.over, s.flags, s.skin);
                    // (and a plated ground's own tops, which are put back as its tops below)
                    if let Some(raw) = ground.plated.raw.get_mut(c) {
                        *raw = s.top;
                    }
                }
                for c in &was_made.reeded {
                    ground.flags[*c as usize] &= !REED;
                }
                (Some(ground), Some(was_made))
            }
            None => (None, None),
        };
        let touches_were = was_made.as_mut().map(|m| std::mem::take(&mut m.touches));
        let change = touches_were.as_ref().map_or_else(|| Change::whole(&lay.mounds), |were| Change::between(were, &lay.mounds));
        let mut was = was_made.as_mut().map_or_else(|| vec![0.0; core_cells], |m| std::mem::take(&mut m.was));
        let mut rough = was_made.as_mut().map_or_else(|| vec![0.0; core_cells], |m| std::mem::take(&mut m.rough));
        let core_first = DVec2::new(core_lo[0] as f64 + 0.5 - stand.x, core_lo[1] as f64 + 0.5 - stand.y);
        let core_touched = change.marks(core_n, core_first, 1.0);
        // The touches' own heights first, where a touch that differs
        // reaches: the deepest of them is how far down the edge comes,
        // which the size of the table goes by. (Each row on its own,
        // shared out because every cell asks every touch how far off it
        // is. Sixteen rows of a whole lawn were worth a thread; of a few
        // cells a row, as many more as make up those cells.)
        let least = |wide: usize, whole: usize| if wide == whole { 16 } else { (16 * 180 / wide.max(1)).max(16) };
        let heights: Vec<Vec<(f64, f64)>> = threads.map(core_touched.hi[1] - core_touched.lo[1], least(core_touched.hi[0] - core_touched.lo[0], core_n[0]), |row| {
            let j = core_touched.lo[1] + row;
            (core_touched.lo[0]..core_touched.hi[0])
                .filter(|i| core_touched.marked[j * core_n[0] + i])
                .map(|i| {
                    let p = DVec3::new(core_first.x + i as f64, core_first.y + j as f64, 0.0);
                    let h = change.height(was[j * core_n[0] + i], p);
                    (h, bumpy(h, p).max(-most))
                })
                .collect()
        });
        for (row, heights) in heights.into_iter().enumerate() {
            let j = core_touched.lo[1] + row;
            for (i, (h, r)) in (core_touched.lo[0]..core_touched.hi[0]).filter(|i| core_touched.marked[j * core_n[0] + i]).zip(heights) {
                (was[j * core_n[0] + i], rough[j * core_n[0] + i]) = (h, r);
            }
        }
        // (Each core cell's distance inside the outline: kept if it was,
        // since the outline is the site's, and worked out row by row if
        // not. Its sign is whether the lawn covers the cell, see `inside`,
        // which a number of 32 bits keeps: a negative distance too small
        // for one is -0.0. Worked out whether or not the edge slopes,
        // since the deepest ground goes by which cells are covered.)
        let far_kept = was_made.as_mut().map_or_else(Vec::new, |m| std::mem::take(&mut m.far));
        let far_core: Vec<f32> = if far_kept.len() == core_cells { far_kept } else { threads.map(core_n[1], 16, |j| (0..core_n[0]).map(|i| far(DVec3::new(core_first.x + i as f64, core_first.y + j as f64, 0.0))).collect::<Vec<f32>>()).concat() };
        // How far under the lawn's level its deepest ground is, and so
        // where its lowest brick is: the foot of its edge (see `deepest`).
        // (and floats on purpose: nothing holds it to a foot)
        // (And over the slope grown round the dots, which is landscape like
        // the rest and may be dug: worked out again over what it then
        // covers until it is the same, at most a few times, since each time
        // it is deeper and it is no deeper than the depth it may be dug.)
        let deep = if lay.island.is_some() {
            0.0
        } else {
            let mut deep = deepest(&rough, &far_core, 0.0);
            if let Some(slope) = edge {
                for _ in 0..8 {
                    let again = deepest(&rough, &far_core, (deep + KNEE) / slope);
                    if again <= deep {
                        break;
                    }
                    deep = again;
                }
            }
            deep
        };
        // how far outside the dots the landscape reaches: the bank down to its foot
        let grown = edge.filter(|_| deep > 0.0).map_or(0.0, |slope| (deep + KNEE) / slope);
        // (the table larger, if the landscape grew past it; smaller, if it is far larger than the landscape now is)
        // (in steps of 16 cells, from what it reaches and nothing else, so that a ground made from what was kept is the ground made whole, table and all, and a stroke that digs a little deeper grows the table only now and then)
        let needed = (least_room + grown.ceil() as usize).div_ceil(16) * 16;
        if needed != room {
            return Ground::after(None, grass, base, spread, lay, threads, Some(needed));
        }
        // A floating island's underside, how far under the lawn's level it
        // hangs at each core cell: kept, as the distances are, since it
        // goes by the outline and the seed and not by the touches.
        let under_kept = was_made.as_mut().map_or_else(Vec::new, |m| std::mem::take(&mut m.under));
        let under: Vec<f32> = match lay.island {
            None => Vec::new(),
            Some(_) if under_kept.len() == core_cells => under_kept,
            Some(protrude) => underside(&far_core, core_n, core_first, protrude, seed),
        };
        let floor = stand.z as i32;
        // Where the edge slopes, it slopes on down past the outline to
        // that depth: a skirt of ground round the lawn, `ring` cells wide
        // with a cell to spare, which the table is made larger by.
        // (the table reaches as far as the landscape may grow: no ring of skirt is added to it, as there was when the slope down to the foot was laid outside the lawn and not a part of it)
        let ring = 0;
        let lo = [core_lo[0] - ring as i32, core_lo[1] - ring as i32];
        let n = [core_n[0] + 2 * ring, core_n[1] + 2 * ring];
        let cells = n[0] * n[1];
        let core_of = |i: usize, j: usize| (i >= ring && j >= ring && i < ring + core_n[0] && j < ring + core_n[1]).then(|| (j - ring) * core_n[0] + i - ring);
        // (each cell's distance inside the outline over the whole table: the core's, and the skirt's worked out when the skirt is new)
        let far_ring_kept = was_made.as_mut().filter(|m| m.ring == ring).map(|m| std::mem::take(&mut m.far_ring)).filter(|kept| kept.len() == cells - core_cells);
        let far_ring: Vec<f32> = far_ring_kept.unwrap_or_else(|| {
            threads.map(n[1], 16, |j| (0..n[0]).filter(|i| core_of(*i, j).is_none()).map(|i| far(DVec3::new((lo[0] + i as i32) as f64 + 0.5 - stand.x, (lo[1] + j as i32) as f64 + 0.5 - stand.y, 0.0))).collect::<Vec<f32>>()).concat()
        });
        // (the place of each row's first cell of the skirt in `far_ring`: the rows before it, less their core cells)
        let ring_row = |j: usize| j * n[0] - if j < ring { 0 } else { (j.min(ring + core_n[1]) - ring) * core_n[0] };
        let far_of = |i: usize, j: usize| match core_of(i, j) {
            Some(c) => far_core[c],
            None => far_ring[ring_row(j) + if j >= ring && j < ring + core_n[1] && i >= ring + core_n[0] { i - core_n[0] } else { i }],
        };
        // The ground's height at a cell of the table, as everything but
        // the streams' channels has it: the touches' own, held under the
        // slope at the edge; and on the skirt, the skirt.
        let shaped = |i: usize, j: usize| held(core_of(i, j).map_or(0.0, |c| rough[c]), far_of(i, j), deep);
        // (and as the touches made it, before it was made rough: what the cliffs go by, see below)
        let smooth = |i: usize, j: usize| held(core_of(i, j).map_or(0.0, |c| was[c].max(-most)), far_of(i, j), deep);
        // The tables kept, if the landscape reaches as far as it did; new ones if not.
        let deep_was = was_made.as_ref().map(|m| m.deep);
        let known = kept_tables.as_ref().is_some_and(|g| g.n == n) && deep_was.is_some_and(|was| was.to_bits() == deep.to_bits());
        let mut made = match kept_tables.take().filter(|_| known) {
            Some(ground) => ground,
            None => Ground { made: None, stand, lo, n, high: vec![0.0; cells], top: vec![0; cells], level: vec![0; cells], over: vec![0; cells], skin: vec![TRUNK; cells], flags: vec![0; cells], stone: vec![0.0; cells], face: vec![0; cells], bare: vec![0; cells], watered: false, foot: i32::MIN, hang: if lay.island.is_some() { vec![i32::MAX; cells] } else { Vec::new() }, grown: 0.0, dug: 0.0, plated: plated::Plated::default() },
        };
        // (A plated ground's tops are its plates' surface, laid out below
        // from the ground's own; those are kept, and put back here for the
        // touches to be worked on, as everything below works on them.)
        let plated_was = if made.plated.is_empty() { None } else { Some(std::mem::take(&mut made.plated)) };
        let snapped = plated_was.map(|was| (std::mem::replace(&mut made.top, was.raw), was.base));
        let mut waters_were = was_made.and_then(|m| m.waters);
        let waters = lay.water.map(|lower| {
            let step = 2.4;
            let (nx, ny) = (((flood_high.x - flood_low.x) / step).ceil() as usize + 1, ((flood_high.y - flood_low.y) / step).ceil() as usize + 1);
            if !Waters::floods(lay, nx, ny) {
                return Waters { wide: stream_wide, ..Waters::still(lower, flood_low, step) };
            }
            let at = |c: usize| DVec3::new(flood_low.x + (c % nx) as f64 * step, flood_low.y + (c / nx) as f64 * step, 0.0);
            // the grid's samples: those kept, with the ones the touches that differ reach taken again
            let (inside, lifted, far_at) = match waters_were.as_mut().filter(|w| w.inside.len() == nx * ny && w.lifted.len() == nx * ny && w.far.len() == nx * ny) {
                Some(were) => {
                    let (inside, mut lifted, far_at) = (std::mem::take(&mut were.inside), std::mem::take(&mut were.lifted), std::mem::take(&mut were.far));
                    let marks = change.marks([nx, ny], flood_low.truncate(), step);
                    for j in marks.lo[1]..marks.hi[1] {
                        for c in (j * nx + marks.lo[0]..j * nx + marks.hi[0]).filter(|c| marks.marked[*c]) {
                            lifted[c] = change.height(lifted[c], at(c));
                        }
                    }
                    (inside, lifted, far_at)
                }
                None => {
                    let far_at: Vec<f32> = (0..nx * ny).map(|c| far(at(c))).collect();
                    // (Inside the outline, and not on the slope grown round
                    // it: that is dry ground, which no water stands on (see
                    // `DRAIN` below). Counted in, it was the lowest way out
                    // of a raised pond by the outline, and its stream ran
                    // over the bank and off the landscape, where it had run
                    // to the pond below.)
                    let inside: Vec<bool> = far_at.iter().map(|far| far.is_sign_positive()).collect();
                    // (the touches' height at every place, inside or not: the slope grown outside is ground they shape too)
                    let lifted = (0..nx * ny).map(|c| ground(&lay.mounds, at(c))).collect();
                    (inside, lifted, far_at)
                }
            };
            // (The flood is of the ground held under the slope at the edge,
            // so a hollow by the outline spills over the bank and holds no
            // more water than the bank allows: see `Waters`, which needs
            // nothing else to keep water off a bank. The skirt is outside
            // the outline, where the flood never goes.)
            // (made rough as the cells are, each sample at its own place)
            let shaped: Vec<f64> = lifted.iter().enumerate().map(|(c, h)| held(bumpy(*h, at(c)).max(-most), far_at[c], deep)).collect();
            let high: Vec<f64> = shaped.iter().zip(&inside).map(|(h, inside)| if *inside { *h } else { 0.0 }).collect();
            let mut waters = Waters::found(lower, stream_wide, &inside, &high, &|p: DVec3| held(sculpted(p), far(p), deep), flood_low, step, nx, ny, seed);
            (waters.inside, waters.lifted, waters.far) = (inside, lifted, far_at);
            waters
        });
        // whether the water is where it was: if not, every cell is worked out again
        let still = known && match (&waters_were, &waters) {
            (None, None) => true,
            (Some(were), Some(now)) => were.same_water(now),
            _ => false,
        };
        // (the cell the foot is in: the numbers a cell's stones are thrown by go by where it is from there, so a lawn moved is the same lawn)
        let foot = [stand.x.floor() as i32, stand.y.floor() as i32];
        // the cells a touch that differs reaches, in the whole table, and the box of them
        let marked = |i: usize, j: usize| core_of(i, j).is_some_and(|c| core_touched.marked[c]);
        let (from, to) = if still { ([core_touched.lo[0] + ring, core_touched.lo[1] + ring], [core_touched.hi[0] + ring, core_touched.hi[1] + ring]) } else { ([0, 0], n) };
        // (how high over the water the sand reaches, see `shore_rise`; how far from it, after the rows)
        let rise = shore_rise(grass.shore);
        // Each row on its own: a cell's ground depends on nothing but where it is.
        let rows: Vec<Vec<(f64, i32, i32, i32, u8, u8, f32, i32)>> = threads.map(to[1] - from[1], least(to[0] - from[0], n[0]), |row| {
            let j = from[1] + row;
            (from[0]..to[0])
                .filter(|i| !still || marked(*i, j))
                .map(|i| {
                    let (x, y) = (lo[0] + i as i32, lo[1] + j as i32);
                    let p = DVec3::new(x as f64 + 0.5 - stand.x, y as f64 + 0.5 - stand.y, 0.0);
                    let shaped = shaped(i, j);
                    // (a stream's bed is cut below the ground, and is held to the edge's foot as the rest is)
                    let here = waters.as_ref().map_or(shaped, |w| w.ground(p, shaped)).max(if lay.island.is_some() { f64::MIN } else { -deep });
                    let top = floor + (here + SOIL_OVER).round() as i32;
                    // (whether the landscape covers a cell: inside its outline, or on the slope grown round it)
                    let mut flags = if covered(far_of(i, j), grown) { COVERED } else { 0 };
                    // (a floating island's rock: down to its underside, and at least four cells under the soil's top, a pond's bed included; in steps of two cells, which join into fewer bricks than one a cell)
                    let hang = core_of(i, j).filter(|_| flags & COVERED != 0 && !under.is_empty()).map_or(i32::MAX, |k| (floor - under[k].round() as i32).min(top - 4).div_euclid(2) * 2);
                    let Some(Wet { level, by, over, foot: lands, face }) = waters.as_ref().map(|w| w.level(p, shaped)) else { return (here, top, 0, 0, TRUNK, flags, 0.0, hang) };
                    let surface = floor + level.round() as i32;
                    if by.is_some() {
                        flags |= STREAM;
                    }
                    if face {
                        flags |= ROCKY;
                    }
                    // (a stream's water only in its channel, and not wherever the ground beside it happens to lie lower)
                    let wet = flags & COVERED != 0 && here + 1.0 < level && by.is_none_or(|far| far < stream_wide) && top < surface;
                    // By the water it is sand, and under it the bed of the pond.
                    // (A stream's bed is sand and stones all through: it runs too fast for mud to settle.
                    // And the bed is only where water lies on it: the soil's top is a whole cell, so at
                    // the very edge it may come up to the surface, and a rim of mud round the sand is no bank.)
                    let skin = if wet && by.is_none() && here <= level - 1.5 {
                        BED
                    } else if here <= level + rise {
                        SAND
                    } else {
                        TRUNK
                    };
                    if !wet {
                        return (here, top, surface, surface, skin, flags, 0.0, hang);
                    }
                    // (white where a fall lands, most of the water within two cells of it and less further off)
                    if lands.is_some_and(|far| hash(x - foot[0], y - foot[1], 14, seed) < 1.0 - 0.25 * far) {
                        flags |= FOAMS;
                    }
                    // and here and there a stone on the bed
                    let chance = hash(x - foot[0], y - foot[1], 3, seed);
                    let stone = if here <= level - 1.5 && chance < STONES { 1.4 + 1.08 * chance / STONES } else { 0.0 };
                    (here, top, surface, surface.max(floor + over.round() as i32), skin, flags | WET | POOL, stone as f32, hang)
                })
                .collect()
        });
        // (written where they belong, in the order they were worked out in)
        for (row, cells) in rows.into_iter().enumerate() {
            let j = from[1] + row;
            let places: Vec<usize> = (from[0]..to[0]).filter(|i| !still || marked(*i, j)).collect();
            for (i, (here, top, level, over, skin, flags, stone, hang)) in places.into_iter().zip(cells) {
                let c = j * n[0] + i;
                (made.high[c], made.top[c], made.level[c], made.over[c], made.skin[c], made.flags[c], made.stone[c]) = (here, top, level, over, skin, flags, stone);
                if !made.hang.is_empty() {
                    made.hang[c] = hang;
                }
            }
        }
        // Water that would run off: the lawn's own water in a hollow open
        // to the landscape's edge, by way of the bank or of ground dug at
        // the outline, is no pond (it would drain away down the slope), so
        // none stands there. Found by spreading from the cells of the lawn's
        // water at the edge through the cells of it beside them (a flood
        // fill, https://en.wikipedia.org/wiki/Flood_fill), over the whole
        // table every build: a touch anywhere may open a hollow to the edge.
        // A raised pond's and a stream's water is at a level of its own,
        // found by the flood (`Waters`), which keeps it inside its rim.
        let mut spills: Vec<bool> = Vec::new();
        if let Some(lower) = lay.water {
            let still_at = floor + lower.round() as i32;
            let pooled = |c: usize| made.flags[c] & (POOL | COVERED) == (POOL | COVERED) && made.level[c] == still_at;
            let mut drained = vec![false; cells];
            let mut edge_cells: Vec<usize> = (0..cells).filter(|&c| pooled(c) && [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| { let (i, j) = ((c % n[0]) as i32 + dx, (c / n[0]) as i32 + dy); i < 0 || j < 0 || i >= n[0] as i32 || j >= n[1] as i32 || made.flags[j as usize * n[0] + i as usize] & COVERED == 0 })).collect();
            for c in &edge_cells {
                drained[*c] = true;
            }
            while let Some(c) = edge_cells.pop() {
                let (i, j) = ((c % n[0]) as i32, (c / n[0]) as i32);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (i, j) = (i + dx, j + dy);
                    if i >= 0 && j >= 0 && i < n[0] as i32 && j < n[1] as i32 {
                        let k = j as usize * n[0] + i as usize;
                        if !drained[k] && pooled(k) {
                            drained[k] = true;
                            edge_cells.push(k);
                        }
                    }
                }
            }
            // (marked, and what the cell is otherwise kept: a touch that
            // closes the hollow off from the edge has its water stand again,
            // wherever in the hollow its cells are)
            // And the slope grown outside the outline is dry ground where
            // no water stands on it: no sand, no reeds and no grass thinning
            // towards water that is not there, where its height alone would
            // have put a band of sand round the landscape at the water's level.
            for c in 0..cells {
                let outside = far_of(c % n[0], c / n[0]) < 0.0;
                made.flags[c] = if made.flags[c] & POOL != 0 && !drained[c] { (made.flags[c] | WET) & !DRAIN } else if made.flags[c] & POOL != 0 || outside { (made.flags[c] & !WET) | DRAIN } else { made.flags[c] & !DRAIN };
            }
            // (and the water that drains stands instead at its hollow's rim, and falls over it: see `spill`, after the cliffs, which set the soil's top it lays on)
            spills = (0..cells).map(|c| drained[c] && made.flags[c] & POOL != 0).collect();
        }
        // The shore: dry sand only within the Shore width of water
        // (`Grass::shore`), by the same square of cells round it as
        // `Ground::by_water`. The rows put sand wherever the ground is low
        // enough by the water's level (`shore_rise`), which on flat ground
        // would be a band of sand as wide as the flat; how far the water is
        // is not known in a row, so it is held here. Over the cells worked
        // out and those within the width of them, whose water may have come
        // nearer or gone; at those not worked out the rows' answer is asked
        // again of the water, so that a lawn built touch by touch is the
        // lawn built whole.
        let mut shore_changed: Option<[[usize; 2]; 2]> = None;
        if let Some(waters) = waters.as_ref() {
            let reach = grass.shore.max(0) as usize;
            let (a, b) = ([from[0].saturating_sub(reach), from[1].saturating_sub(reach)], [(to[0] + reach).min(n[0]), (to[1] + reach).min(n[1])]);
            if a[0] < b[0] && a[1] < b[1] {
                // Whether water is within reach along each row, from a running
                // count of wet cells (https://en.wikipedia.org/wiki/Prefix_sum),
                // over the rows within reach of those held; a cell is then
                // within reach if any of those rows within reach of it is.
                let (top_row, end_row, wide) = (a[1].saturating_sub(reach), (b[1] + reach).min(n[1]), b[0] - a[0]);
                let (x0, x1) = (a[0].saturating_sub(reach), (b[0] + reach).min(n[0]));
                let mut along = vec![false; wide * (end_row - top_row)];
                let mut sums = vec![0u32; x1 - x0 + 1];
                for j in top_row..end_row {
                    for i in x0..x1 {
                        sums[i - x0 + 1] = sums[i - x0] + (made.flags[j * n[0] + i] & WET != 0) as u32;
                    }
                    for i in a[0]..b[0] {
                        along[(j - top_row) * wide + i - a[0]] = sums[(i + reach + 1).min(x1) - x0] > sums[i.saturating_sub(reach).max(x0) - x0];
                    }
                }
                for j in a[1]..b[1] {
                    for i in a[0]..b[0] {
                        let c = j * n[0] + i;
                        if made.flags[c] & (WET | DRAIN) != 0 {
                            continue;
                        }
                        // (the rows' answer: theirs where they worked the cell out, and asked again of the water where they did not)
                        let worked = !still || (i >= from[0] && i < to[0] && j >= from[1] && j < to[1] && marked(i, j));
                        let sandy = if worked {
                            made.skin[c] == SAND
                        } else {
                            let p = DVec3::new((lo[0] + i as i32) as f64 + 0.5 - stand.x, (lo[1] + j as i32) as f64 + 0.5 - stand.y, 0.0);
                            made.high[c] <= waters.level(p, shaped(i, j)).level + rise
                        };
                        let near = sandy && (j.saturating_sub(reach)..(j + reach + 1).min(end_row)).any(|y| along[(y - top_row) * wide + i - a[0]]);
                        let skin = if near { SAND } else { TRUNK };
                        if made.skin[c] != skin && !worked {
                            let [lo_c, hi_c] = shore_changed.get_or_insert([[i, j], [i + 1, j + 1]]);
                            *lo_c = [lo_c[0].min(i), lo_c[1].min(j)];
                            *hi_c = [hi_c[0].max(i + 1), hi_c[1].max(j + 1)];
                        }
                        made.skin[c] = skin;
                    }
                }
            }
        }
        // The cliffs: what each cell's steepness makes of it, for the
        // cells worked out. (And for no others, though a cell's steepness
        // goes by the heights of the cells beside it: the box of cells
        // worked out reaches a cell further each way than any touch that
        // differs, see `Change::marks`, so a cell outside it has no cell
        // beside it whose height changed.) By the ground as it was sculpted and not
        // as the streams cut it, or every stream would run between cliffs
        // of its own banks; and before it was made rough, so that cliffs
        // stand where the touches made the ground steep, as they did, and
        // the risers of a rough hill's terraces do not make every hill a
        // band of bare soil. The steepness is the rise each way over the
        // cells to each side
        // (https://en.wikipedia.org/wiki/Finite_difference#Basic_types),
        // made more or less by up to a quarter by a number that changes
        // slowly over the ground, so that the cliff's edge wanders. Grass
        // thins from three quarters of the steepness at which soil is bare.
        if lay.cliffs > 0 && from[0] < to[0] && from[1] < to[1] {
            let (soil, rock) = STEEP[(lay.cliffs as usize).min(STEEP.len()) - 1];
            let rows: Vec<Vec<(u8, u8, i32)>> = threads.map(to[1] - from[1], 64, |row| {
                let j = from[1] + row;
                (from[0]..to[0])
                    .map(|i| {
                        let c = j * n[0] + i;
                        let (x, y) = (lo[0] + i as i32 - foot[0], lo[1] + j as i32 - foot[1]);
                        let rise = DVec2::new(smooth((i + 1).min(n[0] - 1), j) - smooth(i.saturating_sub(1), j), smooth(i, (j + 1).min(n[1] - 1)) - smooth(i, j.saturating_sub(1))) / 2.0;
                        let steep = rise.length() * (0.85 + 0.3 * wander(x, y, 30, seed));
                        // (the top of the soil as the ground's height gives it, which is what it is anywhere but on rock)
                        let top = floor + (made.high[c] + SOIL_OVER).round() as i32;
                        if steep >= rock {
                            // Rock stands in ledges: its top is brought
                            // down to the next of a set of levels LEDGES
                            // apart, which rise and dip slowly across the
                            // ground. A face is then risers a few cells
                            // tall with its beds showing in them, and
                            // treads between; left a cell's step for each
                            // cell, it was a grey slope with no face to
                            // show a bed. Only dry rock that is soil
                            // otherwise: sand and a pond's bed keep the
                            // height the water was found by.
                            let dry = made.skin_of(c) == TRUNK && made.flags[c] & (WET | ROCKY) == 0;
                            let lift = (LEDGES as f64 * wander(x, y, 32, seed)) as i32;
                            (2, 255, if dry { (top + lift).div_euclid(LEDGES) * LEDGES - lift } else { top })
                        } else if steep >= soil {
                            // (the odd tuft on a cliff of soil: about one place in fourteen keeps its grass)
                            (1, 237, top)
                        } else {
                            (0, (237.0 * ((steep - 0.75 * soil) / (0.25 * soil)).clamp(0.0, 1.0)) as u8, top)
                        }
                    })
                    .collect()
            });
            for (row, cells) in rows.into_iter().enumerate() {
                for (i, (face, bare, top)) in (from[0]..to[0]).zip(cells) {
                    let c = (from[1] + row) * n[0] + i;
                    (made.face[c], made.bare[c], made.top[c]) = (face, bare, top);
                }
            }
        }
        let spilled = if spills.is_empty() { Vec::new() } else { spill(&mut made, floor, floor + lay.water.unwrap_or(0.0).round() as i32, &spills, lay.island.is_none().then_some(floor - deep as i32), grass.shore) };
        made.watered = waters.is_some();
        made.foot = if lay.island.is_some() { i32::MIN } else { floor - deep as i32 };
        // (a plated ground's foot on a whole plate, the plate under it: its columns of plates go down to it)
        if grass.style.plated() && made.foot != i32::MIN {
            made.foot = made.foot.div_euclid(crate::studded::PLATE) * crate::studded::PLATE;
        }
        made.grown = grown as f32;
        // (and how deep the touches dig, before Max depth holds the ground up: the touches' own heights, which nothing has held, over the same cells)
        made.dug = if lay.depth.is_some() { deepest(&was, &far_core, grown) } else { deep } as f32;
        made.made = Some(Box::new(Made { site, touches: lay.mounds.clone(), was, rough, far: far_core, far_ring, ring: room, under, waters, deep, reeded: Vec::new(), spilled }));
        let mut redone = [[lo[0] + from[0] as i32, lo[1] + from[1] as i32], [lo[0] + to[0] as i32, lo[1] + to[1] as i32]];
        // (and the cells whose sand the shore changed outside them, see above)
        if let Some([a, b]) = shore_changed {
            redone = if redone[0][0] >= redone[1][0] || redone[0][1] >= redone[1][1] { [[lo[0] + a[0] as i32, lo[1] + a[1] as i32], [lo[0] + b[0] as i32, lo[1] + b[1] as i32]] } else { [[redone[0][0].min(lo[0] + a[0] as i32), redone[0][1].min(lo[1] + a[1] as i32)], [redone[1][0].max(lo[0] + b[0] as i32), redone[1][1].max(lo[1] + b[1] as i32)]] };
        }
        if grass.style.plated() {
            plated::lay_out(&mut made, seed);
            // (and the cells whose surface or column the plates changed,
            // which a ramp or a block may carry well past the cells a touch
            // reached: the reeds are asked again over these, see
            // `Model::laid`)
            match snapped {
                Some((was, base)) if was.len() == made.top.len() && base.len() == made.top.len() => {
                    // (the cells whose water, flags or skin the blocks give otherwise than they did)
                    let now = |c: usize| ([made.level[c], made.over[c]], [made.flags[c] & !REED, made.skin[c]]);
                    let gave: HashMap<u32, ([i32; 2], [u8; 2])> = plated_gave.iter().map(|(c, a, b)| (*c, (*a, *b))).collect();
                    let gives: std::collections::HashSet<u32> = made.plated.undo.iter().map(|s| s.c).collect();
                    let other: std::collections::HashSet<usize> = gives.iter().filter(|c| gave.get(*c) != Some(&now(**c as usize))).chain(gave.keys().filter(|c| !gives.contains(*c) && gave[*c] != now(**c as usize))).map(|c| *c as usize).collect();
                    for c in (0..was.len()).filter(|c| was[*c] != made.top[*c] || base[*c] != made.plated.base[*c] || other.contains(c)) {
                        let (x, y) = (lo[0] + (c % n[0]) as i32, lo[1] + (c / n[0]) as i32);
                        if redone[0][0] >= redone[1][0] || redone[0][1] >= redone[1][1] {
                            redone = [[x, y], [x + 1, y + 1]];
                        }
                        redone = [[redone[0][0].min(x), redone[0][1].min(y)], [redone[1][0].max(x + 1), redone[1][1].max(y + 1)]];
                    }
                }
                _ => redone = [lo, [lo[0] + n[0] as i32, lo[1] + n[1] as i32]],
            }
        }
        (made, redone)
    }

    /// The part of the ground over the cells from `lo` to before `hi`, as
    /// a ground of its own: what a tile is laid from, so that a tile's
    /// bricks can depend on nothing outside it (see [`kept`]). Where the
    /// box reaches past the table the piece does not: there is nothing to
    /// say of those cells in either.
    fn cut(&self, lo: [i32; 2], hi: [i32; 2]) -> Ground {
        let (lo, n) = self.window(lo, hi);
        let cells = n[0] * n[1];
        let mut cut = Ground { made: None, stand: self.stand, lo, n, high: Vec::with_capacity(cells), top: Vec::with_capacity(cells), level: Vec::with_capacity(cells), over: Vec::with_capacity(cells), skin: Vec::with_capacity(cells), flags: Vec::with_capacity(cells), stone: Vec::with_capacity(cells), face: Vec::with_capacity(cells), bare: Vec::with_capacity(cells), watered: self.watered, foot: self.foot, hang: Vec::with_capacity(if self.hang.is_empty() { 0 } else { cells }), grown: self.grown, dug: self.dug, plated: plated::Plated::default() };
        for j in 0..n[1] {
            let from = self.index(lo[0], lo[1] + j as i32).unwrap_or(0);
            let row = from..from + n[0];
            cut.high.extend_from_slice(&self.high[row.clone()]);
            cut.top.extend_from_slice(&self.top[row.clone()]);
            cut.level.extend_from_slice(&self.level[row.clone()]);
            cut.over.extend_from_slice(&self.over[row.clone()]);
            cut.face.extend_from_slice(&self.face[row.clone()]);
            cut.bare.extend_from_slice(&self.bare[row.clone()]);
            cut.skin.extend_from_slice(&self.skin[row.clone()]);
            cut.flags.extend_from_slice(&self.flags[row.clone()]);
            if !self.hang.is_empty() {
                cut.hang.extend_from_slice(&self.hang[row.clone()]);
            }
            if !self.plated.is_empty() {
                cut.plated.kind.extend_from_slice(&self.plated.kind[row.clone()]);
                cut.plated.base.extend_from_slice(&self.plated.base[row.clone()]);
            }
            cut.stone.extend_from_slice(&self.stone[row]);
        }
        cut.plated.pieces = self.plated.within(lo, [lo[0] + n[0] as i32, lo[1] + n[1] as i32]).copied().collect();
        cut
    }

    /// The part of the box from `lo` to before `hi` that the table has: its first cell, and how many each way.
    fn window(&self, lo: [i32; 2], hi: [i32; 2]) -> ([i32; 2], [usize; 2]) {
        let end = self.cells().1;
        let first = [lo[0].clamp(self.lo[0], end[0]), lo[1].clamp(self.lo[1], end[1])];
        (first, [(hi[0].clamp(first[0], end[0]) - first[0]) as usize, (hi[1].clamp(first[1], end[1]) - first[1]) as usize])
    }

    /// Whether `cut` is what [`Ground::cut`] would now cut from `lo` to
    /// before `hi`: every number of it the very same. Nothing is copied
    /// to find out.
    fn same_cut(&self, cut: &Ground, lo: [i32; 2], hi: [i32; 2]) -> bool {
        let (lo, n) = self.window(lo, hi);
        let bits = |v: DVec3| v.to_array().map(f64::to_bits);
        if (cut.lo, cut.n, cut.watered, cut.foot, cut.hang.is_empty(), cut.plated.is_empty()) != (lo, n, self.watered, self.foot, self.hang.is_empty(), self.plated.is_empty()) || bits(cut.stand) != bits(self.stand) {
            return false;
        }
        if !self.plated.within(lo, [lo[0] + n[0] as i32, lo[1] + n[1] as i32]).eq(cut.plated.pieces.iter()) {
            return false;
        }
        (0..n[1]).all(|j| {
            let from = self.index(lo[0], lo[1] + j as i32).unwrap_or(0);
            let (row, of_cut) = (from..from + n[0], j * n[0]..(j + 1) * n[0]);
            // (The heights by their bits, every one of a row looked at
            // and the differences gathered, where stopping at the first
            // that differs would be a branch a number: this way the
            // compiler compares several at once, and a tile kept is
            // nearly always the same to its last number anyway.)
            self.top[row.clone()] == cut.top[of_cut.clone()]
                && self.flags[row.clone()] == cut.flags[of_cut.clone()]
                && self.level[row.clone()] == cut.level[of_cut.clone()]
                && self.over[row.clone()] == cut.over[of_cut.clone()]
                && self.face[row.clone()] == cut.face[of_cut.clone()]
                && self.bare[row.clone()] == cut.bare[of_cut.clone()]
                && self.skin[row.clone()] == cut.skin[of_cut.clone()]
                && (self.hang.is_empty() || self.hang[row.clone()] == cut.hang[of_cut.clone()])
                && (self.plated.is_empty() || (self.plated.kind[row.clone()] == cut.plated.kind[of_cut.clone()] && self.plated.base[row.clone()] == cut.plated.base[of_cut.clone()]))
                && self.high[row.clone()].iter().zip(&cut.high[of_cut.clone()]).fold(0, |differ, (a, b)| differ | (a.to_bits() ^ b.to_bits())) == 0
                && self.stone[row].iter().zip(&cut.stone[of_cut]).fold(0, |differ, (a, b)| differ | (a.to_bits() ^ b.to_bits())) == 0
        })
    }

    /// How many bytes the tables take, near enough.
    fn bytes(&self) -> usize {
        self.high.len() * 36 + self.hang.len() * 4 + self.plated.kind.len() * 9 + self.plated.undo.len() * 20 + self.plated.pieces.len() * 29 + self.made.as_ref().map_or(0, |made| made.was.len() * 16 + made.far.len() * 4 + made.far_ring.len() * 4 + made.waters.as_ref().map_or(0, |w| w.inside.len() * 14 + w.far.len() * 4))
    }

    /// The lowest a brick of the lawn is, as a cell's floor: the foot of
    /// its edge, which comes down to the deepest bed (see [`deepest`]).
    /// What the lawn rests on in the game, where a build rests on its
    /// lowest brick. `None` where nothing holds the lawn to it.
    pub fn foot(&self) -> Option<i32> {
        (self.foot != i32::MIN).then_some(self.foot)
    }

    /// How far outside its dots' outline the landscape reaches, in cells:
    /// the bank down to its foot, which lowering its ground grows (see
    /// [`banked`]). The editor shows the dots this far out.
    pub fn grown(&self) -> f64 {
        self.grown as f64
    }

    /// How far under its level the brush digs the landscape at the
    /// deepest, in whole cells, before **Max depth** holds its ground up.
    /// Deeper than its Max depth, the ground stands at that depth and the
    /// landscape grows no further, which the editor says beside the slider
    /// (the user's rule, 2026-11-19: a setting that holds back what was
    /// asked says so; a dig that silently stopped would read as a brush
    /// that does nothing). The touches' own heights, before Roughness.
    pub fn dug(&self) -> f64 {
        self.dug as f64
    }

    /// The cells the table covers: the first each way, and one past the last.
    pub fn cells(&self) -> ([i32; 2], [i32; 2]) {
        (self.lo, [self.lo[0] + self.n[0] as i32, self.lo[1] + self.n[1] as i32])
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (i, j) = (x - self.lo[0], y - self.lo[1]);
        (i >= 0 && j >= 0 && (i as usize) < self.n[0] && (j as usize) < self.n[1]).then(|| j as usize * self.n[0] + i as usize)
    }

    /// What is at cell `(x, y)`; `None` beyond the table, which is a cell past the lawn each way.
    pub fn at(&self, x: i32, y: i32) -> Option<Place> {
        let c = self.index(x, y)?;
        let flags = self.flags[c];
        let wet = flags & WET != 0;
        // (rock where the ground is steep enough for it and is soil, and wherever water falls)
        let skin = self.skin_of(c);
        let cliff = if skin == BED { 0 } else if flags & ROCKY != 0 { 2 } else if skin == TRUNK { self.face[c] } else { 0 };
        // (a cell of a plate block is what its block is: grass, bare soil or rock, whatever its own steepness)
        let cliff = match self.plated.kind.get(c) {
            Some(&kind) if kind != plated::MARGIN => plated::cliff_of(kind),
            _ => cliff,
        };
        Some(Place { covered: flags & COVERED != 0, height: self.high[c], top: self.top[c], water: wet.then_some(self.level[c]), stream: flags & STREAM != 0, skin, cliff, falls_from: (wet && self.over[c] > self.level[c]).then_some(self.over[c]) })
    }

    /// How steeply the ground rises at cell `(x, y)`, and which way: the
    /// rise in cells for each cell gone along x and along y, by the
    /// heights of the cells to each side. `None` at the table's edge.
    /// https://en.wikipedia.org/wiki/Finite_difference#Basic_types
    pub fn slope(&self, x: i32, y: i32) -> Option<DVec2> {
        let h = |x: i32, y: i32| self.index(x, y).map(|c| self.high[c]);
        Some(DVec2::new(h(x + 1, y)? - h(x - 1, y)?, h(x, y + 1)? - h(x, y - 1)?) / 2.0)
    }

    /// The level water stands at beside cell `c`, if the lawn has water.
    /// It is the lawn's level and says nothing of how near the water is:
    /// for that, [`Ground::by_water`].
    fn beside(&self, c: usize) -> Option<i32> {
        (self.watered && self.flags[c] & DRAIN == 0).then(|| self.level[c])
    }

    /// Whether water stands within [`BY_WATER`] cells of cell `(x, y)`,
    /// either way. A cell's height near the water's level does not say
    /// so: with the water a cell or two below the lawn, every flat cell is
    /// that near its level, and reeds stood all over the lawn (the user,
    /// 2026-11-20).
    fn by_water(&self, x: i32, y: i32) -> bool {
        (y - BY_WATER..=y + BY_WATER).any(|y| (x - BY_WATER..=x + BY_WATER).any(|x| self.index(x, y).is_some_and(|c| self.flags[c] & WET != 0)))
    }

    /// Whether cell `c` is under one of a plated ground's ramps, wedges or
    /// aprons: its top is the slope's height at the cell's middle, rounded,
    /// and nothing a cell wide stands on it whole. (By a mark of its own,
    /// and not by its top being over its column's: an apron's surface over
    /// its lower cells rounds to the plate under it.)
    fn on_piece(&self, c: usize) -> bool {
        self.plated.kind.get(c).is_some_and(|kind| *kind & plated::PIECE != 0)
    }

    /// The part the soil's skin is at cell `c`: soil where water would have stood and drains away (see [`DRAIN`]).
    fn skin_of(&self, c: usize) -> u8 {
        if self.flags[c] & DRAIN != 0 { TRUNK } else { self.skin[c] }
    }
}

/// The volume of some bricks and the box they fill, kept with a tile so
/// that a lawn's can be had from its tiles' without going through its
/// bricks.
#[derive(Clone)]
struct Sums {
    volume: f64,
    /// whether every brick's volume is a whole number of half cells: such volumes add up to the same number in any order
    halves: bool,
    lo: [i32; 3],
    hi: [i32; 3],
}

impl Default for Sums {
    fn default() -> Sums {
        Sums { volume: 0.0, halves: true, lo: [i32::MAX; 3], hi: [i32::MIN; 3] }
    }
}

impl Sums {
    fn of(bricks: &[CellBrick]) -> Sums {
        bricks.iter().fold(Sums::default(), |sums, b| {
            let volume = b.volume();
            Sums { volume: sums.volume + volume, halves: sums.halves && (volume * 2.0).fract() == 0.0, lo: [0, 1, 2].map(|k| sums.lo[k].min(b.min[k])), hi: [0, 1, 2].map(|k| sums.hi[k].max(b.min[k] + b.ext[k])) }
        })
    }

    fn with(&self, other: &Sums) -> Sums {
        Sums { volume: self.volume + other.volume, halves: self.halves && other.halves, lo: [0, 1, 2].map(|k| self.lo[k].min(other.lo[k])), hi: [0, 1, 2].map(|k| self.hi[k].max(other.hi[k])) }
    }
}

/// Water standing over one cell: the cell, and from which height to before which.
type Standing = ([i32; 2], i32, i32);

/// A lawn's water as bricks: all of it joined into large boxes.
///
/// Greedily, from the surface down: at each cell of water not yet in a
/// box, the box that is a row along x widened along y, or a row along y
/// widened along x, whichever is the larger, and then made as deep as it
/// can be. Finding the fewest boxes is NP-hard, and a greedy pass is the
/// usual answer: https://0fps.net/2012/06/30/meshing-in-a-minecraft-game/
///
/// From the surface down, because a pond is a bowl: each layer of its
/// water is a whole disc, a little smaller than the one above, and a
/// disc is a few wide boxes. From the bottom up, which is the order the
/// fitter's pass for cubes takes (`fit_volume::merge`), the box over the
/// deepest part goes all the way to the surface and every layer above
/// the lowest is left a ring round it, which is many short boxes.
/// Measured on a pond 31 across and 4 deep, 382 cells of water: 58
/// bricks from the bottom up, 33 from the surface down. On one 44 across
/// and 7 deep, 1017 cells: 93 and 50.
///
/// The whole lawn's at once, where soil and blades are joined a tile at a
/// time: a pond lying across the corner where four tiles meet is four
/// quarter bowls if it is joined by tiles, each with its own boxes (the
/// pond 44 across was 117 bricks by tiles where it was 93 whole). The
/// water is a few hundred bricks at most and the editor draws it as a
/// set of its own, so nothing is lost by its bricks belonging to no tile.
fn pooled(water: &[Standing], longest: i32) -> Vec<(CellBrick, u8)> {
    let span = |of: &dyn Fn(&Standing) -> (i32, i32)| water.iter().map(of).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
    let (Some(x), Some(y), Some(z)) = (span(&|w| (w.0[0], w.0[0] + 1)), span(&|w| (w.0[1], w.0[1] + 1)), span(&|w| (w.1, w.2))) else { return Vec::new() };
    let n = [(x.1 - x.0) as usize, (y.1 - y.0) as usize, (z.1 - z.0) as usize];
    let most = longest.max(1) as usize;
    let mut cells = vec![false; n[0] * n[1] * n[2]];
    for &(at, from, to) in water {
        for up in from..to {
            cells[(at[0] - x.0) as usize + n[0] * ((at[1] - y.0) as usize + n[1] * (z.1 - 1 - up) as usize)] = true;
        }
    }
    // (layer `k` is the `k`th down from the surface)
    let mut bricks = Vec::new();
    for k in 0..n[2] {
        for j in 0..n[1] {
            for i in 0..n[0] {
                // whether every cell of a box is water still to be boxed
                let all = |cells: &[bool], lo: [usize; 3], ext: [usize; 3]| (lo[2]..lo[2] + ext[2]).all(|z| (lo[1]..lo[1] + ext[1]).all(|y| cells[lo[0] + n[0] * (y + n[1] * z)..lo[0] + ext[0] + n[0] * (y + n[1] * z)].iter().all(|c| *c)));
                if !cells[i + n[0] * (j + n[1] * k)] {
                    continue;
                }
                // a row along `first`, then widened along the other of x and y
                let flat = |first: usize| {
                    let (other, mut ext) = (1 - first, [1usize; 3]);
                    for axis in [first, other] {
                        while [i, j, k][axis] + ext[axis] < n[axis] && ext[axis] < most && all(&cells, { let mut lo = [i, j, k]; lo[axis] += ext[axis]; lo }, { let mut one = ext; one[axis] = 1; one }) {
                            ext[axis] += 1;
                        }
                    }
                    ext
                };
                let (along_x, along_y) = (flat(0), flat(1));
                let mut ext = if along_y[0] * along_y[1] > along_x[0] * along_x[1] { along_y } else { along_x };
                while k + ext[2] < n[2] && ext[2] < most && all(&cells, [i, j, k + ext[2]], [ext[0], ext[1], 1]) {
                    ext[2] += 1;
                }
                for z in k..k + ext[2] {
                    for y in j..j + ext[1] {
                        cells[i + n[0] * (y + n[1] * z)..i + ext[0] + n[0] * (y + n[1] * z)].fill(false);
                    }
                }
                bricks.push((CellBrick { special: Special::NONE, mask: CUBE, min: [i as i32 + x.0, j as i32 + y.0, z.1 - (k + ext[2]) as i32], ext: ext.map(|e| e as i32) }, WATER));
            }
        }
    }
    bricks
}

/// How far out from a brick [`Model::distance`] looks: a place further
/// than this from every brick is said to be this far from them.
const REACH: f64 = 2.0;

/// The squares of ground the bricks are filed by are this many cells a side.
const SQUARE: i32 = 8;

/// A lawn as its bricks: laid out by rule, with no fitting, and exactly
/// what it is.
pub struct Model {
    pub bricks: Vec<CellBrick>,
    /// which part each brick is: [`TRUNK`] for soil, [`SAND`], [`BED`]
    /// (the pond's bed and a reed's head), [`STONE`], [`WATER`], and
    /// the three greens of the blades and reeds
    pub shades: Vec<u8>,
    /// the volume of all its bricks, in cells cubed
    pub volume: f64,
    /// the ground it lies on
    pub ground: Arc<Ground>,
    lo: [i32; 3],
    hi: [i32; 3],
    index: OnceLock<Index>,
}

/// For each square of ground, the bricks that come within [`REACH`] of
/// it: made when a distance is first asked for.
struct Index {
    across: i32,
    squares: Vec<Vec<u32>>,
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a lawn of {} bricks", self.bricks.len())
    }
}

impl Model {
    /// The lawn `grass` and `lay` describe, standing at `base`, its
    /// blades `height` tall, reaching `spread` to each side of its line,
    /// in bricks no longer than `longest`.
    ///
    /// Made from what was kept of the lawn's last build, where there is
    /// one (see [`kept`]): the same bricks in the same order as
    /// [`Model::fresh`] makes from nothing, for less work.
    pub fn new(grass: &Grass, base: DVec3, height: f64, spread: f64, lay: &Lay, longest: i32, threads: Threads) -> Arc<Model> {
        let site = Site::of(base, spread, lay, seed_of(grass), grass);
        kept::with(&site, |lawn| Model::laid(lawn, grass, base, height, spread, lay, longest, threads))
    }

    /// [`Model::new`], from nothing kept and keeping nothing: what a lawn
    /// is, by which the keeping is checked.
    pub fn fresh(grass: &Grass, base: DVec3, height: f64, spread: f64, lay: &Lay, longest: i32, threads: Threads) -> Arc<Model> {
        Model::laid(&mut kept::Lawn::default(), grass, base, height, spread, lay, longest, threads)
    }

    /// The lawn, with `lawn` holding what was kept of its last build
    /// going in and of this one coming out. There is one way to build a
    /// lawn and this is it: from nothing, `lawn` is empty, every cell of
    /// the ground is worked out and every tile laid.
    #[allow(clippy::too_many_arguments)]
    fn laid(lawn: &mut kept::Lawn, grass: &Grass, base: DVec3, height: f64, spread: f64, lay: &Lay, longest: i32, threads: Threads) -> Arc<Model> {
        let grass = grass.clamped();
        let height = height.max(LEAST_HEIGHT);
        let seed = seed_of(&grass);
        let wind = TAU * hash(0, 0, 1, seed);
        let none = HashMap::new();
        let (gap, lean, downwind) = (3.4 - 1.9 * grass.thick as f64 / 100.0, grass.lean as f64 / 100.0, DVec3::new(wind.cos(), wind.sin(), 0.0));
        let site = Site::of(base, spread, lay, seed, &grass);
        if lawn.site.as_ref() != Some(&site) {
            *lawn = kept::Lawn::default();
            lawn.site = Some(site.clone());
        }
        // (the rule but for its ground and reeds, which are not yet known: its numbers are)
        let blank = Ground { made: None, stand: DVec3::ZERO, lo: [0; 2], n: [0; 2], high: Vec::new(), top: Vec::new(), level: Vec::new(), over: Vec::new(), skin: Vec::new(), flags: Vec::new(), stone: Vec::new(), face: Vec::new(), bare: Vec::new(), watered: false, foot: i32::MIN, hang: Vec::new(), grown: 0.0, dug: 0.0, plated: plated::Plated::default() };
        let sown = Rule { ground: &blank, seed, height, gap, lean, downwind, reeds: lay.reeds, longest, stems: &none, style: grass.style }.bits();
        // The very lawn that was built last, as when a lawn built while
        // the mouse was down is built again on letting go, or its parts
        // are asked for to write the game's file: it is that lawn.
        let same_touches = |made: &Made| made.touches.len() == lay.mounds.len() && made.touches.iter().zip(&lay.mounds).all(|(a, b)| same_touch(a, b));
        lawn.laid = 0;
        if let Some((_, model)) = lawn.last.as_ref().filter(|(was, model)| *was == sown && model.ground.made.as_ref().is_some_and(|made| made.site == site && same_touches(made))) {
            return model.clone();
        }
        // (dropped before the ground is taken, which the model has a hold of: with nobody else holding it, the ground is changed where it lies and not copied)
        lawn.last = None;
        let before = lawn.ground.take().map(|ground| Arc::try_unwrap(ground).unwrap_or_else(|held| (*held).clone()));
        let (mut ground, redone) = Ground::after(before, &grass, base, spread, lay, threads, None);
        // The reeds. The tufts one may stand at are kept, and asked again
        // only in the cells whose ground was worked out again; which of
        // them do stand is settled over the whole lawn each time, in the
        // tufts' order, since each gives way to those before it. They are
        // few: on a lawn 600 cells by 480, asking every tuft was 2.7 ms,
        // and settling the reeds is the work of the reeds there are.
        let bare = Rule { ground: &ground, seed, height, gap, lean, downwind, reeds: lay.reeds, longest, stems: &none, style: grass.style };
        let candidates = match lawn.tufts.take().filter(|(was, _)| *was == sown) {
            Some((_, mut were)) => {
                // (the cells worked out again and those within reach of them, whose water may have come or gone: see `Ground::by_water`)
                let redone = [redone[0].map(|v| v - BY_WATER), redone[1].map(|v| v + BY_WATER)];
                were.retain(|tuft| !(0..2).all(|k| tuft.cell[k] >= redone[0][k] && tuft.cell[k] < redone[1][k]));
                were.extend(bare.candidates(redone[0], redone[1]));
                were.sort_by_key(|tuft| (tuft.b, tuft.a));
                were
            }
            None => {
                let (lo, hi) = ground.cells();
                bare.candidates(lo, hi)
            }
        };
        let (reeds, stems) = bare.reeds_of(&candidates);
        lawn.tufts = Some((sown, candidates));
        let marked: Vec<u32> = stems.keys().filter_map(|at| ground.index(at[0], at[1])).map(|c| c as u32).collect();
        for c in &marked {
            ground.flags[*c as usize] |= REED;
        }
        if let Some(made) = ground.made.as_mut() {
            made.reeded = marked;
        }
        let rule = Rule { ground: &ground, seed, height, gap, lean, downwind, reeds: lay.reeds, longest, stems: &stems, style: grass.style };
        // the tiles: those of the world's own grid of them that the lawn reaches
        let (lo, hi) = ground.cells();
        let (first, last) = ([lo[0].div_euclid(TILE), lo[1].div_euclid(TILE)], [(hi[0] - 1).div_euclid(TILE), (hi[1] - 1).div_euclid(TILE)]);
        let across = (last[0] - first[0] + 1) as usize;
        let count = across * (last[1] - first[1] + 1) as usize;
        let place = |n: usize| [first[0] + (n % across) as i32, first[1] + (n / across) as i32];
        // What a tile is laid from: the ground of its own cells and of
        // those as far round it as anything in it reads (a blade's reach,
        // and the two cells a blade may stand from its tuft, and one
        // more, or the cells round a tuft that a reed looks for water in,
        // `BY_WATER`, if that is further), and the reeds over its own cells.
        let margin = rule.reach() + 3.max(BY_WATER);
        let around = |tile: [i32; 2]| ([tile[0] * TILE - margin, tile[1] * TILE - margin], [(tile[0] + 1) * TILE + margin, (tile[1] + 1) * TILE + margin]);
        let mut reeded: HashMap<[i32; 2], kept::Stems> = HashMap::new();
        for (at, taken) in &stems {
            reeded.entry([at[0].div_euclid(TILE), at[1].div_euclid(TILE)]).or_default().push((*at, taken.clone()));
        }
        reeded.values_mut().for_each(|over| over.sort());
        let no_reeds = kept::Stems::new();
        let stems_over = |tile: [i32; 2]| reeded.get(&tile).unwrap_or(&no_reeds);
        // The tiles kept that are no longer what would be laid. (A tile
        // kept takes a few microseconds to compare, so a hundred of them
        // are worth a thread, and a lawn of fewer is gone through here.)
        let kept_tiles = &lawn.tiles;
        let fresh = threads.map(count, 100, |n| {
            let tile = place(n);
            let (from, to) = around(tile);
            kept_tiles.get(&tile).is_some_and(|kept| kept.rule == sown && kept.stems == *stems_over(tile) && ground.same_cut(&kept.cut, from, to))
        });
        let stale: Vec<usize> = (0..count).filter(|n| !fresh[*n]).collect();
        let laid = threads.map(stale.len(), 2, |k| {
            let tile = place(stale[k]);
            let (from, to) = around(tile);
            let cut = ground.cut(from, to);
            let over: HashMap<[i32; 2], Vec<(i32, i32)>> = stems_over(tile).iter().cloned().collect();
            // (from the piece cut out, and from nothing else: what is kept with the tile is all it was laid from)
            let (solid, water) = Rule { ground: &cut, stems: &over, ..rule }.tile([tile[0] * TILE, tile[1] * TILE]);
            let (bricks, shades): (Vec<CellBrick>, Vec<u8>) = solid.into_iter().unzip();
            let sums = Sums::of(&bricks);
            kept::Tile { rule: sown, cut, stems: stems_over(tile).clone(), bricks, shades, water, sums }
        });
        lawn.laid = stale.len();
        for (n, tile) in stale.iter().zip(laid) {
            lawn.tiles.insert(place(*n), tile);
        }
        // (in the tiles' own order, then the water, then the reeds: the same whichever thread laid which, and whichever were kept)
        let tiles: Vec<&kept::Tile> = (0..count).map(|n| &lawn.tiles[&place(n)]).collect();
        let water: Vec<Standing> = tiles.iter().flat_map(|tile| tile.water.iter().copied()).collect();
        // (the water is joined over the whole lawn, so it is joined again only when some of it has changed)
        let pool = match lawn.pool.take().filter(|(was, long, _)| *long == longest && *was == water) {
            Some((_, _, pool)) => pool,
            None => pooled(&water, longest),
        };
        let rest = pool.len() + reeds.len();
        let all = tiles.iter().map(|tile| tile.bricks.len()).sum::<usize>() + rest;
        let (mut bricks, mut shades) = (Vec::with_capacity(all), Vec::with_capacity(all));
        for tile in &tiles {
            bricks.extend_from_slice(&tile.bricks);
            shades.extend_from_slice(&tile.shades);
        }
        for (brick, shade) in pool.iter().chain(&reeds) {
            bricks.push(*brick);
            shades.push(*shade);
        }
        lawn.pool = Some((water, longest, pool));
        // Its volume and its box, from each tile's own, which were added
        // up when the tile was laid: gone through brick by brick, a lawn
        // of 335,000 bricks took 1.6 ms a build for these two alone.
        let tail = Sums::of(&bricks[bricks.len() - rest..]);
        let sums = tiles.iter().map(|tile| &tile.sums).chain([&tail]).fold(Sums::default(), |all, part| all.with(part));
        // (A volume is added up brick by brick in the bricks' order, and
        // adding it up a tile at a time is the same number only while
        // every sum on the way is exact, which it is where each brick's
        // volume is so many halves of a cell: a box, or a box less an
        // edge. Should a lawn come to have a brick that is not, it is
        // added up in order as it always was.)
        let volume = if sums.halves { sums.volume } else { bricks.iter().map(|b| b.volume()).sum() };
        let (lo, hi) = if bricks.is_empty() { ([0; 3], [0; 3]) } else { (sums.lo, sums.hi) };
        let ground = Arc::new(ground);
        let model = Arc::new(Model { bricks, shades, volume, ground: ground.clone(), lo, hi, index: OnceLock::new() });
        lawn.ground = Some(ground);
        lawn.last = Some((sown, model.clone()));
        model
    }

    /// The box the lawn's bricks fill.
    pub fn bounds(&self) -> (DVec3, DVec3) {
        (DVec3::new(self.lo[0] as f64, self.lo[1] as f64, self.lo[2] as f64), DVec3::new(self.hi[0] as f64, self.hi[1] as f64, self.hi[2] as f64))
    }

    fn index(&self) -> &Index {
        self.index.get_or_init(|| {
            let across = (self.hi[0] - self.lo[0]) / SQUARE + 1;
            let along = (self.hi[1] - self.lo[1]) / SQUARE + 1;
            let mut squares = vec![Vec::new(); (across * along) as usize];
            let reach = REACH.ceil() as i32;
            for (n, b) in self.bricks.iter().enumerate() {
                let span = |k: usize, most: i32| ((b.min[k] - reach - self.lo[k]).div_euclid(SQUARE).clamp(0, most - 1), (b.min[k] + b.ext[k] + reach - self.lo[k]).div_euclid(SQUARE).clamp(0, most - 1));
                let ((x0, x1), (y0, y1)) = (span(0, across), span(1, along));
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        squares[(y * across + x) as usize].push(n as u32);
                    }
                }
            }
            Index { across, squares }
        })
    }

    /// The bricks filed under the square of ground `p` is over.
    fn near(&self, p: DVec3) -> &[u32] {
        let index = self.index();
        let square = |k: usize| ((p[k] - self.lo[k] as f64).floor() as i32).div_euclid(SQUARE);
        index.squares.get((square(1) * index.across + square(0).clamp(0, index.across - 1)).max(0) as usize).map_or(&[], |near| near)
    }

    /// How far `p` is from the lawn, in cells: negative inside a brick of
    /// it. Never more than the true distance, and no more than [`REACH`]
    /// however far off `p` is within the lawn's own box; its sign is
    /// exact. As furniture's is ([`crate::furniture::Model::distance`]),
    /// and for the same use: a form joined into a lawn asks where the
    /// lawn is.
    pub fn distance(&self, p: DVec3) -> f64 {
        let (lo, hi) = self.bounds();
        let q = (p - (lo + hi) / 2.0).abs() - (hi - lo) / 2.0;
        let outside = q.max(DVec3::ZERO).length();
        if outside > 0.0 {
            // (outside its box, at least as far from any brick as from the box)
            return outside;
        }
        self.near(p).iter().map(|n| crate::furniture::brick_distance(&self.bricks[*n as usize], p)).fold(REACH, f64::min)
    }

    /// Which part of the lawn `p` is in: the shade of the brick whose box
    /// holds it, `None` where there is none. What a brick is made of in
    /// the game's file goes by this (water, a blade to walk through, soil
    /// to stand on), whatever colours the parts have been given.
    pub fn part(&self, p: DVec3) -> Option<u8> {
        let holds = |b: &CellBrick| (0..3).all(|k| p[k] >= b.min[k] as f64 && p[k] <= (b.min[k] + b.ext[k]) as f64);
        self.near(p).iter().find(|n| holds(&self.bricks[**n as usize])).map(|n| self.shades[*n as usize])
    }
}

/// The outline of the area a lawn of a save before 2026-11-19 covered,
/// for it to open as an area of its own (see
/// `crate::spec::landscape_area`): a lawn was a strip `spread` to each side
/// of its line, or a filled outline reaching `spread` past it, and is now
/// the area inside its dots and no more. `run` and `closed` are its line,
/// from `foot`; the outline comes back in the world's cells.
///
/// The cells it covered are found as it found them (at their middles, by
/// [`inside`]), the edge round them followed cell side by cell side,
/// keeping the covered cells on the left
/// (<https://en.wikipedia.org/wiki/Boundary_tracing>), and the staircase
/// of sides made into a few long straight ones where it strays from them
/// by under a cell and a half (Ramer, Douglas and Peucker:
/// <https://en.wikipedia.org/wiki/Ramer%E2%80%93Douglas%E2%80%93Peucker_algorithm>).
/// The steps of a staircase along a gentle curve stray by up to a cell
/// from a side through its corners: at three quarters of a cell, a strip
/// 100 by 40 opened with 46 dots and a bent one with 90, too many to
/// drag; at a cell and a half they are 12 and 18, and 2 to 3 in a hundred
/// of the cells at the edge change. So the area inside the new dots is
/// the old one within a cell or two at its edge, whatever the line was:
/// straight, a curve, open or closed. Offset
/// curves were the other way, and were not taken: an open curve offset by
/// a reach wider than its bends crosses itself on the inside of each.
/// Only the outer edge is followed, so a ring of lawn round a hole opens
/// filled; no editor made one.
pub fn legacy_outline(run: &[DVec3], closed: bool, spread: f64, foot: DVec3) -> Vec<DVec3> {
    let lay = Lay { run: run.to_vec(), closed, ..Lay::default() };
    let line = Run::new(&lay);
    let (low, high) = line.points.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p - spread), hi.max(*p + spread)));
    let lo = [(foot.x + low.x).floor() as i32 - 2, (foot.y + low.y).floor() as i32 - 2];
    let n = [((foot.x + high.x).ceil() as i32 + 2 - lo[0]) as usize, ((foot.y + high.y).ceil() as i32 + 2 - lo[1]) as usize];
    let covered: Vec<bool> = (0..n[0] * n[1]).map(|c| inside(&line, spread, closed, DVec3::new((lo[0] + (c % n[0]) as i32) as f64 + 0.5 - foot.x, (lo[1] + (c / n[0]) as i32) as f64 + 0.5 - foot.y, 0.0)) >= 0.0).collect();
    let at = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < n[0] && (y as usize) < n[1] && covered[y as usize * n[0] + x as usize];
    // the first covered cell, row by row from the bottom: its lower left corner is on the outer edge, heading east
    let Some(start) = (0..n[0] * n[1]).find(|c| covered[*c]) else { return Vec::new() };
    let (sx, sy) = ((start % n[0]) as i32, (start / n[0]) as i32);
    // directions east, north, west, south; and from a corner heading each, the cells ahead on the left and on the right
    let step = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    let ahead = |x: i32, y: i32, d: usize| match d {
        0 => ((x, y), (x, y - 1)),
        1 => ((x - 1, y), (x, y)),
        2 => ((x - 1, y - 1), (x - 1, y)),
        _ => ((x, y - 1), (x - 1, y - 1)),
    };
    let (mut x, mut y, mut d) = (sx, sy, 0usize);
    let mut corners: Vec<(i32, i32)> = Vec::new();
    for _ in 0..16 * (n[0] + n[1]) * 4 {
        let (left, right) = ahead(x, y, d);
        let turn = if at(right.0, right.1) { (d + 3) % 4 } else if at(left.0, left.1) { d } else { (d + 1) % 4 };
        if turn != d || corners.is_empty() {
            corners.push((x, y));
        }
        d = turn;
        (x, y) = (x + step[d].0, y + step[d].1);
        // (back at the first corner: the start is the lowest row's first covered cell, which no other side of the edge comes back through)
        if (x, y) == (sx, sy) {
            break;
        }
    }
    corners.dedup();
    // the staircase made straight, the loop cut at its first corner and the one furthest from it
    fn simplified(points: &[DVec2], tolerance: f64) -> Vec<DVec2> {
        if points.len() < 3 {
            return points.to_vec();
        }
        let (a, b) = (points[0], *points.last().unwrap());
        let off = |p: DVec2| if a.distance(b) < 1e-9 { p.distance(a) } else { ((b - a).perp_dot(p - a) / a.distance(b)).abs() };
        let (worst, far) = points.iter().enumerate().skip(1).take(points.len() - 2).map(|(k, p)| (k, off(*p))).fold((0, 0.0), |w, k| if k.1 > w.1 { k } else { w });
        if far <= tolerance {
            return vec![a, b];
        }
        let mut first = simplified(&points[..=worst], tolerance);
        first.pop();
        first.extend(simplified(&points[worst..], tolerance));
        first
    }
    let all: Vec<DVec2> = corners.iter().map(|(x, y)| DVec2::new((lo[0] + x) as f64, (lo[1] + y) as f64)).collect();
    if all.len() < 3 {
        return Vec::new();
    }
    let split = (0..all.len()).max_by(|a, b| all[*a].distance(all[0]).total_cmp(&all[*b].distance(all[0]))).unwrap();
    let mut outline = simplified(&all[..=split], 1.5);
    outline.pop();
    let mut back: Vec<DVec2> = all[split..].to_vec();
    back.push(all[0]);
    let mut rest = simplified(&back, 1.5);
    rest.pop();
    outline.extend(rest);
    outline.into_iter().map(|p| DVec3::new(p.x, p.y, foot.z)).collect()
}

#[cfg(test)]
mod tests;
