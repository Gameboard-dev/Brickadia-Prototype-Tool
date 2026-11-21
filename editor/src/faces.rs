//! Which faces of each brick of the form being edited can be seen: six
//! bits a brick, worked out when a tile of it is laid out (see `bricks`),
//! so that the vertex shader can leave the others out and a brick with no
//! face to show is not given to the card at all.
//!
//! Step 0 of docs/plan/rendering.md found the card limited by the
//! triangles it is given, not by the pixels it fills: 34 million triangles
//! for the 1.57 million bricks of the Blades lawn 1000 by 800 took it 14 to
//! 15 ms, and most of them are the faces where one brick of the ground or
//! of a tree's wood touches the next. The bits' format, which the Vulkan
//! renderer reads as well, is in docs/plan/rendering.md, "Visible-face
//! bits": bit `2a` is the low end of axis `a`, bit `2a + 1` the high end,
//! in the axes of the brick's box on the lattice; a set bit is drawn.
//!
//! A face is hidden only when the faces of opaque corner-mask bricks on
//! the other side of its plane cover it wholly between them. Nothing else
//! is taken for cover: not a slope, a round, a composed or studded piece,
//! nor anything seen through (those are drawn in sets of their own and are
//! not among the bricks here). The test is exact, by rectangles on the
//! plane, and not by sampling cells: a cell grid of the large lawn would
//! be some 50 million face cells, and a brick's face can be any size.
//!
//! Where a brick is: in half cells, twice its cells plus its half step
//! (`tiles::Drawn`), so that a placed brick a unit off its cells meets its
//! neighbours where it is drawn.

use crate::tiles::Drawn;
use brickloft_core::shapes::{inside_shape, shape_info, CellBrick};
use std::sync::OnceLock;

/// Every face shown: what a brick is given when nothing is worked out.
pub const ALL: u8 = 0b11_1111;

/// The key in [`seen_bits`] of a box that covers nothing and is covered
/// by nothing: a piece of a brick drawn in parts, shown whole. One key for
/// them all, rather than one each, so that a layer kept a form at a time
/// (see `lib.rs`) needs no numbering across its forms.
pub const ALONE: u64 = u64::MAX;

/// The sides of its box `brick` fills wholly, as visible-face bits are
/// numbered: the sides it can hide a neighbour's face behind.
pub fn fills(brick: &CellBrick) -> u8 {
    // (a special piece is drawn from its own mesh, not by its mask, and is taken for cover nowhere; see the top of this file)
    if !brick.special.is_none() {
        return 0;
    }
    fill_table()[brick.mask as usize]
}

/// [`fills`] for each of the 256 masks, worked out once from the shapes
/// themselves (`brickloft_core::shapes::inside_shape`), so that what is
/// taken for cover is what the shape is and not a list kept beside it.
///
/// A side is filled when points a hair inside the box, near each of the
/// side's four corners and at its middle, are inside the shape. Every
/// shape's faces are polygons with their corners at the box's corners (or
/// two convex ones, for the inner corner, each of which does), so a face
/// through all four near-corners is the whole side. The point is set in
/// from the side by less than it is set in from the side's edges, so a
/// slope that meets the side along an edge at 45 degrees or steeper leaves
/// it inside.
fn fill_table() -> &'static [u8; 256] {
    static TABLE: OnceLock<[u8; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let (deep, edge) = (1e-4, 1e-2);
        let mut table = [0u8; 256];
        for mask in 0..=255u8 {
            let Some(info) = shape_info(mask) else { continue };
            for side in 0..6 {
                let (a, high) = (side / 2, side % 2 == 1);
                let filled = [[edge, edge], [edge, 1.0 - edge], [1.0 - edge, edge], [1.0 - edge, 1.0 - edge], [0.5, 0.5]].iter().all(|&[p, q]| {
                    let mut at = [0.0; 3];
                    at[a] = if high { 1.0 - deep } else { deep };
                    (at[(a + 1) % 3], at[(a + 2) % 3]) = (p, q);
                    inside_shape(info, at[0], at[1], at[2])
                });
                if filled {
                    table[mask as usize] |= 1 << side;
                }
            }
        }
        table
    })
}

