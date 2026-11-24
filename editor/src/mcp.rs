//! Letting Claude drive the editor, through the Model Context Protocol.
//!
//! MCP is how an AI assistant calls the tools a program offers:
//! https://modelcontextprotocol.io/specification/2025-06-18
//! The editor offers its workspace as tools (see [`TOOLS`]): read the forms,
//! add one, change one's settings, colours, place and grid, remove one. A
//! change made this way goes through the same code as one made by hand, so
//! it is fitted, drawn and added to the undo history like any other, and is
//! seen in the view as it happens.
//!
//! ## How Claude reaches the editor
//!
//! Over HTTP, on this computer only (the protocol's "Streamable HTTP"
//! transport). The protocol's other transport has the assistant start the
//! program itself and talk over its standard input and output. That suits a
//! tool with no window. The editor is a window the player already has open
//! and wants to watch, so the assistant has to reach a program that is
//! already running, which is what a listening port is for.
//!
//! The HTTP is read and written here by hand, on the standard library's
//! sockets. One request is one small JSON message with a length given in
//! advance and one JSON message goes back, which is a few dozen lines; a web
//! server crate would bring an asynchronous runtime with it for the same.
//!
//! ## What is trusted
//!
//! Nothing that arrives. A request may come from any program on this
//! computer, or from a web page open in a browser on it, so:
//!
//! - the listener is bound to 127.0.0.1, and is off until the player turns
//!   it on in the panel (or starts the editor with `--claude` or `--hidden`);
//! - a request must be addressed to this computer by name (`Host`), and if
//!   a browser sent it (`Origin`) from a page of this computer, which is the
//!   protocol's defence against a web page elsewhere reaching a local
//!   server: https://modelcontextprotocol.io/specification/2025-06-18/basic/transports#security-warning
//! - a request's head and body are limited in size and in the time they may
//!   take to arrive;
//! - every setting is read by the parser that reads a saved form
//!   (`brickloft_core::report::parse_spec`) and built by the checks any form is
//!   built by, and the number of forms, points and colours is limited.
//!
//! Desktop only: a web page cannot listen for connections.

use crate::paint::{Mode, Paint};
use crate::state::{out_of_grid, Leg, Placed, State};
use brickloft_core::DVec3;
use brickloft_core::report::spec_text;
use brickloft_core::spec::Spec;
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod tools;
pub use tools::*;

/// The versions of the protocol this speaks, newest first.
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// The most a request's head and its body may be, in bytes. A body is a
/// tool call: a few hundred bytes, or a few thousand for a form with many
/// points.
const MAX_HEAD: usize = 16 << 10;
const MAX_BODY: usize = 1 << 20;
/// How long a request may take to arrive, and its answer to be taken.
const SOCKET_WAIT: Duration = Duration::from_secs(5);
/// How long a connection is kept after its answer for the other end to close it.
const LINGER: Duration = Duration::from_secs(2);
/// How long the frame loop is given to carry out a tool call.
const CALL_WAIT: Duration = Duration::from_secs(30);
/// How long a picture waits for the forms still being built behind the
/// window (a landscape's plants: see `State::build_owed`) before it is
/// taken with them missing, and says so. Well inside [`CALL_WAIT`], so
/// that the picture comes and not a call that did not answer in time.
const PICTURE_PATIENCE: Duration = Duration::from_secs(20);
/// How long a hidden editor waits with no request before it closes itself
/// (see `lib::run_form`). An agent that stopped without calling `quit`
/// would otherwise leave an editor drawing sixty frames a second that the
/// user cannot see to close. Long enough for an agent to build the program
/// again between two calls.
pub const LEFT_BEHIND: Duration = Duration::from_secs(20 * 60);

/// The most forms a workspace may hold when they are set from outside.
/// (The most points and added points a form may have are the core's, checked
/// where any form's text is read: `brickloft_core::spec::MOST_POINTS`.)
const MAX_FORMS: usize = 200;

/// What the editor offers: each tool's name, what to tell Claude about it,
/// and the JSON Schema of what it takes.
const TOOLS: &str = include_str!("mcp_tools.json");

