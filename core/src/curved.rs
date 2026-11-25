//! Curved walls of bricks or cobbles, laid on turned grids.
//!
//! The user, 2026-11-25: "For the maze, a more advanced technique is
//! required, which uses multiple rotated brick grids for slightly curved
//! parts of the wall. Same for any curved wall. Brick wall parts on
//! differently rotated grids should meet at their corners, which requires
//! a (local (intra grid)) to global (inter grid) corner coordinate
//! transform. This allows curved brick walls to use 'straight' bricks only
//! rather than ramps (etc) while still looking okay." And: "The segments of
//! wall should be variable lengths to follow the curvature of the
//! circle/spline etc".
//!
//! ## What is done
//!
//! A wall is a band along a curve in a plane of the form's grid, `thick`
//! cells through, pushed through cells `low..high` across the plane. It is
//! cut along its curve into straight segments ([`plan`]). Each segment lies
//! on a grid of its own ([`Turned`]), turned about the plane's axis so that
//! its x axis runs along the segment's chord and its y axis through the
//! wall, and is laid there in cubes alone: no ramp follows the curve.
//!
//! - **Lengths.** From where a segment starts, the furthest point along the
//!   curve whose chord stays within [`TOLERANCE`] of the curve between is
//!   found, so a segment is long where the curve is nearly straight and
//!   short where it bends tightly; the length is then cut back to whole
//!   bricks (or stones) of the pattern where it is a brick or more, which
//!   only brings the chord closer. On a circle every segment is the same
//!   length but the last two of each run, which share what is left evenly.
//! - **Corners.** Each segment's end corners, in its own grid, are carried
//!   into the form's grid (`Turned::point`) and set on the neighbour's: the
//!   two rows of cells at a face of the wall each end on the mitre, the line
//!   that halves the turn between the two chords, so the outer face's rows
//!   run on past the chord's end and the inner face's stop short of it. A
//!   cell the mitre falls in is laid by both (`Segment::holds`), so the
//!   faces close with no gap, the two overlapping inside the wall by under
//!   a cell each, and the corners stand within the tolerance of each other
//!   across the mitre (see `tests`).
//! - **The pattern.** Bricks or cobbles are drawn once, flat, on a sheet
//!   (the maze's `walls::sheet`): a cell of the sheet to each cell along
//!   the wall's middle line, and a course to each cell across the plane.
//!   Every segment reads the sheet where its cells lie along the wall, so
//!   the courses are at the same heights in every segment and run on round
//!   the curve, and the staggers the sheet keeps are kept across the joins.
//!   A grid may be placed at any point, so each segment's grid is moved by
//!   the fraction of a cell its start falls along the sheet, and its cell
//!   `x` is the sheet's column `x` exactly.
//! - **Whole pieces.** A brick or a stone the joint falls through is laid
//!   whole on the side that holds its middle, run straight on past the joint
//!   in that segment's grid, as far as the run leaves the neighbour's face
//!   by no more than [`TOLERANCE`]; past that it is split by the joint.
//!
//! ## Why not ramps
//!
//! A curved wall fitted on one grid follows its curve in long sloped bricks
//! (`fit_planar`), and a pattern laid on that can only colour them: its
//! upright joints show only where one sloped brick ends. Straight bricks on
//! turned grids are what a builder of a real curved wall lays: each a
//! rectangle, with the curve in the joints between.

use crate::shapes::{CellBrick, Special, CUBE};
use glam::{DMat3, DVec2, DVec3};

/// How far a segment's chord may leave the curve between its ends, and how
/// far a brick laid whole past a joint may leave the neighbouring segment's
/// face: half a microbrick, the rounding any fitted surface has.
pub const TOLERANCE: f64 = 0.5;

/// The most a brick or stone is run on past a joint, in its pattern's
/// lengths: past a joint where the wall barely turns, any piece may be.
const MOST_RUN_ON: f64 = 1.0;

/// How finely the curve is followed, in cells: the departure of a chord is
/// measured at points this far apart along it.
const STEP: f64 = 0.25;

