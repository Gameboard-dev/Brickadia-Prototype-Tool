use super::*;
use crate::spec::{build, build_with, Form, Spec};
use std::sync::Arc;
use crate::tree::{ground, Sculpt};

/// The lawn the pinned prints and counts here were taken with: smooth,
/// straight-edged, rivers and ponds at their base size, dug to 80 cells.
/// These were the table's defaults until 2026-11-20, when the defaults
/// kept only for older saves became a new lawn's (docs/plan/consolidation.md).
fn pinned() -> Grass {
    Grass { rough: 0, river: 100, pond: 100, depth: DEPTH.1, curvy: 0, ..Grass::default() }
}

/// Grass through `points`, reaching `spread` to each side, as a spec.
fn along(points: &[(f64, f64)], spread: f64, closed: bool) -> Spec {
    let (height, _) = USUAL_SIZE;
    Spec { form: Form::Landscape, points: points.iter().map(|(x, y)| DVec3::new(x + 0.5, y + 0.5, 0.5)).collect(), radius: spread, rise: Some(height), closed, stretch: DVec3::ONE, grass: pinned(), ..Spec::default() }
}

/// The lawn `spec` with its own settings changed by `change`.
fn with(mut spec: Spec, change: impl FnOnce(&mut Grass)) -> Spec {
    change(&mut spec.grass);
    spec
}

/// Where the bricks of the parts `wanted` are: the middle of each.
fn bricks_of(built: &crate::spec::Built, wanted: &[u8]) -> Vec<DVec3> {
    built.bricks.iter().zip(&built.shades).filter(|(_, s)| wanted.contains(s)).map(|(b, _)| DVec3::new(b.min[0] as f64 + b.ext[0] as f64 / 2.0, b.min[1] as f64 + b.ext[1] as f64 / 2.0, b.min[2] as f64 + b.ext[2] as f64 / 2.0)).collect()
}

fn extent(built: &crate::spec::Built, wanted: &[u8]) -> (DVec3, DVec3) {
    bricks_of(built, wanted).iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)))
}

/// How tall a build stands over a place on the ground.
fn top_at(built: &crate::spec::Built, x: f64, y: f64) -> Option<i32> {
    built.bricks.iter().filter(|b| (b.min[0] as f64) <= x && x < (b.min[0] + b.ext[0]) as f64 && (b.min[1] as f64) <= y && y < (b.min[1] + b.ext[1]) as f64).map(|b| b.min[2] + b.ext[2]).max()
}

/// The lawn the timings are of: 180 cells by 120, with 24 touches of the
/// brush on it, hills and hollows (the lawn of `timing_sculpting_a_lawn`
/// in the editor).
fn sculpted() -> Spec {
    let mut seed = 7u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) % 1000) as f64 / 1000.0
    };
    let pulls = (0..24).map(|_| (DVec3::new(next() * 100.0 - 50.0, next() * 80.0 - 40.0, 2.0), DVec3::new(10.0 + next() * 15.0, 0.0, next() * 12.0 - 4.0))).collect();
    Spec { pulls, ..along(&[(-30.0, 0.0), (0.0, 0.0), (30.0, 0.0)], 60.0, false) }
}

/// A lawn 180 by 120 with 24 touches, a lawn with raised ponds and a stream, and one with a fall over a cliff, each built from nothing and timed: run by name with `--release -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn how_long_a_lawn_takes() {
    for (name, spec) in [("24 touches", sculpted()), ("raised ponds and a stream", with(two_hollows(), |g| g.raised = true)), ("a fall over a cliff", fall())] {
        let spec = spec.snapped();
        for threads in [Threads::ONE, Threads::available()] {
            // (from nothing: built as any form is, a lawn built a second time is the lawn kept from the first)
            let least = (0..7).map(|_| { let at = std::time::Instant::now(); let built = fresh_of(&spec, threads); (at.elapsed(), built.bricks.len()) }).min().unwrap();
            println!("{name}, on {} threads: {:?}, {} bricks", threads.count(), least.0, least.1);
        }
    }
}

#[test]
fn grass_is_a_skin_of_soil_and_blades_that_added_points_raise() {
    // (a strip 40 across, as a new lawn was until 2026-11-18: the counts below are of it)
    let (height, spread) = (USUAL_SIZE.0, 20.0);
    let strip = along(&[(-30.0, 0.0), (0.0, 0.0), (30.0, 0.0)], spread, false);
    let flat = build(&strip).unwrap();
    // thin: nowhere taller than its blades and the soil under them
    let (lo, hi) = extent(&flat, &[TRUNK, LEAF, LEAF_DARK, LEAF_LIGHT]);
    assert!(hi.z <= height + 3.0 && lo.z >= 0.0, "{} to {} high", lo.z, hi.z);
    // soil under all of it, with no gap: over the whole patch the ground is covered, and it is the soil's colour at the bottom
    let (mut covered, mut all) = (0, 0);
    for x in (-28..28).step_by(3) {
        for y in (-18..18).step_by(3) {
            all += 1;
            covered += top_at(&flat, x as f64 + 0.5, y as f64 + 0.5).is_some() as usize;
        }
    }
    assert_eq!(covered, all, "bare ground showing through the grass");
    // (two cells thick, in few large bricks: level ground is one box to a tile)
    let soil: Vec<&CellBrick> = flat.bricks.iter().zip(&flat.shades).filter(|(_, s)| **s == TRUNK).map(|(b, _)| b).collect();
    let cells: i32 = soil.iter().map(|b| b.ext[0] * b.ext[1] * b.ext[2]).sum();
    assert!(cells > 60 * 36 * 2 && soil.len() < 200 && soil.iter().all(|b| b.min[2] >= 0 && b.min[2] + b.ext[2] <= 2), "{cells} cells of soil in {} bricks", soil.len());
    // three greens, and blades of different heights
    for shade in [LEAF, LEAF_DARK, LEAF_LIGHT] {
        assert!(bricks_of(&flat, &[shade]).len() > 200, "few bricks of green {shade}");
    }
    let tops: std::collections::HashSet<i32> = (-25..25).filter_map(|x| top_at(&flat, x as f64 + 0.5, 0.5)).collect();
    assert!(tops.len() >= 4, "the blades are all one height: {tops:?}");
    // thicker growth is more blades
    let blades = |full: i32| build(&with(strip.clone(), |g| g.thick = full)).unwrap().bricks.len();
    assert!(blades(100) > blades(0) * 3 / 2);

    // a point added and lifted raises the ground round it, by about as much, and leaves the far end alone
    let mound = build(&Spec { pulls: vec![(DVec3::new(10.5, 2.5, 0.5), DVec3::new(16.0, 0.0, 12.0))], ..strip.clone() }).unwrap();
    let (at_it, far) = (top_at(&mound, 10.5, 2.5).unwrap(), top_at(&mound, -25.5, 2.5).unwrap());
    assert!(at_it as f64 > 12.0 && at_it as f64 <= 12.0 + height + 3.0 && far as f64 <= height + 3.0, "{at_it} high at the mound, {far} far from it");
    // a surface: under the mound there is nothing
    assert!(!mound.bricks.iter().any(|b| b.min[0] <= 10 && 10 < b.min[0] + b.ext[0] && b.min[1] <= 2 && 2 < b.min[1] + b.ext[1] && b.min[2] <= 4 && 4 < b.min[2] + b.ext[2]), "the mound is solid");
    // the soil is its skin still: soil bricks up at the mound's height
    assert!(bricks_of(&mound, &[TRUNK]).iter().any(|b| b.z > 9.0));
    // pushed down, the ground stays on the floor it stands on
    let dip = build(&Spec { pulls: vec![(DVec3::new(10.5, 2.5, 0.5), DVec3::new(16.0, 0.0, -12.0))], ..strip.clone() }).unwrap();
    // (pushed down in flat ground it digs below the floor, and the soil goes down with it)
    let lowest = dip.bricks.iter().map(|b| b.min[2]).min().unwrap();
    assert!(lowest <= -10 && lowest >= -15, "a hollow dug 12 deep reaches {lowest}");
    // (water stands in it, 3 below the lawn)
    assert!(top_at(&dip, 10.5, 2.5).unwrap() == -3 && top_at(&dip, -25.5, 2.5).unwrap() >= 1);

    // The ground as a brush shapes it. A wide push is a hill, not a
    // spike: half way out it is half as high, and at its edge it is gone.
    let hill = Sculpt { at: DVec3::ZERO, range: 30.0, amount: 10.0, flatten: false, sharp: false };
    let at = |touches: &[Sculpt], x: f64| ground(touches, DVec3::new(x, 0.0, 0.0));
    assert!((at(&[hill], 0.0) - 10.0).abs() < 1e-9 && (at(&[hill], 15.0) - 5.0).abs() < 1e-9 && at(&[hill], 30.0) == 0.0 && at(&[hill], 29.0) < 0.1);
    // level at its top and at its edge: no crease where it meets the flat
    assert!(at(&[hill], 0.0) - at(&[hill], 1.0) < 0.05 && at(&[hill], 29.0) - at(&[hill], 30.0) < 0.05);
    // two pushes add, and a push down takes a hollow out of raised ground and no more
    let beside = Sculpt { at: DVec3::new(20.0, 0.0, 0.0), ..hill };
    assert!(at(&[hill, beside], 10.0) > at(&[hill], 10.0) + 4.0);
    let hollow = Sculpt { at: DVec3::ZERO, range: 10.0, amount: -4.0, flatten: false, sharp: false };
    assert!((at(&[hill, hollow], 0.0) - 6.0).abs() < 1e-9 && at(&[hollow], 0.0) == -4.0);
    // flattening brings the ground to its level within half its range, and leaves it alone beyond it
    let terrace = Sculpt { at: DVec3::new(12.0, 0.0, 0.0), range: 12.0, amount: 3.0, flatten: true, sharp: false };
    for x in [7.0, 12.0, 17.0] {
        assert!((at(&[hill, terrace], x) - 3.0).abs() < 1e-9, "{} at {x}", at(&[hill, terrace], x));
    }
    assert_eq!(at(&[hill, terrace], -5.0), at(&[hill], -5.0));
    // strokes are in order: a hill pushed up after the flattening stands on the terrace
    assert!(at(&[terrace, hill], 12.0) > 3.0);
    // and built: a flattened top is level, where the hill it was cut from was not
    let top = |pulls: Vec<(DVec3, DVec3)>| { let built = build(&Spec { pulls, ..strip.clone() }).unwrap(); bricks_of(&built, &[TRUNK]).iter().filter(|b| (b.x - 0.5).abs() < 6.0 && b.y.abs() < 6.0).map(|b| b.z).fold((f64::MAX, f64::MIN), |(lo, hi), z| (lo.min(z), hi.max(z))) };
    let (raised, levelled) = (top(vec![(DVec3::new(8.5, 0.5, 0.5), DVec3::new(24.0, 0.0, 12.0))]), top(vec![(DVec3::new(8.5, 0.5, 0.5), DVec3::new(24.0, 0.0, 12.0)), (DVec3::new(0.5, 0.5, 0.5), DVec3::new(20.0, 16.0, 6.0))]));
    assert!(raised.1 - raised.0 > 2.5 && levelled.1 - levelled.0 <= 2.0 && (levelled.0 - 6.0).abs() < 2.5, "raised {raised:?}, flattened {levelled:?}");

    // a closed line is an outline, filled; open, it is a strip along the line
    let corners = [(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)];
    let (lawn, strips) = (build(&along(&corners, 6.0, true)).unwrap(), build(&along(&corners, 6.0, false)).unwrap());
    assert!(top_at(&lawn, 0.5, 0.5).is_some() && top_at(&strips, 0.5, 0.5).is_none());
}

#[test]
fn a_hollow_dug_below_the_waters_level_is_a_pond() {
    let lawn = with(Spec { closed: true, ..along(&[(-40.0, -30.0), (40.0, -30.0), (40.0, 30.0), (-40.0, 30.0)], 4.0, true) }, |g| g.reeds = 5);
    let level = -(lawn.grass.water as f64);
    // a hollow 10 deep, 22 wide: far deeper than the water stands (3 below the lawn)
    let dig = |amount: f64| Spec { pulls: vec![(DVec3::new(0.5, 0.5, 0.5), DVec3::new(22.0, 0.0, amount))], ..lawn.clone() };
    let pond = build(&dig(-10.0)).unwrap();
    let water = bricks_of(&pond, &[WATER]);
    assert!(water.len() > 5, "no water in a hollow 10 deep");
    // flat on top, at the level, and nowhere above it; under it, down to the bed
    let top = pond.bricks.iter().zip(&pond.shades).filter(|(_, s)| **s == WATER).map(|(b, _)| b.min[2] + b.ext[2]).max().unwrap();
    assert_eq!(top as f64, level, "the water's top");
    for x in [-6.0, 0.0, 5.0] {
        let over = pond.bricks.iter().zip(&pond.shades).filter(|(b, _)| b.min[0] as f64 <= x && x < (b.min[0] + b.ext[0]) as f64 && b.min[1] <= 0 && 0 < b.min[1] + b.ext[1]).max_by_key(|(b, _)| b.min[2] + b.ext[2]).unwrap();
        assert_eq!((*over.1, over.0.min[2] + over.0.ext[2]), (WATER, top), "over the middle of the pond at {x}");
    }
    // in few large bricks
    let cells: i32 = pond.bricks.iter().zip(&pond.shades).filter(|(_, s)| **s == WATER).map(|(b, _)| b.ext[0] * b.ext[1] * b.ext[2]).sum();
    assert!(cells / water.len() as i32 >= 10, "{cells} cells of water in {} bricks", water.len());
    // the bank in order going down: grass, then sand, then the bed; and stones only on the bed
    let mean = |shades: &[u8]| { let these = bricks_of(&pond, shades); assert!(these.len() > 3, "no bricks of {shades:?}"); these.iter().map(|p| p.truncate().length()).sum::<f64>() / these.len() as f64 };
    let (bed, sand) = (mean(&[BED]), mean(&[SAND]));
    assert!(bed < sand && sand < 22.0, "the bed is {bed:.1} from the middle and the sand {sand:.1}");
    let blades = bricks_of(&build(&with(dig(-10.0), |g| g.reeds = 0)).unwrap(), &[LEAF, LEAF_DARK, LEAF_LIGHT]);
    let near = blades.iter().filter(|p| p.truncate().length() < sand - 3.0).count();
    assert!(blades.len() > 500);
    assert_eq!(near, 0, "grass growing in the water");
    // (a large one may stand out of shallow water)
    assert!(bricks_of(&pond, &[STONE]).iter().all(|p| p.z < level + 3.0));
    // reeds round the margin, more when asked for more, and none when asked for none
    let reeds = |depth: i32| build(&with(dig(-10.0), |g| g.reeds = depth - 1)).unwrap().bricks.iter().filter(|b| b.ext[2] >= 3 && b.min[2] + b.ext[2] > 12).count();
    assert!(reeds(1) == 0 && reeds(4) > 0 && reeds(11) > reeds(4) * 2, "{} {} {}", reeds(1), reeds(4), reeds(11));
    // and small: blades a cell wide of upright micro wedges, their heads too, as the user's "Smaller Pond Reeds" are (2026-11-18), and no taller than a player
    let reedy = build(&with(dig(-10.0), |g| g.reeds = 10)).unwrap();
    let heads: Vec<&crate::shapes::CellBrick> = reedy.bricks.iter().zip(&reedy.shades).filter(|(b, s)| **s == BED && b.min[2] as f64 > level + 1.0).map(|(b, _)| b).collect();
    assert!(!heads.is_empty() && heads.iter().all(|b| b.ext[0] == 1 && b.ext[1] == 1 && b.mask != crate::shapes::CUBE), "a reed's head of whole cells, or wider than one");
    assert!(reedy.bricks.iter().all(|b| b.min[2] + b.ext[2] <= 34), "a reed over 34 tall");
    // no water in a hollow that stops above the level, on a hill, or when water is switched off
    assert!(bricks_of(&build(&dig(-2.0)).unwrap(), &[WATER, SAND, BED]).is_empty() || bricks_of(&build(&dig(-2.0)).unwrap(), &[WATER]).is_empty());
    assert!(bricks_of(&build(&dig(8.0)).unwrap(), &[WATER]).is_empty());
    assert!(bricks_of(&build(&with(dig(-10.0), |g| g.water = 0)).unwrap(), &[WATER]).is_empty());
    // Digging the pond leaves the lawn far from it blade for blade as it was. (From its own level up: a patch with a pond in it is cut off at the pond's depth and not at its own level, so the underside of its soil, most of a cell, is built all over it where a flat lawn's is cut away.
    // And short of its outline: past it the pond's depth is a skirt of ground down to the lawn's new foot, see `deepest`, with grass of its own leaning in.)
    let flat = build(&lawn).unwrap();
    // (as the cells it fills: the bricks are joined up a little differently, the fit having begun from another corner)
    let far = |built: &crate::spec::Built| { let mut cells = std::collections::BTreeSet::new(); for b in built.bricks.iter().filter(|b| b.min[0] > 24 && b.min[0] + b.ext[0] <= 34 && b.min[1] >= -24 && b.min[1] + b.ext[1] <= 24 && b.min[2] >= 2 && b.mask == CUBE) { for x in 0..b.ext[0] { for y in 0..b.ext[1] { for z in 0..b.ext[2] { cells.insert([b.min[0] + x, b.min[1] + y, b.min[2] + z]); } } } } cells };
    let (was, now) = (far(&flat), far(&pond));
    assert!(was.len() > 300 && was.symmetric_difference(&now).count() * 50 < was.len(), "{} of {} cells differ", was.symmetric_difference(&now).count(), was.len());
}

/// Reeds stand by water and nowhere else, however near the lawn's level
/// the water stands. With it a cell or two below the lawn, every flat cell
/// was near enough the water's level for a reed, and reeds stood all over
/// the lawn (the user, 2026-11-20): now a reed's tuft is within
/// [`BY_WATER`] cells of water, and its blades reach a few cells past it.
#[test]
fn reeds_stand_only_by_water_when_the_water_stands_just_below_the_lawn() {
    // (how far a stand reaches from its tuft's cell: a reed is a dozen cells across with its leaf, and its blades stand on the cells round the tuft; 11 was the most seen)
    const REACH: i32 = 9;
    for water in [1, 2] {
        let lawn = with(Spec { closed: true, ..along(&[(-40.0, -30.0), (40.0, -30.0), (40.0, 30.0), (-40.0, 30.0)], 4.0, true) }, |g| (g.reeds, g.water) = (5, water));
        let spec = Spec { pulls: vec![(DVec3::new(0.5, 0.5, 0.5), DVec3::new(22.0, 0.0, -10.0))], ..lawn };
        let model = fresh_of(&spec, Threads::ONE);
        let g = &model.ground;
        let (lo, hi) = g.cells();
        let flagged = |flag: u8| (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| g.flags[g.index(x, y).unwrap()] & flag != 0).collect::<Vec<_>>();
        let (wet, reeds) = (flagged(WET), flagged(REED));
        assert!(wet.len() > 100 && reeds.len() > 20, "water {water}: {} cells of water, {} of reeds", wet.len(), reeds.len());
        // (each cell of reeds, how far it is from the nearest water, either way)
        let from_water = reeds.iter().map(|r| wet.iter().map(|w| (w.0 - r.0).abs().max((w.1 - r.1).abs())).min().unwrap()).collect::<Vec<_>>();
        let far = from_water.iter().filter(|d| **d > BY_WATER + REACH).count();
        assert_eq!(far, 0, "water {water}: {far} of {} cells of reeds are far from the water, the farthest {:?}", reeds.len(), from_water.iter().max());
    }
}

/// A lawn with a hill that has a hollow on it, and a hollow in the flat beside the hill.
fn two_hollows() -> Spec {
    let lawn = with(along(&[(-60.0, -40.0), (60.0, -40.0), (60.0, 40.0), (-60.0, 40.0)], 4.0, true), |g| g.reeds = 3);
    let touch = |x: f64, range: f64, amount: f64| (DVec3::new(x + 0.5, 0.5, 0.5), DVec3::new(range, 0.0, amount));
    Spec { pulls: vec![touch(-25.0, 34.0, 16.0), touch(-25.0, 16.0, -14.0), touch(30.0, 20.0, -10.0)], ..lawn }
}

/// The heights water's surface stands at over the cell `x`, `y`.
fn water_tops(_: &Spec, built: &crate::spec::Built, x: i32, y: i32) -> std::collections::BTreeSet<i32> {
    built.bricks.iter().zip(&built.shades).filter(|(b, s)| **s == WATER && b.min[0] <= x && x < b.min[0] + b.ext[0] && b.min[1] <= y && y < b.min[1] + b.ext[1]).map(|(b, _)| b.min[2] + b.ext[2]).collect()
}

/// The heights water's surface stands at over the places from `from` to `to` along x.
fn water_tops_along(built: &crate::spec::Built, from: f64, to: f64) -> std::collections::BTreeSet<i32> {
    let mut tops = std::collections::BTreeMap::new();
    for (b, _) in built.bricks.iter().zip(&built.shades).filter(|(b, s)| **s == WATER && (b.min[0] as f64) < to && (b.min[0] + b.ext[0]) as f64 > from) {
        for x in (b.min[0]..b.min[0] + b.ext[0]).filter(|x| (*x as f64 + 1.0) > from && (*x as f64) < to) {
            for y in b.min[1]..b.min[1] + b.ext[1] {
                let top = tops.entry((x, y)).or_insert(i32::MIN);
                *top = (*top).max(b.min[2] + b.ext[2]);
            }
        }
    }
    tops.into_values().collect()
}

