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

use crate::faces::{self, Index};
use crate::tiles::{Drawn, Key};
use std::collections::BTreeMap;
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

/// The cube's mesh as [`indexed`] gives it, but with each face two
/// triangles of its four corners, 24 corners where the faces cut from
/// their middles are 30: the vertex shader's work goes by the corners it
/// is given, not by the triangles they make (the Vulkan branch's spike,
/// docs/plan/rendering.md, "What the spike found": an indexed cube of 24
/// corners took the large lawn's card time from 13.2 to 9.3 ms). A face's
/// rim, 0 on its edges and 1 at its middle, is no longer a corner's to
/// carry: each corner carries a rim of -1 and where across its face it is
/// (in its stud mark's second and third numbers), and brick.frag works
/// the rim out as the four triangles from the middle had it. The spike
/// found 41% of the large lawn's bricks and 61% of the oak's other corner
/// masks, and most of the rest are cubes.
fn quads() -> (Vec<Vec3>, Vec<f32>, Vec<Vec3>, Vec<f32>, Vec<u32>) {
    let (mut positions, mut rim, mut decal, mut side, mut triangles) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for s in 0..6 {
        let (a, high) = (s / 2, s % 2 == 1);
        let first = positions.len() as u32;
        // (round the face anticlockwise seen from outside it, which the back faces culled go by: the axes after `a` turn that way seen from its high side)
        let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        for k in 0..4 {
            let [p, q] = corners[if high { k } else { 3 - k }];
            let mut at = [0.0f32; 3];
            (at[a], at[(a + 1) % 3], at[(a + 2) % 3]) = (if high { 1.0 } else { 0.0 }, p, q);
            positions.push(vec3(at[0], at[1], at[2]));
            rim.push(-1.0);
            decal.push(vec3(0.0, p, q));
            side.push(s as f32);
        }
        triangles.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    (positions, rim, decal, side, triangles)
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
    colour: InstanceBuffer<Vec4>,
    /// the box round them, before the set is moved to where the form stands
    low: Vec3,
    high: Vec3,
}

/// Whether hidden faces are worked out and left out: only when the
/// environment variable `BRICKLOFT_FACE_BITS` is `1`.
///
/// Measured (docs/performance.md, "Branch A, fewer triangles"), the bits
/// took the card's time for the Blades lawn 1000 by 800 from 11.1 ms to
/// 8.4, and its slowest 1% of frames while brushing from 143 ms to 428:
/// they are worked out on the window's thread when a tile is given to the
/// card, 10 to 20 ms a tile, and a touch gives it several. Until they are
/// worked out on another thread they are off, and every face is drawn.
pub(crate) fn face_bits() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("BRICKLOFT_FACE_BITS").is_ok_and(|v| v == "1"))
}

/// A tile's bricks as they were given, kept so that which of their faces
/// can be seen is worked out again when a tile beside them changes: the
/// covering faces of them all (see `faces`), and each brick's bits.
struct Held {
    bricks: Vec<Drawn>,
    index: Index,
    bits: Vec<u8>,
}

/// Each box a tile's bricks are drawn as, with the faces of it that can
/// be seen, for a renderer to give the card: its look, its low corner and
/// size on the form's lattice, its colour, and its visible-face bits.
/// `bits` are each brick's (see `faces`); a brick with none is left out.
/// Both renderers draw what this gives (`render::vulkan` too).
pub fn parts(bricks: &[Drawn], bits: &[u8], mut each: impl FnMut(u16, [f32; 3], [f32; 3], [u8; 3], u8)) {
    for ((b, colour, half), &bits) in bricks.iter().zip(bits) {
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
            let mut shown = 0u8;
            for side in 0..6 {
                let (a, high) = (side / 2, side % 2 == 1);
                let on_side = if high { lo[a] + part[a] > 1.0 - 1e-4 } else { lo[a] < 1e-4 };
                if !on_side || bits >> side & 1 == 1 {
                    shown |= 1 << side;
                }
            }
            each(look, [0, 1, 2].map(|k| b.min[k] as f32 + off[k] + lo[k] * ext[k]), [0, 1, 2].map(|k| part[k] * ext[k]), *colour, shown);
        });
    }
}

pub struct Bricks {
    context: Context,
    /// by look number: a corner mask, or a pole's, a round or an octagonal brick's look (see `brickloft_core::special::look`)
    shapes: BTreeMap<u16, Shape>,
    held: BTreeMap<Key, Held>,
    transformation: Mat4,
    /// what each of the 256 values of a colour's red, green or blue is as light, which is what the shader works in
    linear: [f32; 256],
    /// instances, triangles and draw calls drawn since [`Bricks::take_drawn`] last asked, for `timing`
    /// (three additions a draw call, whether timing is on or not)
    drawn: std::cell::Cell<[u64; 3]>,
}

impl Bricks {
    pub fn new(context: &Context) -> Bricks {
        // (three-d's own conversion, so a brick is the colour here that it is in the other forms' set)
        let mut linear = [0.0; 256];
        for (value, light) in linear.iter_mut().enumerate() {
            *light = Srgba::new_opaque(value as u8, 0, 0).to_linear_srgb().x;
        }
        Bricks { context: context.clone(), shapes: BTreeMap::new(), held: BTreeMap::new(), transformation: Mat4::identity(), linear, drawn: Default::default() }
    }

