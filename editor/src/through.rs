//! The bricks seen through, water, glass and the ghosts of a form taken
//! away, kept by tile and drawn far to near a tile at a time.
//!
//! They were three-d's `InstancedMesh`, one for each look in each layer,
//! which at every move of the camera sorts every instance by its distance
//! from it and gives the card all of them again, each colour put through
//! a power function on the way: 17.7 ms of the processor at every frame of
//! flying with the lawn 300 by 240 made see-through (docs/performance.md,
//! "Other things found"). Here a layer's bricks are kept in tiles of
//! space, given to the card once when they change, and each frame orders
//! the tiles (a few dozen) and not the bricks.
//!
//! Within a tile the bricks are drawn in the order they were given, which
//! is right whatever the order where every brick of the tile is one
//! colour and alpha: laying a colour over itself at one alpha comes to the
//! same whichever is laid first. Water is one colour, and a lawn coloured
//! see-through mostly so. A tile with more than one is sorted far to near
//! again when the camera has turned round it or neared it by enough to
//! change what is in front, a few tiles a frame (see [`Through::arrange`]).
//!
//! A click on one says its form: each brick's instance is numbered across
//! the whole layer (the shader adds the batch's first number, `first`),
//! and the form of each is kept by that number.

use crate::render::Seen;
use std::collections::BTreeMap;
use three_d::*;

/// The vertex shader, in its own file (see `bricks`).
const VERTEX: &str = include_str!("shaders/through.vert");

/// How many bricks of tiles of more than one colour are sorted again in a
/// frame at most: at some 50 ns a brick to sort and give the card, about
/// 1 ms, so that turning the camera round a large mixed piece of glass
/// spreads its sorting over a few frames and does not stall one.
const SORT_A_FRAME: usize = 20_000;

/// How far the camera may turn round a tile's middle, in radians, or how
/// much nearer or further it may come as a share of its distance, before a
/// tile of more than one colour is sorted again.
const TURN: f32 = 0.15;
const NEAR: f32 = 0.25;

/// The tiles a layer is cut into along its longer side on the ground, at
/// most: each tile costs a draw call for each look in it at every frame
/// (some 10 microseconds each in three-d), and cut 8 ways along each of
/// three axes the lawn 300 by 240 made see-through took 4.8 ms a frame
/// still where its meshes a look took 1.7.
const ACROSS: f32 = 4.0;

/// One look's shape: its corners and its triangles (see `bricks::outline`).
struct Look {
    positions: VertexBuffer<Vec3>,
    triangles: ElementBuffer<u32>,
}

/// The bricks of one look in one tile, as the card has them, and as they
/// were given, to sort them again.
struct Batch {
    look: u16,
    rows: [InstanceBuffer<Vec4>; 3],
    colour: InstanceBuffer<Vec4>,
    /// the number of its first brick among the layer's (see the top of this file)
    first: u32,
    at: Vec<Mat4>,
    colours: Vec<Vec4>,
}

struct Tile {
    low: Vec3,
    high: Vec3,
    batches: Vec<Batch>,
    /// whether its bricks are of more than one colour or alpha, and so must be drawn far to near
    mixed: bool,
    /// where the camera was when its bricks were last sorted
    sorted_from: Option<Vec3>,
}

pub struct Through {
    context: Context,
    looks: BTreeMap<u16, Look>,
    tiles: Vec<Tile>,
    /// the form of each brick, by its number among the layer's
    pub owners: Vec<usize>,
    transformation: Mat4,
    /// what each of the 256 values of a colour's red, green or blue is as light (three-d's conversion, as `bricks` has it)
    linear: [f32; 256],
}

impl Through {
    pub fn new(context: &Context) -> Through {
        let mut linear = [0.0; 256];
        for (value, light) in linear.iter_mut().enumerate() {
            *light = Srgba::new_opaque(value as u8, 0, 0).to_linear_srgb().x;
        }
        Through { context: context.clone(), looks: BTreeMap::new(), tiles: Vec::new(), owners: Vec::new(), transformation: Mat4::identity(), linear }
    }

    /// How many bricks it has.
    pub fn count(&self) -> usize {
        self.owners.len()
    }

