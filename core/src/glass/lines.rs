//! The lines of a picture as the converter finds and lays them (see
//! `convert`): thinning a set of samples to its centrelines, cleaning them
//! (spurs, scraps, gaps), tracing them as chains, smoothing the chains to
//! curves, and laying each curve as a band of lead whose edges run from one
//! point of the cell lattice to the next (`laid`), with the distance from
//! those bands that the window lays its lead against (`Near`, `ridge`).
//! Split from `convert` by concern (docs/plan/extending.md, rule 10).

use crate::par::Threads;

/// `set` grown by `r` half cells each way (a square).
pub(super) fn grown(gw: usize, gh: usize, set: &[bool], r: usize) -> Vec<bool> {
    let mut rows = vec![false; gw * gh];
    for j in 0..gh {
        for i in 0..gw {
            if set[i + gw * j] {
                for x in i.saturating_sub(r)..=(i + r).min(gw - 1) {
                    rows[x + gw * j] = true;
                }
            }
        }
    }
    let mut out = vec![false; gw * gh];
    for j in 0..gh {
        for i in 0..gw {
            if rows[i + gw * j] {
                for y in j.saturating_sub(r)..=(j + r).min(gh - 1) {
                    out[i + gw * y] = true;
                }
            }
        }
    }
    out
}

/// A traced chain as a smooth curve: simplified (Douglas and Peucker) to
/// the runs within `tolerance` of it, then its corners cut three times
/// (Chaikin's, which tends to the quadratic B-spline through the runs'
/// middles), its two ends kept where they are so that it still meets the
/// lines it met. A curve of lead is then laid by sampling it as ramps and
/// wedges along its curve, and not a staircase of the pixels it was
/// traced from (the user, 2026-11-23: "too edgy, too sharp, the smooth
/// lines become slightly more jagged").
pub(super) fn smooth(chain: &[[f64; 2]], tolerance: f64) -> Vec<[f64; 2]> {
    let mut points = simplify(chain, tolerance);
    for _ in 0..3 {
        if points.len() < 3 {
            break;
        }
        let mut cut = Vec::with_capacity(2 * points.len());
        cut.push(points[0]);
        for (k, pair) in points.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let q = [0.75 * a[0] + 0.25 * b[0], 0.75 * a[1] + 0.25 * b[1]];
            let r = [0.25 * a[0] + 0.75 * b[0], 0.25 * a[1] + 0.75 * b[1]];
            if k > 0 {
                cut.push(q);
            }
            if k + 2 < points.len() {
                cut.push(r);
            }
        }
        cut.push(points[points.len() - 1]);
        points = cut;
    }
    points
}

/// How far past 45 degrees a run of lead laid level or upright may turn
/// before it is laid the other way (see [`laid`]): to 1.3 across for 1 along.
const STICK: f64 = 1.3;

