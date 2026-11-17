//! What a fit is judged on, measured from its bricks alone against the
//! solid, by code that knows nothing of how the bricks were chosen.

use super::guided::{poses, stretched};
use crate::fit_volume::{classify, Opts, K};
use crate::par::Threads;
use crate::shapes::{shape_info, CellBrick, Kind, CUBE};
use glam::DVec3;
use std::collections::HashMap;

/// What a fit is judged on, measured from its bricks against the solid.
#[derive(Clone, Copy, Debug, Default)]
pub struct Measured {
    pub bricks: usize,
    /// the solid's volume, and the volume where the bricks and it disagree, in cells
    pub solid: f64,
    pub wrong: f64,
    /// how far the bricks' outer faces stand from the surface, in cells: the furthest and the mean
    pub worst_gap: f64,
    pub mean_gap: f64,
    /// cells the surface passes through
    pub surface: usize,
    /// The area, in cell faces, of steps the bricks make that the solid
    /// does not have (see `blend::tests::seam`): across a face between two
    /// cells, brick on one side and none on the other where the solid is
    /// the same on both.
    pub steps: f64,
    /// sloped bricks one cell each way, and those of them with no sloped brick beside them
    pub unit_sloped: usize,
    pub alone: usize,
}

/// Measure bricks filling cells `0..n` against the solid `f` (negative inside).
pub fn measure(f: &(dyn Fn(DVec3) -> f64 + Sync), n: [usize; 3], bricks: &[CellBrick], threads: Threads) -> Measured {
    let opts = Opts { max_ext: 1, wedges: true, stretch: false, threads };
    let (truth, sampled, solid, _) = classify(&f, [0; 3], n, &opts);
    let index = |c: [i32; 3]| (0..3).all(|k| c[k] >= 0 && (c[k] as usize) < n[k]).then(|| c[0] as usize + n[0] * (c[1] as usize + n[1] * c[2] as usize));
    let mut owner = vec![u32::MAX; truth.len()];
    let mut known: HashMap<(u8, [usize; 3]), Vec<u64>> = HashMap::new();
    for (b, brick) in bricks.iter().enumerate() {
        for z in 0..brick.ext[2] {
            for y in 0..brick.ext[1] {
                for x in 0..brick.ext[0] {
                    if let Some(i) = index([brick.min[0] + x, brick.min[1] + y, brick.min[2] + z]) {
                        owner[i] = b as u32;
                    }
                }
            }
        }
        if brick.mask != CUBE {
            known.entry((brick.mask, brick.ext.map(|v| v as usize))).or_insert_with(|| stretched(brick.mask, brick.ext.map(|v| v as usize)));
        }
    }
    // the samples of cell `i` that its brick fills
    let filled = |i: usize| -> u64 {
        let Some(brick) = bricks.get(owner[i] as usize) else { return 0 };
        if brick.mask == CUBE {
            return u64::MAX;
        }
        let at = [i % n[0], i / n[0] % n[1], i / (n[0] * n[1])];
        let ext = brick.ext.map(|v| v as usize);
        let off = [0, 1, 2].map(|k| at[k] - brick.min[k] as usize);
        known[&(brick.mask, ext)][off[0] + ext[0] * (off[1] + ext[1] * off[2])]
    };
    let mut slot = vec![0u32; truth.len()];
    for (k, &(i, _)) in sampled.iter().enumerate() {
        slot[i] = k as u32 + 1;
    }
    let wrong: u64 = (0..truth.len()).map(|i| ((if slot[i] > 0 { sampled[slot[i] as usize - 1].1 } else if truth[i] == CUBE { u64::MAX } else { 0 }) ^ filled(i)).count_ones() as u64).sum();
    let held = |p: DVec3| -> bool {
        let Some(i) = index(p.floor().to_array().map(|v| v as i32)) else { return false };
        let Some(brick) = bricks.get(owner[i] as usize) else { return false };
        brick.mask == CUBE || {
            let u = [0, 1, 2].map(|k| (p[k] - brick.min[k] as f64) / brick.ext[k] as f64);
            crate::shapes::inside_shape(shape_info(brick.mask).expect("a shape"), u[0], u[1], u[2])
        }
    };
    // steps: across each face of a cell the surface passes through, and between such a cell and one beside it
    const FINE: usize = 4;
    let stepped = threads.map(sampled.len(), 20, |k| {
        let cell = sampled[k].0;
        let at = [cell % n[0], cell / n[0] % n[1], cell / (n[0] * n[1])].map(|v| v as i32);
        let mut steps = 0u32;
        for face in 0..6 {
            let (axis, high) = (face / 2, face % 2 == 1);
            // (a face two such cells share is counted from the lower of them)
            let mut beside = at;
            beside[axis] += if high { 1 } else { -1 };
            if high && index(beside).is_some_and(|i| slot[i] > 0) {
                continue;
            }
            for s in 0..FINE * FINE {
                let (a, b) = ((s % FINE) as f64 + 0.5, (s / FINE) as f64 + 0.5);
                let mut p = DVec3::new(at[0] as f64, at[1] as f64, at[2] as f64);
                p[axis] += if high { 1.0 } else { 0.0 };
                p[(axis + 1) % 3] += a / FINE as f64;
                p[(axis + 2) % 3] += b / FINE as f64;
                let mut step = DVec3::ZERO;
                step[axis] = 0.02;
                if held(p - step) != held(p + step) && f(p).abs() > 0.03 {
                    steps += 1;
                }
            }
        }
        steps
    });
    // gaps: points on every sloped face, and the middle of every cell's face of a box that nothing stands against
    let poses = poses();
    let gaps = threads.map(bricks.len(), 20, |b| {
        let brick = &bricks[b];
        let (mut worst, mut sum, mut count) = (0f64, 0f64, 0u32);
        let mut note = |p: DVec3| {
            let gap = f(p).abs();
            worst = worst.max(gap);
            sum += gap;
            count += 1;
        };
        let (min, ext) = (DVec3::from_array(brick.min.map(|v| v as f64)), DVec3::from_array(brick.ext.map(|v| v as f64)));
        if brick.mask == CUBE {
            for face in 0..6 {
                let (axis, high) = (face / 2, face % 2 == 1);
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                for a in 0..brick.ext[u] {
                    for c in 0..brick.ext[v] {
                        let mut cell = brick.min;
                        cell[u] += a;
                        cell[v] += c;
                        cell[axis] += if high { brick.ext[axis] } else { -1 };
                        if index(cell).is_some_and(|i| owner[i] != u32::MAX) {
                            continue;
                        }
                        let mut p = DVec3::new(cell[0] as f64 + 0.5, cell[1] as f64 + 0.5, cell[2] as f64 + 0.5);
                        p[axis] = (brick.min[axis] + if high { brick.ext[axis] } else { 0 }) as f64;
                        note(p);
                    }
                }
            }
        } else if let Some(&(_, kind, lean)) = poses.iter().find(|p| p.0 == brick.mask) {
            // The face is where the coordinates measured from the solid's
            // corner add up to 1 (a ramp, over its two sloping axes, and a
            // tetrahedron) or 2 (a cut cube). Points spread over it.
            let spread: &[[f64; 3]] = match kind {
                Kind::Ramp => &[[0.5, 0.5, 0.5], [0.1, 0.9, 0.1], [0.9, 0.1, 0.1], [0.1, 0.9, 0.9], [0.9, 0.1, 0.9]],
                _ => &[[1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0], [0.8, 0.1, 0.1], [0.1, 0.8, 0.1], [0.1, 0.1, 0.8]],
            };
            for share in spread {
                let mut l = *share;
                if kind == Kind::Ramp {
                    // (two shares over the sloping axes, the third along the ramp)
                    let axis = (0..3).find(|k| lean[*k] == 0).unwrap_or(0);
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    (l[u], l[v], l[axis]) = (share[0], share[1], share[2]);
                } else if kind == Kind::Cut {
                    l = l.map(|s| 1.0 - s);
                }
                note(DVec3::from_array([0, 1, 2].map(|k| min[k] + ext[k] * if lean[k] > 0 { 1.0 - l[k] } else { l[k] })));
            }
        }
        (worst, sum, count)
    });
    let (worst_gap, sum, count) = gaps.iter().fold((0f64, 0f64, 0u32), |a, g| (a.0.max(g.0), a.1 + g.1, a.2 + g.2));
    let sloped: std::collections::HashSet<[i32; 3]> = bricks.iter().filter(|b| b.mask != CUBE).flat_map(|b| (0..b.ext[0] * b.ext[1] * b.ext[2]).map(move |i| [b.min[0] + i % b.ext[0], b.min[1] + i / b.ext[0] % b.ext[1], b.min[2] + i / (b.ext[0] * b.ext[1])])).collect();
    let unit: Vec<[i32; 3]> = bricks.iter().filter(|b| b.mask != CUBE && b.ext == [1; 3]).map(|b| b.min).collect();
    let alone = unit.iter().filter(|c| (0..6).all(|face| !sloped.contains(&[0, 1, 2].map(|k| c[k] + if k == face / 2 { [-1, 1][face % 2] } else { 0 })))).count();
    let per_cell = (K * K * K) as f64;
    Measured { bricks: bricks.len(), solid: solid as f64 / per_cell, wrong: wrong as f64 / per_cell, worst_gap, mean_gap: sum / count.max(1) as f64, surface: sampled.len(), steps: stepped.iter().sum::<u32>() as f64 / (FINE * FINE) as f64, unit_sloped: unit.len(), alone }
}
