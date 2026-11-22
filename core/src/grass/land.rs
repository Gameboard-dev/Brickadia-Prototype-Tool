//! A landscape for a lawn, composed from a seed: touches of the brush set
//! down with intent, and the plants that belong on the ground they make.
//!
//! A lawn's ground is whatever its touches make it ([`crate::tree::ground`]),
//! so a landscape is a list of touches, the same touches a hand would
//! make with the brush: nothing here is a new kind of ground, and what it
//! makes can be changed afterwards one touch at a time. Noise was the
//! other way to make ground at random (a sum of octaves of
//! [value noise](https://en.wikipedia.org/wiki/Value_noise) is the usual
//! one), and was not taken: it would need a grid of heights kept in the
//! form, where a form keeps a few numbers a person can read, and noise
//! has no intent. A hill it makes is not a hill anyone put there, and it
//! puts a pond above a cliff above a pond only by luck.
//!
//! What is composed, each scaled to the patch (`u` below is the square
//! root of the patch's area, its width if it were square):
//!
//! - **The fall.** A table of raised ground with a sharp edge, a hollow
//!   on it by its rim, and a hollow in the low ground under that rim. The
//!   upper hollow is a raised pond, its stream goes out through the rim
//!   and over the table's side, which is a cliff, and lands by the lower
//!   pond ([`super::Waters`]). It is placed first and everything else
//!   keeps clear of it.
//! - **A high side and a low side.** One broad push beyond the patch's
//!   edge on the table's side tilts the whole patch a few cells.
//! - **A ridge.** Two or three overlapping hills on the high side, of
//!   differing sizes, some steep enough for bare soil.
//! - **Mounds**, one for every 6,000 cells of the patch (one to seven),
//!   each set where it is furthest from what is there already.
//! - **Ponds.** One for every 9,000 cells and one more, two at the least
//!   (the fall's) and six at the most. The others are by turns a tarn, a
//!   hill with a hollow in its top whose stream runs down to lower
//!   water, and a mere, a hollow in the low ground.
//! - **A river.** A chain of small hollows from the fall's lower pond
//!   to the low edge of the patch, which is one winding water at the
//!   lawn's own level.
//!
//! Then the ground is made ([`crate::spec::lawn_ground`], a millisecond
//! or two) and looked at: if no fall of [`TALL`] cells or more is there,
//! the fall is composed again with a higher table, another way round or
//! smaller, up to [`TRIES`] times, each from the same seed and the number
//! of the try, so that the same seed always ends at the same landscape.
//! A patch too small or too narrow for any of them (under about 28 cells
//! across, which is an outline of 20 and its reach of 4 to each side; or
//! 44, an outline of 36, where the ground slopes down at the edge at one
//! in two, since the fall must then stand a bank's width in from the
//! outline) is given the try that came nearest, and [`Landscape::fall`]
//! says there is none.

use super::Ground;
use crate::spec::{Spec, SHARP};
use crate::tree::{Kind, LIANA_WALL};
use glam::{DVec2, DVec3};
use std::f64::consts::TAU;

/// How many cells the water must come down, from the level it falls from
/// to the level it lands at, for a landscape to have its fall.
pub const TALL: i32 = 6;

/// How many times the fall is composed before the last is kept.
pub const TRIES: u32 = 10;


/// Numbers from a seed, the same on every machine: SplitMix64
/// (<https://prng.di.unimi.it/splitmix64.c>, public domain). One run of
/// numbers and not a number for each place, as a lawn's blades have:
/// what is composed here is a short list made in one order, on one
/// thread, and nothing has to be the same when another part changes.
struct Numbers(u64);

impl Numbers {
    fn new(seed: u64, which: u64) -> Numbers {
        Numbers(seed ^ which.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5EED_1A2D)
    }

    /// The next number, from 0 up to but not 1.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    fn whole(&mut self) -> u64 {
        (self.next() * (1u64 << 32) as f64) as u64
    }
}

/// The patch a landscape is composed on: which cells the lawn covers.
struct Patch {
    lo: [i32; 2],
    n: [usize; 2],
    covered: Vec<bool>,
    /// how many cells it covers, and the middle of them
    cells: f64,
    middle: DVec2,
}

impl Patch {
    fn of(ground: &Ground) -> Patch {
        let (lo, hi) = ground.cells();
        let n = [(hi[0] - lo[0]) as usize, (hi[1] - lo[1]) as usize];
        let covered: Vec<bool> = (0..n[0] * n[1]).map(|c| ground.at(lo[0] + (c % n[0]) as i32, lo[1] + (c / n[0]) as i32).is_some_and(|place| place.covered)).collect();
        let (mut cells, mut sum) = (0.0, DVec2::ZERO);
        for c in (0..covered.len()).filter(|c| covered[*c]) {
            cells += 1.0;
            sum += DVec2::new(lo[0] as f64 + (c % n[0]) as f64 + 0.5, lo[1] as f64 + (c / n[0]) as f64 + 0.5);
        }
        Patch { lo, n, covered, cells, middle: if cells > 0.0 { sum / cells } else { DVec2::ZERO } }
    }

    fn covers(&self, p: DVec2) -> bool {
        let (i, j) = (p.x.floor() as i32 - self.lo[0], p.y.floor() as i32 - self.lo[1]);
        i >= 0 && j >= 0 && (i as usize) < self.n[0] && (j as usize) < self.n[1] && self.covered[j as usize * self.n[0] + i as usize]
    }

    /// Whether the lawn covers a round place: its middle and eight places on its rim.
    fn holds(&self, p: DVec2, r: f64) -> bool {
        self.covers(p) && (0..8).all(|k| self.covers(p + DVec2::from_angle(TAU * k as f64 / 8.0) * r))
    }

    /// The widest round place about `p` that the lawn covers, in whole
    /// cells ([`Patch::holds`]): how far `p` is from the outline, near
    /// enough.
    fn room(&self, p: DVec2) -> f64 {
        (1..).map(f64::from).take_while(|r| self.holds(p, *r)).last().unwrap_or(0.0)
    }

    /// How far the patch reaches each way along `way` from its middle: the least and the most.
    fn reach(&self, way: DVec2) -> (f64, f64) {
        let mut span = (f64::MAX, f64::MIN);
        for c in (0..self.covered.len()).filter(|c| self.covered[*c]) {
            let s = (DVec2::new(self.lo[0] as f64 + (c % self.n[0]) as f64 + 0.5, self.lo[1] as f64 + (c / self.n[0]) as f64 + 0.5) - self.middle).dot(way);
            span = (span.0.min(s), span.1.max(s));
        }
        span
    }
}

/// One touch of the brush, before it is written as a form keeps it.
#[derive(Clone, Copy)]
struct Touch {
    at: DVec2,
    range: f64,
    amount: f64,
    sharp: bool,
}

/// A landscape composed for a lawn (see [`compose`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Landscape {
    /// its touches, as the lawn's form keeps them (`Spec::pulls`)
    pub pulls: Vec<(DVec3, DVec3)>,
    /// how many ponds were dug: the fall's two, and the tarns and meres
    pub ponds: usize,
    /// how far the water falls, in cells, if there is a fall of [`TALL`] or more
    pub fall: Option<i32>,
    /// which try this was, from 0
    pub tries: u32,
}

/// What a lawn's settings must be for a landscape to be what was
/// composed: raised ponds on, water standing somewhere below the lawn,
/// and cliffs.
pub fn settings(lawn: &Spec) -> Spec {
    let mut lawn = lawn.clone();
    lawn.grass.raised = true;
    lawn.grass.cliffs = lawn.grass.cliffs.max(2);
    if lawn.grass.water <= 0 {
        lawn.grass.water = 3;
    }
    lawn
}

/// How far the water of a ground's falls comes down, from the highest
/// level any falls from to the lowest any lands at: `None` if no stream
/// drops two cells at a step anywhere.
pub fn fall_of(ground: &Ground) -> Option<i32> {
    let (lo, hi) = ground.cells();
    let mut span: Option<(i32, i32)> = None;
    for y in lo[1]..hi[1] {
        for x in lo[0]..hi[0] {
            let Some(place) = ground.at(x, y) else { continue };
            if let (Some(from), Some(level)) = (place.falls_from, place.water) {
                if from - level >= 2 {
                    span = Some(span.map_or((from, level), |(top, foot)| (top.max(from), foot.min(level))));
                }
            }
        }
    }
    span.map(|(top, foot)| top - foot)
}

/// The landscape `seed` gives the lawn `lawn`: its touches, in place of
/// any the lawn has. The lawn's outline, where it stands and how far
/// below it water stands are the lawn's; its touches and the rest of its
/// settings are not read. The same on any machine and any number of
/// threads: the ground it looks at is ([`Ground`]), and the rest is one
/// run of numbers.
///
/// `facing` is the way the fall is to face, in degrees round from the x
/// axis: the way the editor's view looks, so that its fall faces the
/// camera (the user's request, docs/plan/plants.md §5.3.1). Uphill is
/// that way, so the table is beyond the fall and its cliff faces back.
/// The first tries keep within 25 degrees of it and the later ones go
/// round, so a patch with room one way only still gets its fall. `None`
/// leaves the way to the seed.
///
/// No touches for a patch too small for any; an error for a lawn whose
/// ground could not be made, one over the most cells as its build is
/// ([`crate::spec::try_lawn_ground`]).
pub fn compose(lawn: &Spec, seed: u64, facing: Option<i32>) -> Result<Landscape, crate::spec::BuildError> {
    let lawn = settings(lawn);
    let flat = Spec { pulls: Vec::new(), ..lawn.clone() }.snapped();
    let none = Landscape { pulls: Vec::new(), ponds: 0, fall: None, tries: 0 };
    // (a lawn with no ground says why: one over the most cells is not "too small", see `try_lawn_ground`)
    let ground = crate::spec::try_lawn_ground(&flat)?;
    let patch = Patch::of(&ground);
    let Some(floor) = flat.points.first().map(|p| p.z) else { return Ok(none) };
    if patch.cells < 1.0 {
        return Ok(none);
    }
    let water = flat.grass.water.max(1) as f64;
    // (how many cells across the bank at the edge takes for each cell of height, if the ground slopes down there: see `laid_out`)
    let bank = if flat.grass.edge { 100.0 / flat.grass.slope.clamp(super::LEAST_SLOPE, super::MOST_SLOPE) as f64 } else { 0.0 };
    // (how much wider the river and larger the ponds are than they were before there were settings for them)
    // (Pond size is of a pond's area, so its reach goes by the square root: at 250% a pond reached two and a half times as far, and the fall's lower pond took the low side of a lawn 180 by 120 with no room left for the river or another pond)
    let sizes = Sizes { river: flat.grass.clamped().river as f64 / 100.0, pond: (flat.grass.pond as f64 / 100.0).sqrt() };
    let mut best: Option<Landscape> = None;
    for tries in 0..TRIES {
        let (touches, ponds) = laid_out(&patch, water, bank, sizes, seed, tries, facing);
        // (as a form keeps a touch: where, on the lawn's own level, and its range, what it does and its amount, in whole and half cells)
        let half = |v: f64| (v * 2.0).round() / 2.0;
        let pulls: Vec<(DVec3, DVec3)> = touches.iter().map(|touch| (DVec3::new(touch.at.x.floor() + 0.5, touch.at.y.floor() + 0.5, floor), DVec3::new(half(touch.range).max(crate::tree::LEAST_RANGE), if touch.sharp { SHARP } else { 0.0 }, half(touch.amount)))).collect();
        let fall = crate::spec::lawn_ground(&Spec { pulls: pulls.clone(), ..flat.clone() }).as_ref().and_then(fall_of);
        let made = Landscape { pulls, ponds, fall: fall.filter(|tall| *tall >= TALL), tries };
        if made.fall.is_some() {
            return Ok(made);
        }
        // (kept if it is the tallest so far, to have something to give a patch no fall fits on)
        if best.as_ref().is_none_or(|was| fall.unwrap_or(0) > was.fall.unwrap_or(0)) || best.is_none() {
            best = Some(Landscape { fall: None, ..made });
        }
    }
    Ok(best.unwrap_or(none))
}

