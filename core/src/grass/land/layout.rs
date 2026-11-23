//! Randomize's composition of a landscape's ground: where the waterfall,
//! its pools, the river, the hills, the ponds and the mounds go, as touches
//! of the brush (moved out of `land.rs` by concern, 2026-11-22).

use super::*;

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
    let sizes = Sizes { river, pond, hills: flat.grass.hills as f64 / 100.0 };
    let mut best: Option<(Landscape, bool)> = None;
    let sheer = flat.grass.island || !flat.grass.edge;
    for tries in 0..TRIES {
        let (touches, ponds) = laid_out(&patch, water, bank, sizes, seed, tries, facing);
        // (as a form keeps a touch: where, on the lawn's own level, and its range, what it does and its amount, in whole and half cells)
        let half = |v: f64| (v * 2.0).round() / 2.0;
        let pulls: Vec<(DVec3, DVec3)> = touches.iter().map(|touch| (DVec3::new(touch.at.x.floor() + 0.5, touch.at.y.floor() + 0.5, floor), DVec3::new(half(touch.range).max(crate::tree::LEAST_RANGE), if touch.sharp { SHARP } else { 0.0 } + if touch.flatten { FLATTENS } else { 0.0 }, half(touch.amount)))).collect();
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
/// as many times again as the landscape is larger across than the lawn a
/// landscape starts at (`crate::grass::grown_by`), and each press about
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
    (grass.clamped().river as f64 / 100.0 * grown * spread, (grass.pond as f64 / 100.0).sqrt() * grown * spread)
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
    /// Hill size as a fraction ([`crate::grass::Grass::hills`])
    hills: f64,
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
/// for each cell of height ([`crate::grass::edged`]), or 0 where the ground keeps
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
    let on_middle = |along: f64| patch.middle + up * along + across * (left + right) / 2.0;
    // The fall: smaller on later tries, to fit where the first did not.
    let shrink = 1.0 - 0.07 * tries.saturating_sub(4) as f64;
    // (Hill size makes the fall's table higher too, and wider by half as much, so that a large landscape's springs fall over real cliffs)
    let table = (0.2 * u).clamp(11.0, 40.0) * shrink * (1.0 + 0.5 * (sizes.hills - 1.0));
    let lower = (0.17 * u).clamp(9.0, 30.0) * shrink * sizes.pond;
    let upper = (0.36 * table).clamp(5.5, 11.0);
    let band = (0.2 * table).max(2.0);
    let mut tall = (0.7 * table).clamp(10.0, 30.0) * sizes.hills + 2.0 * tries.min(3) as f64;
    let tilt = (0.05 * u).clamp(3.0, 8.0);
    // (how far in from the outline the upper pond's hollow must be for the table round it to stand at its full height: see above)
    let clear = |tall: f64| upper + bank * (tall + tilt + crate::grass::KNEE);
    // along the way uphill, from the low end: the lower pond, a little flat, the table's edge, and the whole of the table, which has the upper pond on it by that edge
    let long = lower * 1.6 + 3.0 + 2.0 * table + 2.0;
    let to_upper = 0.6 * lower + 3.0 + band + 1.5 + upper;
    // (How far the patch reaches each way along the middle line uphill, where the pool and the table go: on a patch whose way uphill is aslant, its corners reach further than its middle, and the pool laid a pool's reach from the corner's end was at the outline in the middle, with no room for a river; seed 2.)
    let along_middle = |way: f64| (0..).map(|k| k as f64 * way).take_while(|along| patch.covers(on_middle(*along))).last().unwrap_or(0.0);
    let (low_m, high_m) = (along_middle(-1.0), along_middle(1.0));
    let slack = (high_m - low_m - 4.0 - long).max(0.0).min((high_m - low_m - 2.0 - lower - to_upper - clear(tall)).max(0.0));
    // (the room there is to spare given first to the river, up to two and a half reaches of it past the pool's rim, so that it has a bed between the pool and the edge; on a patch with less to spare the pool came to the edge, and with no bed the river is a sill that lets the pool down a cell, see below: larger ponds held less water than the usual on seed 2)
    let river_room = (2.5 * (RIVER_REACH.0 + RIVER_REACH.1 * sizes.river) - 0.25 * lower).max(0.0).min(slack);
    let foot = low_m + 2.0 + lower + river_room + (slack - river_room) * fall.between(0.3, 1.0);
    let edge = foot + 0.6 * lower + 3.0;
    let (at_table, at_upper) = (edge + table, edge + band + 1.5 + upper);
    // (to one side or the other of the middle, where the table and both ponds are on the lawn, and the upper pond off the bank at the edge: a few places are tried)
    let room = ((right - left) / 2.0 - table.max(lower) - 3.0).max(0.0);
    let aside = (0..8).map(|_| (left + right) / 2.0 + room * fall.between(-1.0, 1.0)).find(|aside| patch.holds(patch.middle + up * foot + across * *aside, lower * 0.8) && patch.holds(patch.middle + up * at_table + across * *aside, table) && (bank == 0.0 || patch.holds(patch.middle + up * at_upper + across * *aside, clear(tall)))).unwrap_or((left + right) / 2.0);
    let on = |along: f64, aside: f64| patch.middle + up * along + across * aside;
    let (pool, tarn) = (on(foot, aside), on(at_upper, aside));
    if bank > 0.0 {
        tall = tall.min(((patch.room(tarn) - upper) / bank - tilt - crate::grass::KNEE).max(water + 6.0));
    }
    // the tilt first, under everything: a broad hill beyond the high edge
    touches.push(Touch { at: on(high + 0.2 * (high - low), (left + right) / 2.0), range: 1.2 * (high - low), amount: tilt, sharp: false, flatten: false });
    touches.push(Touch { at: on(at_table, aside), range: table, amount: tall, sharp: true, flatten: false });
    touches.push(Touch { at: tarn, range: upper, amount: -(water + 3.0 + fall.between(0.0, 2.0)), sharp: false, flatten: false });
    // (deep for its width: water stands where the hollow is more than a cell under the level, and a shallow bowl is a wide ring of sand round a puddle)
    touches.push(Touch { at: pool, range: lower, amount: -(water + 8.0 + fall.between(0.0, 4.0)), sharp: false, flatten: false });
    // The river, from the pool down to the low edge and over it: its bed
    // brought level along a winding line, flat across with steep sides, by
    // touches that flatten with a sharp edge, half their reach apart, the
    // last on the outline or past it; and a sill at each end.
    // (So that the river is open to the edge, and its water falls over it there, down the bank, a wall or a floating island's underside: see `crate::grass::water::spill`. It stopped a hollow's width short of the edge, and so short of the pool on most lawns, a pond of one to five hollows that went nowhere; the user, 2026-11-22: "I am not seeing rivers creating waterfalls at the edges".)
    // (Water open to the edge drains, and stands instead at the highest point of its way out, the lip, which is the top of the soil there: a cell under the lawn's water at the least, since water stands only where the soil is under it. So the river's water is a cell under the lawn's, and the pool's would be too if the two were one water: the pool's edge, where the fall from the upper pond lands, was then dry, and its white water gone. The sill at its head, its soil's top at the lawn's water, keeps the pool apart and at its level, as a weir does; the river's water starts below it.)
    // (Level, and not hollows pushed down: pushed hollows overlap into a bed as deep as their sum, and the lip was a cell over the deepest bed, 9 cells under the lawn's water, where the pool drained to. A level bed three and a half cells under the water, and a sill at the edge a cell higher, keep the river's water two cells deep. How deep it is, is then River depth's, see `crate::grass::water::deepened`. Narrower than a pond, so that its water is a river's, see `crate::grass::water::narrow_water`.)
    let phase = rest.between(0.0, TAU);
    // (more on a larger landscape: six cells at the most on the lawn a landscape starts at, as many times more as it is larger across)
    let swing = (0.04 * u).min(6.0 * crate::grass::grown_by(patch.cells));
    // (the head's sill where the pool's water ends, a little over half the pool's reach from its middle; the river a reach on from it, so that none of its bed reaches back past the sill)
    let head = foot - 0.75 * lower;
    let along_of = |along: f64| on(along, aside + swing * ((foot - along) * TAU / 40.0 + phase).sin() * ((foot - along) / 12.0).min(1.0));
    // (as wide as River width says, or as fits between the pool and the edge where the pool is near it: twice the room about the head, so that its sill is on the lawn; a river at 250% found no room on a lawn 180 by 120, seed 2, and there was none)
    let reach = (RIVER_REACH.0 + RIVER_REACH.1 * sizes.river).max(crate::tree::LEAST_RANGE).min(2.0 * patch.room(along_of(head)));
    let apart = 0.5 * reach;
    // (Laid last, after the hills, ponds and mounds, which keep clear of it but whose easing edges reached into it: a bed brought level before them was lifted a cell in places, and the river was two waters with dry ground between.)
    let mut river_touches = vec![Touch { at: along_of(head), range: reach, amount: -(water + 1.5), sharp: true, flatten: true }];
    let mut river: Vec<DVec2> = vec![along_of(head)];
    // (Until a touch is half its reach past the outline, where it brings the outline down to the river's bed; and where the ground slopes down at the edge, on down the bank until the bank is under the water, which it is `bank` cells out for each cell of height and the bend at its top: short of that the bank was a dam across the river's end, and its water stood. The edge is no further than `low` along the way, but the river winds, and the outline may be nearer to one side.)
    let past = 0.5 * reach + bank * (water + 1.0 + crate::grass::KNEE);
    // (The sill at the edge, a cell over the bed and still under the lawn's water, so that the water reaches the edge and drains over it, at the sill: with no sill the lip was the bed itself, and the river's water stood level with its soil and was no water. A little wider than the bed, so that it is across the whole of it where the river winds.)
    // (none where there is no room for the least touch: the pool is then at the edge, and the river's bed would be the bank's)
    let (mut along, mut sill) = (head - reach, false);
    if reach < crate::tree::LEAST_RANGE {
        (river_touches, river) = (Vec::new(), Vec::new());
        along = f64::NEG_INFINITY;
    }
    while along > low - 2.0 * reach - past && river.len() < 120 {
        let p = along_of(along);
        // (a sill from where the bed's touch would reach the outline: a level touch brings the ground all the way down to four fifths of its reach and part of the way to the whole of it, and a bed touch whose half reach the lawn held took the bed through the outline below the sill, where the river drained at its bed's own height, and so stood nowhere and nothing fell, as on seed 8 where the river winds along the edge)
        sill = sill || !patch.holds(p, reach + 1.0);
        let amount = if sill { -(water + 2.5) } else { -(water + 3.5) };
        river_touches.push(Touch { at: p, range: if sill { reach + 2.0 } else { reach }, amount, sharp: true, flatten: true });
        river.push(p);
        if !patch.covers(p + up * past) {
            break;
        }
        along -= apart;
    }
    // (With no bed between the head and the edge, where the pool is by it, the head a sill too: its sill at the lawn's water held the pool in, and the river was a sill alone, level with its lip, and so dry, and nothing fell; seed 2. The pool's water then stands a cell under the lawn's, at the sill, runs over it and falls. Not at the head's height, the lawn's water, which is no water where the soil's top is at it: the pool did not reach the edge, and nothing drained.)
    // (And one more on the way into the pool, inside its water, so that the sill cuts through the pool's rim: the head's reach, as small as the room by the edge, stopped short of the water, the pool held its own and the sill was dry; seed 1 as an island.)
    if river_touches.len() > 1 && river_touches[1..].iter().all(|touch| touch.amount == -(water + 2.5)) {
        river_touches[0].amount = -(water + 2.5);
        river_touches.insert(0, Touch { at: along_of(foot - 0.55 * lower), range: river_touches[0].range, amount: -(water + 2.5), sharp: true, flatten: true });
    }
    let mut ponds = 2;
    // What is there already, as round places to keep clear of: the table, the pool, and the way between them.
    let mut taken: Vec<(DVec2, f64)> = vec![(on(at_table, aside), table), (pool, lower), (on(edge, aside), 6.0)];
    taken.extend(river.iter().map(|p| (*p, reach + 2.0)));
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
    // the ridge: two or three hills on the high side, to the other side of the middle from the table
    let side = if aside > (left + right) / 2.0 { -1.0 } else { 1.0 };
    let hills = 2 + (rest.next() * 2.0) as usize;
    for hill in 0..hills {
        // (Hill size, each hill about it by a third either way: the user, 2026-11-22, "with geographical variation")
        let size = sizes.hills * rest.between(0.75, 1.3);
        let range = rest.between(0.14, 0.22) * u * size;
        let at = on(low + (high - low) * rest.between(0.5, 0.9), (left + right) / 2.0 + side * (right - left) * (0.12 + 0.13 * hill as f64) + rest.between(-0.05, 0.05) * u);
        // (a larger hill drawn out along a ridge, a second touch beside it; and over 100%, by chance more as it is larger, a table with a sharp edge, whose sides are cliffs)
        let (long, way) = (rest.between(0.0, 0.5 * (size - 0.6).max(0.0)), DVec2::from_angle(rest.between(0.0, TAU)));
        let sharp = rest.next() < 0.6 * (size - 1.0);
        let amount = range * if sharp { rest.between(0.25, 0.4) } else { rest.between(0.3, 0.5) };
        if taken[..2].iter().all(|(p, r)| at.distance(*p) > r + 0.6 * range) && patch.covers(at) {
            touches.push(Touch { at, range, amount, sharp, flatten: false });
            taken.push((at, 0.6 * range));
            let beside = at + way * long * range;
            if long > 0.1 && patch.covers(beside) && taken[..2].iter().all(|(p, r)| beside.distance(*p) > r + 0.6 * range) {
                touches.push(Touch { at: beside, range: 0.85 * range, amount: 0.9 * amount, sharp, flatten: false });
                taken.push((beside, 0.5 * range));
            }
        }
    }
    // the other ponds: by turns a tarn on a hill of its own and a mere in the low ground
    let wanted = ((patch.cells / 9000.0).round() as usize + 1).clamp(2, 6);
    for pond in 2..wanted {
        if pond % 2 == 0 {
            let range = (0.16 * u).clamp(14.0, 34.0) * rest.between(0.85, 1.1) * sizes.hills;
            let Some(at) = place(&mut rest, &taken, range, low + 0.25 * (high - low), high) else { continue };
            let hollow = 0.42 * range * sizes.pond.min(1.6);
            // (the hill is 0.376 of its height lower at the hollow's rim than at its middle: the hollow is dug that much deeper, and as deep again as a pond need be)
            touches.push(Touch { at, range, amount: 0.5 * range, sharp: false, flatten: false });
            // (a wider hollow's rim is lower down the hill: (1 - cos(pi f)) / 2 of its height lower, for a hollow f of the hill's range across, which is 0.376 at 0.42)
            let drop = (1.0 - (std::f64::consts::PI * hollow / range).cos()) / 2.0;
            touches.push(Touch { at, range: hollow, amount: -(drop * 0.5 * range + water + 3.5), sharp: false, flatten: false });
            taken.push((at, range));
        } else {
            let range = (0.13 * u).clamp(9.0, 26.0) * rest.between(0.8, 1.2) * sizes.pond;
            let Some(at) = place(&mut rest, &taken, range, low, low + 0.55 * (high - low)) else { continue };
            touches.push(Touch { at, range, amount: -(water + rest.between(7.0, 11.0)), sharp: false, flatten: false });
            taken.push((at, range));
        }
        ponds += 1;
    }
    // the mounds, of differing sizes, wherever there is most room left
    for _ in 0..((patch.cells / 6000.0).round() as usize).clamp(1, 7) {
        let range = (rest.between(0.08, 0.16) * u).max(7.0) * sizes.hills * rest.between(0.75, 1.3);
        let Some(at) = place(&mut rest, &taken, range, low, high) else { continue };
        touches.push(Touch { at, range, amount: range * rest.between(0.28, 0.48), sharp: false, flatten: false });
        taken.push((at, 0.7 * range));
    }
    touches.extend(river_touches);
    (touches, ponds)
}
