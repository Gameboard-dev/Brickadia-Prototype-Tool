//! The bricks of the form being edited, as the graphics card is given
//! them: for each brick its corner, its size and its colour, and nothing
//! worked out for it here.
//!
//! The view drew every brick through three-d's `InstancedMesh`, one mesh
//! for each brick shape, and the other forms' bricks are drawn so still.
//! That mesh is made for instances placed any way at all: each has a whole
//! matrix, and when the instances are set it copies them, turns each
//! instance's box by its matrix to find the box round them all, splits
//! every matrix into three attributes and converts every colour with a
//! power function. Measured on a lawn of 28,000 bricks that was 11 to 17
//! ms each time the lawn changed, which was every touch of the brush; and
//! each mesh is drawn as an object of its own, which sets every light's
//! uniforms again, about 45 microseconds a mesh a frame (144 meshes took
//! 6.4 to 7.8 ms a frame to draw where 13 took 1.2).
//!
//! A brick is a box on the lattice: a corner, a size and a colour, ten
//! numbers, which the vertex shader (shaders/brick.vert) makes a place of
//! with one multiply and one add. So this is one object for all the
//! shapes: the lights are set once, and each shape is drawn with one call
//! for each tile of ground the form is divided into (see `tiles`), usually
//! one. Measured on the same lawn: 1.0 to 1.5 ms to give the card every
//! brick again, after 0.8 to find that they had changed, and a frame is
//! drawn in 0.9 ms of the processor's time (see docs/performance.md).
//!
//! Only the form being edited, since its grid's turn is one matrix for the
//! whole set. The other forms may each stand on a grid at an angle of its
//! own, which is a matrix an instance, and they are given to the card
//! only when one of them changes.
//!
//! Each shape is drawn by index, each corner once, and each brick carries
//! which of its faces can be seen (see `faces`): the vertex shader leaves
//! out the faces another brick covers, and a brick with none to show is
//! not given to the card. Step 0 found the card limited by the triangles
//! it is given (docs/performance.md, "Step 0"), and most of a lawn's or a
//! tree's faces are where one brick of it meets the next.
//!
//! The bits are in a buffer of their own, a byte a brick, apart from the
//! corner, size and colour. A tile changed is given at once with every
//! face and then again when its bits come, and its neighbours twice with
//! it (see `given`): that second giving, of the same bricks, refilled all
//! three of the other buffers, 15 ms of the 58 from a touch's last build
//! to the screen on the lawn 300 by 240 (docs/performance.md, "Touch to
//! screen, quiet"). Given the same bricks, only the bits are given; a
//! brick given whose bits are now none stays, drawn not at all ([`GONE`]),
//! until the tile is given again in whole when nothing waits ([`Bricks::tidy`]).

use crate::tiles::{Drawn, Key};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use three_d::*;

/// The vertex shader, in its own file so that it is edited, highlighted
/// and checked as GLSL (as the fragment shader is: see `material`).
const VERTEX: &str = include_str!("shaders/brick.vert");

/// One brick shape: its corners, its triangles as three corners each, and
/// the bricks of that shape in each tile.
struct Shape {
    positions: VertexBuffer<Vec3>,
    rim: VertexBuffer<f32>,
    /// the stud mark on each vertex's face, if any (see `mesh::ShapeMesh::decal`)
    decal: VertexBuffer<Vec3>,
    /// which side of the unit box each corner's face lies in, numbered as the visible-face bits are, or [`NO_SIDE`]
    side: VertexBuffer<f32>,
    triangles: ElementBuffer<u32>,
    tiles: BTreeMap<Key, Batch>,
}

/// The side of a corner whose face lies in no side of its box (a slope, a
/// curve, a part's face inside its piece): never left out.
const NO_SIDE: f32 = 6.0;