/// How much wider a landscape's river is and how much larger its ponds
/// are than they were before the user asked for them wider and larger
/// (2026-11-19), 1 for as they were: [`super::Grass::river`] as a fraction,
/// which is how much wider; and the square root of [`super::Grass::pond`]
/// as one, which is how much further a pond reaches for that much more
/// water.
#[derive(Clone, Copy)]
struct Sizes {
    river: f64,
    pond: f64,
}

/// The touches of try `tries` at a landscape for `patch`, and how many ponds they dig.
///
/// `sizes` widens the river and enlarges the ponds: the fall's lower pond,
/// the tarns' hollows and the meres by `sizes.pond` across, and the river's
/// hollows by `sizes.river` across and apart, each pushed down as deep as
/// before. Wider and not deeper, since a pond's depth is what its bowl
/// needs to hold water at its middle and a wider bowl with the same depth
/// is a wider pond; and the fall's upper pond is left as it was, since it
/// must fit on the table by its rim for the stream to go over it.
///
/// `bank` is how many cells across the slope at the patch's edge takes
/// for each cell of height ([`super::edged`]), or 0 where the ground keeps
/// its height to the outline. The ground under that slope is brought
/// down, so the upper pond is kept off it: its hollow and the table round
/// it stand at their full height only a bank's width in from the outline.
/// The fall is set no further uphill than leaves that room, and to the
/// side where there is room; where there is none, on a patch too small
/// for the table's height, the table is made lower to fit. Without this
/// the slope at the edge took the upper pond's rim away on every try at a
/// patch 80 by 60 and on most at one 180 by 120, and there was no fall.
fn laid_out(patch: &Patch, water: f64, bank: f64, sizes: Sizes, seed: u64, tries: u32, facing: Option<i32>) -> (Vec<Touch>, usize) {
    let u = patch.cells.sqrt();
    // (the fall from numbers of its own, one run for each try; the rest from one run whatever the try, so that a second try moves the fall and leaves the hills)
    let mut fall = Numbers::new(seed, 1 + tries as u64);
    let mut rest = Numbers::new(seed, 0);
    let mut touches: Vec<Touch> = Vec::new();
    // Which way is uphill: any way at first, and after two tries with a
    // higher table, round by a little over a third of a turn each try,
    // which goes through every side of a patch that has room one way only.
    // Or, facing the camera, near its way first and round it after.
    let seeded = TAU * Numbers::new(seed, 0x51DE).next() + (tries.saturating_sub(2) as f64) * 2.4;
    const AROUND: [f64; TRIES as usize] = [0.0, 25.0, -25.0, 50.0, -50.0, 80.0, -80.0, 180.0, 130.0, -130.0];
    let turn = facing.map_or(seeded, |facing| (facing as f64 + AROUND[tries as usize % AROUND.len()]).to_radians());
    let up = DVec2::from_angle(turn);
    let across = DVec2::new(-up.y, up.x);
    let (low, high) = patch.reach(up);
    let (left, right) = patch.reach(across);
    // The fall: smaller on later tries, to fit where the first did not.
    let shrink = 1.0 - 0.07 * tries.saturating_sub(4) as f64;
    let table = (0.2 * u).clamp(11.0, 40.0) * shrink;
    let lower = (0.17 * u).clamp(9.0, 30.0) * shrink * sizes.pond;
    let upper = (0.36 * table).clamp(5.5, 11.0);
    let band = (0.2 * table).max(2.0);
    let mut tall = (0.7 * table).clamp(10.0, 30.0) + 2.0 * tries.min(3) as f64;
    let tilt = (0.05 * u).clamp(3.0, 8.0);
    // (how far in from the outline the upper pond's hollow must be for the table round it to stand at its full height: see above)
    let clear = |tall: f64| upper + bank * (tall + tilt + super::KNEE);
    // along the way uphill, from the low end: the lower pond, a little flat, the table's edge, and the whole of the table, which has the upper pond on it by that edge
    let long = lower * 1.6 + 3.0 + 2.0 * table + 2.0;
    let to_upper = 0.6 * lower + 3.0 + band + 1.5 + upper;
    let slack = (high - low - 4.0 - long).max(0.0).min((high - low - 2.0 - lower - to_upper - clear(tall)).max(0.0));
    let foot = low + 2.0 + lower + slack * fall.between(0.3, 1.0);
    let edge = foot + 0.6 * lower + 3.0;
    let (at_table, at_upper) = (edge + table, edge + band + 1.5 + upper);
    // (to one side or the other of the middle, where the table and both ponds are on the lawn, and the upper pond off the bank at the edge: a few places are tried)
    let room = ((right - left) / 2.0 - table.max(lower) - 3.0).max(0.0);
    let aside = (0..8).map(|_| (left + right) / 2.0 + room * fall.between(-1.0, 1.0)).find(|aside| patch.holds(patch.middle + up * foot + across * *aside, lower * 0.8) && patch.holds(patch.middle + up * at_table + across * *aside, table) && (bank == 0.0 || patch.holds(patch.middle + up * at_upper + across * *aside, clear(tall)))).unwrap_or((left + right) / 2.0);
    let on = |along: f64, aside: f64| patch.middle + up * along + across * aside;
    let (pool, tarn) = (on(foot, aside), on(at_upper, aside));
    if bank > 0.0 {
        tall = tall.min(((patch.room(tarn) - upper) / bank - tilt - super::KNEE).max(water + 6.0));
    }
    // the tilt first, under everything: a broad hill beyond the high edge
    touches.push(Touch { at: on(high + 0.2 * (high - low), (left + right) / 2.0), range: 1.2 * (high - low), amount: tilt, sharp: false });
    touches.push(Touch { at: on(at_table, aside), range: table, amount: tall, sharp: true });
    touches.push(Touch { at: tarn, range: upper, amount: -(water + 3.0 + fall.between(0.0, 2.0)), sharp: false });
    // (deep for its width: water stands where the hollow is more than a cell under the level, and a shallow bowl is a wide ring of sand round a puddle)
    touches.push(Touch { at: pool, range: lower, amount: -(water + 8.0 + fall.between(0.0, 4.0)), sharp: false });
    let mut ponds = 2;
    // What is there already, as round places to keep clear of: the table, the pool, and the way between them.
    let mut taken: Vec<(DVec2, f64)> = vec![(on(at_table, aside), table), (pool, lower), (on(edge, aside), 6.0)];
    // the furthest of a dozen places from everything there, for something `range` across; `None` if none of them is on the lawn
    let place = |numbers: &mut Numbers, taken: &[(DVec2, f64)], range: f64, lowest: f64, highest: f64| {
        (0..12)
            .map(|_| on(numbers.between(lowest, highest), numbers.between(left, right)))
            .filter(|p| patch.holds(*p, range * 0.5))
            .map(|p| (taken.iter().map(|(at, r)| p.distance(*at) - r - 0.8 * range).fold(f64::MAX, f64::min), p))
            .filter(|(clear, _)| *clear > 1.0)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)
    };
    // the river, from the pool down to the low edge: one small hollow every four and a half cells along a winding line
    // (wider: each hollow wider by the river's width and as far again from the next, so that they still overlap into one water; the river keeps a hollow's width clear of the edge)
    let (mut along, phase, swing) = (foot - 0.6 * lower, rest.between(0.0, TAU), (0.04 * u).min(6.0));
    let mut river = 0;
    let (reach, apart) = (9.0 * sizes.river, 5.0 * sizes.river);
    while along > low + 5.0 * sizes.river && touches.len() < 150 {
        let p = on(along, aside + swing * ((foot - along) * TAU / 40.0 + phase).sin() * ((foot - along) / 12.0).min(1.0));
        if !patch.holds(p, 6.0 + 3.0 * (sizes.river - 1.0)) {
            break;
        }
        touches.push(Touch { at: p, range: reach, amount: -(water + 3.0), sharp: false });
        taken.push((p, 7.0 * sizes.river));
        along -= apart;
        river += 1;
    }
    let _ = river;
    // the ridge: two or three hills on the high side, to the other side of the middle from the table
    let side = if aside > (left + right) / 2.0 { -1.0 } else { 1.0 };
    let hills = 2 + (rest.next() * 2.0) as usize;
    for hill in 0..hills {
        let range = rest.between(0.14, 0.22) * u;
        let at = on(low + (high - low) * rest.between(0.5, 0.9), (left + right) / 2.0 + side * (right - left) * (0.12 + 0.13 * hill as f64) + rest.between(-0.05, 0.05) * u);
        if taken[..2].iter().all(|(p, r)| at.distance(*p) > r + 0.6 * range) && patch.covers(at) {
            touches.push(Touch { at, range, amount: range * rest.between(0.3, 0.5), sharp: false });
            taken.push((at, 0.6 * range));
        }
    }
    // the other ponds: by turns a tarn on a hill of its own and a mere in the low ground
    let wanted = ((patch.cells / 9000.0).round() as usize + 1).clamp(2, 6);
    for pond in 2..wanted {
        if pond % 2 == 0 {
            let range = (0.16 * u).clamp(14.0, 34.0) * rest.between(0.85, 1.1);
            let Some(at) = place(&mut rest, &taken, range, low + 0.25 * (high - low), high) else { continue };
            let hollow = 0.42 * range * sizes.pond.min(1.6);
            // (the hill is 0.376 of its height lower at the hollow's rim than at its middle: the hollow is dug that much deeper, and as deep again as a pond need be)
            touches.push(Touch { at, range, amount: 0.5 * range, sharp: false });
            // (a wider hollow's rim is lower down the hill: (1 - cos(pi f)) / 2 of its height lower, for a hollow f of the hill's range across, which is 0.376 at 0.42)
            let drop = (1.0 - (std::f64::consts::PI * hollow / range).cos()) / 2.0;
            touches.push(Touch { at, range: hollow, amount: -(drop * 0.5 * range + water + 3.5), sharp: false });
            taken.push((at, range));
        } else {
            let range = (0.13 * u).clamp(9.0, 26.0) * rest.between(0.8, 1.2) * sizes.pond;
            let Some(at) = place(&mut rest, &taken, range, low, low + 0.55 * (high - low)) else { continue };
            touches.push(Touch { at, range, amount: -(water + rest.between(7.0, 11.0)), sharp: false });
            taken.push((at, range));
        }
        ponds += 1;
    }
    // the mounds, of differing sizes, wherever there is most room left
    for _ in 0..((patch.cells / 6000.0).round() as usize).clamp(1, 7) {
        let range = (rest.between(0.08, 0.16) * u).max(7.0);
        let Some(at) = place(&mut rest, &taken, range, low, high) else { continue };
        touches.push(Touch { at, range, amount: range * rest.between(0.28, 0.48), sharp: false });
        taken.push((at, 0.7 * range));
    }
    (touches, ponds)
}

