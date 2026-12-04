//! Triangle meshes for the brick shapes.
//!
//! A shape is the convex hull of some corners of a unit box, so its mesh is
//! found by brute force over those at most 8 points: every plane through
//! three of them that has all the others on one side is a face. This runs
//! once per shape at start-up; a general convex-hull routine would be more
//! code for the same meshes.
//!
//! One shape is not a convex hull: the inner corner, a valley (see
//! `brickloft_core::shapes`). Its seven faces are written out instead.

use brickloft_core::DVec3;

mod plates;
mod studded;

/// A shape's triangles, three unshared vertices each.
pub struct ShapeMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Per vertex, 0 on the rim of its face and 1 at the face's middle: the
    /// material draws a line where it nears zero.
    ///
    /// Each face is cut into triangles from its middle, so every triangle
    /// has exactly one edge on the rim, opposite the middle vertex, and one
    /// number per vertex is enough to say how near a pixel is to it. Cutting
    /// a face from one of its corners instead needs three numbers a vertex
    /// (some triangles then have two rim edges and some one), and the only
    /// spare three-number attribute is the vertex colour, which is wanted
    /// for the brick's own colour.
    pub rim: Vec<f32>,
    /// Per vertex, the game's stud mark the face shows, for the ends of
    /// the round bricks and plates, 1x1 and 2x2: which (0 none, 1 the raised stud of a top, 2 the
    /// inlet of an underside) and where the vertex is across the end, in
    /// studs from the end's low corner in the piece's own frame. The
    /// fragment shader tiles the mark once a stud from there
    /// (shaders/brick.frag). Zero for every other face, and so for every
    /// other brick, whose look is unchanged.
    ///
    /// A studded brick's faces (see `brickloft_core::studded`) carry
    /// [`STUD_TOP`] or [`STUD_UNDER`] plus `k`, the world axis the face
    /// looks along, or [`DOTTED`] on a ramp's slope; and where the vertex
    /// is across the unit box along the world axes after `k` (`k + 1` and
    /// `k + 2`, round). Not in studs: a mesh is of a unit box, stretched to
    /// every size of brick, and a studded brick of any size draws a stud
    /// for every stud across it. What draws it scales these by the box's
    /// size in studs: the shader of the form being edited from each
    /// brick's size (shaders/brick.vert), and for the others the view from
    /// each brick's matrix (see [`ShapeMesh::packed`] and lib.rs). World
    /// axes and not the brick's own, so that every turn of a brick that
    /// shares a look shares the scaling.
    pub decal: Vec<[f32; 3]>,
}

/// The widest end with stud marks, in studs: the 2x2 round brick's. A
/// mark's second place across rides in a vertex colour's alpha, which
/// runs from 0 to 1, so it is divided by this to fit (see `packed`).
pub const MARKED_ACROSS: f32 = 2.0;

/// The marks of a studded brick's faces (see [`ShapeMesh::decal`]): its
/// top's studs and its underside's inlets, each plus the world axis the
/// face looks along, and a ramp's speckled slope. In the shaders they are
/// the tens of the rim's number: 3, 4 and 5.
pub const STUD_TOP: f32 = 30.0;
pub const STUD_UNDER: f32 = 40.0;
pub const DOTTED: f32 = 50.0;

/// [`stud_axis`] of a look's mesh, from its number alone: the world axis
/// its brick's own z lies along, for a profile with studded faces.
pub fn look_stud_axis(look: u16) -> Option<usize> {
    let (profile, orientation, _) = brickloft_core::special::look_of(look)?;
    let perm = brickloft_core::shapes::ORIENT[orientation as usize % 24].perm;
    profile.stud_faces().then(|| (0..3).find(|&i| perm[i] == 2).unwrap_or(2))
}

/// For a look whose faces carry studs: the world axis its studded faces
/// look along, by which the view scales their marks to each brick (see
/// [`ShapeMesh::packed`]). `None` for every other look.
pub fn stud_axis(mesh: &ShapeMesh) -> Option<usize> {
    mesh.decal.iter().find(|d| d[0] >= STUD_TOP && d[0] < DOTTED).map(|d| (d[0] as usize) % 10)
}

impl ShapeMesh {
    /// `rim` and the stud marks as the texture coordinates and vertex
    /// alphas of three-d's own instanced mesh, which draws the solid
    /// bricks of the forms not being edited (see lib.rs). That mesh takes
    /// no attribute of our own, and these two are the only ones it hands
    /// to the fragment shader as given: it turns normals and tangents with
    /// each brick's matrix, and multiplies the vertex colour's red, green
    /// and blue by the brick's colour. So a vertex carries, as the form
    /// being edited carries in its own attribute (see shaders/brick.vert):
    ///
    /// - the first coordinate: `rim`, as always;
    /// - the second: none, or the mark times 10 plus the first place
    ///   across, in studs (10 to 12 on a top, 20 to 22 under it). three-d
    ///   turns a second coordinate v into 1 - v as it loads it
    ///   (`BaseMesh::new`, https://github.com/asny/three-d/blob/v0.19.0/src/renderer/geometry.rs),
    ///   so it is given as 1 - v here and the shader reads v;
    /// - the alpha, for a mesh with marks: the second place across over
    ///   [`MARKED_ACROSS`], and opaque on a face with none. Rounded to a
    ///   byte, a place is off by 1/255 of a stud at most, under a pixel on
    ///   a stud 200 pixels wide; a vertex shared by two triangles is
    ///   rounded alike in both, so the pattern bends that little but never
    ///   breaks. (The form being edited has its own attribute, and no
    ///   rounding.) The solid bricks' material draws every
    ///   pixel opaque whatever this alpha is, and the seen-through bricks
    ///   are drawn from meshes without it (see lib.rs).
    ///
    /// A mesh with no marks comes out exactly as it did before there were
    /// any: `rim` and 0, and no vertex colours.
    ///
    /// A studded brick's face carries its mark in the first coordinate,
    /// the rim plus ten times 3, 4 or 5 (see [`STUD_TOP`]), and where the
    /// vertex is across its box, 0 or 1 each way, in the second (given as
    /// 1 - v, as above) and the alpha. The view turns those into studs for
    /// each brick: an instance's texture transform multiplies the second
    /// coordinate by the box's studs along one axis, and its colour's alpha,
    /// which three-d multiplies the vertex alpha by, is its studs along the
    /// other over 255 (see lib.rs). A box's corner is 0 or 1, so the byte
    /// is exact, and the shader reads `col.a * 255` as a whole number of
    /// studs at the corner. The two numbers had to come by different ways:
    /// a texture transform is one matrix a brick, and the first coordinate
    /// must stay the rim for the lines.
    pub fn packed(&self) -> (Vec<[f32; 2]>, Option<Vec<u8>>) {
        let marked = self.decal.iter().any(|d| d[0] != 0.0 && d[0] < DOTTED);
        let uvs = self.rim.iter().zip(&self.decal).map(|(r, d)| match d[0] {
            0.0 => [*r, 0.0],
            code if code >= STUD_TOP => [*r + 10.0 * (code / 10.0).floor(), 1.0 - d[1]],
            _ => [*r, 1.0 - (d[0] * 10.0 + d[1])],
        }).collect();
        let alpha = marked.then(|| self.decal.iter().map(|d| match d[0] {
            0.0 => 255,
            code if code >= DOTTED => 255,
            code if code >= STUD_TOP => (d[2] * 255.0).round().clamp(0.0, 255.0) as u8,
            _ => (d[2] / MARKED_ACROSS * 255.0).round().clamp(0.0, 255.0) as u8,
        }).collect());
        (uvs, alpha)
    }
}