#[test]
fn two_hollows_at_two_heights_hold_water_at_two_levels_and_a_stream_runs_down_between_them() {
    let (one, two) = (two_hollows(), with(two_hollows(), |g| g.raised = true));
    let (flat, stepped) = (build(&one).unwrap(), build(&two).unwrap());
    // one level: water only at the lawn's own, in the lower hollow
    // (a cell of water at a pond's very edge may be a cell lower, under the lip of its bank)
    let level = |tops: &std::collections::BTreeSet<i32>| { let (low, high) = (*tops.iter().next().unwrap(), *tops.iter().next_back().unwrap()); assert!(high - low <= 1, "a pond's water at {tops:?}"); high };
    assert_eq!(level(&water_tops_along(&flat, -100.0, 100.0)), -3);
    assert!(water_tops_along(&flat, -100.0, 5.0).is_empty());
    // two: the hollow on the hill holds water too, higher, and each pond is level
    let (upper, lower) = (water_tops_along(&stepped, -30.0, -20.0), water_tops_along(&stepped, 26.0, 34.0));
    assert_eq!(level(&lower), -3);
    let high = level(&upper);
    assert!(high >= 0, "the upper pond stands at {high}");
    // the stream: water all the way from one to the other, never rising on the way down, never over its banks
    let along: Vec<i32> = (-18..=22).map(|x| water_tops_along(&stepped, x as f64 + 0.25, x as f64 + 0.75).into_iter().max().unwrap_or_else(|| panic!("the stream is dry at {x}"))).collect();
    // (taken two cells apart: where it bends, the end of one reach lies beside the start of the next, and which is the higher at one x is by a cell either way)
    assert!(along.windows(3).all(|w| w[2] <= w[0]) && along[0] == high && *along.last().unwrap() == -3, "the stream's water, going down: {along:?}");
    assert!(along.iter().collect::<std::collections::BTreeSet<_>>().len() >= 4, "it falls in {along:?}: no steps");
    let mut worst: f64 = f64::MIN;
    for (b, _) in stepped.bricks.iter().zip(&stepped.shades).filter(|(b, s)| **s == WATER && b.min[0] > -12 && b.min[0] + b.ext[0] < 10) {
        for x in 0..b.ext[0] {
            for y in 0..b.ext[1] {
                let at = DVec3::new((b.min[0] + x) as f64 + 0.5, (b.min[1] + y) as f64 + 0.5, 0.5);
                worst = worst.max((b.min[2] + b.ext[2]) as f64 - crate::spec::grass_ground(&two, at));
            }
        }
    }
    assert!(worst <= 1.0, "the stream stands {worst} over the ground it was cut into");
    // narrow: a few cells of water across, where it runs along x
    let across = |x: i32| stepped.bricks.iter().zip(&stepped.shades).filter(|(b, s)| **s == WATER && b.min[0] <= x && x < b.min[0] + b.ext[0]).map(|(b, _)| (b.min[1], b.min[1] + b.ext[1])).fold((i32::MAX, i32::MIN), |(lo, hi), (a, b)| (lo.min(a), hi.max(b)));
    assert!((2..=9).contains(&(across(0).1 - across(0).0)), "the stream is {:?} across", across(0));
    // its bed is sand, and the same on any number of threads
    assert!(bricks_of(&stepped, &[SAND]).iter().filter(|p| p.x > -10.0 && p.x < 12.0).count() > 20);
    let many = crate::spec::build_with(&two, true, crate::par::Threads::forced(5)).unwrap();
    assert_eq!((&stepped.bricks, &stepped.shades), (&many.bricks, &many.shades));
    // one hollow in a flat lawn: two levels are the same bricks as one
    let single = Spec { pulls: two_hollows().pulls[2..].to_vec(), ..two_hollows() };
    let (a, b) = (build(&single).unwrap(), build(&with(single.clone(), |g| g.raised = true)).unwrap());
    assert_eq!((&a.bricks, &a.shades), (&b.bricks, &b.shades));
    // a hollow on a hill with no lower water to run to: a pond up there, and no stream
    let alone = build(&with(Spec { pulls: two_hollows().pulls[..2].to_vec(), ..two_hollows() }, |g| g.raised = true)).unwrap();
    assert!(!water_tops_along(&alone, -30.0, -20.0).is_empty() && water_tops_along(&alone, -8.0, 100.0).is_empty(), "{:?}", water_tops_along(&alone, -8.0, 100.0));
}

#[test]
fn a_pond_is_a_basin_as_deep_as_it_was_dug_with_water_down_to_its_bed() {
    let lawn = with(Spec { closed: true, ..along(&[(-40.0, -30.0), (40.0, -30.0), (40.0, 30.0), (-40.0, 30.0)], 4.0, true) }, |g| g.reeds = 0);
    for deep in [6.0, 10.0, 16.0] {
        let pond = build(&Spec { pulls: vec![(DVec3::new(0.5, 0.5, 0.5), DVec3::new(22.0, 0.0, -deep))], ..lawn.clone() }).unwrap();
        // the cells over the pond's middle, from the top down: which part each is
        let mut column: Vec<(i32, u8)> = pond.bricks.iter().zip(&pond.shades).filter(|(b, _)| b.min[0] <= 0 && 0 < b.min[0] + b.ext[0] && b.min[1] <= 0 && 0 < b.min[1] + b.ext[1]).flat_map(|(b, s)| (b.min[2]..b.min[2] + b.ext[2]).map(|z| (z, *s))).collect();
        column.sort();
        column.reverse();
        let water: Vec<i32> = column.iter().filter(|c| c.1 == WATER).map(|c| c.0).collect();
        // water from the level (3 below the lawn) down to within a cell or two of the dug depth, with nothing else in it
        assert_eq!(column[0], (-4, WATER), "dug {deep}: the top of {column:?}");
        let bottom = *water.last().unwrap();
        assert!(water.len() as i32 == -3 - bottom && (bottom as f64 + deep).abs() <= 2.0, "dug {deep}: water in {water:?}");
        // and under it the bed, at the dug depth: not soil under the surface, nor a slab of water on flat ground
        let under: Vec<(i32, u8)> = column.iter().filter(|c| c.0 < bottom).copied().collect();
        assert!(!under.is_empty() && under.iter().all(|c| matches!(c.1, BED | STONE)) && under.len() <= 4, "dug {deep}: under the water {under:?}");
    }
}


/// Lawns of every sort: sculpted and dry; with ponds at two levels, a stream and as many reeds as there can be; a strip of tall rough grass along a bent line, leaning hard.
fn lawns() -> Vec<(&'static str, Spec)> {
    let rough = with(Spec { rise: Some(14.0), pulls: vec![(DVec3::new(4.5, 2.5, 0.5), DVec3::new(18.0, 0.0, 14.0)), (DVec3::new(-20.5, 2.5, 0.5), DVec3::new(14.0, 0.0, -9.0))], ..along(&[(-40.0, 0.0), (0.0, 12.0), (40.0, -8.0)], 14.0, false) }, |g| (g.lean, g.thick, g.reeds) = (100, 100, 10));
    vec![("sculpted", sculpted()), ("two levels", with(two_hollows(), |g| (g.raised, g.reeds) = (true, 10))), ("rough", rough)]
}

/// The cells a build's bricks have between them, each with the number of the brick that has it; a sloped brick has every cell of its box.
fn cells_of(built: &crate::spec::Built) -> std::collections::HashMap<[i32; 3], usize> {
    let mut cells = std::collections::HashMap::new();
    for (n, b) in built.bricks.iter().enumerate() {
        for z in 0..b.ext[2] {
            for y in 0..b.ext[1] {
                for x in 0..b.ext[0] {
                    if let Some(other) = cells.insert([b.min[0] + x, b.min[1] + y, b.min[2] + z], n) {
                        panic!("bricks {:?} and {:?} are both in the cell {:?}", built.bricks[other], b, [b.min[0] + x, b.min[1] + y, b.min[2] + z]);
                    }
                }
            }
        }
    }
    cells
}

#[test]
fn no_two_bricks_of_a_lawn_share_a_cell_and_it_is_the_same_on_any_number_of_threads() {
    for (name, spec) in lawns() {
        let one = build_with(&spec, true, Threads::ONE).unwrap();
        // every brick a shape there is, no longer than a brick may be, and a part of the lawn
        assert!(one.bricks.len() == one.shades.len() && one.bricks.iter().all(|b| crate::shapes::shape_info(b.mask).is_some() && b.ext.iter().all(|e| *e >= 1 && *e <= spec.max_ext)), "{name}");
        assert!(one.shades.iter().all(|s| [TRUNK, SAND, BED, STONE, WATER, LEAF, LEAF_DARK, LEAF_LIGHT, CLIFF, ROCK, ROCK_DARK, ROCK_LIGHT, LEDGE, FOAM, REED_LEAF, REED_FOOT].contains(s)), "{name}");
        assert!(cells_of(&one).len() > 1000, "{name}");
        // exactly what it is: nothing to measure, and nothing amiss
        assert!(!one.unmeasured && one.error == 0.0 && (one.solid - one.bricks.iter().map(|b| b.volume()).sum::<f64>()).abs() < 1e-6, "{name}");
        for count in [2, 5, 16] {
            let many = build_with(&spec, true, Threads::forced(count)).unwrap();
            assert!(one.bricks == many.bricks && one.shades == many.shades, "{name}: other bricks on {count} threads");
        }
    }
}

/// A build's bricks tile by tile, less its water: a tile's, in the order they were laid.
fn by_tile(built: &crate::spec::Built) -> std::collections::BTreeMap<[i32; 2], Vec<(CellBrick, u8)>> {
    let mut tiles: std::collections::BTreeMap<[i32; 2], Vec<(CellBrick, u8)>> = std::collections::BTreeMap::new();
    for (b, s) in built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s != WATER) {
        tiles.entry([b.min[0].div_euclid(TILE), b.min[1].div_euclid(TILE)]).or_default().push((*b, *s));
    }
    tiles
}

#[test]
fn a_touch_changes_the_bricks_of_the_tiles_it_reaches_and_of_no_other() {
    // (a dry lawn: a pond's level is found from the whole of the ground, and reeds stand where the water is)
    let lawn = with(sculpted(), |g| g.water = 0);
    let (at, range) = (DVec3::new(-38.5, 20.5, 0.5), 14.0);
    let mut touched = lawn.clone();
    touched.pulls.push((at, DVec3::new(range, 0.0, 9.0)));
    let (before, after) = (by_tile(&build(&lawn).unwrap()), by_tile(&build(&touched).unwrap()));
    assert!(before.len() >= 20 && before.keys().eq(after.keys()), "{} tiles before and {} after", before.len(), after.len());
    // a tile is reached if the touch comes within a blade's reach of it (blades of the usual height lean under 7 cells)
    let reached = |tile: &[i32; 2]| (0..2).all(|k| at[k] + range + 7.0 > (tile[k] * TILE) as f64 && at[k] - range - 7.0 < ((tile[k] + 1) * TILE) as f64);
    let (mut same, mut changed) = (0, 0);
    for (tile, bricks) in &before {
        if reached(tile) {
            changed += (after[tile] != *bricks) as usize;
        } else {
            assert!(after[tile] == *bricks, "the tile {tile:?} changed, which the touch at {at} does not reach");
            same += 1;
        }
    }
    assert!(changed >= 1 && same >= before.len() * 2 / 3, "{changed} tiles changed and {same} did not, of {}", before.len());
}

#[test]
fn the_ground_can_be_asked_its_height_its_slope_and_its_water() {
    let spec = with(two_hollows(), |g| g.raised = true).snapped();
    let lawn = crate::spec::lawn(&spec).unwrap();
    let g = &lawn.ground;
    let at = |x: i32, y: i32| g.at(x, y).unwrap();
    // its height is the sculpted ground's, wherever no stream is cut
    for (x, y) in [(-50, -30), (-25, 0), (30, 0), (50, 30), (-45, 5)] {
        let here = crate::spec::grass_ground(&spec, DVec3::new(x as f64 + 0.5, y as f64 + 0.5, 0.5));
        assert!((at(x, y).height - here).abs() < 1e-9 && at(x, y).top == (here + SOIL_OVER).round() as i32, "at {x}, {y}: {:?}, sculpted {here}", at(x, y));
    }
    // flat lawn far from everything; uphill towards the hill's middle on its flank
    assert_eq!(g.slope(52, 32).unwrap(), DVec2::ZERO);
    let flank = g.slope(-45, 0).unwrap();
    assert!(flank.x > 0.3 && flank.y.abs() < 0.1, "the hill's west flank slopes {flank}");
    // water: the lower pond at the lawn's level, the upper higher, both ponds and not streams; none on the open lawn
    let (lower, upper) = (at(30, 0), at(-25, 0));
    assert!(lower.water == Some(-3) && !lower.stream && lower.skin == BED && lower.top < -3, "{lower:?}");
    assert!(upper.water.is_some_and(|level| level >= 0) && !upper.stream, "{upper:?}");
    assert!(at(50, 30).water.is_none() && at(50, 30).skin == TRUNK && at(50, 30).covered);
    // a stream between them: on the way down there is water that is a stream's, stepping down from the upper level to the lower
    let stream: Vec<Place> = (-12..=18).filter_map(|x| (-8..=8).map(|y| at(x, y)).find(|p| p.stream && p.water.is_some())).collect();
    assert!(stream.len() >= 25, "stream water at {} of 31 places across", stream.len());
    let levels: Vec<i32> = stream.iter().map(|p| p.water.unwrap()).collect();
    assert!(levels[0] > *levels.last().unwrap() && levels.iter().all(|l| *l >= -3 && *l <= upper.water.unwrap()), "{levels:?}");
    // beyond the table there is nothing to say; a cell past the lawn's edge is there, and not covered
    let (lo, hi) = g.cells();
    assert!(g.at(lo[0] - 1, 0).is_none() && g.at(hi[0], 0).is_none() && !at(lo[0], lo[1]).covered);
    // and the ground alone, made without the bricks, is the same ground
    let alone = crate::spec::lawn_ground(&spec).unwrap();
    assert!(alone.cells() == g.cells() && (lo[0]..hi[0]).all(|x| alone.at(x, 3) == g.at(x, 3)));
}

#[test]
fn a_lawn_knows_which_part_is_where_and_how_far_off_it_is() {
    for (name, spec) in lawns() {
        let spec = spec.snapped();
        let (lawn, built) = (crate::spec::lawn(&spec).unwrap(), build(&spec).unwrap());
        assert!(lawn.bricks == built.bricks && lawn.shades == built.shades, "{name}");
        // a place in each brick's box is of that brick's part, and if the brick is a box, inside the lawn
        for (b, shade) in built.bricks.iter().zip(&built.shades).step_by(7) {
            let within = DVec3::new(b.min[0] as f64 + 0.5, b.min[1] as f64 + 0.5, b.min[2] as f64 + 0.25);
            assert_eq!(lawn.part(within), Some(*shade), "{name}: the brick {b:?}");
            assert!(b.mask != CUBE || lawn.distance(within) < 0.0, "{name}: {within} is in {b:?} and {} from the lawn", lawn.distance(within));
        }
        // well over it there is nothing, and it is that far off or less
        let (lo, hi) = lawn.bounds();
        let above = DVec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, hi.z + 5.0);
        assert!(lawn.part(above).is_none() && lawn.distance(above) > 0.0 && lawn.distance(above) <= 5.0 + 1e-9, "{name}");
    }
}

/// A lawn `long` by `wide` with `touches` touches of the brush spread over it, each 10 to 25 in range.
fn sized(long: f64, wide: f64, touches: usize) -> Spec {
    let mut seed = 7u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) % 1000) as f64 / 1000.0
    };
    let spread = wide / 2.0;
    let half = long / 2.0 - spread;
    let pulls = (0..touches).map(|_| (DVec3::new((next() - 0.5) * (long - 20.0), (next() - 0.5) * (wide - 20.0), 2.0), DVec3::new(10.0 + next() * 15.0, 0.0, next() * 12.0 - 4.0))).collect();
    Spec { pulls, ..along(&[(-half, 0.0), (0.0, 0.0), (half, 0.0)], spread, false) }
}

/// A spec's lawn laid with `lawn` holding what is kept of it, and from nothing.
fn laid_from(lawn: &mut kept::Lawn, spec: &Spec, threads: Threads) -> Arc<Model> {
    let (lay, _) = crate::spec::tree_lay(spec, spec.points[0]).unwrap();
    Model::laid(lawn, &spec.grass, spec.points[0], spec.rise.unwrap(), spec.radius, &lay, spec.max_ext, threads)
}

fn fresh_of(spec: &Spec, threads: Threads) -> Arc<Model> {
    let (lay, _) = crate::spec::tree_lay(spec, spec.points[0]).unwrap();
    Model::fresh(&spec.grass, spec.points[0], spec.rise.unwrap(), spec.radius, &lay, spec.max_ext, threads)
}

/// What a touch costs on lawns of three sizes, built from nothing and from what was kept of the build before: run by name with `--release -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn where_a_touch_on_a_lawn_goes() {
    use std::time::Instant;
    for (name, long, wide, touches) in [("180 by 120", 180.0, 120.0, 24), ("300 by 240", 300.0, 240.0, 24), ("600 by 480", 600.0, 480.0, 24), ("600 by 480, 120 touches", 600.0, 480.0, 120)] {
        for levels in [1, 2] {
            let spec = with(sized(long, wide, touches), |g| g.raised = levels == 2).snapped();
            // one more touch, 20 in range, and the same lawn without it, turn about: each build is one touch's worth of change
            let mut touched = spec.clone();
            touched.pulls.push((DVec3::new(long / 4.0 + 0.5, wide / 5.0 + 0.5, 0.5), DVec3::new(20.0, 0.0, 7.0)));
            for threads in [Threads::available(), Threads::ONE] {
                let whole = (0..5).map(|_| { let at = Instant::now(); std::hint::black_box(fresh_of(&touched, threads)); at.elapsed() }).min().unwrap();
                let ground = (0..5).map(|_| { let (lay, _) = crate::spec::tree_lay(&touched, touched.points[0]).unwrap(); let at = Instant::now(); std::hint::black_box(Ground::new(&touched.grass, touched.points[0], touched.radius, &lay, threads)); at.elapsed() }).min().unwrap();
                let mut lawn = kept::Lawn::default();
                laid_from(&mut lawn, &spec, threads);
                let all = lawn.laid;
                let mut laid = 0;
                let kept = (0..10).map(|n| { let at = Instant::now(); let built = laid_from(&mut lawn, if n % 2 == 0 { &touched } else { &spec }, threads); let took = at.elapsed(); laid = lawn.laid; std::hint::black_box(built); took }).min().unwrap();
                // and through the whole of a build, as the editor asks for it
                build_with(&spec, true, threads).unwrap();
                let built = (0..10).map(|n| { let at = Instant::now(); std::hint::black_box(build_with(if n % 2 == 0 { &touched } else { &spec }, true, threads).unwrap().bricks.len()); at.elapsed() }).min().unwrap();
                println!("{name}, {levels} level(s), {} thread(s): from nothing {whole:?} (its ground {ground:?}); a touch with the last build kept {kept:?}, laying {laid} of {all} tiles; as a whole build {built:?}", threads.count());
            }
        }
    }
}

/// A number that stands for a build's bricks and their parts, in order.
///
/// A reed's leaf and foot are taken as the blades' [`LEAF`] and
/// [`LEAF_DARK`], the parts they were before reeds had colours of their own
/// (2026-11-19, [`REED_LEAF`]): that moved no brick, and taking them so
/// keeps every number pinned before it, which shows that it moved none.
fn print_of(built: &crate::spec::Built) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mut take = |v: i64| { h = (h ^ v as u64).wrapping_mul(0x100000001b3); };
    for (b, s) in built.bricks.iter().zip(&built.shades) {
        take(b.mask as i64);
        b.min.iter().chain(&b.ext).for_each(|v| take(*v as i64));
        take(match *s { REED_LEAF => LEAF, REED_FOOT => LEAF_DARK, s => s } as i64);
    }
    take(built.solid.to_bits() as i64);
    h
}

/// The room a build's bricks fill, cell by cell and part by part, with
/// each part's colour number (see [`crate::occupied`]): what [`print_of`]
/// holds, less how that room is cut into bricks.
fn shape_of(built: &crate::spec::Built) -> u64 {
    crate::occupied::digest(&built.bricks, &built.shades).1
}

/// The lawns [`the_lawns_are_the_bricks_they_were_with_cliffs_at_none_and_no_raised_ponds`]
/// (the edge's slope off) and
/// [`the_lawns_with_a_sloped_edge_are_the_bricks_they_were_when_it_came_in`]
/// (on) hold, each with whether its edge slopes.
const HELD_LAWNS: [(&str, bool); 14] = [
    ("sculpted", false), ("rough", false), ("two hollows", false), ("tall", false), ("closed", false),
    ("sculpted", true), ("two levels", true), ("rough", true), ("two hollows", true), ("tall", true), ("large, two levels", true), ("closed", true), ("a fall", true), ("steep hills", true),
];

fn held_lawn(name: &str, edge: bool) -> Spec {
    let spec = every_lawn().into_iter().find(|lawn| lawn.0 == name).unwrap().1;
    if edge { spec } else { with(spec, |g| g.edge = false) }
}

#[test]
#[ignore = "prints, checks nothing"]
fn shapes_of_the_held_lawns() {
    for (name, edge) in HELD_LAWNS {
        println!("        ({name:?}, {edge}, {:#x}),", shape_of(&build(&held_lawn(name, edge)).unwrap()));
    }
}

/// Each held lawn fills the room, cell for cell and colour for colour,
/// that it filled before alike neighbouring bricks were joined into one
/// (2026-11-21, `fit_volume::join`): its bricks were then pinned again,
/// and this is what shows that the joining moved nothing. Taken with the
/// joining turned off, on the code the brick prints were last taken on.
#[test]
fn the_held_lawns_fill_the_room_they_did_before_alike_bricks_were_joined() {
    let were: &[(&str, bool, u64)] = &[
        ("sculpted", false, 0xef88d6988c771eba),
        ("rough", false, 0x9d845aaa0c9888ba),
        ("two hollows", false, 0x87397a77f882182d),
        ("tall", false, 0x8c04f8efe773e852),
        ("closed", false, 0x749f12bde16102ee),
        ("sculpted", true, 0x3036b8ca0fc5be6f),
        ("two levels", true, 0x2317f3c062bafc1f),
        ("rough", true, 0xb7b0907aba2b0c81),
        ("two hollows", true, 0xe1daaf8e286367bb),
        ("tall", true, 0xa65153e86d393e21),
        ("large, two levels", true, 0x1773ddfe40ab07ef),
        ("closed", true, 0x9ca5a6b8f8095955),
        ("a fall", true, 0x10af55152b389b45),
        ("steep hills", true, 0x7787f982222fbb1),
    ];
    assert_eq!(were.len(), HELD_LAWNS.len());
    for &(name, edge, was) in were {
        assert_eq!(shape_of(&build(&held_lawn(name, edge)).unwrap()), was, "{name}, the edge's slope {}", if edge { "on" } else { "off" });
    }
}

