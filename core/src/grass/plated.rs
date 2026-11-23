//! A landscape's ground of studded plates, which every landscape is:
//! the user, 2026-11-20, "plate-based styles, using plates for the terrain
//! rather than microbricks (plants remain microbricks). Ramps can be
//! microbricks but they must be matched to the plate size (5x5)", and of
//! the game's ramps, "These could replace the microbrick ramps in the
//! plate-based terrain".
//!
//! # Blocks
//!
//! The ground is cut into blocks of a stud, [`STUD`] cells a side, on the
//! stud grid of the form's own cells (cell multiples of 5 from its origin;
//! the editor keeps a plated landscape's place on the world's stud grid,
//! so that its plates line up with any studded brick a player lays). Each
//! block is one column of the game's studded brick, its top a whole number
//! of plates ([`PLATE`] cells) up, and is one of these (the user,
//! 2026-11-20, of the shore, the banks and the beds, which were
//! microbricks: studded plates on the stud grid, with each water surface
//! on a whole plate):
//!
//! - **Water**, where more than half its cells hold water: its water
//!   stands at the level most of it stood at, taken down to a whole plate,
//!   and its column, the bed, is a plate under that at least, at the mean
//!   of its cells' heights taken down to the plate under it. Mud or sand on
//!   top, as most of the bed under its water was; water in every cell from
//!   the bed to the surface. Where a stream runs aslant and two blocks of
//!   its water meet only at a corner, the block beside both with more water
//!   in it is water as well, so the water runs on from block to block.
//! - **Dry ground**: grass, bare soil, rock or sand, by most of its cells
//!   (sand where more than half are sand, a bed or water's edge; rock where
//!   a fifth are rock; bare soil where a third are bare), at the mean of
//!   its cells' heights taken down to the plate under it, and no lower than
//!   any water beside it, so that the water is held in. The cells of water
//!   it had are dry, and of its block's ground. A block of dry ground with
//!   sand, a bank or water in it is the *shore*, which the fringe's blades
//!   grow on.
//! - **Margin**, laid cell by cell as Blades lays it, where plates cannot
//!   stand for the ground: a block the landscape's outline cuts, whose
//!   cells outside it have no ground, and a block with falling water in it
//!   (round a stream's fall, the spill's fall at the edge, and a stream's
//!   step of two cells or more), whose water reaches up to the cell it
//!   falls from and is no level surface. A block of water beside margin
//!   lower than its water, or beside no ground, is margin as well, as its
//!   water was held in before.
//!
//! A ground's tables are set to the blocks' (each cell's top to its
//! block's surface, its water, its flags and its skin to its block's), and
//! what they were is kept to be put back before the next build. Plants,
//! reeds, stones and the margin's microbricks stand on the ground's `top`:
//! a plant on a plate stands on the plate, and a reed or a stone in a
//! block of water on its bed.
//!
//! So that a stream's bed is whole plates, a plated style builds its
//! streams [`super::PLATE_RIVER`] wide at the least.
//!
//! Down in plates and not rounded to the nearest: a ramp laid over a
//! terrace runs from the level above to its lip a cell over the terrace's
//! own, and the ground it stands for runs from the level above to the
//! terrace's, so with levels taken down the ramp is half a cell over the
//! ground on average and with levels rounded it is a cell and a half.
//!
//! # Ramps
//!
//! Where a plate block steps down a plate or two to a neighbour, a
//! `PB_DefaultRamp` runs from it down over the terrace below: its flat
//! stud is the upper block, its slope covers the blocks after it, and it
//! lands on the last. How long it is goes by how far the ground takes to
//! change level: it covers the whole terrace it runs down onto, from the
//! step to the terrace's far edge, where the next step is. A terrace one
//! block wide is too short for a ramp's slope (a ramp is two studs at the
//! least), so the ramp takes the next terrace as well and falls two
//! levels. So a gentle slope, whose terraces are wide, has long gentle
//! ramps, and a steep one short steep ones, as the user asked ("a longer
//! ramp is a gentler slope"). At most [`MOST_LONG`] studs: a terrace wider
//! than that is level ground with a ramp at its top edge.
//!
//! The game's ramp ends in a lip a cell tall (half a plate) at its foot,
//! so a ramp landing on the plate below leaves a half-plate step. Each
//! ramp's foot has an *apron*: a microbrick wedge a stud long and a cell
//! tall on the block it lands on, which carries the slope down that last
//! cell to the plate. For a ramp a plate tall and two studs long the apron
//! is exactly the slope continued (a cell down over a stud, as the ramp's
//! slope is); for a steeper ramp it is a gentler toe, as the foot of a
//! slope is. Sinking the ramp a plate instead leaves a dip a cell deep in
//! front of it, which is worse; a ramp a cell shorter is no size the game
//! makes.
//!
//! Where two terraces meet in an inside corner, the ramps down from both
//! sides would cross. The game's `PB_DefaultRampInnerCorner` is that
//! corner: its two flats are the two upper edges and its valley the blocks
//! between. Where they meet in an outside corner (a hill's corner) there
//! is no ramp brick: the two ramps' sides would stand open with a square
//! notch of the lower terrace between. That notch is filled by the
//! microbrick outer-corner wedge, sized to the two ramps' slopes in whole
//! studs and on a lip a cell tall, whose two faces carry on both ramps'
//! slopes exactly (its surface falls as the further of the two ways does,
//! and each ramp's falls along one). A stepped plate there would leave both
//! ramps' triangular sides standing open, and two ramps cannot meet in a
//! mitre, their ends being square. Where both ramps would want the hill's
//! corner block as their flat, the second's slope is laid as a microbrick
//! wedge of the same profile.
//!
//! # Rock
//!
//! Rock blocks are columns of grey plates in beds of two plates, mostly of
//! one grey with darker and paler beds, under a ledge plate, as the
//! microbrick cliffs are (`Rule::beds`); a block of grass beside rock is
//! grey under its top plate, a lip of turf over the face. Where a block
//! stands two plates or more over a neighbour and either of them is rock,
//! the face is, by a throw for each:
//! a grey ramp two or three studs long down the face, several plates tall
//! and sometimes starting a plate under the top; a microbrick wedge of
//! rock a stud across and a few plates tall leaning on the foot of the
//! face; or the face left as it is. The ramps and wedges are larger than
//! a microbrick cliff's ledges, a stud or more across, so the cliff reads
//! as crags at the scale of the plates (the user, 2026-11-20: "you could
//! have rock cliffs composed of larger ramps so the cragginess is more
//! perceptible").
//!
//! # Laying
//!
//! The layout is worked out over the whole ground at every build, after
//! the ground itself (a few thousand blocks: under a millisecond), and
//! kept with it: for each cell its block's kind and the top of its column
//! of plates, and the ramps, wedges and aprons as bricks. A tile lays the
//! columns and pieces whose first cell is in it, so a block or a ramp
//! reaching into the next tile is laid whole by one. Columns of a tile are
//! joined into the largest boxes of whole studs and plates by a pass of
//! their own ([`boxed`]): `pattern::joined` keys on a brick's corners and
//! colour and not on its piece, and would join a studded plate to a plain
//! cube of the same colour.

