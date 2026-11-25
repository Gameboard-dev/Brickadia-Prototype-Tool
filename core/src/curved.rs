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
//!   rows of cells end on the mitre, the line that halves the turn between
//!   the two chords, so the outer face's rows run on past the chord's end
//!   and the inner face's stop short of it. Cells are whole, and two grids
//!   at an angle share no edge, so at a joint the cells of the two either
//!   overlap or leave a wedge between them. Overlapping cells showed their
//!   faces through each other in flickering stripes, so no cell is laid
//!   where the other segment has one (`joint`): one side's rows reach the
//!   first column at or past the mitre, and the other's start at the first
//!   column clear of them, leaving a wedge of under a cell along the wall
//!   and the turn's sine (see `tests`). Columns laid past the end of a
//!   segment's own stretch of the sheet, on the outside of a bend, take the
//!   colour of its last column (`Segment::colour`): the outer face is longer
//!   than the line, and its bricks and joints are drawn out over the bend.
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
//!   by no more than `RUN_ON_STEP`; past that it is split by the joint. That
//!   side has the joint, and the other side's rows clear it.
//! - **Flush.** No corner at a joint stands out past the neighbour's face
//!   by more than `CORNER`: the row on the outside of a bend stops short of
//!   the mitre where running on to a whole column would stand out further
//!   (`joint`). An open line's end segments lie along its own way at its
//!   ends, so a wall's end (a maze's wall at a door) is flat and where the
//!   line ends, not stepped a cell to a row.
//! - **Arches.** A thick upright band is laid in voussoirs instead, a
//!   segment to each brick or stone (see `arch`).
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

