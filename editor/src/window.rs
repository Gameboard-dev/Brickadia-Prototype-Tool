//! The desktop window, with one thing three-d's own does not give: the
//! files dropped on it.
//!
//! three-d's `Window::render_loop` owns winit's event loop and hands each
//! frame the events it knows (keys, the mouse, the wheel). A file dropped
//! on the window is an event winit reports and three-d passes over:
//! <https://docs.rs/winit/0.28/winit/event/enum.WindowEvent.html#variant.DroppedFile>.
//! Nothing in three-d's API reaches it, so this is `render_loop` written
//! out again from three-d 0.19's `window/winit_window.rs` with that one
//! event added, using the two parts three-d offers for exactly this
//! (`WindowedContext` and `FrameInputGenerator`: "if this is not desired,
//! use a WindowedContext instead").
//!
//! The alternatives were a file dialog, which is a crate for each of
//! three systems' dialogs (`rfd`) to do what dropping a file does, and a
//! hook on Windows' own messages, which needs `unsafe` and is one system
//! only. Typing a path in the panel is the way that needs nothing, and it
//! stays.
//!
//! A hidden editor (`--hidden`, see `launch`) runs its frames here too,
//! with no window on the screen, and draws them in a [`Canvas`].

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use three_d::{Context, DepthTexture2D, FrameInput, FrameInputGenerator, FrameOutput, Interpolation, RenderTarget, SurfaceSettings, Texture2D, Viewport, WindowError, WindowedContext, Wrapping};
use winit::event::{Event, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};

/// A window that is drawn in and reports the files dropped on it.
pub struct Desk {
    window: winit::window::Window,
    event_loop: EventLoop<()>,
    gl: WindowedContext,
    dropped: Rc<RefCell<Vec<PathBuf>>>,
    /// the size a hidden editor draws at; `None` for a window on the screen
    hidden: Option<Viewport>,
}

/// How often a hidden editor draws a frame. A window waits for the screen
/// to take each frame, which paces it at the screen's rate; a hidden one
/// shows no frame and has nothing to wait for, so it would draw as fast as
/// the graphics card can, taking the card from the user's own programs.
/// Sixty a second is the rate of most screens, so a camera's flight and a
/// GIF recording (25 pictures a second at most) go as they do in a window.
const HIDDEN_FRAME: Duration = Duration::from_micros(1_000_000 / 60);

impl Desk {
    /// As `three_d::Window::from_winit_window`: with no multisampling if
    /// the system will not give a surface with it.
    pub fn from_winit_window(window: winit::window::Window, event_loop: EventLoop<()>, mut settings: SurfaceSettings) -> Result<Desk, WindowError> {
        let mut gl = WindowedContext::from_winit_window(&window, settings);
        if gl.is_err() {
            settings.multisamples = 0;
            gl = WindowedContext::from_winit_window(&window, settings);
        }
        Ok(Desk { window, event_loop, gl: gl?, dropped: Rc::default(), hidden: None })
    }

    /// The same, for a window that is never shown: each frame is drawn at
    /// `width` by `height` pixels in a [`Canvas`], and laid out at one
    /// pixel to a point whatever the screen's scale, so that the picture is
    /// the same on every computer.
    pub fn hidden(self, width: u32, height: u32) -> Desk {
        Desk { hidden: Some(Viewport::new_at_origo(width, height)), ..self }
    }

    /// What a hidden editor draws in, at its size; `None` for a window.
    pub fn canvas(&self) -> Option<Canvas> {
        self.hidden.map(|size| Canvas::new(&self.gl, size))
    }

    pub fn gl(&self) -> Context {
        (*self.gl).clone()
    }

    pub fn viewport(&self) -> Viewport {
        let (width, height): (u32, u32) = self.window.inner_size().into();
        self.hidden.unwrap_or(Viewport::new_at_origo(width, height))
    }

    /// Where the paths of dropped files are put, to be taken by whoever
    /// draws the frames: asked for before [`Desk::render_loop`], which
    /// does not return.
    pub fn dropped(&self) -> Rc<RefCell<Vec<PathBuf>>> {
        self.dropped.clone()
    }

