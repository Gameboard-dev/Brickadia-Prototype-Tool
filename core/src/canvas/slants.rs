//! Slopes in a picture laid as ramps: where the cells of a window drawn
//! from a picture (see [`super::pixels`]) step along an edge that the
//! picture itself draws straight or smooth, a run of those cells is cut on
//! the slant, one colour on each side of the slope, as a stretched ramp of
//! each (the user, 2026-11-23: "merge them into ramps/rectangles").
//!
//! The rule is the user's faithfulness: **a cell is cut only where the
//! picture shows the cut.** Each run is checked against the picture
//! sampled [`SUB`] by [`SUB`] times in every cell, finer than the cells:
//!
//! - the run is a box of `n` cells by 1 (or 1 by `n`), cut corner to
//!   corner, so the slope is 1 over `n` (or `n` over 1), the steps of a
//!   staircase of constant pattern;
//! - the samples either side of the cut are each of one colour, these two
//!   colours at least [`LEAST_EDGE`] apart (an edge the eye sees), each
//!   side's samples on the whole within [`MOST_SPREAD`] of its colour;
//! - in no cell of the run are more than [`MOST_WRONG`] of its samples
//!   nearer the colour of the other side than of their own: the ramp puts
//!   the wrong colour on at most a fifth of any cell;
//! - the cut puts the wrong colour on at most three quarters of the
//!   samples the cells left whole do (each cell whole shows the colour most
//!   of its samples are nearer);
//! - no straight line along the grid, across or up between two of the
//!   run's columns or rows of samples, puts as few samples on the wrong
//!   side as the cut does: a ramp is only for a slope, and an edge along the
//!   grid that falls mid-cell, cut on the slant, is a saw-tooth strip
//!   (canvas93's marker; such a cell takes the side covering more of it,
//!   see [`super::pixels::straight_edge`]);
//! - and it does not cross the picture's edge, wrong on both of its sides:
//!   a chain of such cuts, each passing the rules above, draws a saw of
//!   teeth ("jagged triangles jutting out", the user on round 3).
//!
//! Where no run passes, the staircase stays: cubes are the faithful
//! fallback. Runs are taken best first (the most nearer the picture), no
//! two sharing a cell.
//!
//! Each side of a cut takes the colour of the piece (see
//! [`super::pixels::regions`]) beside the run at that end, where that colour is
//! the side's own, so that the ramp is one with the piece's cells beside
//! it and runs on with them (`fit_volume::join_alike`); where the piece's
//! colour is not the side's (a cell that was the mean of both sides), the
//! side's own colour, the mean of its samples.

use super::pixels::{distance, light, oklab, Regions};
use crate::par::Threads;

/// Samples a cell each way: 25 a cell, so a share of a cell is told to
/// within a twenty-fifth.
pub const SUB: usize = 5;

/// The longest run cut as one ramp, in cells: slopes from 1 in 1 to 1 in
/// 8. A gentler slope than that is steps of eight cells and more, which
/// read as level runs with a step, and a run so long seldom stays on one
/// straight edge of a picture.
pub const MOST_RUN: usize = 8;

/// The least difference of colour across a cut, in Oklab: three times the
/// least difference the eye sees side by side (about 0.02), so that the
/// edge cut is one that shows, and shading within a piece is never cut.
pub const LEAST_EDGE: f32 = 0.06;

/// How far a side's samples may be from the side's colour on the whole
/// (their mean distance, in Oklab): a little over the least difference the
/// eye sees, room for a photograph's grain, where a side holding two
/// colours (a third piece running into the run) is two to five times this.
pub const MOST_SPREAD: f32 = 0.035;

/// The largest share of any cell of a run that may be the wrong colour
/// once it is cut: a fifth, five samples of 25. Chosen by the test
/// `a_straight_edge_is_cut_and_an_edge_off_the_lattice_is_not`: an edge
/// lying on the cut's own line (the picture's slope through the lattice
/// points) leaves a few samples of each cell wrong only where the picture's
/// pixels blur the edge (none to three), and an edge half a cell off the
/// line leaves a quarter of its cells' samples or more wrong, and is not
/// cut. A tenth refused true edges whose pixels blur them; a third took
/// edges off the line.
pub const MOST_WRONG: f64 = 0.2;

