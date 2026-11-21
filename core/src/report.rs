//! A form and its fit written out as text, for a person or a program to read.
//!
//! A report has the spec in a form that [`parse_spec`] reads back, so the
//! same form can be rebuilt anywhere from the report alone; the bricks; and a
//! cell-by-cell comparison of the bricks against the form itself, measured
//! here independently of the fitters: where material is missing, where there
//! is extra, and for the worst cells what single shape would have done better.
//!
//! Plain text rather than JSON: it is read by eye as often as by code, the
//! maps are pictures, and it needs no parser beyond `split`.
//!
//! The spec's part of it is the save format, which has files of its own:
//! [`text`] writes and reads it, `fields` lists each comma setting once,
//! and [`error`] is what reading it can fail with.

pub mod error;
pub(crate) mod fields;
pub mod text;
pub use error::ReadError;
pub use text::{parse_spec, spec_text};

use crate::fit_volume::{patterns, K};
use crate::par::Threads;
use crate::shapes::{inside_sampled, shape_info, CellBrick, Kind, CUBE};
use crate::spec::{build, plane_axes, Built, Probe, Spec};
use glam::DVec3;
use std::fmt::Write;

const SAMPLES: u32 = (K * K * K) as u32;

/// One cell where the bricks and the form disagree.
#[derive(Clone, Copy, Debug)]
pub struct CellNote {
    pub at: [i32; 3],
    /// how many of the cell's 64 samples are inside the form
    pub form: u32,
    /// how many are inside a brick
    pub bricks: u32,
    /// how many are in one and not the other
    pub wrong: u32,
    /// the brick covering the cell, as an index into `Built::bricks`
    pub holds: Option<usize>,
    /// the single unit shape that fits this cell best (0 for empty), and how
    /// many samples it would still get wrong
    pub best: u8,
    pub best_wrong: u32,
    /// Whether another shape would do exactly as well as `best`. That is
    /// nearly always two mirror images, such as the two ramps that could cap
    /// a cell cut by a straight edge; neither is an improvement the fitter
    /// passed over, since it takes the symmetric choice on purpose.
    pub tied: bool,
}

/// The bricks measured against the form.
pub struct Analysis {
    /// volume of the form no brick covers, in cells cubed
    pub missing: f64,
    /// volume of brick outside the form
    pub extra: f64,
    /// volume of the form itself, within the cells looked at
    pub form_volume: f64,
    /// every cell with any disagreement, worst first
    pub cells: Vec<CellNote>,
    /// the box of cells looked at, and each cell's samples in it
    min: [i32; 3],
    dims: [usize; 3],
    form_bits: Vec<u64>,
    brick_bits: Vec<u64>,
}

/// Most cells an analysis will hold samples for (16 bytes each).
const MAX_ANALYSIS_CELLS: usize = 4_000_000;

pub fn analyse(spec: &Spec, built: &Built) -> Result<Analysis, String> {
    analyse_probe(&Probe::new(spec, built.grain)?, built)
}

/// [`analyse`] against a form already in hand.
pub fn analyse_probe(probe: &Probe, built: &Built) -> Result<Analysis, String> {
    scan(probe, built, true, None, Threads::available())
}

/// Most cells [`measure`] will look at, 4 bytes each, is the form's own
/// limit ([`crate::spec::Spec::most_cells`], carried on its `Probe`): it
/// was a constant of its own, 32,000,000, the same as the build's. A
/// limit raised past it built a sphere that could not then be measured,
/// which fell back to fitting it cell by cell (see `spec::build_at`). The
/// analysis a report keeps, [`MAX_ANALYSIS_CELLS`], is held apart: it is
/// 16 bytes a cell and more, and only a report asks for it, never a build.

/// How well bricks fit a form, as the form's volume and the volume where the
/// two disagree, without the cell-by-cell record [`analyse_probe`] keeps.
///
/// That record is 16 bytes and more a cell and is only wanted for a report.
/// Building needs just the two numbers, and needs them for forms far larger
/// than a report would be read for: with the record's limit in the way, a
/// sphere over 78 cells in radius could not be measured, and so was fitted
/// cell by cell after all, as fifty thousand bricks instead of five hundred.
pub(crate) fn measure(probe: &Probe, built: &Built, threads: Threads) -> Result<(f64, f64), String> {
    let found = scan(probe, built, false, None, threads)?;
    Ok((found.form_volume, found.missing + found.extra))
}

/// What the form holds of each cell its surface passes through, as found by
/// one measurement and good for the next of the same form.
pub(crate) type Seen = std::collections::HashMap<[i32; 3], (u64, u64)>;

/// [`measure`], for several builds of one form in turn.
///
/// Nearly all the time goes on asking the form about the 64 samples of each
/// cell its surface passes through, and the answers do not depend on the
/// bricks. A turned form is built two ways and both measured; with the
/// answers kept in `seen`, the second measurement asks almost nothing. A
/// lookup in a map for each such cell is nothing beside the 64 questions it
/// saves, and a map holds only the cells at the surface, where an array over
/// the whole box would hold every cell of two boxes that need not coincide.
pub(crate) fn measure_with(probe: &Probe, built: &Built, seen: &mut Seen, threads: Threads) -> Result<(f64, f64), String> {
    let found = scan(probe, built, false, Some(seen), threads)?;
    Ok((found.form_volume, found.missing + found.extra))
}

/// Where sample `s` of a cell is, from the cell's low corner (as
/// `fit_volume::sample`).
fn sample(s: usize) -> DVec3 {
    DVec3::new((s % K) as f64 + 0.5, (s / K % K) as f64 + 0.5, (s / (K * K)) as f64 + 0.5) / K as f64
}