/// Triangles for the shape with corner mask `mask`, in a unit box from
/// (0,0,0) to (1,1,1).
pub fn shape_mesh(mask: u8) -> ShapeMesh {
    use brickloft_core::shapes::{shape_info, sloped_triangles, Kind};
    let (mut positions, mut normals, mut rim) = (Vec::new(), Vec::new(), Vec::new());
    // a triangle from the face's middle to each of its sides, its corners
    // taken in order around its normal
    let mut emit = |mut face: Vec<DVec3>, normal: DVec3| {
        let centre = face.iter().sum::<DVec3>() / face.len() as f64;
        let u = (face[0] - centre).normalize();
        let v = normal.cross(u);
        face.sort_by(|a, b| {
            let angle = |p: &DVec3| (*p - centre).dot(v).atan2((*p - centre).dot(u));
            angle(a).total_cmp(&angle(b))
        });
        for t in 0..face.len() {
            for (p, at_rim) in [(centre, 1.0), (face[t], 0.0), (face[(t + 1) % face.len()], 0.0)] {
                positions.push([p.x as f32, p.y as f32, p.z as f32]);
                normals.push([normal.x as f32, normal.y as f32, normal.z as f32]);
                rim.push(at_rim);
            }
        }
    };
    if let Some(info) = shape_info(mask).filter(|i| i.kind == Kind::Inner) {
        // In its own box: the floor, the two whole walls, the two walls cut
        // to triangles, and the two slopes that meet in the valley.
        let (slopes, within) = sloped_triangles(Kind::Inner);
        let c = |x: i32, y: i32, z: i32| [x as f64, y as f64, z as f64];
        let mut faces = vec![
            vec![c(0, 0, 0), c(1, 0, 0), c(1, 1, 0), c(0, 1, 0)],
            vec![c(0, 0, 0), c(0, 1, 0), c(0, 1, 1), c(0, 0, 1)],
            vec![c(0, 0, 0), c(1, 0, 0), c(1, 0, 1), c(0, 0, 1)],
            vec![c(1, 0, 0), c(1, 1, 0), c(1, 0, 1)],
            vec![c(0, 1, 0), c(1, 1, 0), c(0, 1, 1)],
        ];
        faces.extend(slopes.iter().map(|t| t.to_vec()));
        let inside = DVec3::from_array(info.world(within));
        for face in faces {
            let face: Vec<DVec3> = face.into_iter().map(|l| DVec3::from_array(info.world(l))).collect();
            let mut normal = (face[1] - face[0]).cross(face[2] - face[0]).normalize();
            if normal.dot(inside - face[0]) > 0.0 {
                normal = -normal;
            }
            emit(face, normal);
        }
        let decal = vec![[0.0; 3]; positions.len()];
        return ShapeMesh { positions, normals, rim, decal };
    }
    let points: Vec<DVec3> = (0..8u8)
        .filter(|c| mask >> c & 1 == 1)
        .map(|c| DVec3::new((c & 1) as f64, (c >> 1 & 1) as f64, (c >> 2 & 1) as f64))
        .collect();
    let mut seen: Vec<(DVec3, f64)> = Vec::new();
    let n = points.len();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let mut normal = (points[j] - points[i]).cross(points[k] - points[i]);
                if normal.length_squared() < 1e-9 {
                    continue;
                }
                normal = normal.normalize();
                let side: Vec<f64> = points.iter().map(|p| (*p - points[i]).dot(normal)).collect();
                if side.iter().all(|s| *s > -1e-9) {
                    normal = -normal; // everything is in front: the face looks the other way
                } else if !side.iter().all(|s| *s < 1e-9) {
                    continue; // points on both sides: a cut through the shape, not a face
                }
                let offset = points[i].dot(normal);
                if seen.iter().any(|(n, o)| n.distance(normal) < 1e-6 && (o - offset).abs() < 1e-6) {
                    continue;
                }
                seen.push((normal, offset));

                emit(points.iter().copied().filter(|p| (p.dot(normal) - offset).abs() < 1e-9).collect(), normal);
            }
        }
    }
    let decal = vec![[0.0; 3]; positions.len()];
    ShapeMesh { positions, normals, rim, decal }
}

/// Triangles for a look number (see `brickloft_core::special::look`): a
/// corner mask's shape, or a pole, round or octagonal brick's.
pub fn look_mesh(look: u16) -> ShapeMesh {
    match brickloft_core::special::look_of(look) {
        Some((profile, orientation, level)) => special_mesh(profile, orientation, level),
        None => shape_mesh(look as u8),
    }
}

/// A face: its corners in order round its outside, and which way it looks.
type Face = (Vec<DVec3>, DVec3);

