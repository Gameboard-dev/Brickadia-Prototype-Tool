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

use crate::shapes::{shape_info, CellBrick, Kind, CUBE};

/// Join alike neighbours among `bricks` (with `shades`, one colour number
/// each, or none at all) into bricks of up to `longest` cells. Returns how
/// many bricks fewer there are.
pub(crate) fn join_alike(bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>, longest: i32) -> usize {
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
}
