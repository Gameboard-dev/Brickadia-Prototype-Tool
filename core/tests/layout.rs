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

/// The files over 1,500 lines on 2026-11-21, each held to a ceiling a
/// little above its size then (rule 10): one that grows past its ceiling
/// is split by form or concern, and taken off this list when it is.
const LONG: [(&str, usize); 10] = [
    ("core/src/tree.rs", 5400),
    ("core/src/spec.rs", 4500),
    ("core/src/grass.rs", 3500),
    ("core/src/pattern.rs", 2800),
    ("core/src/grass/tests.rs", 2300),
    ("core/src/glass.rs", 2100),
    ("core/src/fit_planar.rs", 1800),
    ("core/src/pillar.rs", 1600),
    ("editor/src/state.rs", 2500),
    ("editor/src/gif.rs", 2000),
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