/// A shape's mesh with each corner once: its corners' places, rims, stud
/// marks and sides, and its triangles as three corners each.
///
/// `mesh::look_mesh` gives three corners for every triangle, and each face
/// is a fan of triangles from its middle, so a cube's six faces are 24
/// triangles and 72 corners, of which 30 differ: drawn by index, the vertex
/// shader runs for a corner once, and not once for each triangle it is in.
/// A corner is the same corner only with the same normal as well, so each
/// face keeps corners of its own: they say how near the rim of their own
/// face they are, and which side the face is in, by which a face hidden by
/// its neighbour is left out (see `shaders/brick.vert`). Indices of 32
/// bits, not 16: a round brick at its finest is a few hundred corners, and
/// the index is a small part of what the card reads for a corner.
fn indexed(mesh: &crate::mesh::ShapeMesh) -> (Vec<Vec3>, Vec<f32>, Vec<Vec3>, Vec<f32>, Vec<u32>) {
    let (mut positions, mut rim, mut decal, mut side, mut triangles) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::with_capacity(mesh.positions.len()));
    let mut seen: std::collections::HashMap<[u32; 10], u32> = std::collections::HashMap::new();
    for n in 0..mesh.positions.len() {
        let (p, normal, d) = (mesh.positions[n], mesh.normals[n], mesh.decal[n]);
        let key = [p[0], p[1], p[2], normal[0], normal[1], normal[2], mesh.rim[n], d[0], d[1], d[2]].map(f32::to_bits);
        let corner = *seen.entry(key).or_insert_with(|| {
            positions.push(vec3(p[0], p[1], p[2]));
            rim.push(mesh.rim[n]);
            decal.push(vec3(d[0], d[1], d[2]));
            side.push(side_of(p, normal));
            (positions.len() - 1) as u32
        });
        triangles.push(corner);
    }
    (positions, rim, decal, side, triangles)
}

/// A corner mask's mesh as [`indexed`] gives it, but with each face drawn
/// from its own corners alone, and not cut into triangles from its middle:
/// a square face two triangles of four corners where it was four of five,
/// a three-cornered face one triangle of three where it was three of four.
/// The vertex shader's work goes by the corners it is given, not by the
/// triangles they make (the Vulkan branch's spike, docs/plan/rendering.md,
/// "What the spike found": an indexed cube of 24 corners took the large
/// lawn's card time from 13.2 to 9.3 ms). So a cube is 24 corners where it
/// was 30, and a ramp or a wedge 18 where it was 23. The spike found 41% of
/// the large lawn's bricks and 61% of the oak's corner masks other than
/// the cube.
///
/// A face's rim, 0 on its edges and 1 at its middle, is no longer a
/// corner's to carry: each corner carries where across its face it is (in
/// its stud mark's second and third numbers) and a rim below 0 that says
/// how, and brick.frag works the rim out as the triangles from the middle
/// had it. Every face of a corner mask has its corners at corners of the
/// unit box, and a plane holds at most four of those, which make a
/// rectangle; so a face is a triangle or a parallelogram, and either is
/// the same shape on every brick, however it is stretched:
///
/// - a parallelogram (rim -1): its corners at 0,0, 1,0, 1,1 and 0,1 across
///   it, and its rim 1 - the larger of |2u - 1| and |2v - 1|, which is the
///   weight of the middle in the triangle from the middle the pixel is in;
/// - a triangle (rim -2): its corners at 1,0, 0,1 and 0,0, which are its
///   barycentric weights u, v and 1 - u - v, and its rim 3 times the least
///   of them, which is the weight of its middle in the same way.
///
/// None where the mesh is not of such faces, or carries a mark: that shape
/// is drawn as [`indexed`] gives it.
fn corners(mesh: &crate::mesh::ShapeMesh) -> Option<(Vec<Vec3>, Vec<f32>, Vec<Vec3>, Vec<f32>, Vec<u32>)> {
    let (mut positions, mut rim, mut decal, mut side, mut triangles) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    if mesh.decal.iter().any(|d| *d != [0.0; 3]) || mesh.positions.len() % 3 != 0 {
        return None;
    }
    let mut t = 0;
    while t < mesh.positions.len() {
        // (a face's triangles come together, each its middle, then two of its corners in turn round it: see `mesh::shape_mesh`)
        let (middle, normal) = (mesh.positions[t], mesh.normals[t]);
        let mut ring: Vec<[f32; 3]> = Vec::new();
        while t < mesh.positions.len() && mesh.positions[t] == middle && mesh.normals[t] == normal && mesh.rim[t] == 1.0 {
            ring.push(mesh.positions[t + 1]);
            t += 3;
        }
        let across: &[[f32; 2]] = match ring.len() {
            3 => &[[1.0, 0.0], [0.0, 1.0], [0.0, 0.0]],
            4 if (0..3).all(|k| (ring[0][k] + ring[2][k] - ring[1][k] - ring[3][k]).abs() < 1e-5) => &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            _ => return None,
        };
        let first = positions.len() as u32;
        for (p, [u, v]) in ring.iter().zip(across) {
            positions.push(vec3(p[0], p[1], p[2]));
            rim.push(if ring.len() == 3 { -2.0 } else { -1.0 });
            decal.push(vec3(0.0, *u, *v));
            side.push(side_of(*p, normal));
        }
        // (round the face as the triangles from its middle went, which the back faces culled go by)
        for k in 1..ring.len() as u32 - 1 {
            triangles.extend([first, first + k, first + k + 1]);
        }
    }
    Some((positions, rim, decal, side, triangles))
}

