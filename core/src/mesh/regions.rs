//! The flat parts of a mesh's surface, each found whole, given one plane
//! the bricks can make exactly, and handed to the fitter as that plane.
//!
//! The scanned route (`super::scan`, `super::guided`) chooses each
//! stretched piece by the triangle nearest one cell. On a mesh drawn with
//! flat faces on the lattice that is exact. On a mesh a network made from
//! a picture every triangle of a roof faces a slightly different way, so
//! every cell asks for a slightly different piece and the roof is built as
//! a field of mixed pieces (docs/algorithm.md, section 7.13). Smoothing
//! the mesh first was measured and gains 4%: the fault is choosing by one
//! triangle, not the bumps.
//!
//! So here the choice is made for a whole face at once:
//!
//! 1. The surface in each cell is summed up from the triangles themselves:
//!    its area, the way it faces and where its middle is (`patch`).
//! 2. Cells are grown into regions that lie near one plane (`grow`).
//! 3. Each region is given the nearest plane that bricks make exactly: a
//!    whole-number normal and a whole-number offset (`snap`, `fit`,
//!    `offsets`). A region too curved for one plane, or one its plane does
//!    not explain, is let go (`fit`).
//! 4. In the cells round a region the solid is taken to be the half-space
//!    under that plane, or under two or three such planes where regions
//!    meet (`settle`, `ridge`, `joined`), but only in a cell where the
//!    planes as they were fitted, before they were moved, agree with the
//!    mesh's own samples to within the region's noise: none for a face
//!    drawn flat, [`NOISE`] for a rough one. Everywhere else the mesh's
//!    samples stand.
//!
//! The pieces are then found and laid as before, from samples that a long
//! ramp fits exactly, and what the planes do not explain falls to the
//! scanned route with nothing changed.
//!
//! # What it costs
//!
//! With `T` triangles, `S` cells the surface crosses and `V` cells in the
//! box: step 1 clips each triangle to each cell it overlaps, which is the
//! list `scan` already made (about `T` entries for a mesh of small
//! triangles, about `S` for one of large). Steps 2 to 4 look at each cell
//! of the surface and the 26 round it a fixed number of times: `S`. The
//! one thing that goes by `V` is four bytes a cell for finding a cell's
//! place in the list of the surface's cells, which the laying of pieces
//! already keeps.
//!
//! # What it spends in closeness
//!
//! A plane is moved in two ways. Its normal is turned to a whole-number
//! one, and the region is kept only if its surface then lies within
//! [`ROUGH`] of the plane (a robust standard deviation, in cells). Its
//! offset is then made a whole number, which moves it by up to half a
//! cell: rounding alone moves a wall by up to half a cell and a roof at 1
//! in 2 by up to 0.22, and `offsets` may move a plane further, to half a
//! cell, so that it meets its neighbours on a line of the lattice. That is
//! the price of the long pieces. On the rough house (`made::rough_house`)
//! at 56 it is 2.15% discrepancy in place of 1.96%, for 395 bricks in place
//! of 893; at 70, where its faces fall between lattice planes, 3.31% in
//! place of 1.96%, for 369 bricks in place of 1,327. A mesh whose faces
//! are on the lattice is built exactly as without regions.
//!
//! # What it does not do
//!
//! It finds faces that are flat with noise on them. A face a network drew
//! warped is not one: the roof of a cottage made by TripoSR, built 60
//! long, lies 0.39 of a cell from even its own best plane (a robust
//! standard deviation), which is as curved as the faces of the lumpy ball
//! and four times [`ROUGH`]. On that mesh three regions of 99 cells are
//! kept out of 14,414 cells of surface, and the bricks are 5,688 in place
//! of 5,722. Let curved regions through (a [`ROUGH`] of 0.3, measured
//! before cells no triangle crosses were held to the moved planes) and
//! the cottage is 5,465 bricks at 5.94% discrepancy in place of 4.96%, and
//! the lumpy ball 1.17% in place of 0.95%: a roof warped by a network
//! needs a plane chosen for it against the mesh, not found in it.
//!
//! # Why regions of cells and not of triangles
//!
//! Regions are usually grown over triangles (Cohen-Steiner, Alliez and
//! Desbrun 2004, <https://doi.org/10.1145/1015706.1015817>, and the many
//! region-growing methods before it). Cells were chosen here for three
//! reasons. A cell's patch of surface is the sum of some tens of a
//! network-made mesh's triangles, which takes their noise off before
//! anything is compared. Neighbours are the 26 cells round a cell, where
//! triangles need an index of shared edges that such meshes (holes,
//! shells through each other, points repeated) make unreliable. And the
//! bricks stand in cells: a region is wanted at the grain the bricks
//! have. The surface is not discarded by this: every number a cell holds
//! is an integral over the triangles in it, and the test in step 4 is
//! against the mesh's own samples.
//!
//! Everything is done in an order fixed by the cells' numbers, with sums
//! and square roots only (no function a system's library might round
//! differently), and the planes are whole numbers, so the bricks are the
//! same on every computer and any number of threads.

use super::guided::stretched;
use super::scan::piece_for;
use super::stand::Stand;
use crate::fit_volume::{patterns, K};
use crate::par::Threads;
use crate::shapes::{CellBrick, CUBE};
use glam::DVec3;
use std::collections::HashMap;

const NONE: u32 = u32::MAX;

/// How much of a cell's surface must face one way for a region to start at
/// the cell, and to grow into it: the length of the summed area vectors
/// over the summed areas, which is 1 for a flat patch and 0.71 for the two
/// sides of a right-angled ridge.
const SEED_FLAT: f64 = 0.98;
const GROW_FLAT: f64 = 0.9;
/// The cosine of the furthest a cell's surface may face from its region's
/// plane (18 degrees), and the furthest its middle may lie off the plane,
/// in cells.
const TURN: f64 = 0.951;
const OFF: f64 = 0.6;
/// The fewest cells a region may have. A small region of a curved surface
/// is too small to show its curve and passes [`ROUGH`]. At 12, 26 regions
/// of the lumpy ball built 96 across were kept, 543 cells in all; at 32,
/// 5 regions of 169 cells. The smallest face of the rough house kept at 32
/// is a side of its chimney.
const LEAST: usize = 32;
/// The cosine of the furthest a whole-number normal may be from a
/// region's own (10 degrees) and be tried for it.
const SNAP: f64 = 0.985;
/// The furthest, in cells and as a robust standard deviation, that a
/// region's surface may lie from its plane once the plane's normal is a
/// whole-number one (see [`fit`] for how it was chosen).
const ROUGH: f64 = 0.1;
/// The most samples of a cell's 64 that may disagree with the planes as
/// fitted, however rough the region: a third of the cell.
const NOISE: u32 = 20;
/// How rough a face may be, in cells, and still be taken as drawn flat: a
/// clean mesh's faces measure nothing to within the rounding of its points
/// (single precision), and the rough house's least rough face 0.01.
const DRAWN_FLAT: f64 = 0.002;
/// Longest ramp and corner piece a plane may ask for (`guided::LONGEST_RAMP`
/// and `LONGEST_CORNER`, which are the pieces the laying tries).
const LONGEST_RAMP: i32 = 12;
const LONGEST_CORNER: i32 = 6;

