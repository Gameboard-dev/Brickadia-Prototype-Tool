//! Bricks and cobblestone laid round a box: the four sides as one strip,
//! so that courses and joints run on round the corners, and the top and
//! bottom each within the rim the sides leave them (see [`wrap_box`]).

use super::*;
use crate::shapes::CUBE;

/// A cell no brick has, or not yet.
const EMPTY: u32 = u32::MAX;
/// The box's core, in the ground colour.
const CORE: u32 = u32::MAX - 1;
/// Mortar on the box's outside.
const MORTAR: u32 = u32::MAX - 2;
/// A tile of cobblestone cut along its diagonal (see [`Cuts`]).
const CUT: u32 = u32::MAX - 3;

/// The tiles cut in two on the box's outside, each its cell, the two axes
/// of its face and its tile as the face's axes run.
type Cuts = Vec<([i32; 3], usize, usize, Tile)>;

/// Lay bricks or cobblestone over a box of cells `lo..hi` (solid, or
/// hollow with walls `hollow` thick), onto `bricks` with each brick's
/// number onto `shades`, the core in the ground colour 0. Returns whether
/// it was laid so; `false` (nothing laid) for a style or a box this does
/// not take, which the caller lays a face at a time.
///
/// The user, 2026-11-24, of bricks on a cube: "The brick corners do not
/// wrap around the edges of the cube to align with the corners on the
/// next side at the next orientation ... the bricks (rectangles) not
/// wrapping around to the next face", and "Cobblestones don't yet wrap
/// around ... The same issue for bricks applied to cobblestones." Each
/// face was laid by itself, so a course ended at an edge where it ended,
/// and the next face's started afresh.
///
/// So the four sides are laid as one strip round the box (see [`Band`]):
/// a course runs on round each corner at the same height, and the brick
/// at a corner is one block, its long side on one face and its end on the
/// next, the other way round in the next course, as a wall's corners are
/// bonded (with Vertical Stagger, a brick running a few tiles round the
/// corner). A stone at a corner is one stone round it: the stone's cells
/// on the two faces and the cells between them. Such a block reaches into
/// the box, and the core is what the blocks leave.
///
/// Cobbles are the stones of [`Masonry`], a whole number of them round the
/// strip and a whole number of rows down it (see [`RingStones`]), so that
/// no row is cut at the top or the bottom into a sliver. Each stone is laid
/// as a few rectangles, the largest first (see [`rectangles`]): laid row by
/// row, as a face's tiles are, a stone was a stack of slabs a cell tall,
/// each outlined, and read as long flat rectangles and not as a stone
/// (fixes104/after/2-cobbles-mortar-corner.png). The stones of the top
/// and bottom rows run on over the edge, half a stone deep, as the bricks
/// of the top course do.
///
/// The strip's courses are counted from the top, so that the top course is
/// whole, and the strip ends level at the bottom too. The top course's
/// bricks are blocks half a brick deep, as the top of a wall of bricks is,
/// so that a corner brick's top sits among them. The top face is laid
/// within them, a tile of mortar round it, and the bottom face the same.
///
/// The faces take the pattern's depth as a face laid alone does: flat (the
/// mortar in the ground colour), with the mortar sunk a cell, or bevelled
/// (each brick's cells on the outside shaped by its eight corners: a
/// corner on the outside where the brick meets mortar or another brick is
/// cut away, so that the outside slopes down to every joint).
#[allow(clippy::too_many_arguments)]
pub fn wrap_box(lo: [i32; 3], hi: [i32; 3], hollow: Option<i32>, settings: &Mosaic, limit: i32, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) -> bool {
    let Some(style) = STYLES.get(settings.style) else { return false };
    let cobbles = match style.drawn {
        Drawn::Bricks if !settings.upright => false,
        Drawn::Cobbles => true,
        _ => return false,
    };
    let size = [0, 1, 2].map(|k| hi[k] - lo[k]);
    if size.iter().map(|s| *s as i64).product::<i64>() > 1 << 26 {
        return false;
    }
    let m = settings.mortar as i32;
    let sunk = settings.sunk && settings.mortar;
    let bevel = !cobbles && settings.bevel && !sunk;
    let wall = Masonry::new(settings, cobbles, [1, 1]);
    let (long, deep) = (wall.long as i32, wall.deep as i32);
    let ring = Ring::new(lo, hi);
    let (across, up) = (settings.horizontal_stagger, settings.vertical_stagger);
    let strip_h = size[2] + m;
    // (room for a corner brick at each end of a face and the bricks between; courses enough for the staggers)
    let enough = if cobbles { ring.sides.iter().all(|s| *s >= 2 * long) && size[2] >= 2 * deep } else { ring.sides.iter().all(|s| *s >= 2 * long + 2 * (m + 2)) && strip_h >= if up { 3 } else { 2 } * deep };
    if !enough {
        return false;
    }
    let at = |c: [i32; 3]| (((c[2] - lo[2]) * size[1] + (c[1] - lo[1])) * size[0] + (c[0] - lo[0])) as usize;
    let mut labels = vec![EMPTY; (size[0] * size[1] * size[2]) as usize];
    let mut colours: Vec<u8> = Vec::new();
    let mut cuts: Cuts = Vec::new();
    // The strip: tile (s, y) is column s round the ring, row y from the top (y = m is the top cell)
    let band = (!cobbles).then(|| Band::new(ring.p, strip_h, true, &ring.corners, long, deep, m, across, up, !across && !up, settings.seed));
    let stones = cobbles.then(|| RingStones::new(settings, ring.p, strip_h, true));
    // (each piece's label: a strip's brick its own number; a stone, or a top or bottom face's piece, numbered as met)
    let mut ids: HashMap<(u8, i64, i64), u32> = HashMap::new();
    if let Some(band) = &band {
        colours = (0..band.bricks.len()).map(|n| band.shade(n)).collect();
    }
    let mut id_of = |colours: &mut Vec<u8>, key: (u8, i64, i64), colour: u8| -> u32 {
        let next = colours.len() as u32;
        *ids.entry(key).or_insert_with(|| {
            colours.push(colour);
            next
        })
    };
    for y in m..strip_h {
        let z = hi[2] - 1 + m - y;
        for s in 0..ring.p {
            let (x, yy) = ring.cell(s);
            let cell = [x, yy, z];
            let label = if let Some(band) = &band {
                band.body(s, y).map_or(MORTAR, |n| n as u32)
            } else {
                let stones = stones.as_ref().unwrap();
                let colour = |a: f64, b: f64| stones.colour(DVec2::new(a, b));
                let tile = if ring.corners.contains(&s) { [colour(s as f64 + 0.5, y as f64 + 0.5); 4] } else { tile_at(&colour, s as f64, y as f64) };
                if tile.contains(&ON_CUT) {
                    let (ua, flip_u) = ring.along(s);
                    cuts.push((cell, ua, 2, flip(tile, flip_u, true)));
                    CUT
                } else if tile[0] == 0 {
                    MORTAR
                } else {
                    let piece = stones.piece(DVec2::new(s as f64 + 0.5, y as f64 + 0.5));
                    id_of(&mut colours, (0, piece.0, piece.1), tile[0])
                }
            };
            labels[at(cell)] = label;
        }
    }
    // The blocks: a run of one piece's cells round a corner is the block
    // between them; a brick of the top or bottom course is half a brick
    // deep (as deep as the shallower side of any corner brick of its course).
    let half = ((long - m) / 2).max(2);
    let rim = |z: i32| -> i32 {
        runs(&ring, |s| labels[at([ring.cell(s).0, ring.cell(s).1, z])]).iter().filter(|r| r.2 < CUT).filter_map(|r| ring.corner_in(r.0, r.1).map(|c| (c - r.0 + 1).min(r.1 - c + 1))).fold(half, i32::max)
    };
    // (a stone of the top or bottom row runs on over the edge half a stone, within a hollow box's wall)
    let stone_rim = hollow.map_or(half, |wall| half.min(wall));
    let (top_rim, bottom_rim) = if cobbles { (stone_rim, stone_rim) } else { (rim(hi[2] - 1), rim(lo[2])) };
    if cobbles {
        // Each stone's cells round the strip, as rectangles (see
        // [`rectangles`]), each a block of its own in the stone's colour.
        let mut of_stone: HashMap<u32, Vec<(i32, i32)>> = HashMap::new();
        for y in m..strip_h {
            for s in 0..ring.p {
                let (x, yy) = ring.cell(s);
                let label = labels[at([x, yy, hi[2] - 1 + m - y])];
                if label < CUT {
                    of_stone.entry(label).or_default().push((s, y));
                }
            }
        }
        let mut of_stone: Vec<(u32, Vec<(i32, i32)>)> = of_stone.into_iter().collect();
        of_stone.sort_unstable_by_key(|(label, _)| *label);
        for (label, cells) in of_stone {
            // (columns counted from the stone's first, either way, so that a stone over the end of the ring is one run of them)
            let base = cells[0].0;
            let own = |s: i32| (s - base + ring.p / 2).rem_euclid(ring.p) - ring.p / 2;
            let cells: Vec<(i32, i32)> = cells.iter().map(|(s, y)| (own(*s), *y)).collect();
            let corners: Vec<i32> = ring.corners.iter().map(|c| own(*c)).filter(|c| cells.iter().any(|cell| cell.0 == *c)).collect();
            for [a, b, y0, y1] in rectangles(&cells, &corners) {
                let (a, b) = (base + a, base + b);
                let id = colours.len() as u32;
                colours.push(colours[label as usize]);
                // the rectangle's own cells, and the cells of its block within the box
                let own_cells: Vec<(i32, i32)> = (a..=b).map(|s| ring.cell(s)).collect();
                let mut within: Vec<(i32, i32)> = Vec::new();
                if ring.corner_in(a, b).is_some() {
                    let (x0, x1, y0, y1) = own_cells.iter().fold((i32::MAX, i32::MIN, i32::MAX, i32::MIN), |(x0, x1, y0, y1), (x, y)| (x0.min(*x), x1.max(*x), y0.min(*y), y1.max(*y)));
                    within.extend((x0..=x1).flat_map(|x| (y0..=y1).map(move |y| (x, y))));
                }
                // (not a rectangle with a corner's column: its block there is already as deep as it can be and stay one brick, the
                // ring's cells either side of it being other stones' and the mortar's; what it leaves of the rim is mortar)
                let at_corner = (a..=b).any(|s| ring.corners.contains(&s.rem_euclid(ring.p)));
                if (y0 == m || y1 == strip_h - 1) && !at_corner {
                    for s in a..=b {
                        let ((x, y), (dx, dy)) = (ring.cell(s), ring.inwards(s));
                        within.extend((1..top_rim).map(|d| (x + dx * d, y + dy * d)));
                    }
                }
                for row in y0..=y1 {
                    let z = hi[2] - 1 + m - row;
                    for (x, y) in &own_cells {
                        labels[at([*x, *y, z])] = id;
                    }
                    for (x, y) in &within {
                        let k = at([*x, *y, z]);
                        if labels[k] == EMPTY {
                            labels[k] = id;
                        }
                    }
                }
            }
        }
        // With no mortar, a cell of the top or bottom rim that no stone's
        // block took (in from a tile cut in two, or in a corner no stone
        // runs round) is a stone beside it's: there is no mortar for it to be.
        if m == 0 {
            let in_rim = |x: i32, y: i32| x < lo[0] + stone_rim || x >= hi[0] - stone_rim || y < lo[1] + stone_rim || y >= hi[1] - stone_rim;
            for z in [lo[2], hi[2] - 1] {
                let mut changed = true;
                while changed {
                    changed = false;
                    for y in lo[1]..hi[1] {
                        for x in lo[0]..hi[0] {
                            if !in_rim(x, y) || labels[at([x, y, z])] != EMPTY {
                                continue;
                            }
                            let beside = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(dx, dy)| (x + dx, y + dy));
                            if let Some(stone) = beside.iter().filter(|(x, y)| *x >= lo[0] && *x < hi[0] && *y >= lo[1] && *y < hi[1]).map(|(x, y)| labels[at([*x, *y, z])]).find(|l| *l < CUT) {
                                labels[at([x, y, z])] = stone;
                                changed = true;
                            }
                        }
                    }
                }
            }
        }
    }
    // (bricks: each a rectangle round the strip already)
    for z in (lo[2]..hi[2]).filter(|_| !cobbles) {
        let row_runs = runs(&ring, |s| labels[at([ring.cell(s).0, ring.cell(s).1, z])]);
        for (a, b, label) in row_runs {
            if label >= CUT {
                continue;
            }
            let mut cells: Vec<[i32; 3]> = Vec::new();
            if ring.corner_in(a, b).is_some() {
                let (x0, x1, y0, y1) = (a..=b).map(|s| ring.cell(s)).fold((i32::MAX, i32::MIN, i32::MAX, i32::MIN), |(x0, x1, y0, y1), (x, y)| (x0.min(x), x1.max(x), y0.min(y), y1.max(y)));
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        cells.push([x, y, z]);
                    }
                }
            } else if let Some(band) = &band {
                let brick = band.bricks[label as usize];
                let depth = if brick[1] == 0 { top_rim } else if brick[3] == strip_h { bottom_rim } else { 1 };
                let inwards = ring.inwards((a + b) / 2);
                for s in a..=b {
                    let (x, y) = ring.cell(s);
                    for d in 1..depth {
                        cells.push([x + inwards.0 * d, y + inwards.1 * d, z]);
                    }
                }
            }
            for cell in cells {
                let k = at(cell);
                if labels[k] == EMPTY {
                    labels[k] = label;
                }
            }
        }
    }
    // The top and bottom faces, within their rims, a tile of mortar round each.
    for (source, z, inset, salt) in [(1u8, hi[2] - 1, top_rim, 0x51u64), (2, lo[2], bottom_rim, 0xA7)] {
        let region = [size[0] - 2 * inset, size[1] - 2 * inset];
        let origin = [lo[0] + inset, lo[1] + inset];
        let face = Face::new(settings, cobbles, region, m, long, deep, settings.seed ^ salt);
        let mut of_stone: HashMap<u32, Vec<(i32, i32)>> = HashMap::new();
        for j in 0..region[1] {
            for i in 0..region[0] {
                let cell = [origin[0] + i, origin[1] + j, z];
                if labels[at(cell)] != EMPTY {
                    continue;
                }
                let label = match face.tile(i, j) {
                    FaceTile::Mortar => MORTAR,
                    FaceTile::Piece(key, colour) => id_of(&mut colours, (source, key.0, key.1), colour),
                    FaceTile::Cut(tile) => {
                        cuts.push((cell, 0, 1, tile));
                        CUT
                    }
                };
                labels[at(cell)] = label;
                if cobbles && label < CUT {
                    of_stone.entry(label).or_default().push((cell[0], cell[1]));
                }
            }
        }
        // (the face's stones as rectangles too, as the sides' are)
        let mut of_stone: Vec<(u32, Vec<(i32, i32)>)> = of_stone.into_iter().collect();
        of_stone.sort_unstable_by_key(|(label, _)| *label);
        for (label, cells) in of_stone {
            for [x0, x1, y0, y1] in rectangles(&cells, &[]) {
                let id = colours.len() as u32;
                colours.push(colours[label as usize]);
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        labels[at([x, y, z])] = id;
                    }
                }
            }
        }
    }
    // What is left: mortar on the outside, the core inside, the hollow empty
    let hollow_at = |c: [i32; 3]| hollow.is_some_and(|wall| (0..3).all(|k| c[k] >= lo[k] + wall && c[k] < hi[k] - wall));
    for z in lo[2]..hi[2] {
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let k = at([x, y, z]);
                if labels[k] == EMPTY && !hollow_at([x, y, z]) {
                    labels[k] = if z == lo[2] || z == hi[2] - 1 { MORTAR } else { CORE };
                }
            }
        }
    }
    emit(lo, hi, &labels, &colours, &cuts, sunk, bevel, cobbles, limit, bricks, shades);
    true
}

