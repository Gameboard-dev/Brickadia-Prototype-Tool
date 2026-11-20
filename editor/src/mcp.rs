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

/// What a tool gives back: words, or a picture as the bytes of a PNG file.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Text(String),
    Picture(Vec<u8>),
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
    waiting: Vec<(u32, bool, Sender<Answered>)>,
    /// How many of those have waited a whole frame. A picture is of the
    /// frame after the one it was asked in: the panel of the frame it was
    /// asked in was laid out before the call was read, with whatever notice
    /// the call before it had put up, and the notice of a call is not part
    /// of what the caller asked to see.
    ripe: usize,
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
        Ok((Server { calls, stop, waiting: Vec::new(), ripe: 0, may_quit: false, quitting: None, pointing: Default::default(), pointed: None, pointer_at: [0.0; 2], pointer_held: None, open, heard, began, board }, port))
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
            } else if call.name == "take_screenshot" {
                let width = call.arguments.get("max_width").and_then(Value::as_u64).map_or(USUAL_WIDTH, |w| (w as u32).clamp(64, WIDEST));
                let panel = call.arguments.get("panel").and_then(Value::as_bool).unwrap_or(true);
                self.waiting.push((width, panel, call.answer));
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
    pub fn next_pointer(&mut self, height: u32) -> Option<three_d::Event> {
        let step = self.pointing.pop_front()?;
        let position = three_d::PhysicalPoint { x: step.at[0], y: height as f32 - step.at[1] };
        let modifiers = three_d::Modifiers { alt: step.alt, ctrl: step.ctrl, shift: step.shift, command: false };
        let button = if step.right { three_d::MouseButton::Right } else { three_d::MouseButton::Left };
        let delta = (step.at[0] - self.pointer_at[0], step.at[1] - self.pointer_at[1]);
        self.pointer_at = step.at;
        Some(match step.kind {
            Step::Press => {
                self.pointer_held = Some(button);
                three_d::Event::MousePress { button, position, modifiers, handled: false }
            }
            Step::Move => three_d::Event::MouseMotion { button: self.pointer_held, delta, position, modifiers, handled: false },
            Step::Release => {
                self.pointer_held = None;
                three_d::Event::MouseRelease { button, position, modifiers, handled: false }
            }
        })
    }

    /// Whether anyone is waiting for a picture of the window: with the
    /// panel in it, or of the view before the panel is drawn over it.
    pub fn wants_picture(&self, panel: bool) -> bool {
        self.waiting[..self.ripe].iter().any(|w| w.1 == panel)
    }

    /// Give those waiting for it the picture of the window as it was just
    /// drawn, with the panel or before it, as rows of pixels from the top:
    /// each one no wider than it asked for.
    pub fn give_picture(&mut self, panel: bool, width: u32, height: u32, pixels: &[[u8; 4]]) {
        let mut late = self.waiting.split_off(self.ripe);
        let (ready, mut still): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiting).into_iter().partition(|w| w.1 == panel);
        self.ripe = still.len();
        still.append(&mut late);
        self.waiting = still;
        for (widest, _, answer) in ready {
            let (w, h, smaller) = shrunk(width, height, pixels, widest);
            let _ = answer.send(crate::send::png_of(w, h, &smaller).map(Answer::Picture));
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
        "tools/list" => serde_json::from_str(TOOLS).unwrap_or_else(|_| json!({ "tools": [] })),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else { return failed(id, -32602, "tools/call needs a name".into()) };
            if !tool_names().iter().any(|t| t == name) {
                return failed(id, -32602, format!("Unknown tool: {name}"));
            }
            let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match call(name, &arguments) {
                Ok(Answer::Text(text)) => json!({ "content": [{ "type": "text", "text": text }], "isError": false }),
                Ok(Answer::Picture(png)) => json!({ "content": [{ "type": "image", "data": base64(&png), "mimeType": "image/png" }], "isError": false }),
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
        let listed: Value = serde_json::from_str(TOOLS).unwrap_or(Value::Null);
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
/// pixel of the window from its top left, with the keys held.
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
}

/// The most steps one call to `pointer` may give: a drag across the window
/// in steps of a few pixels.
const MOST_STEPS: usize = 400;

/// The steps a call to `pointer` gives, each checked: a pixel within the
/// largest window there is, and only the keys and buttons named.
fn pointer_steps(arguments: &Value) -> Result<Vec<Pointing>, String> {
    let steps = arguments.get("steps").and_then(Value::as_array).filter(|s| (1..=MOST_STEPS).contains(&s.len())).ok_or(format!("steps is a list of one to {MOST_STEPS} steps"))?;
    steps
        .iter()
        .map(|step| {
            let kind = match step.get("action").and_then(Value::as_str) {
                Some("press") => Step::Press,
                Some("move") => Step::Move,
                Some("release") => Step::Release,
                _ => return Err("each step's action is press, move or release".to_string()),
            };
            let pixel = |name: &str| step.get(name).and_then(Value::as_f64).filter(|v| (0.0..=WIDEST as f64).contains(v)).map(|v| v as f32).ok_or(format!("each step's {name} is a pixel of the window, from 0 to {WIDEST}"));
            let flag = |name: &str| match step.get(name) {
                None | Some(Value::Null) => Ok(false),
                Some(given) => given.as_bool().ok_or(format!("{name} is true or false")),
            };
            let right = match step.get("button").and_then(Value::as_str) {
                None | Some("left") => false,
                Some("right") => true,
                Some(_) => return Err("button is left or right".to_string()),
            };
            Ok(Pointing { kind, at: [pixel("x")?, pixel("y")?], right, ctrl: flag("ctrl")?, shift: flag("shift")?, alt: flag("alt")? })
        })
        .collect()
}

// ---------------------------------------------------------------- the tools

/// A setting's value as the text a saved form has it in: a number or a word
/// as it is, a list of numbers joined with commas, a list of lists (points)
/// with semicolons between them.
fn setting_text(value: &Value) -> Result<String, String> {
    let plain = |v: &Value| match v {
        Value::String(s) if s.len() <= 4096 && !s.contains('\n') && !s.contains('\r') => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(b.to_string()),
        _ => Err("a setting is a number, true or false, a word, or a list of them".to_string()),
    };
    match value {
        Value::Array(items) if items.iter().any(Value::is_array) => {
            let rows: Result<Vec<String>, String> = items.iter().map(|row| Ok(row.as_array().ok_or("a list of points holds only points")?.iter().map(plain).collect::<Result<Vec<_>, _>>()?.join(","))).collect();
            Ok(rows?.join("; "))
        }
        Value::Array(items) => Ok(items.iter().map(plain).collect::<Result<Vec<_>, _>>()?.join(",")),
        other => plain(other),
    }
}

/// A grid's angle from turns about x, then y, then z, in degrees, as the
/// four numbers a form keeps it in (a quaternion: x, y, z, w).
/// https://en.wikipedia.org/wiki/Conversion_between_quaternions_and_Euler_angles
fn grid_from_degrees(degrees: [f64; 3]) -> [f64; 4] {
    let [(sx, cx), (sy, cy), (sz, cz)] = degrees.map(|d| (d.to_radians() / 2.0).sin_cos());
    [sx * cy * cz - cx * sy * sz, cx * sy * cz + sx * cy * sz, cx * cy * sz - sx * sy * cz, cx * cy * cz + sx * sy * sz]
}

/// The reverse, for telling Claude a grid's angle in the terms it sets it in.
fn degrees_from_grid([x, y, z, w]: [f64; 4]) -> [f64; 3] {
    let about_x = (2.0 * (w * x + y * z)).atan2(1.0 - 2.0 * (x * x + y * y));
    let about_y = (2.0 * (w * y - z * x)).clamp(-1.0, 1.0).asin();
    let about_z = (2.0 * (w * z + x * y)).atan2(1.0 - 2.0 * (y * y + z * z));
    [about_x, about_y, about_z].map(|a| (a.to_degrees() * 1000.0).round() / 1000.0)
}

/// A form's settings with `changes` made to them. The changes are written
/// after the form's own settings in the text a saved form is kept in, where
/// a later line wins, and the whole is read by the parser that reads a
/// save: there is one reader of settings, and it has its checks already.
/// A band (a greenhouse, a curved wall) made stained over MCP with its
/// subject left out starts as the panel starts one: Geometric, Striped,
/// Along (the user, 2026-11-19; see `brickloft_core::glass::stained_start`).
/// It was Any, Random, Along, which on a band is built striped along all
/// the same, but read back as random, unlike the panel's (the user,
/// 2026-11-20). Only where the glass was not stained before and the
/// `glass` setting names no subject, its ninth value: a subject or
/// pattern asked for is kept, and so is a stained band's own.
fn stained_start(was: Option<&Spec>, spec: &mut Spec, settings: &Map<String, Value>) {
    let names_subject = settings.get("glass").is_some_and(|value| match value {
        Value::Array(values) => values.len() > 8,
        Value::String(text) => text.split(',').count() > 8,
        _ => false,
    });
    let newly = !was.and_then(|was| was.glass).is_some_and(|g| g.stained());
    if let Some(glass) = spec.glass.filter(|g| g.stained() && newly && !names_subject) {
        spec.glass = Some(brickloft_core::glass::stained_start(spec, glass));
    }
}

/// The River width a landscape's `grass` setting asks for, before it is
/// clamped: its sixteenth number, given as a line or a list.
fn river_asked(changes: &Map<String, Value>) -> Option<i32> {
    let word = match changes.get("grass")? {
        Value::String(line) => line.split(',').nth(15)?.trim().to_string(),
        Value::Array(list) => list.get(15).map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))?,
        _ => return None,
    };
    word.parse::<f64>().ok().map(|v| v.round() as i32)
}

fn changed(spec: &Spec, changes: &Map<String, Value>) -> Result<Spec, String> {
    if changes.len() > 64 {
        return Err("too many settings at once".into());
    }
    let mut text = spec_text(spec);
    for (key, value) in changes {
        if !key.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
            return Err(format!("`{key}` is not a setting"));
        }
        let value = match key.as_str() {
            "grid_degrees" => {
                let turns: Vec<f64> = value.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
                let turns = <[f64; 3]>::try_from(turns).map_err(|_| "grid_degrees is three numbers: the turn about x, y and z")?;
                text += &format!("grid = {}\n", grid_from_degrees(turns).map(|v| v.to_string()).join(","));
                continue;
            }
            _ => setting_text(value).map_err(|e| format!("{key}: {e}"))?,
        };
        // A kind taken out is refused here, with what to send instead. A
        // save that names one opens as the nearest kept kind (see
        // `brickloft_core::tree::RETIRED`), but a client asking for one now
        // means a plant it would not get.
        // (how fungi stood was taken out on 2026-11-19: every fungus is a troop, of as many as its count)
        if key == "fungus" {
            return Err("fungus: how fungi stand was taken out on 2026-11-19. A fungus is one alone when its count is 1 and otherwise a troop, spread to fit: send the count in `tree` instead, as `\"tree\": \"porcini,1,50,8\"` for eight".into());
        }
        if key == "tree" {
            let first = value.split(',').next().unwrap_or("").trim();
            if let Some((kind, _)) = brickloft_core::tree::RETIRED.iter().find(|r| r.1 == first) {
                // (with the kinds kept beside it, so a client can choose another of them)
                let kept: Vec<&str> = kind.plant().category.kinds().map(|k| k.plant().word).collect();
                return Err(format!("tree: `{first}` was taken out on 2026-11-19; send `{}` instead (the {} kept are {})", kind.plant().word, kind.plant().category.title().to_lowercase(), kept.join(", ")));
            }
        }
        text += &format!("{key} = {value}\n");
    }
    // A form of a mesh says which mesh by its name in the imports folder, and nothing reaches here that is not a name
    // of that folder's own shape: the parser refuses the rest (`brickloft_core::mesh::Import::named`). The mesh is found
    // by that name. A name with no file behind it leaves the form without a mesh, and it is then refused where every
    // change is refused that cannot be built.
    crate::store::read_form(&text)
}

/// A colour as MCP writes it: `#rrggbb` when it is opaque, as before
/// colours had an alpha, and `#rrggbbaa` when it is not, the alpha last
/// as CSS writes it (https://www.w3.org/TR/css-color-4/#hex-notation).
fn hex_of(c: &crate::paint::Rgba) -> String {
    if c[3] < crate::paint::OPAQUE { format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]) } else { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
}

/// The reverse of [`hex_of`]: `#rrggbb`, opaque, or `#rrggbbaa`.
fn colour_of_hex(text: &str) -> Option<crate::paint::Rgba> {
    let hex = text.strip_prefix('#').filter(|s| matches!(s.len(), 6 | 8) && s.is_ascii())?;
    let parts: Vec<u8> = (0..hex.len()).step_by(2).map(|at| u8::from_str_radix(&hex[at..at + 2], 16).ok()).collect::<Option<_>>()?;
    Some([parts[0], parts[1], parts[2], parts.get(3).copied().unwrap_or(crate::paint::OPAQUE)])
}

/// A form's colouring with `changes` made to it.
fn recoloured(paint: &Paint, changes: &Value) -> Result<Paint, String> {
    let mut paint = paint.clone();
    let changes = changes.as_object().ok_or("colour is an object")?;
    for (key, value) in changes {
        match key.as_str() {
            "mode" => paint.mode = Mode::ALL.into_iter().find(|m| Some(m.word()) == value.as_str()).ok_or("mode is one, blend, stripes or pattern")?,
            "colours" => {
                let colours = value.as_array().filter(|c| (1..=crate::paint::MOST_COLOURS).contains(&c.len())).ok_or("colours is a list of one to 32 colours")?;
                paint.colours = colours.iter().map(|c| c.as_str().and_then(colour_of_hex).ok_or("a colour is written #rrggbb, or #rrggbbaa with its alpha")).collect::<Result<_, _>>()?;
            }
            "runs_along" => paint.axis = ["x", "y", "z"].iter().position(|a| Some(*a) == value.as_str()).ok_or("runs_along is x, y or z")?,
            "stripe_width" => paint.width = value.as_i64().filter(|w| (1..=1000).contains(w)).ok_or("stripe_width is a whole number from 1 to 1000")? as i32,
            other => return Err(format!("`{other}` is not part of a colour")),
        }
    }
    Ok(paint)
}

/// Where a form stands, from microbricks (which may end in a half) to the
/// game's units, of which there are two to a microbrick.
fn placed(value: &Value) -> Result<[i32; 3], String> {
    let at: Vec<f64> = value.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let at = <[f64; 3]>::try_from(at).map_err(|_| "place is three numbers: x, y and z in microbricks")?;
    if at.iter().any(|v| !v.is_finite() || v.abs() > brickloft_core::spec::MAX_SPAN) {
        return Err(format!("place is within {} microbricks of the middle", brickloft_core::spec::MAX_SPAN));
    }
    Ok(at.map(|v| (v * 2.0).round() as i32))
}

/// The most legs one flight of the camera may have, the longest one leg
/// may take in seconds, and the furthest from the middle of the world the
/// camera may be sent, in microbricks.
const MAX_LEGS: usize = 32;
const MAX_SECONDS: f64 = 30.0;
const FURTHEST: f64 = 5000.0;

/// Numbers to three places, as Claude is told them.
fn rounded(p: DVec3) -> [f64; 3] {
    p.to_array().map(|v| (v * 1000.0).round() / 1000.0)
}

/// Refuses added points on any form but a lawn, where they are the touches
/// of its brush. They were removed from every other form, which they pulled
/// out of shape, because they gave bad results there (and a save of another
/// form with any is refused: see `ReadError::PullsOffGrass`).
fn lawn_only(spec: &Spec) -> Result<(), String> {
    if spec.is_grass() {
        Ok(())
    } else {
        Err("only a lawn (form landscape) takes added points, as the touches of its brush on the ground; no other form has them".into())
    }
}

/// Three numbers out of a tool's arguments, each within `limit` of zero.
fn three(value: Option<&Value>, name: &str, limit: f64) -> Result<[f64; 3], String> {
    let given: Vec<f64> = value.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let given = <[f64; 3]>::try_from(given).map_err(|_| format!("{name} is three numbers: x, y and z in microbricks"))?;
    if given.iter().any(|v| !v.is_finite() || v.abs() > limit) {
        return Err(format!("{name} is within {limit} microbricks of the middle of the world"));
    }
    Ok(given)
}

/// The box a form's bricks fill: its low and high corners within its grid,
/// in microbricks, and its eight corners' extent in the world, which for a
/// grid at an angle is not the same box.
struct Extent {
    low: DVec3,
    high: DVec3,
    world_low: DVec3,
    world_high: DVec3,
}

impl Extent {
    fn centre_in_world(&self, spec: &Spec) -> DVec3 {
        out_of_grid(spec, (self.low + self.high) / 2.0)
    }
}

/// Each form's extent, the one being edited first; `None` for one with no bricks.
fn extents(state: &State) -> Vec<Option<Extent>> {
    let forms = state.forms();
    let bounds = std::iter::once(state.bounds).chain(state.others.iter().map(|o| o.bounds));
    forms
        .iter()
        .zip(bounds)
        .map(|((spec, _, place), bounds)| {
            let (lo, hi) = bounds?;
            // where it stands is in units, of which there are two to a microbrick
            let stands = DVec3::from_array(place.map(|u| u as f64 / 2.0));
            let (low, high) = (DVec3::from_array(lo.map(|v| v as f64)) + stands, DVec3::from_array(hi.map(|v| v as f64)) + stands);
            let corners = (0..8).map(|c| out_of_grid(spec, DVec3::new(if c & 1 == 0 { low.x } else { high.x }, if c & 2 == 0 { low.y } else { high.y }, if c & 4 == 0 { low.z } else { high.z })));
            let (world_low, world_high) = corners.fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
            Some(Extent { low, high, world_low, world_high })
        })
        .collect()
}