/// Every sort of lawn the tests have, for comparing one way of building with another.
fn every_lawn() -> Vec<(String, Spec)> {
    let mut all: Vec<(String, Spec)> = lawns().into_iter().map(|(name, spec)| (name.to_string(), spec)).collect();
    all.push(("two hollows".into(), two_hollows()));
    all.push(("tall".into(), with(Spec { rise: Some(40.0), ..sized(120.0, 90.0, 12) }, |g| g.reeds = 5)));
    all.push(("large, two levels".into(), with(sized(300.0, 240.0, 40), |g| (g.raised, g.reeds, g.seed, g.water) = (true, 7, 5, 2))));
    all.push(("closed".into(), Spec { grass: Grass { reeds: 4, ..pinned() }, pulls: vec![(DVec3::new(0.5, 0.5, 0.5), DVec3::new(22.0, 0.0, -10.0))], ..along(&[(-40.0, -30.0), (40.0, -30.0), (40.0, 30.0), (-40.0, 30.0)], 4.0, true) }));
    // (and with cliffs: a fall, and hills steep enough for soil and for rock with ponds on and among them)
    all.push(("a fall".into(), fall()));
    // (and rough ground, raised and dug, with raised ponds: see `roughened`)
    all.push(("rugged".into(), with(sculpted(), |g| (g.rough, g.raised, g.cliffs) = (80, true, 2))));
    all.push(("steep hills".into(), Spec { grass: Grass { raised: true, reeds: 5, seed: 9, cliffs: 3, ..pinned() }, pulls: vec![touch(-28.0, 0.0, 26.0, 30.0, 0.0), touch(-28.0, 0.0, 9.0, -9.0, 0.0), touch(25.0, 2.0, 24.0, 16.0, 0.0), touch(25.0, -20.0, 14.0, -12.0, SHARP), touch(-2.0, 22.0, 12.0, 6.0, SHARP + FLATTENS)], ..along(&[(-60.0, -40.0), (60.0, -40.0), (60.0, 40.0), (-60.0, 40.0)], 4.0, true) }));
    all
}

use crate::spec::{FLATTENS, SHARP};

/// A touch of the brush at `x`, `y`, as a spec keeps it: `how` is 0 for a push, [`FLATTENS`] to flatten, and [`SHARP`] more for a sharp edge.
fn touch(x: f64, y: f64, range: f64, amount: f64, how: f64) -> (DVec3, DVec3) {
    (DVec3::new(x + 0.5, y + 0.5, 0.5), DVec3::new(range, how, amount))
}

/// A lawn 120 by 80 with a table 16 high in its west half, cut with a sharp edge so that its sides are cliffs; a hollow on the table near its east edge; and a hollow in the low ground to the east. Raised ponds are on and cliffs are at their middle setting, so the upper hollow's water goes over the cliff to the lower.
fn fall() -> Spec {
    Spec { grass: Grass { raised: true, reeds: 3, seed: 3, cliffs: 2, ..pinned() }, pulls: vec![touch(-31.0, 0.0, 30.0, 16.0, SHARP), touch(-18.0, 0.0, 9.0, -8.0, 0.0), touch(22.0, 2.0, 17.0, -9.0, 0.0)], ..along(&[(-60.0, -40.0), (60.0, -40.0), (60.0, 40.0), (-60.0, 40.0)], 4.0, true) }
}

/// The cells of a build that hold water, white water among them, and the stones that lie in it: a stone in the shallows where a stream comes into a pond may lie right across it, as one in a real stream does, and the water is no less one water for that.
fn wet_cells(built: &crate::spec::Built) -> std::collections::HashSet<[i32; 3]> {
    let mut cells = std::collections::HashSet::new();
    for (b, _) in built.bricks.iter().zip(&built.shades).filter(|(_, s)| matches!(**s, WATER | FOAM | STONE)) {
        for z in 0..b.ext[2] {
            for y in 0..b.ext[1] {
                for x in 0..b.ext[0] {
                    cells.insert([b.min[0] + x, b.min[1] + y, b.min[2] + z]);
                }
            }
        }
    }
    cells
}

/// The cells of water that can be reached from `from` through water, going from a cell to one that shares a face with it.
fn reached(wet: &std::collections::HashSet<[i32; 3]>, from: [i32; 3]) -> std::collections::HashSet<[i32; 3]> {
    let (mut seen, mut stack) = (std::collections::HashSet::from([from]), vec![from]);
    while let Some(c) = stack.pop() {
        for (axis, step) in [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)] {
            let mut n = c;
            n[axis] += step;
            if wet.contains(&n) && seen.insert(n) {
                stack.push(n);
            }
        }
    }
    seen
}

#[test]
fn no_grass_grows_on_a_cliff_and_past_the_second_threshold_it_is_rock() {
    for (name, spec) in every_lawn().into_iter().filter(|(name, _)| name == "a fall" || name == "steep hills") {
        // (with no reeds, which are green too and may hang a leaf over a rock by the water; and with the ground keeping its height to the outline, as the steepness below is the touches' own: a bank at the edge is held to its own slope, see `the_edge_of_a_landscape_slopes_down_to_the_floor`)
        let spec = with(spec, |g| (g.reeds, g.edge) = (0, false)).snapped();
        let (lawn, built) = (crate::spec::lawn(&spec).unwrap(), build(&spec).unwrap());
        let g = &lawn.ground;
        let (soil, rock) = STEEP[spec.grass.cliffs as usize - 1];
        let (lo, hi) = g.cells();
        // how steep the sculpted ground is at a cell, by the cells to each side, as the lawn has it before its edge is made to wander (by up to 15 parts in 100 either way)
        let steep = |x: i32, y: i32| {
            let at = |x: i32, y: i32| crate::spec::grass_ground(&spec, DVec3::new(x.clamp(lo[0], hi[0] - 1) as f64 + 0.5, y.clamp(lo[1], hi[1] - 1) as f64 + 0.5, 0.5));
            DVec2::new(at(x + 1, y) - at(x - 1, y), at(x, y + 1) - at(x, y - 1)).length() / 2.0
        };
        // the blades standing on each cell: the bricks of the greens whose foot is on the top of its soil (and not those that lean over it from a cell beside it)
        let mut blades: HashMap<[i32; 2], usize> = HashMap::new();
        for (b, _) in built.bricks.iter().zip(&built.shades).filter(|(b, s)| matches!(**s, LEAF | LEAF_DARK | LEAF_LIGHT) && g.at(b.min[0], b.min[1]).is_some_and(|place| place.top == b.min[2])) {
            *blades.entry([b.min[0], b.min[1]]).or_default() += 1;
        }
        // (and any green at all over a cell, for rock, which has none)
        let over: std::collections::HashSet<[i32; 2]> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| matches!(**s, LEAF | LEAF_DARK | LEAF_LIGHT)).map(|(b, _)| [b.min[0], b.min[1]]).collect();
        // what the column of soil under each cell is made of, and what is on top of it
        let mut columns: HashMap<[i32; 2], Vec<(i32, u8)>> = HashMap::new();
        for (b, s) in built.bricks.iter().zip(&built.shades).filter(|(b, s)| b.mask == CUBE && matches!(**s, TRUNK | CLIFF | ROCK | ROCK_DARK | ROCK_LIGHT | LEDGE | SAND | BED)) {
            for y in b.min[1]..b.min[1] + b.ext[1] {
                for x in b.min[0]..b.min[0] + b.ext[0] {
                    columns.entry([x, y]).or_default().push((b.min[2] + b.ext[2], *s));
                }
            }
        }
        let (mut grassy, mut bare, mut rocky, mut on_grass, mut on_bare) = (0, 0, 0, 0, 0);
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let place = g.at(x, y).unwrap();
                // (dry ground the lawn covers that is soil and not sand, and has no fall beside it: there the cliff is the ground's steepness and nothing else)
                if !place.covered || place.skin != TRUNK || place.water.is_some() || place.stream {
                    continue;
                }
                let s = steep(x, y);
                // well past each threshold it is that, and well short of the first it is neither
                if s * 0.85 >= rock {
                    assert_eq!(place.cliff, 2, "{name}: the ground at {x}, {y} rises {s:.2} for each cell along, and is not rock");
                } else if s * 0.85 >= soil {
                    assert!(place.cliff >= 1, "{name}: the ground at {x}, {y} rises {s:.2} for each cell along, and is no cliff");
                } else if s * 1.15 < soil {
                    assert_eq!(place.cliff, 0, "{name}: the ground at {x}, {y} rises {s:.2} for each cell along, and is a cliff");
                }
                let here = blades.get(&[x, y]).copied().unwrap_or(0);
                // (up to the top of the soil: a reed's head over the cell is no part of its ground)
                let column: Vec<(i32, u8)> = columns.get(&[x, y]).unwrap_or_else(|| panic!("{name}: no soil at {x}, {y}")).iter().copied().filter(|c| c.0 <= place.top).collect();
                let top = column.iter().max().unwrap();
                match place.cliff {
                    2 => {
                        rocky += 1;
                        // rock all through, a ledge on top, and no grass standing on it
                        assert!(top.1 == LEDGE && column.iter().all(|c| matches!(c.1, ROCK | ROCK_DARK | ROCK_LIGHT | LEDGE)), "{name}: the rock at {x}, {y} is {column:?}");
                        assert!(!over.contains(&[x, y]), "{name}: grass on the rock at {x}, {y}, or over it");
                    }
                    1 => {
                        bare += 1;
                        on_bare += here;
                        assert!(column.iter().all(|c| matches!(c.1, TRUNK | CLIFF)), "{name}: the cliff of soil at {x}, {y} is {column:?}");
                    }
                    _ => {
                        // (ground with all its grass: short of where it begins to thin)
                        if s * 1.15 < 0.75 * soil {
                            grassy += 1;
                            on_grass += here;
                        }
                        assert!(column.iter().all(|c| c.1 == TRUNK), "{name}: the soil at {x}, {y} is {column:?}");
                    }
                }
            }
        }
        // both kinds of cliff are there, in both tones and all the greys; and a cliff of soil has the odd tuft: a quarter of the blades level ground has, or fewer (one tuft in fourteen is kept, and the cells are a hundred or two, so the share is rough)
        assert!(rocky > 60 && bare > 60 && grassy > 2000, "{name}: {rocky} cells of rock, {bare} of bare soil, {grassy} of grass");
        assert!(on_bare * grassy * 4 <= on_grass * bare, "{name}: {on_bare} blades on {bare} cells of cliff, {on_grass} on {grassy} of grass");
        let count = |shades: &[u8]| built.shades.iter().filter(|s| shades.contains(s)).count();
        for shade in [CLIFF, ROCK, LEDGE] {
            assert!(count(&[shade]) > 3, "{name}: no bricks of part {shade}");
        }
        // (the rock in more greys than one: which beds are darker and which paler goes by the seed, and a low face may have none of one)
        assert!(count(&[ROCK_DARK, ROCK_LIGHT]) > 3, "{name}: the rock is all one grey");
        // rock is in large bricks: beds joined along the face, some cells in each
        let rock_bricks: Vec<&CellBrick> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| matches!(**s, ROCK | ROCK_DARK | ROCK_LIGHT)).map(|(b, _)| b).collect();
        let cells: i32 = rock_bricks.iter().map(|b| b.ext[0] * b.ext[1] * b.ext[2]).sum();
        assert!(cells >= rock_bricks.len() as i32 * 3, "{name}: {cells} cells of rock in {} bricks", rock_bricks.len());
        // and with cliffs at none there is none of it, on the same ground
        let plain = build(&with(spec.clone(), |g| g.cliffs = 0)).unwrap();
        assert!(!plain.shades.iter().any(|s| matches!(*s, CLIFF | ROCK | ROCK_DARK | ROCK_LIGHT | LEDGE)) || name == "a fall", "{name}: cliffs at none, and there is rock");
    }
}

#[test]
fn a_brush_with_a_sharp_edge_makes_ground_steep_enough_for_rock_and_the_easing_brush_does_not_at_the_same_height() {
    let at = |touches: &[Sculpt], x: f64| ground(touches, DVec3::new(x, 0.0, 0.0));
    let steepest = |touch: Sculpt| (0..400).map(|n| (at(&[touch], n as f64 * 0.1) - at(&[touch], n as f64 * 0.1 + 0.1)).abs() / 0.1).fold(0.0, f64::max);
    let (soil, rock) = STEEP[1];
    let push = Sculpt { at: DVec3::ZERO, range: 30.0, amount: 12.0, flatten: false, sharp: false };
    // a hill 12 high from a brush 30 in range is 32 degrees at its steepest: grass all over
    assert!(steepest(push) < 0.75 * soil, "{}", steepest(push));
    // the same push with a sharp edge: level on top out to four fifths of its range, and past the angle for rock in the band beyond
    let table = Sculpt { sharp: true, ..push };
    assert!((at(&[table], 0.0) - 12.0).abs() < 1e-9 && (at(&[table], 23.9) - 12.0).abs() < 1e-9 && at(&[table], 30.0) == 0.0 && steepest(table) > rock, "{}", steepest(table));
    // a pit, and a terrace cut into a hill, likewise
    assert!(steepest(Sculpt { amount: -12.0, ..table }) > rock && (at(&[Sculpt { amount: -12.0, ..table }], 5.0) + 12.0).abs() < 1e-9);
    let hill = Sculpt { range: 60.0, amount: 30.0, ..push };
    let terrace = Sculpt { at: DVec3::new(20.0, 0.0, 0.0), range: 15.0, amount: 4.0, flatten: true, sharp: true };
    assert!((at(&[hill, terrace], 20.0) - 4.0).abs() < 1e-9 && (at(&[hill, terrace], 31.0) - 4.0).abs() < 1e-9 && at(&[hill, terrace], 36.0) == at(&[hill], 36.0));
    // and as a form keeps a touch: 0 and 16 are what they were, 32 and 48 the same with a sharp edge
    let spec = Spec { pulls: vec![touch(0.0, 0.0, 30.0, 12.0, 0.0), touch(0.0, 0.0, 30.0, 3.0, FLATTENS), touch(0.0, 0.0, 30.0, 12.0, SHARP), touch(0.0, 0.0, 30.0, 3.0, SHARP + FLATTENS)], ..along(&[(-40.0, 0.0), (40.0, 0.0)], 40.0, false) };
    let (lay, _) = crate::spec::tree_lay(&spec, spec.points[0]).unwrap();
    assert_eq!(lay.mounds.iter().map(|t| (t.flatten, t.sharp)).collect::<Vec<_>>(), [(false, false), (true, false), (false, true), (true, true)]);
}

#[test]
fn a_pond_above_a_cliff_above_a_pond_is_joined_by_falling_water_and_on_a_gentle_slope_by_a_stream() {
    let spec = fall().snapped();
    let (lawn, built) = (crate::spec::lawn(&spec).unwrap(), build(&spec).unwrap());
    let g = &lawn.ground;
    let wet = wet_cells(&built);
    // the upper pond on the table and the lower in the low ground, each level, the upper well above the lower
    let (upper, lower) = (g.at(-18, 0).unwrap().water.expect("no water in the hollow on the table"), g.at(22, 2).unwrap().water.expect("no water in the low hollow"));
    assert!(upper >= lower + 10 && upper - g.at(-18, 0).unwrap().top >= 3, "the upper pond stands at {upper} and the lower at {lower}");
    // one piece of water from the one to the other, cell to cell through faces: the stream out through the lip, the fall down the face, the stream to the pool
    let from_upper = reached(&wet, [-18, 0, upper - 1]);
    // (most of the lower pond's top layer of water: a stone or a reed may stand in a cell of it)
    let pool = |cells: &std::collections::HashSet<[i32; 3]>| cells.iter().filter(|c| c[2] == lower - 1 && c[0] > 12).count();
    assert!(pool(&wet) > 100 && pool(&from_upper) == pool(&wet), "the water of the upper pond does not reach the lower: {} of its {} cells, and down to {:?}", pool(&from_upper), pool(&wet), from_upper.iter().map(|c| c[2]).min());
    // the fall: somewhere on the way, water standing in one cell's column over most of the drop, where the ground says water comes down
    let falls: Vec<(i32, i32, Place)> = (-8..=20).flat_map(|x| (-8..=8).map(move |y| (x, y))).filter_map(|(x, y)| g.at(x, y).filter(|p| p.falls_from.is_some()).map(|p| (x, y, p))).collect();
    let tallest = falls.iter().map(|(_, _, p)| p.falls_from.unwrap() - p.water.unwrap()).max().unwrap_or(0);
    assert!(tallest >= 3, "the water comes down {tallest} cells at the most in one place");
    let (x, y, place) = falls.iter().max_by_key(|(_, _, p)| p.falls_from.unwrap() - p.water.unwrap()).unwrap();
    assert!((place.top..place.falls_from.unwrap()).all(|z| wet.contains(&[*x, *y, z])), "the fall at {x}, {y} is not water from {} up to {}", place.top, place.falls_from.unwrap());
    // a notch in the lip: the stream's water where the table's edge was, well below the table's top
    assert!((-9..=-5).all(|x| (-4..=4).any(|y| g.at(x, y).is_some_and(|p| p.stream && p.water == Some(upper) && p.top < 16))), "no channel through the lip of the table");
    // rock behind and beside it, and white water where it lands, lying in the water's top cell
    assert!(falls.iter().filter(|(_, _, p)| p.falls_from.unwrap() - p.water.unwrap() >= 2).all(|(_, _, p)| p.cliff == 2), "a fall with no rock under it");
    assert!(falls.iter().all(|(x, y, _)| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(dx, dy)| g.at(x + dx, y + dy).is_some_and(|beside| beside.water.is_some() || beside.cliff == 2 || beside.skin == SAND))), "grass or soil beside the fall");
    let white: Vec<DVec3> = bricks_of(&built, &[FOAM]);
    assert!(white.len() >= 2 && white.iter().all(|p| p.z < (lower + 4) as f64 && p.x > -6.0), "white water at {white:?}");
    // The same two ponds on a gentle hill (27 degrees at its steepest): a stream, with no fall in it and no white water. It is one piece of water too.
    let gentle = Spec { pulls: vec![touch(-25.0, 0.0, 44.0, 14.0, 0.0), touch(-25.0, 0.0, 14.0, -10.0, 0.0), touch(32.0, 2.0, 17.0, -9.0, 0.0)], ..spec.clone() }.snapped();
    let (lawn, built) = (crate::spec::lawn(&gentle).unwrap(), build(&gentle).unwrap());
    let g = &lawn.ground;
    let (lo, hi) = g.cells();
    let (upper, lower) = (g.at(-25, 0).unwrap().water.expect("no water in the hollow on the hill"), g.at(32, 2).unwrap().water.expect("no water in the low hollow"));
    assert!(upper > lower + 3);
    let (wet, pool) = (wet_cells(&built), |cells: &std::collections::HashSet<[i32; 3]>| cells.iter().filter(|c| c[2] == lower - 1 && c[0] > 22).count());
    assert!(pool(&wet) > 100 && pool(&reached(&wet, [-25, 0, upper - 1])) == pool(&wet), "the stream is broken");
    let drops: Vec<i32> = (lo[0]..hi[0]).flat_map(|x| (lo[1]..hi[1]).map(move |y| (x, y))).filter_map(|(x, y)| g.at(x, y)).filter_map(|p| Some(p.falls_from? - p.water?)).collect();
    assert!(!drops.is_empty() && drops.iter().all(|d| *d < 2), "on a gentle slope the water comes down {:?} cells at a step", drops.iter().max());
    assert!(bricks_of(&built, &[FOAM]).is_empty() && (lo[0]..hi[0]).all(|x| (lo[1]..hi[1]).all(|y| g.at(x, y).unwrap().cliff == 0)));
    // and with raised ponds off, on the ground with the cliff: no water up on the table, and none coming down
    let off = build(&with(spec.clone(), |g| g.raised = false)).unwrap();
    assert!(wet_cells(&off).iter().all(|c| c[2] < 0) && bricks_of(&off, &[FOAM]).is_empty());
}

#[test]
fn two_raised_ponds_at_different_heights_hold_water_at_different_heights() {
    // two hills, one twice as high as the other, each with a hollow in its top, and a hollow in the low ground between them
    let lawn = Spec { grass: Grass { raised: true, reeds: 0, seed: 4, ..pinned() }, pulls: vec![touch(-38.0, 0.0, 30.0, 26.0, 0.0), touch(-38.0, 0.0, 12.0, -18.0, 0.0), touch(38.0, 0.0, 30.0, 13.0, 0.0), touch(38.0, 0.0, 12.0, -15.0, 0.0), touch(0.0, 22.0, 14.0, -8.0, 0.0)], ..along(&[(-75.0, -40.0), (75.0, -40.0), (75.0, 40.0), (-75.0, 40.0)], 4.0, true) };
    let built = build(&lawn).unwrap();
    let level = |tops: &std::collections::BTreeSet<i32>| *tops.iter().next_back().unwrap_or_else(|| panic!("a hollow is dry"));
    // (the water over the middle of each hollow)
    let top_at = |x: i32, y: i32| level(&water_tops(&Spec::snapped(&lawn), &built, x, y));
    let (high, low, ground) = (top_at(-38, 0), top_at(38, 0), top_at(0, 22));
    // each as far below its own rim as the lowest is below the lawn: the high one about 13 above the low one, as its hill is
    assert!(ground == -3 && low >= 4 && high >= low + 8, "the ponds stand at {high}, {low} and {ground}");
    // and each is deep: water for several cells down, where at the lowest raised pond's level the higher hollow held none
    let g = crate::spec::lawn_ground(&lawn).unwrap();
    for (x, at) in [(-38, high), (38, low)] {
        let place = g.at(x, 0).unwrap();
        assert!(place.water == Some(at) && at - place.top >= 3, "the pond at {x} is {} deep", at - place.top);
    }
}


#[test]
#[ignore = "prints, checks nothing"]
fn prints_of_every_lawn() {
    for (name, spec) in every_lawn() {
        println!("PRINT {name}: {:#x}, the edge's slope off {:#x}", print_of(&build(&spec).unwrap()), print_of(&build(&with(spec.clone(), |g| g.edge = false)).unwrap()));
    }
}

/// Whether two grounds are the same in every number of every cell.
fn same_ground(a: &Ground, b: &Ground) -> bool {
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<u64>>();
    (a.lo, a.n, a.watered) == (b.lo, b.n, b.watered) && bits(&a.high) == bits(&b.high) && a.top == b.top && a.level == b.level && a.skin == b.skin && a.flags == b.flags && a.stone.iter().map(|x| x.to_bits()).eq(b.stone.iter().map(|x| x.to_bits()))
}

/// A lawn's touches as they might come and go: one at a time (or, of many, a few at a time after the first six), then one taken out of the middle, one changed where it stands, one moved, two made in the other order, a new one put in among the others, all gone, and all back.
fn comings_and_goings(all: &[(DVec3, DVec3)]) -> Vec<Vec<(DVec3, DVec3)>> {
    let mut steps: Vec<Vec<(DVec3, DVec3)>> = vec![Vec::new()];
    let mut n = 0;
    while n < all.len() {
        n = (n + if n < 6 { 1 } else { 7 }).min(all.len());
        steps.push(all[..n].to_vec());
    }
    if all.len() >= 2 {
        let middle = all.len() / 2;
        let mut less = all.to_vec();
        less.remove(middle);
        steps.push(less.clone());
        let mut changed = all.to_vec();
        changed[middle].1.z -= 5.0;
        steps.push(changed.clone());
        changed[middle].1.x += 6.0;
        steps.push(changed.clone());
        changed[0].0 += DVec3::new(9.0, -4.0, 0.0);
        steps.push(changed.clone());
        changed.swap(0, middle);
        steps.push(changed.clone());
        // (flattened, among the others)
        changed.insert(1, (all[0].0 + DVec3::new(3.0, 2.0, 0.0), DVec3::new(14.0, 1.0, 2.0)));
        steps.push(changed);
        steps.push(less);
    }
    steps.push(Vec::new());
    steps.push(all.to_vec());
    steps
}