/// How many of a cell's samples a straight line along the grid may put on
/// the wrong side and still be taken for the picture's edge (see
/// [`measure`]): two of 25, the samples a picture's pixels blur. An edge
/// at 45 degrees drawn in pixels a quarter of a cell wide puts six or more of
/// a cell's samples on the wrong side of any such line, and its cut may be
/// wrong on as many, so without this bound the line took such slopes for
/// edges along the grid: of the rose's cells at 200 across, 20.1 per cent
/// were cut before the rule, 13.5 with the line alone and 16.3 with this
/// bound. The art nouveau ornament's fell from 8.6 to 2.1 per cent, the
/// saw-tooth columns along each of its upright and level lead lines gone
/// (brickloft-notes/canvas96, `sheet-ornament*/close-up.png`).
const ALONG_GRID: usize = 2;

/// How near the cut a sample is left out of the measures, in cells: a
/// picture's pixels blur an edge over about a pixel, and a sample within
/// this of the line is a mixture of both sides, which neither colour is.
const BAND: f64 = 0.12;

/// A run of cells cut on the slant: the box of cells `min`, `ext` (`n` by
/// 1 or 1 by `n`, across and up from the face's low corner), the corner of
/// the box (bit 0 high across, bit 1 high up) whose triangle `sides[0]`
/// fills, and each side's colour. The two sides are laid as two ramps in
/// the face's one pane, sharing the run's box, one each side of its
/// diagonal (`glass::forms::Tinted::cut`), so the face stays flush.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slant {
    pub min: [usize; 2],
    pub ext: [usize; 2],
    pub corner: u8,
    pub sides: [Side; 2],
}

/// A side of a [`Slant`]: the piece whose colour it takes, or its own
/// colour (linear light).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Piece(u32),
    Own([f32; 3]),
}

/// Whether the place `(s, t)` (0 to 1 across and up a box) is on the side
/// of the box's cut that holds `corner`, and how far from the cut, in
/// cells, for a box `ext` cells (positive on that side).
fn side_of(corner: u8, s: f64, t: f64, ext: [usize; 2]) -> f64 {
    let (a, b) = (if corner & 1 == 1 { s } else { 1.0 - s }, if corner & 2 == 2 { t } else { 1.0 - t });
    let (ex, ey) = (ext[0] as f64, ext[1] as f64);
    // (the line a + b = 1 in cells: a ex across and b ey up; its distance in cells)
    (a + b - 1.0) * ex * ey / (ex * ex + ey * ey).sqrt()
}

