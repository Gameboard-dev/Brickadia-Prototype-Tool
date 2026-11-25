//! The client of the picture generator: a program beside the editor,
//! `brickloft-generator` (the `generator/` crate, docs/generator.md), that
//! draws a picture from a prompt with a local text-to-image model, for a
//! Canvas (`brickloft_core::canvas::picture`).
//!
//! Nothing leaves the computer for a picture: the editor speaks only to
//! `127.0.0.1` on [`port`], never to another address. It asks whether the
//! service is there only when the player asks for a picture or opens a
//! Canvas's controls, never by polling, and starts it (the program in the
//! editor's own folder, by its full path, with no shell) when Generate or
//! Install is pressed and it is not running. Every answer is read by
//! allowlist: only the keys named here, each of its type, strings short
//! and printable, sizes held; the service's words are never shown, only
//! the editor's own sentence for each code (dev-standards: "Answers from a
//! local service are untrusted, since another program may hold its port").
//!
//! The protocol (`generator/src/http.rs`, version [`PROTOCOL`]):
//! `GET /v1/health`, `POST /v1/pictures`, `GET /v1/jobs/ID`,
//! `POST /v1/jobs/ID/cancel`, `GET /v1/jobs/ID/picture`, `POST /v1/quit`,
//! and Install's `POST /v1/install`, `GET /v1/install`,
//! `POST /v1/install/cancel`.

use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Where the service listens unless `--generator-port` says otherwise:
/// fixed, so that the service and the editor agree. Beside the editor's
/// own MCP port, 7878.
pub const PORT: u16 = 7879;
static PORT_IN_USE: AtomicU16 = AtomicU16::new(PORT);

/// Speak to the generator on `port` from now on, and start it there: the
/// launch option `--generator-port`, so that a test's editor never reaches
/// the generator of the editor the player has open.
pub fn set_port(port: u16) {
    PORT_IN_USE.store(port, Ordering::Relaxed);
}

pub fn port() -> u16 {
    PORT_IN_USE.load(Ordering::Relaxed)
}

/// The protocol this editor speaks; a service speaking another is refused.
pub const PROTOCOL: u64 = 2;
/// The most read of a JSON answer.
const MOST_ANSWER: usize = 16 << 10;
/// The most read of a picture: a PNG of 2048 by 2048 is under 12 MB.
const MOST_PICTURE: usize = 32 << 20;
/// The longest side of a picture asked for, in pixels: the model's own
/// size (ERNIE-Image-Turbo is trained at 1024), rounded to 16 as it needs.
pub const SIDE: u32 = 1024;

/// The fewest pixels along a generated picture's longer side: half the
/// model's size, below which it draws poorly.
pub const LEAST_SIDE: u32 = 512;

/// Pixels a cell of a Canvas asks of a generated picture: 6, so that a
/// Canvas of 120 cells (its span about 170 with the margin) asks for the
/// model's full size, and the converter, reading half cells, has three
/// pixels each.
pub const PER_CELL: f64 = 6.0;
/// How often a running job is asked how far it has got.
const POLL: Duration = Duration::from_millis(500);
/// The longest wait for a started generator to answer: it checks its DLLs
/// against its built-in list before it listens, about 2 s for the CUDA
/// set's 1.3 GB on this computer, longer from a slow disk.
const START_WAIT: Duration = Duration::from_secs(60);
/// What a player can do while no picture can be generated.
pub const MEANWHILE: &str = "drop or paste a PNG or JPG file on the editor to give the Canvas a picture";

/// The file the service's token is kept in on this computer: written by
/// the service when it starts (it is the computer's, not the form's, so it
/// is never in a save; see `crate::places::device`).
pub fn token_file() -> Result<PathBuf, String> {
    Ok(crate::places::device()?.join("generator-token"))
}

/// The generator's own folder: its runtime, model, log and times.
pub fn folder() -> String {
    crate::places::device().map(|p| p.join("generator").display().to_string()).unwrap_or_else(|_| "the generator's folder".into())
}

fn token() -> Option<String> {
    let text = std::fs::read_to_string(token_file().ok()?).ok()?;
    let t = text.trim();
    (t.len() >= 16 && t.len() <= 128 && t.chars().all(|c| c.is_ascii_alphanumeric())).then(|| t.to_string())
}

/// The generator program: in the editor's own folder, as the release and
/// a `cargo build --workspace` put it. Found by this path alone, never on
/// the PATH (dev-standards: "Resolve executables to a full trusted path").
pub fn program() -> Option<PathBuf> {
    let name = if cfg!(windows) { "brickloft-generator.exe" } else { "brickloft-generator" };
    let path = std::env::current_exe().ok()?.parent()?.join(name);
    path.is_file().then_some(path)
}

/// Start the generator on [`port`], not waiting for it: no window of its
/// own, nothing read from or written to it but over the loopback. It is
/// given this editor's process id and stays, its model set up, until this
/// editor closes (it watches the process, so it ends even if the editor
/// cannot ask it to), so that a picture after the first never waits for
/// the model to be read again.
fn launch() -> Result<(), String> {
    let path = program().ok_or_else(|| Link::NotShipped.sentence())?;
    let mut command = std::process::Command::new(&path);
    command.args(["--port", &port().to_string(), "--editor-pid", &std::process::id().to_string()]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// CREATE_NO_WINDOW: a console program with no console window
        /// (<https://learn.microsoft.com/windows/win32/procthread/process-creation-flags>)
        const NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(NO_WINDOW);
    }
    STARTED.store(true, Ordering::Relaxed);
    command.spawn().map(|_| ()).map_err(|e| format!("The generator could not be started ({e}), so no picture can be generated. Check that {} can be run, then press Generate again; meanwhile, {MEANWHILE}.", path.display()))
}

