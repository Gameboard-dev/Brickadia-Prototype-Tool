//! The faces of the composed plates and their parts (see
//! `brickloft_core::plates` for the shapes, and `special_mesh` for how
//! faces become triangles).
//!
//! A dish is its section turned about the plate's middle: each edge of the
//! section, carried along a ring of rays out from the middle, makes a band
//! of flat four-sided faces. The round dish's rays run round a circle, so
//! two rays and two radii make a trapezium; the square dish's run to the
//! corners and the middles of a square's sides, so its rings are squares
//! and the faces either side of a diagonal meet at a mitre. A corner part
//! is a quarter of the rays, closed by its section on the two planes it
//! is cut along; an edge part is the section pushed straight along y.
//!
//! The planes a part is cut along are inside the plate whenever the part
//! is drawn with the others, so they are *seams*: their faces are drawn
//! (each part closed, as every look is) but hidden, and no line is drawn
//! along any edge on them, so the floor and rim run on from part to part
//! with no line across them. For the lattice the seams are the stud's four
//! sides, where one ring meets the next; on the outside of a lattice the
//! flat ends of its rings are left without lines too, the price of one
//! look for every ring.

use super::{newell, prism, stack, Face};
use brickloft_core::plates::{section, FLOOR, HOLE, OUTLINE};
use brickloft_core::special::Profile;
use brickloft_core::DVec3;

/// A profile's faces in its own frame, as convex parts (`joined` takes out
/// the faces two parts share); the planes it is cut along, as an axis and
/// where along it; and the size of its box in cells as the game makes it,
/// by which the creases that are drawn as lines are judged (a dish 2 cells
/// tall in a unit box would have every slope five times as steep).
pub(super) struct Made {
    pub parts: Vec<Vec<Face>>,
    pub seams: Vec<(usize, f64)>,
    pub aspect: DVec3,
}

/// The faces of a composed plate's profile, its curves of `n` sides to a
/// whole circle.
pub(super) fn faces(profile: Profile, n: usize) -> Made {
    // (a quarter of the circle ends on the axes exactly, where the cut planes are)
    let circle = |from: usize, to: usize| -> Vec<[f64; 2]> { (from..=to).map(|k| std::f64::consts::TAU * k as f64 / n as f64).map(|a| [a.cos(), a.sin()].map(|v| if v.abs() < 1e-12 { 0.0 } else { v })).collect() };
    let square = [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [-1.0, 1.0], [-1.0, 0.0], [-1.0, -1.0], [0.0, -1.0], [1.0, -1.0]];
    let sides = [(0, 0.0), (0, 1.0), (1, 0.0), (1, 1.0)].to_vec();
    let corner_cuts = vec![(0, 0.0), (1, 0.0)];
    let stud = DVec3::new(5.0, 5.0, 2.0);
    let made = |parts: Vec<Vec<Face>>, seams: Vec<(usize, f64)>, aspect: DVec3| Made { parts, seams, aspect };
    match profile {
        Profile::DishRound => made(vec![turned(section(profile).unwrap(), &circle(0, n - 1), true, [0.5, 0.5], 0.5)], Vec::new(), DVec3::new(10.0, 10.0, 2.0)),
        Profile::DishSquare => made(vec![turned(section(profile).unwrap(), &square, true, [0.5, 0.5], 0.5)], Vec::new(), DVec3::new(10.0, 10.0, 2.0)),
        Profile::DishRoundCorner | Profile::DishSquareCorner => {
            let rays = if profile == Profile::DishRoundCorner { circle(0, n / 4) } else { square[..3].to_vec() };
            let s = section(profile).unwrap();
            let mut faces = turned(s, &rays, false, [0.0, 0.0], 1.0);
            faces.extend(cap(s, |d, z| DVec3::new(d, 0.0, z), DVec3::NEG_Y));
            faces.extend(cap(s, |d, z| DVec3::new(0.0, d, z), DVec3::NEG_X));
            made(vec![faces], corner_cuts, stud)
        }
        Profile::DishRoundEdge | Profile::DishSquareEdge => {
            let s = section(profile).unwrap();
            let mut faces = Vec::new();
            for (p, q, out) in edges(s) {
                let corners = vec![DVec3::new(p[0], 0.0, p[1]), DVec3::new(q[0], 0.0, q[1]), DVec3::new(q[0], 1.0, q[1]), DVec3::new(p[0], 1.0, p[1])];
                faces.extend(facing(corners, DVec3::new(out[0], 0.0, out[1])));
            }
            faces.extend(cap(s, |d, z| DVec3::new(d, 0.0, z), DVec3::NEG_Y));
            faces.extend(cap(s, |d, z| DVec3::new(d, 1.0, z), DVec3::Y));
            made(vec![faces], vec![(0, 0.0), (1, 0.0), (1, 1.0)], stud)
        }
        Profile::DishMiddle => made(vec![stack(prism(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], 2), 0.0, FLOOR)], sides, stud),
        Profile::LatticeRing => made(ring([0.0, 0.0], 1.0), sides, DVec3::new(5.0, 5.0, 1.0)),
        Profile::Lattice => made([[0.0, 0.0], [0.5, 0.0], [0.0, 0.5], [0.5, 0.5]].into_iter().flat_map(|at| ring(at, 0.5)).collect(), sides, DVec3::new(10.0, 10.0, 1.0)),
        _ => made(Vec::new(), Vec::new(), DVec3::ONE),
    }
}

