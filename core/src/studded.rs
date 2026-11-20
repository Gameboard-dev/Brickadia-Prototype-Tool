//! The game's studded bricks: the brick and plate (`PB_DefaultBrick`), the
//! ramp (`PB_DefaultRamp`) and the ramp's inner corner
//! (`PB_DefaultRampInnerCorner`).
//!
//! # Sizes
//!
//! A stud is [`STUD`] cells (microbricks) across and a plate [`PLATE`]
//! tall: "1 stud is 2 microbricks tall and 5 wide" (the user, 2026-11-20).
//! All three are resized in whole studs across and whole plates up, as the
//! game resizes them, from a 1x1 plate (5 by 5 by 2) for the brick, a ramp
//! two studs long and a stud wide (10 by 5 by 2), and an inner corner two
//! studs each way (10 by 10 by 2).
//!
//! # Shapes
//!
//! In its own frame, its box from 0 to the size each way:
//!
//! - the brick is the whole box;
//! - the ramp is flat on top for one stud at its low x end, then slopes
//!   down along x to a lip [`LIP`] cell tall at its high x end. However long
//!   it is made, the flat stays one stud deep and the slope takes the rest,
//!   so a longer ramp is gentler and a taller one steeper (the user,
//!   2026-11-20, which the game's own geometry bears out);
//! - the inner corner is two ramps at right angles, one sloping along x
//!   and one along y, joined: flat on top in an L a stud wide along its low
//!   x and low y sides, and in the quarter between them a valley that falls
//!   to the lip at its high x, high y corner.
//!
//! # How they are drawn
//!
//! Their studs are not modelled: the top is marked with a stud for every
//! stud across it, the underside with an inlet for each, and a ramp's slope
//! carries a fine speckle, as the game textures its faces (see the editor's
//! `mesh::special_mesh` and shaders/brick.frag). The brick is one box.
//! A ramp is not one shape stretched: its flat is a stud and its lip a cell
//! whatever its size, so a mesh of a unit box scaled to the brick would
//! stretch them. It is drawn in [`parts`], each a box or a slope that does
//! scale: the flat top, the lip under the slope, and the slope; the corner
//! adds a second flat. At its least size, where the proportions are fixed,
//! it is drawn whole, which is the look its icon and a carried brick have.

use crate::plates::Part;
use crate::special::{Piece, Profile};
use crate::shapes::UPRIGHT;

/// A stud across, in cells.
pub const STUD: i32 = 5;
/// A plate up, in cells.
pub const PLATE: i32 = 2;
/// How tall a ramp's lip is at its low end, in cells: the game's 2 units.
pub const LIP: i32 = 1;

/// The most studs a face's marks are drawn across in one box. The view
/// hands one of the two counts of studs to the shader in a colour's alpha,
/// a byte (see the editor's `lib.rs`), so a box with more than 255 studs
/// along a side is drawn as boxes of 255 at most, which keeps every stud
/// where it belongs at the price of a line across the brick every 1,275
/// cells. Bricks that size are rare: the game's longest is 800 studs.
pub const MOST_STUDS: i32 = 255;

/// Whether a point of the box, each coordinate 0 to 1, is inside one of
/// these profiles in its own frame. The whole ramp and corner are at their
/// least size, whose proportions are fixed (see [`inside_sized`] for any).
pub fn inside(profile: Profile, [x, y, z]: [f64; 3]) -> bool {
    match profile {
        Profile::Ramp => ramp(x, z, 0.5, 0.5),
        Profile::RampCorner => ramp(x, z, 0.5, 0.5) || ramp(y, z, 0.5, 0.5),
        // A part's slope falls from its low x side, its top, to its high x,
        // its foot. (A hair of room, so that a point on the slope is inside
        // however its coordinates were rounded: the looks are told apart by
        // points on a grid, some of them on this diagonal, and a point of a
        // turned or mirrored box is reached by `1 - v`, which is not always
        // the same number to the last bit.)
        Profile::RampSlope => z <= 1.0 - x + EDGE,
        // the valley's two slopes, from its low x and its low y sides, meeting on its diagonal
        Profile::RampValley => z <= 1.0 - x.min(y) + EDGE,
        // the brick and every flat part and lip are boxes
        _ => true,
    }
}