/// A pack of files Install can download (the generator's built-in list).
#[derive(Clone, Debug, PartialEq)]
pub struct Pack {
    pub name: &'static str,
    pub download: u64,
    pub disk: u64,
    pub installed: bool,
}

/// The device the generator draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Cuda,
    Vulkan,
    Cpu,
    Unsupported,
}

/// What a running generator said of itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub device: Device,
    /// why not CUDA: one of the codes in `generator/src/device.rs`
    pub why: &'static str,
    pub gpu: Option<String>,
    pub most_side: u32,
    /// about how long a picture takes there, seconds
    pub seconds: f64,
    /// `runtime`, `model`
    pub missing: Vec<&'static str>,
    /// a file that failed its check against the generator's built-in list
    pub refused: Option<String>,
    pub packs: Vec<Pack>,
    /// the packs Install offers, ticked
    pub offer: Vec<&'static str>,
    /// the computer's memory and the disk's free bytes
    pub ram: u64,
    pub disk_free: Option<u64>,
    /// where the model's weights are (`memory`, `lean`, `disk`), and what
    /// memory is short, making pictures slower (`card_busy`, `memory_short`)
    pub layout: &'static str,
    pub short: Option<&'static str>,
}

impl Status {
    /// Whether a picture can be asked for now.
    pub fn ready(&self) -> bool {
        self.missing.is_empty() && self.refused.is_none() && self.device != Device::Unsupported
    }

    /// Whether Install has something to do: files missing or refused, or
    /// a quicker runtime offered and not installed.
    pub fn installable(&self) -> bool {
        self.device != Device::Unsupported && !self.offer.is_empty() && (!self.ready() || self.offer.iter().any(|o| self.packs.iter().any(|p| p.name == *o && !p.installed)))
    }

    /// Bytes to download and on disk for the packs `names` not installed.
    pub fn sizes(&self, names: &[&str]) -> (u64, u64) {
        self.packs.iter().filter(|p| names.contains(&p.name) && (!p.installed || self.refused.is_some())).fold((0, 0), |(d, k), p| (d + p.download, k + p.disk))
    }

    pub fn pack(&self, name: &str) -> Option<&Pack> {
        self.packs.iter().find(|p| p.name == name)
    }
}

/// What the editor knows of the service.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    /// not asked yet
    Unchecked,
    /// the generator program is not in the editor's folder: this copy of
    /// the editor has none, so nothing can start it
    NotShipped,
    /// the program is there but not running; Generate starts it
    Stopped,
    /// it answered but refused the token, or no token is kept
    NeedsToken,
    /// something answered that is not the generator, or speaks another protocol
    Stranger,
    /// it answered: what it said
    Answered(Status),
}

/// Bytes as the panel says them: "976 MB", "9.9 GB".
pub fn size(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 1.0 { format!("{gb:.1} GB") } else { format!("{:.0} MB", (bytes as f64 / 1e6).max(1.0)) }
}

/// Seconds as the panel says them: "under a second", "12 s", "3 min 5 s".
pub fn seconds(s: f64) -> String {
    let s = s.max(0.0).round() as u64;
    match s {
        0 => "under a second".into(),
        1..=59 => format!("{s} s"),
        _ if s % 60 == 0 => format!("{} min", s / 60),
        _ => format!("{} min {} s", s / 60, s % 60),
    }
}

impl Link {
    /// Whether a picture can be asked for, or the program started for one.
    pub fn usable(&self) -> bool {
        match self {
            Link::Stopped => true,
            Link::Answered(s) => s.ready(),
            _ => false,
        }
    }

    pub fn status(&self) -> Option<&Status> {
        match self {
            Link::Answered(s) => Some(s),
            _ => None,
        }
    }

    /// The three-part note the panel shows (the issue, what it means for
    /// the Canvas, and exactly what to do), or `None` where all is well.
    pub fn note(&self) -> Option<String> {
        let place = token_file().map(|p| p.display().to_string()).unwrap_or_else(|_| "the editor's folder".into());
        let port = port();
        Some(match self {
            Link::Unchecked | Link::Stopped => return None,
            Link::NotShipped => format!("The picture generator is not installed with this editor: brickloft-generator is not in the editor's folder, so the Canvas cannot generate a picture. Install the editor from its release, which includes the generator; meanwhile, {MEANWHILE}."),
            Link::NeedsToken => format!("The generator running on this computer refused this editor's token (kept in {place}), so no picture can be generated. End brickloft-generator in Task Manager, then press Generate: the editor starts it again and they share a new token."),
            Link::Stranger => format!("Another program is answering on port {port}, where the generator listens, so no picture can be generated. Close that program, or start the editor with --generator-port and a free port (docs/generator.md)."),
            Link::Answered(s) => return s.note(),
        })
    }

    /// One line for MCP and the panel: the note, or what is ready.
    pub fn sentence(&self) -> String {
        if let Some(note) = self.note() {
            return note;
        }
        match self {
            Link::Unchecked => "The generator has not been asked for yet.".into(),
            Link::Stopped => "The generator is not running; it starts when Generate is pressed.".into(),
            Link::Answered(s) => s.line(),
            _ => String::new(),
        }
    }
}