#[test]
fn a_lawn_built_touch_by_touch_from_what_was_kept_is_the_lawn_built_whole() {
    for (name, spec) in every_lawn() {
        let spec = spec.snapped();
        let mut lawn = kept::Lawn::default();
        let mut reused = 0;
        let step = |lawn: &mut kept::Lawn, now: &Spec, what: &str, k: usize| {
            let threads = [Threads::ONE, Threads::forced(3), Threads::available()][k % 3];
            let (from_kept, whole) = (laid_from(lawn, now, threads), fresh_of(now, Threads::ONE));
            assert!(from_kept.bricks == whole.bricks, "{name}, {what} {k}: other bricks from what was kept ({} and {})", from_kept.bricks.len(), whole.bricks.len());
            assert!(from_kept.shades == whole.shades && from_kept.volume.to_bits() == whole.volume.to_bits() && from_kept.bounds() == whole.bounds(), "{name}, {what} {k}: other parts, volume or box");
            assert!(same_ground(&from_kept.ground, &whole.ground), "{name}, {what} {k}: another ground");
            lawn.laid
        };
        let count = (laid_from(&mut kept::Lawn::default(), &spec, Threads::ONE).ground.n[0] / TILE as usize + 2) * (fresh_of(&spec, Threads::ONE).ground.n[1] / TILE as usize + 2);
        let steps = comings_and_goings(&spec.pulls).len();
        for (k, pulls) in comings_and_goings(&spec.pulls).into_iter().enumerate() {
            reused += (step(&mut lawn, &Spec { pulls, ..spec.clone() }, "touches", k) * 2 <= count) as usize;
        }
        // its settings: thicker, leaning, taller, more reeds and none, shorter bricks, and back to what it was; a touch after each
        let settings = [
            with(spec.clone(), |g| g.thick = 90),
            with(spec.clone(), |g| g.lean = 80),
            Spec { rise: Some(spec.rise.unwrap() + 3.0), ..spec.clone() },
            with(spec.clone(), |g| g.reeds = 10),
            with(spec.clone(), |g| g.reeds = 0),
            Spec { max_ext: 6, ..spec.clone() },
            spec.clone(),
        ];
        for (k, now) in settings.iter().enumerate() {
            step(&mut lawn, now, "settings", k);
            let mut touched = now.clone();
            touched.pulls.push((spec.points[0] + DVec3::new(7.0, 3.0, 0.0), DVec3::new(9.0, 0.0, -6.0)));
            step(&mut lawn, &touched, "a touch after settings", k);
        }
        // (and what was kept was used: most steps laid half the tiles or fewer. Fewer than half, until a stand of reeds
        // became blades leaning several cells out (2026-11-18): the closed lawn's pond is where four tiles meet, and a touch
        // on it now lays those four and their neighbours, 10 of 20, where the bulrushes it had kept it under half.)
        // (but for the tall grass, 40 high on a lawn 120 by 90: a blade there reaches 35 cells, so a tile is laid from most of the lawn and a touch anywhere reaches most tiles)
        // (and but for the closed lawn, whose one touch digs its pond: every step changes how deep it is, and so how far it grows, which lays it again whole, see `grass::banked`)
        assert!(reused * 3 >= steps || name == "tall" || name == "closed", "{name}: {reused} steps of {steps} laid fewer than half of {count} tiles");
    }
}

#[test]
fn a_touch_lays_the_tiles_it_reaches_and_works_out_the_ground_it_reaches() {
    for levels in [1, 2] {
        let spec = with(sized(300.0, 240.0, 24), |g| (g.raised, g.reeds) = (levels == 2, 5)).snapped();
        let mut lawn = kept::Lawn::default();
        let first = laid_from(&mut lawn, &spec, Threads::available());
        let all = lawn.laid;
        assert!(all >= 80 && all == lawn.tiles.len(), "{all} tiles laid of {}", lawn.tiles.len());
        // the same again: the lawn that was built, and nothing laid
        let again = laid_from(&mut lawn, &spec, Threads::available());
        assert!(Arc::ptr_eq(&first, &again) && lawn.laid == 0);
        drop((first, again));
        // a touch 14 in range, on dry ground: the tiles within its range and a blade's reach of it, nine at the most
        let mut touched = spec.clone();
        touched.pulls.push((DVec3::new(-100.5, 60.5, 0.5), DVec3::new(14.0, 0.0, 6.0)));
        laid_from(&mut lawn, &touched, Threads::available());
        assert!((1..=9).contains(&lawn.laid), "{levels} level(s): a touch laid {} of {all} tiles", lawn.laid);
        // taken away again: the same few
        laid_from(&mut lawn, &spec, Threads::available());
        assert!((1..=9).contains(&lawn.laid), "{levels} level(s): undoing a touch laid {} of {all} tiles", lawn.laid);
        // thicker grass: every tile that has grass, from the ground as it was
        laid_from(&mut lawn, &with(spec.clone(), |g| g.thick = 80), Threads::available());
        assert_eq!(lawn.laid, all);
    }
}

/// A tile is kept under the reeds over it as well as its ground: a reed
/// may come to fill other heights of the same cells, by a change to a
/// reed that it gives way to, far from the tile. That is rare enough that
/// no lawn here does it, so the reeds kept with a tile are changed by
/// hand, as if they had been other reeds, and the tile must be laid again.
#[test]
fn a_tile_kept_is_laid_again_when_the_reeds_over_it_are_others() {
    let spec = with(two_hollows(), |g| g.reeds = 10).snapped();
    let mut lawn = kept::Lawn::default();
    laid_from(&mut lawn, &spec, Threads::ONE);
    let (at, were) = lawn.tiles.iter().find(|(_, tile)| !tile.stems.is_empty()).map(|(at, tile)| (*at, tile.stems.clone())).expect("no tile has a reed over it");
    lawn.tiles.get_mut(&at).unwrap().stems[0].1[0].1 += 1;
    // (a touch far from that tile, so that the lawn is built again and that tile's ground is as it was)
    let far = DVec3::new(if at[0] < 0 { 50.5 } else { -50.5 }, if at[1] < 0 { 30.5 } else { -30.5 }, 0.5);
    let mut touched = spec.clone();
    touched.pulls.push((far, DVec3::new(5.0, 0.0, 1.0)));
    let built = laid_from(&mut lawn, &touched, Threads::ONE);
    assert!(lawn.tiles[&at].stems == were, "the tile at {at:?} was kept, though it was laid from other reeds");
    assert!(built.bricks == fresh_of(&touched, Threads::ONE).bricks);
}

/// Every lawn the tests have with cliffs at none and its water at one
/// level is the bricks it was before there were cliffs, raised ponds at
/// heights of their own or anything kept between builds: the numbers are
/// those of the lawns as `main` built them at 63b2fd6. Two of them have
/// ground steep enough for a cliff ("rough" rises 1.2 for each cell
/// along, and "tall" 1.1), and one a hollow on a hill that would be a
/// raised pond ("two hollows"). The lawns with raised ponds are not
/// here: their streams are narrower than they were and each pond has its
/// own level.
///
/// And with the edge's slope off, which a new lawn has on (2026-11-18).
/// The numbers were taken again on 2026-11-19, when the soil at the
/// outline came to reach down to the lawn's lowest brick (see
/// `deepest`): every lawn here has a hollow dug below its level, so each
/// has a wall at its outline down to that depth where it had a skin two
/// cells thick. Inside the outline nothing moved (see
/// `a_hollow_dug_below_the_waters_level_is_a_pond`). The same lawns with
/// the slope on are held to their bricks by
/// `the_lawns_with_a_sloped_edge_are_the_bricks_they_were_when_it_came_in`.
///
/// Both sets were taken again on 2026-11-20, when reeds came to stand
/// only within `BY_WATER` cells of water, and the grass to thin only
/// there: every lawn here with reeds had some in low ground away from its
/// water, near enough the water's level for one (see
/// `reeds_stand_only_by_water_when_the_water_stands_just_below_the_lawn`).
/// And again the same day, when the sand came to lie only within the
/// Shore width of water (`Grass::shore`, 4 for these): it lay wherever the
/// ground was within 1.2 cells over the water's level, water or none, so
/// a shallow dry hollow by that level was ringed with a beach, and a flat
/// by the water was sand as far as it ran. Of both lists, "rough", "a
/// fall" and "steep hills" are unchanged (see
/// `sand_lies_only_within_the_shore_width_of_water`).
#[test]
fn the_lawns_are_the_bricks_they_were_with_cliffs_at_none_and_no_raised_ponds() {
    // (all five have reeds, and their numbers were taken again when the reeds became small blades, 2026-11-18: lawns without reeds are as they were)
    let were = [("sculpted", 0x9bca34e9952153bdu64), ("rough", 0xb777a425225a5cb8), ("two hollows", 0x520875f9c43319fe), ("tall", 0x44c56dd7a9bdb3d2), ("closed", 0x526e6b707c46d721)];
    let lawns = every_lawn();
    for (name, was) in were {
        let spec = with(lawns.iter().find(|lawn| lawn.0 == name).unwrap().1.clone(), |g| g.edge = false);
        assert!(spec.grass.cliffs == 0 && !spec.grass.raised, "{name}");
        assert_eq!(print_of(&build(&spec).unwrap()), was, "{name}");
    }
}

/// The numbers [`prints_of_every_lawn`] gave for every lawn of the tests,
/// with the edge sloping down at the usual one in two, when the slope came
/// in (2026-11-18). Taken then, not checked against anything older: they
/// hold the slope to what it was when the user judged its pictures, so
/// that a change to it is seen and its numbers are taken again on purpose.
/// Taken again on 2026-11-19, when the slope came to go on past the
/// outline down to the lawn's lowest brick, a skirt round it (see
/// `deepest`): every lawn here has a hollow dug below its level. And
/// again later that day, when the slope grown past the outline became
/// ground the brush shapes like any other and water that would run off it
/// stopped standing (see `banked`); the same lawns with the slope off are
/// the bricks they were.
#[test]
fn the_lawns_with_a_sloped_edge_are_the_bricks_they_were_when_it_came_in() {
    let were = [("sculpted", 0x8a0ba9515e13759bu64), ("two levels", 0x223c559a8952e272), ("rough", 0xf97f042d549e4427), ("two hollows", 0x42bcd76cba33c7d3), ("tall", 0x5129d039300a5335), ("large, two levels", 0x709dbace5a1da7f6), ("closed", 0x56628d79e15ef11d), ("a fall", 0x589281888ed7da06), ("steep hills", 0x1a70f3aeb89e6875)];
    let lawns = every_lawn();
    for (name, was) in were {
        let spec = &lawns.iter().find(|lawn| lawn.0 == name).unwrap().1;
        assert!(spec.grass.edge && spec.grass.slope == USUAL_SLOPE, "{name}");
        assert_eq!(print_of(&build(spec).unwrap()), was, "{name}");
    }
}

#[test]
fn what_is_kept_of_lawns_is_bounded_and_safe_to_build_from_on_several_threads_at_once() {
    // more lawns than are kept, each built, touched and built again, on six threads at once, two of them the same lawn: each build is the lawn built whole
    let lawns: Vec<Spec> = (0..6).map(|n| with(sized(150.0, 100.0, 10), |g| (g.raised, g.reeds, g.seed) = (n % 2 == 0, 3, 40 + (n as u64).min(4))).snapped()).collect();
    std::thread::scope(|scope| {
        for spec in &lawns {
            scope.spawn(move || {
                for (k, pulls) in comings_and_goings(&spec.pulls).into_iter().enumerate() {
                    let now = Spec { pulls, ..spec.clone() };
                    let (built, whole) = (build(&now).unwrap(), fresh_of(&now, Threads::ONE));
                    assert!(built.bricks == whole.bricks && built.shades == whole.shades && built.solid.to_bits() == whole.volume.to_bits(), "step {k} of the lawn with seed {}", spec.grass.seed);
                    let (lawns, bytes) = kept::held();
                    assert!(lawns <= kept::MOST_LAWNS && bytes <= kept::MOST_BYTES, "{lawns} lawns kept, {bytes} bytes");
                }
            });
        }
    });
    // (something is kept, and a lawn this size is a few million bytes of it)
    let (count, bytes) = kept::held();
    assert!(count >= 1 && bytes > 100_000, "{count} lawns kept, {bytes} bytes");
}

/// Allowing for a machine busy with other things: a touch from what was kept is some tenth of a build from nothing, and is asked to be under half.
#[test]
fn a_touch_on_a_large_lawn_is_quicker_from_what_was_kept() {
    use std::time::Instant;
    let spec = sized(300.0, 240.0, 24).snapped();
    let mut touched = spec.clone();
    touched.pulls.push((DVec3::new(60.5, -40.5, 0.5), DVec3::new(18.0, 0.0, 7.0)));
    let whole = (0..4).map(|_| { let at = Instant::now(); std::hint::black_box(fresh_of(&touched, Threads::ONE)); at.elapsed() }).min().unwrap();
    let mut lawn = kept::Lawn::default();
    laid_from(&mut lawn, &spec, Threads::ONE);
    let kept = (0..8).map(|n| { let at = Instant::now(); std::hint::black_box(laid_from(&mut lawn, if n % 2 == 0 { &touched } else { &spec }, Threads::ONE)); at.elapsed() }).min().unwrap();
    assert!(kept * 2 < whole, "a touch took {kept:?} from what was kept and {whole:?} from nothing");
}

/// The lawn of the step 0 measurements (2026-11-20, `brickloft-notes/measure14`):
/// a landscape `long` by `wide` with square corners and every setting as
/// a new landscape has it (its height given, as a build takes it when it
/// is not), its edge sloped down to the floor. Dug below
/// the lawn's water anywhere, its whole sloped edge is the lawn's water
/// open to the edge, which drains (see `spill`).
fn as_measured(long: f64, wide: f64) -> Spec {
    let corners = [(-long / 2.0, -wide / 2.0), (long / 2.0, -wide / 2.0), (long / 2.0, wide / 2.0), (-long / 2.0, wide / 2.0)];
    Spec { form: Form::Landscape, points: corners.iter().map(|(x, y)| DVec3::new(x + 0.5, y + 0.5, 0.5)).collect(), closed: true, rise: Some(USUAL_SIZE.0), ..Spec::default() }.snapped()
}

/// The step 0 brush's first strokes on the 600 by 480 lawn, as the editor
/// keeps them: a dig 23.5 deep, which lowers the foot and drains the
/// sloped edge, and a hill.
fn brushed_as_measured() -> Spec {
    Spec { pulls: vec![touch(116.5, -88.5, 24.0, -23.5, 0.0), touch(-113.5, 25.5, 24.0, 27.0, 0.0)], ..as_measured(600.0, 480.0) }
}

/// The user, 2026-11-20: since the pond that spills at the edge came in, a
/// touch that dug deep on a lawn 600 by 480 took 2 to 5 seconds where it
/// had taken 0.14 to 0.66, and 18 to 21 on one 1000 by 800. Once the sloped
/// edge drained, every build after went through `spill`, and its list of
/// the cells it changed was searched a cell at a time, some 117,000 cells.
/// From what was kept, a dig as deep as the deepest is quick, and one that
/// is deeper, and so lowers the foot of every tile and lays them all, is
/// not much slower. Each the faster of two, so that a test run alongside
/// on the same cores does not count. Timed only where the build is
/// optimised.
#[test]
fn a_deep_touch_on_a_large_lawn_is_quick() {
    if cfg!(debug_assertions) {
        return;
    }
    let lawn = brushed_as_measured();
    let as_deep = Spec { pulls: [lawn.pulls.clone(), vec![touch(90.5, -6.5, 24.0, -23.0, 0.0)]].concat(), ..lawn.clone() };
    let deeper = Spec { pulls: [lawn.pulls.clone(), vec![touch(90.5, -6.5, 24.0, -26.0, 0.0)]].concat(), ..lawn.clone() };
    let mut kept = kept::Lawn::default();
    for (name, touched, most) in [("as deep", &as_deep, 0.5), ("deeper", &deeper, 1.5)] {
        laid_from(&mut kept, &lawn, Threads::available());
        let took = (0..2).map(|_| {
            let started = std::time::Instant::now();
            std::hint::black_box(laid_from(&mut kept, touched, Threads::available()));
            let took = started.elapsed().as_secs_f64();
            laid_from(&mut kept, &lawn, Threads::available());
            took
        }).fold(f64::INFINITY, f64::min);
        assert!(took < most, "a dig {name} took {took:.2} s");
    }
}

/// A touch far from the edge and from any water lays only the tiles it
/// reaches, and changes no other's bricks, on a lawn whose sloped edge
/// drains (so that `spill` works over the whole of it at every build).
#[test]
fn a_touch_far_from_the_edge_and_the_water_changes_only_the_tiles_it_reaches() {
    let lawn = brushed_as_measured();
    // (a hill 14 in range in the lawn's south-west, well clear of the two touches before and of the edge)
    let (at, range) = (DVec3::new(-180.5, -150.5, 0.5), 14.0);
    let touched = Spec { pulls: [lawn.pulls.clone(), vec![(at, DVec3::new(range, 0.0, 9.0))]].concat(), ..lawn.clone() };
    let mut kept = kept::Lawn::default();
    let before = laid_from(&mut kept, &lawn, Threads::available());
    let all = kept.laid;
    let after = laid_from(&mut kept, &touched, Threads::available());
    assert!((1..=9).contains(&kept.laid), "a touch laid {} of {all} tiles", kept.laid);
    // (and the bricks: those of the tiles out of its reach, a blade's reach of 7 past its range, are the very bricks they were)
    let tiles = |model: &Model| {
        let mut tiles: std::collections::BTreeMap<[i32; 2], Vec<(CellBrick, u8)>> = std::collections::BTreeMap::new();
        for (b, s) in model.bricks.iter().zip(&model.shades).filter(|(_, s)| **s != WATER) {
            tiles.entry([b.min[0].div_euclid(TILE), b.min[1].div_euclid(TILE)]).or_default().push((*b, *s));
        }
        tiles
    };
    let (before, after) = (tiles(&before), tiles(&after));
    assert!(before.keys().eq(after.keys()), "{} tiles before and {} after", before.len(), after.len());
    let reached = |tile: &[i32; 2]| (0..2).all(|k| at[k] + range + 7.0 > (tile[k] * TILE) as f64 && at[k] - range - 7.0 < ((tile[k] + 1) * TILE) as f64);
    let changed: Vec<&[i32; 2]> = before.keys().filter(|tile| after[*tile] != before[*tile]).collect();
    assert!(!changed.is_empty() && changed.iter().all(|tile| reached(tile)), "the tiles changed were {changed:?}, of {}", before.len());
}

/// A lawn `long` by `wide` with square corners and nothing done to it, as the editor makes one.
fn plain(long: f64, wide: f64) -> Spec {
    Spec { protrude: true, grass: Grass { reeds: 3, cliffs: 2, ..pinned() }, ..along(&[(-long / 2.0, -wide / 2.0), (long / 2.0, -wide / 2.0), (long / 2.0, wide / 2.0), (-long / 2.0, wide / 2.0)], 4.0, true) }
}

