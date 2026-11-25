//! The protocol: HTTP/1.1 on the loopback, one request a connection,
//! written out here rather than with a server crate, as the editor's MCP
//! server is (`editor/src/mcp.rs`): five routes, small bodies, and no
//! need for keep-alive, TLS or many clients.
//!
//! | Method and path | Answer |
//! |---|---|
//! | `GET /v1/health` | 200: the service, its device and what is missing |
//! | `POST /v1/pictures` | 202 `{"job": ID}`; 400 for a bad request, 409 `busy`, 503 `models_missing` or `unsupported` |
//! | `GET /v1/jobs/ID` | 200: the job's state, stage, count and ETA, where the weights are and what memory is short; 404 for an unknown job |
//! | `POST /v1/jobs/ID/cancel` | 202 |
//! | `GET /v1/jobs/ID/picture` | 200 `image/png`; 409 until it is done |
//! | `POST /v1/quit` | 202, and the service stops |
//! | `POST /v1/install` | 202: the packs named (`{"packs": ["cuda", "vulkan", "model"]}`) are installed; 400 for a pack not in the built-in list, 409 `busy` |
//! | `GET /v1/install` | 200: the Install's state, stage, bytes and ETA |
//! | `POST /v1/install/cancel` | 202 |
//!
//! Refused before a body is read (as trellis.md, section 2.1, sets out): a
//! missing or wrong token (401), a `Host` other than this port on the
//! loopback (403), any `Origin` (403: no web page has reason to call this
//! service, which is the defence against a page in a browser reaching a
//! local server), a body over its route's limit (413) or without a
//! `Content-Length` (411). An Install names packs only: what each fetches,
//! from where, and its hashes are the built-in list's, never the request's.

use crate::device::Choice;
use crate::install::{self, Installing};
use crate::jobs::{Backend, Jobs, Refusal, Request, State, MOST_PROMPT};
use crate::manifest::Manifest;
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The service's name in its health answer, which the editor checks.
pub const SERVICE: &str = "brickloft-generator";
/// The protocol's version, which the editor checks: 2 added Install and
/// the check stage.
pub const PROTOCOL: u64 = 2;

/// The Install action's part of the service.
pub struct Installer {
    /// the generator's folder, which the packs' paths are under
    pub folder: PathBuf,
    pub manifest: Manifest,
    pub fetch: Arc<dyn install::Fetch>,
    /// the packs offered, ticked, for this computer (`device::offer`)
    pub offer: Vec<&'static str>,
    /// the Install under way or last ended
    pub current: Mutex<Option<Arc<Installing>>>,
}

impl Installer {
    fn running(&self) -> bool {
        self.current.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|i| matches!(i.state(), install::State::Running(_)))
    }
}
/// The most read of a request's head.
const MOST_HEAD: usize = 8 << 10;
/// The most of a picture request's body: the old picture of an extension
/// as base64 PNG, at most 640 pixels along a side, is under 2 MB.
const MOST_PICTURE_BODY: usize = 8 << 20;
/// The most of any other body.
const MOST_BODY: usize = 4 << 10;

/// Everything the routes need.
pub struct Service<B: Backend> {
    /// `None` where no picture can be drawn: no device, or no models
    pub jobs: Option<Arc<Jobs<B>>>,
    pub token: String,
    pub port: u16,
    pub choice: Choice,
    /// what is not installed: `runtime`, `model`
    pub missing: Vec<String>,
    /// a file that failed its check against the built-in list, if one did
    pub refused: Option<String>,
    /// the computer's memory, bytes
    pub ram: u64,
    /// about how long a picture of the device's longest side takes, in
    /// seconds, with the model in memory: the processor's notice says it
    pub seconds: f64,
    pub installer: Installer,
    pub quit: AtomicBool,
}

/// A request as read.
#[derive(Debug, Default, PartialEq)]
pub struct Asked {
    pub method: String,
    pub path: String,
    pub host: Option<String>,
    pub origin: bool,
    pub token: Option<String>,
    pub length: Option<usize>,
    pub body: Vec<u8>,
}

/// An answer: status, type and body.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
}

fn json_answer(status: u16, v: Value) -> Answer {
    Answer { status, kind: "application/json", body: v.to_string().into_bytes() }
}

fn error(status: u16, code: &str) -> Answer {
    json_answer(status, json!({ "error": code }))
}

