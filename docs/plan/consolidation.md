# Plan: less repetition, smaller files, quicker to learn

The user asked on 2026-11-20 whether the code could be made less repetitive
and quicker for a new agent to learn, with no loss of quality. Each new agent
starts with no knowledge of the code, and the costly part of its work is
reading: finding where a change must be made and learning the conventions
there. Searching for a name is cheap; reading the long files that hold it is
not.

## What was found

The phase 3 audit ([audit-editor.md](audit-editor.md),
[audit-core.md](audit-core.md)) dealt with repetition inside functions.
Three larger costs remain.

The files an agent most often changes are long. At commit `8b6e56b`,
[editor/src/state.rs](../../editor/src/state.rs) is 7,688 lines,
[editor/src/panel.rs](../../editor/src/panel.rs) 3,086 and
[editor/src/mcp.rs](../../editor/src/mcp.rs) 2,584. An agent changing the
Landscape's panel reads around a 3,000 line file to find a 300 line
function.

One setting is written out in many places. The Landscape's Curviness
appears in twelve files: the spec, the lawn's code and its tests, the report
fields and the report text, the panel, the state, the MCP tools text, the
help text, the tree code, features.md and mcp.md. Its name, range, default,
save word, help text and MCP description are each written by hand in a
different file, and an agent adding a setting has to find and edit all of
them.

No document maps the code. [architecture.md](architecture.md) is the
blueprint of the pillar work. An agent learns which module does what by
reading them.

## Step 1: where a setting is written

Measured at `15a1d9a`. The save line is already one list per comma
setting: since the core audit, each setting's `values` in
[report/fields.rs](../../core/src/report/fields.rs) visits its values in
order, once, to write, to read and to name them in an error. The
repetition is in what surrounds it.

### The Landscape, place by place

A Landscape setting is a value of `grass`, 27 of them. Adding one, as
Curviness was added on 2026-11-19, meant writing it in these places:

| Place | File | What is written there | Per setting |
|---|---|---|---|
| the field and its doc comment | core `grass.rs` (`Grass`) | name, type, meaning, range in words | 2 to 6 lines |
| the save default | core `grass.rs` (`impl Default`) | the value an older line reads as | 1 item |
| the new lawn's default | editor `state.rs` (`usual_landscape`) | the value the editor starts with, where it differs (8 of 27) | 1 item |
| the range | core `grass.rs` (`clamped`) | low and high, or a rule (`facing`, `river`) | 1 item |
| the save line | core `report/fields.rs` (`values`) | the save word and its place in the line | 1 line |
| the save line's prose | core `report/fields.rs` (doc of `impl Setting for Grass`) | when it was added and what an older line reads as | 1 to 3 lines |
| the save tests | core `report/text.rs` | the field in three whole `Grass { .. }` literals and one literal line | 4 items |
| the panel control | editor `panel.rs` (`landscape`) | label, range again, unit, slider or tick, help key, when shown | 1 to 4 lines |
| the help | editor `help.json` | the tooltip | 1 entry |
| the MCP schema | editor `mcp_tools.json` (`add_form`, `- grass:`) | the name in the field list, then range, default and meaning in prose | 1 name, 1 to 4 sentences |
| the MCP parsing | editor `mcp.rs` | nothing per setting: a `grass` value is read as a save line; River width alone is found by its place, 15, written by hand (`river_asked`) | 0 (1 for River width) |
| the MCP side effects | editor `mcp.rs` (`add_form`, `update_form`) | what the panel does on a change, done again: Climate, Style, Leaves, River width | 4 to 10 lines for each such setting |
| the user's docs | `docs/features.md` (Landscape, 296 lines) | the label in bold, range, what it does | a paragraph |
| the MCP docs | `docs/mcp.md` (the `grass` paragraph, 50 lines) | name, range, both defaults, meaning, a third time in prose | 1 to 3 lines |

So the facts of one setting (its name, range, two defaults, label and
meaning) are typed by hand in 11 places across 8 files. The range alone
is written four times (doc comment, `clamped`, the panel's slider, the MCP
text) and five for a value whose range is also in `mcp.md`. The meaning is
written five times: doc comment, help, MCP text, `features.md`,
`mcp.md`. The places that must agree are not checked against each other
except by the save round trip.

By kind, for the Landscape:

| Kind | Settings | Panel | Examples |
|---|---|---|---|
| slider (`whole`) | 17 | 16 sliders; `facing` has none (Randomize sets it) | Curviness, Water, Roughness, River width; Edge slope is logarithmic |
| tick (`flag`) | 6 | 6 ticks, 3 shown only in some cases | Raised ponds; Slope down to the ground (hidden for an island); Blades can be walked through (hidden for plates) |
| drop-down (`word`) | 2 | 2, each with an effect when changed and a fallback note | Style (onto the studs), Climate (colours, frozen pond) |
| seed (`seed`) | 2 | 1 seed row; `landscape` is shown as a label and set by Randomize | Seed |

Five Landscape settings have behaviour of their own beside the plain
control: Style, Climate and River width set other things when changed and
say why under the control (the fallback rule); Leaves can be walked
through re-softens the plants already set; Protrusion, Edge slope and the
blade ticks are shown only in some cases.

### Every form

