//! The rules of docs/plan/extending.md that a test can check, over the
//! source of both crates: so that a change that breaks one fails here and
//! does not wait for someone to read the rules.

use std::path::{Path, PathBuf};

/// Every `.rs` file under `dir`, with its text.
fn sources(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push((path.clone(), std::fs::read_to_string(&path).unwrap()));
        }
    }
}

/// The files over 1,500 lines on 2026-11-20, each held to a ceiling a
/// little above its size then (rule 10): one that grows past its ceiling
/// is split by form or concern, and taken off this list when it is.
const LONG: [(&str, usize); 3] = [
    ("core/src/grass.rs", 2050),
    ("core/src/grass/tests.rs", 2400),
    ("editor/src/state.rs", 2100),
];

/// Any other file, at most this many lines.
const MOST_LINES: usize = 1500;

#[test]
fn the_rules_of_extending_md_that_a_test_can_check() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for dir in ["core/src", "editor/src", "core/tests"] {
        sources(&root.join(dir), &mut files);
    }
    assert!(files.len() > 100, "only {} files were found: the search is broken", files.len());
    let mut amber = 0;
    for (path, text) in &files {
        let name = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        let lines = text.lines().count();
        let most = LONG.iter().find(|(long, _)| *long == name).map_or(MOST_LINES, |(_, most)| *most);
        assert!(lines <= most, "{name} has {lines} lines, more than {most}: split it by form or concern (docs/plan/extending.md, rule 10)");
        // (rule 11: a shader is a file of its own, never a string in Rust)
        assert!(![concat!("#vers", "ion 3"), concat!("#vers", "ion 4")].iter().any(|glsl| text.contains(glsl)), "{name} holds GLSL: shaders go in editor/src/shaders/ (rule 11)");
        // (rule 7: a fallback note's colour is written once, in `panel::NOTE_COLOUR`)
        amber += text.matches(concat!("from_rgb(255, ", "200, 90)")).count();
    }
    assert_eq!(amber, 1, "a note's colour is written more than once: draw a note with `panel::note_line` (rule 7)");
    for (long, _) in LONG {
        assert!(files.iter().any(|(path, _)| path.ends_with(long)), "{long} is on the list of long files and no longer exists: take it off");
    }
}

/// Every test runs and passes: none is marked ignore (the user, 2026-11-21:
/// "All tests should pass. A test that is 'not meant to pass' doesn't make
/// sense"). A measurement goes in its crate's measuring example (`measure_core`, `measure_editor`), and a
/// test that cannot pass where it runs is changed to run where it can
/// (docs/development.md, "Test it").
#[test]
fn no_test_is_left_out() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for dir in ["core/src", "editor/src", "core/tests", "editor/tests"] {
        sources(&root.join(dir), &mut files);
    }
    // (written in two halves, so that this file does not find itself)
    let left_out: Vec<String> = files.iter().filter(|(_, text)| text.contains(concat!("#[ig", "nore"))).map(|(path, _)| path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/")).collect();
    assert!(left_out.is_empty(), "tests marked ignore in {left_out:?}: make each pass where it runs, or move a measurement to its crate's measuring example, `measure_core` or `measure_editor` (docs/development.md, \"Test it\")");
}

/// docs/mcp.md's rows for a table, written between its two markers: one
/// to a value, made of the sentence MCP's tools list gives it (rule 5).
fn rows(fields: &[&brickloft_core::settings::Field], lines: Vec<String>, end: &str) -> String {
    let mut out = format!("| Value | Meaning |{end}|---|---|{end}");
    for (f, line) in fields.iter().zip(lines) {
        let name = brickloft_core::settings::names(&[f]);
        let rest = line[name.replace(',', " and ").len()..].trim_start_matches([',', ' ']).to_string();
        // ("(1 if not given): ..." of a seed or a word reads "1 if not given: ...")
        let rest = rest.strip_prefix('(').map_or(rest.clone(), |r| r.replacen("): ", ": ", 1));
        let names: Vec<String> = name.split(',').map(|n| format!("`{n}`")).collect();
        out += &format!("| {} | {} |{end}", names.join(", "), rest.replace('|', r"\|"));
    }
    out
}