    /// Where the set stands, and how its grid is turned.
    pub fn set_transformation(&mut self, transformation: Mat4) {
        self.transformation = transformation;
    }

    /// The layer's bricks as they now are, in place of what it had.
    pub fn set(&mut self, bricks: &[Seen]) {
        self.tiles.clear();
        self.owners.clear();
        if bricks.is_empty() {
            return;
        }
        // (the tiles: squares of ground, as many along the longer side of the bricks' box as `ACROSS`, by where each brick's corner is)
        let corner = |b: &Seen| b.at.w.truncate();
        let (low, high) = bricks.iter().fold((vec3(f32::MAX, f32::MAX, f32::MAX), vec3(f32::MIN, f32::MIN, f32::MIN)), |(lo, hi), b| {
            let p = corner(b);
            (vec3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z)), vec3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z)))
        });
        let side = ((high - low).x.max((high - low).y) / ACROSS).max(16.0);
        let key = |b: &Seen| {
            let p = (corner(b) - low) / side;
            [p.x as i32, p.y as i32, 0]
        };
        let mut by_tile: BTreeMap<([i32; 3], u16), Vec<&Seen>> = BTreeMap::new();
        for b in bricks {
            by_tile.entry((key(b), b.look)).or_default().push(b);
        }
        let mut tiles: BTreeMap<[i32; 3], Tile> = BTreeMap::new();
        for ((tile, look), list) in by_tile {
            let context = &self.context;
            self.looks.entry(look).or_insert_with(|| {
                let (positions, triangles) = crate::bricks::outline(look);
                Look { positions: VertexBuffer::new_with_data(context, &positions), triangles: ElementBuffer::new_with_data(context, &triangles) }
            });
            let at: Vec<Mat4> = list.iter().map(|b| b.at).collect();
            let colours: Vec<Vec4> = list.iter().map(|b| vec4(self.linear[b.colour[0] as usize], self.linear[b.colour[1] as usize], self.linear[b.colour[2] as usize], b.colour[3] as f32 / 255.0)).collect();
            let first = self.owners.len() as u32;
            self.owners.extend(list.iter().map(|b| b.form));
            let into = tiles.entry(tile).or_insert_with(|| Tile { low: vec3(f32::MAX, f32::MAX, f32::MAX), high: vec3(f32::MIN, f32::MIN, f32::MIN), batches: Vec::new(), mixed: false, sorted_from: None });
            // (the tile's box, from each brick's unit box's eight corners turned and stretched by its matrix)
            for m in &at {
                for c in 0..8 {
                    let p = (m * vec4((c & 1) as f32, (c >> 1 & 1) as f32, (c >> 2 & 1) as f32, 1.0)).truncate();
                    (into.low, into.high) = (vec3(into.low.x.min(p.x), into.low.y.min(p.y), into.low.z.min(p.z)), vec3(into.high.x.max(p.x), into.high.y.max(p.y), into.high.z.max(p.z)));
                }
            }
            into.mixed |= colours.iter().any(|c| *c != colours[0]) || into.batches.first().is_some_and(|other| other.colours[0] != colours[0]);
            let rows = rows_of(context, &at);
            into.batches.push(Batch { look, rows, colour: InstanceBuffer::new_with_data(context, &colours), first, at, colours });
        }
        self.tiles = tiles.into_values().collect();
    }

    /// Sort again, far to near from the camera at `eye`, the bricks of the
    /// tiles of more than one colour that the camera has turned round or
    /// neared enough since they were last sorted, up to [`SORT_A_FRAME`]
    /// bricks a frame (see the top of this file).
    pub fn arrange(&mut self, eye: Vec3) {
        // (the eye in the layer's own frame, where its tiles are)
        let Some(back) = self.transformation.invert() else { return };
        let eye = (back * eye.extend(1.0)).truncate();
        let mut sorted = 0;
        for tile in self.tiles.iter_mut().filter(|t| t.mixed) {
            let middle = (tile.low + tile.high) * 0.5;
            let due = tile.sorted_from.map_or(true, |from| {
                let (was, now) = (from - middle, eye - middle);
                let turned = was.angle(now).0.abs() > TURN;
                turned || (now.magnitude() - was.magnitude()).abs() > NEAR * was.magnitude()
            });
            if !due {
                continue;
            }
            if sorted > SORT_A_FRAME {
                break;
            }
            for batch in &mut tile.batches {
                let far: Vec<f32> = batch.at.iter().map(|m| (m * vec4(0.5, 0.5, 0.5, 1.0)).truncate().distance2(eye)).collect();
                let mut order: Vec<usize> = (0..batch.at.len()).collect();
                order.sort_unstable_by(|&a, &b| far[b].total_cmp(&far[a]));
                let (at, colours): (Vec<Mat4>, Vec<Vec4>) = order.iter().map(|&n| (batch.at[n], batch.colours[n])).unzip();
                let range = batch.first as usize..batch.first as usize + at.len();
                let owners: Vec<usize> = order.iter().map(|&n| self.owners[range.start + n]).collect();
                self.owners[range].copy_from_slice(&owners);
                // (the buffers the card has, filled again: as many bricks as before)
                for (r, row) in batch.rows.iter_mut().enumerate() {
                    row.fill(&at.iter().map(|m| m.row(r)).collect::<Vec<_>>());
                }
                batch.colour.fill(&colours);
                (batch.at, batch.colours) = (at, colours);
                sorted += order.len();
            }
            // (the tile's batches of one look each are drawn one after the other, which no sort of their bricks changes)
            tile.sorted_from = Some(eye);
        }
    }
}