/// One plant of a landscape: which, where it stands on the lawn, how
/// large, which of its kind it is, and its own settings, each drawn
/// within what suits its kind (see [`planting`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Planted {
    pub kind: Kind,
    /// the cell of the lawn its foot is in, and the top of the soil there
    pub cell: [i32; 2],
    pub top: i32,
    pub height: f64,
    pub spread: f64,
    pub seed: u64,
    /// its fullness, count and bend (see [`crate::tree::Tree`])
    pub fullness: i32,
    pub count: i32,
    pub bend: i32,
    /// how far a yucca has grown up on a trunk: a Joshua tree in the desert ([`crate::tree::Tree::trunk`])
    pub trunk: i32,
    /// how many cells over the soil its foot is: a bracket fungus up a trunk, 0 for anything standing on the ground
    pub lift: i32,
    /// its trunk's width, by its age ([`crate::tree::Tree::girth`]); 100 for a plant with no trunk
    pub girth: i32,
    /// its kind's extras, on a share of each kind: fruit or flowers, a tree bare of leaves now and then ([`crate::tree::Tree::extras`])
    pub extras: bool,
    /// ivy or vines on a share of the trees that carry them and are big enough ([`crate::tree::Tree::ivy`])
    pub ivy: bool,
}

/// How old a landscape's tree is: what its height, its width against its
/// height, its trunk, its crookedness and its extras go by (see
/// [`planting`]).
///
/// A wood is of all ages: saplings and young trees where it is spreading,
/// mature trees through it, and here and there a veteran, broad and
/// thick-trunked. A grove spreads out from the trees that began it, so a
/// tree set beside another is a generation younger than it, on the whole,
/// and the youngest are at the grove's edges ([`Age::drawn`]). Before,
/// every tree was 0.3 to 0.5 of the patch's size in its kind's own
/// proportions, its trunk the usual for its height: the user found a
/// Randomized landscape's plants "all look very similar" (2026-11-22).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Age {
    Sapling,
    Young,
    Mature,
    Veteran,
}

impl Age {
    /// The age a throw from 0 to 1 gives a tree `generation` trees out
    /// from the one that began its grove: a sapling 15 times in 100, young
    /// 25, mature 45 and a veteran 15 for the first; each generation out
    /// shifts the throw by 0.12 towards the young, to three, where a
    /// sapling is half of them and none is a veteran.
    pub fn drawn(throw: f64, generation: u32) -> Age {
        let t = throw - 0.12 * generation.min(3) as f64;
        if t < 0.15 {
            Age::Sapling
        } else if t < 0.4 {
            Age::Young
        } else if t < 0.85 {
            Age::Mature
        } else {
            Age::Veteran
        }
    }

    /// Its height, as a share of `u` (see [`planting`]), the least and the
    /// most: a veteran about three times a sapling's, as an old oak of 25 m
    /// is to one of 8. They meet, so the heights run on without a gap.
    pub fn size(self) -> (f64, f64) {
        match self {
            Age::Sapling => (0.17, 0.25),
            Age::Young => (0.25, 0.34),
            Age::Mature => (0.34, 0.46),
            Age::Veteran => (0.46, 0.56),
        }
    }

    /// Its trunk's width, as a percentage of what is usual for its kind
    /// and height (Trunk width), the least and the most: a sapling's
    /// slender, a veteran's thick for its height, as a tree's girth goes on
    /// growing after its height has stopped.
    pub fn girth(self) -> (i32, i32) {
        match self {
            Age::Sapling => (75, 92),
            Age::Young => (88, 105),
            Age::Mature => (98, 118),
            Age::Veteran => (118, 150),
        }
    }

    /// How much wider for its height than its kind's proportions it is, on
    /// the whole: a young tree narrower, as it reaches up for the light,
    /// and a veteran grown out in the open broader.
    pub fn wider(self) -> f64 {
        match self {
            Age::Sapling => -0.07,
            Age::Young => -0.03,
            Age::Mature => 0.0,
            Age::Veteran => 0.08,
        }
    }
}

/// The least a landscape's tree may be tall: a sapling on a small lawn.
/// It was 40, where every kind is itself; at 34 a pine, a birch or a
/// palm is still one, with a little less of its detail.
pub const LEAST_TREE: f64 = 34.0;

/// What a landscape's plant of a kind may be, each its own about its
/// kind's: its height in cells; its width against its height, as a share
/// of its kind's proportions (its usual spread over its usual height);
/// its trunk's width, as Trunk width; and its fullness, count and bend
/// (see [`planting`]). The drawing in [`planting`] is held to these, and
/// a test holds every plant of every climate's landscapes to them
/// (`every_planted_plant_is_within_its_kinds_limits`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub height: (f64, f64),
    pub aspect: (f64, f64),
    pub girth: (i32, i32),
    pub fullness: (i32, i32),
    pub count: (i32, i32),
    pub bend: (i32, i32),
}

/// A kind's [`Limits`].
///
/// Fullness 35 under its kind's start and 25 over (a tree crowded among
/// others is the sparser, see [`grown_up`]), but the oak, the beech, the
/// willow and the kapok, 85 to 100: in scale with a lawn a tree is half
/// its usual size or less, and those are a trunk with a few tufts under
/// that. Count a third of its range to each side of its start (a pine of
/// four tiers, or a peony of nine blooms, is a setting someone chooses).
/// Bend 30 under its start and 45 over, which a palm's lean on a slope or
/// over water takes. Width for its height 0.75 to 1.32 of its kind's
/// proportions. A trunk 70 to 150% of the usual, for the kinds with one.
pub fn limits(kind: Kind) -> Limits {
    let plant = kind.plant();
    let (fullness, count, bend) = plant.start;
    let wide = ((plant.count.1 - plant.count.0) / 3).max(1);
    let tall = plant.size.0;
    let height = match kind {
        Kind::Kapok => (100.0, 190.0),
        Kind::Yucca => (9.0, 60.0),
        Kind::Saguaro | Kind::Candelabra => (LEAST_TREE, 110.0),
        Kind::Liana => (30.0, 190.0),
        _ if plant.category == crate::tree::Category::Tree => jungle_heights(kind).unwrap_or((LEAST_TREE, 130.0)),
        _ if plant.category == crate::tree::Category::Fungi => (crate::tree::Tree::least_height(kind), (tall * 1.4).ceil()),
        _ => jungle_heights(kind).unwrap_or((9.0, tall.max(9.0))),
    };
    let full = matches!(kind, Kind::Oak | Kind::Beech | Kind::Willow | Kind::Kapok);
    Limits {
        height,
        aspect: (0.75, 1.32),
        girth: if crate::tree::Tree::has_trunk(kind) { (70, 150) } else { (100, 100) },
        fullness: if full { (85, 100) } else { ((fullness - 35).max(0), (fullness + 25).min(100)) },
        count: ((count - wide).max(plant.count.0), (count + wide).min(plant.count.1)),
        bend: ((bend - 30).max(0), (bend + 45).min(100)),
    }
}

/// How often a plant of a kind has its extras in a landscape, where it is
/// `age` (a tree) or of no age told (the rest), in `climate`: fruit on a
/// palm or a banana old enough to bear it, flowers on a share of the cacti
/// and succulents, berries on a box now and then, and a broadleaf tree bare
/// of leaves, as a dead or dying one stands in a wood: one in twelve of the
/// veterans and one in seventy of the rest, and in autumn as many again of
/// the deciduous, as the first to drop their leaves. Never a pine's star,
/// a bracket's stump of its own or anything else that is no part of a
/// wild plant.
fn extras_share(kind: Kind, age: Option<Age>, climate: Climate) -> f64 {
    let old = matches!(age, None | Some(Age::Mature | Age::Veteran));
    match kind {
        Kind::Palm | Kind::DatePalm => if old { 0.45 } else if age == Some(Age::Young) { 0.15 } else { 0.0 },
        Kind::Banana => 0.35,
        Kind::Oak | Kind::Beech | Kind::Birch | Kind::Willow | Kind::ScotsPine | Kind::Kapok => {
            let dead = if age == Some(Age::Veteran) { 0.08 } else { 0.015 };
            let early = if climate == Climate::Autumn && !matches!(kind, Kind::ScotsPine | Kind::Kapok) { 0.08 } else { 0.0 };
            dead + early
        }
        Kind::Saguaro | Kind::Candelabra | Kind::Yucca => 0.25,
        Kind::Aloe | Kind::Barrel => 0.35,
        Kind::PricklyPear | Kind::OrganPipe => 0.3,
        Kind::Agave => 0.06,
        Kind::Boxwood => 0.12,
        _ => 0.0,
    }
}

/// How often a tree that carries ivy or vines and is big enough for them
/// has them in a landscape: ivy on over half the oaks, its picture, and
/// fewer of the others (a tree with ivy has no bracket fungus, liana or
/// orchid, which would grow through it, and those want trees too); vines on half the kapoks no liana of the landscape's
/// climbs; and a fifth more of the veterans, which have had longest.
fn ivy_share(kind: Kind, age: Age) -> f64 {
    let share = match kind {
        Kind::Oak => 0.55,
        Kind::Kapok => 0.5,
        Kind::Beech => 0.4,
        Kind::ScotsPine => 0.35,
        Kind::Birch => 0.3,
        _ => 0.0,
    };
    share + if age == Age::Veteran { 0.2 } else { 0.0 }
}

/// A landscape's tree made the age it is (see [`Age`]), where it stands:
/// its trunk's width by its age; sparser of leaf where it is `crowded`
/// among other trees, in their shade; crookeder or droopier the older it
/// is, and a palm leaning on a `slope` and over water (`wet`), as palms
/// lean out to the light; and its extras by its age. Each held to its
/// kind's [`limits`]. Its ivy is drawn last, once what else grows on the
/// trees is known (see [`found`]).
fn grown_up(numbers: &mut Numbers, plant: &mut Planted, age: Age, crowded: usize, slope: f64, wet: bool, climate: Climate) {
    let limits = limits(plant.kind);
    if crate::tree::Tree::has_trunk(plant.kind) {
        let (least, most) = age.girth();
        plant.girth = (numbers.between(least as f64, most as f64).round() as i32).clamp(limits.girth.0, limits.girth.1);
    }
    plant.fullness = (plant.fullness - 6 * crowded.min(2) as i32).clamp(limits.fullness.0, limits.fullness.1);
    let lean = match plant.kind {
        Kind::Palm | Kind::DatePalm => slope * 60.0 + if wet { 15.0 } else { 0.0 },
        _ => (match age { Age::Sapling => -10.0, Age::Young => -4.0, Age::Mature => 0.0, Age::Veteran => 12.0 }) + slope * 25.0,
    };
    plant.bend = (plant.bend + lean.round() as i32).clamp(limits.bend.0, limits.bend.1);
    plant.extras = numbers.next() < extras_share(plant.kind, Some(age), climate);
}

/// Which plants a landscape grows: each climate its own kinds, and only
/// those (the user, 2026-11-19); and its ground's colours, which the editor
/// gives each climate (the user, 2026-11-20: "there should just be one
/// climate dropdown", where the ground's colours were a list of their own
/// and a Tropical ground grew cherry trees). The temperate flora grows in
/// four seasons and grounds of its own: a meadow, dry grassland, autumn
/// and winter, which were sets of the ground's colours alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Climate {
    /// the trees, bushes and flowers of a garden in the north, and fungi in the woods' shade
    #[default]
    Temperate,
    /// the temperate flora on a meadow's lighter, yellower grass
    Meadow,
    /// the temperate flora on dry grassland
    Dry,
    /// the temperate flora in its autumn colours, where a kind has them
    Autumn,
    /// the temperate flora under snow, its pond frozen
    Winter,
    /// cypress and date palm, with yucca, agave and the bushes of a dry coast
    Mediterranean,
    /// cacti, yucca and the Joshua tree
    Desert,
    /// a jungle: kapok and palms over bananas, tree ferns and bamboo, dense
    /// ground plants, and orchids and lianas on the trunks
    Tropical,
}