/// Whether a point `along` the slope's way and `z` up (each 0 to 1) is
/// inside a ramp whose flat is `flat` of its length and lip `lip` of its
/// height: under the flat, or under the line from the flat's edge at the
/// top down to the lip at the far end.
fn ramp(along: f64, z: f64, flat: f64, lip: f64) -> bool {
    along <= flat + EDGE || z <= 1.0 - (1.0 - lip) * (along - flat) / (1.0 - flat) + EDGE
}

/// The room a point on a slope or an edge is given (see [`inside`]).
const EDGE: f64 = 1e-12;

/// [`inside`] for a piece of `size` cells in its own frame: a ramp's flat
/// is a stud of its length and its lip a cell of its height at any size.
pub fn inside_sized(piece: Piece, size: [i32; 3], [x, y, z]: [f64; 3]) -> bool {
    let share = |cells: i32, of: i32| cells as f64 / of.max(1) as f64;
    let lip = share(LIP, size[2]);
    match piece {
        Piece::Ramp => ramp(x, z, share(STUD, size[0]), lip),
        Piece::RampCorner => ramp(x, z, share(STUD, size[0]), lip) || ramp(y, z, share(STUD, size[1]), lip),
        _ => true,
    }
}

/// How much of its box one of these profiles fills, as [`inside`] has it:
/// a ramp at its least size is its flat half, then the lower half's lip
/// and the slope's triangle over it (1/2 + 1/4 + 1/8); the corner lacks
/// only the valley's share of its quarter, a third of the quarter's upper
/// half (the mean of the lesser of two numbers from 0 to 1 is a third).
pub fn share(profile: Profile) -> f64 {
    match profile {
        Profile::Ramp => 0.875,
        Profile::RampCorner => 1.0 - 0.25 * 0.5 / 3.0,
        Profile::RampSlope => 0.5,
        Profile::RampValley => 2.0 / 3.0,
        _ => 1.0,
    }
}

/// What tells apart the turns of a part whose shape is a box but whose
/// sides are not all alike: the side it meets the rest of its brick on is
/// drawn without lines (a *seam*, see the editor's `mesh::studded`), and a
/// box turned so that the seam is on another side is another look. `None`
/// for a profile whose shape tells its turns apart, or that has none.
pub fn marker(profile: Profile, [x, y, _]: [f64; 3]) -> Option<bool> {
    match profile {
        Profile::RampFlat => Some(x > 0.5),
        Profile::CornerFlat => Some(x < 0.5 && y > 0.5),
        Profile::RampLip => Some(x < 0.5),
        Profile::CornerLip => Some(x < 0.5 && y < 0.5),
        _ => None,
    }
}

/// Spans of a side `cells` long, as shares of it, of at most
/// [`MOST_STUDS`] studs each, each a whole number of studs from the start.
fn spans(cells: f64, from: f64, to: f64) -> Vec<(f64, f64)> {
    let most = (MOST_STUDS * STUD) as f64;
    let length = cells * (to - from);
    let count = (length / most).ceil().max(1.0) as usize;
    (0..count).map(|k| (from + (to - from) * (k as f64 * most / length).min(1.0), from + (to - from) * ((k + 1) as f64 * most / length).min(1.0))).collect()
}