/// The surface within one cell: its summed area vector, its area, and its
/// middle times its area.
#[derive(Clone, Copy, Default)]
struct Patch {
    vec: DVec3,
    area: f64,
    moment: DVec3,
}

/// The part of triangle `t` within the unit cell at `lo`, as a polygon.
/// Sutherland and Hodgman 1974, <https://doi.org/10.1145/360767.360802>.
fn clipped(t: [DVec3; 3], lo: DVec3) -> ([DVec3; 12], usize) {
    let mut poly = [DVec3::ZERO; 12];
    poly[..3].copy_from_slice(&t);
    let mut len = 3;
    for axis in 0..3 {
        for (bound, above) in [(lo[axis], true), (lo[axis] + 1.0, false)] {
            let mut out = [DVec3::ZERO; 12];
            let mut m = 0;
            for i in 0..len {
                let (a, b) = (poly[i], poly[(i + 1) % len]);
                let (da, db) = if above { (a[axis] - bound, b[axis] - bound) } else { (bound - a[axis], bound - b[axis]) };
                if da >= 0.0 && m < 12 {
                    out[m] = a;
                    m += 1;
                }
                if (da >= 0.0) != (db >= 0.0) && m < 12 {
                    out[m] = a + (b - a) * (da / (da - db));
                    m += 1;
                }
            }
            poly = out;
            len = m;
            if len < 3 {
                return (poly, 0);
            }
        }
    }
    (poly, len)
}

fn patch(tris: impl Iterator<Item = [DVec3; 3]>, lo: DVec3) -> Patch {
    let mut sum = Patch::default();
    for t in tris {
        let (poly, len) = clipped(t, lo);
        for i in 1..len.saturating_sub(1) {
            let vec = (poly[i] - poly[0]).cross(poly[i + 1] - poly[0]) / 2.0;
            let area = vec.length();
            sum.vec += vec;
            sum.area += area;
            sum.moment += (poly[0] + poly[i] + poly[i + 1]) / 3.0 * area;
        }
    }
    sum
}

/// What a region's cells add up to: enough to say which plane they lie
/// near and how nearly, without going over them again.
#[derive(Clone, Copy, Default)]
struct Sum {
    vec: DVec3,
    area: f64,
    moment: DVec3,
    /// the area-weighted sum of each cell's middle times itself: xx, yy, zz, xy, xz, yz
    second: [f64; 6],
    cells: u32,
}

impl Sum {
    fn add(&mut self, p: &Patch) {
        let c = p.moment / p.area;
        self.vec += p.vec;
        self.area += p.area;
        self.moment += p.moment;
        for (k, (a, b)) in [(0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 2)].into_iter().enumerate() {
            self.second[k] += p.area * c[a] * c[b];
        }
        self.cells += 1;
    }

    fn normal(&self) -> DVec3 {
        self.vec.normalize_or_zero()
    }

    fn middle(&self) -> DVec3 {
        self.moment / self.area
    }

    /// The variance of `n . c` over the cells' middles `c`, weighted by area.
    fn spread(&self, n: DVec3) -> f64 {
        let s = self.second;
        let mean = n.dot(self.middle());
        let square = n.x * n.x * s[0] + n.y * n.y * s[1] + n.z * n.z * s[2] + 2.0 * (n.x * n.y * s[3] + n.x * n.z * s[4] + n.y * n.z * s[5]);
        (square / self.area - mean * mean).max(0.0)
    }
}

/// A plane bricks can make exactly: the points `p` with `n . p = d`, the
/// solid on the side where it is less. `real` is where the region's own
/// surface put the offset before it was rounded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub n: [i32; 3],
    pub d: i64,
    pub real: f64,
    /// how far the region's surface lies from the plane with `real` for its offset, root mean square, in cells
    pub rough: f64,
    pub cells: u32,
    /// how many of a cell's 64 samples may disagree with it as fitted for the cell to be taken as the plane's (see [`fit`])
    pub noise: u32,
}

impl Plane {
    fn length(&self) -> f64 {
        (self.n.iter().map(|v| (v * v) as f64).sum::<f64>()).sqrt()
    }

    fn unit(&self) -> DVec3 {
        DVec3::new(self.n[0] as f64, self.n[1] as f64, self.n[2] as f64) / self.length()
    }

    /// The samples of the cell at `at` under the plane, and its corners:
    /// in whole numbers, eight to a cell, so that every computer agrees. A
    /// sample exactly on the plane is outside, as it is for the mesh's own
    /// surface (`fit_volume::cell_bits`).
    fn under(&self, at: [i64; 3]) -> (u64, u8) {
        let n = self.n.map(|v| v as i64);
        let base = (0..3).map(|k| n[k] * (8 * at[k] + 1)).sum::<i64>() - 8 * self.d;
        let mut bits = 0u64;
        for s in 0..K * K * K {
            let v = base + 2 * (n[0] * (s % K) as i64 + n[1] * (s / K % K) as i64 + n[2] * (s / (K * K)) as i64);
            bits |= ((v < 0) as u64) << s;
        }
        let low = (0..3).map(|k| n[k] * at[k]).sum::<i64>() - self.d;
        let corners = (0..8u8).fold(0u8, |m, c| m | (((low + n[0] * (c & 1) as i64 + n[1] * (c >> 1 & 1) as i64 + n[2] * (c >> 2) as i64) < 0) as u8) << c);
        (bits, corners)
    }

    /// The samples under the plane as it was fitted, its offset not yet rounded.
    fn under_fitted(&self, at: [i64; 3]) -> u64 {
        let n = DVec3::new(self.n[0] as f64, self.n[1] as f64, self.n[2] as f64);
        let low = DVec3::new(at[0] as f64, at[1] as f64, at[2] as f64);
        (0..K * K * K).fold(0u64, |bits, s| {
            let p = low + DVec3::new((s % K) as f64 + 0.5, (s / K % K) as f64 + 0.5, (s / (K * K)) as f64 + 0.5) / K as f64;
            bits | ((n.dot(p) < self.real) as u64) << s
        })
    }
}

fn gcd(a: i32, b: i32) -> i32 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

/// Every way a brick's face can lie, in the octant where no part of the
/// normal is negative: the normal in lowest terms, and the longest side of
/// the smallest piece that has it.
fn leans() -> Vec<([i32; 3], i32)> {
    let mut all = vec![([1, 0, 0], 1), ([0, 1, 0], 1), ([0, 0, 1], 1)];
    // a ramp `run` along one axis and `rise` along another faces (rise, run) across them
    for (i, j) in [(0, 1), (0, 2), (1, 2)] {
        for run in 1..=LONGEST_RAMP {
            for rise in 1..=LONGEST_RAMP {
                if gcd(run, rise) == 1 {
                    let mut n = [0; 3];
                    (n[i], n[j]) = (rise, run);
                    all.push((n, run.max(rise)));
                }
            }
        }
    }
    // a corner piece a by b by c faces (1/a, 1/b, 1/c)
    for a in 1..=LONGEST_CORNER {
        for b in 1..=LONGEST_CORNER {
            for c in 1..=LONGEST_CORNER {
                if gcd(gcd(a, b), c) == 1 {
                    let n = [b * c, a * c, a * b];
                    let g = gcd(gcd(n[0], n[1]), n[2]);
                    all.push((n.map(|v| v / g), a.max(b).max(c)));
                }
            }
        }
    }
    all
}