/// The tools as listed: [`TOOLS`] with each settings table's text put in
/// where it names it, so that a setting's MCP sentence is written once, in
/// its table (see `brickloft_core::settings`), and made once, the first
/// time the tools are asked for.
fn tools_text() -> &'static str {
    static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TEXT.get_or_init(|| {
        use brickloft_core::{canvas::Canvas, furniture::Furniture, glass::Glass, grass::Grass, maze::Maze, pattern::Mosaic, pillar::Pillar, rotunda::Rotunda, tree::Tree};
        // (each put inside a JSON string, so escaped as one)
        let quoted = |text: &str| serde_json::to_string(text).map(|s| s[1..s.len() - 1].to_string()).unwrap_or_default();
        let names = |fields: &[&brickloft_core::settings::Field]| quoted(&brickloft_core::settings::names(fields));
        let mut text = TOOLS.to_string();
        for (form, fields, values) in [("grass", Grass::FIELDS, Grass::mcp_text()), ("maze", Maze::FIELDS, Maze::mcp_text()), ("pillar", Pillar::FIELDS, Pillar::mcp_text()), ("mosaic", Mosaic::FIELDS, Mosaic::mcp_text()), ("glass", Glass::FIELDS, Glass::mcp_text()), ("canvas", Canvas::FIELDS, Canvas::mcp_text()), ("rotunda", Rotunda::FIELDS, Rotunda::mcp_text()), ("furniture", Furniture::FIELDS, Furniture::mcp_text()), ("tree", Tree::FIELDS, Tree::mcp_text())] {
            text = text.replace(&format!("@{form}_names@"), &names(fields)).replace(&format!("@{form}_values@"), &quoted(&values));
        }
        text
    })
}

/// What a tool gives back: words, or a picture as the bytes of a PNG file.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Text(String),
    /// text not yet written out, which the socket's thread writes (see `tools::randomized_told`)
    Json(Value),
    /// a PNG, and what it leaves out, if anything
    Picture(Vec<u8>, Option<String>),
}

type Answered = Result<Answer, String>;

/// One tool call on its way to the frame loop, and where its answer goes.
struct Call {
    name: String,
    arguments: Value,
    answer: Sender<Answered>,
}

/// The listener, as the frame loop holds it. Dropping it stops listening.
pub struct Server {
    calls: Receiver<Call>,
    stop: Arc<AtomicBool>,
    /// Those waiting for a picture of the window: the widest each will
    /// take, whether it is to have the panel in it, and where to send it. A
    /// picture can only be taken once the frame has been drawn, which is
    /// after the calls are carried out.
    /// Also when each was asked for (see `building`).
    waiting: Vec<(u32, bool, Sender<Answered>, Instant)>,
    /// How many of those have waited a whole frame. A picture is of the
    /// frame after the one it was asked in: the panel of the frame it was
    /// asked in was laid out before the call was read, with whatever notice
    /// the call before it had put up, and the notice of a call is not part
    /// of what the caller asked to see.
    ripe: usize,
    /// How many forms are still being built behind the window, set by the
    /// frame loop each frame: a picture waits for them, for at most
    /// [`PICTURE_PATIENCE`], as it waits for the camera's flight.
    pub building: usize,
    /// Whether the `quit` tool may close the editor: only a hidden one,
    /// which an agent started for itself. A window is the player's, and an
    /// agent that closed it would take the player's unsaved work with it.
    pub may_quit: bool,
    /// when `quit` was called, if it has been
    quitting: Option<Instant>,
    /// The steps of the mouse that `pointer` asked for and the frame loop
    /// has still to give the view, one a frame (see [`Server::next_pointer`]),
    /// and the asker, answered once the last has been given.
    pointing: std::collections::VecDeque<Pointing>,
    pointed: Option<Sender<Answered>>,
    /// Who asked for the Randomize being composed behind the window
    /// (`randomize_lawn`), answered once it is made (see
    /// `State::begin_randomize`): composed in the call, a lawn 1000 by 800
    /// held the frame loop for 3 to 4.6 s, the window still.
    randomizing: Option<Sender<Answered>>,
    /// where the mouse was last put by `pointer`, in the window's pixels from its top left, and the button it holds down
    pointer_at: [f32; 2],
    pointer_held: Option<three_d::MouseButton>,
    /// how many connections are being answered, the one `quit` came on among them
    open: Arc<AtomicUsize>,
    /// when the last connection was made, in milliseconds after `began`
    heard: Arc<AtomicU64>,
    began: Instant,
    /// The work under way, for `get_jobs`, which is answered from here on
    /// the connection's own thread and not by the frame loop (see
    /// [`Board`]).
    board: Board,
}

