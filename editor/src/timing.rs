//! Where a frame's time goes: the processor's time in each stage of the
//! frame loop, the graphics card's own time from the renderer's clock
//! ([`CardClock`]: OpenGL timer queries, or Vulkan timestamps), and
//! how much was drawn, one line a frame in a CSV file. Step 0 of
//! docs/plan/rendering.md, and the figures in docs/performance.md
//! ("Step 0") were taken with it.
//!
//! Switched on by the environment variable `BRICKLOFT_FRAME_TIMES`, the
//! path of the file to write, and off otherwise. An environment variable
//! and not a cargo feature, so that the user's own release build measures
//! on their machine as it is, and each branch of the plan is measured by
//! the same switch with no build of its own. Off, it costs a test of an
//! `Option` at each stage of a frame, a dozen a frame, and nothing else:
//! no query is made and no clock is read.
//!
//! The processor's stages are laps: [`Timing::lap`] gives the time since
//! the last lap to the stage named, so the stages add up to the frame's
//! whole time and nothing is counted twice. The card's stages are timer
//! queries (`GL_TIME_ELAPSED` under OpenGL), which may not be nested, so they are taken
//! one after the other: the shadow map, the scene, and the panel. A
//! query's answer is not waited for, which would stop the processor until
//! the card had caught up and so measure something else. It is asked for
//! a few frames later, once the card says it is there, and the frame's
//! line is written then.
//! https://registry.khronos.org/OpenGL/extensions/ARB/ARB_timer_query.txt
//!
//! A build and a join are put together on other threads (see
//! `State::refresh_behind` and `State::pieces`): what they took there is
//! noted with [`note`] and written on the line of the frame they came in.

use std::collections::VecDeque;
use std::sync::Mutex;

/// The graphics card's clock, as a renderer keeps it: OpenGL's timer
/// queries (`render::gl`) or Vulkan's timestamps (`render::vulkan`). A
/// timing is a ticket, started and stopped around what the card is given,
/// and read a few frames later once [`CardClock::ready`] says the card has
/// answered, so that the processor never waits for the card to measure it.
pub trait CardClock {
    /// Start timing the card's work from here; `None` if no timer could be had.
    fn start(&mut self) -> Option<u32>;
    /// Stop the timing started last, and send the commands so far to the card.
    fn stop(&mut self);
    /// Whether the card has answered for `ticket`.
    fn ready(&mut self, ticket: u32) -> bool;
    /// What `ticket` measured, in ms, waiting if the card has not answered; the ticket is then free.
    fn read(&mut self, ticket: u32) -> f64;
}

/// A stage of the frame, as the processor spends it.
#[derive(Clone, Copy)]
pub enum Stage {
    /// the panel laid out (egui, `panel::show`)
    Panel,
    /// the mouse, the keys, MCP's calls and the camera
    Input,
    /// building the forms here, and taking builds done behind the window (core)
    Build,
    /// every brick with its colour (`State::painted`), joins put together here among it
    Painted,
    /// the other forms' and the water's bricks as instances (matrices and colours)
    Sets,
    /// finding the edited form's tiles that changed (`Tiles::take`)
    Take,
    /// the edited form's changed tiles given to the card (`Bricks::set_tile`)
    FillOwn,
    /// the other forms', the water's and the ghosts' instances given to the card (`InstancedMesh::set_instances`)
    FillRest,
    /// the shadow map drawn again
    Shadow,
    /// the drawing of the scene issued
    Scene,
    /// the panel drawn (egui's painting)
    Egui,
    /// all the rest: the dots, copies, pictures read back
    Other,
}

const STAGES: usize = 12;
const NAMES: [&str; STAGES] = ["panel", "input", "build", "painted", "sets", "take", "fill_own", "fill_rest", "shadow", "scene", "egui", "other"];

/// What the card is timed doing.
#[derive(Clone, Copy)]
pub enum Card {
    Shadow,
    Scene,
    Egui,
}