impl Status {
    /// What is ready: "Ready on the NVIDIA GeForce RTX 4060 Ti (CUDA), about 25 s a picture."
    pub fn line(&self) -> String {
        let how = match self.device {
            Device::Cuda => "CUDA",
            Device::Vulkan => "Vulkan",
            Device::Cpu => "the processor",
            Device::Unsupported => "nothing",
        };
        match &self.gpu {
            Some(gpu) => format!("The generator is ready on the {gpu} ({how}), about {} a picture once its model is loaded.", seconds(self.seconds)),
            None => format!("The generator is ready on {how}, about {} a picture once its model is loaded.", seconds(self.seconds)),
        }
    }

    /// The three-part note for this state, or `None` where all is well.
    pub fn note(&self) -> Option<String> {
        if self.device == Device::Unsupported {
            return Some(format!("This computer has {} of memory and the generator needs 16 GB, as it holds its 10 GB model in memory while it draws, so no picture can be generated here. To give the Canvas a picture, {MEANWHILE}.", size(self.ram)));
        }
        if let Some(file) = &self.refused {
            return Some(format!("The generator's file {file} does not match its SHA-256 in the generator's built-in list, so the generator would not load it and cannot draw. Press Install to download it again."));
        }
        if !self.missing.is_empty() {
            let names: Vec<&str> = self.offer.to_vec();
            let (download, _) = self.sizes(&names);
            return Some(format!("The picture generator's model and runtime are not downloaded yet, so the Canvas cannot generate a picture. Press Install to download them ({}); until then, {MEANWHILE}.", size(download)));
        }
        let card = self.gpu.clone().unwrap_or_else(|| "graphics card".into());
        match (self.device, self.why) {
            (Device::Vulkan, "cuda_not_installed") => {
                let cuda = self.pack("cuda").map_or_else(String::new, |p| format!(" ({})", size(p.download)));
                Some(format!("The {card} draws through Vulkan, as the CUDA runtime is not installed, so a picture takes about twice as long. Press Install and keep CUDA ticked to download it{cuda}."))
            }
            (Device::Cpu, why) => {
                let reason = if why == "card_too_small" { "No graphics card here has the 6 GB of its own memory the model needs" } else { "No graphics card was found that the generator can use" };
                Some(format!("{reason}, so pictures are drawn on the processor: each takes about {} and is at most {} pixels across, so a large Canvas gets a coarser picture. Press Generate and leave the editor open while it draws; for quicker, finer pictures, use a computer with a graphics card of 6 GB or more.", seconds(self.seconds), self.most_side))
            }
            _ => self.slower(&card),
        }
    }

    /// The note when memory another program holds makes pictures slower:
    /// the generator chose so itself, and goes back to full speed on its
    /// own once the memory is free, at the next Generate.
    fn slower(&self, card: &str) -> Option<String> {
        let back = "then press Generate: the generator sees the memory free and goes back to full speed";
        Some(match (self.short?, self.layout) {
            ("card_busy", _) => format!("Another program is using much of the {card}'s memory, so the generator moves its model to the card piece by piece at every step and each picture takes longer than usual. Close the program using the graphics card (a game, a video, another AI program), {back}."),
            (_, "disk") => format!("The computer's memory is too short to hold the generator's 10 GB model, so it reads the model from disk at every step and each picture takes minutes rather than seconds. Close programs you are not using (a browser with many tabs, the game), {back}."),
            _ => format!("The computer's memory is short, so the generator reads part of its model from disk for every picture, which adds a few seconds to each. Close programs you are not using (a browser with many tabs, the game), {back}."),
        })
    }
}

/// What a job is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// a new picture from the prompt
    New,
    /// the picture extended past its margin, in its own style
    Extend,
    /// a simpler picture for a Canvas shrunk well below its size
    Simpler,
}

/// A request for a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub purpose: Purpose,
    /// what the player typed
    pub prompt: String,
    pub seed: u32,
    /// the Canvas's face, in cells, the picture is for
    pub design: [i32; 2],
    /// the picture's span in those cells: the face, or for Extend the face's
    /// new shape holding the old picture whole
    pub span: [i32; 2],
    /// the face's outline, which the picture is asked to fill
    pub shape: brickloft_core::canvas::picture::Shape,
    /// for Extend: the picture as it is (PNG) and its span
    pub from: Option<(Vec<u8>, [i32; 2])>,
}

impl Ask {
    /// The picture's size in pixels: the span's proportions, the longer side
    /// [`PER_CELL`] pixels a cell of the span, from [`LEAST_SIDE`] to
    /// [`SIDE`], each side a multiple of 16 and at least 256. A larger
    /// window asks for a larger, more detailed picture (the user,
    /// 2026-11-23); a small one is made quicker and simpler.
    pub fn pixels(&self) -> [u32; 2] {
        let (w, h) = (self.span[0].max(1) as f64, self.span[1].max(1) as f64);
        let side = (w.max(h) * PER_CELL).clamp(LEAST_SIDE as f64, SIDE as f64);
        let k = side / w.max(h);
        let round = |v: f64| ((v / 16.0).round() as u32 * 16).clamp(256, 2048);
        [round(w * k), round(h * k)]
    }

    /// The request's body (see the service's `/v1/pictures`).
    fn body(&self) -> Value {
        let [width, height] = self.pixels();
        let across = self.design[0].min(self.design[1]);
        let mut body = json!({ "prompt": brickloft_core::canvas::picture::full_prompt(&self.prompt, across, self.shape), "seed": self.seed, "width": width, "height": height });
        if let Some((png, span)) = &self.from {
            // (the old picture sits in the middle of the new, at the same scale: its share of each side)
            body["image"] = Value::String(brickloft_core::canvas::picture::base64(png));
            body["keep"] = json!([span[0] as f64 / self.span[0] as f64, span[1] as f64 / self.span[1] as f64]);
        }
        body
    }
}

