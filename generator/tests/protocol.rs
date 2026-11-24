//! The protocol and the life of a job, with a stand-in for the model: the
//! service on a port of its own on the loopback, asked as the editor asks
//! (`editor/src/generator.rs`), with no model, no DLL and no graphics card.

use brickloft_generator::device::{Choice, Why};
use brickloft_generator::eta::{Stage, Times};
use brickloft_generator::http::{self, Service};
use brickloft_generator::jobs::{Backend, Drawn, Event, Failure, Jobs, Request};
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// A model that draws a flat picture of the seed's grey in `steps` steps,
/// each `step` long, reporting as the real one does; or fails with `fail`.
struct StandIn {
    step: Duration,
    cancelled: AtomicBool,
    fail: Option<Failure>,
    seen: Mutex<Vec<Request>>,
}

impl Backend for StandIn {
    fn draw(&self, r: &Request, report: &mut dyn FnMut(Event)) -> Result<Drawn, Failure> {
        self.cancelled.store(false, Ordering::Relaxed);
        self.seen.lock().unwrap().push(r.clone());
        report(Event { stage: Stage::Load, done: 0, of: 2 });
        report(Event { stage: Stage::Load, done: 2, of: 2 });
        report(Event { stage: Stage::Encode, done: 0, of: 1 });
        if let Some(f) = self.fail {
            return Err(f);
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
        Ok(Drawn { width: r.width, height: r.height, rgb: vec![(r.seed % 256) as u8; (r.width * r.height * 3) as usize] })
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

struct Running {
    port: u16,
    service: Arc<Service<StandIn>>,
}

fn start(step_ms: u64, fail: Option<Failure>, choice: Choice) -> Running {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let backend = StandIn { step: Duration::from_millis(step_ms), cancelled: AtomicBool::new(false), fail, seen: Mutex::new(Vec::new()) };
    let times = Times { before: 1.0, step_per_mp: 0.5, decode_per_mp: 0.1 };
    let jobs = Jobs::new(backend, times, 8, Box::new(|_| {}));
    let service = Arc::new(Service { jobs: Some(jobs), token: TOKEN.into(), port, choice, missing: Vec::new(), quit: AtomicBool::new(false) });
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
    assert_eq!((health["service"].as_str(), health["protocol"].as_u64()), (Some("brickloft-generator"), Some(1)));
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
    let r = start(1, Some(Failure::NotEnoughMemory), Choice::Cuda("card".into()));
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
fn quit_is_taken_only_with_the_token() {
    let r = start(1, None, Choice::Cuda("card".into()));
    assert_eq!(ask(r.port, "POST", "/v1/quit", Some(&json!({})), &format!("Host: 127.0.0.1:{}\r\n", r.port)).0, 401);
    assert!(!r.service.quit.load(Ordering::Relaxed));
    assert_eq!(editor(r.port, "POST", "/v1/quit", Some(&json!({}))).0, 202);
    assert!(r.service.quit.load(Ordering::Relaxed));
}
