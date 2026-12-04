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
//! with no window on the screen, and draws them off the screen.
//!
//! The window is the renderer's to draw in (see `render`): OpenGL makes a
//! context on it, Vulkan a surface. So the events are turned into frames
//! here with no graphics context (`render::input`), and each frame is
//! given the renderer to draw with.

use crate::render::{input::Events, Ended, Frame, Renderer};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use three_d::Viewport;
use winit::event::{Event, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};

/// A window that is drawn in and reports the files dropped on it.
pub struct Desk {
    window: winit::window::Window,
    event_loop: EventLoop<()>,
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
    pub fn new(window: winit::window::Window, event_loop: EventLoop<()>) -> Desk {
        Desk { window, event_loop, dropped: Rc::default(), hidden: None }
    }

    /// The renderer `chosen` on the window, and the choice as it came out:
    /// Vulkan, if it was chosen and opens, or else OpenGL, with the line in
    /// the panel saying why Vulkan could not be had.
    pub fn renderer(&self, chosen: crate::render::Chosen) -> (Box<dyn Renderer>, crate::render::Chosen) {
        use crate::render::{gl::Gl, vulkan::Vulkan, Chosen, Kind};
        let mut chosen = chosen;
        if chosen.kind == Kind::Vulkan {
            match Vulkan::on_window(self.window(), self.hidden_size()) {
                Ok(vulkan) => return (Box::new(vulkan), chosen),
                Err(why) => chosen = Chosen { kind: Kind::Gl, why: format!("Vulkan would not open ({why})") },
            }
        }
        match Gl::on_window(self.window(), self.hidden_size()) {
            Ok(gl) => (Box::new(gl), chosen),
            Err(e) => panic!("brickloft editor: could not open OpenGL on the window: {e}. A desktop with OpenGL 3.3 is needed."),
        }
    }

    /// The same, for a window that is never shown: each frame is drawn at
    /// `width` by `height` pixels off the screen, and laid out at one
    /// pixel to a point whatever the screen's scale, so that the picture is
    /// the same on every computer.
    pub fn hidden(self, width: u32, height: u32) -> Desk {
        Desk { hidden: Some(Viewport::new_at_origo(width, height)), ..self }
    }

    /// The size a hidden editor draws at; `None` for a window.
    pub fn hidden_size(&self) -> Option<Viewport> {
        self.hidden
    }

    /// The window, for a renderer to draw in.
    pub fn window(&self) -> &winit::window::Window {
        &self.window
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

    /// Call `frame` for every frame, with the renderer to draw it with,
    /// for as long as the window is open, or until it ends with
    /// [`Ended::Quit`]. A frame drawn is shown; one that rested in the
    /// background (`rest`) is not.
    ///
    /// A window is drawn when winit says it is to be redrawn. Whether a
    /// window that is not on the screen is told so is the system's choice
    /// (on Windows the redraw comes as a paint message), so a hidden editor
    /// draws by the clock instead, every [`HIDDEN_FRAME`], once winit has
    /// handed over the events that came. A frame that rests is followed by
    /// the clock too, [`crate::rest::FRAME`] later, in a window as in a
    /// hidden editor, and no redraw is asked for until the window is back
    /// in front, when one is asked for at once.
    /// https://docs.rs/winit/0.28/winit/event/enum.Event.html#variant.MainEventsCleared
    pub fn render_loop<F: 'static + FnMut(Frame, &mut dyn Renderer) -> Ended>(self, mut renderer: Box<dyn Renderer>, mut frame: F) {
        let Desk { window, event_loop, dropped, hidden } = self;
        let mut input = Events::from_winit_window(&window);
        let mut due = Instant::now();
        // (none between frames, to measure what the card can do flat out: see `timing::unpaced`)
        let pace = if crate::timing::unpaced() { Duration::ZERO } else { HIDDEN_FRAME };
        // whether the window is in front, and whether the last frame rested (see `rest`)
        let mut seen = crate::rest::Seen::new(window.has_focus());
        let mut resting = false;
        event_loop.run(move |event, _, control_flow| match event {
            Event::MainEventsCleared if hidden.is_none() && !resting => window.request_redraw(),
            Event::MainEventsCleared => {
                // (woken early by an event, it waits on for the rest of the frame)
                if Instant::now() >= due {
                    let mut given = input.generate();
                    // (a hidden editor has no window in front: it rests only if asked to, see `rest`)
                    given.background = hidden.is_some() || seen.background();
                    if let Some(size) = hidden {
                        (given.viewport, given.device_pixel_ratio) = (size, 1.0);
                    }
                    match frame(given, renderer.as_mut()) {
                        Ended::Quit => {
                            *control_flow = ControlFlow::Exit;
                            return;
                        }
                        Ended::Rested => {
                            renderer.rest();
                            (resting, due) = (true, Instant::now() + crate::rest::FRAME);
                        }
                        Ended::Drawn => {
                            renderer.present();
                            resting = false;
                            // (a window that rested and drew, for a picture or with the setting switched off, goes back to its redraws)
                            if hidden.is_none() {
                                *control_flow = ControlFlow::Poll;
                                window.request_redraw();
                                return;
                            }
                            // (a frame that took longer than one is followed at once, not by a burst to catch up)
                            due = (due + pace).max(Instant::now());
                        }
                    }
                }
                *control_flow = ControlFlow::WaitUntil(due);
            }
            Event::RedrawRequested(_) if hidden.is_none() => {
                let mut given = input.generate();
                given.background = seen.background();
                match frame(given, renderer.as_mut()) {
                    Ended::Quit => *control_flow = ControlFlow::Exit,
                    Ended::Rested => {
                        renderer.rest();
                        (resting, due) = (true, Instant::now() + crate::rest::FRAME);
                        *control_flow = ControlFlow::WaitUntil(due);
                    }
                    Ended::Drawn => {
                        renderer.present();
                        *control_flow = ControlFlow::Poll;
                        window.request_redraw();
                    }
                }
            }
            Event::WindowEvent { ref event, .. } => {
                input.handle_winit_window_event(event);
                seen.note(event);
                match event {
                    WindowEvent::Resized(size) => renderer.resize(size.width, size.height),
                    WindowEvent::ScaleFactorChanged { new_inner_size, .. } => renderer.resize(new_inner_size.width, new_inner_size.height),
                    WindowEvent::CloseRequested => *control_flow = ControlFlow::Exit,
                    // (several files dropped together come one event each)
                    WindowEvent::DroppedFile(path) => dropped.borrow_mut().push(path.clone()),
                    _ => {}
                }
                // (back in front: drawn at once, and then at the screen's rate)
                if resting && hidden.is_none() && !seen.background() && *control_flow != ControlFlow::Exit {
                    resting = false;
                    *control_flow = ControlFlow::Poll;
                    window.request_redraw();
                }
            }
            // (the picture generator this editor started gives its model's memory back now, not after its idle minutes)
            #[cfg(not(target_arch = "wasm32"))]
            Event::LoopDestroyed => crate::generator::stop_service(),
            _ => {}
        });
    }
}