use super::*;
use crate::shapes::{inside_shape, shape_info, UPRIGHT};
use crate::special::Piece;
use crate::studded::{LIP, PLATE, STUD};
use std::collections::BTreeMap;

/// A cell laid one by one, as Blades lays it: in a block with falling
/// water in it, or one the landscape's outline cuts (see the top of this
/// file).
pub(super) const MARGIN: u8 = 0;
/// A cell of a plate block of grass, of bare soil, of rock, or of sand.
pub(super) const GRASS: u8 = 1;
pub(super) const SOIL: u8 = 2;
pub(super) const ROCKS: u8 = 3;
pub(super) const SAND_BLOCK: u8 = 4;
/// A cell of a block of water: a column of plates for its bed, and the
/// water over it to a whole plate.
pub(super) const WATER: u8 = 5;
/// Which of those a cell's kind is; a mark beside it on a cell under a
/// ramp, a wedge or an apron, whose top is a slope's (see
/// `Ground::on_piece`); and one on a cell of a dry block by the water, a
/// block that has sand, a bank or water in it, which the fringe's blades
/// grow on.
pub(super) const KIND: u8 = 7;
pub(super) const PIECE: u8 = 8;
pub(super) const SHORE: u8 = 16;

/// Whether a block of kind `kind` is dry ground that ramps and a cliff's
/// crags may be laid on: grass, bare soil or rock, and not sand, water or
/// the margin.
fn dry(kind: u8) -> bool {
    matches!(kind, GRASS | SOIL | ROCKS)
}

/// What a cell of kind `kind` is as `Place::cliff` has it: 0 for ground
/// grass grows on (and sand, and a bed), 1 for bare soil, 2 for rock.
pub(super) fn cliff_of(kind: u8) -> u8 {
    match kind & KIND {
        SOIL => 1,
        ROCKS => 2,
        _ => 0,
    }
}

/// The most studs a ramp is long. Four is the longest the community's
/// own terrain tool lays the game's ramps (`heightmap2brz --rampify`,
/// <https://github.com/Meshiest/heightmap2brz>); a ramp four studs long
/// and a plate tall slopes at 4 degrees, and a longer one would cover
/// ground that is level to the eye with a speckled slope and no studs.
const MOST_LONG: i32 = 4;

/// The most a grass ramp falls, in cells: three plates. A ramp two studs
/// long and three plates tall slopes at 45 degrees, which Unreal's
/// characters walk up at most (see `USUAL_SLOPE`); steeper ground than
/// that is a cliff with **Cliffs** on, and a step of plates with it off.
const MOST_RISE: i32 = 3 * PLATE;

/// The most a rock face's ramp is tall, in cells: six plates, 70 degrees
/// over its two studs. A taller face has a ramp on a step of rock.
const MOST_CRAG: i32 = 6 * PLATE;

/// The ways a ramp runs down: +x, -x, +y, -y. A ramp running down way `w`
/// is raised on the side its own number names in [`raised`].
const WAYS: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

/// The plates' own tables beside the ground's:
/// for each cell what its block is ([`MARGIN`] to [`WATER`]) and the top of
/// its block's column of plates (under any ramp or wedge on it; the cell's
/// own `top` for a margin cell); the ground's tops as they were before
/// they were set to the plates' surface, which the next build starts from;
/// the cells whose water, flags or skin the blocks changed, as they were,
/// which are put back before the next build as the tops are (see
/// `Ground::after`); and the ramps, wedges and aprons, as bricks with their
/// parts, in the order of their first cells.
#[derive(Clone, Default)]
pub(super) struct Plated {
    pub kind: Vec<u8>,
    pub base: Vec<i32>,
    pub raw: Vec<i32>,
    pub undo: Vec<Spilled>,
    pub pieces: Vec<(CellBrick, u8)>,
}

impl Plated {
    pub fn is_empty(&self) -> bool {
        self.kind.is_empty()
    }

    /// The pieces whose first cell is from `lo` to before `hi`.
    pub fn within(&self, lo: [i32; 2], hi: [i32; 2]) -> impl Iterator<Item = &(CellBrick, u8)> {
        // (sorted by their first cell's row and then column: the rows wanted are one run of them)
        let from = self.pieces.partition_point(|(b, _)| b.min[1] < lo[1]);
        self.pieces[from..].iter().take_while(move |(b, _)| b.min[1] < hi[1]).filter(move |(b, _)| b.min[0] >= lo[0] && b.min[0] < hi[0])
    }
}

/// A ramp, laid or to be: its flat block, the way it runs down, how many
/// studs long, its top and its foot as cells' floors, and whether it is
/// the game's ramp with its flat stud or only its slope in microbricks
/// (where another ramp has the flat block).
#[derive(Clone, Copy, Debug)]
struct Ramp {
    at: [i32; 2],
    way: usize,
    long: i32,
    up: i32,
    base: i32,
    flat: bool,
}

/// The blocks of a ground: what each is, its level, and what has claimed
/// it so far (0 nothing, 1 a ramp's flat, 2 anything else).
struct Blocks {
    first: [i32; 2],
    n: [usize; 2],
    kind: Vec<u8>,
    level: Vec<i32>,
    claim: Vec<u8>,
}

impl Blocks {
    fn at(&self, b: [i32; 2]) -> Option<usize> {
        let (i, j) = (b[0] - self.first[0], b[1] - self.first[1]);
        (i >= 0 && j >= 0 && (i as usize) < self.n[0] && (j as usize) < self.n[1]).then(|| j as usize * self.n[0] + i as usize)
    }

    /// The level of block `b` if it is a plate block of grass.
    fn grass(&self, b: [i32; 2]) -> Option<i32> {
        self.at(b).filter(|k| self.kind[*k] == GRASS).map(|k| self.level[k])
    }

    /// The block cell `(x, y)` is in.
    fn of_cell(&self, x: i32, y: i32) -> Option<usize> {
        self.at([x.div_euclid(STUD), y.div_euclid(STUD)])
    }

    fn free(&self, b: [i32; 2]) -> bool {
        self.at(b).is_some_and(|k| self.claim[k] == 0)
    }

    /// Every block, by rows: a list of their own, so that they can be
    /// claimed while they are gone through.
    fn all(&self) -> Vec<[i32; 2]> {
        let (first, n) = (self.first, self.n);
        (0..n[1] as i32).flat_map(|j| (0..n[0] as i32).map(move |i| [first[0] + i, first[1] + j])).collect()
    }
}

/// The corner masks of the microbrick wedges the style lays, found once by
/// their shapes: for each side a wedge is raised on (the low x side, the
/// high x, the low y, the high y: [`WAYS`]' order, the side a slope running
/// down that way comes from), its wedge; for each corner (`x | y << 1`) the
/// hip raised at it, the outer corner; and for each corner the valley
/// raised along the two sides that meet there, the inner corner.
struct Masks {
    wedge: [u8; 4],
    hip: [u8; 4],
    valley: [u8; 4],
}