/// The work under way as `get_jobs` tells it: the editor's jobs as the
/// frame loop last saw them (see `State::jobs`), and the tool call being
/// carried out, if one is.
///
/// A tool call is carried out by the frame loop, which does nothing else
/// until it is done. One that builds a large form holds it for seconds,
/// and a `get_jobs` sent meanwhile on another connection would wait
/// behind it to be told nothing was under way. So `get_jobs` is answered
/// from this, which the frame loop writes and the connection's thread
/// reads. Each job holds its progress bar itself, so what it reads is
/// current even while the frame loop is held. A lock is right here: it is
/// taken once a frame and once a call, never in a loop.
type Board = Arc<std::sync::Mutex<Vec<crate::jobs::Job>>>;

/// The jobs as `get_jobs` gives them.
fn jobs_told(jobs: &[crate::jobs::Job], now_ms: f64) -> String {
    let listed: Vec<Value> = jobs
        .iter()
        .map(|job| {
            let stage = job.progress.stage();
            json!({
                "name": job.name,
                "stage": (stage != brickloft_core::progress::Stage::Starting).then(|| stage.word()),
                "fraction": job.progress.fraction().map(|f| (f as f64 * 1000.0).round() / 1000.0),
                "seconds": ((now_ms - job.began_ms) / 100.0).round() / 10.0,
                "cancel": job.cancel.map(crate::jobs::Cancel::word),
            })
        })
        .collect();
    json!({ "jobs": listed }).to_string()
}