/// A request's head: method, path and the headers this service reads;
/// `Err` with a status if it is not one it takes.
pub fn head(text: &str) -> Result<Asked, u16> {
    let mut lines = text.split("\r\n");
    let mut first = lines.next().ok_or(400u16)?.split(' ');
    let (method, path, version) = (first.next().ok_or(400u16)?, first.next().ok_or(400u16)?, first.next().ok_or(400u16)?);
    if !version.starts_with("HTTP/1.") {
        return Err(400);
    }
    let mut asked = Asked { method: method.into(), path: path.into(), ..Asked::default() };
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "host" => asked.host = Some(value.into()),
            "origin" => asked.origin = true,
            "authorization" => asked.token = value.strip_prefix("Bearer ").map(|t| t.trim().to_string()),
            // (two lengths are refused: which one a server reads is how a request is smuggled past it)
            "content-length" if asked.length.is_some() => return Err(400),
            "content-length" => asked.length = Some(value.parse().map_err(|_| 400u16)?),
            // (a chunked request body is not read, so it is refused rather than misread)
            "transfer-encoding" => return Err(411),
            _ => {}
        }
    }
    Ok(asked)
}

/// Why a request is refused before its body is read, if it is.
pub fn refusal<B: Backend>(service: &Service<B>, asked: &Asked) -> Option<Answer> {
    let hosts = [format!("127.0.0.1:{}", service.port), format!("localhost:{}", service.port)];
    if asked.origin || !asked.host.as_ref().is_some_and(|h| hosts.contains(h)) {
        return Some(error(403, "forbidden"));
    }
    if asked.token.as_deref() != Some(service.token.as_str()) {
        return Some(error(401, "unauthorised"));
    }
    let most = if asked.path == "/v1/pictures" { MOST_PICTURE_BODY } else { MOST_BODY };
    match (asked.method.as_str(), asked.length) {
        ("POST", None) => Some(error(411, "bad_request")),
        (_, Some(n)) if n > most => Some(error(413, "bad_request")),
        _ => None,
    }
}

/// The answer to a request that passed [`refusal`].
pub fn route<B: Backend>(service: &Service<B>, asked: &Asked) -> Answer {
    let parts: Vec<&str> = asked.path.trim_start_matches('/').split('/').collect();
    match (asked.method.as_str(), parts.as_slice()) {
        ("GET", ["v1", "health"]) => health(service),
        ("POST", ["v1", "pictures"]) => picture(service, &asked.body),
        ("GET", ["v1", "jobs", id]) => job(service, id),
        ("POST", ["v1", "jobs", id, "cancel"]) => match &service.jobs {
            Some(jobs) if jobs.cancel(id) => json_answer(202, json!({})),
            _ => error(404, "not_found"),
        },
        ("GET", ["v1", "jobs", id, "picture"]) => match service.jobs.as_ref().and_then(|j| j.with(id, |job, _| (job.state.clone(), job.png.clone()))) {
            Some((State::Done, Some(png))) => Answer { status: 200, kind: "image/png", body: png },
            Some(_) => error(409, "not_done"),
            None => error(404, "not_found"),
        },
        ("POST", ["v1", "quit"]) => {
            service.quit.store(true, Ordering::Relaxed);
            json_answer(202, json!({}))
        }
        ("POST", ["v1", "install"]) => start_install(service, &asked.body),
        ("GET", ["v1", "install"]) => installing(service),
        ("POST", ["v1", "install", "cancel"]) => {
            if let Some(i) = service.installer.current.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                i.cancel.store(true, Ordering::Relaxed);
            }
            json_answer(202, json!({}))
        }
        _ => error(404, "not_found"),
    }
}

fn health<B: Backend>(service: &Service<B>) -> Answer {
    let c = &service.choice;
    let inst = &service.installer;
    let packs: Vec<Value> = inst.manifest.packs.iter().map(|p| json!({ "name": p.name, "installed": p.present(&inst.folder), "download": p.download(), "disk": p.disk() })).collect();
    let busy = service.jobs.as_ref().is_some_and(|j| j.busy()) || inst.running();
    // (from the times measured in the layout the model is in, once there are any)
    let side_mp = (c.most_side() as f64).powi(2) / 1e6;
    let seconds = service.jobs.as_ref().map_or(service.seconds, |j| j.seconds(side_mp));
    let mut v = json!({
        "service": SERVICE, "protocol": PROTOCOL, "version": env!("CARGO_PKG_VERSION"),
        "state": if busy { "busy" } else { "idle" },
        "device": c.code(), "why": c.why().code(), "most_side": c.most_side(),
        "seconds": (seconds * 10.0).round() / 10.0,
        "missing": service.missing,
        "packs": packs, "offer": inst.offer,
        "ram": service.ram, "disk_free": crate::probe::disk_free(&inst.folder),
    });
    if let Some(card) = c.card() {
        v["gpu"] = json!({ "name": card });
    }
    if let Some(file) = &service.refused {
        v["refused"] = json!(file);
    }
    if let Some(j) = &service.jobs {
        layout(&mut v, j.backend());
    }
    json_answer(200, v)
}