fn masks() -> &'static Masks {
    static MASKS: OnceLock<Masks> = OnceLock::new();
    MASKS.get_or_init(|| {
        // the mask whose shape is under `top` at every sample of the box, a hair clear of the surface
        let find = |top: &dyn Fn(f64, f64) -> f64| -> u8 {
            let at = |k: usize| (k as f64 + 0.5) / 8.0;
            crate::shapes::all_masks()
                .into_iter()
                .find(|m| {
                    let info = shape_info(*m).unwrap();
                    (0..512).all(|s| {
                        let (x, y, z) = (at(s % 8), at(s / 8 % 8), at(s / 64));
                        (z - top(x, y)).abs() < 0.02 || inside_shape(info, x, y, z) == (z < top(x, y))
                    })
                })
                .expect("a microbrick of the shape")
        };
        // how far a point is from a side, the side a slope comes down from
        let from = |side: usize, x: f64, y: f64| match side {
            0 => x,
            1 => 1.0 - x,
            2 => y,
            _ => 1.0 - y,
        };
        let sides = |corner: usize| [corner & 1, 2 + (corner >> 1)];
        Masks {
            wedge: [0, 1, 2, 3].map(|side| find(&|x, y| 1.0 - from(side, x, y))),
            hip: [0, 1, 2, 3].map(|corner| find(&|x, y| 1.0 - from(sides(corner)[0], x, y).max(from(sides(corner)[1], x, y)))),
            valley: [0, 1, 2, 3].map(|corner| find(&|x, y| 1.0 - from(sides(corner)[0], x, y).min(from(sides(corner)[1], x, y)))),
        }
    })
}

/// The side a slope running down `way` comes from, as [`Masks::wedge`]
/// numbers them: the way's own number.
fn raised(way: usize) -> usize {
    way
}

/// Whether a slope running down `way` is measured from its box's high
/// side, along x and along y: it starts at the high side if it runs down
/// towards the low.
fn downhill(way: usize) -> [bool; 2] {
    [way == 1, way == 3]
}

/// The way along x and along y that `s` (±1) is.
fn x_way(s: i32) -> usize {
    if s > 0 { 0 } else { 1 }
}
fn y_way(s: i32) -> usize {
    if s > 0 { 2 } else { 3 }
}

/// The upright turn of `piece` in a box of `ext` cells for which every
/// point of `inside` (each 0 to 1 across the box) is in it and none of
/// `outside` is.
fn turn_for(piece: Piece, ext: [i32; 3], inside: &[[f64; 3]], outside: &[[f64; 3]]) -> u8 {
    (16..20).find(|&o| inside.iter().all(|t| Special::new(piece, o).inside_sized(ext, *t)) && outside.iter().all(|t| !Special::new(piece, o).inside_sized(ext, *t))).unwrap_or(UPRIGHT)
}

/// The box from block `a` to block `b`, either way round, `low` to `high`
/// up: its first cell and its size.
fn span(a: [i32; 2], b: [i32; 2], low: i32, high: i32) -> ([i32; 3], [i32; 3]) {
    let lo = [a[0].min(b[0]) * STUD, a[1].min(b[1]) * STUD, low];
    (lo, [((a[0] - b[0]).abs() + 1) * STUD, ((a[1] - b[1]).abs() + 1) * STUD, high - low])
}

/// The green of a plate whose top is at `level`: one of the three, the
/// same for every plate at one level, so a terrace is one green and is
/// laid in few bricks, and the land reads as contours.
pub(super) fn green(level: i32, seed: u32) -> u8 {
    let tone = hash(level.div_euclid(PLATE), 0, 71, seed);
    if tone < 0.6 { LEAF } else if tone < 0.85 { LEAF_DARK } else { LEAF_LIGHT }
}

/// The grey of the bed of rock at height `z` (beds two plates thick).
fn grey(z: i32, seed: u32) -> u8 {
    let tone = hash(z.div_euclid(2 * PLATE), 0, 40, seed);
    if tone < 0.5 { ROCK } else if tone < 0.8 { ROCK_DARK } else { ROCK_LIGHT }
}