/// Not a test: landscapes of several seeds at three sizes, written as spec files to the folder named by `LAND_OUT`, to be drawn with the `form_picture` example. Run by name with `-- --ignored --nocapture`.
#[test]
#[ignore = "writes files to look at"]
fn landscapes_to_look_at() {
    let Some(out) = std::env::var_os("LAND_OUT") else { return };
    for (name, long, wide) in [("small", 80.0, 60.0), ("middling", 180.0, 120.0), ("large", 300.0, 240.0)] {
        for seed in 1..=10u64 {
            let lawn = land::settings(&plain(long, wide));
            let made = land::compose(&lawn, seed, None).unwrap();
            let spec = Spec { pulls: made.pulls.clone(), ..lawn };
            let ground = crate::spec::lawn_ground(&spec).unwrap();
            let plants = land::planting(&ground, seed, land::Density::all(60), land::Climate::Temperate);
            println!("LAND {name} {seed}: {} touches, {} ponds, fall {:?}, try {}, {} plants", made.pulls.len(), made.ponds, made.fall, made.tries, plants.len());
            std::fs::write(std::path::Path::new(&out).join(format!("{name}-{seed}.txt")), format!("[spec]
{}", crate::report::spec_text(&spec))).unwrap();
        }
    }
}

#[test]
fn a_landscape_from_a_seed_has_a_waterfall_ponds_at_several_heights_and_is_the_same_each_time() {
    for (name, long, wide, seeds) in [("small", 80.0, 60.0, 1..=8u64), ("middling", 180.0, 120.0, 1..=8), ("large", 300.0, 240.0, 1..=3)] {
        for seed in seeds {
            let lawn = land::settings(&plain(long, wide));
            let made = land::compose(&lawn, seed, None).unwrap();
            // always a fall, of six cells or more; touches within what a lawn takes; ponds by the rule (one for every 9,000 cells and one more, from two to six)
            let tall = made.fall.unwrap_or_else(|| panic!("{name}, seed {seed}: no waterfall after {} tries", made.tries + 1));
            // (the patch reaches four cells past its outline each way)
            let wanted = (((long + 8.0) * (wide + 8.0) / 9000.0).round() as usize + 1).clamp(2, 6);
            assert!(tall >= land::TALL && made.pulls.len() <= 240 && (2..=wanted).contains(&made.ponds), "{name}, seed {seed}: a fall of {tall}, {} touches, {} ponds of {wanted}", made.pulls.len(), made.ponds);
            // and it is there in the ground the touches make: water falling, rock under it, and water standing at two heights or more
            let spec = Spec { pulls: made.pulls.clone(), ..lawn.clone() }.snapped();
            let ground = crate::spec::lawn_ground(&spec).unwrap();
            let (lo, hi) = ground.cells();
            let places: Vec<Place> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter_map(|(x, y)| ground.at(x, y)).collect();
            assert_eq!(land::fall_of(&ground), Some(tall), "{name}, seed {seed}");
            assert!(places.iter().any(|p| p.falls_from.zip(p.water).is_some_and(|(from, level)| from - level >= 2) && p.cliff == 2), "{name}, seed {seed}: no rock under the fall");
            let levels: std::collections::BTreeSet<i32> = places.iter().filter(|p| !p.stream).filter_map(|p| p.water).collect();
            assert!(levels.len() >= 2 && levels.iter().next_back().unwrap() - levels.iter().next().unwrap() >= land::TALL, "{name}, seed {seed}: ponds at {levels:?}");
            // hills as well as hollows: ground well above the lawn's level and well below it
            let (low, high) = places.iter().filter(|p| p.covered).fold((f64::MAX, f64::MIN), |(low, high), p| (low.min(p.height), high.max(p.height)));
            assert!(high >= 9.0 && low <= -5.0, "{name}, seed {seed}: the ground is from {low} to {high}");
            // the same seed is the same landscape, and another seed another
            assert_eq!(land::compose(&lawn, seed, None).unwrap(), made, "{name}, seed {seed}");
            assert!(land::compose(&lawn, seed + 100, None).unwrap().pulls != made.pulls);
            // whatever touches the lawn had, and whatever its other settings: only its outline and its water are read
            let other = with(Spec { pulls: vec![touch(3.0, 3.0, 9.0, 5.0, 0.0)], rise: Some(9.0), ..lawn.clone() }, |g| (g.thick, g.lean) = (90, 5));
            assert_eq!(land::compose(&other, seed, None).unwrap().pulls, made.pulls);
            if seed == 1 {
                // and built, it is the same bricks on one thread and on five
                let (one, five) = (build_with(&spec, true, Threads::ONE).unwrap(), build_with(&spec, true, Threads::forced(5)).unwrap());
                assert!(one.bricks == five.bricks && one.shades == five.shades && one.shades.contains(&FOAM), "{name}");
            }
        }
    }
    // a patch with no room for a fall is given touches all the same, and is said to have none; one that is no lawn at all is given nothing
    let tiny = land::compose(&plain(12.0, 12.0), 1, None).unwrap();
    assert!(tiny.fall.is_none() && !tiny.pulls.is_empty(), "{tiny:?}");
    // (A patch 20 across, 28 with its reach to each side, is the least that has one where the ground keeps its height to the outline.
    // Where it slopes down there at one in two, it is a patch 36 across: at 32 one seed in six has a fall, and at 28 none, since the table must stand a bank's width in from the outline, see `land::laid_out`.)
    assert!((1..=6).all(|seed| land::compose(&with(plain(20.0, 20.0), |g| g.edge = false), seed, None).unwrap().fall.is_some()));
    assert!((1..=6).all(|seed| land::compose(&plain(36.0, 36.0), seed, None).unwrap().fall.is_some()));
}

/// Given the way the view looks, the fall is composed facing it: uphill
/// (from its lower pond to its table) is that way, near it on the first
/// tries and round the patch on the last (docs/plan/plants.md §5.3.1).
/// And the same facing is the same landscape, which is what lets another
/// press of Randomize keep the view the first was made for.
#[test]
fn the_fall_faces_the_view_it_was_composed_for() {
    let lawn = land::settings(&plain(180.0, 120.0));
    let mut near = 0;
    let mut all = 0;
    for seed in 1..=10u64 {
        for facing in [0, 90, 200, 315] {
            let made = land::compose(&lawn, seed, Some(facing)).unwrap();
            assert!(made.fall.is_some(), "seed {seed} facing {facing}: no fall");
            // the table is the second touch and the lower pond the fourth (see `laid_out`)
            let way = (made.pulls[1].0 - made.pulls[3].0).truncate();
            let around = [0.0, 25.0, -25.0, 50.0, -50.0, 80.0, -80.0, 180.0, 130.0, -130.0][made.tries as usize];
            let off = (way.y.atan2(way.x).to_degrees() - (facing as f64 + around)).rem_euclid(360.0);
            assert!(off.min(360.0 - off) < 6.0, "seed {seed} facing {facing}: uphill is {:.0} degrees, after {} tries", way.y.atan2(way.x).to_degrees(), made.tries);
            assert_eq!(land::compose(&lawn, seed, Some(facing)).unwrap(), made);
            near += (made.tries <= 4) as usize;
            all += 1;
        }
    }
    // (most within 50 degrees of the view: the later tries are for a patch with room one way only)
    assert!(near * 4 >= all * 3, "{near} of {all} within 50 degrees");
}

#[test]
fn the_plants_of_a_landscape_stand_where_their_kind_grows_and_clear_of_one_another() {
    use crate::tree::Kind;
    for seed in 1..=5u64 {
        let lawn = land::settings(&plain(180.0, 120.0));
        let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
        let ground = crate::spec::lawn_ground(&spec).unwrap();
        let plants = land::planting(&ground, seed, land::Density::all(100), land::Climate::Temperate);
        let tree = |kind: Kind| kind.plant().category == crate::tree::Category::Tree;
        let trees: Vec<&land::Planted> = plants.iter().filter(|p| tree(p.kind)).collect();
        let kinds: std::collections::HashSet<u8> = plants.iter().map(|p| p.kind as u8).collect();
        assert!(plants.len() <= land::MOST_PLANTS && trees.len() >= 4 && plants.len() >= trees.len() + 4 && kinds.len() >= 5, "seed {seed}: {} plants, {} of them trees, of {} kinds", plants.len(), trees.len(), kinds.len());
        let highest = { let (lo, hi) = ground.cells(); (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter_map(|(x, y)| ground.at(x, y)).filter(|p| p.covered).map(|p| p.height).fold(1.0, f64::max) };
        // (a bracket is up a trunk, not on the ground: see `the_plants_of_each_climate_are_its_own_and_fungi_keep_to_their_trees`)
        for plant in plants.iter().filter(|p| p.lift == 0) {
            let place = ground.at(plant.cell[0], plant.cell[1]).unwrap();
            // on dry ground the lawn covers, that is no cliff and not steep, at the height of the soil there
            assert!(place.covered && place.water.is_none() && place.cliff == 0 && plant.top == place.top, "seed {seed}: {plant:?} stands on {place:?}");
            assert!(ground.slope(plant.cell[0], plant.cell[1]).unwrap().length() <= 0.45, "seed {seed}: {plant:?} on a slope");
            // no falling water within ten cells
            assert!((-9..=9).all(|dy| (-9..=9).all(|dx: i32| dx * dx + dy * dy > 81 || !ground.at(plant.cell[0] + dx, plant.cell[1] + dy).is_some_and(|p| p.falls_from.zip(p.water).is_some_and(|(from, level)| from - level >= 2)))), "seed {seed}: {plant:?} by a fall");
            // a size of its own, in range: a tree 40 to 130 tall, a bush or a flower under half that, a fungus its own few cells
            let fungus = plant.kind.plant().category == crate::tree::Category::Fungi;
            assert!(if tree(plant.kind) { (40.0..=130.0).contains(&plant.height) } else if fungus { (6.0..=14.0).contains(&plant.height) } else { (9.0..=40.0).contains(&plant.height) } && plant.spread >= 2.0, "seed {seed}: {plant:?}");
            // pines on the high ground, and no willow far from water
            if matches!(plant.kind, Kind::Pine | Kind::ScotsPine) {
                assert!(place.height > 0.5 * highest, "seed {seed}: {plant:?} at {} of {highest}", place.height);
            }
            if plant.kind == Kind::Willow {
                assert!((-8..=8).any(|dy| (-8..=8).any(|dx| ground.at(plant.cell[0] + dx, plant.cell[1] + dy).is_some_and(|p| p.water.is_some()))), "seed {seed}: {plant:?} far from water");
            }
        }
        // trunks apart: no two trees nearer than four fifths of their two spreads, so crowns overlap by a fifth at the most; and no two plants in one place
        let grounded: Vec<&land::Planted> = plants.iter().filter(|p| p.lift == 0).collect();
        for (n, a) in grounded.iter().enumerate() {
            for b in &grounded[n + 1..] {
                let far = DVec2::new((a.cell[0] - b.cell[0]) as f64, (a.cell[1] - b.cell[1]) as f64).length();
                assert!(far >= if tree(a.kind) && tree(b.kind) { 0.8 * (a.spread + b.spread) - 1.5 } else { 3.0 }, "seed {seed}: {a:?} and {b:?} are {far} apart");
            }
        }
        // each with a seed of its own; the same again from the same seed; fewer when thinner, and none at none
        assert!(plants.iter().map(|p| p.seed).collect::<std::collections::HashSet<_>>().len() == plants.len());
        assert_eq!(land::planting(&ground, seed, land::Density::all(100), land::Climate::Temperate), plants);
        assert!(land::planting(&ground, seed, land::Density::all(25), land::Climate::Temperate).len() < plants.len() && land::planting(&ground, seed, land::Density::all(0), land::Climate::Temperate).is_empty());
    }
}

/// A lawn 120 by 80 inside a square outline, raised `high` all over by one
/// flattening touch: a slab, which with its edge sloped is a table with a
/// bank all round.
fn slab(high: f64) -> Spec {
    Spec { protrude: true, grass: Grass { reeds: 0, cliffs: 2, water: 3, ..pinned() }, pulls: vec![touch(0.0, 0.0, 300.0, high, FLATTENS)], ..along(&[(-60.0, -40.0), (60.0, -40.0), (60.0, 40.0), (-60.0, 40.0)], 4.0, true) }
}

/// How far the middle of cell `(x, y)` is inside the outline of the lawn `spec` ([`inside`]), and the touches' own height there.
fn far_and_raw(spec: &Spec, x: i32, y: i32) -> (f64, f64) {
    let foot = spec.points[0];
    let (lay, _) = crate::spec::tree_lay(spec, foot).unwrap();
    let stand = DVec3::new(foot.x, foot.y, foot.z.floor());
    let p = DVec3::new(x as f64 + 0.5 - stand.x, y as f64 + 0.5 - stand.y, 0.0);
    (inside(&Run::new(&lay), if lay.closed && spec.radius <= 0.5 { 0.0 } else { spec.radius }, lay.closed, p), crate::spec::grass_ground(spec, DVec3::new(x as f64 + 0.5, y as f64 + 0.5, foot.z)))
}

/// The user's request of 2026-11-18: a landscape's edge pinned to the
/// ground with a slope, so that it no longer hovers. On a slab raised 16
/// all over: at the outline the ground is the floor with the slope and
/// its full height without it; the bank is no steeper than set and runs
/// into the top with no crease; it is wider under higher ground; and the
/// soil at the outline reaches down to the floor, with grass on the bank.
#[test]
fn the_edge_of_a_landscape_slopes_down_to_the_floor() {
    let slope = USUAL_SLOPE as f64 / 100.0;
    let spec = slab(16.0).snapped();
    let (on, off) = (crate::spec::lawn_ground(&spec).unwrap(), crate::spec::lawn_ground(&with(spec.clone(), |g| g.edge = false)).unwrap());
    let (lo, hi) = on.cells();
    let cells: Vec<(i32, i32)> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).collect();
    let covered = |g: &Ground, x: i32, y: i32| g.at(x, y).is_some_and(|p| p.covered);
    // (the outermost cells the lawn covers: those with a cell beside them that it does not)
    let rim: Vec<(i32, i32)> = cells.iter().copied().filter(|&(x, y)| covered(&on, x, y) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| !covered(&on, x + dx, y + dy))).collect();
    assert!(rim.len() > 300, "{} cells round the outline", rim.len());
    for &(x, y) in &rim {
        let (a, b) = (on.at(x, y).unwrap(), off.at(x, y).unwrap());
        // with the slope, the floor: within a cell's slope of it, and the soil's top that of level ground; without, the full height
        assert!(a.height >= 0.0 && a.height <= slope && a.top == 2, "at {x}, {y} the ground is {} high and its soil's top {}", a.height, a.top);
        assert!(b.height == 16.0 && b.top == 18, "at {x}, {y} without the slope: {b:?}");
    }
    // without the slope the ground is the touches' own everywhere, to the bit
    assert!(cells.iter().all(|&(x, y)| off.at(x, y).unwrap().height.to_bits() == far_and_raw(&spec, x, y).1.to_bits()));
    // no steeper than set, from any cell to the next along x or along y
    let height = |g: &Ground, x: i32, y: i32| g.at(x, y).unwrap().height;
    let steepest = cells.iter().filter(|&&(x, y)| x + 1 < hi[0] && y + 1 < hi[1]).map(|&(x, y)| (height(&on, x + 1, y) - height(&on, x, y)).abs().max((height(&on, x, y + 1) - height(&on, x, y)).abs())).fold(0.0, f64::max);
    assert!(steepest <= slope + 1e-9, "the bank rises {steepest} for a cell along");
    // How wide the bank is along the middle row, from the outline in to
    // where the ground has its full height; and no crease where it meets
    // the top: the slope changes by a little from each cell to the next,
    // where taking the lower of the two heights outright changes it by
    // up to the whole slope at one cell. (The foot of the bank, two cells
    // and less from the outline, meets the floor outside it at an angle,
    // as a bank does.)
    let row = |g: &Ground| (lo[0]..hi[0]).filter(|x| covered(g, *x, 0)).map(|x| height(g, x, 0)).collect::<Vec<f64>>();
    let wide = |g: &Ground, top: f64| row(g).iter().take_while(|h| **h < top).count();
    let heights = row(&on);
    let bend = heights.windows(3).skip(2).take(60).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).fold(0.0, f64::max);
    assert!(bend < 0.1, "the slope changes by {bend} from one cell to the next");
    let low = crate::spec::lawn_ground(&slab(8.0).snapped()).unwrap();
    let (w16, w8) = (wide(&on, 16.0), wide(&low, 8.0));
    assert!(w16 as f64 >= 16.0 / slope && w16 as f64 <= (16.0 + KNEE) / slope + 1.0 && w8 < w16 && w8 as f64 >= 8.0 / slope, "a bank {w16} wide under ground 16 high, {w8} under ground 8 high");
    // at this slope no cliff on the bank, at any setting of Cliffs to 3; at one in one, bare soil where Cliffs is 3
    for cliffs in 1..=MOST_CLIFFS {
        let g = crate::spec::lawn_ground(&with(spec.clone(), |g| g.cliffs = cliffs)).unwrap();
        assert!(cells.iter().all(|&(x, y)| g.at(x, y).unwrap().cliff == 0), "a cliff on a bank of one in two, with cliffs at {cliffs}");
    }
    let steep = crate::spec::lawn_ground(&with(spec.clone(), |g| (g.cliffs, g.slope) = (3, 100))).unwrap();
    assert!(cells.iter().filter(|&&(x, y)| steep.at(x, y).unwrap().cliff == 1).count() > 200);
    // Built: the soil at the outline reaches down to the floor, and grass
    // grows on the bank about as thickly as on the top. (Without the slope
    // it was a skin two cells thick sixteen cells up, which is what looked
    // to be hovering; since 2026-11-19 it is a wall down to the floor,
    // the lawn's lowest brick, see `deepest`.)
    let (built, flat) = (build(&spec).unwrap(), build(&with(spec.clone(), |g| g.edge = false)).unwrap());
    let soil_at_floor = |built: &crate::spec::Built, x: i32, y: i32| built.bricks.iter().zip(&built.shades).any(|(b, s)| *s == TRUNK && b.min[2] <= 0 && b.min[2] + b.ext[2] > 0 && (b.min[0]..b.min[0] + b.ext[0]).contains(&x) && (b.min[1]..b.min[1] + b.ext[1]).contains(&y));
    assert!(rim.iter().all(|&(x, y)| soil_at_floor(&built, x, y)) && rim.iter().all(|&(x, y)| soil_at_floor(&flat, x, y)));
    let mut blades = [(0usize, 0usize); 2];
    for &(x, y) in cells.iter().filter(|&&(x, y)| covered(&on, x, y)) {
        let place = on.at(x, y).unwrap();
        let here = built.bricks.iter().zip(&built.shades).filter(|(b, s)| matches!(**s, LEAF | LEAF_DARK | LEAF_LIGHT) && b.min[0] == x && b.min[1] == y && b.min[2] == place.top).count();
        let k = (place.height < 15.5) as usize;
        blades[k] = (blades[k].0 + here, blades[k].1 + 1);
    }
    let thickness = |(blades, cells): (usize, usize)| blades as f64 / cells as f64;
    assert!(blades[1].1 > 3000 && thickness(blades[1]) > 0.7 * thickness(blades[0]), "{blades:?}: blades and cells, on the top and on the bank");
    // and the bricks: a bank is a few more than a wall, and nowhere near twice
    assert!(built.bricks.len() > flat.bricks.len() && built.bricks.len() < flat.bricks.len() * 3 / 2, "{} bricks with the slope, {} without", built.bricks.len(), flat.bricks.len());
}

/// Whether every cell of water on a ground is held in: each cell beside
/// it is the landscape's and is water too, or soil that stands as high as
/// the water's top. Where none is, the water would run off. How many cells
/// of a pond's water there are, if it is.
fn held_in(g: &Ground) -> Result<usize, String> {
    let (lo, hi) = g.cells();
    let mut wet = 0;
    for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))) {
        // (a pond's: a stream's water runs, stepping down its channel and lying on steep ground, see `Waters`)
        let Some(level) = g.at(x, y).unwrap().water.filter(|_| !g.at(x, y).unwrap().stream) else { continue };
        wet += 1;
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let Some(p) = g.at(x + dx, y + dy).filter(|p| p.covered) else { return Err(format!("water at {x}, {y} beside no ground")) };
            if p.water.is_none() && p.top < level {
                return Err(format!("water at {x}, {y} at {level} beside soil to {} at {}, {}", p.top, x + dx, y + dy));
            }
        }
    }
    Ok(wet)
}

/// No water stands on a bank, nor anywhere it would run off (since
/// 2026-11-19, when the slope at the edge came to go down past the outline
/// as ground like any other, see `grass::banked`): a pond dug against the
/// outline stands where the slope's soil holds it in, and with the slope
/// off its hollow is open at the outline, and its water stands at the
/// lowest point of its rim and falls over it (see `grass::spill`), held in
/// but where it falls. On landscapes from Randomize the water is held in,
/// and none of it is outside the outline.
#[test]
fn no_water_stands_on_the_bank_at_a_landscapes_edge() {
    let pond = Spec { pulls: vec![touch(56.0, 0.0, 20.0, -12.0, 0.0)], ..slab(0.0) }.snapped();
    let (on, off) = (crate::spec::lawn_ground(&pond).unwrap(), crate::spec::lawn_ground(&with(pond.clone(), |g| g.edge = false)).unwrap());
    let (wet_on, wet_off) = (held_in(&on).unwrap(), held_in(&off).unwrap());
    assert!(wet_on > 80, "{wet_on} wet cells with the slope, {wet_off} without");
    for (long, wide, seeds) in [(80.0, 60.0, 1..=4u64), (180.0, 120.0, 1..=4)] {
        for seed in seeds {
            let lawn = land::settings(&plain(long, wide));
            let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
            let g = crate::spec::lawn_ground(&spec).unwrap();
            held_in(&g).unwrap_or_else(|why| panic!("{long} by {wide}, seed {seed}: {why}"));
            let (lo, hi) = g.cells();
            for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y).unwrap().water.is_some()) {
                assert!(far_and_raw(&spec, x, y).0 >= 0.0, "{long} by {wide}, seed {seed}: water at {x}, {y} outside the outline");
            }
        }
    }
}

/// The user, 2026-11-19: "When landscape is pushed down, the lowest point
/// is what the landscape 'sits' on ... the 'edges' of the landscape are
/// still floating about the ground." A build rests on its lowest brick in
/// the game, so the edge must come down to it: on every lawn here, built,
/// the lowest brick of all is the foot of the edge, and the soil of every
/// cell at the outline reaches down to it. Lawns from Randomize, and by
/// hand a pond dug deep, a stream from a raised pond, a fall, raised ponds
/// on a hill, with the slope on and off.
#[test]
fn the_lowest_brick_of_a_landscape_is_the_foot_of_its_edge() {
    let mut lawns: Vec<(String, Spec)> = every_lawn();
    lawns.push(("a pond dug deep".into(), Spec { pulls: vec![touch(10.0, 0.0, 18.0, -22.0, 0.0)], ..slab(0.0) }));
    lawns.push(("a pond dug at the outline".into(), Spec { pulls: vec![touch(56.0, 0.0, 20.0, -12.0, 0.0)], ..slab(0.0) }));
    lawns.push(("a stream".into(), with(two_hollows(), |g| g.raised = true)));
    for (long, wide, seed) in [(80.0, 60.0, 1u64), (80.0, 60.0, 2), (180.0, 120.0, 1), (180.0, 120.0, 3), (180.0, 120.0, 5)] {
        let lawn = land::settings(&plain(long, wide));
        lawns.push((format!("Randomize {long} by {wide}, seed {seed}"), Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }));
    }
    for (name, spec) in lawns {
        for edge in [true, false] {
            let spec = with(spec.clone(), |g| g.edge = edge).snapped();
            let ground = crate::spec::lawn_ground(&spec).unwrap();
            let built = build(&spec).unwrap();
            let lowest = built.bricks.iter().map(|b| b.min[2]).min().unwrap();
            let foot = ground.foot().unwrap();
            assert_eq!(lowest, foot, "{name}, edge {edge}: the lowest brick is at {lowest}, the edge's foot at {foot}");
            // (dug ground below the lawn's level takes the foot down with it)
            let (lo, hi) = ground.cells();
            let deepest = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter_map(|(x, y)| ground.at(x, y)).filter(|p| p.covered).map(|p| p.height).fold(0.0, f64::min);
            assert!(foot as f64 <= spec.points[0].z.floor() + deepest, "{name}, edge {edge}: the foot at {foot} over ground {deepest} deep");
            let covered = |x: i32, y: i32| ground.at(x, y).is_some_and(|p| p.covered);
            let mut lowest_of: std::collections::HashMap<(i32, i32), i32> = std::collections::HashMap::new();
            for b in &built.bricks {
                for x in b.min[0]..b.min[0] + b.ext[0] {
                    for y in b.min[1]..b.min[1] + b.ext[1] {
                        let low = lowest_of.entry((x, y)).or_insert(i32::MAX);
                        *low = (*low).min(b.min[2]);
                    }
                }
            }
            let outline: Vec<(i32, i32)> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| covered(x, y) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| !covered(x + dx, y + dy))).collect();
            assert!(outline.len() > 100 && outline.iter().all(|at| lowest_of.get(at) == Some(&foot)), "{name}, edge {edge}: a cell at the outline does not reach the foot");
            // where the edge slopes, the skirt past the outline: no water on it, and no steeper than the slope
            if edge {
                let slope = spec.grass.slope as f64 / 100.0;
                for &(x, y) in &outline {
                    assert!(ground.at(x, y).unwrap().water.is_none(), "{name}: water at the foot of the skirt at {x}, {y}");
                }
                // (and the slope grown past the outline, as far as its foot is deep: no steeper than set where nothing is dug on it, which `the_edge_of_a_landscape_slopes_down_to_the_floor` holds the bank to; ground dug on it is as steep as it was dug)
                let skirt = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| covered(x, y) && far_and_raw(&spec, x, y).0 < 0.0).count();
                let deep = spec.points[0].z.floor() - foot as f64;
                assert!(deep == 0.0 || skirt > 100 && (ground.grown() - (deep + KNEE) / slope).abs() < 1e-9, "{name}: grown {} round a foot {deep} deep", ground.grown());
            }
        }
    }
}

