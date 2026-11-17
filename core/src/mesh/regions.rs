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
//!    whole-number normal and a whole-number offset (`snap`, `offsets`).
//! 4. In the cells round a region the solid is taken to be the half-space
//!    under that plane, or under two or three such planes where regions
//!    meet (`settle`), but only in a cell where the planes as they were
//!    fitted, before they were moved, agree with the mesh's own samples to
//!    within [`NOISE`]. Everywhere else the mesh's samples stand.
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
//! one, and the region is accepted only if its surface then lies within
//! [`ROUGH`] of a cell of the plane, root mean square. Its offset is then
//! rounded, which moves it by at most half of one over the normal's
//! length: half a cell for a wall, 0.22 of a cell for a roof at 1 in 2,
//! less for anything steeper in whole numbers.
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

use super::scan::piece_for;
use super::stand::Stand;
use crate::fit_volume::{patterns, K};
use crate::par::Threads;
use crate::shapes::CUBE;
use glam::DVec3;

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
/// The fewest cells a region may have.
const LEAST: usize = 12;
/// The cosine of the furthest a whole-number normal may be from a
/// region's own (10 degrees) and be tried for it.
const SNAP: f64 = 0.985;
/// The furthest, in cells and root mean square, that a region's surface
/// may lie from its plane once the plane's normal is a whole-number one.
const ROUGH: f64 = 0.3;
/// How many of a cell's 64 samples may disagree with the planes as fitted
/// for the cell to be taken as the planes'.
const NOISE: u32 = 20;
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

    fn with(&self, other: &Sum) -> Sum {
        let mut second = self.second;
        for k in 0..6 {
            second[k] += other.second[k];
        }
        Sum { vec: self.vec + other.vec, area: self.area + other.area, moment: self.moment + other.moment, second, cells: self.cells + other.cells }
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
/// the one whose pieces are smallest. `None` if the surface is further
/// than [`ROUGH`] from every such plane.
///
/// "Nearly as close" is within a fifth, or within a tenth of a cell: a
/// roof a network drew at 25.1 degrees is taken for 1 in 2 (26.6) and not
/// for 7 in 15, whose pieces would be as exact and fifteen cells long.
fn snap(sum: &Sum, leans: &[([i32; 3], i32)]) -> Option<Plane> {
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
    let (rough, _, n) = tried.into_iter().filter(|t| t.0 <= allowed).min_by(|a, b| a.1.cmp(&b.1).then(a.0.total_cmp(&b.0)).then(a.2.cmp(&b.2)))?;
    if rough > ROUGH {
        return None;
    }
    let real = DVec3::new(n[0] as f64, n[1] as f64, n[2] as f64).dot(sum.middle());
    Some(Plane { n, d: real.round() as i64, real, rough, cells: sum.cells })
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

/// What was found, for whoever wants to say so.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub planes: Vec<Plane>,
    /// regions grown, before those with no plane were let go
    pub grown: usize,
    /// cells of the surface, those in a region with a plane, cells whose samples were replaced, and cells the planes claimed that the mesh's samples did not bear out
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
    let (label, sums) = grow(sampled, &patches, &flat, &calm, &slot, &around);
    let grown = sums.len();

    // 3. a plane for each
    let leans = leans();
    let mut planes: Vec<Option<Plane>> = sums.iter().map(|sum| snap(sum, &leans)).collect();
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
    // whether the solid under two regions' planes is what is under both (a ridge) or under either (a valley): by which side of each the other's surface lies
    let both = |a: u32, b: u32| {
        let (pa, pb) = (planes[a as usize].as_ref().expect("claimed"), planes[b as usize].as_ref().expect("claimed"));
        let under = |p: &Plane, m: DVec3| DVec3::new(p.n[0] as f64, p.n[1] as f64, p.n[2] as f64).dot(m) - p.real;
        under(pa, middles[b as usize]) / pa.length() + under(pb, middles[a as usize]) / pb.length() < 0.0
    };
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
        let fitted: Vec<u64> = mine.iter().map(|c| of(c.1).under_fitted(at)).collect();
        let exact: Vec<(u64, u8)> = mine.iter().map(|c| of(c.1).under(at)).collect();
        // one plane; two, under both or under either; three, by how many of the three pairs are ridges
        let (model, bits, corners) = match mine.len() {
            1 => (fitted[0], exact[0].0, exact[0].1),
            2 => {
                if both(mine[0].1, mine[1].1) { (fitted[0] & fitted[1], exact[0].0 & exact[1].0, exact[0].1 & exact[1].1) } else { (fitted[0] | fitted[1], exact[0].0 | exact[1].0, exact[0].1 | exact[1].1) }
            }
            _ => {
                let ridge = [both(mine[0].1, mine[1].1), both(mine[0].1, mine[2].1), both(mine[1].1, mine[2].1)];
                // (x, y) the pair joined first and z the third, `inner` how the pair is joined and `outer` how the third is
                let join = |x: usize, y: usize, z: usize, inner: bool, outer: bool| {
                    let pair = |a: u64, b: u64, and: bool| if and { a & b } else { a | b };
                    (pair(pair(fitted[x], fitted[y], inner), fitted[z], outer), pair(pair(exact[x].0, exact[y].0, inner), exact[z].0, outer), pair(pair(exact[x].1 as u64, exact[y].1 as u64, inner), exact[z].1 as u64, outer) as u8)
                };
                match ridge {
                    [true, true, true] => join(0, 1, 2, true, true),
                    [false, false, false] => join(0, 1, 2, false, false),
                    // one ridge: under both of that pair, or under the third
                    [true, false, false] => join(0, 1, 2, true, false),
                    [false, true, false] => join(0, 2, 1, true, false),
                    [false, false, true] => join(1, 2, 0, true, false),
                    // two ridges that share a plane: under it, and under either of the others
                    [true, true, false] => join(1, 2, 0, false, true),
                    [true, false, true] => join(0, 2, 1, false, true),
                    [false, true, true] => join(0, 1, 2, false, true),
                }
            }
        };
        if (truth ^ model).count_ones() > NOISE {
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
        replaced += (bits != truth) as usize;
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
