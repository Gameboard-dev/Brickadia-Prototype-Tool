//! The solid a list of bricks fills, cell by cell: the proof that a change
//! which joins bricks into fewer, longer ones leaves every surface where it
//! was.
//!
//! The pinned digests (`core/tests/pinned.rs` and the rest) read each
//! brick's mask, place and size, so a ramp three cells long and the three
//! one-cell ramps it replaces digest differently though they fill the same
//! room. Here a brick list becomes, for every cell any brick covers, the part
//! of that cell it fills, worked out exactly in whole numbers: a whole cell,
//! or a convex piece of it given by its corners as fractions of the cell, or
//! the cell less such a piece (an inner corner, the one shape that is not
//! convex). Two lists that fill the same solid in the same colours give the
//! same cells, whatever their bricks; and since the corners are exact, a
//! surface moved by any amount, however small, gives different ones.
//!
//! A cell is one brick's only (no two bricks share a cell's room), so its
//! part is that brick's alone. An inner corner's cell is compared by the
//! piece it lacks: if a change ever made the same room in such a cell out of
//! another shape, this would call it different, which errs the safe way.
//! A pole, round or rounded brick is curved and is never joined, so its
//! cells are kept as the brick's own piece, turn and size, and where in it
//! the cell lies.

use crate::shapes::{shape_info, sloped_sides, CellBrick, Kind, ShapeInfo, CUBE};

/// The part of one cell a brick fills.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Part {
    Whole,
    /// A convex piece, by its corners: each `[x, y, z, d]` is the point
    /// `(x/d, y/d, z/d)` of the cell, `d > 0` and the four with no common
    /// factor, sorted.
    Piece(Vec<[i128; 4]>),
    /// The cell less such a piece.
    Less(Vec<[i128; 4]>),
    /// A pole, round or rounded brick: its piece and turn (`Special`'s own
    /// number), its size, and the cell's place in it.
    Special { special: (i64, u8), ext: [i32; 3], at: [i32; 3] },
}

/// Each cell the bricks fill, with the colour number of its brick (`shades`,
/// 0 where there are none) and the part it fills, sorted by cell.
pub fn cells(bricks: &[CellBrick], shades: &[u8]) -> Vec<([i32; 3], u8, Part)> {
    let mut all = Vec::new();
    for (i, b) in bricks.iter().enumerate() {
        let shade = shades.get(i).copied().unwrap_or(0);
        if let Some(piece) = b.special.piece() {
            let special = (piece as i64, b.special.orientation());
            all.extend(b.cells().map(|c| (c, shade, Part::Special { special, ext: b.ext, at: [0, 1, 2].map(|k| c[k] - b.min[k]) })));
            continue;
        }
        if b.mask == CUBE {
            all.extend(b.cells().map(|c| (c, shade, Part::Whole)));
            continue;
        }
        let info = shape_info(b.mask).unwrap_or_else(|| panic!("a brick of no shape, mask {:#x}", b.mask));
        let (planes, less) = planes(info);
        // each plane over the whole brick in world cells, times the box's volume (positive, so no side changes)
        let volume = b.ext.iter().map(|e| *e as i128).product::<i128>();
        let world: Vec<[i128; 4]> = planes
            .iter()
            .map(|p| {
                let k = [0, 1, 2].map(|i| p[i] as i128 * (volume / b.ext[i] as i128));
                [k[0], k[1], k[2], p[3] as i128 * volume - (0..3).map(|i| k[i] * b.min[i] as i128).sum::<i128>()]
            })
            .collect();
        for c in b.cells() {
            // the planes in the cell's own frame, t = 0 to 1 across it
            let here: Vec<[i128; 4]> = world.iter().map(|p| reduced([p[0], p[1], p[2], p[3] + (0..3).map(|i| p[i] * c[i] as i128).sum::<i128>()])).collect();
            let piece = convex(&here);
            let part = match (piece, less) {
                (Inside::All, false) | (Inside::None, true) => Part::Whole,
                (Inside::None, false) | (Inside::All, true) => continue,
                (Inside::Some(corners), false) => Part::Piece(corners),
                (Inside::Some(corners), true) => Part::Less(corners),
            };
            all.push((c, shade, part));
        }
    }
    all.sort();
    all
}

