//! Water at a landscape's edge only where a river or a pond reaches it
//! (the user, 2026-11-23: "when the Landscape is not a floating island,
//! water is appearing incorrectly at the edges. Waterfalls are being
//! created where there is no river and water is randomly spawning, at the
//! edges"). See `water::spill`.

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

