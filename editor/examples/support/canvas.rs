//! A small canvas that fills triangles a pixel at a time, shared by the
//! examples that draw pictures (`shape_pictures`, `form_picture`).
//!
//! The editor's own renderer needs a window and a graphics card. These
//! pictures are of a few thousand flat triangles at most, which a loop over
//! pixels draws in well under a second with nothing to set up.

// each example uses the part of this it needs
#![allow(dead_code)]

use brickloft_core::DVec3;
use brickloft_editor::mesh::look_mesh;

pub const BRICK: [f64; 3] = [242.0, 199.0, 68.0];
const EDGE: [f64; 3] = [70.0, 52.0, 12.0];
const BOX: [f64; 3] = [140.0, 140.0, 140.0];

pub struct Canvas {
    /// pixels drawn along a side: `fine` for each pixel of the picture
    pub side: usize,
    pub fine: usize,
    /// the point of the scene at the middle of the picture, and how many
    /// drawn pixels one unit of the scene is
    pub middle: DVec3,
    pub scale: f64,
    pub brick: [f64; 3],
    /// how solid what is drawn next is, 1 for wholly: under that it is
    /// laid over what is drawn already and leaves no depth of its own, so
    /// it is to be drawn after everything solid (a pond's water)
    pub solid: f64,
    /// whether faces turned away from the viewer are left out, as the
    /// editor leaves them out of what it draws seen through (`Cull::Back`
    /// on its water meshes): a glass shell then shows its far wall from
    /// inside once, and not its outside and its inside over each other
    pub cull: bool,
    pub colour: Vec<[f64; 4]>,
    pub depth: Vec<f64>,
    pub right: DVec3,
    pub up: DVec3,
    pub towards: DVec3,
}

impl Canvas {
    /// An empty canvas looking along `-towards`, with z up. `scale` is how
    /// many pixels of the picture one unit of the scene is.
    pub fn new(size: usize, fine: usize, middle: DVec3, scale: f64, towards: DVec3) -> Canvas {
        let side = size * fine;
        let right = DVec3::Z.cross(towards).normalize();
        Canvas { side, fine, middle, scale: scale * fine as f64, brick: BRICK, solid: 1.0, cull: false, colour: vec![[0.0; 4]; side * side], depth: vec![f64::NEG_INFINITY; side * side], right, up: towards.cross(right), towards }
    }

    /// Where a point of the scene lands: across, down, and how near.
    fn place(&self, p: DVec3) -> [f64; 3] {
        let p = p - self.middle;
        let half = self.side as f64 / 2.0;
        [half + p.dot(self.right) * self.scale, half - p.dot(self.up) * self.scale, p.dot(self.towards)]
    }

    /// Fill one triangle. `rim` is, per corner, how far it is from the
    /// outline of its face, in box widths: a line is drawn near zero.
    pub fn triangle(&mut self, corners: [DVec3; 3], rim: [f64; 3], shade: f64) {
        let s = corners.map(|c| self.place(c));
        let area = (s[1][0] - s[0][0]) * (s[2][1] - s[0][1]) - (s[2][0] - s[0][0]) * (s[1][1] - s[0][1]);
        if area.abs() < 1e-9 {
            return;
        }
        let low = |k: usize| s.iter().map(|c| c[k]).fold(f64::INFINITY, f64::min).floor().max(0.0) as usize;
        let high = |k: usize| (s.iter().map(|c| c[k]).fold(0.0, f64::max).ceil() as usize).min(self.side - 1);
        for y in low(1)..=high(1) {
            for x in low(0)..=high(0) {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let weight = |a: usize, b: usize| ((s[a][0] - px) * (s[b][1] - py) - (s[b][0] - px) * (s[a][1] - py)) / area;
                let w = [weight(1, 2), weight(2, 0), weight(0, 1)];
                if w.iter().any(|v| *v < 0.0) {
                    continue;
                }
                let near = w[0] * s[0][2] + w[1] * s[1][2] + w[2] * s[2][2];
                let at = y * self.side + x;
                if near <= self.depth[at] {
                    continue;
                }
                let from_rim = w[0] * rim[0] + w[1] * rim[1] + w[2] * rim[2];
                let c = if from_rim < 0.014 { EDGE } else { self.brick.map(|v| v * shade) };
                if self.solid < 1.0 {
                    let (under, a) = (self.colour[at], self.solid);
                    self.colour[at] = if under[3] > 0.0 { [under[0] + (c[0] - under[0]) * a, under[1] + (c[1] - under[1]) * a, under[2] + (c[2] - under[2]) * a, under[3]] } else { [c[0], c[1], c[2], a] };
                    continue;
                }
                self.depth[at] = near;
                self.colour[at] = [c[0], c[1], c[2], 1.0];
            }
        }
    }