/// Counts a connection as open for as long as it is held, however its
/// thread ends.
struct Open(Arc<AtomicUsize>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The widest picture given unless a narrower or wider one is asked for,
/// and the widest that may be asked for, in pixels. A picture is sent as
/// text a third again its size, and is read by a model that is charged for
/// its area: a window's full width is seldom worth either.
const USUAL_WIDTH: u32 = 1280;
const WIDEST: u32 = 4096;

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Server {
    /// Start listening on this computer, on `port` (7878 unless the
    /// program was told another: see `launch`), or on any free port for
    /// port 0; returns the port taken. `Err` says why not, most often that
    /// another program has the port.
    pub fn start_on(port: u16) -> Result<(Server, u16), String> {
        let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("could not listen on port {port}: {e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        // not blocking, so that the thread can see it has been told to stop
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let (calls_in, calls) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let (open, heard, began) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicU64::new(0)), Instant::now());
        let (opened, hearing) = (open.clone(), heard.clone());
        let board: Board = Arc::default();
        let read = board.clone();
        std::thread::spawn(move || {
            while !stopped.load(Ordering::Relaxed) {
                match listener.accept() {
                    // each in a thread of its own: one that is slow to send, or
                    // being waited on to close, does not hold up the next
                    Ok((stream, _)) => {
                        let calls = calls_in.clone();
                        opened.fetch_add(1, Ordering::Relaxed);
                        hearing.store(began.elapsed().as_millis() as u64, Ordering::Relaxed);
                        let open = Open(opened.clone());
                        let board = read.clone();
                        std::thread::spawn(move || {
                            serve_one(stream, &calls, &board);
                            drop(open);
                        });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(25)),
                }
            }
        });
        Ok((Server { calls, stop, waiting: Vec::new(), ripe: 0, building: 0, may_quit: false, quitting: None, pointing: Default::default(), pointed: None, randomizing: None, pointer_at: [0.0; 2], pointer_held: None, open, heard, began, board }, port))
    }

    /// Whether the editor is to close now: `quit` has been called, and its
    /// answer has gone out. Closed the moment the call was read, the editor
    /// would take the connection down with the answer still in it; so it
    /// waits for every open connection to finish, which the client ends by
    /// closing it, or for as long as one may be kept open after its answer.
    pub fn closed(&self) -> bool {
        self.quitting.is_some_and(|at| self.open.load(Ordering::Relaxed) == 0 || at.elapsed() > LINGER + SOCKET_WAIT)
    }

    /// How long since the last connection was made, or since listening
    /// began if none has been.
    pub fn idle(&self) -> Duration {
        self.began.elapsed().saturating_sub(Duration::from_millis(self.heard.load(Ordering::Relaxed)))
    }

    /// Carry out the tool calls that have arrived, on the workspace. Called
    /// once a frame. Returns the names of the tools called, to be shown.
    pub fn serve(&mut self, state: &mut State, now_ms: impl Fn() -> f64 + Copy) -> Vec<String> {
        let mut called = Vec::new();
        self.ripe = self.waiting.len();
        let post = |board: &Board, jobs: Vec<crate::jobs::Job>| {
            if let Ok(mut posted) = board.lock() {
                *posted = jobs;
            }
        };
        post(&self.board, state.jobs());
        // (a Randomize made since the last frame answered: see `State::poll_randomize`)
        if let Some(asker) = self.randomizing.take() {
            match state.randomize_done.take() {
                Some(made) => {
                    let _ = asker.send(tools::randomized_told(state, made, now_ms).map(Answer::Json));
                }
                None => self.randomizing = Some(asker),
            }
        }
        while let Ok(call) = self.calls.try_recv() {
            if self.quitting.is_some() {
                let _ = call.answer.send(Err("the editor is closing".into()));
                continue;
            }
            if call.name == "quit" {
                let answer = if self.may_quit {
                    self.quitting = Some(Instant::now());
                    Ok(Answer::Text("The editor is closing.".into()))
                } else {
                    Err("quit closes only an editor started with --hidden. This one has a window, which is the player's to close.".into())
                };
                let _ = call.answer.send(answer);
            } else if call.name == "pointer" {
                // (a hidden editor's alone, as `quit` is: a window's mouse is the player's)
                match (self.may_quit, pointer_steps(&call.arguments)) {
                    (false, _) => {
                        let _ = call.answer.send(Err("pointer works only in an editor started with --hidden. This one has a window, whose mouse is the player's.".into()));
                    }
                    (true, Err(why)) => {
                        let _ = call.answer.send(Err(why));
                    }
                    (true, Ok(steps)) => {
                        // (a call still waiting is answered first: its steps are given before these)
                        if let Some(waiting) = self.pointed.take() {
                            let _ = waiting.send(Ok(Answer::Text("Done; more steps were asked for after these.".into())));
                        }
                        self.pointing.extend(steps);
                        self.pointed = Some(call.answer);
                    }
                }
            } else if call.name == "randomize_lawn" {
                // (composed behind the window, and answered when it is made; refused while another is: see `tools::randomize_asked`)
                match tools::randomize_asked(state, &call.arguments).and_then(|(seed, density)| state.begin_randomize(seed, density, true)) {
                    Ok(()) => self.randomizing = Some(call.answer),
                    Err(why) => {
                        let _ = call.answer.send(Err(why));
                    }
                }
            } else if call.name == "take_screenshot" {
                let width = call.arguments.get("max_width").and_then(Value::as_u64).map_or(USUAL_WIDTH, |w| (w as u32).clamp(64, WIDEST));
                let panel = call.arguments.get("panel").and_then(Value::as_bool).unwrap_or(true);
                self.waiting.push((width, panel, call.answer, Instant::now()));
            } else {
                // (the call itself on the board while it is carried out: how far it has got is not measured, since it may build several forms in turn, but how long it has run is told)
                let mut jobs = state.jobs();
                jobs.push(crate::jobs::Job { name: format!("Carrying out {}", call.name), began_ms: crate::now_ms(), progress: brickloft_core::progress::Progress::new(), cancel: None });
                post(&self.board, jobs);
                let answer = apply(state, &call.name, &call.arguments, now_ms).map(Answer::Text);
                post(&self.board, state.jobs());
                // (the asker may have given up waiting: nothing to do about that)
                let _ = call.answer.send(answer);
            }
            called.push(call.name);
        }
        // the steps of the mouse all given to the view, each in a frame before this one
        if self.pointing.is_empty() {
            if let Some(waiting) = self.pointed.take() {
                let _ = waiting.send(Ok(Answer::Text("Done: each step was given to the view in a frame of its own.".into())));
            }
        }
        called
    }

    /// The next step of the mouse that `pointer` asked for, as the window
    /// would give it to the frame loop, for a window `height` pixels high:
    /// one a frame, so that each is seen as the player's would be, with a
    /// frame drawn between them.
    pub fn next_pointer(&mut self, height: u32) -> Option<(three_d::Event, bool)> {
        let step = self.pointing.pop_front()?;
        let position = three_d::PhysicalPoint { x: step.at[0], y: height as f32 - step.at[1] };
        let modifiers = three_d::Modifiers { alt: step.alt, ctrl: step.ctrl, shift: step.shift, command: false };
        let button = if step.right { three_d::MouseButton::Right } else { three_d::MouseButton::Left };
        let delta = (step.at[0] - self.pointer_at[0], step.at[1] - self.pointer_at[1]);
        self.pointer_at = step.at;
        Some(match step.kind {
            Step::Key { key, down: true, numpad } => (three_d::Event::KeyPress { kind: key, modifiers, handled: false }, numpad),
            Step::Key { key, down: false, numpad } => (three_d::Event::KeyRelease { kind: key, modifiers, handled: false }, numpad),
            _ => (self.mouse(step, position, modifiers, button, delta), false),
        })
    }

    /// The event of a step of the mouse.
    fn mouse(&mut self, step: Pointing, position: three_d::PhysicalPoint, modifiers: three_d::Modifiers, button: three_d::MouseButton, delta: (f32, f32)) -> three_d::Event {
        match step.kind {
            Step::Press => {
                self.pointer_held = Some(button);
                three_d::Event::MousePress { button, position, modifiers, handled: false }
            }
            Step::Move => three_d::Event::MouseMotion { button: self.pointer_held, delta, position, modifiers, handled: false },
            Step::Release | Step::Key { .. } => {
                self.pointer_held = None;
                three_d::Event::MouseRelease { button, position, modifiers, handled: false }
            }
        }
    }

    /// Whether anyone is waiting for a picture of the window: with the
    /// panel in it, or of the view before the panel is drawn over it.
    pub fn wants_picture(&self, panel: bool) -> bool {
        self.waiting[..self.ripe].iter().any(|w| self.due(w, panel))
    }

    /// Whether the picture `w` asked for is to be taken now, with the
    /// panel in it or not: once nothing is being built behind the window,
    /// or once it has waited as long as it may.
    fn due(&self, w: &(u32, bool, Sender<Answered>, Instant), panel: bool) -> bool {
        w.1 == panel && (self.building == 0 || w.3.elapsed() >= PICTURE_PATIENCE)
    }

    /// Give those waiting for it the picture of the window as it was just
    /// drawn, with the panel or before it, as rows of pixels from the top:
    /// each one no wider than it asked for.
    pub fn give_picture(&mut self, panel: bool, width: u32, height: u32, pixels: &[[u8; 4]]) {
        let mut late = self.waiting.split_off(self.ripe);
        let (ready, mut still): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiting).into_iter().partition(|w| self.due(w, panel));
        self.ripe = still.len();
        still.append(&mut late);
        self.waiting = still;
        let missing = (self.building > 0).then(|| format!("{} forms are still being built behind the window and are not in this picture, which waited {} seconds for them: get_jobs tells how far they have got.", self.building, PICTURE_PATIENCE.as_secs()));
        for (widest, _, answer, _) in ready {
            let (w, h, smaller) = shrunk(width, height, pixels, widest);
            let _ = answer.send(crate::send::png_of(w, h, &smaller).map(|png| Answer::Picture(png, missing.clone())));
        }
    }
}

