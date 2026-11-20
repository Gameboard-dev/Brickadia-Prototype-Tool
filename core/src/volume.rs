//! A solid sampled into sparse chunks, and rebuilt only where it changes.
//!
//! The idea is OpenVDB's (Museth, 2013, <https://www.openvdb.org/>): the box
//! round a solid is cut into chunks of [`CHUNK`] cells a side, kept in a
//! hash map, and a chunk wholly outside the solid is not kept at all, and
//! one wholly inside is one value. Only the chunks the surface passes
//! through hold a byte a cell. It is made for the Landscape's caves
//! ([docs/plan/caves.md](../../docs/plan/caves.md)): a height surface plus
//! strokes in three dimensions that add or cut ([`Stroke`], [`stroked`]),
//! where each stroke changes a few chunks of a large box.
//!
//! # What a chunk holds
//!
//! What the cell-by-cell fitter (`fit_volume::classify`) finds for each of
//! its cells: the brick that fits it best, and the 64 samples of each cell
//! the surface crosses. A chunk is classified by that very function, over
//! its own box. Its cells are a whole number of the fitter's blocks of 8
//! (`fit_volume::BLOCK`), lined up with the blocks of the whole box, so a
//! chunk sees the same blocks, tests them against the same bound, and asks
//! the solid at the same places. A chunk's cells are then what a fit of the
//! whole box gives them, number for number.
//!
//! The bound test is the fitter's own: a block whose middle is further from
//! the surface than its corners are skipped, or filled, with one sample. A
//! chunk is empty or solid when all its blocks are. A test of the chunk's
//! own middle first was the alternative, and was left out: it would save a
//! few samples a chunk, and a distance that says "far" (`sdf::FAR_MARGIN`)
//! is only to be trusted over a block's reach, not a chunk's.
//!
//! # Bricks across chunks
//!
//! [`Volume::fit`] puts the chunks' cells side by side and runs the passes
//! that join cells into bricks (spikes dropped, ramps stretched, the rest
//! merged) over all of them, as `fit_volume` does: no brick is cut at a
//! chunk's face, and the bricks are those of `fit_volume` over the same
//! box, brick for brick. Fitting each chunk by itself and joining the
//! bricks at the faces afterwards was the alternative: a ramp or a block
//! may run 80 cells, across five chunks, and stitching would have to undo
//! and redo the merging to come to the same bricks. The passes are a sixth
//! to a third of a fit; the sampling is the rest, and it is what a chunk
//! keeps.
//!
//! # Threads
//!
//! Chunks are classified side by side, each on one thread, through
//! `par::Threads::map`, as the fitter shares out its rows of blocks. A
//! chunk depends on no other, and the cells come back to their own places,
//! so the result is the same on any number of threads.

use crate::fit_volume::{classify, finish, Fit, Opts, BLOCK};
use crate::par::Threads;
use crate::shapes::CUBE;
use glam::DVec3;
use std::collections::HashMap;

/// Cells a chunk is each way: two of the fitter's blocks. At 16 a chunk
/// the surface crosses is 4 KB; at 32, 32 KB, and a stroke two cells wide
/// would rebuild eight times the cells. Smaller than 16 is a block, and
/// the hash map and the chunks' edges would then be most of the work.
pub const CHUNK: usize = 16;
const _: () = assert!(CHUNK % BLOCK == 0);

/// The cells of a chunk the surface crosses.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Mixed {
    /// the brick of each cell, x fastest, over the chunk's own box
    shape: Box<[u8]>,
    /// the samples of the cells the surface crosses, by the cell's place in `shape`
    sampled: Vec<(u16, u64)>,
    /// the solid's volume and the disagreement, in samples (see `fit_volume::classify`)
    solid: u64,
    error: u64,
}

/// A chunk that is kept: wholly inside, or crossed by the surface. One
/// wholly outside is not kept.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Chunk {
    Solid,
    Mixed(Box<Mixed>),
}