    /// A line of the box's outline, drawn only where it is in front of the
    /// shape, so the shape hides the part of its box behind it.
    pub fn line(&mut self, from: DVec3, to: DVec3) {
        let (a, b) = (self.place(from), self.place(to));
        let steps = self.side * 2;
        let reach = self.fine as i64 / 2;
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let p = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (x, y) = (p[0] as i64 + dx, p[1] as i64 + dy);
                    if x < 0 || y < 0 || x >= self.side as i64 || y >= self.side as i64 {
                        continue;
                    }
                    let at = y as usize * self.side + x as usize;
                    if p[2] > self.depth[at] + 0.02 {
                        self.colour[at] = [BOX[0], BOX[1], BOX[2], 1.0];
                    }
                }
            }
        }
    }

    /// The finished picture: each pixel the average of the ones drawn for
    /// it, with see-through where nothing was drawn.
    pub fn pixels(&self) -> Vec<u8> {
        let (fine, size) = (self.fine, self.side / self.fine);
        let mut out = Vec::with_capacity(size * size * 4);
        for y in 0..size {
            for x in 0..size {
                let mut sum = [0.0; 4];
                for fy in 0..fine {
                    for fx in 0..fine {
                        let c = self.colour[(y * fine + fy) * self.side + x * fine + fx];
                        for k in 0..3 {
                            sum[k] += c[k] * c[3];
                        }
                        sum[3] += c[3];
                    }
                }
                for k in 0..3 {
                    out.push(if sum[3] > 0.0 { (sum[k] / sum[3]).round() as u8 } else { 0 });
                }
                out.push((sum[3] / (fine * fine) as f64 * 255.0).round() as u8);
            }
        }
        out
    }
}

impl Canvas {
    /// Draw a brick standing with its low corner at `min`: in the boxes it
    /// is drawn as (a ramp at other than its least size, or a composed
    /// plate, in parts: see `brickloft_core::special::each_drawn`), each
    /// with the studs of a studded brick's top raised on it and the inlets
    /// under it darkened, a stud's mark for every stud across, as the
    /// editor's shader draws them. A ramp's speckle is left out: at the
    /// scale of these pictures its specks are under a pixel.
    pub fn brick(&mut self, brick: &brickloft_core::shapes::CellBrick, min: DVec3) {
        let ext = DVec3::from_array(brick.ext.map(|v| v as f64));
        brickloft_core::special::each_drawn(brick, |look, lo, share| {
            let (lo, share) = (DVec3::from_array(lo.map(f64::from)), DVec3::from_array(share.map(f64::from)));
            let (at, size) = (min + lo * ext, share * ext);
            self.shape(look, at, size);
            self.studs(look, at, size);
        });
    }