/// A picture made no wider than `widest` by averaging squares of pixels.
/// By whole numbers of pixels: a picture of small sharp text and thin lines
/// stays legible when each new pixel is the average of a square of old
/// ones, and is smeared by a resize to an arbitrary width.
fn shrunk(width: u32, height: u32, pixels: &[[u8; 4]], widest: u32) -> (u32, u32, Vec<[u8; 4]>) {
    let by = width.div_ceil(widest.max(1)).max(1) as usize;
    let (w, h) = (width as usize / by, height as usize / by);
    if by == 1 || w == 0 || h == 0 || pixels.len() != width as usize * height as usize {
        return (width, height, pixels.to_vec());
    }
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            for dy in 0..by {
                for dx in 0..by {
                    let p = pixels[(y * by + dy) * width as usize + x * by + dx];
                    for k in 0..4 {
                        sum[k] += p[k] as u32;
                    }
                }
            }
            out.push(sum.map(|v| (v / (by * by) as u32) as u8));
        }
    }
    (w as u32, h as u32, out)
}

/// Bytes as base64 text, which is how the protocol carries a picture.
/// https://datatracker.ietf.org/doc/html/rfc4648#section-4
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let n = (three[0] as u32) << 16 | (*three.get(1).unwrap_or(&0) as u32) << 8 | *three.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            // a group short of three bytes is padded with `=`
            out.push(if k <= three.len() { LETTERS[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

impl Server {
    #[cfg(test)]
    fn waiting_for_a_picture(&self) -> usize {
        self.waiting.len()
    }
}

// ---------------------------------------------------------------- HTTP

/// The parts of a request's head that matter here.
#[derive(Debug, PartialEq)]
struct Head {
    method: String,
    path: String,
    host: Option<String>,
    origin: Option<String>,
    version: Option<String>,
    length: usize,
}

/// Read a request's head from its text (everything before the blank line).
fn parse_head(text: &str) -> Result<Head, &'static str> {
    let mut lines = text.split("\r\n");
    let mut first = lines.next().ok_or("empty request")?.split(' ');
    let (Some(method), Some(path), Some(_)) = (first.next(), first.next(), first.next()) else { return Err("malformed request line") };
    let mut head = Head { method: method.to_string(), path: path.to_string(), host: None, origin: None, version: None, length: 0 };
    for line in lines.filter(|l| !l.is_empty()) {
        let (name, value) = line.split_once(':').ok_or("malformed header")?;
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "host" => head.host = Some(value.to_string()),
            "origin" => head.origin = Some(value.to_string()),
            "mcp-protocol-version" => head.version = Some(value.to_string()),
            "content-length" => head.length = value.parse().map_err(|_| "malformed Content-Length")?,
            // a body sent in pieces has no length given in advance: not read
            "transfer-encoding" => return Err("Transfer-Encoding is not supported; send Content-Length"),
            _ => {}
        }
    }
    Ok(head)
}

/// Whether a name with an optional port is this computer's.
fn is_local(host: &str) -> bool {
    let name = host.rsplit_once(':').map_or(host, |(name, port)| if port.chars().all(|c| c.is_ascii_digit()) { name } else { host });
    matches!(name, "127.0.0.1" | "localhost" | "[::1]")
}

/// Why a request is refused before it is read any further, if it is: as an
/// HTTP status and a word of explanation.
fn refusal(head: &Head) -> Option<(u16, &'static str)> {
    if !head.host.as_deref().is_some_and(is_local) {
        return Some((403, "this server answers only when addressed as this computer"));
    }
    // a browser says which page a request came from; anything else sends none
    if let Some(origin) = &head.origin {
        let from = origin.strip_prefix("http://").or_else(|| origin.strip_prefix("https://")).unwrap_or(origin);
        if !is_local(from) {
            return Some((403, "requests from web pages elsewhere are refused"));
        }
    }
    if head.path != "/mcp" {
        return Some((404, "the MCP endpoint is /mcp"));
    }
    if head.method != "POST" {
        // (the protocol's answer to a GET where no stream of events is offered)
        return Some((405, "only POST is offered"));
    }
    if head.version.as_deref().is_some_and(|v| !VERSIONS.contains(&v)) {
        return Some((400, "unsupported MCP-Protocol-Version"));
    }
    if head.length > MAX_BODY {
        return Some((413, "the request is too large"));
    }
    None
}

fn respond(stream: &mut TcpStream, status: u16, body: &str, json: bool) {
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Content Too Large",
        _ => "Error",
    };
    let kind = if json { "application/json" } else { "text/plain; charset=utf-8" };
    let allow = if status == 405 { "Allow: POST\r\n" } else { "" };
    // The body is sent "chunked": its length in hexadecimal on a line of
    // its own, the body, then a chunk of no length to end it.
    // https://www.rfc-editor.org/rfc/rfc9112#section-7.1
    // The plainer way is a Content-Length header. On the machine this was
    // written on, something that reads local web traffic on its way
    // through (a virus scanner's web shield, most likely) took that header
    // out of every answer, the standard library's own test server's
    // included, and put "transfer-encoding: chunked" in its place over a
    // body it had not chunked: an answer no client can read. An answer that
    // really is chunked comes through untouched, and every HTTP/1.1 client
    // reads one.
    let whole = if body.is_empty() {
        format!("HTTP/1.1 {status} {reason}\r\nContent-Type: {kind}\r\nTransfer-Encoding: chunked\r\n{allow}Connection: close\r\n\r\n0\r\n\r\n")
    } else {
        format!("HTTP/1.1 {status} {reason}\r\nContent-Type: {kind}\r\nTransfer-Encoding: chunked\r\n{allow}Connection: close\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n", body.len())
    };
    let _ = stream.write_all(whole.as_bytes());
    let _ = stream.flush();
    // Then the other end is left to close first, for a moment. The end of
    // a chunked answer is in the answer, so a client has no need to wait
    // for this end. Closed from here the moment the last byte was handed
    // over, a long answer (a picture) arrived cut short about one time in
    // two on the machine this was written on, behind a virus scanner and a
    // VPN client that both pass local traffic through themselves: the
    // connection was reset with the tail of the answer still on its way.
    let _ = stream.set_read_timeout(Some(LINGER));
    let mut rest = [0u8; 256];
    while matches!(stream.read(&mut rest), Ok(n) if n > 0) {}
}

