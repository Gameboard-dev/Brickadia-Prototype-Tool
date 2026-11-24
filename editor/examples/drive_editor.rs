//! Drive a hidden editor through a script of steps and save its pictures:
//! for taking the pictures of a change in the editor itself, as the player
//! sees it, without a window on anyone's screen (docs/development.md, "Run
//! it hidden, for tests"; the user, 2026-11-18, on agents' windows).
//!
//!   cargo run --release -p brickloft-editor --example drive_editor -- EXE SCRIPT [--renderer vulkan] [--size WxH]
//!
//! `EXE` is the editor to start (`target/release/brickloft.exe` of a
//! build), which is started with `--claude --hidden --port 0` and told to
//! quit at the end, or killed if the script fails. `SCRIPT` is a text
//! file of steps, one a line; a picture's path is from the script's own
//! folder. A line starting `#` is a note.
//!
//! - `lawn LONG WIDE`: a lawn of that size with square corners, the only
//!   form in the workspace (the last one's plants cleared first).
//! - `grass NAME=VALUE ...`: the lawn's grass settings by name, as
//!   add_form's description lists them (`@grass_names@`); a range's two
//!   values are `NAME_min` and `NAME_max`.
//! - `randomize SEED [FOLIAGE]`: randomize_lawn on the lawn, facing 270
//!   (towards the camera `look` puts south of it), then waits for its plants.
//! - `look X Y Z`: the camera at the first form's middle plus X, Y and Z
//!   times half its box's diagonal, looking at the middle; `lookall X Y Z`
//!   the same about every form's box, `lookfirst N X Y Z` about the first N.
//! - `lookpoint WHAT N DX DY DZ`: the camera DX, DY and DZ from the Nth
//!   added point of the first form of a kind, looking at it: WHAT is `head`
//!   (a river's first point), `river` (any river point), `pond` (a pond's
//!   touch) or `shore` (a point of a pond's shore). `movepoint WHAT N DX DY`:
//!   that point moved by DX and DY with move_pull_point, as a drag moves it.
//! - `call TOOL JSON`: any tool, with its arguments as JSON on the line.
//! - `drop KIND`: every form of that kind (`landscape`, `tree`, ...) taken
//!   out, but the last.
//! - `wait`: until get_jobs lists no job.
//! - `shot PATH [nopanel]`: a picture of the window, saved as PNG.
//! - `cancel WORD` after `randomize-nowait SEED FOLIAGE MS`: Randomize, a
//!   wait of MS milliseconds, and cancel_job with WORD (for a picture of
//!   what a cancel keeps).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The editor, killed if the script ends before it has quit.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

/// One editor on its port, and the number of its next message.
struct Editor {
    port: u16,
    id: u64,
}

impl Editor {
    /// One message posted, and the JSON answered (as `editor/tests/hidden.rs` posts).
    fn post(&mut self, method: &str, params: serde_json::Value) -> serde_json::Value {
        self.id += 1;
        let body = serde_json::json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params}).to_string();
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).expect("the editor is not listening");
        stream.set_read_timeout(Some(Duration::from_secs(600))).unwrap();
        write!(stream, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n\r\n{body}", self.port, body.len()).unwrap();
        let mut bytes = Vec::new();
        let mut chunk = [0u8; 65536];
        while !bytes.ends_with(b"\r\n0\r\n\r\n") {
            let n = stream.read(&mut chunk).expect("the editor did not answer");
            assert!(n > 0, "the connection closed before the answer ended");
            bytes.extend_from_slice(&chunk[..n]);
        }
        let text = String::from_utf8(bytes).unwrap();
        let (_, body) = text.split_once("\r\n\r\n").unwrap();
        // (chunked: each chunk's length in hexadecimal, then the chunk)
        let (mut rest, mut whole) = (body, String::new());
        while let Some((length, after)) = rest.split_once("\r\n") {
            let n = usize::from_str_radix(length.trim(), 16).unwrap_or(0);
            if n == 0 {
                break;
            }
            whole.push_str(&after[..n]);
            rest = &after[n + 2..];
        }
        serde_json::from_str(&whole).unwrap_or_else(|e| panic!("{e}: {whole}"))
    }

    /// A tool called: its answer's content, or the script stops with why.
    fn call(&mut self, name: &str, arguments: serde_json::Value) -> serde_json::Value {
        let answer = self.post("tools/call", serde_json::json!({"name": name, "arguments": arguments}));
        if answer["result"]["isError"] != false {
            panic!("{name} failed: {answer}");
        }
        answer["result"]["content"].clone()
    }

    /// A tool's text answer, read as JSON.
    fn json(&mut self, name: &str, arguments: serde_json::Value) -> serde_json::Value {
        let content = self.call(name, arguments);
        serde_json::from_str(content[0]["text"].as_str().unwrap_or("null")).unwrap_or(serde_json::Value::Null)
    }

    /// Until no job is under way, and a moment for the frame to catch up.
    fn wait(&mut self) {
        let began = Instant::now();
        while self.json("get_jobs", serde_json::json!({}))["jobs"].as_array().is_some_and(|jobs| !jobs.is_empty()) {
            assert!(began.elapsed() < Duration::from_secs(900), "jobs still under way after 15 minutes");
            std::thread::sleep(Duration::from_millis(250));
        }
        std::thread::sleep(Duration::from_millis(600));
    }

    /// The lawn's grass settings by name.
    fn grass(&mut self, set: &[(&str, &str)]) {
        let tools = self.post("tools/list", serde_json::json!({}));
        let text = tools["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == "add_form").unwrap()["description"].as_str().unwrap().to_string();
        let names: Vec<&str> = text.split("landscape` form's own settings, as text `").nth(1).and_then(|s| s.split('`').next()).expect("no grass names in add_form's description").split(',').collect();
        let workspace = self.json("get_workspace", serde_json::json!({}));
        let mut line: Vec<String> = workspace["forms"][0]["settings"]["grass"].as_str().expect("the first form is no lawn").split(',').map(str::to_string).collect();
        for (name, value) in set {
            let at = names.iter().position(|n| n == name).unwrap_or_else(|| panic!("no grass setting {name}: {names:?}"));
            line[at] = value.to_string();
        }
        self.call("update_form", serde_json::json!({"index": 0, "settings": {"grass": line.join(",")}}));
        self.wait();
    }
}