/// Triangles for a brick that is not a corner mask: `profile` turned by
/// `orientation`, its curve drawn at `level` (see
/// `brickloft_core::special::sides`), in a unit box.
///
/// Each shape is built as one or more convex parts: a prism of its section
/// along its length, cut by flat planes where it must be (an elbow's two
/// arms at their mitre, a converter's corners). The faces two parts share
/// are inside and left out. Every face is cut into triangles from its
/// middle, as a corner mask's are, and the material's line along an edge
/// (`rim`) is kept where two faces meet at a crease, more than 30 degrees:
/// so a pole has a line round each end and none down its side, which is
/// 22.5 degrees a facet at its coarsest, and an octagon one down each of
/// its eight edges, at 45. Faces of two parts in one plane (the side of a
/// T, made of three parts) have none between them.
pub fn special_mesh(profile: brickloft_core::special::Profile, orientation: u8, level: usize) -> ShapeMesh {
    use brickloft_core::special::{sides, Profile, BODY, FOOT, LIP, NARROW, OCTAGON};
    let n = sides(level);
    // the octagon filling the unit square, its flats on the square's sides
    let c = (2.0 - OCTAGON) / 2.0;
    let octagon = vec![[c, 0.0], [1.0 - c, 0.0], [1.0, c], [1.0, 1.0 - c], [1.0 - c, 1.0], [c, 1.0], [0.0, 1.0 - c], [0.0, c]];
    // a whole ellipse in the unit square, from the high y side round, as the game draws a pole's
    let round: Vec<[f64; 2]> = (0..n).map(|k| std::f64::consts::TAU * k as f64 / n as f64).map(|a| [0.5 + 0.5 * a.sin(), 0.5 + 0.5 * a.cos()]).collect();
    // (the planes a composed plate's part is cut along, and its box's size in cells, see `plates`)
    let (mut seams, mut aspect) = (Vec::new(), DVec3::ONE);
    let parts: Vec<Vec<Face>> = match profile {
        Profile::Cylinder | Profile::Wide => vec![prism(&round, 2)],
        // Two cylinders one on the other, each closed: where they meet, the
        // smaller one's end lies inside the larger's, hidden, and the step
        // between them has its line round it. (One surface of revolution
        // with a ring for the step would be fewer faces, and a second way
        // to build a mesh beside the convex parts every other piece is.)
        Profile::Footed => vec![stack(prism(&narrowed(&round, NARROW), 2), 0.0, FOOT), stack(prism(&round, 2), FOOT, 1.0)],
        Profile::Lipped => vec![stack(prism(&round, 2), 0.0, BODY), stack(prism(&narrowed(&round, LIP), 2), BODY, 1.0)],
        Profile::Octagon => vec![prism(&octagon, 2)],
        // half an ellipse, flat on the low x side; a quarter, about the low x, low y edge
        Profile::Half => vec![prism(&(0..=n / 2).map(|k| std::f64::consts::PI * k as f64 / (n / 2) as f64).map(|a| [a.sin(), 0.5 - 0.5 * a.cos()]).collect::<Vec<_>>(), 2)],
        Profile::Corner => vec![prism(&std::iter::once([0.0, 0.0]).chain((0..=n / 4).map(|k| std::f64::consts::FRAC_PI_2 * k as f64 / (n / 4) as f64).map(|a| [a.cos(), a.sin()])).collect::<Vec<_>>(), 2)],
        Profile::Converter => {
            let mut part = prism(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], 2);
            for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                part = clip(part, DVec3::new(2.0 * a, 2.0 * b, -(2.0 - OCTAGON)), OCTAGON + a + b);
            }
            vec![part]
        }
        // the upright arm and the arm along y, each up to their mitre
        Profile::Elbow => vec![clip(prism(&octagon, 2), DVec3::new(0.0, 1.0, 1.0), 1.0), clip(prism(&octagon, 1), DVec3::new(0.0, -1.0, -1.0), -1.0)],
        // the run up z in two halves and the branch along y, each where it is the arm a point is most along
        Profile::Tee => vec![
            clip(clip(prism(&octagon, 2), DVec3::Z, 0.5), DVec3::new(0.0, 1.0, 1.0), 1.0),
            clip(clip(prism(&octagon, 2), -DVec3::Z, -0.5), DVec3::new(0.0, 1.0, -1.0), 0.0),
            clip(clip(prism(&octagon, 1), DVec3::new(0.0, -1.0, 1.0), 0.0), DVec3::new(0.0, -1.0, -1.0), -1.0),
        ],
        _ => {
            let made = if profile.studded() { studded::faces(profile) } else { plates::faces(profile, n) };
            (seams, aspect) = (made.seams, made.aspect);
            made.parts
        }
    };
    // (to the world: the piece's own frame turned as the brick is, about the box's middle)
    let o = brickloft_core::shapes::ORIENT[orientation as usize % 24];
    let turn = |u: DVec3| DVec3::from_array([0, 1, 2].map(|i| if o.neg >> i & 1 == 1 { 1.0 - u[o.perm[i] as usize] } else { u[o.perm[i] as usize] }));
    let faces: Vec<Face> = parts.concat().into_iter().map(|(corners, normal)| (corners.into_iter().map(turn).collect(), turn(normal) - turn(DVec3::ZERO))).collect();
    // (the seams and the box's size turned as the faces are: world axis i is own axis perm[i])
    let seams: Vec<(usize, f64)> = seams.iter().map(|&(axis, at): &(usize, f64)| {
        let i = (0..3).find(|&i| o.perm[i] as usize == axis).unwrap_or(axis);
        (i, if o.neg >> i & 1 == 1 { 1.0 - at } else { at })
    }).collect();
    let aspect = DVec3::from_array([0, 1, 2].map(|i| aspect[o.perm[i] as usize]));
    let mut mesh = triangles(&joined(faces), aspect, &seams);
    // The stud marks: on a face that is the piece's top (its own +z end, at
    // the top of its box) or its underside (the -z end, at the foot), each
    // vertex given where it is across the end, in studs. Worked out from
    // the triangles as turned, each turned back into the piece's own frame,
    // so that the marks go wherever the turn takes the ends. (A round
    // plate's lip is its top; the disc's ring round the lip has no mark.)
    if let Some(studs) = profile.studs() {
        let back = |w: [f32; 3]| {
            let mut u = [0.0f32; 3];
            for i in 0..3 {
                u[o.perm[i] as usize] = if o.neg >> i & 1 == 1 { 1.0 - w[i] } else { w[i] };
            }
            u
        };
        // (a direction turned back: the difference of two points turned back, as `turn` makes the normals)
        let low = back([0.0; 3])[2];
        for (t, corners) in mesh.positions.chunks_exact(3).enumerate() {
            let up = back(mesh.normals[3 * t])[2] - low;
            let own: Vec<[f32; 3]> = corners.iter().map(|c| back(*c)).collect();
            let kind = if up > 0.99 && own.iter().all(|u| u[2] > 0.999) { 1.0 } else if up < -0.99 && own.iter().all(|u| u[2] < 0.001) { 2.0 } else { continue };
            for (k, u) in own.iter().enumerate() {
                mesh.decal[3 * t + k] = [kind, u[0] * studs as f32, u[1] * studs as f32];
            }
        }
    }
    // A studded brick's marks: studs on its top (its own +z face at the
    // top of its box), inlets under it, and dots on a ramp's slope (a face
    // neither upright nor level that looks up). Each vertex gets where it
    // is across the box along the world axes after the one the top looks
    // along (see `ShapeMesh::decal`). A part's face on a seam is inside its
    // brick and has none.
    if profile.stud_faces() || profile.dotted() {
        let back = |w: [f32; 3]| {
            let mut u = [0.0f32; 3];
            for i in 0..3 {
                u[o.perm[i] as usize] = if o.neg >> i & 1 == 1 { 1.0 - w[i] } else { w[i] };
            }
            u
        };
        let low = back([0.0; 3])[2];
        // (the world axis of the brick's own z)
        let k = (0..3).find(|&i| o.perm[i] == 2).unwrap_or(2);
        let on_seam = |corners: &[[f32; 3]]| seams.iter().any(|&(axis, at)| corners.iter().all(|p| (p[axis] as f64 - at).abs() < 1e-6));
        for t in 0..mesh.positions.len() / 3 {
            let corners = [mesh.positions[3 * t], mesh.positions[3 * t + 1], mesh.positions[3 * t + 2]];
            if on_seam(&corners) {
                continue;
            }
            let up = back(mesh.normals[3 * t])[2] - low;
            let own: Vec<[f32; 3]> = corners.iter().map(|c| back(*c)).collect();
            let code = if profile.stud_faces() && up > 0.99 && own.iter().all(|u| u[2] > 0.999) {
                STUD_TOP + k as f32
            } else if profile.stud_faces() && up < -0.99 && own.iter().all(|u| u[2] < 0.001) {
                STUD_UNDER + k as f32
            } else if profile.dotted() && up > 0.01 && up < 0.99 {
                DOTTED
            } else {
                continue;
            };
            for (n, c) in corners.iter().enumerate() {
                mesh.decal[3 * t + n] = [code, c[(k + 1) % 3], c[(k + 2) % 3]];
            }
        }
    }
    mesh
}