/// Each edge of a section, and the way out of the section across it.
fn edges(section: &[[f64; 2]]) -> Vec<([f64; 2], [f64; 2], [f64; 2])> {
    // (the shoelace sum's sign says which way round the section runs, and so which side of an edge is out)
    let turning: f64 = (0..section.len()).map(|k| {
        let (p, q) = (section[k], section[(k + 1) % section.len()]);
        p[0] * q[1] - q[0] * p[1]
    }).sum();
    (0..section.len())
        .map(|k| {
            let (p, q) = (section[k], section[(k + 1) % section.len()]);
            let out = [q[1] - p[1], p[0] - q[0]].map(|v| if turning > 0.0 { v } else { -v });
            (p, q, out)
        })
        .collect()
}

/// A polygon's face, wound to look along `out` (the way it should look,
/// near enough to tell its side by); none if it has no area.
fn facing(mut corners: Vec<DVec3>, out: DVec3) -> Option<Face> {
    corners.dedup_by(|a, b| a.distance(*b) < 1e-12);
    if corners.len() > 1 && corners[0].distance(corners[corners.len() - 1]) < 1e-12 {
        corners.pop();
    }
    let normal = newell(&corners);
    if corners.len() < 3 || normal.length() < 1e-12 {
        return None;
    }
    let mut normal = normal.normalize();
    if normal.dot(out) < 0.0 {
        corners.reverse();
        normal = -normal;
    }
    Some((corners, normal))
}

/// A section turned about a middle at `centre`, `scale` across for a `d`
/// of 1, along `rays` (directions out from the middle; all the way round
/// if `closed`).
fn turned(section: &[[f64; 2]], rays: &[[f64; 2]], closed: bool, centre: [f64; 2], scale: f64) -> Vec<Face> {
    let at = |d: f64, ray: [f64; 2], z: f64| DVec3::new(centre[0] + scale * d * ray[0], centre[1] + scale * d * ray[1], z);
    let mut faces = Vec::new();
    for (p, q, out) in edges(section) {
        for j in 0..rays.len() - if closed { 0 } else { 1 } {
            let (v, w) = (rays[j], rays[(j + 1) % rays.len()]);
            // (out from the middle across the chord from one ray to the next)
            let mut across = [w[1] - v[1], v[0] - w[0]];
            if across[0] * (v[0] + w[0]) + across[1] * (v[1] + w[1]) < 0.0 {
                across = across.map(|c| -c);
            }
            let corners = vec![at(p[0], v, p[1]), at(p[0], w, p[1]), at(q[0], w, q[1]), at(q[0], v, q[1])];
            faces.extend(facing(corners, DVec3::new(out[0] * across[0], out[0] * across[1], out[1])));
        }
    }
    faces
}

/// A section laid on a plane by `place` as triangles, each looking along
/// `out`. A section is not convex, and a face is cut into triangles from
/// its middle (see `triangles`), so it is cut into triangles here first,
/// by clipping ears: a corner whose triangle with its two neighbours has
/// no other corner in it is cut off, until three are left.
fn cap(section: &[[f64; 2]], place: impl Fn(f64, f64) -> DVec3, out: DVec3) -> Vec<Face> {
    let mut left: Vec<[f64; 2]> = section.to_vec();
    let turning: f64 = (0..left.len()).map(|k| left[k][0] * left[(k + 1) % left.len()][1] - left[(k + 1) % left.len()][0] * left[k][1]).sum();
    if turning < 0.0 {
        left.reverse();
    }
    let cross = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut faces = Vec::new();
    while left.len() > 3 {
        let count = left.len();
        let ear = (0..count).find(|&k| {
            let (a, b, c) = (left[(k + count - 1) % count], left[k], left[(k + 1) % count]);
            cross(a, b, c) > 1e-12 && left.iter().all(|&p| p == a || p == b || p == c || cross(a, b, p) < 0.0 || cross(b, c, p) < 0.0 || cross(c, a, p) < 0.0)
        });
        let Some(k) = ear else { break };
        let (a, b, c) = (left[(k + count - 1) % count], left[k], left[(k + 1) % count]);
        faces.extend(facing(vec![place(a[0], a[1]), place(b[0], b[1]), place(c[0], c[1])], out));
        left.remove(k);
    }
    faces.extend(facing(left.iter().map(|p| place(p[0], p[1])).collect(), out));
    faces
}

/// A stud's lattice ring with its low corner at `at` and `size` across,
/// one cell thick, as four convex parts: in each quarter of the stud, the
/// band between the hole's side and the outline's, cut off by the stud's
/// sides.
fn ring(at: [f64; 2], size: f64) -> Vec<Vec<Face>> {
    let quarter = [[0.5 + HOLE, 0.5], [1.0, 0.5], [1.0, OUTLINE], [OUTLINE, 1.0], [0.5, 1.0], [0.5, 0.5 + HOLE]];
    [(false, false), (true, false), (false, true), (true, true)]
        .into_iter()
        .map(|(flip_x, flip_y)| {
            let section: Vec<[f64; 2]> = quarter.iter().map(|&[x, y]| [if flip_x { 1.0 - x } else { x }, if flip_y { 1.0 - y } else { y }]).map(|[x, y]| [at[0] + size * x, at[1] + size * y]).collect();
            prism(&section, 2)
        })
        .collect()
}