/// A brick's box, in half cells: its low corner and its high one.
pub fn boxed((brick, _, half): &Drawn) -> ([i32; 3], [i32; 3]) {
    let low = [0, 1, 2].map(|k| 2 * brick.min[k] + half[k] as i32);
    (low, [0, 1, 2].map(|k| low[k] + 2 * brick.ext[k]))
}

/// One face that covers: where its plane is, and its span along the two
/// axes across it (low and high, in half cells), in the order its group
/// keeps them (see [`Group`]).
#[derive(Clone, Copy, Debug)]
struct Face {
    plane: i32,
    u: [i32; 2],
    v: [i32; 2],
}

/// The covering faces of one side of a set of bricks, all looking one way
/// along one axis, sorted by plane and then by where each starts. A face
/// that covers a point starts no further back than the longest face of the
/// group, which is how far back a search for it begins.
///
/// They are kept twice, sorted along each of the two axes across the plane
/// first ([`Way`]), and a search takes the way that steps through fewer
/// places a face could start: it steps through each along the first axis,
/// and finds where along the second by halving. Kept once, the side of a
/// lawn's soil column, a cell across and many cells tall, was searched a
/// step for every cell up it, and the bits of a tile of the lawn 300 by
/// 240 took 13 ms.
///
/// A few faces are far longer than the rest (a lawn's: most a cell across,
/// one in a thousand up to 32), and the longest would set how far back
/// every search begins: kept with the rest, the same tile took 33 ms. So
/// the faces are kept by their length, in classes ([`CLASSES`]), each
/// searched as far back as its own longest reaches.
#[derive(Default)]
struct Group {
    /// by class; way 0 is `u` the first axis after the group's own and `v` the second, way 1 the other way round
    classes: [[Way; 2]; 4],
}

/// A group's short faces sorted by plane, `u` and `v`, and the longest of them along `u` and along `v`.
#[derive(Default)]
struct Way {
    faces: Vec<Face>,
    reach: [i32; 2],
}

/// The longest a face of each class is along either axis across its plane,
/// in half cells (see [`Group`]): four cells, 16, 64, and any.
const CLASSES: [i32; 4] = [8, 32, 128, i32::MAX];

/// A face's class: the first whose longest it is no longer than.
fn class_of(b: [i32; 2], c: [i32; 2]) -> usize {
    let most = (b[1] - b[0]).max(c[1] - c[0]);
    CLASSES.iter().position(|&limit| most <= limit).unwrap_or(CLASSES.len() - 1)
}

/// The covering faces of one tile's bricks, by side, and the box round all
/// its bricks: what the bricks of this tile and of the tiles beside it are
/// tested against.
#[derive(Default)]
pub struct Index {
    /// group `2a` is the faces at the low end of axis `a`, which cover a neighbour's face at its high end; `2a + 1` the other way
    groups: [Group; 6],
    /// the box round every brick of the tile, covering or not, in half cells; low past high when it has none
    pub low: [i32; 3],
    pub high: [i32; 3],
}

impl Index {
    pub fn of(bricks: &[Drawn]) -> Index {
        Index::of_boxes(bricks.iter().map(|drawn| {
            let (lo, hi) = boxed(drawn);
            (lo, hi, fills(&drawn.0))
        }))
    }