/// A look's corners and its triangles, three corners each, as the bricks
/// seen through are drawn (see `through`): from its faces' corners where
/// [`corners`] can, each corner once, and nothing of rims or marks, which
/// the bricks seen through do not draw; with the side of its box each
/// corner's face lies in, so that the faces glass of one colour hides
/// (`faces::seen_bits`) can be left out.
pub fn outline(look: u16) -> (Vec<Vec3>, Vec<f32>, Vec<u32>) {
    let mesh = crate::mesh::look_mesh(look);
    let (positions, _, _, side, triangles) = (look < 256).then(|| corners(&mesh)).flatten().unwrap_or_else(|| indexed(&mesh));
    (positions, side, triangles)
}

/// The side of the unit box a corner at `p` of a face looking along
/// `normal` lies in, numbered as the visible-face bits are: where its face
/// looks straight out of the box and lies in the box's side. [`NO_SIDE`]
/// for any other.
fn side_of(p: [f32; 3], normal: [f32; 3]) -> f32 {
    let a = (0..3).max_by(|&i, &j| normal[i].abs().total_cmp(&normal[j].abs())).unwrap_or(0);
    let out = normal[a] > 0.0;
    let at = if out { (p[a] - 1.0).abs() < 1e-4 } else { p[a].abs() < 1e-4 };
    if normal[a].abs() > 0.999 && at { (2 * a + out as usize) as f32 } else { NO_SIDE }
}

/// The bricks of one shape in one tile, as the card has them.
struct Batch {
    at: InstanceBuffer<Vec3>,
    size: InstanceBuffer<Vec3>,
    colour: InstanceBuffer<Vec3>,
    /// each one's faces shown (brick.vert's `brick_bits`), apart from the rest so that new bits alone are a byte a brick
    bits: InstanceBuffer<u8>,
    /// each one's brick, as its number in the tile's bricks times 64 plus the sides of it inside its brick (always drawn), for new bits alone
    from: Vec<u32>,
    /// the box round them, before the set is moved to where the form stands
    low: Vec3,
    high: Vec3,
}

/// A tile's bricks as last given in whole, so that new bits for the same
/// bricks are given alone (see the module's doc).
struct Held {
    /// held as `given` holds it, so it is the same allocation while it is the same bricks
    bricks: Arc<Vec<Drawn>>,
    /// which bricks were given (their bits not none then), a bit each
    kept: Vec<u64>,
    /// the bits last given alone, while a brick given is drawn not at all ([`GONE`]): the tile is then given again in whole by [`Bricks::tidy`]
    loose: Option<Vec<u8>>,
}

/// A brick's faces shown with this bit set: the brick is drawn not at all.
/// It was given, and its bits have since come to none (see [`Held`]).
pub const GONE: u8 = 0b1000_0000;