/// The number of cells the bricks fill, and an FNV-1a digest of [`cells`].
pub fn digest(bricks: &[CellBrick], shades: &[u8]) -> (usize, u64) {
    let all = cells(bricks, shades);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: i128| {
        for byte in v.to_le_bytes() {
            h = (h ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for (c, shade, part) in &all {
        c.iter().for_each(|v| eat(*v as i128));
        eat(*shade as i128);
        match part {
            Part::Whole => eat(0),
            Part::Piece(corners) | Part::Less(corners) => {
                eat(if matches!(part, Part::Piece(_)) { 1 } else { 2 });
                eat(corners.len() as i128);
                corners.iter().flatten().for_each(|v| eat(*v));
            }
            Part::Special { special, ext, at } => {
                eat(3);
                eat(special.0 as i128);
                eat(special.1 as i128);
                ext.iter().chain(at).for_each(|v| eat(*v as i128));
            }
        }
    }
    (all.len(), h)
}

/// A shape's sloped faces, each `[a, b, c, d]` for the plane
/// `a u + b v + c w + d = 0` across its box (`u`, `v`, `w` 0 to 1), the
/// solid on the side where that is 0 or less; and whether the shape is
/// instead the box less that solid (an inner corner, less its hip).
///
/// Read off [`crate::shapes::inside_shape`]'s own tests, which are all
/// sums of `u`, `v`, `w`, their complements and 1: each is evaluated at the
/// box's origin and one step along each axis, and the steps are whole
/// numbers.
fn planes(info: ShapeInfo) -> (Vec<[i64; 4]>, bool) {
    let affine = |f: &dyn Fn([f64; 3]) -> f64| -> [i64; 4] {
        let at0 = f([0.0; 3]);
        let step = |i: usize| {
            let mut u = [0.0; 3];
            u[i] = 1.0;
            f(u) - at0
        };
        [step(0), step(1), step(2), at0].map(|v| {
            assert!((v - v.round()).abs() < 1e-9, "a sloped face with a coefficient {v} that is not whole");
            v.round() as i64
        })
    };
    if !info.kind.by_corner() {
        let side = |k: usize, sign: f64| move |u: [f64; 3]| sign * sloped_sides(info.kind, info.local(u))[k];
        return if info.kind == Kind::Inner {
            // in the shape if outside either face: the box less the hip inside both
            (vec![affine(&side(0, -1.0)), affine(&side(1, -1.0))], true)
        } else {
            (vec![affine(&side(0, 1.0)), affine(&side(1, 1.0))], false)
        };
    }
    let c = info.corner;
    // the box measured from the shape's corner, as `inside_shape` measures it
    let from = move |u: [f64; 3]| [0, 1, 2].map(|k| if c >> k & 1 != 0 { 1.0 - u[k] } else { u[k] });
    let faces: Vec<[i64; 4]> = match info.kind {
        Kind::Cube => Vec::new(),
        Kind::Tet => vec![affine(&|u| from(u).iter().sum::<f64>() - 1.0)],
        Kind::Cut => vec![affine(&|u| 1.0 - from(u).iter().sum::<f64>())],
        Kind::Ramp => {
            let across = [[1, 2], [0, 2], [0, 1]][info.axis as usize];
            vec![affine(&|u| 1.0 - from(u)[across[0]] - from(u)[across[1]])]
        }
        Kind::Hip => {
            let (t, p, q) = [(0, 1, 2), (1, 0, 2), (2, 0, 1)][info.axis as usize];
            vec![affine(&|u| from(u)[p] - from(u)[t]), affine(&|u| from(u)[q] - from(u)[t])]
        }
        _ => unreachable!("the newer kinds are answered above"),
    };
    (faces, false)
}

/// The part of the unit cell inside every plane (`<= 0`).
enum Inside {
    All,
    /// nothing, or no room: a face, an edge or a point
    None,
    Some(Vec<[i128; 4]>),
}

fn convex(planes: &[[i128; 4]]) -> Inside {
    let at = |p: &[i128; 4], corner: u8| p[3] + (0..3).filter(|i| corner >> i & 1 == 1).map(|i| p[i]).sum::<i128>();
    let mut cutting: Vec<[i128; 4]> = Vec::new();
    for p in planes {
        let values: Vec<i128> = (0..8).map(|c| at(p, c)).collect();
        if values.iter().all(|v| *v <= 0) {
            continue;
        }
        if values.iter().all(|v| *v >= 0) {
            return Inside::None;
        }
        cutting.push(*p);
    }
    if cutting.is_empty() {
        return Inside::All;
    }
    // the cell's own six sides, then the cutting planes, each `<= 0` inside
    let mut all: Vec<[i128; 4]> = vec![[-1, 0, 0, 0], [0, -1, 0, 0], [0, 0, -1, 0], [1, 0, 0, -1], [0, 1, 0, -1], [0, 0, 1, -1]];
    all.extend(cutting);
    let mut corners: Vec<[i128; 4]> = Vec::new();
    let n = all.len();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let Some(v) = meet(all[i], all[j], all[k]) else { continue };
                if all.iter().all(|p| side(p, &v) <= 0) && !corners.contains(&v) {
                    corners.push(v);
                }
            }
        }
    }
    // No room if some plane holds every corner on it: a polytope with no
    // plane tight all over it has room in every direction, and one that has
    // no room lies in such a plane.
    if corners.len() < 4 || all.iter().any(|p| corners.iter().all(|v| side(p, v) == 0)) {
        return Inside::None;
    }
    corners.sort();
    Inside::Some(corners)
}

/// Which side of plane `p` the point `v` is, by its sign alone.
fn side(p: &[i128; 4], v: &[i128; 4]) -> i128 {
    let terms = [p[0].checked_mul(v[0]), p[1].checked_mul(v[1]), p[2].checked_mul(v[2]), p[3].checked_mul(v[3])];
    terms.iter().try_fold(0i128, |s, t| s.checked_add((*t)?)).expect("a corner too far out for 128 bits").signum()
}