/// The whole-number normal for a region: of those within [`SNAP`] of the
/// region's own and nearly as close to its surface as the closest of them,
/// the one whose pieces are smallest. `None` if no whole-number normal is
/// that near.
///
/// "Nearly as close" is within a fifth, or within a tenth of a cell: a
/// roof a network drew at 25.1 degrees is taken for 1 in 2 (26.6) and not
/// for 7 in 15, whose pieces would be as exact and fifteen cells long.
/// Closeness here is the spread of the cells' middles about the plane,
/// root mean square, which needs only the region's sums; whether the
/// region is flat enough to keep is judged afterwards and robustly
/// ([`fit`]).
fn snap(sum: &Sum, leans: &[([i32; 3], i32)]) -> Option<[i32; 3]> {
    let normal = sum.normal();
    let mut tried: Vec<(f64, i32, [i32; 3])> = Vec::new();
    for &(lean, longest) in leans {
        let n = [0, 1, 2].map(|k| if normal[k] < 0.0 { -lean[k] } else { lean[k] });
        let whole = DVec3::new(n[0] as f64, n[1] as f64, n[2] as f64);
        if whole.dot(normal) < SNAP * whole.length() {
            continue;
        }
        tried.push(((sum.spread(whole) / whole.length_squared()).sqrt(), longest, n));
    }
    let closest = tried.iter().map(|t| t.0).fold(f64::MAX, f64::min);
    let allowed = (1.2 * closest).max(0.1);
    tried.into_iter().filter(|t| t.0 <= allowed).min_by(|a, b| a.1.cmp(&b.1).then(a.0.total_cmp(&b.0)).then(a.2.cmp(&b.2))).map(|t| t.2)
}

/// The plane with whole-number normal `n` through a region's cells
/// (`members`, whose surface's middles `middle` gives), and how many of a
/// cell's samples may disagree with it (`wrong` counts them for one cell of
/// the region). `None` if the region is not flat enough for one plane.
///
/// The offset is the median of where the cells' middles put it, and the
/// roughness the median distance from that, as a standard deviation
/// (times 1.4826: Rousseeuw and Croux 1993,
/// <https://doi.org/10.1080/01621459.1993.10476408>). A mean and a root
/// mean square were used first. On the clean house, whose roof is exactly
/// 1 in 2 on the lattice, the cells at the roof's edges, which hold a
/// sliver of the gable or the eave as well, made the roof 0.09 of a cell
/// rough and put its offset 0.08 of a unit out; the median is not moved by
/// a tenth of the cells, and gives 0. The test that matters is curvature
/// against noise: measured with the median, the rough house's faces
/// (`made::rough_house`) are 0.01 to 0.04 of a cell rough, and the regions
/// grown on a sphere 96 across and on the lumpy ball 0.15 to 0.3, so
/// [`ROUGH`] lies between.
///
/// What a cell may disagree with the plane by is all or nothing. A face
/// drawn flat ([`DRAWN_FLAT`]) may disagree by no sample: whatever differs
/// from its plane is a feature of the mesh, and no feature of a clean mesh
/// is flattened. A rough face may disagree by [`NOISE`]. Something between
/// was tried first, four times the median of how many samples the region's
/// cells disagree by, and on the rough house that median is 0 for most
/// faces: a surface a little off a layer of samples moves none of them,
/// and a little the other way moves the whole layer of 16. Half the cells
/// of its front wall were then taken as the plane and half refused, and
/// the wall came out as a mixture of the two, rougher than either.
fn fit(n: [i32; 3], members: &[u32], middle: &dyn Fn(usize) -> DVec3, wrong: &dyn Fn(usize, &Plane) -> u32) -> Option<Plane> {
    let whole = DVec3::new(n[0] as f64, n[1] as f64, n[2] as f64);
    let median = |values: &mut Vec<f64>| {
        values.sort_by(f64::total_cmp);
        let half = values.len() / 2;
        if values.len() % 2 == 1 { values[half] } else { (values[half - 1] + values[half]) / 2.0 }
    };
    let mut along: Vec<f64> = members.iter().map(|k| whole.dot(middle(*k as usize))).collect();
    let real = median(&mut along);
    let mut off: Vec<f64> = along.iter().map(|t| (t - real).abs()).collect();
    let rough = 1.4826 * median(&mut off) / whole.length();
    if rough > ROUGH {
        return None;
    }
    let mut plane = Plane { n, d: real.round() as i64, real, rough, cells: members.len() as u32, noise: 0 };
    let mut counts: Vec<u32> = members.iter().map(|k| wrong(*k as usize, &plane)).collect();
    counts.sort_unstable();
    // (Past what [`NOISE`] lets any cell disagree by, the region is not a face of the solid at all: its median cell
    // disagrees with the plane by more. The triangles of a model put together from shells that pass through each other
    // are like that where they are inside another shell, as the floor of the house's roof is, inside its walls: the
    // samples there are all inside, and the plane would cut the solid in two. Such a region was given the most noise
    // allowed and claimed 210 cells of the clean house, which came out as 56 bricks in place of 10.)
    let usual = counts[counts.len() / 2];
    if 4 * usual > NOISE {
        return None;
    }
    plane.noise = if rough < DRAWN_FLAT { 0 } else { NOISE };
    Some(plane)
}

/// Whether two planes meet along a line through lattice points, where
/// they share an axis that neither slopes along: a ridge, an eave, or a
/// wall under a roof. Bricks on the two then end on the same line of the
/// lattice. Planes that share no such axis (a hip) always can.
fn meet_on_lattice(a: &Plane, b: &Plane) -> bool {
    let Some(axis) = (0..3).find(|k| a.n[*k] == 0 && b.n[*k] == 0) else { return true };
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let (p1, q1, p2, q2) = (a.n[u] as i64, a.n[v] as i64, b.n[u] as i64, b.n[v] as i64);
    let det = p1 * q2 - p2 * q1;
    // (parallel: they do not meet at all)
    det == 0 || ((a.d * q2 - b.d * q1) % det == 0 && (p1 * b.d - p2 * a.d) % det == 0)
}

/// Whether the solid where two regions' planes meet is what is under both
/// (a ridge, an eave, an outside corner) or what is under either (a
/// valley, an inside corner): by which side of each plane the other
/// region's middle lies. `a` and `b` are the planes, `ma` and `mb` the
/// middles of their regions' surfaces.
fn ridge(a: &Plane, ma: DVec3, b: &Plane, mb: DVec3) -> bool {
    let above = |p: &Plane, m: DVec3| (DVec3::new(p.n[0] as f64, p.n[1] as f64, p.n[2] as f64).dot(m) - p.real) / p.length();
    above(a, mb) + above(b, ma) < 0.0
}