/// A list of matrices as the three rows the vertex shader reads (the
/// fourth is always 0, 0, 0, 1), as three-d's own instanced mesh gives them.
fn rows_of(context: &Context, at: &[Mat4]) -> [InstanceBuffer<Vec4>; 3] {
    [0, 1, 2].map(|r| InstanceBuffer::new_with_data(context, &at.iter().map(|m| m.row(r)).collect::<Vec<_>>()))
}

impl<'a> IntoIterator for &'a Through {
    type Item = &'a dyn Geometry;
    type IntoIter = std::iter::Once<&'a dyn Geometry>;

    fn into_iter(self) -> Self::IntoIter {
        std::iter::once(self)
    }
}

impl Geometry for Through {
    fn draw(&self, viewer: &dyn Viewer, program: &Program, render_states: RenderStates) {
        program.use_uniform("viewProjection", viewer.projection() * viewer.view());
        program.use_uniform("modelMatrix", self.transformation);
        // The tiles the camera can see, far to near by their middles. (A
        // click's pass draws them in the same order, which it has no need
        // of and which costs it nothing.)
        let frustum = Frustum::new(viewer.projection() * viewer.view());
        let eye = viewer.position();
        let mut order: Vec<(f32, &Tile)> = self
            .tiles
            .iter()
            .map(|tile| (tile, AxisAlignedBoundingBox::new_with_positions(&[tile.low, tile.high]).transformed(self.transformation)))
            .filter(|(_, aabb)| frustum.contains(*aabb))
            .map(|(tile, aabb)| (aabb.center().distance2(eye), tile))
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, tile) in order {
            for batch in &tile.batches {
                let Some(look) = self.looks.get(&batch.look) else { continue };
                program.use_vertex_attribute("position", &look.positions);
                for (name, row) in ["row1", "row2", "row3"].iter().zip(&batch.rows) {
                    program.use_instance_attribute(name, row);
                }
                if program.requires_attribute("instance_color") {
                    program.use_instance_attribute("instance_color", &batch.colour);
                }
                program.use_uniform_if_required("first", batch.first as i32);
                program.draw_elements_instanced(render_states, viewer.viewport(), &look.triangles, batch.at.len() as u32);
            }
        }
    }

    fn vertex_shader_source(&self) -> String {
        VERTEX.to_string()
    }

    fn id(&self) -> GeometryId {
        // (ids under 0x8000 are left for geometries defined outside three-d; `bricks::Bricks` is 0x0B5C)
        GeometryId(0x0B5D)
    }

    fn aabb(&self) -> AxisAlignedBoundingBox {
        let mut all = AxisAlignedBoundingBox::EMPTY;
        for tile in &self.tiles {
            all.expand(&[tile.low, tile.high]);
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
