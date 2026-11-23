//! Renders of a tall round arched Cathedral window at three Lower arches'
//! heights, from a hidden editor, for `cathedral_sketches ... lower` to set
//! beside their sketches.
//!
//!   cargo run --release -p brickloft-editor --example arch_renders -- EXE OUT_DIR [RENDERER]
//!
//! Starts EXE (the editor, `brickloft`) hidden on a free port (`--claude
//! --hidden --port 0`, never the player's 7878), builds a filled round arch
//! of half width 50 springing at 150 (seed 5, 13th century), its
//! `lower_arches` 0, 60 and 100, looks at it straight on and writes
//! `OUT_DIR/render-arch-round-50-lowerL.png`; then quits it. RENDERER,
//! `gl` or `vulkan`, is passed on as `--renderer`. Each request is plain
//! HTTP to the editor's own port, as editor/tests/hidden.rs sends them.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// One JSON-RPC message to the editor, and its answer (a chunked body of one chunk).
fn post(port: u16, body: &serde_json::Value) -> serde_json::Value {
    let body = body.to_string();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the editor's port");
    stream.set_read_timeout(Some(Duration::from_secs(600))).unwrap();
    write!(stream, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 65536];
    while !bytes.ends_with(b"\r\n0\r\n\r\n") {
        let n = stream.read(&mut chunk).expect("the editor did not answer");
        assert!(n > 0, "the connection closed before the answer ended");
        bytes.extend_from_slice(&chunk[..n]);
    }
    let text = String::from_utf8(bytes).unwrap();
    let (_, body) = text.split_once("\r\n\r\n").unwrap();
    let (length, rest) = body.split_once("\r\n").unwrap();
    serde_json::from_str(&rest[..usize::from_str_radix(length, 16).unwrap()]).unwrap()
}

/// A tool called, and its answer's content.
fn call(port: u16, name: &str, arguments: serde_json::Value) -> serde_json::Value {
    let answer = post(port, &serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": name, "arguments": arguments}}));
    assert_eq!(answer["result"]["isError"], false, "{name}: {answer}");
    answer["result"]["content"].clone()
}

/// A tool's text answer read as JSON.
fn said(port: u16, name: &str) -> serde_json::Value {
    serde_json::from_str(call(port, name, serde_json::json!({}))[0]["text"].as_str().unwrap_or("{}")).unwrap()
}

/// Until nothing is being built behind the window.
fn settle(port: u16) {
    let start = Instant::now();
    while said(port, "get_jobs")["jobs"].as_array().is_some_and(|jobs| !jobs.is_empty()) {
        assert!(start.elapsed() < Duration::from_secs(600), "jobs did not finish");
        std::thread::sleep(Duration::from_millis(250));
    }
    std::thread::sleep(Duration::from_millis(1500));
}

/// Base64 to bytes (https://datatracker.ietf.org/doc/html/rfc4648#section-4).
fn unbase64(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("{} is not base64", c as char),
    };
    let mut out = Vec::new();
    for four in text.trim_end_matches('=').as_bytes().chunks(4) {
        let n = four.iter().enumerate().fold(0u32, |n, (k, c)| n | (value(*c) as u32) << (18 - 6 * k));
        out.extend_from_slice(&n.to_be_bytes()[1..four.len()]);
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (exe, dir) = (args.get(1).expect("the editor's program"), args.get(2).expect("an output folder"));
    let mut command = Command::new(exe);
    command.args(["--claude", "--hidden", "--port", "0", "--size", "1400x1400"]).env_remove("BRICKLOFT_MCP_PORT").stdout(Stdio::piped());
    if let Some(renderer) = args.get(3) {
        command.args(["--renderer", renderer]);
    }
    let mut editor = command.spawn().expect("the editor would not start");
    let mut lines = BufReader::new(editor.stdout.take().unwrap()).lines();
    let port: u16 = loop {
        let line = lines.next().expect("the editor closed before saying its port").unwrap();
        if let Some(port) = line.strip_prefix("brickloft mcp port ") {
            break port.trim().parse().unwrap();
        }
    };
    assert_ne!(port, 7878, "a hidden editor took the player's port");
    post(port, &serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}));
    let half = 50.0;
    let z = 3.0 * half + 0.5;
    for lower in [0, 60, 100] {
        let glass = format!("16,16,2,2,6,blocks,0,stained,cathedral,8,1,6,2,5,random,along,thirteenth,lancets,{lower}");
        let settings = serde_json::json!({"form": "arch round", "points": format!("{},0.5,{z}; {},0.5,{z}", -half - 0.5, half + 0.5), "thick": 4, "depth": 3, "fill": true, "legs": "0,0,0,none", "glass": glass});
        call(port, "add_form", serde_json::json!({"settings": settings}));
        while said(port, "get_workspace")["forms"].as_array().map_or(0, Vec::len) > 1 {
            call(port, "remove_form", serde_json::json!({"index": 1}));
        }
        settle(port);
        let form = &said(port, "get_workspace")["forms"][0];
        println!("lower {lower}: {} bricks, glass {}", form["bricks"], form["settings"]["glass"]);
        let (lo, hi) = (&form["box_in_world"]["low"], &form["box_in_world"]["high"]);
        let mid: Vec<f64> = (0..3).map(|k| (lo[k].as_f64().unwrap() + hi[k].as_f64().unwrap()) / 2.0).collect();
        let size = (0..3).map(|k| hi[k].as_f64().unwrap() - lo[k].as_f64().unwrap()).fold(0.0, f64::max);
        // (straight on from the side the glass faces, the camera moved left with its target so that the window
        // stands in the middle of the view right of the panel)
        let shift = 0.3 * size;
        call(port, "move_camera", serde_json::json!({"path": [{"position": [mid[0] - shift, mid[1] - 2.1 * size, mid[2] + 0.05 * size], "look_at": [mid[0] - shift, mid[1], mid[2]]}]}));
        settle(port);
        let shot = call(port, "take_screenshot", serde_json::json!({"max_width": 1400}));
        let png = shot.as_array().and_then(|parts| parts.iter().find(|p| p["type"] == "image")).and_then(|p| p["data"].as_str()).expect("no picture came");
        std::fs::write(format!("{dir}/render-arch-round-50-lower{lower}.png"), unbase64(png)).unwrap();
    }
    call(port, "quit", serde_json::json!({}));
    let asked = Instant::now();
    while editor.try_wait().unwrap().is_none() {
        if asked.elapsed() > Duration::from_secs(30) {
            let _ = editor.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