/// A smooth chain of lead (in cells) as it is laid in bricks: its runs
/// nearer level than upright, and its runs nearer upright, each as a band
/// `lead` cells thick across its run whose edges are straight from one
/// point of the cell lattice to the next, a cell apart across the run.
///
/// Such an edge rises one cell over a whole number of cells along it, so
/// each row of the band is an upright ramp of that length and an upturned
/// one beside it, which `Laid::finish` stretches into ramps two to six
/// cells long: the band is laid exactly, an even band of ramps. A smooth
/// band whose edges cross the cells anywhere was laid by each cell's best
/// brick alone, and came out as slivers of ramps with gaps and teeth
/// between them (the user, on round 3's first sheet: "jagged small
/// triangles jutting out of the tracing"). The edge is within half a cell
/// of the smooth curve's: where the curve crosses a row of the lattice,
/// rounded to the nearest cell along the run.
pub(super) fn laid(chain: &[[f64; 2]], lead: f64) -> Vec<([f64; 2], [f64; 2])> {
    if chain.len() < 2 {
        return pairs(chain);
    }
    // (the runs: segments of one kind, level or upright, going one way along their main axis)
    // (a run keeps its kind until a segment is past 45 degrees by a margin, [`STICK`]: a curve near 45 degrees cut
    // into short level and upright runs by turns was laid as a staircase of their square ends)
    let kind = |a: [f64; 2], b: [f64; 2], was: Option<(usize, bool)>| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let u = match was { Some((u, _)) if d[1 - u].abs() <= STICK * d[u].abs() => u, _ => if d[0].abs() >= d[1].abs() { 0 } else { 1 } };
        (u, d[u] >= 0.0)
    };
    let mut runs: Vec<(usize, Vec<[f64; 2]>)> = Vec::new();
    let mut last: Option<(usize, bool)> = None;
    for pair in chain.windows(2) {
        let k = kind(pair[0], pair[1], last);
        if last != Some(k) {
            runs.push((k.0, vec![pair[0]]));
            last = Some(k);
        }
        if let Some(run) = runs.last_mut() {
            run.1.push(pair[1]);
        }
    }
    let mut out = Vec::new();
    for (u, run) in runs {
        let v = 1 - u;
        // (the run's edge, `lead / 2` below its middle across, at each whole place along it)
        let edge = |at: f64| -> f64 {
            for p in run.windows(2) {
                let (a, b) = (p[0], p[1]);
                let (lo, hi) = (a[u].min(b[u]), a[u].max(b[u]));
                if at >= lo - 1e-9 && at <= hi + 1e-9 {
                    let t = if hi - lo > 1e-12 { (at - a[u]) / (b[u] - a[u]) } else { 0.0 };
                    return a[v] + t.clamp(0.0, 1.0) * (b[v] - a[v]) - lead / 2.0;
                }
            }
            let end = if (at - run[0][u]).abs() < (at - run[run.len() - 1][u]).abs() { run[0] } else { run[run.len() - 1] };
            end[v] - lead / 2.0
        };
        let (u0, u1) = (run[0][u].round() as i64, run[run.len() - 1][u].round() as i64);
        let step = if u1 >= u0 { 1 } else { -1 };
        let mut points: Vec<[f64; 2]> = vec![[u0 as f64, edge(u0 as f64).round()]];
        let mut at = u0;
        while at != u1 {
            let (e0, e1) = (edge(at as f64), edge((at + step) as f64));
            // (each whole row the edge crosses between here and the next place, at the nearer whole place)
            let (lo, hi) = (e0.min(e1), e0.max(e1));
            let mut k = lo.ceil();
            while k <= hi && hi > lo {
                if k > lo {
                    let c = at as f64 + step as f64 * (k - e0) / (e1 - e0);
                    let p = [c.round(), k];
                    if points.last().is_none_or(|q| *q != p) {
                        points.push(p);
                    }
                }
                k += 1.0;
            }
            at += step;
        }
        let end = [u1 as f64, edge(u1 as f64).round()];
        if points.last().is_none_or(|q| *q != end) {
            points.push(end);
        }
        // (two points at one place along the run: the later; the edge never rises two rows in a cell along a run)
        points.dedup_by(|b, a| a[0] == b[0] && { *a = *b; true });
        // (the band's middle, back in place across and up)
        let middle: Vec<[f64; 2]> = points.iter().map(|p| { let mut q = [0.0; 2]; q[u] = p[0]; q[v] = p[1] + lead / 2.0; q }).collect();
        out.extend(pairs(&middle));
    }
    out
}

/// A chain of points as the segments between them (a lone point as a
/// segment of no length: a dot of lead).
pub(super) fn pairs(points: &[[f64; 2]]) -> Vec<([f64; 2], [f64; 2])> {
    match points.len() {
        0 => Vec::new(),
        1 => vec![(points[0], points[0])],
        _ => points.windows(2).map(|p| (p[0], p[1])).collect(),
    }
}

/// Mark on a `gw` by `gh` grid of samples every one the segment from
/// `a` to `b` (in samples) passes through, stepping side to side, so that
/// the marks part what lies either side (Amanatides and Woo's traversal).
pub(super) fn cover(gw: usize, gh: usize, a: [f64; 2], b: [f64; 2], set: &mut [bool]) {
    let (ax, ay, bx, by) = (a[0], a[1], b[0], b[1]);
    let (mut i, mut j) = (ax.floor() as i64, ay.floor() as i64);
    let (ei, ej) = (bx.floor() as i64, by.floor() as i64);
    let (dx, dy) = (bx - ax, by - ay);
    let (si, sj) = (dx.signum() as i64, dy.signum() as i64);
    let next = |p: f64, s: i64| if s > 0 { p.floor() + 1.0 } else { p.floor() };
    let mut tx = if dx != 0.0 { (next(ax, si) - ax) / dx } else { f64::INFINITY };
    let mut ty = if dy != 0.0 { (next(ay, sj) - ay) / dy } else { f64::INFINITY };
    let (stepx, stepy) = (if dx != 0.0 { (1.0 / dx).abs() } else { f64::INFINITY }, if dy != 0.0 { (1.0 / dy).abs() } else { f64::INFINITY });
    for _ in 0..(4 * (gw + gh)) {
        if i >= 0 && j >= 0 && (i as usize) < gw && (j as usize) < gh {
            set[i as usize + gw * j as usize] = true;
        }
        if i == ei && j == ej {
            break;
        }
        if tx < ty {
            tx += stepx;
            i += si;
        } else {
            ty += stepy;
            j += sj;
        }
    }
}