thread_local! {
    /// Whether windows built on this thread are cut on the slant: always,
    /// but for the sheet that shows a window with its slants beside the
    /// same window in cubes alone (see [`without`]).
    static CUT: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// `f`, with windows built on this thread left in cubes, not cut on the
/// slant: for the sheet comparing the two (`editor/examples/picture_sheet.rs`).
pub fn without<T>(f: impl FnOnce() -> T) -> T {
    CUT.with(|c| c.set(false));
    let out = f();
    CUT.with(|c| c.set(true));
    out
}

/// A cell's samples in Oklab, [`SUB`] by [`SUB`], rows from its low edge up.
type Samples = [[f32; 3]; SUB * SUB];

/// Where each sample of a run lies against its cut: for each of the run's
/// cells in turn, each of its samples' side (1 on the side away from the
/// cut's corner) and whether it is within [`BAND`] of the cut; and whether
/// each side holds enough of the samples outside the band to be measured
/// (`balanced`). It depends only on the run's length, its way and its
/// corner, so it is worked out once for each of those and not once for
/// every place a run is tried, where it was a third of the search's work.
struct Geometry {
    places: Vec<(usize, bool)>,
    balanced: bool,
}

impl Geometry {
    fn of(ext: [usize; 2], corner: u8) -> Geometry {
        let run = ext[0].max(ext[1]);
        let mut places = Vec::with_capacity(run * SUB * SUB);
        let mut count = [0usize; 2];
        for k in 0..run {
            let (cx, cy) = if ext[0] > 1 { (k, 0) } else { (0, k) };
            for q in 0..SUB * SUB {
                let u = (cx as f64 + ((q % SUB) as f64 + 0.5) / SUB as f64) / ext[0] as f64;
                let v = (cy as f64 + ((q / SUB) as f64 + 0.5) / SUB as f64) / ext[1] as f64;
                let d = side_of(corner, u, v, ext);
                let (side, band) = ((d < 0.0) as usize, d.abs() < BAND);
                places.push((side, band));
                if !band {
                    count[side] += 1;
                }
            }
        }
        let total = count[0] + count[1];
        Geometry { places, balanced: count.iter().all(|&c| (c as f64) >= 0.15 * total as f64) }
    }
}

/// The slants of a face `w` by `h` cells: its pieces `regions`, the cells a
/// slant may cover (`free`: inside the face, and laid as whole cubes with
/// room in front), and the picture at any place in cell units (`sample`,
/// across and up from the face's low corner, linear light).
///
/// The search is shared out over `threads` (see [`crate::par`]): the
/// samples a cell at a time, and the runs by the row they start on. Each
/// run is measured on its own, and the runs found are put in one order
/// (best first, then by place) before any is chosen, so the slants are the
/// same on any number of threads. The search was nine tenths of a window's
/// build from a picture, 0.5 to 3.5 s on one thread for a window 100 to
/// 200 across (brickloft-notes/pixel84/times-before.txt).
pub fn slants(w: usize, h: usize, free: &[bool], regions: &Regions, sample: impl Fn(f64, f64) -> [f32; 3] + Sync, threads: Threads) -> Vec<Slant> {
    if !CUT.with(|c| c.get()) {
        return Vec::new();
    }
    let n = w * h;
    // (each free cell's samples in Oklab, where the cell holds an edge: some sample LEAST_EDGE / 2 from the cell's
    // piece; kept packed, `slot` giving each cell's place among them; a cell's 25 samples take about a microsecond)
    let edged = threads.map_ranges(n, 500, |range| {
        let mut out: Vec<(usize, Samples)> = Vec::new();
        for i in range {
            if !free[i] {
                continue;
            }
            let (x, y) = ((i % w) as f64, (i / w) as f64);
            let s: Samples = std::array::from_fn(|k| oklab(sample(x + ((k % SUB) as f64 + 0.5) / SUB as f64, y + ((k / SUB) as f64 + 0.5) / SUB as f64)));
            let own = regions.lab[regions.of[i] as usize];
            if s.iter().any(|c| distance(*c, own) >= LEAST_EDGE / 2.0) {
                out.push((i, s));
            }
        }
        out
    });
    let mut slot = vec![u32::MAX; n];
    let mut subs: Vec<Samples> = Vec::with_capacity(edged.iter().map(Vec::len).sum());
    for (i, s) in edged.into_iter().flatten() {
        slot[i] = subs.len() as u32;
        subs.push(s);
    }
    // (no edge anywhere, no run to try)
    if subs.is_empty() {
        return Vec::new();
    }
    // (each run's geometry, by its way (level 0, upright 1), its length less one, and its corner)
    let geometry: Vec<[[Geometry; 2]; MOST_RUN]> = (0..2).map(|up| std::array::from_fn(|r| std::array::from_fn(|corner| Geometry::of(if up == 1 { [1, r + 1] } else { [r + 1, 1] }, corner as u8)))).collect();
    // (every run that passes, by the row it starts on: a run starting at a cell with no edge, or reaching one, is
    // not tried, and so neither is any longer run from there; a single cell is tried once, as a level run)
    let found = threads.map_ranges(h, 2, |rows| {
        let mut found: Vec<(f64, Slant, [[f32; 3]; 2])> = Vec::new();
        let mut cells: [&Samples; MOST_RUN] = [&subs[0]; MOST_RUN];
        for y in rows {
            for x in 0..w {
                for upright in [false, true] {
                    for run in 1..=MOST_RUN {
                        let ext = if upright { [1, run] } else { [run, 1] };
                        if x + ext[0] > w || y + ext[1] > h {
                            break;
                        }
                        let i = if upright { x + w * (y + run - 1) } else { x + run - 1 + w * y };
                        if slot[i] == u32::MAX {
                            break;
                        }
                        cells[run - 1] = &subs[slot[i] as usize];
                        if upright && run == 1 {
                            continue;
                        }
                        // (the two cuts: rising, the triangle at the corner low up and high across against its opposite; falling, at the low corner)
                        for corner in [1u8, 0u8] {
                            if let Some(c) = measure([x, y], ext, corner, &cells[..run], &geometry[upright as usize][run - 1][corner as usize]) {
                                found.push(c);
                            }
                        }
                    }
                }
            }
        }
        found
    });
    let mut found: Vec<(f64, Slant, [[f32; 3]; 2])> = found.into_iter().flatten().collect();
    // (best first, then by place, so that the result is the same whatever the order found: no two runs share a
    // place, a length and a corner)
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.min.cmp(&b.1.min)).then(a.1.ext.cmp(&b.1.ext)).then(a.1.corner.cmp(&b.1.corner)));
    let mut taken = vec![false; n];
    let mut chosen = Vec::new();
    for (_, slant, labs) in found {
        let cells: Vec<usize> = (0..slant.ext[1]).flat_map(|j| (0..slant.ext[0]).map(move |i| (i, j))).map(|(i, j)| slant.min[0] + i + w * (slant.min[1] + j)).collect();
        if cells.iter().any(|&i| taken[i]) {
            continue;
        }
        for &i in &cells {
            taken[i] = true;
        }
        // each side's colour: the piece beside the run at that side's end (the cell across the run's long side
        // from the end cell at the side's corner, wholly that side), where that is the side's own colour
        let beside = |corner: u8| -> Option<u32> {
            let [x, y] = slant.min.map(|v| v as i64);
            let (ex, ey) = (slant.ext[0] as i64, slant.ext[1] as i64);
            let (cu, cv) = (corner & 1 == 1, corner & 2 == 2);
            // (a level run, or a single cell: the cell above or below its end; an upright run: beside its end)
            let (i, j) = if ey == 1 { (if cu { x + ex - 1 } else { x }, if cv { y + 1 } else { y - 1 }) } else { (if cu { x + 1 } else { x - 1 }, if cv { y + ey - 1 } else { y }) };
            (i >= 0 && j >= 0 && (i as usize) < w && (j as usize) < h).then(|| regions.of[i as usize + w * j as usize]).filter(|r| (*r as usize) < regions.lab.len())
        };
        let sides: [Side; 2] = std::array::from_fn(|k| {
            let corner = if k == 0 { slant.corner } else { slant.corner ^ 3 };
            match beside(corner) {
                Some(r) if distance(regions.lab[r as usize], labs[k]) <= MOST_SPREAD => Side::Piece(r),
                _ => Side::Own(light(labs[k])),
            }
        });
        chosen.push(Slant { sides, ..slant });
    }
    chosen
}