/// Each box a tile's bricks are drawn as, with the faces of it that can
/// be seen, for a renderer to give the card: its look, its low corner and
/// size on the form's lattice, its colour, and its visible-face bits.
/// `bits` are each brick's (see `faces`); a brick with none is left out.
/// Both renderers draw what this gives (`render::vulkan` too).
pub fn parts(bricks: &[Drawn], bits: &[u8], mut each: impl FnMut(u16, [f32; 3], [f32; 3], [u8; 3], u8)) {
    parts_of(bricks, bits, |look, at, size, colour, shown, _| each(look, at, size, colour, shown));
}

/// [`parts`], with each part's brick as its number in `bricks` times 64,
/// plus the sides of the part inside its brick: its bits are those sides
/// and its brick's, whatever the brick's bits.
fn parts_of(bricks: &[Drawn], bits: &[u8], mut each: impl FnMut(u16, [f32; 3], [f32; 3], [u8; 3], u8, u32)) {
    for (n, ((b, colour, half), &bits)) in bricks.iter().zip(bits).enumerate() {
        // (a brick with no face to show is not drawn at all)
        if bits == 0 {
            continue;
        }
        // (a placed brick a unit off its cells: half a cell further along that axis)
        let off = half.map(|h| if h { 0.5 } else { 0.0 });
        let ext = b.ext.map(|e| e as f32);
        // (in each box it is drawn as: its own for most, a composed plate's parts for one of those, as shares of its box)
        brickloft_core::special::each_drawn(b, |look, lo, part| {
            // A part's side in its brick's side takes the brick's bit;
            // a side of it inside the brick is always drawn (a seam,
            // whose faces are drawn as they were: see `mesh::studded`).
            let mut inside = 0u8;
            for side in 0..6 {
                let (a, high) = (side / 2, side % 2 == 1);
                let on_side = if high { lo[a] + part[a] > 1.0 - 1e-4 } else { lo[a] < 1e-4 };
                if !on_side {
                    inside |= 1 << side;
                }
            }
            each(look, [0, 1, 2].map(|k| b.min[k] as f32 + off[k] + lo[k] * ext[k]), [0, 1, 2].map(|k| part[k] * ext[k]), *colour, inside | bits & ALL_SIDES, (n as u32) << 6 | inside as u32);
        });
    }
}

pub struct Bricks {
    context: Context,
    /// by look number: a corner mask, or a pole's, a round or an octagonal brick's look (see `brickloft_core::special::look`)
    shapes: BTreeMap<u16, Shape>,
    transformation: Mat4,
    /// what each of the 256 values of a colour's red, green or blue is as light, which is what the shader works in
    linear: [f32; 256],
    /// instances, triangles and draw calls drawn since [`Bricks::take_drawn`] last asked, for `timing`
    /// (three additions a draw call, whether timing is on or not)
    drawn: std::cell::Cell<[u64; 3]>,
    /// the camera, in the world, near which hidden faces are drawn (see `given::NEAR`)
    eye: Vec3,
    /// each tile's bricks as last given in whole
    held: BTreeMap<Key, Held>,
    /// the tiles given new bits alone in which a brick is drawn not at all (see [`Bricks::tidy`])
    loose: BTreeSet<Key>,
}

/// The six sides' bits of a brick's visible-face bits (the seventh is `given::BURIED`).
const ALL_SIDES: u8 = crate::faces::ALL;

impl Bricks {
    pub fn new(context: &Context) -> Bricks {
        // (three-d's own conversion, so a brick is the colour here that it is in the other forms' set)
        let mut linear = [0.0; 256];
        for (value, light) in linear.iter_mut().enumerate() {
            *light = Srgba::new_opaque(value as u8, 0, 0).to_linear_srgb().x;
        }
        Bricks { context: context.clone(), shapes: BTreeMap::new(), transformation: Mat4::identity(), linear, drawn: Default::default(), eye: vec3(f32::MAX, f32::MAX, f32::MAX), held: BTreeMap::new(), loose: BTreeSet::new() }
    }

    /// Where the camera is: a brick's hidden faces near it are drawn (see `given::NEAR`).
    pub fn set_eye(&mut self, eye: Vec3) {
        self.eye = eye;
    }

    /// Where the form stands, and how its grid is turned: every brick is moved by this.
    pub fn set_transformation(&mut self, transformation: Mat4) {
        self.transformation = transformation;
    }