/// The ring of cells round a box's sides, a cell deep: `p` columns, from
/// the low corner along +x (the face looking -y), then +y, -x and -y.
struct Ring {
    lo: [i32; 3],
    hi: [i32; 3],
    p: i32,
    /// the column of each corner, and how many columns each side runs between two corners
    corners: [i32; 4],
    sides: [i32; 4],
}

impl Ring {
    fn new(lo: [i32; 3], hi: [i32; 3]) -> Ring {
        let (a, b) = (hi[0] - lo[0] - 1, hi[1] - lo[1] - 1);
        Ring { lo, hi, p: 2 * (a + b), corners: [0, a, a + b, 2 * a + b], sides: [a, b, a, b] }
    }

    /// Which side column `s` is on (the side it starts at a corner of).
    fn side(&self, s: i32) -> usize {
        let s = s.rem_euclid(self.p);
        (0..4).rev().find(|k| s >= self.corners[*k]).unwrap()
    }

    /// The cell (x, y) of column `s`.
    fn cell(&self, s: i32) -> (i32, i32) {
        let s = s.rem_euclid(self.p);
        let side = self.side(s);
        let d = s - self.corners[side];
        match side {
            0 => (self.lo[0] + d, self.lo[1]),
            1 => (self.hi[0] - 1, self.lo[1] + d),
            2 => (self.hi[0] - 1 - d, self.hi[1] - 1),
            _ => (self.lo[0], self.hi[1] - 1 - d),
        }
    }