/// Whether the box `min`, `ext` (its cells `cells`) cut with `corner`'s
/// triangle on one side is nearer the picture than its cells whole, by the
/// rules of the module's notes: how much nearer, the slant, and each side's
/// colour in Oklab (the corner's side first); `None` where it is not.
fn measure(min: [usize; 2], ext: [usize; 2], corner: u8, cells: &[&Samples], geometry: &Geometry) -> Option<(f64, Slant, [[f32; 3]; 2])> {
    if !geometry.balanced {
        return None;
    }
    // (each sample: its cell's place in the run, its colour, its side, and whether it is within BAND of the cut,
    // left out of the colours' measures)
    let samples = cells.iter().enumerate().flat_map(|(k, s)| s.iter().map(move |c| (k, *c))).zip(&geometry.places).map(|((k, c), &(side, band))| (k, c, side, band));
    let mut sum = [[0f64; 3]; 2];
    let mut count = [0usize; 2];
    for (_, c, side, band) in samples.clone() {
        if band {
            continue;
        }
        count[side] += 1;
        for j in 0..3 {
            sum[side][j] += c[j] as f64;
        }
    }
    let first: [[f32; 3]; 2] = std::array::from_fn(|s| std::array::from_fn(|j| (sum[s][j] / count[s] as f64) as f32));
    // (each side's colour: the samples taken by the colour they are nearer, one step of Lloyd's k-means from the
    // sides' first means, so that a few samples of the other colour across the cut do not tint a side's colour)
    let mut sum = [[0f64; 3]; 2];
    let mut count = [0usize; 2];
    for (_, c, _, band) in samples.clone() {
        if band {
            continue;
        }
        let s = (distance(c, first[1]) < distance(c, first[0])) as usize;
        count[s] += 1;
        for j in 0..3 {
            sum[s][j] += c[j] as f64;
        }
    }
    if count.contains(&0) {
        return None;
    }
    let mean: [[f32; 3]; 2] = std::array::from_fn(|s| std::array::from_fn(|j| (sum[s][j] / count[s] as f64) as f32));
    if distance(mean[0], mean[1]) < LEAST_EDGE {
        return None;
    }
    // (an edge along the grid: each sample's colour, nearer which side's, counted by its column and its row of the
    // run's samples, for the straight line across or up between two columns or rows of them that puts the fewest
    // on the wrong side of it; see the module's notes)
    let (columns, rows) = (ext[0] * SUB, ext[1] * SUB);
    let mut by_column = [[0usize; 2]; MOST_RUN * SUB];
    let mut by_row = [[0usize; 2]; MOST_RUN * SUB];
    for (i, (k, c, _, _)) in samples.clone().enumerate() {
        let nearer = (distance(c, mean[1]) < distance(c, mean[0])) as usize;
        let (q, (cx, cy)) = (i % (SUB * SUB), if ext[0] > 1 { (k, 0) } else { (0, k) });
        by_column[cx * SUB + q % SUB][nearer] += 1;
        by_row[cy * SUB + q / SUB][nearer] += 1;
    }
    let along_grid = [&by_column[..columns], &by_row[..rows]].into_iter().flat_map(|lines| {
        let total = lines.iter().fold([0usize; 2], |t, l| [t[0] + l[0], t[1] + l[1]]);
        (1..lines.len()).map(move |s| {
            let before = lines[..s].iter().fold([0usize; 2], |t, l| [t[0] + l[0], t[1] + l[1]]);
            // (wrong: the first side before the line and the second after it, or the other way)
            (before[1] + total[0] - before[0]).min(before[0] + total[1] - before[1])
        })
    }).min().unwrap_or(usize::MAX);
    // (spread: how far the samples are from the colour they are nearer, each side apart; wrong: a sample on one
    // side of the cut nearer the other side's colour, and of each cell left whole, a sample nearer the colour
    // fewer of the cell's samples are nearer, which a cube of the cell's colour shows wrongly)
    let mut spread = [0f64; 2];
    // (a count for each cell of the run; those past its length stay none, which neither test below counts)
    let mut wrong = [[0usize; 2]; MOST_RUN];
    let mut nearer_count = [[0usize; 2]; MOST_RUN];
    let (mut cut, mut crossed) = (0usize, [0usize; 2]);
    for (k, c, side, band) in samples {
        let (own, other) = (distance(c, mean[side]), distance(c, mean[1 - side]));
        let nearer = (other < own) as usize ^ side;
        nearer_count[k][nearer] += 1;
        cut += (other < own) as usize;
        crossed[side] += (other < own) as usize;
        if band {
            continue;
        }
        spread[nearer] += own.min(other) as f64;
        wrong[k][0] += (other < own) as usize;
        wrong[k][1] += 1;
    }
    if (0..2).any(|s| spread[s] / count[s] as f64 > MOST_SPREAD as f64) {
        return None;
    }
    if wrong.iter().any(|[bad, all]| *all > 0 && *bad as f64 > MOST_WRONG * *all as f64) {
        return None;
    }
    // (the cut must put the wrong colour on at most three quarters of the samples the cubes do, every sample
    // counted: where the cut's line is not the picture's, a chain of runs that each pass the share above draws a
    // saw of teeth, an edge at 45 degrees half a cell off the lattice cut in runs of 1 by 2 as wrong as its cubes)
    let whole: usize = nearer_count.iter().map(|n| n[0].min(n[1])).sum();
    // (a cut that crosses the picture's edge, wrong on both sides, is a tooth whatever it saves: a straight edge
    // lies to one side of a cut off its line, and a curve to one side of its chord)
    if crossed[0].min(crossed[1]) >= 2 && 4 * crossed[0].min(crossed[1]) > cut {
        return None;
    }
    // (a ramp is only for a slope: where a straight line across or up the run puts no more samples on the wrong
    // side than the cut does, and at most ALONG_GRID a cell, the picture's edge runs along the grid, and cutting it on
    // the slant draws a saw)
    if along_grid <= cut && along_grid <= ALONG_GRID * cells.len() {
        return None;
    }
    let sides = [Side::Own([0.0; 3]); 2];
    (4 * cut < 3 * whole).then(|| ((whole - cut) as f64 / (SUB * SUB) as f64, Slant { min, ext, corner, sides }, mean))
}

