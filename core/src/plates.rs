//! The game's composed plates: the round and square dining plates and the
//! thin lattice (`BP_RoundPlate`, `BP_SquarePlate` and `BP_LatticeThin`).
//!
//! The game builds these three from parts as they are resized: corners
//! that keep their size, edges that stretch along the brick, a middle that
//! stretches both ways, or one part repeated. The parts' own meshes are
//! the game's assets and are not to hand, so the shapes here are measured
//! from the user's screenshots (2026-11-18), by a program and not by eye:
//! where an edge is along rays from the plate's middle, and how wide the
//! silhouette is down a side view. The numbers below are those
//! measurements, and where a picture does not show a part (how deep the
//! floor is sunk, how tall the foot is) a choice that fits the brick's
//! height and the silhouettes. Each is one constant to change.
//!
//! # The dining plates
//!
//! Each is a dish, 2 cells tall, described by its section: a polygon in
//! the plane of `d`, how far out from the plate's middle as a share of its
//! half-width (0 at the middle, 1 at the edge), and `z`, how far up its
//! height (0 to 1). From the middle out along the top and back along the
//! underside:
//!
//! - a floor at [`FLOOR`] out to 0.59 of the half-width on the round plate
//!   and 0.56 on the square (both measured, the inner edge seen from above);
//! - a wall sloping up to a flat rim at the top, which on the square plate
//!   starts at 0.93 (measured, its second edge from above); on the round
//!   plate, where the top view shows no second edge, at 0.86;
//! - the rim's outer side, from the rim's flat top at the plate's edge,
//!   sloping in a little to 0.91 at 55% of the height on the round plate
//!   (the side view's width falls from 0.99 to 0.91), and straight down to
//!   62% on the square (the side view's level rim, 38% of its height). The
//!   side view suggests a small bevel along the top edge, which is left
//!   out: a strip that narrow is drawn with its edge lines broken at every
//!   facet;
//! - an underside sloping in to a foot: on the round plate to 0.61, then a
//!   foot 0.55 across (the side view's 0.91 to 0.61, then 0.55); on the
//!   square to 0.48, then a foot 0.45 across (its side view falls straight
//!   to a foot 0.33 to 0.46 across).
//!
//! The floor's height, 0.45, is the choice: it leaves the floor 0.9 of a
//! cell thick over the foot and every part of the dish at least a fifth of
//! a cell thick.
//!
//! The round plate is its section turned about the middle; the square
//! plate is the same with square rings in place of circles, so its wall
//! meets itself at a mitre along each diagonal.
//!
//! # Resized
//!
//! A dining plate is resized across both ways a stud at a time and never
//! in height (`bricks::CATALOGUE`). By the composed rule, as the user's
//! request put it (2026-11-18): each of its four corners keeps a stud's
//! size, the parts between them stretch, and so does the middle. A round
//! plate of 2x4 studs is then a rounded rectangle, its ends half circles,
//! and a square plate's floor grows while its wall and rim keep their
//! width. Along a side one stud long the two corners take half of it each.
//! At 1x1 and 2x2 the four corners are the whole dish, drawn as one look.
//!
//! # The thin lattice
//!
//! Every stud's 5 by 5 cells hold a ring: a square turned 45 degrees, its
//! corners at the middles of the stud's sides and cut off flat by them,
//! with a square hole turned the same way in its middle. Measured, the
//! flat ends are 0.34 of a stud wide, and the hole 0.6 of a stud across
//! its corners. Neighbouring rings meet at their flat ends, and four rings
//! leave a hole of the same shape between them. The lattice is one cell
//! thick, and is resized by repeating the ring, one to a stud.

use crate::special::{Piece, Profile};

/// How high the dining plates' floor is, as a share of their height.
pub const FLOOR: f64 = 0.45;