    /// The axis column `s` runs along, and whether it runs the low way.
    fn along(&self, s: i32) -> (usize, bool) {
        match self.side(s) {
            0 => (0, false),
            1 => (1, false),
            2 => (0, true),
            _ => (1, true),
        }
    }

    /// The way into the box from column `s`'s side.
    fn inwards(&self, s: i32) -> (i32, i32) {
        match self.side(s) {
            0 => (0, 1),
            1 => (-1, 0),
            2 => (0, -1),
            _ => (1, 0),
        }
    }

    /// A corner strictly inside columns `a..=b` (counted round), as a column after `a`.
    fn corner_in(&self, a: i32, b: i32) -> Option<i32> {
        self.corners.iter().map(|c| a + (c - a).rem_euclid(self.p)).find(|c| *c > a && *c < b)
    }
}

/// The runs of one label round the ring, each its first and last column
/// (counted on from the first, past `p` where it runs round the end).
fn runs(ring: &Ring, label: impl Fn(i32) -> u32) -> Vec<(i32, i32, u32)> {
    // (from a column where the label changes, so that no run is cut where the count starts)
    let start = (0..ring.p).find(|s| label(*s) != label(s - 1)).unwrap_or(0);
    let mut out: Vec<(i32, i32, u32)> = Vec::new();
    for s in start..start + ring.p {
        let l = label(s);
        match out.last_mut() {
            Some(run) if run.2 == l && run.1 == s - 1 => run.1 = s,
            _ => out.push((s, s, l)),
        }
    }
    out
}

