//! Tests of the MCP server: the protocol, the socket, and the tools that only ask.

use super::*;

mod forms;
mod landscape;
mod recolour;

fn no_tools(_: &str, _: &Value) -> Answered {
    Err("no tool was expected to be called".into())
}

#[test]
fn the_handshake_and_the_list_of_tools_are_answered() {
    let hello = answer(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}"#, &no_tools).unwrap();
    assert_eq!(hello["result"]["protocolVersion"], "2025-03-26", "the version asked for, since this speaks it");
    assert!(hello["result"]["capabilities"]["tools"].is_object());
    let newer = answer(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2099-01-01"}}"#, &no_tools).unwrap();
    assert_eq!(newer["result"]["protocolVersion"], VERSIONS[0]);
    // a notification wants no answer
    assert!(answer(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, &no_tools).is_none());
    let listed = answer(r#"{"jsonrpc":"2.0","id":"a","method":"tools/list"}"#, &no_tools).unwrap();
    let tools = listed["result"]["tools"].as_array().expect("mcp_tools.json is not a list of tools");
    assert_eq!(listed["id"], "a");
    for tool in tools {
        assert!(tool["name"].is_string() && tool["description"].is_string() && tool["inputSchema"]["type"] == "object", "a tool is missing its name, description or schema: {tool}");
    }
    // every tool listed is one `apply` knows, and the other way about
    let mut state = State::new();
    // (but for the picture, which the frame loop gives once it has drawn)
    // (and for a recording, which would be started in the pictures folder of whoever runs the tests: `gif` has its own)
    // (and for quit, which the frame loop carries out: see `only_a_hidden_editor_is_closed_by_quit_and_once_its_answer_has_gone`)
    // (and for pointer, whose steps the frame loop gives the view: see `Server::next_pointer`)
    for name in tool_names().into_iter().filter(|name| name != "take_screenshot" && name != "start_gif" && name != "quit" && name != "pointer") {
        let said = apply(&mut state, &name, &json!({}), || 0.0);
        assert!(!said.is_err_and(|e| e.starts_with("Unknown tool")), "{name} is listed and not carried out");
    }
    // (34 with set_pillar_height, 2026-11-23; 36 with generate_glass_picture and open_glass_image, now generate_canvas_picture and open_canvas_image)
    assert_eq!(tool_names().len(), 36);
    // the steps `pointer` takes, each checked
    assert_eq!(pointer_steps(&json!({"steps": [{"action": "press", "x": 10, "y": 20.5, "ctrl": true}, {"action": "release", "x": 12, "y": 20, "button": "right"}]})).unwrap(), [Pointing { kind: Step::Press, at: [10.0, 20.5], right: false, ctrl: true, shift: false, alt: false }, Pointing { kind: Step::Release, at: [12.0, 20.0], right: true, ctrl: false, shift: false, alt: false }]);
    for bad in [json!({}), json!({"steps": []}), json!({"steps": [{"action": "click", "x": 1, "y": 1}]}), json!({"steps": [{"action": "move", "x": -1, "y": 1}]}), json!({"steps": [{"action": "move", "x": 1, "y": 1, "button": "middle"}]})] {
        assert!(pointer_steps(&bad).is_err(), "{bad}");
    }
    // a key, told from the top row's when it is the number pad's; only the keys named
    assert_eq!(pointer_steps(&json!({"steps": [{"action": "key_down", "x": 1, "y": 2, "key": "Numpad7"}, {"action": "key_up", "x": 1, "y": 2, "key": "7"}]})).unwrap().iter().map(|p| p.kind).collect::<Vec<_>>(), [Step::Key { key: three_d::Key::Num7, down: true, numpad: true }, Step::Key { key: three_d::Key::Num7, down: false, numpad: false }]);
    for bad in [json!({"steps": [{"action": "key_down", "x": 1, "y": 2, "key": "Q"}]}), json!({"steps": [{"action": "key_up", "x": 1, "y": 2}]})] {
        assert!(pointer_steps(&bad).is_err(), "{bad}");
    }
}

#[test]
fn a_change_built_behind_the_window_is_told_by_get_jobs_and_stopped_by_cancel_job() {
    let mut state = State::new();
    state.refresh(|| 0.0);
    let before = state.forms();
    let told: Value = serde_json::from_str(&apply(&mut state, "update_form", &json!({ "index": 0, "settings": { "form": "tree", "tree": "oak", "radius": 150, "rise": 260 }, "wait": false }), || 0.0).unwrap()).unwrap();
    assert!(told["building"].is_string(), "{told}");
    // the next frame begins it behind the window (as one that outlasts the window's wait)
    state.patience_ms = 0.0;
    state.refresh_behind(|| 0.0);
    let jobs: Value = serde_json::from_str(&apply(&mut state, "get_jobs", &json!({}), || 0.0).unwrap()).unwrap();
    assert_eq!((jobs["jobs"][0]["name"].as_str(), jobs["jobs"][0]["cancel"].as_str()), (Some("Building the oak"), Some("build")), "{jobs}");
    apply(&mut state, "cancel_job", &json!({ "job": "build" }), || 0.0).unwrap();
    assert!(state.forms() == before && state.jobs().is_empty());
    assert!(apply(&mut state, "cancel_job", &json!({ "job": "build" }), || 0.0).is_err());
    assert!(apply(&mut state, "cancel_job", &json!({ "job": "everything" }), || 0.0).is_err());
}

#[test]
fn the_tools_that_only_ask_say_so_and_change_nothing() {
    // (`readOnlyHint` in mcp_tools.json: the view does not announce them, and asking for the workspace counts as no change)
    let only: Vec<String> = tool_names().into_iter().filter(|name| read_only(name)).collect();
    assert_eq!(only, ["get_workspace", "take_screenshot", "measure_between", "get_camera", "list_meshes", "list_brick_assets", "list_bricks", "get_jobs"]);
    let mut state = State::new();
    state.refresh(|| 0.0);
    let (scene, forms) = (state.scene, state.forms());
    for name in ["get_workspace", "get_camera", "list_meshes", "get_jobs"] {
        apply(&mut state, name, &json!({}), || 0.0).unwrap();
        assert_eq!((state.scene, state.forms()), (scene, forms.clone()), "{name} changed something");
    }
    // and the address the panel shows is the port listened on, 7878 unless the program was told another
    assert_eq!(crate::claude_address(state.claude_port), "http://127.0.0.1:7878/mcp");
}

#[test]
fn what_is_not_understood_is_refused_in_the_protocols_own_terms() {
    assert_eq!(answer("not json", &no_tools).unwrap()["error"]["code"], -32700);
    assert_eq!(answer(r#"{"jsonrpc":"2.0","id":2,"method":"resources/list"}"#, &no_tools).unwrap()["error"]["code"], -32601);
    assert_eq!(answer(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"format_disk"}}"#, &no_tools).unwrap()["error"]["code"], -32602);
    assert_eq!(answer(r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#, &no_tools).unwrap()["error"]["code"], -32600);
    // a tool that fails says so in its result, as the protocol has it
    let failed = answer(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"get_workspace"}}"#, &no_tools).unwrap();
    assert_eq!(failed["result"]["isError"], true);
}

#[test]
fn a_request_is_taken_only_from_this_computer_and_only_as_a_post_to_the_endpoint() {
    let head = |text: &str| parse_head(text).unwrap();
    let good = head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878\r\nContent-Length: 12\r\nMCP-Protocol-Version: 2025-06-18");
    assert_eq!((good.length, refusal(&good)), (12, None));
    assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: localhost:7878")), None);
    // a web page elsewhere that has had its name pointed at this computer
    assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: evil.example:7878")).unwrap().0, 403);
    assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878\r\nOrigin: https://evil.example")).unwrap().0, 403);
    assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878\r\nOrigin: http://localhost:3000")), None);
    assert_eq!(refusal(&head("POST /mcp HTTP/1.1")).unwrap().0, 403, "no Host at all");
    assert_eq!(refusal(&head("GET /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878")).unwrap().0, 405);
    assert_eq!(refusal(&head("POST /other HTTP/1.1\r\nHost: 127.0.0.1:7878")).unwrap().0, 404);
    assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878\r\nMCP-Protocol-Version: 1999-01-01")).unwrap().0, 400);
    assert_eq!(refusal(&head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:7878\r\nContent-Length: 99999999")).unwrap().0, 413);
    assert!(parse_head("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nTransfer-Encoding: chunked").is_err());
    assert!(parse_head("nonsense").is_err());
}

/// Send one request to the server as a client would, and read the answer.
fn post(port: u16, host: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(stream, "POST /mcp HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn a_tool_called_over_the_socket_changes_the_workspace_on_the_frame_loop() {
    let (mut server, port) = Server::start_on(0).unwrap();
    let host = format!("127.0.0.1:{port}");
    // answered by the listener alone
    let hello = post(port, &host, r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
    assert!(hello.starts_with("HTTP/1.1 200 OK") && hello.contains("application/json") && hello.contains(r#""name":"brickloft""#), "{hello}");
    // the body is one chunk: its length in hexadecimal, itself, and an empty chunk to end
    let (_, body) = hello.split_once("\r\n\r\n").unwrap();
    let (length, rest) = body.split_once("\r\n").unwrap();
    let length = usize::from_str_radix(length, 16).expect("the chunk has no length");
    assert_eq!(&rest[length..], "\r\n0\r\n\r\n", "{hello}");
    assert!(serde_json::from_str::<Value>(&rest[..length]).is_ok(), "{hello}");
    assert!(post(port, &host, r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).starts_with("HTTP/1.1 202"));
    assert!(post(port, "evil.example", r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#).starts_with("HTTP/1.1 403"));
    // a tool call waits for the frame loop, which is this thread
    let asking = std::thread::spawn(move || post(port, &host, r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"add_form","arguments":{"settings":{"form":"pyramid","radius":8}}}}"#));
    let mut state = State::new();
    let mut called = Vec::new();
    while called.is_empty() {
        called = server.serve(&mut state, || 0.0);
        std::thread::sleep(Duration::from_millis(5));
    }
    let answer = asking.join().unwrap();
    assert_eq!(called, ["add_form"]);
    assert!(answer.starts_with("HTTP/1.1 200 OK") && answer.contains(r#""isError":false"#), "{answer}");
    assert_eq!((state.others.len(), state.spec.form, state.spec.radius), (1, brickloft_core::spec::Form::Pyramid, 8.0));
    // and the camera is sent to look at what was added, from the way it was looking
    let centre = extents(&state)[0].as_ref().unwrap().centre_in_world(&state.full_spec());
    assert_eq!((state.flight.len(), state.flight[0].look_at), (1, centre.to_array()));
    assert!(state.flight[0].to[0] < centre.x - 12.0, "the camera was not sent back along its line of sight: {:?}", state.flight[0]);
    state.flight.clear();
    // a picture is asked for, waited for until a frame has been drawn, and given
    let host = format!("127.0.0.1:{port}");
    let asking = std::thread::spawn(move || post(port, &host, r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"take_screenshot","arguments":{"max_width":64}}}"#));
    while server.waiting_for_a_picture() == 0 {
        server.serve(&mut state, || 0.0);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!server.wants_picture(true), "a picture was due in the frame it was asked for");
    // (and, while forms are still being built behind the window, not until they are, for a while: see `PICTURE_PATIENCE`)
    server.building = 3;
    server.serve(&mut state, || 0.0);
    assert!(!server.wants_picture(true), "a picture was due while plants were still being built");
    server.building = 0;
    assert!(server.wants_picture(true) && !server.wants_picture(false));
    // the view before the panel is drawn is not what was asked for
    server.give_picture(false, 1, 1, &[[0, 0, 0, 255]]);
    assert!(server.wants_picture(true));
    // a window 200 by 100, red on the left and blue on the right
    let window: Vec<[u8; 4]> = (0..200 * 100).map(|i| if i % 200 < 100 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
    server.give_picture(true, 200, 100, &window);
    let answer = asking.join().unwrap();
    assert!(answer.contains(r#""type":"image""#) && answer.contains(r#""mimeType":"image/png""#), "{answer}");
    // (a PNG file begins with these bytes, which in base64 are these letters)
    assert!(answer.contains(r#""data":"iVBORw0KGgo"#), "{answer}");
    assert!(!server.wants_picture(true));
    // once it is dropped nothing listens there
    drop(server);
    std::thread::sleep(Duration::from_millis(120));
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err(), "still listening after being switched off");
}

/// Call one tool over the socket, carrying out calls on the frame loop
/// (this thread) until it has been answered, and give back the answer.
fn call_over_the_socket(server: &mut Server, port: u16, body: &'static str) -> String {
    let asking = std::thread::spawn(move || post(port, &format!("127.0.0.1:{port}"), body));
    let mut state = State::new();
    while !asking.is_finished() {
        server.serve(&mut state, || 0.0);
        std::thread::sleep(Duration::from_millis(5));
    }
    asking.join().unwrap()
}

#[test]
fn only_a_hidden_editor_is_closed_by_quit_and_once_its_answer_has_gone() {
    const QUIT: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"quit","arguments":{}}}"#;
    let (mut server, port) = Server::start_on(0).unwrap();
    assert_ne!(port, 0, "the port taken is said, not the 0 asked for");
    // an editor with a window is the player's to close
    let refused = call_over_the_socket(&mut server, port, QUIT);
    assert!(refused.contains(r#""isError":true"#) && refused.contains("--hidden"), "{refused}");
    assert!(!server.closed());
    // a hidden one closes, but not while the answer may still be on its way
    server.may_quit = true;
    let asking = std::thread::spawn(move || post(port, &format!("127.0.0.1:{port}"), QUIT));
    let mut state = State::new();
    while server.serve(&mut state, || 0.0).is_empty() {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!server.closed(), "closed with the answer to quit still to be sent");
    let answer = asking.join().unwrap();
    assert!(answer.contains(r#""isError":false"#) && answer.contains("closing"), "{answer}");
    let waited = Instant::now();
    while !server.closed() {
        assert!(waited.elapsed() < LINGER + SOCKET_WAIT + Duration::from_secs(2), "not closed once the answer had gone");
        std::thread::sleep(Duration::from_millis(5));
    }
    // and a call that comes while it closes is told so, not carried out
    let late = call_over_the_socket(&mut server, port, r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"add_form","arguments":{"settings":{"form":"cube"}}}}"#);
    assert!(late.contains(r#""isError":true"#) && late.contains("closing"), "{late}");
    // a connection was made a moment ago
    assert!(server.idle() < Duration::from_secs(5), "{:?}", server.idle());
}

#[test]
fn a_picture_is_shrunk_by_whole_pixels_and_written_as_base64() {
    // the examples of the standard itself
    for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
        assert_eq!(base64(plain.as_bytes()), coded);
    }
    let window: Vec<[u8; 4]> = (0..200 * 100).map(|i| if i % 200 < 100 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
    // 200 wide into at most 64: every fourth pixel, 50 by 25
    let (w, h, small) = shrunk(200, 100, &window, 64);
    assert_eq!((w, h, small.len()), (50, 25, 50 * 25));
    assert_eq!((small[0], small[49]), ([255, 0, 0, 255], [0, 0, 255, 255]));
    // already narrow enough: as it was
    assert_eq!(shrunk(200, 100, &window, 1280), (200, 100, window.clone()));
    let png = crate::send::png_of(w, h, &small).unwrap();
    assert_eq!(&png[1..4], b"PNG");
}

#[test]
fn the_camera_is_asked_about_and_sent_on_a_flight() {
    let mut state = State::new();
    state.camera_at = ([10.0, -20.0, 5.0], [0.0, 1.0, 0.0]);
    let now: Value = serde_json::from_str(&apply(&mut state, "get_camera", &json!({}), || 0.0).unwrap()).unwrap();
    assert_eq!((now["position"].clone(), now["heading_degrees"].clone(), now["tilt_degrees"].clone()), (json!([10.0, -20.0, 5.0]), json!(90.0), json!(0.0)));
    let before = state.forms();
    apply(&mut state, "move_camera", &json!({ "path": [{ "position": [0, -40, 20], "look_at": [0, 0, 5], "seconds": 2 }, { "position": [40, 0, 20], "look_at": [0, 0, 5] }] }), || 0.0).unwrap();
    assert_eq!(state.flight.len(), 2);
    assert_eq!(state.flight[0], Leg { to: [0.0, -40.0, 20.0], look_at: [0.0, 0.0, 5.0], seconds: 2.0 });
    assert_eq!(state.flight[1].seconds, 0.0, "a leg given no time is a jump");
    assert_eq!(state.forms(), before, "moving the camera changed a form");
    for bad in [json!({}), json!({ "path": [] }), json!({ "path": [{ "position": [0, 0], "look_at": [0, 0, 0] }] }), json!({ "path": [{ "position": [1e9, 0, 0], "look_at": [0, 0, 0] }] }), json!({ "path": [{ "position": [0, 0, 0], "look_at": [0, 0, 1], "seconds": 9999 }] }), json!({ "path": vec![json!({ "position": [0, 0, 0], "look_at": [0, 0, 1] }); 40] })] {
        assert!(apply(&mut state, "move_camera", &bad, || 0.0).is_err(), "{bad} was accepted");
    }
    assert_eq!(state.flight.len(), 2, "a flight that was refused replaced the one being flown");
}

#[test]
fn what_is_drawn_over_the_bricks_is_switched_on_and_off() {
    let mut state = State::new();
    let said: Value = serde_json::from_str(&apply(&mut state, "set_view", &json!({ "rulers": false, "dots": false, "floor_below": 12 }), || 0.0).unwrap()).unwrap();
    assert_eq!((state.show_ruler, state.show_dots, state.show_rings, state.show_arrows, state.floor_gap), (false, false, true, true, 12.0));
    assert_eq!(said["rings"], true);
    // a mistake anywhere in it, and none of it is done
    assert!(apply(&mut state, "set_view", &json!({ "rulers": true, "floor_below": 900 }), || 0.0).is_err());
    assert!(apply(&mut state, "set_view", &json!({ "rings": "no" }), || 0.0).is_err());
    assert_eq!((state.show_ruler, state.show_rings), (false, true));
    // the brick bar's search, as the player types it; left as it is when not given
    let said: Value = serde_json::from_str(&apply(&mut state, "set_view", &json!({ "brick_search": "oct" }), || 0.0).unwrap()).unwrap();
    assert_eq!((state.brick_search.as_str(), &said["brick_search"]), ("oct", &json!("oct")));
    apply(&mut state, "set_view", &json!({ "dots": true }), || 0.0).unwrap();
    assert_eq!(state.brick_search, "oct");
    assert!(apply(&mut state, "set_view", &json!({ "brick_search": 3 }), || 0.0).is_err());
}

/// save_world writes what a copy would copy as a world, named as Windows
/// allows, refuses a name taken unless told to replace it, and asks for a
/// name. (In a folder of the system's temporary folder: see `world::folder`.)
#[test]
fn save_world_writes_the_copied_bricks_and_replaces_a_world_only_when_told() {
    let mut state = State::new();
    state.refresh(|| 0.0);
    let ask = json!({ "name": "MCP: a world?" });
    let first: Value = serde_json::from_str(&apply(&mut state, "save_world", &ask, || 0.0).unwrap()).unwrap();
    let path = std::path::PathBuf::from(first["saved"].as_str().unwrap());
    assert!(path.starts_with(std::env::temp_dir()) && path.ends_with("MCP a world.brdb"), "{first}");
    assert_eq!(first["bricks"].as_u64(), Some(state.copied().0.len() as u64));
    assert!(first["bricks"].as_u64() > Some(0) && first["outside_the_games_folder"].is_null(), "{first}");
    assert!(state.toast.as_ref().is_some_and(|t| t.0.starts_with("Saved the world")));
    let before = std::fs::read(&path).unwrap();
    // taken: refused, saying how to replace it, and the world left as it was
    let taken = apply(&mut state, "save_world", &ask, || 0.0).unwrap_err();
    assert!(taken.contains("replace: true") && taken.contains("MCP a world.brdb"), "{taken}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let replaced: Value = serde_json::from_str(&apply(&mut state, "save_world", &json!({ "name": "MCP: a world?", "replace": true }), || 0.0).unwrap()).unwrap();
    assert_eq!(replaced["saved"], first["saved"]);
    for nameless in [json!({}), json!({ "name": "  " }), json!({ "name": 3 })] {
        assert!(apply(&mut state, "save_world", &nameless, || 0.0).unwrap_err().contains("name"), "{nameless}");
    }
    let _ = std::fs::remove_file(&path);
}

/// save_world sets the world's lowest brick on the game's ground, and
/// raises it from there by `z_offset` microbricks, whole or ending in a
/// half, saying both; anything else is refused before a file is written.
#[test]
fn save_world_sets_the_world_on_the_ground_and_raises_it_by_its_z_offset() {
    use brdb::IntoReader;
    let mut state = State::new();
    state.refresh(|| 0.0);
    // the floor of the lowest brick of a world's file, in game units
    let lowest = |path: &str| {
        let file = brdb::Brdb::open(path).unwrap().into_reader();
        let data = file.read_global_data().unwrap();
        let mut low = i32::MAX;
        for chunk in file.brick_chunk_index(1).unwrap() {
            for b in file.brick_chunk_soa(1, chunk.index).unwrap().iter_bricks(chunk.index, data.clone()) {
                low = low.min(b.unwrap().local_bounds().0.z);
            }
        }
        low
    };
    let (bricks, forms) = state.copied();
    let ground = crate::world::on_ground(&bricks, &forms).unwrap();
    let on: Value = serde_json::from_str(&apply(&mut state, "save_world", &json!({ "name": "MCP ground" }), || 0.0).unwrap()).unwrap();
    assert_eq!((on["z_offset"].as_f64(), on["raised"].as_f64()), (Some(0.0), Some(f64::from(ground) / 2.0)), "{on}");
    assert_eq!(lowest(on["saved"].as_str().unwrap()), 0);
    let up: Value = serde_json::from_str(&apply(&mut state, "save_world", &json!({ "name": "MCP raised", "z_offset": 2.5 }), || 0.0).unwrap()).unwrap();
    assert_eq!((up["z_offset"].as_f64(), up["raised"].as_f64()), (Some(2.5), Some(f64::from(ground) / 2.0 + 2.5)), "{up}");
    assert_eq!(lowest(up["saved"].as_str().unwrap()), 5);
    let down: Value = serde_json::from_str(&apply(&mut state, "save_world", &json!({ "name": "MCP sunk", "z_offset": -3 }), || 0.0).unwrap()).unwrap();
    assert_eq!(lowest(down["saved"].as_str().unwrap()), -6);
    for wrong in [json!(2.25), json!("2"), json!(1e9), json!(true)] {
        let said = apply(&mut state, "save_world", &json!({ "name": "MCP wrong", "z_offset": wrong }), || 0.0).unwrap_err();
        assert!(said.contains("z_offset"), "{wrong}: {said}");
    }
    let folder = crate::world::folder().unwrap().path;
    assert!(!folder.join("MCP wrong.brdb").exists());
    for saved in [&on, &up, &down] {
        let _ = std::fs::remove_file(saved["saved"].as_str().unwrap());
    }
}