/// Where the model's weights are, and what memory is short if any
/// (`layout::Short::code`), for the editor's note of why pictures are slower.
fn layout<B: Backend>(v: &mut Value, b: &B) {
    if !b.layout().is_empty() {
        v["layout"] = json!(b.layout());
    }
    if let Some(short) = b.short() {
        v["short"] = json!(short);
    }
}

/// Start an Install of the packs the body names.
fn start_install<B: Backend>(service: &Service<B>, body: &[u8]) -> Answer {
    let inst = &service.installer;
    let names: Option<Vec<String>> = object(body).and_then(|m| m.get("packs")?.as_array()?.iter().map(|v| v.as_str().map(String::from)).collect());
    let Some(names) = names.filter(|n| !n.is_empty() && n.len() <= 8 && n.iter().all(|n| inst.manifest.pack(n).is_some())) else { return error(400, "bad_request") };
    if service.jobs.as_ref().is_some_and(|j| j.busy()) || inst.running() {
        return error(409, "busy");
    }
    let st = Arc::new(Installing::default());
    *inst.current.lock().unwrap_or_else(|e| e.into_inner()) = Some(st.clone());
    let (folder, manifest, fetch) = (inst.folder.clone(), inst.manifest.clone(), inst.fetch.clone());
    let _ = std::thread::Builder::new().name("install".into()).spawn(move || {
        let packs: Vec<&crate::manifest::Pack> = names.iter().filter_map(|n| manifest.pack(n)).collect();
        crate::engine::log::line("info", &format!("install: {}", names.join(", ")));
        match install::run(&folder, &packs, fetch.as_ref(), &st) {
            Ok(()) => crate::engine::log::line("info", "install: done"),
            Err(f) => crate::engine::log::line("warning", &format!("install: stopped ({}) on {}", f.code(), st.failed_on.lock().unwrap_or_else(|e| e.into_inner()))),
        }
    });
    json_answer(202, json!({}))
}

/// The Install's state.
fn installing<B: Backend>(service: &Service<B>) -> Answer {
    let current = service.installer.current.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(st) = current else { return json_answer(200, json!({ "state": "idle" })) };
    let (done, of) = st.counts();
    let mut v = json!({ "done": done, "of": of, "eta": (st.eta() * 10.0).round() / 10.0 });
    match st.state() {
        install::State::Running(phase) => (v["state"], v["stage"]) = (json!("running"), json!(phase.name())),
        install::State::Done => v["state"] = json!("done"),
        install::State::Failed(install::Failure::Cancelled) => v["state"] = json!("cancelled"),
        install::State::Failed(f) => {
            v["state"] = json!("failed");
            v["error"] = json!({ "code": f.code() });
        }
    }
    json_answer(200, v)
}

fn job<B: Backend>(service: &Service<B>, id: &str) -> Answer {
    let Some(jobs) = &service.jobs else { return error(404, "not_found") };
    jobs.with(id, |job, left| {
        let mut v = json!({ "state": job.state.name(), "stage": job.stage.name(), "done": job.done, "of": job.of, "eta": (left * 10.0).round() / 10.0, "attempt": job.attempt, "warm": job.warm() });
        if let State::Failed(code) = job.state {
            v["error"] = json!({ "code": code });
        }
        layout(&mut v, jobs.backend());
        json_answer(200, v)
    })
    .unwrap_or_else(|| error(404, "not_found"))
}

