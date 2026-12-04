//! The real-glass cut: a picture's parts cut into pieces as a glazier cuts
//! them, and not on a grid.
//!
//! Real pieces are small and long, 1.3 by 2.5 to 5 cm in 13th-century
//! glass, two to four times as long as wide, and laid along the lines of
//! the drawing (brickloft-notes/windows-research/report.md, 4.1 and 5.1).
//! The report's rule, followed here: scatter points about 5 to 7 cells
//! apart, stretched along the drawing's direction where they lie, take the
//! cells nearest each point, and draw lead between them; every change of
//! colour is a lead line already, since each piece lies inside one part.
//!
//! The points are thrown as darts: the cells in an order drawn from the
//! seed, each kept as a point where no point of its part lies inside the
//! ellipse about it, [`ACROSS`] by [`STRETCH`] times that, long along the
//! drawing. A grid of points with a stretched distance would not do: the
//! pieces of a lattice keep the lattice's shape whatever distance is
//! measured. Then each cell joins the point of its part nearest by the same
//! stretched distance, and a sliver left over is joined to the piece of its
//! part beside it ([`join_slivers`]).
//!
//! A drawing that repeats (a rose window's compartments) gives each cell
//! its place in the one compartment it repeats (`at`) and which copy it is
//! in (`copy`): the points are thrown in the first copy alone (`canon`) and
//! every copy is cut alike, as a glazier cuts each compartment of a rose
//! from one cartoon.

use super::stained::{mix, Picture, OUTSIDE};
use glam::DVec2;

/// How many times longer than wide a piece is: two, the short end of the
/// report's two to four, since a piece five cells wide and more than ten
/// long would cross most of a small window's parts.
pub const STRETCH: f64 = 2.0;

/// How far apart a piece's points are across the drawing, from the Piece
/// size setting: three quarters of it, 6 at the usual 8, inside the
/// report's 5 to 7, and never under 4, a piece of three cells of glass and
/// one of lead.
pub fn across(piece: i32) -> f64 {
    (piece as f64 * 0.75).max(4.0)
}

/// A cell to be cut: its part (`OUTSIDE` for none), its place where its
/// pieces are laid out (in cells), which way the drawing runs there (a
/// unit vector), which copy of a repeated drawing it is in, and whether it
/// is in the first copy, where the points are thrown.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub part: u32,
    pub at: DVec2,
    pub along: DVec2,
    pub copy: u32,
    pub canon: bool,
}

/// Which piece each cell is in: a key, the same for the cells of one piece
/// (and `u64::MAX` outside). `wide` is how far apart the points lie across
/// the drawing; along it they lie [`STRETCH`] times as far.
pub fn cut(cells: &[Cell], wide: f64, seed: u64) -> Vec<u64> {
    let long = wide * STRETCH;
    // (how near a place is to a point, 1 at the edge of the ellipse about it)
    let near = |d: DVec2, along: DVec2| {
        let (u, v) = (d.dot(along) / long, d.perp_dot(along) / wide);
        u * u + v * v
    };
    // the points, in buckets a long side across, so that a point's
    // neighbours are in the nine buckets about it
    let bucket = |p: DVec2| ((p.x / long).floor() as i64, (p.y / long).floor() as i64);
    let mut buckets: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
    let mut points: Vec<(u32, DVec2)> = Vec::new();
    let mut order: Vec<usize> = (0..cells.len()).filter(|&i| cells[i].canon && cells[i].part != OUTSIDE).collect();
    order.sort_by_key(|&i| mix(seed, i as u64));
    for i in order {
        let c = cells[i];
        let (bx, by) = bucket(c.at);
        let crowded = (-1..=1).any(|dy| (-1..=1).any(|dx| buckets.get(&(bx + dx, by + dy)).is_some_and(|b| b.iter().any(|&k| points[k].0 == c.part && near(points[k].1 - c.at, c.along) < 1.0))));
        if !crowded {
            buckets.entry((bx, by)).or_default().push(points.len());
            points.push((c.part, c.at));
        }
    }
    // each cell to the nearest point of its part, by the stretched distance at the cell
    cells
        .iter()
        .map(|c| {
            if c.part == OUTSIDE {
                return u64::MAX;
            }
            let (bx, by) = bucket(c.at);
            let mut best = (f64::INFINITY, u32::MAX);
            for dy in -2..=2 {
                for dx in -2..=2 {
                    for &k in buckets.get(&(bx + dx, by + dy)).into_iter().flatten() {
                        let d = near(points[k].1 - c.at, c.along);
                        if points[k].0 == c.part && d < best.0 {
                            best = (d, k as u32);
                        }
                    }
                }
            }
            (c.part as u64) << 40 | (c.copy as u64 & 0xff_ffff) << 16 | (best.1 as u64 & 0xffff)
        })
        .collect()
}