/// The samples of the cell at `corner` that the brick `b` fills, its box
/// holding the cell.
fn samples_of(corner: DVec3, b: CellBrick) -> Result<u64, String> {
    // (a pole or a round brick fills its own shape in its box, see `special`)
    if b.is_special() {
        return Ok((0..K * K * K).fold(0u64, |bits, s| {
            let p = corner + sample(s);
            bits | (b.special.inside([0, 1, 2].map(|k| (p[k] - b.min[k] as f64) / b.ext[k] as f64)) as u64) << s
        }));
    }
    if b.mask == CUBE {
        return Ok(u64::MAX);
    }
    let info = shape_info(b.mask).ok_or("a brick has a mask that is not a shape")?;
    // (a cell wholly in or out of its brick's flat faces, as most of a large sloped brick's are, needs no samples)
    let lo = [0, 1, 2].map(|k| (corner[k] - b.min[k] as f64) / b.ext[k] as f64);
    let hi = [0, 1, 2].map(|k| (corner[k] + 1.0 - b.min[k] as f64) / b.ext[k] as f64);
    if let Some(within) = crate::shapes::box_within(info, lo, hi) {
        return Ok(if within { u64::MAX } else { 0 });
    }
    Ok((0..K * K * K).fold(0u64, |bits, s| {
        let p = corner + sample(s);
        let u = [0, 1, 2].map(|k| (p[k] - b.min[k] as f64) / b.ext[k] as f64);
        bits | (inside_sampled(info, u[0], u[1], u[2]) as u64) << s
    }))
}

/// The samples of the cell at `corner` that the bricks `here` fill
/// together: each brick whose box holds the cell, the one it belongs to
/// first.
fn bricks_bits(corner: DVec3, here: &[CellBrick]) -> Result<u64, String> {
    let mut bricks = 0;
    for b in here {
        bricks |= samples_of(corner, *b)?;
    }
    if here.len() > 1 {
        // A sample on the face two half bricks share is inside
        // the two of them together, though each alone counts
        // only the middle half of the samples on its sloped
        // face (see `inside_sampled`): two ramps filling a cell
        // measured an eighth of it empty, and a disc laid in
        // diagonally cut tiles read 9.5% wrong where the same
        // disc plain read 1.3%. Such a sample has a brick on
        // every side of it, which is asked of points a little
        // off it each way. One on an open sloped face has not,
        // and keeps the count its own brick gave it.
        let within = |p: DVec3| {
            here.iter().any(|b| {
                let u = [0, 1, 2].map(|k| (p[k] - b.min[k] as f64) / b.ext[k] as f64);
                if b.is_special() {
                    return b.special.inside(u);
                }
                b.mask == CUBE || shape_info(b.mask).is_some_and(|info| crate::shapes::inside_shape(info, u[0], u[1], u[2]))
            })
        };
        let open = !bricks;
        for s in (0..K * K * K).filter(|s| open >> s & 1 == 1) {
            let p = corner + sample(s);
            if (0..8).all(|n| within(p + DVec3::new(if n & 1 == 0 { -1e-4 } else { 1e-4 }, if n & 2 == 0 { -1e-4 } else { 1e-4 }, if n & 4 == 0 { -1e-4 } else { 1e-4 }))) {
                bricks |= 1 << s;
            }
        }
    }
    Ok(bricks)
}

/// How many more samples disagree with the form `probe` measured against
/// the bricks `after` than against `before`, the same solid joined into
/// fewer bricks (`fit_volume::join_alike`), as [`measure`] counts them.
///
/// Two ramps that run on and the one ramp they become fill the same cells,
/// but the samples on a sloped face that count as inside are the middle
/// half of each brick's face (`inside_sampled`), and the one ramp's middle
/// half is not the two ramps' two. Where the form's surface passes near,
/// [`measure`] then finds the one ramp a few samples further from the form
/// or nearer to it: a turned bell, 1.75 cells cubed of its 938.9. A form
/// whose figures are [`measure`]'s has them moved by this, and so they are
/// still what measuring its bricks finds (`spec::build_at`); measuring them
/// all again would take as long as the first time. Only the cells of the
/// ramps the join made are looked at, since no other cell's samples change,
/// and the form is asked only about the samples that do.
pub(crate) fn rejoined(probe: &Probe, before: &[CellBrick], after: &[CellBrick]) -> Result<i64, String> {
    let sloped = |b: &CellBrick| b.mask != CUBE && !b.is_special();
    let was: std::collections::HashSet<([i32; 3], [i32; 3], u8)> = before.iter().filter(|b| sloped(b)).map(|b| (b.min, b.ext, b.mask)).collect();
    let made: Vec<crate::fit_volume::Room> = after.iter().filter(|b| sloped(b) && !was.contains(&(b.min, b.ext, b.mask))).map(crate::fit_volume::room).collect();
    if made.is_empty() {
        return Ok(0);
    }
    let grid = crate::fit_volume::Grid::new(&made);
    // the bricks before and after whose boxes meet each made ramp's
    let near = |bricks: &[CellBrick]| {
        let mut near: Vec<Vec<u32>> = vec![Vec::new(); made.len()];
        for (k, b) in bricks.iter().enumerate() {
            grid.meeting(crate::fit_volume::room(b), |n, _| near[n].push(k as u32), &made);
        }
        near
    };
    let (near_before, near_after) = (near(before), near(after));
    let holding = |bricks: &[CellBrick], near: &[u32], c: [i32; 3]| -> Vec<CellBrick> {
        near.iter().map(|&k| bricks[k as usize]).filter(|b| (0..3).all(|q| b.min[q] <= c[q] && c[q] < b.min[q] + b.ext[q])).collect()
    };
    let mut done = std::collections::HashSet::new();
    let mut more = 0i64;
    for (n, r) in made.iter().enumerate() {
        for z in r.0[2]..r.1[2] {
            for y in r.0[1]..r.1[1] {
                for x in r.0[0]..r.1[0] {
                    let c = [x, y, z];
                    if !done.insert(c) {
                        continue;
                    }
                    let corner = DVec3::new(x as f64, y as f64, z as f64);
                    let (old, new) = (bricks_bits(corner, &holding(before, &near_before[n], c))?, bricks_bits(corner, &holding(after, &near_after[n], c))?);
                    if old == new {
                        continue;
                    }
                    // the form's samples and those on its surface, as `scan` finds them
                    let centre = probe.distance(corner + 0.5);
                    let (form, edge) = if centre > 0.87 {
                        (0, 0)
                    } else if centre < -0.87 {
                        (u64::MAX, 0)
                    } else {
                        (0..K * K * K).fold((0u64, 0u64), |(bits, edge), s| {
                            let d = probe.distance(corner + sample(s));
                            (bits | ((d < 0.0) as u64) << s, edge | ((d.abs() < 1e-9) as u64) << s)
                        })
                    };
                    let wrong = |bricks: u64| ((form ^ bricks) & !edge).count_ones() as i64;
                    more += wrong(new) - wrong(old);
                }
            }
        }
    }
    Ok(more)
}

