//! Which renderer draws the view, and what a renderer must do.
//!
//! The editor draws through OpenGL (three-d) everywhere today. Branch B of
//! docs/plan/rendering.md adds a Vulkan renderer for the desktop, used
//! where the graphics card offers what it needs, and the browser keeps
//! OpenGL. The renderer is chosen once, when the window opens
//! ([`choose`]), and the panel says which is in use and why
//! ([`Chosen::line`]): a choice that falls back says what it fell back
//! from and the reason, so that nobody is left guessing why a card with
//! Vulkan is drawn with OpenGL.
//!
//! [`Renderer`] is what either must do, written down before the Vulkan
//! one exists so that the frame loop can be moved behind it (milestone 3
//! of the plan). Neither renderer implements it yet: the OpenGL code is
//! still the frame loop's own (`lib.rs`), and moving it is left until
//! branch A, which is rewriting that loop, has been merged.

#[cfg(not(target_arch = "wasm32"))]
pub mod vulkan;

use crate::tiles::{Drawn, Key};
use three_d::{egui, Mat4, Vec3, Viewport};

/// A renderer the editor can draw with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Gl,
    Vulkan,
}

impl Kind {
    /// As `--renderer` takes it.
    pub fn parse(word: &str) -> Option<Kind> {
        match word {
            "gl" | "opengl" => Some(Kind::Gl),
            "vulkan" => Some(Kind::Vulkan),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Gl => "OpenGL",
            Kind::Vulkan => "Vulkan",
        }
    }
}

/// What the Vulkan probe found the card offers (see `vulkan::probe`).
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    /// the card's name, as its driver gives it
    pub card: String,
    /// the newest Vulkan it offers, as "1.4"
    pub version: String,
    pub mesh_shaders: bool,
}

/// The renderer chosen, and why, in words for the panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub kind: Kind,
    pub why: String,
}

impl Chosen {
    /// The panel's line: which draws the view, and why.
    pub fn line(&self) -> String {
        format!("Drawn with {}: {}", self.kind.name(), self.why)
    }
}

/// Whether the Vulkan renderer can draw the editor yet. It cannot: the
/// spike (examples/vulkan_spike.rs) draws bricks, but the panel, the
/// shadows, the picking and the overlays are still to be written (see
/// the plan's milestone 4). Until it can, the editor draws with OpenGL
/// and the panel says so.
pub const VULKAN_READY: bool = false;

/// Choose the renderer: the one `asked` for with `--renderer`, or else
/// Vulkan where `probe` finds a card that offers it, and OpenGL
/// otherwise. In a browser, always OpenGL (WebGL). `ready` is whether the
/// Vulkan renderer exists to be chosen ([`VULKAN_READY`]); the probe is
/// asked only when its answer can change the choice or the line, since it
/// opens Vulkan once, which takes some tens of milliseconds at start.
pub fn choose(asked: Option<Kind>, browser: bool, ready: bool, probe: impl FnOnce() -> Result<Offer, String>) -> Chosen {
    let gl = |why: String| Chosen { kind: Kind::Gl, why };
    if browser {
        return gl("a browser page has WebGL only".into());
    }
    match asked {
        Some(Kind::Gl) => return gl("--renderer gl asked for it".into()),
        // (not asked, and nothing to choose between: no probe, so the start costs nothing)
        None if !ready => return gl("the Vulkan renderer is not finished yet".into()),
        _ => {}
    }
    let offered = |offer: &Offer| format!("{}, Vulkan {}{}", offer.card, offer.version, if offer.mesh_shaders { ", mesh shaders" } else { "" });
    let was_asked = if asked == Some(Kind::Vulkan) { "--renderer vulkan asked for Vulkan, but " } else { "" };
    match probe() {
        Ok(offer) if ready => Chosen { kind: Kind::Vulkan, why: offered(&offer) },
        Ok(offer) => gl(format!("{was_asked}the Vulkan renderer is not finished yet (this card offers it: {})", offered(&offer))),
        Err(why) => gl(format!("{was_asked}{why}")),
    }
}

/// Ask the computer what Vulkan card it has (see `vulkan::probe`); a browser page has none.
pub fn probe() -> Result<Offer, String> {
    #[cfg(not(target_arch = "wasm32"))]
    return vulkan::probe();
    #[cfg(target_arch = "wasm32")]
    Err("a browser page has WebGL only".into())
}

