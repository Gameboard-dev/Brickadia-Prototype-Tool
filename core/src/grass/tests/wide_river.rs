//! A very wide river is one water with reeds at its banks (the user,
//! 2026-11-23: "Very wide rivers seem to become lots of small rivers
//! scattered with lots of reeds"). Roughness's lumps and terraces came up
//! through a wide river's water, which stands only a cell or two over its
//! level bed: the river was channels between bars, and the reeds grew on
//! every bar. See `Ground::after`'s `calm`.

use super::*;

/// The dry ground standing in a landscape's water: each piece of dry
/// covered ground (cells joined side to side) every cell beside which is
/// water or more of the piece, none of it the edge of the ground or off
/// the lawn. How many cells of such islands there are, and how many reeds
/// stand on them.
fn islands(spec: &Spec) -> (usize, usize) {
    let g = crate::spec::lawn_ground(spec).unwrap();
    let (lo, hi) = g.cells();
    let (w, h) = ((hi[0] - lo[0]) as usize, (hi[1] - lo[1]) as usize);
    let place = |i: usize, j: usize| g.at(lo[0] + i as i32, lo[1] + j as i32);
    let dry = |i: usize, j: usize| place(i, j).is_some_and(|p| p.covered && p.water.is_none());
    let reed = |i: usize, j: usize| g.flags[g.index(lo[0] + i as i32, lo[1] + j as i32).unwrap()] & REED != 0;
    let mut seen = vec![false; w * h];
    let (mut cells, mut reeds) = (0, 0);
    for start in 0..w * h {
        if seen[start] || !dry(start % w, start / w) {
            continue;
        }
        seen[start] = true;
        let (mut piece, mut front, mut shut) = (Vec::new(), vec![start], true);
        while let Some(c) = front.pop() {
            piece.push(c);
            let (i, j) = (c % w, c / w);
            for (a, b) in [(i as i64 - 1, j as i64), (i as i64 + 1, j as i64), (i as i64, j as i64 - 1), (i as i64, j as i64 + 1)] {
                if a < 0 || b < 0 || a >= w as i64 || b >= h as i64 {
                    shut = false;
                    continue;
                }
                let (a, b) = (a as usize, b as usize);
                if dry(a, b) {
                    if !seen[b * w + a] {
                        seen[b * w + a] = true;
                        front.push(b * w + a);
                    }
                } else if place(a, b).is_none_or(|p| !p.covered || p.water.is_none()) {
                    shut = false;
                }
            }
        }
        if shut {
            cells += piece.len();
            reeds += piece.iter().filter(|c| reed(*c % w, *c / w)).count();
        }
    }
    (cells, reeds)
}

/// Randomize's river at River width 150% to the most, on the editor's
/// lawn and one 500 by 400, as rough as the sketches that showed it
/// (Roughness 40): its water stands in one piece, with no ground showing
/// through it and no reeds out in it. Before the fix, the river at 690% on
/// 500 by 400 was strewn with bars (terrain88's `sketch/wide-*`).
#[test]
fn a_very_wide_river_is_one_water_with_its_reeds_at_its_banks() {
    let mut bad = Vec::new();
    for (long, wide, seeds) in [(216.0, 144.0, 1..=3u64), (500.0, 400.0, 1..=1)] {
        for river in [150, 400, RIVER.1] {
            for seed in seeds.clone() {
                let lawn = land::settings(&with(plain(long, wide), |g| (g.river, g.rough, g.reeds) = (river, 40, 3)));
                let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
                let (cells, reeds) = islands(&spec);
                if cells > 0 || reeds > 0 {
                    bad.push(format!("{long} by {wide}, River width {river}, seed {seed}: {cells} cells of ground standing in the water, {reeds} reeds on them"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