/// A mound 14 high pushed up with the brush on a lawn 120 by 80, rough as `rough` says.
fn mound(rough: i32) -> Spec {
    with(Spec { pulls: vec![touch(0.0, 0.0, 26.0, 14.0, 0.0)], ..slab(0.0) }, |g| (g.rough, g.cliffs) = (rough, 0))
}

/// The tops of the soil along a row through the mound's middle, from its
/// middle out, and round a ring 12 from its middle.
fn profile(spec: &Spec) -> (Vec<i32>, Vec<i32>) {
    let g = crate::spec::lawn_ground(&spec.clone().snapped()).unwrap();
    let along = (0..26).map(|x| g.at(x, 0).unwrap().top).collect();
    let ring = (0..96).map(|k| { let a = TAU * k as f64 / 96.0; g.at((12.0 * a.cos()).floor() as i32, (12.0 * a.sin()).floor() as i32).unwrap().top }).collect();
    (along, ring)
}

/// The user, 2026-11-19: a mound pulled up was "an ugly 1x1x1 microbrick
/// diagonal staircase, which isn't rough and varied like real terrain."
/// Smooth, the mound's flank steps down a cell at a time with every step
/// of a width that changes slowly, and is the same all round. Rough, its
/// steps are of many heights and widths, with level terraces among them,
/// and it differs round the hill; the more so the rougher. Level ground
/// is left level, the same seed is the same ground and another seed
/// other ground, and the mound is still the mound: as high, as wide.
#[test]
fn rough_ground_is_terraced_and_varied_and_level_ground_stays_level() {
    let (smooth, round) = profile(&mound(0));
    // (a step is a change of the top from one cell to the next; its height, and how many cells it is from the step before)
    let steps = |tops: &[i32]| tops.windows(2).enumerate().filter(|(_, w)| w[0] != w[1]).map(|(i, w)| (i, (w[0] - w[1]).abs())).collect::<Vec<(usize, i32)>>();
    let heights = |tops: &[i32]| steps(tops).iter().map(|s| s.1).collect::<std::collections::BTreeSet<i32>>();
    let widths = |tops: &[i32]| steps(tops).windows(2).map(|w| w[1].0 - w[0].0).collect::<Vec<usize>>();
    let spread = |tops: &[i32]| *round_of(tops).iter().max().unwrap() - *round_of(tops).iter().min().unwrap();
    fn round_of(tops: &[i32]) -> Vec<i32> { tops.to_vec() }
    // smooth: steps of one cell only, and the ring all at one or two heights
    assert!(heights(&smooth).iter().all(|h| *h == 1), "smooth steps {:?}", steps(&smooth));
    assert!(spread(&round) <= 1, "smooth, round the ring {round:?}");
    for (rough, least) in [(40, 2), (100, 4)] {
        let (along, ring) = profile(&mound(rough));
        // steps two cells tall or more, and treads three cells wide or more, among the steps of one
        assert!(heights(&along).iter().any(|h| *h >= 2) && widths(&along).iter().any(|w| *w >= 3), "rough {rough}: steps {:?}", steps(&along));
        // the ring is no longer one height: the terraces' edges and the lumps wander round the hill
        assert!(spread(&ring) >= least, "rough {rough}: round the ring {ring:?}");
        // still the mound: its top within a few cells of the smooth one's, and level ground beyond it level
        assert!((along[0] - smooth[0]).abs() <= 4 && along[25] == smooth[25], "rough {rough}: {along:?} against {smooth:?}");
    }
    // level ground is untouched at any roughness: no touches at all is the same bricks rough or smooth
    let level = slab(0.0);
    assert_eq!(print_of(&build(&with(level.clone(), |g| g.rough = 100)).unwrap()), print_of(&build(&level).unwrap()));
    // the same seed the same ground, another seed other ground
    assert_eq!(profile(&mound(60)), profile(&mound(60)));
    assert_ne!(profile(&with(mound(60), |g| g.seed = 2)).1, profile(&mound(60)).1);
}

/// Rough ground keeps what smooth ground keeps: the bank at the edge no
/// steeper than its slope; no water on the bank; no raised pond made on a
/// rough hill that held none smooth; cliffs where the touches made the
/// ground steep and nowhere else; and a stroke of the brush still lays
/// only the tiles it reaches.
#[test]
fn rough_ground_keeps_the_bank_the_water_and_the_cliffs() {
    let slope = USUAL_SLOPE as f64 / 100.0;
    let spec = with(slab(16.0), |g| g.rough = 100).snapped();
    let g = crate::spec::lawn_ground(&spec).unwrap();
    let (lo, hi) = g.cells();
    // (on the bank, where it holds the ground under it: up to 24 cells in, 12 high, well under the lowest the rough top of the slab comes to; the top itself is rough)
    let height = |x: i32, y: i32| g.at(x, y).filter(|p| p.covered && far_and_raw(&spec, x, y).0 < 24.0).map(|p| p.height);
    let steepest = (lo[1]..hi[1] - 1).flat_map(|y| (lo[0]..hi[0] - 1).map(move |x| (x, y))).filter_map(|(x, y)| Some((height(x + 1, y)? - height(x, y)?).abs().max((height(x, y + 1)? - height(x, y)?).abs()))).fold(0.0, f64::max);
    assert!(steepest <= slope + 1e-4, "the bank rises {steepest} for a cell along");
    // a rough hill with raised ponds on: dry, as it is smooth
    for rough in [0, 100] {
        let hill = with(mound(rough), |g| (g.raised, g.cliffs) = (true, 2)).snapped();
        let g = crate::spec::lawn_ground(&hill).unwrap();
        let (lo, hi) = g.cells();
        let cells: Vec<(i32, i32)> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).collect();
        assert!(cells.iter().all(|&(x, y)| g.at(x, y).unwrap().water.is_none()), "rough {rough}: water on the hill");
        // (the mound rises at most 0.85 for a cell, under the first threshold at Cliffs 2: no cliff, smooth or rough)
        assert!(cells.iter().all(|&(x, y)| g.at(x, y).unwrap().cliff == 0), "rough {rough}: a cliff on the mound");
    }
    // the pond dug in the "no water on the bank" test, rough: its water still held in
    let pond = with(Spec { pulls: vec![touch(56.0, 0.0, 20.0, -12.0, 0.0)], ..slab(0.0) }, |g| g.rough = 100).snapped();
    let wet = held_in(&crate::spec::lawn_ground(&pond).unwrap()).unwrap();
    assert!(wet > 80, "{wet} wet cells");
}

/// How many cells of a lawn's ground have water standing on them, and how many of them are a stream's.
fn wet_and_streams(spec: &Spec) -> (usize, usize) {
    let g = crate::spec::lawn_ground(&spec.clone().snapped()).unwrap();
    let (lo, hi) = g.cells();
    let wet: Vec<Place> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter_map(|(x, y)| g.at(x, y)).filter(|p| p.water.is_some()).collect();
    (wet.len(), wet.iter().filter(|p| p.stream).count())
}

/// The user, 2026-11-19: rivers and streams wider, ponds larger, by two
/// sliders. River width widens the streams from raised ponds at once and
/// Randomize's river; Pond size enlarges Randomize's ponds; each landscape
/// still has its fall; and a line that leaves them out has the usual.
#[test]
fn river_width_and_pond_size_make_wider_rivers_and_larger_ponds() {
    // a stream from a raised pond: wider water, half as wide again and more
    let stream = |river: i32| wet_and_streams(&with(two_hollows(), |g| (g.raised, g.river) = (true, river))).1;
    let (narrow, usual, wide) = (stream(RIVER.0), stream(100), stream(250));
    assert!(narrow < usual && usual * 3 / 2 < wide, "stream cells: {narrow} at 50%, {usual} at 100%, {wide} at 250%");
    // Randomize: more water at the larger settings, on every seed, and still a fall
    for seed in 1..=4u64 {
        let made = |river: i32, pond: i32| {
            let lawn = land::settings(&with(plain(180.0, 120.0), |g| (g.river, g.pond) = (river, pond)));
            let made = land::compose(&lawn, seed, None).unwrap();
            assert!(made.fall.is_some(), "seed {seed}, river {river}, pond {pond}: no fall");
            wet_and_streams(&Spec { pulls: made.pulls, ..lawn }).0
        };
        let (small, rivers, ponds, both) = (made(50, 50), made(250, 100), made(100, 250), made(250, 250));
        let usual = made(100, 100);
        assert!(small < usual && usual < rivers && usual < ponds && ponds.max(rivers) < both && 2 * both > 3 * usual, "seed {seed}: wet cells {small} small, {usual} usual, {rivers} wide rivers, {ponds} large ponds, {both} both");
    }
    // a line that stops before them, as MCP may send one, has each at the table's default
    let read = crate::report::parse_spec("form = landscape\npoints = 0.5,0.5,0.5\ngrass = 1,70,30,3,0,0,1,0,1,50,0,-1,1,50").unwrap();
    assert_eq!((read.grass.river, read.grass.pond, read.grass.rough), (RIVER.2, RIVER.2, USUAL_ROUGH));
}

/// The plants of four landscapes, one in each climate, each planted at `density` in every group.
fn climates(seed: u64, density: i32) -> Vec<(land::Climate, Vec<land::Planted>)> {
    land::CLIMATES
        .iter()
        .map(|&(climate, _)| {
            let lawn = land::settings(&plain(180.0, 120.0));
            let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
            let ground = crate::spec::lawn_ground(&spec).unwrap();
            (climate, land::planting(&ground, seed, land::Density::all(density), climate))
        })
        .collect()
}

/// The user, 2026-11-19: a Climate whose landscapes plant only its own
/// kinds; fungi in the shade of the trees they live with (fly agaric under
/// birch and pine, porcini under oak and beech, chanterelle under beech and
/// pine) and brackets only on the trunks of larger trees; a density for
/// each group; and every plant's own settings drawn within its kind's.
#[test]
fn the_plants_of_each_climate_are_its_own_and_fungi_keep_to_their_trees() {
    use crate::tree::{Category, Kind};
    use Kind::*;
    let temperate: &[Kind] = &[Birch, Cherry, Oak, Beech, Pine, ScotsPine, Willow, Boxwood, Hydrangea, Tulip, Daffodil, Daisy, Peony, Sunflower, Petunia, Bed, FlyAgaric, Porcini, Chanterelle, Bracket];
    let own: [(land::Climate, &[Kind]); 8] = [
        (land::Climate::Temperate, temperate),
        (land::Climate::Mediterranean, &[Cypress, DatePalm, Agave, Yucca, PricklyPear, Boxwood, Sunflower, Daisy, Petunia]),
        (land::Climate::Desert, &[Saguaro, Yucca, Candelabra, OrganPipe, PricklyPear, Agave, Barrel, Aloe]),
        (land::Climate::Tropical, &[Kapok, Palm, DatePalm, Banana, TreeFern, Bamboo, Liana, Monstera, ElephantEar, Hibiscus, Hydrangea, Aloe, Heliconia, BirdOfParadise, Petunia, Orchid]),
        // (the temperate climate's seasons and grounds grow its flora)
        (land::Climate::Meadow, temperate),
        (land::Climate::Dry, temperate),
        (land::Climate::Autumn, temperate),
        (land::Climate::Winter, temperate),
    ];
    let (mut fungi, mut brackets) = (0, 0);
    for seed in 1..=4u64 {
        for (climate, plants) in climates(seed, 100) {
            let kinds = own.iter().find(|(c, _)| *c == climate).unwrap().1;
            assert!(plants.iter().all(|p| kinds.contains(&p.kind)), "{climate:?}, seed {seed}: {:?}", plants.iter().map(|p| p.kind).filter(|k| !kinds.contains(k)).collect::<Vec<_>>());
            let several: std::collections::HashSet<u8> = plants.iter().map(|p| p.kind as u8).collect();
            assert!(plants.len() >= 12 && several.len() >= 3, "{climate:?}, seed {seed}: {} plants of {} kinds", plants.len(), several.len());
            // a Joshua tree in the desert: a yucca of a tree's size on a trunk
            if climate == land::Climate::Desert {
                assert!(plants.iter().filter(|p| p.kind == Yucca && p.height >= 30.0).all(|p| p.trunk > 0));
            }
            let trees: Vec<&land::Planted> = plants.iter().filter(|p| p.kind.plant().category == Category::Tree).collect();
            let at = |p: &land::Planted| DVec2::new(p.cell[0] as f64 + 0.5, p.cell[1] as f64 + 0.5);
            for f in plants.iter().filter(|p| p.kind.plant().category == Category::Fungi) {
                fungi += 1;
                if f.kind == Bracket {
                    // up the trunk of an oak, a beech or a willow 60 or taller, against its side
                    brackets += 1;
                    assert!(f.lift > 0 && trees.iter().any(|t| matches!(t.kind, Oak | Beech | Willow) && t.height >= 60.0 && (at(t) - at(f)).length() <= 0.06 * t.height + f.spread + 2.5), "seed {seed}: {f:?} on no large trunk");
                } else {
                    // under the crown of a tree it lives with
                    let host = |t: &&&land::Planted| match f.kind {
                        FlyAgaric => matches!(t.kind, Birch | Pine | ScotsPine),
                        Porcini => matches!(t.kind, Oak | Beech),
                        _ => matches!(t.kind, Beech | Pine | ScotsPine),
                    };
                    assert!(trees.iter().filter(host).any(|t| (at(t) - at(f)).length() <= 0.8 * t.spread), "seed {seed}: {f:?} under no tree it lives with");
                }
            }
            // each plant's own fullness, count and bend, not all its kind's starting ones
            assert!(plants.iter().any(|p| (p.fullness, p.count, p.bend) != p.kind.plant().start), "{climate:?}, seed {seed}: every plant as its kind starts");
        }
    }
    assert!(fungi >= 6 && brackets >= 1, "{fungi} fungi, {brackets} brackets over four temperate landscapes");
    // a group at 0 is none of it
    let lawn = land::settings(&plain(180.0, 120.0));
    let spec = Spec { pulls: land::compose(&lawn, 2, None).unwrap().pulls, ..lawn }.snapped();
    let ground = crate::spec::lawn_ground(&spec).unwrap();
    let of = |d: land::Density| land::planting(&ground, 2, d, land::Climate::Temperate);
    let count = |plants: &[land::Planted], category: Category| plants.iter().filter(|p| p.kind.plant().category == category).count();
    let all = of(land::Density::all(100));
    let full = land::Density::all(100);
    for (category, density) in [(Category::Tree, land::Density { trees: 0, ..full }), (Category::Bush, land::Density { bushes: 0, ..full }), (Category::Flower, land::Density { flowers: 0, ..full }), (Category::Fungi, land::Density { fungi: 0, ..full })] {
        assert!(count(&all, category) > 0 && count(&of(density), category) == 0, "{category:?}");
    }
}

/// The user, 2026-11-19: "mushrooms, hedges, flowers (etc) often appear
/// next to similar types. Compatible types appear together." Over four
/// temperate landscapes, most bushes and flowers have for their nearest
/// neighbour among the small plants one of their own kind or of a kind
/// that grows with it; and trees stand in groves, half of them or more with
/// a tree of their own kind the nearest.
#[test]
fn plants_grow_in_drifts_clumps_and_groves_of_their_kind() {
    use crate::tree::{Category, Kind};
    let together = |a: Kind, b: Kind| a == b || [(Kind::Tulip, Kind::Daffodil), (Kind::Daisy, Kind::Peony), (Kind::Petunia, Kind::Bed), (Kind::Boxwood, Kind::Hydrangea), (Kind::Sunflower, Kind::Daisy)].iter().any(|&(x, y)| (a, b) == (x, y) || (a, b) == (y, x));
    let (mut alike, mut all, mut groves, mut trees) = (0, 0, 0, 0);
    for seed in 1..=4u64 {
        let (_, plants) = climates(seed, 100).remove(0);
        let at = |p: &land::Planted| DVec2::new(p.cell[0] as f64, p.cell[1] as f64);
        let nearest = |n: usize, among: &[&land::Planted]| (0..among.len()).filter(|m| *m != n).min_by(|a, b| (at(among[*a]) - at(among[n])).length().total_cmp(&(at(among[*b]) - at(among[n])).length()));
        let small: Vec<&land::Planted> = plants.iter().filter(|p| matches!(p.kind.plant().category, Category::Bush | Category::Flower)).collect();
        for n in 0..small.len() {
            if let Some(m) = nearest(n, &small) {
                all += 1;
                alike += together(small[n].kind, small[m].kind) as usize;
            }
        }
        // (the trees of a large lawn, 300 by 240, which has room for groves: a lawn 180 by 120 has four or five trees of 60 cells and more, each a grove's width from the next)
        let lawn = land::settings(&plain(300.0, 240.0));
        let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
        let large = land::planting(&crate::spec::lawn_ground(&spec).unwrap(), seed, land::Density::all(100), land::Climate::Temperate);
        let tall: Vec<&land::Planted> = large.iter().filter(|p| p.kind.plant().category == Category::Tree).collect();
        for n in 0..tall.len() {
            if let Some(m) = nearest(n, &tall) {
                trees += 1;
                groves += (tall[m].kind == tall[n].kind) as usize;
            }
        }
    }
    // (two in three: a drift beside another's is counted against it)
    assert!(all >= 40 && alike * 3 >= all * 2, "{alike} of {all} small plants beside their own kind or a companion");
    assert!(trees >= 24 && groves * 2 >= trees, "{groves} of {trees} trees nearest one of their own kind");
}

/// A lawn's four densities and its climate are saved and read back, each its own.
#[test]
fn each_groups_density_is_saved() {
    let new = Grass { foliage: 10, bushes: 20, flowers: 30, fungi: 40, climate: land::Climate::Desert, ..pinned() };
    let spec = Spec { grass: new, ..plain(40.0, 40.0) };
    assert_eq!(crate::report::parse_spec(&crate::report::spec_text(&spec)).unwrap().grass, new);
}

/// The lawn of `slab(0.0)` with a hill and a pond, a floating island whose underside hangs `protrude` per cent of its width.
fn island(protrude: i32) -> Spec {
    with(Spec { pulls: vec![touch(-20.0, 5.0, 22.0, 12.0, 0.0), touch(25.0, -5.0, 14.0, -9.0, 0.0)], ..slab(0.0) }, |g| (g.island, g.protrude, g.cliffs) = (true, protrude, 2))
}

/// The user, 2026-11-19: "a separate 'floating island' mode to the
/// Landscape, in which the 'bottom' of it becomes a large rocky bottom of
/// interlocking spheres, ridges, etc., with the protrusion adjustable".
/// The top is the lawn's with no slope at its edge; under every cell is
/// rock down to the underside, which is a lip at the outline and hangs
/// deepest well inside it, as far as the protrusion says; more protrusion
/// hangs further; the seed shapes it; it is rock; its bricks are joined into
/// far fewer than its cells; nothing holds it to a foot; and it is the same
/// built touch by touch.
#[test]
fn a_floating_island_hangs_a_rocky_underside_as_far_as_its_protrusion_says() {
    let spec = island(PROTRUDE.2).snapped();
    let g = crate::spec::lawn_ground(&spec).unwrap();
    let flat = crate::spec::lawn_ground(&with(spec.clone(), |g| (g.island, g.edge) = (false, false))).unwrap();
    let (lo, hi) = g.cells();
    let cells: Vec<(i32, i32)> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y).unwrap().covered).collect();
    // the top: the lawn's own with its edge unsloped, cell for cell
    assert!(cells.iter().all(|&(x, y)| g.at(x, y).unwrap().top == flat.at(x, y).unwrap().top), "the top is not the lawn's");
    assert!(g.foot().is_none(), "an island held to a foot");
    let built = build(&spec).unwrap();
    let rock: Vec<&CellBrick> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| matches!(**s, ROCK | ROCK_DARK | ROCK_LIGHT)).map(|(b, _)| b).collect();
    // the lowest brick of each cell, and how deep the underside is there
    let mut bottom: std::collections::HashMap<(i32, i32), i32> = std::collections::HashMap::new();
    for b in &built.bricks {
        for x in b.min[0]..b.min[0] + b.ext[0] {
            for y in b.min[1]..b.min[1] + b.ext[1] {
                let low = bottom.entry((x, y)).or_insert(i32::MAX);
                *low = (*low).min(b.min[2]);
            }
        }
    }
    let width = 2.0 * 44.0;
    let deepest = -*bottom.values().min().unwrap();
    assert!(deepest as f64 >= 0.4 * width && deepest as f64 <= 0.75 * width, "it hangs {deepest} under an island {width} wide at 50%");
    // a lip at the outline, and deeper inside: the mean depth of the cells far inside is several times that of those at the edge
    let far = |x: i32, y: i32| far_and_raw(&spec, x, y).0;
    let mean = |pick: &dyn Fn(f64) -> bool| { let some: Vec<f64> = cells.iter().filter(|&&(x, y)| pick(far(x, y))).map(|at| -bottom[at] as f64).collect(); some.iter().sum::<f64>() / some.len() as f64 };
    let (rim, middle) = (mean(&|f| f < 2.0), mean(&|f| f > 30.0));
    assert!(rim >= 2.0 && middle > 3.0 * rim, "{rim} deep at the outline, {middle} far inside");
    // every cell has rock under it, and rock is most of the island; in bricks joined across cells: far fewer bricks than cells of rock
    let volume: i32 = rock.iter().map(|b| b.ext[0] * b.ext[1] * b.ext[2]).sum();
    assert!(cells.iter().all(|at| bottom[at] < -1) && rock.len() * 8 < volume as usize, "{} bricks of rock for {volume} cells", rock.len());
    // more protrusion hangs further; another seed another underside
    let deeper = -build(&island(120).snapped()).unwrap().bricks.iter().map(|b| b.min[2]).min().unwrap();
    assert!(deeper as f64 > 1.8 * deepest as f64, "{deeper} at 120% against {deepest} at 50%");
    let other = build(&with(spec.clone(), |g| g.seed = 9)).unwrap();
    assert!(other.bricks != built.bricks);
    // touch by touch, it is the island built whole
    let mut lawn = kept::Lawn::default();
    for pulls in comings_and_goings(&spec.pulls) {
        let now = Spec { pulls, ..spec.clone() };
        assert!(laid_from(&mut lawn, &now, Threads::available()).bricks == fresh_of(&now, Threads::ONE).bricks);
    }
}


