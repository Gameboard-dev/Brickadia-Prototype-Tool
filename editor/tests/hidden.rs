//! A hidden editor, started as an agent starts one (see `launch` and
//! docs/mcp.md, "For automated testing"): with no window, on a free port it
//! prints, answering MCP, giving a screenshot of the size it was asked to
//! draw at with something drawn in it, and closing when told to.
//!
//! It runs the program itself, so it needs what the program needs: a
//! desktop with OpenGL 3.3. Nothing appears on the screen while it runs.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

/// The editor, killed if the test ends before it has closed by itself.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

/// Send one message to the editor and give back the JSON it answers with.
/// The answer is read to the end of its last chunk and the connection then
/// closed from this end, as a client does, rather than waited on until the
/// editor gives up on it (see `mcp::respond`).
/// The renderer the editor is asked for: `BRICKLOFT_TEST_RENDERER=vulkan`
/// runs these tests with Vulkan (`--renderer vulkan`), and by default the
/// editor chooses as it would for the player.
fn renderer() -> Vec<String> {
    match std::env::var("BRICKLOFT_TEST_RENDERER") {
        Ok(name) if !name.is_empty() => vec!["--renderer".into(), name],
        _ => Vec::new(),
    }
}

fn post(port: u16, body: &str) -> serde_json::Value {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    write!(stream, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 65536];
    while !bytes.ends_with(b"\r\n0\r\n\r\n") {
        let n = stream.read(&mut chunk).expect("the editor did not answer");
        assert!(n > 0, "the connection closed before the answer ended: {}", String::from_utf8_lossy(&bytes));
        bytes.extend_from_slice(&chunk[..n]);
    }
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.starts_with("HTTP/1.1 200"), "{text}");
    // one chunk: its length in hexadecimal, then the body
    let (_, body) = text.split_once("\r\n\r\n").unwrap();
    let (length, rest) = body.split_once("\r\n").unwrap();
    serde_json::from_str(&rest[..usize::from_str_radix(length, 16).unwrap()]).unwrap()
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

#[test]
fn a_hidden_editor_answers_on_the_port_it_prints_draws_at_its_size_and_quits() {
    let (width, height) = (320, 200);
    let started = Command::new(env!("CARGO_BIN_EXE_brickloft"))
        .args(["--hidden", "--port", "0", "--size", &format!("{width}x{height}")])
        .args(renderer())
        .env_remove("BRICKLOFT_MCP_PORT")
        .stdout(Stdio::piped())
        .spawn()
        .expect("the editor would not start");
    let mut editor = Running(started);
    // The port it took, from its standard output. Read on a thread of its
    // own, so that an editor that never says it is given up on in time.
    let out = editor.0.stdout.take().unwrap();
    let (said, heard) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let _ = said.send(line);
        }
    });
    let port: u16 = loop {
        let line = heard.recv_timeout(Duration::from_secs(120)).expect("the editor did not say which port it took");
        if let Some(port) = line.strip_prefix("brickloft mcp port ") {
            break port.trim().parse().unwrap();
        }
    };
    assert_ne!(port, 0);
    assert_ne!(port, 7878, "a hidden editor took the player's port");

    let hello = post(port, r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
    assert_eq!(hello["result"]["serverInfo"]["name"], "brickloft", "{hello}");

    // the picture, at the size asked for, with the panel and a cube on the floor in it
    let shot = post(port, r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"take_screenshot","arguments":{"max_width":4096}}}"#);
    assert_eq!(shot["result"]["isError"], false, "{shot}");
    let png = unbase64(shot["result"]["content"][0]["data"].as_str().expect("no picture came"));
    let mut reader = png::Decoder::new(&png[..]).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((frame.width, frame.height), (width, height));
    // Not blank: a frame that was never drawn, or was lost, reads back as
    // one colour. The editor's has the panel's text, the floor, the sky and
    // the cube, so it has many colours and they differ widely.
    let step = frame.line_size / frame.width as usize;
    let grey: Vec<f64> = pixels[..frame.buffer_size()].chunks_exact(step).map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0).collect();
    let mean = grey.iter().sum::<f64>() / grey.len() as f64;
    let spread = (grey.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / grey.len() as f64).sqrt();
    let mut colours: Vec<&[u8]> = pixels[..frame.buffer_size()].chunks_exact(step).collect();
    colours.sort_unstable();
    colours.dedup();
    assert!(colours.len() > 50 && spread > 10.0, "the picture is close to blank: {} colours, a spread of {spread:.1} about {mean:.1}", colours.len());

    let quit = post(port, r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"quit","arguments":{}}}"#);
    assert_eq!(quit["result"]["isError"], false, "{quit}");
    let asked = Instant::now();
    let status = loop {
        if let Some(status) = editor.0.try_wait().unwrap() {
            break status;
        }
        assert!(asked.elapsed() < Duration::from_secs(20), "the editor was told to quit and is still running");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "{status}");
}
/// A hidden editor of the usual size, on the port it prints, and that port.
fn started() -> (Running, u16) {
    started_with(&[])
}