    /// [`Index::of`] for boxes given as they are (see [`Boxed`]).
    pub fn of_boxes(boxes: impl Iterator<Item = Boxed>) -> Index {
        let (mut low, mut high) = ([i32::MAX; 3], [i32::MIN; 3]);
        let mut raw: [Vec<(i32, [i32; 2], [i32; 2])>; 6] = Default::default();
        for (lo, hi, fills) in boxes {
            for k in 0..3 {
                (low[k], high[k]) = (low[k].min(lo[k]), high[k].max(hi[k]));
            }
            for side in (0..6).filter(|side| fills >> side & 1 == 1) {
                let a = side / 2;
                let plane = if side % 2 == 1 { hi[a] } else { lo[a] };
                let (b, c) = ((a + 1) % 3, (a + 2) % 3);
                raw[side].push((plane, [lo[b], hi[b]], [lo[c], hi[c]]));
            }
        }
        // (the 48 sorts shared among the threads: they are most of the time it takes)
        let threads = brickloft_core::par::Threads::available();
        let mut ways = threads.map(48, 1, |n| {
            let (g, class, turned) = (n / 8, n / 2 % 4, n % 2 == 1);
            let mut faces: Vec<Face> = raw[g].iter().filter(|(_, b, c)| class_of(*b, *c) == class).map(|&(plane, b, c)| if turned { Face { plane, u: c, v: b } } else { Face { plane, u: b, v: c } }).collect();
            faces.sort_unstable_by_key(|f| (f.plane, f.u[0], f.v[0]));
            let reach = faces.iter().fold([0, 0], |r, f| [r[0].max(f.u[1] - f.u[0]), r[1].max(f.v[1] - f.v[0])]);
            Way { faces, reach }
        })
        .into_iter();
        let groups = [(); 6].map(|_| Group { classes: [(); 4].map(|_| [(); 2].map(|_| ways.next().expect("eight ways a group"))) });
        Index { groups, low, high }
    }

    /// The index of a tile whose bricks `gone` went and `came` came, made
    /// from this one in place and not from every brick again: each way's
    /// faces are already sorted, so the changes are sorted alone and
    /// merged in, one pass a way, where `of_boxes` sorts every face again.
    /// A touch of the brush changes a few hundred of a tile's 16,000
    /// bricks, and a tile of the lawn 300 by 240 took some 7 ms to index
    /// again whole (docs/performance.md, "Touch to screen with the bits
    /// on").
    ///
    /// The box round the tile and each way's reach grow with what came
    /// and do not shrink with what went: a box too large tests a few more
    /// tiles, and a reach too long starts a search further back, both
    /// right, only slower; a tile indexed again whole has them exact.
    pub fn update(&mut self, gone: &[Boxed], came: &[Boxed]) {
        let faces = |boxes: &[Boxed]| {
            let mut raw: [Vec<(i32, [i32; 2], [i32; 2])>; 6] = Default::default();
            for &(lo, hi, fills) in boxes {
                for side in (0..6).filter(|side| fills >> side & 1 == 1) {
                    let a = side / 2;
                    let (b, c) = ((a + 1) % 3, (a + 2) % 3);
                    raw[side].push((if side % 2 == 1 { hi[a] } else { lo[a] }, [lo[b], hi[b]], [lo[c], hi[c]]));
                }
            }
            raw
        };
        for (lo, hi, _) in came {
            for k in 0..3 {
                (self.low[k], self.high[k]) = (self.low[k].min(lo[k]), self.high[k].max(hi[k]));
            }
        }
        let (gone, came) = (faces(gone), faces(came));
        let key = |f: &Face| (f.plane, f.u[0], f.v[0], f.u[1], f.v[1]);
        for g in 0..6 {
            if gone[g].is_empty() && came[g].is_empty() {
                continue;
            }
            for class in 0..CLASSES.len() {
                for turned in [false, true] {
                    let pick = |raw: &[(i32, [i32; 2], [i32; 2])]| {
                        let mut out: Vec<Face> = raw.iter().filter(|(_, b, c)| class_of(*b, *c) == class).map(|&(plane, b, c)| if turned { Face { plane, u: c, v: b } } else { Face { plane, u: b, v: c } }).collect();
                        out.sort_unstable_by_key(key);
                        out
                    };
                    let (out, add) = (pick(&gone[g]), pick(&came[g]));
                    if out.is_empty() && add.is_empty() {
                        continue;
                    }
                    let way = &mut self.groups[g].classes[class][turned as usize];
                    // (one pass: each face kept unless it is the next of those gone, the faces come put in where they sort)
                    let mut merged = Vec::with_capacity(way.faces.len() + add.len());
                    let (mut o, mut a) = (0, 0);
                    let mut taken = vec![false; out.len()];
                    for f in way.faces.iter() {
                        let order = (f.plane, f.u[0], f.v[0]);
                        while a < add.len() && (add[a].plane, add[a].u[0], add[a].v[0]) < order {
                            merged.push(add[a]);
                            a += 1;
                        }
                        while o < out.len() && (out[o].plane, out[o].u[0], out[o].v[0]) < order {
                            o += 1;
                        }
                        // (faces that start at one place are sorted no further: the one gone is looked for among them)
                        match (o..out.len()).take_while(|&n| (out[n].plane, out[n].u[0], out[n].v[0]) == order).find(|&n| !taken[n] && out[n].u[1] == f.u[1] && out[n].v[1] == f.v[1]) {
                            Some(n) => taken[n] = true,
                            None => merged.push(*f),
                        }
                    }
                    merged.extend_from_slice(&add[a..]);
                    for f in &add {
                        way.reach = [way.reach[0].max(f.u[1] - f.u[0]), way.reach[1].max(f.v[1] - f.v[0])];
                    }
                    way.faces = merged;
                }
            }
        }
    }