/// A section drawn in towards the middle of the unit square, to `share` of its size.
fn narrowed(section: &[[f64; 2]], share: f64) -> Vec<[f64; 2]> {
    section.iter().map(|p| p.map(|v| 0.5 + (v - 0.5) * share)).collect()
}

/// A part standing from 0 to 1 up z, squeezed to stand from `low` to `high`.
fn stack(part: Vec<Face>, low: f64, high: f64) -> Vec<Face> {
    part.into_iter().map(|(corners, normal)| (corners.into_iter().map(|p| DVec3::new(p.x, p.y, low + p.z * (high - low))).collect(), normal)).collect()
}

/// The faces of a prism of the convex outline `section` (in the unit
/// square, either way round) from 0 to 1 along `along`; the section's two
/// coordinates are the other two axes in order.
fn prism(section: &[[f64; 2]], along: usize) -> Vec<Face> {
    let (i, j) = ((along + 1) % 3, (along + 2) % 3);
    let at = |p: [f64; 2], t: f64| {
        let mut v = DVec3::ZERO;
        (v[i], v[j], v[along]) = (p[0], p[1], t);
        v
    };
    let mut faces = vec![section.iter().map(|p| at(*p, 0.0)).collect::<Vec<_>>(), section.iter().map(|p| at(*p, 1.0)).collect()];
    for k in 0..section.len() {
        let (p, q) = (section[k], section[(k + 1) % section.len()]);
        faces.push(vec![at(p, 0.0), at(q, 0.0), at(q, 1.0), at(p, 1.0)]);
    }
    outward(faces)
}

/// Each face wound to look away from the middle of the convex part they
/// are the faces of, with its normal.
fn outward(faces: Vec<Vec<DVec3>>) -> Vec<Face> {
    let corners: Vec<DVec3> = faces.iter().flatten().copied().collect();
    let middle = corners.iter().sum::<DVec3>() / corners.len() as f64;
    faces
        .into_iter()
        .filter(|f| f.len() >= 3)
        .filter_map(|mut f| {
            let normal = newell(&f);
            if normal.length() < 1e-12 {
                return None;
            }
            let mut normal = normal.normalize();
            if normal.dot(f[0] - middle) < 0.0 {
                f.reverse();
                normal = -normal;
            }
            Some((f, normal))
        })
        .collect()
}

/// A polygon's normal by Newell's method: its direction from the winding,
/// and its length twice the area.
fn newell(f: &[DVec3]) -> DVec3 {
    (0..f.len()).map(|k| f[k].cross(f[(k + 1) % f.len()])).sum()
}

/// A convex part cut by a plane, keeping where `normal . p <= offset`, the
/// cut closed by a face of its own.
fn clip(part: Vec<Face>, normal: DVec3, offset: f64) -> Vec<Face> {
    const NEAR: f64 = 1e-9;
    let side = |p: DVec3| normal.dot(p) - offset;
    let mut faces: Vec<Vec<DVec3>> = Vec::new();
    let mut cut: Vec<DVec3> = Vec::new();
    for (corners, _) in part {
        let mut kept = Vec::new();
        for k in 0..corners.len() {
            let (p, q) = (corners[k], corners[(k + 1) % corners.len()]);
            let (a, b) = (side(p), side(q));
            if a <= NEAR {
                kept.push(p);
                if a.abs() <= NEAR {
                    cut.push(p);
                }
            }
            if (a < -NEAR && b > NEAR) || (a > NEAR && b < -NEAR) {
                let x = p + (q - p) * (a / (a - b));
                kept.push(x);
                cut.push(x);
            }
        }
        kept.dedup_by(|a, b| a.distance(*b) < 1e-9);
        if kept.len() >= 3 {
            faces.push(kept);
        }
    }
    // the face along the cut: its corners in order round their middle
    let mut cap: Vec<DVec3> = Vec::new();
    for p in cut {
        if !cap.iter().any(|c| c.distance(p) < 1e-9) {
            cap.push(p);
        }
    }
    if cap.len() >= 3 {
        let middle = cap.iter().sum::<DVec3>() / cap.len() as f64;
        let u = (cap[0] - middle).normalize();
        let v = normal.normalize().cross(u);
        cap.sort_by(|a, b| ((*a - middle).dot(v).atan2((*a - middle).dot(u))).total_cmp(&(*b - middle).dot(v).atan2((*b - middle).dot(u))));
        faces.push(cap);
    }
    outward(faces)
}