| Setting | Form | Values | Kinds (whole, flag, word, seed, other) | Panel controls | `help.json` keys | MCP text (chars) |
|---|---|---|---|---|---|---|
| `grass` | Landscape | 27 | 17, 6, 2, 2, 0 | 17 sliders, 6 ticks, 2 drop-downs, a seed | 32 | 7,542 |
| `tree` | Plant | 12 | 7, 3, 1, 1, 0 | 11 sliders, 25 ticks, 4 drop-downs, a seed (labels by kind) | 13 | 7,534 |
| `pot` | Plant (potted) | 7 | 7, 0, 0, 0, 0 | 5 sliders, 1 tick, 1 drop-down | 9 | 1,850 |
| `bloom` | Plant (flower) | 5 | 2, 2, 1, 0, 0 | in the tree's | 5 | 1,280 |
| `furniture` | Furniture | 17 | 10, 5, 1, 1, 0 | 9 sliders, 6 ticks, 2 drop-downs, a seed | 21 | 4,993 |
| `maze` | Maze | 10 | 5, 3, 1, 1, 0 | 6 sliders, 2 ticks, 2 drop-downs, a seed | 12 | 2,928 |
| `pillar` | Pillar | 10 | 2, 6, 1, 0, 1 | 3 sliders, 7 ticks, 2 drop-downs | 13 | 1,475 |
| `legs` | Arch | 4 | 1, 1, 1, 0, 1 | 1 slider, 2 ticks, 1 drop-down | 8 (`arch_`) | 1,358 |
| `glass` | any glazed form | 16 | 9, 1, 5, 1, 0 | in `show` and `texture` | 17 | 7,572 |
| `mosaic`, `stones` | Texture | 12, 4 | 6, 4, 1, 1, 0; 0, 0, 0, 1, 3 | 19 sliders, 6 ticks, 6 drop-downs (`texture`) | 15 (`pattern_`, `stone_`) | 2,362; 500 |
| `import` | Imported | 6 | 3, 0, 2, 0, 1 | in `show` | 12 | 1,708 |

The form-wide settings (`radius`, `rise`, `thick`, `closed` and the
other one-word keys of `spec_text`) are a fourth case: each is a line of
its own in `spec_text` and an arm of `parse_spec`, a field of `Spec`, and
a short paragraph of the MCP text, and the panel's `show` (621 lines)
draws them for every form.

### Other repeated patterns

| Pattern | Copies | Lines | Where |
|---|---|---|---|
| a slider or tick line, `helped(ui, help("…"), \|ui\| ui.add(Slider::new(&mut x, lo..=hi).suffix("%").text("…")))` | 94 sliders, 76 ticks and 34 drop-downs, in 192 `helped` lines | 192 | `panel.rs`, every form |
| a fallback note: a field on `State`, a `*_note` method, an amber label in the panel, a field in the MCP reply | 6 notes (river, studs, depth, climate, glass, arch fallback) | about 120 | `state.rs` (34 `_note` lines), `panel.rs` (11 amber labels), `mcp.rs` (10) |
| what a change to a Landscape setting also does, done once for the panel and again for MCP | 4 settings | about 45 in `mcp.rs` | `mcp.rs` `add_form` and `update_form` against `State::set_climate`, `on_studs`, `soften_plants`, `plates_river` |
| a form's new defaults apart from its save defaults | 4 forms | about 80 | `State::usual_landscape`, `usual_tree`, `usual_furniture`, `usual_maze` against each `Default` |
| whole literals of a setting in the save tests | 3 for the Landscape, 2 or 3 for each other form | about 40 | `report/text.rs` |
| a setting's values described in prose apart from its fields | 4 for each comma setting | about 230 for the Landscape alone | doc of `impl Setting` in `fields.rs` (25 lines), `mcp_tools.json`, `mcp.md` (50), `features.md` |
| `Menu::Landscape` and `Form::Landscape` tested by hand | 54 | 54 | `state.rs` 46, `panel.rs` 5, `mcp.rs` 8 |

What decides step 3: the save line needs nothing more, since `values`
already lists it once. The gain is in the doc comment, defaults, ranges,
panel line, help and MCP text, which a table can hold once. The prose of
`features.md` and `mcp.md` is written for a reader and is not generated;
a table can at most give its numbers a test.

## Step 2: the long files split

Moving code only, one commit per file, the tests passing after each.
A function moved is made `pub(super)` where another file of the module
calls it; nothing else changed.

| Before | Lines | After | Lines |
|---|---|---|---|
| `editor/src/panel.rs` | 3,194 | `panel.rs` (show, shared helpers, colours) | 1,256 |
| | | `panel/landscape.rs`, `plant.rs`, `furniture.rs`, `maze.rs`, `pillar.rs`, `arch.rs`, `texture.rs` | 228, 542, 141, 77, 88, 86, 399 |
| | | `panel/tests.rs` | 414 |
| `editor/src/state.rs` | 8,339 | `state.rs` (State, Menu, starts, the rest) | 2,397 |
| | | `state/landscape.rs`, `plant.rs`, `arch.rs`, `imported.rs` (by form) | 571, 79, 90, 224 |
| | | `state/build.rs`, `handles.rs`, `joins.rs`, `history.rs`, `search.rs` (by concern) | 498, 846, 327, 162, 185 |
| | | `state/tests.rs` and `state/tests/landscape.rs`, `forms.rs`, `handles.rs`, `build.rs`, `joins.rs` | 482; 697, 611, 524, 409, 319 |
| `editor/src/mcp.rs` | 2,696 | `mcp.rs` (server, protocol) | 674 |
| | | `mcp/tools.rs` (`apply` and its helpers) | 810 |
| | | `mcp/tests.rs` and `mcp/tests/landscape.rs`, `forms.rs` | 268; 112, 844 |

`state.rs` stays over 1,500 lines: what is left is `State` itself (290
lines), `new`, the starts of the forms that have no file of their own
(furniture, maze, pillar, about 70 lines), and many small methods shared
by every form. A further split (the paint and draw methods, `Menu`) is
possible but not by form. The core's long files (`tree.rs`, `spec.rs`,
`grass.rs`, `pattern.rs`) were not split this round.

## Step 3: settings tables, the design and the Landscape pilot

### What the macro takes

`settings!` in [core/src/settings.rs](../../core/src/settings.rs) takes
the struct's doc and attributes, its name, the name of its table type, the
words for a new form's defaults in MCP's text, and one entry per setting,
in the order of the save line:

```rust
/// How curvy its edge is, 0 for straight between the dots with square
/// corners to 100 (see [`USUAL_CURVY`]).
curvy: whole(0, 100) = 0, new USUAL_CURVY => {
    label: "Curviness", unit: "%",
    help: "How curvy the edge is: 0% straight between the dots with square corners; higher rounds the corners, the edge passing inside them, and past 30% the edge wobbles naturally, by the seed. The dots stay on the edge.",
    mcp: "how curvy the edge is, straight between the points with square corners at 0, rounded towards the smooth curve the points pull towards by 30, which passes inside the corners, and wobbling up to 6 in and out past it, by the seed; get_workspace's `landscape_edge` gives where the edge is at each point",
}
```

The kind is `whole(low, high)`, `flag`, `seed` or `word(Type, WORDS)`.
`= 0` is the save default, what a line written before the setting reads
as; `new USUAL_CURVY` is what the editor starts a new form with. A range
that is not two constants names a function after `clamp`, which takes the
table as read (`river, ..., clamp river_kept`). The facts in braces are
the fields of `Field`; any left out are blank, and a setting with no
control (`landscape`, `facing`, set by Randomize) has no label.

### What it generates

- the struct, with each entry's doc comment on its field;
- `Default` (the save defaults) and `usual()` (a new form's);
- `clamped()`, each whole number held to its range or by its `clamp`;
- `visit`, the values in order for the save line's writer, reader and
  error names (`report/fields.rs` calls it from `Setting::values`);
- `line()`, the values as a save writes them;
- `TABLE`, a `Field` per setting by name, and `FIELDS`, the same in order;
- `mcp_text()`, MCP's sentence for each value: its name, range, the value
  if not given and a new form's where it differs, then its own sentence.

The editor draws a whole number with `panel::slider` and a tick with
`panel::tick`, each taking the value and its `Field`; the panel's line
for a setting is `slider(ui, &mut g.curvy, &T.curvy)`. The MCP server
puts `Grass::mcp_text()` and the list of names into `mcp_tools.json` at
`@grass_values@` and `@grass_names@` the first time the tools are listed.
`help.json` no longer holds the 25 Landscape settings' help.

### Hooks

What a setting does beyond its control stays hand-written in
`panel/landscape.rs`, beside the one-line control, and names the setting's
`Field` for its help: the Style and Climate drop-downs (each sets other
things when changed and has a note), River width (its note when a plated
style raises it, through `note_line`, the one helper every fallback note
now uses), Leaves can be walked through (re-softens the plants already
set), and the controls shown only in some cases (`if g.island`,
`if bladed`). In the save line, a value that a line written before it
reads as other than its default is still `start` and `finish` of `impl
Setting for Grass` (the three plant densities).

### Why a macro and not a list walked at run time

Each setting keeps its own field and type, so reading a save, clamping
and drawing cost what the hand-written code cost; the `Field`s are
`const` data. `macro_rules!` needs no dependency and no procedural macro
crate. A table walked at run time would need the struct's fields behind
a trait object or an accessor per field, which is the code the macro
removes and slower besides.

### Build times

Release builds of the editor, in seconds (`time_build.py` in the notes):
"ours" is both crates from scratch with the dependencies built, "editor"
and "core" an incremental build after touching one file of each.

| Build | Full | Ours | Editor | Core |
|---|---|---|---|---|
| before (82926c1) | 111.0 | 56.9 | 27.8 | 48.8 |
| after step 2 (9dbe336) | | 60.4 | 25.9 | 60.5 |
| after step 3 (31a21c8) | 107.8 | 61.5 | 21.8 | 51.4 |
| after step 3, again | | 47.7 | 19.8 | 48.7 |

The runs differ by up to 13 seconds from one to the next on the same
code (61.5 and 47.7), so the steps cost nothing measurable; the incremental
editor build is a little quicker split. The run time is unchanged: the
table's `Field`s are constants, and the panel's controls are the same
widgets.

### What changed in the text

The help is moved word for word from `help.json` into the table, and the
panel's labels, ranges, units and scales are the ones the panel had (an
egui `Slider` given `.logarithmic(false)` and `.suffix("")` is the slider
given neither). The MCP text of `grass` changed in its arrangement, which
the table makes uniform:

1. One sentence per value, in the order of the save line, each starting
   with its name, its range (`0 to 100`, `1 or 0`) and the value it has if
   not given. Before, some were grouped (`thick and lean`, `river and
   pond`, `bushes, flowers and fungi`, `foliage`, `landscape` and
   `facing`) and some had no default stated.
2. Every value now gives a new lawn's value where it differs, as `rough`,
   `river`, `pond`, `depth` and `curvy` did: `cliffs` and `reeds` gain
   "2 for a lawn the editor starts". Before, `reeds` said only "1 if not
   given". (`State::usual_landscape` said MCP's lawn has neither unless
   asked; the sentence says what the editor's has.)
3. `facing` gains its range, -1 to 359; `seed`, `landscape`, `raised`,
   `frozen`, `climate` and `style` gain their value if not given.
4. The sentences on the brush's touches, on ground dug below the lawn's
   level and on the stud grid, which sat between values, follow the list.

Nothing in the text was dropped: each sentence of the old paragraph is in
a value's `mcp`, or in the paragraph's fixed text in `mcp_tools.json`.

### What adding a Landscape setting costs

| Place | Before | After |
|---|---|---|
| field, doc, save default, new default, range | `grass.rs` (struct, `Default`, `clamped`) and `state.rs` (`usual_landscape`): 4 places | the table entry |
| save line | `report/fields.rs` `values`: 1 line | the table entry (its order) |
| panel label, range, unit, scale | `panel/landscape.rs`: 1 to 4 lines | `slider(ui, &mut g.x, &T.x)`: 1 line, plus any hook |
| help | `help.json`: 1 entry | the table entry |
| MCP | `mcp_tools.json`: the name in the list and 1 to 4 sentences; a hand-written place in `mcp/tools.rs` if read there | the table entry |
| save tests | `report/text.rs`: 4 items | 4 items (unchanged) |
| docs | `features.md`, `mcp.md` | `features.md`, `mcp.md` (unchanged) |
| **files, places** | **8 files, 11 places** | **5 files, 6 places** (`grass/settings.rs`, `panel/landscape.rs`, `report/text.rs`, `features.md`, `mcp.md`) |