/// A tile turned as a face's axes run: mirrored along its first axis
/// (`u`) or its second (`v`) or both.
fn flip(tile: Tile, u: bool, v: bool) -> Tile {
    let t = if u { [tile[1], tile[0], tile[3], tile[2]] } else { tile };
    if v { [t[2], t[3], t[0], t[1]] } else { t }
}

/// A stone's cells as rectangles, each `[first column, last column, first
/// row, last row]`: first, for each of `corners` (columns) the stone has,
/// the rectangles round it, so that the stone's cells beside the corner on
/// either face are one brick with the corner's (one for each run of rows
/// where the stone has the same of the corner's two neighbours); then the
/// largest rectangle of the cells left, again and again until none is left.
///
/// Every brick is drawn outlined, so a stone reads as the rectangles it is
/// laid as. Laid row by row and joined where rows matched (as a face's tiles
/// are, see [`emit`]), a stone with sloping sides was a stack of slabs a cell
/// tall. The largest first leaves a stone one body with its sloping sides
/// as steps round it. The fewest rectangles of all is a harder problem than
/// a stone of fifty cells is worth (https://en.wikipedia.org/wiki/Polygon_partition),
/// and the largest first is close to it for a shape with no hollows.
///
/// A largest rectangle is found row by row, from the height of the cells
/// left standing over each column: for a stone of `w` columns and `h`
/// rows, `h * w * w` steps, a few thousand.
fn rectangles(cells: &[(i32, i32)], corners: &[i32]) -> Vec<[i32; 4]> {
    let (x0, x1, y0, y1) = cells.iter().fold((i32::MAX, i32::MIN, i32::MAX, i32::MIN), |(x0, x1, y0, y1), (x, y)| (x0.min(*x), x1.max(*x), y0.min(*y), y1.max(*y)));
    let (w, h) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
    let mut left = vec![false; w * h];
    for (x, y) in cells {
        left[(y - y0) as usize * w + (x - x0) as usize] = true;
    }
    let has = |left: &[bool], x: i32, y: i32| x >= x0 && x <= x1 && y >= y0 && y <= y1 && left[(y - y0) as usize * w + (x - x0) as usize];
    let mut out: Vec<[i32; 4]> = Vec::new();
    let mut take = |left: &mut [bool], r: [i32; 4]| {
        for y in r[2]..=r[3] {
            for x in r[0]..=r[1] {
                left[(y - y0) as usize * w + (x - x0) as usize] = false;
            }
        }
        out.push(r);
    };
    for &c in corners {
        // (rows alike in which of the corner's two neighbours the stone has, as one rectangle)
        let beside = |left: &[bool], y: i32| has(left, c, y).then(|| (has(left, c - 1, y), has(left, c + 1, y))).filter(|(l, r)| *l || *r);
        let mut y = y0;
        while y <= y1 {
            let Some((l, r)) = beside(&left, y) else {
                y += 1;
                continue;
            };
            let top = y;
            while y < y1 && beside(&left, y + 1) == Some((l, r)) {
                y += 1;
            }
            let (mut a, mut b) = (c - l as i32, c + r as i32);
            while l && (top..=y).all(|row| has(&left, a - 1, row)) {
                a -= 1;
            }
            while r && (top..=y).all(|row| has(&left, b + 1, row)) {
                b += 1;
            }
            take(&mut left, [a, b, top, y]);
            y += 1;
        }
    }
    let mut standing = vec![0usize; w];
    loop {
        // (area, and the rectangle; of two as large, the first found)
        let mut best = (0, [0; 4]);
        standing.fill(0);
        for j in 0..h {
            for i in 0..w {
                standing[i] = if left[j * w + i] { standing[i] + 1 } else { 0 };
            }
            for i in 0..w {
                let mut tall = usize::MAX;
                for k in i..w {
                    tall = tall.min(standing[k]);
                    if tall == 0 {
                        break;
                    }
                    if tall * (k - i + 1) > best.0 {
                        best = (tall * (k - i + 1), [x0 + i as i32, x0 + k as i32, y0 + (j + 1 - tall) as i32, y0 + j as i32]);
                    }
                }
            }
        }
        if best.0 == 0 {
            break;
        }
        take(&mut left, best.1);
    }
    out
}

