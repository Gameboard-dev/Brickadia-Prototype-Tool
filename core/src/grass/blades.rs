//! The Landscape's blades, stones and reeds, laid tile by tile by
//! [`Rule`] (moved out of `grass.rs` by concern, 2026-11-20).

use super::*;

/// How much of a lawn's level grass has tufts of blades over its plates
/// unless given ([`Grass::coverage`]): about a third, where the ground
/// reads as a lawn from a player's height and the plates' studs still show
/// between the tufts. (The tufted plates of 2026-11-19 had one place in
/// eight, which came to 0.28 of the bricks of a lawn of blades; a third is
/// some 0.6 of them, and the slider takes it either way.)
pub const USUAL_COVERAGE: i32 = 30;

/// How far apart the places a tuft may stand are, in cells, and how far
/// its blades lean with the wind (0 to 1). They were the sliders How thick
/// it grows (at 70%) and Lean (at 30%), which the user found made no
/// difference one could see (2026-11-22): Grass coverage is what shows.
pub(super) const TUFT_GAP: f64 = 3.4 - 1.9 * 0.7;
pub(super) const TUFT_LEAN: f64 = 0.3;

/// How far out into water from dry ground a reed may stand, in cells (see
/// [`Ground::by_bank`]): the shallows by a bank. Within [`BY_WATER`], so
/// that a tuft is still asked again only where the ground within that of
/// it was worked out again (see `Model::laid`).
pub(super) const SHALLOWS: i32 = 3;

impl Ground {
    /// Whether dry ground the lawn covers is within [`SHALLOWS`] cells of
    /// cell `(x, y)`, either way: the margin of a water by its bank. A
    /// wet cell's depth does not say so: a very wide river stands only a
    /// cell or two over its level bed, all of which is as shallow as a
    /// pond's margin, and reeds stood all over it (the user, 2026-11-23:
    /// "Very wide rivers seem to become lots of small rivers scattered
    /// with lots of reeds").
    fn by_bank(&self, x: i32, y: i32) -> bool {
        (y - SHALLOWS..=y + SHALLOWS).any(|y| (x - SHALLOWS..=x + SHALLOWS).any(|x| self.index(x, y).is_some_and(|c| self.flags[c] & (COVERED | WET) == COVERED)))
    }
}

/// The numbers a lawn's blades, stones and reeds are thrown by.
pub(super) fn seed_of(grass: &Grass) -> u32 {
    grass.seed as u32 ^ 0x9A55
}

/// A direction, any at all, evenly, from two numbers of 0 to 1.
pub(super) fn any_way(u: f64, v: f64) -> DVec3 {
    let (z, turn) = (2.0 * u - 1.0, TAU * v);
    let flat = (1.0 - z * z).max(0.0).sqrt();
    DVec3::new(flat * turn.cos(), flat * turn.sin(), z)
}

/// A step of one cell the way `d` mostly points, along x or y.
pub(super) fn step_of(d: DVec2) -> [i32; 2] {
    if d.x.abs() >= d.y.abs() {
        [if d.x >= 0.0 { 1 } else { -1 }, 0]
    } else {
        [0, if d.y >= 0.0 { 1 } else { -1 }]
    }
}

/// A sloped brick whose top falls away from the side `towards` is on:
/// a box less its top edge on the far side. A blade's tip, pointing the
/// way the blade leans.
pub(super) fn tip(towards: [i32; 2]) -> u8 {
    // (a corner is the bit x | y << 1 | z << 2: see `crate::shapes`)
    match towards {
        [1, 0] => !(1 << 4 | 1 << 6),
        [-1, 0] => !(1 << 5 | 1 << 7),
        [0, 1] => !(1 << 4 | 1 << 5),
        _ => !(1 << 6 | 1 << 7),
    }
}

/// A sloped brick whose foot falls away on the side `towards` is on: a
/// box less its bottom edge on that side. The head of a step of a reed's
/// blade, under [`tip`] of the same way in the cell before it.
pub(super) fn heel(towards: [i32; 2]) -> u8 {
    // (a corner is the bit x | y << 1 | z << 2: see `crate::shapes`)
    match towards {
        [1, 0] => !(1 << 1 | 1 << 3),
        [-1, 0] => !(1 << 0 | 1 << 2),
        [0, 1] => !(1 << 2 | 1 << 3),
        _ => !(1 << 0 | 1 << 1),
    }
}

/// What every tile of a lawn is laid by, besides the ground.
#[derive(Clone, Copy)]
pub(super) struct Rule<'a> {
    pub(super) ground: &'a Ground,
    pub(super) seed: u32,
    /// how tall the blades are, and how far apart the tufts
    pub(super) height: f64,
    pub(super) gap: f64,
    /// how far they lean with the wind, 0 to 1, and which way it blows
    pub(super) lean: f64,
    pub(super) downwind: DVec3,
    /// how thickly reeds stand round the water, 0 to 1
    pub(super) reeds: f64,
    /// the longest a brick may be
    pub(super) longest: i32,
    /// for each cell with [`REED`], the heights a reed fills over it: from each first to before each second
    pub(super) stems: &'a HashMap<[i32; 2], Vec<(i32, i32)>>,
    /// how much of the level grass has tufts of blades, 0 to 1 ([`Grass::coverage`])
    pub(super) coverage: f64,
    /// the strokes of the Foliage Brush's Grass, in the order made (see
    /// [`crate::tree::Sculpt::tufts`]): each sets the coverage within its range
    pub(super) painted: &'a [crate::tree::Sculpt],
}