/// Bytes from base64 (<https://datatracker.ietf.org/doc/html/rfc4648#section-4>).
fn unbase64(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let mut out = Vec::new();
    for four in text.trim_end_matches('=').as_bytes().chunks(4) {
        let n = four.iter().enumerate().fold(0u32, |n, (k, c)| n | (value(*c) as u32) << (18 - 6 * k));
        out.extend_from_slice(&n.to_be_bytes()[1..four.len()]);
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(exe), Some(script)) = (args.first(), args.get(1)) else {
        eprintln!("usage: drive_editor EXE SCRIPT [--renderer vulkan] [--size WxH]");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(script).unwrap_or_else(|e| panic!("could not read {script}: {e}"));
    let folder = std::path::Path::new(script).parent().unwrap().to_path_buf();
    let mut child = Command::new(exe).args(["--claude", "--hidden", "--port", "0"]).args(&args[2..]).env_remove("BRICKLOFT_MCP_PORT").stdout(Stdio::piped()).spawn().unwrap_or_else(|e| panic!("could not start {exe}: {e}"));
    let out = child.stdout.take().unwrap();
    let mut running = Running(child);
    let mut lines = BufReader::new(out).lines();
    let port: u16 = loop {
        let line = lines.next().expect("the editor ended before it said its port").unwrap();
        if let Some(port) = line.strip_prefix("brickloft mcp port ") {
            break port.trim().parse().unwrap();
        }
    };
    assert_ne!(port, 7878, "a hidden editor took the player's port");
    std::thread::spawn(move || lines.for_each(drop));
    let mut e = Editor { port, id: 0 };
    e.post("initialize", serde_json::json!({"protocolVersion": "2025-06-18"}));
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        println!("> {line}");
        let (step, rest) = line.split_once(' ').unwrap_or((line, ""));
        let words: Vec<&str> = rest.split_whitespace().collect();
        let number = |k: usize| words[k].parse::<f64>().unwrap_or_else(|_| panic!("{line}: word {k} is no number"));
        match step {
            "lawn" => {
                let (x, y) = (number(0) / 2.0, number(1) / 2.0);
                let _ = e.post("tools/call", serde_json::json!({"name": "clear_plants", "arguments": {"index": 0}}));
                e.call("add_form", serde_json::json!({"settings": {"form": "landscape", "points": [[-x + 0.5, -y + 0.5, 0.5], [x + 0.5, -y + 0.5, 0.5], [x + 0.5, y + 0.5, 0.5], [-x + 0.5, y + 0.5, 0.5]], "closed": true, "protrude": true}}));
                e.wait();
                while e.json("get_workspace", serde_json::json!({}))["forms"].as_array().map_or(0, Vec::len) > 1 {
                    e.call("remove_form", serde_json::json!({"index": 1}));
                }
                e.wait();
            }
            "grass" => {
                let set: Vec<(&str, &str)> = words.iter().filter_map(|w| w.split_once('=')).collect();
                e.grass(&set);
            }
            "randomize" | "randomize-nowait" => {
                let mut arguments = serde_json::json!({"index": 0, "seed": number(0) as u64, "facing": 270});
                if words.len() > 1 {
                    arguments["foliage"] = serde_json::json!(number(1) as i64);
                }
                let content = e.call("randomize_lawn", arguments);
                let said: serde_json::Value = serde_json::from_str(content[0]["text"].as_str().unwrap_or("null")).unwrap_or_default();
                println!("  landscape {}", said["landscape"].to_string().chars().take(300).collect::<String>());
                if step == "randomize" {
                    e.wait();
                } else {
                    std::thread::sleep(Duration::from_millis(number(2) as u64));
                }
            }
            "cancel" => println!("  {}", e.call("cancel_job", serde_json::json!({"job": words[0]}))[0]["text"]),
            "look" | "lookall" | "lookfirst" => {
                // (the box of the first form, of every form, or of the first N)
                let forms = e.json("get_workspace", serde_json::json!({}))["forms"].as_array().cloned().unwrap_or_default();
                let (count, skip) = match step {
                    "look" => (1, 0),
                    "lookall" => (forms.len(), 0),
                    _ => (number(0) as usize, 1),
                };
                let (mut low, mut high) = (vec![f64::MAX; 3], vec![f64::MIN; 3]);
                for form in forms.iter().take(count) {
                    for k in 0..3 {
                        low[k] = low[k].min(form["box_in_world"]["low"][k].as_f64().unwrap_or(f64::MAX));
                        high[k] = high[k].max(form["box_in_world"]["high"][k].as_f64().unwrap_or(f64::MIN));
                    }
                }
                let middle: Vec<f64> = (0..3).map(|k| (low[k] + high[k]) / 2.0).collect();
                let r = (0..3).map(|k| (high[k] - low[k]).powi(2)).sum::<f64>().sqrt() / 2.0;
                let position: Vec<f64> = (0..3).map(|k| middle[k] + number(k + skip) * r).collect();
                e.call("move_camera", serde_json::json!({"path": [{"position": position, "look_at": middle}]}));
                std::thread::sleep(Duration::from_millis(800));
            }
            "call" => {
                let (tool, json) = rest.split_once(' ').unwrap_or((rest, "{}"));
                let content = e.call(tool, serde_json::from_str(json).unwrap_or_else(|err| panic!("{line}: {err}")));
                println!("  {}", content[0]["text"].as_str().unwrap_or("").chars().take(300).collect::<String>());
            }
            "drop" => {
                // (every form of that kind taken out, by its index as it now is: the form being edited is index 0, so an index written in the script does not say which form it is)
                while let Some(at) = e.json("get_workspace", serde_json::json!({}))["forms"].as_array().and_then(|forms| forms.iter().position(|f| f["settings"]["form"] == words[0]).filter(|_| forms.len() > 1)) {
                    e.call("remove_form", serde_json::json!({"index": at}));
                }
                e.wait();
            }
            "lookpoint" | "movepoint" => {
                // (the Nth added point of the first form of a kind: `head` a river's first point, `river` any river's point, `pond` a pond's
                // touch, `shore` a point of a pond's shore; see `brickloft_core::spec::RIVER` and `POND_POINT`)
                let form = e.json("get_workspace", serde_json::json!({}))["forms"][0].clone();
                let kind = |by: f64| match words[0] {
                    "head" => by == brickloft_core::spec::RIVER + 1.0,
                    "river" => brickloft_core::spec::river_point(brickloft_core::DVec3::new(0.0, by, 0.0)).is_some(),
                    "pond" => brickloft_core::spec::is_pond(brickloft_core::DVec3::new(0.0, by, 0.0)),
                    _ => brickloft_core::spec::is_pond_point(brickloft_core::DVec3::new(0.0, by, 0.0)),
                };
                let points = form["added_points"].as_array().cloned().unwrap_or_default();
                let (index, point) = points.iter().enumerate().filter(|(_, p)| kind(p["pulled_by"][1].as_f64().unwrap_or(0.0))).nth(number(1) as usize).unwrap_or_else(|| panic!("{line}: no such point"));
                let at: Vec<f64> = (0..3).map(|k| point["at"][k].as_f64().unwrap_or(0.0)).collect();
                if step == "movepoint" {
                    // (moved as a drag moves it, by DX and DY: the point is then the one chosen, its river's line drawn)
                    let to = [at[0] + number(2), at[1] + number(3), at[2]];
                    println!("  {}", e.call("move_pull_point", serde_json::json!({"index": 0, "added_point": index, "to": to}))[0]["text"].as_str().unwrap_or("").chars().take(120).collect::<String>());
                    e.wait();
                } else {
                    // (the camera DX, DY, DZ from the point, in the world: the form's place added)
                    let world: Vec<f64> = (0..3).map(|k| at[k] + form["place"][k].as_f64().unwrap_or(0.0)).collect();
                    let position: Vec<f64> = (0..3).map(|k| world[k] + number(k + 2)).collect();
                    e.call("move_camera", serde_json::json!({"path": [{"position": position, "look_at": world}]}));
                    std::thread::sleep(Duration::from_millis(800));
                }
            }
            "wait" => e.wait(),
            "sleep" => std::thread::sleep(Duration::from_millis(number(0) as u64)),
            "shot" => {
                let path = folder.join(words[0]);
                let panel = words.get(1) != Some(&"nopanel");
                let content = e.call("take_screenshot", serde_json::json!({"max_width": 1920, "panel": panel}));
                let image = content.as_array().unwrap().iter().find(|c| c["type"] == "image").expect("no picture came");
                std::fs::write(&path, unbase64(image["data"].as_str().unwrap())).unwrap();
                println!("  wrote {}", path.display());
            }
            _ => panic!("{line}: no such step"),
        }
    }
    let _ = e.post("tools/call", serde_json::json!({"name": "quit", "arguments": {}}));
    let asked = Instant::now();
    while running.0.try_wait().ok().flatten().is_none() && asked.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(100));
    }
}