/// What the frame loop asks a renderer to draw in a frame, beside the
/// bricks it was given before (see [`Renderer`]). The lights are fixed
/// (the sun, the fill and the ambient light of `lib.rs`), and so are not
/// here.
pub struct FrameScene {
    pub viewport: Viewport,
    pub view: Mat4,
    pub projection: Mat4,
    pub eye: Vec3,
    /// where the floor is, and how large
    pub floor: Mat4,
    /// the dots: a place, a radius and a colour each, drawn over everything
    pub handles: Vec<(Vec3, f32, [u8; 4])>,
    /// the three rings and the three arrows, when shown: each one's matrix
    pub rings: Option<[Mat4; 3]>,
    pub arrows: Option<[Mat4; 3]>,
    /// the brick carried in from the palette: its look, corner, size and colour
    pub carried: Option<(u16, Vec3, Vec3, [u8; 4])>,
}

/// One set of bricks on one grid: the form being edited, or another form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SetId(pub usize);

/// What can be under the pointer when it is pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Handle(usize),
    Arrow(usize),
    Ring(usize),
    /// a brick of a set, by its place in the tile it was given in
    Brick { set: SetId, tile: Key, index: usize, at: Vec3 },
}

/// What a renderer must do: the bricks by tile with their visible-face
/// bits, the frame's other things, the panel, a click's pick, and the
/// pixels drawn. The bricks are given once and changed by tile, as
/// `tiles` sorts them, since giving every brick again each frame would
/// cost what step 0 measured for the first fill (269 ms for 1.57 million).
pub trait Renderer {
    /// Which renderer this is, and why it was chosen.
    fn chosen(&self) -> &Chosen;
    /// Where a set stands, and how its grid is turned: every brick of it is moved by this.
    fn set_grid(&mut self, set: SetId, transformation: Mat4);
    /// A tile's bricks as they now are, in place of what it had, each
    /// with its six visible-face bits (`faces`, beside `bricks`), the solid
    /// and the seen through (water, ice, glass, ghosts) apart; none takes
    /// the tile away.
    fn set_tile(&mut self, set: SetId, key: Key, solid: &[Drawn], solid_faces: &[u8], seen: &[(Drawn, u8)]);
    fn remove_set(&mut self, set: SetId);
    /// The bricks have changed: cast the shadows again (when the frame loop says it is time).
    fn shadows_due(&mut self);
    /// Draw a frame, with the panel's shapes over it.
    fn draw(&mut self, scene: &FrameScene, panel: &egui::FullOutput, pixels_per_point: f32) -> Result<(), String>;
    /// What is under `pixel`, among the handles, arrows and rings if `overlays`, and the bricks if `bricks`.
    fn pick(&mut self, scene: &FrameScene, pixel: (f32, f32), overlays: bool, bricks: bool) -> Option<Hit>;
    /// The frame as drawn, as rows of RGBA from the top, with or without the panel.
    fn read_pixels(&mut self, with_panel: bool) -> Vec<[u8; 4]>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Result<Offer, String> {
        Ok(Offer { card: "A card".into(), version: "1.3".into(), mesh_shaders: true })
    }

    fn none() -> Result<Offer, String> {
        Err("no Vulkan loader on this computer".into())
    }

    #[test]
    fn the_choice_says_what_it_fell_back_from_and_why() {
        // asked for nothing: Vulkan where the card offers it, once the renderer is ready
        assert_eq!(choose(None, false, true, card), Chosen { kind: Kind::Vulkan, why: "A card, Vulkan 1.3, mesh shaders".into() });
        assert_eq!(choose(None, false, true, none).line(), "Drawn with OpenGL: no Vulkan loader on this computer");
        // asked for OpenGL, or in a browser: OpenGL, and no probe
        let no_probe = || -> Result<Offer, String> { panic!("probed") };
        assert_eq!(choose(Some(Kind::Gl), false, true, no_probe).line(), "Drawn with OpenGL: --renderer gl asked for it");
        assert_eq!(choose(Some(Kind::Vulkan), true, true, no_probe).kind, Kind::Gl);
        // not ready: OpenGL, with no probe unless Vulkan was asked for, and then what the card offers
        assert_eq!(choose(None, false, false, no_probe).line(), "Drawn with OpenGL: the Vulkan renderer is not finished yet");
        assert_eq!(choose(Some(Kind::Vulkan), false, false, card).line(), "Drawn with OpenGL: --renderer vulkan asked for Vulkan, but the Vulkan renderer is not finished yet (this card offers it: A card, Vulkan 1.3, mesh shaders)");
        assert_eq!(choose(Some(Kind::Vulkan), false, true, none).line(), "Drawn with OpenGL: --renderer vulkan asked for Vulkan, but no Vulkan loader on this computer");
    }

    #[test]
    fn renderer_words() {
        assert_eq!((Kind::parse("gl"), Kind::parse("opengl"), Kind::parse("vulkan"), Kind::parse("dx12")), (Some(Kind::Gl), Some(Kind::Gl), Some(Kind::Vulkan), None));
    }
}
