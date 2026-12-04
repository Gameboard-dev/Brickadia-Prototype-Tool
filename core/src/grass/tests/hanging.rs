//! A floating island's hanging points: **Points** says how many, and
//! **Separation** pulls them apart (the user, 2026-11-22: "pull hanging
//! points apart so each stalactite reads on its own at high Protrusion").
//! See `underside`.

use super::*;

/// The hanging points of an island 121 cells square hung 100% of its
/// width, at `separation` (0 to 1) and `tips`, seed `seed`: the middles of
/// the places hanging seven tenths of the deepest down or more, each place
/// the cells joined side to side. Only a point hangs so far: a lump is two
/// thirds of the depth at the most, the bowl under half, and the noise on
/// them three or four cells.
fn points(separation: f64, tips: f64, seed: u32) -> Vec<DVec2> {
    const N: usize = 121;
    let far: Vec<f32> = (0..N * N).map(|c| ((c % N).min(c / N).min(N - 1 - c % N).min(N - 1 - c / N) as f32) + 0.5).collect();
    let hung = underside(&far, [N, N], DVec2::ZERO, [1.0, separation, tips], seed);
    let deep = 0.7 * N as f32;
    let mut seen = vec![false; N * N];
    let mut middles = Vec::new();
    for start in 0..N * N {
        if seen[start] || hung[start] < deep {
            continue;
        }
        let (mut todo, mut sum, mut count) = (vec![start], DVec2::ZERO, 0.0);
        seen[start] = true;
        while let Some(c) = todo.pop() {
            sum += DVec2::new((c % N) as f64, (c / N) as f64);
            count += 1.0;
            let (x, y) = ((c % N) as i32, (c / N) as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if (0..N as i32).contains(&nx) && (0..N as i32).contains(&ny) {
                    let n = ny as usize * N + nx as usize;
                    if !seen[n] && hung[n] >= deep {
                        seen[n] = true;
                        todo.push(n);
                    }
                }
            }
        }
        middles.push(sum / count);
    }
    middles
}

/// The least distance between two of them.
fn closest(middles: &[DVec2]) -> f64 {
    let mut least = f64::MAX;
    for (i, a) in middles.iter().enumerate() {
        for b in &middles[i + 1..] {
            least = least.min(a.distance(*b));
        }
    }
    least
}

/// Points sets how many hang, each on its own once pulled apart; Separation
/// sets them further apart than they hang where the seed puts them; and
/// at 0 and 0 the seed says how many, one to three, as before either
/// was a choice.
#[test]
fn points_say_how_many_hang_and_separation_pulls_them_apart() {
    let (mut apart, mut together) = (0.0, 0.0);
    for seed in 1..=6u32 {
        for tips in [2.0, 4.0, 6.0] {
            let pulled = points(1.0, tips, seed);
            assert_eq!(pulled.len(), tips as usize, "seed {seed}: {tips} points asked, pulled apart, and {} hang on their own: {pulled:?}", pulled.len());
            let left = points(0.0, tips, seed);
            assert!(!left.is_empty() && left.len() <= tips as usize, "seed {seed}: {tips} points asked, {} hang", left.len());
            // (where the seed's run together, nearer than any two pulled apart)
            apart += closest(&pulled);
            together += if left.len() < 2 { 0.0 } else { closest(&left) };
        }
        let by_seed = points(0.0, 0.0, seed).len();
        assert!((1..=3).contains(&by_seed), "seed {seed}: {by_seed} points by the seed");
    }
    assert!(apart > 1.5 * together, "pulled apart, the closest two are {apart:.0} apart in all; where the seed puts them, {together:.0}");
}

/// The user, 2026-11-22: "For floating islands, the river just seems to
/// stop at the edge and doesn't run off as a waterfall". A floating
/// island from Randomize, eight seeds, its water liquid and frozen (the
/// Winter climate freezes it), its ground smooth and as rough as a new
/// lawn's: its river reaches the edge and falls off it outside the
/// outline, down past the island's lowest rock by Fall length. And the
/// same of a walled landscape, whose fall goes down its wall to its foot.
/// And on the lawn the editor starts a landscape at, 216 by 144 (the user,
/// 2026-11-23: waterfalls at the edges of floating islands "don't seem to
/// appear with randomization"); its fall off the island as wide as a
/// stream at the least (five cells), not a thread.
#[test]
fn a_floating_islands_river_falls_off_its_edge_past_its_rock() {
    let sizes = [(180.0, 120.0, [(true, false, 0), (true, true, 0), (true, false, crate::grass::USUAL_ROUGH), (false, false, 0), (false, false, crate::grass::USUAL_ROUGH)].as_slice()), (216.0, 144.0, [(true, false, 0), (true, false, crate::grass::USUAL_ROUGH)].as_slice())];
    for seed in 1..=8u64 {
        for &(long, wide, kinds) in &sizes {
        for &(island, frozen, rough) in kinds {
            let lawn = land::settings(&with(plain(long, wide), |g| (g.island, g.edge, g.frozen, g.rough) = (island, island, frozen, rough)));
            let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
            let g = crate::spec::lawn_ground(&spec).unwrap();
            let (lo, hi) = g.cells();
            let falls: Vec<(i32, i32, Place)> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter_map(|(x, y)| g.at(x, y).map(|p| (x, y, p))).filter(|(x, y, p)| p.falls_from.is_some() && far_and_raw(&spec, *x, *y).0 < 1.0).collect();
            let what = format!("{long} by {wide}, seed {seed}{}{}{}", if island { "" } else { ", walled" }, if frozen { ", frozen" } else { "" }, if rough > 0 { ", rough" } else { "" });
            assert!(!falls.is_empty(), "{what}: no fall off the edge");
            let lowest = falls.iter().filter_map(|(.., p)| p.water).min().unwrap();
            let built = build(&spec).unwrap();
            if island {
                let rock = built.bricks.iter().zip(&built.shades).filter(|(_, s)| matches!(**s, ROCK | ROCK_DARK | ROCK_LIGHT)).map(|(b, _)| b.min[2]).min().unwrap();
                assert!(lowest <= rock - spec.grass.fall + 1, "{what}: the fall drops to {lowest}, the island's rock to {rock}");
                // (a sheet a cell thick round the outline, so as many cells as it is wide)
                assert!(falls.len() >= 5, "{what}: a fall {} cells wide", falls.len());
            } else {
                // (down the wall to the foot, on which it lands in a cell of white water: the lowest the landscape's bricks go is the plate under the foot)
                let foot = built.bricks.iter().map(|b| b.min[2]).min().unwrap();
                assert!(lowest <= foot + 3, "{what}: the fall drops to {lowest}, the foot is at {foot}");
            }
        }
        }
    }
}