    /// Where the form stands, and how its grid is turned: every brick is moved by this.
    pub fn set_transformation(&mut self, transformation: Mat4) {
        self.transformation = transformation;
    }

    /// Give the card the bricks of the tile `key` as they now are, in
    /// place of what it had for that tile; none takes the tile away.
    ///
    /// Which faces can be seen is worked out for the tile's bricks, against
    /// its own and its neighbours' (see `faces`). A brick of a tile beside
    /// it whose box meets the tile's, as it was or as it is, may have a face
    /// hidden or shown by the change: those are worked out again, and their
    /// tile given to the card again only if one changed. (A tile not yet
    /// given its new bricks still shows its old ones, which are what the
    /// faces were worked out against, and when it is given them its
    /// neighbours' edges are worked out again.)
    pub fn set_tile(&mut self, key: Key, bricks: &[Drawn]) {
        if !face_bits() {
            self.held.remove(&key);
            if !bricks.is_empty() {
                self.held.insert(key, Held { bricks: bricks.to_vec(), index: Index::default(), bits: vec![faces::ALL; bricks.len()] });
            }
            return self.upload(key);
        }
        let was = self.held.remove(&key).map(|held| (held.index.low, held.index.high));
        let index = Index::of(bricks);
        let now = (!bricks.is_empty()).then_some((index.low, index.high));
        if now.is_some() {
            let bits = {
                let near: Vec<&Index> = std::iter::once(&index).chain(self.held.values().map(|held| &held.index).filter(|other| other.meets(index.low, index.high))).collect();
                faces::bits(bricks, &near)
            };
            self.held.insert(key, Held { bricks: bricks.to_vec(), index, bits });
        }
        self.upload(key);
        // (the bricks beside the tile, as it reached before and reaches now)
        let reach: Vec<([i32; 3], [i32; 3])> = was.into_iter().chain(now).collect();
        let beside: Vec<Key> = self.held.iter().filter(|(other, held)| **other != key && reach.iter().any(|&(low, high)| held.index.meets(low, high))).map(|(other, _)| *other).collect();
        for other in beside {
            let held = &self.held[&other];
            let near: Vec<&Index> = self.held.values().map(|h| &h.index).filter(|h| h.meets(held.index.low, held.index.high)).collect();
            let mut found = Vec::new();
            let again: Vec<(usize, u8)> = held.bricks.iter().enumerate().filter(|(_, d)| {
                let (lo, hi) = faces::boxed(d);
                reach.iter().any(|&(low, high)| (0..3).all(|k| lo[k] <= high[k] && low[k] <= hi[k]))
            }).map(|(n, d)| (n, faces::bits_of(d, &near, &mut found))).filter(|&(n, bits)| held.bits[n] != bits).collect();
            if !again.is_empty() {
                let held = self.held.get_mut(&other).expect("listed above");
                for (n, bits) in again {
                    held.bits[n] = bits;
                }
                self.upload(other);
            }
        }
    }

    /// Give the card the bricks the tile `key` holds now, with the faces
    /// of each that can be seen; none, if it holds none.
    fn upload(&mut self, key: Key) {
        let (bricks, bits): (&[Drawn], &[u8]) = self.held.get(&key).map_or((&[], &[]), |held| (&held.bricks, &held.bits));
        // Each brick with the others of its shape. Which list a shape's
        // bricks are in is read from a table of the look numbers there can
        // be (the 256 masks, and the round and octagonal bricks' after
        // them), and not looked up in a map for every brick.
        let mut sorted: Vec<(u16, Vec<Vec3>, Vec<Vec3>, Vec<Vec4>)> = Vec::new();
        let mut list_of = vec![usize::MAX; brickloft_core::special::look_count()];
        parts(bricks, bits, |look, at, size, [r, g, blue], shown| {
            let look = look as usize;
            if list_of[look] == usize::MAX {
                list_of[look] = sorted.len();
                sorted.push((look as u16, Vec::new(), Vec::new(), Vec::new()));
            }
            let (_, ats, sizes, colour) = &mut sorted[list_of[look]];
            ats.push(vec3(at[0], at[1], at[2]));
            sizes.push(vec3(size[0], size[1], size[2]));
            // (the visible-face bits in the colour's alpha, which these solid bricks have no other use for: see shaders/brick.vert)
            colour.push(vec4(self.linear[r as usize], self.linear[g as usize], self.linear[blue as usize], shown as f32));
        });
        // (a shape the tile had bricks of and has none of now)
        for (_, shape) in self.shapes.iter_mut().filter(|(look, _)| list_of[**look as usize] == usize::MAX) {
            shape.tiles.remove(&key);
        }
        for (look, at, size, colour) in sorted {
            let context = &self.context;
            let shape = self.shapes.entry(look).or_insert_with(|| {
                let (positions, rim, decal, side, triangles) = if look == brickloft_core::shapes::CUBE as u16 { quads() } else { indexed(&crate::mesh::look_mesh(look)) };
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
                    (batch.low, batch.high) = (low, high);
                }
                None => {
                    shape.tiles.insert(key, Batch { at: InstanceBuffer::new_with_data(context, &at), size: InstanceBuffer::new_with_data(context, &size), colour: InstanceBuffer::new_with_data(context, &colour), low, high });
                }
            }
        }
        self.shapes.retain(|_, shape| !shape.tiles.is_empty());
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
                // (every pass: the colour's alpha says which faces to leave out, in the shadows' and a click's as well)
                program.use_instance_attribute("brick_colour", &batch.colour);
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
