//! A very wide river is one water with reeds at its banks (the user,
//! 2026-11-23: "Very wide rivers seem to become lots of small rivers
//! scattered with lots of reeds"). Two causes: Roughness's lumps and
//! terraces came up through a wide river's water, which stands only a cell
//! or two over its level bed, so the river was channels between bars (see
//! `Ground::after`'s `calm`); and a reed stands where the ground is within
//! a few cells of the water's level, which is the whole of such a river's
//! bed, so reeds stood all over it (see `Rule::reed_at`).

use super::*;

/// How far from its stand's tuft a blade's foot run reaches: its foot is
/// on the tuft's cell or one beside it, and the run's upper wedge a cell
/// further out (see `Rule::reed`).
const FOOT: i32 = 2;

/// The dry ground standing in a landscape's water: each piece of dry
/// covered ground (cells joined side to side) every cell beside which is
/// water or more of the piece, none of it the edge of the ground or off
/// the lawn. How many cells of such islands there are, how many reeds
/// stand on them, and how many reeds rise out in the water: cells of a
/// blade's foot run (the darker green, [`REED_FOOT`]) in the water further
/// than [`SHALLOWS`] and [`FOOT`] from any dry ground. (By the foot runs
/// and not every cell a reed is over: a reed at the bank leans its leaves
/// up to eight cells out over the water, as reeds do.)
fn islands(model: &Model) -> (usize, usize, usize) {
    let g = &*model.ground;
    let (lo, hi) = g.cells();
    let (w, h) = ((hi[0] - lo[0]) as usize, (hi[1] - lo[1]) as usize);
    let place = |i: usize, j: usize| g.at(lo[0] + i as i32, lo[1] + j as i32);
    let dry = |i: usize, j: usize| place(i, j).is_some_and(|p| p.covered && p.water.is_none());
    let reed = |i: usize, j: usize| g.flags[g.index(lo[0] + i as i32, lo[1] + j as i32).unwrap()] & REED != 0;
    let mut seen = vec![false; w * h];
    let (mut cells, mut on_islands) = (0, 0);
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
            on_islands += piece.iter().filter(|c| reed(*c % w, *c / w)).count();
        }
    }
    let mut feet: Vec<usize> = model.bricks.iter().zip(&model.shades).filter(|(_, s)| **s == REED_FOOT).map(|(b, _)| (b.min[1] - lo[1]) as usize * w + (b.min[0] - lo[0]) as usize).collect();
    feet.sort_unstable();
    feet.dedup();
    let out = feet.into_iter().filter(|c| !dry(c % w, c / w)).filter(|c| {
        let (i, j) = ((c % w) as i64, (c / w) as i64);
        let r = (SHALLOWS + FOOT) as i64;
        !(-r..=r).any(|dy| (-r..=r).any(|dx| (i + dx) >= 0 && (j + dy) >= 0 && ((i + dx) as usize) < w && ((j + dy) as usize) < h && dry((i + dx) as usize, (j + dy) as usize)))
    });
    (cells, on_islands, out.count())
}

/// Randomize's river at River width 150% to the most, on the editor's
/// lawn and one 500 by 400, as rough as the sketches that showed it
/// (Roughness 40), with reeds: its water stands in one piece, with no
/// ground showing through it, and its reeds stand at its banks, none out
/// in the water. Before the fixes, the river at 690% on 216 by 144 seed 1
/// had 54 cells of ground standing in it (terrain88's `sketch/wide-*`),
/// and reeds over the whole of its shallow bed.
#[test]
fn a_very_wide_river_is_one_water_with_its_reeds_at_its_banks() {
    let mut bad = Vec::new();
    for (long, wide, seeds) in [(216.0, 144.0, 1..=3u64), (500.0, 400.0, 1..=1)] {
        for river in [150, 400, RIVER.1] {
            for seed in seeds.clone() {
                let lawn = land::settings(&with(plain(long, wide), |g| (g.river, g.rough, g.reeds) = (river, 40, 3)));
                let spec = Spec { pulls: land::compose(&lawn, seed, None).unwrap().pulls, ..lawn }.snapped();
                let model = fresh_of(&spec, Threads::available());
                let (cells, on_islands, out) = islands(&model);
                if cells > 0 || on_islands > 0 || out > 0 {
                    bad.push(format!("{long} by {wide}, River width {river}, seed {seed}: {cells} cells of ground standing in the water, {on_islands} reeds on them, {out} cells of reeds rising out in the water"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