/// One tuft of blades, or the reed that stands in its place.
#[derive(Clone)]
pub(super) struct Tuft {
    /// where it stands, from the lawn's foot
    pub(super) at: DVec2,
    /// the cell that is in
    pub(super) cell: [i32; 2],
    /// the tuft's own numbers on the lattice of tufts
    pub(super) a: i32,
    pub(super) b: i32,
}

impl Rule<'_> {
    /// How far a blade may reach sideways: it leans under 40 degrees from upright.
    pub(super) fn reach(&self) -> i32 {
        ((self.height.ceil() as i32 + 1).min(TALLEST) as f64 * 0.8).ceil() as i32 + 2
    }

    /// Every number a tile is laid by besides its ground and its reeds,
    /// as bits: two rules with the same lay the same tile from the same
    /// ground.
    pub(super) fn bits(&self) -> [u64; 8] {
        // (the coverage in the high half of the longest brick's word, which is never more than a few hundred)
        [self.seed as u64, self.height.to_bits(), self.gap.to_bits(), self.lean.to_bits(), self.downwind.x.to_bits(), self.downwind.y.to_bits(), self.reeds.to_bits(), self.longest as u64 | ((self.coverage * 100.0).round() as u64) << 32]
    }

    /// Whether a tuft of blades stands at `tuft`: as many as the coverage
    /// says, each the usual tuft, so that a player close by sees blades as
    /// on a lawn of them, and where none stands the plates' studs show.
    pub(super) fn tufted(&self, tuft: &Tuft) -> bool {
        hash(tuft.a, tuft.b, 97, self.seed) < self.coverage_at(tuft.cell)
    }

    /// How much of the grass has tufts at cell `cell`: the Grass coverage,
    /// and over it each stroke of the Foliage Brush's Grass that reaches
    /// the cell, in turn, its own coverage out to four fifths of its range
    /// and easing back to what was there over the last fifth, so that a
    /// patch painted lush or bare has a soft edge (the user, 2026-11-22:
    /// "so there can be lush and bare patches").
    pub(super) fn coverage_at(&self, cell: [i32; 2]) -> f64 {
        let p = DVec2::new(cell[0] as f64 + 0.5, cell[1] as f64 + 0.5);
        self.painted.iter().fold(self.coverage, |was, stroke| {
            let range = stroke.range.max(1.0);
            let d = stroke.at.truncate().distance(p);
            if d >= range {
                return was;
            }
            let share = ((range - d) / (0.2 * range)).min(1.0);
            was + ((stroke.amount / 100.0).clamp(0.0, 1.0) - was) * share
        })
    }

    /// The tufts whose feet are in the cells from `lo` to before `hi`, in
    /// the order they are always taken in: by rows of the lattice.
    ///
    /// The tufts are on a grid shaken so that no rows show. Each is
    /// placed by numbers of its own, worked out from where it is on that
    /// grid, and not drawn in turn from one run of numbers as they were:
    /// a run gives a tuft a different place whenever one before it
    /// changes, and a tile could not be laid without laying every tile
    /// before it.
    pub(super) fn tufts(&self, lo: [i32; 2], hi: [i32; 2]) -> Vec<Tuft> {
        let g = self.ground;
        // (a tuft is shaken by under half a gap each way)
        let span = |k: usize| (((lo[k] as f64 - g.stand[k]) / self.gap - 0.5).floor() as i32, ((hi[k] as f64 - g.stand[k]) / self.gap + 0.5).ceil() as i32);
        let ((a0, a1), (b0, b1)) = (span(0), span(1));
        let mut all = Vec::new();
        for b in b0..=b1 {
            for a in a0..=a1 {
                let at = DVec2::new((a as f64 + 0.9 * (hash(a, b, 10, self.seed) - 0.5)) * self.gap, (b as f64 + 0.9 * (hash(a, b, 11, self.seed) - 0.5)) * self.gap);
                let cell = [(g.stand.x + at.x).floor() as i32, (g.stand.y + at.y).floor() as i32];
                if cell[0] >= lo[0] && cell[0] < hi[0] && cell[1] >= lo[1] && cell[1] < hi[1] {
                    all.push(Tuft { at, cell, a, b });
                }
            }
        }
        all
    }

    /// Whether a reed stands where a tuft would, by the water: in the
    /// shallows and on the bank, by a throw of its own for each place.
    pub(super) fn reed_at(&self, tuft: &Tuft) -> bool {
        let g = self.ground;
        // (none on rock, where a fall is)
        let Some(c) = g.index(tuft.cell[0], tuft.cell[1]).filter(|c| g.flags[*c] & (COVERED | ROCKY) == COVERED && g.bare[*c] < 255 && !g.on_piece(*c)) else { return false };
        let Some(level) = g.beside(c) else { return false };
        // (a third as many along a stream as round a pond)
        let thick = self.reeds * if g.flags[c] & STREAM != 0 { 0.05 } else { 0.14 };
        // (the throw first, and the water and the bank looked for last: they are 81 and 49 cells, and asked only of a tuft the others let through)
        // (in the water only in its margin by dry ground: a shallow wide river's whole bed is within 2.6 of its level)
        hash(tuft.a, tuft.b, 5, self.seed) < thick && (g.high[c] - (level - g.stand.z as i32) as f64).abs() < 2.6 && g.by_water(tuft.cell[0], tuft.cell[1]) && (g.flags[c] & WET == 0 || g.by_bank(tuft.cell[0], tuft.cell[1]))
    }

    /// The blades of the stand of reeds at a tuft, each as its bricks, to
    /// be laid whole or not at all.
    ///
    /// A stand is three to six blades from the tuft's cell and those round
    /// it, each leaning out away from the stand's middle. A blade is a
    /// strip one cell wide that steps one cell outwards at the top of each
    /// run of cells, every run a little over half as tall as the one under
    /// it, so it rises straight and then curves over: 12, 7, 4, 2 and 1
    /// cells, for one 26 tall. Each run is two upright micro wedges side by
    /// side, the lower one full at its foot and the upper one full at its
    /// head, so the strip between them slants smoothly from one cell to
    /// the next. The first run is the darker green ([`REED_FOOT`], the rest
    /// [`REED_LEAF`]), and one blade in three
    /// ends in a brown head of runs of 2, 2 and 1.
    ///
    /// This is the user's own "Smaller Pond Reeds" prefab (2026-11-18):
    /// 154 micro wedges in a stand 23 by 24 cells and 32 tall, its blades
    /// a cell wide in runs of 10 to 12 cells at the foot, 5 to 7, 3 to 4,
    /// 2 and 1. Before it, a reed was a bulrush: a stem a cell wide with
    /// a head three cells across and eight tall and a leaf of whole cells,
    /// which the user found much too large beside the lawn's blades.
    pub(super) fn reed(&self, tuft: &Tuft) -> Vec<Vec<(CellBrick, u8)>> {
        let g = self.ground;
        let number = |n: i32| hash(tuft.a, tuft.b, n, self.seed);
        let blades = 3 + (number(6) * 4.0) as i32;
        let mut stand = Vec::new();
        for k in 0..blades {
            // (each blade's numbers from a run of its own)
            let draw = |n: i32| hash(tuft.a + 7919 * (k + 1), tuft.b, n, self.seed);
            let off = [(draw(1) * 3.0) as i32 - 1, (draw(2) * 3.0) as i32 - 1];
            let foot = [tuft.cell[0] + off[0], tuft.cell[1] + off[1]];
            let Some(c) = g.index(foot[0], foot[1]).filter(|c| g.flags[*c] & (COVERED | ROCKY) == COVERED && !g.on_piece(*c)) else { continue };
            // out from the middle of the stand, or any way for a blade in the middle of it
            let out = if off == [0, 0] { step_of(DVec2::from_angle(TAU * draw(3))) } else { step_of(DVec2::new(off[0] as f64 + 0.3 * (draw(3) - 0.5), off[1] as f64 + 0.3 * (draw(4) - 0.5))) };
            let tall = ((12.0 + 14.0 * draw(5) + self.height).round() as i32).max(8);
            let headed = draw(7) < 0.35;
            // the runs, from the foot: each a little over half the one before, the first so that they come to `tall`
            let green = if headed { tall - 5 } else { tall };
            let mut runs = Vec::new();
            let mut run = ((green as f64 / 2.3).round() as i32).max(2);
            let mut left = green;
            while left > 0 {
                let this = run.min(left).max(1);
                runs.push((this, if runs.is_empty() { REED_FOOT } else { REED_LEAF }));
                left -= this;
                run = ((run as f64 * 0.58).round() as i32).max(1);
            }
            if headed {
                runs.extend([(2, BED), (2, BED), (1, BED)]);
            }
            let (mut at, mut z) = (foot, g.top[c]);
            let mut bricks = Vec::new();
            for (long, shade) in runs {
                let next = [at[0] + out[0], at[1] + out[1]];
                bricks.push((CellBrick { special: Special::NONE, mask: tip(out), min: [at[0], at[1], z], ext: [1, 1, long] }, shade));
                bricks.push((CellBrick { special: Special::NONE, mask: heel(out), min: [next[0], next[1], z], ext: [1, 1, long] }, shade));
                (at, z) = (next, z + long);
            }
            stand.push(bricks);
        }
        stand
    }

    /// The tufts in the cells from `lo` to before `hi` that a reed may
    /// stand at ([`Rule::reed_at`]), in the tufts' order.
    ///
    /// Whether a tuft is one goes by the ground of its own cell and of the
    /// cells within [`BY_WATER`] of it, and by nothing else, so when a
    /// touch has changed some cells the tufts to ask again are those of the
    /// changed cells and of the cells that near them, and the rest are what
    /// they were (see `Model::laid`).
    pub(super) fn candidates(&self, lo: [i32; 2], hi: [i32; 2]) -> Vec<Tuft> {
        if self.reeds <= 0.0 || !self.ground.watered || lo[0] >= hi[0] || lo[1] >= hi[1] {
            return Vec::new();
        }
        self.tufts(lo, hi).into_iter().filter(|tuft| self.reed_at(tuft)).collect()
    }

    /// Every reed of the lawn, from the tufts one may stand at, and for
    /// each cell one stands in or over, the heights it fills there.
    ///
    /// All of them at once and before any tile, where everything else is
    /// laid tile by tile: a reed is a dozen cells across with its leaf
    /// and belongs to no one tile, and they are few. They are taken in
    /// the tufts' order, and one that would stand in another already
    /// there, or in the bank beside it, is left out: reeds stand a little
    /// apart, as plants do.
    pub(super) fn reeds_of(&self, candidates: &[Tuft]) -> (Vec<(CellBrick, u8)>, HashMap<[i32; 2], Vec<(i32, i32)>>) {
        let g = self.ground;
        let (mut bricks, mut stems): (Vec<(CellBrick, u8)>, HashMap<[i32; 2], Vec<(i32, i32)>>) = (Vec::new(), HashMap::new());
        // whether a brick stands clear of the ground and of every reed so far
        // (and not over a plated ground's ramp or wedge, whose top is its slope's at the cell's middle and not over all of the cell)
        let clear = |b: &CellBrick, stems: &HashMap<[i32; 2], Vec<(i32, i32)>>| b.ext[2] > 0 && g.index(b.min[0], b.min[1]).is_none_or(|c| b.min[2] >= g.top[c] && !g.on_piece(c)) && stems.get(&[b.min[0], b.min[1]]).is_none_or(|taken| taken.iter().all(|(from, to)| b.min[2] >= *to || b.min[2] + b.ext[2] <= *from));
        for tuft in candidates {
            // (a blade that would stand in another, or in the bank, is left out, and the rest of its stand stands)
            for blade in self.reed(tuft) {
                if !blade.iter().all(|(b, _)| clear(b, &stems)) {
                    continue;
                }
                for (b, shade) in blade {
                    stems.entry([b.min[0], b.min[1]]).or_default().push((b.min[2], b.min[2] + b.ext[2]));
                    bricks.push((b, shade));
                }
            }
        }
        (bricks, stems)
    }

    /// The heights from `from` to before `to` over cell `at` that no reed fills.
    pub(super) fn free_of_reeds(&self, at: [i32; 2], from: i32, to: i32) -> Vec<(i32, i32)> {
        let mut left = vec![(from, to)];
        for &(low, high) in self.stems.get(&at).into_iter().flatten() {
            left = left.into_iter().flat_map(|(a, b)| [(a, b.min(low)), (a.max(high), b)]).filter(|(a, b)| a < b).collect();
        }
        left
    }

    /// The bricks of the tile whose first cell is `lo`: soil and stones,
    /// joined into the largest boxes, and the blades standing on them. And
    /// where water stands in it: over which cell, from which height to
    /// which (see [`pooled`] for why the water is not bricks yet).
    ///
    /// From the ground of its own cells and of those a little way round
    /// (a cell for the soil, three for stones, a blade's reach for
    /// blades) and from nothing else, so a tile is the same bricks
    /// whatever the tiles beside it are, and whichever thread lays it.
    pub(super) fn tile(&self, lo: [i32; 2]) -> (Vec<(CellBrick, u8)>, Vec<Standing>) {
        let g = self.ground;
        let hi = [lo[0] + TILE, lo[1] + TILE];
        let side = TILE as usize;
        let slot = |x: i32, y: i32| (y - lo[1]) as usize * side + (x - lo[0]) as usize;
        // how high the stones stand over each cell: each is a low dome over the cells round its middle
        let mut stones = vec![i32::MIN; side * side];
        for y in lo[1] - 3..hi[1] + 3 {
            for x in lo[0] - 3..hi[0] + 3 {
                let Some(c) = g.index(x, y).filter(|c| g.stone[*c] > 0.0) else { continue };
                // (In a stream it is a pebble, one cell: a stream's water is a cell deep
                // and a few wide, and a stone the size of a pond's dammed it.)
                let (r, far) = if g.flags[c] & STREAM != 0 { (1.4, 0) } else { (g.stone[c] as f64, 3) };
                for (dx, dy) in (-far..=far).flat_map(|dy| (-far..=far).map(move |dx| (dx, dy))) {
                    let (x, y) = (x + dx, y + dy);
                    // (a little longer one way than the other, and lower than it is wide)
                    let q = (dx as f64 / r).powi(2) + (dy as f64 / (0.85 * r)).powi(2);
                    if q < 1.0 && x >= lo[0] && x < hi[0] && y >= lo[1] && y < hi[1] {
                        let top = g.top[c] + (1.1 * r * (1.0 - q).sqrt() - 0.6).round() as i32;
                        stones[slot(x, y)] = stones[slot(x, y)].max(top);
                    }
                }
            }
        }
        // the soil under each cell, a stone on it, and water over that
        let mut solid: Vec<(CellBrick, u8)> = Vec::new();
        let mut water: Vec<Standing> = Vec::new();
        // where blades may be over each cell: from here up
        let mut floor = vec![i32::MAX; side * side];
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let Some(c) = g.index(x, y).filter(|c| g.flags[*c] & COVERED != 0) else { continue };
                let top = g.top[c];
                // A cell of a plate block: its column is laid with its block
                // (see `plates` below), and only a floating island's rock
                // under it here, a tuft on it, and the water over it in a
                // block of water.
                let plate = g.plated.kind.get(c).copied().filter(|kind| *kind != plated::MARGIN);
                if let Some(kind) = plate {
                    let block = [x.div_euclid(crate::studded::STUD) * crate::studded::STUD, y.div_euclid(crate::studded::STUD) * crate::studded::STUD];
                    if !g.hang.is_empty() {
                        self.underside([x, y], c, self.block_under(block), &mut solid);
                    }
                    if kind & plated::KIND != plated::WATER {
                        // (tufts only on level plates of grass: on a ramp's slope a blade would stand in it or over it)
                        let grass = kind & !plated::SHORE == plated::GRASS;
                        floor[slot(x, y)] = if grass { top } else { i32::MAX };
                        continue;
                    }
                }
                let wet = g.flags[c] & WET != 0;
                if plate.is_none() {
                    // (on a slope, soil down to the ground beside it as well, so that the skin has no tear in it)
                    // (but not to a fall off a floating island beside it, which is in the air: the cells along the edge where a river goes over stood on columns of rock down to its spray, past the island's lowest rock)
                    let lowest = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter_map(|(dx, dy)| g.index(x + dx, y + dy)).filter(|n| g.hang.get(*n).is_none_or(|hang| *hang != i32::MAX)).map(|n| g.top[n]).fold(top, i32::min);
                    // At the outline, soil down to the edge's foot, the
                    // lawn's lowest brick: a wall where the edge keeps its
                    // height, and where it slopes the foot of the bank, which
                    // is there already. And nothing anywhere under the foot,
                    // which a column reaching down to a lower neighbour, or a
                    // rock bed's, may otherwise go a cell or so past.
                    let outline = g.foot != i32::MIN && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| g.index(x + dx, y + dy).is_none_or(|n| g.flags[n] & COVERED == 0));
                    let under = if outline { g.foot.min(top - 1) } else { (top - SKIN).min(lowest - 1).max(g.foot) };
                    // (none under a fall off a floating island, which is in the air: its spray stood on a slab of rock two cells deep, hanging there)
                    let in_air = g.hang.get(c).is_some_and(|hang| *hang == i32::MAX);
                    match g.at(x, y).map_or(0, |place| place.cliff) {
                        _ if in_air => {}
                        // (Grass laid cell by cell has no blades: its top plate's
                        // two cells are green, as a plate's are, in the green of
                        // the plates at its level, so the margin's grass meets
                        // the plates beside it.)
                        0 if g.skin_of(c) == TRUNK => {
                            let cap = (top - crate::studded::PLATE).max(under);
                            if cap > under {
                                solid.push((CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, under], ext: [1, 1, cap - under] }, TRUNK));
                            }
                            solid.push((CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, cap], ext: [1, 1, top - cap] }, plated::green(top, self.seed)));
                        }
                        0 => solid.push((CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, under], ext: [1, 1, top - under] }, g.skin_of(c))),
                        cliff => self.beds([x, y], under, top, cliff == 2, wet, &mut solid),
                    }
                    self.underside([x, y], c, under, &mut solid);
                }
                let reeded = g.flags[c] & REED != 0;
                // (a stone only in water, and never taller than three cells whatever it lies on)
                let stone = if wet { stones[slot(x, y)].clamp(top, top + 3) } else { top };
                let surface = if wet { g.over[c].max(stone) } else { stone };
                // (white on top where a fall lands, in place of the water's top cell, and not under water that is still coming down)
                let white = if wet && g.flags[c] & FOAMS != 0 && g.over[c] == g.level[c] && surface > stone { surface - 1 } else { surface };
                for (what, from, to) in [(STONE, top, stone), (WATER, stone, white), (FOAM, white, surface)] {
                    // (a reed standing here has its own cells, and nothing else is laid in them)
                    for (from, to) in if reeded { self.free_of_reeds([x, y], from, to) } else { vec![(from, to)] }.into_iter().filter(|(from, to)| from < to) {
                        if what == WATER {
                            water.push(([x, y], from, to));
                        } else {
                            solid.push((CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, from], ext: [1, 1, to - from] }, what));
                        }
                    }
                }
                // (and none over rock, though one may lean that way from the grass beside it)
                floor[slot(x, y)] = if g.at(x, y).is_some_and(|place| place.cliff == 2) { i32::MAX } else { surface };
            }
        }
        // (a plated ground's columns and ramps: the game's studded bricks
        // kept out of `joined`, which keys on corners and colour and would
        // join a studded plate to a plain cube of the same colour)
        let mut studded = Vec::new();
        if !g.plated.is_empty() {
            self.plates(lo, &mut solid, &mut studded);
        }
        let mut bricks = crate::pattern::joined(solid, self.longest.max(1));
        bricks.extend(studded);
        self.blades(lo, &floor, &mut bricks);
        (bricks, water)
    }

    /// A floating island's rock under cell `at` (`c` of the ground), whose
    /// soil or plates go down to `under`, added to `solid`: soil for its
    /// first band, then rock in level beds three cells thick.
    pub(super) fn underside(&self, [x, y]: [i32; 2], c: usize, under: i32, solid: &mut Vec<(CellBrick, u8)>) {
        let g = self.ground;
        if let Some(&hang) = g.hang.get(c).filter(|hang| **hang < under) {
            let here = [x - g.stand.x.floor() as i32, y - g.stand.y.floor() as i32];
            let soil = (under - 3).max(hang);
            let mut z = hang;
            while z < soil {
                let band = z.div_euclid(3);
                let end = ((band + 1) * 3).min(soil);
                // (the tone by the bed and by the square of 16 cells it is in, so that beds run on across the underside and change along it)
                let tone = hash(band, here[0].div_euclid(16) * 31 + here[1].div_euclid(16), 43, self.seed);
                let shade = if tone < 0.5 { ROCK } else if tone < 0.8 { ROCK_DARK } else { ROCK_LIGHT };
                solid.push((CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, z], ext: [1, 1, end - z] }, shade));
                z = end;
            }
            if soil < under {
                solid.push((CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, soil], ext: [1, 1, under - soil] }, CLIFF));
            }
        }
    }

    /// The soil or the rock under one cell of a cliff, from `under` to
    /// before `top`, added to `solid`.
    ///
    /// A cliff is in beds, as a cut bank or a rock face is: level layers,
    /// each of one tone, that rise and dip a little across the ground
    /// (by [`wander`]). Rock is in beds three cells thick, mostly of one
    /// grey with darker and paler ones among them, and its top cell is a
    /// ledge, a part of its own: weathered in summer, and what snow lies
    /// on in winter. Soil is in beds two thick, the soil's own tone and
    /// a darker one. Columns side by side are in the same bed at the
    /// same height, so the beds join into long slabs
    /// (`pattern::joined`), which is what makes a face read as rock and
    /// not as grey soil: a face of one tone, a column to a cell, was a
    /// grey hill.
    ///
    /// Rock's beds rise and dip as its ledges do (`LEDGES`, which is two
    /// beds), so a ledge's top is the top of a bed; and a column of rock
    /// goes down to the foot of the bed its foot is in, a cell or so
    /// further into the hill than its skin need go. Every piece of a
    /// column is then a whole bed, or the half bed under a ledge, and is
    /// the same piece in the columns beside it: left to end where the
    /// column happened to, a face was 2.5 cells of rock to a brick (2,225
    /// cells in 874 bricks), and so it is 3.4 (2,635 in 766).
    pub(super) fn beds(&self, at: [i32; 2], under: i32, top: i32, rock: bool, wet: bool, solid: &mut Vec<(CellBrick, u8)>) {
        let g = self.ground;
        let (thick, which) = if rock { (2, 40) } else { (2, 41) };
        let here = [at[0] - g.stand.x.floor() as i32, at[1] - g.stand.y.floor() as i32];
        let lift = if rock { (LEDGES as f64 * wander(here[0], here[1], 32, self.seed)) as i32 } else { (thick as f64 * 2.0 * wander(here[0], here[1], 31, self.seed)) as i32 };
        // (the ledge on a rock's top, unless water lies on it)
        let ledge = if rock && !wet && top > under { top - 1 } else { top };
        let mut z = if rock { ((under + lift).div_euclid(thick) * thick - lift).max(g.foot.min(under)) } else { under };
        while z < ledge {
            let bed = (z + lift).div_euclid(thick);
            let end = ((bed + 1) * thick - lift).min(ledge);
            let tone = hash(bed, 0, which, self.seed);
            let shade = match (rock, tone) {
                (true, t) if t < 0.5 => ROCK,
                (true, t) if t < 0.8 => ROCK_DARK,
                (true, _) => ROCK_LIGHT,
                (false, t) if t < 0.45 => CLIFF,
                (false, _) => TRUNK,
            };
            solid.push((CellBrick { special: Special::NONE, mask: CUBE, min: [at[0], at[1], z], ext: [1, 1, end - z] }, shade));
            z = end;
        }
        if ledge < top {
            solid.push((CellBrick { special: Special::NONE, mask: CUBE, min: [at[0], at[1], ledge], ext: [1, 1, top - ledge] }, LEDGE));
        }
    }

    /// The blades standing in the tile whose first cell is `lo`, added to
    /// `bricks`; `floor` is the height blades may be from over each cell
    /// of it, and `i32::MAX` where there is no lawn.
    ///
    /// The blades are in tufts, three to five to a tuft, each on a cell of
    /// its own beside the tuft's middle, each of its own height and lean
    /// and of one of three greens; all lean a little one way, as grass
    /// does. A blade is a column one cell wide, the thinnest that is
    /// built, with a sloped brick for its tip. Where it leans far enough
    /// to pass over the next cell it goes on there, a step sideways, its
    /// two lengths sharing one cell's height so that they meet face to
    /// face.
    ///
    /// When blades were fitted they were round ribs two lengths long and
    /// nearly two cells through, and what the fitter made of each was a
    /// column with sloped bricks about it. The column and its tip are
    /// that written down. A blade is now half as thick, so a tuft has one
    /// more of them, each on its own cell, to cover the ground as before.
    ///
    /// Two blades may want one cell. The first to ask has it, and the
    /// tufts are always asked in the same order, so a cell has the same
    /// blade whichever tile is laying it. A blade stops under another's
    /// tip and never stands on one.
    pub(super) fn blades(&self, lo: [i32; 2], floor: &[i32], bricks: &mut Vec<(CellBrick, u8)>) {
        let g = self.ground;
        let side = TILE as usize;
        let hi = [lo[0] + TILE, lo[1] + TILE];
        let (lowest, highest) = floor.iter().filter(|f| **f != i32::MAX).fold((i32::MAX, i32::MIN), |(low, high), f| (low.min(*f), high.max(*f)));
        if lowest > highest {
            return;
        }
        let tallest = (self.height.ceil() as i32 + 1).min(TALLEST);
        let deep = (highest - lowest + tallest + 1) as usize;
        // what has each cell over the tile, from `lowest` up: 0 for nothing, a green, or `TIP` for the sloped brick of a tip (and all above one)
        const TIP: u8 = 255;
        let mut held = vec![0u8; side * side * deep];
        let mut tips: Vec<(CellBrick, u8)> = Vec::new();
        let reach = self.reach();
        for tuft in self.tufts([lo[0] - reach, lo[1] - reach], [hi[0] + reach, hi[1] + reach]) {
            let Some(c) = g.index(tuft.cell[0], tuft.cell[1]).filter(|c| g.flags[*c] & COVERED != 0) else { continue };
            let number = |n: i32| hash(tuft.a, tuft.b, n, self.seed);
            let here = g.high[c];
            // (no grass on rock, nor where water falls; and less of it the nearer the ground is to a cliff: a tuft has one number, and stands only on ground less bare than that)
            let hardy = number(13) * 255.0;
            if g.flags[c] & ROCKY != 0 || (g.bare[c] > 0 && hardy < g.bare[c] as f64) || !self.tufted(&tuft) {
                continue;
            }
            if let Some(level) = g.beside(c) {
                if self.reed_at(&tuft) {
                    continue;
                }
                // the grass thins out towards the water and stops at its edge
                // (by water: with it a cell below the lawn, the whole lawn is that near its level; asked last, see `Ground::by_water`)
                let level = (level - g.stand.z as i32) as f64;
                if (here <= level + 0.3 || number(6) > (here - level - 0.3) / 1.7) && g.by_water(tuft.cell[0], tuft.cell[1]) {
                    continue;
                }
            }
            for blade in 0..3 + (number(12) * 2.4) as i32 {
                let number = |n: i32| number(16 + blade * 8 + n);
                // (the first on the tuft's own cell, the rest on the cells round it)
                let from = if blade == 0 { tuft.at } else { tuft.at + DVec2::new(number(6) - 0.5, number(7) - 0.5) * 2.6 };
                let cell = [(g.stand.x + from.x).floor() as i32, (g.stand.y + from.y).floor() as i32];
                // (it stands on the ground of its own cell, which is lawn and not under water, nor rock)
                let Some(base) = g.index(cell[0], cell[1]).filter(|n| g.flags[*n] & (COVERED | WET | ROCKY) == COVERED && (g.bare[*n] == 0 || hardy >= g.bare[*n] as f64)).map(|n| g.top[n]) else { continue };
                let (first, second, long, tone) = (any_way(number(0), number(1)), any_way(number(2), number(3)), 0.5 + 0.5 * number(4), number(5));
                let up = (DVec3::Z + self.downwind * 0.45 * self.lean + first * 0.3).normalize();
                let over = (up + self.downwind * 0.5 * self.lean + second * 0.25).normalize();
                // its two lengths: how far up each goes, from a foot a little way into the soil
                let (bent, end) = (up.z * self.height * long * 0.55 - (SOIL_OVER - 1.0), over.z.max(0.2) * self.height * long * 0.45);
                let cells = ((bent + end).round() as i32).clamp(1, tallest);
                let shade = if tone < 0.5 { LEAF } else if tone < 0.78 { LEAF_DARK } else { LEAF_LIGHT };
                // the cell its middle is in at each height, going up
                let column = |k: i32| {
                    let z = k as f64 + 0.5;
                    let out = if z <= bent { up.truncate() * ((z + SOIL_OVER - 1.0) / up.z) } else { up.truncate() * ((bent + SOIL_OVER - 1.0) / up.z) + over.truncate() * ((z - bent) / over.z.max(0.2)) };
                    [(g.stand.x + from.x + out.x).floor() as i32, (g.stand.y + from.y + out.y).floor() as i32]
                };
                let towards = step_of((up.truncate() + over.truncate()) * 0.5 + self.downwind.truncate() * 1e-3);
                // its lengths, each over one cell: from which height to which
                let mut k = 0;
                while k < cells {
                    let over_cell = column(k);
                    let mut to = k + 1;
                    while to < cells && column(to) == over_cell {
                        to += 1;
                    }
                    // (a length after the first begins beside the top cell of the one before, to meet it face to face)
                    let from_k = if k == 0 { 0 } else { k - 1 };
                    let last = to == cells;
                    // the tip: the top two fifths of the blade, or what of its last length there is
                    let tip_cells = if last { ((cells as f64 * 0.4).round() as i32).clamp(1, to - from_k) } else { 0 };
                    if over_cell[0] >= lo[0] && over_cell[0] < hi[0] && over_cell[1] >= lo[1] && over_cell[1] < hi[1] {
                        let at = (over_cell[1] - lo[1]) as usize * side + (over_cell[0] - lo[0]) as usize;
                        let reeds = g.index(over_cell[0], over_cell[1]).filter(|n| g.flags[*n] & REED != 0).and_then(|_| self.stems.get(&over_cell));
                        // whether the cell `z` up is free to take, and its place in `held`
                        let free = |z: i32, held: &[u8]| {
                            let within = floor[at] != i32::MAX && z >= floor[at] && z - lowest < deep as i32;
                            (within && held[at * deep + (z - lowest) as usize] == 0 && reeds.is_none_or(|taken| taken.iter().all(|(a, b)| z < *a || z >= *b))).then(|| at * deep + (z - lowest) as usize)
                        };
                        let (low, top) = (base + from_k, base + to);
                        for z in low..top - tip_cells {
                            if let Some(n) = free(z, &held) {
                                held[n] = shade;
                            }
                        }
                        if tip_cells > 0 {
                            if (top - tip_cells..top).all(|z| free(z, &held).is_some()) {
                                // (nothing may be put over a tip: every cell from it up is taken)
                                for z in top - tip_cells..lowest + deep as i32 {
                                    held[at * deep + (z - lowest) as usize] = TIP;
                                }
                                tips.push((CellBrick { special: Special::NONE, mask: tip(towards), min: [over_cell[0], over_cell[1], top - tip_cells], ext: [1, 1, tip_cells] }, shade));
                            } else {
                                for z in top - tip_cells..top {
                                    if let Some(n) = free(z, &held) {
                                        held[n] = shade;
                                    }
                                }
                            }
                        }
                    }
                    k = to;
                }
            }
        }
        // the columns, each run of one green a brick
        for at in 0..side * side {
            let (x, y) = (lo[0] + (at % side) as i32, lo[1] + (at / side) as i32);
            let column = &held[at * deep..(at + 1) * deep];
            let mut k = 0;
            while k < deep {
                let shade = column[k];
                let mut to = k + 1;
                if shade != 0 && shade != TIP {
                    while to < deep && column[to] == shade && (to - k) < self.longest.max(1) as usize {
                        to += 1;
                    }
                    bricks.push((CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, lowest + k as i32], ext: [1, 1, (to - k) as i32] }, shade));
                }
                k = to;
            }
        }
        bricks.extend(tips);
        // Where the bare ground steps up a cell to one side, a sloped
        // brick in the step: sand going down to the water is a bank and
        // not a stair. Only where it is exact and costs nothing to find:
        // the cell on the lower ground is empty (no blade, stone, water or
        // reed), one of the four cells beside it is higher and the one
        // opposite is not. A corner where two slopes meet is left a step:
        // the piece for it is another shape for each way it can face.
        let mut slopes: Vec<(CellBrick, u8)> = Vec::new();
        for at in 0..side * side {
            let (x, y) = (lo[0] + (at % side) as i32, lo[1] + (at / side) as i32);
            let Some(c) = g.index(x, y).filter(|c| g.flags[*c] & (COVERED | WET) == COVERED && floor[at] == g.top[*c]) else { continue };
            let top = g.top[c];
            if held[at * deep + (top - lowest) as usize] != 0 || self.stems.get(&[x, y]).is_some_and(|taken| taken.iter().any(|(a, b)| top >= *a && top < *b)) {
                continue;
            }
            let higher = |way: [i32; 2]| g.index(x + way[0], y + way[1]).is_some_and(|n| g.flags[n] & COVERED != 0 && g.top[n] > top);
            let ways: Vec<[i32; 2]> = [[1, 0], [-1, 0], [0, 1], [0, -1]].into_iter().filter(|way| higher(*way)).collect();
            // (and not on a cliff: a rock's ledges are square, and a bank of sand on a face is no rock)
            // (Only on sand and a pond's bed laid cell by cell, a bank down
            // to the water: the grass beside it is level plates and their
            // caps, and a sloped brick of soil in a step of them would be a
            // brown notch in the green.)
            let banked = g.skin_of(c) != TRUNK && g.plated.kind.get(c).is_none_or(|kind| *kind == plated::MARGIN);
            if let ([way], Some(0), true) = (&ways[..], g.at(x, y).map(|place| place.cliff), banked) {
                slopes.push((CellBrick { special: Special::NONE, mask: tip(*way), min: [x, y, top], ext: [1; 3] }, g.skin_of(c)));
            }
        }
        bricks.extend(crate::pattern::joined(slopes, self.longest.max(1)));
    }
}