/// A part of a build on a grid of its own: its bricks in the grid's cells,
/// and where the grid stands in the form's.
#[derive(Clone, Debug, PartialEq)]
pub struct Turned {
    /// the grid's axes in the form's: its columns are where its x, y and z
    /// point, a turn and never a mirror image
    pub turn: DMat3,
    /// where the grid's origin is, in the form's cells
    pub at: DVec3,
    pub bricks: Vec<CellBrick>,
    /// each brick's colour number, as `spec::Built::shades`
    pub shades: Vec<u8>,
}

impl Turned {
    /// A point of the grid (in its cells) in the form's cells: the local to
    /// global corner transform the user named.
    pub fn point(&self, local: DVec3) -> DVec3 {
        self.at + self.turn * local
    }

    /// The same part with the form mirrored along `axis` about `twice / 2`
    /// (as `spec::build_at` mirrors a form's own bricks). A mirror image of
    /// a turned grid is a turned grid with its bricks mirrored within it:
    /// mirrored across its own y as well, it is a turn again.
    pub fn mirrored(&self, axis: usize, twice: f64) -> Turned {
        let flip = |v: DVec3| {
            let mut v = v;
            v[axis] = -v[axis];
            v
        };
        let mut at = self.at;
        at[axis] = twice - at[axis];
        let turn = DMat3::from_cols(flip(self.turn.x_axis), -flip(self.turn.y_axis), flip(self.turn.z_axis));
        let bricks = self
            .bricks
            .iter()
            .map(|b| {
                let mut b = *b;
                b.min[1] = -b.min[1] - b.ext[1];
                b.mask = crate::shapes::mirror_mask(b.mask, 1);
                b
            })
            .collect();
        Turned { turn, at, bricks, shades: self.shades.clone() }
    }

    /// The same part with the form turned: `point` is where a point of the
    /// form goes. The bricks stay as they are in their grid; the grid turns.
    pub fn turned(&self, point: impl Fn(DVec3) -> DVec3) -> Turned {
        let o = point(DVec3::ZERO);
        let way = |v: DVec3| point(v) - o;
        Turned { turn: DMat3::from_cols(way(self.turn.x_axis), way(self.turn.y_axis), way(self.turn.z_axis)), at: point(self.at), bricks: self.bricks.clone(), shades: self.shades.clone() }
    }

    /// The same part at a coarser brick size: everything `grain` times larger.
    pub fn scaled(&self, grain: i32) -> Turned {
        let bricks = self.bricks.iter().map(|b| CellBrick { min: b.min.map(|v| v * grain), ext: b.ext.map(|v| v * grain), ..*b }).collect();
        Turned { turn: self.turn, at: self.at * grain as f64, bricks, shades: self.shades.clone() }
    }
}

/// The plane a wall's curve lies in: the form's axes `u` and `v` it runs
/// in and `w` it is pushed through, with `sign` saying which way along `w`
/// the turned grids' z points so that each is a turn (`u` cross `v` is
/// `sign` times `w`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub u: usize,
    pub v: usize,
    pub w: usize,
    pub sign: f64,
}

impl Plane {
    /// The plane across `axis`, its two axes as a flat form's (`spec::plane_axes`).
    pub fn across(axis: usize) -> Plane {
        let (u, v) = [(1, 2), (0, 2), (0, 1)][axis.min(2)];
        Plane { u, v, w: axis.min(2), sign: if axis == 1 { -1.0 } else { 1.0 } }
    }

    /// A point of the plane, `w` across it, in the form's cells.
    fn lift(&self, p: DVec2, w: f64) -> DVec3 {
        let mut q = DVec3::ZERO;
        (q[self.u], q[self.v], q[self.w]) = (p.x, p.y, w);
        q
    }
}

/// A wall to be laid on turned grids.
#[derive(Clone, Debug)]
pub struct Wall {
    /// its middle line, in the plane's cells (a cell spans `x..x + 1`)
    pub path: Vec<DVec2>,
    /// whether the line comes round to its start
    pub closed: bool,
    /// how many cells through it is
    pub thick: i32,
    /// the cells it fills across the plane, along the form's `w`
    pub low: i32,
    pub high: i32,
    /// where along the sheet its line starts (see the module's notes)
    pub start: f64,
    /// places along the line, from its start, where a segment must end: where another wall meets it
    pub joints: Vec<f64>,
}

