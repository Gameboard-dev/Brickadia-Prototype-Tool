# Removals and the codebase inventory

This is the work list for phase 2 (removals) and the starting inventory for
phase 3 (the codebase audit). It names every file, symbol and document
section that the removals touch, found by searching the code at commit
`bb95b58` on branch `claude/procedural-gen-refactor-uvnjdw`, and gives an
order of work in which `cargo test` passes after every step.

Paths of files that phase 2 deletes are written as code, not as links, so
that this plan has no broken links once they are gone. Every deleted file
stays readable in git history at `bb95b58`.

## 1. Research summary

### What the search found that differs from the brief

Four findings change the plan.

1. `core/src/wfc.rs` is used by nothing. The brief says `rewrite/nodes.rs`
   uses it, but `nodes.rs` imports `super::wfc::TileNode`, which is the
   rule interpreter's own `core/src/rewrite/wfc.rs` (493 lines). The
   crate-level `wfc.rs` (441 lines, 6 tests) is reached only by
   `pub mod wfc;` in [lib.rs](../../core/src/lib.rs) and by a doc comment
   in [pattern.rs](../../core/src/pattern.rs) on `Style` that says it "is
   kept for the patterns still to come". It can go first, on its own.
2. `core/src/mesh/trial.rs` is not self-contained. The Imported form, which
   stays, takes five things from it: `Stand` and `PAD` (the mesh stood in
   the lattice), `clock` (stage timing), `guided` with its helpers (the
   stretched ramps and corner pieces laid in the mesh's faces), and
   `measure` with `Measured` (the measurement `mesh_measure` prints). What
   only the trial uses is `Route`, `Fitted`, `fit`, `Stand::surface`,
   three tests and the example `editor/examples/mesh_trial.rs`. Deleting
   the trial therefore means moving about 520 of its 631 lines and
   deleting about 110, plus the 140-line example.
3. Every save made today carries a `program = ...` line and a furniture
   style. [report.rs](../../core/src/report.rs) `spec_text` writes a
   `program` line for every form, whatever its kind, and the furniture line
   always has 16 values with the style as the eleventh. `parse_spec`
   refuses any key it does not know (`"unknown key"`) and
   [store.rs](../../editor/src/store.rs) `forms_in` fails the whole file
   on the first refused form. If the `program` key and the style value were
   simply deleted from the reader, no save made before phase 2 would open.
   Section 2.7 gives the reader's new rules.
4. The furniture kind list in `parse_spec`'s error message is already out of
   step with `furniture::KINDS`: it stops at `bed` and omits `potted`,
   `basket`, `windowbox`, `trellis`, `painting` and `portrait`. It is a
   hand-written copy of a list the code has, and it is the clearest
   example of the parallel-list problem in section 6.

Smaller facts: there are no benches in the repository; the models are
compiled in by `include_bytes!` (169 files, 6,739,442 bytes, in
`core/src/rewrite/bundled.rs`) and by no Cargo feature or `include_dir`;
the release program is 29,000,704 bytes, so removing the models takes about
a quarter off it; `docs/generate.md` uses no image; four images in
`docs/images/` are already referenced by nothing.

### Build and test baseline

Measured on `bb95b58` with `cargo build -j 6 --all-targets` and
`cargo test -j 6`:

| Crate | Passed | Ignored | Warnings |
|---|---|---|---|
| `brickloft-core` | 293 | 11 | 3, all in the test module `measured` of [tree/bloom.rs](../../core/src/tree/bloom.rs): unused `super::*`, `crate::par::Threads`, and `build_with`, `Form`, `Spec` |
| `brickloft-editor` | 148 | 6 | none |

The 40 tests named under `rewrite::`, `wfc::`, `programs::`, `grow::`,
`trial::` and the two rule-program tests in `panel` and `mcp` all pass
today, so a drop in the count after each step is the expected one and
not a failure hidden by the removal.

### Licences and credits

MarkovJunior's MIT licence asks that its notice be "included in all copies
or substantial portions of the Software"
([opensource.org/license/mit](https://opensource.org/license/mit)). Once
`core/models/markov/` and the interpreter written from MarkovJunior's
source are deleted, no copy remains, so the README's credit paragraph and
the CarmaTower credit to Antoine Lendrevie can go with them. The comment in
[pattern.rs](../../core/src/pattern.rs) that cites MarkovJunior for the idea
of growing regions from scattered points is a credit for an idea, not for
copied code, and stays. Deleting `generate/` removes the CreativeML
OpenRAIL-M texts in `generate/licences/`; nothing else in the repository
refers to that licence except `docs/generate.md` and `docs/future-work.md`.

## 2. The inventory, by topic

### 2.1 MarkovJunior (the Rule program form)

Files deleted whole:

| Path | Lines | Tests |
|---|---|---|
| `core/src/rewrite.rs` | 147 | |
| `core/src/rewrite/` (`bricks.rs` 256, `bundled.rs` 190, `fault.rs` 267, `form.rs` 554, `nodes.rs` 1,243, `rule.rs` 369, `tests.rs` 607, `vox.rs` 113, `wfc.rs` 493, `xml.rs` 234) | 4,326 | 23 (2 ignored) |
| `core/models/markov/` (16 XML files of 2,159 lines, 153 `.vox` files, `README.md`, `LICENSE`) | 171 files, 6.7 MB | |
| `editor/src/programs.rs` | 139 | |
| `editor/src/programs/tests.rs` | 142 | 3 |
| `editor/src/programs/fixtures/` (5 XML files) | 19 | |
| `editor/src/panel/program.rs` | 163 | |
| `editor/src/state/grow.rs` | 807 | 6 (1 ignored) |
| `editor/examples/rewrite_pictures.rs` | 146 | |
| `docs/images/rule-program-*` (11 pictures) | 2.6 MB | |

That is 5,870 lines of Rust and 19 of fixtures. The folders
`editor/src/panel/` and `editor/src/state/` hold nothing else and go with
their files.

Edits in files that stay, by symbol:

| File | What changes |
|---|---|
| [core/src/lib.rs](../../core/src/lib.rs) | `pub mod rewrite;` and its line in the module list |
| [core/src/spec.rs](../../core/src/spec.rs) | `Form::Program` and its doc comment; the field `Spec::program` and its default; the early return to `rewrite::form::built` in `build_upright`; the `Form::Program` arm of `solid_as_made` |
| [core/src/report.rs](../../core/src/report.rs) | `form_name` arm; the `program` line in `spec_text`; the `"program"` form word and the `"program"` key in `parse_spec` (both change meaning, see 2.7); the `Form::Program` spec and the `program` assertions in the test `a_spec_survives_being_written_and_read` |
| [editor/src/lib.rs](../../editor/src/lib.rs) | `pub mod programs;`; the `drop_file` call in the dropped-files loop; the `grow_frame` call in the frame loop |
| [editor/src/places.rs](../../editor/src/places.rs) | `programs()` and its row in the module comment |
| [editor/src/state.rs](../../editor/src/state.rs) | `"Rule program"` in `FORMS` (13 to 12 entries, then 11 menu entries, see 2.5); `PROGRAM` and `pub mod grow;`; the `form_index`, `usual_points`, `preset_settings` and `full_spec` arms; the field `grow` and its setup, with the program library set-up in `State::new`; the rule-program checks in the build loop (`known(&spec.program)`), in `tunable`, and in the `matches!` lists that name `PROGRAM`; `state.grow.watch = false` in the all-forms test |
| [editor/src/panel.rs](../../editor/src/panel.rs) | `PROGRAM` in the `use` line; `mod program;`; two calls of `program::caution`; the `program::show` call; `PROGRAM` in four `matches!` lists; the test `the_panel_draws_every_rule_program_at_rest_and_running_without_panicking`; `include_str!("panel/program.rs")` in the test `every_explanation_asked_for_is_written_and_every_one_written_is_used` |
| [editor/src/mcp.rs](../../editor/src/mcp.rs) | `program` and `program_run` in `workspace`; the `list_programs` and `run_program` arms of `apply`; the program branches of `add_form` and `update_form` (`programs::usual_size`, `program_colours`, `rewrite::form::colours`); the test `a_rule_program_is_added_played_and_paused_and_a_path_is_never_a_program`; `tool_names().len()` from 21 to 19 in `the_handshake_and_the_list_of_tools_are_answered` |
| [editor/src/mcp_tools.json](../../editor/src/mcp_tools.json) | the `run_program` and `list_programs` tools; in `add_form`, `program` from the form list, the rule-program clause under `points`, and the whole `program:` setting |
| [editor/src/help.json](../../editor/src/help.json) | 15 entries: `program`, `program_cell`, `program_colours`, `program_finish`, `program_import`, `program_limit`, `program_play`, `program_restart`, `program_seed`, `program_size`, `program_speed`, `program_step`, `program_to_end`, `program_watch`, `program_working` (192 to 177) |
| [editor/src/paint.rs](../../editor/src/paint.rs) | the comment on `MOST_COLOURS` names "a program of rules"; the limit itself stays at 32, which the user set for every form |

Documents:

| Document | What goes |
|---|---|
| [README.md](../../README.md) | the paragraph "A rule program grows a building..." and its two pictures; the licence paragraph on MarkovJunior and CarmaTower; "and rule programs" in the `future-work.md` row |
| [docs/features.md](../features.md) | the **Rule program** row of the forms table; section "Rule programs" (148 lines, with "Watching it run", "Seeds that are passed over", "When a program is stopped", "Importing a program", "How the results differ from the original's") |
| [docs/algorithm.md](../algorithm.md) | the `rule program` branch of the pipeline diagram in section 3; section 7.14 "Rule programs" (314 lines); in "Why not wave function collapse for the tile patterns", the sentences on `wfc.rs` being kept |
| [docs/future-work.md](../future-work.md) | "rule programs" in the opening; subsection "MarkovJunior" (56 lines); the MarkovJunior rows 2, 3 and 7 of "Order of work"; the MarkovJunior items of "What the two need in common" and "What could go wrong"; the sentence that the WFC solver "remains in `wfc.rs`" |
| [docs/mcp.md](../mcp.md) | the `run_program` and `list_programs` rows; the rule-program part of "Forms and their settings" (about 46 lines) |
| [docs/development.md](../development.md) | the `wfc.rs` line of the code layout |
| [docs/performance.md](../performance.md) | nothing: it has no rule-program section |

The `Documents/brickloft/programs/` folder on a player's computer is left
as it is: the editor never deletes a player's files. The release notes
should say it can be deleted by hand.

A part of the interpreter that might be wanted later is
`core/src/rewrite/bricks.rs`, which writes a grid of coloured cells as
bricks with stairs built as slopes. The Victorian mansion (phase 10) lays
rooms out by design and has no grid of letters to write, so nothing is
kept; `git show bb95b58:core/src/rewrite/bricks.rs` recovers it.

### 2.2 The generate/ workspace

| Path | What it is | Size |
|---|---|---|
| `generate/` | 27 tracked files: 21 `.rs` files (5,343 lines), `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`, `src/help.txt`, two licence texts | 9,493 lines in all |
| `docs/generate.md` | the generator's documentation | 818 lines |
| [Cargo.toml](../../Cargo.toml) | the comment above `exclude` and `exclude = ["generate"]` | 6 lines |
| [README.md](../../README.md) | the `docs/generate.md` row of the documentation table and the `generate/` row of the layout table | 2 rows |
| [docs/development.md](../development.md) | the paragraph naming the third crate | 3 lines |
| [docs/future-work.md](../future-work.md) | subsection "A form from a prompt" (102 lines) and the generator rows of "Order of work", "What is to be decided first" and "What could go wrong"; these are rewritten by the TRELLIS blueprint, not just cut | |

No editor code calls the generator. One thing in the editor came from it
and stays: `import::looks_reconstructed`, which `import::adopt` calls so
that `State::open_mesh` can start a mesh "made by a network" with loose
pieces dropped and its surface smoothed. TRELLIS meshes are made by a network too, so the TRELLIS
blueprint should keep it and re-measure its thresholds. No image in
`docs/images/` is used only by `docs/generate.md`.

### 2.3 Furniture styles

Everything the style decides lives in
[core/src/furniture/style.rs](../../core/src/furniture/style.rs) (297
lines). Of it, `Style`, `STYLES`, `Style::resolved`, the style arms of
`Set::of` and `BY_STYLE` are the styles themselves; `Leg`, `Back`,
`Handle`, `Stand`, `Shade`, `Field`, `Setting`, `settings` and
`Set::for_piece` are the per-kind settings and stay in some form.

Every use outside `style.rs`:

| Place | Use |
|---|---|
| [furniture.rs](../../core/src/furniture.rs) | `pub use style::{.., Style, STYLES}`; the field `Furniture::style` and its doc; `Furniture::of` sets `Style::Classical`; `Furniture::colours` names a palette by style (five `"<style> furniture"` and five `"<style> pots"`); `Model::new` builds `Set::for_piece` |
| [furniture/parts.rs](../../core/src/furniture/parts.rs) | `Room::set` and the `Leg`, `Back` parameters of `leg`, `four_legs`, `back` |
| [furniture/tables.rs](../../core/src/furniture/tables.rs), [seating.rs](../../core/src/furniture/seating.rs), [storage.rs](../../core/src/furniture/storage.rs), [lights.rs](../../core/src/furniture/lights.rs), [bed.rs](../../core/src/furniture/bed.rs), [pots.rs](../../core/src/furniture/pots.rs), [pictures.rs](../../core/src/furniture/pictures.rs), [trellis.rs](../../core/src/furniture/trellis.rs) | read `Set` fields; eleven places test `set.style` directly (table below) |
| [furniture/tests_kinds.rs](../../core/src/furniture/tests_kinds.rs) | `STYLED`; the tests `the_same_style_and_seed_are_the_same_piece_and_other_seeds_other_pieces` and `pieces_of_one_style_and_seed_are_a_set`; `painting(.., Style)` in `a_painting_has_its_subject_and_a_portrait_a_face`; `Style::Classical` and `Style::Farmhouse` in two more |
| [report.rs](../../core/src/report.rs) | the style as the eleventh `furniture` value in `spec_text` and `parse_spec`; `Style` in two round-trip test specs |
| [editor/src/panel.rs](../../editor/src/panel.rs) `furniture` | the Style combo box and "This seed's style" label |
| [editor/src/state.rs](../../editor/src/state.rs) | `usual_furniture` keeps the style across a change of kind; `match_furniture` copies style, seed and colours to the other pieces; the test `a_piece_made_into_another_kind_keeps_its_style_and_seed_and_the_rest_are_made_to_match` |
| [editor/src/paint.rs](../../editor/src/paint.rs) | ten palettes `"modern furniture"` to `"industrial pots"` and their set names in `furniture_palette_names` |
| [editor/src/mcp.rs](../../editor/src/mcp.rs) | `Style` in `every_kind_of_furniture_is_added_by_its_name_and_restyled_by_its_settings`, which sends `"rustic"` and `"random"` |
| [editor/src/mcp_tools.json](../../editor/src/mcp_tools.json) | `style` in the `furniture` setting's sixteen names and its description |
| [editor/src/help.json](../../editor/src/help.json) | `furniture_style` (goes); `furniture_match`, `furniture_colours`, `furniture_kind`, `furniture_extra` ("Some styles have them") mention styles |
| [editor/examples/furniture_picture.rs](../../editor/examples/furniture_picture.rs) | its doc comment's example `...,85,farmhouse` and "its style's sets" |
| docs | [features.md](../features.md) "The other kinds" (Style paragraph, and the alt text of the tables, seating, storage and set pictures, which show five styles); [algorithm.md](../algorithm.md) "Styles and sets" (29 lines); [mcp.md](../mcp.md) the `style` row and the paragraph on sets; [future-work.md](../future-work.md) "More furniture"; [README.md](../../README.md) "in five styles" |

The pictures `furniture-tables.png`, `furniture-seating.png`,
`furniture-storage.png` and `furniture-set.png` show the five styles side by
side and must be drawn again once the styles are gone.

#### Where each style-driven choice is decided

Agent C designs what replaces the styles. The options below are the three
there are for any choice: a per-kind setting whose 0 means "the seed picks",
a seed choice with no setting, or one fixed answer.

| Choice | Decided in | Kinds it reaches | Setting today | Options to replace the style |
|---|---|---|---|---|
| Leg (Square, Tapered, Turned, Trestle, Pedestal) | `Set::of` field `leg`; overruled by `LEGS` in `for_piece` | Dining, Coffee, Side, Desk (`tables::table`, `tables::desk`); Chair, Stool, Bench (`seating::chair`, which turns Trestle and Pedestal into Square except for a bench's trestle ends) | Legs (tables, desk); none for seating | Keep the table setting with 0 = seed; add Legs to Chair, Stool and Bench, or let the seed pick |
| Chair back (Slats, Ladder, Panel, Spindles) | field `back`; `BACKS` | Chair, Bench (`seating::chair` via `parts::back`); Bed headboard (Panel, Slats, Ladder) | Back; Headboard | 0 = seed in place of "as the style has it" |
| Handle (Knob, Bar, None) | field `handle`; `HANDLES` | Cupboard, Drawers, Sideboard, Kitchen (`storage::fronts`) | Handles | 0 = seed |
| Stand (Plinth, Feet) | field `stand`; `STANDS` and `UNDER` | storage kinds (`storage::cupboard`); Armchair, Sofa skirt (`seating::sofa`) | Stands on | 0 = seed |
| Cornice, skirting and moulded picture liner | field `moulding` (true only for Classical) | storage kinds; Painting, Portrait (`pictures::picture`) | none (the bookcase's own `moulding` field is separate) | a tick per kind (the bookcase already has one), or seed |
| Panelled fronts | field `panelled` | storage kinds (`storage::fronts`) | none | tick, or seed |
| Weight of sections (`heavy` -1, 0, 1) | field `heavy` | tables, seating, Bed | none | seed, or fixed 0 |
| Frame stuff (wood or metal) | field `frame` | tables, seating, Bed, lamp bases, storage feet | none | a "Metal frame" tick, or seed |
| Top overhang, plank top, apron, stretchers | fields `overhang`, `planks`, `apron`, `stretcher` | tables; storage top; seating rails | Dining's extra tick forces stretchers | seed, or fold into the existing extra tick |
| Round top or seat | field `round`; `TOP` and Stool's seat shape | Dining, Coffee, Side, Stool | Top, Seat shape | 0 = seed |
| Cushion | field `cushion`; `SEAT` | Chair, Stool, Bench; Bed headboard colour | Seat | 0 = seed |
| Rolled arms | field `rolled`; `ARMS` | Armchair, Sofa | Arms | 0 = seed |
| Lamp shade (Drum, Cone, Globe) | field `shade`; `SHADES` | TableLamp, FloorLamp, Pendant, Sconce | Shade | 0 = seed |
| Shade colour metal for Industrial | `lights::shade` tests `Style::Industrial` | the four shaded lamps | none | fixed linen, or seed |
| Lamp base metal for Modern and Classical; pottery jar on a table lamp for Farmhouse, Classical, Rustic | `lights::standing` | TableLamp, FloorLamp | none | a "Jar" tick on the table lamp, or seed |
| Bulbs (Modern, Industrial) or candles | `lights::chandelier` | Chandelier | none | a Candles/Bulbs choice; the grander chandelier of phase 6 will want it anyway |
| Wood and octagonal base, or metal and square base | `lights::candlestick` | Candlestick | none | seed, or fixed metal |
| Slab top on a thin frame (Industrial) | `tables::table` | tables | none | follows the frame choice |
| Worktop colour (Industrial) | `storage::cupboard` | storage kinds | none | fixed; the kitchen keeps its own worktop |
| Upholstered panel headboard (not Classical) | `bed::bed` | Bed | none | follows the cushion choice |
| Pot shape when Pot is 0 | `pots::potted` | Potted | Pot | 0 = seed (moves with Potted to the Plant form in phase 5) |
| Picture frame width (1 for Modern and Industrial, up to a seventh for Classical) | `pictures::picture` | Painting, Portrait | none | a Frame setting (plain, moulded, grand) or a width in microbricks; the user asked for the portrait frame customisation to go, so a fixed frame is the closest reading |
| Colour palettes | `Furniture::colours`; `paint.rs` | every kind but Bookcase and pictures | Colours list | one `"furniture"` palette list and one `"pots"` list, each the union of today's sets |

`Set::more`, the number the seed gives for whatever else a piece chooses
(desk pedestal side, plant choice, lattice, climber, chandelier cup), comes
from the seed alone and keeps working once the style is gone. So does the
idea that one seed makes a matching set, because `Set::of` is given no kind:
if the replacement keeps a seed-only `Set::of(seed)`, `match_furniture` can
stay and still give a table and its chairs the same legs.

#### Where each furniture kind lives

The user is still choosing which kinds to keep. Removing a kind touches
the same places for every kind: its `Kind` variant and its rows in `KINDS`,
`GROUPS`, `Furniture::usual_size`, `style::settings`, the `for_piece`
match, the `Model::new` dispatch, `Furniture::of` (for the kinds with an
extra on by default), its lines in the five per-kind `help.json` entries
(`furniture_choice`, `furniture_count`, `furniture_extra`,
`furniture_second`, `furniture_seed`), its name in `mcp_tools.json`, the
`tests_kinds.rs` size table, and its picture in the docs.

| Kind | Group | Built by | Own settings |
|---|---|---|---|
| Bookcase | Storage | `bookcase` in [furniture.rs](../../core/src/furniture.rs) (stays) | board, shelves, spacing, bay, plinth, back, moulding, books |
| Cupboard | Storage | `storage::cupboard`, `storage::fronts` | Doors, Handles, Stands on, drawer |
| Drawers | Storage | the same | Drawers, Handles, Stands on, two small drawers |
| Sideboard | Storage | the same | Doors, Handles, Stands on, drawers in the middle |
| Kitchen | Storage | the same | Units, Handles, drawer over each door |
| Dining | Tables | `tables::table` | Legs, Top, stretchers |
| Coffee | Tables | `tables::table` | Legs, Top, shelf |
| Side | Tables | `tables::table` | Legs, Top, drawer |
| Desk | Tables | `tables::table`, `tables::desk` | Legs, Drawers, drawers at both ends |
| Chair | Seating | `seating::chair` | Back, Seat, arms |
| Stool | Seating | `seating::chair` | Seat shape, Seat |
| Bench | Seating | `seating::chair` | back, Back, Seat |
| Armchair | Seating | `seating::sofa` | Arms, Stands on |
| Sofa | Seating | `seating::sofa` | Seats, Arms, Stands on |
| TableLamp | Lights | `lights::standing` | Shade, shine |
| FloorLamp | Lights | `lights::standing` | Shade, shine |
| Pendant | Lights | `lights::pendant` | Shade, shine |
| Chandelier | Lights | `lights::chandelier` | Arms, shine |
| Sconce | Lights | `lights::sconce` | Shade, shine |
| Candlestick | Lights | `lights::candlestick` | Candles, shine |
| Bed | Beds | `bed::bed` | Headboard, Pillows, footboard |
| Potted | Plants in pots | `pots::potted` | Pot, Plant, pot height, walk-through |
| Basket | Plants in pots | `pots::basket` | Plant, walk-through |
| WindowBox | Plants in pots | `pots::window_box` | Plant, pot height, walk-through |
| Trellis | Plants in pots | `trellis::trellis` | Lattice, spacing, Climber, Coverage, walk-through |
| Painting | Pictures | `pictures::picture` with `sunset`, `landscape`, `abstract_` | Subject, mount |
| Portrait | Pictures | `pictures::picture` with `portrait` | Wears, mount |

A file holds a kind alone only for the bed (`bed.rs`, 70 lines) and the
trellis (`trellis.rs`, 209 lines). Removing any other kind is a match arm
and its branches inside a shared function, not a file deletion. The four
plants in pots move to the Plant form in phase 5, which keeps their code
and changes how a save names them (see 2.7).

### 2.4 mesh/trial.rs

What [core/src/mesh/form.rs](../../core/src/mesh/form.rs) and
[core/src/mesh/scan.rs](../../core/src/mesh/scan.rs) take from the trial,
and so must survive it:

| Item | Lines in `trial.rs` | Used by |
|---|---|---|
| `Stand` (`cells`, `to_mesh`, `from_mesh`, `distance`) and `PAD` | 30 to 56 | `form.rs`, `scan.rs` |
| `clock` | 84 to 98 | `form.rs`, `scan.rs` |
| `LONGEST_RAMP`, `LONGEST_CORNER`, `NEAR_DEGREES`, `NEAREST_DEGREES`, `poses`, `stretched`, `pattern_of`, `candidates`, `Cand`, `guided` | 132 to 401 | `form.rs` (`guided`) |
| `Measured`, `measure` | 403 to 559 | `form.rs` (`Stood::measured` and two tests), the example `mesh_measure` |

What only the trial uses: `Route` (Blocks, Plain, Guided, Scan), `Fitted`,
`fit`, `Stand::surface`, and the tests
`every_route_builds_a_sphere_of_the_right_volume_the_same_on_any_number_of_threads`,
`scanning_the_triangles_gives_the_bricks_that_asking_the_distance_everywhere_gives`
and `a_roof_at_one_in_two_is_long_ramps_lying_in_it`, about 110 lines. The
example `editor/examples/mesh_trial.rs` (140 lines) imports `fit`,
`measure`, `Measured`, `Route` and `Stand` and goes too.

Followed one step further: `made::large` and `made::turned_box` are also
used by `mesh_measure`, so [mesh/made.rs](../../core/src/mesh/made.rs) loses
nothing; `fit_volume::classify` is still called by `measure`; the
support file `editor/examples/support/canvas.rs` is shared with
`form_picture`, `furniture_picture` and others and stays.

The proposal splits the kept code by what each part is:
`core/src/mesh/stand.rs` for `Stand`, `PAD` and `clock`;
`core/src/mesh/guided.rs` for the stretched-piece search; and `measure`
with `Measured` into `core/src/mesh/measure.rs`. The roof test is worth
keeping, rewritten against `Stood` in `form.rs` with `made::house()`,
because it is the one test that a roof at a slope of one in two comes out
as long ramps. The two route tests compare routes that will no longer
exist and go.

Docs to change: [algorithm.md](../algorithm.md) 7.13 keeps "The four routes
tried" and "Where the time goes, and the scanned route" as the reasons for
the route chosen, but its path `mesh::trial::measure` becomes the new one;
[performance.md](../performance.md) "Meshes" names the command
`--example mesh_trial` and says the tables are "the times of the trial";
it should say the figures were measured with a program since removed, at
`bb95b58`.

### 2.5 The import pane

What the Imported form's panel,
[editor/src/import/panel.rs](../../editor/src/import/panel.rs) (100 lines),
holds: a path box with an Open button (`state.mesh_path`, help
`import_file`), a status line ("No file yet...", or the triangle count, or
`import_missing`), and the settings Size, Up in the file, Bricks (fitter),
Fill, Shell thickness, Drop loose pieces, Smooth, Colours and Simplify.

How a mesh reaches the editor today:

| Route | Code | What happens |
|---|---|---|
| Typed path | `import::panel::show` calls `State::open_mesh(path, false)` | only while the Imported form is selected |
| Drop on the window | [lib.rs](../../editor/src/lib.rs) loop over `window.dropped()`, then `State::drop_file` (a rule program's `.xml`) or else `State::drop_mesh` | `drop_mesh` calls `open_mesh(path, add)`, with `add` false only when the edited form is an Imported form still waiting for its file; otherwise a new Imported form is added. This already works whichever form is selected. |
| Paste (Ctrl+V) | [brz.rs](../../editor/src/brz.rs) `paste` and `file_on_clipboard` | takes the first `.brz` in the clipboard's file list; a `.glb`, `.obj` or `.ply` is ignored and nothing happens |
| MCP | `list_meshes`, and `add_form` with `form: imported` and `import: <name>` | names only files already in `Documents/brickloft/imports`; no tool takes a path |

`open_mesh` copies the file into the imports folder under a name made from
its content (`import::adopt`), reads it, and either adds a new form or
replaces the mesh of the edited Imported form.

What phase 2 changes:

1. `file_on_clipboard` returns the first file that is a `.brz` or a mesh,
   and the Ctrl+V branch in `lib.rs` sends a mesh to `State::drop_mesh`.
   A dropped `.brz` could go the other way, to `paste`, so both gestures
   take both kinds of file; that is a small addition worth making at the
   same time.
2. The path box and Open button go from `import/panel.rs`, with
   `State::mesh_path`. The "No file yet" line goes, since an Imported form
   can then only exist with a file. `import_missing` stays: a save opened
   on a computer without its mesh still needs it.
3. "Imported" leaves the Form menu. Once "Rule program" is gone, Imported
   is the last entry of `FORMS`, so the menu loop in `panel::show` becomes
   `FORMS[..IMPORTED]` while `FORMS[state.form]` still names an Imported
   form in the combo box and in the workspace list.
4. Everything else stays so that the result is editable: `Form::Imported`,
   `IMPORTED`, `form_index`, `usual_points`, `State::usual_import` (still
   reached by "Reset this form"), `import::attach`, `import::built`, the
   MCP `imported` form and `list_meshes`, and the settings part of
   `import/panel.rs`, which `panel::show` keeps calling when the edited
   form is Imported.
5. `help.json` `import_file` loses its only caller. Phase 4 rewrites every
   tooltip; until then the entry can become the hover text of a one-line
   "Drop or paste a .glb, .obj or .ply file to build it" note under the
   Form menu, which keeps the help test passing and tells a player the
   route exists.

Docs: [features.md](../features.md) "Meshes from files" ("Type or paste its
path"), the Imported row of the forms table, and the mesh line of the key
table; the `import` setting in `mcp_tools.json` and its paragraph in
[mcp.md](../mcp.md), which both say a mesh reaches the imports folder by
its path being typed in the panel or the file being dropped on the window.

`brickloft 11` on the command line (see
[main.rs](../../editor/src/main.rs)) opens on a form by its place in
`FORMS`; after the removals the places shift, and a number that names
Imported opens a form with no mesh. `run_form` should take only menu
places.

### 2.6 The two uncommitted worktrees

Both are git worktrees of this repository at `bb95b58` with nothing
committed and nothing staged. Neither was changed by this research.

**`brickloft-genui`** (branch `genui`): 15 files changed in `generate/`,
451 lines added and 71 removed, plus two new files,
`generate/src/matte.rs` (141 lines) and `generate/licences/BiRefNet-MIT.txt`.
The work adds BiRefNet (MIT, `ZhengPeng7/BiRefNet`) as an optional model
that cuts the object out of the generated picture in place of the
colour-based cut-out, run through Lux3D's RMBG 2.0 code at 512 pixels a
side (2.3 GB of graphics memory against 5.9 GB at 1024, by its own
comment), and makes CUDA the default build feature in place of Vulkan.
Since `generate/` is deleted, none of the code carries over. Two findings
are worth passing to the TRELLIS blueprint: the background remover's
memory falls with the square of the side it works at, and BiRefNet's
weights are MIT while RMBG 2.0's are non-commercial. Recommendation:
discard after the user has seen this summary.

**`brickloft-regions`** (branch `regions`): 6 files changed, 66 lines added
and 10 removed, plus the new `core/src/mesh/regions.rs` (671 lines, no
tests). It adds a third mesh fitter, `Fitter::Regions`, that finds the flat
faces of a mesh whole, snaps each to the nearest plane bricks make exactly
(whole-number normal and offset) and lays the stretched pieces against that
plane. It is aimed at meshes made by a network from a picture, where every
triangle of a roof faces a slightly different way; that is exactly what
TRELLIS will produce. It touches `trial.rs` only to make `stretched`
`pub(super)`, and `import/panel.rs` only to name the new fitter in the
Bricks list. It also changes `scan.rs` (`piece_for` made `pub(super)`, a
`pairs` list kept) and `form.rs` (the Regions branch of `Stood::laid`).

It is worth salvaging, but not merging as it stands: it has no tests and no
measurements in the docs. The recommendation is to commit it on its own
branch `regions` before phase 2 starts, so it survives the worktree being
cleaned, and to rebase it after phase 2 and after the TRELLIS service
exists, when there are real network meshes to measure it on. The rebase is
mechanical: `super::trial::stretched` and `super::trial::clock` become the
new paths from 2.4, and the one line in `import/panel.rs` lands in the kept
settings part.

### 2.7 Old save files

> **Superseded on 2026-11-17.** The user ruled out any compatibility
> layer: a save the current reader cannot read whole is refused outright,
> with a message that it was made by an earlier version, and saves gain a
> `version` line for that message (README, "Decisions at the end of
> phase 1"). The table of what happens today still holds; the rules below
> it do not.

A save is a `.brz` prefab whose description holds, for each form, a line
`[arcs form]`, a `place` line, a `paint` line, and the `key = value` lines
of `report::spec_text` (see `store::describe` and `store::forms_in`). A
browser save is the same text alone, and a save from before workspaces is
one form's text. Every route ends in `report::parse_spec`.

What happens today when a save names something the editor does not have:

| Case | Today | After a naive removal |
|---|---|---|
| Unknown form word | `parse_spec` returns `"line N: unknown form"`; `forms_in` returns that error and no form opens | the same for `form = program`, and every Rule program save fails whole |
| Unknown key | `"line N: unknown key"`; nothing opens | every save made before phase 2 has `program = ...` and fails whole |
| A furniture style name not in `STYLES` | `"unknown style of furniture"`; nothing opens | with `STYLES` gone, every furniture save fails |
| Unknown furniture kind | `"unknown kind of furniture: ..."`; nothing opens | the same for each kind the user drops |
| A furniture line of 10 values (a bookcase from before other kinds) | read as it was | unchanged |

The rule for phase 2 is that a save made by any earlier version opens, and
whatever cannot be rebuilt is left out and named. Concretely:

1. The `program` key is read and ignored, whatever its value.
2. A form whose word is `program` is not built. `forms_in` skips it,
   keeps the other forms, and reports how many were left out and why. Its
   bricks cannot be kept separately, because `brz::prefab` writes every
   form's bricks into one list with no record of which form each came
   from.
3. The furniture line's eleventh value is read and ignored, whatever word
   it is, so that the twelfth to sixteenth stay in their places. A
   `choice` or `second` of 0, which meant "as the style has it", means
   whatever 0 means after agent C's design.
4. A furniture kind the user removes is handled as 2: the form is left
   out and named.
5. For the later phases the same rule applies with a mapping in place of a
   refusal: `form = bezier` with `weights` becomes the Spline form's Bézier
   mode (phase 5); `form = tree` with `tree = grass` becomes the Landscape
   form; `furniture = potted|basket|windowbox|trellis,...` becomes the
   Plant form's Potted category. Each mapping is a line in the reader, and
   `spec_text` writes only the new names.
6. MCP must not inherit the leniency. `mcp::changed` builds its text from
   `spec_text` and runs it through `parse_spec`, so a `program` setting
   sent by Claude would be silently ignored. `parse_spec` should take
   whether it is reading a save or a tool's settings, and refuse a removed
   key or form word in the second case with a message that names what
   replaced it.

The user's convention is one error enum with one `Display` per feature,
shown where a form's problem shows, as
[mesh/error.rs](../../core/src/mesh/error.rs) does for meshes. `parse_spec`
has 34 places that build a `String` with `bad(...)`, and the reader is the
feature here. Section 3.7 gives the proposed enum.

## 3. The data model: what changes

### 3.1 `spec::Form` and `Spec`

| Item | Phase 2 | Later |
|---|---|---|
| `Form::Program` | removed | |
| `Spec::program: rewrite::form::Program` | removed | |
| `Form::Bezier`, `Spec::weights` | kept | phase 5 folds Bézier into Spline as a mode; `weights` stays for that mode |
| `Form::Imported`, `Spec::import` | kept, out of the menu | |
| `Form::Tree` with `tree::Kind::Grass` | kept | phase 5 makes Landscape its own form |

### 3.2 The editor's form list

Today [state.rs](../../editor/src/state.rs) keeps a form as a `usize` place
in `FORMS`, with 13 named constants. After phase 2:

```rust
// proposed, phase 2: the list as it stands after the removals
pub const FORMS: [&str; 12] = ["Arch", "Circle", "Spline", "Bézier", "Sphere", "Revolve", "Pyramid", "Cube", "Plant", "Furniture", "Maze", "Imported"];
// the Form menu offers FORMS[..IMPORTED]; an Imported form is reached by dropping or pasting a file
pub const IMPORTED: usize = 11;
```

Section 6.1 proposes replacing the places with an enum in phase 3.

### 3.3 Furniture

| Item | Phase 2 |
|---|---|
| `Style`, `STYLES`, `Style::resolved` | removed |
| `Furniture::style` | removed; the eleventh value of the saved line is skipped (2.7) |
| `Set::style` | removed; `Set::of(style, seed)` becomes `Set::of(seed)` or is replaced per agent C |
| `BY_STYLE` ("As the style has it") | replaced by the seed's label in every `Setting` whose 0 meant the style |
| `Furniture::colours` | names one furniture palette list and one pots list |
| `style.rs` | keeps `Leg`, `Back`, `Handle`, `Stand`, `Shade`, `Field`, `Setting`, `settings`; renaming it `settings.rs` says what is left |

### 3.4 State fields

| Field | Phase 2 |
|---|---|
| `State::grow: grow::Grow` | removed |
| `State::mesh_path: String` | removed |

### 3.5 mesh

| Item | Phase 2 |
|---|---|
| `mesh::trial` | removed; contents split into `mesh::stand`, `mesh::guided`, `mesh::measure` |
| `trial::Route`, `trial::Fitted`, `trial::fit`, `Stand::surface` | removed |

### 3.6 MCP

| Item | Phase 2 |
|---|---|
| tools `run_program`, `list_programs` | removed (21 tools to 19) |
| `get_workspace` field `program_run` | removed |
| `add_form` and `update_form` setting `program`, form `program` | refused with a message (2.7, rule 6) |
| `furniture` setting | 16 values kept; the eleventh accepted for one release and ignored, then refused, or refused at once (question 3) |

### 3.7 The reader's error enum

```rust
// proposed: core/src/report/error.rs, one enum and one Display for reading a saved form
pub enum ReadError {
    /// a line that is not `key = value`
    NotKeyValue { line: usize },
    UnknownKey { line: usize, key: String },
    UnknownForm { line: usize, word: String },
    /// a form or a key this editor once had; in a save it is left out, from a tool it is refused
    Removed { line: usize, what: Removed },
    /// a value that is not what its setting takes
    BadValue { line: usize, setting: &'static str, expected: Expected },
}

// proposed
pub enum Removed {
    RuleProgram,
    FurnitureKind(&'static str),
}
```

`Expected` gathers the 20 distinct wordings of today's `bad(...)` calls
("a whole number", "true or false", "three numbers", "a point, then >,
then how far it moves", and so on); the kind lists in the messages are
then written from `KINDS` by the `Display`, never by hand. `forms_in` then
returns the forms it could read and the `Removed` ones it left out, and
the editor shows "Opened 7 forms. 1 was a Rule program, which Brickloft no
longer builds, and was left out." where an opened or pasted save's message
shows today.

Converting all 34 `bad(...)` sites is phase 3 work. Phase 2 needs only
`Removed` and the two-mode reader; if the enum is introduced in phase 2 it
should be whole, since a variant that wraps a free `String` would break the
convention.

## 4. Removal procedure, in order

Each step is one commit. After each, `cargo build -j 6 --all-targets` must
give no new warning and `cargo test -j 6` must pass with exactly the
expected count. Each step updates its docs in the same commit, since
the docs are kept in step with the code. The counts below start from 293 passed and 11 ignored
in core, 148 and 6 in the editor.

| Step | Removes | Test count after (core / editor passed) | Why here |
|---|---|---|---|
| 0 | nothing: the user decides on the two worktrees (2.6), and `regions` is committed on its branch if kept | 293 / 148 | the regions work touches files that step 3 moves |
| 1 | `generate/`, `docs/generate.md`, `exclude` in `Cargo.toml`, the README and development rows; `future-work.md` "A form from a prompt" cut to a pointer to the TRELLIS blueprint | 293 / 148 | outside the workspace; nothing compiles against it |
| 2 | `core/src/wfc.rs`, its `lib.rs` lines, the doc comment on `pattern::Style`, the docs lines on it | 287 / 148 | used by nothing; proves the build is clean before larger steps |
| 3 | `mesh/trial.rs`, split into `stand.rs`, `guided.rs`, `measure.rs`; `Route`, `Fitted`, `fit`, `Stand::surface`; `editor/examples/mesh_trial.rs`; the roof test moved to `form.rs` | 285 / 148 | only core and one example change, and the Imported form's tests check nothing moved wrongly |
| 4 | MarkovJunior whole (2.1), with the reader rules 1, 2 and 6 of 2.7 and their tests | about 266 / about 141 (21 core and 10 editor tests go; a few reader tests are added) | `Form::Program` ties core and editor together, so it cannot be split across two commits that both build |
| 5 | the import pane (2.5): the path box, `mesh_path`, Imported out of the menu, mesh files taken by Ctrl+V | about 141, plus a paste test | needs step 4, which makes Imported the last place in `FORMS` |
| 6 | furniture styles (2.3), with reader rule 3 | about the same: the two style tests are rewritten as seed tests | needs agent C's design for what replaces each choice |

Step 7, removing unkept furniture kinds, waits for the user's choice and
follows step 6 with reader rule 4.

Within step 4 the order that keeps the compiler's help longest is: delete
`Form::Program` and `Spec::program` first, then follow every error the
compiler gives through `report.rs`, `state.rs`, `panel.rs`, `mcp.rs` and
`lib.rs`; delete `programs.rs`, `grow.rs`, `panel/program.rs` and
`rewrite*` once nothing names them; then the JSON and the docs, which the
compiler does not see but the help test and the tool-count test do.

## 5. Existing modules to reuse

| Module | Use in this work |
|---|---|
| [core/src/mesh/error.rs](../../core/src/mesh/error.rs) | the pattern for `ReadError`: one enum, one `Display`, `impl From<..> for String` at the boundary |
| [editor/src/store.rs](../../editor/src/store.rs) `forms_in` | where left-out forms are counted and reported |
| [editor/src/state.rs](../../editor/src/state.rs) `drop_mesh`, `open_mesh` | the one route a pasted or dropped mesh takes |
| [editor/src/brz.rs](../../editor/src/brz.rs) `file_on_clipboard` | extended to mesh files |
| [editor/src/panel.rs](../../editor/src/panel.rs) test `every_explanation_asked_for_is_written_and_every_one_written_is_used` | fails if a help key outlives its control or a control loses its key, so it checks the help.json side of each removal |
| [editor/src/mcp.rs](../../editor/src/mcp.rs) test `the_handshake_and_the_list_of_tools_are_answered` | checks that every listed tool is carried out and the count is right |
| [core/src/report.rs](../../core/src/report.rs) test `a_spec_survives_being_written_and_read` | the round trip that must still hold with the `program` line gone |
| `furniture::Set` with a seed-only `of` | keeps matching sets once styles go |

## 6. Duplication and redundancy for the phase 3 audit

The three files the brief names are large partly because of their tests:
[state.rs](../../editor/src/state.rs) is 5,124 lines with tests from line
3,093 (40%); [spec.rs](../../core/src/spec.rs) 4,771 with tests from 3,234
(32%); [tree.rs](../../core/src/tree.rs) 4,377 with tests from 3,264 (25%);
[panel.rs](../../editor/src/panel.rs) 1,784 with tests from 1,637. The
findings below are ranked by what fixing them saves in the phases that
follow, which add or change at least nine forms and kinds.

### 6.1 A form's identity is kept in about a dozen parallel places (highest payoff)

Adding, removing or renaming a form today touches, in the editor:
`FORMS`, a named place constant, `form_index` (Form to place),
`full_spec` (place to Form, with a catch-all `_ => Form::Revolve` that
turns any unlisted place into a revolve without complaint),
`usual_points`, `preset_settings`, `panel::show`, the two `<= BEZIER`
comparisons in `panel.rs` that depend on the order of the list, and 16
hand-kept groups of places in `matches!` calls and `match` arms. In core:
`Form`, `report::form_name`, the form words in `parse_spec`,
`solid_as_made`, `build_upright`, and the list of forms that are not flat
in `Spec::coarsest_grain`. Outside code: the form list and the per-form
`points` clause in `mcp_tools.json`, the forms table in `features.md`, and
the numeric argument of `main.rs`.

The groups are where a new form is most easily missed. The group "laid
out, not fitted" is written `TREE | FURNITURE | MAZE | IMPORTED | PROGRAM`
three times in `panel.rs`; `State::tunable` writes it without `IMPORTED`
because an earlier line returns for a mesh, and the test for a form that
can lie along a line writes it without `TREE` because a second condition
handles trees. Each difference is explained by code a few lines away, not
by the list, so a form added in phase 6 has to be checked against all 16.

The fix to report: one table of form descriptors (menu name, save word,
`Form`, and the traits the lists stand for), with the place constants and
the `matches!` lists replaced by questions to it. About 150 lines change;
phases 5 and 6 then add a form by adding a row.

### 6.2 Furniture kinds are kept in about ten parallel places (high)

Per kind: `Kind`, `KINDS`, `GROUPS`, `usual_size`, `style::settings`,
`for_piece`, `Model::new`'s dispatch, `Furniture::of`'s list of kinds
with an extra, `Furniture::colours`, five per-kind `help.json` entries,
the kinds sentence in `mcp_tools.json`, and the kind list in
`parse_spec`'s error, which has already lost six kinds. Phase 5 moves four
kinds out and phase 6 adds several; a `const` table of kind descriptors
(name, group, label, usual size, settings, builder) would make each a
single row. `tree::Kind` has the same shape with `tree::KINDS`, the
per-kind help lines read by `panel::for_kind`, and its own error list in
`parse_spec`, which is in step today.

### 6.3 The saved-settings reader and writer are written twice per field (high)

`parse_spec` is 354 lines and `spec_text` 76. Each multi-value setting
(`tree`, `bloom`, `furniture`, `maze`, `mosaic`, `import`, `stones`,
`program`) is written as one long `format!` in `spec_text` and read back
field by field in `parse_spec`, with its own `parts.get(n)` ladder; the
`within` clamp closure is defined four times; errors are 34 hand-written
strings. The writer and reader of a field must agree on its position with
nothing but the round-trip test to say so. A small positional reader per
setting and the `ReadError` enum of 3.7 would halve this and are needed for
the old-save rules anyway.

### 6.4 "A form's own colours" is decided in four places (medium)

When a form becomes a tree, furniture, a maze, a mesh, hedge or a pattern,
its paint is chosen in `mcp::apply` `add_form`, again in `update_form`
with a different order of checks, in `panel::show` when the form menu
changes, and in each `State::usual_*` (`usual_tree`, `usual_furniture`,
`usual_maze`, `usual_import`). One `own_paint(&Spec) -> Option<Paint>`
would make the MCP and the panel agree by construction.

### 6.5 Long functions to look inside (medium; size, not proven repetition)

| Function | Lines | Note |
|---|---|---|
| `panel::show` | 552 | one function for the whole panel; per-form parts already split out for tree, furniture, maze, texture |
| `mcp::apply` | 406 | one `match` over 19 tools; each arm could be its own function |
| `tree::broadleaf` | 333 | the oak, beech and bare trees |
| `spec::tube_columns` | 263 | |
| `state::drag_alone` | 198 | |
| `spec::solid_as_made` | 192 | a `match` over every form; part of 6.1 |
| `tree::grown`, `tree::pine` | 208, 185 | |

### 6.6 Small items (low)

- The bounding box of a list of bricks is written out as
  `[0, 1, 2].map(|k| bricks.iter().map(|b| b.min[k])...)` eleven times in
  seven files, and as `extent` helpers in three test modules
  (`tree.rs`, `tree/bloom.rs`, `grass/tests.rs`).
- The three test-only warnings in `tree/bloom.rs` `mod measured`.
- Four images referenced by nothing: `maze-cobblestone.png`,
  `maze-grid-bricks.png`, `plant-landscape-small.png`,
  `plant-landscape-winter.png`.
- `.gitignore` still lists Omegga's `disabled.omegga` and `data/`, and
  `arcs-report*.txt` and `arcs-forms/`, which the editor no longer writes
  beside itself (see [places.rs](../../editor/src/places.rs)).
- The code layout in [development.md](../development.md) omits
  `grass.rs`, `mesh.rs` and the `blend/`, `grass/`, `mesh/` and `tree/`
  folders in core, and `import.rs`, `import/`, `bricks.rs`, `tiles.rs`
  and `window.rs` in the editor, and still lists `wfc.rs`.

### 6.7 What becomes unused after the removals

| Item | Unused once |
|---|---|
| `places::programs` | MarkovJunior goes |
| `paint::MOST_COLOURS` equality with `rewrite::form::MOST_COLOURS` (a test) | MarkovJunior goes |
| `Stand::surface`, `fit_volume::fit_volume` import in the trial | the trial goes |
| `State::mesh_path`; help `import_file` as written | the path box goes |
| `State::match_furniture`'s copying of the style | styles go (the seed and colours remain) |
| ten style palettes in `paint.rs` | styles go |
| `CreativeML-OpenRAIL-M` texts | `generate/` goes |

## 7. How detail scales with size

Not applicable: this blueprint removes code and adds no procedural content.

## 8. Test plan

Each check below can fail.

| What | How | Passes when |
|---|---|---|
| Nothing names a removed module | after steps 3 and 4, search `core`, `editor`, `docs` and `README.md` for `rewrite::`, `Form::Program`, `state::grow`, `crate::programs`, `mesh::trial` and `models/markov` | no hit outside `docs/plan/` |
| The build is clean | `cargo build -j 6 --all-targets` after every step | no warning but the three listed in 1, until phase 3 fixes them |
| The test count drops by exactly the removed tests | `cargo test -j 6` after every step | the counts in section 4; any other drop means a test was lost, not removed |
| Every help entry is used and every control has one | the existing help test | passes after the 15 `program_*` keys, `furniture_style`, and the reworked `import_file` |
| MCP lists 19 tools, each carried out | the existing handshake test, with 19 | passes |
| A save from before phase 2 opens | new test in `store.rs`: the text of `describe` at `bb95b58` for a cube, a bookcase and a rug (with its `program = Apartemazements,...` line and a furniture style) is read by `forms_in` | three forms, equal to the specs they were written from apart from the removed fields |
| A Rule program in a save is left out, not fatal | new test: a description with a cube and a `form = program` form | one form opened and one `Removed::RuleProgram` reported |
| MCP refuses what a save tolerates | new test in `mcp.rs`: `add_form` with `form: program`, and `update_form` with `program: ...` | both refused, workspace unchanged |
| A mesh on the clipboard is converted whichever form is edited | new test: with the clipboard reader given a `.ply` path while a Cube is edited, Ctrl+V's handler adds one Imported form | the workspace has two forms, the new one Imported with that mesh |
| Imported is not offered in the menu but stays editable | new panel test: the Form combo box's entries are `FORMS[..IMPORTED]`; a workspace holding an Imported form draws its settings without panicking | both hold |
| The trial's split moved nothing wrongly | the Imported form's existing tests in `form.rs`, `scan.rs` and `editor/src/import/tests.rs`, plus the moved roof test | pass with the same bricks as before; compare `mesh_measure` output for `house 56` before and after, which must be identical |
| The binary shrinks by the models | size of `target/release/brickloft.exe` before and after step 4 | about 6.7 MB smaller |
| Furniture after the styles | rewritten `tests_kinds.rs`: the same seed gives the same piece; across 12 seeds each kind gives at least 3 different pieces; a table and a chair of one seed share their leg (the turned-leg check kept) | all hold for every kept kind |

## 9. Open questions for the user

1. The `brickloft-regions` worktree (region-based fitting, 671 new lines,
   no tests): commit it on its branch now and revisit after TRELLIS, or
   discard? And `brickloft-genui` (BiRefNet cut-out for the deleted
   generator): discard?
2. A save holding a Rule program: leave that form out with a message
   (recommended), or refuse the whole file? After phase 7 there is a third
   way: offer to open the file as plain microbricks, which keeps the
   building as bricks that can no longer be reshaped.
3. Furniture saves made with a style: read and ignore the style
   (recommended; pieces may then change their legs, handles and frame),
   or convert each saved style and seed into explicit per-kind settings at
   load so the piece looks as it did? The second needs a frozen copy of
   today's style tables kept only for reading old saves.
4. Should the MCP `furniture` setting keep accepting a sixteenth-value
   line with a style word in it (ignored) so existing Claude prompts still
   work, or refuse it at once?
5. Should the "match" button stay once styles go, copying the seed and
   colours to the other pieces so that tables and chairs still share their
   legs?
6. Is the `ReadError` enum part of phase 2, or phase 3 with phase 2 doing
   only the minimum tolerant reading?