/// The round dining plate's section (see the module's notes): out along
/// the top from the middle, and back along the underside.
pub const ROUND: [[f64; 2]; 8] = [[0.0, FLOOR], [0.59, FLOOR], [0.86, 1.0], [1.0, 1.0], [0.91, 0.55], [0.61, 0.22], [0.55, 0.0], [0.0, 0.0]];

/// The square dining plate's section, as [`ROUND`] is the round one's.
pub const SQUARE: [[f64; 2]; 8] = [[0.0, FLOOR], [0.56, FLOOR], [0.93, 1.0], [1.0, 1.0], [1.0, 0.62], [0.48, 0.12], [0.45, 0.0], [0.0, 0.0]];

/// A lattice ring's outline and hole, each as `|x| + |y|` from the stud's
/// middle in studs: the outline reaches 0.17 past the stud's sides, so its
/// cut ends are 0.34 wide, and the hole is 0.6 across its corners.
pub const OUTLINE: f64 = 0.67;
pub const HOLE: f64 = 0.3;

/// The section a dining plate's profile is drawn from; `None` for the
/// lattice's and the middle's, which have none.
pub fn section(profile: Profile) -> Option<&'static [[f64; 2]]> {
    match profile {
        Profile::DishRound | Profile::DishRoundCorner | Profile::DishRoundEdge => Some(&ROUND),
        Profile::DishSquare | Profile::DishSquareCorner | Profile::DishSquareEdge => Some(&SQUARE),
        _ => None,
    }
}

/// Whether the point `(d, z)` is inside a section (even-odd rule).
fn in_section(section: &[[f64; 2]], d: f64, z: f64) -> bool {
    let mut inside = false;
    for k in 0..section.len() {
        let ([a, b], [c, e]) = (section[k], section[(k + 1) % section.len()]);
        if (b > z) != (e > z) && d < a + (z - b) * (c - a) / (e - b) {
            inside = !inside;
        }
    }
    inside
}

/// Whether a point of a stud, each coordinate 0 to 1, is in its lattice ring.
pub fn in_ring(x: f64, y: f64) -> bool {
    let r = (x - 0.5).abs() + (y - 0.5).abs();
    (HOLE..=OUTLINE).contains(&r)
}

/// A section's area, and its first moment about the middle (the integral
/// of `d` over it), each by the shoelace sum.
fn area_and_moment(section: &[[f64; 2]]) -> (f64, f64) {
    let (mut area, mut moment) = (0.0, 0.0);
    for k in 0..section.len() {
        let ([a, b], [c, e]) = (section[k], section[(k + 1) % section.len()]);
        let cross = a * e - c * b;
        area += cross / 2.0;
        moment += cross * (a + c) / 6.0;
    }
    (area.abs(), moment.abs())
}

/// Whether a point of the box, each coordinate 0 to 1, is inside one of
/// these profiles in its own frame. A whole dish is centred in its box; a
/// corner has the plate's middle at its low x, low y edge; an edge has the
/// middle along its low x side and runs along y; the middle is the floor's
/// slab under it.
pub fn inside(profile: Profile, [x, y, z]: [f64; 3]) -> bool {
    let (a, b) = ((2.0 * x - 1.0).abs(), (2.0 * y - 1.0).abs());
    let fract = |v: f64| (2.0 * v).fract();
    match profile {
        Profile::DishRound => in_section(&ROUND, a.hypot(b), z),
        Profile::DishSquare => in_section(&SQUARE, a.max(b), z),
        Profile::DishRoundCorner => in_section(&ROUND, x.hypot(y), z),
        Profile::DishSquareCorner => in_section(&SQUARE, x.max(y), z),
        Profile::DishRoundEdge => in_section(&ROUND, x, z),
        Profile::DishSquareEdge => in_section(&SQUARE, x, z),
        Profile::DishMiddle => z <= FLOOR,
        Profile::Lattice => in_ring(fract(x), fract(y)),
        Profile::LatticeRing => in_ring(x, y),
        _ => false,
    }
}