/// What [`scan`] finds in some of the layers of cells it looks at.
struct Layers {
    /// samples inside the form, form no brick covers, and brick outside the form
    inside: u64,
    missing: u64,
    extra: u64,
    cells: Vec<CellNote>,
    /// each cell's samples, where they are kept
    form_bits: Vec<u64>,
    brick_bits: Vec<u64>,
    /// what the form was asked about here that `seen` did not hold
    asked: Vec<([i32; 3], (u64, u64))>,
}

/// How many cells of a measurement are worth a thread of their own (see
/// `par::Threads::map_ranges`). A cell of a solid sphere takes 130 to 180
/// nanoseconds on average (most are settled by their block or their middle,
/// and the few at the surface are asked about 64 times), so half a
/// millisecond is about 3,000 of them. Twice that and more, since a form
/// with less of its box at its surface than a sphere costs less a cell.
const CELLS_A_THREAD: usize = 8_000;

/// The bricks against the form, cell by cell. `keep` says whether to keep
/// what was found in each cell, for a report, or only the totals.
///
/// The layers of cells are shared out over `threads`. Measuring is most of
/// what a form laid out whole takes to build (see `spec::build_upright`),
/// and what is found in a cell depends on nothing found in another: the
/// totals are whole numbers of samples, added up in any grouping, and the
/// cells kept for a report are put end to end in the order of the layers.
/// Only `seen` is shared, and it is read while the layers are looked at
/// and added to afterwards, in order.
///
/// `seen` is `None` for a form measured once. Keeping what the form holds
/// of every cell at its surface, to be thrown away, was a fifth of what
/// measuring a sphere of radius 80 took once the layers were shared out:
/// eighty thousand entries put into a map, one at a time, on one thread.
///
/// Which brick holds each cell is worked out for each range of layers by
/// the thread that looks at them, from the bricks that reach into those
/// layers. It was one table of the whole box filled before any layer was
/// looked at, on one thread, and for the same sphere that was another
/// sixth of the measuring.
fn scan(probe: &Probe, built: &Built, keep: bool, mut seen: Option<&mut Seen>, threads: Threads) -> Result<Analysis, String> {
    let Some((low, high)) = crate::shapes::bounds(&built.bricks) else {
        return Err("there are no bricks to analyse".into());
    };
    // every brick, and a margin around them for parts of the form left unbuilt
    let pad = built.grain.max(1) + 1;
    let (min, max) = (low.map(|v| v - pad), high.map(|v| v + pad));
    let dims = [0, 1, 2].map(|i| (max[i] - min[i]) as usize);
    let count = dims[0] * dims[1] * dims[2];
    let limit = if keep { MAX_ANALYSIS_CELLS } else { probe.most_cells.max(0) as usize };
    if count > limit {
        return Err(format!("the build spans {count} cells, too many to analyse cell by cell (the limit is {limit})"));
    }
    let index = |c: [i32; 3]| {
        (c[0] - min[0]) as usize
            + dims[0] * ((c[1] - min[1]) as usize + dims[1] * (c[2] - min[2]) as usize)
    };

    // The form is asked about once for each block of cells before any cell
    // in it: where the block's middle is further from the surface than its
    // own corners are, every cell in it is wholly in or wholly out, and
    // none of them is asked about at all. Most of a solid's box is such
    // blocks; asking about every cell's middle was four fifths of the time
    // a large sphere took to build, the fitting itself a fiftieth.
    const BLOCK: i32 = 8;
    let blocks = [0, 1, 2].map(|k| (dims[k] as i32 + BLOCK - 1) / BLOCK);
    let mut far = vec![0i8; (blocks[0] * blocks[1] * blocks[2]) as usize];
    for bz in 0..blocks[2] {
        for by in 0..blocks[1] {
            for bx in 0..blocks[0] {
                let middle = DVec3::new((min[0] + bx * BLOCK) as f64, (min[1] + by * BLOCK) as f64, (min[2] + bz * BLOCK) as f64) + BLOCK as f64 / 2.0;
                let d = probe.distance(middle);
                // half the block's diagonal, and a cell's own half diagonal beyond it
                let reach = BLOCK as f64 * 0.867 + 0.87;
                far[(bx + blocks[0] * (by + blocks[1] * bz)) as usize] = if d > reach { 1 } else if d < -reach { -1 } else { 0 };
            }
        }
    }
    let seen_before: Option<&Seen> = seen.as_deref();
    let layer = dims[0] * dims[1];
    let found = threads.map_ranges(dims[2], CELLS_A_THREAD.div_ceil(layer.max(1)), |layers| -> Result<Layers, String> {
        let kept = if keep { layers.len() * layer } else { 0 };
        let (mut form_bits, mut brick_bits) = (vec![0u64; kept], vec![0u64; kept]);
        // these layers, and the place in the whole box of their first cell
        let (low, high) = (min[2] + layers.start as i32, min[2] + layers.end as i32);
        let first = index([min[0], min[1], low]);
        // the brick that holds each of their cells, counted from 1
        let mut owner = vec![0u32; layers.len() * layer];
        let mut shared: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
        for (i, b) in built.bricks.iter().enumerate() {
            for z in b.min[2].max(low)..(b.min[2] + b.ext[2]).min(high) {
                for y in 0..b.ext[1] {
                    for x in 0..b.ext[0] {
                        let cell = index([b.min[0] + x, b.min[1] + y, z]) - first;
                        if owner[cell] == 0 {
                            owner[cell] = i as u32 + 1;
                        } else {
                            // Two bricks in one box: half bricks either side of
                            // a diagonal, as a surface is built of. Few cells
                            // have a second, so they are kept apart from the
                            // one number every cell has.
                            shared.entry(cell).or_default().push(i);
                        }
                    }
                }
            }
        }
        let mut inside = 0u64;
        let (mut missing, mut extra) = (0u64, 0u64);
        let mut cells = Vec::new();
        let mut asked = Vec::new();
        for z in low..high {
            for y in min[1]..max[1] {
                for x in min[0]..max[0] {
                    let at = [x, y, z];
                    // (the cell's place among these layers)
                    let i = index(at) - first;
                    let corner = DVec3::new(x as f64, y as f64, z as f64);
                    // a cell whose centre is further from the surface than its
                    // corners are from its centre is wholly in or out
                    let block = far[((x - min[0]) / BLOCK + blocks[0] * ((y - min[1]) / BLOCK + blocks[1] * ((z - min[2]) / BLOCK))) as usize];
                    let centre = match block {
                        1 => f64::INFINITY,
                        -1 => f64::NEG_INFINITY,
                        _ => probe.distance(corner + 0.5),
                    };
                    // `edge` marks the samples that lie on the form's surface itself
                    let (form, edge) = if centre > 0.87 {
                        (0, 0)
                    } else if centre < -0.87 {
                        (u64::MAX, 0)
                    } else {
                        match seen_before.and_then(|seen| seen.get(&at)) {
                            Some(held) => *held,
                            None => {
                                let held = (0..K * K * K).fold((0u64, 0u64), |(bits, edge), s| {
                                    let d = probe.distance(corner + sample(s));
                                    (bits | ((d < 0.0) as u64) << s, edge | ((d.abs() < 1e-9) as u64) << s)
                                });
                                if seen_before.is_some() {
                                    asked.push((at, held));
                                }
                                held
                            }
                        }
                    };
                    let holds = (owner[i] > 0).then(|| owner[i] as usize - 1);
                    let bricks = match (holds, shared.get(&i)) {
                        (None, _) => 0,
                        (Some(h), None) => bricks_bits(corner, std::slice::from_ref(&built.bricks[h]))?,
                        (Some(h), Some(others)) => bricks_bits(corner, &std::iter::once(&h).chain(others).map(|&b| built.bricks[b]).collect::<Vec<_>>())?,
                    };
                    // A sample exactly on the form's surface is on neither side of
                    // it, so it agrees with whatever the bricks do there. Counted
                    // as outside, as a strict test has it, every sloped brick
                    // lying exactly along a sloped face of the form was charged
                    // for the samples on that face, and a pyramid built exactly
                    // measured 5% wrong.
                    let form = (form & !edge) | (bricks & edge);
                    inside += form.count_ones() as u64;
                    if keep {
                        form_bits[i] = form;
                        brick_bits[i] = bricks;
                    }
                    let wrong = (form ^ bricks).count_ones();
                    if wrong == 0 {
                        continue;
                    }
                    missing += (form & !bricks).count_ones() as u64;
                    extra += (bricks & !form).count_ones() as u64;
                    if !keep {
                        continue;
                    }
                    let &(best, pattern) = patterns()
                        .iter()
                        .min_by_key(|(_, p)| (form ^ p).count_ones())
                        .unwrap();
                    let best_wrong = (form ^ pattern).count_ones();
                    let tied = patterns()
                        .iter()
                        .filter(|(_, p)| (form ^ p).count_ones() == best_wrong)
                        .count()
                        > 1;
                    cells.push(CellNote {
                        at,
                        form: form.count_ones(),
                        bricks: bricks.count_ones(),
                        wrong,
                        holds,
                        best,
                        best_wrong,
                        tied,
                    });
                }
            }
        }
        Ok(Layers { inside, missing, extra, cells, form_bits, brick_bits, asked })
    });
    let (mut form_bits, mut brick_bits) = (Vec::new(), Vec::new());
    let mut inside = 0u64;
    let (mut missing, mut extra) = (0u64, 0u64);
    let mut cells = Vec::new();
    for layers in found {
        // (the first layers to fail, as on one thread)
        let layers = layers?;
        inside += layers.inside;
        missing += layers.missing;
        extra += layers.extra;
        cells.extend(layers.cells);
        form_bits.extend(layers.form_bits);
        brick_bits.extend(layers.brick_bits);
        if let Some(seen) = seen.as_deref_mut() {
            seen.extend(layers.asked);
        }
    }
    cells.sort_by_key(|c| (std::cmp::Reverse(c.wrong), c.at));
    let per = SAMPLES as f64;
    let form_volume = inside as f64 / per;
    Ok(Analysis {
        missing: missing as f64 / per,
        extra: extra as f64 / per,
        form_volume,
        cells,
        min,
        dims,
        form_bits,
        brick_bits,
    })
}