/// Cobbles over a strip, the stones of [`Masonry`] fitted to it: a whole
/// number of rows down it, `rows`, with none above the first or below the
/// last, and a whole number of stones along it, `n`. With rows a stone
/// apart from the top running on past the bottom, and rows above the top,
/// the stones of a row beyond the strip were cut by its edge to slivers a
/// cell tall (as they are at the edge of a floor, which has no edge of its
/// own for its stones to fit).
///
/// A strip that closes on itself (`round`, the sides of a box) has a
/// multiple of three stones round it, so that the three-colouring of the
/// stones (see [`Masonry::shade`]) runs on round the end. One that does
/// not (a box's top or bottom) has stones to its two ends, and every other
/// row, being moved along by half a stone, a stone more, half a stone at
/// each end, as a wall has half bricks.
struct RingStones {
    wall: Masonry,
    round: bool,
    n: i64,
    apart: f64,
    rows: i64,
    deep: f64,
}

impl RingStones {
    /// The cobbles of `settings` over a strip `wide` columns along and
    /// `high` rows down, counted from the strip's first line: where there
    /// is mortar, the line of mortar half a tile before its first tile
    /// (see [`Masonry::own`]), to the line after its last.
    fn new(settings: &Mosaic, wide: i32, high: i32, round: bool) -> RingStones {
        let wall = Masonry::new(settings, true, [1, 1]);
        let n = if round { 3 * ((wide as f64 / (3.0 * wall.long)).round() as i64).max(1) } else { ((wide as f64 / wall.long).round() as i64).max(1) };
        let rows = ((high as f64 / wall.deep).round() as i64).max(1);
        RingStones { round, n, apart: wide as f64 / n as f64, rows, deep: high as f64 / rows as f64, wall }
    }

