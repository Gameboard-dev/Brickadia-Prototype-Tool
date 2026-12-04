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
//! [`Renderer`] is what either must do: the frame loop (`lib.rs`) says
//! what to draw as plain data, and holds no object of either. The OpenGL
//! renderer is `gl` (three-d), the only one in a browser; the Vulkan one
//! is `vulkan`. The window's events come to the frame loop as a [`Frame`]
//! of the editor's own (`input`), and the panel is laid out by egui apart
//! from its painting (`panel`), since three-d's own of both need an
//! OpenGL context.

#[cfg(not(target_arch = "wasm32"))]
pub mod vulkan;

pub mod gl;
pub mod sun;
#[cfg(not(target_arch = "wasm32"))]
pub mod input;
pub mod panel;

use crate::tiles::{Drawn, Key};
use three_d::{Camera, Event, Mat4, PhysicalPoint, Vec3, Viewport};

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
    /// the card's own memory in bytes (its device-local heaps), which the
    /// ceiling on a landscape's plants takes a share of (`memory`)
    pub memory: u64,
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

/// Whether the Vulkan renderer draws everything the OpenGL one does, and
/// is used when asked for (`--renderer vulkan`): it does (brickloft-notes
/// vulkan29), in a hidden editor and through a window's swapchain.
pub const VULKAN_READY: bool = true;

/// Whether the Vulkan renderer is chosen when none is asked for, where
/// the card offers it. It is: the user asked on 2026-11-21 for Vulkan to
/// be the default wherever it is supported. Where it is not (no loader, no
/// Vulkan 1.3 card, or a device that will not open) the editor draws with
/// OpenGL and the panel's line says why, as it does in a browser.
pub const VULKAN_DEFAULT: bool = true;

/// Choose the renderer: the one `asked` for with `--renderer`, or else
/// Vulkan where `probe` finds a card that offers it and it is the
/// default, and OpenGL otherwise. In a browser, always OpenGL (WebGL).
/// `ready` is whether the Vulkan renderer exists to be chosen
/// ([`VULKAN_READY`]), `default` whether it is chosen unasked
/// ([`VULKAN_DEFAULT`]); the probe is asked only when its answer can change
/// the choice or the line, since it opens Vulkan once, which takes some
/// tens of milliseconds at start.
pub fn choose(asked: Option<Kind>, browser: bool, ready: bool, default: bool, probe: impl FnOnce() -> Result<Offer, String>) -> Chosen {
    let gl = |why: String| Chosen { kind: Kind::Gl, why };
    if browser {
        return gl("a browser page has WebGL only".into());
    }
    match asked {
        Some(Kind::Gl) => return gl("--renderer gl asked for it".into()),
        // (not asked, and nothing to choose between: no probe, so the start costs nothing)
        None if !ready => return gl("the Vulkan renderer is not finished yet".into()),
        None if !default => return gl("Vulkan is not the default yet (--renderer vulkan chooses it)".into()),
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

/// A frame as the frame loop reads it: three-d's `FrameInput` less its
/// OpenGL context, which a window drawn with Vulkan does not have (see
/// `input`). The events are three-d's, which the camera's controls and the
/// panel read.
pub struct Frame {
    pub events: Vec<Event>,
    /// ms since the last frame
    pub elapsed_time: f64,
    /// ms since the first
    pub accumulated_time: f64,
    /// the size drawn at, in pixels
    pub viewport: Viewport,
    /// pixels to a point
    pub device_pixel_ratio: f32,
    /// The digits pressed on the number pad in this frame, which `events`
    /// gives as the top row's (three-d's keys do not tell the two apart):
    /// Numpad 7 and 9 turn the form, Brickadia's keys (`state::turning`).
    /// Empty in a browser, whose events come through three-d's.
    pub numpad: Vec<three_d::Key>,
    /// Whether the window is not the one in use, for a frame that may rest
    /// (see `rest`): always for a hidden editor, which has no window in
    /// front, and never in a browser.
    pub background: bool,
}

/// How a frame ended, for the loop that gives the next (`window`): drawn,
/// to be shown; rested in the background with nothing drawn (`rest`), the
/// next to come by the clock; or the editor closing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Drawn,
    Rested,
    Quit,
}

/// The sets of bricks seen through, drawn after every solid brick, each
/// apart because it is clicked on or moved apart (see `lib.rs`): the
/// water and ice of the other forms and of the form being edited, the
/// bricks seen through by their colour's alpha (clicked on, where water
/// lets a click through) of each, and the ghosts of forms taken away.
/// The edited form's are moved with its grid ([`Renderer::set_grid`] of set 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Water = 0,
    WaterOwn = 1,
    Clear = 2,
    ClearOwn = 3,
    Ghosts = 4,
}