/// A pattern drawn flat, `long` cells along by `tall` across, as the
/// maze's `walls::sheet` draws it (a column after another), with the
/// pieces it is made of: each brick or stone, and the middle of each along.
pub struct Sheet {
    shades: Vec<u8>,
    long: usize,
    tall: usize,
    /// for each cell, the piece it is part of; for mortar, `NONE`
    piece: Vec<u32>,
    /// for each piece, the middle of its cells along the sheet
    middle: Vec<f64>,
}

const NONE: u32 = u32::MAX;

impl Sheet {
    /// The pieces of `shades`: cells of one colour number side by side, but
    /// the ground's (0, the mortar), are one piece.
    pub fn new(shades: Vec<u8>, long: usize, tall: usize) -> Sheet {
        let n = long * tall;
        // (joined by union and find, each cell to the one before it along and across where they are alike)
        let mut parent: Vec<u32> = (0..n as u32).collect();
        fn find(parent: &mut [u32], mut i: u32) -> u32 {
            while parent[i as usize] != i {
                parent[i as usize] = parent[parent[i as usize] as usize];
                i = parent[i as usize];
            }
            i
        }
        for s in 0..long {
            for z in 0..tall {
                let i = s * tall + z;
                if shades[i] == 0 {
                    continue;
                }
                for j in [(s > 0).then(|| i - tall), (z > 0).then(|| i - 1)].into_iter().flatten() {
                    if shades[j] == shades[i] {
                        let (a, b) = (find(&mut parent, i as u32), find(&mut parent, j as u32));
                        parent[a as usize] = b;
                    }
                }
            }
        }
        let mut number = vec![NONE; n];
        let (mut piece, mut sums) = (vec![NONE; n], Vec::<(f64, f64)>::new());
        for i in 0..n {
            if shades[i] == 0 {
                continue;
            }
            let root = find(&mut parent, i as u32) as usize;
            if number[root] == NONE {
                number[root] = sums.len() as u32;
                sums.push((0.0, 0.0));
            }
            piece[i] = number[root];
            let sum = &mut sums[number[root] as usize];
            sum.0 += (i / tall) as f64 + 0.5;
            sum.1 += 1.0;
        }
        Sheet { shades, long, tall, piece, middle: sums.iter().map(|(s, c)| s / c).collect() }
    }

    /// The colour number at column `a` and row `z`; the ground's off the sheet.
    pub fn shade(&self, a: i64, z: usize) -> u8 {
        if a < 0 || a as usize >= self.long || z >= self.tall { 0 } else { self.shades[a as usize * self.tall + z] }
    }

    fn piece_at(&self, a: i64, z: i64) -> u32 {
        if a < 0 || a as usize >= self.long || z < 0 || z as usize >= self.tall { NONE } else { self.piece[a as usize * self.tall + z as usize] }
    }

    /// The middle along of the piece a cell goes with: its own, or for a
    /// cell of mortar the piece it lies under or beside (bricks have their
    /// mortar on their low sides, so first the one over it, then the one
    /// after it along); `None` for mortar with no piece by it.
    fn middle_of(&self, a: i64, z: i64) -> Option<f64> {
        [(a, z), (a, z + 1), (a + 1, z), (a - 1, z), (a, z - 1)].into_iter().map(|(a, z)| self.piece_at(a, z)).find(|p| *p != NONE).map(|p| self.middle[p as usize])
    }
}

/// Whether a pattern is laid on turned grids along a curved wall: bricks and
/// cobblestone, whose pieces are straight-sided blocks. Planks and
/// medallions are a floor's, wrapped on a wall's faces by colour alone.
pub fn laid_turned(mosaic: &crate::pattern::Mosaic) -> bool {
    matches!(crate::pattern::STYLES.get(mosaic.style).map(|s| s.name), Some("bricks" | "cobblestone"))
}

