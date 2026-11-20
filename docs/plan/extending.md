# Rules for extending the code

Step 1 of [consolidation.md](consolidation.md) found one Landscape setting
typed by hand in 11 places across 8 files, its range written four times
and its meaning five. These rules keep a change in as few places as
possible. Each says why, and where the code shows it. A rule marked
**test** fails `cargo test` when broken; the rest rely on review.

1. **A setting is written once, in its form's table.** Its name, kind,
   range, default (and a new form's, where it differs for a reason the
   entry gives), label, help and MCP sentence are one entry; the
   struct, `Default`, `usual`, `clamped`, the save line, the panel's
   label and range, the help and the MCP text come from it. Why: copies
   drift, and nothing checks them against each other. See
   `core/src/grass/settings.rs`. (Forms without a table yet: see the
   code map's checklist, and convert the form before adding to it.)
2. **A new setting goes at the end of its table.** The order is the save
   line's, and MCP may send a line that stops early. Why: a value moved
   to another place still round-trips, so no test sees it. See
   `every_setting_is_read_from_its_place_in_a_version_3_line` in
   `core/src/report/text.rs`.
3. **Every table setting has an MCP sentence, help if it has a control,
   a name of its own and a range that is not empty.** **Test:**
   `every_setting_of_a_table_has_a_name_of_its_own_help_and_mcp_text` in
   `core/src/settings.rs`. Why: a setting a player or Claude cannot read
   about is one they cannot use.
4. **Every `help.json` entry is asked for, and every name asked for is
   written.** **Test:** `every_explanation_asked_for_is_written_and_every_one_written_is_used`
   in `editor/src/panel/tests.rs`. Why: dead help is read and trusted.
5. **Help, MCP text and the docs' rows come from the table, never
   copied.** The panel draws a table setting with `slider`, `decimal`,
   `pair` or `tick` in `editor/src/panel.rs`, which take the label and
   help from its `Field`; the MCP text is put into `mcp_tools.json` from
   `mcp_text` when the tools are listed; docs/mcp.md's rows for a plain
   table are its `mcp_lines`, written between `<!-- rows of NAME -->` and
   `<!-- end of rows -->` by `BRICKLOFT_WRITE_DOCS=1 cargo test -p
   brickloft-core --test layout`. **Test:**
   `the_docs_hold_every_setting_of_every_table` in `core/tests/layout.rs`
   (the rows are the tables', a table by kind's names are in mcp.md, each
   control's label is in features.md). Why: the same sentence in two
   files is two sentences a month later; mcp.md's Mosaic border said 0
   to 8 after the table made it 0 to 6.
6. **Behaviour of a setting's own is a hook beside its control, not a
   second copy of the control.** A note when it falls back, a control
   shown only in some cases, a change that sets other things: written in
   `panel/<form>.rs` around the one-line control, naming the setting's
   `Field` for its help. See the River width and Climate in
   `editor/src/panel/landscape.rs`.
7. **A fallback note goes through the one helper.** A setting that falls
   back says what was built and why, and its control is set to it; the
   panel shows the note with `note_line` in `editor/src/panel.rs`, in its
   one colour, and MCP's `get_workspace` tells it under its name in
   `State::NOTES` (`editor/src/state/build.rs`), the one list of notes. **Test:** `the_rules_of_extending_md_that_a_test_can_check` in
   `core/tests/layout.rs` (the note's colour is written once). Why: a
   note drawn by hand in each place drifts in colour, wording and help.
8. **What a change sets beyond itself is done once, for the panel and
   MCP alike.** For the Landscape it is `follow_landscape` in
   `editor/src/state/landscape.rs` (Climate, Style, River width, Shore
   width, Leaves),
   which the panel reaches through `State::change_landscape` and MCP's
   `add_form` and `update_form` call directly; never write it again
   inline in `mcp/tools.rs`. Why: the two copies drifted (MCP froze a
   Winter pond only when no colours were given).
9. **A form's own code goes in the file of that form:**
   `state/<form>.rs`, `panel/<form>.rs`, `mcp/tests/<form>.rs`, and in
   the core the form's module and its directory. Shared behaviour goes in
   one helper in the shared file (`panel.rs`, `state.rs`), never copied
   into a second form. Why: an agent changing one form reads one form.
10. **No source file grows past about 1,500 lines without being split by
    form or concern.** **Test:** `core/tests/layout.rs` holds each file
    over 1,500 lines to a ceiling a little above its size on 2026-11-20;
    one growing past it must be split, and a new file may not pass 1,500.
    Four are left on it, each for a reason in consolidation.md (Round 5).
    Why: long files are what costs a new agent its context.
11. **Other languages stay in their own files.** Shaders in
    `editor/src/shaders/`, help in `help.json`, tool schemas in
    `mcp_tools.json`. **Test:** `core/tests/layout.rs` (no GLSL
    `#version` in a `.rs` file). The settings tables hold prose, the
    help and the MCP sentences, as data beside the setting.
12. **A kind is a row, not a `match` per fact.** A plant kind is a row of
    `tree::PLANTS`, a form's facts `Form::facts`; match on a kind only
    where the compiler then names every case. See docs/development.md,
    Conventions.
    A setting that starts or means something else for each kind is still
    one entry of its form's table, written `by Kind in KINDS`: its start
    for each kind follows `of` as a function of the kind, a range that
    hangs on the kind is a `clamp` function of the whole table, and its
    help is a line to a kind (`kind: what it does`), which the panel reads
    with `for_kind` or `for_name`. Fields kept with the table but written
    elsewhere go in its `also`. See `core/src/furniture/settings.rs` and
    `core/src/tree/settings.rs`.
13. **A new MCP tool is an entry in `mcp_tools.json`, an arm of `apply`
    in `mcp/tools.rs` and a test.** Mark `readOnlyHint` if it changes
    nothing; `read_only` is read from it. See the code map's checklist.
14. **Nothing gets slower.** Tables and helpers are `const` data and
    plain functions; no trait objects or allocation in a hot path, no
    procedural macro crate, no new dependency without a measured reason.
    Measure a clean and an incremental release build before and after a
    structural change.
15. **No compatibility path for an unreleased format.** A save format
    that no release has written (version 3 until a release ships it) is
    changed in place: no reader rule for its older lines, no default kept
    only for them, no old word read as a new one. Once a format is
    released, a change to it gets one migration, isolated in one function
    that turns an old line into today's, and a test of it. Why: every
    such rule is read and kept by each agent that passes, for saves that
    nobody has (the user, 2026-11-20: "don't sacrifice cleaning up the
    codebase for the sake of compatibility with older save formats").
