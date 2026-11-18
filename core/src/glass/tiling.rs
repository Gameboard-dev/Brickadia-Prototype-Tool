//! The tilings of a sphere a dome's frame is laid along, one for each
//! number of corners a window may have, as the edges of their windows.
//!
//! Every tiling is kept the same way: as its edges, each a great-circle
//! arc between two places on the unit sphere. A place's distance to the
//! nearest edge is the distance to the middle of the nearest bar, which is
//! all the blocks need; and the edges and their ends are what a frame of
//! poles needs, a pole along each edge and a joint at each end (see
//! `docs/plan/glass.md`).
//!
//! | Corners | The tiling | Its fewest windows |
//! |---|---|---|
//! | 3 | triangles: a tetrahedron, an octahedron, or an icosahedron whose faces are cut into smaller triangles | 4 |
//! | 4 | squares: a cube whose faces are cut into a grid of equal angles | 6 |
//! | 5 | pentagons: the dodecahedron | 12 |
//! | 6 | hexagons, with the twelve pentagons a sphere tiled so must have (a Goldberg polyhedron, the geodesic dome's own) | 12 pentagons and 30 hexagons |
//! | 8 | octagons, with a small square where four meet and a triangle at the cube's eight corners | 6 octagons and 8 triangles |
//!
//! There is no tiling of a sphere by heptagons, with or without a few of
//! another shape in a regular pattern, so 7 corners asked for are 6: the
//! number of corners is a most, and the tiling used is the one with the
//! most corners that the dome is large enough for (see [`corners_used`]).
//! https://en.wikipedia.org/wiki/Geodesic_polyhedron
//! https://en.wikipedia.org/wiki/Goldberg_polyhedron
//! https://en.wikipedia.org/wiki/Truncated_square_tiling

use super::{panes, LEAST_PANE, MOST_FACE_CELLS, MOST_FREQUENCY, MOST_PANE};
use glam::DVec3;
use std::collections::HashMap;
use std::f64::consts::FRAC_PI_2;

/// The grid every place of a tiling is rounded to once it is made, so that
/// a place two faces share is the same number from both, and a tiling that
/// is its own mirror image is so to the last digit and not to within
/// rounding.
const FINE: f64 = (1u64 << 30) as f64;

fn snapped(v: DVec3) -> DVec3 {
    (v.normalize() * FINE).round() / FINE
}

fn key(v: DVec3) -> [i64; 3] {
    (v * FINE).round().to_array().map(|c| c as i64)
}

/// The angle across the smallest window of each tiling at its fewest
/// windows, from the middle of a window to the middle of the one beside
/// it, as a window's width is measured everywhere here (a window and a
/// bar). A dome is large enough for a tiling when this, at its radius,
/// less a bar, is at least [`LEAST_PANE`].
///
/// - 3: the tetrahedron's faces, whose middles are 109.5 degrees apart.
/// - 4: the cube's faces, 90 degrees apart.
/// - 5: the dodecahedron's, arctan 2 (63.4 degrees) apart, as are the
///   icosahedron's corners they stand over.
/// - 6: hexagons first appear at frequency 2, half that apart.
/// - 8: at one octagon to a cube's face, the smallest windows are the
///   triangles at its corners, about 0.375 across: the octagon's side is
///   0.414 of the face's 90 degrees, and a triangle's width is its side
///   over the square root of 3.
fn fewest(corners: i32) -> f64 {
    match corners {
        3 => (-1.0f64 / 3.0).acos(),
        4 => FRAC_PI_2,
        5 => 2f64.atan(),
        6 => 2f64.atan() / 2.0,
        _ => FRAC_PI_2 * (2f64.sqrt() - 1.0) / 3f64.sqrt(),
    }
}

/// The number of corners a dome of `radius` with bars `post` wide has,
/// asked for at most `most`: the most of 8, 6, 5, 4 and 3, no more than
/// asked, whose smallest window at its fewest windows is at least
/// [`LEAST_PANE`] across between its bars. Below that a window is a blob
/// in a ring of frame. A dome too small for any is triangles: the
/// tetrahedron's four are the largest windows any tiling has, and the
/// frame is kept however small they are.
pub fn corners_used(radius: f64, post: f64, most: i32) -> i32 {
    [8, 6, 5, 4, 3].into_iter().find(|&c| c <= most && radius * fewest(c) - post >= LEAST_PANE as f64).unwrap_or(3)
}

/// One edge of a tiling: a great-circle arc from `a` to `b`, and the
/// normal of its circle's plane.
#[derive(Clone, Copy)]
pub(super) struct Edge {
    pub a: DVec3,
    pub b: DVec3,
    normal: DVec3,
}