    /// Call `frame` for every frame, for as long as the window is open.
    ///
    /// A window is drawn when winit says it is to be redrawn. Whether a
    /// window that is not on the screen is told so is the system's choice
    /// (on Windows the redraw comes as a paint message), so a hidden editor
    /// draws by the clock instead, every [`HIDDEN_FRAME`], once winit has
    /// handed over the events that came.
    /// https://docs.rs/winit/0.28/winit/event/enum.Event.html#variant.MainEventsCleared
    pub fn render_loop<F: 'static + FnMut(FrameInput) -> FrameOutput>(self, mut frame: F) {
        let Desk { window, event_loop, gl, dropped, hidden } = self;
        let mut input = FrameInputGenerator::from_winit_window(&window);
        let mut due = Instant::now();
        // (none between frames, to measure what the card can do flat out: see `timing::unpaced`)
        let pace = if crate::timing::unpaced() { Duration::ZERO } else { HIDDEN_FRAME };
        event_loop.run(move |event, _, control_flow| match event {
            Event::MainEventsCleared => match hidden {
                None => window.request_redraw(),
                Some(size) => {
                    // (woken early by an event, it waits on for the rest of the frame)
                    if Instant::now() >= due {
                        let mut given = input.generate(&gl);
                        (given.viewport, given.window_width, given.window_height, given.device_pixel_ratio) = (size, size.width, size.height, 1.0);
                        if frame(given).exit {
                            *control_flow = ControlFlow::Exit;
                            return;
                        }
                        // (a frame that took longer than one is followed at once, not by a burst to catch up)
                        due = (due + pace).max(Instant::now());
                    }
                    *control_flow = ControlFlow::WaitUntil(due);
                }
            },
            Event::RedrawRequested(_) if hidden.is_none() => {
                let output = frame(input.generate(&gl));
                if output.exit {
                    *control_flow = ControlFlow::Exit;
                    return;
                }
                if output.swap_buffers {
                    // (a frame that could not be shown is tried again with the next: the window may be between sizes)
                    let _ = gl.swap_buffers();
                }
                if output.wait_next_event {
                    *control_flow = ControlFlow::Wait;
                } else {
                    *control_flow = ControlFlow::Poll;
                    window.request_redraw();
                }
            }
            Event::WindowEvent { ref event, .. } => {
                input.handle_winit_window_event(event);
                match event {
                    WindowEvent::Resized(size) => gl.resize(*size),
                    WindowEvent::ScaleFactorChanged { new_inner_size, .. } => gl.resize(**new_inner_size),
                    WindowEvent::CloseRequested => *control_flow = ControlFlow::Exit,
                    // (several files dropped together come one event each)
                    WindowEvent::DroppedFile(path) => dropped.borrow_mut().push(path.clone()),
                    _ => {}
                }
            }
            _ => {}
        });
    }
}

/// A picture off the screen that a hidden editor draws each frame in, in
/// place of its window, with the depth buffer the drawing needs: a colour
/// texture and a depth texture of one size, made once.
///
/// A window that is never shown has a surface of its own, but what is
/// drawn there cannot be relied on to stay: OpenGL leaves the pixels of a
/// window that are not on the screen undefined ("pixel ownership"), and
/// some drivers do not keep them, so a screenshot read back from it could
/// be blank. A texture's pixels are the program's own on every driver.
/// https://registry.khronos.org/OpenGL/specs/gl/glspec33.core.pdf (4.1.1, Pixel Ownership Test)
///
/// It is not multisampled, as the window's surface is, so the edges of
/// bricks in a hidden editor's pictures are not smoothed. Smoothing would
/// take a multisampled target, which three-d draws in only through
/// `write`, where everything the frame loop draws through the target it is
/// given would have to be drawn another way.
pub struct Canvas {
    color: Texture2D,
    depth: DepthTexture2D,
}

impl Canvas {
    fn new(context: &Context, size: Viewport) -> Canvas {
        // (read back pixel for pixel, never sampled: no filtering and no mipmaps)
        let color = Texture2D::new_empty::<[u8; 4]>(context, size.width, size.height, Interpolation::Nearest, Interpolation::Nearest, None, Wrapping::ClampToEdge, Wrapping::ClampToEdge);
        let depth = DepthTexture2D::new::<f32>(context, size.width, size.height, Wrapping::ClampToEdge, Wrapping::ClampToEdge);
        Canvas { color, depth }
    }

    /// Where a frame is drawn, as the screen is for a window. Made for each
    /// frame, since it borrows the textures; a framebuffer is a name and two
    /// attachments, which costs nothing beside a frame's drawing.
    pub fn target(&self) -> RenderTarget<'_> {
        RenderTarget::new(self.color.as_color_target(None), self.depth.as_depth_target())
    }
}