/// The length along a pattern from one brick (or stone) to the next, with
/// its mortar: where a segment may end on a joint of every other course.
pub fn period(mosaic: &crate::pattern::Mosaic) -> f64 {
    let size = mosaic.size.clamp(1, 16) as f64;
    let mortar = if mosaic.mortar { 1.0 } else { 0.0 };
    match crate::pattern::STYLES.get(mosaic.style).map(|s| s.name) {
        Some("cobblestone") => 2.0 * size + 3.0 + mortar,
        // (upright courses: a brick stands on end, and is a course deep along the wall)
        _ if mosaic.upright => (1.5 * size).round() + mortar,
        _ => 4.0 * size + mortar,
    }
}

/// A line followed finely: points [`STEP`] apart or closer, and how far
/// along it each is.
struct Line {
    points: Vec<DVec2>,
    along: Vec<f64>,
}

impl Line {
    fn new(path: &[DVec2], closed: bool) -> Line {
        let mut points = vec![path[0]];
        let ends = path.iter().skip(1).chain(closed.then_some(&path[0]));
        for p in ends {
            let from = *points.last().unwrap();
            let steps = (from.distance(*p) / STEP).ceil().max(1.0) as usize;
            if from.distance(*p) < 1e-9 {
                continue;
            }
            points.extend((1..=steps).map(|k| from.lerp(*p, k as f64 / steps as f64)));
        }
        let along = points.iter().scan((0.0, points[0]), |(s, last), p| {
            *s += last.distance(*p);
            *last = *p;
            Some(*s)
        });
        Line { along: along.collect(), points }
    }

    fn long(&self) -> f64 {
        *self.along.last().unwrap()
    }