const CARDS: usize = 3;

/// Work noted from other threads since the last frame: a build's and a join's milliseconds.
static NOTED: Mutex<Vec<(&'static str, f64)>> = Mutex::new(Vec::new());

/// Whether timing is on, read from the environment once.
pub fn on() -> bool {
    use std::sync::OnceLock;
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| cfg!(not(target_arch = "wasm32")) && std::env::var_os("BRICKLOFT_FRAME_TIMES").is_some())
}

/// Whether a hidden editor that is timed draws its frames as fast as it
/// can, and not sixty a second (see `window::Desk::render_loop`): set by
/// `BRICKLOFT_FRAME_TIMES_UNPACED`, with timing on. A card given a frame
/// every 16.7 ms and little to draw in it runs at a lower clock, and its
/// timer queries then measure the slower card: paced, a frame says what
/// the card takes as it runs at 60 frames a second; unpaced, what it can
/// do flat out.
pub fn unpaced() -> bool {
    on() && std::env::var_os("BRICKLOFT_FRAME_TIMES_UNPACED").is_some()
}

/// Note what work done on another thread took, `what` being `build` or
/// `join`: written on the line of the frame that next ends. Nothing is
/// kept while timing is off.
pub fn note(what: &'static str, ms: f64) {
    if on() {
        if let Ok(mut noted) = NOTED.lock() {
            noted.push((what, ms));
        }
    }
}

/// One frame's figures, kept until its queries have come back.
#[derive(Default)]
struct Line {
    number: u64,
    start: f64,
    since_last: f64,
    cpu: [f64; STAGES],
    queries: [Option<u32>; CARDS],
    card: [f64; CARDS],
    /// bricks the card has (the edited form's, the others' and the water's instances)
    bricks: [u64; 2],
    /// instances and triangles drawn in the scene's pass (not the shadow's), and draw calls
    drawn: [u64; 3],
    rebuilt: bool,
    /// the MCP tools called in the frame, joined by `+`: what marks a measuring script's phases
    called: String,
    build: Option<f64>,
    join: Option<f64>,
    touch: Option<f64>,
    /// the window thread's processor cycles when the frame began, and in the frame (see [`thread_cycles`])
    cycles_at: u64,
    cycles: u64,
}

pub struct Timing {
    out: std::io::BufWriter<std::fs::File>,
    line: Line,
    lap_at: f64,
    open: Option<Card>,
    waiting: VecDeque<Line>,
    /// a touch made and not yet on the screen: the start of the frame it was made in
    touched: Option<f64>,
    frames: u64,
    /// the processor's cycle counter and the clock when timing began, for the cycles a millisecond (see [`thread_cycles`])
    tsc_from: (u64, f64),
}

/// The processor cycles the calling thread has used, and the processor's
/// cycle counter now, where the system tells them (Windows on x86-64;
/// zeros elsewhere, and the column is left empty).
///
/// The stages of a frame are laps of the clock, which a busy machine
/// lengthens: with other programs on every core the window's thread
/// waits its turn inside a stage, and the lap counts the wait. The cycles
/// the thread itself used do not grow with the wait, so a frame's
/// `thread_ms` says what its own work cost whatever else was running (as
/// `brickloft_core::par::meter` does for a build). `QueryThreadCycleTime`
/// counts in the units of the processor's time-stamp counter, which runs
/// at a fixed rate; that rate is found from the counter and the clock
/// over the run. `GetThreadTimes` was the other way, and moves in steps
/// of the system's tick, 15.6 ms, too coarse for a frame.
/// <https://learn.microsoft.com/en-us/windows/win32/api/realtimeapiset/nf-realtimeapiset-querythreadcycletime>
pub(crate) fn thread_cycles() -> (u64, u64) {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentThread() -> *mut std::ffi::c_void;
            fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
        }
        let mut cycles = 0u64;
        // SAFETY: the pseudo-handle of the calling thread, always valid, and a pointer to a u64 that lives across the call
        let ok = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) };
        // SAFETY: reading the time-stamp counter has no preconditions on x86-64
        let tsc = unsafe { std::arch::x86_64::_rdtsc() };
        if ok != 0 {
            return (cycles, tsc);
        }
    }
    (0, 0)
}