/// Lay out the plates of ground `g` (see the top of this file): its
/// tables are set from its own, and its tops to the plates' surface.
pub(super) fn lay_out(g: &mut Ground, seed: u32) {
    let raw = g.top.clone();
    let cells = raw.len();
    let (lo, n) = (g.lo, g.n);
    let first = [lo[0].div_euclid(STUD), lo[1].div_euclid(STUD)];
    let last = [(lo[0] + n[0] as i32 - 1).div_euclid(STUD), (lo[1] + n[1] as i32 - 1).div_euclid(STUD)];
    let nb = [(last[0] - first[0] + 1).max(0) as usize, (last[1] - first[1] + 1).max(0) as usize];
    // What each block is (see the top of this file). A cell a plate could
    // cover before there were plates of sand and water: covered, dry, soil
    // and not sand or a bed, with no stream or fall by it, and two cells or
    // more over any water beside it (by water: with it a cell below the
    // lawn, every cell is that near its level, see `Ground::by_water`). A
    // dry block with any other cell is by the water, a SHORE, which the
    // fringe's blades grow on.
    let at = |c: usize| (lo[0] + (c % n[0]) as i32, lo[1] + (c / n[0]) as i32);
    let plain = |c: usize| g.flags[c] & (COVERED | WET | ROCKY | STREAM) == COVERED && g.skin_of(c) == TRUNK && g.beside(c).is_none_or(|level| raw[c] >= level + 2 || !g.by_water(at(c).0, at(c).1));
    // (Falling water: round a stream's fall, which `Waters` marks ROCKY,
    // the spill's fall, and a stream's step of two cells or more. A
    // column of falling water reaches up to the cell it falls from, which
    // a block of water standing at one level cannot be.)
    let falling = |c: usize| g.flags[c] & WET != 0 && (g.flags[c] & ROCKY != 0 || g.over[c] > g.level[c] + 1);
    let block_cells = |b: [i32; 2]| (0..STUD).flat_map(move |j| (0..STUD).map(move |i| (b[0] * STUD + i, b[1] * STUD + j)));
    // the cells beside a block's four sides, outside it
    let ring = |b: [i32; 2]| (0..STUD).flat_map(move |i| [[b[0] * STUD + i, b[1] * STUD - 1], [b[0] * STUD + i, b[1] * STUD + STUD], [b[0] * STUD - 1, b[1] * STUD + i], [b[0] * STUD + STUD, b[1] * STUD + i]]);
    let whole = (STUD * STUD) as usize;
    let mut blocks = Blocks { first, n: nb, kind: vec![MARGIN; nb[0] * nb[1]], level: vec![0; nb[0] * nb[1]], claim: vec![0; nb[0] * nb[1]] };
    let all = blocks.all();
    // A block the outline cuts, or with falling water in it, is margin;
    // one more than half of whose cells hold water is water; any other is
    // dry ground (GRASS until it is known which ground, below).
    let mut wet = vec![0usize; all.len()];
    for (k, b) in all.iter().enumerate() {
        let mut cut = false;
        for (x, y) in block_cells(*b) {
            match g.index(x, y).filter(|c| g.flags[*c] & COVERED != 0 && !falling(*c)) {
                Some(c) => wet[k] += (g.flags[c] & WET != 0) as usize,
                None => cut = true,
            }
        }
        if !cut {
            blocks.kind[k] = if wet[k] * 2 > whole { WATER } else { GRASS };
        }
    }
    // (Where a stream runs aslant, its blocks of water may meet only at
    // their corners, which is no way for water to run: of the two blocks
    // beside both, the one with more water in it is water as well.)
    let k_of = |i: usize, j: usize| j * nb[0] + i;
    for j in 0..nb[1].saturating_sub(1) {
        for i in 0..nb[0].saturating_sub(1) {
            let q = [k_of(i, j), k_of(i + 1, j), k_of(i, j + 1), k_of(i + 1, j + 1)];
            for (a, d, b, c) in [(q[0], q[3], q[1], q[2]), (q[1], q[2], q[0], q[3])] {
                if blocks.kind[a] == WATER && blocks.kind[d] == WATER && blocks.kind[b] != WATER && blocks.kind[c] != WATER {
                    if let Some(k) = [b, c].into_iter().filter(|k| blocks.kind[*k] == GRASS && wet[*k] > 0).max_by_key(|k| wet[*k]) {
                        blocks.kind[k] = WATER;
                    }
                }
            }
        }
    }
    // The surface of each block of water: the level most of its water
    // stands at (the lower of two as common), taken down to a whole plate,
    // so that the plates beside it, which are that high at least (below),
    // hold it in. Where the ground beside it is laid cell by cell and is
    // lower than that, or there is no ground, the block is laid cell by
    // cell as well, as its water was held in before; and so on, until no
    // block of water is beside such ground.
    let mut surface = vec![i32::MIN; all.len()];
    loop {
        let mut more = false;
        for (k, b) in all.iter().enumerate() {
            if blocks.kind[k] != WATER {
                continue;
            }
            let mut levels: Vec<i32> = block_cells(*b).filter_map(|(x, y)| g.index(x, y)).filter(|c| g.flags[*c] & WET != 0).map(|c| g.level[c]).collect();
            levels.sort_unstable();
            let most = levels.chunk_by(|a, b| a == b).max_by_key(|run| (run.len(), std::cmp::Reverse(run[0]))).map_or(i32::MIN, |run| run[0]);
            let w = most.div_euclid(PLATE) * PLATE;
            let leaks = ring(*b).any(|[x, y]| match g.index(x, y).filter(|c| g.flags[*c] & COVERED != 0) {
                None => true,
                Some(c) => blocks.of_cell(x, y).is_none_or(|n| blocks.kind[n] == MARGIN) && g.flags[c] & WET == 0 && raw[c] < w,
            });
            if leaks {
                blocks.kind[k] = MARGIN;
                more = true;
            } else {
                surface[k] = w;
            }
        }
        if !more {
            break;
        }
    }
    // (a level taken up to a whole plate)
    let up = |level: i32| -(-level).div_euclid(PLATE) * PLATE;
    let mut by_water = vec![false; all.len()];
    for (k, b) in all.iter().enumerate() {
        let (mut sum, mut rock, mut soil, mut sand) = (0i64, 0, 0, 0);
        for (x, y) in block_cells(*b) {
            let Some(c) = g.index(x, y) else { continue };
            sum += raw[c] as i64;
            rock += (g.face[c] == 2 || g.flags[c] & ROCKY != 0) as i32;
            soil += (g.face[c] == 1) as i32;
            sand += (g.flags[c] & WET != 0 || matches!(g.skin_of(c), SAND | BED)) as i32;
            by_water[k] |= !plain(c);
        }
        let mean = ((sum as f64 / whole as f64).floor() as i32).div_euclid(PLATE) * PLATE;
        match blocks.kind[k] {
            // A block of water: its bed a plate under its surface at least.
            WATER => blocks.level[k] = mean.min(surface[k] - PLATE),
            // Dry ground, of sand where more than half of it is sand, the
            // water's edge or a bed, and otherwise as the plates were
            // before: rock where a fifth of the block is, and bare soil
            // where a third is bare. (A cliff's steep cells are a band
            // along its face, a cell or two of the blocks they cross, and
            // the column of the block above the face is what is seen of
            // it: taken by a half or a third, a face of rock was the brown
            // sides of grass blocks, with grey only where the face was
            // widest.) Its level no lower than any water beside it, a
            // block's or a cell's laid cell by cell.
            GRASS => {
                let held = ring(*b).filter_map(|[x, y]| {
                    let (c, n) = (g.index(x, y)?, blocks.of_cell(x, y)?);
                    match blocks.kind[n] {
                        WATER => Some(surface[n]),
                        MARGIN if g.flags[c] & WET != 0 => Some(up(g.level[c])),
                        _ => None,
                    }
                });
                blocks.level[k] = held.fold(mean, i32::max);
                blocks.kind[k] = if sand as usize * 2 > whole { SAND_BLOCK } else if rock * 5 >= STUD * STUD { ROCKS } else if (rock + soil) * 3 >= STUD * STUD { SOIL } else { GRASS };
            }
            _ => {}
        }
    }
    let step = |a: [i32; 2], way: usize, j: i32| [a[0] + WAYS[way][0] * j, a[1] + WAYS[way][1] * j];
    // Each ramp that could run down from each block, each way: how many
    // studs long and how far down (see the top of this file).
    let propose = |blocks: &Blocks, a: [i32; 2], way: usize| -> Option<(i32, i32)> {
        let up = blocks.grass(a)?;
        let next = blocks.grass(step(a, way, 1))?;
        if next >= up || up - next > 2 * PLATE {
            return None;
        }
        // the levels down the way, while they fall or keep level, and stay under the top
        let mut down: Vec<i32> = Vec::new();
        for j in 1..=MOST_LONG {
            match blocks.grass(step(a, way, j)) {
                Some(h) if h < up && down.last().is_none_or(|was| h <= *was) => down.push(h),
                _ => break,
            }
        }
        // whole terraces, until the slope is a stud at least
        let (mut long, mut base, mut j) = (0, up, 0);
        while j < down.len() && long < 2 {
            let run = down[j..].iter().take_while(|h| **h == down[j]).count();
            (long, base) = (long + run as i32, down[j]);
            j += run;
        }
        (long >= 2 && up - base <= MOST_RISE).then_some((long, base))
    };
    let mut proposed: Vec<HashMap<[i32; 2], (i32, i32)>> = vec![HashMap::new(); 4];
    for a in blocks.all() {
        for (way, wants) in proposed.iter_mut().enumerate() {
            if let Some(ramp) = propose(&blocks, a, way) {
                wants.insert(a, ramp);
            }
        }
    }
    let mut pieces: Vec<(CellBrick, u8)> = Vec::new();
    // where each cell's column stops and what its surface is, set block by block below
    let mut base = raw.clone();
    let mut top = raw.clone();
    let mut kind = vec![MARGIN; cells];
    // and each cell's water, flags and skin as its block makes them: (cell, level, over, flags, skin)
    let mut made: Vec<(usize, i32, i32, u8, u8)> = Vec::new();
    for (k, b) in all.iter().enumerate() {
        if blocks.kind[k] == MARGIN {
            continue;
        }
        let own: Vec<usize> = block_cells(*b).map(|(x, y)| g.index(x, y).unwrap()).collect();
        if blocks.kind[k] == WATER {
            // Water from its bed to its surface in every cell: a bed of mud
            // where most of its water was over mud, and of sand where over
            // sand; a stream's where most of it was a stream's.
            let w = surface[k];
            let had = || own.iter().copied().filter(|c| g.flags[*c] & WET != 0);
            let skin = if had().filter(|c| g.skin[*c] == BED).count() * 2 > wet[k] { BED } else { SAND };
            let stream = if had().filter(|c| g.flags[*c] & STREAM != 0).count() * 2 > wet[k] { STREAM } else { 0 };
            for &c in &own {
                let foams = if g.flags[c] & WET != 0 { g.flags[c] & FOAMS } else { 0 };
                made.push((c, w, w, (g.flags[c] & !(DRAIN | ROCKY | REED | STREAM | FOAMS)) | WET | POOL | stream | foams, skin));
                (kind[c], base[c], top[c]) = (WATER, blocks.level[k], blocks.level[k]);
            }
            continue;
        }
        // Dry ground: no water in it; sand all through a block of sand and
        // soil under any other; and by the water, the water's level taken
        // down to a whole plate, as the water beside it is.
        let mark = if by_water[k] { SHORE } else { 0 };
        for &c in &own {
            let level = if by_water[k] { g.level[c].div_euclid(PLATE) * PLATE } else { g.level[c] };
            let over = if by_water[k] { level } else { g.over[c] };
            let skin = if blocks.kind[k] == SAND_BLOCK { SAND } else if matches!(g.skin[c], SAND | BED) { TRUNK } else { g.skin[c] };
            made.push((c, level, over, g.flags[c] & !(WET | FOAMS), skin));
            (kind[c], base[c], top[c]) = (blocks.kind[k] | mark, blocks.level[k], blocks.level[k]);
        }
    }
    // Set the column and the surface over the cells of the blocks from `a`
    // to `b`, the surface by `surface` from where across the box a cell's
    // middle is, each 0 to 1 from the box's low side, or from its high side
    // along an axis `flip` names. (Named, and not taken from which of `a`
    // and `b` is the higher: a slope one block long has the two the same.)
    let mut shape = |a: [i32; 2], b: [i32; 2], flip: [bool; 2], column: Option<i32>, surface: &dyn Fn(f64, f64) -> f64| {
        let (lo, ext) = span(a, b, 0, 0);
        for j in 0..ext[1] {
            for i in 0..ext[0] {
                let Some(c) = g.index(lo[0] + i, lo[1] + j) else { continue };
                let (u, v) = ((i as f64 + 0.5) / ext[0] as f64, (j as f64 + 0.5) / ext[1] as f64);
                let (u, v) = (if flip[0] { 1.0 - u } else { u }, if flip[1] { 1.0 - v } else { v });
                if let Some(column) = column {
                    base[c] = column;
                }
                kind[c] |= PIECE;
                // (to the nearest cell, and a surface half way through a cell to the cell under it: a plant there stands half a cell into the slope and not half a cell over it)
                top[c] = (surface(u, v) - 1e-9).round() as i32;
            }
        }
    };
    // The inner corners: where the ramp down along x from the block beside
    // a corner and the one down along y from the block on its other side
    // would cross, both from the corner's level to one foot.
    for p in blocks.all() {
        for (sx, sy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
            let Some(up) = blocks.grass(p).filter(|_| blocks.free(p)) else { break };
            let (a, b) = ([p[0], p[1] + sy], [p[0] + sx, p[1]]);
            let (Some(&(lx, fx)), Some(&(ly, fy))) = (proposed[x_way(sx)].get(&a), proposed[y_way(sy)].get(&b)) else { continue };
            if fx != fy || blocks.grass(a) != Some(up) || blocks.grass(b) != Some(up) {
                continue;
            }
            let region: Vec<[i32; 2]> = (0..ly).flat_map(|j| (0..lx).map(move |i| [p[0] + sx * i, p[1] + sy * j])).collect();
            if !region.iter().all(|r| blocks.grass(*r).is_some() && blocks.free(*r)) {
                continue;
            }
            for r in &region {
                let k = blocks.at(*r).unwrap();
                blocks.claim[k] = 2;
            }
            let far = [p[0] + sx * (lx - 1), p[1] + sy * (ly - 1)];
            let (min, ext) = span(p, far, fx, up);
            // (its flats on the corner's two sides, its valley falling away from them: the corner's own top corner is in it and the far one is not)
            let near = |s: i32| if s > 0 { 0.02 } else { 0.98 };
            let turn = turn_for(Piece::RampCorner, ext, &[[near(sx), near(sy), 0.98], [near(sx), 1.0 - near(sy), 0.98], [1.0 - near(sx), near(sy), 0.98]], &[[1.0 - near(sx), 1.0 - near(sy), 0.98]]);
            pieces.push((CellBrick { mask: CUBE, special: Special::new(Piece::RampCorner, turn), min, ext }, green(up, seed)));
            // (the valley: from the corner's level at its two flats, which are a stud of each way, to the lip at the far corner)
            let (fu, fv) = (STUD as f64 / ext[0] as f64, STUD as f64 / ext[1] as f64);
            shape(p, far, [sx < 0, sy < 0], Some(fx), &|u, v| {
                let (s, t) = ((u - fu) / (1.0 - fu), (v - fv) / (1.0 - fv));
                if s < 0.0 || t < 0.0 { up as f64 } else { up as f64 - (up - fx - LIP) as f64 * s.min(t) }
            });
        }
    }
    // The ramps, a way at a time: each where its slope's blocks are free,
    // the game's ramp if its flat block is no other ramp's flat, and its
    // slope in microbricks if it is.
    let mut ramps: Vec<Ramp> = Vec::new();
    for (way, wants) in proposed.iter().enumerate() {
        for a in blocks.all() {
            let Some(&(long, foot)) = wants.get(&a) else { continue };
            let ka = blocks.at(a).unwrap();
            if blocks.claim[ka] == 2 || !(1..long).all(|j| blocks.free(step(a, way, j))) {
                continue;
            }
            let flat = blocks.claim[ka] == 0;
            blocks.claim[ka] = 1;
            for j in 1..long {
                let k = blocks.at(step(a, way, j)).unwrap();
                blocks.claim[k] = 2;
            }
            ramps.push(Ramp { at: a, way, long, up: blocks.level[ka], base: foot, flat });
        }
    }
    for r in &ramps {
        let colour = green(r.up, seed);
        let end = step(r.at, r.way, r.long - 1);
        let slope = |s: f64| r.up as f64 - (r.up - r.base - LIP) as f64 * s;
        let along = if r.way < 2 { 0 } else { 1 };
        if r.flat {
            let (min, ext) = span(r.at, end, r.base, r.up);
            // (its flat, a stud from its top end, at the top; its foot below it)
            let mut high = [0.5; 3];
            high[along] = if r.way % 2 == 0 { 0.02 } else { 0.98 };
            high[2] = 0.98;
            let mut low = high;
            low[along] = 1.0 - high[along];
            let turn = turn_for(Piece::Ramp, ext, &[high], &[low]);
            pieces.push((CellBrick { mask: CUBE, special: Special::new(Piece::Ramp, turn), min, ext }, colour));
            let flat_share = 1.0 / r.long as f64;
            shape(r.at, end, downhill(r.way), Some(r.base), &|u, v| {
                let s = ([u, v][along] - flat_share) / (1.0 - flat_share);
                if s < 0.0 { r.up as f64 } else { slope(s) }
            });
        } else {
            // only the slope, in microbricks: a wedge a cell over the foot, on a lip a cell tall, as the game's ramp is
            let from = step(r.at, r.way, 1);
            let (min, ext) = span(from, end, r.base, r.base + LIP);
            pieces.push((CellBrick { mask: CUBE, special: Special::NONE, min, ext }, colour));
            let (min, ext) = span(from, end, r.base + LIP, r.up);
            pieces.push((CellBrick { mask: masks().wedge[raised(r.way)], special: Special::NONE, min, ext }, colour));
            shape(from, end, downhill(r.way), Some(r.base), &|u, v| slope([u, v][along]));
        }
    }
    // The outer corners: where a ramp along x and one along y run down from
    // one block, from one level to one foot, the notch of the lower
    // terrace between their slopes (see the top of this file).
    let index: HashMap<([i32; 2], usize), usize> = ramps.iter().enumerate().map(|(k, r)| ((r.at, r.way), k)).collect();
    let mut outers: Vec<(Ramp, Ramp)> = Vec::new();
    for r in ramps.iter().filter(|r| r.way < 2) {
        for yw in [2, 3] {
            let Some(q) = index.get(&(r.at, yw)).map(|k| ramps[*k]) else { continue };
            if (q.up, q.base) != (r.up, r.base) {
                continue;
            }
            let (sx, sy) = (WAYS[r.way][0], WAYS[yw][1]);
            let notch: Vec<[i32; 2]> = (1..q.long).flat_map(|j| (1..r.long).map(move |i| [r.at[0] + sx * i, r.at[1] + sy * j])).collect();
            if notch.is_empty() || !notch.iter().all(|b| blocks.grass(*b).is_some() && blocks.free(*b)) {
                continue;
            }
            for b in &notch {
                let k = blocks.at(*b).unwrap();
                blocks.claim[k] = 2;
            }
            let (a, far) = ([r.at[0] + sx, r.at[1] + sy], [r.at[0] + sx * (r.long - 1), r.at[1] + sy * (q.long - 1)]);
            let corner = ((sx < 0) as usize) | ((sy < 0) as usize) << 1;
            let colour = green(r.up, seed);
            let (min, ext) = span(a, far, r.base, r.base + LIP);
            pieces.push((CellBrick { mask: CUBE, special: Special::NONE, min, ext }, colour));
            let (min, ext) = span(a, far, r.base + LIP, r.up);
            pieces.push((CellBrick { mask: masks().hip[corner], special: Special::NONE, min, ext }, colour));
            shape(a, far, [sx < 0, sy < 0], Some(r.base), &|u, v| r.up as f64 - (r.up - r.base - LIP) as f64 * u.max(v));
            outers.push((*r, q));
        }
    }
    // Rock: the faces of its cliffs, in ramps and wedges of rock (see the
    // top of this file). A face is rock where the block over it or the one
    // under it is: the steep cells of a face are a band a cell or two wide,
    // and fall in either.
    for a in blocks.all() {
        let Some(ka) = blocks.at(a).filter(|k| dry(blocks.kind[*k])) else { continue };
        for way in 0..4 {
            let b = step(a, way, 1);
            let Some(kb) = blocks.at(b).filter(|k| dry(blocks.kind[*k]) && blocks.claim[*k] == 0) else { continue };
            if blocks.claim[ka] != 0 {
                break;
            }
            let (up, down) = (blocks.level[ka], blocks.level[kb]);
            if up - down < 2 * PLATE || (blocks.kind[ka] != ROCKS && blocks.kind[kb] != ROCKS) {
                continue;
            }
            let throw = |n: i32| hash(a[0] * 4 + way as i32, a[1], 60 + n, seed);
            let colour = grey(up - PLATE, seed);
            if throw(0) < 0.4 {
                // a ramp down the face, a plate under the top one time in three; three studs long, and gentler, where the ground below runs on level
                let high = if throw(1) < 0.35 && up - PLATE - down >= 2 * PLATE { up - PLATE } else { up };
                let foot = down.max(high - MOST_CRAG);
                let c = step(a, way, 2);
                let long = if throw(2) < 0.4 && blocks.at(c).is_some_and(|k| dry(blocks.kind[k]) && blocks.claim[k] == 0 && blocks.level[k] == down) { 3 } else { 2 };
                let end = step(a, way, long - 1);
                for j in 0..long {
                    let k = blocks.at(step(a, way, j)).unwrap();
                    blocks.claim[k] = 2;
                }
                let (min, ext) = span(a, end, foot, high);
                let along = if way < 2 { 0 } else { 1 };
                let mut top_end = [0.5; 3];
                top_end[along] = if way % 2 == 0 { 0.02 } else { 0.98 };
                top_end[2] = 0.98;
                let mut foot_end = top_end;
                foot_end[along] = 1.0 - top_end[along];
                let turn = turn_for(Piece::Ramp, ext, &[top_end], &[foot_end]);
                pieces.push((CellBrick { mask: CUBE, special: Special::new(Piece::Ramp, turn), min, ext }, colour));
                let flat_share = 1.0 / long as f64;
                shape(a, end, downhill(way), Some(foot), &|u, v| {
                    let s = ([u, v][along] - flat_share) / (1.0 - flat_share);
                    if s < 0.0 { high as f64 } else { high as f64 - (high - foot - LIP) as f64 * s }
                });
            } else if throw(0) < 0.7 {
                // a wedge of rock leaning on the foot of the face: from a plate tall to all but a plate of the face
                let plates = (up - down) / PLATE - 1;
                let tall = PLATE * (1 + (throw(3) * plates as f64) as i32).min(plates);
                blocks.claim[kb] = 2;
                let (min, ext) = span(b, b, down, down + tall);
                pieces.push((CellBrick { mask: masks().wedge[raised(way)], special: Special::NONE, min, ext }, colour));
                shape(b, b, [false, false], None, &|u, v| down as f64 + tall as f64 * (1.0 - from_side(raised(way), u, v)));
            }
        }
    }
    // The aprons: on the block each slope lands on, a wedge a cell tall
    // that carries it down the lip to the plate (see the top of this
    // file). What each block is asked for: the sides slopes come down
    // from, and the corners, each with the level it lands at.
    let mut asked: BTreeMap<[i32; 2], Vec<(usize, i32)>> = BTreeMap::new();
    for r in &ramps {
        asked.entry(step(r.at, r.way, r.long)).or_default().push((raised(r.way), r.base));
    }
    for (r, q) in &outers {
        let (sx, sy) = (WAYS[r.way][0], WAYS[q.way][1]);
        for j in 1..q.long {
            asked.entry([r.at[0] + sx * r.long, r.at[1] + sy * j]).or_default().push((raised(r.way), r.base));
        }
        for i in 1..r.long {
            asked.entry([r.at[0] + sx * i, r.at[1] + sy * q.long]).or_default().push((raised(q.way), r.base));
        }
        let corner = ((sx < 0) as usize) | ((sy < 0) as usize) << 1;
        asked.entry([r.at[0] + sx * r.long, r.at[1] + sy * q.long]).or_default().push((4 + corner, r.base));
    }
    for (b, wants) in &asked {
        let Some(level) = blocks.grass(*b).filter(|_| blocks.at(*b).is_some_and(|k| blocks.claim[k] < 2)) else { continue };
        let sides: Vec<usize> = wants.iter().filter(|(s, foot)| *s < 4 && *foot == level).map(|w| w.0).collect();
        let corners: Vec<usize> = wants.iter().filter(|(s, foot)| *s >= 4 && *foot == level).map(|w| w.0 - 4).collect();
        let x_side = sides.iter().copied().find(|s| *s < 2);
        let y_side = sides.iter().copied().find(|s| *s >= 2);
        // (a corner number `x | y << 1` is where a raised side of each way meets: the low x side is x 0)
        let (mask, surface): (u8, Box<dyn Fn(f64, f64) -> f64>) = match (x_side, y_side, corners.first()) {
            (Some(xs), Some(ys), _) => {
                let corner = xs | (ys - 2) << 1;
                (masks().valley[corner], Box::new(move |u, v| 1.0 - from_side(xs, u, v).min(from_side(ys, u, v))))
            }
            (Some(s), None, _) | (None, Some(s), _) => (masks().wedge[s], Box::new(move |u, v| 1.0 - from_side(s, u, v))),
            (None, None, Some(&corner)) => (masks().hip[corner], Box::new(move |u, v| 1.0 - from_side(corner & 1, u, v).max(from_side(2 + (corner >> 1), u, v)))),
            _ => continue,
        };
        let colour = green(level, seed);
        let (min, ext) = span(*b, *b, level, level + LIP);
        pieces.push((CellBrick { mask, special: Special::NONE, min, ext }, colour));
        shape(*b, *b, [false, false], None, &|u, v| level as f64 + LIP as f64 * surface(u, v));
    }
    // (in the order of their first cells, by row and then column, as `Plated::within` needs)
    pieces.sort_by_key(|(b, _)| (b.min[1], b.min[0], b.min[2]));
    // (the cells the blocks changed, with what they were, put back before the next build)
    let mut undo = Vec::new();
    for (c, level, over, flags, skin) in made {
        if (g.level[c], g.over[c], g.flags[c], g.skin[c]) != (level, over, flags, skin) {
            undo.push(Spilled { c: c as u32, top: raw[c], level: g.level[c], over: g.over[c], flags: g.flags[c], skin: g.skin[c] });
            (g.level[c], g.over[c], g.flags[c], g.skin[c]) = (level, over, flags, skin);
        }
    }
    // The foot a plate under the column of every block with nothing laid
    // over it, so that each has a plate in it (see `Rule::block_under`,
    // which stops at the foot). The foot is worked out from the ground
    // before the plates (`deepest`), and a block of water's bed is a plate
    // under its surface at least: in a shallow pond that takes the bed
    // down past the soil the ground had under it, onto the foot, and its
    // water stood on nothing (2026-11-22, a pond dug 6 deep with the water
    // 3 down). (A ramp is solid from its column's foot, and a block it
    // lands on has its apron over it: the foot is left at Max depth there.)
    if g.foot != i32::MIN {
        if let Some(lowest) = (0..cells).filter(|c| kind[*c] & KIND != MARGIN && kind[*c] & PIECE == 0).map(|c| base[c]).min() {
            g.foot = g.foot.min(lowest - PLATE);
        }
    }
    g.plated = Plated { kind, base, raw, undo, pieces };
    g.top = top;
}