/// The climates, with the words a save writes them by, in the order the
/// list shows them: Temperate first, as the usual, then by name, as every
/// list is to be.
pub const CLIMATES: [(Climate, &str); 8] = [(Climate::Temperate, "temperate"), (Climate::Autumn, "autumn"), (Climate::Desert, "desert"), (Climate::Dry, "dry"), (Climate::Meadow, "meadow"), (Climate::Mediterranean, "mediterranean"), (Climate::Tropical, "tropical"), (Climate::Winter, "winter")];

impl Climate {
    /// Its name in a menu.
    pub fn title(self) -> &'static str {
        match self {
            Climate::Temperate => "Temperate",
            Climate::Meadow => "Meadow",
            Climate::Dry => "Dry grassland",
            Climate::Autumn => "Autumn",
            Climate::Winter => "Winter",
            Climate::Mediterranean => "Mediterranean",
            Climate::Desert => "Desert",
            Climate::Tropical => "Tropical",
        }
    }
}

/// How thickly a landscape plants each group, 0 for none to 100: its
/// Trees, Bushes, Flowers and Fungi sliders (the user, 2026-11-19).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Density {
    pub trees: i32,
    pub bushes: i32,
    pub flowers: i32,
    pub fungi: i32,
}

impl Density {
    /// One density for all four groups, as a lawn saved with one had.
    pub fn all(density: i32) -> Density {
        Density { trees: density, bushes: density, flowers: density, fungi: density }
    }

    /// A lawn's own.
    pub fn of(grass: &super::Grass) -> Density {
        Density { trees: grass.foliage, bushes: grass.bushes, flowers: grass.flowers, fungi: grass.fungi }
    }
}

/// What a climate grows, group by group (see [`planting`]): trees by the
/// ground they stand on, then bushes and flowers, each with the kinds that
/// grow together with it.
///
/// The kinds are those of [`crate::tree::PLANTS`] that live outdoors in
/// each climate, as the user named them (2026-11-19) and filled in from
/// the rest:
///
/// - Temperate: the broadleaf trees and both pines; boxwood and hydrangea,
///   the "hedges", in clumps and short rows; tulips, daffodils, daisies,
///   peonies, sunflowers, petunias and beds of mixed flowers. Fungi in the
///   trees' shade.
/// - Mediterranean: cypress and date palm; yucca, agave, prickly pear (at
///   home round the Mediterranean since the 16th century) and boxwood (the
///   Mediterranean box, *Buxus sempervirens*, is native there); sunflowers,
///   daisies and petunias.
/// - Desert: saguaro, candelabra and the Joshua tree (a yucca on a trunk);
///   organ pipe, prickly pear, agave and yucca as its bushes; barrels and
///   aloes, small, as its flowers.
/// - Tropical: a jungle, in layers (the user, 2026-11-20): kapok and
///   coconut palms with a few date palms for its canopy; bananas, tree
///   ferns and bamboo for its understorey (`under`); monstera, elephant
///   ears and hibiscus with hydrangea and aloe as its bushes; heliconias,
///   birds of paradise and petunias as its flowers; and orchids and lianas
///   on its trunks (see [`planting`]). Its sunflowers were taken out then.
///
/// The Hedge plant is not among them: it is to become a texture (the
/// user). Nor are the potted plants, the vine or a single flower head,
/// which belong to a garden and not to ground.
struct Flora {
    /// trees for low, open ground; for high ground; for the water's edge
    low: &'static [Kind],
    high: &'static [Kind],
    wet: &'static [Kind],
    /// the understorey: plants a tree's size or less, under and between
    /// the trees; a jungle's alone has one
    under: &'static [Kind],
    bushes: &'static [Kind],
    flowers: &'static [Kind],
    /// which kinds grow together: a drift of one has the other among it
    together: &'static [(Kind, Kind)],
}

impl Climate {
    fn flora(self) -> Flora {
        use Kind::*;
        match self {
            // (the seasons and grounds of the temperate climate grow its flora; the editor colours each by its season)
            Climate::Temperate | Climate::Meadow | Climate::Dry | Climate::Autumn | Climate::Winter => Flora { low: &[Birch, Cherry, Oak, Beech], high: &[Pine, ScotsPine, Birch], wet: &[Willow], under: &[], bushes: &[Boxwood, Hydrangea], flowers: &[Tulip, Daffodil, Daisy, Peony, Sunflower, Petunia, Bed], together: &[(Tulip, Daffodil), (Daisy, Peony), (Petunia, Bed), (Boxwood, Hydrangea), (Sunflower, Daisy)] },
            Climate::Mediterranean => Flora { low: &[Cypress, DatePalm, Cypress], high: &[Cypress], wet: &[DatePalm], under: &[], bushes: &[Agave, Yucca, PricklyPear, Boxwood], flowers: &[Sunflower, Daisy, Petunia], together: &[(Agave, Yucca), (Sunflower, Daisy), (Boxwood, Agave)] },
            Climate::Desert => Flora { low: &[Saguaro, Yucca, Candelabra, Saguaro], high: &[Saguaro, Yucca], wet: &[Yucca], under: &[], bushes: &[OrganPipe, PricklyPear, Agave, Yucca], flowers: &[Barrel, Aloe], together: &[(Barrel, PricklyPear), (Agave, Aloe), (OrganPipe, Barrel)] },
            // (no sunflower, a plant of temperate fields (the user, 2026-11-20): the jungle's own flowers and the petunia)
            Climate::Tropical => Flora {
                low: &[Kapok, Palm, Kapok, DatePalm],
                high: &[Kapok, Palm],
                wet: &[Palm],
                under: &[Banana, TreeFern, Bamboo],
                // (the jungle's own twice over: the grove a place is in picks from the list, and the hydrangea and the aloe, a garden's and a dry country's, are the fewer)
                bushes: &[Monstera, ElephantEar, Hibiscus, Hydrangea, Aloe, Monstera, ElephantEar, Hibiscus],
                flowers: &[Heliconia, BirdOfParadise, Petunia, Heliconia, BirdOfParadise],
                together: &[(Heliconia, BirdOfParadise), (Hibiscus, Heliconia), (Banana, TreeFern)],
            },
        }
    }
}

/// The most plants a landscape of [`BASE_CELLS`] is given, and the most
/// bricks they are reckoned to be between them (see [`planting`]). Eighty,
/// where it was forty: drifts of flowers and troops of fungi are many
/// plants of few bricks each, and the bricks are held as they were. A
/// larger lawn's grow with it ([`scale`]).
pub const MOST_PLANTS: usize = 80;
pub const MOST_BRICKS: f64 = 260_000.0;

/// The groups a landscape plants, in the order its plants are listed:
/// trees, a jungle's understorey and lianas, bushes, flowers, a jungle's
/// orchids, and fungi. The bounds below are a group each in this order.
pub const GROUPS: [&str; 7] = ["trees", "understorey", "lianas", "bushes", "flowers", "orchids", "fungi"];

/// Each group's share of [`MOST_PLANTS`], so that no group takes the
/// others' (trees, bushes, flowers and fungi; a jungle's groups are its
/// own, [`JUNGLE_OF`]).
const MOST_OF: [usize; 7] = [18, 0, 0, 20, 28, 0, 14];

/// A jungle's bounds, in place of [`MOST_PLANTS`], [`MOST_BRICKS`] and
/// [`MOST_OF`]: more plants, and more bricks, for its layers. Its ground
/// plants are many of a few thousand bricks each, and it is dense where
/// the other climates are open; it has no fungi. The most of its trees,
/// understorey, lianas, bushes, flowers and orchids.
pub const JUNGLE_PLANTS: usize = 150;
pub const JUNGLE_BRICKS: f64 = 420_000.0;
const JUNGLE_OF: [usize; 7] = [18, 24, 6, 36, 36, 24, 0];

/// The cells of lawn the bounds above are for. A lawn 180 by 120, on
/// which the plantings are pinned (`the_other_climates_plant_what_they_did_before_the_jungle`),
/// has 44,000 to 48,000 cells, and the editor's new lawn, 144 by 96,
/// fewer: so neither's planting changes. Past it the bounds grow in
/// proportion to the lawn's cells ([`scale`]), so that a large lawn is
/// planted as thickly as this one (the user, 2026-11-21: on a very large
/// lawn at 100% "I am only seeing a few trees being placed, and no
/// flowers", where the bounds were these whatever the lawn's size).
pub const BASE_CELLS: f64 = 50_000.0;

/// How many times [`BASE_CELLS`] a lawn of `cells` is, and 1 for a smaller
/// one: what its bounds are multiplied by. Below it they stay as they
/// were, since a small lawn's planting goes by its area already (a tree
/// for every 1,400 cells) and its bounds were never reached.
pub fn scale(cells: f64) -> f64 {
    (cells / BASE_CELLS).max(1.0)
}

/// The most bricks a landscape's plants are reckoned to be between them,
/// however large the lawn, where the computer is not asked: the browser
/// page's, the tests' and [`planting`]'s. A safety ceiling, in place of
/// the bounds' [`scale`] where that is more. The editor on a desktop sizes
/// its own from the computer's memory (`editor::memory`), and says when it
/// left plants out (`plants_held_because`). One million: about 30 MB of
/// `CellBrick`s, and as many again in the editor's copies for drawing,
/// well inside a browser tab's memory (a wasm32 page has 4 GB at most, and
/// a phone's tab far less); and the bricks of four lawns 180 by 120 at the
/// most their bounds give.
pub const MOST_PLANTED_BRICKS: f64 = 1_000_000.0;

/// The heights a jungle grows a kind at, in cells, the least and the most:
/// its real heights beside a player 25 tall (see [`crate::tree::PLANTS`]),
/// but the canopy's, which goes by the patch as every climate's trees do
/// (see [`planting`]). `None` for a kind that is no jungle plant, or whose
/// height goes by something else: the kapok's by the patch, an orchid's
/// and a liana's by the tree they grow on.
pub fn jungle_heights(kind: Kind) -> Option<(f64, f64)> {
    match kind {
        // 3 to 4.5 m, 3 to 5.4 m, 4.3 to 6.8 m: all under the shortest kapok, 100 tall
        Kind::Banana => Some((40.0, 62.0)),
        Kind::TreeFern => Some((42.0, 75.0)),
        Kind::Bamboo => Some((60.0, 95.0)),
        // a monstera on the ground 1.1 to 2.1 m, an elephant ear 1.3 to 2.4 m,
        // a bird of paradise 1.1 to 1.9 m, a heliconia 1.4 to 2.9 m, a hibiscus 1.7 to 2.9 m
        Kind::Monstera => Some((16.0, 30.0)),
        Kind::ElephantEar => Some((18.0, 34.0)),
        Kind::BirdOfParadise => Some((16.0, 26.0)),
        Kind::Heliconia => Some((20.0, 40.0)),
        Kind::Hibiscus => Some((24.0, 40.0)),
        // half a metre to 80 cm, flowers and all
        Kind::Orchid => Some((7.0, 11.0)),
        _ => None,
    }
}

