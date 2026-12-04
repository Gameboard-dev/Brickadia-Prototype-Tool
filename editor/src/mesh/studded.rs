//! The faces of the studded brick, the ramp and the ramp's inner corner,
//! and of the parts a ramp is drawn in (see `brickloft_core::studded` for
//! the shapes, and `special_mesh` for how faces become triangles and get
//! their stud marks).
//!
//! A ramp's parts meet on planes inside it, as a composed plate's do (see
//! `plates`), and those planes are *seams*: a part's face on one is drawn
//! but hidden, and no line is drawn along an edge on it, so the ramp's side
//! is one face to the eye and not a box, a lip and a wedge. The price is
//! two creases left without a line: where the flat top meets the slope,
//! and where the slope meets the lip's end. Both are shallow or lit apart
//! (a slope of a cell over a stud is 11 degrees; the lip's end stands
//! upright under it), so they still read as edges.

use super::plates::Made;
use super::{clip, newell, prism, Face};
use brickloft_core::special::Profile;
use brickloft_core::DVec3;

/// A unit box's faces.
fn cube() -> Vec<Face> {
    prism(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], 2)
}

/// A slope along x: full height at its low x side, nothing at its high x
/// side, pushed along y. (`prism` along y takes its section as z, then x.)
fn wedge() -> Vec<Face> {
    prism(&[[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]], 1)
}

/// A corner's valley: the slope along x where y is past x, and the slope
/// along y (a wedge pushed along x) where x is past y. Two convex parts
/// meeting on the diagonal, which `joined` takes out as a face they share.
fn valley() -> Vec<Vec<Face>> {
    let along_y = prism(&[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], 0);
    vec![clip(wedge(), DVec3::new(1.0, -1.0, 0.0), 0.0), clip(along_y, DVec3::new(-1.0, 1.0, 0.0), 0.0)]
}

/// A part's faces laid into the box from `lo` to `hi` of the unit box:
/// stretched, so that a slope's face is turned and its normal found again.
fn fit(part: Vec<Face>, lo: [f64; 3], hi: [f64; 3]) -> Vec<Face> {
    let (lo, hi) = (DVec3::from_array(lo), DVec3::from_array(hi));
    part.into_iter().map(|(corners, _)| {
        let corners: Vec<DVec3> = corners.into_iter().map(|p| lo + p * (hi - lo)).collect();
        // (a stretch by positive amounts keeps the winding, so the normal still looks out)
        let normal = newell(&corners).normalize();
        (corners, normal)
    }).collect()
}

/// The faces of a studded profile, as convex parts, its seams, and the
/// size of its box in cells as the game makes it at its least, by which
/// the creases drawn as lines are judged: a ramp's slope at its least is a
/// cell down over a stud, which is not steep enough for a line where it
/// meets the flat, but would be in a unit box (45 degrees).
pub(super) fn faces(profile: Profile) -> Made {
    let made = |parts: Vec<Vec<Face>>, seams: Vec<(usize, f64)>, aspect: [f64; 3]| Made { parts, seams, aspect: DVec3::from_array(aspect) };
    match profile {
        Profile::Studded => made(vec![cube()], Vec::new(), [1.0; 3]),
        Profile::RampFlat => made(vec![cube()], vec![(0, 1.0)], [5.0, 5.0, 2.0]),
        Profile::CornerFlat => made(vec![cube()], vec![(0, 0.0), (1, 1.0)], [5.0, 5.0, 2.0]),
        Profile::RampLip => made(vec![cube()], vec![(0, 0.0), (2, 1.0)], [5.0, 5.0, 1.0]),
        Profile::CornerLip => made(vec![cube()], vec![(0, 0.0), (1, 0.0), (2, 1.0)], [5.0, 5.0, 1.0]),
        Profile::RampSlope => made(vec![wedge()], vec![(0, 0.0), (2, 0.0)], [5.0, 5.0, 1.0]),
        Profile::RampValley => made(valley(), vec![(0, 0.0), (1, 0.0), (2, 0.0)], [5.0, 5.0, 1.0]),
        // whole at its least size: a stud of flat, then under the slope a lip half as tall as the ramp
        Profile::Ramp => made(vec![fit(cube(), [0.0; 3], [0.5, 1.0, 1.0]), fit(cube(), [0.5, 0.0, 0.0], [1.0, 1.0, 0.5]), fit(wedge(), [0.5, 0.0, 0.5], [1.0; 3])], vec![(0, 0.5), (2, 0.5)], [10.0, 5.0, 2.0]),
        Profile::RampCorner => {
            let mut parts = vec![fit(cube(), [0.0; 3], [0.5, 1.0, 1.0]), fit(cube(), [0.5, 0.0, 0.0], [1.0, 0.5, 1.0]), fit(cube(), [0.5, 0.5, 0.0], [1.0, 1.0, 0.5])];
            parts.extend(valley().into_iter().map(|part| fit(part, [0.5; 3], [1.0; 3])));
            made(parts, vec![(0, 0.5), (1, 0.5), (2, 0.5)], [10.0, 10.0, 2.0])
        }
        _ => made(Vec::new(), Vec::new(), [1.0; 3]),
    }
}