/// How much of its box one of these profiles fills. A section turned
/// about the middle fills π/2 times its first moment of its box (a ring at
/// `d` is 2πd round in a box 2 by 2), squared rings 2 times (8d round in
/// the same box); a quarter of either fills its quarter box alike. An edge
/// is its section pushed along, and a lattice ring is its outline less
/// its hole, less the outline's four ends past the stud's sides.
pub fn share(profile: Profile) -> f64 {
    let moment = |s: &[[f64; 2]]| area_and_moment(s).1;
    match profile {
        Profile::DishRound | Profile::DishRoundCorner => std::f64::consts::FRAC_PI_2 * moment(&ROUND),
        Profile::DishSquare | Profile::DishSquareCorner => 2.0 * moment(&SQUARE),
        Profile::DishRoundEdge => area_and_moment(&ROUND).0,
        Profile::DishSquareEdge => area_and_moment(&SQUARE).0,
        Profile::DishMiddle => FLOOR,
        Profile::Lattice | Profile::LatticeRing => 2.0 * OUTLINE * OUTLINE - 4.0 * (OUTLINE - 0.5) * (OUTLINE - 0.5) - 2.0 * HOLE * HOLE,
        _ => 1.0,
    }
}

/// One part a composed plate is drawn as: its profile, the upright turn
/// (16 to 19, see `shapes::ORIENT`) that lays the part's own frame in the
/// plate's, and its box as shares of the plate's box in the plate's frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part {
    pub profile: Profile,
    pub turn: u8,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
}

