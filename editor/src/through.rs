//! The bricks seen through, water, glass and the ghosts of a form taken
//! away, kept by tile and laid over the solid bricks in any order, by
//! weighted blended order-independent transparency (McGuire and Bavoil,
//! "Weighted Blended Order-Independent Transparency", JCGT 2(2), 2013,
//! https://jcgt.org/published/0002/02/09/).
//!
//! They were drawn far to near and blended each over the last. No order
//! that costs little is right: kept by tile, a layer, and a look, a pane
//! of one layer (the form being edited) between two of another was drawn
//! before or after both, so that the user saw the middle of three panes
//! of different colours go; sorting every brick by its distance at every
//! move of the camera took 17.7 ms a frame at the lawn 300 by 240 made
//! see-through (docs/performance.md, "Other things found"), and is still
//! wrong where two bricks cross. Here each pixel sums, over every face
//! the eye passes through, its colour times its alpha times a weight that
//! falls with distance, the weights times the alphas, and the product of
//! what each face lets through ([`Glass`], shaders/glass.frag); a pass
//! over the screen then lays the weighted mean of the colours over what
//! is behind by one less that product ([`Layers`], shaders/glass_mix.frag).
//!
//! What is behind comes through exactly as it did. Where every face a
//! pixel passes through is one colour and alpha (water; a lawn coloured
//! see-through in one colour) the mean is that colour, and the picture is
//! the one blending in order gave. Where colours differ each adds its
//! share by its alpha (and a little more the nearer it is) and none is
//! lost behind another: the look the user asked for. Glass meeting glass
//! of its colour hides the face between (`faces::seen_bits`), so a block
//! of it is as deep as its outer faces and not as every brick inside.
//!
//! A click on one says its form: each brick's instance is numbered across
//! the whole layer (the shader adds the batch's first number, `first`),
//! and the form of each is kept by that number.

use crate::render::Seen;
use std::collections::BTreeMap;
use three_d::*;

/// The shaders, in their own files (see `bricks`).
const VERTEX: &str = include_str!("shaders/through.vert");
const SUM: &str = include_str!("shaders/glass.frag");
const MIX_VERTEX: &str = include_str!("shaders/glass_mix.vert");
const MIX: &str = include_str!("shaders/glass_mix.frag");

/// The tiles a layer is cut into along its longer side on the ground, at
/// most: each tile costs a draw call for each look in it at every frame
/// (some 10 microseconds each in three-d), and cut 8 ways along each of
/// three axes the lawn 300 by 240 made see-through took 4.8 ms a frame
/// still where its meshes a look took 1.7. Tiles now only spare the card
/// the bricks out of view; no order is kept among them.
const ACROSS: f32 = 4.0;

/// One look's shape: its corners, the side of its box each lies in (6 for
/// none), and its triangles (see `bricks::outline`).
struct Look {
    positions: VertexBuffer<Vec3>,
    side: VertexBuffer<f32>,
    triangles: ElementBuffer<u32>,
}

/// The bricks of one look in one tile, as the card has them.
struct Batch {
    look: u16,
    rows: [InstanceBuffer<Vec4>; 3],
    colour: InstanceBuffer<Vec4>,
    /// the sides of each that are drawn (`Seen::bits`), as numbers
    bits: InstanceBuffer<f32>,
    /// the number of its first brick among the layer's (see the top of this file)
    first: u32,
    count: u32,
}

struct Tile {
    low: Vec3,
    high: Vec3,
    batches: Vec<Batch>,
}

pub struct Through {
    context: Context,
    looks: BTreeMap<u16, Look>,
    tiles: Vec<Tile>,
    /// the form of each brick, by its number among the layer's
    pub owners: Vec<usize>,
    transformation: Mat4,
}