/// Take away each piece of a thinned `set` of fewer than `least` half
/// cells, joined corner or side: a scrap of line that stops in the glass
/// at both ends is the glass's own mottle or a painted stroke, not lead
/// round a piece.
pub(super) fn drop_scraps(gw: usize, gh: usize, set: &mut [bool], least: usize) {
    let mut seen = vec![false; gw * gh];
    for start in 0..gw * gh {
        if !set[start] || seen[start] {
            continue;
        }
        let mut part = vec![start];
        seen[start] = true;
        let mut at = 0;
        while at < part.len() {
            let k = part[at];
            at += 1;
            for (x, y) in neighbours(set, gw, gh, k % gw, k / gw) {
                let q = x + gw * y;
                if !seen[q] {
                    seen[q] = true;
                    part.push(q);
                }
            }
        }
        if part.len() < least {
            for k in part {
                set[k] = false;
            }
        }
    }
}

/// Close each gap at a free end of a thinned `set` of lead: from an end,
/// along the line's last direction, up to `reach` half cells; where that
/// meets another line, the gap between is lead. A line of lead in a
/// picture is broken where it passes a light piece of glass painted over
/// it, and a piece read through the gap would join its neighbour.
pub(super) fn close_gaps(gw: usize, gh: usize, set: &mut [bool], reach: usize) {
    let ends: Vec<usize> = (0..gw * gh).filter(|&k| set[k] && neighbours(set, gw, gh, k % gw, k / gw).len() == 1).collect();
    for end in ends {
        // (the line's last few half cells, to see its direction and not meet itself)
        let mut back = vec![end];
        while back.len() < 5 {
            let at = *back.last().unwrap_or(&end);
            let next: Vec<usize> = neighbours(set, gw, gh, at % gw, at / gw).into_iter().map(|(x, y)| x + gw * y).filter(|k| !back.contains(k)).collect();
            if next.len() != 1 {
                break;
            }
            back.push(next[0]);
        }
        if back.len() < 3 {
            continue;
        }
        let (e, b) = (middle(end, gw), middle(*back.last().unwrap_or(&end), gw));
        let len = ((e[0] - b[0]).powi(2) + (e[1] - b[1]).powi(2)).sqrt().max(1e-9);
        let d = [(e[0] - b[0]) / len, (e[1] - b[1]) / len];
        let mut path = Vec::new();
        for step in 1..=(2 * reach) {
            let p = [e[0] + d[0] * step as f64 / 2.0, e[1] + d[1] * step as f64 / 2.0];
            let (i, j) = (p[0].floor() as i64, p[1].floor() as i64);
            if i < 0 || j < 0 || i >= gw as i64 || j >= gh as i64 {
                break;
            }
            let k = i as usize + gw * j as usize;
            if back.contains(&k) || path.contains(&k) {
                continue;
            }
            // (a half cell beside the line's own end is not another line)
            let touches_own = back.iter().any(|&o| ((o % gw) as i64 - i).abs() <= 1 && ((o / gw) as i64 - j).abs() <= 1);
            if set[k] && !touches_own {
                for q in path {
                    set[q] = true;
                }
                break;
            }
            path.push(k);
        }
    }
}

/// The eight half cells round `(i, j)` that are on a `gw` by `gh` grid.
pub(super) fn around8(i: usize, j: usize, gw: usize, gh: usize) -> impl Iterator<Item = (usize, usize)> {
    (-1i64..=1).flat_map(move |dj| (-1i64..=1).map(move |di| (di, dj))).filter(|d| *d != (0, 0)).map(move |(di, dj)| (i as i64 + di, j as i64 + dj)).filter(move |(x, y)| *x >= 0 && *y >= 0 && *x < gw as i64 && *y < gh as i64).map(|(x, y)| (x as usize, y as usize))
}