/// How far out from a tree's middle its foot reaches, and how tall a plant
/// may be to stand under its leaves, in a jungle: the trees and the
/// understorey that others stand under. `None` for the rest, which
/// nothing stands under.
///
/// From how each is grown: a kapok's planks reach a little over three of
/// its trunk's radii out, its trunk 0.03 of its height through, and its
/// lowest limbs leave it at 0.58 of its height (`tree::jungle::KAPOK`); a
/// palm's trunk is 0.021 of its height through, half as wide again at its
/// foot, and its oldest fronds hang to about half its height (`tree::palm`);
/// a banana's soft trunk is 0.038 through and its leaves leave it at half
/// its height, the oldest hanging; a tree fern's crown is over half its
/// height. Each with a cell or two to spare.
fn canopy(plant: &Planted) -> Option<(f64, f64)> {
    let h = plant.height;
    match plant.kind {
        Kind::Kapok => Some((0.105 * h + 1.5, 0.5 * h)),
        Kind::Palm => Some((0.03 * h + 2.0, 0.5 * h)),
        Kind::DatePalm => Some((0.06 * h + 2.0, 0.5 * h)),
        Kind::Banana => Some((0.05 * h + 1.5, 0.4 * h)),
        Kind::TreeFern => Some((0.04 * h + 1.5, 0.5 * h)),
        _ => None,
    }
}

/// About how many bricks a plant of a kind is at its usual size
/// ([`crate::tree::Tree::usual_size`]): from docs/performance.md where it
/// has the kind, and reckoned from kinds of a like build for the others
/// (a palm's crown as a pine's, a cactus by its surface). A plant's bricks
/// go by its surface, so one of another height is reckoned at these times
/// the square of the heights' ratio. Only to keep a landscape's plants
/// within [`MOST_BRICKS`]: nothing is built to find out.
fn usual_bricks(kind: Kind) -> f64 {
    match kind {
        Kind::Oak => 40_000.0,
        Kind::Beech => 48_000.0,
        Kind::Pine | Kind::ScotsPine => 30_000.0,
        Kind::Birch => 22_000.0,
        Kind::Willow => 45_000.0,
        Kind::Cherry => 40_000.0,
        Kind::Palm | Kind::DatePalm => 20_000.0,
        Kind::Cypress => 9_000.0,
        Kind::Saguaro | Kind::Candelabra => 12_000.0,
        Kind::OrganPipe => 10_000.0,
        Kind::Yucca | Kind::Agave | Kind::PricklyPear => 6_000.0,
        Kind::Barrel | Kind::Aloe => 2_500.0,
        Kind::Boxwood => 8_500.0,
        Kind::Hydrangea => 17_000.0,
        Kind::Peony => 3_800.0,
        Kind::Sunflower => 9_000.0,
        Kind::Tulip => 5_900.0,
        Kind::Daisy | Kind::Daffodil => 4_000.0,
        Kind::Petunia => 4_000.0,
        Kind::Bed => 8_000.0,
        Kind::FlyAgaric | Kind::Porcini | Kind::Chanterelle => 150.0,
        Kind::Bracket => 300.0,
        // (the jungle's, measured on 2026-11-20 and taken to their usual sizes; the kapok's as full of leaf as a landscape grows it)
        Kind::Kapok => JUNGLE_USUAL[0],
        Kind::Banana => JUNGLE_USUAL[1],
        Kind::TreeFern => JUNGLE_USUAL[2],
        Kind::Bamboo => JUNGLE_USUAL[3],
        Kind::Monstera => JUNGLE_USUAL[4],
        Kind::ElephantEar => JUNGLE_USUAL[5],
        Kind::BirdOfParadise => JUNGLE_USUAL[6],
        Kind::Heliconia => JUNGLE_USUAL[7],
        Kind::Hibiscus => JUNGLE_USUAL[8],
        Kind::Orchid => JUNGLE_USUAL[9],
        Kind::Liana => JUNGLE_USUAL[10],
        _ => 10_000.0,
    }
}

/// The bricks of the jungle's kinds at their usual sizes, in the order
/// of [`Kind`]: the kapok to the liana.
const JUNGLE_USUAL: [f64; 11] = [40_000.0, 1_700.0, 3_800.0, 5_200.0, 1_100.0, 1_300.0, 800.0, 1_200.0, 6_300.0, 100.0, 700.0];

/// Which fungi grow in a tree's shade, by its kind: fly agaric under birch
/// and pine, porcini under oak and beech, chanterelle under beech and pine
/// (the user, 2026-11-19, as the mycorrhizal partners they are). None under
/// a tree no fungus here keeps company with.
fn fungi_under(tree: Kind) -> &'static [Kind] {
    match tree {
        Kind::Birch => &[Kind::FlyAgaric],
        Kind::Pine | Kind::ScotsPine => &[Kind::FlyAgaric, Kind::Chanterelle],
        Kind::Oak => &[Kind::Porcini],
        Kind::Beech => &[Kind::Porcini, Kind::Chanterelle],
        _ => &[],
    }
}

/// How thick a tree's trunk is for each cell of its height, as its kind's
/// habit grows it (`crate::tree`'s `OAK`, `BEECH` and `WILLOW`, their girth
/// made thinner by a beech's and a willow's lean): the trees a bracket
/// fungus grows on. A bracket is set against the trunk's side, a cell off
/// it, so a little too thin is a gap of a cell and never a bracket inside
/// the wood.
fn trunk_of(tree: Kind) -> Option<f64> {
    match tree {
        Kind::Oak => Some(0.055),
        Kind::Beech => Some(0.04 * 0.83),
        Kind::Willow => Some(0.05 * 0.83),
        _ => None,
    }
}

/// A number drawn about a kind's own starting `start`, `spread` to each
/// side and held in `range`: a plant's own fullness, count or bend.
fn about(numbers: &mut Numbers, start: i32, spread: i32, range: (i32, i32)) -> i32 {
    (start + (numbers.between(-1.0, 1.0) * spread as f64).round() as i32).clamp(range.0, range.1)
}

/// The plants that belong on a lawn's ground, for a landscape of
/// `climate`: trees, bushes, flowers and fungi, each where its kind grows,
/// in drifts and clumps of their own kind with the kinds that grow with
/// them, `density` saying how thickly each group grows (0 for none to 100).
///
/// Where each grows. Nothing stands in water, on a cliff, on ground that
/// rises more than 0.45 for each cell along, within three cells of the
/// lawn's edge, or within ten cells of falling water, which a tree at its
/// foot would hide.
///
/// - **Trees.** By the water (within seven cells and no more than three
///   above it) the climate's water tree, a willow in the temperate; on
///   ground over half as high as the lawn's highest its high trees, pines
///   in the temperate; elsewhere its low ones, of which an oak or a beech
///   only where it will be 60 or 85 tall (a birch where it would not).
///   Trees grow in groves of one kind: which of the kinds a place has goes
///   by a number that is the same over squares 80 cells across, three
///   times in four, and by the tree's own throw the fourth. Bushes and
///   flowers the same over squares 45 across, so that clumps and drifts
///   near one another are mostly of one kind. Kept if its crown would overlap no
///   other tree's by more than a fifth of the two spreads.
/// - **Bushes** in clumps of two to five and short rows of three to six,
///   each of one kind with now and then the kind that grows with it, at
///   the edges of clearings: a little way outside a tree's crown, or
///   anywhere for a landscape with no trees.
/// - **Flowers** in drifts of three to eight, of one kind with a few of the
///   kind that grows with it, in clearings and by the water.
/// - **Fungi** in troops in a tree's shade, a third to three quarters of
///   the way out under its crown, of the kinds that keep its kind company
///   (see [`fungi_under`]); and a bracket on the trunk of a tree 60 tall or
///   more of the kinds it grows on (see [`trunk_of`]).
///
/// Every plant's own settings are drawn within its kind's: its seed, its
/// size (by its height and spread, which is what a plant's Size slider
/// sets too), and its fullness, count and bend about the numbers the kind
/// starts at; a yucca in the desert grows on a trunk, a Joshua tree.
///
/// How many. A tree's height is 0.3 to 0.5 of `u`, the square root of the
/// lawn's area, between 40 and 130 cells (a desert's or a Mediterranean's
/// lower), so that trees are in scale with the patch: a lawn 180 by 120
/// has trees 44 to 74 tall. At a density of 100 a tree is tried for every
/// 1,400 cells of lawn, about as many bushes in clumps, half as many again
/// flowers in drifts, and two troops of fungi under each tree that has
/// any; fewer in proportion below.
///
/// The bounds. Of each group no more than its share of [`MOST_PLANTS`]
/// ([`MOST_OF`]), and between them no more bricks than [`MOST_BRICKS`] as
/// [`reckoned`]; each [`scale`] times as many on a lawn larger than
/// [`BASE_CELLS`], and the bricks never more than [`MOST_PLANTED_BRICKS`].
/// Where the plants found are more bricks than that, every group is thinned
/// alike, each to the same part of its bricks ([`shared`]): so the groups
/// keep the proportions their sliders gave them, no group takes another's
/// share, and none whose slider is above zero is left out. A group keeps the plants it found in the
/// order found, as many as its share holds, and its first whatever that
/// is. Where the trees are cut, the landscape is planted again with the
/// trees kept, so that the bushes, flowers and fungi take the room of
/// those left out and every plant that grows on a tree has its tree.
/// (The trees went first, and on a large lawn a few tall trees took all
/// the bricks: the user, 2026-11-21.)
pub fn planting(ground: &Ground, seed: u64, density: Density, climate: Climate) -> Vec<Planted> {
    planted(ground, seed, density, climate, MOST_PLANTED_BRICKS).plants
}

/// A landscape's plants (see [`planting`]), how many of each group were
/// kept, and what its bounds left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Planting {
    pub plants: Vec<Planted>,
    /// how many of each of [`GROUPS`] are among `plants`
    pub kept: [usize; 7],
    /// the bricks `plants` are [`reckoned`] at between them
    pub bricks: f64,
    /// how many plants of each group were found room for before the
    /// bricks were shared (the trees the first time, where it was planted
    /// again, and the others the second), and the bricks of all found the
    /// first time
    pub found: [usize; 7],
    pub wanted: f64,
    /// the bricks the lawn's size gives its plants ([`MOST_BRICKS`] times
    /// [`scale`]), and the ceiling it was planted under
    pub share: f64,
    pub ceiling: f64,
}

/// Which bound left plants out of a landscape (see [`Planting::held`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// the bricks of the lawn's size, as thick as the base lawn is planted
    Share,
    /// the ceiling on a landscape's plants' bricks, the computer's
    Ceiling,
}

impl Planting {
    /// Which bound left plants out, if any: the ceiling where it was the
    /// lower and the plants found wanted more than it, else the lawn's
    /// share where they wanted more than that.
    pub fn held(&self) -> Option<Held> {
        if self.left_out().0 == 0 {
            None
        } else if self.ceiling < self.share && self.wanted > self.ceiling {
            Some(Held::Ceiling)
        } else {
            (self.wanted > self.share).then_some(Held::Share)
        }
    }

    /// About how many plants, and how many bricks, the bounds left out.
    pub fn left_out(&self) -> (usize, f64) {
        (self.found.iter().sum::<usize>().saturating_sub(self.plants.len()), (self.wanted - self.bricks).max(0.0))
    }
}

/// About how many bricks a plant will be: its kind's at its usual size
/// ([`usual_bricks`]), times the square of its height over that size's.
pub fn reckoned(plant: &Planted) -> f64 {
    usual_bricks(plant.kind) * (plant.height / crate::tree::Tree::usual_size(plant.kind).0).powi(2)
}