    fn shift(&self, row: i64) -> f64 {
        if row.rem_euclid(2) == 1 { (self.apart / 2.0).floor() } else { 0.0 }
    }

    /// Stone `j` of a row as numbered: counted round the strip.
    fn own(&self, j: i64) -> i64 {
        if self.round { j.rem_euclid(self.n) } else { j }
    }

    /// Stone (row, j)'s point, j counted on round the strip past `n`.
    fn point(&self, (row, j): (i64, i64)) -> DVec2 {
        let own = self.own(j);
        let w = &self.wall;
        let moved = DVec2::new((w.number(row, own, 1) - 0.5) * 0.8 * w.uneven[0], (w.number(row, own, 2) - 0.5) * 0.8 * w.uneven[1]);
        DVec2::new((j as f64 + 0.5 + moved.x) * self.apart - self.shift(row), (row as f64 + 0.5 + moved.y) * self.deep)
    }

    /// The stones that can be nearest a place or have a side of the
    /// nearest one, as [`Masonry::near`]: of the strip's own rows alone,
    /// and of a strip with ends, its own stones.
    fn near(&self, q: DVec2) -> impl Iterator<Item = (i64, i64)> + '_ {
        let row = (q.y / self.deep).floor() as i64;
        ((row - 2).max(0)..=(row + 2).min(self.rows - 1)).flat_map(move |row| {
            let j = ((q.x + self.shift(row)) / self.apart).floor() as i64;
            let (first, last) = if self.round { (i64::MIN, i64::MAX) } else { (0, self.n - 1 + (self.shift(row) > 0.0) as i64) };
            ((j - 2).max(first)..=(j + 2).min(last)).map(move |j| (row, j))
        })
    }

    /// The stone a place (in own measures) is nearest, as counted round.
    fn nearest(&self, q: DVec2) -> (i64, i64) {
        self.near(q).map(|s| (q.distance_squared(self.point(s)), s)).fold((f64::INFINITY, (0, 0)), |best, next| if next.0 < best.0 - 1e-9 { next } else { best }).1
    }

    /// The stone a place is part of, as its row and its number round the strip.
    fn piece(&self, p: DVec2) -> (i64, i64) {
        let (row, j) = self.nearest(p - DVec2::splat(self.wall.mortar / 2.0));
        (row, self.own(j))
    }

    /// The colour at a place: its stone's number, or the mortar's, 0.
    fn colour(&self, p: DVec2) -> u8 {
        let q = p - DVec2::splat(self.wall.mortar / 2.0);
        let piece = self.nearest(q);
        let own = self.point(piece);
        let inside = self.near(own).filter(|o| *o != piece).map(|o| {
            let other = self.point(o);
            (q.distance_squared(other) - q.distance_squared(own)) / (2.0 * own.distance(other)).max(1e-9)
        }).fold(f64::INFINITY, f64::min) - self.wall.mortar / 2.0;
        if inside > 1e-9 || self.wall.mortar == 0.0 {
            let (row, j) = (piece.0, self.own(piece.1));
            let along = 2 * j + (row.rem_euclid(2) == 0) as i64;
            1 + along.rem_euclid(3) as u8 + 3 * (self.wall.number(row, j, 3) < 0.5) as u8
        } else {
            0
        }
    }
}