/// Read one request from a connection, answer it, and close.
fn serve_one(mut stream: TcpStream, calls: &Sender<Call>, board: &Board) {
    // (a connection taken from a listener that does not block may not block either)
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(SOCKET_WAIT));
    let _ = stream.set_write_timeout(Some(SOCKET_WAIT));
    let mut bytes: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 4096];
    let end = loop {
        if let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
        if bytes.len() > MAX_HEAD {
            return respond(&mut stream, 400, "the request's head is too large", false);
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => bytes.extend_from_slice(&chunk[..n]),
        }
    };
    let head = match std::str::from_utf8(&bytes[..end]).map_err(|_| "the request's head is not text").and_then(parse_head) {
        Ok(head) => head,
        Err(why) => return respond(&mut stream, 400, why, false),
    };
    if let Some((status, why)) = refusal(&head) {
        return respond(&mut stream, status, why, false);
    }
    let mut body = bytes.split_off(end + 4);
    while body.len() < head.length {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => body.extend_from_slice(&chunk[..n]),
        }
    }
    body.truncate(head.length);
    let Ok(text) = std::str::from_utf8(&body) else { return respond(&mut stream, 400, "the request's body is not text", false) };
    // a tool call is handed to the frame loop and waited for; but for `get_jobs`, answered here (see `Board`)
    let call = |name: &str, arguments: &Value| -> Answered {
        if name == "get_jobs" {
            let jobs = board.lock().map(|jobs| jobs.clone()).unwrap_or_default();
            return Ok(Answer::Text(jobs_told(&jobs, crate::now_ms())));
        }
        let (answer, answered) = channel();
        calls.send(Call { name: name.to_string(), arguments: arguments.clone(), answer }).map_err(|_| "the editor is closing".to_string())?;
        answered.recv_timeout(CALL_WAIT).map_err(|_| "the editor did not answer in time".to_string())?
    };
    match answer(text, &call) {
        Some(reply) => respond(&mut stream, 200, &reply.to_string(), true),
        None => respond(&mut stream, 202, "", false),
    }
}