    /// Whether this tile's box and the box from `low` to `high` meet,
    /// touching included: whether a brick of one can hide a face of the
    /// other.
    pub fn meets(&self, low: [i32; 3], high: [i32; 3]) -> bool {
        (0..3).all(|k| self.low[k] <= high[k] && low[k] <= self.high[k])
    }

    /// The parts of the face rectangle `b` by `c` (spans along the two axes
    /// after `a`, the group's axis) on `plane` that faces of `group` cover,
    /// each clipped to it, put into `found` as spans along `b` and `c`.
    /// True as soon as one covers the whole.
    fn covering(&self, group: usize, plane: i32, b: [i32; 2], c: [i32; 2], found: &mut Vec<([i32; 2], [i32; 2])>) -> bool {
        self.groups[group].classes.iter().any(|ways| Index::covering_in(ways, plane, b, c, found))
    }

    /// [`Index::covering`] among the faces of one class.
    fn covering_in(ways: &[Way; 2], plane: i32, b: [i32; 2], c: [i32; 2], found: &mut Vec<([i32; 2], [i32; 2])>) -> bool {
        if ways[0].faces.is_empty() {
            return false;
        }
        // (the way that steps through fewer starts: the face's length along its first axis and as far back as a face there reaches)
        let swap = c[1] - c[0] + ways[1].reach[0] < b[1] - b[0] + ways[0].reach[0];
        let way = &ways[swap as usize];
        let (u, v) = if swap { (c, b) } else { (b, c) };
        let on = {
            let from = way.faces.partition_point(|f| f.plane < plane);
            let to = from + way.faces[from..].partition_point(|f| f.plane <= plane);
            &way.faces[from..to]
        };
        // (each start along u from as far back as the longest face reaches; along v the same, by halving)
        let mut i = on.partition_point(|f| f.u[0] <= u[0] - way.reach[0]);
        while i < on.len() && on[i].u[0] < u[1] {
            let start = on[i].u[0];
            let end = i + on[i..].partition_point(|f| f.u[0] == start);
            let mut j = i + on[i..end].partition_point(|f| f.v[0] <= v[0] - way.reach[1]);
            while j < end && on[j].v[0] < v[1] {
                let f = on[j];
                if f.u[1] > u[0] && f.v[1] > v[0] {
                    let (cu, cv) = ([f.u[0].max(u[0]), f.u[1].min(u[1])], [f.v[0].max(v[0]), f.v[1].min(v[1])]);
                    if cu == u && cv == v {
                        return true;
                    }
                    found.push(if swap { (cv, cu) } else { (cu, cv) });
                }
                j += 1;
            }
            i = end;
        }
        false
    }
}