/// [`planting`] under the ceiling `ceiling` on its plants' bricks (the
/// editor's is the computer's: `State::most_plant_bricks`), with what was
/// kept and what was left out.
pub fn planted(ground: &Ground, seed: u64, density: Density, climate: Climate, ceiling: f64) -> Planting {
    let Some(first) = found(ground, seed, density, climate, None) else { return Planting { ceiling, ..Planting::default() } };
    let wants = |found: &Found| -> [f64; 7] { std::array::from_fn(|g| found.groups[g].iter().map(reckoned).sum()) };
    let budget = first.bricks.min(ceiling);
    let wanted = wants(&first);
    let (trees_found, share) = (first.groups[0].len(), first.bricks);
    let mut got = shared(&wanted, budget);
    let trees = kept(&first.groups[0], got[0]);
    let found = if trees < first.groups[0].len() {
        // (the first `trees` are found again as they were, the numbers drawn for them the same; the rest then find their places among those alone)
        let again = found(ground, seed, density, climate, Some((trees, first.groups[0].len()))).unwrap_or_default();
        // (the trees keep what they were given, which held them; the rest is shared among the others)
        let mut others = wants(&again);
        let theirs = std::mem::take(&mut others[0]);
        got = shared(&others, (budget - theirs).max(0.0));
        got[0] = theirs;
        again
    } else {
        first
    };
    let kept: [usize; 7] = std::array::from_fn(|g| kept(&found.groups[g], got[g]));
    let mut found_count = found.groups.each_ref().map(Vec::len);
    found_count[0] = trees_found;
    let plants: Vec<Planted> = found.groups.into_iter().zip(kept).flat_map(|(group, n)| group.into_iter().take(n)).collect();
    Planting { bricks: plants.iter().map(reckoned).sum(), plants, kept, found: found_count, wanted: wanted.iter().sum(), share, ceiling }
}

/// `total` shared among groups that want `wants`: all they want where it
/// is enough, and otherwise each the same part of what it wants. So every
/// group is thinned alike and keeps the proportion to the others that the
/// sliders gave it (what a group finds goes by its slider: a tree for every
/// 1,400 cells at 100, half as many at 50), none takes another's share,
/// and none whose slider is above zero is left out. Shared by the groups'
/// shares of the plants ([`MOST_OF`]) instead, the trees, a few times a
/// flower's bricks each, were 3 in 100 of a large lawn's plants for their
/// share's 22.
fn shared(wants: &[f64; 7], total: f64) -> [f64; 7] {
    let part = (total / wants.iter().sum::<f64>()).min(1.0);
    wants.map(|w| w * part)
}

/// How many of a group's plants, from the first, are within `bricks`:
/// and the first whatever it is, so that a group is never left out by a
/// share smaller than its first plant.
fn kept(group: &[Planted], bricks: f64) -> usize {
    let mut sum = 0.0;
    group.iter().take_while(|plant| {
        sum += reckoned(plant);
        sum <= bricks
    }).count().max(group.len().min(1))
}

/// The plants a landscape finds room for, group by group in the order of
/// [`GROUPS`], before they are held to its bricks (see [`planting`]), and
/// the bricks the lawn's size gives them. `None` where nothing
/// is planted. `trees`, when given, is how many trees to keep of those
/// found, and how many there were, which the bushes and flowers still go
/// by.
#[derive(Default)]
struct Found {
    groups: [Vec<Planted>; 7],
    bricks: f64,
}