pub const LAYERS: usize = 5;

impl Layer {
    pub const ALL: [Layer; LAYERS] = [Layer::Water, Layer::WaterOwn, Layer::Clear, Layer::ClearOwn, Layer::Ghosts];

    /// Whether the form being edited's grid moves it.
    pub fn own(self) -> bool {
        matches!(self, Layer::WaterOwn | Layer::ClearOwn)
    }
}

/// A brick seen through, as the frame loop gives it: its look (see
/// `brickloft_core::special::look`), its unit box's matrix to the world,
/// its colour with how solid it is drawn as alpha, and its form (0 the
/// one being edited), for a click.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub look: u16,
    pub at: Mat4,
    pub colour: [u8; 4],
    pub form: usize,
    /// which of its look's box's six sides are drawn (`faces::seen_bits`): not those where glass of its colour meets it
    pub bits: u8,
}

/// What a frame shows beside the bricks: the rings and the arrows, each
/// one's matrix, when shown, and whether the brick carried from the
/// palette is.
pub struct Scene {
    pub rings: Option<[Mat4; 3]>,
    pub arrows: Option<[Mat4; 3]>,
    pub carried: bool,
}

/// What a click may land on, tried apart since each has its own rules (see `lib.rs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Among {
    Handles,
    Arrows,
    Rings,
    /// the solid bricks and those seen through by their alpha, and the ghosts if asked
    Bricks { ghosts: bool },
}

/// What is under a pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    /// a dot, by its place in what [`Renderer::set_handles`] was given
    Handle(usize),
    /// an arrow or a ring, by its axis
    Axis(usize),
    /// a brick of a form (0 the one being edited), and where on it
    Brick { form: usize, at: Vec3 },
}

/// The egui drawings painted over the view: the panel, and the mark of a
/// GIF recording, which has its own so that it is drawn after the
/// recording's picture is read and is never in it (see `gif::Mark`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Egui {
    Panel = 0,
    Mark = 1,
}

/// How many bricks the card has and has drawn, for `timing`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    /// the edited form's solid bricks
    pub own: u64,
    /// the other forms' solid bricks and every set seen through but the ghosts
    pub others: u64,
    /// instances, triangles and draw calls of the scene's pass
    pub drawn: [u64; 3],
}

/// What a renderer must do, in the order a frame asks it: the bricks by
/// tile, which are kept and changed by tile, as `tiles` sorts them (a
/// frame that gave every brick again would cost what step 0 measured for
/// the first fill, 269 ms for 1.57 million); the other things drawn; a
/// click's pick; the shadows; the scene; its pixels; the panel; and the
/// frame shown. A set of solid bricks is one form's on one grid, numbered
/// as the forms are in a click (0 the form being edited, then the others).
///
/// A trait object, called a few dozen times a frame, which costs nothing
/// beside drawing; the bricks are given in slices and drawn on the card.
pub trait Renderer {
    /// The window's inside is now `width` by `height` pixels.
    fn resize(&mut self, width: u32, height: u32);
    /// Keep the sets of the edited form and of `others` other forms, those past them taken away.
    fn sets(&mut self, others: usize);
    /// A tile's solid bricks as they now are, in place of what it had; none takes the tile away.
    fn set_tile(&mut self, set: usize, key: Key, bricks: &[Drawn]);
    /// [`Renderer::set_tile`] with each brick's visible-face bits, as
    /// `shown` works them out (format in docs/plan/rendering.md): a brick
    /// with none is left out, and a face whose bit is clear may be. A
    /// renderer that does not read them yet draws every face. The bricks
    /// as `given` holds them: the same allocation as last given is the same
    /// bricks, which OpenGL then gives only new bits (see `bricks`).
    fn set_tile_shown(&mut self, set: usize, key: Key, bricks: &std::sync::Arc<Vec<Drawn>>, bits: &[u8]) {
        let _ = bits;
        self.set_tile(set, key, bricks);
    }
    /// Give the card again in whole one tile given new bits alone where a
    /// brick is now drawn not at all, so that it is left out (OpenGL: see
    /// `bricks::Bricks::tidy`); called when nothing waits to be given.
    /// Whether there was one.
    fn tidy(&mut self) -> bool {
        false
    }
    /// The bytes of solid bricks given the card since this was last asked:
    /// what the frame loop holds a frame's giving to (`OWN_FILL_BYTES`).
    fn uploaded(&mut self) -> u64;
    /// Where a set stands, and how its grid is turned: every brick of it is
    /// moved by this (set 0's seen-through layers with it).
    fn set_grid(&mut self, set: usize, at: Mat4);
    /// A layer's bricks seen through, in place of what it had.
    fn set_seen(&mut self, layer: Layer, bricks: &[Seen]);
    /// The brick carried from the palette: its look, if one is carried,
    /// and its matrix and colour where it is shown (none where there is no room for it).
    fn set_carried(&mut self, look: Option<u16>, shown: Option<(Mat4, [u8; 3])>);
    /// The dots: each one's matrix (a unit sphere) and colour.
    fn set_handles(&mut self, handles: &[(Mat4, [u8; 3])]);
    /// Where the floor is: its unit square's matrix.
    fn set_floor(&mut self, at: Mat4);
    /// Cast the shadows again, from the solid bricks as they now are.
    fn cast_shadows(&mut self) -> Result<(), String>;
    /// What is under `pixel` among `among`, seen from `camera` (the rings and arrows where the last frame drew them).
    fn pick(&mut self, camera: &Camera, pixel: PhysicalPoint, among: Among) -> Option<Hit>;
    /// Draw the scene: the floor, the bricks, the rings, the arrows and the dots.
    fn draw_scene(&mut self, camera: &Camera, scene: &Scene);
    /// The frame as drawn so far, as three-d's `RenderTarget::read_color` gives it.
    fn read_pixels(&mut self) -> Vec<[u8; 4]>;
    /// Paint an egui drawing over the frame.
    fn draw_egui(&mut self, which: Egui, painted: &panel::Painted);
    /// Show the frame (a window's), or end it (a hidden editor's).
    fn present(&mut self);
    /// End a frame that drew nothing and is not shown, in place of
    /// [`Renderer::present`] (see `rest`): what the frame gave the card is
    /// sent, and what was let go is given out again as after a frame drawn.
    fn rest(&mut self) {}
    /// The card's clock, for `timing`.
    fn clock(&mut self) -> &mut dyn crate::timing::CardClock;
    /// The bricks the card has, and what the scene's pass drew.
    fn counts(&mut self) -> Counts;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Result<Offer, String> {
        Ok(Offer { card: "A card".into(), version: "1.3".into(), mesh_shaders: true, memory: 8 << 30 })
    }