/// The samples (or corners) under one, two or three planes, from the
/// samples under each, `parts`. `ridges` says of each pair, (0, 1), (0, 2)
/// and (1, 2), whether it meets as a ridge ([`ridge`]): a ridge's solid is
/// under both planes and a valley's under either.
///
/// Three planes meet at a corner in one of four ways, by how many of the
/// three pairs are ridges. All three: under all of them (the outside
/// corner of a box). None: under any (the inside corner of a room). One
/// ridge: under both of that pair, or under the third (a ridge running
/// into a wall it is lower than). Two ridges, which share one plane: under
/// that plane and under either of the other two (a wall under the two
/// slopes of a roof, at the eave of a hip).
fn joined(parts: &[u64], ridges: [bool; 3]) -> u64 {
    let pair = |a: u64, b: u64, and: bool| if and { a & b } else { a | b };
    match parts {
        [one] => *one,
        [a, b] => pair(*a, *b, ridges[0]),
        [a, b, c] => match ridges {
            [true, true, true] => a & b & c,
            [false, false, false] => a | b | c,
            [true, false, false] => (a & b) | c,
            [false, true, false] => (a & c) | b,
            [false, false, true] => (b & c) | a,
            [true, true, false] => a & (b | c),
            [true, false, true] => b & (a | c),
            [false, true, true] => c & (a | b),
        },
        _ => unreachable!("a cell has one to three planes"),
    }
}

/// What was found, for whoever wants to say so.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub planes: Vec<Plane>,
    /// regions grown, before those with no plane were let go
    pub grown: usize,
    /// cells of the surface, those in a region with a plane, cells whose samples were replaced, and cells of the surface the planes claimed that the mesh's samples did not bear out
    pub surface: usize,
    pub labelled: usize,
    pub replaced: usize,
    pub refused: usize,
}

/// The mesh's own samples in every cell this changed, for measuring the
/// bricks against the mesh and not against the planes.
pub(super) struct Truth {
    /// the cells the surface crosses, as `scan` found them
    pub sampled: Vec<(usize, u64)>,
    /// cells it does not cross that a plane now does, and whether each was full
    pub was: Vec<(usize, bool)>,
}

impl Truth {
    /// The mesh's samples in `cell`, if this is a cell either list has.
    pub fn bits(&self, cell: usize) -> Option<u64> {
        if let Ok(k) = self.sampled.binary_search_by_key(&cell, |s| s.0) {
            return Some(self.sampled[k].1);
        }
        self.was.binary_search_by_key(&cell, |s| s.0).ok().map(|k| if self.was[k].1 { u64::MAX } else { 0 })
    }
}

pub(super) struct Settled {
    pub truth: Truth,
    /// for each cell of the surface as it now is, the point its colour is read at and the triangle that point is on
    pub seen: Vec<(DVec3, u32)>,
    pub found: Found,
}

impl Settled {
    /// How many samples the build disagrees with the mesh by: the mesh's own
    /// samples, not the planes written over them. `bricks` are the
    /// stretched pieces, `shape` the unit pieces left once they are laid,
    /// and `full` a bit for each cell that held a cube just before they were.
    ///
    /// The fitter keeps its count of what is wrong as it goes, by what each
    /// step saves against the samples it was given; after `settle` those are
    /// the planes' samples, so the count is made again here. Three kinds of
    /// cell can differ from the mesh: those `settle` changed (both lists of
    /// [`Truth`]), and those a stretched piece covers, which may be cells no
    /// list has (a ramp's thick end over a full cell) and are then judged by
    /// `full`. Every other cell holds what the scan gave it.
    pub fn error(&self, bricks: &[CellBrick], shape: &[u8], full: &[u64], n: [usize; 3]) -> i64 {
        let mut unit = [0u64; 256];
        for &(mask, pattern) in patterns() {
            unit[mask as usize] = pattern;
        }
        let mut known: HashMap<(u8, [usize; 3]), Vec<u64>> = HashMap::new();
        let mut covered: HashMap<usize, u64> = HashMap::new();
        for b in bricks {
            let ext = b.ext.map(|v| v as usize);
            let pattern = known.entry((b.mask, ext)).or_insert_with(|| stretched(b.mask, ext));
            for (i, bits) in pattern.iter().enumerate() {
                let at = [b.min[0] as usize + i % ext[0], b.min[1] as usize + i / ext[0] % ext[1], b.min[2] as usize + i / (ext[0] * ext[1])];
                covered.insert(at[0] + n[0] * (at[1] + n[1] * at[2]), *bits);
            }
        }
        let fill = |cell: usize| covered.get(&cell).copied().unwrap_or(unit[shape[cell] as usize]);
        let listed = self.truth.sampled.iter().map(|&(cell, bits)| (bits ^ fill(cell)).count_ones() as i64).sum::<i64>() + self.truth.was.iter().map(|&(cell, was)| ((if was { u64::MAX } else { 0 }) ^ fill(cell)).count_ones() as i64).sum::<i64>();
        let unlisted = covered.iter().filter(|(cell, _)| self.truth.bits(**cell).is_none()).map(|(&cell, &bits)| ((if full[cell / 64] >> (cell % 64) & 1 == 1 { u64::MAX } else { 0 }) ^ bits).count_ones() as i64).sum::<i64>();
        listed + unlisted
    }
}

