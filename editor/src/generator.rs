//! The client of the picture generator: a small service on this computer
//! (in WSL2, see docs/generator.md and the `generator/` folder) that draws
//! a stained-glass picture from a prompt with a local text-to-image model,
//! for stained glass's Generated subject (`brickloft_core::glass::pictorial`).
//!
//! Nothing leaves the computer: the editor speaks only to `127.0.0.1` on
//! [`PORT`], never to another address, and never starts the service (the
//! player starts it, docs/generator.md); it asks whether the service is
//! there only when the player asks for a picture or opens the Generated
//! subject, never by polling. Every answer is read by allowlist: only the
//! keys named here, each of its type, strings short and printable, sizes
//! held; the service's words are never shown, only the editor's own
//! sentence for each error code (dev-standards: "Answers from a local
//! service are untrusted, since another program may hold its port").
//!
//! The protocol is phase 9's (docs/plan/trellis.md, section 2.1), its
//! picture stage alone: `GET /v1/health`, `POST /v1/pictures`, `GET
//! /v1/jobs/ID`, `POST /v1/jobs/ID/cancel`, `GET /v1/jobs/ID/picture`.

use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

/// Where the service listens: fixed, so that the install guide, the
/// service and the editor agree. Beside the editor's own MCP port, 7878.
pub const PORT: u16 = 7879;
/// The protocol this editor speaks; a service speaking another is refused.
pub const PROTOCOL: u64 = 1;
/// The most read of a JSON answer.
const MOST_ANSWER: usize = 16 << 10;
/// The most read of a picture: a PNG of 2048 by 2048 is under 12 MB.
const MOST_PICTURE: usize = 32 << 20;
/// The longest side of a picture asked for, in pixels: the model's own
/// size (Z-Image-Turbo is trained at 1024), rounded to 16 as it needs.
pub const SIDE: u32 = 1024;

/// The fewest pixels along a generated picture's longer side: half the
/// model's size, below which it draws poorly.
pub const LEAST_SIDE: u32 = 512;

/// Pixels a cell of a window asks of a generated picture: 6, so that a
/// window of 120 cells (its span about 170 with the margin) asks for the
/// model's full size, and the converter, reading half cells, has three
/// pixels each.
pub const PER_CELL: f64 = 6.0;
/// How often a running job is asked how far it has got.
const POLL: Duration = Duration::from_millis(500);
/// Where the install guide is, for the panel's link (the player's click;
/// the editor fetches nothing from it).
pub const GUIDE: &str = "https://github.com/Gameboard-dev/brickloft/blob/main/docs/generator.md";
/// The command that starts the service, in a WSL terminal.
pub const START: &str = "~/brickloft-generator/start.sh";

/// The file the service's token is kept in on this computer: written by
/// the service's start script (it is the computer's, not the form's, so it
/// is never in a save; see `crate::places::device`).
pub fn token_file() -> Result<std::path::PathBuf, String> {
    Ok(crate::places::device()?.join("generator-token"))
}

fn token() -> Option<String> {
    let text = std::fs::read_to_string(token_file().ok()?).ok()?;
    let t = text.trim();
    (t.len() >= 16 && t.len() <= 128 && t.chars().all(|c| c.is_ascii_alphanumeric())).then(|| t.to_string())
}

/// What the editor knows of the service.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    /// not asked yet
    Unchecked,
    /// nothing listening on the port
    Absent,
    /// it answered but refused the token, or no token is kept
    NeedsToken,
    /// something answered that is not the generator, or speaks another protocol
    Stranger,
    /// it is there but its model files are missing
    NotReady,
    /// ready, with the graphics card's name if it gave one
    Ready(Option<String>),
}

impl Link {
    /// What the panel says of it: the issue, what it means, and what to do.
    pub fn sentence(&self) -> String {
        let place = token_file().map(|p| p.display().to_string()).unwrap_or_else(|_| "the editor's folder".into());
        match self {
            Link::Unchecked => "The generator has not been asked for yet.".into(),
            Link::Absent => format!("No generator is running on this computer, so no picture can be generated: the window stays as it is. Start it in a WSL terminal with {START} (installing it first as docs/generator.md says), then press Check again."),
            Link::NeedsToken => format!("The generator refused this editor: its token is not in {place}. Start the generator again with {START}, which writes it there, then press Check again."),
            Link::Stranger => format!("Something other than the generator is answering on port {PORT}, so no picture can be generated. Close the program using that port, start the generator with {START}, then press Check again."),
            Link::NotReady => "The generator is running but its model is not downloaded, so it cannot draw. Run ~/brickloft-generator/install.sh --models in WSL (docs/generator.md), then press Check again.".into(),
            Link::Ready(Some(gpu)) => format!("The generator is ready, on {gpu}."),
            Link::Ready(None) => "The generator is ready.".into(),
        }
    }
}

/// What a job is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// a new picture from the prompt
    New,
    /// the picture extended past its margin, in its own style
    Extend,
    /// a simpler picture for a window shrunk well below its size
    Simpler,
}