/// A job's progress, as the panel's bar shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// the stage in the editor's words, how far through the whole job (0
    /// to 1), and the seconds left if known
    Progress(String, f32, Option<f64>),
    /// what is now known of the service
    Link(Link),
    /// the picture's PNG
    Done(Vec<u8>),
    /// Install finished, the generator started again with it
    Installed,
    /// why not, in the editor's words
    Failed(String),
    Cancelled,
}

/// A job running on a thread of its own: a picture (`ask`) or an Install
/// (`install`, the packs), its updates, and a flag that stops it.
pub struct Job {
    pub ask: Option<Ask>,
    pub install: Vec<String>,
    pub updates: Receiver<Update>,
    pub cancel: Arc<AtomicBool>,
    /// the last progress seen
    pub stage: String,
    pub share: f32,
    pub eta: Option<f64>,
}

impl Job {
    fn spawn(ask: Option<Ask>, install: Vec<String>, stage: &str) -> Job {
        let (send, updates) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (stop, request, packs) = (cancel.clone(), ask.clone(), install.clone());
        let _ = std::thread::Builder::new().name("generator".into()).spawn(move || match request {
            Some(ask) => run(ask, &send, &stop),
            None => run_install(&packs, &send, &stop),
        });
        Job { ask, install, updates, cancel, stage: stage.into(), share: 0.0, eta: None }
    }

    /// Start a job asking for `ask`; it reports on its channel.
    pub fn start(ask: Ask) -> Job {
        Job::spawn(Some(ask), Vec::new(), "Asking the generator")
    }

    /// Start an Install of `packs` (names from the generator's offer).
    pub fn install(packs: Vec<String>) -> Job {
        Job::spawn(None, packs, "Starting the generator")
    }

    /// The bar's words: the stage and the time left.
    pub fn text(&self) -> String {
        match self.eta {
            Some(eta) => format!("{}, about {} left", self.stage, seconds(eta)),
            None => self.stage.clone(),
        }
    }
}

/// The service's address: the loopback, never another.
fn address() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port()))
}

/// An answer: its status and body.
struct Answer {
    status: u16,
    body: Vec<u8>,
}

/// One request to the service, its answer read whole (at most `most`
/// bytes of body). Connect waits 300 ms, a read `wait`.
fn request(method: &str, path: &str, body: Option<&Value>, most: usize, wait: Duration) -> Result<Answer, std::io::Error> {
    let mut stream = TcpStream::connect_timeout(&address(), Duration::from_millis(300))?;
    stream.set_read_timeout(Some(wait))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let body = body.map(|b| b.to_string()).unwrap_or_default();
    let auth = token().map(|t| format!("Authorization: Bearer {t}\r\n")).unwrap_or_default();
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", port(), body.len())?;
    stream.write_all(body.as_bytes())?;
    let mut raw = Vec::new();
    stream.take((most + 64 * 1024) as u64).read_to_end(&mut raw)?;
    parse(&raw, most).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "not an HTTP answer"))
}

/// An HTTP/1.1 answer's status and body, its body de-chunked where it was
/// sent in chunks; `None` if it is not one or its body is over `most`.
fn parse(raw: &[u8], most: usize) -> Option<Answer> {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..end]).ok()?;
    let mut lines = head.split("\r\n");
    let status: u16 = lines.next()?.strip_prefix("HTTP/1.")?.get(2..)?.split_whitespace().next()?.parse().ok()?;
    let chunked = lines.any(|l| l.to_ascii_lowercase().replace(' ', "") == "transfer-encoding:chunked");
    let rest = &raw[end + 4..];
    let body = if chunked {
        let mut body = Vec::new();
        let mut at = 0;
        loop {
            let line_end = at + rest[at..].windows(2).position(|w| w == b"\r\n")?;
            let size = usize::from_str_radix(std::str::from_utf8(&rest[at..line_end]).ok()?.split(';').next()?.trim(), 16).ok()?;
            if size == 0 {
                break;
            }
            let start = line_end + 2;
            body.extend_from_slice(rest.get(start..start + size)?);
            if body.len() > most {
                return None;
            }
            at = start + size + 2;
        }
        body
    } else {
        rest.to_vec()
    };
    (body.len() <= most).then_some(Answer { status, body })
}