/// The same, with `more` words after the usual ones.
fn started_with(more: &[&str]) -> (Running, u16) {
    let started = Command::new(env!("CARGO_BIN_EXE_brickloft"))
        .args(["--claude", "--hidden", "--port", "0"])
        .args(more)
        .args(renderer())
        .env_remove("BRICKLOFT_MCP_PORT")
        .stdout(Stdio::piped())
        .spawn()
        .expect("the editor would not start");
    let mut editor = Running(started);
    let out = editor.0.stdout.take().unwrap();
    let (said, heard) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let _ = said.send(line);
        }
    });
    let port: u16 = loop {
        let line = heard.recv_timeout(Duration::from_secs(120)).expect("the editor did not say which port it took");
        if let Some(port) = line.strip_prefix("brickloft mcp port ") {
            break port.trim().parse().unwrap();
        }
    };
    post(port, r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
    (editor, port)
}

/// A tool called, and the text it answered with.
fn call(port: u16, name: &str, arguments: serde_json::Value) -> String {
    let body = serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": name, "arguments": arguments}});
    let answer = post(port, &body.to_string());
    assert_eq!(answer["result"]["isError"], false, "{name}: {answer}");
    answer["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

/// The mouse pressed at `from`, moved in ten steps to `to` and let go,
/// a pixel of the window from its top left each, as the player does it.
fn drag(port: u16, from: [f64; 2], to: [f64; 2]) {
    let mut steps = vec![serde_json::json!({"action": "move", "x": from[0], "y": from[1]}), serde_json::json!({"action": "press", "x": from[0], "y": from[1]})];
    for k in 1..=10 {
        let t = k as f64 / 10.0;
        steps.push(serde_json::json!({"action": "move", "x": from[0] + (to[0] - from[0]) * t, "y": from[1] + (to[1] - from[1]) * t}));
    }
    steps.push(serde_json::json!({"action": "release", "x": to[0], "y": to[1]}));
    call(port, "pointer", serde_json::json!({ "steps": steps }));
}

/// Where each placed brick of the form being edited is, in microbricks.
fn bricks(port: u16) -> Vec<Vec<f64>> {
    let listed: serde_json::Value = serde_json::from_str(&call(port, "list_bricks", serde_json::json!({"index": 0}))).unwrap();
    listed["bricks"].as_array().unwrap().iter().map(|b| b["low"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()).collect()
}

/// Two bricks dragged in from the brick bar, one after the other, and
/// each then dragged in the view: each moves, the second as well as the
/// first, and the first again after the second was placed (the user,
/// 2026-11-18: after a second brick was placed, a drag moved neither).
/// The whole way the player's mouse goes, through the window's events,
/// egui, the bar and the GPU's pick of the bricks, in a hidden editor of
/// the usual size seen as it starts, which is where the pixels are from:
/// the 1x1 round brick's icon in the bar, and two places on the floor
/// clear of the cube the editor starts with.
#[test]
fn bricks_dragged_in_from_the_bar_one_after_another_each_move_when_dragged() {
    let (mut editor, port) = started();
    let icon = [1090.0, 19.0];
    drag(port, icon, [900.0, 660.0]);
    let one = bricks(port);
    assert_eq!(one.len(), 1, "the first brick was not placed");
    drag(port, [900.0, 655.0], [850.0, 655.0]);
    let moved = bricks(port);
    assert_ne!(moved[0], one[0], "the first brick, just placed, did not move when dragged");
    drag(port, icon, [1050.0, 560.0]);
    let two = bricks(port);
    assert_eq!(two.len(), 2, "the second brick was not placed");
    drag(port, [1050.0, 555.0], [1100.0, 555.0]);
    let after = bricks(port);
    assert_ne!(after[1], two[1], "the second brick, just placed, did not move when dragged");
    assert_eq!(after[0], two[0], "dragging the second brick moved the first");
    drag(port, [850.0, 655.0], [800.0, 655.0]);
    assert_ne!(bricks(port)[0], after[0], "the first brick did not move when dragged after the second was placed");
    call(port, "quit", serde_json::json!({}));
    let asked = Instant::now();
    while editor.0.try_wait().unwrap().is_none() {
        assert!(asked.elapsed() < Duration::from_secs(20), "the editor was told to quit and is still running");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A 2 by 2 by 2 microbrick dragged in from the bar and pressed in its
/// middle is dragged and not resized, seen from 14 microbricks off and 12
/// degrees above level, looking at its middle, which is then the middle
/// of the window (the user, 2026-11-18: "Shrink the dots further on small
/// bricks."). From there the dots on its sides, at the size they had,
/// covered its middle, and the press took hold of one and pulled the
/// brick's size along x from 2 to 1 (see `State::face_dot`).
#[test]
fn a_small_brick_pressed_in_its_middle_is_dragged_and_not_resized() {
    let (mut editor, port) = started();
    // the Microbrick's icon, first in the bar, onto the floor clear of the cube
    drag(port, [611.0, 19.0], [900.0, 660.0]);
    let listed: serde_json::Value = serde_json::from_str(&call(port, "list_bricks", serde_json::json!({"index": 0}))).unwrap();
    let brick = &listed["bricks"][0];
    assert_eq!(brick["size"], serde_json::json!([2, 2, 2]), "the brick dropped is not a 2 by 2 by 2 microbrick: {listed}");
    let forms: serde_json::Value = serde_json::from_str(&call(port, "get_workspace", serde_json::json!({}))).unwrap();
    let middle: Vec<f64> = forms["forms"][0]["box_in_world"]["centre"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    let (tilt, heading) = (12f64.to_radians(), 200f64.to_radians());
    let eye = [middle[0] - 14.0 * tilt.cos() * heading.cos(), middle[1] - 14.0 * tilt.cos() * heading.sin(), middle[2] + 14.0 * tilt.sin()];
    call(port, "move_camera", serde_json::json!({"path": [{"position": eye, "look_at": middle}]}));
    drag(port, [640.0, 400.0], [680.0, 400.0]);
    let after: serde_json::Value = serde_json::from_str(&call(port, "list_bricks", serde_json::json!({"index": 0}))).unwrap();
    assert_eq!(after["bricks"][0]["size"], brick["size"], "a press in the middle of the brick resized it");
    assert_ne!(after["bricks"][0]["low"], brick["low"], "a press in the middle of the brick did not drag it");
    call(port, "quit", serde_json::json!({}));
    let asked = Instant::now();
    while editor.0.try_wait().unwrap().is_none() {
        assert!(asked.elapsed() < Duration::from_secs(20), "the editor was told to quit and is still running");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A picture of the editor's window, with the panel or the view alone, once
/// every job behind the window has finished and the view has had a moment
/// to be drawn: its pixels row by row from the top left, its width and its
/// height.
fn picture(port: u16, panel: bool) -> (Vec<[u8; 3]>, usize, usize) {
    let asked = Instant::now();
    loop {
        let jobs: serde_json::Value = serde_json::from_str(&call(port, "get_jobs", serde_json::json!({}))).unwrap();
        if jobs["jobs"].as_array().is_none_or(|j| j.is_empty()) {
            break;
        }
        assert!(asked.elapsed() < Duration::from_secs(120), "the jobs did not finish: {jobs}");
        std::thread::sleep(Duration::from_millis(200));
    }
    std::thread::sleep(Duration::from_millis(1500));
    let body = serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "take_screenshot", "arguments": {"max_width": 4096, "panel": panel}}});
    let shot = post(port, &body.to_string());
    let png = unbase64(shot["result"]["content"][0]["data"].as_str().expect("no picture came"));
    let mut reader = png::Decoder::new(&png[..]).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    let step = frame.line_size / frame.width as usize;
    let (w, h) = (frame.width as usize, frame.height as usize);
    let rgb = (0..h).flat_map(|y| (0..w).map(move |x| y * frame.line_size + x * step)).map(|at| [pixels[at], pixels[at + 1], pixels[at + 2]]).collect();
    (rgb, w, h)
}

/// The middle of a picture of the editor's window: the mean colour of the
/// 8 by 8 pixels there (see `picture`).
fn middle(port: u16) -> [f64; 3] {
    let (pixels, w, h) = picture(port, true);
    let mut sum = [0.0; 3];
    for y in h / 2 - 4..h / 2 + 4 {
        for x in w / 2 - 4..w / 2 + 4 {
            for k in 0..3 {
                sum[k] += pixels[y * w + x][k] as f64 / 64.0;
            }
        }
    }
    sum
}

/// The workspace as `get_workspace` gives it.
fn workspace(port: u16) -> serde_json::Value {
    serde_json::from_str(&call(port, "get_workspace", serde_json::json!({}))).unwrap()
}

/// **Rest in the background**, asked for at launch: a hidden editor, which
/// has no window in front, rests, drawing no frame, and still answers
/// Claude promptly, takes in a form built behind the window, and draws
/// the picture asked of it. Without `--rest-in-background` a hidden editor
/// never rests, whatever this computer keeps, so agents' editors draw as
/// they always have (see `rest`).
#[test]
fn a_hidden_editor_asked_to_rest_draws_nothing_but_answers_takes_in_builds_and_gives_pictures() {
    let (_editor, port) = started_with(&["--rest-in-background"]);
    let first = workspace(port);
    assert_eq!(first["rest_in_background"], true, "{first}");
    std::thread::sleep(Duration::from_millis(600));
    // (a call is answered at the next frame, fifteen a second while resting: well within a second)
    let asked = Instant::now();
    let rested = workspace(port)["frames_rested"].as_u64().unwrap();
    assert!(asked.elapsed() < Duration::from_secs(1), "a call took {:?} to answer while resting", asked.elapsed());
    // (about nine in 600 ms at fifteen a second; at least a few, and far fewer than the 36 drawn at sixty)
    let since = rested - first["frames_rested"].as_u64().unwrap();
    assert!((3..=30).contains(&since), "{since} frames rested in 600 ms");
    // a sphere large enough to be built behind the window (`state::SLOW_BUILD_MS`), taken in while resting
    let before = first["forms"][0]["bricks"].as_u64().unwrap();
    call(port, "update_form", serde_json::json!({"index": 0, "settings": {"form": "sphere", "radius": 120, "fill": true}}));
    let asked = Instant::now();
    let built = loop {
        let now = workspace(port);
        if now["forms"][0]["still_building"] == false && now["forms"][0]["settings"]["form"] == "sphere" {
            break now;
        }
        assert!(asked.elapsed() < Duration::from_secs(120), "the sphere was not taken in while resting: {now}");
        std::thread::sleep(Duration::from_millis(100));
    };
    let bricks = built["forms"][0]["bricks"].as_u64().unwrap();
    assert!(bricks > 0 && bricks != before, "{before} bricks before, {bricks} after");
    // a picture asked for is drawn, resting or not, and is not blank
    let (pixels, _, _) = picture(port, true);
    let mut colours = pixels.clone();
    colours.sort_unstable();
    colours.dedup();
    assert!(colours.len() > 50, "the picture taken while resting is close to blank: {} colours", colours.len());
    // and it goes on resting after
    let later = workspace(port)["frames_rested"].as_u64().unwrap();
    assert!(later > rested, "no frame rested after the build and the picture ({rested}, then {later})");

    // without the launch word, a hidden editor draws every frame
    let (_drawing, port) = started();
    std::thread::sleep(Duration::from_millis(600));
    let never = workspace(port);
    assert_eq!((never["rest_in_background"].as_bool(), never["frames_rested"].as_u64()), (Some(false), Some(0)), "{never}");
}

/// Two hundred forms, the most a workspace holds, each of one brick of its
/// own colour and set apart from the others, are drawn where they stand:
/// as the same bricks are drawn in one form, pixel for pixel. OpenGL reads
/// each form's place from a table of forms, 128 forms to a row (see
/// `bricks::Bricks::prepare`), and three-d's texture fill turns the rows
/// over; laid from the first row, the forms of one row were drawn where
/// those of another stand, and those with none there nowhere (gldraw45,
/// 2026-11-22: 27% of the pixels of a planted landscape, and no test with
/// more than 128 forms). The one form, standing at the origin unturned
/// and not being edited, was left out of that table until the camera
/// moved, and cast no shadow (glfollow47): 2.4% of the pixels.
#[test]
fn two_hundred_forms_are_drawn_where_they_stand() {
    // (mcp::MAX_FORMS: the last of them empty and the one edited, so that every brick is in a form not edited, dimmed alike in both)
    const FORMS: usize = 200;
    const ACROSS: usize = 20;
    let colour = |n: usize| format!("#{:02x}{:02x}{:02x}", 40 + n * 37 % 200, 40 + n * 71 % 200, 40 + n * 113 % 200);
    let at = |n: usize| [10.0 * (n % ACROSS) as f64, 10.0 * (n / ACROSS) as f64, 0.0];
    let view = |apart: bool| {
        let (_editor, port) = started();
        call(port, "update_form", serde_json::json!({"index": 0, "settings": {"form": "bricks"}}));
        let forms: serde_json::Value = serde_json::from_str(&call(port, "get_workspace", serde_json::json!({}))).unwrap();
        let place: Vec<f64> = forms["forms"][0]["place"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let brick = |n: usize, low: [f64; 3]| call(port, "place_brick", serde_json::json!({"index": 0, "asset": "PB_DefaultMicroBrick", "at": low, "size": [4, 4, 2], "colour": colour(n)}));
        for n in 0..FORMS - 1 {
            if apart && n > 0 {
                call(port, "add_form", serde_json::json!({"settings": {"form": "bricks"}, "place": at(n)}));
                brick(n, [0.0; 3]);
            } else {
                brick(n, [0, 1, 2].map(|k| at(n)[k] - place[k]));
            }
        }
        call(port, "add_form", serde_json::json!({"settings": {"form": "bricks"}, "place": [0, 0, 0]}));
        let forms: serde_json::Value = serde_json::from_str(&call(port, "get_workspace", serde_json::json!({}))).unwrap();
        assert_eq!(forms["forms"].as_array().map(|f| f.len()), Some(if apart { FORMS } else { 2 }));
        call(port, "set_view", serde_json::json!({"rulers": false, "rings": false, "arrows": false, "dots": false}));
        // (from in front and above, every brick in view)
        let middle = [at(FORMS - 2)[0] / 2.0 + 2.0, at(FORMS - 2)[1] / 2.0 + 2.0, 1.0];
        call(port, "move_camera", serde_json::json!({"path": [{"position": [middle[0] + 3.0, middle[1] - 40.0, 220.0], "look_at": middle}]}));
        picture(port, false)
    };
    let (apart, together) = (view(true), view(false));
    assert_eq!((apart.1, apart.2), (together.1, together.2));
    let differ = apart.0.iter().zip(&together.0).filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > 24)).count();
    // (both renderers draw the two alike to the pixel: none differ)
    assert!(differ * 1000 < apart.0.len(), "{differ} of {} pixels differ between {FORMS} forms and one form of the same bricks", apart.0.len());
}

/// Three panes of glass of different colours stacked over the floor, the
/// middle one the form being edited: the pixel seen through all three
/// holds a share of each pane's colour (as each alone lays it over the
/// floor), the farthest included. Drawn in order by layer and tile, the
/// edited pane was laid last whatever its place, and the user saw the
/// panes of a stack go (2026-11-21); this stack measured shares of 0.19,
/// 1.0 and 0.43 then, on both renderers (brickloft-notes/faces31), and
/// 0.39, 0.51 and 0.71 summed in any order (see `through`).
#[test]
fn three_panes_of_glass_each_lay_their_colour() {
    // (each picture from an editor of its own, the panes added bottom, top, middle: the last added is the form being edited)
    let stack = |which: &[usize]| {
        let (_editor, port) = started();
        let colours = ["#e03030a0", "#30c040a0", "#3050e0a0"];
        let pane = serde_json::json!({"form": "cube", "radius": 24, "fill": "true", "stretch": "1,1,0.0625"});
        // (with no pane, a small cube far off, so that the floor is drawn as under the panes: an empty workspace's floor differs)
        if which.is_empty() {
            call(port, "add_form", serde_json::json!({"settings": {"form": "cube", "radius": 2}, "place": [400, 400, 0]}));
        }
        for &n in which {
            call(port, "add_form", serde_json::json!({"settings": pane, "colour": {"mode": "one", "colours": [colours[n]]}, "place": [0, 0, 12 * n]}));
        }
        call(port, "move_camera", serde_json::json!({"path": [{"position": [10, -60, 160], "look_at": [0, 0, 0]}]}));
        middle(port)
    };
    let (all, alone, floor) = (stack(&[0, 2, 1]), [0, 1, 2].map(|n| stack(&[n])), stack(&[]));
    // all = floor + Σ share × (alone − floor), solved for the shares by Cramer's rule
    let column = |n: usize| [0, 1, 2].map(|k| alone[n][k] - floor[k]);
    let target = [0, 1, 2].map(|k| all[k] - floor[k]);
    let det = |m: [[f64; 3]; 3]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let matrix = |swap: Option<usize>| -> [[f64; 3]; 3] { [0, 1, 2].map(|row| [0, 1, 2].map(|col| if Some(col) == swap { target[row] } else { column(col)[row] })) };
    let whole = det(matrix(None));
    let shares = [0, 1, 2].map(|n| det(matrix(Some(n))) / whole);
    assert!(shares.iter().all(|&s| s > 0.25), "each pane's share of the stack (bottom, middle, top): {shares:?}; through all {all:?}, alone {alone:?}, the floor {floor:?}");
}

/// Two bricks of one glass, one on the other, show as one block: the
/// faces between them are hidden (the user's rule of 2026-11-21,
/// `faces::seen_bits`, worked out on `shown`'s thread since finish42), so
/// through the middle of the view they are the colour of one brick their
/// size together. (With the face between drawn, the two let a quarter of
/// what is behind them through, where one lets a half: seen to fail so,
/// with the bits not given, on both renderers.)
#[test]
fn two_bricks_of_one_glass_show_as_one_block() {
    let look = |bricks: &[([i32; 3], &str)]| {
        let (_editor, port) = started();
        call(port, "update_form", serde_json::json!({"index": 0, "settings": {"form": "bricks"}}));
        let mut z = 100;
        for (size, colour) in bricks {
            call(port, "place_brick", serde_json::json!({"index": 0, "asset": "PB_DefaultMicroBrick", "at": [100, 100, z], "size": size, "colour": colour}));
            z += size[2];
        }
        call(port, "set_view", serde_json::json!({"rulers": false, "rings": false, "arrows": false, "dots": false}));
        let forms: serde_json::Value = serde_json::from_str(&call(port, "get_workspace", serde_json::json!({}))).unwrap();
        let c: Vec<f64> = forms["forms"][0]["box_in_world"]["centre"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        // (looking down through them, a little aslant)
        call(port, "move_camera", serde_json::json!({"path": [{"position": [c[0] + 3.0, c[1] + 2.0, c[2] + 40.0], "look_at": c}]}));
        middle(port)
    };
    let glass = "#3070e080";
    let whole = look(&[([16, 16, 8], glass)]);
    let stacked = look(&[([16, 16, 4], glass), ([16, 16, 4], glass)]);
    let apart = (0..3).map(|k| (stacked[k] - whole[k]).abs()).fold(0.0, f64::max);
    assert!(apart < 2.0, "two bricks of one glass {stacked:?}, one brick their size {whole:?}");
}

/// A camera inside a solid block sees the faces of the bricks round it, as
/// LEGO Worlds shows them (the user, 2026-11-21: "you can see the bricks
/// inside directly enclosing the camera"). Every face inside the block is
/// hidden by its neighbour, and the block's outer faces look away from the
/// camera, so without the faces near the camera drawn (`given::NEAR`) the
/// middle of the view is what lies behind the block, and not its red.
#[test]
fn a_camera_inside_a_solid_block_sees_the_faces_round_it() {
    let (_editor, port) = started();
    // (bricks 2 across, placed one by one so that the camera is among many: a filled cube is now a few long bricks,
    // the Longest brick setting being gone; and nothing drawn over them, the red arrow among it)
    call(port, "update_form", serde_json::json!({"index": 0, "settings": {"form": "bricks"}}));
    const ACROSS: i32 = 7;
    for n in 0..ACROSS * ACROSS * ACROSS {
        let at = [n % ACROSS, n / ACROSS % ACROSS, n / (ACROSS * ACROSS)].map(|k| 100 + 2 * k);
        call(port, "place_brick", serde_json::json!({"index": 0, "asset": "PB_DefaultMicroBrick", "at": at, "size": [2, 2, 2], "colour": "#e03030"}));
    }
    // (the brick the form starts with, away from the block)
    call(port, "delete_bricks", serde_json::json!({"index": 0, "bricks": [0]}));
    call(port, "set_view", serde_json::json!({"rulers": false, "rings": false, "arrows": false, "dots": false}));
    let forms: serde_json::Value = serde_json::from_str(&call(port, "get_workspace", serde_json::json!({}))).unwrap();
    assert_eq!(forms["forms"].as_array().map(|f| f.len()), Some(1), "the block alone: {forms}");
    let c: Vec<f64> = forms["forms"][0]["box_in_world"]["centre"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    // (off the middle of a cell, looking along a slant, so that faces of several bricks are in view)
    let at = [c[0] + 0.3, c[1] + 0.2, c[2] + 0.1];
    call(port, "move_camera", serde_json::json!({"path": [{"position": at, "look_at": [at[0] + 10.0, at[1] + 3.0, at[2] - 2.0]}]}));
    let [r, g, b] = middle(port);
    assert!(r > 1.5 * g && r > 1.5 * b && r > 20.0, "the middle of the view from inside the red block: {:?}", [r, g, b]);
}

/// The form's `turned`, as get_workspace gives it (16 is upright).
fn turned(port: u16) -> String {
    let forms: serde_json::Value = serde_json::from_str(&call(port, "get_workspace", serde_json::json!({}))).unwrap();
    forms["forms"][0]["settings"]["turned"].as_str().unwrap_or("16").to_string()
}

/// Keys pressed or let go of, in order, one a frame, with the mouse moved to `at` first.
fn keys(port: u16, at: [f64; 2], steps: &[(&str, bool)]) {
    let steps: Vec<serde_json::Value> = std::iter::once(serde_json::json!({"action": "move", "x": at[0], "y": at[1]})).chain(steps.iter().map(|(key, down)| serde_json::json!({"action": if *down { "key_down" } else { "key_up" }, "key": key, "x": at[0], "y": at[1]}))).collect();
    call(port, "pointer", serde_json::json!({ "steps": steps }));
}

/// The rotation keys, Brickadia's (the user, 2026-11-21), through the
/// window's events as the player's keys go: R tapped turns the cube the
/// editor starts with a quarter turn clockwise seen from above (16, upright,
/// to 19); Numpad 9 turns it back, and the top row's 9 does nothing; R held
/// with the cursor on the middle of the view, looking at the cube's -y
/// face, stands its top towards -y (15) when let go; held and let go of
/// after Escape, it turns nothing.
#[test]
fn r_taps_and_holds_and_the_number_pad_turn_the_form() {
    let (_editor, port) = started();
    let forms: serde_json::Value = serde_json::from_str(&call(port, "get_workspace", serde_json::json!({}))).unwrap();
    let c: Vec<f64> = forms["forms"][0]["box_in_world"]["centre"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    // (the camera square to the -y face, the middle of the view on the cube's middle)
    call(port, "move_camera", serde_json::json!({"path": [{"position": [c[0], c[1] - 150.0, c[2]], "look_at": c}]}));
    let middle = [640.0, 400.0];
    assert_eq!(turned(port), "16");
    keys(port, middle, &[("R", true), ("R", false)]);
    assert_eq!(turned(port), "19", "R tapped did not turn the cube a quarter turn clockwise");
    keys(port, middle, &[("9", true), ("9", false)]);
    assert_eq!(turned(port), "19", "the top row's 9 turned the cube");
    keys(port, middle, &[("Numpad9", true), ("Numpad9", false)]);
    assert_eq!(turned(port), "16", "Numpad 9 did not turn it back");
    keys(port, middle, &[("Numpad7", true), ("Numpad7", false)]);
    assert_eq!(turned(port), "19", "Numpad 7 did not turn it as R does");
    keys(port, middle, &[("Numpad9", true), ("Numpad9", false)]);
    // held: longer than a tap (`state::turning::HOLD_MS`) by the clock, the frames running on between the calls
    keys(port, middle, &[("R", true)]);
    std::thread::sleep(Duration::from_millis(600));
    keys(port, middle, &[("R", true), ("R", true), ("R", false)]);
    assert_eq!(turned(port), "15", "R held over the cube's -y face did not stand its top towards -y");
    keys(port, middle, &[("R", true)]);
    std::thread::sleep(Duration::from_millis(600));
    keys(port, [900.0, 100.0], &[("R", true), ("Escape", true), ("Escape", false), ("R", false)]);
    assert_eq!(turned(port), "15", "R held and let go of after Escape turned the cube");
    call(port, "quit", serde_json::json!({}));
}

/// Shift + drag of the cube's top dot (the user, 2026-11-20) grows the
/// whole cube about its middle, its proportions kept, through the window's
/// mouse: seen level from -y with the top dot in the middle of the view,
/// it is dragged up 100 pixels with Shift held.
#[test]
fn shift_dragging_the_top_dot_grows_the_whole_cube() {
    let (_editor, port) = started();
    let form = |port: u16| -> serde_json::Value { serde_json::from_str::<serde_json::Value>(&call(port, "get_workspace", serde_json::json!({}))).unwrap()["forms"][0].clone() };
    let before = form(port);
    let (c, high) = (before["box_in_world"]["centre"].clone(), before["box_in_world"]["high"].clone());
    let top = [c[0].as_f64().unwrap(), c[1].as_f64().unwrap(), high[2].as_f64().unwrap()];
    call(port, "move_camera", serde_json::json!({"path": [{"position": [top[0], top[1] - 150.0, top[2]], "look_at": top}]}));
    let mut steps = vec![serde_json::json!({"action": "move", "x": 640, "y": 400}), serde_json::json!({"action": "press", "x": 640, "y": 400, "shift": true})];
    steps.extend((1..=10).map(|k| serde_json::json!({"action": "move", "x": 640, "y": 400 - 10 * k, "shift": true})));
    steps.push(serde_json::json!({"action": "release", "x": 640, "y": 300, "shift": true}));
    call(port, "pointer", serde_json::json!({ "steps": steps }));
    let after = form(port);
    let (was, now) = (before["settings"]["radius"].as_str().unwrap().parse::<f64>().unwrap(), after["settings"]["radius"].as_str().unwrap().parse::<f64>().unwrap());
    assert!(now > was, "the cube did not grow: radius {was} to {now}");
    assert_eq!(after["settings"]["stretch"], before["settings"]["stretch"], "its proportions changed");
    // (about its middle, to the half cell a cube's middle is rounded to as it is built at another size)
    let centre = |f: &serde_json::Value| -> Vec<f64> { f["box_in_world"]["centre"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect() };
    assert!(centre(&after).iter().zip(centre(&before)).all(|(a, b)| (a - b).abs() <= 0.5), "it did not grow about its middle: {:?} to {:?}", centre(&before), centre(&after));
    call(port, "quit", serde_json::json!({}));
}

/// The eyedropper (the user, 2026-11-22): the icon beside the brick bar's
/// colour clicked, then the cube in the middle of the view, and the next
/// brick dragged in from the bar is the cube's colour. The icon is found
/// in a picture of the window: the first run of the colour button's own
/// colour along the bar, and 14 pixels past its end (measured: the button
/// to 475, the icon 481 to 498).
#[test]
fn the_eyedropper_takes_a_bricks_colour_for_the_next_brick() {
    let (_editor, port) = started();
    // (a blue cube: the next brick's colour is the light grey the colour button is found by)
    let cube = "#3070c0";
    call(port, "update_form", serde_json::json!({"index": 0, "settings": {}, "colour": {"mode": "one", "colours": [cube]}}));
    let forms: serde_json::Value = serde_json::from_str(&call(port, "get_workspace", serde_json::json!({}))).unwrap();
    let c: Vec<f64> = forms["forms"][0]["box_in_world"]["centre"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    call(port, "move_camera", serde_json::json!({"path": [{"position": [c[0] - 60.0, c[1] - 90.0, c[2] + 40.0], "look_at": c}]}));
    let (pixels, w, _) = picture(port, true);
    // (the next brick's colour, UNPAINTED, as the colour button shows it in the top of the bar's row: its lower edge is drawn darker)
    let row = 12;
    let like = |x: usize| pixels[row * w + x].iter().zip([214u8, 208, 196]).all(|(a, b)| a.abs_diff(b) <= 2);
    // (the first run of it 8 pixels or more long, and where it ends)
    let start = (0..w - 8).find(|&x| (x..x + 8).all(like)).expect("the colour button was not found in the bar");
    let end = (start..w).take_while(|&x| like(x)).last().unwrap();
    let click = |x: f64, y: f64| call(port, "pointer", serde_json::json!({"steps": [{"action": "move", "x": x, "y": y}, {"action": "press", "x": x, "y": y}, {"action": "release", "x": x, "y": y}]}));
    click(end as f64 + 14.0, 19.0);
    click(640.0, 400.0);
    drag(port, [611.0, 19.0], [900.0, 700.0]);
    let listed: serde_json::Value = serde_json::from_str(&call(port, "list_bricks", serde_json::json!({"index": 0}))).unwrap();
    assert_eq!(listed["bricks"][0]["colour"].as_str().map(|c| &c[..7]), Some(cube), "the brick placed after the eyedropper is not the cube's colour: {listed}");
    call(port, "quit", serde_json::json!({}));
}