fn found(ground: &Ground, seed: u64, density: Density, climate: Climate, trees_cut: Option<(usize, usize)>) -> Option<Found> {
    let share = |d: i32| d.clamp(0, 100) as f64 / 100.0;
    let (dt, db, dfl, dfu) = (share(density.trees), share(density.bushes), share(density.flowers), share(density.fungi));
    let patch = Patch::of(ground);
    if dt + db + dfl + dfu <= 0.0 || patch.cells < 1.0 {
        return None;
    }
    let flora = climate.flora();
    // (a jungle plants in layers: see the comments on each below. Nothing it does is done, nor any number drawn for it, for another climate.)
    let jungle = !flora.under.is_empty();
    // (each group's share of the plants, as many times over as the lawn is larger than the base)
    let k = scale(patch.cells);
    let most_of: [usize; 7] = (if jungle { JUNGLE_OF } else { MOST_OF }).map(|m| (m as f64 * k).floor() as usize);
    let bricks = k * if jungle { JUNGLE_BRICKS } else { MOST_BRICKS };
    let u = patch.cells.sqrt();
    let mut numbers = Numbers::new(seed, 0xF011A6E);
    let (lo, hi) = ground.cells();
    let at = |p: DVec2| ground.at(p.x.floor() as i32, p.y.floor() as i32);
    let highest = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter_map(|(x, y)| ground.at(x, y)).filter(|place| place.covered).map(|place| place.height).fold(1.0, f64::max);
    // whether a plant may stand at a place, and whether water is near it
    // (and not within ten cells of falling water, on any side: a fall is to be seen, and a tree at its foot hides it)
    let falls: Vec<DVec2> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|(x, y)| ground.at(*x, *y).is_some_and(|place| place.falls_from.zip(place.water).is_some_and(|(from, level)| from - level >= 2))).map(|(x, y)| DVec2::new(x as f64 + 0.5, y as f64 + 0.5)).collect();
    let stands = |p: DVec2| {
        let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
        at(p).is_some_and(|place| place.covered && place.water.is_none() && place.cliff == 0 && !place.stream) && ground.slope(x, y).is_some_and(|slope| slope.length() <= 0.45) && patch.holds(p, 3.0) && falls.iter().all(|fall| fall.distance(p) > 10.0)
    };
    let by_water = |p: DVec2| {
        let here = at(p).map_or(0.0, |place| place.height);
        (0..16).any(|k| (3..=7).step_by(2).any(|far| at(p + DVec2::from_angle(TAU * k as f64 / 16.0) * far as f64).is_some_and(|place| place.water.is_some_and(|level| here - (level as f64) <= 3.0 + 1.6))))
    };
    let usual = |kind: Kind| crate::tree::Tree::usual_size(kind);
    // A plant's own settings, drawn about what its kind starts at: a
    // fullness and a bend fifteen either way, and a count a quarter of its
    // range either way. (Not over the whole range: a pine with four tiers
    // or a peony of nine blooms is a setting someone chooses, and every
    // plant of a landscape at the far ends of its kind looked strange.)
    // (Wider than it was, fifteen either way and a quarter of the count's
    // range, which with every tree of one size and shape made a
    // landscape's plants look alike (the user, 2026-11-22); held to the
    // kind's [`limits`]. A trunk a little wider or narrower than the
    // usual, and the kind's extras on a share of them. A tree is then made
    // its age by [`grown_up`].)
    let own = |numbers: &mut Numbers, kind: Kind, cell: [i32; 2], top: i32, height: f64, spread: f64| {
        let plant = kind.plant();
        let (fullness, count, bend) = plant.start;
        let limits = limits(kind);
        let wide = ((plant.count.1 - plant.count.0) / 3).max(1);
        // (a yucca in the desert is a Joshua tree: up on a trunk)
        let trunk = if kind == Kind::Yucca && climate == Climate::Desert && height >= 30.0 { numbers.between(45.0, 90.0).round() as i32 } else { 0 };
        let seed = numbers.whole();
        let fullness = if limits.fullness.0 >= 85 { numbers.between(85.0, 100.0).round() as i32 } else { about(numbers, fullness, 22, limits.fullness) };
        let (count, bend) = (about(numbers, count, wide, limits.count), about(numbers, bend, 25, limits.bend));
        let girth = if crate::tree::Tree::has_trunk(kind) { numbers.between(90.0, 112.0).round() as i32 } else { 100 };
        let extras = numbers.next() < extras_share(kind, None, climate);
        Planted { kind, cell, top, height, spread, seed, fullness, count, bend, trunk, lift: 0, girth, extras, ivy: false }
    };
    // which kind of a list grows at a place: the kind of its grove (the same over squares `side` across) three times in four, and any the fourth
    let grove = |p: DVec2, side: f64, list: &[Kind], pick: f64| {
        let square = (p / side).floor();
        let of_grove = crate::tree::hash(square.x as i32, square.y as i32, 77, seed as u32);
        list[(if pick < 0.75 { of_grove } else { (pick - 0.75) * 4.0 } * list.len() as f64) as usize % list.len()]
    };
    let mut trees: Vec<(Planted, DVec2)> = Vec::new();
    // (how many trees out from the one that began its grove each is, and its age: see `Age`)
    let mut generations: Vec<u32> = Vec::new();
    let mut ages: Vec<Age> = Vec::new();
    // the trees
    if dt > 0.0 {
        let tries = (dt * patch.cells / 1400.0 * 3.0).ceil() as usize;
        let wanted = ((dt * patch.cells / 1400.0).round() as usize).clamp(1, most_of[0]);
        // (as many as were kept, where the landscape is planted again for them: see `planted`)
        let wanted = trees_cut.map_or(wanted, |(kept, _)| wanted.min(kept));
        for _ in 0..tries {
            if trees.len() >= wanted {
                break;
            }
            // (seven tries in ten beside a tree already there, a little more than the two crowns apart: trees stand in groves, not spread evenly)
            let beside = (!trees.is_empty() && numbers.next() < 0.7).then(|| (numbers.next() * trees.len() as f64) as usize % trees.len());
            let p = match beside.map(|b| trees[b]) {
                Some((tree, q)) => q + DVec2::from_angle(numbers.between(0.0, TAU)) * tree.spread * numbers.between(1.7, 2.2),
                None => DVec2::new(numbers.between(lo[0] as f64, hi[0] as f64), numbers.between(lo[1] as f64, hi[1] as f64)),
            };
            // (its age, a generation younger than the tree it is set beside: see `Age`)
            let generation = beside.map_or(0, |b| generations[b] + 1);
            let (pick, age) = (numbers.next(), Age::drawn(numbers.next(), generation));
            let size = numbers.between(age.size().0, age.size().1) * u;
            let aspect = numbers.between(0.82, 1.2) + age.wider();
            if !stands(p) {
                continue;
            }
            let high = at(p).map_or(0.0, |place| place.height) > 0.5 * highest && highest > 6.0;
            // (An oak or a beech only where it will be large: their leaves are in masses whose size goes with the tree's, and under 60 tall an oak is a trunk with a few tufts, and a beech under 85. A birch, a cherry, a pine and a willow are themselves at 40.)
            // (a grove of oaks or beeches has birches among it where a tree would be too small for either, see above)
            let wet = by_water(p);
            let zone = if wet { flora.wet } else if high { flora.high } else { flora.low };
            // (and of the kind of the tree it is beside, where that kind grows here, nine times in ten)
            let kind = match beside.map(|b| trees[b].0.kind).filter(|kind| zone.contains(kind) && numbers.next() < 0.9) {
                Some(kind) => kind,
                None => grove(p, 80.0, zone, pick),
            };
            // (A jungle's canopy is kapoks above all: one in three of its trees at the least, two at the least, where a kapok grows. A grove of palms begun first kept them out of some.)
            let kapoks = trees.iter().filter(|(t, _)| t.kind == Kind::Kapok).count();
            let kind = if jungle && zone.contains(&Kind::Kapok) && kapoks < (trees.len() / 3).max(2) { Kind::Kapok } else { kind };
            // (An oak or a beech too small for its kind is, three times in
            // five, an older one at the least it may be (and no younger than
            // mature), and a birch the other two. Always a birch, as it was,
            // a temperate landscape of 180 by 120, whose trees are 0.17 to
            // 0.56 of 147 cells, was birches with a cherry or two: 14 of the
            // 15 trees of seed 1, which is what the user saw as "all the
            // trees look very similar". An oak grove is old trees.)
            let least = match kind { Kind::Oak => 60.0, Kind::Beech => 85.0, _ => 0.0 };
            let (kind, size, age) = if size < least && zone == flora.low {
                if numbers.next() < 0.6 { (kind, least * numbers.between(1.0, 1.15), if age == Age::Veteran { age } else { Age::Mature }) } else { (Kind::Birch, size, age) }
            } else {
                (kind, size, age)
            };
            let (tall, wide) = usual(kind);
            // (a willow is as wide as it is tall and a cherry nearly: they are kept lower, to be no wider than a pine twice their height; the plants of a dry country are lower than a temperate wood's)
            // (a kapok, the jungle's canopy, is the tallest tree of any landscape, standing over its palms; see `JUNGLE`)
            // (the heights a kind is held to, its `limits`: a Joshua tree 30 at the least, and a kapok 100)
            let squat = match kind {
                Kind::Willow | Kind::Cherry => 0.75,
                Kind::Yucca => 0.5,
                Kind::Saguaro | Kind::Candelabra => 0.9,
                Kind::Kapok => 1.7,
                _ => 1.0,
            };
            let (least, most) = limits(kind).height;
            let height = (size * squat).clamp(if kind == Kind::Yucca { 30.0 } else { least }, most).round();
            // (its own width for its height, about its kind's proportions; a kapok's crown a little narrower than on its own, three tenths of its height: as wide, two filled a lawn 180 by 120 and kept the palms out)
            let spread = (wide * height / tall * aspect * if kind == Kind::Kapok { 0.75 } else { 1.0 }).round().max(4.0);
            // (nor may a tree's crown reach over a fall)
            // (A jungle's crowns close over it, each reaching into the next: a little over half the two spreads apart.)
            let apart = if jungle { 0.55 } else { 0.8 };
            if trees.iter().any(|(other, q)| p.distance(*q) < apart * (spread + other.spread)) || falls.iter().any(|fall| fall.distance(p) < spread + 6.0) {
                continue;
            }
            let Some(place) = at(p) else { continue };
            // (in the shade of the trees round it: how many stand within a little over the two crowns)
            let crowded = trees.iter().filter(|(other, q)| p.distance(*q) < 1.3 * (spread + other.spread)).count();
            let slope = ground.slope(p.x.floor() as i32, p.y.floor() as i32).map_or(0.0, |s| s.length());
            let mut plant = own(&mut numbers, kind, [p.x.floor() as i32, p.y.floor() as i32], place.top, height, spread);
            grown_up(&mut numbers, &mut plant, age, crowded, slope, wet, climate);
            trees.push((plant, p));
            generations.push(generation);
            ages.push(age);
        }
    }
    // Ivy, or vines, on a share of the trees that carry them and are big
    // enough (see `ivy_share` and `tree::climber_fits`), on a tree nothing
    // else grows on, a liana, an orchid or a bracket, which it would grow
    // through: so they are drawn first, and the lianas, orchids and
    // brackets below keep off a tree that has them. From numbers of their
    // own, so the rest of the landscape is the same whichever trees have
    // them.
    let mut climbing = Numbers::new(seed, 0x1717_C11B);
    for ((tree, _), age) in trees.iter_mut().zip(&ages) {
        tree.ivy = climbing.next() < ivy_share(tree.kind, *age) && crate::tree::climber_fits(&host(tree), tree.height).is_ok();
    }
    // (the bushes and flowers go by the trees found, kept or not: their room is the lawn's)
    let count = trees_cut.map_or(trees.len(), |(_, found)| found);
    // whether a plant reaching `spread` may stand at `p` among those set so far: outside three quarters of a large tree's crown, and clear of every other plant, touching it at most
    // (In a jungle, under a tree's crown or a banana's leaves if it is low enough to (see `canopy`), clear of the foot; and the tips of its leaves among those of the plants beside it. A jungle's floor is covered.)
    let clear = |p: DVec2, spread: f64, height: f64, set: &[(Planted, DVec2)]| {
        set.iter().all(|(other, q)| {
            let far = p.distance(*q);
            match canopy(other).filter(|_| jungle) {
                Some((foot, under)) => far >= foot + spread && (far >= 0.9 * other.spread + spread * 0.5 || height <= under),
                // (the tips of their leaves among one another's, as a jungle's are)
                None if jungle => far >= 0.85 * (other.spread + spread),
                None => far >= if other.spread > 16.0 { 0.75 * other.spread + spread } else { other.spread + spread + 1.0 },
            }
        })
    };
    // a place at the edge of a clearing: just outside a tree's crown, or anywhere if there are no trees, or the water's edge if asked
    // (bushes in a ring just outside the crowns and flowers a little further out, so that the two keep to their own drifts)
    // (in a jungle, anywhere: under the trees from their feet out, and between them)
    let clearing = |numbers: &mut Numbers, trees: &[(Planted, DVec2)], spread: f64, out: (f64, f64)| {
        if jungle {
            if !trees.is_empty() && numbers.next() < 0.6 {
                let (tree, q) = trees[(numbers.next() * trees.len() as f64) as usize % trees.len()];
                let foot = canopy(&tree).map_or(2.0, |c| c.0);
                return q + DVec2::from_angle(numbers.between(0.0, TAU)) * (foot + spread + numbers.between(0.0, 1.1) * tree.spread);
            }
            return DVec2::new(numbers.between(lo[0] as f64, hi[0] as f64), numbers.between(lo[1] as f64, hi[1] as f64));
        }
        if !trees.is_empty() && numbers.next() < 0.8 {
            let (tree, q) = trees[(numbers.next() * trees.len() as f64) as usize % trees.len()];
            q + DVec2::from_angle(numbers.between(0.0, TAU)) * (tree.spread * numbers.between(out.0, out.1) + spread)
        } else {
            DVec2::new(numbers.between(lo[0] as f64, hi[0] as f64), numbers.between(lo[1] as f64, hi[1] as f64))
        }
    };
    // the kind of the plant of a group nearest a place, if one is within 14 cells of it: a drift begun there carries it on
    let near = |group: &[Planted], p: DVec2| group.iter().map(|q| (DVec2::new(q.cell[0] as f64 + 0.5, q.cell[1] as f64 + 0.5).distance(p), q.kind)).filter(|(far, _)| *far < 14.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, kind)| kind);
    let companion = |kind: Kind| flora.together.iter().find_map(|(a, b)| if *a == kind { Some(*b) } else if *b == kind { Some(*a) } else { None });
    let mut set: Vec<(Planted, DVec2)> = trees.clone();
    // A group of plants of one kind and its companion about a middle, in
    // clumps or rows: each of `members` set where it fits, the first of
    // them where the middle is; returns how many were set.
    let gather = |numbers: &mut Numbers, set: &mut Vec<(Planted, DVec2)>, group: &mut Vec<Planted>, kinds: (Kind, Option<Kind>), middle: DVec2, members: usize, row: bool, size: &dyn Fn(&mut Numbers, Kind) -> (f64, f64), most: usize, share: &[Kind]| {
        let way = DVec2::from_angle(numbers.between(0.0, TAU));
        let (mut along, before) = (0.0, group.len());
        for m in 0..members {
            if group.len() >= most {
                break;
            }
            // (one in four of a drift the companion's kind, if it has one)
            let kind = match kinds.1 { Some(other) if m > 0 && numbers.next() < 0.25 => other, _ => kinds.0 };
            // (a jungle's kind held to its share of the group: see `over_share`)
            if !share.is_empty() && over_share(group, kind, share, most) {
                continue;
            }
            let (height, spread) = size(numbers, kind);
            // (a row's next a bush's width on; a clump's or a drift's the nearest free place of a few thrown about the middle, so that it closes up)
            let p = if m == 0 {
                Some(middle).filter(|p| stands(*p) && clear(*p, spread, height, set))
            } else if row {
                along += 2.0 * spread + numbers.between(0.5, 2.0);
                Some(middle + way * along + way.perp() * numbers.between(-0.6, 0.6)).filter(|p| stands(*p) && clear(*p, spread, height, set))
            } else {
                (0..10).map(|_| middle + DVec2::from_angle(numbers.between(0.0, TAU)) * numbers.between(1.0, 1.5) * (2.0 * spread + 1.0) * (1.0 + 0.3 * m as f64).sqrt()).filter(|p| stands(*p) && clear(*p, spread, height, set)).min_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle)))
            };
            let Some(p) = p else { continue };
            let Some(place) = at(p) else { continue };
            let plant = own(numbers, kind, [p.x.floor() as i32, p.y.floor() as i32], place.top, height, spread);
            set.push((plant, p));
            group.push(plant);
        }
        // (a drift or a clump of one is no drift: taken up again, so that the next goes where there is room for one)
        if members > 1 && group.len() == before + 1 {
            group.pop();
            set.pop();
        }
    };
    // (In scale with the trees: a bush a third to a half as tall as the trees are in the middle of their range, and a flower a quarter to a third. At their usual sizes a tulip is 64 tall, as tall as the trees of a lawn 180 by 120, and the first landscape had tulips standing among the oaks like street lamps.)
    // (Each its own width for its height, about its kind's proportions, as a tree is.)
    let small = |numbers: &mut Numbers, kind: Kind, bush: bool| {
        let (tall, wide) = usual(kind);
        let size = 0.4 * u * if bush { numbers.between(0.3, 0.5) } else { numbers.between(0.16, 0.26) };
        // (and no wider than 9 cells to a side for a bush or 6 for a flower: an agave or a prickly pear is wider than it is tall, and one as tall as a boxwood reached 20 cells, too wide for a clump to close up round it)
        let most = if bush { 9.0 } else { 6.0 };
        let height = size.min(tall * most / wide).clamp(9.0, tall).round();
        let aspect = numbers.between(0.82, 1.2);
        (height, (wide * height / tall * aspect).min(most.max(wide * height / tall)).round().max(2.0))
    };
    // (the jungle's own kinds at their real heights beside a player, whatever the patch: see `jungle_heights`)
    let real = |numbers: &mut Numbers, kind: Kind, bush: bool| match jungle_heights(kind) {
        Some((least, most)) => {
            let (tall, wide) = usual(kind);
            let height = numbers.between(least, most).round();
            (height, (wide * height / tall * numbers.between(0.82, 1.2)).round().max(3.0))
        }
        None => small(numbers, kind, bush),
    };
    // The understorey, a jungle's alone: bananas in stands of two to four,
    // tree ferns alone or in twos and threes, and bamboo a clump at a time,
    // under the trees' crowns (each low enough to stand under the crown
    // it is under, see `clear`) and between them. One for every 900 cells
    // at the most, by the Trees slider.
    let mut under: Vec<Planted> = Vec::new();
    if jungle && dt > 0.0 {
        let wanted = ((dt * patch.cells / 900.0).round() as usize).clamp(1, most_of[1]);
        for n in 0..wanted * 5 {
            if under.len() >= wanted {
                break;
            }
            let middle = clearing(&mut numbers, &trees, 4.0, (0.0, 0.0));
            let missing = flora.under.get(n).copied();
            let kind = missing.or_else(|| near(&under, middle)).unwrap_or_else(|| grove(middle, 45.0, flora.under, numbers.next()));
            let members = match kind {
                Kind::Bamboo => 1,
                Kind::Banana => 2 + (numbers.next() * 3.0) as usize,
                _ => 1 + (numbers.next() * 3.0) as usize,
            };
            let partner = companion(kind).filter(|other| flora.under.contains(other) && numbers.next() < 0.4);
            gather(&mut numbers, &mut set, &mut under, (kind, partner), middle, members, false, &|n, k| real(n, k, true), wanted, &[]);
        }
    }
    // The lianas, a jungle's: up the trunk of a kapok, from its foot to
    // just under its lowest limbs, on the trunk's low y side (see
    // `epiphyte`), one to a kapok, on six kapoks in ten at the most trees,
    // and none on a kapok under 70 tall, whose crown is too low to hang
    // from. A liana's foot is kept clear of the plants on the ground; its
    // stems hang over them.
    let mut lianas: Vec<Planted> = Vec::new();
    let mut climbed: Vec<usize> = Vec::new();
    if jungle && dt > 0.0 {
        for (n, (tree, _)) in trees.iter().enumerate() {
            // (none on a kapok with vines of its own: see `grown_up`)
            if tree.kind != Kind::Kapok || tree.height < 70.0 || tree.ivy || lianas.len() >= most_of[2] || numbers.next() >= 0.6 * dt {
                continue;
            }
            let Some(trunk) = crate::tree::trunk(&host(tree), tree.height, tree.spread) else { continue };
            let height = (trunk.top() - 1.0).floor();
            let Some(cell) = epiphyte(tree, &trunk, height * 0.5, 0.0, LIANA_WALL) else { continue };
            let spread = (tree.spread * numbers.between(0.35, 0.55)).round();
            let mut plant = own(&mut numbers, Kind::Liana, cell, tree.top, height, spread);
            plant.count = 4 + (numbers.next() * 6.0) as i32;
            let foot = DVec2::new(cell[0] as f64 + 0.5, cell[1] as f64 + 0.5);
            set.push((Planted { spread: 2.0, ..plant }, foot));
            lianas.push(plant);
            climbed.push(n);
        }
    }
    // the bushes, in clumps and rows
    let mut bushes: Vec<Planted> = Vec::new();
    // (a jungle's ground is covered: a bush for every 500 cells at the most, and a flower for every 650)
    let wanted = if jungle { ((db * patch.cells / 500.0).round() as usize).min(most_of[3]) } else { ((db * (2.5 * count as f64 + 2.0)).round() as usize).min(most_of[3]) };
    for n in 0..wanted * 3 {
        if bushes.len() >= wanted {
            break;
        }
        // (the kind by the place, as a grove's is: clumps near one another are mostly of one kind)
        let middle = clearing(&mut numbers, &trees, 4.0, (0.95, 1.3));
        // (the first tries begin a clump of each of the climate's kinds in turn, so that a climate's every bush is in its landscape where there is room)
        let missing = flora.bushes.get(n).copied();
        let kind = missing.or_else(|| near(&bushes, middle)).unwrap_or_else(|| grove(middle, 45.0, flora.bushes, numbers.next()));
        if jungle && over_share(&bushes, kind, flora.bushes, wanted) {
            continue;
        }
        // (the "hedges" the user asked for, boxwood and hydrangea, in short rows one time in two, but in a jungle; any bush in a clump)
        let row = !jungle && matches!(kind, Kind::Boxwood | Kind::Hydrangea) && numbers.next() < 0.5;
        let members = if row { 3 + (numbers.next() * 4.0) as usize } else { 2 + (numbers.next() * 4.0) as usize };
        let partner = companion(kind).filter(|other| flora.bushes.contains(other) && numbers.next() < 0.5);
        gather(&mut numbers, &mut set, &mut bushes, (kind, partner), middle, members, row, &|n, k| real(n, k, true), wanted, if jungle { flora.bushes } else { &[] });
    }
    // the flowers, in drifts, some by the water
    let mut flowers: Vec<Planted> = Vec::new();
    let wanted = if jungle { ((dfl * patch.cells / 650.0).round() as usize).min(most_of[4]) } else { ((dfl * (3.5 * count as f64 + 3.0)).round() as usize).min(most_of[4]) };
    for n in 0..wanted * 3 {
        if flowers.len() >= wanted {
            break;
        }
        let middle = clearing(&mut numbers, &trees, 3.0, (1.35, 1.9));
        let missing = flora.flowers.get(n).copied();
        let kind = missing.or_else(|| near(&flowers, middle)).unwrap_or_else(|| grove(middle, 45.0, flora.flowers, numbers.next()));
        if jungle && over_share(&flowers, kind, flora.flowers, wanted) {
            continue;
        }
        let members = 3 + (numbers.next() * 6.0) as usize;
        let partner = companion(kind).filter(|other| flora.flowers.contains(other) || flora.bushes.contains(other));
        gather(&mut numbers, &mut set, &mut flowers, (kind, partner), middle, members, false, &|n, k| real(n, k, !flora.flowers.contains(&k)), wanted, if jungle { flora.flowers } else { &[] });
    }
    // The orchids, a jungle's: clinging to the trunks of its kapoks and
    // palms on their low y side, from above a kapok's planks or a fifth of
    // a palm's height to most of the way up, a few cells clear of one
    // another; none on a kapok a liana climbs, whose side that is. Up to
    // two to a tree, by the Flowers slider.
    let mut orchids: Vec<Planted> = Vec::new();
    if jungle && dfl > 0.0 {
        for (n, (tree, _)) in trees.iter().enumerate() {
            if !matches!(tree.kind, Kind::Kapok | Kind::Palm | Kind::DatePalm) || climbed.contains(&n) || tree.ivy {
                continue;
            }
            let Some(trunk) = crate::tree::trunk(&host(tree), tree.height, tree.spread) else { continue };
            let (low, high) = if tree.kind == Kind::Kapok { (0.35 * trunk.top(), 0.85 * trunk.top()) } else { (0.2 * trunk.top(), 0.75 * trunk.top()) };
            let mut lifts: Vec<f64> = Vec::new();
            for _ in 0..(dfl * 2.0 + numbers.next()).floor() as usize {
                if orchids.len() >= most_of[5] {
                    break;
                }
                let (least, most) = jungle_heights(Kind::Orchid).unwrap_or((7.0, 11.0));
                let height = numbers.between(least, most).round();
                let lift = numbers.between(low, (high - height).max(low)).round();
                if lifts.iter().any(|other| (other - lift).abs() < height + 3.0) {
                    continue;
                }
                let (tall, wide) = usual(Kind::Orchid);
                let spread = (wide * height / tall).round().max(3.0);
                // (its face against the trunk where its roots are, three tenths of the way up it)
                let Some(cell) = epiphyte(tree, &trunk, lift + 0.3 * height, 0.0, spread) else { continue };
                let mut plant = own(&mut numbers, Kind::Orchid, cell, tree.top, height, spread);
                plant.lift = lift as i32;
                lifts.push(lift);
                orchids.push(plant);
            }
        }
    }
    // the fungi: troops in the shade of the trees they keep company with, and brackets on the trunks of large ones
    let mut fungi: Vec<Planted> = Vec::new();
    if dfu > 0.0 {
        for (tree, q) in &trees {
            let kinds = fungi_under(tree.kind);
            let troops = if kinds.is_empty() { 0 } else { (dfu * 2.0 + numbers.next()).floor() as usize };
            for _ in 0..troops {
                if fungi.len() >= most_of[6] {
                    break;
                }
                let kind = kinds[(numbers.next() * kinds.len() as f64) as usize % kinds.len()];
                let (tall, wide) = usual(kind);
                let height = (tall * numbers.between(0.85, 1.4)).round().max(crate::tree::Tree::least_height(kind));
                let spread = (wide * numbers.between(1.6, 3.0)).round();
                let p = *q + DVec2::from_angle(numbers.between(0.0, TAU)) * tree.spread * numbers.between(0.33, 0.75);
                let trunk = trunk_of(tree.kind).unwrap_or(0.03) * tree.height * tree.girth as f64 / 100.0 + 2.0;
                if p.distance(*q) < trunk + spread || !stands(p) || !set.iter().filter(|(other, _)| other.height < 30.0).all(|(other, o)| p.distance(*o) >= other.spread + spread + 1.0) {
                    continue;
                }
                let Some(place) = at(p) else { continue };
                // (a troop: Count is how many caps, a few to a dozen)
                let mut plant = own(&mut numbers, kind, [p.x.floor() as i32, p.y.floor() as i32], place.top, height, spread);
                plant.count = 3 + (numbers.next() * 8.0) as i32;
                set.push((plant, p));
                fungi.push(plant);
            }
            // A bracket up the trunk of a large tree: set against the
            // trunk's -y side, which is the side of its box a bracket
            // grows from (see `tree::fungus::bracket`), a cell off the
            // wood, four to twelve cells up.
            // (none on a tree with ivy, which would grow through it)
            if let (Some(girth), true) = (trunk_of(tree.kind), tree.height >= 60.0 && !tree.ivy && fungi.len() < most_of[6] && numbers.next() < dfu) {
                let (tall, wide) = usual(Kind::Bracket);
                let (height, spread) = ((tall * numbers.between(0.8, 1.3)).round(), (wide * numbers.between(0.9, 1.4)).round());
                let p = *q - DVec2::Y * (girth * tree.height * tree.girth as f64 / 100.0 + 1.0 + spread);
                let mut plant = own(&mut numbers, Kind::Bracket, [p.x.floor() as i32, p.y.floor() as i32], tree.top, height, spread);
                plant.lift = 4 + (numbers.next() * 9.0) as i32;
                set.push((plant, p));
                fungi.push(plant);
            }
        }
    }
    // (in the order of `GROUPS`: a jungle's lianas and orchids after the trees they grow on)
    let trees = trees.into_iter().map(|(plant, _)| plant).collect();
    Some(Found { groups: [trees, under, lianas, bushes, flowers, orchids, fungi], bricks })
}