/// How far a brick or stone laid whole past a joint may stand off the
/// neighbouring segment's face, in cells. It was [`TOLERANCE`], and the
/// user found the half-cell steps it left at tight bends and at a maze's
/// joins ragged (2026-11-25, on round 2's pictures): now no corner at a
/// joint stands out further than `CORNER`, a row's or a whole piece's, and
/// a piece that would is split by the joint, each part on its own grid.
const RUN_ON_STEP: f64 = CORNER;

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

    /// Each piece's colour number, in the order the sheet first has them.
    pub fn piece_shades(&self) -> Vec<u8> {
        let mut out = vec![0; self.middle.len()];
        for (piece, shade) in self.piece.iter().zip(&self.shades) {
            if *piece != NONE {
                out[*piece as usize] = *shade;
            }
        }
        out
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

    /// How far along the line from its start (`start`) or back from its end
    /// it keeps within `tolerance` of the straight line along its own way
    /// there, found by halving.
    fn along_way(&self, start: bool, tolerance: f64) -> f64 {
        let long = self.long();
        let (end, way) = if start { (self.at(0.0), self.way(0.0)) } else { (self.at(long), -self.way(long)) };
        let off = |l: f64| -> f64 {
            let range = if start { 0..self.along.partition_point(|s| *s <= l) } else { self.along.partition_point(|s| *s < long - l)..self.points.len() };
            self.points[range].iter().map(|p| (*p - end).perp_dot(way).abs()).fold(0.0, f64::max)
        };
        if off(long) <= tolerance {
            return long;
        }
        let (mut lo, mut hi) = (1.0_f64.min(long), long);
        while hi - lo > 0.05 {
            let mid = (lo + hi) / 2.0;
            if off(mid) <= tolerance {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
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
    cuts(&line, !closed, joints, period, tolerance)
}

/// Where a line is cut (see [`plan`]). An open line's end segments lie along
/// the line's own way at its ends, not along a chord (see [`lay`]): each is
/// as long as the line keeps within `tolerance` of that way, and no longer.
fn cuts(line: &Line, open: bool, joints: &[f64], period: f64, tolerance: f64) -> Vec<f64> {
    let long = line.long();
    let mut stops: Vec<f64> = joints.iter().copied().filter(|s| *s > 0.5 && *s < long - 0.5).collect();
    if open {
        // (Within `CORNER` and not the tolerance: the line along the way at
        // an end leaves a curve on its outside, so the end segment's far
        // corner stands out past the curve as far as the line leaves it.)
        let (s, e) = (line.along_way(true, CORNER.min(tolerance)), line.along_way(false, CORNER.min(tolerance)));
        if s + e < long - 1.0 {
            // (a joint nearer the end than that makes the end segment shorter still)
            if !stops.iter().any(|j| *j <= s) {
                stops.push(s);
            }
            if !stops.iter().any(|j| *j >= long - e) {
                stops.push(long - e);
            }
        } else if s < long - 1e-9 && stops.is_empty() {
            stops.push(long * s / (s + e));
        }
    }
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
    /// how far its grid is moved back along its way, under half a cell: its
    /// column `x` lies at `x - from + shift` along it from `start`, so that
    /// an end segment's last column ends where the line ends (see `lay`)
    shift: f64,
    to: f64,
    start: DVec2,
    way: DVec2,
    /// the tangent of half the turn at its start and at its end, from the
    /// last segment's way to its own or from its way to the next (or the
    /// line's own way at an open end)
    turns: [f64; 2],
    /// how far a piece may run on past each end (`RUN_ON_STEP` over the turn's sine), 0 where none may
    run_on: [f64; 2],
    /// how long its chord is: a little less than `to - from`, the line's length between its ends
    chord: f64,
}

impl Segment {
    /// Where row `yc` (its middle's offset from the line, to the left)
    /// starts and ends along the sheet: on the mitre at each end.
    fn bounds(&self, yc: f64) -> (f64, f64) {
        let from = self.from - self.shift;
        (from + yc * self.turns[0], from + self.chord - yc * self.turns[1])
    }

    /// The colour of column `a` in course `z`. A column of its own (its
    /// middle between the segment's ends along the sheet) is the sheet's;
    /// so is one of a piece it lays whole past a joint. Any other column
    /// past an end, which a row on the outside of a bend lays to reach the
    /// mitre, is the colour of the segment's last column there: the outer
    /// face is longer than the line the sheet is read along, and its bricks
    /// and joints are drawn out over the bend as a builder's are, where the
    /// sheet's next columns would show a sliver of the next brick and then
    /// show it again in the next segment.
    fn colour(&self, sheet: &Sheet, a: i64, z: usize) -> u8 {
        let (first, end) = ((self.from - 0.5).ceil() as i64, (self.to - 0.5).ceil() as i64);
        let middle = sheet.middle_of(a, z as i64);
        if a < first && !middle.is_some_and(|g| g >= self.from) {
            sheet.shade(first, z)
        } else if a >= end && !middle.is_some_and(|g| g < self.to) {
            sheet.shade(end - 1, z)
        } else {
            sheet.shade(a, z)
        }
    }
}

/// A convex polygon cut to where `keep` is not negative (one step of
/// Sutherland and Hodgman's clipping).
fn clip(poly: &[DVec2], keep: impl Fn(DVec2) -> f64) -> Vec<DVec2> {
    let mut out = Vec::with_capacity(poly.len() + 2);
    for (i, p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        let (kp, kq) = (keep(*p), keep(q));
        if kp >= 0.0 {
            out.push(*p);
        }
        if (kp >= 0.0) != (kq >= 0.0) {
            out.push(*p + (q - *p) * (kp / (kp - kq)));
        }
    }
    out
}

/// A polygon's area, by the shoelace formula.
fn area(poly: &[DVec2]) -> f64 {
    (0..poly.len()).map(|i| poly[i].perp_dot(poly[(i + 1) % poly.len()])).sum::<f64>().abs() / 2.0
}

/// Less than this much area in common, in cells squared, is two cells
/// touching, not overlapping: the rounding of the clipping.
const TOUCH: f64 = 1e-6;

/// How far short of the mitre a row may stop, in cells: a row whose mitre
/// falls a hair past a column's edge would otherwise take the whole next
/// column, a cell of the next brick or stone, for a sliver no one sees.
const SLACK: f64 = 0.05;

/// How far the corner of a row on the outside of a bend may stand out past
/// the neighbouring segment's face, where it runs on past the mitre to a
/// whole column, in cells (see `joint`).
const CORNER: f64 = 0.1;

/// How far a row of one segment must start or end so that its cells clear
/// a row of its neighbour at a joint, in the frame of the segment before
/// (`x` along its way from the joint, `y` to the left), with the segment
/// after turned `turn` from it. `ahead` true: the row before, `[y0, y1]`
/// across, runs to `x = end`, and this is the furthest along the after's
/// way that it reaches within the after's row `[b0, b1]` (where that row may
/// start). `ahead` false: the row after, `[b0, b1]`, starts at `end` along
/// its own way, and this is the least `x` it reaches within the before's row
/// `[y0, y1]` (where that row may end). `None` where the two never share
/// any area. Rows of a grid are strips; two strips at an angle cross in a
/// parallelogram, which is cut by the row's end and measured.
fn clearance(turn: f64, ahead: bool, (y0, y1): (f64, f64), (b0, b1): (f64, f64), end: f64) -> Option<f64> {
    // (far enough back that a row's start never matters near the joint: rows are strips here)
    const FAR: f64 = 1.0e4;
    let (d, n) = (DVec2::from_angle(turn), DVec2::from_angle(turn).perp());
    let poly = if ahead {
        let rect = [DVec2::new(end - FAR, y0), DVec2::new(end, y0), DVec2::new(end, y1), DVec2::new(end - FAR, y1)];
        clip(&clip(&rect, |p| p.dot(n) - b0), |p| b1 - p.dot(n))
    } else {
        let rect = [d * end + n * b0, d * (end + FAR) + n * b0, d * (end + FAR) + n * b1, d * end + n * b1];
        clip(&clip(&rect, |p| p.y - y0), |p| y1 - p.y)
    };
    if poly.len() < 3 || area(&poly) < TOUCH {
        return None;
    }
    Some(if ahead { poly.iter().map(|p| p.dot(d)).fold(f64::NEG_INFINITY, f64::max) } else { poly.iter().map(|p| p.x).fold(f64::INFINITY, f64::min) })
}

/// The columns each row of two neighbouring segments lays at the joint
/// between them, course by course: where the one before ends and the one
/// after starts, along the sheet, `ends[z * rows + r]` and `starts[..]`.
///
/// A grid's cells are whole, and two grids at an angle can share no line
/// but the joint's corner: whatever columns the rows end on, the cells
/// either leave a wedge between them or overlap. Overlapping cells show
/// their faces through each other in stripes (the top of every course is
/// level in both), so here no cell is laid where the other segment has one,
/// and the wedge left is as small as whole cells allow. One side has the
/// joint, course by course: the side holding the middle of the brick or
/// stone the joint falls through (the one before, at a closed line's seam
/// or where no piece is kept whole). Its rows each run to the first column
/// at or past the mitre, so that they cover their side of it, and on
/// across the joint to the end of that piece where it may be laid whole.
/// The other side's rows each start (or end) at the first column clear of
/// every cell of the first side's rows (`clearance`).
fn joint(before: &Segment, after: &Segment, run_on: f64, rows: &[f64], tall: usize, sheet: &Sheet) -> (Vec<i64>, Vec<i64>) {
    let turn = angle(before.way, after.way);
    let t = (turn / 2.0).tan();
    // Where the joint is along the sheet (`j0`, the one before's end, which
    // at a closed line's seam is not the one after's start), and where its
    // corner is in each side's columns: the one before's columns are laid
    // along its chord, shorter than the line, so its chord ends at `g0`.
    // (A grid moved by its `shift` has its columns that much further back.)
    let (j0, j1) = (before.to, after.from - after.shift);
    let g0 = before.from - before.shift + before.chord;
    // where each row's mitre falls, from the joint along each side's way: the least and most over the row's width
    let mitre = |yc: f64, sign: f64| -> (f64, f64) {
        let (p, q) = (sign * (yc - 0.5) * t, sign * (yc + 0.5) * t);
        (p.min(q), p.max(q))
    };
    let span = |yc: f64| (yc - 0.5, yc + 0.5);
    let deep = rows.len();
    // The row on the outside of the bend, whose face is convex there: run
    // on past the mitre to a whole column, its corner stands out past the
    // other side's face by what it runs on times the turn's sine (up to a
    // third of a cell on a maze's inner rings, which the user saw as
    // bricks jutting at the joins, 2026-11-25). Where that is more than
    // `CORNER`, it stops at the last column short of the mitre and the
    // other side's starts at the first clear of it: the notch left between
    // them is where two bricks meet at an outside corner, and the rows
    // within close the joint behind it.
    let convex = if turn > 0.0 { 0 } else { deep - 1 };
    let sine = turn.abs().sin();
    // (the column the convex row reaches past its mitre at `m`, up or down the sheet, or short of it where that stands out too far)
    let past = |m: f64, up: bool| -> i64 {
        let whole = if up { (m - SLACK).ceil() } else { (m + SLACK).floor() };
        if (whole - m).abs() * sine <= CORNER {
            whole as i64
        } else if up {
            (m + SLACK).floor() as i64
        } else {
            (m - SLACK).ceil() as i64
        }
    };
    let (mut ends, mut starts) = (vec![0; deep * tall], vec![0; deep * tall]);
    for z in 0..tall {
        // Which side has the joint: the one after where a brick or stone
        // crosses the joint on the line with its middle on that side, and it
        // may run back so far, and the one before everywhere else. (Were the
        // side chosen course by course on any other ground, the joint's face
        // would step back and forth through the wall a cell at a time.)
        let c = (j0 - 1e-9).floor() as i64;
        let (pa, pb) = (sheet.piece_at(c, z as i64), sheet.piece_at(c + 1, z as i64));
        let crossing = if run_on <= 0.0 { NONE } else if j0 - (c as f64) < 1.0 - 1e-9 || pa == pb { pa } else { NONE };
        let first = crossing == NONE || sheet.middle[crossing as usize] < j0 || {
            let mut s = c;
            while sheet.piece_at(s - 1, z as i64) == crossing {
                s -= 1;
            }
            j1 - s as f64 > run_on
        };
        let (ends, starts) = (&mut ends[z * deep..(z + 1) * deep], &mut starts[z * deep..(z + 1) * deep]);
        if first {
            for (r, yc) in rows.iter().enumerate() {
                let reach = if r == convex { past(g0 + mitre(*yc, -1.0).1, true) } else { (g0 + mitre(*yc, -1.0).1 - SLACK).ceil() as i64 };
                // run on along the piece the joint falls through, if it ends within the run on allowed
                let mut e = reach;
                if crossing != NONE {
                    while sheet.piece_at(e, z as i64) == crossing {
                        e += 1;
                    }
                    if e as f64 - (g0 - yc * t) > run_on {
                        e = reach;
                    }
                }
                ends[r] = e.max(reach);
            }
            for (r, yc) in rows.iter().enumerate() {
                let own = (j1 + mitre(*yc, 1.0).0 + 1e-9).floor() as i64;
                let clear = rows.iter().enumerate().filter_map(|(q, yq)| clearance(turn, true, span(*yq), span(*yc), ends[q] as f64 - g0)).fold(f64::NEG_INFINITY, f64::max);
                starts[r] = own.max((j1 + clear - 1e-6).ceil() as i64);
            }
        } else {
            for (r, yc) in rows.iter().enumerate() {
                let reach = if r == convex { past(j1 + mitre(*yc, 1.0).0, false) } else { (j1 + mitre(*yc, 1.0).0 + SLACK).floor() as i64 };
                let mut s = reach;
                if crossing != NONE {
                    while sheet.piece_at(s - 1, z as i64) == crossing {
                        s -= 1;
                    }
                    if (j1 + yc * t) - s as f64 > run_on {
                        s = reach;
                    }
                }
                starts[r] = s.min(reach);
            }
            for (r, yc) in rows.iter().enumerate() {
                let own = (g0 + mitre(*yc, -1.0).1 - 1e-9).ceil() as i64;
                let clear = rows.iter().enumerate().filter_map(|(q, yq)| clearance(turn, false, span(*yc), span(*yq), starts[q] as f64 - j1)).fold(f64::INFINITY, f64::min);
                ends[r] = own.min((g0 + clear + 1e-6).floor() as i64);
            }
        }
    }
    (ends, starts)
}

/// The wall laid: a [`Turned`] for each segment, in order along it.
pub fn lay(wall: &Wall, sheet: &Sheet, how: &Laying) -> Vec<Turned> {
    if wall.path.len() < 2 || wall.thick < 1 || wall.high <= wall.low {
        return Vec::new();
    }
    let line = Line::new(&wall.path, wall.closed);
    let cuts = cuts(&line, !wall.closed, &wall.joints, how.period, TOLERANCE);
    let n = cuts.len() - 1;
    let mut points: Vec<DVec2> = cuts.iter().map(|s| line.at(*s)).collect();
    // An open line's end segments lie along its own way at its ends (`cuts`
    // keeps them short enough to): the wall's end stands square to the
    // line there, so on a grid along that way every row ends in the same
    // column, and the end is flat and where the line's end is (each end
    // segment's grid moved so, `shift`). Along a chord the rows ended a
    // cell apart in steps, half a cell past the end or short of it (the
    // ends of a maze's ring walls at its doorways).
    let open_ends = !wall.closed && n >= 2;
    if open_ends {
        let (w0, w1) = (line.way(0.0), line.way(line.long()));
        if n == 2 {
            // (the two ways' lines meet where the one cut is)
            let d = w0.perp_dot(w1);
            let t = if d.abs() > 1e-9 { (points[2] - points[0]).perp_dot(w1) / d } else { -1.0 };
            if t > 0.0 && t < line.long() {
                points[1] = points[0] + w0 * t;
            }
        } else {
            points[1] = points[0] + w0 * (points[1] - points[0]).dot(w0);
            points[n - 1] = points[n] - w1 * (points[n] - points[n - 1]).dot(w1);
        }
    }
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
            run_on[k] = (RUN_ON_STEP / turn.abs().sin().max(1e-6)).min(MOST_RUN_ON * how.period);
        }
    }
    let segments: Vec<Segment> = (0..n)
        .map(|i| {
            let (from, chord) = (wall.start + cuts[i], points[i].distance(points[i + 1]));
            // (an end segment's first or last column, its end to half a cell, ends exactly where the line does)
            let shift = match (open_ends, i) {
                (true, 0) => from - (from - 0.5).ceil(),
                (true, i) if i == n - 1 => from + chord - (from + chord - 0.5).ceil(),
                _ => 0.0,
            };
            Segment { from, shift, to: wall.start + cuts[i + 1], start: points[i], way: ways[i], turns: [turns[i], turns[i + 1]], run_on: [run_on[i], run_on[i + 1]], chord }
        })
        .collect();
    let rows: Vec<f64> = (0..wall.thick).map(|r| r as f64 + 0.5 - wall.thick as f64 / 2.0).collect();
    let (tall, deep) = ((wall.high - wall.low) as usize, wall.thick as usize);
    // The columns each row of each segment lays, course by course, `[z * deep + r]`: from the first to before the end, along the sheet.
    // At an end of the wall a column is the segment's where its middle is, so the end is where the line's end is to half a cell, as a fitted outline's is.
    let mut spans: Vec<Vec<(i64, i64)>> = segments
        .iter()
        .map(|s| (0..tall).flat_map(|_| rows.iter().map(|yc| s.bounds(*yc))).map(|(lo, hi)| ((lo - 0.5).ceil() as i64, (hi - 0.5).ceil() as i64)).collect())
        .collect();
    // (each joint, a closed line's seam among them, between the segment before and the one after)
    for k in (if wall.closed { 0 } else { 1 })..n {
        let (b, a) = (if k == 0 { n - 1 } else { k - 1 }, k);
        let (ends, starts) = joint(&segments[b], &segments[a], segments[a].run_on[0], &rows, tall, sheet);
        for (c, (e, s)) in ends.into_iter().zip(starts).enumerate() {
            spans[b][c].1 = e;
            spans[a][c].0 = s;
        }
    }
    (0..n)
        .map(|i| {
            let s = &segments[i];
            let spans = &spans[i];
            let first = spans.iter().map(|c| c.0).min().unwrap_or(0);
            let last = spans.iter().map(|c| c.1).max().unwrap_or(0).max(first + 1) - 1;
            // (the grid's x is the sheet's column less this, its cell 0 the column its start is in)
            let origin = s.from.floor();
            let wide = (last - first + 1) as usize;
            let mut cells = vec![u8::MAX; wide * deep * tall];
            for z in 0..tall {
                for r in 0..deep {
                    let (lo, hi) = spans[z * deep + r];
                    for a in lo..hi {
                        cells[(z * deep + r) * wide + (a - first) as usize] = s.colour(sheet, a, z);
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
            let o = s.start + s.way * (origin - s.from + s.shift) - n_ * (wall.thick as f64 / 2.0);
            let plane = how.plane;
            let turn = DMat3::from_cols(plane.lift(s.way, 0.0), plane.lift(n_, 0.0), plane.lift(DVec2::ZERO, plane.sign));
            Turned { turn, at: plane.lift(o, 0.0), bricks, shades }
        })
        .collect()
}

/// `part` with every cell taken out that shares area with the box of
/// another part's cells in its grid, its bricks then joined again: where one
/// wall runs into another (a maze's spoke into a ring wall), so that no cell
/// is laid twice (see [`joint`] on why). The parts are level, turned about
/// the upright alone, as a maze's walls are; a part that is not is
/// returned as it is.
pub fn cleared(part: &Turned, others: &[Turned], max_ext: i32) -> Turned {
    let level = |t: &Turned| (t.turn.z_axis - DVec3::Z).length() < 1e-9;
    if part.bricks.is_empty() || !level(part) {
        return part.clone();
    }
    // a brick's outline on the ground, its box there, and the heights it spans
    let outline = |t: &Turned, x: [i32; 2], y: [i32; 2]| [(x[0], y[0]), (x[1], y[0]), (x[1], y[1]), (x[0], y[1])].map(|(x, y)| t.point(DVec3::new(x as f64, y as f64, 0.0)).truncate());
    let boxed = |p: &[DVec2; 4]| p.iter().fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), q| (lo.min(*q), hi.max(*q)));
    let lo = [0, 1, 2].map(|k| part.bricks.iter().map(|b| b.min[k]).min().unwrap());
    let hi = [0, 1, 2].map(|k| part.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap());
    // (only the bricks near the part: a maze's spoke is near two ring walls' few segments of hundreds)
    let (plo, phi) = boxed(&outline(part, [lo[0], hi[0]], [lo[1], hi[1]]));
    // Each other part as the whole strip its cells lie in, the same in
    // every course: cleared against its bricks, a spoke's end followed the
    // ring wall's joints and run-ons, which differ from course to course,
    // and its top course stopped ragged at the join (the user, 2026-11-25).
    let theirs: Vec<([DVec2; 4], (DVec2, DVec2), (f64, f64))> = others
        .iter()
        .filter(|t| level(t) && !t.bricks.is_empty())
        .map(|t| {
            let lo = [0, 1, 2].map(|k| t.bricks.iter().map(|b| b.min[k]).min().unwrap());
            let hi = [0, 1, 2].map(|k| t.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap());
            let p = outline(t, [lo[0], hi[0]], [lo[1], hi[1]]);
            (p, boxed(&p), (t.at.z + lo[2] as f64, t.at.z + hi[2] as f64))
        })
        .filter(|(_, (l, h), _)| l.x < phi.x && plo.x < h.x && l.y < phi.y && plo.y < h.y)
        .collect();
    let size = [0, 1, 2].map(|k| (hi[k] - lo[k]) as usize);
    let at = |x: i32, y: i32, z: i32| ((z - lo[2]) as usize * size[1] + (y - lo[1]) as usize) * size[0] + (x - lo[0]) as usize;
    let mut cells = vec![u8::MAX; size[0] * size[1] * size[2]];
    for (b, shade) in part.bricks.iter().zip(&part.shades) {
        for z in b.min[2]..b.min[2] + b.ext[2] {
            for y in b.min[1]..b.min[1] + b.ext[1] {
                for x in b.min[0]..b.min[0] + b.ext[0] {
                    cells[at(x, y, z)] = *shade;
                }
            }
        }
    }
    // (a column of cells at a time: the bricks it shares area with on the ground, then the heights)
    for y in lo[1]..hi[1] {
        for x in lo[0]..hi[0] {
            let cell = outline(part, [x, x + 1], [y, y + 1]);
            let (clo, chi) = boxed(&cell);
            let over: Vec<(f64, f64)> = theirs.iter().filter(|(_, (l, h), _)| l.x < chi.x && clo.x < h.x && l.y < chi.y && clo.y < h.y).filter(|(p, ..)| shared_area(&cell, p) > TOUCH).map(|t| t.2).collect();
            for (a, b) in over {
                for z in lo[2]..hi[2] {
                    let (z0, z1) = (part.at.z + z as f64, part.at.z + z as f64 + 1.0);
                    if z0 < b - 1e-9 && a < z1 - 1e-9 {
                        cells[at(x, y, z)] = u8::MAX;
                    }
                }
            }
        }
    }
    let (bricks, shades) = boxes(&cells, size, max_ext);
    let bricks = bricks.into_iter().map(|b| CellBrick { min: [0, 1, 2].map(|k| b.min[k] + lo[k]), ..b }).collect();
    Turned { turn: part.turn, at: part.at, bricks, shades }
}

/// The area two convex outlines share, each with its corners anticlockwise.
fn shared_area(a: &[DVec2], b: &[DVec2]) -> f64 {
    let mut poly = a.to_vec();
    for i in 0..b.len() {
        let (p, q) = (b[i], b[(i + 1) % b.len()]);
        poly = clip(&poly, |r| (q - p).perp_dot(r - p));
        if poly.len() < 3 {
            return 0.0;
        }
    }
    area(&poly)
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
    let cuts = cuts(&line, !wall.closed, &wall.joints, period, TOLERANCE);
    let tall = (wall.high - wall.low) as f64;
    let error: f64 = cuts.windows(2).map(|c| 2.0 * 2.0 / 3.0 * line.departure(c[0], c[1]) * (c[1] - c[0])).sum();
    (line.long() * wall.thick as f64 * tall, error * tall)
}

mod arch;
pub use arch::{lay_arch, Voussoir};

#[cfg(test)]
mod tests;