/// How far a point `(u, v)` of a block (0 to 1 each way from its low
/// corner) is from one of its sides, numbered as [`Masks::wedge`] does.
fn from_side(side: usize, u: f64, v: f64) -> f64 {
    match side {
        0 => u,
        1 => 1.0 - u,
        2 => v,
        _ => 1.0 - v,
    }
}

/// The pieces, with the game's straight ramps that stand side by side
/// with the same length, height and turn joined into one wider ramp, no
/// wider than `longest`: the slope of a terrace's edge is then one brick
/// and not one a stud. The rest as they were, before them.
fn widened(pieces: Vec<(CellBrick, u8)>, longest: i32) -> Vec<(CellBrick, u8)> {
    let (ramps, mut rest): (Vec<(CellBrick, u8)>, Vec<(CellBrick, u8)>) = pieces.into_iter().partition(|(b, _)| b.special.piece() == Some(Piece::Ramp));
    // (the world axis a ramp slopes along: the one its own x lies on; it is joined across the other)
    let slopes = |b: &CellBrick| if b.special.local_size([1, 2, 3])[0] == 1 { 0 } else { 1 };
    let mut ramps = ramps;
    // (alike but for where they are across their slope, and in order across: those to join are side by side)
    ramps.sort_by_key(|(b, colour)| {
        let (s, a) = (slopes(b), 1 - slopes(b));
        (b.special, *colour, b.min[s], b.ext[s], b.min[2], b.ext[2], b.min[a])
    });
    let mut out: Vec<(CellBrick, u8)> = Vec::with_capacity(ramps.len());
    for (b, colour) in ramps {
        let (s, a) = (slopes(&b), 1 - slopes(&b));
        match out.last_mut() {
            Some((last, shade)) if *shade == colour && last.special == b.special && last.min[s] == b.min[s] && last.ext[s] == b.ext[s] && last.min[2] == b.min[2] && last.ext[2] == b.ext[2] && last.min[a] + last.ext[a] == b.min[a] && last.ext[a] + b.ext[a] <= longest.max(STUD) => last.ext[a] += b.ext[a],
            _ => out.push((b, colour)),
        }
    }
    rest.extend(out);
    rest
}