    fn at(&self, s: f64) -> DVec2 {
        let k = self.along.partition_point(|a| *a < s).clamp(1, self.points.len() - 1);
        let (a, b) = (self.along[k - 1], self.along[k]);
        let t = if b > a { ((s - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 };
        self.points[k - 1].lerp(self.points[k], t)
    }

    /// How far the line between `a` and `b` (places along it) leaves the
    /// chord between its ends, at the most: the distance to the chord
    /// itself, and not to the line through it, so that a stretch that
    /// comes back on itself (a whole ring, a hairpin) is as far off as it is.
    fn departure(&self, a: f64, b: f64) -> f64 {
        let (p, q) = (self.at(a), self.at(b));
        let chord = q - p;
        let long = chord.length_squared();
        let from = self.along.partition_point(|s| *s <= a);
        let to = self.along.partition_point(|s| *s < b);
        let off = |r: DVec2| {
            let t = if long > 0.0 { ((r - p).dot(chord) / long).clamp(0.0, 1.0) } else { 0.0 };
            r.distance(p + chord * t)
        };
        self.points[from..to.max(from)].iter().map(|r| off(*r)).fold(0.0, f64::max)
    }

    /// Which way the line goes at `s`.
    fn way(&self, s: f64) -> DVec2 {
        let (a, b) = (self.at((s - STEP).max(0.0)), self.at((s + STEP).min(self.long())));
        (b - a).normalize_or_zero()
    }
}

/// Where a wall's line is cut into segments: the places along it, from 0
/// to its length, each segment's chord within `tolerance` of the line, and
/// cut back to whole lengths of `period` where it is one or more.
pub fn plan(path: &[DVec2], closed: bool, joints: &[f64], period: f64, tolerance: f64) -> Vec<f64> {
    let line = Line::new(path, closed);
    cuts(&line, joints, period, tolerance)
}

fn cuts(line: &Line, joints: &[f64], period: f64, tolerance: f64) -> Vec<f64> {
    let long = line.long();
    let mut stops: Vec<f64> = joints.iter().copied().filter(|s| *s > 0.5 && *s < long - 0.5).collect();
    stops.sort_by(f64::total_cmp);
    stops.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    stops.push(long);
    let mut cuts = vec![0.0];
    for stop in stops {
        let first = cuts.len();
        let mut a = *cuts.last().unwrap();
        while stop - a > 1e-9 {
            // the furthest the chord holds to the line, found by halving: the departure grows with the length
            let reach = if line.departure(a, stop) <= tolerance {
                stop
            } else {
                let (mut lo, mut hi) = ((a + 1.0).min(stop), stop);
                if line.departure(a, lo) > tolerance {
                    hi = lo;
                }
                while hi - lo > 0.05 {
                    let mid = (lo + hi) / 2.0;
                    if line.departure(a, mid) <= tolerance {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                lo
            };
            let mut length = reach - a;
            if reach < stop && length >= period {
                length = (length / period).floor() * period;
            }
            a = (a + length.max(1.0)).min(stop);
            cuts.push(a);
        }
        // The last of a run takes what is left, which may be a sliver: the
        // last two share their length evenly where the chords still hold.
        let n = cuts.len();
        if n - first >= 2 {
            let (p, q, r) = (cuts[n - 3], cuts[n - 2], cuts[n - 1]);
            let even = (p + r) / 2.0;
            if r - q < (q - p) / 2.0 && line.departure(p, even) <= tolerance && line.departure(even, r) <= tolerance {
                cuts[n - 2] = even;
            }
        }
    }
    cuts
}

/// The signed angle from `a` to `b`, anticlockwise.
fn angle(a: DVec2, b: DVec2) -> f64 {
    a.perp_dot(b).atan2(a.dot(b))
}

/// How a wall is laid: in which plane, its pattern's length (see
/// [`period`]), how long a brick may be, and whether a piece the joint
/// falls through is laid whole (see the module's notes).
#[derive(Clone, Copy, Debug)]
pub struct Laying {
    pub plane: Plane,
    pub period: f64,
    pub max_ext: i32,
    pub whole: bool,
}

/// A segment as laid out: where it is along the wall, its chord, and the
/// turns at its ends.
struct Segment {
    /// where it starts and ends along the sheet
    from: f64,
    to: f64,
    start: DVec2,
    way: DVec2,
    /// the tangent of half the turn at its start and at its end, from the
    /// last segment's way to its own or from its way to the next (or the
    /// line's own way at an open end)
    turns: [f64; 2],
    /// how far a piece may run on past each end ([`TOLERANCE`] over the turn), 0 where none may
    run_on: [f64; 2],
    /// whether each end is an end of the wall (and not a joint)
    open: [bool; 2],
}

impl Segment {
    /// Where row `yc` (its middle's offset from the line, to the left)
    /// starts and ends along the sheet: on the mitre at each end.
    fn bounds(&self, yc: f64) -> (f64, f64) {
        (self.from + yc * self.turns[0], self.to - yc * self.turns[1])
    }

    /// Whether column `a` of row `yc` lies within the segment. At a joint
    /// a column the mitre falls in is taken by both segments: the cells
    /// of a grid are whole, and the row on each side reaches the mitre, so
    /// that the faces close with no gap, the two overlapping by under a
    /// cell each inside the wall. At an end of the wall a column is the
    /// segment's where its middle is, so the end is where the line's end
    /// is to half a cell, as a fitted outline's is.
    fn holds(&self, a: i64, yc: f64) -> bool {
        let (lo, hi) = self.bounds(yc);
        let a = a as f64;
        let from = if self.open[0] { lo <= a + 0.5 } else { a + 1.0 > lo };
        let to = if self.open[1] { a + 0.5 < hi } else { a < hi };
        from && to
    }
}

/// The wall laid: a [`Turned`] for each segment, in order along it.
pub fn lay(wall: &Wall, sheet: &Sheet, how: &Laying) -> Vec<Turned> {
    if wall.path.len() < 2 || wall.thick < 1 || wall.high <= wall.low {
        return Vec::new();
    }
    let line = Line::new(&wall.path, wall.closed);
    let cuts = cuts(&line, &wall.joints, how.period, TOLERANCE);
    let n = cuts.len() - 1;
    let points: Vec<DVec2> = cuts.iter().map(|s| line.at(*s)).collect();
    let ways: Vec<DVec2> = (0..n).map(|i| (points[i + 1] - points[i]).normalize_or_zero()).collect();
    // The turn at each cut, from the way before it to the way after. At a
    // joint the rows end on the mitre, which halves the turn: a row `yc` to
    // the left of the line ends `yc tan(turn / 2)` short of the joint along
    // the segment before and starts as far past it along the one after. At
    // an open end the wall's end stands square to the line's own way, and
    // the whole turn from the chord to that way counts: `yc tan(turn)`.
    let mut turns = vec![0.0; n + 1];
    let mut run_on = vec![0.0; n + 1];
    for k in 0..=n {
        let (before, after) = if wall.closed && (k == 0 || k == n) {
            (ways[n - 1], ways[0])
        } else if k == 0 {
            (line.way(0.0), ways[0])
        } else if k == n {
            (ways[n - 1], line.way(line.long()))
        } else {
            (ways[k - 1], ways[k])
        };
        let turn = angle(before, after);
        let end = !wall.closed && (k == 0 || k == n);
        turns[k] = if end { turn.tan() } else { (turn / 2.0).tan() };
        // (pieces run on only at a joint between two segments, never at the wall's ends or at a closed line's seam, where the sheet starts again)
        if how.whole && k > 0 && k < n {
            run_on[k] = (TOLERANCE / turn.abs().sin().max(1e-6)).min(MOST_RUN_ON * how.period);
        }
    }
    let segments: Vec<Segment> = (0..n)
        .map(|i| Segment {
            from: wall.start + cuts[i],
            to: wall.start + cuts[i + 1],
            start: points[i],
            way: ways[i],
            turns: [turns[i], turns[i + 1]],
            run_on: [run_on[i], run_on[i + 1]],
            open: [!wall.closed && i == 0, !wall.closed && i + 1 == n],
        })
        .collect();
    let rows: Vec<f64> = (0..wall.thick).map(|r| r as f64 + 0.5 - wall.thick as f64 / 2.0).collect();
    let tall = (wall.high - wall.low) as usize;
    (0..n)
        .map(|i| {
            let s = &segments[i];
            let (before, after) = (i.checked_sub(1).map(|j| &segments[j]), segments.get(i + 1));
            // Whether column `a` of row `yc` and course `z` is this segment's.
            // Whether column `a` of row `yc` and course `z` is this segment's:
            // where it lies, but at a joint, whichever side holds the middle
            // of its brick or stone, as far as that side may run on.
            let ours = |a: i64, yc: f64, z: usize| -> bool {
                let here = s.holds(a, yc);
                let (left, right) = (a as f64, a as f64 + 1.0);
                if let (Some(b), true) = (before, s.run_on[0] > 0.0) {
                    let there = b.holds(a, yc);
                    if here || there {
                        match sheet.middle_of(a, z as i64) {
                            // (the piece is the segment before's: a cell both hold is left to it, and one this alone holds goes to it if it may run on so far)
                            Some(g) if g < s.from => {
                                if here && (there || right - b.bounds(yc).1 <= s.run_on[0]) {
                                    return false;
                                }
                            }
                            Some(_) if !here && s.bounds(yc).0 - left <= s.run_on[0] => return true,
                            _ => {}
                        }
                    }
                }
                if let (Some(f), true) = (after, s.run_on[1] > 0.0) {
                    let there = f.holds(a, yc);
                    if here || there {
                        match sheet.middle_of(a, z as i64) {
                            Some(g) if g >= s.to => {
                                if here && (there || f.bounds(yc).0 - left <= s.run_on[1]) {
                                    return false;
                                }
                            }
                            Some(_) if !here && right - s.bounds(yc).1 <= s.run_on[1] => return true,
                            _ => {}
                        }
                    }
                }
                here
            };
            // the columns it may have: its rows' bounds, and as far again as a piece may run on
            let reach = rows.iter().map(|yc| s.bounds(*yc)).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (a, b)| (lo.min(a), hi.max(b)));
            let first = (reach.0 - s.run_on[0]).floor() as i64 - 1;
            let last = (reach.1 + s.run_on[1]).ceil() as i64 + 1;
            // (the grid's x is the sheet's column less this, its cell 0 the column its start is in)
            let origin = s.from.floor();
            let wide = (last - first + 1) as usize;
            let deep = wall.thick as usize;
            let mut cells = vec![u8::MAX; wide * deep * tall];
            for z in 0..tall {
                for (r, yc) in rows.iter().enumerate() {
                    for a in first..=last {
                        if ours(a, *yc, z) {
                            cells[(z * deep + r) * wide + (a - first) as usize] = sheet.shade(a, z);
                        }
                    }
                }
            }
            let (bricks, shades) = boxes(&cells, [wide, deep, tall], how.max_ext);
            let n_ = s.way.perp();
            // (the grid's z is the plane's w, or its opposite where the plane's axes turn the other way)
            let flip = how.plane.sign < 0.0;
            let bricks = bricks
                .into_iter()
                .map(|b| {
                    let x = b.min[0] + (first - origin as i64) as i32;
                    let w = wall.low + b.min[2];
                    let z = if flip { -(w + b.ext[2]) } else { w };
                    CellBrick { min: [x, b.min[1], z], ..b }
                })
                .collect();
            // the grid's origin: its cell 0 starts at the column `origin`, the fraction of a cell before the segment's start, and its row 0 on the wall's right face
            let o = s.start + s.way * (origin - s.from) - n_ * (wall.thick as f64 / 2.0);
            let plane = how.plane;
            let turn = DMat3::from_cols(plane.lift(s.way, 0.0), plane.lift(n_, 0.0), plane.lift(DVec2::ZERO, plane.sign));
            Turned { turn, at: plane.lift(o, 0.0), bricks, shades }
        })
        .collect()
}

/// Cells of colour numbers (`u8::MAX` for none), `size` each way, as
/// boxes: each a run along x as long as it goes, then grown across y and
/// up z while every cell it takes is its colour and not yet taken.
fn boxes(cells: &[u8], size: [usize; 3], max_ext: i32) -> (Vec<CellBrick>, Vec<u8>) {
    let [w, d, h] = size;
    let most = max_ext.max(1) as usize;
    let at = |x: usize, y: usize, z: usize| (z * d + y) * w + x;
    let mut taken = vec![false; cells.len()];
    let (mut bricks, mut shades) = (Vec::new(), Vec::new());
    for z in 0..h {
        for y in 0..d {
            for x in 0..w {
                let c = cells[at(x, y, z)];
                if c == u8::MAX || taken[at(x, y, z)] {
                    continue;
                }
                let free = |x: usize, y: usize, z: usize| cells[at(x, y, z)] == c && !taken[at(x, y, z)];
                let ex = (x..w).take(most).take_while(|&x| free(x, y, z)).count();
                let ey = (y..d).take(most).take_while(|&y| (x..x + ex).all(|x| free(x, y, z))).count();
                let ez = (z..h).take(most).take_while(|&z| (y..y + ey).all(|y| (x..x + ex).all(|x| free(x, y, z)))).count();
                for zz in z..z + ez {
                    for yy in y..y + ey {
                        for xx in x..x + ex {
                            taken[at(xx, yy, zz)] = true;
                        }
                    }
                }
                bricks.push(CellBrick { special: Special::NONE, mask: CUBE, min: [x as i32, y as i32, z as i32], ext: [ex as i32, ey as i32, ez as i32] });
                shades.push(c);
            }
        }
    }
    (bricks, shades)
}

/// How much of a wall's volume its segments leave or add against the true
/// curve, in cells cubed, as a fit's error is counted: each chord's
/// lens-shaped departure (two thirds of its height by its length) on both
/// faces, through the wall's height. The volume is its line's length by its
/// thickness by its height.
pub fn measure(wall: &Wall, period: f64) -> (f64, f64) {
    let line = Line::new(&wall.path, wall.closed);
    let cuts = cuts(&line, &wall.joints, period, TOLERANCE);
    let tall = (wall.high - wall.low) as f64;
    let error: f64 = cuts.windows(2).map(|c| 2.0 * 2.0 / 3.0 * line.departure(c[0], c[1]) * (c[1] - c[0])).sum();
    (line.long() * wall.thick as f64 * tall, error * tall)
}

#[cfg(test)]
mod tests;
