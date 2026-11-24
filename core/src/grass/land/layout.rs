//! Randomize's composition of a landscape's ground: where the waterfall,
//! its pools, the river, the hills, the ponds and the mounds go, as touches
//! of the brush (moved out of `land.rs` by concern, 2026-11-22).

use super::*;
use crate::grass::{noise, profile};
use std::f64::consts::FRAC_PI_2;

/// The Grass coverage Randomize sets for landscape `seed`: about the
/// lawn's [`crate::grass::Grass::cover`], up to ten either way, less near the
/// ends, so that 0 is bare plates and 100 grass everywhere as asked.
pub fn cover(grass: &crate::grass::Grass, seed: u64) -> i32 {
    let asked = grass.cover.clamp(0, 100) as f64;
    let spread = 10.0 * (asked.min(100.0 - asked) / 30.0).min(1.0);
    (asked + spread * Numbers::new(seed, 0xC0E5).between(-1.0, 1.0)).round().clamp(0.0, 100.0) as i32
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
    // (the lawn's foot, which the build reads a pond's noise from: see `crate::spec::pond_outline`)
    let base = flat.points[0];
    if patch.cells < 1.0 {
        return Ok(none);
    }
    let water = flat.grass.water.max(1) as f64;
    // (how many cells across the bank at the edge takes for each cell of height, if the ground slopes down there: see `laid_out`)
    // (none on a floating island, whatever Sloped edge says: its edge is a lip of rock, and laid out for a bank that is not there, its river stopped short of the edge, and stood there and did not fall; the user, 2026-11-22: "the river just seems to stop at the edge and doesn't run off as a waterfall")
    let bank = if flat.grass.edge && !flat.grass.island { 100.0 / flat.grass.slope.clamp(crate::grass::LEAST_SLOPE, crate::grass::MOST_SLOPE) as f64 } else { 0.0 };
    // (how much wider the river and larger the ponds are than they were before there were settings for them)
    // (Pond size is of a pond's area, so its reach goes by the square root: at 250% a pond reached two and a half times as far, and the fall's lower pond took the low side of a lawn 180 by 120 with no room left for the river or another pond)
    // (as many times wider again as the landscape is larger across than the lawn a landscape starts at, see `grown_by`; and each press about the sliders, by two thirds to half again, so that one press's river and ponds are seen to differ from another's: the user, 2026-11-22, "Randomize draws widths from a perceptible spread". Not the depths, which are the sliders' own.)
    let (river, pond) = drawn(&flat.grass, seed, patch.cells);
    let sizes = Sizes { river, pond };
    let mut best: Option<(Landscape, bool)> = None;
    let sheer = flat.grass.island || !flat.grass.edge;
    // The terrain first, under everything (see `crate::grass::terrain`), and
    // how high it stands at each cell with nothing on it: the lie of the
    // land the fall, the river and the ponds are fitted to.
    let terrain = terrain_touch(&flat, seed, floor);
    let lie = Lie::of(terrain.and_then(|t| crate::spec::lawn_ground(&Spec { pulls: vec![t], ..flat.clone() })).as_ref(), &patch);
    for tries in 0..TRIES {
        let (touches, rivers, ponds) = laid_out(&patch, &lie, water, bank, sizes, seed, tries, facing);
        // (as a form keeps a touch: where, on the lawn's own level, and its range, what it does and its amount, in whole and half cells)
        let half = |v: f64| (v * 2.0).round() / 2.0;
        let kept = |touch: &Touch, kind: f64| (DVec3::new(touch.at.x.floor() + 0.5, touch.at.y.floor() + 0.5, floor), DVec3::new(half(touch.range).max(crate::tree::LEAST_RANGE), kind, half(touch.amount)));
        // (and a pond's touch followed by the points of its outline, as the noise gives it (`profile::pond_radii`), each where its shore is, on the cell: see `crate::spec::POND_POINT`)
        let shaped = touches.iter().flat_map(|touch| {
            let pull = kept(touch, if touch.sharp { SHARP } else { 0.0 } + if touch.flatten { FLATTENS } else { 0.0 } + if touch.warped { crate::spec::WARPED } else { 0.0 });
            let radii = if touch.warped { profile::pond_radii((pull.0 - base).truncate(), pull.1.x).to_vec() } else { Vec::new() };
            std::iter::once(pull).chain(radii.into_iter().enumerate().map(move |(k, r)| (((pull.0.truncate() + DVec2::from(noise::WAYS[k]) * r as f64).floor() + DVec2::splat(0.5)).extend(floor), DVec3::new(0.0, crate::spec::POND_POINT, 0.0))))
        });
        // (and each river as its control points, the first of each marked so: see `crate::spec::RIVER`)
        let rivers = rivers.iter().flat_map(|run| run.iter().enumerate().map(|(i, touch)| kept(touch, crate::spec::RIVER + (i == 0) as u8 as f64)).collect::<Vec<_>>());
        let pulls: Vec<(DVec3, DVec3)> = terrain.into_iter().chain(shaped).chain(rivers).collect();
        let laid = crate::spec::lawn_ground(&Spec { pulls: pulls.clone(), ..flat.clone() });
        let fall = laid.as_ref().and_then(fall_of);
        // (And off a sheer edge, an island's or a wall's, the river's water falling over it, outside the flat lawn: on a rough lawn the
        // terraces and lumps (`roughened`) may lift a river that is its sill alone over the lawn's water, the pool is held in, and nothing
        // falls; 216 by 144, seed 2, as rough as a new lawn, an island with no waterfall, the user, 2026-11-23: "they don't seem to appear
        // with randomization". Another try moves the pool and its river. Not on a sloped edge, whose fall runs down the bank inside it.)
        let off_edge = !sheer || laid.as_ref().is_some_and(|g| falls_off(g, &ground));
        let made = Landscape { pulls, ponds, fall: fall.filter(|tall| *tall >= TALL), tries };
        if made.fall.is_some() && off_edge {
            return Ok(made);
        }
        // (kept if it is the tallest so far, to have something to give a patch no fall fits on; first one whose river falls off the edge)
        if best.as_ref().is_none_or(|(was, was_off)| (off_edge, fall.unwrap_or(0)) > (*was_off, was.fall.unwrap_or(0))) {
            best = Some((Landscape { fall: None, ..made }, off_edge));
        }
    }
    Ok(best.map_or(none, |(made, _)| made))
}

/// Whether water falls in `laid` where `flat`, the same lawn with no
/// touches, has no ground: off a sheer edge (see `water::spill`).
fn falls_off(laid: &Ground, flat: &Ground) -> bool {
    let (lo, hi) = laid.cells();
    (lo[1]..hi[1]).any(|y| (lo[0]..hi[0]).any(|x| laid.at(x, y).is_some_and(|p| p.falls_from.is_some()) && flat.at(x, y).is_none_or(|p| !p.covered)))
}

