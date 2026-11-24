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
/// corner). A stone at a corner is one stone round it: in each row, the
/// stone's cells on the two faces and the cells between them. Such a
/// block reaches into the box, and the core is what the blocks leave.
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
    let stones = cobbles.then(|| RingStones::new(&wall, ring.p));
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
        if cobbles {
            return 1;
        }
        runs(&ring, |s| labels[at([ring.cell(s).0, ring.cell(s).1, z])]).iter().filter(|r| r.2 < CUT).filter_map(|r| ring.corner_in(r.0, r.1).map(|c| (c - r.0 + 1).min(r.1 - c + 1))).fold(half, i32::max)
    };
    let (top_rim, bottom_rim) = (rim(hi[2] - 1), rim(lo[2]));
    for z in lo[2]..hi[2] {
        let row_runs = runs(&ring, |s| labels[at([ring.cell(s).0, ring.cell(s).1, z])]);
        for (a, b, label) in row_runs {
            if label >= CUT {
                continue;
            }
            let face_row = z == lo[2] || z == hi[2] - 1;
            let mut cells: Vec<[i32; 3]> = Vec::new();
            if ring.corner_in(a, b).is_some() {
                // (a stone's run at the top or bottom row stays on the faces, where the top or bottom face lies within it)
                if cobbles && face_row {
                    continue;
                }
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
    emit(lo, hi, &labels, &colours, &cuts, sunk, bevel, limit, bricks, shades);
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

/// Cobbles over a strip that closes on itself: the stones of [`Masonry`]
/// with a whole number of them round it, a multiple of three so that the
/// three-colouring of the stones (see [`Masonry::shade`]) runs on round
/// the end.
struct RingStones<'a> {
    wall: &'a Masonry,
    n: i64,
    apart: f64,
}

impl<'a> RingStones<'a> {
    fn new(wall: &'a Masonry, p: i32) -> RingStones<'a> {
        let n = 3 * ((p as f64 / (3.0 * wall.long)).round() as i64).max(1);
        RingStones { wall, n, apart: p as f64 / n as f64 }
    }

    fn shift(&self, row: i64) -> f64 {
        if row.rem_euclid(2) == 1 { (self.apart / 2.0).floor() } else { 0.0 }
    }

    /// Stone (row, j)'s point, j counted on round the strip past `n`.
    fn point(&self, (row, j): (i64, i64)) -> DVec2 {
        let own = j.rem_euclid(self.n);
        let w = self.wall;
        let moved = DVec2::new((w.number(row, own, 1) - 0.5) * 0.8 * w.uneven[0], (w.number(row, own, 2) - 0.5) * 0.8 * w.uneven[1]);
        DVec2::new((j as f64 + 0.5 + moved.x) * self.apart - self.shift(row), (row as f64 + 0.5 + moved.y) * w.deep)
    }

    fn near(&self, q: DVec2) -> impl Iterator<Item = (i64, i64)> + '_ {
        let row = (q.y / self.wall.deep).floor() as i64;
        (row - 2..=row + 2).flat_map(move |row| {
            let j = ((q.x + self.shift(row)) / self.apart).floor() as i64;
            (j - 2..=j + 2).map(move |j| (row, j))
        })
    }

    /// The stone a place (in own measures) is nearest, as counted round.
    fn nearest(&self, q: DVec2) -> (i64, i64) {
        self.near(q).map(|s| (q.distance_squared(self.point(s)), s)).fold((f64::INFINITY, (0, 0)), |best, next| if next.0 < best.0 - 1e-9 { next } else { best }).1
    }

    /// The stone a place is part of, as its row and its number round the strip.
    fn piece(&self, p: DVec2) -> (i64, i64) {
        let (row, j) = self.nearest(p - DVec2::splat(self.wall.mortar / 2.0));
        (row, j.rem_euclid(self.n))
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
            let (row, j) = (piece.0, piece.1.rem_euclid(self.n));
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
    wall: Option<Masonry>,
}

impl Face {
    fn new(settings: &Mosaic, cobbles: bool, region: [i32; 2], m: i32, long: i32, deep: i32, seed: u64) -> Face {
        let (across, up) = (settings.horizontal_stagger, settings.vertical_stagger);
        // (with both staggers a band laid to two edges cannot keep both rules at them, course after course: laid round, its seam at the edge)
        let round = across && up;
        let first = if round { m } else { 0 };
        let inner = [region[0] - m - first, region[1] - m];
        let mut face = Face { region, m, band: None, first, wall: None };
        if inner[0] < 2 * (m + 2) || inner[1] < 2 {
            return face;
        }
        if cobbles {
            face.wall = Some(Masonry::new(&Mosaic { seed, ..*settings }, true, [inner[0] as usize, inner[1] as usize]));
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
        if let Some(wall) = &self.wall {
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
fn emit(lo: [i32; 3], hi: [i32; 3], labels: &[u32], colours: &[u8], cuts: &Cuts, sunk: bool, bevel: bool, limit: i32, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) {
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
    for z in lo[2]..hi[2] {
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
                let colour = if k == GROUND { 0 } else { colours[k as usize] };
                laid.push((CellBrick { special: Special::NONE, mask: CUBE, min: [x, y0, z], ext: [w, h, 1] }, colour));
            }
            open = still;
        }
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