/// A landscape 120 by 80 inside four dots, as the editor lays one now: no reach past them.
fn area(curvy: i32) -> Spec {
    let corners = [(-60.0, -40.0), (60.0, -40.0), (60.0, 40.0), (-60.0, 40.0)];
    Spec { form: Form::Landscape, points: corners.iter().map(|(x, y)| DVec3::new(x + 0.5, y + 0.5, 0.5)).collect(), radius: 0.0, rise: Some(5.0), closed: true, protrude: true, stretch: DVec3::ONE, grass: Grass { reeds: 0, cliffs: 2, curvy, depth: DEPTH.2, ..pinned() }, ..Spec::default() }
}

/// The user, 2026-11-19: lowering the ground grew the landscape on a
/// slope, and "this 'new land' made by creating dips in the landscape, is
/// not interactable". Now it is ground like any other: a touch on it digs
/// it and raises it back; the landscape grows as far as its deepest ground
/// over the slope and no further than its Max depth allows; and the
/// ground inside the dots does not move when it grows.
#[test]
fn the_grown_ground_is_landscape_and_the_growth_stops_at_the_cap() {
    let slope = USUAL_SLOPE as f64 / 100.0;
    let dip = Spec { pulls: vec![touch(0.0, 0.0, 24.0, -10.0, 0.0)], ..area(0) }.snapped();
    let g = crate::spec::lawn_ground(&dip).unwrap();
    assert_eq!(g.grown(), (10.0 + KNEE) / slope);
    // a cell on the grown slope, 8 cells past the east dots: covered, and a touch there digs it, and another raises it back
    let (x, y) = (69, 0);
    assert!(g.at(x, y).unwrap().covered && far_and_raw(&dip, x, y).0 < -7.0);
    let dug = Spec { pulls: [dip.pulls.clone(), vec![touch(68.0, 0.0, 6.0, -8.0, 0.0)]].concat(), ..dip.clone() };
    let raised = Spec { pulls: [dug.pulls.clone(), vec![touch(68.0, 0.0, 6.0, 8.0, 0.0)]].concat(), ..dip.clone() };
    let height = |spec: &Spec| crate::spec::lawn_ground(&spec.clone().snapped()).unwrap().at(x, y).unwrap().height;
    assert!(height(&dug) < height(&dip) - 3.0 && (height(&raised) - height(&dip)).abs() < 1e-9, "on the slope: {} dug to {} and back to {}", height(&dip), height(&dug), height(&raised));
    // the ground inside the dots, two cells in and more, the same to the bit however far it grew
    let deeper = Spec { pulls: [dip.pulls.clone(), vec![touch(-30.0, 10.0, 10.0, -20.0, 0.0)]].concat(), ..dip.clone() };
    let (a, b) = (g, crate::spec::lawn_ground(&deeper.clone().snapped()).unwrap());
    assert!(b.grown() > a.grown() + 10.0);
    let (lo, hi) = a.cells();
    for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| far_and_raw(&dip, x, y).0 >= 2.0 && (x + 30).pow(2) + (y - 10).pow(2) > 144) {
        assert_eq!(a.at(x, y).unwrap().height.to_bits(), b.at(x, y).unwrap().height.to_bits(), "the ground at {x}, {y} moved when the landscape grew");
    }
    // dug far deeper than Max depth: no deeper than it, and grown no further than it over the slope; the brush's touch and Randomize's alike
    for depth in [DEPTH.0, DEPTH.2, 40] {
        let pit = with(Spec { pulls: vec![touch(0.0, 0.0, 24.0, -200.0, 0.0)], ..area(0) }, |g| g.depth = depth).snapped();
        let g = crate::spec::lawn_ground(&pit).unwrap();
        assert_eq!((g.foot(), g.grown()), (Some(-depth), (depth as f64 + KNEE) / slope), "dug 200 with a Max depth of {depth}");
    }
    // and steeper banks grow less, to near vertical
    let steep = |slope: i32| crate::spec::lawn_ground(&with(dip.clone(), |g| g.slope = slope)).unwrap().grown();
    assert!(steep(100) < steep(50) && steep(MOST_SLOPE) <= 1.21, "grown {} at 100%, {} at {MOST_SLOPE}%", steep(100), steep(MOST_SLOPE));
}

/// The user, 2026-11-19: "I should be able to adjust, via slider, how
/// curvy the edges are - currently the lawn starts square." At 0 the
/// corners are square; up to 30 they round off, by degrees; past it the
/// edge wobbles, by the seed, more the higher. A floating island's edge
/// goes by the same rule, and it grows no slope.
#[test]
fn curviness_rounds_the_corners_and_then_wobbles_the_edge() {
    let covered = |spec: &Spec| {
        let g = crate::spec::lawn_ground(&spec.clone().snapped()).unwrap();
        let (lo, hi) = g.cells();
        (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y).unwrap().covered).collect::<std::collections::HashSet<(i32, i32)>>()
    };
    let (square, half, round, wavy) = (covered(&area(0)), covered(&area(15)), covered(&area(30)), covered(&area(100)));
    // square: the corner cell is the landscape's; rounding takes the corner off, by degrees
    assert!(square.contains(&(59, 39)) && !round.contains(&(59, 39)));
    let cut = |set: &std::collections::HashSet<(i32, i32)>| square.difference(set).count();
    assert!(cut(&half) > 20 && cut(&round) > cut(&half) * 3 / 2, "corners cut by {} cells at 15, {} at 30", cut(&half), cut(&round));
    // past 30 the edge wobbles in and out, by up to six cells, and another seed wobbles it elsewhere
    let moved = round.symmetric_difference(&wavy).count();
    assert!(moved > 200, "{moved} cells of edge moved by the wobble");
    assert!(wavy.iter().all(|(x, y)| x.abs() <= 67 && y.abs() <= 47));
    assert!(covered(&with(area(100), |g| g.seed = 4)) != wavy);
    // an island: the same edge, and no slope grown round it
    let island = with(Spec { pulls: vec![touch(0.0, 0.0, 24.0, -10.0, 0.0)], ..area(100) }, |g| g.island = true);
    let g = crate::spec::lawn_ground(&island.clone().snapped()).unwrap();
    assert!(g.grown() == 0.0 && g.foot().is_none());
}

/// A landscape given as a strip along a line, or as an outline with a
/// reach past it (another form's points made a landscape, or MCP's), is
/// read as the same area inside dots of its own: the cells it covers are
/// the cells the strip covered, but for a few at its edge where a long
/// straight side stands for a staircase of short ones.
#[test]
fn a_strip_is_read_as_the_same_area() {
    let old = |text: &str| crate::report::parse_spec(text).unwrap();
    for (name, text) in [
        ("a strip", "form = landscape\npoints = -30.5,0.5,0.5; 0.5,0.5,0.5; 30.5,0.5,0.5\nradius = 20\nprotrude = false\nrise = 5"),
        ("a curve", "form = landscape\npoints = -40.5,-10.5,0.5; 0.5,15.5,0.5; 40.5,-5.5,0.5\nradius = 14\nprotrude = false\nrise = 5"),
        ("an outline with a reach", "form = landscape\npoints = -40.5,-30.5,0.5; 40.5,-30.5,0.5; 40.5,30.5,0.5; -40.5,30.5,0.5\nradius = 4\nclosed = true\nprotrude = true\nrise = 5"),
    ] {
        let opened = old(text);
        // (and few enough dots to drag: see `legacy_outline`)
        assert!(opened.closed && opened.radius == 0.0 && (4..=24).contains(&opened.points.len()), "{name}: {} dots, {:?}", opened.points.len(), opened.points);
        // what it covered, read as it was: the same text, its reach and line kept
        let mut was = Spec { form: Form::Landscape, grass: opened.grass, ..Spec::default() };
        for line in text.lines() {
            let (key, value) = line.split_once(" = ").unwrap();
            match key {
                "points" => was.points = value.split("; ").map(|p| { let n: Vec<f64> = p.split(',').map(|v| v.parse().unwrap()).collect(); DVec3::new(n[0], n[1], n[2]) }).collect(),
                "radius" => was.radius = value.parse().unwrap(),
                "closed" => was.closed = value == "true",
                "protrude" => was.protrude = value == "true",
                _ => {}
            }
        }
        was.rise = Some(5.0);
        let cells = |spec: &Spec| { let g = crate::spec::lawn_ground(&spec.clone().snapped()).unwrap(); let (lo, hi) = g.cells(); (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y).unwrap().covered).collect::<std::collections::HashSet<(i32, i32)>>() };
        let (before, after) = (cells(&was), cells(&opened));
        let differ = before.symmetric_difference(&after).count();
        assert!(before.len() > 1000 && differ * 25 < before.len(), "{name}: {differ} of {} cells differ", before.len());
    }
}

// The plated styles (see `plated` and `style`).

/// The lawns with the most to them, in a plated style: hills and hollows,
/// a fall over cliffs of rock, rugged ground with raised ponds, and steep
/// hills.
fn plated_lawns(style: style::Style) -> Vec<(String, Spec)> {
    every_lawn().into_iter().filter(|(name, _)| ["sculpted", "two levels", "a fall", "rugged", "steep hills", "closed"].contains(&name.as_str())).map(|(name, spec)| (name, with(spec, |g| g.style = style))).collect()
}

/// Whether the point `p` is inside the shape of `b`, exactly: a piece of
/// the game's by its own shape at its size, a microbrick by its corners.
fn holds(b: &CellBrick, p: DVec3) -> bool {
    let t = [0, 1, 2].map(|k| (p[k] - b.min[k] as f64) / b.ext[k] as f64);
    if t.iter().any(|v| !(0.0..1.0).contains(v)) {
        return false;
    }
    if b.special.is_none() { crate::shapes::inside_shape(crate::shapes::shape_info(b.mask).unwrap(), t[0], t[1], t[2]) } else { b.special.inside_sized(b.ext, t) }
}

#[test]
fn a_plated_lawn_is_studded_bricks_on_the_stud_grid_whole_plates_tall_with_the_games_ramps() {
    for style in [style::Style::Plates, style::Style::PlatesFringe, style::Style::PlatesTufts] {
        for (name, spec) in plated_lawns(style) {
            let built = build(&spec).unwrap();
            // (no two bricks in one cell: a ramp's apron sits on the plate it lands on, and nothing overlaps it)
            cells_of(&built);
            let (mut plates, mut ramps, mut corners) = (0, 0, 0);
            for b in built.bricks.iter().filter(|b| !b.special.is_none()) {
                let piece = b.special.piece().unwrap();
                assert!(piece.studded(), "{name}, {style:?}: a {} in a lawn", piece.name());
                // on the stud grid across and whole plates up, from the form's own origin
                assert!((0..2).all(|k| b.min[k].rem_euclid(crate::studded::STUD) == 0 && b.ext[k] % crate::studded::STUD == 0) && b.min[2].rem_euclid(crate::studded::PLATE) == 0 && b.ext[2] % crate::studded::PLATE == 0, "{name}, {style:?}: {b:?} is off the grid");
                // a size the game makes the piece at
                let size = b.special.local_size(b.ext);
                assert!(b.special.asset(b.ext).is_some() && size[0] >= if piece == crate::special::Piece::Studded { 5 } else { 10 } && size[1] >= if piece == crate::special::Piece::RampCorner { 10 } else { 5 } && size[2] >= 2, "{name}, {style:?}: {b:?} is no size of the game's");
                match piece {
                    crate::special::Piece::Studded => plates += 1,
                    crate::special::Piece::Ramp => ramps += 1,
                    _ => corners += 1,
                }
            }
            assert!(plates > 50 && ramps > 10, "{name}, {style:?}: {plates} plates, {ramps} ramps, {corners} corners");
            // and every brick within the most a brick may be
            assert!(built.bricks.iter().all(|b| b.ext.iter().all(|e| *e >= 1 && *e <= spec.max_ext)), "{name}, {style:?}");
        }
    }
}

#[test]
fn a_plated_lawn_built_touch_by_touch_from_what_was_kept_is_the_lawn_built_whole() {
    for style in [style::Style::Plates, style::Style::PlatesTufts] {
        for (name, spec) in plated_lawns(style) {
            let spec = spec.snapped();
            let mut lawn = kept::Lawn::default();
            for (k, pulls) in comings_and_goings(&spec.pulls).into_iter().enumerate() {
                let now = Spec { pulls, ..spec.clone() };
                let threads = [Threads::ONE, Threads::forced(3), Threads::available()][k % 3];
                let (from_kept, whole) = (laid_from(&mut lawn, &now, threads), fresh_of(&now, Threads::ONE));
                assert!(from_kept.bricks == whole.bricks && from_kept.shades == whole.shades, "{name}, {style:?}, step {k}: other bricks from what was kept ({} and {})", from_kept.bricks.len(), whole.bricks.len());
                assert!(same_ground(&from_kept.ground, &whole.ground) && from_kept.ground.plated.base == whole.ground.plated.base && from_kept.ground.plated.kind == whole.ground.plated.kind, "{name}, {style:?}, step {k}: another ground");
            }
        }
    }
}

#[test]
fn on_a_plated_lawn_the_ground_is_at_its_top_and_nothing_is_over_it() {
    // what is ground and not water, stones, reeds or blades
    let ground_part = |s: u8| [TRUNK, SAND, LEAF, LEAF_DARK, LEAF_LIGHT, CLIFF, ROCK, ROCK_DARK, ROCK_LIGHT, LEDGE].contains(&s);
    for (name, spec) in plated_lawns(style::Style::Plates) {
        let built = build(&spec).unwrap();
        let ground = crate::spec::lawn_ground(&spec.snapped()).unwrap();
        let mut near: HashMap<[i32; 2], Vec<usize>> = HashMap::new();
        for (n, b) in built.bricks.iter().enumerate().filter(|(n, _)| ground_part(built.shades[*n])) {
            for y in b.min[1]..b.min[1] + b.ext[1] {
                for x in b.min[0]..b.min[0] + b.ext[0] {
                    near.entry([x, y]).or_default().push(n);
                }
            }
        }
        let (lo, hi) = ground.cells();
        let mut checked = 0;
        for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))) {
            let Some(place) = ground.at(x, y).filter(|p| p.covered && p.water.is_none()) else { continue };
            let solid = |z: f64| near.get(&[x, y]).is_some_and(|bricks| bricks.iter().any(|n| holds(&built.bricks[*n], DVec3::new(x as f64 + 0.5, y as f64 + 0.5, z))));
            // The ground under its top, at the cell's middle, and none over
            // it: a plant set on the top stands on the ground, neither in it
            // nor over a gap. Over a slope, within half a cell: the top is
            // the slope's height at the middle of the cell, to the nearest.
            assert!(solid(place.top as f64 - 0.5) && !solid(place.top as f64 + 0.51), "{name}: at {x}, {y} the top is {} and the ground {} ({:?}, its block's column to {:?})", place.top, (place.top - 6..place.top + 6).filter(|z| solid(*z as f64 + 0.5)).map(|z| z.to_string()).collect::<Vec<_>>().join(" "), place, ground.index(x, y).map(|c| ground.plated.base[c]));
            checked += 1;
        }
        assert!(checked > 1000, "{name}: {checked}");
    }
}

#[test]
fn the_plants_of_a_plated_landscape_stand_on_its_plates() {
    for seed in 1..=3u64 {
        let lawn = land::settings(&with(plain(180.0, 120.0), |g| g.style = style::Style::Plates));
        let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
        let ground = crate::spec::lawn_ground(&spec).unwrap();
        let plants = land::planting(&ground, seed, land::Density::all(100), land::Climate::Temperate);
        assert!(plants.len() > 10, "seed {seed}: {} plants", plants.len());
        for plant in plants.iter().filter(|p| p.lift == 0) {
            let place = ground.at(plant.cell[0], plant.cell[1]).unwrap();
            assert!(place.covered && place.water.is_none() && place.cliff == 0 && plant.top == place.top, "seed {seed}: {plant:?} stands on {place:?}");
        }
        // and on the stud grid's plates: most where a plate block is, at a whole plate
        let on_plates = plants.iter().filter(|p| p.top.rem_euclid(crate::studded::PLATE) == 0).count();
        assert!(on_plates * 2 > plants.len(), "seed {seed}: {on_plates} of {} plants at a whole plate", plants.len());
    }
}

#[test]
fn a_style_is_saved_and_a_lawn_saved_before_there_were_styles_opens_as_blades() {
    assert_eq!(Grass::default().style, style::Style::Blades);
    let line = |grass: &str| crate::report::text::parse_spec(&format!("form = landscape\ngrass = {grass}\n")).map(|spec| spec.grass.style);
    assert_eq!(line("31,72,18,6,2,1,7,1,0,44,5,135,0,80,65,220,75,0,desert,30,70,10,1,85,30,60").unwrap(), style::Style::Blades);
    for (style, word) in style::STYLES {
        assert_eq!(line(&format!("31,72,18,6,2,1,7,1,0,44,5,135,0,80,65,220,75,0,desert,30,70,10,1,85,30,60,{word}")).unwrap(), style);
        assert_eq!(word.parse::<style::Style>().unwrap(), style);
    }
    assert!(line("31,72,18,6,2,1,7,1,0,44,5,135,0,80,65,220,75,0,desert,30,70,10,1,85,30,60,cubes").is_err());
}

#[test]
fn a_studded_plate_is_never_joined_to_a_plain_cube_of_its_colour() {
    let studded = CellBrick { mask: CUBE, special: Special::new(crate::special::Piece::Studded, crate::shapes::UPRIGHT), min: [0, 0, 0], ext: [5, 5, 2] };
    let cube = CellBrick { mask: CUBE, special: Special::NONE, min: [5, 0, 0], ext: [5, 5, 2] };
    let joined = crate::pattern::joined(vec![(studded, LEAF), (cube, LEAF), (CellBrick { min: [10, 0, 0], ..studded }, LEAF)], 100);
    assert_eq!(joined.len(), 3, "{joined:?}");
    // (and two plain cubes still are)
    assert_eq!(crate::pattern::joined(vec![(cube, LEAF), (CellBrick { min: [10, 0, 0], ..cube }, LEAF)], 100).len(), 1);
}

/// A number that stands for a landscape's plants, in order: each one's
/// kind, place, size, seed and settings.
fn plants_print(plants: &[land::Planted]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mut take = |v: i64| { h = (h ^ v as u64).wrapping_mul(0x100000001b3); };
    for p in plants {
        [p.kind as i64, p.cell[0] as i64, p.cell[1] as i64, p.top as i64, p.height.to_bits() as i64, p.spread.to_bits() as i64, p.seed as i64, p.fullness as i64, p.count as i64, p.bend as i64, p.trunk as i64, p.lift as i64].into_iter().for_each(&mut take);
    }
    h
}

/// The jungle (2026-11-20) changed Tropical's planting and no other
/// climate's: the plants of three landscapes in each of the other
/// climates are those they were before it, pinned by their prints, taken
/// on `water13` (the fixes of that day, before the jungle was merged).
/// The temperate climate's seasons and grounds share its flora, so their
/// prints are its own.
#[test]
fn the_other_climates_plant_what_they_did_before_the_jungle() {
    let were: [(land::Climate, u64, u64); 21] = [
        (land::Climate::Temperate, 1, 0xbc624205ef1f9afd),
        (land::Climate::Autumn, 1, 0xbc624205ef1f9afd),
        (land::Climate::Desert, 1, 0x7ebb68352b57cbe2),
        (land::Climate::Dry, 1, 0xbc624205ef1f9afd),
        (land::Climate::Meadow, 1, 0xbc624205ef1f9afd),
        (land::Climate::Mediterranean, 1, 0x565d4d2c09c95b37),
        (land::Climate::Winter, 1, 0xbc624205ef1f9afd),
        (land::Climate::Temperate, 2, 0x202d20255eceab12),
        (land::Climate::Autumn, 2, 0x202d20255eceab12),
        (land::Climate::Desert, 2, 0xf94172198fa803af),
        (land::Climate::Dry, 2, 0x202d20255eceab12),
        (land::Climate::Meadow, 2, 0x202d20255eceab12),
        (land::Climate::Mediterranean, 2, 0x93d01567398c1d7e),
        (land::Climate::Winter, 2, 0x202d20255eceab12),
        (land::Climate::Temperate, 3, 0xf8cb953b6fdd98e9),
        (land::Climate::Autumn, 3, 0xf8cb953b6fdd98e9),
        (land::Climate::Desert, 3, 0x1aefcef1533c44bf),
        (land::Climate::Dry, 3, 0xf8cb953b6fdd98e9),
        (land::Climate::Meadow, 3, 0xf8cb953b6fdd98e9),
        (land::Climate::Mediterranean, 3, 0xd08c1685ffabaa38),
        (land::Climate::Winter, 3, 0xf8cb953b6fdd98e9),
    ];
    let mut got = Vec::new();
    for seed in 1..=3u64 {
        for (climate, plants) in climates(seed, 70).into_iter().filter(|(c, _)| *c != land::Climate::Tropical) {
            got.push((climate, seed, plants_print(&plants)));
        }
    }
    println!("{got:x?}");
    for (climate, seed, print) in were {
        assert!(got.contains(&(climate, seed, print)), "{climate:?}, seed {seed}: {got:x?}");
    }
    assert_eq!(got.len(), were.len());
}