/// Where along one side of a dining plate `size` cells long its parts
/// are, as shares of the side: a stud at each end, and the rest between
/// them if there is any (a side of one or two studs is two halves).
fn spans(size: i32) -> Vec<(f64, f64, Span)> {
    let size = size.max(1) as f64;
    if size <= 10.0 {
        vec![(0.0, 0.5, Span::Low), (0.5, 1.0, Span::High)]
    } else {
        let end = 5.0 / size;
        vec![(0.0, end, Span::Low), (end, 1.0 - end, Span::Middle), (1.0 - end, 1.0, Span::High)]
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Span {
    Low,
    Middle,
    High,
}

/// Each part a composed plate of `size` cells in its own frame is drawn
/// as, given to `f`; nothing for any other piece. At 1x1 and 2x2 studs a
/// dining plate is its whole dish, and at 2x2 the lattice its whole four
/// rings: one part each, the same shape as their parts would make.
/// (`whole` false always gives the parts, for the test that they are.)
pub fn parts(piece: Piece, size: [i32; 3], whole: bool, mut f: impl FnMut(Part)) {
    const UP: u8 = crate::shapes::UPRIGHT;
    let all = |profile| Part { profile, turn: UP, lo: [0.0; 3], hi: [1.0; 3] };
    match piece {
        Piece::DishRound | Piece::DishSquare => {
            let round = piece == Piece::DishRound;
            if whole && size[0] <= 10 && size[1] <= 10 {
                return f(all(piece.profile()));
            }
            let (corner, edge) = if round { (Profile::DishRoundCorner, Profile::DishRoundEdge) } else { (Profile::DishSquareCorner, Profile::DishSquareEdge) };
            for (x0, x1, sx) in spans(size[0]) {
                for (y0, y1, sy) in spans(size[1]) {
                    // The turns, by where the plate's middle is from the part
                    // (see `inside` for each part's own frame): 16 leaves it,
                    // 17 takes own (x, y) to (1 - y, x), 18 to (1 - x, 1 - y),
                    // 19 to (y, 1 - x).
                    let (profile, turn) = match (sx, sy) {
                        (Span::Middle, Span::Middle) => (Profile::DishMiddle, UP),
                        (Span::High, Span::Middle) => (edge, 16),
                        (Span::Low, Span::Middle) => (edge, 18),
                        (Span::Middle, Span::High) => (edge, 17),
                        (Span::Middle, Span::Low) => (edge, 19),
                        (Span::High, Span::High) => (corner, 16),
                        (Span::Low, Span::High) => (corner, 17),
                        (Span::Low, Span::Low) => (corner, 18),
                        (Span::High, Span::Low) => (corner, 19),
                    };
                    f(Part { profile, turn, lo: [x0, y0, 0.0], hi: [x1, y1, 1.0] });
                }
            }
        }
        Piece::Lattice => {
            let studs = size.map(|s| ((s as f64 / 5.0).round() as i32).max(1));
            if whole && studs[0] == 2 && studs[1] == 2 {
                return f(all(Profile::Lattice));
            }
            for i in 0..studs[0] {
                for j in 0..studs[1] {
                    let (nx, ny) = (studs[0] as f64, studs[1] as f64);
                    f(Part { profile: Profile::LatticeRing, turn: UP, lo: [i as f64 / nx, j as f64 / ny, 0.0], hi: [(i + 1) as f64 / nx, (j + 1) as f64 / ny, 1.0] });
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sections are drawable: every part of a dish is at least a fifth
    /// of a cell thick (a tenth of its 2 cells), the floor lower than the
    /// rim, and the measured edges where the notes say.
    #[test]
    fn the_dishes_are_thick_everywhere_and_where_measured() {
        for section in [&ROUND, &SQUARE] {
            for k in 1..100 {
                let d = k as f64 / 100.0;
                let filled: Vec<f64> = (0..1000).map(|n| (n as f64 + 0.5) / 1000.0).filter(|z| in_section(section, d, *z)).collect();
                if d < 0.97 {
                    assert!(filled.len() >= 100, "a dish is thin at {d}: {} thousandths", filled.len());
                }
            }
            assert!(in_section(section, 0.3, FLOOR - 0.01) && !in_section(section, 0.3, FLOOR + 0.01));
        }
        assert!(!in_section(&ROUND, 0.58, 0.5) && in_section(&ROUND, 0.9, 0.99) && in_section(&ROUND, 0.5, 0.05) && !in_section(&ROUND, 0.57, 0.05));
        assert!(!in_section(&SQUARE, 0.55, 0.5) && in_section(&SQUARE, 0.95, 0.99) && in_section(&SQUARE, 0.44, 0.05) && !in_section(&SQUARE, 0.47, 0.05));
    }

    /// A lattice ring: its cut ends 0.34 of a stud wide, its hole 0.6
    /// across, and it fills about 0.6 of its stud, as measured.
    #[test]
    fn a_lattice_ring_is_as_measured() {
        assert!(in_ring(0.0, 0.5 + 0.16) && !in_ring(0.0, 0.5 + 0.18));
        assert!(in_ring(0.5 + 0.31, 0.5) && !in_ring(0.5 + 0.29, 0.5) && !in_ring(0.02, 0.02));
        assert!((share(Profile::LatticeRing) - 0.60).abs() < 0.01);
    }

    /// The parts of a dining plate cover its box once, edge to edge; a
    /// lattice has one ring a stud.
    #[test]
    fn the_parts_tile_the_plate() {
        for piece in [Piece::DishRound, Piece::DishSquare, Piece::Lattice] {
            for size in [[5, 5, 2], [10, 10, 2], [15, 15, 2], [10, 20, 2], [5, 15, 2], [40, 25, 2]] {
                let mut area = 0.0;
                let mut count = 0;
                parts(piece, size, false, |p| {
                    area += (p.hi[0] - p.lo[0]) * (p.hi[1] - p.lo[1]);
                    count += 1;
                });
                assert!((area - 1.0).abs() < 1e-9, "{piece:?} at {size:?}");
                if piece == Piece::Lattice {
                    assert_eq!(count, (size[0] / 5 * size[1] / 5) as usize);
                }
            }
        }
        let mut whole = Vec::new();
        parts(Piece::DishRound, [10, 10, 2], true, |p| whole.push(p.profile));
        assert_eq!(whole, [Profile::DishRound]);
    }
}