/// The JSON object of an answer, or `None`.
fn object(answer: &Answer) -> Option<Map<String, Value>> {
    match serde_json::from_slice(&answer.body).ok()? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

/// A short printable string from the service, or `None`.
fn short(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?;
    (s.len() <= 64 && s.chars().all(|c| !c.is_control())).then(|| s.to_string())
}

/// One of `allowed`, if `v` is it: the editor's own `&'static str`, so a
/// service's word is never kept.
fn one_of(v: Option<&Value>, allowed: &[&'static str]) -> Option<&'static str> {
    let s = v?.as_str()?;
    allowed.iter().copied().find(|a| *a == s)
}

/// A number from the service, held to `most`.
fn number(v: Option<&Value>, most: f64) -> Option<f64> {
    v?.as_f64().filter(|n| n.is_finite() && *n >= 0.0 && *n <= most)
}

/// The health answer's keys, read by allowlist.
fn status_of(map: &Map<String, Value>) -> Status {
    const PACKS: [&str; 3] = ["cuda", "vulkan", "model"];
    let device = match one_of(map.get("device"), &["cuda", "vulkan", "cpu"]) {
        Some("cuda") => Device::Cuda,
        Some("vulkan") => Device::Vulkan,
        Some(_) => Device::Cpu,
        None => Device::Unsupported,
    };
    let names = |key: &str, allowed: &[&'static str]| -> Vec<&'static str> { map.get(key).and_then(Value::as_array).map_or_else(Vec::new, |a| a.iter().take(8).filter_map(|v| one_of(Some(v), allowed)).collect()) };
    let packs = map.get("packs").and_then(Value::as_array).map_or_else(Vec::new, |a| {
        a.iter()
            .take(8)
            .filter_map(|p| Some(Pack { name: one_of(p.get("name"), &PACKS)?, download: number(p.get("download"), 1e12)? as u64, disk: number(p.get("disk"), 1e12)? as u64, installed: p.get("installed")?.as_bool()? }))
            .collect()
    });
    // (a file's path under the generator's folder, as the built-in list writes it: plain parts only)
    let refused = short(map.get("refused")).filter(|f| !f.is_empty() && f.chars().all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c)));
    Status {
        device,
        why: one_of(map.get("why"), &["", "cuda_not_installed", "no_nvidia", "card_too_small", "no_card", "too_little_memory"]).unwrap_or(""),
        gpu: map.get("gpu").and_then(|g| short(g.get("name"))),
        most_side: number(map.get("most_side"), 4096.0).map_or(SIDE, |n| n as u32),
        seconds: number(map.get("seconds"), 86_400.0).unwrap_or(0.0),
        missing: names("missing", &["runtime", "model"]),
        refused,
        packs,
        offer: names("offer", &PACKS),
        ram: number(map.get("ram"), 1e15).unwrap_or(0.0) as u64,
        disk_free: number(map.get("disk_free"), 1e16).map(|n| n as u64),
        layout: one_of(map.get("layout"), &LAYOUTS).unwrap_or(""),
        short: one_of(map.get("short"), &SHORTS),
    }
}

/// The layouts and shortages the service names (`generator/src/layout.rs`).
const LAYOUTS: [&str; 3] = ["memory", "lean", "disk"];
const SHORTS: [&str; 2] = ["card_busy", "memory_short"];

/// Ask the service whether it is there and what it can do. Never starts it.
pub fn health() -> Link {
    let answer = match request("GET", "/v1/health", None, MOST_ANSWER, Duration::from_secs(5)) {
        Ok(a) => a,
        Err(_) => return if program().is_some() { Link::Stopped } else { Link::NotShipped },
    };
    if answer.status == 401 {
        return Link::NeedsToken;
    }
    let Some(map) = object(&answer).filter(|_| answer.status == 200) else { return Link::Stranger };
    if short(map.get("service")).as_deref() != Some("brickloft-generator") || map.get("protocol").and_then(Value::as_u64) != Some(PROTOCOL) {
        return Link::Stranger;
    }
    Link::Answered(status_of(&map))
}

/// The service as it is, started first if it is not running: what it
/// said, or why it is not there in the editor's words. Each wait is cut
/// short by `stop`.
fn running(send: &Sender<Update>, stop: &AtomicBool) -> Result<Status, Option<String>> {
    match health() {
        Link::Answered(s) => return Ok(s),
        Link::Stopped => {}
        other => return Err(Some(other.sentence())),
    }
    let _ = send.send(Update::Progress("Starting the generator".into(), 0.0, None));
    launch().map_err(Some)?;
    let started = Instant::now();
    while started.elapsed() < START_WAIT {
        if stop.load(Ordering::Relaxed) {
            return Err(None);
        }
        std::thread::sleep(Duration::from_millis(250));
        match health() {
            Link::Answered(s) => {
                let _ = send.send(Update::Link(Link::Answered(s.clone())));
                return Ok(s);
            }
            Link::Stopped => continue,
            other => return Err(Some(other.sentence())),
        }
    }
    Err(Some(format!("The generator was started but did not answer within {} s, so no picture was asked for. Press Generate again; if it fails again, its log, {}\\generator.log, says why.", START_WAIT.as_secs(), folder())))
}

/// The editor's sentence for a failed job's code (the service's own words
/// are never shown). Each says what failed, what it means and what to do.
pub fn failure(code: &str) -> String {
    match code {
        "busy" => "The generator is busy with another picture or an Install. Wait for it to finish, then press Generate again.".into(),
        "models_missing" => format!("The generator's model is not downloaded, so it cannot draw. Press Install to download it; meanwhile, {MEANWHILE}."),
        "files_refused" => "A file of the generator's model does not match its SHA-256 in the generator's built-in list, so the generator would not read it and the picture was not drawn. Press Install to download it again.".into(),
        "unsupported" => format!("This computer cannot run the generator, so no picture was drawn. To give the Canvas a picture, {MEANWHILE}."),
        "not_enough_memory" => "The graphics card had too little free memory for the picture, even on a second try, so it was not drawn. Close the game or other programs using the card, then press Generate again.".into(),
        "memory_short" => "The computer had too little free memory for the model, which holds about 10 GB while it draws, so the picture was not drawn, even on a second try. Close programs you are not using (a browser with many tabs, the game), then press Generate again.".into(),
        "prompt_empty" => "Type what the Canvas should show, then press Generate.".into(),
        "prompt_too_long" => format!("The prompt is too long: make it under {} characters.", brickloft_core::canvas::picture::MOST_PROMPT),
        "unauthorised" => Link::NeedsToken.sentence(),
        _ => format!("The generator could not draw the picture, even on a second try. Press Generate to try again; if it fails again, its log, {}\\generator.log, says why.", folder()),
    }
}

/// An Install's failure in the editor's words.
pub fn install_failure(code: &str) -> String {
    match code {
        "network" => "The download stopped: the connection failed or the server refused it, so the generator is not fully installed. Check the internet connection, then press Install again; the files already downloaded and checked are kept.".into(),
        "mismatch" => "A downloaded file did not match its SHA-256 in the generator's built-in list, so it was thrown away and not installed. Press Install again; if it happens again, the download is being altered on its way, so stop and report it.".into(),
        "disk" => format!("The files could not be written to {}: the disk may be full. Free some space there, then press Install again.", folder()),
        "busy" => "The generator is busy with a picture. Wait for it to finish, then press Install again.".into(),
        _ => format!("The Install could not finish. Press Install again; if it fails again, the generator's log, {}\\generator.log, says why.", folder()),
    }
}

/// The editor's name for a picture's stage, with its count. `warm`: the
/// model was set up by an earlier picture, so its load stage only gets it
/// ready (a second or two) and is not called loading, which would say the
/// model is read again for every picture.
fn stage(name: &str, done: u64, of: u64, warm: bool) -> Option<String> {
    Some(match name {
        "check" => "Checking the model's files".into(),
        "load" if warm => "Getting ready".into(),
        "load" => "Loading the model".into(),
        "encode" => "Reading the prompt".into(),
        "picture" => format!("Step {} of {}", done.min(of), of),
        "decode" => "Finishing the picture".into(),
        _ => return None,
    })
}

/// The share of the whole job done: the time so far against the time so
/// far and the time left, never backwards, and short of the end until
/// the picture comes.
fn share_of(prev: f32, started: Instant, eta: f64) -> f32 {
    let spent = started.elapsed().as_secs_f64();
    prev.max((spent / (spent + eta).max(1e-3)) as f32).min(0.99)
}

/// The job's thread: start the service if need be, submit, ask how it
/// goes every [`POLL`], fetch the picture; each step reported on `send`,
/// `stop` checked between.
fn run(ask: Ask, send: &Sender<Update>, stop: &AtomicBool) {
    let fail = |why: String| {
        let _ = send.send(Update::Failed(why));
    };
    let started = Instant::now();
    let status = match running(send, stop) {
        Ok(s) => s,
        Err(None) => return drop(send.send(Update::Cancelled)),
        Err(Some(why)) => return fail(why),
    };
    if !status.ready() {
        let _ = send.send(Update::Link(Link::Answered(status.clone())));
        return fail(status.note().unwrap_or_else(|| failure("")));
    }
    if stop.load(Ordering::Relaxed) {
        return drop(send.send(Update::Cancelled));
    }
    let answer = match request("POST", "/v1/pictures", Some(&ask.body()), MOST_ANSWER, Duration::from_secs(10)) {
        Ok(a) => a,
        Err(_) => return fail(failure("")),
    };
    let map = object(&answer).unwrap_or_default();
    if answer.status != 202 {
        return fail(failure(&short(map.get("error")).unwrap_or_default()));
    }
    // (a job's name is 32 hexadecimal digits and nothing else: it becomes part of a path)
    let Some(id) = short(map.get("job")).filter(|j| j.len() == 32 && j.chars().all(|c| c.is_ascii_hexdigit())) else { return fail(failure("")) };
    let mut share = 0.0f32;
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = request("POST", &format!("/v1/jobs/{id}/cancel"), Some(&json!({})), MOST_ANSWER, Duration::from_secs(5));
            let _ = send.send(Update::Cancelled);
            return;
        }
        std::thread::sleep(POLL);
        let Ok(answer) = request("GET", &format!("/v1/jobs/{id}"), None, MOST_ANSWER, Duration::from_secs(5)) else { return fail(failure("")) };
        let map = object(&answer).unwrap_or_default();
        match short(map.get("state")).as_deref() {
            Some("running") => {
                let (done, of) = (number(map.get("done"), 1e12).unwrap_or(0.0) as u64, number(map.get("of"), 1e12).unwrap_or(1.0).max(1.0) as u64);
                let warm = map.get("warm").and_then(Value::as_bool).unwrap_or(false);
                if let Some(mut name) = short(map.get("stage")).as_deref().and_then(|s| stage(s, done, of, warm)) {
                    if map.get("attempt").and_then(Value::as_u64) == Some(2) {
                        name = format!("Trying again: {name}");
                    }
                    let eta = number(map.get("eta"), 86_400.0);
                    share = share_of(share, started, eta.unwrap_or(30.0));
                    let _ = send.send(Update::Progress(name, share, eta));
                }
            }
            Some("done") => {
                // (the service as it is now, for the panel: a note if memory was short for this picture)
                if map.contains_key("short") || map.contains_key("layout") {
                    if let Link::Answered(s) = health() {
                        let _ = send.send(Update::Link(Link::Answered(s)));
                    }
                }
                break;
            }
            Some("cancelled") => {
                let _ = send.send(Update::Cancelled);
                return;
            }
            Some("failed") => return fail(failure(&map.get("error").and_then(|e| short(e.get("code"))).unwrap_or_default())),
            _ => return fail(failure("")),
        }
    }
    match request("GET", &format!("/v1/jobs/{id}/picture"), None, MOST_PICTURE, Duration::from_secs(30)) {
        Ok(a) if a.status == 200 && a.body.starts_with(&[0x89, b'P', b'N', b'G']) => {
            let _ = send.send(Update::Done(a.body));
        }
        _ => fail(failure("")),
    }
}