A setting's facts (name, range, two defaults, label, help, MCP sentence)
are now typed once, in about eight lines of one entry. The pilot moved
the 25 Landscape entries out of `help.json`, the struct, `Default` and
`clamped` out of `grass.rs` (110 lines), and the 27 lines of `values`;
the table and the macro are 218 and 227 lines.

### What resisted

- **The save line's history.** What a line written before a setting reads
  as is its save default when it is one value, but the three plant
  densities read as the line's foliage value: that is still `start` and
  `finish` in `report/fields.rs`, beside the doc that tells the line's
  history. A table cannot hold "the value of another field".
- **`features.md` and `mcp.md`.** They are prose for a reader, grouped by
  what a player does and not by the save line; the table does not write
  them. A test could check that each names every setting's label.
- **The drop-downs.** Style shows only the styles offered, Climate every
  climate, and each sets other things when changed; the table gives them
  their label and help, and the rest stays a hook.
- **What MCP does beyond the setting.** `add_form` and `update_form` in
  `mcp/tools.rs` still repeat, inline, what the panel does when Climate,
  Style, River width and Leaves change. That is behaviour, not a
  setting's facts; the next step is to call the `State` methods from both
  (extending.md, rule 8).
- **The other forms.** Not converted, as agreed: the pilot is to be
  reviewed first. The Plant's settings differ by kind (a count is a pine's
  tiers and a palm's fronds), which needs a label and help per kind in its
  table; the Furniture's by kind as well.

## The steps

Each step leaves the editor's behaviour the same, and the tests prove it: the
save round trips, the MCP tests, the pinned lawn prints and the hidden-editor
tests all pass unchanged before and after each step.

1. Measure the repetition. For each kind of setting (a slider, a tick, a
   drop-down) on each form, count the places it is written and what each
   place holds. The result is a table in this file, and it decides how far
   step 3 goes.
2. Split the long files by form. `panel.rs` becomes `panel/` with a file
   for each form's controls, and `state.rs` and `mcp.rs` are split the same
   way where a part belongs to one form. This is moving code only, with no
   change to what it does. It is done when no other branch is open on those
   files, since it would conflict with every one of them.
3. One table for each form's settings. Each setting is written once: its
   name, type, range, default, save word, help text and MCP description. A
   `macro_rules!` macro turns the table into the panel control, the MCP
   schema entry, the save line's reading and writing, and the help entry.
   No procedural macro crate is used, so compile times do not grow. A
   setting with behaviour of its own (a fallback note, a control shown only
   in some cases) keeps a hand-written hook beside its table entry.
4. A code map (`docs/plan/code-map.md`): each module in a line or two,
   and short checklists of the files a common change touches, such as adding
   a plant, a setting or a form. Each step above updates it.

## Order

The user decided on 2026-11-20 that this work comes before the
optimisation of [rendering.md](rendering.md): the code is cleaned up and
consolidated first, "to minimize the amount of effort needed to scan and
update the codebase (eliminating repetition, etc., unless it results in
worse performance)". A change that would make anything slower, at run time
or to compile, is not made, or is made only where the cost is measured and
negligible.


Step 1 can run any time, since it changes nothing. Steps 2 and 3 wait until
the open branches (the jungle plants, the shore in plates) are merged, and
run before or beside the rendering work of [rendering.md](rendering.md),
which changes other files (`lib.rs`, `bricks.rs`, `tiles.rs` and the
shaders).

## Round 2 (2026-11-20): compatibility removed, side effects once, the Maze's table

The user, 2026-11-20: "A lot of our changes to brickloft have not been
released yet, so don't sacrifice cleaning up the codebase for the sake
of compatibility with older save formats." Save format version 3 was
never released (v0.3.0 predates it, and any other version is refused),
so every rule kept inside it for its older lines served saves nobody
has. `VERSION` stays 3. The rule is now extending.md, rule 15.

### Compatibility paths removed

| Path | Where it was | Now |
|---|---|---|
| The three plant densities read from an older line's foliage value | `report/fields.rs` `start` and `finish` for `Grass`; the table's `unset` | a value left out is the table's default, 50 |
| `Default` apart from `usual()` only for older saves: rough 0, river and pond 100, depth 80, curvy 0 | `grass/settings.rs` | one default each: 40, 150, 150, 24, 50 |
| "0 for a lawn saved before there was a setting" | the table's docs, `grass.rs` (`DEPTH`, `RIVER`) | gone |
| The 14-colour palette round trip | `store.rs` test, `paint.rs` test, `grass.rs` doc | gone; any length still round-trips |
| Opening an old lawn as the climate its colours match | `paint::one_climate`, called by `store::forms_in` | gone: a lawn opens in its own climate and colours |
| The `lawn` alias for Temperate | `land::CLIMATE_WORDS` | gone; the table reads `land::CLIMATES` |
| A missing style word read as Blades | the docs of `style.rs` and the table | the default is Blades, which needs no rule |
| Kinds taken out read as the nearest kept kind (`mushroom`, `parasol`, `inkcap`, `puffball`, `morel`, `echeveria`) | `tree::RETIRED`, `tree::READ_KINDS`, `Tree::start`; MCP's refusal naming the kind to send | refused as any unknown kind, naming those there are |
| The `fungus` line, read and set aside | `report/text.rs`, `tree::OLD_GROUPS`; MCP's refusal | an unknown key |
| Old words refused with where they went: `bezier`, `arch parabolic`, `tree = grass`, `furniture = potted` (and basket, windowbox, trellis) | `report/text.rs` `moved`, `ReadError::Moved` | refused as unknown words, naming those there are |
| Comments on lines written before the bench's cushions and before stained glass | `report/fields.rs` | gone; a short line from MCP still keeps the rest as the kind starts |

Kept, and why:

- **A line may stop early.** MCP sends `oak` alone and `glass = 24`;
  values left out are the kind's start. That is the reader's general
  rule, not a rule for old saves.
- **A strip made an area** (`spec::landscape_area`). It is also how
  another form's dots become a landscape (`state::lay_lawn`) and how
  MCP's `radius` is read, so it stays; its docs no longer speak of old saves.
- **The mosaic line's spare `0` and its bevel split between two places.**
  Free to change now; left for the mosaic's table (step 3), which
  rewrites that line anyway.

The pinned lawn prints were taken with the old defaults, so the grass
tests build them from `pinned()` (rough 0, river and pond 100, depth 80,
curvy 0): every pinned print and planting passes unchanged.

### Defaults made one, and one kept

| Setting | Was (MCP, a save) | Was (editor) | Now |
|---|---|---|---|
| rough | 0 | 40 | 40 |
| river, pond | 100 | 150 | 150 |
| depth | 80 | 24 | 24 |
| curvy | 0 | 50 | 50 |
| cliffs | 0 | 2 | kept: 0 and 2 |
| reeds | 1 | 2 | kept: 1 and 2 |

Cliffs and reeds keep MCP's smaller start: a program describes the
ground it wants and cliffs are a choice it makes (`State::usual_landscape`).
The others differed only because an older save had to read as it was.
A lawn MCP adds at one point now has the editor's rounded edge, four
dots 158 by 106 round it (the test says so).

### One set of side effects

`state::follow_landscape` is what a Landscape change sets beyond itself:
another climate's colours (unless colours were given or chosen) and its
pond frozen or thawed; a River width under what a plated style builds,
raised, with its note; the form onto the studs when its style changes;
and the Leaves tick, for the caller to give the plants it set. The panel
reaches it through `State::change_landscape` (and `set_climate`), MCP's
`add_form` and `update_form` call it. Unified on the way:

- MCP froze a Winter pond only when no `colour` was given; now always.
- MCP put an updated plated lawn on the studs at every change; now when
  its style changes or a place is given, as the panel does.
- The panel raised a narrow River width every frame; now when the width
  or the style changes.

`State::NOTES` lists every fallback note by its MCP name;
`get_workspace` tells each for the form being edited. Two were shown in
the panel and never told: `off_studs_because` and `colours_set_because`.

### The Maze's table (step 3, first of six)