/// Find the flat regions and write their planes into the cells: `shape`,
/// `sampled` and `facing` are changed as if the mesh had been drawn with
/// those planes (see the top of this file). `pairs` is each cell with each
/// triangle that overlaps it, in order, as `scan` made it; `kept` the
/// cells that are never to be touched.
#[allow(clippy::too_many_arguments)]
pub(super) fn settle(stand: &Stand, n: [usize; 3], shape: &mut [u8], sampled: &mut Vec<(usize, u64)>, facing: &mut Vec<(DVec3, DVec3)>, nearest: &mut Vec<u32>, pairs: &[(u32, u32)], kept: &[usize], wedges: bool, threads: Threads) -> Settled {
    let mesh = stand.mesh;
    let cells = sampled.len();
    let place = |cell: usize| [cell % n[0], cell / n[0] % n[1], cell / (n[0] * n[1])];
    let mut slot = vec![0u32; shape.len()];
    for (k, &(cell, _)) in sampled.iter().enumerate() {
        slot[cell] = k as u32 + 1;
    }
    // the 26 cells round a cell, by their numbers
    let around = |cell: usize| {
        let at = place(cell);
        (0..27usize).filter(|r| *r != 13).filter_map(move |r| {
            let to = [at[0] as i64 + (r % 3) as i64 - 1, at[1] as i64 + (r / 3 % 3) as i64 - 1, at[2] as i64 + (r / 9) as i64 - 1];
            (0..3).all(|k| to[k] >= 0 && to[k] < n[k] as i64).then(|| to[0] as usize + n[0] * (to[1] as usize + n[1] * to[2] as usize))
        })
    };

    // 1. the surface in each cell
    let patches: Vec<Patch> = threads.map(cells, 64, |k| {
        let cell = sampled[k].0;
        let at = place(cell);
        let from = pairs.partition_point(|p| (p.0 as usize) < cell);
        let tris = pairs[from..].iter().take_while(|p| p.0 as usize == cell).map(|p| mesh.tris[p.1 as usize].map(|v| stand.from_mesh(super::d(v))));
        patch(tris, DVec3::new(at[0] as f64, at[1] as f64, at[2] as f64))
    });
    let flat = |k: usize| if patches[k].area > 1e-9 { patches[k].vec.length() / patches[k].area } else { 0.0 };
    // how nearly one way the surface faces over a cell and those round it: where a face is flattest, a region starts
    let calm: Vec<f64> = threads.map(cells, 256, |k| {
        let (mut vec, mut area) = (patches[k].vec, patches[k].area);
        for other in around(sampled[k].0).filter(|c| slot[*c] > 0).map(|c| slot[c] as usize - 1) {
            vec += patches[other].vec;
            area += patches[other].area;
        }
        if area > 1e-9 { vec.length() / area } else { 0.0 }
    });

    // 2. regions
    let (mut label, sums) = grow(sampled, &patches, &flat, &calm, &slot, &around);
    let grown = sums.len();

    // 3. a plane for each
    let leans = leans();
    let mut members: Vec<Vec<u32>> = vec![Vec::new(); sums.len()];
    for k in (0..cells).filter(|k| label[*k] != NONE) {
        members[label[k] as usize].push(k as u32);
    }
    let mut planes: Vec<Option<Plane>> = threads.map(sums.len(), 1, |r| {
        let normal = snap(&sums[r], &leans)?;
        let at = |k: usize| place(sampled[k].0).map(|v| v as i64);
        fit(normal, &members[r], &|k| patches[k].moment / patches[k].area, &|k, plane: &Plane| (sampled[k].1 ^ plane.under_fitted(at(k))).count_ones())
    });
    // (a region with no plane is no region: its cells are left as the scan found them)
    for k in 0..cells {
        if label[k] != NONE && planes[label[k] as usize].is_none() {
            label[k] = NONE;
        }
    }
    // which regions lie beside which, and how many cells of each touch the other
    let beside = threads.map_ranges(cells, 512, |range| {
        let mut found: Vec<(u32, u32)> = Vec::new();
        for k in range.filter(|k| label[*k] != NONE) {
            for other in around(sampled[k].0).filter(|c| slot[*c] > 0).map(|c| slot[c] as usize - 1) {
                if label[other] != NONE && label[other] != label[k] {
                    found.push((label[k], label[other]));
                }
            }
        }
        found
    });
    let mut beside: Vec<(u32, u32)> = beside.into_iter().flatten().collect();
    beside.sort_unstable();
    let mut touching: Vec<(u32, u32, u32)> = Vec::new();
    for pair in beside {
        match touching.last_mut() {
            Some(last) if (last.0, last.1) == pair => last.2 += 1,
            _ => touching.push((pair.0, pair.1, 1)),
        }
    }
    offsets(&mut planes, &touching);

    // 4. the cells each plane may have: its region's and the 26 round each of them
    let mut claims: Vec<(usize, u32)> = Vec::new();
    for k in (0..cells).filter(|k| label[*k] != NONE && planes[label[*k] as usize].is_some()) {
        let cell = sampled[k].0;
        claims.push((cell, label[k]));
        claims.extend(around(cell).map(|c| (c, label[k])));
    }
    claims.sort_unstable();
    claims.dedup();
    let mut starts: Vec<usize> = (0..claims.len()).filter(|i| *i == 0 || claims[*i].0 != claims[*i - 1].0).collect();
    starts.push(claims.len());
    let mut never = kept.to_vec();
    never.sort_unstable();
    let all = patterns();
    let offered = if wedges { all } else { &all[..2] };
    let middles: Vec<DVec3> = sums.iter().map(Sum::middle).collect();
    let both = |a: u32, b: u32| ridge(planes[a as usize].as_ref().expect("claimed"), middles[a as usize], planes[b as usize].as_ref().expect("claimed"), middles[b as usize]);
    // (the cell, its new samples and corners, and the plane it faces)
    let changed: Vec<Option<(u64, u8, u32)>> = threads.map(starts.len() - 1, 64, |i| {
        let mine = &claims[starts[i]..starts[i + 1]];
        let cell = mine[0].0;
        if mine.len() > 3 || never.binary_search(&cell).is_ok() {
            return None;
        }
        let at = place(cell).map(|v| v as i64);
        let truth = if slot[cell] > 0 { sampled[slot[cell] as usize - 1].1 } else if shape[cell] == CUBE { u64::MAX } else { 0 };
        let of = |r: u32| planes[r as usize].as_ref().expect("claimed");
        let ridges = match mine.len() {
            1 => [false; 3],
            2 => [both(mine[0].1, mine[1].1), false, false],
            _ => [both(mine[0].1, mine[1].1), both(mine[0].1, mine[2].1), both(mine[1].1, mine[2].1)],
        };
        let (mut fitted, mut exact, mut corners) = ([0u64; 3], [0u64; 3], [0u64; 3]);
        for (j, c) in mine.iter().enumerate() {
            let (bits, at_corners) = of(c.1).under(at);
            (fitted[j], exact[j], corners[j]) = (of(c.1).under_fitted(at), bits, at_corners as u64);
        }
        let parts = mine.len();
        let (model, bits, corners) = (joined(&fitted[..parts], ridges), joined(&exact[..parts], ridges), joined(&corners[..parts], ridges) as u8);
        // (as rough as the roughest plane here allows: see `fit`)
        let noise = mine.iter().map(|c| of(c.1).noise).max().unwrap_or(0);
        if (truth ^ model).count_ones() > noise {
            return None;
        }
        // A cell the mesh does not cross is full or empty, and no face of the mesh is in it. The planes as moved onto
        // the lattice may cut into it by a little, as a roof moved down a sixth of a cell cuts into the full cells under
        // it, but no more than they may disagree with a cell of the surface: else the plane, carried a cell past where
        // its surface curves away, puts a face inside the solid. On the lumpy ball that left a sloped piece 1.7 from the
        // surface, where the worst without regions is 0.8.
        if slot[cell] == 0 && (truth ^ bits).count_ones() > noise {
            return None;
        }
        // the plane nearest the cell's middle is the one its piece is chosen by
        let near = mine.iter().map(|c| { let p = of(c.1); (((0..3).map(|k| p.n[k] as i64 * (2 * at[k] + 1)).sum::<i64>() - 2 * p.d).abs() as f64 / p.length(), c.1) }).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).map_or(mine[0].1, |m| m.1);
        Some((bits, corners, near))
    });

    // written in the order of the cells' numbers
    let truth_sampled = sampled.clone();
    let (mut was, mut replaced, mut refused) = (Vec::new(), 0, 0);
    let mut next: Vec<(usize, u64, (DVec3, DVec3), (DVec3, u32))> = Vec::with_capacity(cells);
    let mut old = 0;
    let keep = |k: usize| (sampled[k].0, sampled[k].1, facing[k], (facing[k].0, nearest[k]));
    for (i, change) in changed.iter().enumerate() {
        let cell = claims[starts[i]].0;
        while old < cells && sampled[old].0 < cell {
            next.push(keep(old));
            old += 1;
        }
        let here = (old < cells && sampled[old].0 == cell).then_some(old);
        let Some((bits, corners, plane)) = *change else {
            refused += here.is_some() as usize;
            continue;
        };
        let p = planes[plane as usize].as_ref().expect("claimed");
        let at = place(cell);
        let centre = DVec3::new(at[0] as f64 + 0.5, at[1] as f64 + 0.5, at[2] as f64 + 0.5);
        let unit = p.unit();
        let off = ((0..3).map(|k| p.n[k] as i64 * (2 * at[k] as i64 + 1)).sum::<i64>() - 2 * p.d) as f64 / (2.0 * p.length());
        let on = (centre - unit * off, unit);
        let truth = here.map_or(if shape[cell] == CUBE { u64::MAX } else { 0 }, |k| sampled[k].1);
        if bits == truth {
            // The solid is as it was, and so is the piece the scan chose for it (which a plane's corners, exactly on it
            // in a clean mesh, could otherwise change for one of two equal pieces). Only the way the surface faces here
            // is now the plane's exactly, for the laying of stretched pieces.
            if let Some(k) = here {
                next.push((cell, bits, on, (facing[k].0, nearest[k])));
                old += 1;
            }
            continue;
        }
        replaced += 1;
        if bits == 0 || bits == u64::MAX {
            if here.is_none() && (shape[cell] == CUBE) != (bits != 0) {
                was.push((cell, shape[cell] == CUBE));
            }
            shape[cell] = if bits == 0 { 0 } else { CUBE };
        } else {
            let seen = match here {
                Some(k) => (facing[k].0, nearest[k]),
                None => {
                    was.push((cell, shape[cell] == CUBE));
                    let hit = mesh.nearest(stand.to_mesh(centre), f64::INFINITY);
                    hit.map_or((centre, 0), |hit| (stand.from_mesh(hit.point), hit.tri as u32))
                }
            };
            shape[cell] = piece_for(bits, corners, offered).0;
            next.push((cell, bits, on, seen));
        }
        old += here.is_some() as usize;
    }
    while old < cells {
        next.push(keep(old));
        old += 1;
    }
    let labelled = (0..cells).filter(|k| label[*k] != NONE && planes[label[*k] as usize].is_some()).count();
    sampled.clear();
    facing.clear();
    nearest.clear();
    let mut seen = Vec::with_capacity(next.len());
    for (cell, bits, on, colour) in next {
        sampled.push((cell, bits));
        facing.push(on);
        nearest.push(colour.1);
        seen.push(colour);
    }
    Settled { truth: Truth { sampled: truth_sampled, was }, seen, found: Found { planes: planes.into_iter().flatten().collect(), grown, surface: cells, labelled, replaced, refused } }
}