/// How deep each set place of `set` is in it: 1 at its edge (beside a
/// place not set, or the grid's edge), counting in steps of eight
/// neighbours; 0 where not set. Two passes, as a chamfer distance is.
pub(super) fn chamfer(gw: usize, gh: usize, set: &[bool]) -> Vec<u32> {
    let mut d: Vec<u32> = set.iter().map(|s| if *s { u32::MAX / 2 } else { 0 }).collect();
    let at = |d: &Vec<u32>, x: i64, y: i64| if x < 0 || y < 0 || x >= gw as i64 || y >= gh as i64 { 0 } else { d[(x + gw as i64 * y) as usize] };
    for y in 0..gh as i64 {
        for x in 0..gw as i64 {
            let k = (x + gw as i64 * y) as usize;
            if set[k] {
                let m = at(&d, x - 1, y).min(at(&d, x, y - 1)).min(at(&d, x - 1, y - 1)).min(at(&d, x + 1, y - 1));
                d[k] = d[k].min(m + 1);
            }
        }
    }
    for y in (0..gh as i64).rev() {
        for x in (0..gw as i64).rev() {
            let k = (x + gw as i64 * y) as usize;
            if set[k] {
                let m = at(&d, x + 1, y).min(at(&d, x, y + 1)).min(at(&d, x + 1, y + 1)).min(at(&d, x - 1, y + 1));
                d[k] = d[k].min(m + 1);
            }
        }
    }
    d
}

/// Thin `set` to lines a half cell wide down its middle: Zhang and Suen's
/// thinning (Communications of the ACM 27(3), 1984), two sub-passes a
/// round until nothing changes.
pub(super) fn thin(gw: usize, gh: usize, set: &mut [bool]) {
    let get = |s: &[bool], x: i64, y: i64| x >= 0 && y >= 0 && x < gw as i64 && y < gh as i64 && s[(x + gw as i64 * y) as usize];
    loop {
        let mut changed = false;
        for pass in 0..2 {
            let mut gone = Vec::new();
            for y in 0..gh as i64 {
                for x in 0..gw as i64 {
                    if !set[(x + gw as i64 * y) as usize] {
                        continue;
                    }
                    // P2 to P9, clockwise from above
                    let p = [get(set, x, y - 1), get(set, x + 1, y - 1), get(set, x + 1, y), get(set, x + 1, y + 1), get(set, x, y + 1), get(set, x - 1, y + 1), get(set, x - 1, y), get(set, x - 1, y - 1)];
                    let b = p.iter().filter(|v| **v).count();
                    let a = (0..8).filter(|&k| !p[k] && p[(k + 1) % 8]).count();
                    let (c, d) = if pass == 0 { (p[0] && p[2] && p[4], p[2] && p[4] && p[6]) } else { (p[0] && p[2] && p[6], p[0] && p[4] && p[6]) };
                    if (2..=6).contains(&b) && a == 1 && !c && !d {
                        gone.push((x + gw as i64 * y) as usize);
                    }
                }
            }
            for k in &gone {
                set[*k] = false;
            }
            changed |= !gone.is_empty();
        }
        if !changed {
            break;
        }
    }
    // (then each corner of a staircase taken away, one at a time: a place whose neighbours stay joined without it
    // (counting two beside it, one up or down and one across, as joined through their corners) and that is no end
    // of a line. Zhang and Suen leave the corners, and each is a place with three neighbours, which `trace` takes
    // for a junction: a line traced at a sample a pixel was then cut into chains a few samples long, each smoothed
    // alone with its ends held, and laid as a wobbling band)
    for y in 0..gh as i64 {
        for x in 0..gw as i64 {
            if !set[(x + gw as i64 * y) as usize] {
                continue;
            }
            let mut p = [get(set, x, y - 1), get(set, x + 1, y - 1), get(set, x + 1, y), get(set, x + 1, y + 1), get(set, x, y + 1), get(set, x - 1, y + 1), get(set, x - 1, y), get(set, x - 1, y - 1)];
            let b = p.iter().filter(|v| **v).count();
            for k in [1, 3, 5, 7] {
                p[k] |= p[k - 1] && p[(k + 1) % 8];
            }
            let a = (0..8).filter(|&k| !p[k] && p[(k + 1) % 8]).count();
            if b >= 2 && a == 1 {
                set[(x + gw as i64 * y) as usize] = false;
            }
        }
    }
}

/// The set places of `set` beside `(i, j)`, of its eight.
pub(super) fn neighbours(set: &[bool], gw: usize, gh: usize, i: usize, j: usize) -> Vec<(usize, usize)> {
    around8(i, j, gw, gh).filter(|(x, y)| set[x + gw * y]).collect()
}