/// Whole studs and plates joined into the largest boxes, a colour at a
/// time: `voxels` are each a block's first cell over x and y in studs and
/// a plate up, with its colour. Greedily, from the top down, each box a
/// row along x, widened along y and then deepened, as a lawn's water is
/// joined (see `pooled`); no box longer than `longest` cells.
fn boxed(voxels: &BTreeMap<[i32; 3], u8>, longest: i32) -> Vec<(CellBrick, u8)> {
    let most = [(longest / STUD).max(1), (longest / STUD).max(1), (longest / PLATE).max(1)];
    let mut left: BTreeMap<[i32; 3], u8> = voxels.clone();
    let mut out = Vec::new();
    // (from the top down, then by rows: the first left is the highest)
    let order: Vec<[i32; 3]> = {
        let mut all: Vec<[i32; 3]> = voxels.keys().copied().collect();
        all.sort_by_key(|v| (-v[2], v[1], v[0]));
        all
    };
    for v in order {
        let Some(&colour) = left.get(&v) else { continue };
        let is = |left: &BTreeMap<[i32; 3], u8>, p: [i32; 3]| left.get(&p) == Some(&colour);
        let mut ext = [1, 1, 1];
        while ext[0] < most[0] && is(&left, [v[0] + ext[0], v[1], v[2]]) {
            ext[0] += 1;
        }
        while ext[1] < most[1] && (0..ext[0]).all(|i| is(&left, [v[0] + i, v[1] + ext[1], v[2]])) {
            ext[1] += 1;
        }
        while ext[2] < most[2] && (0..ext[1]).all(|j| (0..ext[0]).all(|i| is(&left, [v[0] + i, v[1] + j, v[2] - ext[2]]))) {
            ext[2] += 1;
        }
        for k in 0..ext[2] {
            for j in 0..ext[1] {
                for i in 0..ext[0] {
                    left.remove(&[v[0] + i, v[1] + j, v[2] - k]);
                }
            }
        }
        out.push((CellBrick { mask: CUBE, special: Special::new(Piece::Studded, UPRIGHT), min: [v[0] * STUD, v[1] * STUD, (v[2] - ext[2] + 1) * PLATE], ext: [ext[0] * STUD, ext[1] * STUD, ext[2] * PLATE] }, colour));
    }
    out
}