`core/src/maze/settings.rs` holds the Maze's ten settings, 85 lines: the
struct, `Default`, `clamped`, the save line, the panel's labels, ranges
and help, and the MCP sentences (`@maze_names@` and `@maze_values@` in
`mcp_tools.json`, put in by `mcp.rs`, one loop for every table) come
from it. Before, a maze setting was written in `maze.rs` (struct,
`Default`, `clamped`: 816 to 773 lines), `report/fields.rs` (`values`:
561 to 551), `help.json` (9 entries gone, 240 to 231 lines),
`panel/maze.rs` (label, range and unit by hand; 75 to 78 lines, the
three added being the table's import) and `mcp_tools.json`. The rings
slider and the Cells double list keep their hand-written behaviour
(rings resize the maze; doubling is a list), with the table's label and
help. The MCP text changed in arrangement only: each value says its
range and its value when not given, in the save line's order.

## Round 3 (2026-11-20): the remaining tables, the files split, the Shore width

### The Pillar's table (step 3, second of six)

`core/src/pillar/settings.rs` holds the Pillar's ten settings, 87
lines. Its spacing is a decimal, so the macro took a fifth kind,
`number(low, high)`: an `f64` read and written by `Values::number`, held
to its range by `clamped` and set to its default when it is not a number
(as the hand-written `clamped` did), and drawn by the panel's `decimal`,
a slider in steps of the field's new `step`. `Field::low` and `high` are
`f64` for every kind (a whole number's slider casts them back). Before,
a pillar setting was written in `pillar.rs` (struct, `Default`,
`clamped`: 1,534 to 1,487 lines, so it leaves the long-file list),
`report/fields.rs` (`values`), `help.json` (10 entries gone, 231 to 221),
`panel/pillar.rs` (labels and help by hand; 88 to 92 lines, the table's
import and `T`) and `mcp_tools.json`. The Order list and the Shafts list
(four or eight) keep their hand-written drop-downs with the table's label
and help; the order's thin note keeps its own help.

### The mosaic's line made plain

Round 2 left the mosaic line's spare `0` and its split bevel for this
step. The line is now `style,size,bevel,border,seed,mortar,stagger,
upright,uneven_along,uneven_across,sunk`: eleven values, the third the
bevel of bricks and the grooves of planks, the eleventh the sunk mortar
of bricks and cobblestone. What a style does not have is read as 0 in
`finish`, as before. The first ten values are as they were, so what MCP
sends is read the same. The Mosaic has no table yet: its `uneven` is a
pair, which the macro has no kind for, and its MCP text is one paragraph
with the form's behaviour (see the handoff).

### The maze footpath's colours

The panel gave a hedge maze of eight colours the stones' eight when its
footpath was ticked: "colours of a hedge maze from before the path". No
maze colour set has eight colours today: every hedge set
(`paint::maze_palettes("hedge")`) has sixteen, the stones' eight after
the hedge's, and changing a maze's texture always gives it its texture's
set. So the hook served lawns saved before the path, and it is gone
(rule 15). Colours of eight given by hand (MCP's `colour`, or a save
edited) still build; the stones then take the hedge's colours, as any
colour number past the list's end does.

### The long files split (step 4, first of four)

`grass.rs` lost its running water to `grass/water.rs` (434 lines) and
the rule that lays blades, stones and reeds to `grass/blades.rs` (629):
3,440 lines to 2,391, its ceiling 3,500 to 2,500. Code moved only, with
`pub(super)` on what the parent reaches. `tree.rs`, `spec.rs` and
`pattern.rs` are still to split.

### Build times, round 3

| Build | ours | editor | core |
|---|---|---|---|
| 2ae3bab (before) | 53.1 | 21.2 | 54.2 |
| 380f2eb | 47.9 | 19.9 | 47.9 |

The before was timed straight after the first build of every dependency,
on a busier machine; round 2 measured the same code at 48 to 49 s. No
measurable cost.

### Build times, round 2

Release builds of the editor (`time_build.py`, brickloft-notes/consolidate19):
our two crates from clean, then incremental after touching an editor
file and `core/src/grass.rs`.

| Build | ours | editor | core |
|---|---|---|---|
| bc623cb (before) | 49.4 | 19.9 | 48.9 |
| c88c716 | 48.8 | 20.7 | 49.5 |
| c88c716, again | 48.0 | 20.9 | 51.1 |

Within the run-to-run spread (seconds, as in round 1): no measurable
cost. Nothing at run time changed but what the side effects do (the
River width raised on a change rather than every frame).

## Round 4, part A (2026-11-20): the Furniture's and the Plant's tables, tree.rs split

### Tables whose start is the kind's

A chair and a bookcase start with other values, and a plant's count has
a range of its own for each kind. The macro takes these in an arm of its
own, written `by Kind in KINDS` where the other tables write `new is`:

- an entry's start for each kind follows `of`, as a function of the kind
  (`extra: flag = false, of |k| matches!(k, Kind::Side | ...)`); the
  table gets `of(kind)` in place of `usual()`, and a save line or MCP
  that gives only the kind reads the rest as that kind's start;
- a `clamp` may be a closure on the whole table as read, for a range that
  hangs on the kind (a plant's count, a potted plant's second choice);
- `also { ... }` holds fields the table keeps but its save line does not
  write;
- `mcp_text_by_kind` says the value each value has when not given. Where
  a quarter of the kinds or fewer start otherwise, it names them
  ("0 if not given, 1 for `side`, `painting`, ..."); where more do, it
  says "its kind's own".

The functions are called through a function pointer, so that a
closure's argument has the table's type; each is a constant the optimiser
sees through, and they run once for each value read. The facts every
table has (the `Field`s, `visit`, `line`) are written by a helper arm,
`@facts`, which the first arm could also use. It still writes them out
itself, so that part B's changes to it merge cleanly.

### The Furniture's table (step 3, third of six)

`core/src/furniture/settings.rs` holds the Furniture's seventeen settings
(131 lines). The file of that name, with what a seed picks and the
settings each kind shows, is now `furniture/kinds.rs`. Before, a
furniture setting was written in `furniture.rs` (struct, `of`, `clamped`
and `Default`: 1,264 to 1,177 lines), in `report/fields.rs` (`values`),
in `help.json` (16 entries gone), in `panel/furniture.rs` (labels, ranges
and help keys by hand) and in `mcp_tools.json`.

The kinds' own settings (count, choice, second, extra, shine, span and
bevel) keep their names in `kinds::settings(kind)`, each kind's two or
three, so their table entries have no label. Their help is a line to a
kind, as it was in `help.json`, and the panel reads it with `for_name`.
The shelves' "by spacing", the spacing and bay sliders held to the work
space, and the Uprights tick are hooks beside the table's label and help.

The MCP text changed in arrangement only. Each value has one sentence,
in the save line's order, with its range and the value it has if not
given. The bookcase's values had one sentence between them, and the
kinds came before the box. `extra` now says which kinds start with it
ticked, and `choice` that a staircase starts straight.

### The Plant's table (step 3, fourth of six)

`core/src/tree/settings.rs` holds the `tree` line's twelve values (117
lines). The fullness, count, bend and extras mean something else for
each kind, so their labels stay in the panel's `match` by kind and their
help is a line to a kind (`for_kind`). The pine's Star took its help from
`pine_star`; it is now the pine's line of the extras' help, as every
other kind's extra is.

`Tree` also holds the flower head (`bloom`), the pot (`pot`), the yucca's
or aloe's trunk (`trunk`) and what a vine climbs (`climb`). They are in
the table's `also` and not among its values. The flower head and the pot
are lines of their own in a save (`bloom` and `pot`), and the trunk and
the support are words of their own (`trunk`, `vine`). As values of the
`tree` line they would follow a pine's decorations, so a rose's tilt
would be its twelfth value. Taken out of `Tree`, they would change the
more than a hundred places that build a plant from one, for nothing a player sees.

The pine's `lights` was a `u8`, read as a whole number and held to 0 to
2. It is now an `i32`, as every whole number of a table is, held to the
same range. The MCP paragraph named the first five values of the line
(`kind,seed,fullness,count,bend,extras`), and it now names all twelve in
order. The pine's decorations and the trunk width move from the middle
of the paragraph to their own values. What it says by kind (the counts
of the newer kinds, a fungus's stage, a vine's support) stays in the
paragraph.

Part B's `panel/texture.rs` asks `help.json` for `tree_fullness`,
`tree_bend`, `tree_extras` and `tree_seed`, for a hedge's controls. Those
four stay in `help.json` until the branches are merged, when the hedge
reads them from the table and the help test makes sure they are removed.

### tree.rs split (step 4, second of four)

`tree.rs` kept the kinds (`Kind`, `PLANTS`, `KINDS`), the trunk an orchid
clings to and the colour numbers, and lost the rest by concern:

| File | Lines | What |
|---|---|---|
| `tree.rs` | 5,266 to 618 | the kinds, their rows, the trunk, the colours |
| `tree/settings.rs` | 117 | the table |
| `tree/model.rs` | 785 | the solids, `Grown`, `Model` |
| `tree/pine.rs` | 291 | the pine and its boughs |
| `tree/palm.rs` | 168 | the palms |
| `tree/broadleaf.rs` | 621 | the broadleaf trees |
| `tree/garden.rs` | 961 | the bushes and flowers |
| `tree/lay.rs` | 345 | a plant along a line, and the ground under it |
| `tree/tests.rs` | 1,458 | the tests, as they were |

