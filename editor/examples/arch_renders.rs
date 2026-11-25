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
//!
//!   cargo run --release -p brickloft-editor --example arch_renders -- EXE OUT_DIR RENDERER top TAG
//!
//! The top of a pointed arched window 8 thick, its point at 226, filled
//! and on legs, built with no texture, with Plain glass and with stained
//! Cathedral glass, straight on: `OUT_DIR/render-top-{none,plain,cathedral}-TAG.png`,
//! to set a build before a change beside one after it (the user,
//! 2026-11-23: "The arch loses its shapes and becomes flat at the top when
//! any glass texture is used").
//!
//!   cargo run --release -p brickloft-editor --example arch_renders -- EXE OUT_DIR RENDERER canvas PICTURE
//!
//! The Canvas: a Cube 81 by 3 by 81, a filled round arch 81 wide and a
//! filled circle 81 across, each given PICTURE (a PNG or JPG) and shot
//! straight on from -Y at Transparency 0, 5 and 10:
//! `OUT_DIR/canvas-{cube,arch,circle}-t{0,5,10}.png`, and at Transparency 0
//! close up, low across the face from its left edge, where a ramp standing
//! proud of the face or set back from it shows (the user's angle,
//! 2026-11-24): `OUT_DIR/canvas-{form}-low.png`; then the panel with the
//! Canvas controls, `OUT_DIR/canvas-panel.png`. Before them each form is
//! given a picture of four coloured quarters (`OUT_DIR/canvas-marker.png`)
//! and shot from -Y and from +Y (`canvas-{form}-marker-{front,back}.png`),
//! and where each quarter's colour lies in the shot is printed, so that a
//! picture mirrored or upside down is found by numbers, not by eye.
//!
//!   cargo run --release -p brickloft-editor --example arch_renders -- EXE OUT_DIR RENDERER cube PICTURE...
//!
//! A box 40 each way with a canvas on every face, each face its own
//! picture, in Pixels and in Geometrize, and the panel in one picture a
//! face (see `cube`).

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
    match args.get(4).map(String::as_str) {
        Some("top") => top(port, dir, args.get(5).map_or("now", String::as_str)),
        Some("canvas") => canvas(port, dir, args.get(5).expect("a picture file for the Canvas")),
        Some("cube") => cube(port, dir, &args[5..]),
        _ => lower(port, dir),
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

/// The one form in the workspace, built from `settings` and settled.
fn only(port: u16, settings: serde_json::Value) -> serde_json::Value {
    call(port, "add_form", serde_json::json!({"settings": settings}));
    while said(port, "get_workspace")["forms"].as_array().map_or(0, Vec::len) > 1 {
        call(port, "remove_form", serde_json::json!({"index": 1}));
    }
    settle(port);
    said(port, "get_workspace")["forms"][0].clone()
}

/// The editor's view, as a picture, written to `path`.
fn shoot(port: u16, path: &str) {
    shoot_with(port, path, true);
}

/// The editor's view, with the panel or without it, written to `path`.
fn shoot_with(port: u16, path: &str, panel: bool) {
    let shot = call(port, "take_screenshot", serde_json::json!({"max_width": 1400, "panel": panel}));
    let png = shot.as_array().and_then(|parts| parts.iter().find(|p| p["type"] == "image")).and_then(|p| p["data"].as_str()).expect("no picture came");
    std::fs::write(path, unbase64(png)).unwrap();
}

/// The top of a pointed arched window, without glass and with each kind
/// (see the module's notes).
fn top(port: u16, dir: &str, tag: &str) {
    // (springing at 139, so that the point, a pointed arch's rise being its half width times the root of 3, is at 226)
    let (half, z) = (50.0, 138.5);
    let glass = |kind: &str, subject: &str| format!("16,16,2,2,6,blocks,0,{kind},{subject},8,1,6,2,5,random,along,thirteenth,lancets,60");
    // (the camera of the build without texture, kept for the others so that the three are seen alike)
    let mut camera = None;
    for (name, glass) in [("none", None), ("plain", Some(glass("plain", "any"))), ("cathedral", Some(glass("stained", "cathedral")))] {
        let mut settings = serde_json::json!({"form": "arch pointed", "points": format!("{},0.5,{z}; {},0.5,{z}", -half - 0.5, half + 0.5), "thick": 8, "depth": 3, "fill": true, "legs": "0,0,0,none"});
        if let Some(glass) = glass {
            settings["glass"] = serde_json::json!(glass);
        }
        let form = only(port, settings);
        let (lo, hi) = (&form["box_in_world"]["low"], &form["box_in_world"]["high"]);
        println!("{name}: {} bricks, box from {lo} to {hi}", form["bricks"]);
        // (straight on from the side the glass faces, at the point, the top third of the arch in view, moved left
        // with its target so that the point stands in the middle of the view right of the panel; each form is
        // placed where it does not overlap the last, so the camera is moved along with its middle)
        let at = |b: &serde_json::Value, k: usize| b[k].as_f64().unwrap();
        let mid = (at(lo, 0) + at(hi, 0)) / 2.0;
        let &mut (y, look, wide) = camera.get_or_insert_with(|| ((at(lo, 1) + at(hi, 1)) / 2.0, at(hi, 2) - 0.2 * (at(hi, 0) - at(lo, 0)), at(hi, 0) - at(lo, 0)));
        let shift = 0.16 * wide;
        call(port, "move_camera", serde_json::json!({"path": [{"position": [mid - shift, y - 1.1 * wide, look], "look_at": [mid - shift, y, look]}]}));
        settle(port);
        shoot(port, &format!("{dir}/render-top-{name}-{tag}.png"));
    }
}

/// The round Cathedral window at three Lower arches' heights (see the
/// module's notes).
fn lower(port: u16, dir: &str) {
    let half = 50.0;
    let z = 3.0 * half + 0.5;
    for lower in [0, 60, 100] {
        let glass = format!("16,16,2,2,6,blocks,0,stained,cathedral,8,1,6,2,5,random,along,thirteenth,lancets,{lower}");
        let settings = serde_json::json!({"form": "arch round", "points": format!("{},0.5,{z}; {},0.5,{z}", -half - 0.5, half + 0.5), "thick": 4, "depth": 3, "fill": true, "legs": "0,0,0,none", "glass": glass});
        let form = &only(port, settings);
        println!("lower {lower}: {} bricks, glass {}", form["bricks"], form["settings"]["glass"]);
        let (lo, hi) = (&form["box_in_world"]["low"], &form["box_in_world"]["high"]);
        let mid: Vec<f64> = (0..3).map(|k| (lo[k].as_f64().unwrap() + hi[k].as_f64().unwrap()) / 2.0).collect();
        let size = (0..3).map(|k| hi[k].as_f64().unwrap() - lo[k].as_f64().unwrap()).fold(0.0, f64::max);
        // (straight on from the side the glass faces, the camera moved left with its target so that the window
        // stands in the middle of the view right of the panel)
        let shift = 0.3 * size;
        call(port, "move_camera", serde_json::json!({"path": [{"position": [mid[0] - shift, mid[1] - 2.1 * size, mid[2] + 0.05 * size], "look_at": [mid[0] - shift, mid[1], mid[2]]}]}));
        settle(port);
        shoot(port, &format!("{dir}/render-arch-round-50-lower{lower}.png"));
    }
}

/// The four colours of the marker picture's quarters, from the top left
/// along each row: red, green; blue, yellow.
const QUARTERS: [(&str, [u8; 3]); 4] = [("red", [220, 40, 40]), ("green", [40, 180, 60]), ("blue", [40, 70, 220]), ("yellow", [240, 210, 40])];

/// The marker picture, 64 by 64, in four coloured quarters, as a PNG.
fn marker() -> Vec<u8> {
    let (w, h) = (64, 64);
    let rgb = (0..w * h).flat_map(|i| QUARTERS[(i / w >= h / 2) as usize * 2 + (i % w >= w / 2) as usize].1).collect();
    brickloft_editor::image_file::encode_png(&brickloft_core::canvas::pixels::Image { w, h, rgb }).unwrap()
}

/// Where each of the marker's colours lies in the shot at `path`: the mean
/// pixel, from the top left, of the strongly coloured pixels nearer that
/// colour than any other, and how many there are. Lit, a colour is darker
/// or lighter and more saturated, so it is matched by its proportions, not
/// its values, and the greys of the sky, floor and frame are left out by
/// their spread (a red shot as 196, 18, 18 is 0.017 from the marker's red
/// in proportions, which a closer bound missed).
fn quarters_in(path: &str) -> Vec<(&'static str, f64, f64, usize)> {
    let shot = brickloft_editor::image_file::decode(&std::fs::read(path).unwrap()).unwrap();
    let share = |c: [u8; 3]| {
        let sum = c.iter().map(|&v| v as f64).sum::<f64>().max(1.0);
        c.map(|v| v as f64 / sum)
    };
    let mut found = [(0.0, 0.0, 0usize); 4];
    for y in 0..shot.h {
        for x in 0..shot.w {
            let pixel = shot.at(x, y);
            if pixel.iter().max().unwrap() - pixel.iter().min().unwrap() < 80 {
                continue;
            }
            let here = share(pixel);
            let apart = |c: [f64; 3]| (0..3).map(|k| (here[k] - c[k]).powi(2)).sum::<f64>();
            let (nearest, far) = QUARTERS.iter().enumerate().map(|(k, (_, c))| (k, apart(share(*c)))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            if far < 0.05 {
                found[nearest] = (found[nearest].0 + x as f64, found[nearest].1 + y as f64, found[nearest].2 + 1);
            }
        }
    }
    QUARTERS.iter().zip(found).map(|((name, _), (x, y, n))| (*name, x / n.max(1) as f64, y / n.max(1) as f64, n)).collect()
}

/// Whether the quarters found in a shot are the right way round: red left
/// of green and above blue, yellow right of blue and below green.
fn upright(found: &[(&str, f64, f64, usize)]) -> &'static str {
    let [red, green, blue, yellow] = [0, 1, 2, 3].map(|k| (found[k].1, found[k].2));
    let mirrored = red.0 > green.0 && blue.0 > yellow.0;
    let upside_down = red.1 > blue.1 && green.1 > yellow.1;
    match (mirrored, upside_down) {
        (false, false) if red.0 < green.0 && red.1 < blue.1 => "the right way round",
        (true, false) => "MIRRORED",
        (false, true) => "UPSIDE DOWN",
        (true, true) => "TURNED HALF ROUND",
        _ => "NOT CLEAR",
    }
}

/// The Canvas on a Cube's side, a filled arch and a circle (see the
/// module's notes).
fn canvas(port: u16, dir: &str, picture: &str) {
    call(port, "set_view", serde_json::json!({"rulers": false, "rings": false, "arrows": false, "dots": false}));
    let marked = format!("{dir}/canvas-marker.png");
    std::fs::write(&marked, marker()).unwrap();
    let forms = [
        // (the least side, 3, as the radius's double, the others stretched from it: a stretch is not taken below a
        // twentieth, so 81 with a stretch of 3 / 81 would be built 4 deep)
        ("cube", serde_json::json!({"form": "cube", "points": [[0.5, 0.5, 40.5]], "radius": 1.5, "stretch": [27, 1, 27], "fill": true, "canvas": [20, 0]})),
        ("arch", serde_json::json!({"form": "arch round", "points": [[-40.5, 0.5, 0.5], [40.5, 0.5, 0.5]], "thick": 4, "depth": 3, "fill": true, "legs": "0,0,0,none", "canvas": [20, 0]})),
        ("circle", serde_json::json!({"form": "circle", "points": [[0.5, 0.5, 40.5]], "radius": 40, "depth": 3, "fill": true, "plane": 1, "canvas": [20, 0]})),
    ];
    for (name, settings) in forms {
        let form = only(port, settings);
        println!("{name}: canvas {}, fill {}, set because {}", form["settings"]["canvas"], form["settings"]["fill"], form["canvas_set_because"]);
        let (lo, hi) = (&form["box_in_world"]["low"], &form["box_in_world"]["high"]);
        let mid: Vec<f64> = (0..3).map(|k| (lo[k].as_f64().unwrap() + hi[k].as_f64().unwrap()) / 2.0).collect();
        let size = (0..3).map(|k| hi[k].as_f64().unwrap() - lo[k].as_f64().unwrap()).fold(0.0, f64::max);
        let back = 2.0 * size;
        let look = |from: f64| call(port, "move_camera", serde_json::json!({"path": [{"position": [mid[0], mid[1] + from * back, mid[2]], "look_at": mid}]}));
        // (the marker first, from the front, -Y, and from the back, +Y)
        call(port, "open_canvas_image", serde_json::json!({"path": marked}));
        for (side, from) in [("front", -1.0), ("back", 1.0)] {
            look(from);
            settle(port);
            let path = format!("{dir}/canvas-{name}-marker-{side}.png");
            shoot_with(port, &path, false);
            let found = quarters_in(&path);
            println!("{name} marker from the {side}: {}; {}", upright(&found), found.iter().map(|(c, x, y, n)| format!("{c} at {x:.0},{y:.0} ({n} pixels)")).collect::<Vec<_>>().join(", "));
        }
        call(port, "open_canvas_image", serde_json::json!({"path": picture}));
        let told = &said(port, "get_workspace")["forms"][0];
        println!("{name}: {} bricks, box from {lo} to {hi}, picture {}", told["bricks"], told["canvas_picture"]);
        look(-1.0);
        for step in [0, 5, 10] {
            call(port, "update_form", serde_json::json!({"index": 0, "settings": {"canvas": [20, step]}}));
            settle(port);
            shoot_with(port, &format!("{dir}/canvas-{name}-t{step}.png"), false);
        }
        // (close up and low, from in front and left of the face, looking along it at a third of its width in)
        call(port, "update_form", serde_json::json!({"index": 0, "settings": {"canvas": [20, 0]}}));
        let target = [lo[0].as_f64().unwrap() + 0.3 * size, mid[1], mid[2] + 0.15 * size];
        call(port, "move_camera", serde_json::json!({"path": [{"position": [target[0] - 0.22 * size, mid[1] - 0.07 * size, target[2] + 0.02 * size], "look_at": target}]}));
        settle(port);
        shoot_with(port, &format!("{dir}/canvas-{name}-low.png"), false);
    }
    // (the panel with the Canvas controls, on the circle at Transparency 5)
    call(port, "update_form", serde_json::json!({"index": 0, "settings": {"canvas": [20, 5]}}));
    call(port, "set_view", serde_json::json!({"dots": true}));
    settle(port);
    shoot(port, &format!("{dir}/canvas-panel.png"));
}

/// A box 40 each way, a canvas on every face and each face its own picture
/// (the user, 2026-11-24: "each face gets a canvas"; "a different canvas
/// image per face"), from PICTURES in the order front, back, left, right,
/// top, bottom, used again from the first where there are fewer. Shot from
/// in front, left and above, and from behind, right and below, in Pixels
/// at Detail 20 and in Geometrize at 12:
/// `OUT_DIR/cube-{pixels,geometrize}-{near,far}.png`; then the panel in
/// one picture a face, the top face picked, `OUT_DIR/cube-panel.png`.
fn cube(port: u16, dir: &str, pictures: &[String]) {
    assert!(!pictures.is_empty(), "cube: give at least one picture");
    call(port, "set_view", serde_json::json!({"rulers": false, "rings": false, "arrows": false, "dots": false}));
    // (raised off the ground, so that the camera below it is above the floor)
    let form = only(port, serde_json::json!({"form": "cube", "points": [[0.5, 0.5, 60.5]], "radius": 20, "canvas": [20, 0, 1]}));
    let (lo, hi) = (&form["box_in_world"]["low"], &form["box_in_world"]["high"]);
    let mid: Vec<f64> = (0..3).map(|k| (lo[k].as_f64().unwrap() + hi[k].as_f64().unwrap()) / 2.0).collect();
    let size = (0..3).map(|k| hi[k].as_f64().unwrap() - lo[k].as_f64().unwrap()).fold(0.0, f64::max);
    let faces: Vec<String> = form["canvas_picture"]["faces"].as_array().expect("the faces with a canvas").iter().map(|f| f["face"].as_str().unwrap().to_string()).collect();
    println!("box from {lo} to {hi}: faces {faces:?}");
    for (k, face) in faces.iter().enumerate() {
        call(port, "open_canvas_image", serde_json::json!({"path": pictures[k % pictures.len()], "face": face}));
    }
    for (style, line) in [("pixels", serde_json::json!([20, 0, 1, "pixels"])), ("geometrize", serde_json::json!([12, 0, 1, "geometrize"]))] {
        call(port, "update_form", serde_json::json!({"index": 0, "settings": {"canvas": line}}));
        settle(port);
        let told = &said(port, "get_workspace")["forms"][0];
        println!("{style}: {} bricks; faces {}", told["bricks"], told["canvas_picture"]["faces"].as_array().unwrap().iter().map(|f| format!("{} {} shows {}", f["face"], f["size"], f["shows"])).collect::<Vec<_>>().join(", "));
        for (side, from) in [("near", [-1.0, -1.0, 1.0]), ("far", [1.0, 1.0, -1.0])] {
            let at: Vec<f64> = (0..3).map(|k| mid[k] + from[k] * [1.3, 1.6, 1.1][k] * size).collect();
            call(port, "move_camera", serde_json::json!({"path": [{"position": at, "look_at": mid}]}));
            settle(port);
            shoot_with(port, &format!("{dir}/cube-{style}-{side}.png"), false);
        }
    }
    // (the panel: the face list, each face's size and whose picture it shows, the top face picked)
    call(port, "open_canvas_image", serde_json::json!({"path": pictures[0], "face": "top"}));
    call(port, "move_camera", serde_json::json!({"path": [{"position": [mid[0] - 1.3 * size, mid[1] - 1.6 * size, mid[2] + 1.1 * size], "look_at": mid}]}));
    settle(port);
    shoot(port, &format!("{dir}/cube-panel.png"));
}