    /// Give the card the bricks of the tile `key` as they now are, with
    /// each brick's visible-face bits (see `faces`, worked out on a thread
    /// of their own by `shown`), in place of what it had for that tile;
    /// none takes the tile away. The same bricks as last given (the same
    /// allocation) with no brick shown that was left out are given only
    /// their bits.
    pub fn set_tile(&mut self, key: Key, bricks: &Arc<Vec<Drawn>>, bits: &[u8]) {
        if let Some(held) = self.held.get_mut(&key).filter(|held| Arc::ptr_eq(&held.bricks, bricks) && bits.len() == bricks.len()) {
            if bits.iter().enumerate().all(|(n, &b)| b == 0 || held.kept[n / 64] >> (n % 64) & 1 == 1) {
                let mut gone = false;
                for batch in self.shapes.values_mut().filter_map(|shape| shape.tiles.get_mut(&key)) {
                    let shown: Vec<u8> = batch
                        .from
                        .iter()
                        .map(|&from| match bits[(from >> 6) as usize] {
                            0 => {
                                gone = true;
                                GONE
                            }
                            b => from as u8 & ALL_SIDES | b & ALL_SIDES,
                        })
                        .collect();
                    batch.bits.fill(&shown);
                }
                held.loose = gone.then(|| bits.to_vec());
                if gone {
                    self.loose.insert(key);
                } else {
                    self.loose.remove(&key);
                }
                return;
            }
        }
        self.loose.remove(&key);
        if bricks.is_empty() {
            self.held.remove(&key);
        } else {
            let mut kept = vec![0u64; bricks.len().div_ceil(64)];
            for (n, _) in bits.iter().enumerate().filter(|(_, b)| **b != 0) {
                kept[n / 64] |= 1 << (n % 64);
            }
            self.held.insert(key, Held { bricks: bricks.clone(), kept, loose: None });
        }
        // Each brick with the others of its shape. Which list a shape's
        // bricks are in is read from a table of the look numbers there can
        // be (the 256 masks, and the round and octagonal bricks' after
        // them), and not looked up in a map for every brick.
        type Sorted = (u16, Vec<Vec3>, Vec<Vec3>, Vec<Vec3>, Vec<u8>, Vec<u32>);
        let mut sorted: Vec<Sorted> = Vec::new();
        let mut list_of = vec![usize::MAX; brickloft_core::special::look_count()];
        parts_of(bricks, bits, |look, at, size, [r, g, blue], shown, from| {
            let look = look as usize;
            if list_of[look] == usize::MAX {
                list_of[look] = sorted.len();
                sorted.push((look as u16, Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()));
            }
            let (_, ats, sizes, colour, bits, froms) = &mut sorted[list_of[look]];
            ats.push(vec3(at[0], at[1], at[2]));
            sizes.push(vec3(size[0], size[1], size[2]));
            colour.push(vec3(self.linear[r as usize], self.linear[g as usize], self.linear[blue as usize]));
            bits.push(shown);
            froms.push(from);
        });
        // (a shape the tile had bricks of and has none of now)
        for (_, shape) in self.shapes.iter_mut().filter(|(look, _)| list_of[**look as usize] == usize::MAX) {
            shape.tiles.remove(&key);
        }
        for (look, at, size, colour, bits, from) in sorted {
            let context = &self.context;
            let shape = self.shapes.entry(look).or_insert_with(|| {
                let mesh = crate::mesh::look_mesh(look);
                let (positions, rim, decal, side, triangles) = (look < 256).then(|| corners(&mesh)).flatten().unwrap_or_else(|| indexed(&mesh));
                Shape { positions: VertexBuffer::new_with_data(context, &positions), rim: VertexBuffer::new_with_data(context, &rim), decal: VertexBuffer::new_with_data(context, &decal), side: VertexBuffer::new_with_data(context, &side), triangles: ElementBuffer::new_with_data(context, &triangles), tiles: BTreeMap::new() }
            });
            let low = at.iter().fold(vec3(f32::MAX, f32::MAX, f32::MAX), |low, p| vec3(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)));
            let high = at.iter().zip(&size).fold(vec3(f32::MIN, f32::MIN, f32::MIN), |high, (p, s)| vec3(high.x.max(p.x + s.x), high.y.max(p.y + s.y), high.z.max(p.z + s.z)));
            match shape.tiles.get_mut(&key) {
                // (a buffer the card has already is filled again, which makes none)
                Some(batch) => {
                    batch.at.fill(&at);
                    batch.size.fill(&size);
                    batch.colour.fill(&colour);
                    batch.bits.fill(&bits);
                    (batch.from, batch.low, batch.high) = (from, low, high);
                }
                None => {
                    shape.tiles.insert(key, Batch { at: InstanceBuffer::new_with_data(context, &at), size: InstanceBuffer::new_with_data(context, &size), colour: InstanceBuffer::new_with_data(context, &colour), bits: InstanceBuffer::new_with_data(context, &bits), from, low, high });
                }
            }
        }
        self.shapes.retain(|_, shape| !shape.tiles.is_empty());
    }

    /// Give one tile again in whole whose bricks drawn not at all ([`GONE`])
    /// are still given, so that they are left out: called when nothing
    /// waits to be given, so that it costs a touch nothing. Whether there
    /// was one.
    pub fn tidy(&mut self) -> bool {
        let Some(key) = self.loose.pop_first() else { return false };
        let Some((bricks, bits)) = self.held.get_mut(&key).and_then(|held| Some((held.bricks.clone(), held.loose.take()?))) else { return true };
        self.held.remove(&key);
        self.set_tile(key, &bricks, &bits);
        true
    }

    /// How many bricks the card has.
    pub fn count(&self) -> u32 {
        self.shapes.values().flat_map(|shape| shape.tiles.values()).map(|batch| batch.at.instance_count()).sum()
    }

    /// The instances, triangles and draw calls drawn since this was last asked (see `timing`).
    pub fn take_drawn(&self) -> [u64; 3] {
        self.drawn.take()
    }

    /// How many calls it takes to draw them: one for each shape in each tile.
    pub fn calls(&self) -> usize {
        self.shapes.values().map(|shape| shape.tiles.len()).sum()
    }
}