/// Whether a jungle's group has its share of a kind already: half as
/// much again as the kind's share of the list, which names a jungle's own
/// kinds twice, of what is wanted of the group. The small kinds a jungle
/// keeps from before it (the aloe, the hydrangea and the petunia) fit
/// where the jungle's own do not, and a drift carries on the kind beside
/// it, so that without this half a jungle's ground was aloes and
/// hydrangeas on some seeds.
fn over_share(group: &[Planted], kind: Kind, list: &[Kind], wanted: usize) -> bool {
    let named = list.iter().filter(|k| **k == kind).count();
    group.iter().filter(|p| p.kind == kind).count() as f64 >= (1.5 * wanted as f64 * named as f64 / list.len().max(1) as f64).ceil().max(2.0)
}

/// The settings a landscape's tree is grown with, as the editor grows it
/// (`State::plant_form` in the editor): its own seed, fullness, count and
/// bend, and its kind's for the rest. To read its trunk by.
fn host(tree: &Planted) -> crate::tree::Tree {
    crate::tree::Tree { seed: tree.seed, fullness: tree.fullness, count: tree.count, bend: tree.bend, trunk: tree.trunk, girth: tree.girth, extras: tree.extras, ivy: false, ..crate::tree::Tree::of(tree.kind) }
}

/// The cell for a plant that grows against a face `face` cells behind its
/// point on its high y side (an orchid's spread, a liana's
/// [`LIANA_WALL`]), set against the low y side of the trunk of `tree` at
/// `z` over its foot and `aside` along x from its middle: so that the face
/// is the trunk's, or up to a cell into it: a gap of a cell would be a
/// plant floating beside it, and a cell into the bark is hidden in it.
/// `None` where the trunk is not.
///
/// A plant stands in the middle of its cell (the editor's `usual_points`),
/// and so does the tree: its middle is half a cell into its cell, and the
/// trunk's face `deep` from that. The face a plant grows against is cut
/// at the whole cell its point and `face` reach (`tree::Model`'s cut),
/// which for a whole `face` is that many cells from its own.
fn epiphyte(tree: &Planted, trunk: &crate::tree::Trunk, z: f64, aside: f64, face: f64) -> Option<[i32; 2]> {
    let (middle, deep) = trunk.face(z, aside)?;
    let x = tree.cell[0] as f64 + 0.5 + middle.x + aside;
    let y = tree.cell[1] as f64 + 0.5 + middle.y - deep;
    Some([(x - 0.5).round() as i32, y.ceil() as i32 - face.round() as i32])
}