/// The workspace as Claude is told it: every form, the one being edited first.
fn workspace(state: &State) -> Value {
    let forms = state.forms();
    let built = std::iter::once(&state.built).chain(state.others.iter().map(|o| &o.built));
    let extents = extents(state);
    let listed: Vec<Value> = forms
        .iter()
        .zip(built)
        .enumerate()
        .map(|(index, ((spec, paint, place), built))| {
            let settings: Map<String, Value> = spec_text(spec).lines().filter_map(|line| line.split_once(" = ").or_else(|| line.split_once(" ="))).map(|(k, v)| (k.to_string(), Value::String(v.trim().to_string()))).collect();
            let problem = if index == 0 {
                state.problem.clone()
            } else if built.bricks.is_empty() {
                crate::import::built(&crate::state::fitted(state.most_cells, spec)).err()
            } else {
                None
            };
            json!({
                "index": index,
                "being_edited": index == 0,
                "settings": settings,
                "grid_degrees": degrees_from_grid(spec.grid),
                "colour": {
                    "mode": paint.mode.word(),
                    "colours": paint.colours.iter().map(hex_of).collect::<Vec<_>>(),
                    "runs_along": (["x", "y", "z"][paint.axis.min(2)]),
                    "stripe_width": paint.width,
                },
                "place": place.map(|u| u as f64 / 2.0),
                "points": spec.points.iter().map(|p| rounded(*p)).collect::<Vec<_>>(),
                "added_points": spec.pulls.iter().map(|(at, by)| json!({ "at": rounded(*at), "pulled_by": rounded(*by) })).collect::<Vec<_>>(),
                "box_in_grid": extents[index].as_ref().map(|e| json!({ "low": rounded(e.low), "high": rounded(e.high), "size": rounded(e.high - e.low) })),
                "box_in_world": extents[index].as_ref().map(|e| json!({ "low": rounded(e.world_low), "high": rounded(e.world_high), "centre": rounded(e.centre_in_world(spec)) })),
                // (a glazed dome's windows may have fewer corners than its glass asks for, at its size)
                "glass_corners_used": brickloft_core::glass::corners_used(spec),
                // (what a stained form is drawn in: the picture the seed chose for Any, or coloured pieces where it has no face for one)
                "glass_subject_used": brickloft_core::glass::subject_used(spec).and_then(|used| brickloft_core::glass::SUBJECTS.iter().find(|s| s.0 == used)).map(|s| s.1),
                // (and how its coloured pieces are laid out, random or striped: a band's own stripes where Any is asked)
                "glass_pattern_used": (brickloft_core::glass::subject_used(spec) == Some(brickloft_core::glass::Subject::Geometric)).then(|| brickloft_core::glass::pattern_used(spec)).and_then(|used| brickloft_core::glass::PATTERNS.iter().find(|p| p.0 == used)).map(|p| p.1),
                "bricks": built.bricks.len(),
                // (of them, the game's poles, round and octagonal bricks and rounded microbricks: furniture lays them where a part is round)
                "round_bricks": built.bricks.iter().filter(|b| b.is_special()).count(),
                "discrepancy_percent": if built.solid > 0.0 { Value::from((10000.0 * built.error / built.solid).round() / 100.0) } else { Value::Null },
                "not_built_because": problem,
                // (the order chosen made the one it is built as, where the form was too thin for it, and why: see `State::settle_orders`)
                "order_set_because": if index == 0 { state.fallback_note() } else { None },
                // (the glass set to what is built, where it could not be built as chosen, and why: a picture where none can be drawn, a spline that cannot be glazed; see `brickloft_core::glass::settle`)
                "glass_set_because": if index == 0 { state.glass_note() } else { None },
                // (a landscape's edge: how far lowering its ground grew it past its points, and where its dots are, on that edge; and why its ground is not as deep as the brush dug it, see `State::depth_note`)
                "landscape_edge": if index == 0 { state.landscape_edge().map(|(grown, dots)| json!({ "grown_past_points": (grown * 100.0).round() / 100.0, "dots": dots.iter().map(|d| rounded(*d)).collect::<Vec<_>>() })) } else { None },
                "depth_held_because": if index == 0 { state.depth_note() } else { None },
                // (a plated landscape's River width raised to the narrowest it builds, and why: see `state::plates_river`)
                "river_set_because": if index == 0 { state.river_note() } else { None },
            })
        })
        .collect();
    // (a setting of this computer and not of any form: see `State::most_cells`)
    json!({ "forms": listed, "most_cells_in_one_form": state.most_cells })
}