/// Whether the rectangle `b` by `c` is wholly covered by `parts`, each
/// already clipped to it. Covering faces on one side of one plane cannot
/// overlap unless their bricks do, so their areas adding up to the whole
/// is the test; and since a form of bricks placed by hand may have bricks
/// that overlap, a few parts are tested exactly, cell by cell of the
/// lattice their own edges make.
fn whole(b: [i32; 2], c: [i32; 2], parts: &[([i32; 2], [i32; 2])]) -> bool {
    let area = |(b, c): &([i32; 2], [i32; 2])| (b[1] - b[0]) as i64 * (c[1] - c[0]) as i64;
    let sum: i64 = parts.iter().map(area).sum();
    if sum < area(&(b, c)) {
        return false;
    }
    if parts.len() > 12 {
        return sum == area(&(b, c));
    }
    let edges = |pick: fn(&([i32; 2], [i32; 2])) -> [i32; 2], all: [i32; 2]| {
        let mut e: Vec<i32> = parts.iter().flat_map(|p| pick(p)).chain(all).collect();
        e.sort_unstable();
        e.dedup();
        e
    };
    let (eb, ec) = (edges(|p| p.0, b), edges(|p| p.1, c));
    eb.windows(2).all(|x| ec.windows(2).all(|y| parts.iter().any(|(pb, pc)| pb[0] <= x[0] && x[1] <= pb[1] && pc[0] <= y[0] && y[1] <= pc[1])))
}

/// The visible-face bits of `drawn`, against the covering faces of the
/// tiles `near` (its own among them).
pub fn bits_of(drawn: &Drawn, near: &[&Index], found: &mut Vec<([i32; 2], [i32; 2])>) -> u8 {
    let (lo, hi) = boxed(drawn);
    bits_of_box(lo, hi, near, found)
}

/// [`bits_of`] for the box from `lo` to `hi`, in half cells.
fn bits_of_box(lo: [i32; 3], hi: [i32; 3], near: &[&Index], found: &mut Vec<([i32; 2], [i32; 2])>) -> u8 {
    let mut bits = 0;
    for side in 0..6 {
        let (a, high) = (side / 2, side % 2 == 1);
        let plane = if high { hi[a] } else { lo[a] };
        let (b, c) = ((a + 1) % 3, (a + 2) % 3);
        let (sb, sc) = ([lo[b], hi[b]], [lo[c], hi[c]]);
        // (a face at the high end is covered by faces at the low end of the bricks past it, and the other way)
        let group = 2 * a + !high as usize;
        found.clear();
        let mut covered = false;
        for index in near {
            let (mut at_lo, mut at_hi) = (lo, hi);
            (at_lo[a], at_hi[a]) = (plane, plane);
            if index.meets(at_lo, at_hi) && index.covering(group, plane, sb, sc, found) {
                covered = true;
                break;
            }
        }
        if !covered && !(!found.is_empty() && whole(sb, sc, found)) {
            bits |= 1 << side;
        }
    }
    bits
}

/// The visible-face bits of bricks seen through: a face is hidden where
/// bricks of the same colour and alpha cover it wholly, both sides of a
/// face they share, so a block of one glass shows its outer surfaces only
/// and is not darkened by every brick inside it (the user, 2026-11-21:
/// "if there is a transparent brick immediately behind the first, but of
/// the exact same colour, then for all intents and purposes that inside
/// face is hidden"). A face between two colours, or two alphas, stays, so
/// each pane of a stack still lays its colour on what is behind.
///
/// Each box comes with a `key`: only boxes of one key cover each other.
/// The caller keys by colour and alpha, and by form where a form's grid
/// is turned (its lattice is not the others'). Opaque bricks are not
/// here, so a brick seen through never hides theirs. Partial shapes cover
/// only with the sides they fill wholly ([`fills`]), as solid bricks do.
///
/// Worked out for a whole layer at each change of it, an index a colour:
/// the lawn 300 by 240 made see-through, 72,000 bricks, is measured in
/// docs/performance.md ("See-through faces and layers").
pub fn seen_bits(boxes: &[(Boxed, u64)]) -> Vec<u8> {
    let mut keys: std::collections::HashMap<u64, Vec<usize>> = std::collections::HashMap::new();
    for (n, (_, key)) in boxes.iter().enumerate().filter(|(_, (_, key))| *key != ALONE) {
        keys.entry(*key).or_default().push(n);
    }
    let mut out = vec![ALL; boxes.len()];
    for list in keys.values() {
        // (a brick alone in its colour has nothing to hide behind)
        if list.len() < 2 {
            continue;
        }
        let index = Index::of_boxes(list.iter().map(|&n| boxes[n].0));
        let parts = brickloft_core::par::Threads::available().map_ranges(list.len(), 2_000, |range| {
            let mut found = Vec::new();
            list[range].iter().map(|&n| bits_of_box(boxes[n].0 .0, boxes[n].0 .1, &[&index], &mut found)).collect::<Vec<u8>>()
        });
        for (&n, bits) in list.iter().zip(parts.concat()) {
            out[n] = bits;
        }
    }
    out
}