/// Where three planes meet, as `[x, y, z, d]` with `d > 0` and no common
/// factor; `None` if they do not meet at one point.
fn meet(a: [i128; 4], b: [i128; 4], c: [i128; 4]) -> Option<[i128; 4]> {
    let det = |m: [[i128; 3]; 3]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let rows = [a, b, c];
    let m = rows.map(|r| [r[0], r[1], r[2]]);
    let d = det(m);
    if d == 0 {
        return None;
    }
    // Cramer's rule for m t = -r[3]
    let rhs = rows.map(|r| -r[3]);
    let column = |k: usize| det([0, 1, 2].map(|i| {
        let mut row = m[i];
        row[k] = rhs[i];
        row
    }));
    let v = [column(0), column(1), column(2), d];
    let v = if d < 0 { v.map(|x| -x) } else { v };
    Some(reduced(v))
}

/// Four whole numbers divided by their greatest common factor.
fn reduced(v: [i128; 4]) -> [i128; 4] {
    let gcd = |mut a: i128, mut b: i128| {
        (a, b) = (a.abs(), b.abs());
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let g = v.iter().fold(0, |g, x| gcd(g, *x));
    if g > 1 {
        v.map(|x| x / g)
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::{all_masks, inside_shape, Special};

    fn brick(mask: u8, min: [i32; 3], ext: [i32; 3]) -> CellBrick {
        CellBrick { mask, special: Special::NONE, min, ext }
    }

    /// The planes read off each shape say the same as `inside_shape` at
    /// points strewn through its box (none on a face, which both may count
    /// either way).
    #[test]
    fn the_planes_are_each_shapes_own() {
        let mut seed = 7u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 11) as f64 / (1u64 << 53) as f64) * 0.998 + 0.001
        };
        for mask in all_masks() {
            let info = shape_info(mask).unwrap();
            let (planes, less) = planes(info);
            for _ in 0..2000 {
                let u = [next(), next(), next()];
                let inside = planes.iter().all(|p| (p[0] as f64 * u[0] + p[1] as f64 * u[1] + p[2] as f64 * u[2] + p[3] as f64) <= 0.0) != less;
                assert_eq!(inside, inside_shape(info, u[0], u[1], u[2]), "mask {mask:#x} at {u:?}");
            }
        }
    }

    /// A ramp stretched along its own axis fills what the one-cell ramps
    /// side by side do; stretched across its slope it does not, since its
    /// face is then gentler; and a one-cell box of each shape fills the
    /// share of its cell the shape's volume says.
    #[test]
    fn a_ramp_stretched_along_its_axis_is_the_cell_ramps_it_replaces() {
        for mask in all_masks().into_iter().filter(|m| shape_info(*m).unwrap().kind == Kind::Ramp) {
            let a = shape_info(mask).unwrap().axis as usize;
            let mut ext = [1; 3];
            ext[a] = 5;
            let long = [brick(mask, [3, -2, 7], ext)];
            let cells: Vec<CellBrick> = (0..5).map(|i| {
                let mut min = [3, -2, 7];
                min[a] += i;
                brick(mask, min, [1; 3])
            }).collect();
            assert_eq!(digest(&long, &[]), digest(&cells, &[]), "mask {mask:#x}");
            let across = (a + 1) % 3;
            let mut gentle = [1; 3];
            gentle[across] = 2;
            let two: Vec<CellBrick> = (0..2).map(|i| {
                let mut min = [0; 3];
                min[across] += i;
                brick(mask, min, [1; 3])
            }).collect();
            assert_ne!(digest(&[brick(mask, [0; 3], gentle)], &[]), digest(&two, &[]), "mask {mask:#x}");
        }
        // two cubes are one box of two; a different colour is not
        assert_eq!(digest(&[brick(CUBE, [0; 3], [2, 1, 1])], &[]), digest(&[brick(CUBE, [0; 3], [1; 3]), brick(CUBE, [1, 0, 0], [1; 3])], &[]));
        assert_ne!(digest(&[brick(CUBE, [0; 3], [1; 3]), brick(CUBE, [1, 0, 0], [1; 3])], &[0, 1]), digest(&[brick(CUBE, [0; 3], [2, 1, 1])], &[0]));
    }

    /// A surface moved by a sliver is told apart: a ramp 400 cells long
    /// and one 401 long, lying the same way from the same corner, differ in
    /// the first cell already.
    #[test]
    fn a_surface_moved_by_a_sliver_is_another_shape() {
        let mask = all_masks().into_iter().find(|m| shape_info(*m).is_some_and(|s| s.kind == Kind::Ramp && s.axis == 2)).unwrap();
        let first = |len: i32| cells(&[brick(mask, [0; 3], [len, 1, 1])], &[]).into_iter().next().unwrap();
        assert_ne!(first(400), first(401));
    }
}