impl<'a> IntoIterator for &'a Bricks {
    type Item = &'a dyn Geometry;
    type IntoIter = std::iter::Once<&'a dyn Geometry>;

    fn into_iter(self) -> Self::IntoIter {
        std::iter::once(self)
    }
}

impl Geometry for Bricks {
    fn draw(&self, viewer: &dyn Viewer, program: &Program, render_states: RenderStates) {
        program.use_uniform("viewProjection", viewer.projection() * viewer.view());
        program.use_uniform("modelMatrix", self.transformation);
        // (the camera on the lattice, the same in every pass: the shadows' too, where faces inside a solid change nothing, the solid's surface being nearer the sun)
        let eye = self.transformation.invert().unwrap_or(Mat4::identity()) * self.eye.extend(1.0);
        program.use_uniform("nearEye", vec4(eye.x / eye.w, eye.y / eye.w, eye.z / eye.w, crate::given::NEAR));
        // Only the tiles the camera can see. three-d leaves out a whole
        // object outside the view (`RenderTarget::render`), but the form
        // being edited is one object as large as all its tiles, so a lawn
        // seen close up drew every tile of it, behind the camera too. Each
        // tile's box is tested here against the same frustum three-d uses.
        let frustum = Frustum::new(viewer.projection() * viewer.view());
        for shape in self.shapes.values() {
            for batch in shape.tiles.values() {
                if !frustum.contains(AxisAlignedBoundingBox::new_with_positions(&[batch.low, batch.high]).transformed(self.transformation)) {
                    continue;
                }
                // (The shape's own attributes again for each tile, and not once for the shape: a draw call ends by
                // switching every attribute off, so the second tile of a shape was drawn from no corners at all.)
                program.use_vertex_attribute("position", &shape.positions);
                program.use_vertex_attribute("side", &shape.side);
                // (a pass that draws no lines, the shadows' or a click's, has no use for the rim or the colour, and its program has neither)
                if program.requires_attribute("rim") {
                    program.use_vertex_attribute("rim", &shape.rim);
                }
                if program.requires_attribute("decal") {
                    program.use_vertex_attribute("decal", &shape.decal);
                }
                program.use_instance_attribute("brick_at", &batch.at);
                program.use_instance_attribute("brick_size", &batch.size);
                // (every pass: the bits say which faces to leave out, in the shadows' and a click's as well)
                program.use_instance_attribute("brick_bits", &batch.bits);
                if program.requires_attribute("brick_colour") {
                    program.use_instance_attribute("brick_colour", &batch.colour);
                }
                program.draw_elements_instanced(render_states, viewer.viewport(), &shape.triangles, batch.at.instance_count());
                let ([instances, triangles, calls], n) = (self.drawn.get(), batch.at.instance_count() as u64);
                self.drawn.set([instances + n, triangles + n * (shape.triangles.count() / 3) as u64, calls + 1]);
            }
        }
    }