    /// The stud marks of the studded faces of look `look` filling the box
    /// from `min`, `ext` along each side (see `brick`): on each such face
    /// that looks towards the viewer, for each stud across it, a square 40%
    /// of the stud across raised on four sloping sides; or under it, a dark
    /// square. Drawn a hair out from the face, so that they are in front.
    fn studs(&mut self, look: u16, min: DVec3, ext: DVec3) {
        let Some(k) = brickloft_editor::mesh::look_stud_axis(look) else { return };
        let mesh = look_mesh(look);
        let stud = brickloft_core::studded::STUD as f64;
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        let light = (self.towards - self.right * 0.6 + DVec3::Z * 0.5).normalize();
        // each studded face once: its corners' box across i and j, which end it is on, and which way it looks
        let mut faces: Vec<([f64; 4], f64, bool)> = Vec::new();
        for t in (0..mesh.positions.len()).step_by(3) {
            let code = mesh.decal[t][0];
            if !(brickloft_editor::mesh::STUD_TOP..brickloft_editor::mesh::DOTTED).contains(&code) {
                continue;
            }
            let p = |v: usize| min + ext * DVec3::from_array(mesh.positions[t + v].map(f64::from));
            let box_ = [0, 1, 2].map(p).iter().fold([f64::MAX, f64::MIN, f64::MAX, f64::MIN], |b, c| [b[0].min(c[i]), b[1].max(c[i]), b[2].min(c[j]), b[3].max(c[j])]);
            let face = (box_, p(0)[k], code >= brickloft_editor::mesh::STUD_UNDER);
            // (the triangles of one face overlap round its middle, and two faces of one look only touch: a ramp corner's two flats)
            match faces.iter_mut().find(|f| (f.1 - face.1).abs() < 1e-6 && f.2 == face.2 && f.0[0] < face.0[1] - 1e-6 && face.0[0] < f.0[1] - 1e-6 && f.0[2] < face.0[3] - 1e-6 && face.0[2] < f.0[3] - 1e-6) {
                Some(f) => f.0 = [f.0[0].min(face.0[0]), f.0[1].max(face.0[1]), f.0[2].min(face.0[2]), f.0[3].max(face.0[3])],
                None => faces.push(face),
            }
        }
        for (b, level, under) in faces {
            // the way the face looks: out of the box, along k
            let out = if (level - min[k]).abs() < 1e-6 { -1.0 } else { 1.0 };
            let mut normal = DVec3::ZERO;
            normal[k] = out;
            if normal.dot(self.towards) <= 0.0 {
                continue;
            }
            let point = |u: f64, v: f64| {
                let mut q = DVec3::ZERO;
                (q[i], q[j], q[k]) = (u, v, level + out * 0.02);
                q
            };
            let lit = |n: DVec3| 0.5 + 0.5 * n.normalize().dot(light).max(0.0);
            // (studs counted from the box's corner, which a part's face starts a whole number of studs from)
            let (first_u, first_v) = (min[i] + ((b[0] - min[i]) / stud).round() * stud, min[j] + ((b[2] - min[j]) / stud).round() * stud);
            let mut u = first_u;
            while u + stud <= b[1] + 1e-6 {
                let mut v = first_v;
                while v + stud <= b[3] + 1e-6 {
                    let (cu, cv) = (u + stud / 2.0, v + stud / 2.0);
                    let square = |w: f64| [point(cu - w, cv - w), point(cu + w, cv - w), point(cu + w, cv + w), point(cu - w, cv + w)];
                    let (inner, outer) = (square(0.2 * stud), square(0.5 * stud));
                    let none = [1.0; 3];
                    if under {
                        let shade = lit(normal) * 0.22;
                        self.triangle([inner[0], inner[1], inner[2]], none, shade);
                        self.triangle([inner[0], inner[2], inner[3]], none, shade);
                    } else {
                        let mut across = [DVec3::ZERO; 2];
                        across[0][i] = 1.0;
                        across[1][j] = 1.0;
                        // the four sloping sides, each tilted out along the way it faces
                        for (from, way) in [(0, -across[1]), (1, across[0]), (2, across[1]), (3, -across[0])] {
                            let to = (from + 1) % 4;
                            let shade = lit(normal + way * 0.7);
                            self.triangle([inner[from], outer[from], outer[to]], none, shade);
                            self.triangle([inner[from], outer[to], inner[to]], none, shade);
                        }
                    }
                    v += stud;
                }
                u += stud;
            }
        }
    }

    /// Draw the shape with look number `look` (a corner mask, or a pole's,
    /// a round or an octagonal brick's: see `brickloft_core::special::look`) filling the box from `min`,
    /// `ext` along each side, lit from over the viewer's left shoulder.
    pub fn shape(&mut self, look: u16, min: DVec3, ext: DVec3) {
        let light = (self.towards - self.right * 0.6 + DVec3::Z * 0.5).normalize();
        let mesh = look_mesh(look);
        let point = |i: usize| min + ext * DVec3::new(mesh.positions[i][0] as f64, mesh.positions[i][1] as f64, mesh.positions[i][2] as f64);
        // edge lines are drawn within 0.014 of a unit of a face's outline (see
        // `triangle`), which suits one shape filling the picture; in a picture
        // of a whole form that is narrowed to about a pixel and a half
        let thin = (0.014 * self.scale / (1.5 * self.fine as f64)).max(1.0);
        for t in (0..mesh.positions.len()).step_by(3) {
            let corners = [point(t), point(t + 1), point(t + 2)];
            // a stretched box tilts its sloped faces, so the face's direction
            // is taken from the stretched triangle; the mesh's own says which
            // side of it is out
            let unit = DVec3::new(mesh.normals[t][0] as f64, mesh.normals[t][1] as f64, mesh.normals[t][2] as f64);
            let mut normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize();
            if normal.dot(unit / ext) < 0.0 {
                normal = -normal;
            }
            if self.cull && normal.dot(self.towards) <= 0.0 {
                continue;
            }
            // the mesh marks the face's middle 1 and its outline 0; the middle
            // is this far from the outline, which turns the mark into a distance
            let along = (corners[2] - corners[1]).normalize();
            let height = (corners[0] - corners[1]).cross(along).length();
            let rim = [0, 1, 2].map(|k| mesh.rim[t + k] as f64 * height * thin);
            self.triangle(corners, rim, 0.5 + 0.5 * normal.dot(light).max(0.0));
        }
    }
}