/// A solid sampled into chunks over a box of cells.
pub struct Volume {
    min: [i32; 3],
    n: [usize; 3],
    opts: Opts,
    /// by the chunk's place, counted in chunks from `min`
    chunks: HashMap<[u32; 3], Chunk>,
}

/// How many chunks of each sort a volume holds, and the memory they take.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// the chunks in the box
    pub all: usize,
    pub solid: usize,
    /// the chunks the surface crosses
    pub mixed: usize,
    /// of those, how many differ from every other: what a DAG of chunks
    /// (one copy of each, shared) would keep
    pub unlike: usize,
    /// bytes the chunks take, near enough: a byte a cell of a crossed chunk,
    /// 16 a sampled cell, and the hash map's own
    pub bytes: usize,
}

impl Volume {
    /// An empty volume over the cells `min..max`, to be fitted with `opts`.
    pub fn new(min: [i32; 3], max: [i32; 3], opts: Opts) -> Volume {
        Volume { min, n: [0, 1, 2].map(|k| (max[k] - min[k]).max(0) as usize), opts, chunks: HashMap::new() }
    }

    /// The chunks across the box each way.
    fn across(&self) -> [usize; 3] {
        self.n.map(|n| n.div_ceil(CHUNK))
    }

    /// A chunk's first cell, and its size: [`CHUNK`] but at the box's far faces.
    fn span(&self, c: [u32; 3]) -> ([i32; 3], [usize; 3]) {
        let from = c.map(|v| v as usize * CHUNK);
        ([0, 1, 2].map(|k| self.min[k] + from[k] as i32), [0, 1, 2].map(|k| CHUNK.min(self.n[k] - from[k])))
    }

    /// Sample `f` (negative inside) into every chunk.
    pub fn sample(&mut self, f: &(impl Fn(DVec3) -> f64 + Sync)) {
        self.resample(f, self.min, [0, 1, 2].map(|k| self.min[k] + self.n[k] as i32));
    }

    /// Sample `f` again in the chunks that meet the cells `lo..hi`, and
    /// keep the rest as they are: for a solid that has changed only there,
    /// as a stroke changes its [`Stroke::reach`]. Returns how many chunks
    /// were sampled.
    ///
    /// Where `f` has changed outside `lo..hi` too, the chunks there are
    /// left as they were and the fit is of a solid that is neither: saying
    /// where a solid changed is the caller's, as a brush touch says which
    /// tiles of a lawn it reaches.
    pub fn resample(&mut self, f: &(impl Fn(DVec3) -> f64 + Sync), lo: [i32; 3], hi: [i32; 3]) -> usize {
        let across = self.across();
        let first = [0, 1, 2].map(|k| ((lo[k] - self.min[k]).max(0) as usize / CHUNK).min(across[k]));
        let last = [0, 1, 2].map(|k| ((hi[k] - self.min[k]).max(0) as usize).div_ceil(CHUNK).min(across[k]));
        let mut todo: Vec<[u32; 3]> = Vec::new();
        for z in first[2]..last[2] {
            for y in first[1]..last[1] {
                for x in first[0]..last[0] {
                    todo.push([x as u32, y as u32, z as u32]);
                }
            }
        }
        let one = Opts { threads: Threads::ONE, ..self.opts };
        // (two chunks a thread at the least: a crossed chunk is about a millisecond, and an empty one a few samples)
        let done = self.opts.threads.map(todo.len(), 2, |i| {
            let (at, size) = self.span(todo[i]);
            let (shape, sampled, solid, error) = classify(f, at, size, &one);
            if sampled.is_empty() && shape.iter().all(|s| *s == 0) {
                None
            } else if sampled.is_empty() && shape.iter().all(|s| *s == CUBE) {
                Some(Chunk::Solid)
            } else {
                Some(Chunk::Mixed(Box::new(Mixed { shape: shape.into_boxed_slice(), sampled: sampled.into_iter().map(|(i, bits)| (i as u16, bits)).collect(), solid, error })))
            }
        });
        for (c, chunk) in todo.iter().zip(done) {
            match chunk {
                Some(chunk) => self.chunks.insert(*c, chunk),
                None => self.chunks.remove(c),
            };
        }
        todo.len()
    }