The code only moved: the script (`split_tree.py` in the notes) adds
`pub(super)` to items, struct fields and the methods of inherent impls,
never those of a trait impl. The tests moved whole, a level less
indented, but for two messages whose later lines start at the margin.
The ceiling for `tree.rs` in `core/tests/layout.rs` is 700.

### Build times, round 4 part A

| Build | ours | editor | core |
|---|---|---|---|
| c4f1dc1 (before) | 55.6 | 26.2 | 69.4 |
| 7ac9d30 | 53.9 | 22.8 | 57.5 |
| 7ac9d30, again | 61.7 | 24.1 | 54.1 |

Part B built in its own worktree at the same time, so the runs differ by
up to 15 seconds on the same code. No measurable cost. The run time is
unchanged: the starts and clamps are the hand-written code's, one call
each for a value read.

## Round 4, part B (2026-11-20): the Shore width, the Mosaic's and Glass's tables

### The Shore width (step 5)

A Landscape setting, `shore`, 0 to 20 cells of sand from the water,
usual 4. It took one table entry (`core/src/grass/settings.rs`, 10 lines
with its clamp hook's 8), and in `core/src/grass.rs` the range constant
(`SHORE`, 6 lines), the rise (`shore_rise`, 8 lines, in place of `BEACH`),
the shore held to its width after the rows (55 lines), `Site`'s field
(2), `spill`'s argument (4) and, found later from the pictures, the guard
that keeps the drain's sand clearing off another water's beach (12). The editor: the slider and its note in
`editor/src/panel/landscape.rs` (9 lines), the snap and note in
`follow_landscape` (2), `State::shore_note` (7), the note's field and
its keeping (11, in `state.rs` and `state/landscape.rs`), one line of
`State::NOTES`, and MCP's `asked` (`mcp/tools.rs`, which reads every
setting that falls back from the line; it was `river_asked`).
`follow_landscape` now takes the settings as asked, not the River width
alone, so the next setting that falls back costs its own two lines.

What it does: the rows put sand where the ground is no more than
`1.2 * shore / 4` over the water's level (1.2 at 4, as before), and a
pass after them keeps it only within `shore` cells of water, by the
square of cells `Ground::by_water` uses, found a row and then a column
at a time from running counts (no cost by the width). Before, sand lay
wherever the ground was low enough, water or none; the pinned prints of
six lawns changed for that, and `sand_lies_only_within_the_shore_width_of_water`
fails without the pass. Under Plates it is whole studs to the nearest
(the clamp hook), with `shore_set_because`.

Reeds stay within `BY_WATER` (4) of water at any shore: they grow in the
wet margin, which a wider beach does not widen, and `BY_WATER` sets the
margin every tile is cut with, which a setting of 20 would make five
times as wide for every lawn.

### The Mosaic's table (step 3)

`core/src/pattern/settings.rs` (122 lines). The macro's new kind
`pair(low, high)`, `[i32; 2]` saved as `{name}_along,{name}_across`,
with `Kind::Pair`, `settings::names` and a two-slider `panel::pair`.
The styles' words are a `const` list made from `STYLES` when compiled
(`STYLE_WORDS`). Bevel and sunk are clamp hooks (only bricks and planks
are bevelled, only bricks and cobblestone sunk). `report/fields.rs`'s
mosaic shrank from 30 lines to 12; ten help entries left `help.json`;
the MCP paragraph's per-setting sentences come from the table. Ranges
unified with the panel's: Size 1 to 8 (a save held it to 16) and Border
0 to 6 (a save held it to 8). The editor's new mosaic is `Mosaic::usual()`
(seed 1) with its style's stagger and unevenness.

### Glass's table (step 3)

`core/src/glass/settings.rs` (164 lines). The field `bars` is `frame`, its
save word. `Glass::USUAL` is gone: the macro makes `pub const DEFAULT`
for every table, and the 38 uses read `Glass::DEFAULT`. `corners` is a
clamp hook; the 4-and-7 refusal stays in `finish`. The MCP paragraph
was rewritten: the forms' behaviour stays hand-written, and each
setting's sentence (16) is the table's, put in at `@glass_values@`.
Fifteen help entries left `help.json` (221 lines to 181 with the
mosaic's); glass.rs 1,986 to 1,881 lines; `report/fields.rs` 558 to 531.

## Round 5 (2026-11-20): the last splits, the docs from the tables

### The long files split (step 4, last)

| File | Lines | Moved to |
|---|---|---|
| `core/src/spec.rs` | 4,344 to 963 | `spec/form.rs` 162 (what each form is), `solid.rs` 711 (the solid a form is), `fitters.rs` 483 (which fitter, and the fit), `faces.rs` 426 (tile patterns on a form's faces), `grown.rs` 190 (the Plant's and the Landscape's models), `tests.rs` 1,447 |
| `core/src/pattern.rs` | 2,636 to 608 | `pattern/stones.rs` 443, `drawn.rs` 364 (bricks, cobblestone, planks), `figured.rs` 683 (the medallions and the rug), `tests.rs` 560 |
| `core/src/glass.rs` | 1,881 to 1,038 | `glass/forms.rs` 850, how each form is glazed |
| `core/src/fit_planar.rs` | 1,702 to 1,398 | `fit_planar/tests.rs` 303 |
| `core/src/grass.rs` | 2,479 to 1,955 | `grass/water.rs`, 434 to 958: `spill` and what it keeps, `pooled` |
| `editor/src/state.rs` | 2,403 to 1,999 | `state/menu.rs` 413: `Menu`, the `usual_*` starts, `State::preset` |

The code only moved, by the scripts `split.py` and `split2.py` in
brickloft-notes/consolidate22, as in round 4: `pub(super)` on items,
struct fields and the methods of inherent impls, never on those of a
trait impl. No range moved held a trait impl. The build gave no warning.

Four files stay on the long list of `core/tests/layout.rs`:

- `grass.rs` (1,955, ceiling 2,050). Most of what is left is `Ground`'s
  `impl`, 740 lines, and most of that is one function, `Ground::after`,
  which lays a lawn out row by row. Splitting it further means cutting
  that function, not moving code.
- `grass/tests.rs` (2,362, ceiling 2,400). The tests stand in the order
  they were written. Plated lawns, climates, ponds at the edge and plated
  water are mixed together, so a split by concern means sorting 157
  tests by hand, in a file an agent reads by test name.
- `editor/src/state.rs` (1,999, ceiling 2,100): `State`'s 300 lines of
  fields and the methods every form shares. The menu was its one
  concern of its own.
- `editor/src/gif.rs` (1,932): one concern, the GIF encoder. It was
  not part of this work.

### The docs from the tables

docs/mcp.md's rows for the five plain tables (the Landscape, Maze,
Pillar, Mosaic and Glass) are now written from the tables: each row is
the sentence MCP's tools list gives (`mcp_lines`, the macro's
`mcp_text` before it is joined), between `<!-- rows of NAME -->` and
`<!-- end of rows -->`. The test `the_docs_hold_every_setting_of_every_table`
(`core/tests/layout.rs`) fails when the rows differ from the tables, and
`BRICKLOFT_WRITE_DOCS=1` writes them. The same test checks the rest:
each setting of the two tables by kind (the Plant, the Furniture) is
named in mcp.md, and each control's label is in features.md.