fn shape_name(mask: u8) -> String {
    match shape_info(mask) {
        None => "nothing".into(),
        Some(s) => format!("{} {mask:#04x}", format!("{:?}", s.kind).to_lowercase()),
    }
}

impl Analysis {
    /// Cells that hold nothing, or a single unit brick, where one particular
    /// unit shape would get at least an eighth of the cell more right: places
    /// a brick could simply be added or swapped.
    pub fn improvable<'a>(&'a self, built: &'a Built) -> impl Iterator<Item = &'a CellNote> {
        self.cells.iter().filter(|c| {
            let unit = c
                .holds
                .is_none_or(|h| built.bricks[h].ext == [built.grain.max(1); 3]);
            unit && !c.tied && c.best_wrong + SAMPLES / 8 <= c.wrong
        })
    }

    /// Three maps of one layer of cells across `axis` at `layer`: the form,
    /// the bricks, and their difference.
    fn maps(&self, axis: usize, layer: i32, out: &mut String) {
        let (ua, va) = plane_axes(axis);
        let (nu, nv) = (self.dims[ua], self.dims[va]);
        let names = ["x", "y", "z"];
        writeln!(
            out,
            "[layer {}={layer}]  {} runs left to right from {}, {} runs bottom to top from {}",
            names[axis], names[ua], self.min[ua], names[va], self.min[va]
        )
        .unwrap();
        let at = |u: usize, v: usize| {
            let mut c = [0usize; 3];
            (c[ua], c[va], c[axis]) = (u, v, (layer - self.min[axis]) as usize);
            c[0] + self.dims[0] * (c[1] + self.dims[1] * c[2])
        };
        let tenths = |n: u32| match (n * 10 + SAMPLES / 2) / SAMPLES {
            0 if n == 0 => '.',
            0 => '1',
            10 if n == SAMPLES => '#',
            10 => '9',
            t => char::from_digit(t, 10).unwrap(),
        };
        let level = |n: u32, base: u8| {
            (base + ((n * 10 + SAMPLES / 2) / SAMPLES).clamp(1, 10) as u8 - 1) as char
        };
        let kinds: [(&str, Box<dyn Fn(usize) -> char>); 3] = [
            ("form: how full each cell is, in tenths ('.' empty, '#' full)", Box::new(|i| tenths(self.form_bits[i].count_ones()))),
            ("bricks: the same, for what was built", Box::new(|i| tenths(self.brick_bits[i].count_ones()))),
            (
                "difference: a-j form missing from the bricks, A-J brick outside the form, in tenths of a cell",
                Box::new(|i| {
                    let (miss, over) = ((self.form_bits[i] & !self.brick_bits[i]).count_ones(), (self.brick_bits[i] & !self.form_bits[i]).count_ones());
                    match (miss, over) {
                        (0, 0) => '.',
                        (m, o) if m >= o => level(m, b'a'),
                        (_, o) => level(o, b'A'),
                    }
                }),
            ),
        ];
        for (title, cell) in kinds {
            writeln!(out, "{title}").unwrap();
            for v in (0..nv).rev() {
                let row: String = (0..nu).map(|u| cell(at(u, v))).collect();
                writeln!(out, "  {row}").unwrap();
            }
        }
    }
}