/// Install's thread: start the service if need be, ask it to install
/// `packs`, report its bytes, and once done start it again, so that it
/// loads what it installed.
fn run_install(packs: &[String], send: &Sender<Update>, stop: &AtomicBool) {
    let fail = |why: String| {
        let _ = send.send(Update::Failed(why));
    };
    if let Err(e) = running(send, stop) {
        return match e {
            None => drop(send.send(Update::Cancelled)),
            Some(why) => fail(why),
        };
    }
    let answer = match request("POST", "/v1/install", Some(&json!({ "packs": packs })), MOST_ANSWER, Duration::from_secs(10)) {
        Ok(a) => a,
        Err(_) => return fail(install_failure("")),
    };
    if answer.status != 202 {
        return fail(install_failure(&object(&answer).and_then(|m| short(m.get("error"))).unwrap_or_default()));
    }
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = request("POST", "/v1/install/cancel", Some(&json!({})), MOST_ANSWER, Duration::from_secs(5));
            let _ = send.send(Update::Cancelled);
            return;
        }
        std::thread::sleep(POLL);
        let Ok(answer) = request("GET", "/v1/install", None, MOST_ANSWER, Duration::from_secs(5)) else { return fail(install_failure("")) };
        let map = object(&answer).unwrap_or_default();
        match short(map.get("state")).as_deref() {
            Some("running") => {
                let (done, of) = (number(map.get("done"), 1e13).unwrap_or(0.0), number(map.get("of"), 1e13).unwrap_or(0.0));
                let name = match one_of(map.get("stage"), &["check", "download", "unpack"]) {
                    Some("check") => "Checking the files already here",
                    Some("unpack") => "Unpacking and checking the runtime",
                    _ => "Downloading",
                };
                let text = if of > 0.0 { format!("{name}: {} of {}", size(done as u64), size(of as u64)) } else { name.to_string() };
                let share = if of > 0.0 { (done / of).clamp(0.0, 0.99) as f32 } else { 0.0 };
                let _ = send.send(Update::Progress(text, share, number(map.get("eta"), 1e7)));
            }
            Some("done") => break,
            Some("cancelled") => return drop(send.send(Update::Cancelled)),
            Some("failed") => return fail(install_failure(&map.get("error").and_then(|e| short(e.get("code"))).unwrap_or_default())),
            _ => return fail(install_failure("")),
        }
    }
    // (started again, so that it checks and loads the runtime and model it has just installed)
    let _ = send.send(Update::Progress("Starting the generator again".into(), 0.99, None));
    let _ = request("POST", "/v1/quit", Some(&json!({})), MOST_ANSWER, Duration::from_secs(5));
    let gone = Instant::now();
    while matches!(health(), Link::Answered(_)) && gone.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(200));
    }
    match running(send, stop) {
        Ok(s) => {
            let _ = send.send(Update::Link(Link::Answered(s)));
            let _ = send.send(Update::Installed);
        }
        Err(None) => drop(send.send(Update::Cancelled)),
        Err(Some(why)) => fail(why),
    }
}