/// A tiling of the unit sphere, by its edges, filed in a grid of buckets
/// by their middles so that the few near any place are found without
/// looking at them all (as `sdf::PolyDist` files a path's pieces: one flat
/// list, indexed by bucket).
pub(super) struct Tiling {
    pub edges: Vec<Edge>,
    side: f64,
    dims: usize,
    /// bucket `b` holds `items[start[b]..start[b + 1]]`
    start: Vec<u32>,
    items: Vec<u32>,
}

impl Tiling {
    /// The tiling for a dome of `radius`, its windows about `width` across
    /// between bars `post` wide, with at most `most` corners (see
    /// [`corners_used`]). Its windows are made as near `width` as a whole
    /// number of them allows.
    pub fn new(radius: f64, width: i32, post: f64, most: i32) -> Tiling {
        let corners = corners_used(radius, post, most);
        let pitch = width as f64 + post;
        // how many windows across a span of angle, held to the limits
        let count = |span: f64| panes(radius * span, pitch, post);
        let odd = |n: usize| if n % 2 == 1 { n } else { n + 1 };
        let edges = match corners {
            3 => triangles(radius, width, post),
            4 => cube(odd(count(FRAC_PI_2).min(MOST_FACE_CELLS)), false),
            5 => dual(&geodesic(&icosahedron(), 1)),
            6 => dual(&geodesic(&icosahedron(), count(2f64.atan()).clamp(2, MOST_FREQUENCY))),
            _ => cube(odd(count(FRAC_PI_2).min(MOST_FACE_CELLS)), true),
        };
        Tiling::filed(edges, post / radius.max(1.0))
    }

    /// The edges filed in buckets. A bucket's side is the furthest any
    /// edge reaches from its middle, and a little more, and `reach` (a
    /// bar's width, as an angle) more again: so the 27 buckets round a
    /// place hold every edge that comes within a bar of it.
    fn filed(ends: Vec<(DVec3, DVec3)>, reach: f64) -> Tiling {
        let edges: Vec<Edge> = ends.into_iter().map(|(a, b)| Edge { a, b, normal: a.cross(b).normalize_or_zero() }).collect();
        let middle = |e: &Edge| (e.a + e.b).normalize_or_zero();
        let half = edges.iter().map(|e| middle(e).distance(e.a)).fold(0.0, f64::max);
        let side = (half + reach + 0.02).min(2.0);
        let dims = (2.0 / side).ceil() as usize + 1;
        let bucket = |v: DVec3| v.to_array().map(|c| (((c + 1.0) / side).floor().max(0.0) as usize).min(dims - 1));
        let index = |b: [usize; 3]| b[0] + dims * (b[1] + dims * b[2]);
        let mut start = vec![0u32; dims * dims * dims + 1];
        for e in &edges {
            start[index(bucket(middle(e))) + 1] += 1;
        }
        for b in 1..start.len() {
            start[b] += start[b - 1];
        }
        let mut items = vec![0u32; edges.len()];
        let mut next = start.clone();
        for (i, e) in edges.iter().enumerate() {
            let b = index(bucket(middle(e)));
            items[next[b] as usize] = i as u32;
            next[b] += 1;
        }
        Tiling { edges, side, dims, start, items }
    }

    /// How far `q`, a place measured from the dome's middle, is from the
    /// nearest edge, in cells: from the plane of its great circle where `q`
    /// lies between its ends, and from the nearer end where it does not.
    /// A true distance at any distance from the middle. Infinite where no
    /// edge is near.
    pub fn distance(&self, q: DVec3) -> f64 {
        let u = q.normalize_or_zero();
        let b = u.to_array().map(|c| (((c + 1.0) / self.side).floor().max(0.0) as usize).min(self.dims - 1));
        let (from, to) = (b.map(|c| c.saturating_sub(1)), b.map(|c| (c + 2).min(self.dims)));
        let length = q.length();
        let mut least = f64::INFINITY;
        for z in from[2]..to[2] {
            for y in from[1]..to[1] {
                for x in from[0]..to[0] {
                    let bucket = x + self.dims * (y + self.dims * z);
                    for &i in &self.items[self.start[bucket] as usize..self.start[bucket + 1] as usize] {
                        let e = &self.edges[i as usize];
                        let between = e.a.cross(q).dot(e.normal) >= 0.0 && q.cross(e.b).dot(e.normal) >= 0.0;
                        let d = if between { q.dot(e.normal).abs() } else { (q - e.a * length).length().min((q - e.b * length).length()) };
                        least = least.min(d);
                    }
                }
            }
        }
        least
    }
}

/// A polyhedron with triangular faces, by its corners (on the unit
/// sphere) and its faces (by corner).
struct Solid {
    corners: Vec<DVec3>,
    faces: Vec<[usize; 3]>,
}

