# Audit of the editor crate

This is the phase 3 report on repetition, redundancy and needless
complexity in the editor crate, at commit `f98c711` on branch
`claude/procedural-gen-refactor-uvnjdw`. It covers
[state.rs](../../editor/src/state.rs), [panel.rs](../../editor/src/panel.rs),
[mcp.rs](../../editor/src/mcp.rs), [store.rs](../../editor/src/store.rs),
[paint.rs](../../editor/src/paint.rs), [brz.rs](../../editor/src/brz.rs) and
[lib.rs](../../editor/src/lib.rs), and how they use the core. The core's
[spec.rs](../../core/src/spec.rs), [tree.rs](../../core/src/tree.rs) and
[report.rs](../../core/src/report.rs) are audited separately; where a
finding reaches into them it is marked "core side" and left to that audit.

Nothing in the code was changed. `cargo build -j 6 -p brickloft-editor
--all-targets` gives no warning at this commit, so every piece of dead code
named below is a public item that the compiler cannot report.

Line numbers are those of `f98c711`. Line counts of functions were taken by
matching braces, and include the signature and the closing brace.

## Ranked summary

Lines touched counts every line a change edits or moves; lines saved is the
net drop in the crate's size, tests included. Both are estimates.

| Rank | Finding | Priority | Touched | Saved | Phases it helps |
|---|---|---|---|---|---|
| 1 | [A menu form is a `usize` place, checked by hand in 50 places](#1-a-menu-form-is-a-usize-place-checked-by-hand-in-50-places) | high | 200 | 40 | 5 Landscape, 6 Pillar |
| 2 | [A new form's sizes and colours are decided in five places that disagree](#2-a-new-forms-sizes-and-colours-are-decided-in-five-places-that-disagree) | high | 150 | 70 | 5, 6, 9 |
| 3 | [Reader rules kept only for saves of earlier versions](#3-reader-rules-kept-only-for-saves-of-earlier-versions) | high | 90 | 80 | all (smaller reader) |
| 4 | [A plant's settings live in borrowed fields, and Randomize marks plants with a Bézier weight](#4-a-plants-settings-live-in-borrowed-fields-and-randomize-marks-plants-with-a-bézier-weight) | high (core side) | 60 in the editor | 0 | 5 Landscape, plant categories, Bézier merge |
| 5 | [What a build depends on is written out nine times, and one copy differs](#5-what-a-build-depends-on-is-written-out-nine-times-and-one-copy-differs) | medium | 10 | 6 | all |
| 6 | [Kind names and per-kind texts are parallel lists with no test for furniture](#6-kind-names-and-per-kind-texts-are-parallel-lists-with-no-test-for-furniture) | medium | 120 | 30 | 5 plant categories, 6 furniture |
| 7 | [`State::new` reads the disk, and a test can copy old saves into the user's Documents](#7-statenew-reads-the-disk-and-a-test-can-copy-old-saves-into-the-users-documents) | medium | 10 | 0 | none directly |
| 8 | [`mcp::apply` is 366 lines, and the read-only tools are told apart twice](#8-mcpapply-is-366-lines-and-the-read-only-tools-are-told-apart-twice) | medium | 400 moved | 40 | 7, 9 |
| 9 | [`run_form` is one closure of 728 lines, with six arrays per brick shape](#9-run_form-is-one-closure-of-728-lines-with-six-arrays-per-brick-shape) | medium | 730 moved | 20 | 8 pole, round and hexagonal bricks |
| 10 | [The `ReadError` proposal of removals.md 3.7, checked against the code](#10-the-readerror-proposal-of-removalsmd-37-checked-against-the-code) | medium | 60 in the editor | 20 | all |
| 11 | [Repeated blocks in `panel.rs`](#11-repeated-blocks-in-panelrs) | medium | 120 | 70 | 5, 6 |
| 12 | [The form being edited is kept apart from the others](#12-the-form-being-edited-is-kept-apart-from-the-others) | low | 40 | 15 | none directly |
| 13 | [Dead code, and code reached only by tests](#13-dead-code-and-code-reached-only-by-tests) | low | 0 | 120 | none |
| 14 | [Comments and docs gone stale since phase 2](#14-comments-and-docs-gone-stale-since-phase-2) | low | 15 | 0 | none |
| 15 | [Small duplicated constants and lists](#15-small-duplicated-constants-and-lists) | low | 25 | 10 | 8 |
| 16 | [`state.rs` is one file of 3,079 lines of code](#16-staters-is-one-file-of-3079-lines-of-code) | low | 1,500 moved | 0 | parallel work |
| 17 | [Quaternions are written by hand three times](#17-quaternions-are-written-by-hand-three-times) | low | 30 | 20 | none |

What to do first is in [the last section](#recommended-order).

## How removals.md section 6 stands now

| Item | Status at `f98c711` |
|---|---|
| 6.1 a form's identity in a dozen places | Still true, and larger than listed: 194 lines name a place constant (139 in `state.rs`, 38 in `panel.rs`). With the Rule program gone the "laid out" group is `TREE \| FURNITURE \| MAZE \| IMPORTED`. Finding 1. |
| 6.2 furniture kinds in ten places | The kinds themselves live in core [furniture.rs](../../core/src/furniture.rs), which neither audit covers. The editor's share (palette keys, help lines, the bookcase special cases) is in findings 2 and 6. A new kind now also needs a `furniture_seed` help line, which the coffee table lacks. |
| 6.3 reader and writer written twice per field | Core side. `parse_spec` now has 32 `bad(...)` sites, not 34. The editor depends on the reader's leniency in two places (finding 3). |
| 6.4 a form's own colours in four places | Still true, and there are five: the panel's Texture list is a fifth. `update_form` misses a case that `add_form` handles. Finding 2. |
| 6.5 long functions | `panel::show` is 539 lines (was 552), `mcp::apply` 366 (was 406), `State::drag_alone` 198. `lib::run_form`, at 728 lines, was not listed. Findings 8, 9, 11. |
| 6.6 small items | The bounding box of a brick list is written out in `state::bounds_of`, `Standing::new` and three tests in `mcp.rs`. Finding 15. |
| 6.7 unused after removals | All gone, except the ten style palettes question, which phase 2 settled. |

## 1. A menu form is a `usize` place, checked by hand in 50 places

`State::form` is a `usize` index into `FORMS`, with twelve named constants
`ARCH` to `IMPORTED` ([state.rs](../../editor/src/state.rs) lines 15 to 36).
The core has its own `Form` enum, and two functions translate between them:
`form_index` (lines 193 to 209) and the match in `State::full_spec` (lines
1952 to 1971). The second ends in a catch-all that turns any place it does
not list into a revolve:

```rust
            _ => Form::Revolve,
```

In non-test code the places are compared one at a time 34 times
(`self.form == TREE` and the like), in groups of several 12 times through
`matches!`, in five multi-form `match` arms, and twice by their order in the
list:

```rust
        let is_curve = state.form <= BEZIER;
```

```rust
    if !(state.form <= BEZIER || state.form == CUBE || walls) {
```

(`panel::show` line 335 and `panel::texture` line 779.) The groups encode
traits that have no name. "Laid out, not fitted" is written in full at
`panel.rs` 283, 481 and 568, and in partial forms at `panel.rs` 500
(without `MAZE`), `State::tunable` 1573 (without `IMPORTED`, which returns
earlier) and `State::can_pull` 2885 (with a separate condition for trees).
"Has one radius" is `CIRCLE | SPHERE | PYRAMID` at `panel.rs` 451, `State::tunable`
1585 and `State::dots` 2307, and a larger set in `State::resize` 806.

There is also a second source of truth. Changing the menu sets `State::form`
and calls `preset`, which never sets `State::spec.form`, so `spec.form` keeps
the old form until a `load_spec`. `settle_joins` and `ghosts` pass `&self.spec`
into the core, while `painted` and `snapshot` pass `full_spec()`. No core
function reads `form` from those members today (`blend::settled` does not),
so this is a trap and not yet a bug.

Why it matters: phase 5 adds the Landscape form and phase 6 the Pillar
form. Each must be placed in the list, given a constant, added to both
translations, and checked against every group. A missed group compiles, and
a missed translation builds a revolve.

Proposed change: an enum for the menu, with each trait as a method written
as an exhaustive `match`, so that a new variant does not compile until
every trait is decided for it.

```rust
// proposed: editor/src/state.rs
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu { Arch, Circle, Spline, Bezier, Sphere, Revolve, Pyramid, Cube, Plant, Furniture, Maze, Imported }

impl Menu {
    pub const OFFERED: [Menu; 11] = [Menu::Arch, Menu::Circle, Menu::Spline, Menu::Bezier, Menu::Sphere, Menu::Revolve, Menu::Pyramid, Menu::Cube, Menu::Plant, Menu::Furniture, Menu::Maze];
    pub fn name(self) -> &'static str { match self { Menu::Arch => "Arch", /* every variant */ } }
    pub fn of(form: Form) -> Menu { match form { Form::Arch(_) | Form::Arc => Menu::Arch, /* no catch-all */ } }
    /// built from a description of parts, not fitted to a surface
    pub fn laid_out(self) -> bool { match self { Menu::Plant | Menu::Furniture | Menu::Maze | Menu::Imported => true, Menu::Arch | Menu::Circle /* ... */ => false } }
    pub fn curve(self) -> bool { /* replaces `<= BEZIER` */ }
    pub fn one_radius(self) -> bool { /* CIRCLE | SPHERE | PYRAMID */ }
}
```

`State::form` becomes `Menu`, `full_spec` keeps its arch logic and loses the
catch-all, and `Item::name` becomes `Menu::of(spec.form).name()`. egui's
`selectable_value` takes any `PartialEq` value, so the Form combo box needs
no index. `main.rs` maps its numeric argument through `Menu::OFFERED`.

A cheaper half-step keeps the `usize` and adds the trait functions only.
It names the groups but keeps the catch-all and the order comparisons, so
it is not recommended.

| Size | Risk and tests | Priority |
|---|---|---|
| about 200 lines touched, most of them renames (`TREE` to `Menu::Plant`); about 40 saved | Low: the compiler finds every use. `every_preset_builds`, the two panel drawing tests and the MCP tests cover each form. | high, before phase 5 |

## 2. A new form's sizes and colours are decided in five places that disagree

What a form starts as when it becomes a tree, furniture, a maze, a mesh, a
hedge or a pattern is decided in these places:

| Place | Sizes | Colours |
|---|---|---|
| `State::usual_tree`, `usual_furniture`, `usual_maze`, `usual_import` ([state.rs](../../editor/src/state.rs) 1848 to 1931, 1549) | yes | yes |
| `mcp::apply` `"add_form"` ([mcp.rs](../../editor/src/mcp.rs) 816 to 894) | yes, again, from the same core constants | yes, in the order given, mesh, maze, hedge, stones, mosaic, tree, furniture |
| `mcp::apply` `"update_form"` (909 to 926) | no | yes, in another order, and with no case for stones or a mosaic |
| `panel::show` on a change of form (283 to 286) | via `preset` | resets a laid-out form's colours |
| `panel::texture` (830 to 867) | hedge sizes | pattern colours |

The disagreements have effects:

- A cube given a mosaic through `add_form` comes in the pattern's colours;
  the same cube given a mosaic through `update_form` keeps its one colour,
  which `add_form`'s own comment says "would not show at all".
- `add_form` lays a hedge by setting `stretch.x`, the representation a hedge
  had before it had a line, and relies on `State::lay_tree` to convert it
  (finding 3):

```rust
                if brickloft_core::tree::Tree::lies_along(kind) && !settings.contains_key("stretch") && spec.points.len() < 2 {
                    spec.stretch.x = brickloft_core::tree::HEDGE_LENGTH;
                }
```

- `State::plant_form` (lines 892 to 926), used by Randomize for every plant
  it sets down, gets a plant's usual settings by constructing a whole
  `State::new()`, which lists the saves folder on disk (finding 7). A
  landscape of 48 plants lists it 48 times.

Why it matters: phase 5 (Landscape, plant categories, potted plants moved
to Plant) and phase 6 (Pillar, new kinds) each add a case to all five, and
phase 9 adds paintings and statues from the prompt service, which need the
same "what does a new one start as" answer.

Proposed change: two free functions, used by the panel, `State`, Randomize
and MCP alike.

```rust
// proposed: editor/src/state.rs
/// A form of this menu entry and kind as the editor starts one: its settings and its colours.
pub fn usual(menu: Menu, spec: &Spec) -> (Spec, Paint);
/// The colours a form takes on becoming what `now` is, given what it `was` (`None` for a new form);
/// `None` keeps the colours it has. Decides in one order for every caller.
pub fn own_paint(was: Option<&Spec>, now: &Spec, paint: &Paint) -> Option<Paint>;
```

`State::preset` and the `usual_*` methods call `usual`; `plant_form` calls
it with no `State`; `add_form` calls `usual` for whatever the caller did not
set, so the hedge gets its three points directly; `add_form`, `update_form`
and the panel call `own_paint`.

| Size | Risk and tests | Priority |
|---|---|---|
| about 150 lines touched, 70 saved (most of `add_form`'s 79 lines of defaults and colours) | Medium: the order of the colour cases is behaviour. The MCP tests `a_tree_is_added_by_its_kind_alone_at_its_usual_size_and_in_its_own_colours`, `a_maze_is_added_and_changed_and_a_hostile_one_refused`, `a_bookcase_is_added_by_its_form_alone_and_resized_and_refilled` and `every_kind_of_furniture_is_added_by_its_name_and_changed_by_its_settings` pin it. Add one for `update_form` with a mosaic. | high |

## 3. Reader rules kept only for saves of earlier versions

The user decided on 2026-11-17 that a save of another format version is
refused whole ([store.rs](../../editor/src/store.rs) `VERSION`, now 2). The
version line came in with `d1bb7d9` on 2026-11-17, after the cliffs
(`286b15e`, 2026-11-16) and after the rename to Brickloft (`0e3ed2b`,
2026-11-16). So no save the reader accepts can need any rule written for a
file older than that. The editor's rules, and what removing each costs:

| Rule | Where | Lines | What removing it costs |
|---|---|---|---|
| Colour modes 3 (speckled blend) and 5 read as Blend and Pattern | `store::SAVED_MODES` (line 40) and its doc | 6 | Nothing. `describe` writes the first match, so a version 2 save holds only 0, 1, 2 and 4. Keep the numbering and refuse 3 and 5, or write the mode as a word under version 3. |
| A form with no `place` line stands at the origin | `store::forms_in` lines 88 and 95 | 2 | Nothing: `describe` always writes the line. A hand-edited save without it is refused. |
| A lawn of eight colours gains six for its cliffs | `paint::with_cliffs` (519 to 536), its call in `forms_in` (113), the test `a_lawn_saved_before_it_had_cliffs_opens_with_colours_for_them` (416 to 436) | 40 | Nothing, and it removes a fault: a version 2 lawn whose user removed colours down to eight with the panel's "-" button opens with fourteen, so it does not survive a save and open. |
| Saves copied from `Documents/omegga-arcs/forms` and `./arcs-forms` | `store::files::root` (197 to 214), `places::forms_once_at` | 22 | Saves there predate the version line and are refused after copying anyway. Once gone, they are no longer listed. See finding 7 for its side effect in tests. |
| `.txt` saves listed, read and deleted | `store::files::names` (229), `remove` (275), `read` (290), `unpack` (139 to 144) | 10 | An old `.txt` is no longer listed, so it can no longer be deleted from the editor. The module doc says listing them was chosen on purpose: ask the user. |
| A one-point hedge with a stretch becomes a three-point line | `State::lay_tree` line 1766 (the `stretch.x > 1.0` case), test lines 3506 to 3509 | 4 | MCP `add_form` depends on it today. Remove after finding 2 lays the line in MCP. |

Three rules look like old-save rules and are not:

- `State::load_spec` lines 1442 to 1445 turn `Form::Torus` into a Circle
  with a round tube. The core still parses `form = torus`
  ([report.rs](../../core/src/report.rs) line 181) and MCP accepts it, so
  the rule serves MCP. It goes only if the core drops `Form::Torus` (core
  side).
- `panel::show` line 389 sets a circle's stretch across its plane to 1. A
  change of `plane` leaves the old in-plane stretch across the new plane,
  so this is needed; only its comment ("a circle from before") is stale.
- The reader's "or the first few of them" for `tree`, `furniture` and
  `maze` lines, and its missing-line defaults (report.rs comments at 98,
  106, 109, 120, 275, 283, 291, 383), are core side. MCP relies on short
  lines: [mcp_tools.json](../../editor/src/mcp_tools.json) tells Claude
  that of the furniture line "only the kind is needed", and `mcp::changed`
  appends the setting to the form's text so a later line wins. Removing
  them needs `changed` to merge a short line into the full one first.

| Size | Risk and tests | Priority |
|---|---|---|
| about 90 lines touched, 80 saved, tests included | Low. `a_save_gives_back_every_form_with_its_colours_place_and_grid`, `a_save_of_another_version_is_refused_whole` and `a_cube_is_saved_and_opened_as_it_was` cover the reader. Add a test that a lawn of eight colours round-trips. | high (decision already made; small and safe) |

## 4. A plant's settings live in borrowed fields, and Randomize marks plants with a Bézier weight

Core side for the fix; the editor carries the cost. A plant reuses `Spec`
fields that mean something else on other forms:

| Field | On a lawn (grass) | On another plant |
|---|---|---|
| `tube` | raised ponds with streams and falls | leaves can be walked through |
| `tree.extras` | blades are solid (inverted: `passable = !extras`) | the kind's extra (coconuts, berries, bare) |
| `tree.baubles` | how readily steep ground is a cliff | a pine's baubles |
| `depth` | reeds round the water, plus one | unused |
| `fill` | pond frozen | unused |
| `closed` | outline closed and filled | a cherry's fallen petals |
| `protrude` | sharp corners at the dots | sharp corners (hedge, reeds) |
| `weights` | unused | Randomize's mark, `[MADE, hash_hi, hash_lo]` |

The editor decodes these in `panel::tree` (1117 to 1149), `brz::stuff_of`
(165), `State::waters` (1366), `State::usual_tree` (1856, 1860) and the MCP
tool text. Grass is special-cased 29 times in the editor's non-test code
(13 in `state.rs`, 10 in `panel.rs`, 4 in `paint.rs`).

`MADE` ([state.rs](../../editor/src/state.rs) line 304) is the number
7,164,101.0 in a plant's first Bézier weight. `State::restore` (line 1180)
and `State::is_made` read it. The plan's phase 5 folds Bézier into the
Spline form with `weights` kept for that mode; any check that a form's
weights match its points would then break every landscape.

Why it matters: phase 5 makes the lawn its own Landscape form. That is the
moment to give it its own settings, since every decoder above changes then
anyway.

Proposed change, for the core audit to weigh: a `Landscape` settings struct
(`ponds_raised`, `cliffs`, `reeds`, `frozen`, `solid_blades`) and a
`Spec::made: Option<u64>` for Randomize's mark, written by `spec_text` as
their own keys under save version 3. The editor's share is about 60 lines
across `panel::tree`, `brz::stuff_of`, `State::waters`, `mark_of`,
`is_made`, `restore` and `usual_tree`.

| Size | Risk and tests | Priority |
|---|---|---|
| about 60 editor lines touched, none saved; core side unknown | Medium: saves change, so it needs a version bump. `randomize_makes_a_lawn_a_landscape_in_one_step_with_plants_built_behind_the_window` and the `brz` tests `blades_of_grass_are_written_to_be_walked_through_and_the_soil_is_not` and `a_waterfall_is_written_as_the_ponds_water_and_as_ice_when_frozen_and_its_rock_is_solid` cover it. | high, as part of phase 5 |

## 5. What a build depends on is written out nine times, and one copy differs

The spec with its placement stripped, which is what a form's bricks depend
on, is written as a struct literal at nine places in `state.rs`: lines 714,
876, 955, 1006, 1158, 1329, 2029, 2112 and 2188. Three of them strip less on
purpose (`mark_of` at 876, `pieces` at 1329, `drawn_from` at 2188). Five
strip the same five fields. `State::restore` strips four:

```rust
        let fitted = |spec: &Spec| Spec { grid: LEVEL, grid_at: [0.0; 3], on_grid: 0, blend: None, ..spec.clone() };
```

while `State::rebuild` records what it built with `carve` cleared too:

```rust
        let spec = Spec { grid: LEVEL, grid_at: [0.0; 3], on_grid: 0, blend: None, carve: false, ..self.full_spec() };
```

So for a form with `carve` set, `restore` never finds its bricks current
(line 1162), and line 1197 records a key that `rebuild` will not match.
A carved form being edited is built again after every undo, redo, open,
"match" and MCP change. Nothing looks wrong; it is slower than intended.

Proposed change: one function, used at the six sites that mean the same
thing.

```rust
// proposed: editor/src/state.rs
/// What a form's own bricks depend on: the spec less where it stands, its grid, and what it is joined to.
fn as_fitted(spec: &Spec) -> Spec {
    Spec { grid: LEVEL, grid_at: [0.0; 3], on_grid: 0, blend: None, carve: false, ..spec.clone() }
}
```

The `grid` closure `if on_own_grid(spec) { spec.on_grid + 1 } else { 0 }`
is also written twice (`settle_joins` 1270, `pieces` 1328) and can be a
second small function.

| Size | Risk and tests | Priority |
|---|---|---|
| about 10 lines touched, 6 saved | Low. `taking_a_change_back_builds_only_the_forms_it_changed` covers `restore`; extend it with a carved form, which fails today. | medium (small, and fixes a fault) |

## 6. Kind names and per-kind texts are parallel lists with no test for furniture

For plants, `panel::tree` holds the display names as an array indexed by
`kind as usize` (line 1037, 24 names). A kind inserted anywhere but at the
end of `tree::Kind` shifts every later name onto the wrong plant, and no
test checks the order. The same function holds the spread label per kind
(1104 to 1115) and the three slider labels per kind (1151 to 1175). The
maze kinds (line 968) and the single flowers (line 1055) have the same
indexed arrays.

Colour sets are kept as two parallel functions keyed by string:
`paint::palettes(name)` and `paint::tree_palette_names(name)` or
`paint::furniture_palette_names(name)`. A test checks the two agree in
count for trees (state.rs 3462) and for the bookcase (5005), not for the
other furniture keys, pots or pictures.

Furniture help texts are written a line to a kind in
[help.json](../../editor/src/help.json) and looked up by `panel::for_name`,
which shows the whole text when a kind has no line. The plant version has a
test (`a_plants_settings_are_explained_for_the_kind_it_is`); furniture has
none, and the coffee table, added back on 2026-11-18, has no line in
`furniture_seed`. Its seed's tooltip shows the lines of every kind.

Why it matters: phase 5 moves the potted kinds to Plant and adds
categories, and phase 6 adds cacti, fungi and several furniture kinds.

Proposed change:

- Move the display names next to the save words, as furniture already does
  with `GROUPS`: a `tree::KINDS` row of `(Kind, word, title)` (core side),
  or an editor table keyed by `Kind` with an exhaustive `match`. Either
  removes the positional arrays.
- Make the colour lists one table of named sets, so a name cannot exist
  without its colours: `fn sets(key) -> &'static [(&'static str, &'static [[u8; 3]])]`.
- Extend the help test to furniture: for each kind and each setting it has
  (`furniture::settings(kind)`), the matching help text has a line naming
  it; and add the missing coffee line.

| Size | Risk and tests | Priority |
|---|---|---|
| about 120 lines touched, 30 saved, one test extended by about 15 | Low. The extended help test fails today on `coffee`, which shows it works. | medium |

## 7. `State::new` reads the disk, and a test can copy old saves into the user's Documents

`State::new` ends with `state.list_saved()` (line 689), which calls
`store::folders` and `store::forms`. On the desktop both call
`store::files::root`, and `root` copies any saves it finds in
`Documents/omegga-arcs/forms` into `Documents/brickloft/forms` the first
time that folder is missing (lines 202 to 214).

So every `State::new()` lists a folder in the user's home, and the first
one on a machine with old saves and no new folder creates the new folder
and copies files into it. The editor's tests call `State::new()` at about
85 places, so `cargo test` can do that copy. `plant_form` calls
`State::new()` once per plant (finding 2).

Proposed change: `State::new` does not list saves; `lib::run_form` calls
`state.list_saved()` once before the loop, as the panel already does after
every change of folder. With finding 3's removal of the migration, the
test side effect goes either way; this change also stops the listing.

| Size | Risk and tests | Priority |
|---|---|---|
| about 10 lines touched | Low. The panel shows an empty list until the first `list_saved`, which `run_form` makes before the first frame. | medium |

## 8. `mcp::apply` is 366 lines, and the read-only tools are told apart twice

`apply` ([mcp.rs](../../editor/src/mcp.rs) lines 689 to 1054) is two
`match` statements over 18 tool names: the first for tools that change no
form and return early, the second for the rest, which fall through to a
common tail. It also builds `state.forms()`, a clone of every spec, before
either match, for every tool.

Which tools change nothing is decided twice, in two ways: by the first
match in `apply`, and by `lib::run_form` line 508, which decides what to
announce over the view by the name's shape (`get_`, `measure_between`,
`_gif`) and so announces `list_meshes` as "Claude: list meshes".
`mcp_tools.json` does not say it, although MCP's tool annotation
`readOnlyHint` exists for this
([specification](https://modelcontextprotocol.io/specification/2025-06-18/server/tools)).
`get_workspace` goes through the changing tail, so it adds 1 to
`state.scene`; with any form joined, that makes the frame loop send every
brick to the graphics card again (`State::drawn_from` puts `scene` in the
key while forms are joined).

Each tool that changes a form also builds it twice: once to check it
(`crate::import::built(spec)?` at 872, 907, 945, `spec::build(spec)?` at
960 and 976) and again in `state.open` or `refresh`, which do not receive
the first build.

Smaller repeats: the index check is a closure twice (690 and 784); "a
missing or null argument" is matched as `None | Some(Value::Null)` seven
times; `tool_names` parses `mcp_tools.json` on every call.

Proposed change: one function per tool, `fn add_form(state, args) ->
Result<String, String>` and so on, dispatched from a table whose read-only
flag comes from `readOnlyHint` in the JSON, read once into a `OnceLock`.
`run_form`'s announcement filter asks the same table. A changing tool
passes its checked `Built` to `State` so the form is not built twice
(`State::add_form_built`, or a `Built` carried in `restore`'s spare list).

| Size | Risk and tests | Priority |
|---|---|---|
| about 400 lines moved, 40 saved | Low for the split; the tool tests in `mcp.rs` (the handshake test checks the count of 19) cover each tool. Medium for passing the build through, since `restore` owns that cache. | medium, before phase 7 adds paste tools and phase 9 the prompt tools |

## 9. `run_form` is one closure of 728 lines, with six arrays per brick shape

`lib::run_form` (lines 124 to 851) sets up the scene, then runs the frame
loop as one closure: input and picking (298 to 397), keys (412 to 474), the
MCP server (484 to 514), the camera flight (520 to 534), the asked actions,
rebuilding, sending bricks to the graphics card (about 560 to 698), shadows,
drawing, screenshots, GIF frames and pictures for Claude.

The bricks are drawn by one instanced mesh per brick pose, keyed by the
`u8` mask of `brickloft_core::shapes`. Six structures are indexed by that
key and must stay in step: `rest_meshes`, `ghost_meshes`, `water_meshes`
(two sets end to end, sliced by `masks.len()`), `owners`, `ghost_owners`
and the `place_of` map.

Why it matters: phase 8 adds pole, round and hexagonal bricks to the
renderer. These are not masks of a cube cell, so every one of the six,
`brz::asset`, `brz::read`'s check of foreign assets and the core's
`CellBrick` change together.

Proposed change: a `Scene` struct owning the GPU objects, with
`Scene::upload(&State)`, `Scene::draw(...)` and `Scene::pick(...)`; and one
`ShapeSet` type holding a mesh, its instances and its owners per shape, so
that the six arrays become three values of one type, keyed by a shape id
rather than a mask. The frame closure then reads as a list of calls.

| Size | Risk and tests | Priority |
|---|---|---|
| about 730 lines moved, 20 saved | Medium: none of the frame loop is covered by tests, since tests never open a window. Check by hand that picking, ghosts, water and screenshots still work. | medium, before phase 8 |

## 10. The `ReadError` proposal of removals.md 3.7, checked against the code

Section 3.7 proposes one enum for reading a saved form, in core
`report/error.rs`. Against the code as it stands:

- The `Removed` variant (`RuleProgram`, `FurnitureKind`) and the two-mode
  reader (save or tool) rested on the leniency the user ruled out on
  2026-11-17. Neither is needed: a removed form word or key is
  `UnknownForm` or `UnknownKey`, and the save is refused whole.
- `parse_spec` has 32 `bad(...)` sites with about 22 distinct wordings.
  The furniture kind list in its message is built from `furniture::KINDS`;
  the tree kind list (report.rs line 341) is written by hand, and is in step
  with `tree::KINDS` today.
- Half of reading a save is in the editor and is not covered by the
  proposal. `store::forms_in` has seven messages of its own (version,
  place, colours, mode, cut short), `store::unpack` two, and `brz::read`
  four. The "earlier version" sentence is written out twice, at store.rs
  lines 85 and 144.

Proposed change: keep `ReadError` in the core for `parse_spec`, without
`Removed`, and add an editor `SaveError` with one `Display`, wrapping it:

```rust
// proposed: editor/src/store.rs
pub enum SaveError {
    Version(Option<u32>),        // `None`: no version line, an earlier version's save
    Place, Colours, Mode(usize), CutShort,
    Form(brickloft_core::report::ReadError),
    NotPrefab(String), ForeignBricks(Vec<String>), NoForms,
}
```

MCP's `changed` would then report a `ReadError` by its key and leave out
the line number, which refers to text Claude never sees.

| Size | Risk and tests | Priority |
|---|---|---|
| about 60 editor lines touched, 20 saved; the core side is the other audit's | Low: messages change wording only. `a_save_of_another_version_is_refused_whole` checks the words "earlier" and "later version". | medium, with phase 3's reader work |

## 11. Repeated blocks in `panel.rs`

`panel::show` is 539 lines (178 to 716); `tree` 245, `texture` 189,
`furniture` 134. Within them:

| Block | Copies | Where |
|---|---|---|
| a seed field, "Seed", an Another button and a hint | 6 | `texture` 879, 893, 944; `maze` 1023; `tree` 1245; `furniture` 1399 |
| the "Colours" combo box of named sets with "Your own" | 2 | `tree` 1076 to 1098, `furniture` 1308 to 1323 |
| per-axis size sliders from `cube_sides` | 2 | `show` (cube) 397 to 410, `furniture` 1329 to 1347 |
| a `Mosaic` literal that differs only in `stagger` | 2 | `texture` 824 and 848 |
| `["X", "Y", "Z"]` axis names | 6 | across `show` |

`show` itself can lose its per-form middle (`match state.form` at 336 to
438 and the fill and wall logic to 508) into a `shape(ui, state, largest)`
beside `tree`, `furniture` and `maze`, which removes the last order
comparison of finding 1.

Proposed change: `fn seed_row(ui, seed: &mut u64, help: &str) -> bool`
(returns whether Another was pressed), `fn named_sets(ui, paint, sets,
names, help) -> bool`, `fn box_sizes(ui, spec, labels, keep_floor)`, and a
`Mosaic::of(style)` in the core's `pattern` module with `stagger` set
after.

| Size | Risk and tests | Priority |
|---|---|---|
| about 120 lines touched, 70 saved | Low. `the_panel_draws_every_pattern_on_every_curve_without_panicking`, `the_panel_draws_a_maze_of_every_texture_without_panicking` and the help test (which reads `help("...")` names from this file, so a helper must still name its key in the source) cover it. | medium |

## 12. The form being edited is kept apart from the others

The form being edited lives in `State`'s own fields (`spec`, `paint`,
`place`, `built`, `bounds`, `built_from`) and the others in `others:
Vec<Item>`. Every whole-workspace operation joins the two with
`std::iter::once(...).chain(self.others.iter()...)`: 11 times in
`state.rs` and twice in `mcp.rs`. Some pass `&self.spec` and some
`full_spec()` (finding 1). Three smaller repeats come from the same split:

- the next free grid number,
  `std::iter::once(self.spec.on_grid).chain(...).max().unwrap_or(0) + 1`, in
  `paste` (1094), `line_up` (2262) and `add_grid` (2518);
- `let limit = (HANDLE_LIMIT * 2.0) as i32;` with a per-axis clamp, in
  `slide_grid` (twice) and `move_by`;
- `if self.fine_snap { snap(v) } else { v.floor() + 0.5 }` in `drag` (2663)
  and `drag_alone` (2811).

Making the edited form `others[0]` would touch most of `state.rs` and is
not worth it. Proposed change: `fn each_form(&self) -> impl Iterator<Item =
(&Spec, &Paint, [i32; 3], &Built, Option<Bounds>)>` built on `full_spec`
once, `fn next_grid(&self) -> u32`, `fn shifted(place, by) -> [i32; 3]`
and `fn step(&self, v: f64) -> f64`.

| Size | Risk and tests | Priority |
|---|---|---|
| about 40 lines touched, 15 saved | Low; the join and undo tests cover the iterations. | low |

## 13. Dead code, and code reached only by tests

| Item | Where | Reached by | Lines |
|---|---|---|---|
| `State::can_add_points` | state.rs 2871 | nothing | 3 |
| `State::add_point`, `remove_point`, `ARCH_POINTS` | state.rs 2954 to 2984, 39 | the test `an_arch_takes_more_points_and_gives_them_back` only | 35, and about 25 of test |
| `State::remove_pull` | state.rs 2943 | one test line (3269) | 4 |
| `brz::tilted_trial` | brz.rs 321 to 343 | `examples/grid_trial.rs` and one test | 23, plus 12 and 9 |
| `let _ = at;` | state.rs 2815 | | 1 |
| an extra block round the body of `brz::brick_for` | brz.rs 255 to 310 | | 2 |

`add_point` and `remove_point` need a decision first. The panel's Add point
and Remove point buttons were removed (comment at panel.rs 589), and Alt +
click adds a pull point, not a control point. So the player can no longer
give an arch a third point (an arc) or more (a curve through them), or add a
point to a spline or Bézier; only MCP and saves can. Either restore a way
to add control points or delete the two methods; the user should choose.

`tilted_trial` answered whether the game accepts a prefab with a tilted
grid ("before the editor is built to turn forms freely"). The editor now
does that, so the trial, its example and its test are history.

| Size | Risk and tests | Priority |
|---|---|---|
| up to 120 lines saved, tests and the example included | None for `can_add_points`, `remove_pull` and the two one-liners. | low, but cheap to do with finding 3 |

## 14. Comments and docs gone stale since phase 2

| Where | Says | Is |
|---|---|---|
| panel.rs 480 | "(nor is a rule program, which is its grid's cells)" | Rule programs are gone |
| panel.rs 567 | "(nor a rule program, whose bricks are its grid's ...)" | Rule programs are gone |
| panel.rs 1704, test | "and a rule program's, which use the same explanations" | only `import/panel.rs` is read |
| panel.rs 1281 | `furniture`: "its kind, its style, its colours" | styles are gone |
| paint.rs 37 | `Paint::colours`: "one to four colours" | up to 32 (`MOST_COLOURS`) |
| state.rs 11 to 14 | two doc paragraphs on `FORMS`, the first about an arch type kept beside the index | one is enough |
| state.rs 428 | "the path typed for a mesh file to open" | the path box is gone; the line now documents `folders` |
| state.rs 2875 to 2879 | `add_point`'s doc ("Add a point. To an arch, between its feet ...") sits above `can_pull`, run into its doc, which then says "Every form on offer takes them" before listing those that do not | misplaced |
| brz.rs 84 | "One of the editor's bricks as the file has it." above `Stuff` | belongs to `brick_for` |
| brz.rs 400 | "Only the five microbricks can be shown" | `shapes::KINDS` has nine assets |
| lib.rs 300 and state.rs 2947 | "Shift + right click" removes an added point | the code checks Alt (`modifiers.alt`), as the keys are documented |
| state.rs 1854, 1468 | lawns and hedges "saved before" | such saves are refused (finding 3) |

| Size | Risk and tests | Priority |
|---|---|---|
| about 15 lines | None | low |

## 15. Small duplicated constants and lists

| What | Copies | Where |
|---|---|---|
| the unpainted colour `[214, 208, 196]` | 3 | `lib::UNPAINTED`, `brz::UNPAINTED`, `Paint::default` |
| the MCP address and port | 2 | `lib::CLAUDE_ADDRESS` (a literal with 7878), `mcp::PORT` with `mcp::address()` |
| tables of colour modes | 3 | `paint::MODES` (labels), `mcp::MODES` (words), `store::SAVED_MODES` (numbers) |
| the file kinds dropped or pasted | 3 | `brz::TAKEN`, the `match` in `State::take_file`, its message, and the panel's label |
| the bounding box of a brick list | 2, and 3 in tests | `state::bounds_of`, `Standing::new`; `mcp.rs` tests 1612, 1649, 1705 |
| `[DVec3::X, DVec3::Y, DVec3::Z][axis]` | 7 | `state.rs`; glam has `DVec3::AXES` |

A `Mode::word()` method would serve MCP and, under a version 3 save, the
store (finding 3). A `pub const UNPAINTED` in `paint.rs` serves all three.

| Size | Risk and tests | Priority |
|---|---|---|
| about 25 lines touched, 10 saved | None | low |

## 16. `state.rs` is one file of 3,079 lines of code

The file has 5,110 lines: 3,079 of code with one `impl State` of about
2,370 lines, and 2,030 of tests. dev-standards.md asks for "small modules
... tests beside the code". Rust allows several `impl State` blocks across
submodules, so the file can be split without any change to the API:

| Module | Contents | Lines |
|---|---|---|
| `state/search.rs` | `Search`, `Tune`, `snap_best` to `search_step` | about 170 |
| `state/history.rs` | `snapshot`, `record`, `restore`, `undo`, `redo`, `open` | about 120 |
| `state/drag.rs` | `drag`, `drag_alone`, `slide_grid`, rings, arrows, `line_up`, `level` | about 550 |
| `state/lawn.rs` | `randomize_lawn`, `plant_form`, `mark_of`, `is_made`, `build_owed` | about 210 |
| `state/clear.rs` | `Standing`, `way_out`, `cells_of`, `clear_of_others`, `push_others` | about 130 |

It saves no lines. It does cut merge conflicts when two agents work on the
editor in separate worktrees, which the user does.

| Size | Risk and tests | Priority |
|---|---|---|
| about 1,500 lines moved | Low: the compiler checks visibility. Do it after findings 1 and 2, which edit the same lines. | low |

## 17. Quaternions are written by hand three times

`state::turns` (lines 515 to 520), `state::about` and `state::turned_way`;
the closure `both` in `brz::tilted_trial` (line 337); and
`mcp::grid_from_degrees` and `degrees_from_grid` (496 to 507). glam, which
the core re-exports `DVec3` from, has `DQuat` with `mul_quat`,
`mul_vec3`, `from_euler` and `to_euler`
([docs](https://docs.rs/glam/latest/glam/f64/struct.DQuat.html)).
dev-standards.md says not to hand-write what a proven crate does well.

The catch is determinism: a grid's angle is saved and written to the game,
and glam's arithmetic may differ from these formulas in the last bit. A
test that compares the two over a sweep of angles would settle it.

| Size | Risk and tests | Priority |
|---|---|---|
| about 30 lines touched, 20 saved | Medium (determinism). `the_rings_and_arrows_turn_and_move_a_whole_grid` and the MCP grid tests cover it. | low |

## Judged against dev-standards.md

| Standard | Finding |
|---|---|
| Security | MCP binds to 127.0.0.1, checks `Host` and `Origin`, limits sizes and times, and refuses keys outside lowercase and underscore and values with line breaks, so a value cannot add a line to the settings text. Save names go through `store::clean`. No change needed. |
| Portability | Paths are derived (`places`); the only old path is the migration that finding 3 removes. |
| Failure messages | Clear sentences, but free `String`s; finding 10. |
| Small modules, tests beside the code | `state.rs` and `run_form` are far from small (findings 9, 16). Tests are beside the code. |
| Fix the design first, do less | Each changing MCP call builds its form twice (finding 8); `plant_form` builds a `State` and lists the disk per plant (findings 2 and 7); a carved form is rebuilt after every undo (finding 5). |
| Do not hand-write what a crate does | Quaternions (finding 17). The hand-written HTTP and base64 in `mcp.rs` are justified in their comments by what a server crate would add. |
| Testing | No test for furniture help lines (finding 6); tests touch the user's Documents folder (finding 7). |

## Recommended order

1. One small commit of what is already decided and safe: finding 3's
   removals (asking the user about `.txt` saves), finding 13's dead items,
   finding 14's comments, and finding 7. About 200 lines go, and the test
   suite stops touching the user's home.
2. Finding 5's `as_fitted`, with the extended undo test, and finding 6's
   furniture help test with the coffee line. Both fix faults found here.
3. Finding 1, the `Menu` enum, then finding 2's `usual` and `own_paint`,
   before phase 5 starts: phases 5 and 6 add two forms and many kinds, and
   both findings decide how much each addition costs.
4. Finding 4 inside phase 5, with the core audit, since the Landscape form
   changes the save format anyway.
5. Findings 8 and 9 before the phases that extend MCP (7 and 9) and the
   renderer (8). The rest when convenient.

Two questions for the user come out of this audit: whether old `.txt` saves
should still be listed (finding 3), and whether the player should again be
able to add control points to an arch, spline or Bézier curve (finding 13).