/// A request for a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub purpose: Purpose,
    /// what the player typed
    pub prompt: String,
    pub seed: u32,
    /// the window's face, in cells, the picture is for
    pub design: [i32; 2],
    /// the picture's span in those cells (the window and its margin)
    pub span: [i32; 2],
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
        let mut body = json!({ "prompt": brickloft_core::glass::pictorial::full_prompt(&self.prompt, across), "seed": self.seed, "width": width, "height": height });
        if let Some((png, span)) = &self.from {
            // (the old picture sits in the middle of the new, at the same scale: its share of each side)
            body["image"] = Value::String(brickloft_core::glass::pictorial::base64(png));
            body["keep"] = json!([span[0] as f64 / self.span[0] as f64, span[1] as f64 / self.span[1] as f64]);
        }
        body
    }
}

/// A job's progress, as the panel's bar shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// the stage's name and how far through the whole job, 0 to 1
    Progress(&'static str, f32),
    /// the picture's PNG
    Done(Vec<u8>),
    /// why not, in the editor's words
    Failed(String),
    Cancelled,
}

/// A job running on a thread of its own: its updates, and a flag that
/// stops it.
pub struct Job {
    pub ask: Ask,
    pub updates: Receiver<Update>,
    pub cancel: Arc<AtomicBool>,
    /// the last progress seen
    pub stage: &'static str,
    pub share: f32,
}

impl Job {
    /// Start a job asking for `ask`; it reports on its channel.
    pub fn start(ask: Ask) -> Job {
        let (send, updates) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (stop, request) = (cancel.clone(), ask.clone());
        let _ = std::thread::Builder::new().name("generator".into()).spawn(move || run(request, &send, &stop));
        Job { ask, updates, cancel, stage: "Asking the generator", share: 0.0 }
    }
}

/// The service's address: the loopback, never another.
fn address() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], PORT))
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
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len())?;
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

/// Ask the service whether it is there and ready.
pub fn health() -> Link {
    let answer = match request("GET", "/v1/health", None, MOST_ANSWER, Duration::from_secs(5)) {
        Ok(a) => a,
        Err(_) => return Link::Absent,
    };
    if answer.status == 401 {
        return Link::NeedsToken;
    }
    let Some(map) = object(&answer).filter(|_| answer.status == 200) else { return Link::Stranger };
    if short(map.get("service")).as_deref() != Some("brickloft-generator") || map.get("protocol").and_then(Value::as_u64) != Some(PROTOCOL) {
        return Link::Stranger;
    }
    if map.get("missing").and_then(Value::as_array).is_some_and(|m| !m.is_empty()) {
        return Link::NotReady;
    }
    Link::Ready(map.get("gpu").and_then(|g| short(g.get("name"))))
}

/// The editor's sentence for a failed job's code (the service's own words
/// are never shown).
pub fn failure(code: &str) -> String {
    match code {
        "busy" => "The generator is busy with another picture. Wait for it to finish, then press Generate again.".into(),
        "models_missing" => "The generator's model is not downloaded. Run ~/brickloft-generator/install.sh --models in WSL, then press Generate again.".into(),
        "not_enough_memory" => "The graphics card has too little free memory for the picture. Close the game or other programs using the card, then press Generate again.".into(),
        "prompt_empty" => "Type what the window should show, then press Generate.".into(),
        "prompt_too_long" => format!("The prompt is too long: make it under {} characters.", brickloft_core::glass::pictorial::MOST_PROMPT),
        "unauthorised" => Link::NeedsToken.sentence(),
        _ => "The generator could not draw the picture. Press Generate to try again; if it fails again, the generator's window says why.".into(),
    }
}

/// The share of a job each stage is, and its name: the editor's own, so a
/// service cannot make the bar jump about (trellis.md, section 3.4).
fn stage(name: &str) -> Option<(&'static str, f32, f32)> {
    match name {
        "load" => Some(("Loading the model", 0.0, 0.15)),
        "encode" => Some(("Reading the prompt", 0.15, 0.10)),
        "picture" => Some(("Drawing the picture", 0.25, 0.70)),
        "decode" => Some(("Finishing the picture", 0.95, 0.05)),
        _ => None,
    }
}

/// The job's thread: submit, ask how it goes every [`POLL`], fetch the
/// picture; each step reported on `send`, `stop` checked between.
fn run(ask: Ask, send: &Sender<Update>, stop: &AtomicBool) {
    let fail = |why: String| {
        let _ = send.send(Update::Failed(why));
    };
    match health() {
        Link::Ready(_) => {}
        link => return fail(link.sentence()),
    }
    let answer = match request("POST", "/v1/pictures", Some(&ask.body()), MOST_ANSWER, Duration::from_secs(10)) {
        Ok(a) => a,
        Err(_) => return fail(Link::Absent.sentence()),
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
        let Ok(answer) = request("GET", &format!("/v1/jobs/{id}"), None, MOST_ANSWER, Duration::from_secs(5)) else { return fail(Link::Absent.sentence()) };
        let map = object(&answer).unwrap_or_default();
        match short(map.get("state")).as_deref() {
            Some("running") => {
                if let Some((name, from, weight)) = short(map.get("stage")).as_deref().and_then(stage) {
                    let done = map.get("done").and_then(Value::as_u64).unwrap_or(0) as f32;
                    let of = map.get("of").and_then(Value::as_u64).unwrap_or(1).max(1) as f32;
                    // (never backwards)
                    share = share.max(from + weight * (done / of).clamp(0.0, 1.0));
                    let _ = send.send(Update::Progress(name, share));
                }
            }
            Some("done") => break,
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
        let small = Ask { purpose: Purpose::New, prompt: "a peacock".into(), seed: 3, design: [40, 60], span: [56, 84], from: None };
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
    }
}