/// How much wider than its base Randomize lays the river out, and how much
/// further its ponds reach, for `seed` on a landscape of `cells` cells (see
/// [`Sizes`]): River width and the square root of Pond size as fractions,
/// the river as many times again as the landscape is larger across than
/// the lawn a landscape starts at (`crate::grass::grown_by`) and the ponds
/// by the square root of that, and each press about
/// them by two thirds to half again, both by the same, so that one press's river and ponds
/// are seen to differ from another's (the user, 2026-11-22: "Randomize
/// draws widths from a perceptible spread"; not the depths, which are the
/// sliders' own). Drawn from the seed alone, so that the ground can tell a
/// river from a pond by the width the river was laid at
/// (`crate::grass::water::narrow_water`).
pub fn drawn(grass: &crate::grass::Grass, seed: u64, cells: f64) -> (f64, f64) {
    let grown = crate::grass::grown_by(cells);
    // (one draw for both: a river drawn wider than its ponds were drawn small was as wide as they, and its water was taken for a pond's, see `narrow_water`)
    let spread = Numbers::new(seed, 0x51DE5).between(0.67, 1.5);
    // (The ponds by the square root of how much larger across: as many times larger, the fall's pool on a landscape 1000 by 800 was
    // some 300 across and its meres 260, and with the level ground round them, water and its flats were most of the landscape and the
    // hills a rim round them (terrain88's sketches, seed 2; review, 2026-11-24: "cap or scale down pond sizes on large landscapes so water
    // is a feature, not most of the map"). Still larger on a larger landscape, as the user asked (2026-11-22), and as they were up to the
    // lawn a landscape starts at.)
    (grass.clamped().river as f64 / 100.0 * grown * spread, (grass.pond as f64 / 100.0).sqrt() * grown.sqrt() * spread)
}


/// How much wider a landscape's river is and how much larger its ponds
/// are than they were before the user asked for them wider and larger
/// (2026-11-19), 1 for as they were: [`crate::grass::Grass::river`] as a fraction,
/// which is how much wider; and the square root of [`crate::grass::Grass::pond`]
/// as one, which is how much further a pond reaches for that much more
/// water.
#[derive(Clone, Copy)]
struct Sizes {
    river: f64,
    pond: f64,
}

/// The terrain's touch for a landscape on the lawn `flat` from `seed` (see
/// [`crate::spec::TERRAIN`]): at the middle of its dots' box, on the lawn's
/// level `floor`, as broad as the box (the square root of its area) and as
/// high as Terrain height says for that breadth
/// ([`crate::grass::usual_height`]). `None` at a Terrain height too low for
/// the terrain to stand a cell high anywhere.
fn terrain_touch(flat: &Spec, seed: u64, floor: f64) -> Option<(DVec3, DVec3)> {
    let (lo, hi) = flat.points.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    let span = (hi - lo).max(DVec3::ONE);
    let breadth = (span.x * span.y).sqrt();
    let height = crate::grass::usual_height(breadth) * flat.grass.relief.max(0) as f64 / 100.0;
    let (middle, half) = ((lo + hi) / 2.0, |v: f64| (v * 2.0).round() / 2.0);
    (height >= 1.0).then(|| (DVec3::new(half(middle.x), half(middle.y), floor), DVec3::new(half(breadth), crate::spec::TERRAIN + (seed % crate::spec::TERRAIN_SEEDS as u64) as f64, half(height))))
}

/// The lie of the land a landscape is composed on: how high its terrain
/// stands at each cell of the patch with nothing on it, and its highest.
/// All 0 on level ground (Terrain height 0).
struct Lie {
    high: Vec<f64>,
    top: f64,
}

impl Lie {
    fn of(bare: Option<&Ground>, patch: &Patch) -> Lie {
        let high: Vec<f64> = (0..patch.n[0] * patch.n[1])
            .map(|c| if patch.covered[c] { bare.and_then(|g| g.at(patch.lo[0] + (c % patch.n[0]) as i32, patch.lo[1] + (c / patch.n[0]) as i32)).map_or(0.0, |p| p.height.max(0.0)) } else { 0.0 })
            .collect();
        let top = high.iter().copied().fold(0.0, f64::max);
        Lie { high, top }
    }

    /// The height at `p`: 0 off the patch.
    fn at(&self, patch: &Patch, p: DVec2) -> f64 {
        let (i, j) = (p.x.floor() as i64 - patch.lo[0] as i64, p.y.floor() as i64 - patch.lo[1] as i64);
        if i < 0 || j < 0 || i as usize >= patch.n[0] || j as usize >= patch.n[1] { 0.0 } else { self.high[j as usize * patch.n[0] + i as usize] }
    }

    /// About the highest within `r` of `p`: at its middle and at sixteen
    /// places round it, at `r` and half of it.
    fn most(&self, patch: &Patch, p: DVec2, r: f64) -> f64 {
        (0..16).flat_map(|k| [r, 0.5 * r].map(|f| p + DVec2::from_angle(TAU * k as f64 / 16.0) * f)).chain(std::iter::once(p)).map(|q| self.at(patch, q)).fold(0.0, f64::max)
    }
}