/// The faces of some parts as one surface: the faces two parts share
/// taken out, and on every edge the corners of the faces beside it that
/// lie along it put in, so that two faces meeting along an edge meet
/// corner to corner (a corner in the middle of another face's edge would
/// leave a crack the width of a rounding error).
fn joined(faces: Vec<Face>) -> Vec<Face> {
    let key = |p: DVec3| p.to_array().map(|v| (v * 1e6).round() as i64);
    let set = |f: &[DVec3]| {
        let mut keys: Vec<[i64; 3]> = f.iter().map(|p| key(*p)).collect();
        keys.sort();
        keys.dedup();
        keys
    };
    let sets: Vec<Vec<[i64; 3]>> = faces.iter().map(|f| set(&f.0)).collect();
    let inside: Vec<bool> = (0..faces.len()).map(|a| (0..faces.len()).any(|b| a != b && sets[a] == sets[b] && faces[a].1.dot(faces[b].1) < -0.999)).collect();
    let faces: Vec<Face> = faces.into_iter().zip(inside).filter(|(_, inside)| !inside).map(|(f, _)| f).collect();
    let mut all: Vec<DVec3> = Vec::new();
    for p in faces.iter().flat_map(|f| f.0.iter()) {
        if !all.iter().any(|q| q.distance(*p) < 1e-9) {
            all.push(*p);
        }
    }
    faces
        .into_iter()
        .map(|(corners, normal)| {
            let mut out = Vec::new();
            for k in 0..corners.len() {
                let (p, q) = (corners[k], corners[(k + 1) % corners.len()]);
                out.push(p);
                let along = q - p;
                let mut between: Vec<(f64, DVec3)> = all.iter().filter_map(|c| {
                    let t = (*c - p).dot(along) / along.length_squared();
                    (t > 1e-9 && t < 1.0 - 1e-9 && (p + along * t).distance(*c) < 1e-9).then_some((t, *c))
                }).collect();
                between.sort_by(|a, b| a.0.total_cmp(&b.0));
                out.extend(between.into_iter().map(|(_, c)| c));
            }
            (out, normal)
        })
        .collect()
}

/// Faces cut into triangles from their middles, each with a line along
/// its outside edge where that edge is a crease (see [`special_mesh`]).
/// The angle of a crease is judged in a box `aspect` cells in size, the
/// box's true shape (all ones but for a composed plate's part). A face on
/// one of the `seams`, planes where a composed plate's parts meet, has no
/// lines, and nor has any edge of a face beside it (see `plates`).
fn triangles(faces: &[Face], aspect: DVec3, seams: &[(usize, f64)]) -> ShapeMesh {
    let key = |p: DVec3| p.to_array().map(|v| (v * 1e6).round() as i64);
    let edge = |p: DVec3, q: DVec3| if key(p) < key(q) { (key(p), key(q)) } else { (key(q), key(p)) };
    let on_seam: Vec<bool> = faces.iter().map(|(corners, _)| seams.iter().any(|&(axis, at)| corners.iter().all(|p| (p[axis] - at).abs() < 1e-9))).collect();
    // (a normal in the box's true shape: a unit box's own, untouched, for every piece but a composed plate's)
    let true_normal = |n: DVec3| if aspect == DVec3::ONE { n } else { (n / aspect).normalize() };
    let mut beside: std::collections::HashMap<([i64; 3], [i64; 3]), Vec<(DVec3, bool)>> = std::collections::HashMap::new();
    for ((corners, normal), seam) in faces.iter().zip(&on_seam) {
        for k in 0..corners.len() {
            beside.entry(edge(corners[k], corners[(k + 1) % corners.len()])).or_default().push((true_normal(*normal), *seam));
        }
    }
    let crease = |p: DVec3, q: DVec3| beside.get(&edge(p, q)).is_none_or(|normals| !normals.iter().any(|n| n.1) && (normals.len() != 2 || normals[0].0.dot(normals[1].0) < 30f64.to_radians().cos()));
    let (mut positions, mut normals, mut rim) = (Vec::new(), Vec::new(), Vec::new());
    for ((corners, normal), seam) in faces.iter().zip(&on_seam) {
        let middle = corners.iter().sum::<DVec3>() / corners.len() as f64;
        for k in 0..corners.len() {
            let (p, q) = (corners[k], corners[(k + 1) % corners.len()]);
            let line = if !seam && crease(p, q) { 0.0 } else { 1.0 };
            for (v, r) in [(middle, 1.0), (p, line), (q, line)] {
                positions.push([v.x as f32, v.y as f32, v.z as f32]);
                normals.push([normal.x as f32, normal.y as f32, normal.z as f32]);
                rim.push(r);
            }
        }
    }
    let decal = vec![[0.0; 3]; positions.len()];
    ShapeMesh { positions, normals, rim, decal }
}