/// Grow regions over the cells of the surface: a number for each cell
/// (or [`NONE`]) and what each region's cells add up to.
///
/// A region starts at the calmest cell not yet in one and takes in, a ring
/// at a time, each cell beside it whose surface faces within [`TURN`] of
/// the way the region's does and whose middle is within [`OFF`] of the
/// region's plane. The plane is the region's summed area vector through
/// its area-weighted middle, kept up as cells are added, so a cell is
/// held against the whole of what has been gathered and not against the
/// one cell beside it: comparing neighbour with neighbour lets a region
/// creep round a curve a few degrees at a time, and stops it at the
/// first bump on a flat face.
fn grow<I: Iterator<Item = usize>>(sampled: &[(usize, u64)], patches: &[Patch], flat: &dyn Fn(usize) -> f64, calm: &[f64], slot: &[u32], around: &dyn Fn(usize) -> I) -> (Vec<u32>, Vec<Sum>) {
    let cells = sampled.len();
    let mut label = vec![NONE; cells];
    let mut seeds: Vec<u32> = (0..cells as u32).filter(|k| flat(*k as usize) >= SEED_FLAT).collect();
    seeds.sort_by(|a, b| calm[*b as usize].total_cmp(&calm[*a as usize]).then(a.cmp(b)));
    let mut sums: Vec<Sum> = Vec::new();
    let mut queue = std::collections::VecDeque::new();
    for seed in seeds {
        if label[seed as usize] != NONE {
            continue;
        }
        let id = sums.len() as u32;
        let mut sum = Sum::default();
        sum.add(&patches[seed as usize]);
        let mut members = vec![seed];
        label[seed as usize] = id;
        queue.push_back(seed);
        while let Some(k) = queue.pop_front() {
            for other in around(sampled[k as usize].0).filter(|c| slot[*c] > 0).map(|c| slot[c] as usize - 1) {
                if label[other] != NONE || flat(other) < GROW_FLAT {
                    continue;
                }
                let (normal, p) = (sum.normal(), &patches[other]);
                if normal.dot(p.vec) < TURN * p.vec.length() || normal.dot(p.moment / p.area - sum.middle()).abs() > OFF {
                    continue;
                }
                label[other] = id;
                sum.add(p);
                members.push(other as u32);
                queue.push_back(other as u32);
            }
        }
        if members.len() < LEAST {
            for k in members {
                label[k as usize] = NONE;
            }
        } else {
            sums.push(sum);
        }
    }
    (label, sums)
}

/// Round each plane's offset, the largest region first, each to the whole
/// number within half a cell of where its surface put it that meets the
/// most of its already-settled neighbours on a line of the lattice
/// (`meet_on_lattice`), counted by how many cells touch; of equals, the
/// nearest to where the surface put it.
///
/// Rounding each alone leaves a roof's two slopes meeting between lattice
/// lines, and the ridge is then cells no piece fits. The largest first,
/// because a large face moved is seen and a small one moved is not.
fn offsets(planes: &mut [Option<Plane>], touching: &[(u32, u32, u32)]) {
    let mut order: Vec<usize> = (0..planes.len()).filter(|r| planes[*r].is_some()).collect();
    order.sort_by_key(|r| (std::cmp::Reverse(planes[*r].map_or(0, |p| p.cells)), *r));
    let mut settled = vec![false; planes.len()];
    for r in order {
        let Some(mut plane) = planes[r] else { continue };
        let from = touching.partition_point(|t| (t.0 as usize) < r);
        let beside: Vec<(Plane, u32)> = touching[from..].iter().take_while(|t| t.0 as usize == r).filter(|t| settled[t.1 as usize]).filter_map(|t| planes[t.1 as usize].map(|p| (p, t.2))).collect();
        let reach = 0.5 * plane.length() + 1e-9;
        let nearest = plane.real.round() as i64;
        let mut best = (0u32, f64::MAX, nearest);
        for d in nearest - 40..=nearest + 40 {
            let off = (d as f64 - plane.real).abs();
            if off > reach && d != nearest {
                continue;
            }
            plane.d = d;
            let met: u32 = beside.iter().filter(|(other, _)| meet_on_lattice(&plane, other)).map(|(_, cells)| *cells).sum();
            if met > best.0 || (met == best.0 && off < best.1) {
                best = (met, off, d);
            }
        }
        plane.d = best.2;
        planes[r] = Some(plane);
        settled[r] = true;
    }
}

