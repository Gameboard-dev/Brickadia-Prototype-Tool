//! **Rest in the background**: a setting of this computer, off unless it
//! is switched on, under which a window that is not the one in use draws
//! nothing (the user, 2026-11-24: "Can you add an option in the global
//! settings to optimize the process when it's backgrounded or not
//! currently the active window? It defaults to off.").
//!
//! The editor otherwise draws every frame at the screen's rate whether its
//! window has the focus or not, so the graphics card goes on drawing a
//! picture nobody is looking at (docs/performance.md, "Resting in the
//! background"). Resting, a frame does everything but draw: Claude's
//! calls are answered, builds, joins and a landscape's plants are taken
//! in, jobs go on, copies and saves are written; only the shadows, the
//! scene, the panel's painting and the frame's showing are left out. The
//! frames come by the clock, [`FRAME`] apart, and not as fast as the
//! screen takes them.
//!
//! What still needs a picture draws one, resting or not: a GIF being
//! recorded (it would otherwise be a recording of one still frame), a
//! screenshot, and a picture Claude asked for. Back in front, the window
//! draws at once.
//!
//! "In the background" is the window without the focus, minimised (its
//! inside then nothing), or covered where the system says so: winit 0.28
//! reports `Occluded` on macOS and X11, not Windows, where a covered
//! window keeps the focus it had.
//! https://docs.rs/winit/0.28.7/winit/event/enum.WindowEvent.html#variant.Occluded
//!
//! A hidden editor (`--hidden`) has no window to be in front, so it would
//! always be in the background. It rests only when `--rest-in-background`
//! asks it to, and never because of the setting kept on this computer:
//! an agent's hidden editor beside the person at the desk keeps drawing
//! as it always has.

use std::time::Duration;

/// The name the setting is kept under in the settings file (`settings`), as `on` or `off`.
pub const KEPT_AS: &str = "rest_in_background";

/// How often a resting editor wakes to do what is not drawing: fifteen
/// times a second. Claude's calls are answered at a frame, so one waits a
/// fifteenth of a second at most for its frame, far within the seconds
/// its clients wait; a landscape's waves of plants and a build behind the
/// window are taken in as late, which nobody sees, the window being in
/// the background. Waking more often costs the processor more for
/// nothing seen; less often, and a run of calls (a test's hundreds) is
/// slow.
pub const FRAME: Duration = Duration::from_micros(1_000_000 / 15);

/// Whether the editor rests in the background, as it starts: when
/// `--rest-in-background` is given (`launch`), or else as kept (`kept`, the
/// settings file's text for it: `on` only, so that a damaged line leaves it
/// off, as it starts).
pub fn at_start(launch: bool, kept: Option<&str>) -> bool {
    launch || kept == Some("on")
}

/// Whether a window is in the background, from winit's events about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    focused: bool,
    occluded: bool,
    minimised: bool,
}

impl Seen {
    /// A window that has the focus as it opens, or not.
    pub fn new(focused: bool) -> Seen {
        Seen { focused, occluded: false, minimised: false }
    }

    /// Take in an event about the window: its focus, whether it is
    /// covered, and its size, which is nothing while it is minimised (on
    /// Windows, `WM_SIZE` with `SIZE_MINIMIZED` gives a size of 0 by 0).
    pub fn note(&mut self, event: &winit::event::WindowEvent) {
        use winit::event::WindowEvent;
        match event {
            WindowEvent::Focused(focused) => self.focused = *focused,
            WindowEvent::Occluded(occluded) => self.occluded = *occluded,
            WindowEvent::Resized(size) => self.minimised = size.width == 0 || size.height == 0,
            _ => {}
        }
    }

    /// Whether the window is not the one in use: without the focus, covered or minimised.
    pub fn background(&self) -> bool {
        !self.focused || self.occluded || self.minimised
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::dpi::PhysicalSize;
    use winit::event::WindowEvent;

    /// Off unless it is kept as `on` or asked for at launch; a damaged line is off.
    #[test]
    fn rest_in_background_is_off_unless_kept_on_or_asked_for() {
        assert!(!at_start(false, None));
        assert!(at_start(false, Some("on")));
        assert!(!at_start(false, Some("off")));
        assert!(!at_start(false, Some("yes please")));
        assert!(at_start(true, None) && at_start(true, Some("off")));
        // kept and read back through the settings file's text, as the panel keeps it
        let mut settings = crate::settings::Settings::default();
        settings.set(KEPT_AS, "on");
        assert!(at_start(false, crate::settings::Settings::parse(&settings.text()).get(KEPT_AS)));
        settings.set(KEPT_AS, "off");
        assert!(!at_start(false, crate::settings::Settings::parse(&settings.text()).get(KEPT_AS)));
    }

    /// The focus lost, the window minimised or covered is the background;
    /// each undone, it is in front again.
    #[test]
    fn a_window_without_the_focus_minimised_or_covered_is_in_the_background() {
        let mut seen = Seen::new(true);
        assert!(!seen.background());
        seen.note(&WindowEvent::Focused(false));
        assert!(seen.background());
        seen.note(&WindowEvent::Focused(true));
        assert!(!seen.background());
        seen.note(&WindowEvent::Resized(PhysicalSize::new(0, 0)));
        assert!(seen.background());
        seen.note(&WindowEvent::Resized(PhysicalSize::new(800, 600)));
        assert!(!seen.background());
        seen.note(&WindowEvent::Occluded(true));
        assert!(seen.background());
        seen.note(&WindowEvent::Occluded(false));
        assert!(!seen.background());
        assert!(Seen::new(false).background());
    }
}