/// A tile of the top or bottom face.
enum FaceTile {
    Mortar,
    /// a piece, as the face tells its pieces apart, and its colour
    Piece((i64, i64), u8),
    Cut(Tile),
}

/// The top or bottom face within its rim: a tile of mortar round it (where
/// there is mortar), and within that the pattern, bricks laid whole to its
/// edges (see [`Band`]) or cobblestone.
struct Face {
    region: [i32; 2],
    m: i32,
    band: Option<Band>,
    /// (bricks laid round, for both staggers: their first column)
    first: i32,
    /// (cobbles: fitted to the face within its tile of mortar, as the sides' are to the strip)
    stones: Option<RingStones>,
}

impl Face {
    fn new(settings: &Mosaic, cobbles: bool, region: [i32; 2], m: i32, long: i32, deep: i32, seed: u64) -> Face {
        let (across, up) = (settings.horizontal_stagger, settings.vertical_stagger);
        // (with both staggers a band laid to two edges cannot keep both rules at them, course after course: laid round, its seam at the edge)
        let round = across && up;
        let first = if round { m } else { 0 };
        let inner = [region[0] - m - first, region[1] - m];
        let mut face = Face { region, m, band: None, first, stones: None };
        if inner[0] < 2 * (m + 2) || inner[1] < 2 {
            return face;
        }
        if cobbles {
            face.stones = Some(RingStones::new(&Mosaic { seed, ..*settings }, inner[0], inner[1], false));
        } else {
            face.band = Some(Band::new(inner[0], inner[1], round, if round { &[0] } else { &[] }, long, deep, m, across, up, !across && !up, seed));
        }
        face
    }

    fn tile(&self, i: i32, j: i32) -> FaceTile {
        let (x, y) = (i - self.first, j);
        let w = self.region[0] - self.m - self.first;
        if x < 0 || x >= w || y >= self.region[1] - self.m {
            return FaceTile::Mortar;
        }
        if let Some(band) = &self.band {
            return match band.body(x, y) {
                Some(n) => FaceTile::Piece((n as i64, 0), band.shade(n)),
                None => FaceTile::Mortar,
            };
        }
        if let Some(wall) = &self.stones {
            // (a tile of mortar round the stones too, where there is mortar)
            if self.m > 0 && (x == 0 || y == 0) {
                return FaceTile::Mortar;
            }
            let tile = tile_at(&|a, b| wall.colour(DVec2::new(a, b)), x as f64, y as f64);
            if tile.contains(&ON_CUT) {
                return FaceTile::Cut(tile);
            }
            if tile[0] == 0 {
                return FaceTile::Mortar;
            }
            return FaceTile::Piece(wall.piece(DVec2::new(x as f64 + 0.5, y as f64 + 0.5)), tile[0]);
        }
        FaceTile::Mortar
    }
}