impl Timing {
    /// A timer, if `BRICKLOFT_FRAME_TIMES` names a file that can be
    /// written; `None` otherwise, which is the usual. A file that cannot be
    /// made is said on the standard error, once, and the editor runs on
    /// untimed.
    pub fn from_env() -> Option<Timing> {
        if !on() {
            return None;
        }
        let path = std::env::var_os("BRICKLOFT_FRAME_TIMES")?;
        let file = match std::fs::File::create(&path) {
            Ok(file) => file,
            Err(e) => {
                eprintln!("brickloft: BRICKLOFT_FRAME_TIMES names {path:?}, which could not be written ({e}), so frames are not timed. Give a path in a folder that exists.");
                return None;
            }
        };
        let mut out = std::io::BufWriter::new(file);
        use std::io::Write;
        let stages = NAMES.map(|name| format!("cpu_{name}")).join(",");
        let _ = writeln!(out, "frame,start_ms,since_last_ms,{stages},cpu_total,gpu_shadow,gpu_scene,gpu_egui,gpu_total,own_bricks,other_instances,drawn_instances,drawn_triangles,draw_calls,rebuilt,build_ms,join_ms,touch_ms,called,thread_ms");
        Some(Timing { out, line: Line::default(), lap_at: crate::now_ms(), open: None, waiting: VecDeque::new(), touched: None, frames: 0, tsc_from: (thread_cycles().1, crate::now_ms()) })
    }

    /// A frame begins.
    pub fn begin(&mut self) {
        let now = crate::now_ms();
        let since_last = if self.frames == 0 { 0.0 } else { now - self.line.start };
        self.line = Line { number: self.frames, start: now, since_last, cycles_at: thread_cycles().0, ..Line::default() };
        self.frames += 1;
        self.lap_at = now;
    }

    /// The time since the last lap was spent on `stage`.
    pub fn lap(&mut self, stage: Stage) {
        let now = crate::now_ms();
        self.line.cpu[stage as usize] += now - self.lap_at;
        self.lap_at = now;
    }

    /// Start timing the card's work on `card`, until [`Timing::card_end`].
    pub fn card_begin(&mut self, card: Card, clock: &mut dyn CardClock) {
        if let Some(ticket) = clock.start() {
            self.line.queries[card as usize] = Some(ticket);
            self.open = Some(card);
        }
    }

    /// The end of what [`Timing::card_begin`] began timing. The commands so
    /// far are sent to the card at once (`glFlush`): a query's end that
    /// waits in the driver's queue is not reached until something sends
    /// it, and a hidden editor, which never swaps buffers, sends nothing
    /// while it waits for its next frame. Without it the panel, the last
    /// thing drawn, was timed at up to a whole frame's wait, 16 to 30 ms.
    /// A flush does not wait for the card, so the processor's times stay
    /// as they were.
    pub fn card_end(&mut self, clock: &mut dyn CardClock) {
        if self.open.take().is_some() {
            clock.stop();
        }
    }

    /// The bricks the card has, the edited form's and the others' instances.
    pub fn bricks(&mut self, own: u64, others: u64) {
        self.line.bricks = [own, others];
    }

    /// What the scene's pass drew: instances, triangles, draw calls.
    pub fn drawn(&mut self, instances: u64, triangles: u64, calls: u64) {
        let d = &mut self.line.drawn;
        (d[0], d[1], d[2]) = (d[0] + instances, d[1] + triangles, d[2] + calls);
    }

    pub fn rebuilt(&mut self) {
        self.line.rebuilt = true;
    }

