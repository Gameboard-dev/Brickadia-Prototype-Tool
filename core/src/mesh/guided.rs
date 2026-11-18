//! Stretched pieces chosen by the way the mesh's surface faces: a ramp of
//! any whole-number rise and run where the surface is parallel to an axis,
//! and a stretched corner piece where it slopes along all three. The unit
//! pieces are found first (`super::scan`); this lays longer pieces over
//! them where one fits the samples as well. docs/algorithm.md, section
//! 7.13, has the measurements that chose this over asking a distance
//! function everywhere.

use super::stand::clock;
use crate::fit_volume::{patterns, K};
use crate::par::Threads;
use crate::shapes::{inside_sampled, shape_info, CellBrick, Kind, Special, CUBE};
use glam::DVec3;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Longest stretched ramp tried across its slope, and longest stretched
/// corner piece, in cells. A ramp is tried at every whole-number rise and
/// run up to this; a corner piece has three lengths, so a shorter limit.
const LONGEST_RAMP: usize = 12;
const LONGEST_CORNER: usize = 6;
/// How far, in degrees, a stretched piece's face may be from the surface's
/// own direction and still be tried; and how far the nearest there is may
/// be if none is that near.
const NEAR_DEGREES: f64 = 3.0;
const NEAREST_DEGREES: f64 = 9.0;

/// Each ramp, tetrahedron and cut cube with the side its solid part lies
/// to along each axis: -1 low, 1 high, 0 for a ramp's own axis.
pub(super) fn poses() -> Vec<(u8, Kind, [i8; 3])> {
    patterns()
        .iter()
        .filter(|(mask, _)| *mask != 0 && *mask != CUBE)
        .map(|&(mask, bits)| {
            let mut lean = [0i32; 3];
            for s in (0..K * K * K).filter(|s| bits >> s & 1 == 1) {
                for (k, at) in [s % K, s / K % K, s / (K * K)].into_iter().enumerate() {
                    lean[k] += 2 * at as i32 + 1 - K as i32;
                }
            }
            (mask, shape_info(mask).expect("a pattern's mask is a shape").kind, lean.map(|v| v.signum() as i8))
        })
        .collect()
}

/// The samples a stretched piece covers in each cell of its box, x fastest.
pub(super) fn stretched(mask: u8, ext: [usize; 3]) -> Vec<u64> {
    let info = shape_info(mask).expect("a shape");
    (0..ext[0] * ext[1] * ext[2])
        .map(|cell| {
            let at = [cell % ext[0], cell / ext[0] % ext[1], cell / (ext[0] * ext[1])];
            (0..K * K * K).fold(0u64, |bits, s| {
                let p = [s % K, s / K % K, s / (K * K)];
                let u = [0, 1, 2].map(|k| (at[k] as f64 + (p[k] as f64 + 0.5) / K as f64) / ext[k] as f64);
                bits | (inside_sampled(info, u[0], u[1], u[2]) as u64) << s
            })
        })
        .collect()
}

type Patterns = RwLock<HashMap<(u8, [usize; 3]), Arc<Vec<u64>>>>;

fn pattern_of(known: &Patterns, mask: u8, ext: [usize; 3]) -> Arc<Vec<u64>> {
    if let Some(found) = known.read().expect("no thread panics holding it").get(&(mask, ext)) {
        return found.clone();
    }
    let made = Arc::new(stretched(mask, ext));
    known.write().expect("no thread panics holding it").entry((mask, ext)).or_insert(made).clone()
}