/// Whether this editor started the service, so that it stops it when it
/// closes; one started by another editor is left to that editor.
static STARTED: AtomicBool = AtomicBool::new(false);

/// Ask the service to stop, if this editor started it: when the editor
/// closes, so that the model's 10 GB are given back at once rather than
/// after the service's ten idle minutes.
pub fn stop_service() {
    if STARTED.load(Ordering::Relaxed) {
        let _ = request("POST", "/v1/quit", Some(&json!({})), MOST_ANSWER, Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_read_plain_or_in_chunks_and_held_to_its_size() {
        let plain = parse(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}", 100).unwrap();
        assert_eq!((plain.status, plain.body.as_slice()), (200, b"{}".as_slice()));
        let chunked = parse(b"HTTP/1.1 202 Accepted\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n{\"a\r\n4\r\n\":1}\r\n0\r\n\r\n", 100).unwrap();
        assert_eq!((chunked.status, chunked.body.as_slice()), (202, b"{\"a\":1}".as_slice()));
        assert!(parse(b"HTTP/1.1 200 OK\r\n\r\n0123456789", 5).is_none());
        assert!(parse(b"garbage", 100).is_none());
    }

    #[test]
    fn a_picture_is_asked_for_at_the_windows_proportions_in_sixteens() {
        // (a small window asks for a small picture, a large one for the model's full size)
        let small = Ask { purpose: Purpose::New, prompt: "a peacock".into(), seed: 3, design: [40, 60], span: [56, 84], shape: brickloft_core::canvas::picture::Shape::Arched, from: None };
        assert_eq!(small.pixels(), [336, 512]);
        let ask = Ask { design: [100, 150], span: [140, 210], ..small };
        assert_eq!(ask.pixels(), [688, 1024]);
        let body = ask.body();
        assert!(body["prompt"].as_str().unwrap().contains("a peacock"));
        assert_eq!((body["seed"].as_u64(), body["width"].as_u64()), (Some(3), Some(688)));
    }

    #[test]
    fn a_failures_sentence_is_the_editors_own_whatever_the_service_says() {
        assert!(failure("<script>").starts_with("The generator could not draw"));
        assert!(failure("not_enough_memory").contains("Close the game"));
        assert!(install_failure("<script>").starts_with("The Install could not finish"));
    }

    fn answered(extra: Value) -> Status {
        let mut v = json!({ "device": "cuda", "why": "", "gpu": { "name": "NVIDIA GeForce RTX 4060 Ti" }, "most_side": 1024, "seconds": 25.0, "missing": [], "packs": [
            { "name": "cuda", "download": 976_536_448u64, "disk": 1_299_623_063u64, "installed": true },
            { "name": "vulkan", "download": 30_956_796u64, "disk": 89_939_057u64, "installed": true },
            { "name": "model", "download": 9_920_851_476u64, "disk": 9_920_851_476u64, "installed": true } ], "offer": ["cuda", "vulkan", "model"], "ram": 34_257_903_616u64 });
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        status_of(v.as_object().unwrap())
    }

    #[test]
    fn the_health_answer_is_read_by_allowlist_and_strange_values_are_dropped() {
        let s = answered(json!({ "device": "quantum", "why": "<b>", "missing": ["runtime", "/etc/passwd"], "offer": ["cuda", "evil"], "refused": "..\\x.dll; rm", "seconds": -4, "packs": [{ "name": "rootkit", "download": 1, "disk": 1, "installed": false }] }));
        assert_eq!((s.device, s.why, s.missing.clone(), s.offer.clone(), s.refused.clone(), s.seconds), (Device::Unsupported, "", vec!["runtime"], vec!["cuda"], None, 0.0));
        assert!(s.packs.is_empty());
        assert_eq!(answered(json!({ "refused": "models/ernie-image-turbo-Q5_K_M.gguf" })).refused.as_deref(), Some("models/ernie-image-turbo-Q5_K_M.gguf"));
    }

    /// Each note says the issue, what it means for the Canvas, and exactly
    /// what to do (the rule for every fallback, 2026-11-23).
    #[test]
    fn every_case_is_a_three_part_note_or_nothing() {
        let ready = answered(json!({}));
        assert!(ready.ready() && ready.note().is_none() && !ready.installable());
        assert!(ready.line().contains("RTX 4060 Ti (CUDA)"));
        let missing = answered(json!({ "missing": ["runtime", "model"], "packs": [{ "name": "cuda", "download": 976_536_448u64, "disk": 1, "installed": false }, { "name": "vulkan", "download": 30_956_796u64, "disk": 1, "installed": false }, { "name": "model", "download": 9_920_851_476u64, "disk": 1, "installed": false }] }));
        let note = missing.note().unwrap();
        assert!(note.contains("not downloaded") && note.contains("cannot generate") && note.contains("Press Install") && note.contains("10.9 GB"), "{note}");
        assert!(missing.installable());
        let vulkan = answered(json!({ "device": "vulkan", "why": "cuda_not_installed", "packs": [{ "name": "cuda", "download": 976_536_448u64, "disk": 1, "installed": false }] }));
        let note = vulkan.note().unwrap();
        assert!(note.contains("Vulkan") && note.contains("twice as long") && note.contains("keep CUDA ticked") && note.contains("977 MB"), "{note}");
        let cpu = answered(json!({ "device": "cpu", "why": "no_card", "gpu": null, "most_side": 512, "seconds": 780.0 }));
        let note = cpu.note().unwrap();
        assert!(note.contains("processor") && note.contains("13 min") && note.contains("512 pixels") && note.contains("Press Generate"), "{note}");
        let unsupported = answered(json!({ "device": "unsupported", "why": "too_little_memory", "ram": 8_000_000_000u64, "offer": [] }));
        let note = unsupported.note().unwrap();
        assert!(note.contains("8.0 GB") && note.contains("needs 16 GB") && note.contains("PNG or JPG") && !unsupported.installable(), "{note}");
        let refused = answered(json!({ "refused": "runtime/cuda/ggml.dll" }));
        assert!(refused.note().unwrap().contains("runtime/cuda/ggml.dll") && refused.note().unwrap().contains("Press Install") && refused.installable());
        assert!(Link::NotShipped.note().unwrap().contains("not installed with this editor"));
        // (memory short: said with its cause and what to close, whatever layout the service names)
        let busy = answered(json!({ "layout": "memory", "short": "card_busy" }));
        let note = busy.note().unwrap();
        assert!(busy.ready() && note.contains("Another program") && note.contains("takes longer") && note.contains("Close the program using the graphics card"), "{note}");
        let lean = answered(json!({ "layout": "lean", "short": "memory_short" }));
        let note = lean.note().unwrap();
        assert!(note.contains("memory is short") && note.contains("a few seconds") && note.contains("Close programs"), "{note}");
        let disk = answered(json!({ "layout": "disk", "short": "memory_short" }));
        assert!(disk.note().unwrap().contains("minutes rather than seconds"));
        let strange = answered(json!({ "layout": "<b>", "short": "rm -rf" }));
        assert!((strange.layout, strange.short, strange.note()) == ("", None, None));
        assert!(Link::Stopped.note().is_none() && Link::Stopped.usable());
    }

    #[test]
    fn a_picture_after_the_first_is_not_said_to_load_the_model() {
        assert_eq!(stage("load", 0, 1, false).as_deref(), Some("Loading the model"));
        assert_eq!(stage("load", 0, 1, true).as_deref(), Some("Getting ready"));
        assert_eq!(stage("picture", 3, 8, true).as_deref(), Some("Step 3 of 8"));
    }

    #[test]
    fn sizes_and_times_read_plainly() {
        assert_eq!((size(976_536_448), size(9_920_851_476), size(300)), ("977 MB".to_string(), "9.9 GB".to_string(), "1 MB".to_string()));
        assert_eq!((seconds(0.2), seconds(25.4), seconds(780.0), seconds(185.0)), ("under a second".to_string(), "25 s".to_string(), "13 min".to_string(), "3 min 5 s".to_string()));
    }
}
