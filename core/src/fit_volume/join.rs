//! Alike neighbouring bricks joined into one, whichever fitter laid them.
//!
//! Each fitter joins what it lays: `merge` the whole cells of a volume into
//! boxes, `stretch_ramps` its ramps along their prism axes, the outline
//! fitters each piece through a band's depth. What lies between their
//! passes is left in pieces: a box cut short where the volume's grid ends,
//! the boxes a pattern or a plant's colours laid apart from the rest, a
//! row of ramps laid by one pass beside a ramp laid by another.
//!
//! This is the last pass of every fitted build (`spec::build_at`). Two
//! bricks are joined only where the one brick fills exactly what the two
//! did: the same shape the same way round, of the same colour number, side
//! by side along an axis the shape is the same all along, with the same
//! face where they meet. A box is the same along every axis; a ramp along
//! its prism axis, the edge its slope runs beside. No other shape is the
//! same all along any axis, since every other one narrows. So the solid is
//! unchanged cell for cell (`occupied`, and `core/tests/same_shape.rs`).
//!
//! Along each axis in turn, the bricks that could join are sorted by what
//! must match and then by where they start, and each run of them end to end
//! becomes one brick, up to `longest` cells. A run is joined whole, from its
//! low end, so a form that is its own mirror image is still joined as one.
//! The three axes are joined twice over, since a row joined along one axis
//! may then match its neighbour along another; an axis is passed over the
//! second time if nothing was joined since it was last joined along, which
//! would find nothing (each run already reaches as far as it can).
//!
//! Only the bricks of a kind with two of them end to end are sorted (see
//! the step below), and what is sorted is a copy of each brick's key,
//! packed into three whole numbers in the same order, beside its index:
//! comparing two is three comparisons of numbers in a contiguous list. The
//! first version sorted the indices of every box and ramp and looked each
//! brick's key up afresh at every comparison: a wall of bookcases (3,819
//! bricks, laid in 0.14 ms) was joined in 1.4 ms, and is now in 0.13 ms
//! (docs/performance.md, "Alike bricks joined"). The bricks are the same,
//! brick for brick and in the same order
//! (`the_same_bricks_as_the_first_version`).

use crate::shapes::{shape_info, CellBrick, Kind, CUBE};

/// A brick's place in the sort along one axis: its shape, colour number,
/// place and size across the axis, and start along it, each a whole number
/// with its order kept (a signed one with its sign bit flipped), packed so
/// that comparing `key` compares those in turn; then its index, which
/// orders only bricks that are the same in all of those (lying on each
/// other, as no fitter lays them), and its length along the axis.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    /// shape and colour number, place across (u, then v), size across (u, then v), start along
    key: [u64; 3],
    index: u32,
    length: i32,
}

/// `x` as a whole number of the same order from 0 up.
fn ordered(x: i32) -> u64 {
    (x as u32 ^ 0x8000_0000) as u64
}

/// A brick's kind along an axis (its shape, colour number, and place and
/// size across, `u` and `v`) mixed into 64 bits by multiplying by odd
/// constants, whose top bits are a slot (multiplicative hashing: Knuth, The
/// Art of Computer Programming, vol. 3, section 6.4).
fn kind_of(b: &CellBrick, shade: u8, u: usize, v: usize) -> u64 {
    let w0 = (b.mask as u64) << 40 | (shade as u64) << 32 | ordered(b.min[u]);
    let w1 = ordered(b.min[v]) << 32 | ordered(b.ext[u]);
    // (three products apart, not one after another, so that they are worked out at once)
    w0.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ w1.wrapping_mul(0xc2b2_ae3d_27d4_eb4f) ^ ordered(b.ext[v]).wrapping_mul(0x1656_67b1_9e37_79f9)
}

/// The slot among `1 << bits` of a brick of `kind` (see `kind_of`) starting
/// or ending at `place` along the axis.
fn place(kind: u64, place: i32, bits: u32) -> usize {
    ((kind ^ ordered(place)).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - bits)) as usize
}

/// The axes a brick may be joined along, a bit each: a ramp's prism axis,
/// or every axis for a box; none for a brick of any other shape or a
/// curved one, which no pass joins.
fn axes(b: &CellBrick) -> u8 {
    if !b.special.is_none() {
        return 0;
    }
    if b.mask == CUBE {
        return 0b111;
    }
    match shape_info(b.mask) {
        Some(s) if s.kind == Kind::Ramp => 1 << s.axis,
        _ => 0,
    }
}