/// A box as the covering faces take it: its low and high corners in half
/// cells, and the sides of it that are filled wholly (see [`fills`]).
pub type Boxed = ([i32; 3], [i32; 3], u8);

/// [`bits_of`] for every brick of a tile, shared among the threads: a
/// tile is some 16,000 bricks (`tiles::EACH`) and six searches a brick.
pub fn bits(bricks: &[Drawn], near: &[&Index]) -> Vec<u8> {
    let parts = brickloft_core::par::Threads::available().map_ranges(bricks.len(), 2_000, |range| {
        let mut found = Vec::new();
        bricks[range].iter().map(|d| bits_of(d, near, &mut found)).collect::<Vec<u8>>()
    });
    parts.concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickloft_core::shapes::{Special, CUBE};

    fn brick(mask: u8, min: [i32; 3], ext: [i32; 3]) -> Drawn {
        (CellBrick { mask, special: Special::NONE, min, ext }, [200, 200, 200], [false; 3])
    }

    fn bits_all(bricks: &[Drawn]) -> Vec<u8> {
        let index = Index::of(bricks);
        bits(bricks, &[&index])
    }

    /// What each kind of shape fills, from the shapes themselves.
    #[test]
    fn the_sides_each_shape_fills() {
        // (bit 2a the low end of axis a: a ramp fills its two upright backs, a cut cube and an inner corner the three low sides, a hip its base)
        assert_eq!([CUBE, 0x77, 0x17, 0x7f, 0x07, 0x1f].map(|mask| fill_table()[mask as usize]), [ALL, 0b000101, 0, 0b010101, 0b010101, 0b010000]);
    }

    /// Two glass cubes of one colour side by side hide the faces they
    /// share; of two colours, or two alphas, they keep them. A third box
    /// of the first colour keyed apart (another form's turned grid) hides
    /// nothing of theirs.
    #[test]
    fn same_glass_side_by_side_hides_the_faces_it_shares() {
        let cube = |x: i32| -> Boxed { ([2 * x, 0, 0], [2 * x + 2, 2, 2], ALL) };
        let red = u64::from_le_bytes([200, 30, 30, 65, 0, 0, 0, 0]);
        let (green, redder) = (u64::from_le_bytes([30, 200, 30, 65, 0, 0, 0, 0]), u64::from_le_bytes([200, 30, 30, 105, 0, 0, 0, 0]));
        // (bit 0 the low end of x, bit 1 the high end)
        assert_eq!(seen_bits(&[(cube(0), red), (cube(1), red)]), [ALL & !0b10, ALL & !0b01]);
        assert_eq!(seen_bits(&[(cube(0), red), (cube(1), green)]), [ALL, ALL]);
        assert_eq!(seen_bits(&[(cube(0), red), (cube(1), redder)]), [ALL, ALL]);
        assert_eq!(seen_bits(&[(cube(0), red), (cube(1), red | 1 << 40)]), [ALL, ALL]);
        // (a wedge's slope covers nothing; its upright back does)
        let wedge = |x: i32| -> Boxed { ([2 * x, 0, 0], [2 * x + 2, 2, 2], fill_table()[0x77]) };
        assert_eq!(seen_bits(&[(cube(0), red), (wedge(1), red)])[0], ALL & !0b10);
        assert_eq!(seen_bits(&[(wedge(0), red), (cube(1), red)])[1], ALL);
    }

    /// A cube in the middle of a 3 by 3 by 3 block shows nothing, and is
    /// not drawn; a corner of the block shows its three outer faces.
    #[test]
    fn a_buried_cube_shows_nothing() {
        let block: Vec<Drawn> = (0..27).map(|n| brick(CUBE, [n % 3, n / 3 % 3, n / 9], [1; 3])).collect();
        let bits = bits_all(&block);
        assert_eq!(bits[13], 0);
        assert_eq!(bits[0], 0b010101);
        assert_eq!(bits[26], 0b101010);
    }

    /// A wedge's slope beside a cube hides none of the cube's face; the
    /// wedge's upright back against a cube is hidden, and hides the cube's.
    #[test]
    fn a_wedge_hides_only_with_its_whole_sides() {
        // a ramp missing its edge at high x and high y, so filling its low-x side; a cube to its high x and one to its low x
        let bricks = [brick(0x77, [0, 0, 0], [1, 1, 1]), brick(CUBE, [1, 0, 0], [1, 1, 1]), brick(CUBE, [-1, 0, 0], [1, 1, 1])];
        let bits = bits_all(&bricks);
        // the cube past the slope keeps its low-x face; the cube behind the back loses its high-x face, and the wedge its low-x one
        assert!(bits[1] & 1 == 1 && bits[2] & 2 == 0 && bits[0] & 1 == 0, "{bits:?}");
        // (the wedge's own high-x bit may be clear: its slope meets that side in an edge, and no face of its mesh lies there to hide)
    }

    /// A tall brick beside two short ones stacked is covered by them
    /// together, and not by one; with a gap it shows.
    #[test]
    fn a_face_covered_by_two_is_hidden() {
        let pair = [brick(CUBE, [0, 0, 0], [1, 1, 2]), brick(CUBE, [1, 0, 0], [1, 1, 1]), brick(CUBE, [1, 0, 1], [1, 1, 1])];
        assert_eq!(bits_all(&pair)[0] & 2, 0);
        let gap = [brick(CUBE, [0, 0, 0], [1, 1, 3]), brick(CUBE, [1, 0, 0], [1, 1, 1]), brick(CUBE, [1, 0, 2], [1, 1, 1])];
        assert_eq!(bits_all(&gap)[0] & 2, 2);
        // a larger neighbour that starts further back covers it too
        let big = [brick(CUBE, [0, 3, 2], [1, 1, 1]), brick(CUBE, [1, 0, 0], [1, 8, 8])];
        assert_eq!(bits_all(&big)[0] & 2, 0);
    }

    /// Faces between the bricks of two tiles are found across the tiles.
    #[test]
    fn neighbours_in_another_tile_cover() {
        let (a, b) = (vec![brick(CUBE, [0, 0, 0], [1, 1, 1])], vec![brick(CUBE, [1, 0, 0], [1, 1, 1])]);
        let (ia, ib) = (Index::of(&a), Index::of(&b));
        assert_eq!(bits(&a, &[&ia, &ib])[0], ALL & !2);
        assert_eq!(bits(&a, &[&ia])[0], ALL);
    }

    /// An index changed in place finds what one made afresh finds: a block
    /// dug into and built onto, its bits against each the same.
    #[test]
    fn an_index_changed_in_place_is_one_made_again() {
        let boxed_all = |bricks: &[Drawn]| bricks.iter().map(|d| { let (lo, hi) = boxed(d); (lo, hi, fills(&d.0)) }).collect::<Vec<Boxed>>();
        let mut block: Vec<Drawn> = (0..6 * 6 * 4).map(|n| brick(CUBE, [n % 6, n / 6 % 6, n / 36], [1; 3])).collect();
        block.push(brick(CUBE, [0, 0, 4], [6, 1, 1]));
        let mut index = Index::of(&block);
        for (dig, add) in [([2, 2, 3], brick(CUBE, [2, 2, 5], [1, 1, 1])), ([2, 3, 3], brick(CUBE, [0, 1, 4], [3, 1, 1])), ([0, 0, 0], brick(0x77, [3, 3, 4], [1, 1, 1]))] {
            let gone: Vec<Drawn> = block.iter().copied().filter(|b| b.0.min == dig).collect();
            block.retain(|b| b.0.min != dig);
            block.push(add);
            index.update(&boxed_all(&gone), &boxed_all(&[add]));
            assert_eq!(bits(&block, &[&index]), bits_all(&block), "after digging {dig:?}");
        }
    }

    /// A placed brick half a cell off is beside nothing whose face meets its own.
    #[test]
    fn a_brick_half_a_cell_off_is_not_covered_by_its_cells_neighbour() {
        let mut off = brick(CUBE, [0, 0, 0], [1, 1, 1]);
        off.2 = [false, true, false];
        let bricks = [off, brick(CUBE, [1, 0, 0], [1, 1, 1])];
        assert_eq!(bits_all(&bricks)[0] & 2, 2);
    }

    /// A round, studded or composed piece covers nothing.
    #[test]
    fn special_pieces_cover_nothing() {
        let mut stud = brick(CUBE, [0, 0, 0], [1, 1, 1]);
        stud.0.special = Special::new(brickloft_core::special::Piece::Studded, brickloft_core::shapes::UPRIGHT);
        let bricks = [stud, brick(CUBE, [0, 0, 1], [1, 1, 1])];
        let bits = bits_all(&bricks);
        // the plate above keeps its underside; the studded plate's top is hidden by the plate (a stud is a mark, not raised)
        assert!(bits[1] & 0b010000 != 0 && bits[0] & 0b100000 == 0, "{bits:?}");
    }

    /// Not a test: how long the bits take for each tile of a lawn and of a
    /// large oak, and how many faces and bricks they leave out. Run by name
    /// with `--release -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn how_long_the_bits_take() {
        use brickloft_core::spec::{build, Form, Spec};
        use brickloft_core::DVec3;
        let blades = Spec { form: Form::Landscape, points: vec![DVec3::new(-149.5, -119.5, 0.5), DVec3::new(150.5, -119.5, 0.5), DVec3::new(150.5, 120.5, 0.5), DVec3::new(-149.5, 120.5, 0.5)], closed: true, ..Spec::default() };
        let oak = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 124.0, rise: Some(220.0), ..Spec::default() };
        for (name, spec) in [("lawn 300 by 240", blades), ("oak 2x", oak)] {
            let built = build(&spec).unwrap();
            let bricks: Vec<Drawn> = built.bricks.iter().map(|b| (*b, [100, 100, 100], [false; 3])).collect();
            let mut tiles = crate::tiles::Tiles::default();
            tiles.take(bricks.iter().copied());
            let keys: Vec<_> = tiles.keys().copied().collect();
            let at = std::time::Instant::now();
            let indexes: Vec<Index> = keys.iter().map(|k| Index::of(tiles.of(k))).collect();
            let indexing = at.elapsed();
            let at = std::time::Instant::now();
            let (mut faces, mut shown, mut gone) = (0usize, 0usize, 0usize);
            for (k, index) in keys.iter().zip(&indexes) {
                let near: Vec<&Index> = indexes.iter().filter(|o| o.meets(index.low, index.high)).collect();
                for b in bits(tiles.of(k), &near) {
                    faces += 6;
                    shown += b.count_ones() as usize;
                    gone += (b == 0) as usize;
                }
            }
            println!("{name}: {} bricks in {} tiles; indexing {:?}, bits {:?}; faces shown {} of {} ({:.0}%), bricks left out {} ({:.0}%)", bricks.len(), keys.len(), indexing, at.elapsed(), shown, faces, 100.0 * shown as f64 / faces as f64, gone, 100.0 * gone as f64 / bricks.len() as f64);
        }
    }
}