// ---------------------------------------------------------------- the protocol

/// Answer one JSON-RPC message: `None` for one that wants no answer (a
/// notification, or an answer to something this never asked).
fn answer(body: &str, call: &dyn Fn(&str, &Value) -> Answered) -> Option<Value> {
    let failed = |id: Value, code: i32, message: String| Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }));
    let Ok(message) = serde_json::from_str::<Value>(body) else { return failed(Value::Null, -32700, "the request is not JSON".into()) };
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        // several messages at once went out of the protocol in 2025-06-18
        return if message.is_object() { None } else { failed(Value::Null, -32600, "one message to a request".into()) };
    };
    let id = message.get("id").filter(|id| !id.is_null()).cloned()?;
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => {
            // the version asked for if this speaks it, or else this one's newest
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
            let version = VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "brickloft", "title": "Brickloft editor", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Tools for the Brickloft editor, which fits curved forms with Brickadia microbricks. Lengths are in microbricks (a fifth of a stud) and may end in a half. Call get_workspace first: forms are named by their place in its list, which every tool that changes the workspace returns afresh. A workspace is never empty: the editor starts with one cube. To build something of your own, change that cube into your first form with update_form, and do not leave it standing beside what you add. The player is watching the editor and sees each change as it is made."
            })
        }
        "ping" => json!({}),
        "tools/list" => serde_json::from_str(tools_text()).unwrap_or_else(|_| json!({ "tools": [] })),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else { return failed(id, -32602, "tools/call needs a name".into()) };
            if !tool_names().iter().any(|t| t == name) {
                return failed(id, -32602, format!("Unknown tool: {name}"));
            }
            let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match call(name, &arguments) {
                Ok(Answer::Text(text)) => json!({ "content": [{ "type": "text", "text": text }], "isError": false }),
                Ok(Answer::Json(told)) => json!({ "content": [{ "type": "text", "text": told.to_string() }], "isError": false }),
                Ok(Answer::Picture(png, None)) => json!({ "content": [{ "type": "image", "data": base64(&png), "mimeType": "image/png" }], "isError": false }),
                Ok(Answer::Picture(png, Some(missing))) => json!({ "content": [{ "type": "image", "data": base64(&png), "mimeType": "image/png" }, { "type": "text", "text": missing }], "isError": false }),
                Err(why) => json!({ "content": [{ "type": "text", "text": why }], "isError": true }),
            }
        }
        other => return failed(id, -32601, format!("Method not found: {other}")),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// Each tool's name, and whether it only asks: MCP's own `readOnlyHint`