/// A brick's colour from `#rrggbb` or `#rrggbbaa` (an alpha under ff is the game's glass).
fn brick_colour(text: &str) -> Result<[u8; 4], String> {
    let hex = text.trim_start_matches('#');
    let byte = |k: usize| hex.get(2 * k..2 * k + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
    match hex.len() {
        6 => Some([byte(0), byte(1), byte(2), Some(255)]),
        8 => Some([byte(0), byte(1), byte(2), byte(3)]),
        _ => None,
    }
    .and_then(|c| Some([c[0]?, c[1]?, c[2]?, c[3]?]))
    .ok_or(format!("colour is #rrggbb or #rrggbbaa, not {text}"))
}

/// Carry out one tool call on the workspace. `Ok` is what to tell Claude,
/// `Err` why it was not done; nothing is changed by a call that fails.
pub fn apply(state: &mut State, name: &str, arguments: &Value, now_ms: impl Fn() -> f64 + Copy) -> Result<String, String> {
    // Whether a change is built before the answer is given, as every change
    // is unless `update_form` is told `wait: false`. The form is then built
    // behind the window, as a change the player makes in the panel is,
    // with its progress bar; `get_jobs` tells how far it has got and
    // `cancel_job` stops it. A tree some times its usual size takes
    // seconds to build, all of them with the editor held and the window
    // not drawn while a call waits for it.
    let waited = name != "update_form" || arguments.get("wait").and_then(Value::as_bool).unwrap_or(true);
    // (each change is built here as the editor builds it, held to this computer's "Most cells in one form": see `state::fitted`)
    let most = state.most_cells;
    let index = |forms: &[Placed]| -> Result<usize, String> {
        let index = arguments.get("index").and_then(Value::as_u64).ok_or("index is the form's place in the list get_workspace gives")? as usize;
        if index < forms.len() { Ok(index) } else { Err(format!("there is no form {index}: the workspace has {}", forms.len())) }
    };
    let no_settings = Map::new();
    let settings = match arguments.get("settings") {
        None | Some(Value::Null) => &no_settings,
        Some(given) => given.as_object().ok_or("settings is an object of names and values")?,
    };
    let mut forms = state.forms();
    // what asks about the workspace or moves the camera, and changes no form
    match name {
        // a recording of the window (see `gif`): into the pictures folder and nowhere else, whatever is asked
        "start_gif" => {
            let chosen = |named: &str, among: &[&str]| match arguments.get(named) {
                None | Some(Value::Null) => Ok(None),
                Some(given) => among.iter().position(|one| given.as_str() == Some(one) || given.as_u64().is_some_and(|n| n.to_string() == *one)).map(Some).ok_or(format!("{named} is one of {}", among.join(", "))),
            };
            let (size, rate) = (chosen("size", &["full", "half", "third"])?, chosen("rate", &["10", "20", "25"])?);
            (state.gif.size, state.gif.rate) = (size.unwrap_or(state.gif.size), rate.unwrap_or(state.gif.rate));
            let panel = arguments.get("panel").and_then(Value::as_bool).unwrap_or(true);
            return state.gif.start(panel, now_ms()).map(|said| format!("{said}. It records until stop_gif, or stops by itself at {:.0} seconds or {} MB.", crate::gif::LONGEST_MS / 1000.0, crate::gif::LARGEST >> 20));
        }
        "stop_gif" => {
            if !state.gif.recording() {
                return Err("Nothing is being recorded".into());
            }
            return match state.gif.wait(now_ms()) {
                Some(crate::gif::Said::Done(said)) => {
                    state.toast = Some((said.clone(), None));
                    Ok(format!("{said}. {}", state.gif.cost))
                }
                Some(crate::gif::Said::Failed(why)) => Err(why),
                None => Err("Nothing is being recorded".into()),
            };
        }
        "get_camera" => {
            let (at, looking) = state.camera_at;
            let looking = DVec3::from_array(looking);
            return Ok(json!({
                "position": rounded(DVec3::from_array(at)),
                "looking_along": rounded(looking),
                "heading_degrees": (looking.y.atan2(looking.x).to_degrees() * 10.0).round() / 10.0,
                "tilt_degrees": (looking.z.clamp(-1.0, 1.0).asin().to_degrees() * 10.0).round() / 10.0,
                "legs_still_to_fly": state.flight.len(),
            })
            .to_string());
        }
        "move_camera" => {
            let path = arguments.get("path").and_then(Value::as_array).filter(|p| (1..=MAX_LEGS).contains(&p.len())).ok_or(format!("path is a list of one to {MAX_LEGS} places"))?;
            let mut legs = Vec::new();
            for leg in path {
                let to = three(leg.get("position"), "position", FURTHEST)?;
                let look_at = three(leg.get("look_at"), "look_at", FURTHEST)?;
                let seconds = match leg.get("seconds") {
                    None | Some(Value::Null) => 0.0,
                    Some(given) => given.as_f64().filter(|s| (0.0..=MAX_SECONDS).contains(s)).ok_or(format!("seconds is from 0 to {MAX_SECONDS}"))?,
                };
                legs.push(Leg { to, look_at, seconds });
            }
            // a new flight takes the place of one still being flown
            state.flight = legs.into();
            let whole: f64 = state.flight.iter().map(|l| l.seconds).sum();
            return Ok(format!("The camera is on its way: {} leg{}, {whole} seconds in all. A screenshot asked for now is taken once it has arrived.", state.flight.len(), if state.flight.len() == 1 { "" } else { "s" }));
        }
        "set_view" => {
            let flag = |name: &str| -> Result<Option<bool>, String> {
                match arguments.get(name) {
                    None | Some(Value::Null) => Ok(None),
                    Some(given) => given.as_bool().map(Some).ok_or(format!("{name} is true or false")),
                }
            };
            let number = |name: &str, low: f64, high: f64| -> Result<Option<f64>, String> {
                match arguments.get(name) {
                    None | Some(Value::Null) => Ok(None),
                    Some(given) => given.as_f64().filter(|v| (low..=high).contains(v)).map(Some).ok_or(format!("{name} is a number from {low} to {high}")),
                }
            };
            // all read before any is set, so that a request with a mistake in it changes nothing
            let (rulers, rings, arrows, dots) = (flag("rulers")?, flag("rings")?, flag("arrows")?, flag("dots")?);
            let floor = number("floor_below", 0.0, 40.0)?;
            // (what the brick bar's search box holds: the bar shows only the bricks it matches, as when the player types it)
            let search = match arguments.get("brick_search") {
                None | Some(Value::Null) => None,
                Some(given) => Some(given.as_str().filter(|s| s.chars().count() <= 100).ok_or("brick_search is text of 100 characters at most")?.to_string()),
            };
            if let Some(search) = search {
                state.brick_search = search;
            }
            state.show_ruler = rulers.unwrap_or(state.show_ruler);
            state.show_rings = rings.unwrap_or(state.show_rings);
            state.show_arrows = arrows.unwrap_or(state.show_arrows);
            state.show_dots = dots.unwrap_or(state.show_dots);
            state.floor_gap = floor.unwrap_or(state.floor_gap);
            state.scene += 1;
            return Ok(json!({ "rulers": state.show_ruler, "rings": state.show_rings, "arrows": state.show_arrows, "dots": state.show_dots, "floor_below": state.floor_gap, "brick_search": state.brick_search }).to_string());
        }
        // (answered by the connection's thread when called over the socket: see `Board`)
        "get_jobs" => return Ok(jobs_told(&state.jobs(), crate::now_ms())),
        "list_meshes" => {
            let meshes: Vec<Value> = crate::import::listed().into_iter().map(|(name, bytes)| json!({ "name": name, "bytes": bytes })).collect();
            return Ok(json!({ "meshes": meshes }).to_string());
        }
        "measure_between" => {
            let which = |name: &str| -> Result<usize, String> {
                let index = arguments.get(name).and_then(Value::as_u64).ok_or(format!("{name} is a form's place in the list get_workspace gives"))? as usize;
                if index < forms.len() { Ok(index) } else { Err(format!("there is no form {index}: the workspace has {}", forms.len())) }
            };
            let (from, to) = (which("from")?, which("to")?);
            let extents = extents(state);
            let (Some(a), Some(b)) = (&extents[from], &extents[to]) else { return Err("one of the two has no bricks to measure".into()) };
            let (ca, cb) = (a.centre_in_world(&forms[from].0), b.centre_in_world(&forms[to].0));
            // how far apart the two boxes are along each axis: less than nothing where they overlap
            let gap = |lo_a: DVec3, hi_a: DVec3, lo_b: DVec3, hi_b: DVec3| rounded((lo_b - hi_a).max(lo_a - hi_b));
            let same_grid = forms[from].0.on_grid == forms[to].0.on_grid;
            return Ok(json!({
                "centre_to_centre_in_world": rounded(cb - ca),
                "distance_between_centres": ((cb - ca).length() * 1000.0).round() / 1000.0,
                "gap_between_boxes_in_world": gap(a.world_low, a.world_high, b.world_low, b.world_high),
                "on_the_same_grid": same_grid,
                "gap_between_boxes_in_their_grid": if same_grid { Value::from(gap(a.low, a.high, b.low, b.high).to_vec()) } else { Value::Null },
            })
            .to_string());
        }
        _ => {}
    }
    match name {
        // (only asks: told as the rest are, once the workspace is current, but with nothing counted as changed)
        "get_workspace" => {
            state.refresh(now_ms);
            state.build_owed_now();
            return Ok(workspace(state).to_string());
        }
        "add_form" => {
            if forms.len() >= MAX_FORMS {
                return Err(format!("the workspace is full at {MAX_FORMS} forms"));
            }
            if !settings.contains_key("form") {
                return Err("settings needs at least `form`: the kind of form to add".into());
            }
            let mut spec = changed(&Spec::default(), settings)?;
            let form = crate::state::Menu::of(spec.form);
            // (a form given no size is the size the editor starts one at: see `state::usual_sizes`)
            crate::state::usual_sizes(form, &mut spec, |key| settings.contains_key(key));
            // (and a hedge, reeds or a lawn given no line and no length lies three times as long as it reaches to a side, as `State::lay_tree` lays it)
            let along = match form {
                crate::state::Menu::Plant => brickloft_core::tree::Tree::lies_along(spec.tree.kind),
                crate::state::Menu::Landscape => true,
                _ => false,
            };
            if along && !settings.contains_key("stretch") && spec.points.len() < 2 {
                spec.stretch.x = brickloft_core::tree::HEDGE_LENGTH;
            }
            if form == crate::state::Menu::Imported && spec.import.name.is_empty() {
                return Err("an imported form needs `import`: the name of a mesh in the imports folder, as list_meshes gives it".into());
            }
            if spec.points.is_empty() {
                // set down where the editor would set one down
                let (points, weights) = crate::state::usual_points(form, crate::state::half_height(form, &spec));
                spec.points = points;
                if spec.weights.is_empty() {
                    spec.weights = weights;
                }
            }
            // (a landscape is the area inside its dots: four round one point, or the area a strip or a reach given describes, see `state::lay_lawn`)
            if form == crate::state::Menu::Landscape {
                crate::state::lay_lawn(&mut spec);
            }
            stained_start(None, &mut spec, settings);
            // (a Winter landscape's pond frozen, as choosing Winter freezes it in the panel)
            if form == crate::state::Menu::Landscape && spec.grass.climate == brickloft_core::grass::land::Climate::Winter {
                spec.grass.frozen = true;
            }
            // (a plated landscape's rivers a stud wide at the least, as the panel sets them, and why said back: see `state::plates_river`)
            let river = (spec.form == brickloft_core::spec::Form::Landscape).then(|| crate::state::river_asked(river_asked(settings).unwrap_or(spec.grass.river), &spec.grass)).flatten().map(|note| (spec.grass.river, note));
            crate::import::built(&crate::state::fitted(most, &spec))?;
            let paint = arguments.get("colour").map(|c| recoloured(&Paint::default(), c)).transpose()?;
            let place = arguments.get("place").map(placed).transpose()?;
            state.record();
            // set down where asked, or else beside what is there, and edited
            // (a form with colours of its own given none comes in them, as it does from the panel: see `state::own_paint`)
            let own = crate::state::own_paint(None, &spec, &Paint::default());
            // (set down where it is asked to be, so that it is joined to what it is set in as it is built: see `State::add_form_at`)
            state.add_form_at(spec, place);
            // (a landscape of studded plates on the world's stud grid, as the panel puts it: see `state::on_studs`)
            state.place = state.on_studs(state.place);
            state.river_note = river;
            if let Some(paint) = paint.or(own) {
                state.paint = paint;
            }
        }
        "update_form" => {
            let at = index(&forms)?;
            let (spec, paint, place) = &mut forms[at];
            let was = spec.clone();
            *spec = changed(spec, settings)?;
            stained_start(Some(&was), spec, settings);
            let river = (spec.form == brickloft_core::spec::Form::Landscape).then(|| crate::state::river_asked(river_asked(settings).unwrap_or(was.grass.river), &spec.grass)).flatten().map(|note| (spec.grass.river, note));
            // (built here, to refuse what cannot be built, unless it is to be built behind the window: see below)
            if waited {
                crate::import::built(&crate::state::fitted(most, spec))?;
            }
            if let Some(colour) = arguments.get("colour") {
                *paint = recoloured(paint, colour)?;
            } else if let Some((ground, _)) = (spec.form == brickloft_core::spec::Form::Landscape).then(|| crate::paint::climate_colours(paint, was.grass.climate, spec.grass.climate)).flatten() {
                // (a landscape's ground in its new climate's colours, and its pond frozen in Winter and thawed out of it, as the panel does it)
                *paint = ground;
                spec.grass.frozen = spec.grass.climate == brickloft_core::grass::land::Climate::Winter;
            } else if let Some(own) = crate::state::own_paint(Some(&was), spec, paint) {
                // (the colours a form takes on becoming what it now is, in one order with `add_form` and the panel)
                *paint = own;
            }
            if let Some(to) = arguments.get("place") {
                *place = placed(to)?;
            }
            // (and a landscape of studded plates onto the world's studs: see `state::on_studs`)
            *place = crate::state::on_studs(spec, *place);
            // (a landscape's plants follow its Leaves tick, as they do in the panel: see `State::soften_plants`)
            let (lawn, soft) = (*place, spec.grass.soft);
            if spec.form == brickloft_core::spec::Form::Landscape && was.grass.soft != soft {
                crate::state::State::soften(&mut forms, lawn, soft);
            }
            state.open(forms);
            if river.is_some() && at == 0 {
                state.river_note = river;
            }
        }
        // One dot of a form, as the mouse moves one: a point the form is
        // drawn through, or a touch of a lawn's brush. The
        // whole list could be sent through `update_form` instead, which
        // means reading it, changing one entry and writing every entry
        // back in the text a save keeps them in: arithmetic and copying
        // that a caller gets wrong, for what is one drag in the editor.
        "move_point" => {
            let at = index(&forms)?;
            let which = arguments.get("point").and_then(Value::as_u64).ok_or("point is the number of one of the form's points, counted from 0")? as usize;
            let to = three(arguments.get("to"), "to", brickloft_core::spec::MAX_SPAN)?;
            let spec = &mut forms[at].0;
            let count = spec.points.len();
            *spec.points.get_mut(which).ok_or(format!("the form has {count} points, numbered from 0"))? = DVec3::from_array(to);
            crate::import::built(&crate::state::fitted(most, spec))?;
            state.open(forms);
        }
        "add_pull_point" => {
            let at = index(&forms)?;
            let hold = three(arguments.get("at"), "at", brickloft_core::spec::MAX_SPAN)?;
            let by = three(arguments.get("pulled_by"), "pulled_by", brickloft_core::spec::MAX_SPAN)?;
            let spec = &mut forms[at].0;
            lawn_only(spec)?;
            if spec.pulls.len() >= brickloft_core::spec::MOST_TOUCHES {
                return Err(format!("a lawn takes at most {} touches", brickloft_core::spec::MOST_TOUCHES));
            }
            spec.pulls.push((DVec3::from_array(hold), DVec3::from_array(by)));
            if let Some(reach) = arguments.get("reach").filter(|r| !r.is_null()) {
                spec.pull_reach = reach.as_f64().filter(|r| (1.0..=brickloft_core::spec::MAX_SPAN).contains(r)).ok_or("reach is a number of microbricks, 1 or more")?;
            }
            brickloft_core::spec::build(&crate::state::fitted(most, spec))?;
            state.open(forms);
        }
        "move_pull_point" | "remove_pull_point" => {
            let at = index(&forms)?;
            let which = arguments.get("added_point").and_then(Value::as_u64).ok_or("added_point is the number of one of the form's added points, counted from 0")? as usize;
            let spec = &mut forms[at].0;
            lawn_only(spec)?;
            let count = spec.pulls.len();
            if which >= count {
                return Err(format!("the form has {count} added points, numbered from 0"));
            }
            if name == "remove_pull_point" {
                spec.pulls.remove(which);
            } else {
                spec.pulls[which].1 = DVec3::from_array(three(arguments.get("pulled_by"), "pulled_by", brickloft_core::spec::MAX_SPAN)?);
            }
            brickloft_core::spec::build(&crate::state::fitted(most, spec))?;
            state.open(forms);
        }
        "line_up_arch" => {
            let at = index(&forms)?;
            if at > 0 {
                state.activate(at - 1);
            }
            if !state.askew() {
                return Err("that form is not an arch at an angle to its grid: its two feet must differ along both x and y".into());
            }
            state.record();
            if !state.line_up() {
                return Err("an arch that has been given quarter turns cannot be lined up; set `turned` back to 16 first".into());
            }
        }
        "remove_form" => {
            let at = index(&forms)?;
            if forms.len() == 1 {
                return Err("the last form stays: a workspace is never empty. Change it instead.".into());
            }
            forms.remove(at);
            state.open(forms);
        }
        "select_form" => {
            let at = index(&forms)?;
            if at > 0 {
                state.activate(at - 1);
            }
        }
        "cancel_job" => {
            let word = arguments.get("job").and_then(Value::as_str).unwrap_or("");
            let what = crate::jobs::Cancel::of_word(word).ok_or("job is the `cancel` word get_jobs gives a job that can be stopped: build, plants, search, mesh, report or copy")?;
            let said = state.cancel(what)?;
            return Ok(format!("{said}. {}", workspace(state)));
        }
        "randomize_lawn" => {
            let at = index(&forms)?;
            let lawn = &forms[at].0;
            if lawn.form != brickloft_core::spec::Form::Landscape {
                return Err("that form is not a landscape: Randomize makes a landscape of a lawn (form `landscape`)".into());
            }
            // (each from the lawn's own settings, where the last press left them, if not given)
            let seed = match arguments.get("seed") {
                None | Some(Value::Null) => lawn.grass.landscape + 1,
                Some(given) => given.as_u64().ok_or("seed is a whole number, not negative")?,
            };
            // (one density given is every group's, as a lawn saved with one has it: see `land::Density`)
            let given = match arguments.get("foliage") {
                None | Some(Value::Null) => None,
                Some(given) => Some(given.as_i64().filter(|d| (0..=100).contains(d)).ok_or("foliage is a whole number from 0, for no plants, to 100")?),
            };
            let density = given.unwrap_or(lawn.grass.foliage as i64);
            let facing = match arguments.get("facing") {
                None | Some(Value::Null) => None,
                Some(given) => Some(given.as_i64().filter(|d| (0..360).contains(d)).ok_or("facing is a whole number of degrees from 0 to 359")? as i32),
            };
            if at > 0 {
                state.activate(at - 1);
            }
            if let Some(facing) = facing {
                state.spec.grass.facing = facing;
            }
            if let Some(all) = given {
                let g = &mut state.spec.grass;
                (g.bushes, g.flowers, g.fungi) = (all as i32, all as i32, all as i32);
            }
            let made = state.randomize_lawn(seed, density as i32)?;
            // (every plant is built before the workspace is told: Claude is given brick counts and boxes, which a plant still waiting has none of)
            state.build_owed_now();
            state.scene += 1;
            state.refresh(now_ms);
            let names = brickloft_core::tree::KINDS;
            let plants: Vec<Value> = made.plants.iter().map(|(kind, place, height, spread)| json!({ "kind": names[*kind as usize].1, "place": place.map(|u| u as f64 / 2.0), "height": height, "spread": spread })).collect();
            let mut told = workspace(state);
            told["landscape"] = json!({ "seed": made.seed, "touches": made.touches, "ponds": made.ponds, "waterfall_height": made.fall, "facing": state.spec.grass.facing, "tries": made.tries, "plants": plants, "plants_replaced": made.replaced });
            return Ok(told.to_string());
        }
        // The Bricks form, brick by brick (see `state::bricks`). Each change
        // is refused whole, with why, if it would overlap a brick on the
        // form's grid or make a size the game has not got of an asset.
        "list_brick_assets" => {
            let assets: Vec<Value> = brickloft_core::bricks::CATALOGUE.iter().map(|a| {
                let sizes = match a.sizes {
                    brickloft_core::bricks::Sizes::Fixed(size) => json!({ "fixed": size }),
                    brickloft_core::bricks::Sizes::Free { least, step } => json!({ "least": least, "step": step, "most": brickloft_core::bricks::MOST }),
                };
                json!({ "asset": a.name, "label": a.label, "sizes": sizes, "usual": a.usual })
            }).collect();
            return Ok(json!({ "assets": assets, "note": "sizes are in microbricks along the brick's own x, y and z; a step of 0 is an axis it is not resized along" }).to_string());
        }
        "list_bricks" | "place_brick" | "move_bricks" | "resize_brick" | "turn_bricks" | "delete_bricks" => {
            let at = index(&forms)?;
            if forms[at].0.form != brickloft_core::spec::Form::Bricks {
                return Err(format!("form {at} is not a Bricks form: add one with add_form and `form = bricks`"));
            }
            if at > 0 {
                state.activate(at - 1);
            }
            let numbers = |key: &str| -> Result<Vec<usize>, String> { arguments.get(key).and_then(Value::as_array).ok_or(format!("{key} is a list of brick numbers from list_bricks"))?.iter().map(|n| n.as_u64().map(|n| n as usize).ok_or(format!("{key} is a list of whole numbers"))).collect() };
            let whole3 = |key: &str| -> Result<[i32; 3], String> { let v: Vec<i32> = arguments.get(key).and_then(Value::as_array).ok_or(format!("{key} is three whole numbers"))?.iter().filter_map(|n| n.as_i64()).filter(|n| n.abs() <= 1_000_000).map(|n| n as i32).collect(); <[i32; 3]>::try_from(v).map_err(|_| format!("{key} is three whole numbers")) };
            // A place or a move of a placed brick, in microbricks that may end
            // in a half, as every length MCP is given; in units, two to a
            // microbrick, as the bricks stand (`brickloft_core::bricks::Brick::low`).
            let halves3 = |key: &str| -> Result<[i32; 3], String> {
                let wrong = || format!("{key} is three numbers of microbricks, each whole or ending in a half (2.5)");
                let v: Vec<i32> = arguments.get(key).and_then(Value::as_array).ok_or_else(wrong)?.iter().map(|n| n.as_f64().map(|n| n * 2.0).filter(|u| u.fract() == 0.0 && u.abs() <= 2_000_000.0).map(|u| u as i32).ok_or_else(wrong)).collect::<Result<_, _>>()?;
                <[i32; 3]>::try_from(v).map_err(|_| wrong())
            };
            match name {
                "list_bricks" => {
                    let listed: Vec<Value> = state.spec.bricks.iter().enumerate().map(|(n, b)| json!({ "brick": n, "asset": b.asset().name, "orientation": b.orientation, "low": b.low.map(|u| u as f64 / 2.0), "size": b.size, "extent": b.ext(), "colour": format!("#{:02x}{:02x}{:02x}{:02x}", b.colour[0], b.colour[1], b.colour[2], b.colour[3]), "material": brickloft_core::bricks::MATERIALS.iter().find(|m| m.0 == b.material).map_or("plastic", |m| m.2) })).collect();
                    return Ok(json!({ "form": at, "bricks": listed, "note": "low is the low corner of a brick's box in microbricks of the form, whole or ending in a half; size is along its own axes and extent along the world's, in whole microbricks" }).to_string());
                }
                "place_brick" => {
                    let name = arguments.get("asset").and_then(Value::as_str).ok_or("asset is a brick's name from list_brick_assets")?;
                    let asset = brickloft_core::bricks::find(name).ok_or(format!("{name} is not a brick the editor can draw: list_brick_assets lists them"))?;
                    let mut brick = brickloft_core::bricks::Brick::new(asset, halves3("at")?, state.brick_colour);
                    if arguments.get("size").is_some_and(|s| !s.is_null()) {
                        brick.size = whole3("size")?;
                    }
                    if let Some(o) = arguments.get("orientation").filter(|o| !o.is_null()) {
                        brick.orientation = o.as_u64().filter(|o| *o < 24).ok_or("orientation is one of the game's 24, 0 to 23; 16 is upright")? as u8;
                    }
                    if let Some(colour) = arguments.get("colour").and_then(Value::as_str) {
                        brick.colour = brick_colour(colour)?;
                    }
                    state.record();
                    state.place_exactly(brick)?;
                }
                "move_bricks" => {
                    let (which, by) = (numbers("bricks")?, halves3("by")?);
                    state.record();
                    state.move_exactly(&which, by)?;
                }
                "resize_brick" => {
                    let which = arguments.get("brick").and_then(Value::as_u64).ok_or("brick is a brick's number from list_bricks")? as usize;
                    let size = whole3("size")?;
                    state.record();
                    state.resize_exactly(which, size)?;
                }
                "turn_bricks" => {
                    let which = numbers("bricks")?;
                    state.numbered(&which)?;
                    let axis = ["x", "y", "z"].iter().position(|a| Some(*a) == arguments.get("axis").and_then(Value::as_str)).ok_or("axis is x, y or z")?;
                    let back = arguments.get("back").and_then(Value::as_bool).unwrap_or(false);
                    state.record();
                    state.selected = which;
                    state.turn_bricks(axis, back)?;
                }
                _ => {
                    let which = numbers("bricks")?;
                    state.numbered(&which)?;
                    state.record();
                    state.selected = which;
                    state.delete_bricks();
                }
            }
        }
        other => return Err(format!("Unknown tool: {other}")),
    }
    state.scene += 1;
    if !waited {
        // (the form being edited is built at the next frame, behind the window where it is slow: see `State::refresh_behind`)
        let mut told = workspace(state);
        told["building"] = json!("The change is being built behind the window: get_jobs tells how far it has got, and the bricks above are those it had before.");
        return Ok(told.to_string());
    }
    state.refresh(now_ms);
    // (a landscape opened or put back has plants waiting to be built: all of them now, since Claude is told the bricks)
    state.build_owed_now();
    // A form just added, or just chosen to be edited, is brought to the
    // middle of the view: the camera flies to face it from where it now
    // looks, far enough off to take it all in. A form is set down beside
    // the others, which is often out of sight of a camera left where it
    // was, and a change the player cannot see might as well not have been
    // made.
    if matches!(name, "add_form" | "select_form") {
        if let Some(Some(extent)) = extents(state).first() {
            let (centre, size) = (extent.centre_in_world(&state.full_spec()), (extent.world_high - extent.world_low).max_element());
            let looking = DVec3::from_array(state.camera_at.1);
            let back = centre - looking * (1.8 * size + 12.0);
            state.flight = [Leg { to: back.to_array(), look_at: centre.to_array(), seconds: 0.6 }].into();
        }
    }
    Ok(workspace(state).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_tools(_: &str, _: &Value) -> Answered {
        Err("no tool was expected to be called".into())
    }

    #[test]
    fn the_handshake_and_the_list_of_tools_are_answered() {
        let hello = answer(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}"#, &no_tools).unwrap();
        assert_eq!(hello["result"]["protocolVersion"], "2025-03-26", "the version asked for, since this speaks it");
        assert!(hello["result"]["capabilities"]["tools"].is_object());
        let newer = answer(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2099-01-01"}}"#, &no_tools).unwrap();
        assert_eq!(newer["result"]["protocolVersion"], VERSIONS[0]);
        // a notification wants no answer
        assert!(answer(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, &no_tools).is_none());
        let listed = answer(r#"{"jsonrpc":"2.0","id":"a","method":"tools/list"}"#, &no_tools).unwrap();
        let tools = listed["result"]["tools"].as_array().expect("mcp_tools.json is not a list of tools");
        assert_eq!(listed["id"], "a");
        for tool in tools {
            assert!(tool["name"].is_string() && tool["description"].is_string() && tool["inputSchema"]["type"] == "object", "a tool is missing its name, description or schema: {tool}");
        }
        // every tool listed is one `apply` knows, and the other way about
        let mut state = State::new();
        // (but for the picture, which the frame loop gives once it has drawn)
        // (and for a recording, which would be started in the pictures folder of whoever runs the tests: `gif` has its own)
        // (and for quit, which the frame loop carries out: see `only_a_hidden_editor_is_closed_by_quit_and_once_its_answer_has_gone`)
        // (and for pointer, whose steps the frame loop gives the view: see `Server::next_pointer`)
        for name in tool_names().into_iter().filter(|name| name != "take_screenshot" && name != "start_gif" && name != "quit" && name != "pointer") {
            let said = apply(&mut state, &name, &json!({}), || 0.0);
            assert!(!said.is_err_and(|e| e.starts_with("Unknown tool")), "{name} is listed and not carried out");
        }
        assert_eq!(tool_names().len(), 30);
        // the steps `pointer` takes, each checked
        assert_eq!(pointer_steps(&json!({"steps": [{"action": "press", "x": 10, "y": 20.5, "ctrl": true}, {"action": "release", "x": 12, "y": 20, "button": "right"}]})).unwrap(), [Pointing { kind: Step::Press, at: [10.0, 20.5], right: false, ctrl: true, shift: false, alt: false }, Pointing { kind: Step::Release, at: [12.0, 20.0], right: true, ctrl: false, shift: false, alt: false }]);
        for bad in [json!({}), json!({"steps": []}), json!({"steps": [{"action": "click", "x": 1, "y": 1}]}), json!({"steps": [{"action": "move", "x": -1, "y": 1}]}), json!({"steps": [{"action": "move", "x": 1, "y": 1, "button": "middle"}]})] {
            assert!(pointer_steps(&bad).is_err(), "{bad}");
        }
    }

    /// A Bricks form built through the tools: bricks placed, listed, moved,
    /// resized and turned, each refused with why where it would overlap a
    /// brick on the grid or make a size the game has not got.
    #[test]
    fn bricks_are_placed_and_changed_and_refused_with_why() {
        let mut state = State::new();
        state.refresh(|| 0.0);
        apply(&mut state, "add_form", &json!({ "settings": { "form": "bricks" }, "place": [100, 0, 0] }), || 0.0).unwrap();
        let place = |state: &mut State, asset: &str, at: [i32; 3]| apply(state, "place_brick", &json!({ "index": 0, "asset": asset, "at": at }), || 0.0);
        place(&mut state, "PB_DefaultMicroWedge", [0, 0, 0]).unwrap();
        place(&mut state, "B_1x1_Round", [4, 0, 0]).unwrap();
        assert!(place(&mut state, "PB_DefaultMicroBrick", [1, 1, 1]).unwrap_err().contains("overlap"));
        assert!(place(&mut state, "PB_Nothing", [9, 9, 9]).unwrap_err().contains("list_brick_assets"));
        let listed: Value = serde_json::from_str(&apply(&mut state, "list_bricks", &json!({ "index": 0 }), || 0.0).unwrap()).unwrap();
        assert_eq!(listed["bricks"].as_array().unwrap().len(), 2);
        assert!(apply(&mut state, "move_bricks", &json!({ "index": 0, "bricks": [0], "by": [3, 0, 0] }), || 0.0).unwrap_err().contains("overlap"));
        apply(&mut state, "move_bricks", &json!({ "index": 0, "bricks": [0], "by": [0, 0, 6] }), || 0.0).unwrap();
        assert!(apply(&mut state, "resize_brick", &json!({ "index": 0, "brick": 1, "size": [6, 5, 6] }), || 0.0).unwrap_err().contains("one size"));
        apply(&mut state, "resize_brick", &json!({ "index": 0, "brick": 0, "size": [3, 2, 1] }), || 0.0).unwrap();
        apply(&mut state, "turn_bricks", &json!({ "index": 0, "bricks": [0], "axis": "z" }), || 0.0).unwrap();
        assert_eq!(state.spec.bricks[0].ext(), [2, 3, 1]);
        apply(&mut state, "delete_bricks", &json!({ "index": 0, "bricks": [1] }), || 0.0).unwrap();
        assert_eq!(state.spec.bricks.len(), 1);
        // A place or a move in microbricks may end in a half (the user asked
        // for bricks centred on others, 2026-11-18): a round brick a stud
        // wide put half a microbrick off the cells, listed there, moved by
        // another half, and refused half a microbrick into another.
        apply(&mut state, "place_brick", &json!({ "index": 0, "asset": "B_1x1_Round", "at": [20.5, 0, 0] }), || 0.0).unwrap();
        assert_eq!(state.spec.bricks[1].low, [41, 0, 0]);
        let listed: Value = serde_json::from_str(&apply(&mut state, "list_bricks", &json!({ "index": 0 }), || 0.0).unwrap()).unwrap();
        assert_eq!(listed["bricks"][1]["low"], json!([20.5, 0.0, 0.0]));
        apply(&mut state, "move_bricks", &json!({ "index": 0, "bricks": [1], "by": [0.5, 0, 0] }), || 0.0).unwrap();
        assert_eq!(state.spec.bricks[1].low, [42, 0, 0]);
        assert!(apply(&mut state, "place_brick", &json!({ "index": 0, "asset": "B_1x1_Round", "at": [25.5, 0, 0] }), || 0.0).unwrap_err().contains("overlap"));
        apply(&mut state, "place_brick", &json!({ "index": 0, "asset": "B_1x1_Round", "at": [26, 0, 0] }), || 0.0).unwrap();
        assert!(apply(&mut state, "move_bricks", &json!({ "index": 0, "bricks": [1], "by": [0.25, 0, 0] }), || 0.0).unwrap_err().contains("half"));
        assert!(apply(&mut state, "list_bricks", &json!({ "index": 1 }), || 0.0).unwrap_err().contains("not a Bricks form"));
    }

    #[test]
    fn a_change_built_behind_the_window_is_told_by_get_jobs_and_stopped_by_cancel_job() {
        let mut state = State::new();
        state.refresh(|| 0.0);
        let before = state.forms();
        let told: Value = serde_json::from_str(&apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "tree", "tree": "oak", "radius": 150, "rise": 260 }, "wait": false }), || 0.0).unwrap()).unwrap();
        assert!(told["building"].is_string(), "{told}");
        // the next frame begins it behind the window (as one that outlasts the window's wait)
        state.patience_ms = 0.0;
        state.refresh_behind(|| 0.0);
        let jobs: Value = serde_json::from_str(&apply(&mut state, "get_jobs", &json!({}), || 0.0).unwrap()).unwrap();
        assert_eq!((jobs["jobs"][0]["name"].as_str(), jobs["jobs"][0]["cancel"].as_str()), (Some("Building the oak"), Some("build")), "{jobs}");
        apply(&mut state, "cancel_job", &json!({ "job": "build" }), || 0.0).unwrap();
        assert!(state.forms() == before && state.jobs().is_empty());
        assert!(apply(&mut state, "cancel_job", &json!({ "job": "build" }), || 0.0).is_err());
        assert!(apply(&mut state, "cancel_job", &json!({ "job": "everything" }), || 0.0).is_err());
    }

    #[test]
    fn the_tools_that_only_ask_say_so_and_change_nothing() {
        // (`readOnlyHint` in mcp_tools.json: the view does not announce them, and asking for the workspace counts as no change)
        let only: Vec<String> = tool_names().into_iter().filter(|name| read_only(name)).collect();
        assert_eq!(only, ["get_workspace", "take_screenshot", "measure_between", "get_camera", "list_meshes", "list_brick_assets", "list_bricks", "get_jobs"]);
        let mut state = State::new();
        state.refresh(|| 0.0);
        let (scene, forms) = (state.scene, state.forms());
        for name in ["get_workspace", "get_camera", "list_meshes", "get_jobs"] {
            apply(&mut state, name, &json!({}), || 0.0).unwrap();
            assert_eq!((state.scene, state.forms()), (scene, forms.clone()), "{name} changed something");
        }
        // and the address the panel shows is the port listened on, 7878 unless the program was told another
        assert_eq!(crate::claude_address(state.claude_port), "http://127.0.0.1:7878/mcp");
    }

    /// The plants in pots left Furniture for the Plant form's Potted
    /// category (the user, 2026-11-18): asked for as furniture, each is
    /// refused with where it went, and as a plant it is made.
    #[test]
    fn a_plant_in_a_pot_asked_for_as_furniture_is_told_where_it_went() {
        let mut state = State::new();
        for kind in ["potted", "basket", "windowbox", "trellis"] {
            let refused = apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture", "furniture": kind } }), || 0.0).unwrap_err();
            assert!(refused.contains("Potted category") && refused.contains("tree = potted"), "{kind}: {refused}");
            apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": kind } }), || 0.0).unwrap_or_else(|e| panic!("{kind}: {e}"));
            assert!(state.problem.is_none() && !state.built.bricks.is_empty(), "{kind}");
        }
    }

    /// The user, 2026-11-19: "The grass is the same colour on every
    /// climate. For example, climate desert should be sand. Tropical should
    /// have darker grass." A landscape's ground follows its climate at once,
    /// and back again; colours the user chose stay as they are; each
    /// climate's ground differs from the others' and from the plants it
    /// grows; and a lawn saved before climates opens in its own colours.
    #[test]
    fn a_landscapes_ground_takes_its_climates_colours() {
        use brickloft_core::grass::land::{Climate, CLIMATES};
        let sets = crate::paint::palettes("grass");
        let mut state = State::new();
        apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape" } }), || 0.0).unwrap();
        assert_eq!(state.paint.colours, sets[0]);
        let line = |state: &State| state.forms()[0].0.grass;
        for (climate, word) in CLIMATES.iter().copied().chain([(Climate::Temperate, "temperate")]) {
            let mut grass = line(&state);
            grass.climate = climate;
            let text = brickloft_core::report::spec_text(&brickloft_core::spec::Spec { grass, ..state.forms()[0].0.clone() });
            let value = text.lines().find_map(|line| line.strip_prefix("grass = ")).unwrap().to_string();
            apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "grass": value } }), || 0.0).unwrap();
            assert_eq!(state.paint.colours, sets[crate::paint::grass_set_of(climate)], "{word}");
        }
        // colours of the user's own, or another of grass's sets, are replaced by the new climate's, the user's own said to be (the user, 2026-11-20: one climate list)
        for (chosen, own) in [(sets[4].clone(), false), ((0..14).map(|n| [n * 15, 80, 40, 255]).collect::<Vec<_>>(), true)] {
            let paint = crate::paint::Paint { colours: chosen, ..state.paint.clone() };
            assert_eq!(crate::paint::climate_colours(&paint, Climate::Temperate, Climate::Desert).map(|(p, o)| (p.colours, o)), Some((sets[6].clone(), own)));
        }
        // each climate's greens unlike another's, and unlike the leaves of the plants it grows (the second colour of each kind's first set)
        let far = |a: [u8; 4], b: [u8; 4]| (0..3).map(|k| (a[k] as f64 - b[k] as f64).powi(2)).sum::<f64>().sqrt();
        for (climate, kinds) in [(Climate::Mediterranean, &["cypress", "datepalm", "yucca", "agave", "pricklypear"][..]), (Climate::Desert, &["saguaro", "barrel", "pricklypear", "organpipe", "agave", "yucca", "aloe", "candelabra"][..]), (Climate::Tropical, &["palm", "datepalm", "aloe"][..])] {
            let ground = &sets[crate::paint::grass_set_of(climate)];
            assert!(far(ground[1], sets[0][1]) > 40.0, "{climate:?} is the lawn's green");
            for kind in kinds {
                let leaf = crate::paint::palettes(kind)[0][1];
                assert!((1..=3).all(|k| far(ground[k], leaf) > 25.0), "a {kind} lost in the {climate:?} ground: {:?} on {:?}", leaf, &ground[1..4]);
            }
        }
    }

    #[test]
    fn a_lawn_is_made_a_landscape_and_what_was_made_is_told() {
        let mut state = State::new();
        let corners = json!([[-89.5, -59.5, 0.5], [90.5, -59.5, 0.5], [90.5, 60.5, 0.5], [-89.5, 60.5, 0.5]]);
        // (grass is no plant any more: it is told where a lawn is now)
        let refused = apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": "grass", "points": corners, "closed": true, "protrude": true, "radius": 4 } }), || 0.0).unwrap_err();
        assert!(refused.contains("form = landscape"), "{refused}");
        apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape", "points": corners, "closed": true, "protrude": true, "radius": 4 } }), || 0.0).unwrap();
        let said: Value = serde_json::from_str(&apply(&mut state, "randomize_lawn", &json!({ "index": 0, "seed": 7, "foliage": 40 }), || 0.0).unwrap()).unwrap();
        let made = &said["landscape"];
        let plants = made["plants"].as_array().unwrap();
        assert!(made["seed"] == 7 && made["waterfall_height"].as_i64().is_some_and(|tall| tall >= 6) && made["ponds"].as_u64().is_some_and(|ponds| ponds >= 2) && plants.len() >= 4, "{made}");
        assert!(plants.iter().all(|plant| plant["kind"].is_string() && plant["place"].as_array().is_some_and(|at| at.len() == 3) && plant["height"].as_f64().is_some_and(|tall| tall >= 6.0)));
        // every plant is in the workspace told, built: the lawn first, then a form for each
        let forms = said["forms"].as_array().unwrap();
        // (a troop of fungi may be a few dozen bricks)
        let built = forms.iter().filter(|form| form["settings"]["form"] == "tree" && form["bricks"].as_u64().is_some_and(|bricks| bricks > 10)).count();
        // (its raised ponds on: the sixth of its own settings)
        let raised = forms[0]["settings"]["grass"].as_str().and_then(|grass| grass.split(',').nth(5)) == Some("1");
        assert!(raised && built == plants.len(), "{built} forms with bricks for {} plants", plants.len());
        // its fall faces the view: the camera's heading, rounded to 5 degrees, kept in the lawn for the next press
        assert!(made["facing"].as_i64().is_some_and(|facing| facing % 5 == 0), "{made}");
        // the same seed again: the same landscape, its plants in place of the last ones and no more forms than before
        let again: Value = serde_json::from_str(&apply(&mut state, "randomize_lawn", &json!({ "index": 0, "seed": 7, "foliage": 40 }), || 0.0).unwrap()).unwrap();
        assert!(again["landscape"]["plants"] == made["plants"] && again["landscape"]["plants_replaced"] == plants.len() && again["forms"].as_array().unwrap().len() == forms.len());
        // with no seed, the next one; and not for a form that is no lawn
        let next: Value = serde_json::from_str(&apply(&mut state, "randomize_lawn", &json!({ "index": 0 }), || 0.0).unwrap()).unwrap();
        assert!(next["landscape"]["seed"] == 8);
        assert!(apply(&mut state, "randomize_lawn", &json!({ "index": 1 }), || 0.0).is_err() && apply(&mut state, "randomize_lawn", &json!({ "index": 0, "foliage": 500 }), || 0.0).is_err());
    }

    #[test]
    fn what_is_not_understood_is_refused_in_the_protocols_own_terms() {
        assert_eq!(answer("not json", &no_tools).unwrap()["error"]["code"], -32700);
        assert_eq!(answer(r#"{"jsonrpc":"2.0","id":2,"method":"resources/list"}"#, &no_tools).unwrap()["error"]["code"], -32601);
        assert_eq!(answer(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"format_disk"}}"#, &no_tools).unwrap()["error"]["code"], -32602);
        assert_eq!(answer(r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#, &no_tools).unwrap()["error"]["code"], -32600);
        // a tool that fails says so in its result, as the protocol has it
        let failed = answer(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"get_workspace"}}"#, &no_tools).unwrap();
        assert_eq!(failed["result"]["isError"], true);
    }

    #[test]
    fn a_request_is_taken_only_from_this_computer_and_only_as_a_post_to_the_endpoint() {
        let head = |text: &str| parse_head(text).unwrap();
        let good = head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878\r\nContent-Length: 12\r\nMCP-Protocol-Version: 2025-06-18");
        assert_eq!((good.length, refusal(&good)), (12, None));
        assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: localhost:7878")), None);
        // a web page elsewhere that has had its name pointed at this computer
        assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: evil.example:7878")).unwrap().0, 403);
        assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878\r\nOrigin: https://evil.example")).unwrap().0, 403);
        assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878\r\nOrigin: http://localhost:3000")), None);
        assert_eq!(refusal(&head("POST /mcp HTTP/1.1")).unwrap().0, 403, "no Host at all");
        assert_eq!(refusal(&head("GET /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878")).unwrap().0, 405);
        assert_eq!(refusal(&head("POST /other HTTP/1.1\r\nHost: 127.0.0.1:7878")).unwrap().0, 404);
        assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878\r\nMCP-Protocol-Version: 1999-01-01")).unwrap().0, 400);
        assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878\r\nContent-Length: 99999999")).unwrap().0, 413);
        assert!(parse_head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nTransfer-Encoding: chunked").is_err());
        assert!(parse_head("nonsense").is_err());
    }

    #[test]
    fn forms_are_added_changed_coloured_turned_and_removed() {
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "sphere", "points": [[0.5, 0.5, 10.5]], "radius": 9.5, "fill": true }, "colour": { "mode": "blend", "colours": ["#ff0000", "#0000ff"], "runs_along": "x" }, "place": [20, 0, 3.5] }), || 0.0).unwrap());
        let forms = added["forms"].as_array().unwrap();
        assert_eq!(forms.len(), 2);
        // the new form is the one being edited, and is as asked
        assert_eq!((forms[0]["settings"]["form"].as_str(), forms[0]["settings"]["radius"].as_str()), (Some("sphere"), Some("9.5")));
        assert_eq!(forms[0]["place"], json!([20.0, 0.0, 3.5]));
        assert_eq!(forms[0]["colour"]["colours"], json!(["#ff0000", "#0000ff"]));
        // with an alpha: taken as #rrggbbaa and told back the same, and opaque told back as #rrggbb however it was given
        let clear = said(apply(&mut state, "update_form", &json!({ "index": 0, "colour": { "colours": ["#ff0000ff", "#0000ff33", "#00ff0000"] } }), || 0.0).unwrap());
        assert_eq!((clear["forms"][0]["colour"]["colours"].clone(), state.paint.colours.clone()), (json!(["#ff0000", "#0000ff33", "#00ff0000"]), vec![[255, 0, 0, 255], [0, 0, 255, 51], [0, 255, 0, 0]]));
        apply(&mut state, "update_form", &json!({ "index": 0, "colour": { "colours": ["#ff0000", "#0000ff"] } }), || 0.0).unwrap();
        assert!(forms[0]["bricks"].as_u64().unwrap() > 50 && forms[0]["discrepancy_percent"].as_f64().unwrap() < 10.0);
        assert_eq!(state.spec.radius, 9.5);

        // the other form (the arch the editor starts with), turned on its grid
        let turned = said(apply(&mut state, "update_form", &json!({ "index": 1, "settings": { "thick": 3, "grid_degrees": [0, 0, 90] } }), || 0.0).unwrap());
        assert_eq!(turned["forms"][1]["settings"]["thick"], "3");
        assert_eq!(turned["forms"][1]["grid_degrees"], json!([0.0, 0.0, 90.0]));
        assert_eq!(turned["forms"][0]["settings"]["radius"], "9.5", "the form not named was changed");
        // and it is one step to undo
        assert!(state.undo());
        assert_eq!(state.others[0].spec.grid, [0.0, 0.0, 0.0, 1.0]);

        let fewer = said(apply(&mut state, "remove_form", &json!({ "index": 1 }), || 0.0).unwrap());
        assert_eq!(fewer["forms"].as_array().unwrap().len(), 1);
        assert!(apply(&mut state, "remove_form", &json!({ "index": 0 }), || 0.0).is_err(), "the last form was removed");
    }

    #[test]
    fn what_cannot_be_built_is_refused_and_changes_nothing() {
        let mut state = State::new();
        let before = state.forms();
        for bad in [
            json!({ "index": 0, "settings": { "radius": "wide" } }),
            json!({ "index": 0, "settings": { "radius": -4 } }),
            json!({ "index": 0, "settings": { "thick": 1e9 } }),
            json!({ "index": 0, "settings": { "form": "teapot" } }),
            json!({ "index": 0, "settings": { "radius\nform": 3 } }),
            json!({ "index": 0, "settings": { "points": "1,2,3\nradius = 5" } }),
            json!({ "index": 7, "settings": { "radius": 5 } }),
            json!({ "index": 0, "colour": { "colours": ["red"] } }),
            json!({ "index": 0, "colour": { "colours": ["#ff00ff0"] } }),
            json!({ "index": 0, "colour": { "colours": ["#ff00ff0g"] } }),
            json!({ "index": 0, "colour": { "colours": ["#ff00ff0000"] } }),
            json!({ "index": 0, "colour": { "colours": [] } }),
            json!({ "index": 0, "place": [1e12, 0, 0] }),
            json!({ "index": 0, "settings": { "grid_degrees": [1, 2] } }),
            json!({ "settings": { "radius": 5 } }),
        ] {
            assert!(apply(&mut state, "update_form", &bad, || 0.0).is_err(), "{bad} was accepted");
            assert_eq!(state.forms(), before, "{bad} changed the workspace");
        }
        assert!(apply(&mut state, "add_form", &json!({ "settings": { "radius": 5 } }), || 0.0).is_err(), "a form of no kind was added");
        assert!(apply(&mut state, "add_form", &json!({ "settings": { "form": "sphere", "points": vec![[0, 0, 0]; 100] } }), || 0.0).is_err());
    }

    /// Send one request to the server as a client would, and read the answer.
    fn post(port: u16, host: &str, body: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(stream, "POST /mcp HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    #[test]
    fn a_tool_called_over_the_socket_changes_the_workspace_on_the_frame_loop() {
        let (mut server, port) = Server::start_on(0).unwrap();
        let host = format!("127.0.0.1:{port}");
        // answered by the listener alone
        let hello = post(port, &host, r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
        assert!(hello.starts_with("HTTP/1.1 200 OK") && hello.contains("application/json") && hello.contains(r#""name":"brickloft""#), "{hello}");
        // the body is one chunk: its length in hexadecimal, itself, and an empty chunk to end
        let (_, body) = hello.split_once("\r\n\r\n").unwrap();
        let (length, rest) = body.split_once("\r\n").unwrap();
        let length = usize::from_str_radix(length, 16).expect("the chunk has no length");
        assert_eq!(&rest[length..], "\r\n0\r\n\r\n", "{hello}");
        assert!(serde_json::from_str::<Value>(&rest[..length]).is_ok(), "{hello}");
        assert!(post(port, &host, r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).starts_with("HTTP/1.1 202"));
        assert!(post(port, "evil.example", r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#).starts_with("HTTP/1.1 403"));
        // a tool call waits for the frame loop, which is this thread
        let asking = std::thread::spawn(move || post(port, &host, r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"add_form","arguments":{"settings":{"form":"pyramid","radius":8}}}}"#));
        let mut state = State::new();
        let mut called = Vec::new();
        while called.is_empty() {
            called = server.serve(&mut state, || 0.0);
            std::thread::sleep(Duration::from_millis(5));
        }
        let answer = asking.join().unwrap();
        assert_eq!(called, ["add_form"]);
        assert!(answer.starts_with("HTTP/1.1 200 OK") && answer.contains(r#""isError":false"#), "{answer}");
        assert_eq!((state.others.len(), state.spec.form, state.spec.radius), (1, brickloft_core::spec::Form::Pyramid, 8.0));
        // and the camera is sent to look at what was added, from the way it was looking
        let centre = extents(&state)[0].as_ref().unwrap().centre_in_world(&state.full_spec());
        assert_eq!((state.flight.len(), state.flight[0].look_at), (1, centre.to_array()));
        assert!(state.flight[0].to[0] < centre.x - 12.0, "the camera was not sent back along its line of sight: {:?}", state.flight[0]);
        state.flight.clear();
        // a picture is asked for, waited for until a frame has been drawn, and given
        let host = format!("127.0.0.1:{port}");
        let asking = std::thread::spawn(move || post(port, &host, r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"take_screenshot","arguments":{"max_width":64}}}"#));
        while server.waiting_for_a_picture() == 0 {
            server.serve(&mut state, || 0.0);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!server.wants_picture(true), "a picture was due in the frame it was asked for");
        server.serve(&mut state, || 0.0);
        assert!(server.wants_picture(true) && !server.wants_picture(false));
        // the view before the panel is drawn is not what was asked for
        server.give_picture(false, 1, 1, &[[0, 0, 0, 255]]);
        assert!(server.wants_picture(true));
        // a window 200 by 100, red on the left and blue on the right
        let window: Vec<[u8; 4]> = (0..200 * 100).map(|i| if i % 200 < 100 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
        server.give_picture(true, 200, 100, &window);
        let answer = asking.join().unwrap();
        assert!(answer.contains(r#""type":"image""#) && answer.contains(r#""mimeType":"image/png""#), "{answer}");
        // (a PNG file begins with these bytes, which in base64 are these letters)
        assert!(answer.contains(r#""data":"iVBORw0KGgo"#), "{answer}");
        assert!(!server.wants_picture(true));
        // once it is dropped nothing listens there
        drop(server);
        std::thread::sleep(Duration::from_millis(120));
        assert!(TcpStream::connect(("127.0.0.1", port)).is_err(), "still listening after being switched off");
    }

    /// Call one tool over the socket, carrying out calls on the frame loop
    /// (this thread) until it has been answered, and give back the answer.
    fn call_over_the_socket(server: &mut Server, port: u16, body: &'static str) -> String {
        let asking = std::thread::spawn(move || post(port, &format!("127.0.0.1:{port}"), body));
        let mut state = State::new();
        while !asking.is_finished() {
            server.serve(&mut state, || 0.0);
            std::thread::sleep(Duration::from_millis(5));
        }
        asking.join().unwrap()
    }

    #[test]
    fn only_a_hidden_editor_is_closed_by_quit_and_once_its_answer_has_gone() {
        const QUIT: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"quit","arguments":{}}}"#;
        let (mut server, port) = Server::start_on(0).unwrap();
        assert_ne!(port, 0, "the port taken is said, not the 0 asked for");
        // an editor with a window is the player's to close
        let refused = call_over_the_socket(&mut server, port, QUIT);
        assert!(refused.contains(r#""isError":true"#) && refused.contains("--hidden"), "{refused}");
        assert!(!server.closed());
        // a hidden one closes, but not while the answer may still be on its way
        server.may_quit = true;
        let asking = std::thread::spawn(move || post(port, &format!("127.0.0.1:{port}"), QUIT));
        let mut state = State::new();
        while server.serve(&mut state, || 0.0).is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!server.closed(), "closed with the answer to quit still to be sent");
        let answer = asking.join().unwrap();
        assert!(answer.contains(r#""isError":false"#) && answer.contains("closing"), "{answer}");
        let waited = Instant::now();
        while !server.closed() {
            assert!(waited.elapsed() < LINGER + SOCKET_WAIT + Duration::from_secs(2), "not closed once the answer had gone");
            std::thread::sleep(Duration::from_millis(5));
        }
        // and a call that comes while it closes is told so, not carried out
        let late = call_over_the_socket(&mut server, port, r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"add_form","arguments":{"settings":{"form":"cube"}}}}"#);
        assert!(late.contains(r#""isError":true"#) && late.contains("closing"), "{late}");
        // a connection was made a moment ago
        assert!(server.idle() < Duration::from_secs(5), "{:?}", server.idle());
    }

    #[test]
    fn a_picture_is_shrunk_by_whole_pixels_and_written_as_base64() {
        // the examples of the standard itself
        for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(plain.as_bytes()), coded);
        }
        let window: Vec<[u8; 4]> = (0..200 * 100).map(|i| if i % 200 < 100 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
        // 200 wide into at most 64: every fourth pixel, 50 by 25
        let (w, h, small) = shrunk(200, 100, &window, 64);
        assert_eq!((w, h, small.len()), (50, 25, 50 * 25));
        assert_eq!((small[0], small[49]), ([255, 0, 0, 255], [0, 0, 255, 255]));
        // already narrow enough: as it was
        assert_eq!(shrunk(200, 100, &window, 1280), (200, 100, window.clone()));
        let png = crate::send::png_of(w, h, &small).unwrap();
        assert_eq!(&png[1..4], b"PNG");
    }

    #[test]
    fn a_form_added_with_no_points_stands_where_the_editor_would_put_it() {
        let mut state = State::new();
        for form in ["arch pointed", "arch conic", "circle", "spline", "spline pulled", "sphere", "revolve", "pyramid", "cube"] {
            let said = apply(&mut state, "add_form", &json!({ "settings": { "form": form } }), || 0.0);
            assert!(said.is_ok(), "{form}: {said:?}");
            assert!(!state.built.bricks.is_empty(), "{form} was added with no bricks");
        }
    }

    /// The Bézier form and the Parabolic arch went on 2026-11-18: the one is
    /// Spline's Bézier mode, `spline pulled`, and the other the Conic arch at
    /// weight 1. Asked for by their old names, they are refused with the new.
    #[test]
    fn a_bezier_and_a_parabolic_arch_are_refused_with_what_to_send_instead() {
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let mut state = State::new();
        let bezier = apply(&mut state, "add_form", &json!({ "settings": { "form": "bezier" } }), || 0.0).unwrap_err();
        assert!(bezier.contains("form = spline pulled"), "{bezier}");
        let parabolic = apply(&mut state, "add_form", &json!({ "settings": { "form": "arch parabolic" } }), || 0.0).unwrap_err();
        assert!(parabolic.contains("form = arch conic"), "{parabolic}");
        // the Bézier mode, with a pull for each point, and told as what it is
        let pulled = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "spline pulled", "points": [[-7.5, 0.5, 0.5], [0.5, 0.5, 12.5], [8.5, 0.5, 0.5]], "weights": [1, 3, 1] } }), || 0.0).unwrap());
        assert_eq!((pulled["forms"][0]["settings"]["form"].as_str(), state.form, state.pulled), (Some("spline pulled"), crate::state::Menu::Spline, true));
        // a Conic arch: two feet and its control, its weight the second of three
        let conic = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "arch conic", "points": [[-11.5, 0.5, 0.5], [0.5, 0.5, 20.5], [12.5, 0.5, 0.5]], "weights": [1, 2, 1] } }), || 0.0).unwrap());
        assert_eq!((conic["forms"][0]["settings"]["form"].as_str(), state.conic(), state.spec.weights[1]), (Some("arch conic"), true, 2.0));
        assert!(!state.built.bricks.is_empty() && state.problem.is_none());
    }

    /// A pillar and an arch's legs over MCP: added, told back as a save
    /// writes them, changed, and refused when they are nonsense; an arch on
    /// legs reaches the floor under the other forms, a cube set down below
    /// it lengthens them, and an uneven arch keeps its setting but stands
    /// on none.
    #[test]
    fn a_pillar_and_an_arch_on_legs_go_over_mcp_and_back() {
        use brickloft_core::pillar::{Order, Pillar};
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "pillar" } }), || 0.0).unwrap());
        assert_eq!((state.spec.form, state.spec.pillar, state.spec.radius), (brickloft_core::spec::Form::Pillar, Pillar::default(), crate::state::USUAL_PILLAR_RADIUS));
        assert_eq!(added["forms"][0]["settings"]["pillar"], "tuscan,0,1,0,0,0,0,4,1,2.25");
        assert_eq!((state.paint.mode, &state.paint.colours), (Mode::Pattern, &crate::paint::palette("pillar")));
        let changed = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "pillar": ["ionic", 0, 1, 0, 0, 1, 1, 4, 3, 2] } }), || 0.0).unwrap());
        assert_eq!(state.forms()[0].0.pillar, Pillar { order: Order::Ionic, pedestal: true, entablature: true, count: 3, spacing: 2.0, ..Pillar::default() });
        assert_eq!(changed["forms"][0]["settings"]["pillar"], "ionic,0,1,0,0,1,1,4,3,2");
        assert!(changed["forms"][0]["bricks"].as_u64().unwrap() > 1000);
        for bad in [json!({ "pillar": "papyrus" }), json!({ "pillar": "ionic,0,thick" }), json!({ "legs": "0,1,2,papyrus" })] {
            assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": bad }), || 0.0).is_err(), "{bad} was accepted");
        }
        // too thin for its order: set to what it is built as, and told why (the user, 2026-11-19)
        let thin = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "pillar": "corinthian", "radius": 4 } }), || 0.0).unwrap());
        assert_eq!(state.spec.pillar.order, Order::Tuscan);
        assert!(thin["forms"][0]["settings"]["pillar"].as_str().unwrap().starts_with("tuscan"), "{}", thin["forms"][0]["settings"]["pillar"]);
        assert!(thin["forms"][0]["order_set_because"].as_str().is_some_and(|why| why.contains("Corinthian")), "{}", thin["forms"][0]);
        // the reason stays for the panel until the width changes, and widened the order can be chosen again
        assert!(state.fallback_note().is_some());
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "pillar": "corinthian", "radius": 12 } }), || 0.0).unwrap();
        assert_eq!((state.spec.pillar.order, state.fallback_note()), (Order::Corinthian, None));
        // an arch on legs, standing over the pillar's floor at 0; then a cube below it moves the floor down
        let arch = json!({ "settings": { "form": "arch round", "points": [[-19.5, 0.5, 30.5], [20.5, 0.5, 30.5]], "thick": 4, "depth": 4, "legs": "0,1,4,none" }, "place": [0, 200, 0] });
        let added = said(apply(&mut state, "add_form", &arch, || 0.0).unwrap());
        assert_eq!(added["forms"][0]["settings"]["legs"], "0,1,4,none");
        let lowest = |state: &State| state.built.bricks.iter().map(|b| b.min[2]).min().unwrap() + state.place[2] / 2;
        assert_eq!(lowest(&state), 0, "the legs do not reach the floor");
        apply(&mut state, "add_form", &json!({ "settings": { "form": "cube", "points": [[0.5, 0.5, -20.5]], "radius": 4 }, "place": [0, -200, 0] }), || 0.0).unwrap();
        let arch = state.forms().iter().position(|f| f.0.legs.is_some()).unwrap();
        apply(&mut state, "select_form", &json!({ "index": arch }), || 0.0).unwrap();
        state.refresh(|| 0.0);
        let floor = crate::floor::legs_ground(&state.others.iter().map(|i| (&i.spec, i.place, i.bounds)).collect::<Vec<_>>(), state.floor_gap);
        assert_eq!(lowest(&state) as f64, floor, "the legs did not follow the floor down");
        assert!(floor < 0.0);
        // uneven: kept, told back, and built without legs
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "points": [[-19.5, 0.5, 30.5], [20.5, 0.5, 36.5]] } }), || 0.0).unwrap();
        assert!(state.spec.legs.is_some());
        assert!(lowest(&state) > 20, "an uneven arch stood on legs");
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "legs": "none" } }), || 0.0).unwrap();
        assert_eq!(state.spec.legs, None);
    }

    #[test]
    fn a_maze_is_added_and_changed_and_a_hostile_one_refused() {
        use brickloft_core::maze::{Kind, Maze, USUAL_HEIGHT, USUAL_SIZE};
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        // by its form alone: the size the editor starts one at, plain walls, a maze's three colours
        let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "maze" } }), || 0.0).unwrap());
        assert_eq!((state.spec.form, state.spec.maze), (brickloft_core::spec::Form::Maze, Maze::default()));
        assert_eq!((state.spec.radius, state.spec.thick, state.spec.rise), (USUAL_SIZE.0, USUAL_SIZE.1, Some(USUAL_HEIGHT)));
        assert_eq!((state.paint.mode, &state.paint.colours), (Mode::Pattern, &crate::paint::maze_palettes("none")[0]));
        assert_eq!(added["forms"][0]["settings"]["maze"], "theta,6,4,0,1,270,0,0,0,0");
        assert!(added["forms"][0]["bricks"].as_u64().unwrap() > 300, "{}", added["forms"][0]);
        let plain = state.built.bricks.len();
        // changed: more rings, a floor and the way through, which is painted the third colour
        let changed = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": "theta,8,6,2,9,90,2,1,0", "radius": 160 } }), || 0.0).unwrap());
        assert_eq!(state.forms()[0].0.maze, Maze { kind: Kind::Theta, rings: 8, divisions: 6, grow: 2, seed: 9, entrance: 90, floor: 2, solution: true, hedge: false, path: false });
        assert!(changed["forms"][0]["bricks"].as_u64().unwrap() as usize > plain);
        let way = crate::paint::WAY;
        assert!(state.painted().iter().filter(|b| b.1 == Some(way)).count() > 10, "the way through is not in its colour");
        // brick walls come in brick colours with the way through last; and a hedge in a hedge's
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "mosaic": ["bricks", 2, 0, 0, 1, 1, 50, 0, 0, 0] } }), || 0.0).unwrap();
        let bricks = &crate::paint::maze_palettes("bricks")[0];
        assert_eq!((&state.forms()[0].1.colours, bricks.len(), bricks[7]), (bricks, 8, way));
        assert!(state.painted().iter().filter(|b| b.1 == Some(way)).count() > 10 && state.painted().iter().filter(|b| b.1 == Some(bricks[1])).count() > 100);
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": "grid,4,4,0,2,0,0,0,1", "radius": 70, "thick": 6, "rise": 14 } }), || 0.0).unwrap();
        assert_eq!(state.forms()[0].1.colours, crate::paint::maze_palettes("hedge")[0]);
        assert!(state.forms()[0].0.maze.hedge && state.built.bricks.len() > 3000, "{} bricks of hedge", state.built.bricks.len());
        // and its footpath, in the stones' colours after the hedge's sixteen
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": "grid,4,4,0,2,0,0,0,1,1" } }), || 0.0).unwrap();
        let stones = crate::paint::path_colours();
        assert!(state.forms()[0].0.maze.path && state.forms()[0].1.colours.len() == 16 && state.painted().iter().filter(|b| b.1.is_some_and(|c| stones.contains(&c))).count() > 50);
        // colours given are kept
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": "grid,4" }, "colour": { "mode": "pattern", "colours": ["#101010", "#f0f0f0", "#ff0000"] } }), || 0.0).unwrap();
        assert_eq!(state.forms()[0].1.colours, vec![[16, 16, 16, 255], [240, 240, 240, 255], [255, 0, 0, 255]]);
        // what is no maze is refused; numbers out of range are brought within it; and one too large or too narrow is refused with the workspace as it was
        for bad in [json!("hexagons"), json!("theta,minus one"), json!("theta,1,2,3,4,5,6,1,0,0,0"), json!(""), json!("theta\nradius = 900")] {
            assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": bad } }), || 0.0).is_err(), "{bad} was accepted");
        }
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "maze": "theta,-7,9999,-2,3,725,99,5,0", "radius": 60, "thick": 2 } }), || 0.0).unwrap();
        assert_eq!(state.forms()[0].0.maze, Maze { kind: Kind::Theta, rings: 2, divisions: 64, grow: 0, seed: 3, entrance: 5, floor: 8, solution: true, hedge: false, path: false });
        let before = state.forms();
        for (hostile, why) in [(json!({ "maze": "theta,40,64,1", "radius": 1000, "thick": 2 }), "too large"), (json!({ "maze": "theta,40", "radius": 100 }), "corridors"), (json!({ "maze": "theta,10,4,0,1,0,0,0,1", "radius": 600, "thick": 30, "rise": 200 }), "hedge"), (json!({ "radius": 1e9 }), "too large")] {
            let refused = apply(&mut state, "update_form", &json!({ "index": 0, "settings": hostile }), || 0.0).unwrap_err();
            assert!(refused.contains(why), "{hostile}: {refused}");
            assert_eq!(state.forms(), before);
        }
    }

    #[test]
    fn a_single_flower_keeps_which_flower_it_is_and_how_it_lies_through_undo_copy_and_save() {
        use brickloft_core::tree::{Bloom, Flower, Kind, Tree};
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        // by its kind alone it is a red rose facing up, at its usual size
        let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": "flower" } }), || 0.0).unwrap());
        assert_eq!((state.spec.tree, state.spec.radius, state.spec.rise), (Tree::of(Kind::Flower), Tree::usual_size(Kind::Flower).1, Some(Tree::usual_size(Kind::Flower).0)));
        assert_eq!((added["forms"][0]["settings"]["bloom"].as_str(), state.paint.colours.as_slice()), (Some("rose,0,0,0,0"), crate::paint::palette("flower").as_slice()));
        let upright = state.built.bricks.clone();
        // which flower and how it lies, given beside the kind in either order of the two, and alone afterwards
        let lying = Bloom { flower: Flower::WaterLily, tilt: 60, turn: 45, stem: true, fallen: true };
        let changed = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "bloom": "waterlily,60,45,1,1", "tree": "flower,3,80,1,90,1" } }), || 0.0).unwrap());
        let wanted = Tree { seed: 3, fullness: 80, bend: 90, extras: true, bloom: lying, ..Tree::of(Kind::Flower) };
        assert_eq!(state.forms()[0].0.tree, wanted);
        assert_eq!(changed["forms"][0]["settings"]["bloom"], "waterlily,60,45,1,1");
        assert_ne!(state.built.bricks, upright);
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "bloom": ["rose", 20] } }), || 0.0).unwrap();
        assert_eq!(state.forms()[0].0.tree, Tree { bloom: Bloom { tilt: 20, ..Bloom::default() }, ..wanted });
        // one step back is the lily lying down, and forward again the rose
        assert!(state.undo());
        assert_eq!(state.forms()[0].0.tree, wanted);
        // copied and pasted, and saved and opened, it is the same flower lying the same way
        let (_, copied) = state.copied();
        state.paste(copied);
        assert_eq!(state.forms().iter().filter(|form| form.0.tree == wanted).count(), 2);
        let opened = crate::store::forms_in(&crate::store::describe(&state.forms())).unwrap();
        assert_eq!(opened.iter().map(|form| form.0.tree).collect::<Vec<_>>(), state.forms().iter().map(|form| form.0.tree).collect::<Vec<_>>());
        // what is no flower is refused, and what is out of range is brought within it
        let before = state.forms();
        for bad in [json!("orchid"), json!("rose,steep"), json!("rose,1,2,3,4,5"), json!(""), json!("rose\nradius = 900")] {
            assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "bloom": bad } }), || 0.0).is_err(), "{bad} was accepted");
        }
        assert_eq!(state.forms(), before);
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "bloom": "gerbera,900,-90,5,5" } }), || 0.0).unwrap();
        assert_eq!(state.forms()[0].0.tree.bloom, Bloom { flower: Flower::Gerbera, tilt: 90, turn: 270, stem: true, fallen: true });
    }

    #[test]
    fn a_dome_is_glazed_when_asked_and_its_glass_is_told_back() {
        use brickloft_core::glass::{Glass, PANE};
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        // asked for with the dome, it comes glazed in glass's colours, and its glass is in the settings told back
        let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "sphere", "points": [[0.5, 0.5, 0.5]], "radius": 20, "thick": 4, "cut": [0, "inf"], "glass": [12, 20, 2, 3, 8] } }), || 0.0).unwrap());
        assert_eq!(state.spec.glass, Some(Glass { width: 12, height: 20, post: 2, rail: 3, corners: 8, ..Glass::USUAL }));
        assert_eq!((added["forms"][0]["settings"]["glass"].as_str(), state.paint.mode, state.paint.colours.clone()), (Some("12,20,2,3,8,blocks,0,plain,any,8,1,6,2,1,random,along"), Mode::Pattern, crate::paint::palette("glass")));
        // a dome of radius 20 is too small for octagons, and the windows it has are told back
        assert_eq!(added["forms"][0]["glass_corners_used"].as_i64(), Some(6));
        // its panes are as clear as their colour's alpha, told back as #rrggbbaa, and drawn seen through in their colour
        let pane = crate::paint::palette("glass")[PANE as usize];
        assert_eq!((pane[3], added["forms"][0]["colour"]["colours"][1].as_str()), (crate::paint::PANE_ALPHA, Some(hex_of(&pane).as_str())));
        assert!(hex_of(&pane).ends_with("33"));
        assert!(state.built.shades.contains(&PANE) && state.built.shades.len() == state.built.bricks.len());
        let waters = state.waters();
        let drawn: Vec<Option<crate::paint::Rgba>> = state.painted().iter().map(|b| crate::state::seen_through(&waters, b.1, b.2)).collect();
        assert!(state.built.shades.iter().zip(&drawn).all(|(s, d)| (*s == PANE) == d.is_some()), "a pane drawn solid, or a frame seen through");
        assert!(drawn.iter().flatten().all(|d| *d == [pane[0], pane[1], pane[2], crate::paint::drawn_alpha(crate::paint::PANE_ALPHA)]));
        // given more alpha, the panes are written to the game as less clear glass
        apply(&mut state, "update_form", &json!({ "index": 0, "colour": { "colours": ["#3d3d40", "#eae0d6cc"] } }), || 0.0).unwrap();
        assert_eq!(state.paint.colours[PANE as usize][3], 0xcc);
        // (and back in glass's own colours, which the glass taken off below takes with it)
        let own: Vec<String> = crate::paint::palette("glass").iter().map(hex_of).collect();
        apply(&mut state, "update_form", &json!({ "index": 0, "colour": { "colours": own } }), || 0.0).unwrap();
        // a glass with the transparency it once had, a sixth number, is refused
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [16, 16, 2, 2, 6, 80] } }), || 0.0).is_err());
        // the first few values alone, the rest as glass starts out
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [24] } }), || 0.0).unwrap();
        assert_eq!(state.forms()[0].0.glass, Some(Glass { width: 24, ..Glass::USUAL }));
        // a glass box's solid floor, the seventh value, 1 or 0
        let floored = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [16, 16, 2, 2, 6, "blocks", 1] } }), || 0.0).unwrap());
        assert_eq!((state.forms()[0].0.glass, floored["forms"][0]["settings"]["glass"].as_str()), (Some(Glass { floor: true, ..Glass::USUAL }), Some("16,16,2,2,6,blocks,1,plain,any,8,1,6,2,1,random,along")));
        // taken off, it is the plain dome in the plain colour
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": "none" } }), || 0.0).unwrap();
        assert_eq!((state.forms()[0].0.glass, state.forms()[0].1.mode), (None, Mode::Solid));
        assert!(state.built.shades.is_empty());
        // and a value that is not a number is refused, with nothing changed
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": ["clear"] } }), || 0.0).is_err());
        assert_eq!(state.forms()[0].0.glass, None);
    }

    /// Stained glass over MCP: a round window given stained glass comes in
    /// stained glass's colours and tells the subject it drew; a picture
    /// asked for on a window too small for one is set to geometric, with the
    /// reason told back, which goes once the window is made larger; plain
    /// glass again brings plain glass's colours; and a spline that cannot be
    /// glazed has its glass taken off, says why, and is in the plain colour.
    #[test]
    fn stained_glass_is_told_back_with_its_fallback() {
        use brickloft_core::glass::{Kind, Subject};
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "circle", "points": [[0.5, 0.5, 8.5]], "radius": 8, "depth": 3, "fill": true, "plane": 1, "glass": [16, 16, 2, 2, 6, "blocks", 0, "stained", "floral"] } }), || 0.0).unwrap());
        let glass = state.spec.glass.unwrap();
        assert_eq!((glass.kind, glass.subject), (Kind::Stained, Subject::Geometric));
        let why = added["forms"][0]["glass_set_because"].as_str().unwrap_or_default();
        assert!(why.contains("24") && why.contains("Geometric"), "{}", added["forms"][0]);
        assert_eq!(added["forms"][0]["glass_subject_used"].as_str(), Some("geometric"));
        assert_eq!(state.paint.colours, crate::paint::palette("stained glass"));
        // made larger, the reason goes, and the subject stays as it was set
        let grown = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "radius": 20 } }), || 0.0).unwrap());
        assert!(grown["forms"][0]["glass_set_because"].is_null(), "{}", grown["forms"][0]);
        assert_eq!(grown["forms"][0]["glass_subject_used"].as_str(), Some("geometric"));
        // asked again for a picture, the larger window draws it
        let pictured = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [16, 16, 2, 2, 6, "blocks", 0, "stained", "floral"] } }), || 0.0).unwrap());
        assert_eq!((pictured["forms"][0]["glass_subject_used"].as_str(), pictured["forms"][0]["glass_set_because"].is_null()), (Some("floral"), true));
        assert!(state.built.shades.iter().collect::<std::collections::HashSet<_>>().len() >= 5);
        // a greenhouse in stripes across its curve, and asked for diagonal stripes, along it, with the reason told back
        let green = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "arch round", "points": [[-20.5, 0.5, 0.5], [20.5, 0.5, 0.5]], "thick": 4, "depth": 40, "glass": [16, 16, 2, 2, 6, "blocks", 0, "stained", "geometric", 8, 1, 6, 2, 1, "striped", "across"] } }), || 0.0).unwrap());
        assert_eq!((green["forms"][0]["glass_pattern_used"].as_str(), green["forms"][0]["glass_set_because"].is_null()), (Some("striped"), true));
        let slanted = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [16, 16, 2, 2, 6, "blocks", 0, "stained", "geometric", 8, 1, 6, 2, 1, "striped", "diagonal"] } }), || 0.0).unwrap());
        assert!(slanted["forms"][0]["glass_set_because"].as_str().is_some_and(|why| why.contains("Along")), "{}", slanted["forms"][0]);
        assert_eq!(state.spec.glass.map(|g| g.direction), Some(brickloft_core::glass::Direction::Along));
        // plain again, in plain glass's colours
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": [16, 16, 2, 2, 6, "blocks", 0, "plain"] } }), || 0.0).unwrap();
        assert_eq!(state.paint.colours, crate::paint::palette("glass"));
        // a spline out of its plane cannot be glazed: its glass is taken off, it is said why, and it is in the plain colour
        let tilted = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "spline", "points": [[-20.5, 0.5, 0.5], [0.5, 4.5, 0.5], [20.5, 0.5, 9.5]], "thick": 3, "depth": 10, "glass": [16] } }), || 0.0).unwrap());
        assert!(tilted["forms"][0]["glass_set_because"].as_str().is_some_and(|why| why.contains("one plane")), "{}", tilted["forms"][0]);
        assert_eq!((state.spec.glass, state.paint.mode), (None, Mode::Solid));
    }

    /// The fallbacks of 2026-11-20 over MCP, said as `glass_set_because`
    /// and set: a ring given glass is filled, and a frame of poles, not
    /// built yet, is blocks, with the save field still read.
    /// A curved band given just `stained` over MCP starts as the panel
    /// starts one, Geometric, Striped, Along; a round window and a band
    /// whose subject is named keep what they are given.
    #[test]
    fn a_band_made_stained_over_mcp_starts_striped_along_its_curve() {
        use brickloft_core::glass::{Direction, Pattern, Subject};
        let mut state = State::new();
        let green = json!({ "form": "arch round", "points": [[-20.5, 0.5, 0.5], [20.5, 0.5, 0.5]], "thick": 4, "depth": 40 });
        let mut settings = green.clone();
        settings["glass"] = json!([16, 16, 2, 2, 6, "blocks", 0, "stained"]);
        apply(&mut state, "add_form", &json!({ "settings": settings }), || 0.0).unwrap();
        let glass = state.spec.glass.unwrap();
        assert_eq!((glass.subject, glass.pattern, glass.direction), (Subject::Geometric, Pattern::Striped, Direction::Along));
        // plain, then made stained by update_form: the same
        let mut plain = green.clone();
        plain["glass"] = json!("16");
        apply(&mut state, "add_form", &json!({ "settings": plain }), || 0.0).unwrap();
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "glass": "16,16,2,2,6,blocks,0,stained" } }), || 0.0).unwrap();
        let glass = state.spec.glass.unwrap();
        assert_eq!((glass.subject, glass.pattern), (Subject::Geometric, Pattern::Striped));
        // a subject named is kept
        let mut named = green;
        named["glass"] = json!([16, 16, 2, 2, 6, "blocks", 0, "stained", "any"]);
        apply(&mut state, "add_form", &json!({ "settings": named }), || 0.0).unwrap();
        assert_eq!(state.spec.glass.map(|g| g.subject), Some(Subject::Any));
        // a round window is no band, and starts as stained glass does
        apply(&mut state, "add_form", &json!({ "settings": { "form": "circle", "points": [[0.5, 0.5, 20.5]], "radius": 20, "depth": 3, "fill": true, "plane": 1, "glass": [16, 16, 2, 2, 6, "blocks", 0, "stained"] } }), || 0.0).unwrap();
        assert_eq!(state.spec.glass.map(|g| (g.subject, g.pattern)), Some((Subject::Any, Pattern::Random)));
    }

    /// The user, 2026-11-20: "To make shores and beds have plates, the
    /// minimum river width may be increased." A River width under the
    /// narrowest a plated style builds, asked for over MCP, is set to it
    /// and said why, as `river_set_because`; in Blades it is kept.
    #[test]
    fn a_plated_landscapes_river_too_narrow_is_set_to_a_stud_and_says_why() {
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let made = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape" } }), || 0.0).unwrap());
        let mut line: Vec<String> = made["forms"][0]["settings"]["grass"].as_str().unwrap().split(',').map(str::to_string).collect();
        // (River width is the sixteenth number of the line, and the style its last word)
        line[15] = "50".into();
        let blades = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "grass": line.join(",") } }), || 0.0).unwrap());
        assert_eq!((state.spec.grass.river, blades["forms"][0]["river_set_because"].is_null()), (50, true), "{}", blades["forms"][0]);
        let last = line.len() - 1;
        line[last] = "plates".into();
        let plates = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "grass": line.join(",") } }), || 0.0).unwrap());
        assert_eq!(state.spec.grass.river, brickloft_core::grass::PLATE_RIVER);
        assert!(plates["forms"][0]["river_set_because"].as_str().is_some_and(|why| why.contains("50%") && why.contains("150%")), "{}", plates["forms"][0]);
    }

    #[test]
    fn a_glazed_ring_and_a_frame_of_poles_fall_back_and_say_why() {
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let ring = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "circle", "points": [[0.5, 0.5, 20.5]], "radius": 20, "depth": 3, "fill": false, "plane": 1, "glass": [16, 16, 2, 2, 6, "poles"] } }), || 0.0).unwrap());
        let why = ring["forms"][0]["glass_set_because"].as_str().unwrap_or_default();
        assert!(why.contains("ring") && why.contains("poles"), "{}", ring["forms"][0]);
        assert_eq!(ring["forms"][0]["settings"]["fill"].as_str(), Some("true"), "{}", ring["forms"][0]["settings"]);
        assert!(state.spec.fill && state.spec.glass.is_some_and(|g| g.bars == brickloft_core::glass::Bars::Blocks));
    }

    #[test]
    fn an_arch_is_built_as_hedge_when_asked_and_stays_hedge_through_undo_copy_and_save() {
        use brickloft_core::tree::{Kind, Tree};
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let feet = json!([[-29.5, 0.5, 0.5], [30.5, 0.5, 0.5]]);
        // asked for with the arch, it comes as hedge in a hedge's colours, with the hedge's own settings beside it
        let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "arch pointed", "points": feet, "thick": 10, "depth": 12, "hedge": true, "tree": "hedge,3,80,5,40,1" } }), || 0.0).unwrap());
        assert!(state.spec.hedge && state.spec.hedged());
        assert_eq!(state.spec.tree, Tree { seed: 3, fullness: 80, bend: 40, extras: true, ..Tree::of(Kind::Hedge) });
        assert_eq!((added["forms"][0]["settings"]["hedge"].as_str(), state.paint.mode, state.paint.colours.as_slice()), (Some("true"), Mode::Pattern, crate::paint::palette("hedge").as_slice()));
        let hedge = state.built.bricks.len();
        assert!(hedge > 2000 && state.built.shades.len() == hedge, "{hedge} bricks");
        // taken off, it is the plain arch; put back on a plain arch, it is hedge in a hedge's colours again
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "hedge": false }, "colour": { "mode": "one", "colours": ["#808080"] } }), || 0.0).unwrap();
        assert!(!state.forms()[0].0.hedge && state.built.bricks.len() < 400, "{} bricks", state.built.bricks.len());
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "hedge": true } }), || 0.0).unwrap();
        assert_eq!((state.built.bricks.len(), state.forms()[0].1.colours.as_slice()), (hedge, crate::paint::palette("hedge").as_slice()));
        // one step back is the plain arch, and forward again the hedge
        assert!(state.undo() && !state.forms()[0].0.hedge);
        assert!(state.redo() && state.forms()[0].0.hedge);
        // copied and pasted, and saved and opened, both are hedge
        let (_, copied) = state.copied();
        state.paste(copied);
        assert_eq!(state.forms().iter().filter(|form| form.0.hedged()).count(), 2);
        let opened = crate::store::forms_in(&crate::store::describe(&state.forms())).unwrap();
        assert_eq!(opened.iter().map(|form| (form.0.hedge, form.0.tree)).collect::<Vec<_>>(), state.forms().iter().map(|form| (form.0.hedge, form.0.tree)).collect::<Vec<_>>());
        // what is neither true nor false is refused
        for bad in [json!("yes"), json!(1), json!("true\nradius = 900"), json!("")] {
            assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "hedge": bad } }), || 0.0).is_err(), "{bad} was accepted");
        }
    }

    /// Phase 8's kinds and their settings over MCP: a quiver tree, a troop
    /// of porcini and a vine on a post are added, told back in the workspace,
    /// and read from a save as they were sent; how fungi stand, a setting
    /// taken out, is refused with what to send.
    #[test]
    fn phase_8s_plants_go_there_and_back_over_mcp() {
        use brickloft_core::tree::{Climb, Kind, Tree};
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let cases = [
            (json!({ "form": "tree", "tree": "aloe,4", "trunk": 70, "rise": 40, "radius": 18 }), "trunk", "70", Tree { seed: 4, trunk: 70, ..Tree::of(Kind::Aloe) }),
            (json!({ "form": "tree", "tree": "porcini,2,30,8", "rise": 6, "radius": 3 }), "tree", "porcini,2,30,8,60,0,100,0,0,0,1,80", Tree { seed: 2, fullness: 30, count: 8, ..Tree::of(Kind::Porcini) }),
            (json!({ "form": "tree", "tree": "vine,3", "vine": "post", "rise": 40, "radius": 15 }), "vine", "post", Tree { seed: 3, climb: Climb::Post, ..Tree::of(Kind::Vine) }),
            (json!({ "form": "tree", "tree": "saguaro", "rise": 60, "radius": 15 }), "tree", "saguaro,1,50,3,10,0,100,0,0,0,1,80", Tree::of(Kind::Saguaro)),
        ];
        for (settings, key, told, tree) in cases {
            let added = said(apply(&mut state, "add_form", &json!({ "settings": settings }), || 0.0).unwrap());
            assert_eq!(state.spec.tree, tree);
            // (the plant just added: a new workspace starts with a form of its own, and the list is not in the order they were added)
            let kind = tree.kind.plant().word;
            let last = added["forms"].as_array().unwrap().iter().find(|f| f["settings"]["form"] == "tree" && f["settings"]["tree"].as_str().is_some_and(|t| t.split(',').next() == Some(kind) && t.split(',').nth(1) == Some(&tree.seed.to_string()))).unwrap();
            assert_eq!(last["settings"][key], told, "{}", last["settings"]);
            assert!(state.built.bricks.len() > 50, "{key}: {} bricks", state.built.bricks.len());
        }
        let opened = crate::store::forms_in(&crate::store::describe(&state.forms())).unwrap();
        assert_eq!(opened.iter().map(|form| form.0.tree).collect::<Vec<_>>(), state.forms().iter().map(|form| form.0.tree).collect::<Vec<_>>());
        let ring = state.forms().iter().position(|form| form.0.tree.kind == Kind::Porcini).unwrap();
        let refused = apply(&mut state, "update_form", &json!({ "index": ring, "settings": { "fungus": "ring" } }), || 0.0).unwrap_err();
        assert!(refused.contains("taken out") && refused.contains("count"), "{refused}");
        // a kind taken out (2026-11-19) is refused, naming the kind to send instead
        for (old, now) in [(json!("mushroom,3"), "porcini"), (json!(["morel", 2]), "chanterelle"), (json!("echeveria,4"), "aloe")] {
            let refused = apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": old } }), || 0.0).unwrap_err();
            assert!(refused.contains("taken out") && refused.contains(&format!("`{now}`")), "{refused}");
        }
    }

    #[test]
    fn a_tree_is_added_by_its_kind_alone_at_its_usual_size_and_in_its_own_colours() {
        use brickloft_core::tree::{Kind, Tree};
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        // by its kind and seed alone: the usual size, and not a form's usual radius of 8
        let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "tree", "tree": "palm,3" } }), || 0.0).unwrap());
        let (height, spread) = Tree::usual_size(Kind::Palm);
        assert_eq!((state.spec.form, state.spec.tree.kind, state.spec.tree.seed), (brickloft_core::spec::Form::Tree, Kind::Palm, 3));
        assert_eq!((state.spec.rise, state.spec.radius), (Some(height), spread));
        assert_eq!(state.spec.tree, Tree { seed: 3, ..Tree::of(Kind::Palm) }, "the settings not given are not the kind's own");
        assert!(state.built.bricks.len() > 5000 && state.built.shades.len() == state.built.bricks.len(), "{} bricks", state.built.bricks.len());
        // in the palm's colours, as the pattern has them, and told so
        assert_eq!((state.paint.mode, state.paint.colours.as_slice()), (Mode::Pattern, crate::paint::palette("palm").as_slice()));
        assert_eq!(added["forms"][0]["colour"]["mode"], "pattern");
        assert_eq!(added["forms"][0]["settings"]["tree"], "palm,3,60,20,45,0,100,0,0,0,1,80");
        // every brick is painted the colour of its part: trunk and leaves both
        let painted = state.painted();
        let of = |n: usize| painted.iter().filter(|b| b.2 == 0 && b.1 == Some(crate::paint::palette("palm")[n])).count();
        assert!(of(0) > 100 && of(1) > 1000, "{} of trunk, {} of leaves", of(0), of(1));
        // a size and a list of settings are taken as given, and a form changed into a tree comes in the tree's colours
        let small = said(apply(&mut state, "update_form", &json!({ "index": 1, "settings": { "form": "tree", "tree": ["oak", 7, 80, 3, 20, 0], "radius": 20, "rise": 36, "points": [[0.5, 0.5, 0.5]] } }), || 0.0).unwrap());
        assert_eq!(small["forms"][1]["settings"]["tree"], "oak,7,80,3,20,0,100,0,0,0,1,80");
        assert_eq!(small["forms"][1]["colour"]["mode"], "pattern");
        assert_eq!(small["forms"][1]["box_in_grid"]["size"][2].as_f64().map(|v| v <= 37.0 && v > 28.0), Some(true), "{}", small["forms"][1]["box_in_grid"]);
        // what is not a tree is refused, and what is out of range is brought within it
        for bad in [json!("bamboo"), json!("oak,minus one"), json!("oak,1,2,3,4,5,6,7,8,9,10,11,12"), json!(""), json!("pine\nradius = 900")] {
            assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "tree": bad } }), || 0.0).is_err(), "{bad} was accepted");
        }
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "tree": "pine,1,5000,-3,999,7", "radius": 12, "rise": 30 } }), || 0.0).unwrap();
        assert_eq!(state.forms()[0].0.tree, Tree { fullness: 100, count: 4, bend: 100, extras: true, ..Tree::of(Kind::Pine) });
        // a tree too large to build is refused, and the workspace is as it was
        let before = state.forms();
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "radius": 990, "rise": 990 } }), || 0.0).is_err());
        assert_eq!(state.forms(), before);
        // a bush and a flower are kinds of the same form, each at its own size and in its own colours
        for (kind, name) in brickloft_core::tree::KINDS {
            apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "arch round", "points": [[0.5, 0.5, 0.5], [9.5, 0.5, 0.5]], "radius": 8, "rise": "natural" } }), || 0.0).unwrap();
            apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "tree", "tree": name, "radius": Tree::usual_size(kind).1 / 2.0, "rise": Tree::usual_size(kind).0 / 2.0, "points": [[0.5, 0.5, 0.5]] } }), || 0.0).unwrap_or_else(|e| panic!("{name}: {e}"));
            let (spec, paint, _) = &state.forms()[0];
            assert_eq!((spec.form, spec.tree, paint.colours.as_slice()), (brickloft_core::spec::Form::Tree, Tree::of(kind), crate::paint::palette(name).as_slice()), "{name}");
        }
        // a plant made an arch again goes back to the plain colour, as the panel's Form list leaves it
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "arch round", "points": [[0.5, 0.5, 0.5], [9.5, 0.5, 0.5]], "radius": 8, "rise": "natural" } }), || 0.0).unwrap();
        assert_eq!(state.forms()[0].1, Paint::default());
    }

    #[test]
    fn forms_are_told_where_they_are_and_how_far_apart() {
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        // two balls of radius 5.5, 30 apart along x, the second on a grid turned a quarter turn about z
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "sphere", "points": [[0.5, 0.5, 0.5]], "radius": 5.5, "fill": true }, "place": [0, 0, 0] }), || 0.0).unwrap();
        let both = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "sphere", "points": [[0.5, 0.5, 0.5]], "radius": 5.5, "fill": true }, "place": [30, 0, 0] }), || 0.0).unwrap());
        let (near, far) = (&both["forms"][1], &both["forms"][0]);
        assert_eq!(near["box_in_grid"], json!({ "low": [-5.0, -5.0, -5.0], "high": [6.0, 6.0, 6.0], "size": [11.0, 11.0, 11.0] }));
        assert_eq!(far["box_in_world"]["centre"], json!([30.5, 0.5, 0.5]));
        let apart = said(apply(&mut state, "measure_between", &json!({ "from": 1, "to": 0 }), || 0.0).unwrap());
        assert_eq!(apart["centre_to_centre_in_world"], json!([30.0, 0.0, 0.0]));
        assert_eq!(apart["distance_between_centres"], 30.0);
        // 19 of air between them along x; along y and z they overlap by their whole width
        assert_eq!(apart["gap_between_boxes_in_their_grid"], json!([19.0, -11.0, -11.0]));
        // on a grid of its own, a quarter turn about z: x in the grid is y in the world
        let turned = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "on_grid": 5, "grid_degrees": [0, 0, 90] } }), || 0.0).unwrap());
        assert_eq!(turned["forms"][0]["box_in_world"]["centre"], json!([-0.5, 30.5, 0.5]));
        let apart = said(apply(&mut state, "measure_between", &json!({ "from": 1, "to": 0 }), || 0.0).unwrap());
        assert_eq!((apart["on_the_same_grid"].clone(), apart["gap_between_boxes_in_their_grid"].clone()), (json!(false), Value::Null));
        assert!(apply(&mut state, "measure_between", &json!({ "from": 0, "to": 9 }), || 0.0).is_err());
    }

    #[test]
    fn the_camera_is_asked_about_and_sent_on_a_flight() {
        let mut state = State::new();
        state.camera_at = ([10.0, -20.0, 5.0], [0.0, 1.0, 0.0]);
        let now: Value = serde_json::from_str(&apply(&mut state, "get_camera", &json!({}), || 0.0).unwrap()).unwrap();
        assert_eq!((now["position"].clone(), now["heading_degrees"].clone(), now["tilt_degrees"].clone()), (json!([10.0, -20.0, 5.0]), json!(90.0), json!(0.0)));
        let before = state.forms();
        apply(&mut state, "move_camera", &json!({ "path": [{ "position": [0, -40, 20], "look_at": [0, 0, 5], "seconds": 2 }, { "position": [40, 0, 20], "look_at": [0, 0, 5] }] }), || 0.0).unwrap();
        assert_eq!(state.flight.len(), 2);
        assert_eq!(state.flight[0], Leg { to: [0.0, -40.0, 20.0], look_at: [0.0, 0.0, 5.0], seconds: 2.0 });
        assert_eq!(state.flight[1].seconds, 0.0, "a leg given no time is a jump");
        assert_eq!(state.forms(), before, "moving the camera changed a form");
        for bad in [json!({}), json!({ "path": [] }), json!({ "path": [{ "position": [0, 0], "look_at": [0, 0, 0] }] }), json!({ "path": [{ "position": [1e9, 0, 0], "look_at": [0, 0, 0] }] }), json!({ "path": [{ "position": [0, 0, 0], "look_at": [0, 0, 1], "seconds": 9999 }] }), json!({ "path": vec![json!({ "position": [0, 0, 0], "look_at": [0, 0, 1] }); 40] })] {
            assert!(apply(&mut state, "move_camera", &bad, || 0.0).is_err(), "{bad} was accepted");
        }
        assert_eq!(state.flight.len(), 2, "a flight that was refused replaced the one being flown");
    }

    #[test]
    fn what_is_drawn_over_the_bricks_is_switched_on_and_off() {
        let mut state = State::new();
        let said: Value = serde_json::from_str(&apply(&mut state, "set_view", &json!({ "rulers": false, "dots": false, "floor_below": 12 }), || 0.0).unwrap()).unwrap();
        assert_eq!((state.show_ruler, state.show_dots, state.show_rings, state.show_arrows, state.floor_gap), (false, false, true, true, 12.0));
        assert_eq!(said["rings"], true);
        // a mistake anywhere in it, and none of it is done
        assert!(apply(&mut state, "set_view", &json!({ "rulers": true, "floor_below": 900 }), || 0.0).is_err());
        assert!(apply(&mut state, "set_view", &json!({ "rings": "no" }), || 0.0).is_err());
        assert_eq!((state.show_ruler, state.show_rings), (false, true));
        // the brick bar's search, as the player types it; left as it is when not given
        let said: Value = serde_json::from_str(&apply(&mut state, "set_view", &json!({ "brick_search": "oct" }), || 0.0).unwrap()).unwrap();
        assert_eq!((state.brick_search.as_str(), &said["brick_search"]), ("oct", &json!("oct")));
        apply(&mut state, "set_view", &json!({ "dots": true }), || 0.0).unwrap();
        assert_eq!(state.brick_search, "oct");
        assert!(apply(&mut state, "set_view", &json!({ "brick_search": 3 }), || 0.0).is_err());
    }

    #[test]
    fn one_dot_of_a_form_is_moved_added_and_taken_off() {
        let mut state = State::new(); // an arch: two feet
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let before = state.spec.points.clone();
        let moved = said(apply(&mut state, "move_point", &json!({ "index": 0, "point": 1, "to": [12.5, 0.5, 0.5] }), || 0.0).unwrap());
        assert_eq!(moved["forms"][0]["points"][1], json!([12.5, 0.5, 0.5]));
        assert_eq!((state.spec.points[0], state.spec.points[1]), (before[0], DVec3::new(12.5, 0.5, 0.5)), "the other foot moved too");
        // An arch takes no added point, nor does any form but grass: each
        // tool says so and leaves the workspace as it was.
        let now = state.forms();
        for (tool, arguments) in [
            ("add_pull_point", json!({ "index": 0, "at": [2.5, 0.5, 8.5], "pulled_by": [0, 0, 3] })),
            ("move_pull_point", json!({ "index": 0, "added_point": 0, "pulled_by": [0, 0, 6] })),
            ("remove_pull_point", json!({ "index": 0, "added_point": 0 })),
        ] {
            let refused = apply(&mut state, tool, &arguments, || 0.0).unwrap_err();
            assert!(refused.starts_with("only a lawn"), "{tool}: {refused}");
            assert_eq!(state.forms(), now, "{tool} changed the workspace");
        }
        // On a lawn they are the touches of its brush: one added, made to push further, and taken off.
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "landscape" } }), || 0.0).unwrap();
        let foot = state.spec.points[0];
        let touched = said(apply(&mut state, "add_pull_point", &json!({ "index": 0, "at": foot.to_array(), "pulled_by": [12, 0, 3], "reach": 6 }), || 0.0).unwrap());
        assert_eq!(touched["forms"][0]["added_points"], json!([{ "at": rounded(foot), "pulled_by": [12.0, 0.0, 3.0] }]));
        assert_eq!(state.spec.pull_reach, 6.0);
        let high = state.built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap();
        apply(&mut state, "move_pull_point", &json!({ "index": 0, "added_point": 0, "pulled_by": [12, 0, 9] }), || 0.0).unwrap();
        assert!(state.built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap() > high, "pushing the touch further did not raise the ground");
        apply(&mut state, "remove_pull_point", &json!({ "index": 0, "added_point": 0 }), || 0.0).unwrap();
        assert!(state.spec.pulls.is_empty());
        // each is one step to undo
        assert!(state.undo() && state.spec.pulls.len() == 1);
        let now = state.forms();
        for (tool, bad) in [
            // (a lawn from another form's points has dots round the area they covered, a dozen or so: see `brickloft_core::spec::landscape_area`)
            ("move_point", json!({ "index": 0, "point": 999, "to": [0, 0, 0] })),
            ("move_point", json!({ "index": 0, "point": 0, "to": [0, 0] })),
            ("move_point", json!({ "index": 0, "point": 0, "to": [1e9, 0, 0] })),
            ("move_pull_point", json!({ "index": 0, "added_point": 4, "pulled_by": [0, 0, 1] })),
            ("remove_pull_point", json!({ "index": 0 })),
            ("add_pull_point", json!({ "index": 0, "at": [0, 0, 0], "pulled_by": [0, 0, 1], "reach": 0 })),
        ] {
            assert!(apply(&mut state, tool, &bad, || 0.0).is_err(), "{tool} took {bad}");
            assert_eq!(state.forms(), now, "{tool} with {bad} changed the workspace");
        }
    }

    /// A landscape added at one point is the lawn the editor starts, four
    /// dots 144 by 96 round it (its edge square, as MCP's lawn starts: see `state::lay_lawn`), and an old strip, a line and a reach, the
    /// area it covered. (Read through a save's text before it was laid,
    /// the one point and a form's usual reach were taken for an old strip,
    /// and the lawn was a speck 33 by 17 with 22 dots.)
    #[test]
    fn a_landscape_added_at_one_point_is_the_lawn_the_editor_starts() {
        let mut state = State::new();
        apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape", "points": [[0.5, 0.5, 0.5]] } }), || 0.0).unwrap();
        let p = &state.spec.points;
        let span = |k: usize| p.iter().map(|q| q[k]).fold(f64::MIN, f64::max) - p.iter().map(|q| q[k]).fold(f64::MAX, f64::min);
        assert!(p.len() == 4 && state.spec.closed && state.spec.radius == 0.0 && (span(0), span(1)) == (144.0, 96.0), "{p:?}");
        apply(&mut state, "add_form", &json!({ "settings": { "form": "landscape", "points": [[-30.5, 0.5, 0.5], [0.5, 0.5, 0.5], [30.5, 0.5, 0.5]], "radius": 20, "protrude": false } }), || 0.0).unwrap();
        let p = &state.spec.points;
        let span = |k: usize| p.iter().map(|q| q[k]).fold(f64::MIN, f64::max) - p.iter().map(|q| q[k]).fold(f64::MAX, f64::min);
        assert!(p.len() >= 4 && state.spec.closed && state.spec.radius == 0.0 && (span(0) - 101.0).abs() <= 2.0 && (span(1) - 41.0).abs() <= 2.0, "{p:?}");
    }

    #[test]
    fn a_grids_angle_goes_to_four_numbers_and_back() {
        for turns in [[0.0, 0.0, 0.0], [30.0, 0.0, 0.0], [0.0, 45.0, 0.0], [0.0, 0.0, -120.0], [10.0, 20.0, 30.0]] {
            let grid = grid_from_degrees(turns);
            assert!((grid.iter().map(|v| v * v).sum::<f64>() - 1.0).abs() < 1e-12);
            let back = degrees_from_grid(grid);
            assert!((0..3).all(|k| (back[k] - turns[k]).abs() < 1e-3), "{turns:?} came back as {back:?}");
        }
        // a quarter turn about z takes x to y
        let [x, y, z, w] = grid_from_degrees([0.0, 0.0, 90.0]);
        assert!((x.abs() + y.abs()) < 1e-12 && (z - w).abs() < 1e-12);
    }
    #[test]
    fn a_form_is_joined_to_another_and_its_join_rounded() {
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "cube", "points": [[0, 0, 8]], "radius": 8, "fill": true }, "place": [0, 0, 0] }), || 0.0).unwrap();
        let ball = json!({ "form": "sphere", "points": [[0, 0, 0]], "radius": 9, "fill": true });
        // set half in the cube's corner, it is joined to it by a smooth union, as a form dragged into another is
        let added = said(apply(&mut state, "add_form", &json!({ "settings": ball, "place": [9, 3, 15] }), || 0.0).unwrap());
        assert_eq!(added["forms"][0]["settings"]["blend"], "2");
        // and set apart, it is only two forms in one place, each its own bricks
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "blend": "none" } }), || 0.0).unwrap();
        state.refresh(|| 0.0);
        let own = state.built.bricks.len() + state.others[0].built.bricks.len();
        assert_eq!(state.painted().len(), own);
        // joined, the two are one build with no brick's box in another's, and a blend rounds the join
        let room = |state: &State| state.painted().iter().map(|b| b.0.volume()).sum::<f64>();
        let shares_room = |state: &State| {
            let all = state.painted();
            let unit_box = |b: &crate::state::Painted| ([0, 1, 2].map(|k| 2 * b.0.min[k] + b.3[k]), [0, 1, 2].map(|k| 2 * (b.0.min[k] + b.0.ext[k]) + b.3[k]));
            all.iter().enumerate().any(|(n, a)| all[n + 1..].iter().any(|b| (0..3).all(|k| unit_box(a).0[k] < unit_box(b).1[k] && unit_box(b).0[k] < unit_box(a).1[k])))
        };
        let joined = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "blend": 0 } }), || 0.0).unwrap());
        assert_eq!(joined["forms"][0]["settings"]["blend"], "0");
        state.refresh(|| 0.0);
        assert!(state.joined() && !shares_room(&state));
        let sharp = room(&state);
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "blend": 4 } }), || 0.0).unwrap();
        state.refresh(|| 0.0);
        assert!(!shares_room(&state) && room(&state) > sharp + 20.0, "a blend of 4 added {} microbricks", room(&state) - sharp);
        // a blend past what a join can be fitted with is refused, and changes nothing
        for blend in [json!(6.5), json!(-1), json!("wide"), json!(1e300)] {
            assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "blend": blend } }), || 0.0).is_err(), "{blend} was taken for a blend");
        }
        assert_eq!(state.spec.blend, Some(4.0));
        // and `none` sets the form apart again
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "blend": "none" } }), || 0.0).unwrap();
        assert!(!state.joined());
    }

    #[test]
    fn a_form_is_cut_out_of_another_and_one_joined_half_a_microbrick_off_is_moved() {
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "cube", "points": [[0, 0, 8]], "radius": 8, "fill": true }, "place": [0, 0, 0] }), || 0.0).unwrap();
        let ball = json!({ "form": "sphere", "points": [[0, 0, 0]], "radius": 9, "fill": true, "blend": 0 });
        let room = |state: &State| state.painted().iter().map(|b| b.0.volume()).sum::<f64>();
        let cube = room(&state);
        // joined half a microbrick off along x and z, it is moved by that half, and the two are fitted as one
        let joined = said(apply(&mut state, "add_form", &json!({ "settings": ball, "place": [9.5, 3, 14.5] }), || 0.0).unwrap());
        assert_eq!((joined["forms"][0]["place"].clone(), joined["forms"][0]["settings"]["carve"].as_str()), (json!([10.0, 3.0, 15.0]), Some("false")));
        assert!(room(&state) > cube + 200.0);
        // cut out instead, none of it is built and the cube has lost a corner
        let cut = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "carve": true, "blend": 2 } }), || 0.0).unwrap());
        assert_eq!(cut["forms"][0]["settings"]["carve"], "true");
        assert!(state.painted().iter().all(|b| b.2 == 1) && room(&state) < cube - 200.0, "{} microbricks left of a cube of {cube}", room(&state));
        // and a setting that is no true or false is refused
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "carve": "a little" } }), || 0.0).is_err());
        assert!(state.spec.carve);
    }

    #[test]
    fn a_cube_is_added_resized_and_moved() {
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let low_high = |state: &State| {
            let b = &state.built.bricks;
            ([0, 1, 2].map(|k| b.iter().map(|b| b.min[k]).min().unwrap()), [0, 1, 2].map(|k| b.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap()))
        };
        // named alone, it stands where the editor would put one: 16 each way, on the floor
        let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "cube", "fill": true } }), || 0.0).unwrap());
        assert_eq!(added["forms"][0]["settings"]["form"], "cube");
        assert_eq!((state.spec.form, state.others.len()), (brickloft_core::spec::Form::Cube, 1));
        assert_eq!(low_high(&state), ([-8, -8, 0], [8, 8, 16]));
        // a floor 40 by 30 and 2 deep: half a side of 20, and a stretch along each axis
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "points": [[0, 0, 1]], "radius": 20, "stretch": [1, 0.75, 0.05] } }), || 0.0).unwrap();
        assert_eq!(low_high(&state), ([-20, -15, 0], [20, 15, 2]));
        assert_eq!((state.built.bricks.len(), state.built.error), (1, 0.0));
        // hollow, it is a frame; and a pattern is laid through its 2
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "fill": false, "thick": 3 } }), || 0.0).unwrap();
        assert_eq!((state.built.bricks.len(), state.built.error), (4, 0.0));
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "fill": true, "mosaic": ["planks", 2, 0, 0, 1] } }), || 0.0).unwrap();
        assert!(state.built.bricks.len() > 20 && state.built.bricks.iter().all(|b| (b.min[2], b.ext[2]) == (0, 2)));
        // in the planks' colours, as `add_form` and the panel give a mosaic: in one colour it does not show (it kept its one colour)
        assert_eq!((state.paint.mode, state.paint.colours.as_slice()), (crate::paint::Mode::Pattern, crate::paint::palette("planks").as_slice()));
        // and a change that leaves the mosaic as it was leaves the colours, as do colours of the caller's own
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "mosaic": ["planks", 3, 0, 0, 7] } }), || 0.0).unwrap();
        assert_eq!(state.paint.colours, crate::paint::palette("planks"));
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "mosaic": ["bricks", 2, 0, 0, 1] }, "colour": { "mode": "pattern", "colours": ["#101010", "#f0f0f0"] } }), || 0.0).unwrap();
        assert_eq!(state.paint.colours, vec![[16, 16, 16, 255], [240, 240, 240, 255]]);
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "mosaic": ["planks", 2, 0, 0, 1] } }), || 0.0).unwrap();
        // its one point is its middle
        apply(&mut state, "move_point", &json!({ "index": 0, "point": 0, "to": [10, 0, 1] }), || 0.0).unwrap();
        assert_eq!(low_high(&state), ([-10, -15, 0], [30, 15, 2]));
        // a tube left on by another form is not kept, and what cannot be built is refused
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "tube": true, "mosaic": "none" } }), || 0.0).unwrap();
        assert!(!state.spec.tube && state.built.bricks.len() == 1);
        // (the mosaic taken off, it is back in the plain colour, as the panel's Texture list leaves it)
        assert_eq!(state.paint, Paint::default());
        let now = state.forms();
        for bad in [json!({ "stretch": [1, 1] }), json!({ "stretch": [1e9, 1, 1] }), json!({ "radius": 0 }), json!({ "stretch": ["wide", 1, 1] })] {
            assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": bad }), || 0.0).is_err(), "{bad} was taken");
            assert_eq!(state.forms(), now, "{bad} changed the workspace");
        }
    }

    #[test]
    fn a_bookcase_is_added_by_its_form_alone_and_resized_and_refilled() {
        use brickloft_core::furniture::{Furniture, Kind};
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let low_high = |state: &State| {
            let b = &state.built.bricks;
            ([0, 1, 2].map(|k| b.iter().map(|b| b.min[k]).min().unwrap()), [0, 1, 2].map(|k| b.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap()))
        };
        let books = |state: &State| state.built.shades.iter().filter(|s| **s >= brickloft_core::furniture::FIRST_BOOK).count();
        // named alone, it is the bookcase the editor starts: its usual size, on the floor, in its own colours
        let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture" } }), || 0.0).unwrap());
        assert_eq!((added["forms"][0]["settings"]["form"].as_str(), added["forms"][0]["settings"]["furniture"].as_str()), (Some("furniture"), Some("bookcase,1,2,0,11,34,3,1,1,85,0,0,0,0,1,32,0")));
        assert_eq!((state.spec.form, state.spec.furniture, state.others.len()), (brickloft_core::spec::Form::Furniture, Furniture::of(Kind::Bookcase), 1));
        assert_eq!(low_high(&state), ([-18, -5, 0], [18, 5, 60]));
        assert_eq!((state.paint.mode, state.paint.colours.as_slice()), (Mode::Pattern, crate::paint::palette("bookcase").as_slice()));
        assert!(state.built.error == 0.0 && state.built.shades.len() == state.built.bricks.len() && books(&state) > 40);
        // resized as a cube is, by half a side and a stretch, and its settings given as a list: 80 by 8 by 48, bare
        let wide = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": ["bookcase", 7, 1, 4, 9, 0, 0, 0, 0, 0], "radius": 4, "stretch": [10, 1, 6], "points": [[0, 0, 24]] } }), || 0.0).unwrap());
        assert_eq!(wide["forms"][0]["settings"]["furniture"], "bookcase,7,1,4,9,0,0,0,0,0,0,0,0,0,1,32,0");
        assert_eq!(low_high(&state), ([-40, -4, 0], [40, 4, 48]));
        // two sides, a top, a bottom and four shelves, each one brick
        assert_eq!((state.built.bricks.len(), books(&state), state.built.error), (8, 0, 0.0));
        assert_eq!(state.paint.colours.as_slice(), crate::paint::palette("bookcase").as_slice(), "update_form recoloured a form it was not asked to");
        // filled, by the kind and the settings up to the one wanted; the same seed is the same books, and another seed others
        let fill = json!({ "index": 0, "settings": { "furniture": "bookcase,7,1,4,9,0,0,0,0,100" } });
        apply(&mut state, "update_form", &fill, || 0.0).unwrap();
        let first = state.built.bricks.clone();
        assert!(books(&state) > 150, "{} books", books(&state));
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": "bookcase,8,1,4,9,0,0,0,0,100" } }), || 0.0).unwrap();
        assert!(state.built.bricks != first);
        apply(&mut state, "update_form", &fill, || 0.0).unwrap();
        assert_eq!(state.built.bricks, first);
        // the kind alone is the kind as it starts, and the first few settings leave the rest its own
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": "bookcase,3,4" } }), || 0.0).unwrap();
        assert_eq!(state.forms()[0].0.furniture, Furniture { seed: 3, board: 4, ..Furniture::of(Kind::Bookcase) });
        // what is out of range is brought within it, and what is no furniture is refused, leaving the workspace as it was
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": "bookcase,1,99,999,1,2,99,5,5,500" } }), || 0.0).unwrap();
        assert_eq!(state.forms()[0].0.furniture, Furniture { kind: Kind::Bookcase, seed: 1, board: 8, shelves: 60, spacing: 3, bay: 4, plinth: 20, back: true, moulding: true, books: 100, ..brickloft_core::furniture::Furniture::of(brickloft_core::furniture::Kind::Bookcase) });
        let now = state.forms();
        for bad in [json!({ "furniture": "wardrobe" }), json!({ "furniture": "bookcase,-1" }), json!({ "furniture": "bookcase,1,thick" }), json!({ "furniture": "bookcase,1,2,0,11,34,3,1,1,85,modern" }), json!({ "furniture": "bookcase", "radius": 1000 }), json!({ "furniture": "bookcase,1,1,0,3,4,0,1,0,100", "radius": 500, "stretch": [2, 0.05, 2] })] {
            assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": bad }), || 0.0).is_err(), "{bad} was taken");
            assert_eq!(state.forms(), now, "{bad} changed the workspace");
        }
        // a form changed into furniture comes in the furniture's colours, and keeps the colours asked for with the change
        apply(&mut state, "update_form", &json!({ "index": 1, "settings": { "form": "furniture", "radius": 5, "stretch": [2, 1, 3], "points": [[0, 0, 15]] } }), || 0.0).unwrap();
        let (spec, paint, _) = &state.forms()[1];
        assert_eq!((spec.form, paint.mode, paint.colours.as_slice()), (brickloft_core::spec::Form::Furniture, Mode::Pattern, crate::paint::palette("bookcase").as_slice()));
        apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture", "furniture": "bookcase,2" }, "colour": { "mode": "pattern", "colours": ["#ffffff", "#dddddd", "#ff0000", "#00ff00", "#0000ff"] } }), || 0.0).unwrap();
        assert_eq!(state.paint.colours.len(), 5);
    }

    #[test]
    fn a_bench_asked_for_bevelled_cushions_without_ramps_is_set_flat_and_says_why() {
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        // (a cushioned bench, bevelled, two cushions long)
        let bench = json!({ "settings": { "form": "furniture", "furniture": "bench,1,2,0,11,34,3,1,1,85,0,0,2,0,1,32,1", "radius": 5, "stretch": [6.8, 1, 1.1] } });
        let added = said(apply(&mut state, "add_form", &bench, || 0.0).unwrap());
        assert!(state.spec.furniture.bevel && added["forms"][0]["order_set_because"].is_null());
        assert!(state.built.bricks.iter().any(|b| b.mask != brickloft_core::shapes::CUBE), "no bevel");
        // without ramps and corner pieces it cannot be bevelled: set flat, and told why (the user's rule, 2026-11-19)
        let flat = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "wedges": false } }), || 0.0).unwrap());
        assert!(!state.spec.furniture.bevel && flat["forms"][0]["settings"]["furniture"].as_str().unwrap().ends_with(",32,0"), "{}", flat["forms"][0]["settings"]);
        assert!(flat["forms"][0]["order_set_because"].as_str().is_some_and(|why| why.contains("ramps")), "{}", flat["forms"][0]);
        // with them back the reason goes, and the bevel can be ticked again
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "wedges": true, "furniture": "bench,1,2,0,11,34,3,1,1,85,0,0,2,0,1,32,1" } }), || 0.0).unwrap();
        assert!(state.spec.furniture.bevel && state.fallback_note().is_none());
    }

    #[test]
    fn every_kind_of_furniture_is_added_by_its_name_and_changed_by_its_settings() {
        use brickloft_core::furniture::{Furniture, KINDS};
        let mut state = State::new();
        let said = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        for (kind, name) in KINDS {
            // named alone, it is the kind as the editor starts it: its usual size, on the floor, in the colours its seed picks
            let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture", "furniture": name } }), || 0.0).unwrap_or_else(|e| panic!("{name}: {e}")));
            let [w, d, h] = Furniture::usual_size(kind).map(|v| v as i32);
            assert_eq!((state.spec.form, state.spec.furniture), (brickloft_core::spec::Form::Furniture, Furniture::of(kind)), "{name}");
            let b = &state.built.bricks;
            let (low, high) = ([0, 1, 2].map(|k| b.iter().map(|b| b.min[k]).min().unwrap()), [0, 1, 2].map(|k| b.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap()));
            // (on the floor, or for what hangs with its top where its box's is)
            assert!((low[2] == 0 || high[2] == h) && (0..3).all(|k| high[k] - low[k] <= [w, d, h][k]) && high[2] - low[2] >= h / 2, "{name}: from {low:?} to {high:?}");
            assert_eq!((state.paint.mode, state.paint.colours.as_slice()), (Mode::Pattern, crate::paint::furniture_paint(&state.spec.furniture).as_slice()), "{name}");
            assert!(state.built.shades.len() == state.built.bricks.len() && added["forms"][0]["settings"]["furniture"].as_str().unwrap().starts_with(name), "{name}");
            // its seed and its own settings are the values after the bookcase's ten, and are read back as they were sent
            let sent = json!([name, 5, 2, 0, 11, 34, 3, 1, 1, 40, 2, 3, 1, 1, 0, 12, 1]);
            let before = (state.built.bricks.clone(), state.built.shades.clone());
            let changed = said(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": sent } }), || 0.0).unwrap_or_else(|e| panic!("{name}: {e}")));
            assert_eq!(state.forms()[0].0.furniture, Furniture { seed: 5, books: 40, count: 2, choice: 3, second: 1, extra: true, shine: false, span: 12, bevel: true, ..Furniture::of(kind) }, "{name}");
            assert_eq!(changed["forms"][0]["settings"]["furniture"], format!("{name},5,2,0,11,34,3,1,1,40,2,3,1,1,0,12,1"), "{name}");
            assert!((state.built.bricks.clone(), state.built.shades.clone()) != before, "{name}: the same piece after its seed and settings were changed");
            apply(&mut state, "remove_form", &json!({ "index": 0 }), || 0.0).unwrap();
        }
        // phase 8's kinds in each of their designs, sent and read back as they were (2026-11-18)
        for (name, most) in [("chandelier", 4), ("fourposter", 4), ("tiffany", 3), ("staircase", 4)] {
            for choice in 1..=most {
                let text = format!("{name},7,2,0,11,34,3,1,1,85,3,{choice},2,1,1,32,0");
                let added = said(apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture", "furniture": text } }), || 0.0).unwrap_or_else(|e| panic!("{text}: {e}")));
                assert_eq!(added["forms"][0]["settings"]["furniture"], text);
                assert!(!state.built.bricks.is_empty(), "{text}");
                apply(&mut state, "remove_form", &json!({ "index": 0 }), || 0.0).unwrap();
            }
        }
        // a style word (styles are gone), a kind that is none or was removed, and a value too many are refused, and leave the workspace as it was
        apply(&mut state, "add_form", &json!({ "settings": { "form": "furniture", "furniture": "sofa,3" } }), || 0.0).unwrap();
        assert_eq!(state.paint.colours.as_slice(), crate::paint::furniture_paint(&state.spec.furniture).as_slice());
        let now = state.forms();
        for bad in ["sofa,3,2,0,11,34,3,1,1,85,random", "hammock", "armchair", "stool", "sofa,3,2,0,11,34,3,1,1,85,1,1,1,1,1,12,1,1", "sofa,3,2,0,11,34,3,1,1,85,many"] {
            assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": bad } }), || 0.0).is_err(), "{bad} was taken");
            assert_eq!(state.forms(), now, "{bad} changed the workspace");
        }
        // what is out of range is brought within it
        apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "furniture": "sofa,3,2,0,11,34,3,1,1,85,999,-4,77" } }), || 0.0).unwrap();
        let f = state.forms()[0].0.furniture;
        assert_eq!((f.count, f.choice, f.second), (12, 0, 12));
    }

    #[test]
    fn a_rule_program_is_refused_and_leaves_the_workspace_as_it_was() {
        let mut state = State::new();
        let before = state.forms();
        assert!(apply(&mut state, "add_form", &json!({ "settings": { "form": "program" } }), || 0.0).is_err());
        assert!(apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "program": "Escher,5,5,5" } }), || 0.0).is_err());
        assert!(apply(&mut state, "run_program", &json!({ "action": "play" }), || 0.0).is_err() && apply(&mut state, "list_programs", &json!({}), || 0.0).is_err());
        assert_eq!(state.forms(), before);
    }
}