#[cfg(test)]
mod tests {
    use super::super::form::Laid;
    use super::super::{made, Fitter, Import, Mesh, Stood};
    use super::*;
    use crate::shapes::{shape_info, Kind};
    use std::sync::Arc;

    /// A mesh stood on the floor `size` long, to be built by `fitter`.
    fn stood(mesh: &Arc<Mesh>, size: f64, fitter: Fitter) -> Stood {
        Stood::new(&Import { mesh: Some(mesh.clone()), fitter, ..Import::default() }, DVec3::new(0.5, 0.5, 0.5), size / 2.0, None, crate::spec::USUAL_MOST_CELLS).unwrap()
    }

    fn built(mesh: &Arc<Mesh>, size: f64, fitter: Fitter, threads: Threads) -> (Stood, Laid) {
        let form = stood(mesh, size, fitter);
        let laid = form.built(true, 80, 0.0, threads);
        (form, laid)
    }

    fn normals(laid: &Laid) -> Vec<[i32; 3]> {
        let mut all: Vec<[i32; 3]> = laid.regions.as_ref().expect("the regions fitter says what it found").planes.iter().map(|p| p.n).collect();
        all.sort_unstable();
        all
    }

    #[test]
    fn a_box_is_six_regions_and_a_rough_roof_is_two() {
        // a box 40 by 24 by 16 on the lattice: one region for each face, and nothing else
        let box_mesh = Arc::new(made::turned_box(0.0, 0.0));
        let (_, laid) = built(&box_mesh, 40.0, Fitter::Regions, Threads::forced(3));
        assert_eq!(normals(&laid), vec![[-1, 0, 0], [0, -1, 0], [0, 0, -1], [0, 0, 1], [0, 1, 0], [1, 0, 0]]);
        // the house as a network would draw it: each slope of the roof is one region, at 1 in 2, holding most of the slope's cells
        let rough = Arc::new(made::rough_house(64, 0.1));
        let (_, laid) = built(&rough, 56.0, Fitter::Regions, Threads::forced(3));
        let found = laid.regions.as_ref().unwrap();
        for slope in [[0, 1, 2], [0, -1, 2]] {
            let on: Vec<&Plane> = found.planes.iter().filter(|p| p.n == slope).collect();
            // (a slope is 56 cells long and 20 / cos 26.6 = 22.4 across, less the chimney's hole and the cells it shares with an edge)
            assert!(on.len() == 1 && on[0].cells > 900, "{slope:?}: {on:?}");
            assert!(on[0].rough < 0.05, "{:?}", on[0]);
        }
    }

    #[test]
    fn a_plane_is_snapped_to_the_whole_number_plane_nearest_it() {
        // cells whose surface lies on a plane turned a degree from y + 2z = 74.3, a little rough
        let tilt = 1f64.to_radians();
        let way = DVec3::new(0.0, 1.0, 2.0).normalize();
        let way = DVec3::new(way.z * tilt.sin(), way.y, way.z * tilt.cos()).normalize();
        let through = DVec3::new(5.0, 30.0, 22.15);
        let mut patches = Vec::new();
        for i in 0..10 {
            for j in 0..12 {
                let at = DVec3::new(i as f64 + 0.5, 20.0 + 2.0 * j as f64, 22.0);
                let on = at - way * way.dot(at - through);
                // (a wobble of a fiftieth of a cell, the same every time)
                let wobble = 0.02 * ((i * 7 + j * 3) % 5) as f64 / 4.0 - 0.01;
                patches.push(Patch { vec: way, area: 1.0, moment: on + way * wobble });
            }
        }
        let mut sum = Sum::default();
        patches.iter().for_each(|p| sum.add(p));
        let normal = snap(&sum, &leans()).unwrap();
        assert_eq!(normal, [0, 1, 2]);
        let members: Vec<u32> = (0..patches.len() as u32).collect();
        let plane = fit(normal, &members, &|k| patches[k].moment, &|_, _| 0).unwrap();
        // the middle of the patches is `through`, where y + 2z is 74.3
        assert_eq!(plane.d, 74);
        assert!((plane.real - 74.3).abs() < 0.05 && plane.rough < 0.08 && plane.noise == NOISE, "{plane:?}");
        // a plane drawn exactly on whole numbers is kept exactly where it is, and is let disagree with nothing
        let exact: Vec<DVec3> = (0..200).map(|i| { let (x, y) = ((i % 20) as f64, (i / 20) as f64); DVec3::new(x + 0.5, y + 0.5, (74.0 - (y + 0.5)) / 2.0) }).collect();
        let all: Vec<u32> = (0..200).collect();
        let plane = fit([0, 1, 2], &all, &|k| exact[k], &|_, _| 0).unwrap();
        assert_eq!((plane.d, plane.real, plane.rough, plane.noise), (74, 74.0, 0.0, 0));
        // a region its plane does not explain (its cells disagree with it by half their samples) has no plane
        assert!(fit([0, 1, 2], &all, &|k| exact[k], &|_, _| 32).is_none());
        // nor has one curved past ROUGH: the same cells bent into a trough a cell deep
        let bent: Vec<DVec3> = exact.iter().map(|p| *p + DVec3::Z * ((p.y - 5.0) / 5.0).powi(2)).collect();
        assert!(fit([0, 1, 2], &all, &|k| bent[k], &|_, _| 0).is_none());
    }

    #[test]
    fn a_whole_number_plane_is_built_exactly_as_the_smoothed_fitter_builds_it() {
        // the house at 56, the gem at 48 and a box at 40 have every face on the lattice: roofs at 1 in 2, walls, and faces sloping along all three axes
        for (mesh, size) in [(made::house(), 56.0), (made::gem(), 48.0), (made::turned_box(0.0, 0.0), 40.0)] {
            let mesh = Arc::new(mesh);
            let (_, regions) = built(&mesh, size, Fitter::Regions, Threads::forced(4));
            let (_, smoothed) = built(&mesh, size, Fitter::Smoothed, Threads::forced(4));
            assert!(regions.error.abs() < 1e-9, "{} wrong at {size}", regions.error);
            assert_eq!(regions.bricks, smoothed.bricks, "at {size}");
            let found = regions.regions.as_ref().unwrap();
            assert!(!found.planes.is_empty() && found.planes.iter().all(|p| (p.real - p.d as f64).abs() < 1e-5) && found.replaced == 0, "at {size}: {found:?}");
        }
    }