    /// Every cell's brick, x fastest over the whole box, the samples of the
    /// cells the surface crosses in order, and the two totals: what
    /// `fit_volume::classify` gives for the box.
    fn cells(&self) -> (Vec<u8>, Vec<(usize, u64)>, u64, u64) {
        let n = self.n;
        let mut shape = vec![0u8; n[0] * n[1] * n[2]];
        let mut sampled: Vec<(usize, u64)> = Vec::new();
        let (mut solid, mut error) = (0u64, 0u64);
        let per_cell = 64;
        for (c, chunk) in &self.chunks {
            let (at, size) = self.span(*c);
            let from = [0, 1, 2].map(|k| (at[k] - self.min[k]) as usize);
            let index = |x: usize, y: usize, z: usize| from[0] + x + n[0] * (from[1] + y + n[1] * (from[2] + z));
            match chunk {
                Chunk::Solid => {
                    for z in 0..size[2] {
                        for y in 0..size[1] {
                            shape[index(0, y, z)..index(size[0], y, z)].fill(CUBE);
                        }
                    }
                    solid += (size[0] * size[1] * size[2]) as u64 * per_cell;
                }
                Chunk::Mixed(mixed) => {
                    for (k, row) in mixed.shape.chunks_exact(size[0]).enumerate() {
                        let at = index(0, k % size[1], k / size[1]);
                        shape[at..at + size[0]].copy_from_slice(row);
                    }
                    sampled.extend(mixed.sampled.iter().map(|&(i, bits)| {
                        let i = i as usize;
                        (index(i % size[0], i / size[0] % size[1], i / (size[0] * size[1])), bits)
                    }));
                    (solid, error) = (solid + mixed.solid, error + mixed.error);
                }
            }
        }
        // (the chunks come out of the map in no order; a cell's place is unique, so sorted they are in one order)
        sampled.sort_unstable_by_key(|s| s.0);
        (shape, sampled, solid, error)
    }

    /// The bricks: those `fit_volume` gives for the solid over the same
    /// box, brick for brick (see the top of this file).
    pub fn fit(&self) -> Fit {
        if self.n.contains(&0) {
            return Fit::default();
        }
        let (shape, sampled, solid, error) = self.cells();
        finish(shape, sampled, solid, error, self.min, self.n, &self.opts)
    }

    /// Whether the cell at `p` holds anything.
    pub fn filled(&self, p: [i32; 3]) -> bool {
        if (0..3).any(|k| p[k] < self.min[k] || p[k] >= self.min[k] + self.n[k] as i32) {
            return false;
        }
        let at = [0, 1, 2].map(|k| (p[k] - self.min[k]) as usize);
        match self.chunks.get(&at.map(|v| (v / CHUNK) as u32)) {
            None => false,
            Some(Chunk::Solid) => true,
            Some(Chunk::Mixed(mixed)) => {
                let size = self.span(at.map(|v| (v / CHUNK) as u32)).1;
                let i = at.map(|v| v % CHUNK);
                mixed.shape[i[0] + size[0] * (i[1] + size[1] * i[2])] != 0
            }
        }
    }

    /// The cells that face up: something in them and nothing in the cell
    /// above. Water stands and plants grow on these. A column has one for
    /// the top of the ground and one more for each floor under it, a
    /// tunnel's or a cave's, which a height for each column cannot say.
    /// In order, x fastest, then y, then z.
    pub fn tops(&self) -> Vec<[i32; 3]> {
        let mut found = Vec::new();
        for (c, chunk) in &self.chunks {
            let (at, size) = self.span(*c);
            let here = |x: usize, y: usize, z: usize| match chunk {
                Chunk::Solid => true,
                Chunk::Mixed(mixed) => mixed.shape[x + size[0] * (y + size[1] * z)] != 0,
            };
            for z in 0..size[2] {
                for y in 0..size[1] {
                    for x in 0..size[0] {
                        let above = if z + 1 < size[2] { here(x, y, z + 1) } else { self.filled([at[0] + x as i32, at[1] + y as i32, at[2] + z as i32 + 1]) };
                        if here(x, y, z) && !above {
                            found.push([at[0] + x as i32, at[1] + y as i32, at[2] + z as i32]);
                        }
                    }
                }
            }
        }
        found.sort_unstable_by_key(|p| (p[2], p[1], p[0]));
        found
    }