impl Through {
    pub fn new(context: &Context) -> Through {
        Through { context: context.clone(), looks: BTreeMap::new(), tiles: Vec::new(), owners: Vec::new(), transformation: Mat4::identity() }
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
        // (a brick with no side to show is not given to the card)
        for b in bricks.iter().filter(|b| b.bits != 0) {
            by_tile.entry((key(b), b.look)).or_default().push(b);
        }
        let mut tiles: BTreeMap<[i32; 3], Tile> = BTreeMap::new();
        for ((tile, look), list) in by_tile {
            let context = &self.context;
            self.looks.entry(look).or_insert_with(|| {
                let (positions, side, triangles) = crate::bricks::outline(look);
                Look { positions: VertexBuffer::new_with_data(context, &positions), side: VertexBuffer::new_with_data(context, &side), triangles: ElementBuffer::new_with_data(context, &triangles) }
            });
            let at: Vec<Mat4> = list.iter().map(|b| b.at).collect();
            // (the colour as it is, 8-bit sRGB: it is summed and drawn as three-d's colour material drew it, which took it to linear light and back)
            let colours: Vec<Vec4> = list.iter().map(|b| Vec4::from(b.colour.map(|c| c as f32 / 255.0))).collect();
            let bits: Vec<f32> = list.iter().map(|b| b.bits as f32).collect();
            let first = self.owners.len() as u32;
            self.owners.extend(list.iter().map(|b| b.form));
            let into = tiles.entry(tile).or_insert_with(|| Tile { low: vec3(f32::MAX, f32::MAX, f32::MAX), high: vec3(f32::MIN, f32::MIN, f32::MIN), batches: Vec::new() });
            // (the tile's box, from each brick's unit box's eight corners turned and stretched by its matrix)
            for m in &at {
                for c in 0..8 {
                    let p = (m * vec4((c & 1) as f32, (c >> 1 & 1) as f32, (c >> 2 & 1) as f32, 1.0)).truncate();
                    (into.low, into.high) = (vec3(into.low.x.min(p.x), into.low.y.min(p.y), into.low.z.min(p.z)), vec3(into.high.x.max(p.x), into.high.y.max(p.y), into.high.z.max(p.z)));
                }
            }
            let rows = [0, 1, 2].map(|r| InstanceBuffer::new_with_data(context, &at.iter().map(|m| m.row(r)).collect::<Vec<_>>()));
            into.batches.push(Batch { look, rows, colour: InstanceBuffer::new_with_data(context, &colours), bits: InstanceBuffer::new_with_data(context, &bits), first, count: at.len() as u32 });
        }
        self.tiles = tiles.into_values().collect();
    }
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
        // (the tiles the camera can see, in any order: see the top of this file)
        let frustum = Frustum::new(viewer.projection() * viewer.view());
        for tile in self.tiles.iter().filter(|tile| frustum.contains(AxisAlignedBoundingBox::new_with_positions(&[tile.low, tile.high]).transformed(self.transformation))) {
            for batch in &tile.batches {
                let Some(look) = self.looks.get(&batch.look) else { continue };
                program.use_vertex_attribute("position", &look.positions);
                program.use_vertex_attribute("side", &look.side);
                for (name, row) in ["row1", "row2", "row3"].iter().zip(&batch.rows) {
                    program.use_instance_attribute(name, row);
                }
                program.use_instance_attribute("bits", &batch.bits);
                if program.requires_attribute("instance_color") {
                    program.use_instance_attribute("instance_color", &batch.colour);
                }
                program.use_uniform_if_required("first", batch.first as i32);
                program.draw_elements_instanced(render_states, viewer.viewport(), &look.triangles, batch.count);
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

/// How the bricks seen through are summed into [`Layers`]' two pictures
/// (shaders/glass.frag): tested against the solid bricks' depth and
/// writing none, so that every face behind another is summed too, their
/// backs culled (each brick is closed and wound outward, so the eye
/// passes one face of each on its way in).
///
/// One blend serves both pictures, as OpenGL ES and WebGL 2 have no blend
/// for each target alone: colours are added, and alpha multiplied by one
/// less the face's. The first picture's colour is the sum of colour times
/// weight and its alpha what comes through; the second's red is the sum
/// of the weights (its alpha, given 0, stays as it was).
pub struct Glass;

impl Material for Glass {
    fn fragment_shader_source(&self, _lights: &[&dyn Light]) -> String {
        SUM.to_string()
    }

    fn id(&self) -> EffectMaterialId {
        // (`material::BrickMaterial` is 0x0A5C)
        EffectMaterialId(0x0A5E)
    }

    fn use_uniforms(&self, program: &Program, viewer: &dyn Viewer, _lights: &[&dyn Light]) {
        program.use_uniform("eye", viewer.position());
    }

    fn render_states(&self) -> RenderStates {
        RenderStates {
            write_mask: WriteMask::COLOR,
            depth_test: DepthTest::Less,
            cull: Cull::Back,
            blend: Blend::Enabled {
                source_rgb_multiplier: BlendMultiplierType::One,
                source_alpha_multiplier: BlendMultiplierType::Zero,
                destination_rgb_multiplier: BlendMultiplierType::One,
                destination_alpha_multiplier: BlendMultiplierType::OneMinusSrcAlpha,
                rgb_equation: BlendEquationType::Add,
                alpha_equation: BlendEquationType::Add,
            },
        }
    }

    fn material_type(&self) -> MaterialType {
        MaterialType::Transparent
    }
}

/// The two pictures the bricks seen through are summed into (see the top
/// of this file), half floats, as large as the frame; and, for a window,
/// whose own depth no other target can test against, a multisampled
/// target the solid bricks are drawn in, with a picture and a depth its
/// samples are resolved into, which the sums are tested against and laid
/// over. Made when first needed and again at each new size.
pub struct Layers {
    context: Context,
    size: (u32, u32),
    sums: Option<Texture2DArray>,
    window: Option<(RenderTargetMultisample<[u8; 4], f32>, Texture2D, DepthTexture2D)>,
    mix: Option<Program>,
    /// a picture of one pixel, bound as `behind` where none is given: a sampler left unbound reads unit 0, where `sums` is, and two samplers of different kinds on one unit fail the draw (OpenGL 3.3, 2.11.7)
    nothing: Texture2D,
    /// the corners of the one triangle over the frame (see shaders/glass_mix.vert)
    corners: VertexBuffer<Vec2>,
}

impl Layers {
    pub fn new(context: &Context) -> Layers {
        let nothing = Texture2D::new_empty::<[u8; 4]>(context, 1, 1, Interpolation::Nearest, Interpolation::Nearest, None, Wrapping::ClampToEdge, Wrapping::ClampToEdge);
        let corners = VertexBuffer::new_with_data(context, &[vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0)]);
        Layers { context: context.clone(), size: (0, 0), sums: None, window: None, mix: None, nothing, corners }
    }

    /// Ready for a frame of `width` by `height`, with the window's targets when `window`.
    fn fit(&mut self, width: u32, height: u32, window: bool) {
        if self.size != (width, height) {
            (self.size, self.sums, self.window) = ((width, height), None, None);
        }
        let context = &self.context;
        self.sums.get_or_insert_with(|| Texture2DArray::new_empty::<[f16; 4]>(context, width, height, 2, Interpolation::Nearest, Interpolation::Nearest, None, Wrapping::ClampToEdge, Wrapping::ClampToEdge));
        if window && self.window.is_none() {
            // (the samples the window's surface has: three-d's `SurfaceSettings::default`)
            let samples = RenderTargetMultisample::<[u8; 4], f32>::new(context, width, height, 4);
            let picture = Texture2D::new_empty::<[u8; 4]>(context, width, height, Interpolation::Nearest, Interpolation::Nearest, None, Wrapping::ClampToEdge, Wrapping::ClampToEdge);
            let depth = DepthTexture2D::new::<f32>(context, width, height, Wrapping::ClampToEdge, Wrapping::ClampToEdge);
            self.window = Some((samples, picture, depth));
        }
        if self.mix.is_none() {
            match Program::from_source(context, MIX_VERTEX, MIX) {
                Ok(program) => self.mix = Some(program),
                Err(e) => eprintln!("brickloft editor: the pass that lays the bricks seen through over the rest could not be made: {e}"),
            }
        }
    }

    /// Draw a frame with bricks seen through on `target` (the screen or a
    /// hidden editor's canvas, with `depth` the canvas's depth, or none for
    /// the screen): `solids` draws the rest, then each of `seen` is summed,
    /// then the sums are laid over.
    pub fn draw(&mut self, target: &RenderTarget, depth: Option<&DepthTexture2D>, camera: &Camera, solids: impl FnOnce() -> Result<(), RendererError>, seen: &[&dyn Object]) {
        let viewport = camera.viewport();
        self.fit(viewport.width, viewport.height, depth.is_none());
        let clear = ClearState::color_and_depth(0.17, 0.19, 0.23, 1.0, 1.0);
        let report = |e: RendererError| eprintln!("brickloft editor: a frame could not be drawn: {e}");
        // (the rest, and the depth the sums are tested against)
        let depth = match (depth, &self.window) {
            (Some(depth), _) => {
                if let Err(e) = target.clear(clear).write(solids) {
                    report(e);
                }
                depth
            }
            (None, Some((samples, picture, depth))) => {
                if let Err(e) = samples.clear(clear).write(solids) {
                    report(e);
                }
                samples.resolve_color_to(&picture.as_color_target(None));
                samples.resolve_depth_to(&depth.as_depth_target());
                depth
            }
            (None, None) => return,
        };
        let Some(sums) = &self.sums else { return };
        let summed = RenderTarget::new(sums.as_color_target(&[0, 1], None), depth.as_depth_target());
        // (nothing summed, and everything behind let through)
        summed.clear(ClearState::color(0.0, 0.0, 0.0, 1.0));
        if let Err(e) = summed.write(|| {
            for object in seen {
                object.render(camera, &[]);
            }
            Ok::<(), RendererError>(())
        }) {
            report(e);
        }
        let Some(mix) = &self.mix else { return };
        let picture = self.window.as_ref().map(|w| &w.1);
        let states = RenderStates { write_mask: WriteMask::COLOR, depth_test: DepthTest::Always, cull: Cull::None, blend: Blend::TRANSPARENCY };
        let _ = target.write(|| {
            mix.use_vertex_attribute("corner", &self.corners);
            mix.use_texture_array("sums", sums);
            // (a window's solid bricks are in `picture`, and its screen has nothing yet; a canvas has them already)
            mix.use_texture("behind", picture.unwrap_or(&self.nothing));
            mix.use_uniform("behindGiven", picture.is_some() as i32);
            mix.draw_arrays(states, viewport, 3);
            Ok::<(), RendererError>(())
        });
    }
}
