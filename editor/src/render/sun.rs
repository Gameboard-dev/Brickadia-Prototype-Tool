//! The sun under OpenGL: a light from one direction that casts shadows, as
//! three-d's `DirectionalLight` (0.19, src/renderer/light/directional_light.rs),
//! the same light and the same shadows, but with its shadow map made once
//! and drawn again at each cast.
//!
//! three-d's makes a new map at each cast (2048 by 2048 depths, 16 MB) and
//! lets the last go while the card may still be drawing with it. The
//! driver then made the next framebuffer the frame asked for
//! (`canvas.target()`) wait for the card: on the landscape 2,000 by 400
//! planted at 100%, whose shadows are cast again as each group of plants
//! arrives (about 300 casts), the frame after a cast spent a median 14 to
//! 50 ms there with the window's thread idle, up to 230. With a
//! `glFinish` after the cast the wait moved there (21 ms, the shadow
//! pass's own work). With the map kept: a median 0.9 ms, 8 casts of 300
//! over 30 ms (brickloft-notes/glfollow47, probes since taken out).

use three_d::*;

/// The light's shader, with and without its shadow, `{i}` standing for its number among a draw's lights.
const SHADOWED: &str = include_str!("../shaders/sun.glsl");
const UNSHADOWED: &str = include_str!("../shaders/sun_unshadowed.glsl");

pub struct Sun {
    context: Context,
    /// the depths the sun sees, kept from cast to cast (`None` before the first, and lit without shadow till then)
    map: Option<DepthTexture2D>,
    /// from the world to the map's texels and depth
    matrix: Mat4,
    intensity: f32,
    color: Srgba,
    direction: Vec3,
}

impl Sun {
    pub fn new(context: &Context, intensity: f32, color: Srgba, direction: Vec3) -> Sun {
        Sun { context: context.clone(), map: None, matrix: Mat4::identity(), intensity, color, direction }
    }

    /// Draw the shadow map of `geometries` again, `size` texels square, as
    /// three-d's `DirectionalLight::generate_shadow_map` does, into the map
    /// kept. With nothing to cast, the last shadows stay, as there.
    pub fn cast(&mut self, size: u32, geometries: &[&dyn Geometry]) -> Result<(), RendererError> {
        let mut aabb = AxisAlignedBoundingBox::EMPTY;
        for geometry in geometries {
            aabb.expand_with_aabb(geometry.aabb());
        }
        if aabb.is_empty() {
            return Ok(());
        }
        // (three-d's own fit: the camera at the box's middle looking along the light, as deep and as high as the box is across)
        let up = if vec3(1.0, 0.0, 0.0).dot(self.direction).abs() > 0.9 { vec3(0.0, 1.0, 0.0).cross(self.direction).normalize() } else { vec3(1.0, 0.0, 0.0).cross(self.direction).normalize() };
        let position = aabb.center();
        let far = aabb.distance_max(position);
        let camera = Camera::new_orthographic(Viewport::new_at_origo(size, size), position, position + self.direction.normalize(), up, aabb.max().distance(aabb.min()), -far, far);
        if self.map.as_ref().is_none_or(|map| map.width() != size) {
            self.map = Some(DepthTexture2D::new::<f32>(&self.context, size, size, Wrapping::ClampToEdge, Wrapping::ClampToEdge));
        }
        let Some(map) = &self.map else { return Ok(()) };
        let depths = DepthMaterial { render_states: RenderStates { write_mask: WriteMask::DEPTH, ..Default::default() }, ..Default::default() };
        let frustum = camera.frustum();
        // (the framebuffers three-d makes round the map for these two are made and let go at each cast still; keeping one made no
        // difference measured, glfollow47's p5 and p6)
        map.as_depth_target().clear(ClearState::default()).write::<RendererError>(|| {
            for geometry in geometries.iter().filter(|geometry| frustum.contains(geometry.aabb())) {
                render_with_material(&self.context, &camera, geometry, &depths, &[])?;
            }
            Ok(())
        })?;
        // (from the camera's clip space, -1 to 1, to the map's texels and depth, 0 to 1)
        let bias = Mat4::new(0.5, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.5, 0.5, 0.5, 1.0);
        self.matrix = bias * camera.projection() * camera.view();
        Ok(())
    }

}

impl Light for Sun {
    fn shader_source(&self, i: u32) -> String {
        (if self.map.is_some() { SHADOWED } else { UNSHADOWED }).replace("{i}", &i.to_string())
    }

    fn use_uniforms(&self, program: &Program, i: u32) {
        if let Some(map) = &self.map {
            program.use_depth_texture(&format!("shadowMap{i}"), map);
            program.use_uniform(&format!("shadowMVP{i}"), self.matrix);
        }
        program.use_uniform(&format!("color{i}"), self.color.to_linear_srgb().truncate() * self.intensity);
        program.use_uniform(&format!("direction{i}"), self.direction.normalize());
    }

    fn id(&self) -> LightId {
        // (three-d's directional light's: the same shader, so the programs compiled for it serve; its maker is private to three-d, the bit for a shadow its lowest)
        LightId(LightId::DirectionalLightBase.0 | self.map.is_some() as u8)
    }
}