/// Join alike neighbours among `bricks` (with `shades`, one colour number
/// each, or none at all) into bricks of up to `longest` cells. Returns how
/// many bricks fewer there are.
pub(crate) fn join_alike(bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>, longest: i32) -> usize {
    let before = bricks.len();
    let coloured = !shades.is_empty();
    debug_assert!(!coloured || shades.len() == bricks.len(), "a colour number for every brick or none");
    // (a shape does not change as bricks are joined, so each brick's axes are found once and kept beside it)
    let mut along: Vec<u8> = bricks.iter().map(axes).collect();
    let mut sorted: Vec<Entry> = Vec::new();
    let mut gone: Vec<bool> = Vec::new();
    let (mut ends, mut live, mut kinds): (Vec<u64>, Vec<u64>, Vec<(u32, u64)>) = Default::default();
    // the step each axis was last joined along at, and the last step that joined anything
    let (mut joined_at, mut changed_at): ([Option<usize>; 3], Option<usize>) = ([None; 3], None);
    for step in 0..6 {
        let axis = step % 3;
        if joined_at[axis].is_some_and(|at| changed_at.is_none_or(|c| c < at)) {
            continue;
        }
        joined_at[axis] = Some(step);
        let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
        // Only the bricks of a kind (shape, colour number, place and size
        // across) with two of them end to end are sorted, which in most
        // builds is a few: a wall of bookcases has none, and sorting all of
        // its 3,819 boxes three times took ten times as long as laying them.
        // A kind is kept whole or left out whole, so the sorted list is the
        // full one less whole kinds, and its runs are the same. Which kinds
        // is found with two tables of bits: each brick marks where it ends
        // in one; a brick that starts at a mark marks its kind in the other.
        // A bit is a slot of a kind (`kind_of`) or of a kind's end (`place`);
        // two that share one only keep a few kinds more than need be.
        let bits = (bricks.len() * 32).next_power_of_two().trailing_zeros().max(6);
        for table in [&mut ends, &mut live] {
            table.clear();
            table.resize(1 << (bits - 6), 0);
        }
        let set = |table: &mut [u64], slot: usize| table[slot >> 6] |= 1 << (slot & 63);
        let has = |table: &[u64], slot: usize| table[slot >> 6] >> (slot & 63) & 1 != 0;
        // (an `Entry`'s key but for its start along)
        let across = |i: usize, b: &CellBrick| {
            let shade = if coloured { shades[i] } else { 0 };
            [(b.mask as u64) << 40 | (shade as u64) << 32 | ordered(b.min[u]), ordered(b.min[v]) << 32 | ordered(b.ext[u]), ordered(b.ext[v]) << 32]
        };
        kinds.clear();
        kinds.reserve(bricks.len());
        for (i, (b, &axes)) in bricks.iter().zip(&along).enumerate() {
            if axes >> axis & 1 != 0 {
                let shade = if coloured { shades[i] } else { 0 };
                let kind = kind_of(b, shade, u, v);
                set(&mut ends, place(kind, b.min[axis].wrapping_add(b.ext[axis]), bits));
                kinds.push((i as u32, kind));
            }
        }
        if kinds.len() < 2 {
            continue;
        }
        for &(i, kind) in &kinds {
            if has(&ends, place(kind, bricks[i as usize].min[axis], bits)) {
                set(&mut live, (kind >> (64 - bits)) as usize);
            }
        }
        sorted.clear();
        for &(i, kind) in &kinds {
            if has(&live, (kind >> (64 - bits)) as usize) {
                let b = &bricks[i as usize];
                let [k0, k1, k2] = across(i as usize, b);
                sorted.push(Entry { key: [k0, k1, k2 | ordered(b.min[axis])], index: i, length: b.ext[axis] });
            }
        }
        if sorted.len() < 2 {
            continue;
        }
        let start = |e: &Entry| (e.key[2] & 0xffff_ffff) as u32 as i32 ^ i32::MIN;
        sorted.sort_unstable();
        // the same shape, colour, place and size across: all but the start along
        let alike = |a: &Entry, b: &Entry| a.key[0] == b.key[0] && a.key[1] == b.key[1] && a.key[2] >> 32 == b.key[2] >> 32;
        let mut joined = false;
        let mut at = 0;
        while at < sorted.len() {
            let first = &sorted[at];
            let (mut length, mut keep) = (first.length, first.index);
            let mut end = at + 1;
            while end < sorted.len() {
                let (last, next) = (&sorted[end - 1], &sorted[end]);
                if !alike(last, next) || start(last) + last.length != start(next) || length + next.length > longest {
                    break;
                }
                length += next.length;
                keep = keep.min(next.index);
                end += 1;
            }
            if end - at > 1 {
                if !joined {
                    gone.clear();
                    gone.resize(bricks.len(), false);
                    joined = true;
                }
                // The run becomes the one of its bricks laid first, and
                // not the lowest: a form flipped is its bricks mirrored
                // one by one in the same order (`spec::build_at`), so it
                // then keeps the same bricks in the same order as the
                // form unflipped, colour numbers and all. Kept as the
                // lowest, a flipped piece of furniture had its colour
                // numbers in another order.
                for e in &sorted[at..end] {
                    gone[e.index as usize] = e.index != keep;
                }
                let b = &mut bricks[keep as usize];
                (b.min[axis], b.ext[axis]) = (start(first), length);
            }
            at = end;
        }
        if joined {
            changed_at = Some(step);
            let mut k = 0;
            bricks.retain(|_| {
                k += 1;
                !gone[k - 1]
            });
            let mut k = 0;
            along.retain(|_| {
                k += 1;
                !gone[k - 1]
            });
            if coloured {
                let mut k = 0;
                shades.retain(|_| {
                    k += 1;
                    !gone[k - 1]
                });
            }
        }
    }
    before - bricks.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::occupied::digest;
    use crate::shapes::{all_masks, Special};

    fn brick(mask: u8, min: [i32; 3], ext: [i32; 3]) -> CellBrick {
        CellBrick { mask, special: Special::NONE, min, ext }
    }

    /// Boxes in a row and in a slab become one; a ramp joins along its own
    /// axis and not across its slope; other colours and other shapes stay
    /// apart; and the solid is the same throughout.
    #[test]
    fn alike_neighbours_join_and_nothing_else_does() {
        let ramp = all_masks().into_iter().find(|m| shape_info(*m).is_some_and(|s| s.kind == Kind::Ramp && s.axis == 0)).unwrap();
        let tet = all_masks().into_iter().find(|m| shape_info(*m).is_some_and(|s| s.kind == Kind::Tet)).unwrap();
        let mut bricks = vec![
            // a slab of four boxes, 2 by 2
            brick(CUBE, [0, 0, 0], [3, 1, 1]),
            brick(CUBE, [3, 0, 0], [2, 1, 1]),
            brick(CUBE, [0, 1, 0], [3, 1, 1]),
            brick(CUBE, [3, 1, 0], [2, 1, 1]),
            // three ramps along x, their own axis
            brick(ramp, [0, 0, 5], [1, 1, 1]),
            brick(ramp, [1, 0, 5], [2, 1, 1]),
            brick(ramp, [3, 0, 5], [1, 1, 1]),
            // two ramps across their slope, along y: not one ramp
            brick(ramp, [0, 4, 5], [1, 1, 1]),
            brick(ramp, [0, 5, 5], [1, 1, 1]),
            // two tetrahedra side by side
            brick(tet, [9, 0, 0], [1, 1, 1]),
            brick(tet, [10, 0, 0], [1, 1, 1]),
            // a box of another colour beside the slab
            brick(CUBE, [5, 0, 0], [1, 1, 1]),
        ];
        let mut shades = vec![0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 3];
        let was = digest(&bricks, &shades);
        // (the slab's four boxes are one and the three ramps along x are one: five fewer)
        assert_eq!(join_alike(&mut bricks, &mut shades, 4000), 5);
        assert_eq!(digest(&bricks, &shades), was);
        assert!(bricks.contains(&brick(CUBE, [0, 0, 0], [5, 2, 1])) && bricks.contains(&brick(ramp, [0, 0, 5], [4, 1, 1])), "{bricks:?}");
        // and no longer than allowed
        let mut row: Vec<CellBrick> = (0..10).map(|x| brick(CUBE, [x, 0, 0], [1; 3])).collect();
        join_alike(&mut row, &mut Vec::new(), 4);
        assert_eq!(row.iter().map(|b| b.ext[0]).collect::<Vec<_>>(), [4, 4, 2]);
    }

    /// The first version of [`join_alike`] (9171496), which sorted indices
    /// and looked each brick's key up at every comparison: kept to show the
    /// faster one gives the same bricks.
    fn first_version(bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>, longest: i32) -> usize {
        let before = bricks.len();
        let coloured = !shades.is_empty();
        debug_assert!(!coloured || shades.len() == bricks.len(), "a colour number for every brick or none");
        // A ramp's prism axis, or every axis for a box; none for a brick of
        // any other shape or a curved one, which no pass joins.
        let along = |b: &CellBrick, axis: usize| -> bool {
            if !b.special.is_none() {
                return false;
            }
            b.mask == CUBE || shape_info(b.mask).is_some_and(|s| s.kind == Kind::Ramp && s.axis as usize == axis)
        };
        for _ in 0..2 {
            let mut changed = false;
            for axis in 0..3 {
                let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
                let mut order: Vec<usize> = (0..bricks.len()).filter(|&i| along(&bricks[i], axis)).collect();
                if order.len() < 2 {
                    continue;
                }
                let shade = |i: usize| if coloured { shades[i] } else { 0 };
                let key = |i: usize| {
                    let b = &bricks[i];
                    (b.mask, shade(i), b.min[u], b.min[v], b.ext[u], b.ext[v], b.min[axis])
                };
                order.sort_unstable_by_key(|&i| key(i));
                // (taken before any brick is lengthened: what must match does not change as a run is joined)
                let keys: Vec<_> = order.iter().map(|&i| key(i)).collect();
                let mut gone = vec![false; bricks.len()];
                let mut at = 0;
                while at < order.len() {
                    let first = order[at];
                    let mut length = bricks[first].ext[axis];
                    let mut end = at + 1;
                    while end < order.len() {
                        let (last, next) = (order[end - 1], order[end]);
                        let (a, b) = (keys[end - 1], keys[end]);
                        let touching = bricks[last].min[axis] + bricks[last].ext[axis] == bricks[next].min[axis];
                        if (a.0, a.1, a.2, a.3, a.4, a.5) != (b.0, b.1, b.2, b.3, b.4, b.5) || !touching || length + bricks[next].ext[axis] > longest {
                            break;
                        }
                        length += bricks[next].ext[axis];
                        end += 1;
                    }
                    if end - at > 1 {
                        // The run becomes the one of its bricks laid first, and
                        // not the lowest: a form flipped is its bricks mirrored
                        // one by one in the same order (`spec::build_at`), so it
                        // then keeps the same bricks in the same order as the
                        // form unflipped, colour numbers and all. Kept as the
                        // lowest, a flipped piece of furniture had its colour
                        // numbers in another order.
                        let keep = order[at..end].iter().copied().min().unwrap_or(first);
                        for &i in &order[at..end] {
                            gone[i] = i != keep;
                        }
                        (bricks[keep].min[axis], bricks[keep].ext[axis]) = (bricks[first].min[axis], length);
                        changed = true;
                    }
                    at = end;
                }
                if gone.iter().any(|g| *g) {
                    let mut k = 0;
                    bricks.retain(|_| {
                        k += 1;
                        !gone[k - 1]
                    });
                    if coloured {
                        let mut k = 0;
                        shades.retain(|_| {
                            k += 1;
                            !gone[k - 1]
                        });
                    }
                }
            }
            if !changed {
                break;
            }
        }
        before - bricks.len()
    }

    /// The same bricks as the first version, in the same order, colour
    /// numbers and all: on bricks laid at random in a small block, boxes of
    /// a few sizes, ramps every way round, tetrahedra and curved bricks, in
    /// two colours, joined up to several longest lengths.
    #[test]
    fn the_same_bricks_as_the_first_version() {
        let masks = all_masks();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = |n: u64| {
            // (xorshift: any spread of numbers will do)
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let mut joined = 0;
        for round in 0..400 {
            let side = 4 + next(9) as i32;
            let mut filled = vec![false; (side * side * side) as usize];
            let at = |p: [i32; 3]| (p[0] * side * side + p[1] * side + p[2]) as usize;
            let (mut bricks, mut shades) = (Vec::new(), Vec::new());
            for x in 0..side {
                for y in 0..side {
                    for z in 0..side {
                        if filled[at([x, y, z])] || next(5) == 0 {
                            continue;
                        }
                        // mostly boxes, which join most; a box a few cells long where it fits
                        let mask = if next(3) > 0 { CUBE } else { masks[next(masks.len() as u64) as usize] };
                        let mut ext = [1, 1, 1];
                        if mask == CUBE && next(3) == 0 {
                            let k = next(3) as usize;
                            let mut p = [x, y, z];
                            for _ in 0..next(3) {
                                p[k] += 1;
                                if p[k] >= side || filled[at(p)] {
                                    break;
                                }
                                ext[k] += 1;
                            }
                        }
                        for dx in 0..ext[0] {
                            for dy in 0..ext[1] {
                                for dz in 0..ext[2] {
                                    filled[at([x + dx, y + dy, z + dz])] = true;
                                }
                            }
                        }
                        let special = if next(40) == 0 { Special::new(crate::special::Piece::Round, 0) } else { Special::NONE };
                        bricks.push(CellBrick { mask, special, min: [x - 3, y - 3, z - 3], ext });
                        shades.push(next(2) as u8);
                    }
                }
            }
            let longest = [2, 3, 5, 4000][round % 4];
            let mut plain = bricks.clone();
            let (mut a, mut a_shades, mut b, mut b_shades) = (bricks.clone(), shades.clone(), bricks, shades);
            let fewer = join_alike(&mut a, &mut a_shades, longest);
            assert_eq!(fewer, first_version(&mut b, &mut b_shades, longest));
            assert!(a == b && a_shades == b_shades, "round {round}: other bricks");
            // and with no colour numbers
            let mut first = plain.clone();
            join_alike(&mut plain, &mut Vec::new(), longest);
            first_version(&mut first, &mut Vec::new(), longest);
            assert!(plain == first, "round {round}, uncoloured: other bricks");
            joined += fewer;
        }
        assert!(joined > 10_000, "only {joined} joined: the test lays too few alike bricks");
    }
}