    fn none() -> Result<Offer, String> {
        Err("no Vulkan loader on this computer".into())
    }

    #[test]
    fn the_choice_says_what_it_fell_back_from_and_why() {
        // asked for nothing: Vulkan where the card offers it, once the renderer is ready and the default
        assert_eq!(choose(None, false, true, true, card), Chosen { kind: Kind::Vulkan, why: "A card, Vulkan 1.3, mesh shaders".into() });
        assert_eq!(choose(None, false, true, true, none).line(), "Drawn with OpenGL: no Vulkan loader on this computer");
        // ready, not the default: OpenGL unasked, with no probe; Vulkan asked for
        let no_probe = || -> Result<Offer, String> { panic!("probed") };
        assert_eq!(choose(None, false, true, false, no_probe).line(), "Drawn with OpenGL: Vulkan is not the default yet (--renderer vulkan chooses it)");
        assert_eq!(choose(Some(Kind::Vulkan), false, true, false, card).line(), "Drawn with Vulkan: A card, Vulkan 1.3, mesh shaders");
        // asked for OpenGL, or in a browser: OpenGL, and no probe
        assert_eq!(choose(Some(Kind::Gl), false, true, true, no_probe).line(), "Drawn with OpenGL: --renderer gl asked for it");
        assert_eq!(choose(Some(Kind::Vulkan), true, true, true, no_probe).kind, Kind::Gl);
        // not ready: OpenGL, with no probe unless Vulkan was asked for, and then what the card offers
        assert_eq!(choose(None, false, false, false, no_probe).line(), "Drawn with OpenGL: the Vulkan renderer is not finished yet");
        assert_eq!(choose(Some(Kind::Vulkan), false, false, false, card).line(), "Drawn with OpenGL: --renderer vulkan asked for Vulkan, but the Vulkan renderer is not finished yet (this card offers it: A card, Vulkan 1.3, mesh shaders)");
        assert_eq!(choose(Some(Kind::Vulkan), false, true, false, none).line(), "Drawn with OpenGL: --renderer vulkan asked for Vulkan, but no Vulkan loader on this computer");
    }

    #[test]
    fn renderer_words() {
        assert_eq!((Kind::parse("gl"), Kind::parse("opengl"), Kind::parse("vulkan"), Kind::parse("dx12")), (Some(Kind::Gl), Some(Kind::Gl), Some(Kind::Vulkan), None));
    }
}