/// Take away each spur of a thinned `set` shorter than `shortest` half
/// cells: a line from a free end to a junction, which the thinning leaves
/// where a line had a bump.
pub(super) fn prune(gw: usize, gh: usize, set: &mut [bool], shortest: usize) {
    for start in 0..gw * gh {
        if !set[start] || neighbours(set, gw, gh, start % gw, start / gw).len() != 1 {
            continue;
        }
        let mut path = vec![start];
        let mut at = start;
        loop {
            let next: Vec<usize> = neighbours(set, gw, gh, at % gw, at / gw).into_iter().map(|(x, y)| x + gw * y).filter(|k| !path.contains(k)).collect();
            if next.len() != 1 || path.len() > shortest {
                // (a junction reached: the spur is the path before it; a free end at both ends is a short line, kept)
                if next.len() > 1 && path.len() <= shortest {
                    for k in &path {
                        set[*k] = false;
                    }
                }
                break;
            }
            at = next[0];
            if neighbours(set, gw, gh, at % gw, at / gw).len() > 2 {
                if path.len() <= shortest {
                    for k in &path {
                        set[*k] = false;
                    }
                }
                break;
            }
            path.push(at);
        }
    }
}

/// The middle of sample `k` of a `gw`-wide grid, in samples.
pub(super) fn middle(k: usize, gw: usize) -> [f64; 2] {
    [(k % gw) as f64 + 0.5, (k / gw) as f64 + 0.5]
}

/// The lines of a thinned `set` as chains of points (in samples), each from
/// a free end or a junction to the next, and each closed loop once.
pub(super) fn trace(gw: usize, gh: usize, set: &[bool]) -> Vec<Vec<[f64; 2]>> {
    let degree = |k: usize| neighbours(set, gw, gh, k % gw, k / gw).len();
    let node = |k: usize| degree(k) != 2;
    let mut seen = vec![false; gw * gh];
    let mut chains = Vec::new();
    let walk = |from: usize, first: usize, seen: &mut Vec<bool>| -> Vec<[f64; 2]> {
        let mut chain = vec![middle(from, gw), middle(first, gw)];
        let (mut prev, mut at) = (from, first);
        while !node(at) {
            seen[at] = true;
            let next = neighbours(set, gw, gh, at % gw, at / gw).into_iter().map(|(x, y)| x + gw * y).find(|k| *k != prev && (!seen[*k] || node(*k) || *k == from));
            let Some(next) = next else { break };
            chain.push(middle(next, gw));
            if next == from || seen[next] && !node(next) {
                break;
            }
            (prev, at) = (at, next);
        }
        chain
    };
    for k in (0..gw * gh).filter(|&k| set[k] && node(k)) {
        if degree(k) == 0 {
            // (a lone half cell: a dot of lead)
            let m = middle(k, gw);
            chains.push(vec![m, m]);
            continue;
        }
        for (x, y) in neighbours(set, gw, gh, k % gw, k / gw) {
            let q = x + gw * y;
            if node(q) {
                if k < q {
                    chains.push(vec![middle(k, gw), middle(q, gw)]);
                }
            } else if !seen[q] {
                chains.push(walk(k, q, &mut seen));
            }
        }
    }
    // (closed loops with no junction on them)
    for k in 0..gw * gh {
        if set[k] && !seen[k] && !node(k) {
            let first = neighbours(set, gw, gh, k % gw, k / gw)[0];
            seen[k] = true;
            chains.push(walk(k, first.0 + gw * first.1, &mut seen));
        }
    }
    chains
}