/// A thin ring of radius 1 about the z axis, as triangles: its corners,
/// and three numbers into them for each triangle. `thick` is how thick the
/// ring's own wire is.
pub fn ring_mesh(thick: f32) -> (Vec<[f32; 3]>, Vec<u32>) {
    let (round, about) = (64u32, 6u32);
    let mut corners = Vec::new();
    let mut triangles = Vec::new();
    for i in 0..round {
        let a = i as f32 / round as f32 * std::f32::consts::TAU;
        for j in 0..about {
            let b = j as f32 / about as f32 * std::f32::consts::TAU;
            let out = 1.0 + thick * b.cos();
            corners.push([out * a.cos(), out * a.sin(), thick * b.sin()]);
            // the four corners of one patch of the wire, as two triangles
            let at = |i: u32, j: u32| (i % round) * about + j % about;
            triangles.extend([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
    (corners, triangles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickloft_core::shapes::{all_masks, shape_info};

    #[test]
    fn every_shape_is_closed_and_has_its_volume() {
        for mask in all_masks() {
            let ShapeMesh { positions, normals, rim, .. } = shape_mesh(mask);
            assert_eq!(positions.len() % 3, 0);
            // divergence theorem: a closed, outward-facing mesh's volume is
            // the sum over triangles of (a . (b x c)) / 6
            let mut volume = 0.0;
            for (t, n) in positions.chunks_exact(3).zip(normals.chunks_exact(3)) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|p| DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64));
                volume += a.dot(b.cross(c)) / 6.0;
                // wound anticlockwise seen from outside, matching its normal
                let facing = (b - a).cross(c - a).normalize();
                assert!(facing.distance(DVec3::new(n[0][0] as f64, n[0][1] as f64, n[0][2] as f64)) < 1e-6, "mask {mask:#x}");
            }
            let expected = shape_info(mask).unwrap().kind.volume();
            // to single precision: the faces' middles are not exact in it
            assert!((volume - expected).abs() < 1e-6, "mask {mask:#x}: volume {volume}, expected {expected}");

            // Lines fall exactly on the shape's real edges: each triangle's
            // rim edge (its two vertices marked 0) lies on the border of its
            // face, which is to say it is shared with a triangle of another
            // face, one with a different normal.
            let key = |p: [f32; 3]| p.map(|v| (v * 2.0).round() as i32);
            let mut rims = std::collections::HashMap::new();
            for (t, tri) in positions.chunks_exact(3).enumerate() {
                assert_eq!(&rim[t * 3..t * 3 + 3], &[1.0, 0.0, 0.0], "the middle vertex first, then the rim");
                let (mut p, mut q) = (key(tri[1]), key(tri[2]));
                if p > q {
                    std::mem::swap(&mut p, &mut q);
                }
                rims.entry((p, q)).or_insert_with(Vec::new).push(normals[t * 3]);
            }
            for (edge, faces) in rims {
                assert_eq!(faces.len(), 2, "mask {mask:#x}: edge {edge:?} is the rim of {} faces", faces.len());
                assert_ne!(faces[0], faces[1], "mask {mask:#x}: edge {edge:?} is not a crease");
            }
        }
    }

    /// The pole, round and octagonal bricks, in every look and at every
    /// level of detail: closed (each edge of a triangle is an edge of
    /// another going the other way), wound to look outwards, and holding
    /// the volume of their section along their length; a pole has a line
    /// round each end and none down its side, and an octagonal rod one down
    /// each of its eight edges.
    #[test]
    fn every_special_shape_is_closed_outward_and_has_its_volume() {
        use brickloft_core::special::{look_of, looks, sides, Profile, LOOKS_FROM};
        let key = |p: [f32; 3]| p.map(|v| (v * 4096.0).round() as i32);
        for look in looks().into_iter().filter(|l| *l >= LOOKS_FROM) {
            let (profile, orientation, level) = look_of(look).unwrap();
            let ShapeMesh { positions, normals, rim, .. } = look_mesh(look);
            let what = format!("{profile:?} at {orientation}, level {level}");
            assert!(!positions.is_empty() && positions.len() % 3 == 0, "{what}");
            let mut volume = 0.0;
            let mut edges: std::collections::HashMap<([i32; 3], [i32; 3]), i32> = std::collections::HashMap::new();
            for (t, n) in positions.chunks_exact(3).zip(normals.chunks_exact(3)) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|p| DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64));
                volume += a.dot(b.cross(c)) / 6.0;
                let facing = (b - a).cross(c - a);
                // (a sliver from a face's middle to a short edge may be too small to have a direction worth testing)
                if facing.length() > 1e-6 {
                    assert!(facing.normalize().distance(DVec3::new(n[0][0] as f64, n[0][1] as f64, n[0][2] as f64)) < 1e-3, "{what}: a triangle faces inwards");
                }
                for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *edges.entry((key(p), key(q))).or_default() += 1;
                }
            }
            for ((p, q), count) in &edges {
                assert_eq!(edges.get(&(*q, *p)), Some(count), "{what}: the edge {p:?} to {q:?} has no face on its other side");
            }
            // a curve of n sides holds sin(2π/n) / (2π/n) of the true curve's area
            let n = sides(level) as f64;
            let expected = match profile {
                Profile::Cylinder | Profile::Wide | Profile::Half | Profile::Corner | Profile::Footed | Profile::Lipped | Profile::DishRound | Profile::DishRoundCorner => profile.share() * (std::f64::consts::TAU / n).sin() / (std::f64::consts::TAU / n),
                _ => profile.share(),
            };
            assert!((volume - expected).abs() < 1e-5, "{what}: volume {volume}, expected {expected}");
            // lines: the triangles whose edge on the rim is drawn, and of them those that run up z
            let lines_up = positions.chunks_exact(3).zip(rim.chunks_exact(3)).filter(|(t, r)| r[1] == 0.0 && (t[1][0] - t[2][0]).abs() < 1e-6 && (t[1][1] - t[2][1]).abs() < 1e-6).count();
            if orientation == brickloft_core::shapes::UPRIGHT {
                match profile {
                    Profile::Cylinder | Profile::Wide => assert_eq!(lines_up, 0, "{what}: a line down the side of a pole"),
                    // (each of its eight upright edges, from the face on either side)
                    Profile::Octagon => assert_eq!(lines_up, 16, "{what}"),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod composed {
    use super::*;
    use brickloft_core::shapes::{CellBrick, CUBE, ORIENT};
    use brickloft_core::special::{each_drawn, Piece, Special};

    /// A composed plate drawn in its parts, at several sizes and turns, is
    /// one closed surface: once the faces on the planes where two parts
    /// meet are taken out (they are inside it), every edge of a triangle is
    /// an edge of another going the other way, so the parts meet with no
    /// crack, and no line is drawn along those planes.
    #[test]
    fn a_composed_plate_in_parts_is_closed() {
        for piece in [Piece::DishRound, Piece::DishSquare, Piece::Lattice] {
            let tall = if piece == Piece::Lattice { 1 } else { 2 };
            for size in [[5, 5, tall], [10, 10, tall], [15, 15, tall], [10, 20, tall], [5, 15, tall], [25, 10, tall]] {
                for o in [brickloft_core::shapes::UPRIGHT, 13] {
                    let perm = ORIENT[o as usize].perm;
                    let ext = [0, 1, 2].map(|i| size[perm[i] as usize]);
                    let brick = CellBrick { mask: CUBE, special: Special::new(piece, o), min: [0; 3], ext };
                    let what = format!("{piece:?} at {size:?} turned {o}");
                    let key = |p: [f64; 3]| p.map(|v| (v * 1000.0).round() as i64);
                    let mut edges: std::collections::HashMap<([i64; 3], [i64; 3]), i32> = std::collections::HashMap::new();
                    each_drawn(&brick, |look, lo, part| {
                        let mesh = look_mesh(look);
                        // (a plane of the part's box inside the brick's box: where it meets another part)
                        let inner = |p: [f32; 3]| (0..3).any(|k| [lo[k], lo[k] + part[k]].iter().any(|&at| at > 1e-4 && at < 1.0 - 1e-4 && (lo[k] + p[k] * part[k] - at).abs() < 1e-5));
                        for (t, rim) in mesh.positions.chunks_exact(3).zip(mesh.rim.chunks_exact(3)) {
                            let seam = (0..3).any(|k| [lo[k], lo[k] + part[k]].iter().any(|&at| at > 1e-4 && at < 1.0 - 1e-4 && t.iter().all(|p| (lo[k] + p[k] * part[k] - at).abs() < 1e-5)));
                            if seam {
                                continue;
                            }
                            // (no line along an edge where two parts meet)
                            if rim[1] == 0.0 {
                                assert!(!(inner(t[1]) && inner(t[2]) && (0..3).any(|k| (t[1][k] - t[2][k]).abs() < 1e-6 && [lo[k], lo[k] + part[k]].iter().any(|&at| at > 1e-4 && at < 1.0 - 1e-4 && (lo[k] + t[1][k] * part[k] - at).abs() < 1e-5))), "{what}: a line where two parts meet");
                            }
                            let world = [t[0], t[1], t[2]].map(|p| [0, 1, 2].map(|k| ((lo[k] + p[k] * part[k]) * ext[k] as f32) as f64));
                            for (p, q) in [(world[0], world[1]), (world[1], world[2]), (world[2], world[0])] {
                                *edges.entry((key(p), key(q))).or_default() += 1;
                            }
                        }
                    });
                    assert!(!edges.is_empty(), "{what}");
                    for ((p, q), count) in &edges {
                        assert_eq!(edges.get(&(*q, *p)), Some(count), "{what}: the edge {p:?} to {q:?} has no face on its other side");
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod marks {
    use super::*;
    use brickloft_core::special::{look_of, looks, Piece, Special, LIP};

    /// Stud marks are on the ends of the round bricks and plates, 1x1 and
    /// 2x2, alone: no microbrick, pole or other piece carries one, and the meshes three-d is given
    /// for every other look are as they were before there were marks (the
    /// rim and 0, and no vertex colours). A round brick upright has its top
    /// mark on its top end and its underside mark under it; upside down or
    /// on its side the marks go with its ends; a round plate's top mark is
    /// on its lip; a 2x2's ends are two studs across.
    #[test]
    fn only_the_round_bricks_ends_carry_stud_marks_and_they_turn_with_them() {
        for look in looks() {
            let marked = look_of(look).is_some_and(|(profile, ..)| profile.studs().is_some());
            // (the studded bricks' marks are another kind: see the test after this one)
            if look_of(look).is_some_and(|(profile, ..)| profile.studded()) {
                continue;
            }
            let mesh = look_mesh(look);
            assert_eq!(mesh.decal.len(), mesh.positions.len());
            let (uvs, alpha) = mesh.packed();
            if !marked {
                assert!(mesh.decal.iter().all(|d| *d == [0.0; 3]), "look {look} has a mark");
                assert!(alpha.is_none() && uvs.iter().zip(&mesh.rim).all(|(uv, rim)| *uv == [*rim, 0.0]), "look {look}: its mesh for three-d has changed");
                continue;
            }
            assert!(look_of(look).unwrap().0.studs().unwrap() as f32 <= MARKED_ACROSS);
            let alpha = alpha.expect("a marked look carries its marks in its vertex colour's alpha");
            for ((uv, a), d) in uvs.iter().zip(&alpha).zip(&mesh.decal) {
                // (as the shader reads them, after three-d's 1 - v)
                let (code, across) = (1.0 - uv[1], *a as f32 / 255.0 * MARKED_ACROSS);
                if d[0] == 0.0 {
                    assert!(uv[1] == 0.0 && *a == 255, "look {look}: a face with no mark carries one");
                } else {
                    // (the shader's bands: 10 to 12 a top, 20 to 22 an underside)
                    let band = code - 10.0 * (d[0] - 1.0);
                    assert!((code - (10.0 * d[0] + d[1])).abs() < 1e-4 && (9.5..12.5).contains(&band) && (across - d[2]).abs() <= MARKED_ACROSS / 510.0 + 1e-6, "look {look}: {d:?} packed as {uv:?}, {a}");
                }
            }
        }
        // each marked triangle: its mark, the middle of its z, of its x, and how far across the end its corners reach, least and most
        let ends = |piece: Piece, orientation: u8, ext: [i32; 3]| -> Vec<(f32, f32, f32, f32, f32)> {
            let mesh = look_mesh(Special::new(piece, orientation).look(ext).unwrap());
            mesh.positions.chunks_exact(3).zip(mesh.decal.chunks_exact(3)).filter(|(_, d)| d[0][0] > 0.0).map(|(t, d)| (d[0][0], t.iter().map(|p| p[2]).sum::<f32>() / 3.0, t.iter().map(|p| p[0]).sum::<f32>() / 3.0, d.iter().map(|v| v[1].min(v[2])).fold(f32::MAX, f32::min), d.iter().map(|v| v[1].max(v[2])).fold(0.0f32, f32::max))).collect()
        };
        let up = ends(Piece::Round, 16, [5, 5, 6]);
        assert!(up.iter().any(|e| e.0 == 1.0) && up.iter().any(|e| e.0 == 2.0));
        assert!(up.iter().all(|e| if e.0 == 1.0 { e.1 > 0.999 } else { e.1 < 0.001 }) && up.iter().all(|e| e.4 <= 1.0001));
        // the round plate: its top mark on the lip alone, and none on the ring round it
        let plate = ends(Piece::RoundPlate, 16, [5, 5, 2]);
        let lip = (0.5 - 0.5 * LIP as f32 - 1e-4, 0.5 + 0.5 * LIP as f32 + 1e-4);
        assert!(plate.iter().any(|e| e.0 == 1.0) && plate.iter().any(|e| e.0 == 2.0));
        assert!(plate.iter().filter(|e| e.0 == 1.0).all(|e| e.1 > 0.999 && e.3 >= lip.0 && e.4 <= lip.1));
        // the 2x2 round plate and brick upright, then the brick upside down (Z- 0): its marks the other way round, two studs across
        for height in [2, 6] {
            let wide = ends(Piece::RoundWide, 16, [10, 10, height]);
            assert!(wide.iter().any(|e| e.0 == 1.0) && wide.iter().any(|e| e.0 == 2.0) && wide.iter().all(|e| if e.0 == 1.0 { e.1 > 0.999 } else { e.1 < 0.001 }));
        }
        let down = ends(Piece::RoundWide, 20, [10, 10, 6]);
        assert!(down.iter().any(|e| e.0 == 2.0) && down.iter().all(|e| if e.0 == 2.0 { e.1 > 0.999 } else { e.1 < 0.001 }));
        assert!(down.iter().any(|e| e.4 > 1.5), "a 2x2 end is two studs across");
        // on its side along x (X+ 270): its ends face along x
        let side = ends(Piece::RoundPlate, 3, [2, 5, 5]);
        assert!(!side.is_empty() && side.iter().all(|e| e.2 < 0.001 || e.2 > 0.999));
        // a pole has none, though it is the 2x2's cylinder, upright or upside down
        assert!(ends(Piece::Pole, 16, [10, 10, 6]).is_empty() && ends(Piece::Pole, 20, [10, 10, 6]).is_empty());
    }

    /// A studded brick's marks, turned every way: studs on the face its own
    /// top is turned to and inlets on the face opposite, both looking along
    /// the world axis the mesh names, each corner where it is across the
    /// box along the next two axes; dots on a ramp's slope and nowhere
    /// else; no mark on any other face. Packed for three-d as the shader
    /// reads them: the mark in the first coordinate's tens over the rim,
    /// the corner's place in the second (as 1 - v) and the alpha, 0 or 255.
    #[test]
    fn a_studded_bricks_marks_are_on_its_top_and_underside_turned_with_it() {
        for piece in [Piece::Studded, Piece::Ramp, Piece::RampCorner] {
            for o in 0..24u8 {
                // (at the least size each is drawn whole, in one look)
                let ext = brickloft_core::shapes::ORIENT[o as usize].perm.map(|a| [10, 10, 2][a as usize]);
                let look = Special::new(piece, o).look(ext).unwrap();
                let mesh = look_mesh(look);
                let k = (0..3).find(|&i| brickloft_core::shapes::ORIENT[o as usize].perm[i] == 2).unwrap();
                assert_eq!(stud_axis(&mesh), Some(k), "{piece:?} at {o}");
                assert_eq!(look_stud_axis(look), Some(k));
                // which way the top looks: + along k unless the turn negates it
                let top_high = brickloft_core::shapes::ORIENT[o as usize].neg >> k & 1 == 0;
                let (uvs, alpha) = mesh.packed();
                let alpha = alpha.expect("studded marks ride in the alpha");
                let mut seen = [0; 3];
                for t in 0..mesh.positions.len() / 3 {
                    let d = mesh.decal[3 * t];
                    let n = mesh.normals[3 * t];
                    let corners = &mesh.positions[3 * t..3 * t + 3];
                    match d[0] {
                        0.0 => {}
                        code if code == STUD_TOP + k as f32 || code == STUD_UNDER + k as f32 => {
                            let top = code < STUD_UNDER;
                            seen[!top as usize] += 1;
                            assert!((n[k].abs() - 1.0).abs() < 1e-5 && (n[k] > 0.0) == (top == top_high), "{piece:?} at {o}: a mark on a face looking {n:?}");
                            let at = if top == top_high { 1.0 } else { 0.0 };
                            assert!(corners.iter().all(|c| (c[k] - at).abs() < 1e-5), "{piece:?} at {o}: a mark off its end");
                            for v in 0..3 {
                                let (c, dv, uv, a) = (corners[v], mesh.decal[3 * t + v], uvs[3 * t + v], alpha[3 * t + v]);
                                assert_eq!((dv[1], dv[2]), (c[(k + 1) % 3], c[(k + 2) % 3]));
                                assert!((uv[0] - (mesh.rim[3 * t + v] + if top { 30.0 } else { 40.0 })).abs() < 1e-6 && (1.0 - uv[1] - dv[1]).abs() < 1e-6 && a as f32 == (dv[2] * 255.0).round());
                            }
                        }
                        code if code == DOTTED => {
                            seen[2] += 1;
                            assert!(piece != Piece::Studded && n[k].abs() > 0.01 && n[k].abs() < 0.99, "{piece:?} at {o}: dots off the slope");
                            assert!((uvs[3 * t][0] - (mesh.rim[3 * t] + 50.0)).abs() < 1e-6);
                        }
                        code => panic!("{piece:?} at {o}: a mark {code}"),
                    }
                }
                assert!(seen[0] > 0 && seen[1] > 0 && (seen[2] > 0) == (piece != Piece::Studded), "{piece:?} at {o}: {seen:?}");
            }
        }
        // a ramp's parts at a larger size: studs on its flat, inlets under the flat and the lip, dots on the slope
        let ramp = brickloft_core::shapes::CellBrick { mask: brickloft_core::shapes::CUBE, special: Special::new(Piece::Ramp, 16), min: [0; 3], ext: [25, 10, 6] };
        let mut marks = Vec::new();
        brickloft_core::special::each_drawn(&ramp, |look, _, _| marks.push(look_mesh(look).decal.iter().map(|d| d[0] as u32).collect::<std::collections::BTreeSet<_>>()));
        assert_eq!(marks.len(), 3);
        assert!(marks[0].contains(&32) && marks[0].contains(&42) && marks[1].contains(&42) && !marks[1].contains(&32) && marks[2].contains(&50) && !marks[2].contains(&32));
    }
}