/// The user, 2026-11-23: "I have been testing out waterfalls at the edges
/// of floating islands ... They're also very thin, even when I manually
/// dig them." A pond and a channel from it dug by hand to the edge, as a
/// drag of the brush lays touches: round pushes, which leave a channel a
/// cell wide at its bottom, and flattening touches, a level floor. On a
/// floating island, a walled landscape and a sloped edge (dug on down the
/// bank, which would hold the water in): the water falls off the edge as
/// wide as it comes to it, and as wide as a stream at the least, not a
/// cell's thread; off the island past its lowest rock by Fall length, down
/// a wall to its foot, and down the bank.
#[test]
fn a_channel_dug_by_hand_to_the_edge_falls_as_wide_as_its_water() {
    use crate::spec::{FLATTENS, SHARP};
    for (island, edge) in [(true, true), (false, false), (false, true)] {
        for how in [0.0, SHARP + FLATTENS] {
            let what = format!("{}, {}", if island { "island" } else if edge { "sloped edge" } else { "walled" }, if how == 0.0 { "round pushes" } else { "flattened" });
            // (the pond at x -19.5, 14 across; the channel from inside its water east, a touch every 3 cells, past the outline at 60, and on a sloped edge on down the bank)
            let mut pulls = vec![(DVec3::new(-19.5, 0.5, 0.5), DVec3::new(14.0, 0.0, -14.0))];
            for k in 0..=if edge && !island { 40 } else { 28 } {
                pulls.push((DVec3::new(-15.5 + 3.0 * k as f64, 0.5, 0.5), DVec3::new(6.0, how, if how == 0.0 { -4.0 } else { -6.5 })));
            }
            let lawn = with(Spec { pulls, ..plain(120.0, 80.0) }, |g| (g.island, g.edge) = (island, edge)).snapped();
            let g = crate::spec::lawn_ground(&lawn).unwrap();
            let (lo, hi) = g.cells();
            let falls: Vec<(i32, i32, i32)> = (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))).filter_map(|(x, y)| g.at(x, y).filter(|p| p.falls_from.is_some()).map(|p| (x, y, p.water.unwrap()))).filter(|(x, y, _)| far_and_raw(&lawn, *x, *y).0 < 1.0).collect();
            assert!(!falls.is_empty(), "{what}: nothing falls");
            // (how wide: across the channel, which runs east, at the edge of a sheer one; down a bank, the most across at one place along it)
            let across = |x: i32| falls.iter().filter(|f| f.0 == x).map(|f| f.1).collect::<std::collections::BTreeSet<_>>().len();
            let widest = falls.iter().map(|f| across(f.0)).max().unwrap();
            // (the water in the last covered cells along the channel, beside the fall)
            let edge_x = falls.iter().map(|f| f.0).min().unwrap() - 1;
            let water_at_edge = (-20..=20).filter(|y| g.at(edge_x, *y).is_some_and(|p| p.covered && p.water.is_some())).count();
            assert!(widest >= 5 && (edge && !island || widest >= water_at_edge), "{what}: the fall {widest} cells across, the water at the edge {water_at_edge}");
            let lowest = falls.iter().map(|f| f.2).min().unwrap();
            let built = build(&lawn).unwrap();
            if island {
                let rock = built.bricks.iter().zip(&built.shades).filter(|(_, s)| matches!(**s, ROCK | ROCK_DARK | ROCK_LIGHT)).map(|(b, _)| b.min[2]).min().unwrap();
                assert!(lowest <= rock - lawn.grass.fall + 1, "{what}: the fall drops to {lowest}, the island's rock to {rock}");
            } else {
                let foot = built.bricks.iter().map(|b| b.min[2]).min().unwrap();
                assert!(lowest <= foot + 3, "{what}: the fall drops to {lowest}, the foot is at {foot}");
            }
        }
    }
}