/// Read and check a picture request's body.
pub fn request(body: &[u8], most_side: u32) -> Result<Request, &'static str> {
    let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(body) else { return Err("bad_request") };
    let allowed = ["prompt", "seed", "width", "height", "image", "keep"];
    if map.keys().any(|k| !allowed.contains(&k.as_str())) {
        return Err("bad_request");
    }
    let prompt = map.get("prompt").and_then(Value::as_str).ok_or("bad_request")?.trim();
    if prompt.is_empty() {
        return Err("prompt_empty");
    }
    if prompt.chars().count() > MOST_PROMPT {
        return Err("prompt_too_long");
    }
    if prompt.chars().any(char::is_control) {
        return Err("bad_request");
    }
    let seed = map.get("seed").and_then(Value::as_u64).filter(|s| *s <= u32::MAX as u64).ok_or("bad_request")? as u32;
    let side = |k: &str| map.get(k).and_then(Value::as_u64).filter(|v| (256..=2048).contains(v) && v % 16 == 0).map(|v| v as u32).ok_or("bad_request");
    let (mut width, mut height) = (side("width")?, side("height")?);
    // (held to the device's longest side, in its proportions: the processor draws at 512)
    if width.max(height) > most_side {
        let k = most_side as f64 / width.max(height) as f64;
        let round = |v: u32| (((v as f64 * k) / 16.0).round() as u32 * 16).max(256);
        (width, height) = (round(width), round(height));
    }
    let extend = match (map.get("image"), map.get("keep")) {
        (None, None) => None,
        (Some(Value::String(b64)), Some(Value::Array(keep))) if keep.len() == 2 => {
            let keep: Vec<f64> = keep.iter().map(|v| v.as_f64().filter(|k| *k > 0.0 && *k <= 1.0)).collect::<Option<_>>().ok_or("bad_request")?;
            let png = crate::picture::unbase64(b64).ok_or("bad_request")?;
            let (rgb, w, h) = crate::picture::rgb(&png).ok_or("bad_request")?;
            Some((rgb, w, h, [keep[0], keep[1]]))
        }
        _ => return Err("bad_request"),
    };
    Ok(Request { prompt: prompt.to_string(), seed, width, height, extend })
}

fn picture<B: Backend>(service: &Service<B>, body: &[u8]) -> Answer {
    if matches!(service.choice, Choice::Unsupported(_)) {
        return error(503, "unsupported");
    }
    let Some(jobs) = &service.jobs else { return error(503, if service.refused.is_some() { "files_refused" } else { "models_missing" }) };
    if service.installer.running() {
        return error(409, "busy");
    }
    let request = match request(body, service.choice.most_side()) {
        Ok(r) => r,
        Err(code) => return error(400, code),
    };
    match jobs.submit(request) {
        Ok(id) => json_answer(202, json!({ "job": id })),
        Err(Refusal::Busy) => error(409, "busy"),
    }
}

/// Send `a`, its body chunked (see the editor's `mcp::respond` for why).
pub fn send(stream: &mut impl Write, a: &Answer) -> std::io::Result<()> {
    let reason = match a.status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        _ => "Service Unavailable",
    };
    write!(stream, "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nTransfer-Encoding: chunked\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", a.status, a.kind)?;
    for chunk in a.body.chunks(64 << 10) {
        write!(stream, "{:x}\r\n", chunk.len())?;
        stream.write_all(chunk)?;
        stream.write_all(b"\r\n")?;
    }
    stream.write_all(b"0\r\n\r\n")?;
    stream.flush()
}

/// Answer one connection.
fn serve<B: Backend>(service: &Service<B>, mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    // (the head, up to its blank line)
    let end = loop {
        if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
        if buf.len() > MOST_HEAD {
            let _ = send(&mut stream, &error(431, "bad_request"));
            return;
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    };
    let Ok(text) = std::str::from_utf8(&buf[..end]) else { return };
    let mut asked = match head(text) {
        Ok(a) => a,
        Err(status) => {
            let _ = send(&mut stream, &error(status, "bad_request"));
            return;
        }
    };
    if let Some(a) = refusal(service, &asked) {
        let _ = send(&mut stream, &a);
        return;
    }
    let length = asked.length.unwrap_or(0);
    let mut body = buf[end + 4..].to_vec();
    while body.len() < length {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => body.extend_from_slice(&chunk[..n]),
        }
    }
    body.truncate(length);
    asked.body = body;
    let _ = send(&mut stream, &route(service, &asked));
}

/// Listen on `listener` and answer each connection on a thread of its own
/// until `/v1/quit` or `stop` is set.
pub fn run<B: Backend>(service: Arc<Service<B>>, listener: TcpListener, stop: Arc<AtomicBool>) {
    for stream in listener.incoming() {
        if stop.load(Ordering::Relaxed) || service.quit.load(Ordering::Relaxed) {
            break;
        }
        let Ok(stream) = stream else { continue };
        let service = service.clone();
        let _ = std::thread::Builder::new().name("request".into()).spawn(move || serve(&service, stream));
    }
}

/// A JSON object's keys and values, for tests and the program.
pub fn object(body: &[u8]) -> Option<Map<String, Value>> {
    match serde_json::from_slice(body).ok()? {
        Value::Object(m) => Some(m),
        _ => None,
    }
}