    /// What it holds, and the memory that takes (see [`Stats`]).
    pub fn stats(&self) -> Stats {
        let across = self.across();
        let mut stats = Stats { all: across[0] * across[1] * across[2], ..Stats::default() };
        let mut seen: HashMap<&Chunk, ()> = HashMap::new();
        for chunk in self.chunks.values() {
            // (a hash map's entry: the key, the value and a control byte, near enough)
            stats.bytes += 12 + std::mem::size_of::<Chunk>() + 1;
            match chunk {
                Chunk::Solid => stats.solid += 1,
                Chunk::Mixed(mixed) => {
                    stats.mixed += 1;
                    stats.bytes += std::mem::size_of::<Mixed>() + mixed.shape.len() + mixed.sampled.len() * 16;
                    seen.insert(chunk, ());
                }
            }
        }
        stats.unlike = seen.len();
        stats
    }
}

/// A stroke in three dimensions that adds to a solid or cuts out of it
/// (docs/plan/caves.md): a bore from `from` to `to`, round, `radius` across
/// from its line. A bore with a flat floor and other shapes of stroke come
/// with the caves themselves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub from: DVec3,
    pub to: DVec3,
    pub radius: f64,
    /// taken out of the solid (a bore) where false adds to it
    pub cut: bool,
}

impl Stroke {
    /// The distance to the stroke's own surface: negative inside it, and
    /// exact, as a distance to a segment less a radius is.
    pub fn distance(&self, p: DVec3) -> f64 {
        let along = self.to - self.from;
        let t = if along.length_squared() > 0.0 { ((p - self.from).dot(along) / along.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
        (p - (self.from + along * t)).length() - self.radius
    }

    /// The cells a stroke can change the fit of: its box, and two cells
    /// more, since a cell's brick goes by the solid at its corners and a
    /// cell's middle is within a cell of the surface it is settled by.
    pub fn reach(&self) -> ([i32; 3], [i32; 3]) {
        let (lo, hi) = (self.from.min(self.to) - self.radius - 2.0, self.from.max(self.to) + self.radius + 2.0);
        (lo.to_array().map(|v| v.floor() as i32), hi.to_array().map(|v| v.ceil() as i32 + 1))
    }
}

/// `solid` with `strokes` added and cut, in their order: the least of the
/// solid and an added stroke, the most of the solid and a cut one turned
/// inside out. Both keep a distance from overstating, which the bound
/// tests rely on (see `sdf`).
pub fn stroked<'a>(solid: &'a (impl Fn(DVec3) -> f64 + Sync), strokes: &'a [Stroke]) -> impl Fn(DVec3) -> f64 + Sync + 'a {
    move |p| strokes.iter().fold(solid(p), |d, s| if s.cut { d.max(-s.distance(p)) } else { d.min(s.distance(p)) })
}

/// The ground under a height surface, `height(x, y)` cells up, as a
/// distance that never overstates: the height above or below it, made
/// smaller by how steep it may be. A surface no steeper than `steepest`
/// (rise over run) is never nearer a point than the height difference
/// over `sqrt(1 + steepest^2)`.
pub fn ground(height: impl Fn(f64, f64) -> f64 + Sync, steepest: f64) -> impl Fn(DVec3) -> f64 + Sync {
    let scale = 1.0 / (1.0 + steepest * steepest).sqrt();
    move |p| (p.z - height(p.x, p.y)) * scale
}

#[cfg(test)]
mod tests;