    /// The MCP tools called in this frame.
    pub fn called(&mut self, names: &[String]) {
        for name in names {
            if !self.line.called.is_empty() {
                self.line.called.push('+');
            }
            self.line.called.push_str(name);
        }
    }

    /// The edited form's bricks are out of date from this frame on: a touch
    /// of the brush, or any other change, was made in it. A second change
    /// before the first is shown is timed from the first.
    pub fn touched(&mut self) {
        self.touched.get_or_insert(self.line.start);
    }

    /// The bricks the edited form was asked for are what the card has now:
    /// the time from the touch to the end of this frame is the touch's.
    pub fn shown(&mut self) {
        if let Some(at) = self.touched.take() {
            self.line.touch = Some(crate::now_ms() - at);
        }
    }

    /// Whether a touch is waiting to be shown.
    pub fn touch_waiting(&self) -> bool {
        self.touched.is_some()
    }

    /// The frame ends: its line waits for its queries, and the lines of
    /// earlier frames whose queries have come back are written.
    pub fn end(&mut self, clock: &mut dyn CardClock) {
        self.lap(Stage::Other);
        self.line.cycles = thread_cycles().0.saturating_sub(self.line.cycles_at);
        self.card_end(clock);
        if let Ok(mut noted) = NOTED.lock() {
            for (what, ms) in noted.drain(..) {
                match what {
                    "build" => self.line.build = Some(self.line.build.unwrap_or(0.0) + ms),
                    _ => self.line.join = Some(self.line.join.unwrap_or(0.0) + ms),
                }
            }
        }
        self.waiting.push_back(std::mem::take(&mut self.line));
        self.line.start = self.waiting.back().map_or(0.0, |l| l.start);
        while let Some(front) = self.waiting.front() {
            let came = front.queries.iter().flatten().all(|q| clock.ready(*q));
            // (a dozen frames ahead of the card, the processor waits for the oldest: drawing flat out, a hidden
            // editor never swaps buffers, which is where a window's processor waits, and would run on ahead)
            if !came && self.waiting.len() < 12 {
                break;
            }
            let mut line = self.waiting.pop_front().unwrap();
            for (k, query) in line.queries.iter().enumerate() {
                if let Some(q) = *query {
                    // (waits, if it has not come)
                    line.card[k] = clock.read(q);
                }
            }
            self.write(&line);
        }
    }

    fn write(&mut self, line: &Line) {
        use std::io::Write;
        let ms = |v: f64| format!("{v:.3}");
        let maybe = |v: Option<f64>| v.map_or(String::new(), ms);
        let cpu: Vec<String> = line.cpu.iter().map(|v| ms(*v)).collect();
        // (the counter's rate over the run so far: cycles a millisecond)
        let (tsc, now) = (thread_cycles().1, crate::now_ms());
        let rate = tsc.saturating_sub(self.tsc_from.0) as f64 / (now - self.tsc_from.1);
        let thread = if line.cycles > 0 && rate > 0.0 { ms(line.cycles as f64 / rate) } else { String::new() };
        let _ = writeln!(
            self.out,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            line.number,
            ms(line.start),
            ms(line.since_last),
            cpu.join(","),
            ms(line.cpu.iter().sum()),
            ms(line.card[0]),
            ms(line.card[1]),
            ms(line.card[2]),
            ms(line.card.iter().sum()),
            line.bricks[0],
            line.bricks[1],
            line.drawn[0],
            line.drawn[1],
            line.drawn[2],
            line.rebuilt as u8,
            maybe(line.build),
            maybe(line.join),
            maybe(line.touch),
            line.called,
            thread
        );
        // (flushed at every line, a write of a few hundred bytes, so that an editor that stops or is stopped part of the way loses none)
        let _ = self.out.flush();
    }
}

impl Drop for Timing {
    fn drop(&mut self) {
        use std::io::Write;
        let _ = self.out.flush();
    }
}