/// For a flat form: its pieces as plain geometry, and a drawing of them.
///
/// The maps of how full each cell is cannot show where one piece ends and
/// the next begins, or which way a slope faces, and those are what a fit
/// that looks wrong is usually wrong about. So each piece of the outline is
/// listed as a rectangle or right triangle with its corners, and drawn with
/// a letter of its own, four characters to a cell across and two up, against
/// the true form.
fn pieces(built: &Built, probe: &Probe, axis: usize, layer: i32, out: &mut String) {
    let (ua, va) = plane_axes(axis);
    let names = ["x", "y", "z"];
    // the pieces in the first layer of cells; a flat form is the same in all
    let flat: Vec<&crate::shapes::CellBrick> = built
        .bricks
        .iter()
        .filter(|b| b.min[axis] <= layer && layer < b.min[axis] + b.ext[axis])
        .collect();
    let letter = |i: usize| (b'a' + (i % 26) as u8) as char;
    writeln!(
        out,
        "[pieces]  each piece of the outline, with its corners as ({}, {})",
        names[ua], names[va]
    )
    .unwrap();
    for (i, b) in flat.iter().enumerate() {
        // the box's corners the piece keeps, in order round it
        let corners: Vec<String> = [(0, 0), (1, 0), (1, 1), (0, 1)]
            .into_iter()
            .filter(|&(cu, cv)| b.mask >> ((cu << ua) | (cv << va)) & 1 == 1)
            .map(|(cu, cv)| {
                format!(
                    "({}, {})",
                    b.min[ua] + cu as i32 * b.ext[ua],
                    b.min[va] + cv as i32 * b.ext[va]
                )
            })
            .collect();
        let kind = if corners.len() == 4 {
            "rectangle"
        } else {
            "triangle"
        };
        writeln!(
            out,
            "{}: {kind} {} by {}: {}",
            letter(i),
            b.ext[ua],
            b.ext[va],
            corners.join(" ")
        )
        .unwrap();
    }

    let lo = [
        flat.iter().map(|b| b.min[ua]).min().unwrap_or(0) - 1,
        flat.iter().map(|b| b.min[va]).min().unwrap_or(0) - 1,
    ];
    let hi = [
        flat.iter()
            .map(|b| b.min[ua] + b.ext[ua])
            .max()
            .unwrap_or(0)
            + 1,
        flat.iter()
            .map(|b| b.min[va] + b.ext[va])
            .max()
            .unwrap_or(0)
            + 1,
    ];
    // four characters to a cell if that fits a line, else two
    let across = if (hi[0] - lo[0]) * 4 <= 200 { 4 } else { 2 };
    if (hi[0] - lo[0]) * across > 240 {
        writeln!(out, "[drawing] too wide to draw").unwrap();
        return;
    }
    writeln!(out, "
[drawing]  {} left to right from {}, {} bottom to top from {}; {across} characters to a cell across, 2 up", names[ua], lo[0], names[va], lo[1]).unwrap();
    writeln!(out, "a letter: that piece, where the form is too. A CAPITAL: that piece, where the form is not. '!': form with no piece. '.': neither.").unwrap();
    for row in (0..(hi[1] - lo[1]) * 2).rev() {
        let v = lo[1] as f64 + (row as f64 + 0.5) / 2.0;
        let line: String = (0..(hi[0] - lo[0]) * across)
            .map(|col| {
                let u = lo[0] as f64 + (col as f64 + 0.5) / across as f64;
                let mut p = DVec3::ZERO;
                (p[ua], p[va], p[axis]) = (u, v, layer as f64 + 0.5);
                let in_form = probe.distance(p) < 0.0;
                let holder = flat.iter().position(|b| {
                    let t = [0, 1, 2].map(|k| (p[k] - b.min[k] as f64) / b.ext[k] as f64);
                    t.iter().all(|c| (0.0..1.0).contains(c))
                        && shape_info(b.mask)
                            .is_some_and(|info| inside_sampled(info, t[0], t[1], t[2]))
                });
                match (holder, in_form) {
                    (Some(i), true) => letter(i),
                    (Some(i), false) => letter(i).to_ascii_uppercase(),
                    (None, true) => '!',
                    (None, false) => '.',
                }
            })
            .collect();
        writeln!(out, "  {line}").unwrap();
    }
    writeln!(out).unwrap();
}

/// The settings of `spec` alone, every value, with nothing built: a
/// report of a form too large to build, which [`report`] refuses as its
/// build does (the user, 2026-11-20: "I should be able to report just the
/// values for each setting as well, which shouldn't have a brick limit").
/// Its first line says it is settings only, and its `[spec]` section opens
/// as a report's does, so it is read back as the form it reports.
pub fn settings_report(spec: &Spec) -> String {
    // (the heading keeps the format's mark, as `report`'s does)
    format!("# arcs report 1, settings only: the form was not built, so there is no fit or comparison, and no limit on its size. Each comma setting's values are named under it.\n[spec]\n{}", text::settings_text(spec))
}

/// Build `spec` and describe the result. See the module documentation.
pub fn report(spec: &Spec) -> Result<String, String> {
    let built = build(spec)?;
    let analysis = analyse(spec, &built)?;
    let mut out = String::new();
    let w = &mut out;
    // (the heading keeps the program's first name: it marks the format, and
    // reports already saved begin with it)
    writeln!(w, "# arcs report 1. Lengths are in cells (microbricks, 2 game units). Cell (x, y, z) spans x..x+1 and so on.").unwrap();
    writeln!(w, "[spec]\n{}", spec_text(spec)).unwrap();

    let count = |kind: Kind| {
        built
            .bricks
            .iter()
            .filter(|b| !b.is_special() && shape_info(b.mask).is_some_and(|s| s.kind == kind))
            .count()
    };
    let special = built.bricks.iter().filter(|b| b.is_special()).count();
    writeln!(w, "[fit]").unwrap();
    writeln!(w, "brick size = {}", built.grain).unwrap();
    writeln!(
        w,
        "bricks = {} ({} cubes, {} ramps, {} tetrahedra, {} cut cubes, {} hips, {} inner corners, {} half corners, {} poles, round and octagonal bricks)",
        built.bricks.len(),
        count(Kind::Cube),
        count(Kind::Ramp),
        count(Kind::Tet),
        count(Kind::Cut),
        count(Kind::Hip),
        count(Kind::Inner),
        count(Kind::HalfOuter) + count(Kind::HalfInner) + count(Kind::HalfInnerInv),
        special
    )
    .unwrap();
    writeln!(w, "form volume = {:.2}", built.solid).unwrap();
    writeln!(
        w,
        "fitter's discrepancy = {:.2} ({:.2}%)",
        built.error,
        100.0 * built.error / built.solid
    )
    .unwrap();
    writeln!(
        w,
        "measured here: missing = {:.2}, extra = {:.2}, in {} cells",
        analysis.missing,
        analysis.extra,
        analysis.cells.len()
    )
    .unwrap();
    let improvable: Vec<&CellNote> = analysis.improvable(&built).collect();
    writeln!(
        w,
        "cells a single unit brick would improve = {}",
        improvable.len()
    )
    .unwrap();

    writeln!(
        w,
        "\n[improvable]  x y z | form/64 | bricks/64 | wrong | holds | better: shape (wrong)"
    )
    .unwrap();
    let describe = |c: &CellNote| {
        let holds = c.holds.map_or("nothing".to_string(), |h| {
            format!("brick {h} {}", shape_name(built.bricks[h].mask))
        });
        let tied = if c.tied { ", tied with another" } else { "" };
        format!(
            "{} {} {} | {} | {} | {} | {} | {} ({}{tied})",
            c.at[0],
            c.at[1],
            c.at[2],
            c.form,
            c.bricks,
            c.wrong,
            holds,
            shape_name(c.best),
            c.best_wrong
        )
    };
    for c in improvable.iter().take(60) {
        writeln!(w, "{}", describe(c)).unwrap();
    }
    writeln!(
        w,
        "\n[worst]  the same columns, for the cells furthest out whatever holds them"
    )
    .unwrap();
    for c in analysis.cells.iter().take(30) {
        writeln!(w, "{}", describe(c)).unwrap();
    }

    writeln!(w, "\n[bricks]  index: shape mask | min x y z | size x y z").unwrap();
    for (i, b) in built.bricks.iter().enumerate().take(500) {
        writeln!(
            w,
            "{i}: {} | {} {} {} | {} {} {}",
            shape_name(b.mask),
            b.min[0],
            b.min[1],
            b.min[2],
            b.ext[0],
            b.ext[1],
            b.ext[2]
        )
        .unwrap();
    }
    if built.bricks.len() > 500 {
        writeln!(w, "... and {} more", built.bricks.len() - 500).unwrap();
    }

    // How the outside looks: steps, and how far each face is off the form.
    writeln!(w).unwrap();
    let probe = Probe::new(spec, built.grain)?;
    let survey = crate::surface::survey(&probe, &built)?;
    survey.describe(&built, w);

    // Pictures. A flat form is the same in every layer, so one says it all.
    // A volume is cut through its middle each way, which shows its profile,
    // and at up to eight levels up z, which shows its outlines.
    writeln!(w).unwrap();
    let fits = |axis: usize| {
        let (ua, _) = plane_axes(axis);
        analysis.dims[ua] <= 160
    };
    match probe.flat() {
        Some((axis, w0, _)) if fits(axis) => {
            pieces(&built, &probe, axis, w0, w);
            analysis.maps(axis, w0, w)
        }
        Some(_) => writeln!(w, "[layers] too wide to draw").unwrap(),
        None => {
            let (min, dims) = survey.bounds();
            // through the middle of the cell at the centre: a cut exactly on
            // a lattice plane would run along brick faces and show neither side
            for axis in [1, 0] {
                survey.section(
                    &probe,
                    &built,
                    axis,
                    (min[axis] + dims[axis] as i32 / 2) as f64 + 0.5,
                    w,
                );
            }
            // just above each lattice plane, where a layer's outline is widest
            let levels = dims[2].saturating_sub(2).max(1);
            let step = levels.div_ceil(8);
            for k in (0..levels).step_by(step) {
                survey.section(&probe, &built, 2, (min[2] + 1 + k as i32) as f64 + 0.05, w);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curves::ArchType;
    use crate::spec::Form;

    fn at(x: f64, y: f64, z: f64) -> DVec3 {
        DVec3::new(x + 0.5, y + 0.5, z + 0.5)
    }

    #[test]
    fn the_spec_can_be_read_back_out_of_a_whole_report() {
        let spec = Spec {
            form: Form::Sphere,
            points: vec![at(0.0, 0.0, 6.0)],
            radius: 6.0,
            fill: true,
            ..Spec::default()
        };
        let text = report(&spec).unwrap();
        assert_eq!(parse_spec(&text).unwrap(), spec);
        // a volume has no flat outline to list
        assert!(!text.contains("[pieces]"));
        let arch = Spec {
            form: Form::Arch(ArchType::Round),
            points: vec![at(-4.0, 0.0, 0.0), at(4.0, 0.0, 0.0)],
            thick: 1.0,
            depth: 1,
            ..Spec::default()
        };
        let flat = report(&arch).unwrap();
        for part in [
            "[pieces]",
            "triangle",
            "rectangle",
            "[drawing]",
            "[layer y=",
        ] {
            assert!(flat.contains(part), "no {part} in a flat form's report");
        }
        // every piece listed is drawn, under its own letter
        let listed = flat
            .lines()
            .skip_while(|l| !l.starts_with("[pieces]"))
            .skip(1)
            .take_while(|l| !l.is_empty())
            .count();
        let drawing: String = flat
            .lines()
            .skip_while(|l| !l.starts_with("[drawing]"))
            .skip(2)
            .take_while(|l| !l.is_empty())
            .collect();
        for i in 0..listed.min(26) {
            let letter = (b'a' + i as u8) as char;
            assert!(
                drawing.to_lowercase().contains(letter),
                "piece {letter} is listed but not drawn"
            );
        }
        for part in [
            "[spec]",
            "[fit]",
            "[improvable]",
            "[worst]",
            "[bricks]",
            "[surface]",
            "stepped =",
            "[steps]",
            "[section y=",
            "[section x=",
            "[section z=",
        ] {
            assert!(text.contains(part), "no {part} in the report");
        }
    }

    #[test]
    fn the_analysis_agrees_with_the_fitter_and_finds_a_removed_brick() {
        let spec = Spec {
            form: Form::Sphere,
            points: vec![at(0.0, 0.0, 0.0)],
            radius: 8.0,
            fill: true,
            ..Spec::default()
        };
        let mut built = build(&spec).unwrap();
        let whole = analyse(&spec, &built).unwrap();
        assert!(built.bricks.len() > 100);
        // measured independently, the disagreement is what the fitter said it was
        assert!(
            (whole.missing + whole.extra - built.error).abs() < 0.02 * built.error,
            "{} + {} vs {}",
            whole.missing,
            whole.extra,
            built.error
        );
        // at the closest fit there is nothing left that one unit brick would fix
        assert_eq!(whole.improvable(&built).count(), 0);

        // take away a unit brick that is not a cube: its cell must be
        // reported, with that brick as the cure. Any will do except one in a
        // cell where a second shape would fit exactly as well, which is
        // reported as a tie.
        let unit_ramps: Vec<usize> = (0..built.bricks.len())
            .filter(|&i| built.bricks[i].ext == [1; 3] && built.bricks[i].mask != CUBE)
            .collect();
        assert!(
            unit_ramps.len() > 10,
            "only {} unit pieces to try",
            unit_ramps.len()
        );
        let mut checked = 0;
        for gone in unit_ramps {
            if checked >= 3 {
                break;
            }
            let mut holed_build = built.clone();
            let brick = holed_build.bricks.remove(gone);
            let holed = analyse(&spec, &holed_build).unwrap();
            let note = holed
                .cells
                .iter()
                .find(|c| c.at == brick.min)
                .expect("the emptied cell is not reported at all");
            assert_eq!(note.holds, None);
            assert!(holed.missing > whole.missing);
            if note.tied {
                continue;
            }
            let found: Vec<&CellNote> = holed.improvable(&holed_build).collect();
            assert_eq!(found.len(), 1, "{brick:?}");
            assert_eq!((found[0].at, found[0].best), (brick.min, brick.mask));
            checked += 1;
        }
        assert!(checked >= 3, "only {checked} removals could be checked");
        built.bricks.clear();
    }

    /// A cube on its own costs one brick, the same as any other single shape,
    /// so the brick price must never leave one where a ramp would fit better.
    /// (It once did: ramps were charged and cubes were not.)
    #[test]
    fn no_lone_cube_is_left_where_another_shape_fits_better() {
        use crate::curves::ARCH_TYPES;
        let mut lone = 0;
        for kind in ARCH_TYPES {
            for (rise, thick) in [
                (None, 1.0),
                (Some(6.0), 2.0),
                (Some(10.0), 2.0),
                (Some(12.0), 3.0),
            ] {
                let spec = Spec {
                    form: Form::Arch(kind),
                    points: vec![at(-8.0, 0.0, 0.0), at(8.0, 0.0, 0.0)],
                    rise,
                    thick,
                    depth: 1,
                    ..Spec::default()
                };
                let built = build(&spec).unwrap();
                let analysis = analyse(&spec, &built).unwrap();
                // every cell some cube covers: a unit cube beside another
                // cube is not on its own, only left single by the merge
                let cubes: std::collections::HashSet<[i32; 3]> = built
                    .bricks
                    .iter()
                    .filter(|b| b.mask == CUBE)
                    .flat_map(|b| {
                        (0..b.ext[0]).flat_map(move |x| {
                            (0..b.ext[2]).map(move |z| [b.min[0] + x, b.min[1], b.min[2] + z])
                        })
                    })
                    .collect();
                let beside = |c: [i32; 3]| {
                    [[1, 0], [-1, 0], [0, 1], [0, -1]]
                        .iter()
                        .any(|d| cubes.contains(&[c[0] + d[0], c[1], c[2] + d[1]]))
                };
                for c in analysis.improvable(&built) {
                    let brick = c.holds.map(|h| built.bricks[h]);
                    assert!(brick.is_none_or(|b| b.mask != CUBE) || beside(c.at), "{kind:?} rise {rise:?} thick {thick}: lone cube at {:?} is {}/64 full; {} would leave {} wrong, not {}", c.at, c.form, shape_name(c.best), c.best_wrong, c.wrong);
                }
                lone += built.bricks.iter().filter(|b| b.ext == [1; 3]).count();
            }
        }
        assert!(
            lone > 20,
            "only {lone} unit bricks in all: the test is not looking at much"
        );

        // and in a volume: a sphere, where lone cubes sit all over the surface
        let spec = Spec {
            form: Form::Sphere,
            points: vec![at(0.0, 0.0, 0.0)],
            radius: 9.0,
            fill: true,
            ..Spec::default()
        };
        let built = build(&spec).unwrap();
        let analysis = analyse(&spec, &built).unwrap();
        let lumps = analysis
            .improvable(&built)
            .filter(|c| c.holds.is_some_and(|h| built.bricks[h].mask == CUBE))
            .count();
        assert_eq!(
            lumps, 0,
            "lone cubes on the sphere that another shape would fit better"
        );
    }

    #[test]
    fn a_flat_form_is_drawn_as_one_layer() {
        let spec = Spec {
            form: Form::Spline,
            points: vec![at(0.0, 0.0, 0.0), at(5.0, 0.0, 0.0)],
            thick: 1.0,
            depth: 1,
            ..Spec::default()
        };
        let text = report(&spec).unwrap();
        // a 6 x 1 bar: six full cells in a row, in both pictures, and no difference
        assert_eq!(text.matches("  ..######..\n").count(), 2, "{text}");
        assert!(text.contains("measured here: missing = 0.00, extra = 0.00"));
    }

    #[test]
    fn an_analysis_is_the_same_on_any_number_of_threads() {
        // the record a report is written from: every cell's samples and every cell that disagrees, in order
        let spec = Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 0.0)], radius: 9.0, fill: false, thick: 3.0, ..Spec::default() };
        let built = build(&spec).unwrap();
        let probe = Probe::new(&spec, built.grain).unwrap();
        let told = |a: &Analysis| (a.missing.to_bits(), a.extra.to_bits(), a.form_volume.to_bits(), a.form_bits.clone(), a.brick_bits.clone(), a.cells.iter().map(|c| (c.at, c.form, c.bricks, c.wrong, c.holds, c.best, c.best_wrong, c.tied)).collect::<Vec<_>>());
        let (mut seen_by_one, mut seen_by_several) = (Seen::new(), Seen::new());
        let one = scan(&probe, &built, true, Some(&mut seen_by_one), Threads::ONE).unwrap();
        assert!(one.cells.len() > 100 && one.form_bits.iter().any(|bits| *bits != 0));
        for threads in [2, 3, 7] {
            seen_by_several.clear();
            let several = scan(&probe, &built, true, Some(&mut seen_by_several), Threads::forced(threads)).unwrap();
            assert!(told(&one) == told(&several), "{threads} threads");
            assert_eq!(seen_by_one, seen_by_several, "{threads} threads");
        }
        // and with what the form holds already known from the measurement before
        let again = scan(&probe, &built, true, Some(&mut seen_by_several), Threads::forced(3)).unwrap();
        assert!(told(&one) == told(&again));
        // and with nothing kept of what the form holds, as a form measured once is
        let unkept = scan(&probe, &built, true, None, Threads::forced(3)).unwrap();
        assert!(told(&one) == told(&unkept));
    }

    /// A report of the settings alone is written for a form far over the
    /// limits, which a cell-by-cell report refuses as its build does: it
    /// builds nothing, says so on its first line, names each comma
    /// setting's values, and reads back as the form it reports.
    #[test]
    fn a_settings_report_is_written_for_a_form_too_large_to_build() {
        let maze = crate::maze::Maze { rings: 6, ..crate::maze::Maze::default() };
        let spec = Spec { form: crate::spec::Form::Maze, points: vec![DVec3::splat(0.5)], radius: 30_000.0, thick: 3.0, rise: Some(8.0), maze, most_cells: 1_000, ..Spec::default() };
        assert!(report(&spec).is_err());
        // (processor time, which a machine busy with the other tests does not lengthen: see `par::meter`)
        let (text, took) = crate::par::meter::processor_time(|| settings_report(&spec));
        assert!(took.as_secs_f64() < 0.5, "{took:?} of processor time");
        assert!(text.lines().next().unwrap().contains("settings only") && !text.contains("[fit]"), "{text}");
        assert!(text.contains("\nmaze = theta,6,") && text.contains("\n#   kind = theta\n#   rings = 6\n"), "{text}");
        assert_eq!(spec_text(&parse_spec(&text).unwrap()), spec_text(&spec));
    }
}