impl Rule<'_> {
    /// How far down the column of plates of the block whose first cell is
    /// `at` goes: a plate under its top at least, and as far as the lowest
    /// column beside it, so no gap opens under the block's sides; to the
    /// landscape's foot at its outline. In whole plates, and never under
    /// the foot, which a plated ground keeps to whole plates.
    pub(super) fn block_under(&self, at: [i32; 2]) -> i32 {
        let g = self.ground;
        let p = &g.plated;
        let own = g.index(at[0], at[1]).map_or(0, |c| p.base[c]);
        let (mut lowest, mut outline) = (own - PLATE, false);
        let ring = (0..STUD).flat_map(|i| [[at[0] + i, at[1] - 1], [at[0] + i, at[1] + STUD], [at[0] - 1, at[1] + i], [at[0] + STUD, at[1] + i]]);
        for [x, y] in ring {
            // (a fall off a floating island beside it is in the air, and no column: the blocks along the edge where a river goes over hung down to its spray)
            match g.index(x, y).filter(|n| g.flags[*n] & COVERED != 0 && g.hang.get(*n).is_none_or(|hang| *hang != i32::MAX)) {
                Some(n) => lowest = lowest.min(if p.kind[n] != MARGIN { p.base[n] } else { g.top[n] }),
                None => outline = true,
            }
        }
        let under = if outline && g.foot != i32::MIN { g.foot } else { lowest.div_euclid(PLATE) * PLATE };
        if g.foot == i32::MIN { under } else { under.max(g.foot) }
    }

    /// The columns of plates of the blocks whose first cell is in the tile
    /// whose first cell is `lo`, joined, added to `studded`; and its
    /// pieces, the game's ramps to `studded` and the microbricks to
    /// `solid`, which is joined as the rest of the tile's microbricks are.
    pub(super) fn plates(&self, lo: [i32; 2], solid: &mut Vec<(CellBrick, u8)>, studded: &mut Vec<(CellBrick, u8)>) {
        let g = self.ground;
        let p = &g.plated;
        let first = |v: i32| (v + STUD - 1).div_euclid(STUD);
        let mut voxels: BTreeMap<[i32; 3], u8> = BTreeMap::new();
        for by in first(lo[1])..first(lo[1] + TILE) {
            for bx in first(lo[0])..first(lo[0] + TILE) {
                let at = [bx * STUD, by * STUD];
                let Some(c) = g.index(at[0], at[1]).filter(|c| p.kind[*c] != MARGIN) else { continue };
                let (kind, top, under) = (p.kind[c] & KIND, p.base[c], self.block_under(at));
                // (Rock under the top plate of a block of grass or soil beside
                // a block of rock: its side is the face of the cliff, and the
                // grass over it is a lip of turf on the rock, as in Blades.)
                let by_rock = [[-STUD, 0], [STUD, 0], [0, -STUD], [0, STUD]].iter().any(|d| g.index(at[0] + d[0], at[1] + d[1]).is_some_and(|n| p.kind[n] & KIND == ROCKS));
                let mut z = under;
                while z < top {
                    let colour = match kind {
                        GRASS if z >= top - PLATE => green(top, self.seed),
                        GRASS | SOIL if by_rock => grey(z, self.seed),
                        GRASS => TRUNK,
                        // bare soil in beds two plates thick, of its own tone and a darker
                        SOIL => if hash(z.div_euclid(2 * PLATE), 0, 41, self.seed) < 0.45 { CLIFF } else { TRUNK },
                        // (sand, and a bed of mud or sand under water, on soil, or on rock beside rock)
                        SAND_BLOCK if z >= top - PLATE => SAND,
                        WATER if z >= top - PLATE => g.skin[c],
                        SAND_BLOCK | WATER if by_rock => grey(z, self.seed),
                        SAND_BLOCK | WATER => TRUNK,
                        _ if z >= top - PLATE => LEDGE,
                        _ => grey(z, self.seed),
                    };
                    voxels.insert([bx, by, z.div_euclid(PLATE)], colour);
                    z += PLATE;
                }
            }
        }
        studded.extend(boxed(&voxels, self.longest));
        // (the game's ramps side by side made one wide ramp here, a tile's at a time, and not where they are laid out: the ground is made without the longest a brick may be, which the build is given)
        let (micro, ramps): (Vec<(CellBrick, u8)>, Vec<(CellBrick, u8)>) = p.within(lo, [lo[0] + TILE, lo[1] + TILE]).copied().partition(|(brick, _)| brick.special.is_none());
        solid.extend(micro);
        studded.extend(widened(ramps, self.longest));
    }
}