/// The way a river runs from `from` until it is off the patch, as a line
/// of places: the cheapest way over the terrain's lie (Dijkstra's, on a
/// grid `step` apart), where a step costs its length and that again for
/// each twelfth of the terrain's height the ground there stands, so that
/// the river keeps to the lowlands and the valleys between the hills and
/// goes over a saddle only where there is no way round; and none through
/// `avoid`'s round places (the fall's table and pool). A little noise in the
/// cost, a sixth of a step's length either way on squares about a twelfth
/// of the landscape across, so that on level ground it winds and does not
/// run along the grid. A line of the grid's places, which [`river_line`]
/// lays a spline along. Its last place is off the patch. Where no way
/// leaves the patch, straight on along `away`.
fn course(patch: &Patch, lie: &Lie, from: DVec2, away: DVec2, avoid: &[(DVec2, f64)], seed: u64) -> Vec<DVec2> {
    use std::{cmp::Reverse, collections::BinaryHeap};
    let u = patch.cells.sqrt();
    let step = (u / 150.0).max(2.0);
    let lo = DVec2::new(patch.lo[0] as f64, patch.lo[1] as f64) - DVec2::splat(2.0 * step);
    let n = [((patch.n[0] as f64 + 4.0 * step) / step).ceil() as usize + 1, ((patch.n[1] as f64 + 4.0 * step) / step).ceil() as usize + 1];
    let at = |c: usize| lo + DVec2::new((c % n[0]) as f64, (c / n[0]) as f64) * step;
    let top = lie.top.max(1.0);
    let side = (u / 12.0).max(16.0);
    let wind = seed as u32 ^ 0xC0_5E;
    let blocked = |p: DVec2| avoid.iter().any(|(at, r)| p.distance(*at) < *r);
    let key = |cost: f64| (cost * 256.0).round() as i64;
    let start = {
        let g = (from - lo) / step;
        (g.y.round().clamp(0.0, n[1] as f64 - 1.0) as usize) * n[0] + g.x.round().clamp(0.0, n[0] as f64 - 1.0) as usize
    };
    let (mut cost, mut back) = (vec![f64::MAX; n[0] * n[1]], vec![u32::MAX; n[0] * n[1]]);
    cost[start] = 0.0;
    let mut heap = BinaryHeap::from([Reverse((0i64, start))]);
    let mut end = None;
    while let Some(Reverse((k, c))) = heap.pop() {
        if k > key(cost[c]) {
            continue;
        }
        // (Off the patch the way it is to go, within sixty degrees of `away`: the river runs away from the fall, across the landscape towards the
        // view the fall faces, and not out over the nearest edge to one side, which on a landscape 1000 by 800 was a straight run of 200 cells
        // with no room for a meander, land105's pictures. Off it any other way, a dead end: the low ground round the outline is no way round.)
        if !patch.covers(at(c)) {
            if (at(c) - from).normalize_or_zero().dot(away) >= 0.5 {
                end = Some(c);
                break;
            }
            continue;
        }
        let (i, j) = ((c % n[0]) as i64, (c / n[0]) as i64);
        for (di, dj) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let (a, b) = (i + di, j + dj);
            if a < 0 || b < 0 || a >= n[0] as i64 || b >= n[1] as i64 {
                continue;
            }
            let m = b as usize * n[0] + a as usize;
            let p = at(m);
            if blocked(p) {
                continue;
            }
            let long = if di != 0 && dj != 0 { step * std::f64::consts::SQRT_2 } else { step };
            let to = cost[c] + long * (1.0 + 12.0 * lie.at(patch, p) / top + (crate::grass::noise::value(p, side, 91, wind) - 0.5) / 3.0);
            if key(to) < key(cost[m]) {
                cost[m] = to;
                back[m] = c as u32;
                heap.push(Reverse((key(to), m)));
            }
        }
    }
    let Some(mut c) = end else { return vec![from, from + away * 2.0 * u] };
    let mut way = vec![at(c)];
    while back[c] != u32::MAX {
        c = back[c] as usize;
        way.push(at(c));
    }
    way.reverse();
    way[0] = from;
    way
}

/// The place `s` along the line `way` and the way it heads there: past its
/// end, straight on as it last headed.
fn along(way: &[DVec2], s: f64) -> (DVec2, DVec2) {
    let mut gone = 0.0;
    for w in way.windows(2) {
        let long = w[0].distance(w[1]);
        if gone + long >= s && long > 0.0 {
            let heading = (w[1] - w[0]) / long;
            return (w[0] + heading * (s - gone), heading);
        }
        gone += long;
    }
    let (last, before) = (way[way.len() - 1], way[way.len().saturating_sub(2)]);
    let heading = (last - before).normalize_or(DVec2::X);
    (last + heading * (s - gone).max(0.0), heading)
}

/// The reach of the flattening that brings the terrain round a pond `reach`
/// across down to the lawn's level, where the terrain stands up to `rise`
/// over it: a flattening is level to half its reach and eases back over the
/// other half (`crate::tree::lay::ground_on`), so level a little past the
/// pond's water, which is within about three fifths of its reach, and
/// easing back over at least 1.6 times as far as the terrain rises, so no
/// steeper than about one in one at the easing's steepest (a cosine's,
/// `pi / 2` times its mean slope). The larger
/// of the two and not their sum: with both, the level ground round a pond
/// stood as far out past it as the hills were high, a plain round every
/// pond, and on a landscape 1000 by 800 the ponds' plains were most of it
/// (terrain88's sketches).
fn level_round(reach: f64, rise: f64) -> f64 {
    2.0 * (0.65 * reach + 3.0).max(1.6 * rise)
}