/// The stretched pieces whose sloped face lies the way `normal` points,
/// to within a few degrees: their masks and sizes.
fn candidates(normal: DVec3, poses: &[(u8, Kind, [i8; 3])], max_ext: usize) -> Vec<(u8, [usize; 3])> {
    let size = normal.abs();
    let mut all = Vec::new();
    let degrees = |a: DVec3, b: DVec3| a.normalize().dot(b.normalize()).clamp(-1.0, 1.0).acos().to_degrees();
    // the solid lies on the side the surface faces away from
    let wanted = |active: [bool; 3]| [0, 1, 2].map(|k| if active[k] { -normal[k].signum() as i8 } else { 0 });
    let mut family = |kinds: &[Kind], active: [bool; 3], longest: usize| {
        let longest = longest.min(max_ext);
        let flat = DVec3::from_array([0, 1, 2].map(|k| if active[k] { size[k] } else { 0.0 }));
        let reach = |k: usize| if active[k] { 1..=longest } else { 1..=1 };
        let mut found: Vec<(f64, [usize; 3])> = Vec::new();
        for x in reach(0) {
            for y in reach(1) {
                for z in reach(2) {
                    let ext = [x, y, z];
                    let face = DVec3::from_array([0, 1, 2].map(|k| if active[k] { 1.0 / ext[k] as f64 } else { 0.0 }));
                    found.push((degrees(face, flat), ext));
                }
            }
        }
        let best = found.iter().map(|f| f.0).fold(f64::MAX, f64::min);
        let within = if best <= NEAR_DEGREES { NEAR_DEGREES } else if best <= NEAREST_DEGREES { best + 1e-9 } else { return };
        let signs = wanted(active);
        for &(mask, kind, lean) in poses.iter().filter(|p| kinds.contains(&p.1) && p.2 == signs) {
            let _ = kind;
            // (a piece one cell each way is a unit piece, which every cell has been offered already)
            all.extend(found.iter().filter(|f| f.0 <= within && f.1 != [1; 3]).map(|f| (mask, f.1)));
            let _ = lean;
        }
    };
    const LEVEL: f64 = 0.05;
    const NEARLY_LEVEL: f64 = 0.2;
    let across: Vec<usize> = (0..3).filter(|k| size[*k] >= LEVEL).collect();
    if across.len() == 3 {
        family(&[Kind::Tet, Kind::Cut], [true; 3], LONGEST_CORNER);
    }
    // a ramp along each axis the surface runs along, or nearly does
    for k in (0..3).filter(|k| size[*k] < NEARLY_LEVEL) {
        let active = [0, 1, 2].map(|a| a != k);
        if (0..3).filter(|a| active[*a]).all(|a| size[a] >= LEVEL) {
            family(&[Kind::Ramp], active, LONGEST_RAMP);
        }
    }
    all
}

struct Cand {
    /// how many fewer samples are wrong with the piece than with the unit
    /// pieces it replaces (less than nothing only where bricks are priced)
    saved: i32,
    /// that, and what the bricks it saves are priced at
    gain: u32,
    cells: u32,
    start: usize,
    mask: u8,
    ext: [u8; 3],
}

