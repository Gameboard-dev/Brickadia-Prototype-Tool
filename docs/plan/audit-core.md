# Audit of the core crate: repetition, redundancy and needless complexity

This audit covers [spec.rs](../../core/src/spec.rs) and
[spec/cube.rs](../../core/src/spec/cube.rs), [tree.rs](../../core/src/tree.rs),
[tree/bloom.rs](../../core/src/tree/bloom.rs) and
[tree/over.rs](../../core/src/tree/over.rs), and
[report.rs](../../core/src/report.rs), with a glance at
[furniture.rs](../../core/src/furniture.rs). Line numbers are those of commit
`f98c711` on branch `claude/procedural-gen-refactor-uvnjdw`. The editor crate
is audited separately in [audit-editor.md](audit-editor.md); where a finding
here reaches into the editor, the last section but one says so and leaves it
to that audit.

Every claim below was read from the code. Two were checked by running it:
`cargo build -j 6 --all-targets` gives the three known warnings and no
others, and a small program built against the core showed that a solid cube
on automatic brick size is always built at size 1 (finding 4). No code was
changed.

## Ranked summary

| Rank | Finding | Priority | Lines touched | Lines saved | When |
|---|---|---|---|---|---|
| 1 | [Old-format rules in `parse_spec`, and `Form::Torus`](#1-old-format-rules-in-parse_spec-and-formtorus) | High | about 110 | about 75 | first, in phase 3 |
| 2 | [One field list per comma setting; the reader's error enum revised](#2-one-field-list-per-comma-setting-and-the-readers-error-enum) | High | about 450 | about 150 | phase 3 |
| 3 | [A table of plant kinds in place of eight per-kind `match`es](#3-a-table-of-plant-kinds-in-place-of-eight-per-kind-matches) | High | about 220 | about 90 | phase 3, before phase 5 |
| 4 | [A form's facts in one place in the core, and a build error enum](#4-a-forms-facts-in-one-place-and-a-build-error-enum) | Medium | about 150 | about 40 | phase 3, with the editor's 6.1 |
| 5 | [Brick and curve helpers written out many times](#5-brick-and-curve-helpers-written-out-many-times) | Medium | about 90 | about 60 | phase 3 |
| 6 | [Doc comments fused onto the wrong item, and stale comments and names](#6-doc-comments-on-the-wrong-item-and-stale-comments) | Medium | about 40 | 0 | phase 3, any time |
| 7 | [No limit on points and pulls where a save is read](#7-no-limit-on-points-and-pulls-where-a-save-is-read) | Medium | about 20 | 0 | phase 3 |
| 8 | [The lawn's ground out of `tree.rs`; plant builders by category](#8-the-lawns-ground-out-of-treers-and-plant-builders-by-category) | Medium | about 300 moved | 0 | start of phase 5 |
| 9 | [Per-form builders out of `solid_as_made`](#9-per-form-builders-out-of-solid_as_made) | Low | about 150 moved | about 10 | with the Pillar form |
| 10 | [Long functions with separable steps](#10-long-functions-with-separable-steps) | Low | about 120 | about 50 | phase 3, as files are opened |
| 11 | [Dead code, test-only code and the known warnings](#11-dead-code-test-only-code-and-the-known-warnings) | Low | about 30 | about 20 | phase 3, any time |
| 12 | [Save-format simplifications for the next version](#12-save-format-simplifications-for-the-next-format-version) | Low | about 30 | about 15 | with the next `VERSION` bump |

Findings 1, 6 and 11 are an afternoon together and change no bricks.
Findings 2, 3 and 4 are what make phases 5 and 6 cheap: those phases add a
Landscape form, a Pillar form, two arch types and about twenty-five plant
kinds, and each of those today means editing every parallel list by hand.

## What removals.md section 6 said, against the code now

| Item in [removals.md](removals.md) | Status at `f98c711` |
|---|---|
| 6.1, a form's identity in a dozen places | Still so in the core: `Form`, `report::form_name` (14 arms), the form words in `parse_spec` (14 arms), the point counts in `solid_as_made`, the brick-size rules in `build_upright`, and the "not flat" list in `Spec::coarsest_grain`. Finding 4 covers the core half. |
| 6.2, furniture kinds in ten places | Still so: `Kind`, `KINDS`, `GROUPS`, `Furniture::of`, `planted`, `pictured`, `colours`, `usual_size`, `settings::settings`, `Set::for_piece` and `Model::new`'s dispatch, 72 mentions of `Kind::` in `furniture.rs` alone. The same table as finding 3 fits; phase 5 moves four kinds out of it, so it is best done after that move. |
| 6.3, reader and writer written twice | Still so. `parse_spec` is 349 lines (129 to 477) and `spec_text` 73 (52 to 124). The `program` setting has gone, so there are now 32 `bad(...)` calls, not 34. Finding 2. |
| 6.5, long functions | `tree::broadleaf` 333, `tree::grown` 208, `tree::pine` 185, `spec::tube_columns` 263, `spec::solid_as_made` 190 lines: unchanged. Finding 10 lists the rest. |
| 6.6, small items | The brick bounding box is still written out by hand: six times in these files, in `blend.rs` and `surface.rs`, and in four test `extent` helpers (finding 5). The three test warnings in `tree/bloom.rs` remain (finding 11). |
| 6.7, unused after the removals | Nothing from MarkovJunior, the furniture styles or the mesh trial is left in these files. One test still checks that a rule program is refused ([report.rs](../../core/src/report.rs) lines 1315 to 1317), which is now only a test of an unknown form word. |

## Findings

### 1. Old-format rules in `parse_spec`, and `Form::Torus`

The user decided that a save of another format version is refused whole
([store.rs](../../editor/src/store.rs), `VERSION`, now 2). Every version-2
save is written by today's `spec_text`, so a rule in `parse_spec` that reads
something `spec_text` never writes can be reached only by a hand-made text or
by a tool call over MCP. The table lists each such rule. "MCP documented"
means [mcp_tools.json](../../editor/src/mcp_tools.json) tells Claude to send
that form of the value; those rules stay.

| Rule | Lines in [report.rs](../../core/src/report.rs) | Written by a version-2 save | MCP documented | Removing it costs |
|---|---|---|---|---|
| `form = plant` read as `tree` | 185 to 186 | no | no | one editor test sends `"form": "plant"` ([mcp.rs](../../editor/src/mcp.rs) line 1444); [plants.md](plants.md) 1.2 relies on the synonym |
| `form = torus` | 30, 181, and `Form::Torus` itself | only if a torus enters the workspace without passing `load_spec`, which converts it ([state.rs](../../editor/src/state.rs) line 1443) | no | see below |
| `form = arch` with no type, read as round | 191 | no | no (every arch word has its type) | nothing; one line |
| A mosaic of 8, 9 or 11 values | 302, 304, the second pattern of 305 | no (always 12) | no (5, 10 and 12 are documented) | four test lines in `a_mosaic_is_read_in_every_form_it_has_been_written_in` |
| Mosaic styles `masonry`, `slabs`, `snowflake` | 308 to 325, and `parts[0] != "slabs"` at 321 | no | no | six test lines |
| `tree = rose,...` read as a peony | 339 to 343 | no (`rose` is no kind) | yes, as an aside: "(`rose` is read as `peony`)" | the aside in mcp_tools.json, and the test at [tree.rs](../../core/src/tree.rs) lines 3915 to 3918 |
| A pine with seven values or fewer and `extras` 1 gets 50 baubles, tinsel and lights | 367 to 370 | no (always 12 values) | contradicts the documentation | see below |
| "A save from before ..." comments on `hedge`, `girth`, `bloom`, `import`, `blend`, `carve`, `hang` | 94 to 99, 106, 109, 114, 120, 275, 283, 383; test comments 1287 to 1313 | | | comments only: a key left out keeps its default, which MCP's partial settings still need, so only the wording changes |

The pine rule is the one with a visible effect. It reads:

```rust
                // A pine saved when it had one tickbox for a star and baubles says nothing of how it is dressed: ticked, it is a tree with all of it on.
                if parts.len() <= 7 && kind == crate::tree::Kind::Pine && tree.extras {
                    (tree.baubles, tree.tinsel, tree.lights) = (50, true, 1);
                }
```

MCP documents `tree` as `kind,seed,fullness,count,bend,extras`, "of which only
the kind is needed", and says a pine's `extras` is "1 for a star on top", with
baubles, tinsel and lights as later values. A tool call of `pine,1,60,15,50,1`
therefore gets baubles, tinsel and lights it did not ask for. Removing the
rule makes MCP do what its description says; the editor test that asserts the
old behaviour ([mcp.rs](../../editor/src/mcp.rs) lines 1435 to 1436) changes
with it.

`Form::Torus` is a form only an old save names: the editor turns it into a
Circle with `tube` on, and its menu has no torus. In the core it costs the
enum variant, `form_name`, the parse word, an arm in `coarsest_grain`, a place
in the "not flat" list, an arm in `solid_as_made` (lines 1420 to 1422) and a
`matches!` in `stacked` (line 2819); six tests in `spec.rs` use it as a
shorthand (lines 3472, 3683, 4099, 4104, 4164, 4196). One difference needs a
decision first: `coarsest_grain` limits a torus to `thick / 4` but a Circle
built as a tube to `thick / 2`, so the same ring may be built in larger bricks
under its current name. The doc comment on `coarsest_grain` says "a round
solid needs four across", which argues for giving the tube the torus's rule
when the variant goes.

None of these needs a `VERSION` bump, because no version-2 save reaches them.

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 60 in the core and 50 in tests; 3 in the editor (its audit's) | about 75 | Low. `a_spec_survives_being_written_and_read` and the mosaic test keep the documented forms honest; `a_circle_stretches_fills_and_stands_in_for_the_torus` loses its torus half. Changing the tube's grain limit would move `automatic_grain_never_exceeds_the_thinnest_part`. | High |

### 2. One field list per comma setting, and the reader's error enum

Six settings are a comma list: `tree`, `furniture`, `maze`, `mosaic`,
`stones` and, in their own types, `bloom` and `import`. Each is written as one
long `format!` in `spec_text` and read back in `parse_spec` by position. The
writer for a tree is line 108; its reader is lines 331 to 388, 58 lines of
`if let Some(x) = parts.get(n)`. Nothing ties position 9 in the writer to
`parts.get(9)` in the reader except the round-trip test. Three other things
repeat per setting:

- the field list is written a third time in the error text, by hand
  (`"expected \`kind,seed,fullness,count,bend,extras,girth,baubles,tinsel,lights,shine,hang\`, or the first few of them"`);
- a clamp closure is defined four times (`within` at 348, 405 and 442, `share`
  at 294), and the tree reader clamps `girth`, `hang` and `lights` to their
  ranges at 365, 378 and 385 before calling `Tree::clamped`, which clamps the
  same three again;
- `Bloom::read` ([bloom.rs](../../core/src/tree/bloom.rs) lines 97 to 119) and
  `Import::read` ([mesh/form.rs](../../core/src/mesh/form.rs) lines 172 to
  204) are the same ladder a third and fourth time, each with its own error
  type (`String` and `MeshError`).

The change is one function per setting that lists its values once, in order,
and is run three ways: to write, to read, and to name the fields for an error.

```rust
// proposed: core/src/report/fields.rs
/// What a comma setting's values are done with, one at a time, in order.
pub trait Values {
    fn word<T: Copy + PartialEq>(&mut self, name: &'static str, value: &mut T, words: &[(T, &'static str)]) -> Result<(), ReadError>;
    fn seed(&mut self, name: &'static str, value: &mut u64) -> Result<(), ReadError>;
    fn int(&mut self, name: &'static str, value: &mut i32) -> Result<(), ReadError>;
    fn flag(&mut self, name: &'static str, value: &mut bool) -> Result<(), ReadError>;
    fn length(&mut self, name: &'static str, value: &mut f64) -> Result<(), ReadError>;
}
// Write (appends each value), Read (takes the next part, if any; a value not
// given keeps what it was) and Names (collects the names for the error text).

// proposed: core/src/tree.rs
impl Tree {
    pub fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        v.word("kind", &mut self.kind, &KINDS)?;
        v.seed("seed", &mut self.seed)?;
        v.int("fullness", &mut self.fullness)?;
        v.int("count", &mut self.count)?;
        v.int("bend", &mut self.bend)?;
        v.flag("extras", &mut self.extras)?;
        v.int("girth", &mut self.girth)?;
        v.int("baubles", &mut self.baubles)?;
        v.flag("tinsel", &mut self.tinsel)?;
        v.int("lights", &mut self.lights)?;
        v.flag("shine", &mut self.shine)?;
        v.int("hang", &mut self.hang)
    }
}
```

Reading starts from `Tree::of(kind)` once the first value is known, reads the
values into it, saturating each at the edges of `i32`, and ends with
`clamped()`, which already holds every range. The three clamp closures, the
hand clamps and the hand-written field lists go. `lights` is a `u8` today and
would become an `i32`, or `Values` gains a `small` method.

The mosaic does not fit this shape today, because it has three accepted
lengths and a bevel split across its third and twelfth values. Once finding 1
removes the 8-, 9- and 11-value forms, its 5- and 10-value forms are "the first
few" of the 12 with the defaults MCP documents ("Left out, the last five are
1, -1, 0, 0 and 0"), so it fits as well. Finding 12 removes the split bevel
with the next format version.

#### The reader's error enum

[removals.md](removals.md) 3.7 proposes a `ReadError`
with `NotKeyValue`, `UnknownKey`, `UnknownForm`, `Removed` and `BadValue`. The
32 `bad(...)` calls in `parse_spec` have 28 distinct texts: 26 written there,
and two that pass on `Bloom::read`'s `String` and `Import::read`'s
`MeshError`. Sorted by what each says:

| Kind of failure | Texts today | Examples |
|---|---|---|
| a line that is not `key = value` | 1 | `expected \`key = value\`` |
| an unknown key | 1 | `unknown key` |
| a word not in a list | 6 | `unknown form`, `unknown arch type`, `unknown kind of tree: pine, palm, ...`, `unknown kind of furniture: ...`, `unknown kind of maze: theta or grid`, `unknown mosaic style` |
| text where a number, flag or seed should be | 5 | `not a number`, `expected a whole number`, `expected true or false`, `the seed is a whole number`, `the seed is a whole number, not negative` |
| the wrong number of values | 10 | `a point needs three numbers`, `expected four numbers`, `expected \`low,high\` or \`none\``, the four "first few of them" lists, the mosaic's and the stones' formats |
| a pull not written `point > point` | 1 | `expected a point, then >, then how far it moves` |
| a value out of its range | 2 | `expected \`none\`, or a blend from 0 to 6`, `a stone's size and gap are lengths in microbricks` |
| passed on from another reader | 2 | `Bloom::read`, `Import::read` |

The proposal fits with three changes:

1. Drop `Removed`. It existed for the two-mode reader of removals.md 2.7 rule
   6, which the decision against reading old saves made unnecessary: a save
   of another version never reaches `parse_spec`, and a removed key sent over
   MCP is an `UnknownKey` like any other.
2. Split `BadValue` into the variants the table shows: `UnknownWord { setting,
   word }`, `NotA { setting, what }`, `WrongCount { setting }` and
   `OutOfRange { setting, low, high }`. The `Display` for `UnknownWord` lists
   the words from the setting's table (`tree::KINDS`, `maze::KINDS`,
   `FLOWERS`, the form words), and the one for `WrongCount` lists the field
   names from `Names`, so no message can fall out of step with its list.
   Today the tree's list is in step by hand, and the maze's ("theta or grid")
   and the flower's ("rose, waterlily or gerbera") are hand-written too.
3. Add `Mesh(MeshError)` for the import setting, keeping `MeshError` as the
   one place a mesh failure is worded, as [mesh/error.rs](../../core/src/mesh/error.rs)
   intends; `Bloom::read` returns `ReadError` directly.

Each variant keeps the line number, and `impl From<ReadError> for String`
keeps every caller (`store::forms_in`, `mcp::changed`, the examples) as it is.

Where it goes: `spec_text` and `parse_spec` are the save format, and the rest
of `report.rs` (lines 479 to 1185) is the fit analysis, which
`spec::build_at` calls back into (`report::measure`). Moving the save format
to `core/src/report/text.rs`, with `fields.rs` and `error.rs` beside it,
gives each half a file of its own.

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 450 | about 150: `parse_spec` from 349 to about 170 lines, `spec_text` from 73 to about 50, `Bloom` and `Import` reading from about 60 to about 20, against about 90 new in `fields.rs` and `error.rs` | Medium. A value moved to another position still round-trips, so `a_spec_survives_being_written_and_read` would not catch it. Before the change, add a test that reads one literal version-2 line per setting and compares it with a literal `Spec`; the editor test that asserts `"oak,7,80,3,20,0,100,0,0,0,1,80"` does this for the tree alone. `the_spec_text_of_a_maze_reads_back_as_it_was` and `a_blooms_settings_are_read_back_as_written_and_kept_within_bounds` cover clamping. | High |

### 3. A table of plant kinds in place of eight per-kind `match`es

What one plant kind is, is spread over eight places in
[tree.rs](../../core/src/tree.rs), each listing all 24 kinds or a subset:

| Where | Lines | What it holds per kind |
|---|---|---|
| `KINDS` | 107 | the save word |
| `Tree::of` | 157 to 187 | fullness, count and bend as it starts out |
| `Tree::count_range` | 190 to 212 | the least and most of `count` |
| `Tree::has_trunk` | 225 to 227 | whether `girth` applies |
| `Tree::least_height` | 236 to 238 | 3 cells for grass, else 12 |
| `Tree::lies_along` | 241 to 243 | hedge, reeds and grass lie along a line |
| `Tree::usual_size` | 248 to 288 | height and spread it starts at |
| `Model::grown`, the `salt` | 685 to 709 | the number its random numbers are salted with |
| `Model::grown`, the dispatch | 711 to 768 | which function grows it |

Outside the file, [grass/land.rs](../../core/src/grass/land.rs) lines 357 to
370 keep a brick estimate per kind, and the editor keeps per-kind help and
`KINDS[kind as usize]` lookups (section 9). Phase 5 gives each kind a
category, and phase 6 adds 12 succulents and 9 fungi
([plants.md](plants.md)); at 45 kinds the eight lists are about 360 arms
to keep in step.

The salt is the one list whose values must not change:

```rust
        let salt = 0x7EE5_0001u64 + match tree.kind {
            Kind::Pine => 0,
            Kind::Palm => 1,
            Kind::Oak => 2,
            Kind::Boxwood => 3,
            Kind::Sunflower => 5,
```

No kind has number 4, which shows the rule the comment above the `match`
states: a kind is salted by its own number and never by its place in a list,
so a kind can leave without changing the others' plants.

```rust
// proposed: core/src/tree.rs
/// How a kind is grown. Most kinds are one function of the tree, its height and spread.
pub enum Grow { Plain(fn(&mut Grown, &Tree, f64, f64)), Along, Laid }

/// One kind of plant: everything about it that is not the code that grows it.
pub struct Plant {
    pub kind: Kind,
    pub word: &'static str,
    pub category: Category,
    /// fullness, count and bend as it starts out
    pub start: (i32, i32, i32),
    /// the least and most of whatever `count` counts
    pub count: (i32, i32),
    /// height and spread it starts at, in cells
    pub size: (f64, f64),
    /// added to the seed's numbers: fixed per kind, so a new kind changes no other kind's plants
    pub salt: u64,
    pub trunk: bool,
    pub grow: Grow,
}

pub const PLANTS: [Plant; 24] = [ /* one row per kind, in the order of `Kind` */ ];

impl Kind {
    pub fn plant(self) -> &'static Plant { &PLANTS[self as usize] }
}
```

The row comments that explain sizes today ("a beech is about three quarters
as wide as it is tall") move with the rows. Oak, cherry, beech, birch, willow
and Scots pine become six two-line wrappers round `broadleaf` with their
`Habit`. `Grow::Along` is the hedge and reeds loop (lines 726 to 760),
`Grow::Laid` is grass, which is built in [grass.rs](../../core/src/grass.rs).
A table and plain `fn` pointers keep to the standard of tables over trait
objects; growing is called once a build, not per sample. A test that
`PLANTS[k as usize].kind == k` for every kind makes the lookup safe, and
replaces positional uses of `KINDS` everywhere, as plants.md 1.2 already asks.

This is plants.md's `KindInfo` (word, title, category) with the other seven
facts added. Once it exists, the phase 5 category split is one column, and
each phase 6 kind is one row and one growing function.

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 220 | about 90 | Medium: a salt or a starting number copied wrongly changes a kind's plants and builds without error. No test pins a plant's bricks. Before the change, record a fingerprint (brick count and a hash of the brick list) of every kind at seeds 1 to 3, and compare after; `one_seed_is_one_tree_and_another_seed_another`, `each_new_tree_has_its_own_habit` and `hostile_settings_build_a_tree_or_are_refused` cover the rest. | High |

### 4. A form's facts in one place, and a build error enum

The core keeps these facts about each `Form` in separate places:

| Fact | Where |
|---|---|
| its save word | `report::form_name` (lines 22 to 39) and `parse_spec` (173 to 198) |
| how many points it needs | each arm of `solid_as_made` calls `need(n)` (1341 to 1530) |
| how its brick size is chosen | the `if` chain of `build_upright` (428 to 490): furniture always 1; a maze or hedge 1, then larger if refused for too much hedge; a plant the finest that is not refused as too large; the rest by budget |
| whether its depth must divide the brick size | the `!matches!(...)` list in `coarsest_grain` (560) |
| whether added points warp it as a laid-out solid | `solid` (1207), sphere and pyramid only |

The brick-size fallbacks choose their next step by reading the error's prose:

```rust
        if (spec.maze.hedge || spec.hedged()) && fine.as_ref().is_err_and(|e| e.contains("too much hedge")) {
```

and, for a plant, `Err(e) if e.contains("too large") => refused = Some(e),`
(line 485). The texts are made in `spec.rs` (lines 420, 1814, 3250),
[maze/walls.rs](../../core/src/maze/walls.rs) (lines 132 to 144) and
[furniture.rs](../../core/src/furniture.rs). A message reworded in
`walls.rs` would change which brick size a maze is built at, with no compile
error; `MeshError::TooMany` also says "too large", which is harmless only
because a mesh never takes the plant's path. This is the case
[mesh/error.rs](../../core/src/mesh/error.rs) was written against: "no test
could ask which failure it had been given without matching on prose". The
tests do the same (`is_err_and(|e| e.contains("too large"))` at spec.rs 3653,
tree.rs 3615 and four more).

```rust
// proposed: core/src/spec.rs
pub enum Sizing { Budget, Finest, FinestAllowed }

pub struct FormFacts { pub word: &'static str, pub points: usize, pub sizing: Sizing, pub flat: bool }

impl Form {
    /// One `match`, so a new form is a compile error here until every fact is given.
    pub fn facts(self) -> FormFacts { match self { /* one line per form */ } }
}

// proposed: core/src/spec/error.rs, as mesh/error.rs
pub enum BuildError {
    TooLarge { cells: i64, most: i64 },
    TooFar { most: f64 },
    TooMuchHedge { volume: f64, most: f64 },
    NeedsPoints { needs: usize, has: usize },
    Mesh(MeshError),
    /// the curve-specific ones: in a straight line, no length, no area, tilted and filled
    Curve(CurveError),
}
```

`build_upright` then reads `spec.form.facts().sizing` (with the two overrides
that are not per form: a mosaic and a hedged arch are `Finest`), and its
fallback loops match `Err(BuildError::TooMuchHedge { .. })`. The words of
`form_name` and `parse_spec` come from `facts().word`, and the arch type adds
its own as it does now. This is the core half of removals.md 6.1; the editor's
form table (its `FORMS`, place constants and the 16 `matches!` groups) is the
editor audit's, and should take the core's facts rather than repeat them.

`Spec::coarsest_grain` shows why the facts belong in one place. Its "not
flat" list leaves out `Cube`, so a cube's brick size is held to divisors of
its `depth`, a setting the cube does not read. A solid cube is one brick at
any size, so it makes no difference to a solid one (a cube 48 across at
depths 1, 2, 3 and 8 and budgets 3 to 100,000 was built at size 1 every
time); a hollow cube was not tried. Written as a fact per form, the omission
would be visible.

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 150, of which the error enum is about 90 | about 40 | Low for the table: `every_form_builds_placeable_bricks`, `automatic_grain_keeps_within_the_budget`, `a_tree_too_large_for_single_microbricks_is_built_at_a_larger_size`, `an_arch_of_hedge_is_one_arch_for_a_seed_has_berries_when_asked_and_is_thickened_or_coarsened_not_refused`. Medium for the error enum, which reaches `maze`, `furniture` and the editor's message display; `problems_are_reported_not_built` checks the wording. | Medium |

### 5. Brick and curve helpers written out many times

| Idiom | Where in these files | Proposed home |
|---|---|---|
| loose unit cubes joined into boxes: their box, a byte grid, `fit_volume::merge`, moved back | `spec::patched` 1323 to 1335, `spec::lifted` 2051 to 2065, `tree::Model::colour` 1029 to 1040 | `fit_volume::merged(cells: &[[i32; 3]], max_ext) -> Vec<CellBrick>` |
| a brick list's bounding box | `spec.rs` 616, 805 to 806, 1859, 1886, 1897; `report.rs` 614 to 625; four test `extent` helpers (tree.rs 3806, bloom.rs 635, grass/tests.rs 17, blend/tests.rs 78) | `shapes::bounds(&[CellBrick]) -> Option<([i32; 3], [i32; 3])>` |
| a brick's cells | `spec::patched` 1261, `spec::pattern_side_faces` 822, `spec::lifted` 1908 and 2011 | `CellBrick::cells()` |
| a mask mirrored along an axis, `(0..8u8).fold(...) << (c ^ (1 << k))` | `spec::symmetrise` 623, `spec::build_at` 1000 | `shapes::mirror_mask(mask, axis)` |
| the two axes of a plane, `match axis { 0 => (1, 2), ... }` | `spec::pattern_flat_faces` 707 and 731, `pattern_side_faces` 833; four more in `pattern.rs` | the existing `spec::plane_axes` (line 1100) |
| the middle of a form's points along an axis | `Turn::of` 318 to 322, `mirrors` 664 to 668, `mirror_plane` 1535 to 1539 | one `points_middle(spec, axis) -> Option<f64>`; the three callers keep their own rounding |
| how far along a curve each point is | `lifted` 1918, `stretches` 2194, `tube_columns` 2343 | one `lengths(curve) -> Vec<f64>` |
| a pipe's chamfer | `lifted_tube` 1858 repeats `chamfer_of` (2781 to 2783) | call `chamfer_of` |
| the box of a `Solid::Volume` built only to be taken apart again | `let Solid::Volume { .. } = solid else { unreachable!() }` six times (1252, 1399, 1447, 1526, 1745, 2640) | split `volume` into `cell_box(lo, hi) -> Result<([i32; 3], [i32; 3]), _>` and the wrapper |
| a `Built` written field by field | 14 struct literals in `spec.rs`, six of them `solid: 0.0, error: 0.0, ..., unmeasured: true, shades: Vec::new()` | `Built::laid(bricks, path)` for a build measured later |

Three copies of the merge block are 30 lines that must agree on the grid's
index order; the bounding box is the most common, and the test helpers that
copy it have already drifted into three signatures.

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 90 | about 60 | Low. The merge order decides brick order, which `a_build_is_the_same_on_any_number_of_threads` and `a_plant_is_the_same_bricks_on_any_number_of_threads` compare; `a_point_added_to_a_laid_out_form_changes_it_only_there` and `a_tube_pulled_into_a_loop_stays_within_reach_of_its_curve` cover `patched` and `lifted`. | Medium |

### 6. Doc comments on the wrong item, and stale comments

Four doc comments have been split from their item by code added between
them, so the comment of one item now heads another, and the first item has
none. Rustdoc shows the wrong text on both.

| File and lines | What the reader sees |
|---|---|
| spec.rs 522 to 538 | `Spec::hedged` is documented as "The largest brick size automatic mode may use. ..." followed by its own text; `coarsest_grain` (541) has no doc |
| spec.rs 591 to 597 | `symmetrise` begins "Build `spec` with bricks `grain` cells coarse: shrink the form by `grain`, ...", which is `build_at`'s; `build_at` (922) has none |
| spec.rs 2918 to 2927 | `turned` begins "Fit bricks to a form that has been shrunk by `g`", which is `fit`'s; `fit` (2935) has none |
| tree.rs 297 to 302 | `HEDGE_LENGTH` begins "The least a tree may be, in cells", which is `LEAST_HEIGHT`'s; `LEAST_HEIGHT` has none |
| furniture.rs 115 to 121 (outside this scope) | `PANEL` begins with the paragraph about all the colour numbers |

Stale since the forms and kinds grew, or since phase 2:

| File and line | Says | Is |
|---|---|---|
| tree.rs 1 to 25 | "Trees: a pine, a palm and an oak", and links [`oak`] | 24 kinds; the oak is grown by `broadleaf`, and there is no `oak` |
| lib.rs 11 to 13 | `tree` "grows a pine, a palm or an oak"; `furniture` "lays out a bookcase"; `pattern` "fills a flat region with stepping stones" | 24 plant kinds, 20 furniture kinds, mosaics; `mesh`, `blend`, `shapes` and four fitters are not listed |
| spec.rs 1845 | "(see `steep_stretches`)" | the function is `stretches` |
| tree.rs 3281 | "the bound is `a_tree_builds_in_under_a_second`" | the test is `a_tree_a_hundred_tall_builds_in_about_a_second` |
| spec.rs 2805 to 2812 | a second copy of `tube_count`'s doc inside `stacked`, then "(how many cells across: see `tube_count`)" | the copy can go |
| spec.rs 72 to 96 | `weights` "Bezier:", `stretch` "Sphere:", `rise` "Arch:", `plane` "Circle and Torus", `cut` "Sphere:" | each now serves several forms; `weights` also carries the editor's `MADE` mark |
| spec.rs 3141 to 3142 | a one-point hedge is "what a hedge was before it had a line, which a saved one still is" | MCP documents the one-point hedge as current; the reason given is an old save |
| tree.rs 3776 | test `a_boxwood_is_a_closed_mound_on_several_stems_and_a_rose_is_arching_canes_in_flower` | tests no rose |
| report.rs 292 | the mosaic error offers `,uneven_in_depth` | a value written as 0 and never read |
| report.rs 1315 to 1317 | "a rule program, which the editor no longer builds, is refused" | an unknown form word, tested elsewhere |
| spec.rs 20 to 21 | the cube is in a file of its own "as the newest form" | true for now; Pillar and Landscape will be newer |

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 40 | 0 | None for behaviour. `cargo doc` with `-D rustdoc::broken_intra_doc_links` catches the `[oak]` kind of link. | Medium: wrong docs on `hedged` and `symmetrise` mislead whoever reads them next |

### 7. No limit on points and pulls where a save is read

`parse_spec` accepts any number of `points` and `pulls`. The limit is applied
after it, in the editor's MCP route only ([mcp.rs](../../editor/src/mcp.rs)
lines 539 to 540, `MAX_POINTS` = 64 and `state::most_pulls`). A save opened
from a file or pasted from the clipboard goes through `store::forms_in` to
`parse_spec` and then to a build, with no count check. `build_upright` refuses
points more than 1,000 cells apart, but a million points within that span
would each be carried through `catmull_rom` and the curve's fitter. The
dev standards ask that input crossing a trust boundary is validated and size
limited, and a save "may be anyone's" (the comment on `forms_in`).

The change is to move `MAX_POINTS` and `most_pulls` into the core and check
them at the end of `parse_spec`, so that both routes agree by construction;
`mcp::changed` then drops its own check. This was found by reading; no
hostile save was built to measure the cost.

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 20, half in the editor | 0 | Low: a test that a save of 65 points is refused with a message; the editor's MCP test of the limit should still pass unchanged. | Medium |

### 8. The lawn's ground out of `tree.rs`, and plant builders by category

[tree.rs](../../core/src/tree.rs) is 4,378 lines, 3,263 of them code, in one
file. It holds the solid and its bucket grid (`Shape`, `Model`, 355 to 1045),
the growing tools (`Grown`), 20 growing functions, and the lawn's ground:
`Lay`'s five grass-only fields (`water`, `reeds`, `levels`, `cliffs`,
`mounds`), `Sculpt`, `ground`, `ground_on`, `LEAST_RANGE` and the colour
aliases `BED`, `WATER`, `SAND` and `STONE` (lines 347 to 351 and 2460 to
2565). [spec.rs](../../core/src/spec.rs) `tree_lay` (3148 to 3176) fills those
fields from `Spec` fields that mean something else on every other form
(`tube`, `depth`, `count`, `baubles`, `protrude`; plants.md 5.1 tabulates
them), and `plant`, `lawn` and `lawn_ground` (3197 to 3238) each test
`spec.tree.kind == Kind::Grass`.

Phase 5 makes grass a Landscape form with its own settings. The moves that
make that cheap, and change no bricks:

1. Move `Sculpt`, `ground`, `ground_on`, `LEAST_RANGE` and the four aliases to
   [grass.rs](../../core/src/grass.rs), or to the `lay.rs` that plants.md 5.2
   suggests, together with `Run`, which hedges and reeds also use.
2. Split `Lay` into the line every laid plant has (`run`, `closed`, `sharp`)
   and the lawn's own settings, so a hedge carries no water level.
3. Split `tree.rs` by category into `tree/trees.rs` (pine, palm, broadleaf
   and the habits, cypress), `tree/bushes.rs` (boxwood, hedge, hydrangea,
   petunia, and yucca until phase 6 moves it to the succulents) and `tree/flowers.rs` (peony, sunflower, tulip, daisy,
   daffodil, bed, reeds), beside the existing `bloom.rs` and `over.rs`.
   `tree.rs` keeps `Tree`, the table of finding 3, `Model` and `Grown`.
   Phase 6 then adds `tree/succulents.rs` and `tree/fungi.rs` and does not
   grow a 6,000-line file. Each test moves with its plant.

With no old saves to read, plants.md's carry-over of `tree = grass,...` into
the Landscape (5.2, "Old saves") and of the potted kinds (4.3.1) is not
needed: the split bumps `VERSION` instead.

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 300 moved, 40 edited | 0 | Low: moves only. The grass tests, `the_lawns_are_the_bricks_they_were_with_cliffs_at_none_and_no_raised_ponds` above all, and finding 3's fingerprint. | Medium, at the start of phase 5 |

### 9. Per-form builders out of `solid_as_made`

`solid_as_made` (lines 1341 to 1530, 190 lines) is one `match` with an arm
per form. The cube's arm is one line because its builder lives in
[spec/cube.rs](../../core/src/spec/cube.rs); the sphere's is 40 lines, the
pyramid's 27, the plant's 25 and the revolve's 43. Moving each of those into a
named function (`sphere`, `pyramid`, `plant_solid`, `revolve`), as the cube's
was, makes the `match` a list of one-line arms that a new form joins with one
more. The Pillar form of [architecture.md](architecture.md) part 1 is then
`Form::Pillar => pillar::pillar(spec, need(1)?[0], threads)`, a `Solid`
variant for a laid-out form with its own bricks and colours (as `Furniture`
and `Grass` are), and an arm in `fit`.

`Probe::flat` (1171 to 1191) lists every `Solid` variant that is not flat by
name, so each new variant is a fifth place to edit; `_ => None` there would
leave four.

The Bézier merge (architecture.md part 3) is cheap in the core already: an
arch type's save word comes from `format!("{k:?}")` in both directions, so
`Conic` and `PointedConic` are read and written with no reader change. What
it needs is the point count per arch type, which `need(2)` in the arch arm
fixes at two; with finding 4's `points` fact, that becomes
`kind.points()`. (Deriving save words from `Debug` also means renaming a
variant renames its save word; a test that reads `arch catenary` literally
would catch that.)

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 150 moved | about 10 | Low: `every_form_builds_placeable_bricks`, `a_hollow_dome_is_empty_inside_and_flat_underneath`, `a_pyramid_is_built_exactly_from_a_handful_of_bricks`, `a_turned_form_is_sloped_rings_not_a_staircase`. | Low now; do it as the Pillar form is added |

### 10. Long functions with separable steps

| Function | Lines | Separate jobs inside it | Proposed |
|---|---|---|---|
| `report::parse_spec` | 349 | the key lines, and five comma readers | finding 2 |
| `tree::broadleaf` | 333 (1655 to 1987) | trunk and roots; the crown's dome; branches grown twice; stretching; leaves; fallen blossom | split at those steps; the random numbers are drawn in the same order if the calls are, so no plant changes |
| `spec::tube_columns` | 263 (2329 to 2591) | the curve's passes over the ground; the spans; the ground's corners; the notches | leave: one algorithm, and its comments carry it |
| `report::scan` | 246 (608 to 853) | sharing out layers over threads; sampling | leave: one measurement |
| `tree::grown` | 208 (677 to 884) | salt and dispatch; hedge corner posts (744 to 759); moving to the foot; filing in buckets (792 to 883) | the table of finding 3 takes the first; `hedge_corners` and `Model::file(parts, ...)` the rest |
| `spec::solid_as_made` | 190 | one arm per form | finding 9 |
| `tree::pine` | 185 (1085 to 1269) | tiers and leader; then baubles, tinsel and lights (1144 to 1269) | `dress(g, tree, tips, outline)` for the decorations |
| `spec::lifted` | 176 (1892 to 2067) | the lifted ground; the columns; dropping bricks that share room (2009 to 2050); merging | `without_clashes(bricks, whole)` for the third, finding 5 for the fourth |
| `spec::fit` | 154 (2935 to 3088) | one arm per `Solid` | `Built::laid` (finding 5) and one `Solid::volume(field, min, max)` for the four fallbacks shorten it by about 50 lines |
| `spec::build_upright` | 112 (405 to 516) | checks; the brick-size rules | finding 4 |
| `spec::build_at` | 96 (922 to 1017) | lay out; patterns; symmetrise; measure or refit; mirror; scale | `measure_or_refit` (965 to 994) and `Built::flipped_and_scaled` (995 to 1015) |

`build` reaches the fitters through `build`, `build_as`, `build_with`,
`build_upright`, `build_at`, `solid`, `solid_as_made` and then `fit`: eight
functions, of which the first three only fill in defaults. They are public
and used by the editor and the examples, so they stay; the doc on each says
what it adds.

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 120 | about 50 | Low to medium: the plant splits must keep the order in which random numbers are drawn, which finding 3's fingerprint checks. | Low |

### 11. Dead code, test-only code and the known warnings

| Item | Where | Change |
|---|---|---|
| the three unused-import warnings | [bloom.rs](../../core/src/tree/bloom.rs) 750 to 754: `mod measured` is compiled in every test build, but its one test is `#[cfg(not(debug_assertions))]`, so in a debug build its imports are unused | gate the module, `#[cfg(all(test, not(debug_assertions)))]`, and drop the attribute on the test; `tree.rs`'s two release-only tests sit in `mod tests` with their own `use` lines inside the function, which is the other way to do it |
| debugging output in the library | spec.rs 2285: `if std::env::var("ARCS_DEBUG").is_ok() { ... eprintln!(...) }` on one line | remove; it is the only `eprintln!` in the core's code, it carries the old name, and it has no level, against the standard of one event per line with levels |
| an unused binding | spec.rs 1923 to 1924: `.enumerate()` then `let _ = i;` | drop both |
| a re-export nothing uses | spec.rs 23: `through as cube_through` | drop the alias |
| code only tests call | `tree::Model::new`, `Model::with_length` and `HEDGE_LENGTH` (tree.rs 300 and 636 to 645), called from over twenty places in `tree.rs`'s tests and from the release-only measurement in `bloom.rs`, and from nowhere else | move behind `#[cfg(test)]`, or have tests call `Model::laid(.., &Lay::straight(..))` |
| a random draw kept for nothing but the seed sequence | tree.rs 1094: `let (lean_way, lean) = (g.between(0.0, TAU), 0.0 * g.unit());` and the `lean` term of `stem`; tree.rs 1688: `let _ = g.between(0.0, TAU);` | keep the draws, since removing them changes every pine and broadleaf of every seed, and say so in the comment ("drawn and not used, so that every seed grows the plant it grew before"); remove them only with a `VERSION` bump |
| `pub` items only `spec.rs` uses | `symmetrise`, `folded_pulls`, `mirrored`, `pulled` | `pub(crate)`; low value, but it shows what the editor may call |

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 30 | about 20 | None: `cargo build --all-targets` with no warnings is the check. | Low, and quick |

### 12. Save-format simplifications for the next format version

Two oddities of the `mosaic` line exist only for files that can no longer be
opened. The writer puts a constant 0 in the eleventh place, "an unevenness in
depth, which is gone", so that the twelfth keeps its place (report.rs line
104). And the bevel is split across the third value (bricks) and the twelfth
(planks' grooves and cobblestone's sunk mortar), because "a file from then
says 1 there, and must not come back with its mortar sunk" (line 101). With
no old files to read, the mosaic can be ten values with one bevel. That
changes what a version-2 save means, so it waits for the next `VERSION` bump,
which the Landscape form brings, and MCP's description of the mosaic changes
with it.

| Lines touched | Lines saved | Risk, and the tests that catch it | Priority |
|---|---|---|---|
| about 30, with the MCP text | about 15, and the longest comment in `spec_text` | Low with the literal-line test of finding 2. | Low; with the next format bump |

## The code against the dev standards

Read against the author's engineering standards (`dev-standards.md`, kept outside this repository):

| Standard | Where the core meets it | Where it does not |
|---|---|---|
| Comments that say why | Throughout: nearly every rule says what was tried first and why it was dropped, with links and measurements (the bucket grid, the trunk's shape, the pipe's octagon). | Finding 6: four comments now explain the wrong item. |
| Small modules, tests beside the code | `spec/cube.rs`, `tree/bloom.rs`, `tree/over.rs`, `mesh/` and `furniture/` are each one subject. | `spec.rs` (4,837 lines, 3,254 of code) and `tree.rs` (4,378, 3,263 of code); findings 8 and 9. |
| Plain data, tables and enums over trait objects in hot paths | `tree::Shape` is an enum matched per sample, with the reason written beside it; `Solid` and `Field` are enums. | `tree::Model::within` and `tree::Over::solid` are `Arc<dyn Fn>`, called from `Model::nearest` on samples near a hedge grown over an arch. Guarded by `best < NEAR`, so measure before changing anything; storing the `Field` and its offset would remove the indirection. |
| One error enum per feature, no matching on prose | [mesh/error.rs](../../core/src/mesh/error.rs). | `parse_spec` and `build` return free `String`s, and `build_upright` branches on their text (findings 2 and 4). |
| Failure messages say what, where, why and what to do | Most build errors do ("make it smaller, thinner or less deep"). | Reader errors give the line but not what to do ("unknown mosaic style" lists no styles). |
| Validate and size-limit input crossing a trust boundary | Every comma value is clamped; mesh names are held to a hash and an ending. | Point and pull counts (finding 7). |
| Logging: one event per line, with levels | | `ARCS_DEBUG` (finding 11). |
| Measure before and after | Performance comments carry their numbers. | |

## Notes for the editor audit

These findings reach into files the editor audit covers; they are listed so
that the two audits agree, and left to it.

| Editor file | What this audit's findings need there |
|---|---|
| [mcp.rs](../../editor/src/mcp.rs) | line 1444 sends `"form": "plant"` (finding 1); lines 1435 to 1436 assert the pine tick rule (finding 1); line 539 holds the point and pull limit that should move to the core (finding 7); line 922 indexes `tree::KINDS` by position (finding 3) |
| [mcp_tools.json](../../editor/src/mcp_tools.json) | "(`rose` is read as `peony`)" goes with finding 1; the mosaic's description changes with finding 12; the form word list could come from finding 4's facts |
| [state.rs](../../editor/src/state.rs) | lines 197 and 1442 to 1445 handle `Form::Torus` (finding 1); `most_pulls` (602) moves with finding 7; `MADE` (304) is a second meaning of `Spec::weights` |
| [panel.rs](../../editor/src/panel.rs) | lines 39, 1051 and 1303 index `KINDS` by position (finding 3); `hedge_size` at 841 |
| [store.rs](../../editor/src/store.rs) | `SAVED_MODES` keeps two numbers for colourings that only old saves name, and `forms_in` accepts a form with no `place` line "from before forms had a place"; both are old-format rules in the sense of finding 1 |

## Recommended order

1. Findings 1, 6 and 11, together: they change no bricks and remove most of
   what is stale. Decide first whether a Circle built as a tube takes the
   torus's brick-size rule.
2. The literal-line test, then finding 2, with the error enum revised as
   above.
3. The fingerprint of every plant kind, then finding 3, then finding 8 at the
   start of phase 5.
4. Finding 4 with the editor's form table (removals.md 6.1), so the editor
   takes its facts from the core.
5. Findings 5, 7, 9 and 10 as the files are opened for other work; finding
   12 with the next format version.