/// The docs hold every setting of every table: docs/mcp.md's rows for
/// the plain tables are written from them (between the markers
/// `<!-- rows of NAME -->` and `<!-- end of rows -->`), a table by kind's
/// names are in it, and each control's label is in docs/features.md. Run
/// with `BRICKLOFT_WRITE_DOCS=1` to write the rows after a table changes.
#[test]
fn the_docs_hold_every_setting_of_every_table() {
    use brickloft_core::{canvas::Canvas, furniture::Furniture, glass::Glass, grass::Grass, maze::Maze, pattern::Mosaic, pillar::Pillar, rotunda::Rotunda, tree::Tree};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let path = root.join("docs/mcp.md");
    let mcp = std::fs::read_to_string(&path).unwrap();
    let end = if mcp.contains("\r\n") { "\r\n" } else { "\n" };
    let mut written = mcp.clone();
    for (name, fields, lines) in [("grass", Grass::FIELDS, Grass::mcp_lines()), ("maze", Maze::FIELDS, Maze::mcp_lines()), ("pillar", Pillar::FIELDS, Pillar::mcp_lines()), ("mosaic", Mosaic::FIELDS, Mosaic::mcp_lines()), ("glass", Glass::FIELDS, Glass::mcp_lines()), ("canvas", Canvas::FIELDS, Canvas::mcp_lines()), ("rotunda", Rotunda::FIELDS, Rotunda::mcp_lines())] {
        let start = format!("<!-- rows of {name} -->{end}");
        let from = written.find(&start).unwrap_or_else(|| panic!("docs/mcp.md has no `<!-- rows of {name} -->`")) + start.len();
        let to = from + written[from..].find("<!-- end of rows -->").expect("a table's rows in docs/mcp.md have no end marker");
        written.replace_range(from..to, &rows(fields, lines, end));
    }
    if written != mcp {
        if std::env::var_os("BRICKLOFT_WRITE_DOCS").is_some() {
            std::fs::write(&path, &written).unwrap();
        } else {
            panic!("docs/mcp.md's rows are not its settings tables': run `BRICKLOFT_WRITE_DOCS=1 cargo test -p brickloft-core --test layout` to write them");
        }
    }
    // (a table by kind's values are a list in one row, `[kind, seed, fullness, ...]`: each a word of its own there)
    let word = |text: &str, name: &str| text.match_indices(name).any(|(at, _)| ![text[..at].chars().next_back(), text[at + name.len()..].chars().next()].iter().flatten().any(|c| c.is_alphanumeric() || *c == '_'));
    let mut missing = Vec::new();
    for fields in [Tree::FIELDS, Furniture::FIELDS] {
        missing.extend(brickloft_core::settings::names(fields).split(',').filter(|name| !word(&mcp, name)).map(|name| format!("docs/mcp.md does not name `{name}`")));
    }
    // (a label's words before any bracket, in any case and across lines: "Base (Roman Doric)" is told of as "a base")
    let features = std::fs::read_to_string(root.join("docs/features.md")).unwrap().split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    for fields in [Grass::FIELDS, Maze::FIELDS, Pillar::FIELDS, Mosaic::FIELDS, Glass::FIELDS, Canvas::FIELDS, Rotunda::FIELDS, Tree::FIELDS, Furniture::FIELDS] {
        missing.extend(fields.iter().filter(|f| !f.label.is_empty() && !features.contains(&f.label.split(" (").next().unwrap().to_lowercase())).map(|f| format!("docs/features.md does not tell of {} (`{}`)", f.label, f.name)));
    }
    assert!(missing.is_empty(), "{}", missing.join("
"));
}

/// The user, 2026-11-21: "Any launch arguments should be documented."
/// Every `--option` the editor's launch reads (`editor/src/launch.rs`, its
/// tests left out, which name options it refuses) and every
/// `BRICKLOFT_…` environment variable read anywhere in the source is named
/// in docs/development.md, so a new one fails here until it is written up.
#[test]
fn every_launch_option_and_variable_is_documented() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let docs = std::fs::read_to_string(root.join("docs/development.md")).unwrap();
    let launch = std::fs::read_to_string(root.join("editor/src/launch.rs")).unwrap();
    let launch = launch.split("#[cfg(test)]").next().unwrap();
    let mut missing = Vec::new();
    // (the options: a quoted "--name", not the bare "--" that ends them)
    for part in launch.split('"').skip(1).step_by(2) {
        if part.len() > 2 && part.starts_with("--") && part[2..].chars().all(|c| c.is_ascii_lowercase() || c == '-') && !docs.contains(&format!("`{part}")) {
            missing.push(part.to_string());
        }
    }
    let mut files = Vec::new();
    // (and the examples, which the measurements that read some of them are)
    for dir in ["core/src", "editor/src", "core/tests", "editor/tests", "core/examples", "editor/examples"] {
        sources(&root.join(dir), &mut files);
    }
    for (_, text) in &files {
        let mut rest = text.as_str();
        while let Some(at) = rest.find("BRICKLOFT_") {
            let name: String = rest[at..].chars().take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_').collect();
            rest = &rest[at + name.len()..];
            if name.len() > "BRICKLOFT_".len() && !name.ends_with('_') && !docs.contains(&name) && !missing.contains(&name) {
                missing.push(name);
            }
        }
    }
    assert!(missing.is_empty(), "read by the editor but not in docs/development.md: {missing:?}");
}