#[cfg(test)]
mod tests {
    use super::super::pixels::{joined_within, regions, MOST_DETAIL};
    use super::*;

    /// A face of `w` by `h` cells showing, at 8 pixels a cell, blue below
    /// and right of the line `y = x / slope + offset` (in cells) and gold
    /// above: its pieces at the top Detail and its slants.
    fn edge(w: usize, h: usize, slope: f64, offset: f64) -> (Regions, Vec<Slant>) {
        edge_in(8, w, h, slope, offset)
    }

    /// [`edge`] at `per` pixels a cell.
    fn edge_in(per: usize, w: usize, h: usize, slope: f64, offset: f64) -> (Regions, Vec<Slant>) {
        let n = per as f64;
        let (blue, gold) = ([0.02, 0.05, 0.6], [0.8, 0.55, 0.05]);
        let colour = |x: f64, y: f64| if y < x / slope + offset { blue } else { gold };
        // (each cell the mean of its `per` by `per` pixels, each pixel its middle's colour)
        let cells: Vec<[f32; 3]> = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f64, (i / w) as f64);
                let mut s = [0f32; 3];
                for p in 0..per * per {
                    let c = colour(x + ((p % per) as f64 + 0.5) / n, y + ((p / per) as f64 + 0.5) / n);
                    for k in 0..3 {
                        s[k] += c[k] / (n * n) as f32;
                    }
                }
                s
            })
            .collect();
        let inside = vec![true; w * h];
        let r = regions(w, h, &inside, &cells, joined_within(MOST_DETAIL - 4));
        // (the picture at a place: its pixel's colour)
        let pixel = |x: f64, y: f64| colour(((x * n).floor() + 0.5) / n, ((y * n).floor() + 0.5) / n);
        let found = slants(w, h, &inside, &r, pixel, Threads::forced(3));
        // (the same on one thread as on several)
        assert_eq!(found, slants(w, h, &inside, &r, pixel, Threads::ONE));
        (r, found)
    }

    /// An edge along a slope of 1 in 3 through the lattice's points is cut
    /// in ramps three cells long; an edge at 45 degrees half a cell off the
    /// lattice's diagonals (a third of a cell from the nearest cut) is not
    /// on any cut's line, and its cells stay whole; a level edge is never cut.
    #[test]
    fn a_straight_edge_is_cut_and_an_edge_off_the_lattice_is_not() {
        let (_, on) = edge(30, 14, 3.0, 2.0);
        assert!(on.len() >= 8, "{} slants on the edge", on.len());
        assert!(on.iter().all(|s| s.ext == [3, 1]), "{on:?}");
        let (_, off) = edge(20, 20, 1.0, 0.5);
        assert!(off.is_empty(), "{} slants on an edge half a cell off the lattice: {off:?}", off.len());
        let (_, level) = edge(30, 14, 1e9, 6.0);
        assert!(level.is_empty());
        // (each side the colour of the piece at its end, so that it joins it)
        assert!(on.iter().all(|s| s.sides.iter().all(|side| matches!(side, Side::Piece(_)))), "{on:?}");
    }

    /// A 45 degree edge is cut cell by cell into wedges, and so is one
    /// drawn in pixels a quarter to a sixth of a cell, whose steps leave
    /// some samples of each cell on the wrong side of the cut: it is no edge
    /// along the grid ([`ALONG_GRID`]; at a quarter, without it, none was cut).
    #[test]
    fn a_diagonal_edge_is_cut_into_wedges() {
        for per in [8, 6, 5, 4] {
            let (_, on) = edge_in(per, 20, 20, 1.0, 0.0);
            assert!(on.len() >= 15 && on.iter().all(|s| s.ext == [1, 1]), "{per} pixels a cell: {on:?}");
        }
    }

    /// An edge along the grid that falls mid-cell, upright or level, is
    /// never cut on the slant (canvas93's marker: "a column of small
    /// ramps, a saw-tooth strip"), at fine pixels or coarse.
    #[test]
    fn an_edge_along_the_grid_falling_mid_cell_is_not_cut() {
        for per in [8, 3] {
            let (_, level) = edge_in(per, 30, 14, 1e9, 6.5);
            let (_, upright) = edge_in(per, 30, 14, 1e-9, -15.5e9);
            assert!(level.is_empty() && upright.is_empty(), "{per} pixels a cell: {level:?} {upright:?}");
        }
    }
}
