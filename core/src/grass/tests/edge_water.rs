//! Water at a landscape's edge only where a river or a pond reaches it
//! (the user, 2026-11-23: "when the Landscape is not a floating island,
//! water is appearing incorrectly at the edges. Waterfalls are being
//! created where there is no river and water is randomly spawning, at the
//! edges"); and a pond dug through the edge standing at its rim and
//! falling over it (moved here from `grass/tests.rs`, which had grown past
//! the 2,400 lines a file may have). See `water::spill`.

use super::*;

/// The water of a landscape's ground that stands outside its outline (on
/// its bank, or falling off it) and is not joined to water inside it: cell
/// by cell through water two cells apart at the most (a fall's sheet down a
/// bank goes corner to corner, and leaves the sill at the outline a cell
/// off its outflow). Each such cell, and how many there are of water
/// outside the outline in all.
fn unfed(spec: &Spec) -> (Vec<(i32, i32)>, usize) {
    let g = crate::spec::lawn_ground(spec).unwrap();
    let (lo, hi) = g.cells();
    let (w, h) = ((hi[0] - lo[0]) as usize, (hi[1] - lo[1]) as usize);
    let index = |x: i32, y: i32| (y - lo[1]) as usize * w + (x - lo[0]) as usize;
    let mut wet = vec![false; w * h];
    let mut fed = vec![false; w * h];
    let mut front = Vec::new();
    let mut outside = Vec::new();
    for y in lo[1]..hi[1] {
        for x in lo[0]..hi[0] {
            if g.at(x, y).is_some_and(|p| p.covered && p.water.is_some()) {
                wet[index(x, y)] = true;
                if far_and_raw(spec, x, y).0 >= 0.0 {
                    fed[index(x, y)] = true;
                    front.push((x, y));
                } else {
                    outside.push((x, y));
                }
            }
        }
    }
    while let Some((x, y)) = front.pop() {
        for (dx, dy) in (-2..=2).flat_map(|dx| (-2..=2).map(move |dy| (dx, dy))) {
            let (x, y) = (x + dx, y + dy);
            if x >= lo[0] && y >= lo[1] && x < hi[0] && y < hi[1] && wet[index(x, y)] && !fed[index(x, y)] {
                fed[index(x, y)] = true;
                front.push((x, y));
            }
        }
    }
    let count = outside.len();
    (outside.into_iter().filter(|(x, y)| !fed[index(*x, *y)]).collect(), count)
}

/// Randomize's landscapes with a sloped edge, smooth and as rough as a
/// new lawn's and rougher, with higher terrain and the steepest bank, and
/// floating islands, on
/// the editor's lawn and a smaller one: no water stands on the bank, and
/// none falls down it, that a river or a pond inside does not feed. A
/// rough bank has dips in it, below the lawn's water, and each was taken
/// for a pond that spills at the edge: a pool in it, with its sand and
/// reeds, and a fall from it down the bank.
#[test]
fn water_stands_and_falls_at_a_sloped_edge_only_where_a_river_or_pond_reaches_it() {
    let mut bad = Vec::new();
    let mut outside_fed = 0;
    for (long, wide) in [(180.0, 120.0), (216.0, 144.0)] {
        for (island, rough, slope, relief) in [(false, 0, USUAL_SLOPE, 100), (false, USUAL_ROUGH, USUAL_SLOPE, 100), (false, 80, 200, 150), (false, USUAL_ROUGH, 1000, 200), (true, USUAL_ROUGH, USUAL_SLOPE, 100), (true, 80, USUAL_SLOPE, 150)] {
            for seed in 1..=6u64 {
                let lawn = land::settings(&with(plain(long, wide), |g| (g.island, g.edge, g.rough, g.slope, g.relief) = (island, !island, rough, slope, relief)));
                let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
                let (unfed, outside) = unfed(&spec);
                outside_fed += outside - unfed.len();
                if !unfed.is_empty() {
                    bad.push(format!("{long} by {wide}{}, rough {rough}, slope {slope}, terrain {relief}, seed {seed}: {} of {outside} cells of water outside the outline fed by none inside, e.g. {:?}", if island { ", island" } else { "" }, unfed.len(), &unfed[..unfed.len().min(4)]));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // (and the rivers that reach the edge still fall down the bank)
    assert!(outside_fed > 0, "no water outside the outline at all");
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
            // (off an island, past its lowest rock and on into the air, the user, 2026-11-22: "reach the bottom properly"; it stopped 8 cells under the lip, beside the rock)
            None => {
                let built = build(&spec).unwrap();
                let rock = built.bricks.iter().zip(&built.shades).filter(|(_, s)| matches!(**s, ROCK | ROCK_DARK | ROCK_LIGHT)).map(|(b, _)| b.min[2]).min().unwrap();
                // (and nothing under the fall in the air: its spray stood on a slab of rock)
                assert!(falls.iter().all(|(x, y, p)| built.bricks.iter().all(|b| b.min[2] >= p.water.unwrap() - 1 || !(b.min[0] <= *x && *x < b.min[0] + b.ext[0] && b.min[1] <= *y && *y < b.min[1] + b.ext[1]))), "{name}: something under the fall in the air");
                assert!(lowest <= rock - spec.grass.fall + 1, "{name}: the fall drops only to {lowest}, the island's rock to {rock}");
                // and as far past it as Fall length says, short or long (the user, 2026-11-22: "configure the falloff extent for longer waterfalls")
                for fall in [FALL.0, 100] {
                    let g = crate::spec::lawn_ground(&with(spec.clone(), |g| g.fall = fall)).unwrap();
                    let lowest = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter_map(|(x, y)| g.at(x, y)).filter(|p| p.falls_from.is_some()).filter_map(|p| p.water).min().unwrap();
                    assert!((rock - fall - 1..=rock - fall + 1).contains(&lowest), "{name}: Fall length {fall}: the fall drops to {lowest}, the rock to {rock}");
                }
            }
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
pub(super) fn dug_to_the_edge(slope: i32) -> Spec {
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