/// annotation in `mcp_tools.json`, read once.
/// https://modelcontextprotocol.io/specification/2025-06-18/server/tools
///
/// Which tools changed nothing was decided by the shape of their names
/// in `lib::run_form` (`get_`, `measure_between`), which announced
/// `list_meshes` over the view as if it had done something.
fn tool_table() -> &'static [(String, bool)] {
    static TABLE: std::sync::OnceLock<Vec<(String, bool)>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let listed: Value = serde_json::from_str(tools_text()).unwrap_or(Value::Null);
        listed["tools"].as_array().map(|tools| tools.iter().filter_map(|t| Some((t["name"].as_str()?.to_string(), t["annotations"]["readOnlyHint"].as_bool().unwrap_or(false)))).collect()).unwrap_or_default()
    })
}

fn tool_names() -> Vec<String> {
    tool_table().iter().map(|(name, _)| name.clone()).collect()
}

/// Whether the tool `name` only asks about the editor, and changes nothing in it.
pub fn read_only(name: &str) -> bool {
    tool_table().iter().any(|(tool, only)| tool == name && *only)
}

/// One step of the mouse for `pointer`: pressed, moved or let go of, at a
/// pixel of the window from its top left, with the keys held; or a key
/// pressed or let go of, with the mouse at that pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pointing {
    kind: Step,
    at: [f32; 2],
    right: bool,
    ctrl: bool,
    shift: bool,
    alt: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Press,
    Move,
    Release,
    /// a key of [`KEYS`] pressed (`down`) or let go of; `numpad` if it is the number pad's
    Key { key: three_d::Key, down: bool, numpad: bool },
}

/// The keys `pointer` may press, by the names it is given: the rotation
/// keys and their neighbours (see `state::turning`), the top row's 7 and 9
/// to tell from the number pad's. Only these: the tool tests the editor's
/// handling of keys, and is no keyboard.
const KEYS: [(&str, three_d::Key, bool); 9] = [
    ("R", three_d::Key::R, false),
    ("X", three_d::Key::X, false),
    ("Y", three_d::Key::Y, false),
    ("Z", three_d::Key::Z, false),
    ("Escape", three_d::Key::Escape, false),
    ("7", three_d::Key::Num7, false),
    ("9", three_d::Key::Num9, false),
    ("Numpad7", three_d::Key::Num7, true),
    ("Numpad9", three_d::Key::Num9, true),
];

// ---------------------------------------------------------------- the tools

#[cfg(test)]
mod tests;