/// A chain of points simplified to the fewest straight runs within
/// `tolerance` of it (Douglas and Peucker, 1973).
pub(super) fn simplify(chain: &[[f64; 2]], tolerance: f64) -> Vec<[f64; 2]> {
    if chain.len() <= 2 {
        return chain.to_vec();
    }
    let mut keep = vec![false; chain.len()];
    keep[0] = true;
    keep[chain.len() - 1] = true;
    let mut stack = vec![(0, chain.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (mut far, mut at) = (0.0, a);
        for k in a + 1..b {
            let d = to_segment(chain[k], chain[a], chain[b]);
            if d > far {
                (far, at) = (d, k);
            }
        }
        if far > tolerance {
            keep[at] = true;
            stack.push((a, at));
            stack.push((at, b));
        }
    }
    chain.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

/// How far `p` is from the segment `a` to `b` along the axis the segment
/// runs across: up or down from a segment nearer level than upright,
/// across from one nearer upright; nothing past its ends (a square end,
/// at a whole cell along its run: see `laid`). A square cap round each
/// point stood out of the band at every joint of a smoothed chain, a bump
/// a cell apart that the bricks laid as a tooth.
///
/// A band of lead within half a cell of its line by this measure is a cell
/// thick in the cells it crosses, whatever its slope: a run at 1 in 3 is
/// then exactly an upright ramp three cells long over an upturned one, and
/// a run at 45 degrees a row of wedge pairs, where a band a cell wide at
/// right angles to its line (the plain distance) covers a cell at 45
/// degrees nine tenths and its neighbours a twentieth, and was laid as a
/// checker of cubes touching at their corners, with lone wedges sticking
/// out where the cover came near a half (the user, on round 3's first
/// sheet: "jagged small triangles jutting out of the tracing").
pub(super) fn across_band(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    // (u along the segment's main axis, v across it)
    let (u, v) = if dx.abs() >= dy.abs() { (0, 1) } else { (1, 0) };
    let (du, dv) = (b[u] - a[u], b[v] - a[v]);
    let t = if du != 0.0 { (p[u] - a[u]) / du } else { 0.0 };
    if du == 0.0 {
        return (p[0] - a[0]).abs().max((p[1] - a[1]).abs());
    }
    // (past an end, nothing: a chain's segments meet end to end, so it is one even band with no bump at each joint)
    let past = if t < 0.0 { -t } else { t - 1.0 } * du.abs();
    if past > 1e-9 {
        return f64::INFINITY;
    }
    (p[v] - a[v] - t * dv).abs()
}

/// How far `p` is from the segment `a` to `b`.
pub(super) fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
}

/// The lead's smooth curves, for asking how far a place is from them:
/// segments kept in buckets of 4 cells so that each place looks at those
/// near it alone; past `reach` cells from any the answer is the same,
/// which is all the lead's layer and the cells' colours read.
pub(super) struct Near<'a> {
    segments: &'a [([f64; 2], [f64; 2])],
    buckets: Vec<Vec<u32>>,
    bw: usize,
    bh: usize,
    lead: f64,
    reach: f64,
}

const BUCKET: f64 = 4.0;

impl<'a> Near<'a> {
    pub(super) fn of(w: usize, h: usize, segments: &'a [([f64; 2], [f64; 2])], lead: f64) -> Near<'a> {
        let reach = lead / 2.0 + 2.0;
        let (bw, bh) = ((w as f64 / BUCKET).ceil() as usize + 1, (h as f64 / BUCKET).ceil() as usize + 1);
        let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); bw * bh];
        for (k, (a, b)) in segments.iter().enumerate() {
            let lo = [(a[0].min(b[0]) - reach).max(0.0), (a[1].min(b[1]) - reach).max(0.0)];
            let hi = [a[0].max(b[0]) + reach, a[1].max(b[1]) + reach];
            for by in (lo[1] / BUCKET) as usize..=((hi[1] / BUCKET) as usize).min(bh - 1) {
                for bx in (lo[0] / BUCKET) as usize..=((hi[0] / BUCKET) as usize).min(bw - 1) {
                    buckets[bx + bw * by].push(k as u32);
                }
            }
        }
        Near { segments, buckets, bw, bh, lead, reach }
    }

    /// How far `p` (cells) is outside the lead: its distance from the
    /// nearest segment less half the lead's width (negative inside).
    pub(super) fn depth(&self, p: [f64; 2]) -> f64 {
        let bucket = &self.buckets[((p[0] / BUCKET) as usize).min(self.bw - 1) + self.bw * ((p[1] / BUCKET) as usize).min(self.bh - 1)];
        bucket.iter().map(|&k| across_band(p, self.segments[k as usize].0, self.segments[k as usize].1)).fold(self.reach, f64::min) - self.lead / 2.0
    }
}

/// The lead's own layer of a `w` by `h` picture (see [`Picture::ridge`]):
/// at each point of the half-cell lattice, how far it is outside the lead
/// (see [`Near::depth`]).
pub(super) fn ridge(w: usize, h: usize, near: &Near, threads: Threads) -> Vec<f32> {
    let (fw, fh) = (2 * w + 1, 2 * h + 1);
    threads
        .map(fh, 32, |j| (0..fw).map(|i| near.depth([i as f64 / 2.0, j as f64 / 2.0]) as f32).collect::<Vec<f32>>())
        .into_iter()
        .flatten()
        .collect()
}
