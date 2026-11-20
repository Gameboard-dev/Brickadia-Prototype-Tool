# Brickloft

Rust, two crates: `core` (forms to bricks, no window) and `editor` (the
window, the panel, MCP). Before changing code, read:

- [docs/plan/code-map.md](docs/plan/code-map.md): what each module is for,
  and the files a common change touches;
- [docs/plan/extending.md](docs/plan/extending.md): the rules for adding a
  setting, a form, a plant kind or an MCP tool without repeating code;
- [docs/development.md](docs/development.md): building, testing, running.

Standing rules:

- **Never run `cargo fmt`.** Long lines are deliberate; formatting would
  rewrite every file and bury the change.
- **Line endings.** Working copies are CRLF and the index LF
  (`core.autocrlf`). Write files with CRLF; do not use `sed -i`, which
  drops the CR.
- **Each language in its own file.** Shaders in `editor/src/shaders/`,
  help in `help.json`, MCP schemas in `mcp_tools.json`; never code of one
  language in a string of another.
- **Run the editor hidden only:** `cargo run --release -p brickloft-editor
  -- --claude --hidden --port 0`, never visibly and never on port 7878,
  and quit it after (the `quit` tool).
- **No new dependency** without a reason weighed against compile time,
  and no procedural macro crate; `macro_rules!` is fine.
- **Consolidate rather than repeat.** A setting is written once in its
  form's table; shared behaviour is one helper; a form's code goes in its
  own file. Nothing may get slower at run time or noticeably to compile.
- **Read long files by ranges** found with a search, never whole.
- **Tests:** `cargo test --workspace --release --no-fail-fast`. The save
  round trips, the MCP tests, the pinned lawn prints and plantings must
  pass unchanged. `a_giant_mushroom_builds_in_a_few_seconds` and
  `a_large_pillar_is_quick` flake under load: rerun them alone.
- **Docs** are plain and short; a change updates the docs it touches.