impl Solid {
    /// From its corners alone: its edges join the nearest corners, and its
    /// faces are the triangles of three corners all joined.
    fn of(corners: Vec<DVec3>) -> Solid {
        let n = corners.len();
        let closest = (0..n).flat_map(|i| (i + 1..n).map(move |j| (i, j))).map(|(i, j)| corners[i].dot(corners[j])).fold(f64::NEG_INFINITY, f64::max);
        let joined = |i: usize, j: usize| corners[i].dot(corners[j]) > closest - 1e-6;
        let mut faces = Vec::new();
        for i in 0..n {
            for j in i + 1..n {
                for k in j + 1..n {
                    if joined(i, j) && joined(j, k) && joined(i, k) {
                        faces.push([i, j, k]);
                    }
                }
            }
        }
        Solid { corners: corners.into_iter().map(snapped).collect(), faces }
    }
}

/// The icosahedron with corners at (0, ±1, ±φ) and the other two turns of
/// those, turned about x so that one corner is straight up: a pentagon of
/// the hexagon and pentagon tilings then crowns a dome, and a turn about x
/// leaves the tiling its own mirror image across x.
fn icosahedron() -> Solid {
    let phi = (1.0 + 5f64.sqrt()) / 2.0;
    let mut corners = Vec::with_capacity(12);
    for a in [-1.0, 1.0] {
        for b in [-phi, phi] {
            corners.extend([DVec3::new(0.0, a, b), DVec3::new(a, b, 0.0), DVec3::new(b, 0.0, a)]);
        }
    }
    let (sin, cos) = (1.0 / phi).atan().sin_cos();
    Solid::of(corners.into_iter().map(|v| DVec3::new(v.x, v.y * cos - v.z * sin, v.y * sin + v.z * cos).normalize()).collect())
}

/// The octahedron, a corner straight up.
fn octahedron() -> Solid {
    Solid::of(vec![DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z])
}

/// The tetrahedron, a corner straight up and the other three below, one
/// of them on the y axis, so that it is its own mirror image across x.
fn tetrahedron() -> Solid {
    let (low, out) = (-1.0 / 3.0, (8.0f64 / 9.0).sqrt());
    let (x, y) = (out * 3f64.sqrt() / 2.0, out / 2.0);
    Solid::of(vec![DVec3::Z, DVec3::new(0.0, out, low), DVec3::new(-x, -y, low), DVec3::new(x, -y, low)])
}

/// A solid's faces each cut into `f` by `f` smaller triangles, their
/// corners pushed out onto the sphere: the places, and the triangles.
fn geodesic(solid: &Solid, f: usize) -> (Vec<DVec3>, Vec<[usize; 3]>) {
    let f = f.max(1);
    let mut places = Vec::new();
    let mut found: HashMap<[i64; 3], usize> = HashMap::new();
    let mut triangles = Vec::new();
    for face in &solid.faces {
        let [a, b, c] = face.map(|k| solid.corners[k]);
        let mut id = |u: usize, v: usize| {
            let p = snapped(a * (f - u - v) as f64 + b * u as f64 + c * v as f64);
            *found.entry(key(p)).or_insert_with(|| {
                places.push(p);
                places.len() - 1
            })
        };
        for u in 0..f {
            for v in 0..f - u {
                triangles.push([id(u, v), id(u + 1, v), id(u, v + 1)]);
                if u + v + 1 < f {
                    triangles.push([id(u + 1, v), id(u + 1, v + 1), id(u, v + 1)]);
                }
            }
        }
    }
    (places, triangles)
}

/// The edges of a set of triangles, each once.
fn sides(places: &[DVec3], triangles: &[[usize; 3]]) -> Vec<(DVec3, DVec3)> {
    let mut seen = std::collections::BTreeSet::new();
    for t in triangles {
        for k in 0..3 {
            let (i, j) = (t[k], t[(k + 1) % 3]);
            seen.insert((i.min(j), i.max(j)));
        }
    }
    seen.into_iter().map(|(i, j)| (places[i], places[j])).collect()
}

/// The windows of the places a geodesic sphere has: each window the part
/// of the sphere nearer its place than any other (its Voronoi cell), so
/// the edges join the middles of the two triangles either side of each
/// side of a triangle (the dual).
fn dual((places, triangles): &(Vec<DVec3>, Vec<[usize; 3]>)) -> Vec<(DVec3, DVec3)> {
    let middles: Vec<DVec3> = triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|k| places[k]);
            let n = (b - a).cross(c - a);
            snapped(if n.dot(a + b + c) < 0.0 { -n } else { n })
        })
        .collect();
    let mut either: std::collections::BTreeMap<(usize, usize), Vec<usize>> = std::collections::BTreeMap::new();
    for (n, t) in triangles.iter().enumerate() {
        for k in 0..3 {
            let (i, j) = (t[k], t[(k + 1) % 3]);
            either.entry((i.min(j), i.max(j))).or_default().push(n);
        }
    }
    either.into_values().filter(|two| two.len() == 2).map(|two| (middles[two[0]], middles[two[1]])).collect()
}