/// How long the line `way` is.
fn length(way: &[DVec2]) -> f64 {
    way.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// A pond's hollow at `at`, about `size` across to each side, dug `amount`
/// at its middle: a touch whose outline is a closed spline through points
/// round its middle pushed in by noise, with bays and spits
/// (`profile::pond_distance`), the user's want (2026-11-24: "the river and
/// pond shapes are still unnatural circles"). Its range further than a
/// round hollow's of `size` by as much as the noise takes in on the whole,
/// so that its shore is about as far out as the round one's: the same
/// water for the same Pond size.
fn pond_hollow(at: DVec2, size: f64, amount: f64) -> Touch {
    Touch { at, range: size / (profile::FULL * (1.0 - 0.5 * profile::WARP)), amount, sharp: false, flatten: false, warped: true }
}

/// The control points a river is kept as (`crate::spec::RIVER`), from the
/// touches that lay its bed: every `every`th, as far apart as the points of
/// its line are (see [`river_line`]), the first and the last, and both
/// sides of where its bed steps up to the sill at its end, so that the step
/// is where it was. The build lays the bed again along the spline through
/// them (`crate::grass::river::bed`), the reach and the bed's height going
/// evenly between, so that moving a point bends the river. Each kept point
/// is on the line the touches were laid along, and as close together as
/// that line's own points, so the spline through them is that line.
fn river_points(run: &[Touch], every: usize) -> Vec<Touch> {
    let last = run.len().saturating_sub(1);
    let steps = |i: usize| (i > 0 && run[i - 1].amount != run[i].amount) || (i < last && run[i + 1].amount != run[i].amount);
    run.iter().enumerate().filter(|(i, _)| *i % every.max(1) == 0 || *i == last || steps(*i)).map(|(_, touch)| *touch).collect()
}

/// How long one whole meander of a river `reach` to each side and `long`
/// long is, from a bend one way to the next bend the same way: twelve
/// river widths (24 reaches), as alluvial rivers' are, ten to fourteen
/// widths (Leopold and Wolman, 1960, "River meanders",
/// <https://doi.org/10.1130/0016-7606(1960)71[769:RM]2.0.CO;2>), but no
/// longer than a third of the river, so that three bends or more fit on the
/// landscape; and no shorter than two and a half widths, under which a bend
/// of a river so wide could swing too little to be seen (see
/// [`river_line`]).
///
/// It was nine reaches a bend whatever the river: a river 40 to each side
/// on a landscape 1000 by 800, three or four bends' length, made one long
/// sweep (land105). And it was five reaches at the least, which on that
/// landscape's runs of 400 to 500 cells was two or three bends (land107);
/// the least is now the shortest meander whose bends can swing their full
/// way and stay no tighter than [`tightest`] allows (see [`river_line`]):
/// about four reaches.
fn meander_wave(reach: f64, long: f64) -> f64 {
    (24.0 * reach).min(long / 3.0).max(TAU * tightest(reach) * xj0(SWING) / UNEVEN.0)
}

/// How tight a river's bend may be: the radius of its middle line at the
/// bend, in shares of the river's reach. Tighter, the bank on the inside of
/// the bend folds over itself and the bend is a blob of water, not a bend
/// (land107). The bed is laid by touches level to four fifths of their
/// reach, so at this its inner bank is still a curve.
const TIGHTEST: f64 = 0.6;

/// How tight a river `reach` to each side may bend, in cells: [`TIGHTEST`]
/// of its reach, and two studs at the least, since the ground is plates a
/// stud across (`crate::grass::plated`) and a narrow river bending tighter
/// than that was cut by a block of dry ground across its bend, two waters
/// with a strip of land between, 216 by 144, seed 3.
fn tightest(reach: f64) -> f64 {
    (TIGHTEST * reach).max(2.0 * crate::studded::STUD as f64)
}

/// How far a river's bend turns it off its valley at the most, in radians
/// (about 72 degrees): the sine-generated curve of [`river_line`] at this
/// swings about 0.17 of its length to each side, and never turns back on
/// itself, which a curve laid along its route as offsets cannot do.
const SWING: f64 = 1.25;

/// How much shorter and longer than the meander's own each bend may be,
/// by the meander's noise: so the bends come unevenly.
const UNEVEN: (f64, f64) = (0.8, 1.2);

/// `x J0(x)`, of the Bessel function of the first kind (its power series,
/// <https://dlmf.nist.gov/10.2.E2>, which for x under 2 is within 1e-9 at
/// twelve terms): a sine-generated curve whose heading swings `x` radians
/// is `J0(x)` of its length down its valley (Langbein and Leopold, 1966,
/// "River meanders: theory of minimum variance",
/// <https://doi.org/10.3133/pp422H>).
fn xj0(x: f64) -> f64 {
    let (mut term, mut sum) = (1.0, 1.0);
    for k in 1..12 {
        term *= -(x * x / 4.0) / (k * k) as f64;
        sum += term;
    }
    x * sum
}

/// The line a river `reach` to each side is laid along, from its `route`
/// over the terrain (see [`course`]), and how far apart its control points
/// are: the route taken at a point every eighth of a meander (see
/// [`meander_wave`]) and three reaches at the most, each point pushed
/// across the way the route heads by a meander, and the Spline form's own
/// curve through them (`curves::catmull_rom`, centripetal Catmull-Rom). So
/// the river turns where the terrain's valleys turn, which the route
/// follows, and winds on the valley floor between, a smooth curve with no
/// corner (the user, 2026-11-24: rivers in "unnatural ... straight lines";
/// "Why not just use the same algorithm as the spline for a river?").
///
/// The meander is a sine-generated curve, a river's own (Langbein and
/// Leopold, 1966, see [`xj0`]): its heading off the valley goes as a sine of
/// how far along it is, so that it crosses its valley at a steep angle and
/// rounds each bend over most of its length, where a sine's offset crosses
/// at a shallow angle and turns hard at its crests alone. For bends no
/// tighter than [`TIGHTEST`] allows, it swings about half as far again as a
/// sine, so there is room for more and fuller bends: at 1000 by 800, seed
/// 1, the river was 1.08 to 1.14 times as long as the straight way and had
/// one to three bends of 45 degrees or more (land107), and is 1.28 to 1.39
/// times and has three or four (`grass::tests::water_shapes::bends`). Its
/// heading swings up to [`SWING`], less where the bend would be tighter
/// than [`TIGHTEST`], and that goes up and down along the river by a slower
/// noise, from three fifths of it to all of it, so that some reaches wind
/// deeply and others less; and each bend is longer or shorter by
/// [`UNEVEN`]. Not within three reaches of either end: the head stays where
/// the pool is, and the sill at the edge across the river's last way (a
/// river swinging there sent its water off the sill's side, and nothing
/// fell, 500 by 400, seed 1).
///
/// The curve's drift to one side, where one bend swings further than the
/// next, is taken off over each meander, so that the river keeps to its
/// route. A point is taken across the way the route heads over a meander's
/// eighth to each side, and not at that point alone: the route is a line of
/// a grid's places, which turns by eighths of a turn. A point the bend would
/// take into `avoid` (the fall's table, the pool) or off `patch` bends half
/// as far, or not at all.
/// It was the route smoothed by averaging each place with its neighbours a
/// few times, which straightened it; and then the route pushed aside by
/// noise, a sine's way, whose bends a river's reach made shallow.
fn river_line(patch: &Patch, route: &[DVec2], reach: f64, avoid: &[(DVec2, f64)], seed: u64) -> (Vec<DVec2>, f64) {
    let long = length(route);
    let wave = meander_wave(reach, long);
    let gap = (wave / 8.0).min(3.0 * reach).max(2.0);
    let aside = meander_offsets(long, wave, reach, seed);
    let blocked = |p: DVec2, at: DVec2| avoid.iter().any(|(c, r)| p.distance(*c) < *r) || (patch.covers(at) && !patch.covers(p));
    let pieces = (long / gap).round().max(1.0) as usize;
    let points: Vec<DVec3> = (0..=pieces)
        .map(|k| {
            let s = long * k as f64 / pieces as f64;
            let (at, heading) = along(route, s);
            let heading = (along(route, s + gap).0 - along(route, (s - gap).max(0.0)).0).normalize_or(heading);
            let aside = heading.perp() * noise::smoothstep(0.0, 3.0 * reach, s) * noise::smoothstep(0.0, 3.0 * reach, long - s) * aside[(s.round() as usize).min(aside.len() - 1)];
            [1.0, 0.5, 0.0].iter().map(|share| at + aside * *share).find(|p| !blocked(*p, at)).unwrap_or(at).extend(0.0)
        })
        .collect();
    let line = crate::curves::catmull_rom(&points, false).map_or_else(|_| route.to_vec(), |line| line.iter().map(|p| p.truncate()).collect());
    (line, gap)
}

/// How far to the side a river's meander takes it at each whole cell down
/// its route, which is `long` cells: the sine-generated curve of
/// [`river_line`], a meander `wave` down the valley, for a river `reach`
/// to each side. Walked along in half cells, its heading `w sin(phase)`
/// off the valley, the phase going round once a meander's length of curve.
fn meander_offsets(long: f64, wave: f64, reach: f64, seed: u64) -> Vec<f64> {
    let seed = seed as u32;
    // (How far the heading may swing: a curve swinging `w` is `J0(w)` of its length down the valley and bends at the most `2 pi w / length`,
    // so for the shortest bends (`UNEVEN`) to be no tighter than `TIGHTEST`, `w J0(w)` is held to the shortest wave over `2 pi` times that
    // radius. `w J0(w)` rises to 1.25, `SWING`, so where it is under at `SWING` the least `w` that reaches it is found by halving.)
    let limit = UNEVEN.0 * wave / (TAU * tightest(reach));
    let most = if xj0(SWING) <= limit {
        SWING
    } else {
        let (mut lo, mut hi) = (0.0, SWING);
        for _ in 0..40 {
            let w = 0.5 * (lo + hi);
            if xj0(w) <= limit { lo = w } else { hi = w }
        }
        lo
    };
    // (the curve's length for a meander `wave` down the valley at that swing)
    let arc = wave * most / xj0(most).max(1e-9);
    let n = long.ceil().max(0.0) as usize + 1;
    let mut ys = vec![0.0; n];
    // (Starting where it crosses the valley's middle line, one way or the other by the seed: the heading is then at its most, and the
    // curve's sideways offsets are about its middle line. Under a quarter turn, so it always goes on down the valley.)
    let (mut x, mut y, mut phase, mut next) = (0.0f64, 0.0f64, if seed & 1 == 0 { -FRAC_PI_2 } else { FRAC_PI_2 }, 1usize);
    while next < n {
        // (how deep the bends wind, from three fifths to all of the swing, on a slower noise; and each bend longer or shorter)
        let deep = 0.6 + 0.4 * (0.5 + 0.9 * noise::meander(x, 1.5 * wave, 2, seed)).clamp(0.0, 1.0);
        let stretch = (1.0 + 0.5 * noise::meander(x, 0.7 * wave, 3, seed)).clamp(UNEVEN.0, UNEVEN.1);
        let heading = most * deep * phase.sin();
        let (dx, dy) = (0.5 * heading.cos(), 0.5 * heading.sin());
        while next < n && x + dx >= next as f64 {
            ys[next] = y + dy * (next as f64 - x) / dx;
            next += 1;
        }
        (x, y) = (x + dx, y + dy);
        phase += TAU * 0.5 / (arc * stretch);
    }
    // (The drift taken off: where one bend swings further than the next the curve's middle moves to one side, and over a long river it
    // would walk off its route. Each offset less the mean of those within half a meander of it.)
    let mut sums = vec![0.0; n + 1];
    for (k, y) in ys.iter().enumerate() {
        sums[k + 1] = sums[k] + y;
    }
    let half = (0.5 * wave).round().max(1.0) as usize;
    (0..n).map(|k| { let (a, b) = (k.saturating_sub(half), (k + half + 1).min(n)); ys[k] - (sums[b] - sums[a]) / (b - a) as f64 }).collect()
}

/// The touches of try `tries` at a landscape for `patch`, whose terrain
/// lies as `lie` says, and how many ponds they dig.
///
/// The terrain is the first touch (see `compose`) and these go on it: the
/// valleys the water lies in, brought down to the lawn's level, first;
/// then the fall's table and its two ponds, the other ponds, and the river
/// last (see below).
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
/// for each cell of height ([`crate::grass::edged`]), or 0 where the ground keeps
/// its height to the outline. The ground under that slope is brought
/// down, so the upper pond is kept off it: its hollow and the table round
/// it stand at their full height only a bank's width in from the outline.
/// The fall is set no further uphill than leaves that room, and to the
/// side where there is room; where there is none, on a patch too small
/// for the table's height, the table is made lower to fit. Without this
/// the slope at the edge took the upper pond's rim away on every try at a
/// patch 80 by 60 and on most at one 180 by 120, and there was no fall.
#[allow(clippy::too_many_arguments)]
fn laid_out(patch: &Patch, lie: &Lie, water: f64, bank: f64, sizes: Sizes, seed: u64, tries: u32, facing: Option<i32>) -> (Vec<Touch>, Vec<Vec<Touch>>, usize) {
    let u = patch.cells.sqrt();
    // (the fall from numbers of its own, one run for each try; the rest from one run whatever the try, so that a second try moves the fall and leaves the ponds)
    let mut fall = Numbers::new(seed, 1 + tries as u64);
    let mut rest = Numbers::new(seed, 0);
    // (the valleys and the ponds' level ground, which the rest are laid on)
    let mut valley: Vec<Touch> = Vec::new();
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
    let on_middle = |along: f64| patch.middle + up * along + across * (left + right) / 2.0;
    // The fall: smaller on later tries, to fit where the first did not.
    let shrink = 1.0 - 0.07 * tries.saturating_sub(4) as f64;
    let table = (0.2 * u).clamp(11.0, 40.0) * shrink;
    let lower = (0.17 * u).clamp(9.0, 30.0) * shrink * sizes.pond;
    let upper = (0.36 * table).clamp(5.5, 11.0);
    let band = (0.2 * table).max(2.0);
    let mut tall = (0.7 * table).clamp(10.0, 30.0) + 2.0 * tries.min(3) as f64;
    // (how far in from the outline the upper pond's hollow must be for the table round it to stand at its full height: see above)
    let clear = |tall: f64| upper + bank * (tall + crate::grass::KNEE);
    // along the way uphill, from the low end: the lower pond, a little flat, the table's edge, and the whole of the table, which has the upper pond on it by that edge
    let long = lower * 1.6 + 3.0 + 2.0 * table + 2.0;
    let to_upper = 0.6 * lower + 3.0 + band + 1.5 + upper;
    // (How far the patch reaches each way along the middle line uphill, where the pool and the table go: on a patch whose way uphill is aslant, its corners reach further than its middle, and the pool laid a pool's reach from the corner's end was at the outline in the middle, with no room for a river; seed 2.)
    let along_middle = |way: f64| (0..).map(|k| k as f64 * way).take_while(|along| patch.covers(on_middle(*along))).last().unwrap_or(0.0);
    let (low_m, high_m) = (along_middle(-1.0), along_middle(1.0));
    let slack = (high_m - low_m - 4.0 - long).max(0.0).min((high_m - low_m - 2.0 - lower - to_upper - clear(tall)).max(0.0));
    // (the room there is to spare given first to the river, up to two and a half reaches of it past the pool's rim, so that it has a bed between the pool and the edge; on a patch with less to spare the pool came to the edge, and with no bed the river is a sill that lets the pool down a cell, see below: larger ponds held less water than the usual on seed 2)
    // (And where there is more to spare, up to ten reaches and two fifths of what is spare: a river two and a half reaches long had room for no
    // meander, and a wide one on a large landscape was a short sweep from the pool to the edge, land105's pictures; see `meander_wave`.)
    let reach_asked = RIVER_REACH.0 + RIVER_REACH.1 * sizes.river;
    let river_room = (2.5 * reach_asked - 0.25 * lower).max((10.0 * reach_asked).min(0.4 * slack)).max(0.0).min(slack);
    let on = |along: f64, aside: f64| patch.middle + up * along + across * aside;
    // (how far along the way uphill the table's edge, the table and the upper pond are from the pool's middle)
    let edge_of = |foot: f64| foot + 0.6 * lower + 3.0;
    let (table_of, upper_of) = (|foot: f64| edge_of(foot) + table, |foot: f64| edge_of(foot) + band + 1.5 + upper);
    // (To one side or the other of the middle, and up or down the room to spare, where the table and both ponds are on the lawn, and the upper pond off the bank at the edge: of eight places to each side tried at each of four places uphill, the one where the pool stands lowest on the terrain, which is the least to bring down to the lawn's level for it, and the table no lower, so that the terrain rises behind the fall. On level ground, the first that fits.)
    let room = ((right - left) / 2.0 - table.max(lower) - 3.0).max(0.0);
    let fits = |(foot, aside): (f64, f64)| patch.holds(on(foot, aside), lower * 0.8) && patch.holds(on(table_of(foot), aside), table) && (bank == 0.0 || patch.holds(on(upper_of(foot), aside), clear(tall)));
    let under = |(foot, aside): (f64, f64)| 2.0 * lie.most(patch, on(foot, aside), 0.6 * lower) + (lie.most(patch, on(foot, aside), 0.6 * lower) - lie.at(patch, on(table_of(foot), aside))).max(0.0);
    let feet: Vec<f64> = (0..4).map(|_| low_m + 2.0 + lower + river_room + (slack - river_room) * fall.between(0.3, 1.0)).collect();
    let tried: Vec<(f64, f64)> = feet.iter().flat_map(|foot| (0..8).map(|_| (*foot, (left + right) / 2.0 + room * fall.between(-1.0, 1.0))).collect::<Vec<_>>()).collect();
    let (foot, aside) = tried.iter().copied().filter(|t| fits(*t)).fold(None, |best: Option<(f64, f64)>, t| if best.is_none_or(|b| under(t) < under(b)) { Some(t) } else { best }).unwrap_or((feet[0], (left + right) / 2.0));
    let (edge, at_table, at_upper) = (edge_of(foot), table_of(foot), upper_of(foot));
    let (pool, tarn, table_at) = (on(foot, aside), on(at_upper, aside), on(at_table, aside));
    // (the terrain under the table, which it is brought level to: see below)
    let table_high = lie.at(patch, table_at);
    if bank > 0.0 {
        // (as tall as the bank at the edge lets the table stand at the upper pond, over the terrain it stands on: the table's top over the
        // bank's line was cut down by it at its back, and the upper pond's rim with it, and the pond was dry, 180 by 120, seed 1)
        tall = tall.min(((patch.room(tarn) - upper) / bank - crate::grass::KNEE - table_high).max(water + 6.0));
    }
    // (The fall's pool in the lowland, the terrain under it and a little round it brought down to the lawn's level: in full to half the flattening's reach, past the pool's rim, and easing back to the terrain over the other half, as steeply as about one in one where the terrain is high. The table stands on the terrain as it is, which rises behind it where the fall was set well (see `under`), and the fall comes down its face to the pool.)
    let pool_high = lie.most(patch, pool, 0.6 * lower);
    if pool_high >= 1.0 {
        valley.push(Touch { at: pool, range: level_round(lower, pool_high), amount: 0.0, sharp: false, flatten: true, warped: false });
    }
    // (The terrain under the table brought level, to its height at the table's middle, over the table's own footprint and band: so that
    // the table is level on top and the upper pond's rim as high all round. The table is pushed up from the terrain, and with hills all
    // over the landscape (`terrain::spread_out`) a rise of eight cells under one side of the upper pond and two under the other filled its
    // hollow to its low rim, and it held no water and nothing fell: 180 by 120, seed 7, on every try. Past the footprint the terrain is as it
    // is, rising behind the table where the fall was set well.)
    if table_high > 0.0 {
        valley.push(Touch { at: table_at, range: table, amount: table_high, sharp: true, flatten: true, warped: false });
    }
    let mut touches = vec![
        Touch { at: table_at, range: table, amount: tall, sharp: true, flatten: false, warped: false },
        Touch { at: tarn, range: upper, amount: -(water + 3.0 + fall.between(0.0, 2.0)), sharp: false, flatten: false, warped: false },
        // (deep for its width: water stands where the hollow is more than a cell under the level, and a shallow bowl is a wide ring of sand round a puddle)
        // (Its outline bent by noise, as every pond's (see `pond_hollow`), and a cell deeper than it was: it is one water with the river, which stands a cell under the lawn's.)
        pond_hollow(pool, lower, -(water + 9.0 + fall.between(0.0, 4.0))),
    ];
    // The river, from the pool down to the edge and over it, along the
    // valleys of the terrain (see `course`): its bed brought level along
    // that way, flat across with steep sides, by touches that flatten with
    // a sharp edge, half their reach apart, the last on the outline or past
    // it; and a sill at each end.
    // (So that the river is open to the edge, and its water falls over it there, down the bank, a wall or a floating island's underside: see `crate::grass::water::spill`. It stopped a hollow's width short of the edge, and so short of the pool on most lawns, a pond of one to five hollows that went nowhere; the user, 2026-11-22: "I am not seeing rivers creating waterfalls at the edges".)
    // (Water open to the edge drains, and stands instead at the highest point of its way out, the lip, which is the top of the soil there: a cell under the lawn's water at the least, since water stands only where the soil is under it. So the river's water is a cell under the lawn's, and the pool's is too: the two are one water, the river carved into the pool. There was a sill at the river's head, its soil's top at the lawn's water, which kept the pool apart and at the lawn's level as a weir does; but its top was dry, a strip of land between the pool and the river (the user, 2026-11-24: "a river directly next to a pond should connect or merge with it, but there is a thin slice of land dividing them"). The pool is dug a cell deeper for it, so that its shore is about where it was.)
    // (Level, and not hollows pushed down: pushed hollows overlap into a bed as deep as their sum, and the lip was a cell over the deepest bed, 9 cells under the lawn's water, where the pool drained to. A level bed three and a half cells under the water, and a sill at the edge a cell higher, keep the river's water two cells deep. How deep it is, is then River depth's, see `crate::grass::water::deepened`. Narrower than a pond, so that its water is a river's, see `crate::grass::water::narrow_water`.)
    // (the head where the pool's water ends, a little over half the pool's reach from its middle, its bed the river's; the river a reach on from it)
    let head = on(foot - 0.75 * lower, aside);
    // (as wide as River width says, or as fits between the pool and the edge where the pool is near it: twice the room about the head, so that its sill is on the lawn; a river at 250% found no room on a lawn 180 by 120, seed 2, and there was none)
    let reach = (RIVER_REACH.0 + RIVER_REACH.1 * sizes.river).max(crate::tree::LEAST_RANGE).min(2.0 * patch.room(head));
    let apart = 0.5 * reach;
    // (its way: from the head, kept off the table and out of the pool)
    let avoid = [(table_at, table + reach), (pool, 0.6 * lower)];
    let (way, gap) = river_line(patch, &course(patch, lie, head, -up, &avoid, seed), reach, &avoid, seed);
    // (Laid last, after the ponds, which keep clear of it but whose easing edges reached into it: a bed brought level before them was lifted a cell in places, and the river was two waters with dry ground between.)
    let mut river_touches = vec![Touch { at: head, range: reach, amount: -(water + 3.5), sharp: true, flatten: true, warped: false }];
    let mut river: Vec<DVec2> = vec![head];
    // (Until a touch is half its reach past the outline, where it brings the outline down to the river's bed; and where the ground slopes down at the edge, on down the bank until the bank is under the water, which it is `bank` cells out for each cell of height and the bend at its top: short of that the bank was a dam across the river's end, and its water stood.)
    let past = 0.5 * reach + bank * (water + 1.0 + crate::grass::KNEE);
    // (The sill at the edge, a cell over the bed and still under the lawn's water, so that the water reaches the edge and drains over it, at the sill: with no sill the lip was the bed itself, and the river's water stood level with its soil and was no water. A little wider than the bed, so that it is across the whole of it where the river winds.)
    // (none where there is no room for the least touch: the pool is then at the edge, and the river's bed would be the bank's)
    let (mut s, mut sill) = (reach, false);
    if reach < crate::tree::LEAST_RANGE {
        (river_touches, river) = (Vec::new(), Vec::new());
        s = f64::INFINITY;
    }
    let ends = length(&way) + 2.0 * reach + past;
    // (each touch's width as a bed, and whether it is in the last reach of the river down a sloped edge's bank: see below)
    let mut late: Vec<(f64, bool)> = Vec::new();
    while s < ends && river.len() < 240 {
        let (p, heading) = along(&way, s);
        // (a sill from where the bed's touch would reach the outline: a level touch brings the ground all the way down to four fifths of its reach and part of the way to the whole of it, and a bed touch whose half reach the lawn held took the bed through the outline below the sill, where the river drained at its bed's own height, and so stood nowhere and nothing fell, as on seed 8 where the river winds along the edge)
        sill = sill || !patch.holds(p, reach + 1.0);
        let amount = if sill { -(water + 2.5) } else { -(water + 3.5) };
        // (Its bed wider and narrower along its length, by a third of its reach either way at the most, by the meander's noise on bends some five reaches long: a river of one width all along was a canal. The sill at its end as it was, so that it reaches across the bed.)
        let wide = (reach * (1.0 + noise::meander(s, 5.0 * reach, 1, seed as u32)).clamp(0.7, 1.35)).max(crate::tree::LEAST_RANGE);
        river_touches.push(Touch { at: p, range: if sill { reach + 2.0 } else { wide }, amount, sharp: true, flatten: true, warped: false });
        // (down a sloped edge: past the outline by as much as the bank there is under the water, a cell for each `bank` cells out, to the sides or ahead in the last reach)
        let over = (reach + 1.0 - bank * (water + 1.0)).max(0.0);
        late.push((wide, bank == 0.0 || [1.0, -1.0].iter().any(|side| !patch.covers(p + heading.perp() * *side * over)) || !patch.covers(p - heading * (past - reach))));
        river.push(p);
        if !patch.covers(p - heading * past) {
            break;
        }
        s += apart;
    }
    // (Where the pool is so near the edge that the river is all sill past its head, or but one touch of bed: the sill's top is its water's, which is no water, and
    // the river was a dry trench from the pool to the edge at the pool's level, a strip of land beside it (216 by 144, seed 1, either way
    // round; the user, 2026-11-24: "a river directly next to a pond should connect or merge with it, but there is a thin slice of land
    // dividing them"). It was the head made a sill too, which left the trench dry. Now down a sloped edge, a bed as far as the bank holds
    // the water in, and the sill only in the river's last reach, where the bank is under the water and the river falls over it. And one
    // more touch of the bed on the way into the pool, well inside its water, so that the bed cuts through the pool's rim and the two are
    // one water: the head's reach, as small as the room by the edge, stopped short of the water where the pool's outline is bent in.
    // Only here: a pool whose river has a bed of its own already is one water with it, and on others the pool stood a cell lower, its
    // shore further in, and the fall's stream ended short of it, 216 by 144, seed 4.)
    if river_touches.len() > 1 && river_touches[1..].iter().filter(|touch| touch.amount != -(water + 2.5)).count() <= 1 {
        if bank > 0.0 {
            for (touch, (wide, late)) in river_touches[1..].iter_mut().zip(&late) {
                if !*late {
                    (touch.range, touch.amount) = (*wide, -(water + 3.5));
                }
            }
        }
        river_touches.insert(0, Touch { at: on(foot - 0.45 * lower, aside), range: river_touches[0].range, amount: -(water + 3.5), sharp: true, flatten: true, warped: false });
    }
    // (The river's valley: the terrain along its way brought down to the lawn's level, in full over the bed and two reaches more, rising back to the terrain beside it no more steeply than one in two on average, and at most as wide as a third of the landscape, past which it is a gorge. Where the terrain is under a cell, as in the lowlands, there is nothing to bring down.)
    let mut s = 0.0;
    while s < length(&way) {
        let (p, _) = along(&way, s);
        let rise = lie.most(patch, p, 1.5 * reach);
        if rise >= 1.0 {
            // (level a little past the bed, and easing back over at least the rise again and a quarter: the larger of the two and not their sum, which levelled a floor as wide as the hills were high to each side of the river, 90 cells on a landscape 1000 by 800)
            let range = (2.0 * (1.1 * reach + 2.0).max(1.25 * rise)).min((u / 5.0).max(2.2 * reach + 4.0));
            valley.push(Touch { at: p, range, amount: 0.0, sharp: false, flatten: true, warped: false });
            s += (range / 4.0).max(apart);
        } else {
            s += apart;
        }
    }
    let mut ponds = 2;
    // What is there already, as round places to keep clear of: the table, the pool, and the way between them.
    let mut taken: Vec<(DVec2, f64)> = vec![(table_at, table), (pool, lower), (on(edge, aside), 6.0)];
    taken.extend(river.iter().map(|p| (*p, reach + 2.0)));
    // Of two dozen places on the lawn clear of everything there for something `range` across, the one `score` likes best (`None` where it will not have one); `None` if none of them is.
    let place = |numbers: &mut Numbers, taken: &[(DVec2, f64)], range: f64, score: &dyn Fn(DVec2) -> Option<f64>| {
        (0..24)
            .map(|_| on(numbers.between(low, high), numbers.between(left, right)))
            .filter(|p| patch.holds(*p, range * 0.5))
            // (a pond's shore, bent by noise, comes out to about its reach (see `pond_hollow`): kept six cells and more off whatever is there, so that no strip of land a few cells wide parts two waters; the user, 2026-11-24, "there is a thin slice of land dividing them")
            .filter(|p| taken.iter().all(|(at, r)| p.distance(*at) - r - 1.1 * range > 6.0))
            .filter_map(|p| score(p).map(|score| (score, p)))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)
    };
    // The other ponds: by turns a tarn, a hollow high in the hills whose
    // stream runs down the valleys to lower water, and a mere in the
    // lowlands. A tarn on a shelf of its own, the terrain round it brought
    // to its height, so that its rim is level and holds water all round; on
    // the highest of the places tried that are fairly level already, less
    // for how far it is from lower water. Where the terrain is too low for
    // one, a mere in its place.
    let wanted = ((patch.cells / 9000.0).round() as usize + 1).clamp(2, 6);
    let (mut hollows, mut channels): (Vec<Touch>, Vec<(Vec<Touch>, usize)>) = (Vec::new(), Vec::new());
    // (The lower water a tarn's stream may run to: the river, the pool and the meres so far. A tarn is placed nearer it: its height counts
    // for less by the terrain's whole height for every six tenths of the landscape's breadth it is from the nearest (at 1000 by 800, a cell of
    // height for every five or six cells further off). On the highest ground alone, a tarn on a landscape 1000 by 800 sat on a ridge by the
    // edge, and its stream ran a long way round along the edge to the river, land105's pictures.)
    let mut lowers: Vec<DVec2> = river.iter().copied().chain(std::iter::once(pool)).collect();
    // (And none where the straight way down to the nearest of it climbs over ground higher than the tarn or crosses the fall's table, or is
    // over a third of the landscape's breadth long: its stream cannot go that way, and went round, along the edge, 1000 by 800 seed 1. A
    // mere is laid in its place.)
    let far_off = |p: DVec2, here: f64, lowers: &[DVec2]| {
        let to = lowers.iter().copied().min_by(|a, b| p.distance(*a).total_cmp(&p.distance(*b)))?;
        let pieces = (p.distance(to) / 4.0).ceil().max(1.0);
        let barred = (1..pieces as usize).any(|k| { let q = p.lerp(to, k as f64 / pieces); lie.at(patch, q) > here + 1.0 || q.distance(table_at) < table + 2.0 });
        (!barred && p.distance(to) < u / 3.0).then(|| p.distance(to) * lie.top / (0.6 * u))
    };
    for pond in 2..wanted {
        let hollow = (0.07 * u).clamp(6.0, 15.0) * rest.between(0.85, 1.15) * sizes.pond.min(1.6);
        let shelf = 2.4 * hollow + 4.0;
        let hilly = lie.top >= 3.0 * (water + 3.0);
        let tarn = (pond % 2 == 0 && hilly).then(|| place(&mut rest, &taken, shelf, &|p| { let (here, round) = (lie.at(patch, p), lie.most(patch, p, shelf)); (here >= 0.3 * lie.top && round - here < 0.25 * shelf).then(|| far_off(p, here, &lowers)).flatten().map(|off| here - 2.0 * (round - here) - off) })).flatten();
        if let Some(at) = tarn {
            let level = (lie.at(patch, at) * 2.0).round() / 2.0;
            valley.push(Touch { at, range: shelf, amount: level, sharp: false, flatten: true, warped: false });
            hollows.push(pond_hollow(at, hollow, -(water + 4.0 + rest.between(0.0, 3.0))));
            taken.push((at, 0.6 * shelf));
        } else {
            let range = (0.13 * u).clamp(9.0, 26.0) * rest.between(0.8, 1.2) * sizes.pond;
            // (in the lowest of the places tried, and only in the lowlands or at their edges, where little is brought down)
            let Some(at) = place(&mut rest, &taken, range, &|p| { let rise = lie.most(patch, p, 0.6 * range); (rise <= 0.3 * lie.top + 2.0).then_some(-rise) }) else { continue };
            let rise = lie.most(patch, at, 0.6 * range);
            if rise >= 1.0 {
                valley.push(Touch { at, range: level_round(range, rise), amount: 0.0, sharp: false, flatten: true, warped: false });
            }
            hollows.push(pond_hollow(at, range, -(water + rest.between(7.0, 11.0))));
            taken.push((at, range));
            lowers.push(at);
            // (A mere whose shore comes within a few of its own reaches of the river's or the pool's is joined to it by a channel, the
            // river's bed from the mere to the nearest of them, winding as the river does: one water, the mere a lake on the river, and
            // never a slice of land between them (the user, 2026-11-24: "a river directly next to a pond should connect or merge with it").)
            let waters = river.iter().map(|p| (*p, 1.35 * reach)).chain(std::iter::once((pool, lower)));
            if let Some((to, r)) = waters.min_by(|a, b| (at.distance(a.0) - a.1).total_cmp(&(at.distance(b.0) - b.1))).filter(|(to, r)| at.distance(*to) - r - 1.05 * range < 0.6 * range + 6.0) {
                let wide = (0.7 * reach).max(crate::tree::LEAST_RANGE);
                let (way, gap) = river_line(patch, &[at, to], wide, &[], seed ^ ponds as u64);
                let long = length(&way);
                let (mut s, mut channel) = (0.3 * range, Vec::new());
                while s < long - 0.5 * r {
                    let (p, _) = along(&way, s);
                    channel.push(Touch { at: p, range: wide, amount: -(water + 3.5), sharp: true, flatten: true, warped: false });
                    taken.push((p, wide + 2.0));
                    s += 0.5 * wide;
                }
                channels.push((channel, (gap / (0.5 * wide)).floor() as usize));
            }
        }
        ponds += 1;
    }
    valley.append(&mut touches);
    valley.extend(hollows);
    // (the river and the channels as their control points, laid last: see `river_points`)
    let rivers = std::iter::once((river_touches, (gap / apart).floor() as usize)).chain(channels).map(|(run, every)| river_points(&run, every)).filter(|run| !run.is_empty()).collect();
    (valley, rivers, ponds)
}