/// Which way the drawing runs at each cell of a `w` by `h` map of parts:
/// along the edge of its part nearest it, so that pieces lie along a
/// part's outline as glass follows the lead of a drawing (a narrow part's
/// pieces run its length, a lancet's ground runs up beside its jambs).
/// Found by passing each edge cell's place inward, each cell keeping the
/// nearest it is given (an approximate distance map, near enough to point
/// a piece). Cells outside are given straight up.
pub fn along_edges(w: usize, h: usize, part: &[u32]) -> Vec<DVec2> {
    let at = |i: usize| DVec2::new((i % w) as f64, (i / w) as f64);
    let differs = |i: usize, n: Option<usize>| n.is_none_or(|n| part[n] != part[i]);
    let step = |i: usize, dx: isize, dy: isize| {
        let (x, y) = ((i % w) as isize + dx, (i / w) as isize + dy);
        (x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h).then(|| x as usize + w * y as usize)
    };
    let mut nearest: Vec<Option<usize>> = vec![None; w * h];
    let mut normal = vec![DVec2::ZERO; w * h];
    let mut queue = std::collections::VecDeque::new();
    for i in (0..w * h).filter(|&i| part[i] != OUTSIDE) {
        // (an edge cell's outward normal: the sum of the ways to the cells of other parts about it)
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            if differs(i, step(i, dx, dy)) {
                normal[i] += DVec2::new(dx as f64, dy as f64);
            }
        }
        if normal[i] != DVec2::ZERO || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| differs(i, step(i, dx, dy))) {
            nearest[i] = Some(i);
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        let Some(from) = nearest[i] else { continue };
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let Some(n) = step(i, dx, dy).filter(|&n| part[n] == part[i]) else { continue };
            let better = nearest[n].is_none_or(|was| (at(n) - at(from)).length_squared() < (at(n) - at(was)).length_squared());
            if better {
                nearest[n] = Some(from);
                queue.push_back(n);
            }
        }
    }
    (0..w * h)
        .map(|i| match nearest[i] {
            _ if part[i] == OUTSIDE => DVec2::Y,
            Some(from) if from != i => (at(i) - at(from)).perp().normalize_or(DVec2::Y),
            Some(from) => normal[from].perp().normalize_or(DVec2::Y),
            None => DVec2::Y,
        })
        .collect()
}

/// Join every piece of fewer than `least` cells to the piece of its own
/// part beside it that it shares the longest edge with, where there is
/// one: a sliver where a part's edge cuts a piece's corner off is not a
/// piece a glazier would cut. A part smaller than `least` is left whole,
/// a jewel of one piece. `key` is each cell's piece key (as [`cut`] gives,
/// the part in its top bits), changed in place.
pub fn join_slivers(w: usize, h: usize, key: &mut [u64], part: &[u32], least: usize) {
    for _ in 0..2 {
        let keys: Vec<Option<u64>> = key.iter().map(|k| (*k != u64::MAX).then_some(*k)).collect();
        let pieces = Picture::of(w, h, &keys, |_| 1);
        let mut size = vec![0usize; pieces.colour.len()];
        for &p in pieces.piece.iter().filter(|p| **p != OUTSIDE) {
            size[p as usize] += 1;
        }
        // for each small piece, the length of edge it shares with each piece of its part beside it
        let mut shared: std::collections::HashMap<u32, std::collections::HashMap<u32, usize>> = std::collections::HashMap::new();
        for i in 0..w * h {
            let p = pieces.piece[i];
            if p == OUTSIDE || size[p as usize] >= least {
                continue;
            }
            let (x, y) = (i % w, i / w);
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx < w && ny < h {
                    let n = nx + w * ny;
                    let q = pieces.piece[n];
                    if q != OUTSIDE && q != p && part[n] == part[i] {
                        *shared.entry(p).or_default().entry(q).or_default() += 1;
                    }
                }
            }
        }
        if shared.is_empty() {
            return;
        }
        // (the key of the piece each small one joins: that of a cell of it)
        let mut key_of = vec![u64::MAX; pieces.colour.len()];
        for i in 0..w * h {
            if pieces.piece[i] != OUTSIDE {
                key_of[pieces.piece[i] as usize] = key[i];
            }
        }
        let into: std::collections::HashMap<u32, u64> = shared.iter().map(|(p, round)| (*p, key_of[*round.iter().max_by_key(|(q, n)| (**n, std::cmp::Reverse(**q))).map(|(q, _)| q).unwrap_or(p) as usize])).collect();
        for i in 0..w * h {
            if let Some(k) = into.get(&pieces.piece[i]) {
                key[i] = *k;
            }
        }
    }
}