/// Triangles: of the tetrahedron, the octahedron and the icosahedron cut
/// into smaller triangles, whichever has its windows nearest `width` across,
/// within the limits where any is. A triangle's width is the distance
/// between its middle and its neighbour's: the tetrahedron's 109.5
/// degrees, the octahedron's 70.5, and the icosahedron's 41.8 over its
/// frequency.
fn triangles(radius: f64, width: i32, post: f64) -> Vec<(DVec3, DVec3)> {
    let tetra = (-1.0f64 / 3.0).acos();
    let octa = 2.0 * (2f64 / 6f64.sqrt()).acos();
    let icosa = 2.0 * 0.364_863;
    let across = |angle: f64| radius * angle - post;
    let mut ways: Vec<(f64, u8, usize)> = vec![(across(tetra), 0, 1), (across(octa), 1, 1)];
    ways.extend((1..=MOST_FREQUENCY).map(|f| (across(icosa / f as f64), 2, f)));
    let within = |w: f64| (LEAST_PANE as f64..=MOST_PANE as f64).contains(&w);
    let best = ways.iter().filter(|w| within(w.0)).min_by(|a, b| (a.0 - width as f64).abs().total_cmp(&(b.0 - width as f64).abs())).copied().unwrap_or(ways[0]);
    let solid = match best.1 {
        0 => tetrahedron(),
        1 => octahedron(),
        _ => icosahedron(),
    };
    let (places, triangles) = geodesic(&solid, best.2);
    sides(&places, &triangles)
}

/// A cube pushed out onto the sphere, each face cut into `across` by
/// `across` cells of equal angle: their sides (squares), or the octagons
/// and squares of the truncated square tiling laid over them (`octagons`).
///
/// A place on a face is given by two angles from the face's middle; a
/// line of the grid is a plane through the middle of the sphere, so a
/// side of a cell is an arc of a great circle. An octagon's corners are
/// `k` = 1 / (2 + √2) of a cell along each side from each corner of its
/// cell, which makes its eight sides equal; where four cells meet, the
/// four slanting sides make a square, and where three faces of the cube
/// meet, a triangle.
fn cube(across: usize, octagons: bool) -> Vec<(DVec3, DVec3)> {
    let n = across.max(1);
    let step = FRAC_PI_2 / n as f64;
    let mut seen: std::collections::BTreeMap<([i64; 3], [i64; 3]), (DVec3, DVec3)> = std::collections::BTreeMap::new();
    let mut add = |a: DVec3, b: DVec3| {
        let (ka, kb) = (key(a), key(b));
        seen.entry(if ka < kb { (ka, kb) } else { (kb, ka) }).or_insert((a, b));
    };
    let k = 1.0 / (2.0 + 2f64.sqrt());
    for axis in 0..3 {
        let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
        for sign in [-1.0, 1.0] {
            // a place on this face, by its two angles in cells from the face's corner
            let at = |s: f64, t: f64| {
                let mut v = DVec3::ZERO;
                v[axis] = sign;
                v[i] = (-std::f64::consts::FRAC_PI_4 + s * step).tan();
                v[j] = (-std::f64::consts::FRAC_PI_4 + t * step).tan();
                snapped(v)
            };
            for s in 0..n {
                for t in 0..n {
                    let (s, t) = (s as f64, t as f64);
                    if octagons {
                        // the four sides along the cell's sides, and the four slanting ones at its corners
                        add(at(s + k, t), at(s + 1.0 - k, t));
                        add(at(s + k, t + 1.0), at(s + 1.0 - k, t + 1.0));
                        add(at(s, t + k), at(s, t + 1.0 - k));
                        add(at(s + 1.0, t + k), at(s + 1.0, t + 1.0 - k));
                        add(at(s + k, t), at(s, t + k));
                        add(at(s + 1.0 - k, t), at(s + 1.0, t + k));
                        add(at(s + k, t + 1.0), at(s, t + 1.0 - k));
                        add(at(s + 1.0 - k, t + 1.0), at(s + 1.0, t + 1.0 - k));
                    } else {
                        add(at(s, t), at(s + 1.0, t));
                        add(at(s, t), at(s, t + 1.0));
                        add(at(s + 1.0, t), at(s + 1.0, t + 1.0));
                        add(at(s, t + 1.0), at(s + 1.0, t + 1.0));
                    }
                }
            }
        }
    }
    seen.into_values().collect()
}