    #[test]
    fn where_planes_meet_the_solid_is_under_both_at_a_ridge_and_under_either_in_a_valley() {
        let plane = |n: [i32; 3], d: i64| Plane { n, d, real: d as f64, rough: 0.0, cells: 100, noise: 0 };
        // a roof's two slopes, meeting at y = 22, z = 26: each region's middle is under the other's plane
        let (east, west) = (plane([0, 1, 2], 74), plane([0, -1, 2], 30));
        let (east_middle, west_middle) = (DVec3::new(5.0, 32.0, 21.0), DVec3::new(5.0, 12.0, 21.0));
        assert!(ridge(&east, east_middle, &west, west_middle) && ridge(&west, west_middle, &east, east_middle));
        // an inside corner: a floor and the wall that stands on it
        let (floor, wall) = (plane([0, 0, 1], 2), plane([0, 1, 0], 5));
        assert!(!ridge(&floor, DVec3::new(5.0, 20.0, 2.0), &wall, DVec3::new(5.0, 5.0, 10.0)));
        // half-spaces through the middle of a cell along each axis, so that the ways of joining them differ
        let half = [plane([2, 0, 0], 1), plane([0, 2, 0], 1), plane([0, 0, 2], 1)].map(|p| p.under([0, 0, 0]).0);
        assert!(half.iter().all(|h| h.count_ones() == 32));
        let count = |bits: u64| bits.count_ones();
        // all ridges: the eighth under all three (the corner of a box); all valleys: all but the eighth above all three
        assert_eq!((count(joined(&half, [true; 3])), count(joined(&half, [false; 3]))), (8, 56));
        // a ridge of the first two running into the third: the quarter under both, or the half under the third
        assert_eq!(joined(&half, [true, false, false]), (half[0] & half[1]) | half[2]);
        assert_eq!(count(joined(&half, [true, false, false])), 16 + 32 - 8);
        assert_eq!(joined(&half, [false, false, true]), (half[1] & half[2]) | half[0]);
        // two ridges that share a plane: under it, and under either of the others
        assert_eq!(joined(&half, [true, true, false]), half[0] & (half[1] | half[2]));
        assert_eq!(joined(&half, [false, true, true]), half[2] & (half[0] | half[1]));
        assert_eq!(count(joined(&half, [true, true, false])), 24);
        // two planes and one
        assert_eq!((joined(&half[..2], [true, false, false]), joined(&half[..2], [false; 3]), joined(&half[..1], [false; 3])), (half[0] & half[1], half[0] | half[1], half[0]));
        // and the corners go the same way: the cell's corner at the origin is under all three, the far one under none
        let corners = [plane([2, 0, 0], 1), plane([0, 2, 0], 1), plane([0, 0, 2], 1)].map(|p| p.under([0, 0, 0]).1 as u64);
        assert_eq!(joined(&corners, [true; 3]), 1);
        assert_eq!(joined(&corners, [false; 3]), 0x7f);
    }

    #[test]
    fn a_rough_roof_is_long_ramps_in_fewer_bricks_and_says_truly_how_far_it_is_from_the_mesh() {
        let rough = Arc::new(made::rough_house(64, 0.1));
        let (form, regions) = built(&rough, 56.0, Fitter::Regions, Threads::forced(4));
        let (_, smoothed) = built(&rough, 56.0, Fitter::Smoothed, Threads::forced(4));
        let (with, without) = (form.measured(&regions, Threads::forced(4)), form.measured(&smoothed, Threads::forced(4)));
        // what it says is wrong is what is wrong, counted against the mesh and not against the planes
        assert!((with.wrong - regions.error).abs() < 1e-6, "said {} and measured {}", regions.error, with.wrong);
        // far fewer bricks and single sloped pieces, for a little closeness: the planes are moved onto the lattice
        assert!(regions.bricks.len() * 2 < smoothed.bricks.len(), "{} bricks with regions, {} without", regions.bricks.len(), smoothed.bricks.len());
        assert!(with.unit_sloped * 3 < without.unit_sloped * 2, "{} single sloped pieces with regions, {} without", with.unit_sloped, without.unit_sloped);
        assert!(with.wrong < 1.3 * without.wrong, "{} wrong with regions, {} without", with.wrong, without.wrong);
        // the roof above the walls is ramps at 1 in 2 running along it: most of its sloped cells are in ramps eight or more long
        let top = regions.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap();
        let roof = |b: &&CellBrick| b.min[2] >= top - 14 && b.mask != CUBE;
        let cells = |b: &CellBrick| (b.ext[0] * b.ext[1] * b.ext[2]) as usize;
        let long = |b: &&CellBrick| shape_info(b.mask).unwrap().kind == Kind::Ramp && b.ext[1] == 2 * b.ext[2] && b.ext[0] >= 8;
        let all: usize = regions.bricks.iter().filter(roof).map(cells).sum();
        let laid_long: usize = regions.bricks.iter().filter(roof).filter(long).map(cells).sum();
        assert!(laid_long * 10 > all * 8, "{laid_long} of the roof's {all} cells of sloped bricks are in long ramps");
        // and in far fewer pieces than without regions, where each cell's piece is chosen by the triangle nearest it
        let (pieces, before) = (regions.bricks.iter().filter(roof).count(), smoothed.bricks.iter().filter(roof).count());
        assert!(pieces * 3 < before, "{pieces} sloped bricks on the roof with regions, {before} without");
    }

    #[test]
    fn the_same_bricks_on_any_number_of_threads_and_every_time() {
        let rough = Arc::new(made::rough_house(48, 0.15));
        let (_, one) = built(&rough, 50.0, Fitter::Regions, Threads::ONE);
        let (_, many) = built(&rough, 50.0, Fitter::Regions, Threads::forced(5));
        let (_, again) = built(&rough, 50.0, Fitter::Regions, Threads::forced(3));
        assert!(!one.regions.as_ref().unwrap().planes.is_empty());
        assert_eq!((&one.bricks, one.error), (&many.bricks, many.error));
        assert_eq!(one.regions.as_ref().unwrap().planes, again.regions.as_ref().unwrap().planes);
        assert_eq!(one.bricks, again.bricks);
    }

    #[test]
    fn a_curved_surface_is_not_flattened() {
        // a ball with bumps and hollows all over it, each many cells across: no region of it is flat enough for a plane
        let lumpy = Arc::new(made::lumpy(64));
        let (form, regions) = built(&lumpy, 64.0, Fitter::Regions, Threads::forced(4));
        let (_, smoothed) = built(&lumpy, 64.0, Fitter::Smoothed, Threads::forced(4));
        let found = regions.regions.as_ref().unwrap();
        assert!(found.grown > 20 && found.labelled * 50 < found.surface, "{} of {} cells of surface are in a region with a plane", found.labelled, found.surface);
        let (with, without) = (form.measured(&regions, Threads::forced(4)), form.measured(&smoothed, Threads::forced(4)));
        // (and what it says is wrong is what is wrong: here 161 samples are wrong in cells that neither the surface nor a
        // plane crosses, under the thick ends of stretched pieces, which a count of the changed cells alone misses)
        assert!((with.wrong - regions.error).abs() < 1e-6, "said {} and measured {}", regions.error, with.wrong);
        // as close as without regions, on the whole and on average at the bricks' faces
        assert!(with.wrong < 1.03 * without.wrong && with.mean_gap < 1.03 * without.mean_gap, "{} wrong with regions, {} without; the mean gap {} and {}", with.wrong, without.wrong, with.mean_gap, without.mean_gap);
    }
}