A check alone would have been simpler to build. Generating is simpler
for whoever adds a setting, who then writes nothing in mcp.md, and a
check cannot see a sentence that has drifted. mcp.md's Mosaic border
still said 0 to 8 after the table made it 0 to 6. The tables by kind
are only checked: mcp.md tells their values kind by kind, in paragraphs,
not one row to a value. features.md is only checked because it is
prose by the panel's labels. The first run of the check found `girth`
and `hang` not named in mcp.md; they are now.

What this cost: `mcp_lines` and `mcp_lines_by_kind` in
`core/src/settings.rs` (the old functions, returning their lines
unjoined; 12 lines more in the macro), and 60 lines of test. In mcp.md
the Mosaic's, Pillar's and Glass's hand-written tables, the Landscape's
30-line sentence of ranges and defaults, and the two "Left out, the
values are ..." lists gave way to the generated rows. The Maze gained
a table.

### Tidying

- The Shore's cost (round 4, part B) now counts the `spill` guard's 12
  lines.
- `Bloom` and `Pot` still have no table, because the change is not
  quick. Each would need its panel controls changed to `slider`, its
  help entries, its `mcp_tools.json` paragraph and mcp.md's pot table
  moved into a table, and a clamp hook (a bloom's turn wraps round;
  a pot's plant runs from `BARE`, -1). That is the size of the Glass
  table's work.
- extending.md and code-map.md were read against the code. Rule 5 now
  covers `pair` and the docs' rows, rule 8 names the Shore width, and
  rule 10 says what is left on the long list. The code map's rows for
  `spec`, `pattern`, `glass`, `grass/water.rs` and `state/menu.rs`,
  and the panel's helpers (`pair`, `note_line`), were updated. Its first
  checklist is for any form with a table, the no-table checklist names
  what it covers, and a form's facts are in `spec/form.rs`.

### Build times, round 5

Release builds of the editor (`time_build.py`, brickloft-notes/consolidate22):
our two crates from clean, then incremental after touching an editor
file and `core/src/grass.rs`.

| Build | ours | editor | core |
|---|---|---|---|
| 8af9dfe (before) | 48.4 | 19.7 | 48.9 |
| 62c6110 | 46.3 | 17.8 | 46.0 |

No measurable cost; the run time is unchanged, since only code moved
and the docs test reads files.

## What the five rounds changed

For the user, in short. Measured from `82926c1` (step 1, before any
change) to this round's last commit.

| | Before | After |
|---|---|---|
| Files over 1,500 lines | 12 (the longest `state.rs`, 8,339) | 4 (the longest `grass/tests.rs`, 2,362) |
| Rust files in `core` and `editor` | 146 | 204 |
| Rust lines | 95,052 | 96,601 |
| Forms whose settings are one table | 0 | 7 (Landscape, Maze, Pillar, Mosaic, Glass, Furniture, Plant) |
| A new setting of such a form | 8 files, 11 places | 4 files, 5 places: the table entry, one panel line, the save tests, features.md (mcp.md is written by the test) |
| `help.json` | 265 lines | 168 lines |
| Release build of our two crates (ours, editor, core; seconds) | 56.9, 27.8, 48.8 | 46.3, 17.8, 46.0 |

The Rust line count grew because the rounds added things: the Shore
width, the macro (with its arms by kind, pairs and `also`), the tables'
tests, and the docs test. The code that moved is the same code. Run time
is unchanged, since the tables are constants and the controls are the
same widgets. Builds are no slower; the runs differ by 10 to 15 seconds
from one to the next, so the shorter times are not a gain to count on.

Also changed:

- Saves: no compatibility path for the unreleased version 3 (rule 15).
- One copy of each side effect: `follow_landscape` serves the panel and
  MCP.
- One helper for a fallback note, and `State::NOTES`, the one list of
  notes.
- `docs/plan/code-map.md` and `docs/plan/extending.md`. Tests in four
  places check the rules: the long files, no GLSL in Rust, the note's colour, the
  docs (`core/tests/layout.rs`); each table's names, help and MCP text
  (`core/src/settings.rs`); the help asked for (`panel/tests.rs`); the
  save line's order (`report/text.rs`).

What was left, and why:

- `Bloom` and `Pot`, two save lines of the Plant, have no table; see
  above.
- The plant panel's labels for each kind stay a `match` in
  `panel/plant.rs`. A table of them would be about 150 short lines in
  `core`, which nothing there reads.
- Four long files; see above.
- A Landscape given as a strip (a `radius` past a line) is still read as
  the area it covers (`grass::legacy_outline`). MCP still accepts that
  form of input, so it is not only a path for old saves, and it stayed.