    fn vertex_shader_source(&self) -> String {
        VERTEX.to_string()
    }

    fn id(&self) -> GeometryId {
        // (ids under 0x8000 are left for geometries defined outside three-d)
        GeometryId(0x0B5C)
    }

    fn aabb(&self) -> AxisAlignedBoundingBox {
        let mut all = AxisAlignedBoundingBox::EMPTY;
        for batch in self.shapes.values().flat_map(|shape| shape.tiles.values()) {
            all.expand(&[batch.low, batch.high]);
        }
        all.transformed(self.transformation)
    }

    fn render_with_material(&self, material: &dyn Material, viewer: &dyn Viewer, lights: &[&dyn Light]) {
        if let Err(e) = render_with_material(&self.context, viewer, self, material, lights) {
            panic!("{}", e.to_string());
        }
    }

    fn render_with_effect(&self, material: &dyn Effect, viewer: &dyn Viewer, lights: &[&dyn Light], color_texture: Option<ColorTexture>, depth_texture: Option<DepthTexture>) {
        if let Err(e) = render_with_effect(&self.context, viewer, self, material, lights, color_texture, depth_texture) {
            panic!("{}", e.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every corner mask is drawn from its faces' own corners, in fewer
    /// corners than from their middles, over the same surface, each
    /// triangle facing the way its face does (which the back faces culled
    /// go by).
    #[test]
    fn every_corner_mask_is_drawn_from_its_corners() {
        let area = |p: &[Vec3], t: [u32; 3]| (p[t[1] as usize] - p[t[0] as usize]).cross(p[t[2] as usize] - p[t[0] as usize]);
        let mut shapes = 0;
        for mask in (0..=255u8).filter(|&m| brickloft_core::shapes::shape_info(m).is_some()) {
            let mesh = crate::mesh::shape_mesh(mask);
            let (fan, _, _, _, fan_triangles) = indexed(&mesh);
            let (positions, rim, _, _, triangles) = corners(&mesh).unwrap_or_else(|| panic!("mask {mask:#04x} is not drawn from its corners"));
            assert!(positions.len() < fan.len(), "mask {mask:#04x}: {} corners, from the middles {}", positions.len(), fan.len());
            assert!(rim.iter().all(|r| *r < -0.5));
            let sum = |p: &[Vec3], t: &[u32]| t.chunks(3).map(|t| area(p, [t[0], t[1], t[2]]).magnitude()).sum::<f32>();
            assert!((sum(&positions, &triangles) - sum(&fan, &fan_triangles)).abs() < 1e-4, "mask {mask:#04x}: another surface");
            // (each new triangle faces as the triangles of the fan in the same plane do)
            for t in triangles.chunks(3) {
                let n = area(&positions, [t[0], t[1], t[2]]).normalize();
                let along = fan_triangles.chunks(3).map(|f| area(&fan, [f[0], f[1], f[2]]).normalize()).any(|m| m.dot(n) > 0.999);
                assert!(along, "mask {mask:#04x}: a triangle faces the other way");
            }
            shapes += 1;
        }
        assert!(shapes > 20, "{shapes}");
    }
}