/// The bricks of a box whose every cell is labelled (see [`wrap_box`]):
/// each layer's cells of one label as rectangles, joined layer to layer
/// (see [`joined`]); the mortar on the outside in the ground colour, or
/// left out where it is sunk or at the foot of a bevel; the tiles cut in
/// two as two sloped bricks; and, bevelled, each brick's cells on the
/// outside shaped by its corners.
#[allow(clippy::too_many_arguments)]
fn emit(lo: [i32; 3], hi: [i32; 3], labels: &[u32], colours: &[u8], cuts: &Cuts, sunk: bool, bevel: bool, stack: bool, limit: i32, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) {
    let size = [0, 1, 2].map(|k| hi[k] - lo[k]);
    let inside = |c: [i32; 3]| (0..3).all(|k| c[k] >= lo[k] && c[k] < hi[k]);
    let label = |c: [i32; 3]| if inside(c) { labels[(((c[2] - lo[2]) * size[1] + (c[1] - lo[1])) * size[0] + (c[0] - lo[0])) as usize] } else { EMPTY };
    let outside = |c: [i32; 3]| (0..3).any(|k| c[k] == lo[k] || c[k] == hi[k] - 1);
    // (the mortar and the core are one ground where both are laid)
    const GROUND: u32 = u32::MAX - 4;
    let key = |c: [i32; 3]| -> Option<u32> {
        match label(c) {
            EMPTY | CUT => None,
            CORE => Some(GROUND),
            MORTAR => (!sunk && !bevel).then_some(GROUND),
            _ if bevel && outside(c) => None,
            n => Some(n),
        }
    };
    let mut laid: Vec<(CellBrick, u8)> = Vec::new();
    // `stack`: a piece's brick of one layer put on its brick of the layer
    // below where the two are alike, before `joined` joins bricks by colour
    // along each axis in turn, x first. Joined so, two rectangles of one
    // stone side by side in a layer became one slab, and a stone laid as
    // rectangles (see [`rectangles`]) was a stack of slabs again.
    let mut below: HashMap<(i32, i32, i32, i32, u32), usize> = HashMap::new();
    for z in lo[2]..hi[2] {
        let mut here: HashMap<(i32, i32, i32, i32, u32), usize> = HashMap::new();
        // rows of runs, each joined to the run below it where it is the same
        let mut open: Vec<(i32, i32, i32, i32, u32)> = Vec::new();
        for y in lo[1]..=hi[1] {
            let mut row: Vec<(i32, i32, u32)> = Vec::new();
            if y < hi[1] {
                for x in lo[0]..hi[0] {
                    if let Some(k) = key([x, y, z]) {
                        match row.last_mut() {
                            Some(run) if run.0 + run.1 == x && run.2 == k && run.1 < limit => run.1 += 1,
                            _ => row.push((x, 1, k)),
                        }
                    }
                }
            }
            let mut still = Vec::new();
            for (x, w, k) in row {
                match open.iter().position(|o| o.0 == x && o.2 == w && o.4 == k && o.1 + o.3 == y && o.3 < limit) {
                    Some(i) => {
                        let mut o = open.swap_remove(i);
                        o.3 += 1;
                        still.push(o);
                    }
                    None => still.push((x, y, w, 1, k)),
                }
            }
            for (x, y0, w, h, k) in open.drain(..) {
                if let Some(&i) = below.get(&(x, y0, w, h, k)).filter(|i| stack && k != GROUND && laid[**i].0.ext[2] < limit) {
                    laid[i].0.ext[2] += 1;
                    here.insert((x, y0, w, h, k), i);
                    continue;
                }
                let colour = if k == GROUND { 0 } else { colours[k as usize] };
                here.insert((x, y0, w, h, k), laid.len());
                laid.push((CellBrick { special: Special::NONE, mask: CUBE, min: [x, y0, z], ext: [w, h, 1] }, colour));
            }
            open = still;
        }
        below = here;
    }
    // the tiles cut in two: a sloped brick each half, the mortar's half as the mortar is
    for (cell, ua, va, tile) in cuts {
        let halves = if tile[1] == ON_CUT { [(0b0111u8, tile[0]), (0b1110, tile[3])] } else { [(0b1101, tile[2]), (0b1011, tile[1])] };
        for (mask4, colour) in halves {
            if colour == 0 && (sunk || bevel) {
                continue;
            }
            let mask = (0..8u8).fold(0u8, |m, c| m | (mask4 >> ((c >> ua & 1) | (c >> va & 1) << 1) & 1) << c);
            laid.push((CellBrick { special: Special::NONE, mask, min: *cell, ext: [1; 3] }, colour));
        }
    }
    // Bevelled: a brick's cell on the outside loses each of its corners
    // that is on the outside where another brick, or mortar, has a cell
    // on the outside too: the brick slopes down to every joint.
    if bevel {
        for z in lo[2]..hi[2] {
            for y in lo[1]..hi[1] {
                for x in lo[0]..hi[0] {
                    let c = [x, y, z];
                    let own = label(c);
                    if own >= CUT || !outside(c) {
                        continue;
                    }
                    let mut mask = 0u8;
                    for corner in 0..8u8 {
                        let p = [x + (corner & 1) as i32, y + (corner >> 1 & 1) as i32, z + (corner >> 2) as i32];
                        let on_face = (0..3).any(|k| p[k] == lo[k] || p[k] == hi[k]);
                        let joint = on_face && (0..8).any(|n: i32| {
                            let q = [p[0] - (n & 1), p[1] - (n >> 1 & 1), p[2] - (n >> 2)];
                            inside(q) && outside(q) && label(q) != own
                        });
                        if !joint {
                            mask |= 1 << corner;
                        }
                    }
                    if mask == CUBE || crate::shapes::shape_info(mask).is_some() {
                        laid.push((CellBrick { special: Special::NONE, mask, min: c, ext: [1; 3] }, colours[own as usize]));
                    }
                }
            }
        }
    }
    for (brick, colour) in joined(laid, limit) {
        bricks.push(brick);
        shades.push(colour);
    }
}