/// The jungle (the user, 2026-11-20): Tropical's landscapes grow in
/// layers, each plant at its size, and its orchids and lianas on trunks.
/// Over four landscapes:
///
/// - No sunflower and no cherry, and every layer: kapoks and palms for the
///   canopy, bananas, tree ferns and bamboo for the understorey, the
///   ground's own plants, and orchids and lianas.
/// - Each of the jungle's kinds within the heights it is grown at
///   ([`land::jungle_heights`]), a kapok from 100 to 190 and taller than
///   anything of the understorey, and a liana to the lowest limbs of its
///   kapok.
/// - Nothing of the understorey or the ground under a canopy tree's crown
///   (within nine tenths of its spread) taller than half the tree.
/// - Every orchid and liana touching a tree's trunk: built where the editor
///   sets them down, a cell of it has a cell of the tree beside it or in
///   it, at a face, below the tree's lowest limbs and no further from its
///   middle than its trunk and planks reach (and not a leaf that happens
///   to hang there).
#[test]
fn a_jungle_grows_in_layers_at_real_sizes_with_its_climbers_on_trunks() {
    use crate::tree::{Kind, Model, Tree};
    use Kind::*;
    let mut seen: Vec<Kind> = Vec::new();
    let (mut orchids, mut lianas) = (0, 0);
    for seed in 1..=4u64 {
        let (_, plants) = climates(seed, 70).into_iter().find(|(c, _)| *c == land::Climate::Tropical).unwrap();
        seen.extend(plants.iter().map(|p| p.kind));
        assert!(!plants.iter().any(|p| matches!(p.kind, Sunflower | Cherry)), "seed {seed}: a sunflower or a cherry");
        let at = |p: &land::Planted| DVec2::new(p.cell[0] as f64 + 0.5, p.cell[1] as f64 + 0.5);
        let canopy: Vec<&land::Planted> = plants.iter().filter(|p| matches!(p.kind, Kapok | Palm | DatePalm)).collect();
        let under: Vec<&land::Planted> = plants.iter().filter(|p| matches!(p.kind, Banana | TreeFern | Bamboo)).collect();
        for p in &plants {
            if let Some((least, most)) = land::jungle_heights(p.kind) {
                assert!(p.height >= least && p.height <= most, "seed {seed}: {:?} {} tall", p.kind, p.height);
            }
            if p.kind == Kapok {
                assert!((100.0..=190.0).contains(&p.height) && under.iter().all(|u| u.height < p.height), "seed {seed}: a kapok {} tall", p.height);
            }
            // (under a canopy tree's crown, low enough for it: the lianas and orchids are on the trees, and are not standing under them)
            if p.lift == 0 && !matches!(p.kind, Kapok | Palm | DatePalm | Liana) {
                for t in &canopy {
                    let far = (at(p) - at(t)).length();
                    assert!(far >= 0.9 * t.spread || p.height <= 0.5 * t.height, "seed {seed}: a {:?} {} tall under a {:?} {} tall, {far:.0} from it", p.kind, p.height, t.kind, t.height);
                }
            }
        }
        // the orchids and lianas, each on a trunk
        let grown = |p: &land::Planted| {
            // (as the editor grows it: a kapok as full of leaf as it comes, see `State::plant_form`)
            let tree = Tree { seed: p.seed, fullness: if p.kind == Kapok { 100 } else { p.fullness }, count: p.count, bend: p.bend, trunk: p.trunk, ..Tree::of(p.kind) };
            Model::new(&tree, DVec3::new(p.cell[0] as f64 + 0.5, p.cell[1] as f64 + 0.5, (p.top - 1 + p.lift) as f64 + 0.5), p.height, p.spread)
        };
        for climber in plants.iter().filter(|p| matches!(p.kind, Orchid | Liana)) {
            if climber.kind == Orchid { orchids += 1 } else { lianas += 1 }
            let model = grown(climber);
            let host = canopy.iter().min_by(|a, b| (at(a) - at(climber)).length().total_cmp(&(at(b) - at(climber)).length())).unwrap();
            assert!(climber.top == host.top && (at(host) - at(climber)).length() < 0.12 * host.height + climber.spread + 4.0, "seed {seed}: {climber:?} far from {host:?}");
            if climber.kind == Liana {
                let limbs = grown(host).limbs[0].path.last().unwrap().z - (host.top - 1) as f64;
                assert!(host.kind == Kapok && climber.height < limbs && climber.height > limbs - 3.0, "seed {seed}: a liana {} tall on a kapok whose limbs leave it at {limbs}", climber.height);
            }
            let tree = grown(host);
            let stem = tree.limbs[0].path.last().unwrap().z;
            let (lo, hi) = model.bounds();
            let mut touch = false;
            'cells: for z in lo.z.floor() as i32..=hi.z.ceil() as i32 {
                for y in lo.y.floor() as i32..=hi.y.ceil() as i32 {
                    for x in lo.x.floor() as i32..=hi.x.ceil() as i32 {
                        let c = DVec3::new(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                        if model.eval(c) < 0.0 && [DVec3::ZERO, DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z].iter().any(|d| tree.eval(c + *d) < 0.0 && c.z < stem && (c + *d - DVec3::new(at(host).x, at(host).y, c.z)).length() < 0.12 * host.height + 2.0) {
                            touch = true;
                            break 'cells;
                        }
                    }
                }
            }
            assert!(touch, "seed {seed}: {climber:?} touches no trunk of {host:?}");
        }
    }
    for kind in [Kapok, Palm, Banana, TreeFern, Bamboo, Monstera, ElephantEar, Hibiscus, Heliconia, BirdOfParadise, Orchid, Liana] {
        assert!(seen.contains(&kind), "no {kind:?} in four jungles");
    }
    assert!(orchids >= 4 && lianas >= 1, "{orchids} orchids, {lianas} lianas");
}

/// The user, 2026-11-20: a pond dug at the edge "is created cut off by the
/// edge of the landscape, and it becomes grass surrounded by pond edges
/// ... it should create waterfalls instead at the edge of the landscape".
/// The user chose its level: the lowest point of its rim. A hollow dug
/// through the outline (and on a sloped edge through the bank beyond it)
/// is water standing at its rim's lowest point, held in but where it runs
/// over the rim, with a fall from there: down the bank to the landscape's
/// foot, landing in white water and a pool; down the wall to the foot;
/// off a floating island's edge into the air. And no sand is left round a
/// level no water stands at: the beach is the pond's, at its level.
#[test]
fn a_pond_dug_through_the_edge_stands_at_its_rim_and_falls_over_it() {
    let lawn = with(Spec { closed: true, ..along(&[(-40.0, -30.0), (40.0, -30.0), (40.0, 30.0), (-40.0, 30.0)], 4.0, true) }, |g| g.reeds = 0);
    let sloped = Spec { pulls: vec![touch(50.0, 0.0, 28.0, -12.0, 0.0)], ..lawn.clone() };
    let walled = with(Spec { pulls: vec![touch(42.0, 0.0, 18.0, -12.0, 0.0)], ..lawn.clone() }, |g| g.edge = false);
    let island = with(walled.clone(), |g| g.island = true);
    for (name, spec) in [("sloped edge", sloped), ("wall", walled), ("floating island", island)] {
        let spec = spec.snapped();
        let g = crate::spec::lawn_ground(&spec).unwrap();
        let (lo, hi) = g.cells();
        let cells: Vec<(i32, i32, Place)> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).map(|(x, y)| (x, y, g.at(x, y).unwrap())).collect();
        let pond = held_in(&g).unwrap_or_else(|why| panic!("{name}: {why}"));
        assert!(pond > 50, "{name}: {pond} cells of pond");
        // (its level under the lawn's water, which stood at -3: it drops to the rim)
        let level = cells.iter().filter(|(.., p)| !p.stream).filter_map(|(.., p)| p.water).max().unwrap();
        assert!(level < -3, "{name}: the pond stands at {level}");
        // the fall: water coming down from the pond's level, outside the outline or at it
        let falls: Vec<&(i32, i32, Place)> = cells.iter().filter(|(.., p)| p.falls_from.is_some()).collect();
        assert!(!falls.is_empty(), "{name}: no fall");
        assert!(falls.iter().any(|(.., p)| p.falls_from == Some(level)), "{name}: no fall from the pond's level {level}: {:?}", falls.iter().map(|f| f.2.falls_from).collect::<Vec<_>>());
        assert!(falls.iter().all(|(x, y, _)| far_and_raw(&spec, *x, *y).0 < 1.0), "{name}: a fall inside the landscape");
        // where it lands: white water at the foot (on an island, spray in the air under the lip)
        let lowest = falls.iter().map(|(.., p)| p.water.unwrap()).min().unwrap();
        match g.foot() {
            // (the soil at the foot stands two cells over it, SOIL_OVER rounded up, and the water a cell on that)
            Some(foot) => assert!(lowest <= foot + 3, "{name}: the fall stops at {lowest}, over the foot at {foot}"),
            None => assert!(lowest <= level - ISLAND_FALL + 1, "{name}: the fall drops only to {lowest}"),
        }
        // no beach round a level no water stands at: dry sand only as high as a beach over the pond's own level
        for (x, y, p) in &cells {
            if p.covered && p.skin == SAND && p.water.is_none() {
                assert!(p.height <= level as f64 + 1.25, "{name}: sand at {x}, {y}, {:.2} high, over a pond at {level}", p.height);
            }
        }
    }
}

/// The cells of falling water that no water standing in a pond reaches:
/// from every cell of a pond's water (not a stream's, which a fall's
/// pool at the foot is), by steps side by side through cells with water
/// in them, every cell water falls in should be reached. A fall the pond
/// does not reach is water coming from nowhere.
fn falls_cut_off(g: &Ground) -> Vec<[i32; 2]> {
    let (lo, hi) = g.cells();
    let wet = |x: i32, y: i32| g.at(x, y).is_some_and(|p| p.water.is_some());
    let mut reached: std::collections::HashSet<[i32; 2]> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| [x, y])).filter(|[x, y]| g.at(*x, *y).is_some_and(|p| p.covered && p.water.is_some() && !p.stream && p.falls_from.is_none())).collect();
    let mut front: Vec<[i32; 2]> = reached.iter().copied().collect();
    while let Some([x, y]) = front.pop() {
        for [dx, dy] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            let m = [x + dx, y + dy];
            if wet(m[0], m[1]) && reached.insert(m) {
                front.push(m);
            }
        }
    }
    (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| [x, y])).filter(|[x, y]| g.at(*x, *y).is_some_and(|p| p.falls_from.is_some()) && !reached.contains(&[*x, *y])).collect()
}

/// The user's pond of 2026-11-20, dug from the middle of a landscape's
/// east side out past its outline (a pull from 50, 0 down 14 and out 60),
/// on a landscape 144 by 96 with the edge sloped at `slope`.
fn dug_to_the_edge(slope: i32) -> Spec {
    let lawn = with(Spec { closed: true, radius: 0.0, protrude: true, ..along(&[(-72.0, -48.0), (72.0, -48.0), (72.0, 48.0), (-72.0, 48.0)], 4.0, true) }, |g| (g.slope, g.depth) = (slope, 80));
    Spec { pulls: vec![(DVec3::new(50.5, 0.5, 0.5), DVec3::new(60.0, 0.0, -14.0))], ..lawn }
}

/// The user, 2026-11-20, of a pond dug to the edge: water stood only in its
/// middle, the channel dug from it to the edge was dry grass, and a fall
/// stood at the edge anyway. The water is one from the pond to the fall:
/// every cell of falling water is reached from the pond through water, on
/// the user's pond with a gentle and a steep edge, and on a sloped edge,
/// a wall and a floating island's edge.
#[test]
fn the_water_of_a_pond_dug_to_the_edge_runs_on_unbroken_to_its_fall() {
    let lawn = with(Spec { closed: true, ..along(&[(-40.0, -30.0), (40.0, -30.0), (40.0, 30.0), (-40.0, 30.0)], 4.0, true) }, |g| g.reeds = 0);
    let walled = with(Spec { pulls: vec![touch(42.0, 0.0, 18.0, -12.0, 0.0)], ..lawn.clone() }, |g| g.edge = false);
    let cases = [("the user's, gentle", dug_to_the_edge(50)), ("the user's, steep", dug_to_the_edge(300)), ("sloped edge", Spec { pulls: vec![touch(50.0, 0.0, 28.0, -12.0, 0.0)], ..lawn.clone() }), ("wall", walled.clone()), ("floating island", with(walled, |g| g.island = true))];
    for (name, spec) in cases {
        let g = crate::spec::lawn_ground(&spec.snapped()).unwrap();
        let (lo, hi) = g.cells();
        let falls = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| g.at(x, y).unwrap().falls_from.is_some()).count();
        assert!(falls > 0, "{name}: no fall");
        let cut_off = falls_cut_off(&g);
        assert!(cut_off.is_empty(), "{name}: {} of {falls} cells of the fall the pond's water does not reach, as {:?}", cut_off.len(), &cut_off[..cut_off.len().min(6)]);
    }
}

/// No fall without water to fall: of the user's pond dug a deal deeper
/// or shallower, wider or narrower, through a gentle edge, a steep one and
/// a wall, every cell of falling water is reached by the pond's water, and
/// where the hollow holds no pond nothing falls.
#[test]
fn no_water_falls_where_no_water_reaches_the_edge() {
    for deep in [-4.0, -6.0, -10.0, -14.0] {
        for reach in [30.0, 60.0] {
            for (name, slope, edge) in [("gentle", 50, true), ("steep", 300, true), ("wall", 50, false)] {
                let spec = with(Spec { pulls: vec![(DVec3::new(50.5, 0.5, 0.5), DVec3::new(reach, 0.0, deep))], ..dug_to_the_edge(slope) }, |g| g.edge = edge);
                let g = crate::spec::lawn_ground(&spec.snapped()).unwrap();
                let (lo, hi) = g.cells();
                let all: Vec<Place> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).map(|(x, y)| g.at(x, y).unwrap()).collect();
                let (falls, pond) = (all.iter().filter(|p| p.falls_from.is_some()).count(), all.iter().filter(|p| p.water.is_some() && !p.stream).count());
                assert!(pond > 0 || falls == 0, "{name}, dug {deep} over {reach}: {falls} cells of falling water and no pond");
                let cut_off = falls_cut_off(&g);
                assert!(cut_off.is_empty(), "{name}, dug {deep} over {reach}: {} of {falls} cells of falling water no pond reaches, as {:?}", cut_off.len(), &cut_off[..cut_off.len().min(6)]);
            }
        }
    }
}

/// Plated lawns with water in them: those of [`plated_lawns`] in Plates, a
/// landscape from Randomize, and the user's pond dug to the edge.
fn plated_with_water() -> Vec<(String, Spec)> {
    let mut all = plated_lawns(style::Style::Plates);
    let lawn = land::settings(&with(plain(180.0, 120.0), |g| g.style = style::Style::Plates));
    all.push(("a landscape".into(), Spec { pulls: land::compose(&lawn, 2, None).unwrap().pulls, ..lawn }));
    all.push(("the user's pond".into(), with(dug_to_the_edge(50), |g| g.style = style::Style::Plates)));
    all.into_iter().map(|(name, spec)| (name, spec.snapped())).collect()
}

/// Whether the block of cell `(x, y)` is one of the places a plated
/// ground is laid cell by cell (see `plated`): a block the landscape's
/// outline cuts, or one with falling water in it.
fn laid_by_cells(g: &Ground, x: i32, y: i32) -> bool {
    let (bx, by) = (x.div_euclid(crate::studded::STUD) * crate::studded::STUD, y.div_euclid(crate::studded::STUD) * crate::studded::STUD);
    (0..crate::studded::STUD).flat_map(|j| (0..crate::studded::STUD).map(move |i| (bx + i, by + j))).any(|(x, y)| match g.index(x, y) {
        None => true,
        Some(c) => g.flags[c] & COVERED == 0 || (g.flags[c] & WET != 0 && (g.flags[c] & ROCKY != 0 || g.over[c] > g.level[c] + 1)),
    })
}

/// The user, 2026-11-20: the shore, the banks and the beds of a plated
/// landscape in studded plates on the stud grid, and not microbricks. No
/// microbrick of the ground (soil, sand, a bed, grass, rock) is laid but
/// where water falls, where the outline cuts a block, and the ramps'
/// microbrick wedges and aprons; and there are blocks of water, of sand
/// and of the shore. (Of the ground: under the top of the cell it starts
/// in. A reed's head is the colour of a bed, and stands over it.)
#[test]
fn under_plates_the_shore_banks_and_beds_are_plates_but_where_water_falls_or_the_outline_cuts() {
    let ground_part = |s: u8| [TRUNK, SAND, BED, LEAF, LEAF_DARK, LEAF_LIGHT, CLIFF, ROCK, ROCK_DARK, ROCK_LIGHT, LEDGE].contains(&s);
    let (mut water, mut sand, mut shore) = (0, 0, 0);
    for (name, spec) in plated_with_water() {
        let built = build(&spec).unwrap();
        let g = crate::spec::lawn_ground(&spec).unwrap();
        for (b, s) in built.bricks.iter().zip(&built.shades).filter(|(b, s)| b.special.is_none() && ground_part(**s)) {
            for (x, y) in (b.min[1]..b.min[1] + b.ext[1]).flat_map(|y| (b.min[0]..b.min[0] + b.ext[0]).map(move |x| (x, y))) {
                let Some(c) = g.index(x, y).filter(|c| b.min[2] < g.top[*c]) else { continue };
                let kind = g.plated.kind[c];
                if kind == plated::MARGIN {
                    assert!(laid_by_cells(&g, x, y), "{name}: a microbrick of {s} at {x}, {y} ({b:?}), in a block inside the outline with no water falling in it");
                } else {
                    assert!(kind & plated::PIECE != 0 && matches!(kind & plated::KIND, plated::GRASS | plated::SOIL | plated::ROCKS), "{name}: a microbrick of {s} at {x}, {y} ({b:?}) on a block of plates of kind {kind}");
                }
            }
        }
        water += g.plated.kind.iter().filter(|k| **k & plated::KIND == plated::WATER).count();
        sand += g.plated.kind.iter().filter(|k| **k & plated::KIND == plated::SAND_BLOCK).count();
        shore += g.plated.kind.iter().filter(|k| **k & plated::SHORE != 0).count();
    }
    assert!(water > 2000 && sand > 100 && shore > 2000, "{water} cells of blocks of water, {sand} of sand, {shore} of the shore");
}

/// Each water surface on a whole plate (the user, 2026-11-20): in every
/// cell of a block of water the water stands at a whole plate, and its
/// water bricks reach to it, but where a reed or a stone on the bed
/// stands in it.
#[test]
fn under_plates_the_water_of_a_block_of_water_stands_at_a_whole_plate() {
    let mut checked = 0;
    for (name, spec) in plated_with_water() {
        // (the lawn as it is laid, whose ground marks where its reeds stand)
        let built = fresh_of(&spec, Threads::ONE);
        let g = &built.ground;
        let (mut tops, mut stones): (HashMap<[i32; 2], i32>, std::collections::HashSet<[i32; 2]>) = Default::default();
        for (b, s) in built.bricks.iter().zip(&built.shades).filter(|(_, s)| matches!(**s, WATER | FOAM | STONE)) {
            for (x, y) in (b.min[1]..b.min[1] + b.ext[1]).flat_map(|y| (b.min[0]..b.min[0] + b.ext[0]).map(move |x| (x, y))) {
                if *s == STONE {
                    stones.insert([x, y]);
                    continue;
                }
                let top = tops.entry([x, y]).or_insert(i32::MIN);
                *top = (*top).max(b.min[2] + b.ext[2]);
            }
        }
        let (lo, hi) = g.cells();
        for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))) {
            let c = g.index(x, y).unwrap();
            if g.plated.kind[c] & plated::KIND != plated::WATER {
                continue;
            }
            let level = g.at(x, y).unwrap().water.unwrap_or_else(|| panic!("{name}: no water at {x}, {y} in a block of water"));
            assert_eq!(level.rem_euclid(crate::studded::PLATE), 0, "{name}: water at {x}, {y} stands at {level}");
            if g.flags[c] & REED == 0 && !stones.contains(&[x, y]) {
                assert_eq!(tops.get(&[x, y]), Some(&level), "{name}: the water bricks at {x}, {y} reach to {:?}, the water stands at {level}", tops.get(&[x, y]));
            }
            checked += 1;
        }
    }
    assert!(checked > 2000, "{checked} cells of water checked");
}

/// The user, 2026-11-20: "To make shores and beds have plates, the
/// minimum river width may be increased." In a plated style a River width
/// under [`PLATE_RIVER`] is built at that, which Blades does not do; a
/// lawn with streams asked for at the least River width is the same bricks
/// as at [`PLATE_RIVER`]; and at it every cell of a stream's water is in
/// a run of five cells of water along a row or a column, a stud, whatever
/// the stream's way.
#[test]
fn under_plates_a_river_is_a_stud_wide_at_the_least() {
    let (least, ..) = RIVER;
    for style in [style::Style::Plates, style::Style::PlatesFringe, style::Style::PlatesTufts] {
        assert_eq!(Grass { style, river: least, ..pinned() }.clamped().river, PLATE_RIVER, "{style:?}");
        assert_eq!(Grass { style, river: 250, ..pinned() }.clamped().river, 250, "{style:?}");
    }
    assert_eq!(Grass { river: least, ..pinned() }.clamped().river, least);
    let mut streams = 0;
    for (name, spec) in plated_lawns(style::Style::Plates).into_iter().filter(|(_, spec)| spec.grass.raised) {
        let (narrow, wide) = (with(spec.clone(), |g| g.river = least), with(spec.clone(), |g| g.river = PLATE_RIVER));
        assert!(build(&narrow).unwrap().bricks == build(&wide).unwrap().bricks, "{name}: other bricks at a River width of {least} than at {PLATE_RIVER}");
        let g = crate::spec::lawn_ground(&with(wide, |g| g.style = style::Style::Blades).snapped()).unwrap();
        let (lo, hi) = g.cells();
        let wet = |x: i32, y: i32| g.at(x, y).is_some_and(|p| p.water.is_some());
        let run = |x: i32, y: i32, d: [i32; 2]| (1..5).take_while(|k| wet(x + d[0] * k, y + d[1] * k)).count() + (1..5).take_while(|k| wet(x - d[0] * k, y - d[1] * k)).count() + 1;
        for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))) {
            let p = g.at(x, y).unwrap();
            if !(p.stream && p.water.is_some() && p.falls_from.is_none()) {
                continue;
            }
            streams += 1;
            assert!(run(x, y, [1, 0]).max(run(x, y, [0, 1])) >= 5, "{name}: the stream's water at {x}, {y} is {} cells across along x and {} along y", run(x, y, [1, 0]), run(x, y, [0, 1]));
        }
    }
    assert!(streams > 100, "{streams} cells of streams");
}


/// The sand lies within the Shore width of water, measured as
/// `Ground::by_water` measures (a square of cells round it), and no
/// further: at 0 there is no dry sand, and a wider shore has more. Before
/// it was a setting the sand lay wherever the ground was low enough by the
/// water's level, with no water near: of these lawns' dry sand, 21 cells
/// of 617, 28 of 356 and 44 of 420 were more than four cells from any
/// water, and this failed.
#[test]
fn sand_lies_only_within_the_shore_width_of_water() {
    let lawns = every_lawn();
    for name in ["two levels", "two hollows", "closed"] {
        let spec = &lawns.iter().find(|lawn| lawn.0 == name).unwrap().1;
        let mut counts = Vec::new();
        for shore in [0, SHORE.2, 12] {
            let g = crate::spec::lawn_ground(&with(spec.clone(), |g| g.shore = shore).snapped()).unwrap();
            let (lo, hi) = g.cells();
            let wet = |x: i32, y: i32| g.at(x, y).is_some_and(|p| p.water.is_some());
            let sand: Vec<(i32, i32)> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter(|&(x, y)| { let p = g.at(x, y).unwrap(); p.covered && p.skin == SAND && p.water.is_none() }).collect();
            for &(x, y) in &sand {
                assert!((y - shore..=y + shore).any(|y| (x - shore..=x + shore).any(|x| wet(x, y))), "{name}: sand at {x}, {y} with no water within {shore}");
            }
            counts.push(sand.len());
        }
        assert!(counts[0] == 0 && counts[1] < counts[2], "{name}: dry sand at shores 0, 4 and 12: {counts:?}");
    }
}

/// The lawn 1000 by 800 of step 0: what is kept of it, and its touches.
mod large;

/// A large lawn's planting: its bounds grow with it and are shared among the groups.
mod planting;
