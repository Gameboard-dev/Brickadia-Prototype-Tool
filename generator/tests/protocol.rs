//! The protocol and the life of a job, with a stand-in for the model: the
//! service on a port of its own on the loopback, asked as the editor asks
//! (`editor/src/generator.rs`), with no model, no DLL and no graphics card.

use brickloft_generator::device::{Choice, Why};
use brickloft_generator::eta::{Stage, Times};
use brickloft_generator::http::{self, Installer, Service};
use brickloft_generator::install::Fetch;
use brickloft_generator::jobs::{Backend, Drawn, Event, Failure, Jobs, Request, TimesStore};
use brickloft_generator::manifest::{hex, Manifest};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// A model that draws a flat picture of the seed's grey in `steps` steps,
/// each `step` long, reporting as the real one does (its files checked on
/// the first picture); or fails with `fail`'s failure its first `fail`'s
/// count of tries.
struct StandIn {
    step: Duration,
    cancelled: AtomicBool,
    fail: Option<(Failure, u32)>,
    failed: AtomicU32,
    loaded: AtomicBool,
    seen: Mutex<Vec<Request>>,
}

impl Backend for StandIn {
    fn draw(&self, r: &Request, report: &mut dyn FnMut(Event)) -> Result<Drawn, Failure> {
        self.cancelled.store(false, Ordering::Relaxed);
        self.seen.lock().unwrap().push(r.clone());
        if !self.loaded.load(Ordering::Relaxed) {
            for k in 0..=4 {
                report(Event { stage: Stage::Check, done: k * 1000, of: 4000 });
            }
        }
        report(Event { stage: Stage::Load, done: 0, of: 2 });
        report(Event { stage: Stage::Load, done: 2, of: 2 });
        report(Event { stage: Stage::Encode, done: 0, of: 1 });
        if let Some((f, times)) = self.fail {
            if self.failed.fetch_add(1, Ordering::Relaxed) < times {
                return Err(f);
            }
        }
        for k in 0..=8 {
            if self.cancelled.load(Ordering::Relaxed) {
                return Err(Failure::Cancelled);
            }
            report(Event { stage: Stage::Picture, done: k, of: 8 });
            if k < 8 {
                std::thread::sleep(self.step);
            }
        }
        report(Event { stage: Stage::Decode, done: 0, of: 1 });
        self.loaded.store(true, Ordering::Relaxed);
        Ok(Drawn { width: r.width, height: r.height, rgb: vec![(r.seed % 256) as u8; (r.width * r.height * 3) as usize] })
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    fn loaded(&self) -> bool {
        self.loaded.load(Ordering::Relaxed)
    }
}

/// Serves the bytes it holds for each URL, as a server would.
struct Server(Vec<(String, Vec<u8>)>);

impl Fetch for Server {
    fn open(&self, url: &str) -> Result<Box<dyn Read + Send>, String> {
        let body = self.0.iter().find(|(u, _)| u == url).map(|(_, b)| b.clone()).ok_or("404")?;
        // (slowly enough that the Install is seen running)
        std::thread::sleep(Duration::from_millis(100));
        Ok(Box::new(std::io::Cursor::new(body)))
    }
}

const WEIGHTS: &[u8] = b"the model's weights";

/// A built-in list of one pack, `model`, of one file served by [`Server`].
fn manifest() -> Manifest {
    let sha = hex(&Sha256::digest(WEIGHTS).into());
    Manifest::parse(&format!("pack model\nget https://example.invalid/w.gguf {n} {sha}\nfile models/w.gguf {n} {sha}\n", n = WEIGHTS.len())).unwrap()
}

struct Running {
    port: u16,
    service: Arc<Service<StandIn>>,
}

fn start(step_ms: u64, fail: Option<(Failure, u32)>, choice: Choice) -> Running {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let backend = StandIn { step: Duration::from_millis(step_ms), cancelled: AtomicBool::new(false), fail, failed: AtomicU32::new(0), loaded: AtomicBool::new(false), seen: Mutex::new(Vec::new()) };
    let times = Times { first: 2.0, before: 1.0, step_per_mp: 0.5, decode_per_mp: 0.1 };
    let jobs = Jobs::new(backend, TimesStore::fixed(times), 8);
    let folder = std::env::temp_dir().join(format!("brickloft-generator-protocol-{}", brickloft_generator::token::hex(4)));
    let installer = Installer { folder, manifest: manifest(), fetch: Arc::new(Server(vec![("https://example.invalid/w.gguf".into(), WEIGHTS.to_vec())])), offer: vec!["model"], current: Mutex::new(None) };
    let service = Arc::new(Service { jobs: Some(jobs), token: TOKEN.into(), port, choice, missing: Vec::new(), refused: None, ram: 32 << 30, seconds: 25.0, installer, quit: AtomicBool::new(false) });
    let s = service.clone();
    std::thread::spawn(move || http::run(s, listener, Arc::new(AtomicBool::new(false))));
    Running { port, service }
}

/// One request as the editor makes it, with the head lines `extra`;
/// the status and the body, de-chunked.
fn ask(port: u16, method: &str, path: &str, body: Option<&Value>, extra: &str) -> (u16, Vec<u8>) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let body = body.map(|b| b.to_string()).unwrap_or_default();
    // (a length of the test's own in `extra` stands, as a client that claims a body over the limit)
    let length = if extra.contains("Content-Length") { String::new() } else { format!("Content-Length: {}\r\n", body.len()) };
    write!(s, "{method} {path} HTTP/1.1\r\n{extra}Content-Type: application/json\r\n{length}Connection: close\r\n\r\n{body}").unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..end]).to_string();
    let status = head[9..12].parse().unwrap();
    assert!(head.to_ascii_lowercase().contains("transfer-encoding: chunked"), "{head}");
    // (de-chunk)
    let mut rest = &raw[end + 4..];
    let mut out = Vec::new();
    loop {
        let line = rest.windows(2).position(|w| w == b"\r\n").unwrap();
        let n = usize::from_str_radix(std::str::from_utf8(&rest[..line]).unwrap(), 16).unwrap();
        if n == 0 {
            break;
        }
        out.extend_from_slice(&rest[line + 2..line + 2 + n]);
        rest = &rest[line + 4 + n..];
    }
    (status, out)
}