/// Calls `f` with each part of a studded brick of `size` cells in its own
/// frame (see the module's notes): the whole piece where it is drawn whole
/// and `whole` allows it, else its parts. A box with marks over
/// [`MOST_STUDS`] across is cut into boxes that size.
pub fn parts(piece: Piece, size: [i32; 3], whole: bool, mut f: impl FnMut(Part)) {
    let s = size.map(|v| v.max(1) as f64);
    let (fx, fy, lz) = (STUD as f64 / s[0], STUD as f64 / s[1], LIP as f64 / s[2]);
    let fits = |k: usize| size[k] <= MOST_STUDS * STUD;
    // a box part, cut along x and y to at most the studs a face's marks are drawn across
    let boxes = |profile: Profile, lo: [f64; 3], hi: [f64; 3], f: &mut dyn FnMut(Part)| {
        for (x0, x1) in spans(s[0], lo[0], hi[0]) {
            for (y0, y1) in spans(s[1], lo[1], hi[1]) {
                f(Part { profile, turn: UPRIGHT, lo: [x0, y0, lo[2]], hi: [x1, y1, hi[2]] });
            }
        }
    };
    match piece {
        Piece::Studded => boxes(Profile::Studded, [0.0; 3], [1.0; 3], &mut f),
        Piece::Ramp => {
            if whole && size[0] == 2 * STUD && size[2] == PLATE && fits(1) {
                return f(Part { profile: Profile::Ramp, turn: UPRIGHT, lo: [0.0; 3], hi: [1.0; 3] });
            }
            boxes(Profile::RampFlat, [0.0; 3], [fx, 1.0, 1.0], &mut f);
            boxes(Profile::RampLip, [fx, 0.0, 0.0], [1.0, 1.0, lz], &mut f);
            // (the slope is not cut: its marks are dots that need no count, see the editor's `mesh`)
            f(Part { profile: Profile::RampSlope, turn: UPRIGHT, lo: [fx, 0.0, lz], hi: [1.0; 3] });
        }
        Piece::RampCorner => {
            if whole && size[0] == 2 * STUD && size[1] == 2 * STUD && size[2] == PLATE {
                return f(Part { profile: Profile::RampCorner, turn: UPRIGHT, lo: [0.0; 3], hi: [1.0; 3] });
            }
            boxes(Profile::RampFlat, [0.0; 3], [fx, 1.0, 1.0], &mut f);
            boxes(Profile::CornerFlat, [fx, 0.0, 0.0], [1.0, fy, 1.0], &mut f);
            boxes(Profile::CornerLip, [fx, fy, 0.0], [1.0, 1.0, lz], &mut f);
            f(Part { profile: Profile::RampValley, turn: UPRIGHT, lo: [fx, fy, lz], hi: [1.0; 3] });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts are the piece at every size: every point of the box is in
    /// exactly one part's box, and inside the part's shape where it is
    /// inside the piece. And a ramp's flat is a stud deep at every length.
    #[test]
    fn the_parts_are_the_piece_at_every_size() {
        const N: usize = 13;
        let at = |v: usize| (v as f64 + 0.5) / N as f64;
        for (piece, sizes) in [(Piece::Ramp, vec![[10, 5, 2], [15, 5, 2], [40, 10, 6], [10, 1300, 4], [1300, 5, 2]]), (Piece::RampCorner, vec![[10, 10, 2], [20, 15, 8], [35, 35, 4]]), (Piece::Studded, vec![[5, 5, 2], [1280, 2000, 6]])] {
            for size in sizes {
                for whole in [false, true] {
                    let mut all = Vec::new();
                    parts(piece, size, whole, |p| all.push(p));
                    for n in 0..N * N * N {
                        let t = [at(n % N), at(n / N % N), at(n / (N * N))];
                        let holding: Vec<&Part> = all.iter().filter(|p| (0..3).all(|k| t[k] >= p.lo[k] && t[k] < p.hi[k])).collect();
                        assert_eq!(holding.len(), 1, "{piece:?} at {size:?}, {t:?}");
                        let p = holding[0];
                        let within = [0, 1, 2].map(|k| (t[k] - p.lo[k]) / (p.hi[k] - p.lo[k]));
                        assert_eq!(p.profile.inside(within), inside_sized(piece, size, t), "{piece:?} at {size:?}, {t:?}, in {:?}", p.profile);
                    }
                    // (no box of marks more than the most studs across)
                    assert!(all.iter().filter(|p| !matches!(p.profile, Profile::RampSlope | Profile::RampValley)).all(|p| (0..2).all(|k| (p.hi[k] - p.lo[k]) * size[k] as f64 <= (MOST_STUDS * STUD) as f64 + 1e-6)));
                }
            }
        }
        // a stud of flat at every length, the rest slope
        for long in [10, 15, 20, 60] {
            let size = [long, 5, 4];
            let top = |x: f64| (0..400).map(|k| (k as f64 + 0.5) / 400.0).filter(|z| inside_sized(Piece::Ramp, size, [x / long as f64, 0.5, *z])).count() as f64 / 400.0 * 4.0;
            assert!((top(4.9) - 4.0).abs() < 0.02 && top(5.1) < 4.0 && (top(long as f64 - 0.01) - 1.0).abs() < 0.02, "{long}");
        }
    }
}