/// Lay stretched pieces along the mesh's surface wherever one fits it at
/// least as closely as the unit pieces there and takes fewer bricks.
/// Returns them, the disagreement they saved in samples, and how long the
/// finding and the laying took.
///
/// `fit_volume::stretch_ramps` tries every ramp up to six long, one high,
/// at every cell, because a distance function says nothing of which way a
/// surface faces. A mesh says exactly: the nearest triangle has a
/// direction. So here each cell is offered only the pieces whose face lies
/// that way, which is a handful where trying every rise and run and every
/// corner piece would be thousands, and can afford pieces far larger: a
/// roof at 1 in 2 is ramps twelve long and six high, not teeth.
///
/// `price` is what a brick is worth in samples of disagreement (the form's
/// Simplify setting, which prices a brick in cells: see `spec::Spec::simplify`).
/// At 0 a piece is laid only if it is no further from the mesh than the unit
/// pieces it replaces. Above 0 it may be further by `price` for each brick
/// it saves, which is one for each cell of the surface it covers but the
/// first.
///
/// No piece is laid over a cell of `kept`: those were filled to keep a
/// thin sheet whole (see `scan`), and a piece that agreed with more of
/// their samples would be one that left the sheet out again.
#[allow(clippy::too_many_arguments)]
pub(super) fn guided(surface: &(dyn Fn(usize, DVec3) -> (DVec3, DVec3) + Sync), shape: &mut [u8], sampled: &[(usize, u64)], n: [usize; 3], max_ext: usize, price: u32, kept: &[usize], threads: Threads) -> (Vec<CellBrick>, i64, f64, f64) {
    let mut lap = clock();
    let strides = [1, n[0], n[0] * n[1]];
    let mut unit = [0u64; 256];
    for &(mask, pattern) in patterns() {
        unit[mask as usize] = pattern;
    }
    let mut slot = vec![0u32; shape.len()];
    for (k, &(i, _)) in sampled.iter().enumerate() {
        slot[i] = k as u32 + 1;
    }
    let poses = poses();
    let known: Patterns = RwLock::new(HashMap::new());
    let standing: &[u8] = shape;
    let form = |i: usize| if slot[i] > 0 { sampled[slot[i] as usize - 1].1 } else { unit[standing[i] as usize] };
    // (finding the pieces, shared out, and laying them, on one thread: each its share of a progress bar, from their times on a large mesh)
    let part = crate::progress::begin(0.0, 0.6, crate::progress::Stage::Fitting);
    let found = threads.map_ranges(sampled.len(), 40, |range| {
        let mut cands = Vec::new();
        for k in range {
            let cell = sampled[k].0;
            let at = [cell % n[0], cell / n[0] % n[1], cell / (n[0] * n[1])];
            let middle = DVec3::new(at[0] as f64 + 0.5, at[1] as f64 + 0.5, at[2] as f64 + 0.5);
            let (on, normal) = surface(k, middle);
            for (mask, ext) in candidates(normal, &poses, max_ext) {
                let pattern = pattern_of(&known, mask, ext);
                let info = shape_info(mask).expect("a shape");
                // which axes the face slopes along, and what its plane adds up to (see `measure`)
                let active = [0, 1, 2].map(|k| !(info.kind == Kind::Ramp && info.axis as usize == k));
                let sum = if info.kind == Kind::Cut { 2.0 } else { 1.0 };
                let steep = (0..3).filter(|k| active[*k]).map(|k| 1.0 / (ext[k] * ext[k]) as f64).sum::<f64>().sqrt();
                for back in 0..ext[0] * ext[1] * ext[2] {
                    let off = [back % ext[0], back / ext[0] % ext[1], back / (ext[0] * ext[1])];
                    if (0..3).any(|k| at[k] < off[k] || at[k] - off[k] + ext[k] > n[k]) {
                        continue;
                    }
                    let start = [0, 1, 2].map(|k| at[k] - off[k]);
                    // Only where the piece's face would pass through the surface here: the face is the plane where its
                    // corner's coordinates add up to `sum`, and the surface's own point must be within half a cell of it.
                    let along: f64 = (0..3).filter(|k| active[*k]).map(|k| {
                        let t = (on[k] - start[k] as f64) / ext[k] as f64;
                        if normal[k] > 0.0 { t } else { 1.0 - t }
                    }).sum();
                    if (along - sum).abs() / steep > 0.5 {
                        continue;
                    }
                    let first = start[0] + n[0] * (start[1] + n[1] * start[2]);
                    let (mut now, mut then, mut reaches, mut replaced) = (0u32, 0u32, true, 0u32);
                    let slack = 64 + price * pattern.len() as u32;
                    for (i, piece) in pattern.iter().enumerate() {
                        let c = first + i % ext[0] + (i / ext[0] % ext[1]) * strides[1] + (i / (ext[0] * ext[1])) * strides[2];
                        let f = form(c);
                        // (never into a cell the form does not reach at all: see `fit_volume::stretch_ramps`)
                        reaches &= f != 0 || *piece == 0;
                        now += (f ^ unit[standing[c] as usize]).count_ones();
                        then += (f ^ piece).count_ones();
                        replaced += (slot[c] > 0 && standing[c] != 0) as u32;
                        if then > now + slack {
                            break;
                        }
                    }
                    let allowed = now + price * replaced.saturating_sub(1);
                    if reaches && then <= allowed {
                        cands.push(Cand { saved: now as i32 - then as i32, gain: allowed - then, cells: pattern.len() as u32, start: first, mask, ext: ext.map(|v| v as u8) });
                    }
                }
            }
        }
        cands
    });
    let mut cands: Vec<Cand> = found.into_iter().flatten().collect();
    let found_ms = lap();
    let _part = part.then(0.6, 1.0, crate::progress::Stage::Fitting);
    cands.sort_unstable_by_key(|c| (c.start, c.mask, c.ext));
    cands.dedup_by_key(|c| (c.start, c.mask, c.ext));
    // Pieces of one size, facing one way, that stand on one lattice of
    // boxes (each starts a whole number of its own lengths from the next)
    // are one layout of a face: laid together they tile it, as long ramps
    // course after course or as corner pieces side by side. Taken one at a
    // time by what each saves, pieces from different lattices were mixed
    // on one face, each stopping the next from being laid, and a flat
    // facet came out as scattered pieces with unit ones between (the
    // tilted box, measured in docs/algorithm.md). So the layouts are
    // ranked by what all their pieces save and cover together, and laid a
    // whole layout at a time; within one, the most saved first.
    let lean_of: HashMap<u8, [i8; 3]> = poses.iter().map(|p| (p.0, p.2)).collect();
    let layout = |c: &Cand| {
        let at = [c.start % n[0], c.start / n[0] % n[1], c.start / (n[0] * n[1])];
        (lean_of[&c.mask], c.ext, [0, 1, 2].map(|k| (at[k] % c.ext[k] as usize) as u8))
    };
    let mut worth: HashMap<([i8; 3], [u8; 3], [u8; 3]), u64> = HashMap::new();
    for c in &cands {
        *worth.entry(layout(c)).or_insert(0) += c.gain as u64 + c.cells as u64;
    }
    cands.sort_by_key(|c| (std::cmp::Reverse(worth[&layout(c)]), layout(c), std::cmp::Reverse(c.gain), c.start, c.mask));
    let mut taken = vec![false; shape.len()];
    for &cell in kept {
        taken[cell] = true;
    }
    let (mut bricks, mut saved) = (Vec::new(), 0i64);
    for (k, c) in cands.iter().enumerate() {
        // (the bar moved on every sixty-fourth of the pieces)
        if k % (cands.len() / 64 + 1) == 0 {
            crate::progress::reached(k, cands.len());
        }
        let ext = c.ext.map(|v| v as usize);
        let cells = |i: usize| c.start + i % ext[0] + (i / ext[0] % ext[1]) * strides[1] + (i / (ext[0] * ext[1])) * strides[2];
        if (0..c.cells as usize).any(|i| taken[cells(i)]) {
            continue;
        }
        for i in 0..c.cells as usize {
            taken[cells(i)] = true;
            shape[cells(i)] = 0;
        }
        saved += c.saved as i64;
        bricks.push(CellBrick { special: Special::NONE, mask: c.mask, min: [c.start % n[0], c.start / n[0] % n[1], c.start / (n[0] * n[1])].map(|v| v as i32), ext: ext.map(|v| v as i32) });
    }
    // ramps side by side along their own axis are one longer ramp
    let axis_of = |b: &CellBrick| shape_info(b.mask).map_or(3, |s| if s.kind == Kind::Ramp { s.axis as usize } else { 3 });
    bricks.sort_by_key(|b| {
        let a = axis_of(b).min(2);
        let mut across = b.min;
        across[a] = 0;
        (axis_of(b), b.mask, b.ext, across, b.min[a])
    });
    let mut joined: Vec<CellBrick> = Vec::with_capacity(bricks.len());
    for b in bricks {
        let a = axis_of(&b);
        if let Some(last) = joined.last_mut().filter(|last| a < 3 && last.mask == b.mask) {
            let mut same = last.min[a] + last.ext[a] == b.min[a] && (last.ext[a] + b.ext[a]) as usize <= max_ext;
            for k in (0..3).filter(|k| *k != a) {
                same &= last.min[k] == b.min[k] && last.ext[k] == b.ext[k];
            }
            if same {
                last.ext[a] += b.ext[a];
                continue;
            }
        }
        joined.push(b);
    }
    (joined, saved, found_ms, lap())
}