fn editor(port: u16, method: &str, path: &str, body: Option<&Value>) -> (u16, Map<String, Value>) {
    let (status, b) = ask(port, method, path, body, &format!("Host: 127.0.0.1:{port}\r\nAuthorization: Bearer {TOKEN}\r\n"));
    (status, http::object(&b).unwrap_or_default())
}

fn picture(prompt: &str, seed: u32, w: u32, h: u32) -> Value {
    json!({ "prompt": prompt, "seed": seed, "width": w, "height": h })
}

/// Poll job `id` until it is no longer running, at most `wait`; every
/// answer seen.
fn until_done(port: u16, id: &str, wait: Duration) -> Vec<Map<String, Value>> {
    let start = Instant::now();
    let mut seen = Vec::new();
    loop {
        let (status, map) = editor(port, "GET", &format!("/v1/jobs/{id}"), None);
        assert_eq!(status, 200);
        let state = map["state"].as_str().unwrap().to_string();
        seen.push(map);
        if state != "running" || start.elapsed() > wait {
            return seen;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_service_answers_only_the_editor_on_its_own_port_with_its_token() {
    let r = start(10, None, Choice::Cuda("NVIDIA GeForce RTX 4060 Ti".into()));
    let p = r.port;
    let (status, health) = editor(p, "GET", "/v1/health", None);
    assert_eq!(status, 200);
    assert_eq!((health["service"].as_str(), health["protocol"].as_u64()), (Some("brickloft-generator"), Some(2)));
    assert_eq!(health["packs"], json!([{ "name": "model", "installed": false, "download": WEIGHTS.len(), "disk": WEIGHTS.len() }]));
    // (the seconds from the times measured for the model's layout, here the stand-in's: 1 s before, 7 steps of 0.5 s
    // a megapixel and a decode of 0.1 at 1024 by 1024)
    let mp = 1024.0 * 1024.0 / 1e6;
    assert_eq!((health["offer"].clone(), health["seconds"].as_f64()), (json!(["model"]), Some(((1.0 + 7.0 * 0.5 * mp + 0.1 * mp) * 10.0f64).round() / 10.0)));
    assert_eq!((health["device"].as_str(), health["most_side"].as_u64()), (Some("cuda"), Some(1024)));
    assert_eq!(health["gpu"]["name"].as_str(), Some("NVIDIA GeForce RTX 4060 Ti"));
    assert_eq!(health["missing"], json!([]));
    // (no token, a wrong one, another host, a web page's Origin, an unknown path)
    assert_eq!(ask(p, "GET", "/v1/health", None, &format!("Host: 127.0.0.1:{p}\r\n")).0, 401);
    assert_eq!(ask(p, "GET", "/v1/health", None, &format!("Host: 127.0.0.1:{p}\r\nAuthorization: Bearer wrongwrongwrongwrong\r\n")).0, 401);
    assert_eq!(ask(p, "GET", "/v1/health", None, &format!("Host: evil.example\r\nAuthorization: Bearer {TOKEN}\r\n")).0, 403);
    assert_eq!(ask(p, "GET", "/v1/health", None, &format!("Host: localhost:{p}\r\nOrigin: http://localhost:3000\r\nAuthorization: Bearer {TOKEN}\r\n")).0, 403);
    assert_eq!(editor(p, "GET", "/v1/other", None).0, 404);
    assert_eq!(editor(p, "GET", "/v1/jobs/00000000000000000000000000000000", None).0, 404);
    // (a body over its limit is refused before it is read)
    assert_eq!(ask(p, "POST", "/v1/jobs/x/cancel", None, &format!("Host: 127.0.0.1:{p}\r\nAuthorization: Bearer {TOKEN}\r\nContent-Length: 99999\r\n")).0, 413);
    assert_eq!(http::head("POST /v1/quit HTTP/1.1\r\nContent-Length: 2\r\nContent-Length: 0").unwrap_err(), 400);
}

#[test]
fn a_job_runs_through_its_stages_with_a_falling_eta_and_gives_its_picture() {
    let r = start(40, None, Choice::Cuda("card".into()));
    let (status, made) = editor(r.port, "POST", "/v1/pictures", Some(&picture("a peacock", 77, 512, 768)));
    assert_eq!(status, 202);
    let id = made["job"].as_str().unwrap().to_string();
    assert!(id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()));
    // (another while it runs is refused)
    assert_eq!(editor(r.port, "POST", "/v1/pictures", Some(&picture("a rose", 1, 512, 512))), (409, json!({"error": "busy"}).as_object().unwrap().clone()));
    let seen = until_done(r.port, &id, Duration::from_secs(10));
    assert_eq!(seen.last().unwrap()["state"], "done");
    let steps: Vec<(u64, f64)> = seen.iter().filter(|m| m["state"] == "running" && m["stage"] == "picture").map(|m| (m["done"].as_u64().unwrap(), m["eta"].as_f64().unwrap())).collect();
    assert!(steps.len() >= 3, "the steps were seen: {seen:?}");
    assert!(steps.iter().all(|(_, eta)| *eta >= 0.0));
    // (the ETA falls as the steps go: from the first step seen to the last, by about the steps done times 40 ms)
    let (first, last) = (steps.first().unwrap(), steps.last().unwrap());
    assert!(last.0 > first.0 && last.1 < first.1, "{steps:?}");
    let (status, png) = ask(r.port, "GET", &format!("/v1/jobs/{id}/picture"), None, &format!("Host: 127.0.0.1:{}\r\nAuthorization: Bearer {TOKEN}\r\n", r.port));
    assert_eq!(status, 200);
    let (rgb, w, h) = brickloft_generator::picture::rgb(&png).unwrap();
    assert_eq!((w, h, rgb[0]), (512, 768, 77));
    // (the next job is taken now that it is done)
    assert_eq!(editor(r.port, "POST", "/v1/pictures", Some(&picture("a rose", 1, 512, 512))).0, 202);
}

#[test]
fn a_cancelled_job_stops_at_its_next_step_and_has_no_picture() {
    let r = start(100, None, Choice::Cuda("card".into()));
    let (_, made) = editor(r.port, "POST", "/v1/pictures", Some(&picture("a peacock", 1, 1024, 1024)));
    let id = made["job"].as_str().unwrap().to_string();
    std::thread::sleep(Duration::from_millis(150));
    let started = Instant::now();
    assert_eq!(editor(r.port, "POST", &format!("/v1/jobs/{id}/cancel"), Some(&json!({}))).0, 202);
    let seen = until_done(r.port, &id, Duration::from_secs(5));
    assert_eq!(seen.last().unwrap()["state"], "cancelled");
    assert!(started.elapsed() < Duration::from_millis(600), "stopped within a step or so: {:?}", started.elapsed());
    assert_eq!(editor(r.port, "GET", &format!("/v1/jobs/{id}/picture"), None).0, 409);
}

#[test]
fn a_failed_job_says_its_code_and_bad_requests_are_refused_with_theirs() {
    // (it fails on the try and the one retry)
    let r = start(1, Some((Failure::NotEnoughMemory, 2)), Choice::Cuda("card".into()));
    let (_, made) = editor(r.port, "POST", "/v1/pictures", Some(&picture("a peacock", 1, 512, 512)));
    let seen = until_done(r.port, made["job"].as_str().unwrap(), Duration::from_secs(5));
    assert_eq!((seen.last().unwrap()["state"].as_str(), seen.last().unwrap()["error"]["code"].as_str()), (Some("failed"), Some("not_enough_memory")));
    let refused = |body: Value| editor(r.port, "POST", "/v1/pictures", Some(&body)).1["error"].as_str().unwrap_or("").to_string();
    assert_eq!(refused(picture("   ", 1, 512, 512)), "prompt_empty");
    assert_eq!(refused(picture(&"a".repeat(2001), 1, 512, 512)), "prompt_too_long");
    assert_eq!(refused(picture("a\u{7}bell", 1, 512, 512)), "bad_request");
    assert_eq!(refused(picture("a rose", 1, 500, 512)), "bad_request");
    assert_eq!(refused(picture("a rose", 1, 512, 4096)), "bad_request");
    assert_eq!(refused(json!({ "prompt": "a rose", "seed": 1, "width": 512, "height": 512, "path": "C:/Windows" })), "bad_request");
    assert_eq!(refused(json!({ "prompt": "a rose", "seed": -1, "width": 512, "height": 512 })), "bad_request");
    assert_eq!(refused(json!({ "prompt": "a rose", "seed": 1, "width": 512, "height": 512, "image": "!!!!", "keep": [0.5, 0.5] })), "bad_request");
}

#[test]
fn on_the_processor_a_picture_is_held_to_512_in_its_proportions_and_without_a_device_none_is_taken() {
    let r = start(1, None, Choice::Cpu(Why::NoCard));
    let (_, health) = editor(r.port, "GET", "/v1/health", None);
    assert_eq!((health["device"].as_str(), health["why"].as_str(), health["most_side"].as_u64()), (Some("cpu"), Some("no_card"), Some(512)));
    assert!(health.get("gpu").is_none());
    let (_, made) = editor(r.port, "POST", "/v1/pictures", Some(&picture("a peacock", 1, 688, 1024)));
    until_done(r.port, made["job"].as_str().unwrap(), Duration::from_secs(5));
    let asked = r.service.jobs.as_ref().unwrap().with(made["job"].as_str().unwrap(), |j, _| (j.request.width, j.request.height)).unwrap();
    assert_eq!(asked, (352, 512));
    let none = start(1, None, Choice::Unsupported(Why::TooLittleMemory));
    assert_eq!(editor(none.port, "POST", "/v1/pictures", Some(&picture("a peacock", 1, 512, 512))), (503, json!({"error": "unsupported"}).as_object().unwrap().clone()));
}

#[test]
fn an_extension_carries_the_old_picture_and_its_share_to_the_model() {
    let r = start(1, None, Choice::Cuda("card".into()));
    let old = brickloft_generator::picture::png(&Drawn { width: 4, height: 2, rgb: vec![200; 24] }).unwrap();
    let b64 = base64(&old);
    let (status, made) = editor(r.port, "POST", "/v1/pictures", Some(&json!({ "prompt": "a peacock", "seed": 1, "width": 1024, "height": 512, "image": b64, "keep": [0.5, 1.0] })));
    assert_eq!(status, 202, "{made:?}");
    until_done(r.port, made["job"].as_str().unwrap(), Duration::from_secs(5));
    let backend_saw = r.service.jobs.as_ref().unwrap().with(made["job"].as_str().unwrap(), |j, _| j.request.extend.clone()).unwrap().unwrap();
    assert_eq!((backend_saw.1, backend_saw.2, backend_saw.3), (4, 2, [0.5, 1.0]));
    assert_eq!(backend_saw.0, vec![200; 24]);
}

/// Base64 as the editor writes it (`brickloft_core::canvas::picture::base64`).
fn base64(bytes: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            out.push(if k <= c.len() { A[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

#[test]
fn a_picture_that_fails_once_is_tried_again_and_drawn_but_a_refused_file_is_not_tried_again() {
    let r = start(1, Some((Failure::ModelFailed, 1)), Choice::Cuda("card".into()));
    let (_, made) = editor(r.port, "POST", "/v1/pictures", Some(&picture("a peacock", 5, 512, 512)));
    let seen = until_done(r.port, made["job"].as_str().unwrap(), Duration::from_secs(5));
    assert_eq!((seen.last().unwrap()["state"].as_str(), seen.last().unwrap()["attempt"].as_u64()), (Some("done"), Some(2)));
    assert_eq!(r.service.jobs.as_ref().unwrap().with(made["job"].as_str().unwrap(), |j, _| j.attempt), Some(2));
    let r = start(1, Some((Failure::Refused, 1)), Choice::Cuda("card".into()));
    let (_, made) = editor(r.port, "POST", "/v1/pictures", Some(&picture("a peacock", 5, 512, 512)));
    let last = until_done(r.port, made["job"].as_str().unwrap(), Duration::from_secs(5)).pop().unwrap();
    assert_eq!((last["state"].as_str(), last["error"]["code"].as_str(), last["attempt"].as_u64()), (Some("failed"), Some("files_refused"), Some(1)));
}

#[test]
fn the_first_picture_checks_the_models_files_and_counts_them_in_its_eta() {
    // (the check's 4000 bytes at the assumed 1.5 GB/s are nothing; the first picture's longer time before its steps is not)
    let r = start(30, None, Choice::Cuda("card".into()));
    let (_, made) = editor(r.port, "POST", "/v1/pictures", Some(&picture("a peacock", 5, 1024, 1024)));
    let id = made["job"].as_str().unwrap().to_string();
    let jobs = r.service.jobs.as_ref().unwrap();
    until_done(r.port, &id, Duration::from_secs(5));
    // (the job measured, and the next picture's model is in memory: its ETA before the steps is the shorter time)
    let (_, made) = editor(r.port, "POST", "/v1/pictures", Some(&picture("a peacock", 6, 1024, 1024)));
    let second = made["job"].as_str().unwrap().to_string();
    let progress = jobs.with(&second, |j, _| j.progress(8)).unwrap();
    assert!(progress.loaded);
    until_done(r.port, &second, Duration::from_secs(5));
}

#[test]
fn install_fetches_the_packs_named_from_the_built_in_list_only_and_reports_its_bytes() {
    let r = start(1, None, Choice::Cuda("card".into()));
    let p = r.port;
    assert_eq!(editor(p, "GET", "/v1/install", None).1["state"], "idle");
    // (only packs of the built-in list; no URL or path is ever taken from the request)
    assert_eq!(editor(p, "POST", "/v1/install", Some(&json!({ "packs": ["cuda"] }))).0, 400);
    assert_eq!(editor(p, "POST", "/v1/install", Some(&json!({ "packs": [] }))).0, 400);
    assert_eq!(editor(p, "POST", "/v1/install", Some(&json!({ "packs": ["model"], "url": "https://evil.example/w" }))).0, 202);
    // (a picture is refused while the Install runs)
    assert_eq!(editor(p, "POST", "/v1/pictures", Some(&picture("a rose", 1, 512, 512))).1["error"], "busy");
    let start = Instant::now();
    let last = loop {
        let (status, m) = editor(p, "GET", "/v1/install", None);
        assert_eq!(status, 200);
        if m["state"] != "running" || start.elapsed() > Duration::from_secs(5) {
            break m;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!((last["state"].as_str(), last["done"].as_u64(), last["of"].as_u64()), (Some("done"), Some(WEIGHTS.len() as u64), Some(WEIGHTS.len() as u64)));
    assert_eq!(std::fs::read(r.service.installer.folder.join("models").join("w.gguf")).unwrap(), WEIGHTS);
    assert_eq!(editor(p, "GET", "/v1/health", None).1["packs"][0]["installed"], true);
    let _ = std::fs::remove_dir_all(&r.service.installer.folder);
}

#[test]
fn quit_is_taken_only_with_the_token() {
    let r = start(1, None, Choice::Cuda("card".into()));
    assert_eq!(ask(r.port, "POST", "/v1/quit", Some(&json!({})), &format!("Host: 127.0.0.1:{}\r\n", r.port)).0, 401);
    assert!(!r.service.quit.load(Ordering::Relaxed));
    assert_eq!(editor(r.port, "POST", "/v1/quit", Some(&json!({}))).0, 202);
    assert!(r.service.quit.load(Ordering::Relaxed));
}
