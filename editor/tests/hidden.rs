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
